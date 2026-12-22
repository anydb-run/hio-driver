# hio_signal

hio platvormideülene protsessisignaalide jälgimise, kuumlaadimise ja elegantse väljalülitamise teek.

Alamtasandi erinevad operatsioonisüsteemid pakuvad `hio_trait::SignalDriver` kaudu ühtset signaalilepingut. Sellel alusel varjab `hio_signal` platvormierinevused ja pakub püsivaid mitme signaali voogu, ühekordset asünkroonset ootust, ühtset teenusejuhtimisvoolu `Control`, protsessidevahelisi lukustusvabu kuumlaadimis- ja väljalülitusmärgist ning sünkroonselt kaitstud tagasisidekuulajaid.

Kuumlaadimine ja väljalülitus on kokkulepetahel kaks üksteisest eraldatut signaalihulka: Unix kasutab kuumlaadimiseks `SIGHUP`i ja Windows kasutab väljalülituseks konsooli sulgemissündmust. Daemon ei tõlgenda aken sulgemist kuumlaadimiseks ega katkestamist väljalülituseks.

`watch_with`i, `ShutdownFlag::watch`i või `ReloadFlag::watch`i kutsumine lõpetab operatsioonisüsteemi signaali töötlemise registreerimise sünkroonselt tagastamise eel. Kui signaal saabub kohe peale tagastamist, paigutab backend selle käsitluse järjekorda, et see ei kaotsi asünkronse ülesande esimese planeerimise eelneva akenjagu.

## Tootlikkuse hindamine

${ ./bench.md }

## Põhiomadused

- Puudub platvormitingimuslik kompilatsioon: kood kirjutatakse ühtselt `SignalDriver` ja `SignalSet` suhtes; ainult `chan` funktsionaalsus (vaikimisi keelatud) kontrollib `hio_chan` kanalisildu.
- Jätkuva ootuse korral ei kaota signaale: `Signal` lukustab eluaja jooksul pidevalt tellitud signaale; sündmused, mis saabuvad kahe `recv` vaheajal, tagastatakse järgmisel ootel koheselt.
- Ühtne teenusejuhtimise voog: `Control` vastab ühe `recv` käiguga nii kuumlaadimise kui väljalülituse signaale ja tõlgendab need signaali klassi järgi `ControlEvent`iks; kui sama signaal kuulub mõlemasse hulka, käsitatakse see kuumlaadimisena.
- Lõimeline lukustuseta pollimine: `ShutdownFlag` salvestab ühe baidi aatommse seisundiga, kas väljalülitus on toimumas ja konkreetne `SignalKind`; `ReloadFlag` kasutab monotoonset kasvavat põlvkonda, et mitmed lõimed saaksid iga oma kursoriga iseseisvalt kontrollida kuumlaadimist.
- Sünkroonne kaitse võistlustingimuste vastu: tagapõhja kuulamine aktiveeritakse enne ülesannete loomist; kui praeguses lõigis ei töötle `hio_exec` täitjat, vabastatakse viide kohe ja tagastatakse `SignalError::NoRuntime`.

## Failide struktuur

| Fail                 | Sisaldus                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paki tasandi ülevaade ja avalike sümbolede eksport.                              |
| `src/error.rs`      | `SignalError` vea definitsioon ja `io::Error`i konversioon.                      |
| `src/signal.rs`     | Püsiv signaalivoog `Signal`, ühekordne asünkroonne ootus ja ühtne juhtimise voog `Control`. |
| `src/flag.rs`       | Väljalülitusmärk `ShutdownFlag`, kuumlaadimise põlvkond `ReloadFlag`, ülesande valvur `SignalWatch` ja tagasisidetakistuse jälgimine. |
| `src/chan.rs`       | `chan` funktsionaalsuse all olev kanalisild, mis edastab signaalid `hio_chan` voona.                              |
| `examples/watch.rs` | Näide ühtse juhtimise voo, kuumlaadimise põlvkonna pollimise ja väljalülitusmärgi käitamisest sümuleerivas backendis. |

## Kasutamine ja liides

```rust
//! Käita ühtne teenusejuhtimise voog deterministlikus sümuleerivas backendis: ühe [`Control`] käsitluse abil edastada kuumlaadimise ja väljalülituse sündmused,
//! [`ReloadFlag`]ga jälgida kuumlaadimise põlvkonda lõimede vahel ja [`ShutdownFlag`]ga salvestada väljalülituse signaale.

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

/// Pollimise lõimi ootusaeg kuumlaadimise signaalile, ülemine piir.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Mõlemad märgid on jagatud aatommne seisund; töölämed saavad iseseisva kursoriga pollida kuumlaadimise põlvkonda,
  // ekssekutor hoiab jälgimise käsitlust; loe algpõlvkond enne lõimi käivitamist, et hilisema käivitusega ei kaotaks esimest kuumlaadimist.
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

  // Üks kontrollikäsitlus käsitseb korraga kahte signaalitüüpi: kuumlaadimisel jätkatakse tööd, väljalülitusel väljatakse.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signaalide registreerimine lõpetatakse sünkroonselt enne esimest `await`i; kohe tagastamise järel saabuv signaal paigutatakse backendis järjekorda, et see ei kaotsi.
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

  // Sisesta signaalid ükshaaval ja käivita ekssekutori kaks sisselülitust vahepeal, et iga edastus saaks eraldi jälgida.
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

Näide käitub deterministlikus sümuleerivas backendis, väljund on kujul `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` on pollimise lõimi poolt nähtud põlvkond; teist kuumlaadimist nähakse alles pikema ootuse järel, seega võib see olla `Some(1)` või `Some(2)`.

## Liides

### Püsiv signaalivoog

`Signal<D>` pakub `open`i, `open_supported`i, `ctrl_c`i, `shutdown`i, `shutdown_all`i, `reload`i, `set`i, `recv`i ja `close`i.

- `open` kontrollib rangelt, et hulk pole tühi ja kõik signaalid toetab praegune backend; muidu tagastatakse vastavalt `SignalError::EmptySet` või `SignalError::Unsupported`.
- `open_supported` leab taotatud hulga ja backendi võimaluste lõike; kui lõige on tühi, tagastatakse `SignalError::Unsupported`; `shutdown` vastab `SignalSet::TERM`ile, `shutdown_all` vastab `SignalSet::SHUTDOWN`ile ja `reload` vastab `SignalSet::RELOAD`ile.

### Ühekordne asünkroonne ootus

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ja `reload` süstitavad käsitluse ühe `await`i vältel ning vabastavad selle tagastamisel või tühistamisel. `wait_any` kontrollib sisendhulka rangelt; ülejäänud mugavusfunktsioonid filtreerivad automaatselt praeguse platvormi toetatud alamhulga.

### Ühtne teenusejuhtimise voog

`Control<D>` ühendab ühe kuumlaadimise hulga ja ühe väljalülituse hulga sama jälgimiskäsitlusse.

- `open` kasutab vaikekombinatsiooni: `SignalSet::SHUTDOWN` väljalülituseks ja `SignalSet::RELOAD` kuumlaadimiseks.
- `with_set` aktsepteerib kaks kohandatud hulka; kui liit on tühi, tagastatakse `SignalError::EmptySet`; kui backend ei toeta ühtegi, tagastatakse `SignalError::Unsupported`.
- `set` tagastab tegelikult süstitud signaalihulga.
- `recv` ootab järgmist sündmust ja tagastab `ControlEvent::Reload`i või `ControlEvent::Shutdown(SignalKind)`i. Kui hulkal on lõike, käsitatakse see signaal `Reload`ina; seetõttu peaksid kohandatud hulgad jääma mittesilmis, muidu demergeritakse väljalülitus signaal kuumlaadimiseks.
- `recv` võtab `&mut self`, mistõttu ei saa sama viitega korraga algatada kahte await'i; draiver registreerib ainult ühe äratuse — selle lepingu tagab tüübisüsteem.
- `close` vabastab jälgimise käsitluse.

### Lõimeline väljalülitus ja kuumlaadimise märgid

`ShutdownFlag` pakub funktsioone `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ning praeguse täitjaga seotud `watch`, `watch_shutdown` ja `watch_shutdown_all`.

`ReloadFlag` on monotoonne põlvkondade loendur, mis pakub `new`i, `epoch`i, `trigger`i, `changed`i, `watch`i ja `watch_set`i. `changed(&mut seen)` uuendab kursori põlvkonna edasiminekul ja tagastab `true`i; mitmed lõimed, millest igaühele on oma kursor, saavad iseseisvalt jälgida sama kuumlaadimist – kaks pollimist vahele saabunud kordne kuumlaadimine liidetakse üheks vaatluseks, kuid põlvkonna väärtus ei kaotsi.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ja `watch_control_with` tagastavad `SignalWatch`. `watch_control_with` kutsub tagasi vastavalt `ControlEvent`-ile, mis on samaväärne `Control`-i sünkroonse avamise ja sündmuste ükshaaval edastamisega. `SignalWatch` destruktor eraldab ülesande, jättes kuulamise kehtivaks; kuulamisest võib loobuda ka `cancel` või `abort` abil ning olekut saab kontrollida `is_finished` kaudu.

### Kanalisild

Pärast `chan` funktsionaalsuse lubamist saab signaale edastada `hio_chan` asünkroosse voona.

- `watch_to_chan` avab signaalide kogumi ja kirjutab iga `SignalKind` väljakutsuja pakutud `MAsyncTx`-i.
- `watch_chan` tagastab `SignalKindChan`, st `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` tagastab `ControlChan`, st `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` ja `watch_shutdown_all_close` tagastavad korraga nii kuulamisviite kui ka kanali sulgemisviite, et teavitada allavoolu väljalülitamisest; esimese signaali edastamine, tagapõhja viga või kuulamise tühistamine/katkestamine levitavad sulgemissündmuse.

Pärast seda, kui kõik vastuvõtjad on vabastatud või kutsuvad välja `SignalWatch::cancel`/`abort`, lõpetatakse edastusülesanne järgmise signaali edastamisel.

### Vead

`SignalError` eristab nelja olekut: `Io` edastab läbipaistvalt alamtasandi süsteemivead, `EmptySet` tähistab tühja signaalide kogumit, `Unsupported` tähistab, et tagapõhi ei toeta soovitud signaali, ning `NoRuntime` tähistab, et praegune lõik ei asu `hio_exec` täitmiskontekstis; rakendatud on ka `From<SignalError> for io::Error`.

## Tootlikkuse hindamise üksikasjad

${ ./bench/detail.md }
