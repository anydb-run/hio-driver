# hio_signal

Pirtûkxaneya hio ji bo guhdarkirina sînyalên pêvajoyî nav-platform, barandina germ û rawestandina rêkûpêk.

Sîstêmên operasyonê yên cuda li binê bi rêya `hio_trait::SignalDriver` rekeviyeke sînyalê ya yekgirtî peyda dikin. Li ser vê bingehê, `hio_signal` cûdahiyên platformê vedişêre û: rêwîhevkirina pir-sînyal a domdar, çavdêriya asenkronek carinan, rêya kontrola xizmetê ya yekgirtî `Control`, nîşanên barandina û rawestandina bê-kilîl nav-rêzî, û guhdarkirina bexşandina sync-armed peyda dike.

Nûkirin û rawestandin di astê peymanê de du komên sînyalên li hember hev in: Unix ji bo nûkirinê `SIGHUP` bikar tîne, Windows jî ji bo rawestandinê bûya girtina konsolê bikar tîne. Ji ber vê yekê pêvajoya parêzkar girtina pencereyê wekî nûkirina germ nîn dibîne û qutkirinê jî wekî rawestandin nîn dibîne.

Bixwekirina `watch_with`, `ShutdownFlag::watch` an `ReloadFlag::watch` beriya vegerînê qeydkirina destnîşankerê sînyalê ya sîstema kar bi serbestî temam dike. Heke sînyalek piştî vegerînê rastê bigihêje, paşverû wê li rêzika handle veqetîne û di dema valahîya beriya sêwirandina yekem a karê asînkron de winda nabe.

## Nirxandina performensê

${ ./bench.md }

## Taybetmendiyên bingehîn

- Ne-dermûşandinê şertî platformê: li ser `SignalDriver` û `SignalSet` bi yek awayî nivîsîn, tenê taybetmendiya `chan` (bi domahî girtî) pêvekirina kanala `hio_chan` kontrol dike.
- Çewandina berdewam bê windakirina sînyalan: `Signal` di meyla jiyana xwe de bi domdarî sînyalên abonekirî qefilîne; bûyên ku di navbera du `recv` de digihêjin di çewandina pişta de bi awayekî bilez vegerin.
- Herikîna kontrola yekgirtî: `Control` bi yek `recv` ve bi hev re sînyalên nûkirin û rawestandinê distîne û li gorî cûreyê sînyalê wekî `ControlEvent` şîrove dike; heke heman sînyal heman demê de li her du koman be, wekî nûkirin tê dîtin.
- Polling a nav-herikîn bê kûlk: `ShutdownFlag` bi rewşa atomî ya byte-yek ve nîşan dide ka rawestandî be an na û cûreyê `SignalKind` ê taybet, `ReloadFlag` jî bi nifşên zêdebûna yek-alî ve dihêle ku herikên pir her yek kursora xwe parve bike da ku nûkirinê kontrol bike.
- Sînarmendina sync-armed a li hember rijandina hevpar: vekirina guhdarkera paşîn beriya veguhastina karê; heke rûzîya niha ser ajokera `hio_exec` nabe, destek derdike û `SignalError::NoRuntime` vedigere.

## Rêvekirina pelan

| Pel                 | Nivîs                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Nêzîkbûna astê pakêtê û derxistina sembolên giştî.                                                            |
| `src/error.rs`      | Pênaseya xebarê `SignalError` û veguherîna `io::Error`.                                         |
| `src/signal.rs`     | Herikîna sînyalên domdar `Signal`, çewandina async a carekî û herikîna kontrola yekgirtî `Control`.                         |
| `src/flag.rs`       | Nîşana rawestandinê `ShutdownFlag`, nifşa nûkirinê `ReloadFlag`, parêzera karê `SignalWatch` û guhdariya callback. |
| `src/chan.rs`       | Pêvekirina kanala li bin taybetmendiya `chan`, sînyal wek rêya `hio_chan` diguhêre.                              |
| `examples/watch.rs` | Nîşandana herikîna kontrola yekgirtî, polling a nifşa nûkirinê û nîşana rawestandinê li ser paşverûya simulasyonê.                          |

## Bikaranîn û navber

```rust
//! Herikîna kontrola xizmeta yekgirtî li ser paşverûya simulasyona diyarkirî: bi yek handleya [`Control`] ve bûyên nûkirin û rawestandinê belav dike,
//! bi [`ReloadFlag`] ve nifşa nûkirinê li nav herikinan şopandin, bi [`ShutdownFlag`] ve sînyala rawestandinê tomarkirin.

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

///  Sînorê demjimêrê ji bo çewandina herikîna polling a sînyala nûkirinê.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  //  Her du nîşane rewşa atomî ya parvekirî ne; herikên kar dikarin bi kursorên serbixwe nifşa nûkirinê polling bikin, executor didome destekirina
  //  handleya guhdariyê; beriya destpêkirina herikînê yekem nifşa destpêkê bixwînin, da ku derbasbûna yekem nûkirinê dema herikîn dereng dest pê bike asteng bike.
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

  //  Yek handleya kontrolê bi hev re her du cûreyên sînyalan derdibare: dema nûkirîn werbigirtin didome ser, dema rawestandin werbigirtin derkeve.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  //  Qeydkirina sînyalê beriya yekem await bi serbestî temam dibe; sînyalên ku piştî vegerînê rastê digihêjin ji aliyê paşverû ve li rêzî tên veqetandin û winda nabin.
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

  //  Sînyalan yek bi yek dixin û di navbera du danînan de executor diderin, da ku her belavkirin bi awayekî veqetandî were şopandin.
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

Nîşandana li ser paşverûya simulasyona diyarkirî ye, encam wekî `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` e. `polled` nifşa ku herikîna polling dîtiye ye; çewandinî dirêjtir pêwîst e da ku nûkirina duyemîn were dîtin, ji ber vê yekê dibe ku `Some(1)` an `Some(2)` be.

## Navber

### Herikîna sînyalên domdar

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` û `close` peyda dike.

- `open` bi tîgî kontrol dike ku kom vala nebe û hemû sînyal ji aliyê paşverûya niha ve werbin piştrastkirin, neyînî cuda `SignalError::EmptySet` an `SignalError::Unsupported` vedigerîne.
- `open_supported` koma xwestî û bihêzîya paşverû hevbeşiyê dibîne; dema hevbeşî vala be `SignalError::Unsupported` vedigerîne; `shutdown` li hember `SignalSet::TERM`, `shutdown_all` li hember `SignalSet::SHUTDOWN`, `reload` li hember `SignalSet::RELOAD` e.

### Çewandina async a carekî

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` û `reload` di dema yek `await` de handle serbestî didin û dema vegerîn an betalkirinê vala dikin. `wait_any` koma danînê bi tîgî kontrol dike, fonksiyonên hêsanî yên din bi xweber parzûn dikin bo beşa ku platforma niha piştrast dike.

### Herikîna kontrola xizmeta yekgirtî

`Control<D>` yek koma nûkirinê û yek koma rawestandinê li heman handleya guhdariyê yek dike.

- `open` kombînasyona bingehîn bikar tîne: `SignalSet::SHUTDOWN` ji bo rawestandinê, `SignalSet::RELOAD` ji bo nûkirinê.
- `with_set` du komên xwe-sêwirandî qebûl dike; heke yekîtî vala be `SignalError::EmptySet` vedigerîne, heke paşverû tu ji wan piştrast neke `SignalError::Unsupported` vedigerîne.
- `set` koma sînyalên bi rastî serbestî dayînbûyî vedigerîne.
- `recv` bûya dîrokê çewan dike û `ControlEvent::Reload` an `ControlEvent::Shutdown(SignalKind)` vedigerîne. Heke kom hevbeşî hebe, wî sînyal wekî `Reload` tê dîtin, ji ber vê yekê komên xwe-sêwirandî nayên hev be nebin, neyînî sînyalên rawestandinê wekî nûkirin bên daxalînkirin.
- `recv` `&mut self` digire, destekeke wekî nikare du await bi hev re dest pê bike; peymana ku ajoker tenê yek xebatvan dispineyî bi sîstema cureyî garantî tê.
- `close` handleya guhdariyê vala dike.

### Nîşaneyên rawestandin û nûkirinê yên nav-herikîn

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, û ji bo girêdana bi ajokera niha ve `watch`, `watch_shutdown`, `watch_shutdown_all` peyda dike.

`ReloadFlag` hesibandina nifşa yek-alî ye û `new`, `epoch`, `trigger`, `changed`, `watch` û `watch_set` peyda dike. `changed(&mut seen)` dema nifş pê vehat kursorê nû dike û `true` vedigerîne; herikên pir her yek kursora xwe digire û dikarin bi awayekî serbixwe heman nûkirinê bişopînin; nûkirinên pir ku di navbera du polling de digihêjin wekî yek şopandin tên yekirin, lê nirxa nifşê winda nabe.

`watch_with`、`watch_shutdown_with`、`watch_shutdown_all_with`、`watch_reload_with` û `watch_control_with` `SignalWatch` vedigerînin. `watch_control_with` li gorî `ControlEvent` paşve-dengvedide; ev wekî vekirina `Control` bi awayekî hevdem û paşê şandina her bûyerê bi yek bi yek e. Dema `SignalWatch` tê hilweşandin, peywir tê veqetandin û guhdarkirin hîn jî çalak dimîne; herwiha dikare `cancel`、`abort` an `is_finished` bê gazîkirin da ku bi awayekî çalak were betalkirin û rewş were pirsîn.

### Pira kanalê

Piştî çalak kirina taybetmendiya `chan`, sînyal dikarin wekî herikîna asînkron a `hio_chan` bên şandin.

- `watch_to_chan` komela sînyalan vedike û her `SignalKind` dinivîse nav `MAsyncTx`-ê ku aliyê gazîker peyda dike.
- `watch_chan` `SignalKindChan` vedigerîne, ango `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`。
- `watch_control_chan` `ControlChan` vedigerîne, ango `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`。
- `watch_shutdown_close` û `watch_shutdown_all_close` di heman demê de desteya guhdarkirinê û desteya girtina kanalê vedigerînin, da ku dema rawestandinê aliyên paşîn agahdar bikin; radestkirina yekem, xeletiya paşîn, an jî betalkirin/rawestandina guhdarkirinê hemû girtinê belav dikin.

Piştî ku hemû aliyên wergir destên xwe berdadin an `SignalWatch::cancel`/`abort` gazî dikin, peywira şandinê di radestkirina din de bi dawî dibe.

### Xebar

`SignalError` çar cure rewşan ji hev cuda dike: `Io` xeletiyên bingehîn ên pergalê bi awayekî zelal vediguhezîne, `EmptySet` nîşan dide ku komela sînyalan vala ye, `Unsupported` nîşan dide ku paşîn sînyala daxwazkirî piştgirî nake, û `NoRuntime` nîşan dide ku têkiliya niha ketiye nav çarçoveya pêkanîna `hio_exec` ne; herwiha `From<SignalError> for io::Error` pêk tîne.

## Hûrguliyên nirxandina performansê

${ ./bench/detail.md }
