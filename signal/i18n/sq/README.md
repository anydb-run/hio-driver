# hio_signal

Bibliotekë e hio për monitorimin ndërplatformë të sinjaleve të procesit, ngarkimin e nxehtë dhe mbylljen e elegantë.

Sistemet operative të ndryshme në nivel të ulët ofrojnë përmes `hio_trait::SignalDriver` një kontratë të unifikuar të sinjaleve. Mbi këtë, `hio_signal` fsheh dallimet e platformës dhe ofron rrjedha të qëndrueshme me shumë sinjale, pritje asinkrone njëherëshe, rrjedhë të unifikuar të kontrollit të shërbimit `Control`, shenja pa kyçje për ngarkim të ri dhe mbyllje ndërmjet fijeve, si dhe monitorim me thirrje kthimi të armatuar sinkron.

Rikoqja dhe ndalimi në nivelin e kontratës janë dy bashkësi të përjashtueshme sinjalesh: Unix përdor `SIGHUP` për rikoqje, Windows përdor ngjarjen e mbylljes së konsollit për ndalim. Procesi ruajës nuk e interpreton mbylljen e dritares si rikoqje të ngrohtë dhe nuk e interpreton shkëputjen si ndalim.

Thirrja e `watch_with`, `ShutdownFlag::watch` ose `ReloadFlag::watch` përfundon regjistrimin sinkron të trajtuesit të sinjaleve të sistemit operativ para se të kthehet. Nëse një sinjal mbërrihet menjëherë pas kthimit, ai renditohet në radhën e dorës nga ana e serverit dhe nuk humbet në dritaren para planifikimit të parë të detyrës asinkrone.

## Vlerësimi i performancës

${ ./bench.md }

## Karakteristikat kryesore

- Pa kompilim me kushte platforme: shkruhet në mënyrë të unifikuar ndaj `SignalDriver` dhe `SignalSet`; vetëm veçoria `chan` (e çaktivizuar paraprakisht) kontrollon urëzimin e kanaleve `hio_chan`.
- Pritje e vazhdueshme pa humbje sinjalesh: `Signal` mban sinkronisht sinjalet e shqyrtuara gjatë ciklit jetësor; ngjarjet që mbërrijnë mes dy thirrjeve `recv` kthehen menjëherë në pritjen tjetër.
- Rrjedhë e përbashkët kontrolli: `Control` merr sinjale rikoqjeje dhe ndaljeje me një thirrje `recv`, i interpreton sipas kategorisë sinjalit si `ControlEvent`; kur një sinjal bie në të njëjtën kohë në të dyja bashkësitë, trajtohet si rikoqje.
- Përzemërim pa bllok midis fijeve: `ShutdownFlag` regjistron me gjendje atomike njëbyte nëse ndalimi ndodhi dhe `SignalKind` e saktë, `ReloadFlag` përdor gjeneracion monotoni rritës që çdo fjie të mbajë kursorin e vet për kontrolle rikoqjeje.
- Armatim sinkron kundër konkurrencës: monitorimi i prapavijës hapet përpara krijimit të detyrës; nëse fjala aktuale nuk po ekzekuton ekzekutuesin `hio_exec`, doreza çlirohet menjëherë dhe kthehet `SignalError::NoRuntime`.

## Struktura e skedarëve

| Skedar              | Përmbajtje                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Përmbledhje në nivel paketi dhe eksportimi i simboleve publike.                    |
| `src/error.rs`      | Përkufizimi i gabimit `SignalError` dhe konvertimi në `io::Error`.                 |
| `src/signal.rs`     | Rrjedhë e përhershme e sinjaleve `Signal`, pritje asinkrone njëfish dhe rrjedhë e përbashkët kontrolli `Control`. |
| `src/flag.rs`       | Shenja ndaljeje `ShutdownFlag`, gjeneracion rikoqjeje `ReloadFlag`, mbrojtës detyreje `SignalWatch` dhe vëzhgim me callback. |
| `src/chan.rs`       | Ura e kanalit nën veçorinë `chan`, e cila dorëzon sinjalet si rrjedha `hio_chan`.                              |
| `examples/watch.rs` | Demo e rrjedhës së përbashkët kontrolli, përzemërimit të gjeneracionit rikoqjeje dhe shenës ndaljeje në server simulues. |

## Përdorimi dhe ndërfaqja

```rust
//! Ekzekuto rrjedhën e përbashkët kontrolli shërbimi në server simulues me përcaktues: përdor një dore [`Control`] për të shpërndarë ngjarje rikoqjeje dhe ndaljeje,
//! përdor [`ReloadFlag`] për ndjekje midis fijeve të gjeneracionit rikoqjeje, [`ShutdownFlag`] për regjistrimin e sinjalit të ndalimit.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Kufiri i kohës së pritjes për sinjalin rikoqjeje në fjia përzemëruese.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Të dy shenjat janë gjendje atomike të ndara, fjizat e punës mund të përdorin kursor të pavarur për përzemërim të gjeneracionit rikoqjeje, ekzekutori vazhdon të mbajë
  // dorën e vëzhgimit; lexo gjeneracionin filleor para se të fillosh fijen, për të shmangur humbjen e rikoqjes së parë nëse fjia fillon vonë.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Një dore kontrolli trajton njëkohësisht dy lloje sinjalesh: te rikoqja vazhdo ekzekutimin, te ndalimi dal.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Regjistrimi i sinjaleve përfundon sinkronisht para `await`-it të parë, sinjalet që mbërrijnë menjëherë pas kthimit renditen nga serveri dhe nuk humbasin.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Injeko sinjalet një nga një dhe drejto ekzekutorin mes dy injeksioneve, duke siguruar se çdo dorëzim observohet veçmas.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demonstrimi ekzekutohet në server simulues me përcaktues, dalja duket si `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` është gjeneracioni i observuar nga fjia përzemëruese; pritet më gjatë për të parë rikoqjen e dytë, kështu mund të jetë `Some(1)` ose `Some(2)`.

## Ndërfaqja

### Rrjedhë e përhershme e sinjaleve

`Signal<D>` ofron `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` dhe `close`.

- `open` verifikon strikt se bashkësia nuk është e zbrazët dhe të gjitha sinjalet mbështeten nga serveri aktual, në mos pjestë kthen `SignalError::EmptySet` ose `SignalError::Unsupported`.
- `open_supported` gjen ndërsimin e bashkësisë së kërkuar me aftësitë e serverit; nëse ndërsimi është i zbrazët kthen `SignalError::Unsupported`; `shutdown` korrespondon me `SignalSet::TERM`, `shutdown_all` me `SignalSet::SHUTDOWN`, `reload` me `SignalSet::RELOAD`.

### Pritje asinkrone njëfish

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` dhe `reload` armatojnë dorën gjatë një `await` dhe e lihen te kthimi ose anulimi. `wait_any` verifikon strikt bashkësinë e hyrjes, funksionet e tjera të shpeshta filtrohen automatikisht në nënbashkësi të mbështetur nga platforma aktuale.

### Rrjedhë e përbashkët kontrolli shërbimi

`Control<D>` bashkon një bashkësi rikoqjeje me një bashkësi ndaljeje në të njëjtën dore vëzhgimi.

- `open` përdor kombinimin paraprak: `SignalSet::SHUTDOWN` për ndalim, `SignalSet::RELOAD` për rikoqje.
- `with_set` pranon dy bashkësi të personalizuara; bashkimi i zbrazët kthen `SignalError::EmptySet`, nëse serveri nuk mbështon asnjërin kthen `SignalError::Unsupported`.
- `set` kthen bashkësinë efektive të sinjaleve të armatosura.
- `recv` pret ngjarjen tjetër, kthen `ControlEvent::Reload` ose `ControlEvent::Shutdown(SignalKind)`. Kur bashkësitë kanë ndërsim, ai sinjal trajtohet si `Reload`, prandaj bashkësitë e personalizuara duhet të mbahen pa ndërsim, ndryshe sinjal ndaljeje rradhësohet si rikoqje.
- `recv` merr `&mut self`; e njëjta dorezë nuk mund të nisë njëkohësisht dy `await`, ndërsa kontrata që drejtuesi regjistron vetëm një zgjues garantohet nga sistemi i tipeve.
- `close` liron dorën e vëzhgimit.

### Shenja ndaljeje dhe rikoqjeje midis fijeve

`ShutdownFlag` ofron `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, si dhe `watch`, `watch_shutdown`, `watch_shutdown_all` që lidhen me ekzekutuesin aktual.

`ReloadFlag` është numërues gjeneracionish monotoni, ofron `new`, `epoch`, `trigger`, `changed`, `watch` dhe `watch_set`. `changed(&mut seen)` përditëson kursorin dhe kthen `true` kur gjeneracioni përparon; shumë fije me kursor të pavarur mund të observojnë veçmas të njëjtin rikoqje, shumë rikoqje që mbërrijnë mes dy përzemërimeve bashkohen në një observim, por vlera e gjeneracionit nuk humbet.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` dhe `watch_control_with` kthejnë `SignalWatch`. `watch_control_with` thërret sipas `ControlEvent`-it, çka është e barabartë me hapjen sinkrone të `Control` dhe përcjelljen e ngjarjeve një mënjë. Kur `SignalWatch` shkatërrohet, ndahet nga detyra dhe monitorimi mbetet aktiv; mund të thërrillen gjithashtu `cancel`, `abort` ose `is_finished` për të çaktivizuar aktivisht dhe për të kontrolluar gjendjen.

### Ura e kanalit

Pasi aktivizohet veçoria `chan`, sinjalet mund të përcillen si rrjedha asinkrone `hio_chan`.

- `watch_to_chan` hap bashkësinë e sinjaleve dhe shkruan çdo `SignalKind` në `MAsyncTx`-in e ofruar nga thirrësi.
- `watch_chan` kthen `SignalKindChan`, domethënë `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` kthen `ControlChan`, domethënë `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` dhe `watch_shutdown_all_close` kthejnë njëkohësisht dorezën e monitorimit dhe dorezën e mbylljes së kanalit, për t'i njoftuar pjesët pasuese gjatë mbylljes; dorëzimi i parë, një gabim në prapavijë ose çaktivizimi/ndërprerja e monitorimit transmetojnë mbylljen.

Pasi të gjithë marrësit çlirohen ose thërrasin `SignalWatch::cancel`/`abort`, detyra e përcjelljes përfundon gjatë dorëzimit të ardhshëm.

### Gabime

`SignalError` dallon katër lloje gjendjesh: `Io` përcjell në mënyrë transparente gabimet e sistemit bazë, `EmptySet` tregon një bashkësi bosh sinjalesh, `Unsupported` tregon se prapavija nuk i mbështet sinjalet e kërkuara, ndërsa `NoRuntime` tregon se fjala aktuale nuk ka hyrë në kontekstin e ekzekutimit të `hio_exec`; implementon `From<SignalError> for io::Error`.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
