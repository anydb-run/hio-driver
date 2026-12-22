# hio_signal

Plurplatforma biblioteko de hio por la aŭskultado de procezaj signaloj, varma reŝargo kaj eleganta haltigo.

La malsamaj operaciumoj je la suba nivelo per `hio_trait::SignalDriver` ofertas unuigitan signalan interfacon. Sur ĉi tiu bazo, `hio_signal` kaŝas platformajn diferencojn kaj disponigas daŭrajn plurajn signalfluojn, unufojan asinkronan atendadon, unuigitan servokontrolfluon `Control`, senŝlosilajn reŝargajn kaj haltigajn flagojn trans ĉeloj, kaj per sinkronaj rimedoj protektitan aŭskultadon per revenvokoj.

Reŝarĝo kaj ĉesigo je la kontrakta nivelo estas du reciproke ekskluzivaj signalaj aroj: Unix uzas `SIGHUP` por reŝarĝo, kaj Windows uzas konsolan ferman eventon por ĉesigo. Gardist-procezoj do ne misinterpretas ferman fenestron kiel varmreŝarĝon, nek penden kiel ĉesigon.

Voki `watch_with`, `ShutdownFlag::watch` aŭ `ReloadFlag::watch` sinkrone kompletigas la OS-signalan traktoran registron antaŭ la reveno. Signalo kiu atingas tuj post la reveno ankaŭ estas metita en la prenil-ordon de la fono, do ĝi ne perdiĝos en la fenestra periodo antaŭ la unua disponigo de la asinkrona tasko.

## Rendimentaj testoj

${ ./bench.md }

## Ĉefaj ecoj

- Neniu platforma kondiĉa kompilado: kodo estas unuforme verkita kontraŭ `SignalDriver` kaj `SignalSet`; nur la eco `chan` (defaŭlte malŝaltita) regas la kanalan pontadon de `hio_chan`.
- Kontinua atendo ne perdas signalojn: `Signal` daŭre tenas la abonentajn signalojn dum sia vivociklo, kaj eventoj atingintaj en la interpaŝoj inter du `recv`-oj retpoveliĝos tuj en la sekva atendo.
- Unuigita kontrol-fluo: `Control` uzas unu `recv` por samtempe ricevi reŝarĝajn kaj ĉesigajn signalojn kaj ilin analizi laŭ signala kategorio al `ControlEvent`; kiam la sama signalo falas en ambaŭ arojn, ĝi traktiĝas kiel reŝarĝo.
- Inter-fada senŝlosa enketado: `ShutdownFlag` uzas unubitan atomian staton por registri ĉu ĉesigis kaj la specan `SignalKind`, dum `ReloadFlag` uzas monotone kreskantajn generaciojn por ke pluraj fadoj ĉiu havu kursoron por kontroli reŝarĝojn.
- Sinkrona protekto kontraŭ konkuraj statoj: la malfermo de la malantaŭa aŭskultado okazas antaŭ la kreado de taskoj; se la nuna ĉelo ne rulas la ekzekutilon `hio_exec`, la prilo tuj estas liberigita kaj `SignalError::NoRuntime` estas redonita.

## Dosierstrukturo

| Dosiero             | Inho                                                                                 |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paka nivela resumo kaj publikaj simboloj eksportitaj.                                 |
| `src/error.rs`      | Erara difino de `SignalError` kaj transformo al `io::Error`.                          |
| `src/signal.rs`     | Daŭra signal-fluo `Signal`, unufoja asinkrona atendo kaj unuigita kontrol-fluo `Control`. |
| `src/flag.rs`       | Ĉesiga flago `ShutdownFlag`, reŝarĝa generacio `ReloadFlag`, taska gardo `SignalWatch` kaj kallbacka aŭskultado. |
| `src/chan.rs`       | Kanala pontado sub la eco `chan`, kiu liveras signalojn kiel fluojn de `hio_chan`.                              |
| `examples/watch.rs` | Demstro pri unuigita kontrol-fluo, reŝarĝa generacia enketado kaj ĉesiga flago sur simulita fono. |

## Uzado kaj interfaco

```rust
//! Ruli unuigitan servan kontrol-fluon sur determinisma simulita fono: per unu [`Control`] prenilo distribui reŝarĝajn kaj ĉesigajn eventojn,
//! uzi [`ReloadFlag`] por inter-fade sekvi reŝarĝajn generaciojn, kaj [`ShutdownFlag`] por registri ĉesigajn signalojn.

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

/// Tempa limo por la enketanta fado atendi reŝarĝan signalon.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ambaŭ flagoj estas dividita atomia stato; laborfadoj povas uzi sendependajn kursorojn por enketi reŝarĝajn generaciojn, kaj la ekzekutero plu tenas
  // la aŭskultan prenilon; antaŭ la fada lanĉo legi la komencan generacion por eviti perdi la unuan reŝarĝon se fado komencas malfrue.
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

  // Unu kontrola prenilo samtempe traktas du signaltipojn: je reŝarĝo daŭri, je ĉesigo eliri.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // La signala registaro sinkrone kompletas antaŭ la unua await; signaloj atingintaj tuj post la reveno estas ordigitaj de la fono kaj ne perdiĝas.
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

  // Enmeti signalojn unu post la alia kaj movi la ekzekuteran inter la enmetoj, por ke ĉiu livero estu individue observata.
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

La demstro funkcias sur determinisma simulita fono kaj eldonas simile: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` estas la generacio observita de la enketanta fado; la duan reŝarĝon oni vidas nur post pli longa atendo, do ĝi povas esti `Some(1)` aŭ `Some(2)`.

## Interfaco

### Daŭra signal-fluo

`Signal<D>` provizas `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` kaj `close`.

- `open` strikte verifikas ke la aro ne estas vaka kaj ke ĉiuj signaloj estas subtenataj de la aktuala fono, alie ĝi revenas `SignalError::EmptySet` aŭ `SignalError::Unsupported` respektive.
- `open_supported` kalkulas la intersekcon inter la petita aro kaj la fona kapableco; se la intersekco estas vaka, ĝi revenas `SignalError::Unsupported`. `shutdown` korespondas al `SignalSet::TERM`, `shutdown_all` al `SignalSet::SHUTDOWN`, kaj `reload` al `SignalSet::RELOAD`.

### Unufoja asinkrona atendo

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` kaj `reload` armias la prenilon dum unuopa `await` kaj eldonas ĝin je reveno aŭ nuligo. `wait_any` strikte verifikas la enmetan arojn, dum la ceteraj praktikaj funkcioj aŭtomate filtradas al la subtenata subaro de la aktuala platformo.

### Unuigita serva kontrol-fluo

`Control<D>` kombinas reŝarĝan aro kaj ĉesigan aro en sama aŭskulta prenilo.

- `open` uzas la implicitan kombinaĵon: `SignalSet::SHUTDOWN` por ĉesigo, `SignalSet::RELOAD` por reŝarĝo.
- `with_set` akceptas du proprajn arojn; se la uniono estas vaka, ĝi revenas `SignalError::EmptySet`, kaj se la fono ne subtenas iun, ĝi revenas `SignalError::Unsupported`.
- `set` revenas la reale armigitan signalan aro.
- `recv` atendas la sekvantan eventon kaj revenas `ControlEvent::Reload` aŭ `ControlEvent::Shutdown(SignalKind)`. Kiam aroj havas intersekcon, tiu signalo traktiĝas kiel `Reload`; do propraj aroj devus resti nesimetrikaj, alie ĉesigaj signaloj malaltigus al reŝarĝo.
- `recv` prenas `&mut self`, do per la sama prilo ne eblas samtempe lanĉi du `await`-ojn; la kontrakto, laŭ kiu la pelanto registras nur unu vekilon, estas garantita de la tipa sistemo.
- `close` eldonas la aŭskultan prenilon.

### Inter-fada ĉesigo kaj reŝarĝa flagoj

`ShutdownFlag` disponigas `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, kaj la funkciojn `watch`, `watch_shutdown` kaj `watch_shutdown_all`, kiuj ligiĝas al la nuna ekzekutilo.

`ReloadFlag` estas monotona generacia kontilo kaj provizas `new`, `epoch`, `trigger`, `changed`, `watch` kaj `watch_set`. `changed(&mut seen)` ĝisdatigas la kursoron kaj revenas `true` kiam la generacio kreskas; pluraj fadoj kiuj ĉiu havas kursoron povas sendepende observi la saman reŝarĝon, multoblaj reŝarĝoj inter du enketadoj kunfandiĝas al unu observo, sed la generacia valoro ne perdiĝas.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` kaj `watch_control_with` redonas `SignalWatch`. `watch_control_with` revenvokas laŭ `ControlEvent` kaj egalas al sinkrona malfermo de `Control` kun posta antaŭenigo de ĉiu evento. Dum la detruo de `SignalWatch`, la tasko estas disigita sed la aŭskultado restas valida; oni ankaŭ povas voki `cancel`, `abort` aŭ `is_finished` por aktive nuligi la protekton kaj kontroli la staton.

### Kanala pontado

Post aktivigo de la eco `chan`, signaloj povas esti antaŭenigitaj kiel asinkronaj fluoj de `hio_chan`.

- `watch_to_chan` malfermas signalaron kaj skribas ĉiun `SignalKind` en la `MAsyncTx` provizitan de la alvokanto.
- `watch_chan` redonas `SignalKindChan`, nome `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` redonas `ControlChan`, nome `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` kaj `watch_shutdown_all_close` samtempe redonas la aŭskultadprilon kaj la kanalferman prilon, por informi la malsupran flankon dum haltigo; la unua livero, malantaŭa eraro aŭ nuligo/interrumpo de la aŭskultado ĉiuj elsendas fermon.

Post kiam ĉiuj ricevantoj estas liberigitaj aŭ kiam oni vokas `SignalWatch::cancel`/`abort`, la antaŭeniga tasko finiĝas ĉe la sekva livero.

### Eraroj

`SignalError` distingas kvar statotipojn: `Io` travideble antaŭenigas subajn sistemajn erarojn, `EmptySet` indikas malplenan signalaron, `Unsupported` indikas, ke la malantaŭa sistemo ne subtenas la petatan signalon, kaj `NoRuntime` indikas, ke la nuna ĉelo ne eniris la ekzekutan kuntekston de `hio_exec`; ĝi ankaŭ efektivigas `From<SignalError> for io::Error`.

## Detaloj de la rendimentaj testoj

${ ./bench/detail.md }
