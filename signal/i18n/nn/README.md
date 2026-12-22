# hio_signal

hio-bibliotek for plattformuavhengig overvaking av prosessignal, varm gjeninnlasting og elegant nedstenging.

På lågt nivå tilbyr ulike operativsystem gjennom `hio_trait::SignalDriver` ein uniform signalavtale. Ovanpå dette skjuler `hio_signal` plattformsskilnader og tilbyr varige fleirsignalstraumar, einkongs asynkront vending, ein uniform tenestekontrollflyt `Control`, låsfrie gjeninnlastings- og nedstengingsflagg på tvers av trådar, samt synkront forsterka tilbakekallsovervaking.

Omlasting og stopp er på avtalenivå to gjensidig eksklusive signalmengder: Unix brukar `SIGHUP` for omlasting, Windows brukar konsollstengingshendelser for stopp. Daemonen mistolkar difor ikkje ein stengjande vindu som varm omlasting, og mistolkar heller ikkje ein henging som stopp.

Å kalle `watch_with`, `ShutdownFlag::watch` eller `ReloadFlag::watch` gjer at registreringa av operativsystemets signalhandtering vert fullført synkront før returneringa. Dersom eit signal kjem straks etter returneringa, køer det backenden inn i handtakskøa, og vert ikkje tapt i vinduet før den fyrste asynkrone oppgåva vert skedulert.

## Prestasjonstesting

${ ./bench.md }

## Kjernefunksjonar

- Plattformuavhengig vilkårskompilering: Koden skrivast uniformt mot `SignalDriver` og `SignalSet`; berre `chan`-funksjonen (avskrudd som standard) styrer kanalbroa i `hio_chan`.
- Vedvarande venting utan signaltap: `Signal` holder låst alle abonerte signaler over levetida, og hendelser som kjem mellom to `recv`-kall, vert umiddelbart returnerte ved neste venting.
- Samansette kontrollstrøym: `Control` mottar omlastings- og stoppsignaler samtidig med eitt `recv`-kall og tolkar dei som `ControlEvent` basert på signaltype; når eit signal fell i begge mengdene, vert det handtert som omlasting.
- Låsfri polling over trådar: `ShutdownFlag` brukar ein éinbyte atomar tilstand for å registrera om stopp har skjedd og kva spesifikk `SignalKind`, medan `ReloadFlag` brukar ein monotont aukande epoch som let fleire trådar kvar ha eiga cursor for å sjekka omlasting.
- Synkront forsterka vern mot rasevilkår: Backend-overvakinga startar før oppgåver blir oppretta. Dersom den noverande tråden ikkje køyrer `hio_exec`-eksekutoren, blir handtaket straks frigjeve og `SignalError::NoRuntime` blir returnert.

## Filstruktur

| Fil                  | Innhald                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkeoversikt og eksportering av opne symbol.                                       |
| `src/error.rs`      | `SignalError`-feilsdefinisjon og konvertering til `io::Error`.                      |
| `src/signal.rs`     | Vedvarande signalstrøm `Signal`, engangs asynkron venting og samansette kontrollstrøym `Control`. |
| `src/flag.rs`       | Stoppflagg `ShutdownFlag`, omlastingsepoch `ReloadFlag`, oppgåvervakt `SignalWatch` og kallasbakover-overvaking. |
| `src/chan.rs`       | Kanalbro under `chan`-funksjonen, som leverer signal som `hio_chan`-straumar.                              |
| `examples/watch.rs` | Demonstrasjon som køyrer samansette kontrollstrøym, omlastingsepoch-polling og stoppflagg på ein simulert backend. |

## Bruk og grensesnitt

```rust
//! Kjør samansette tenestekontrollstrøym på ein deterministisk simulert backend: bruk éin [`Control`] for å distribuera omlastings- og stopphendelser,
//! bruk [`ReloadFlag`] for å spora omlastingsepochar over trådar, og [`ShutdownFlag`] for å registrera stoppsignal.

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

/// Tidsgrense for at poll-tråden ventar på omlastingssignal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Begge flagga er delte atomare tilstandar; arbeidstrådar kan polla omlastingsepochar med eigne cursorar medan kjernaren held på
  // lyttinghandtakinga; les start-epochen før tråden vert starta, slik at den fyrste omlastinga ikkje vert overhuga ved seint start av tråden.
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

  // Éin kontrollhandtaking handterer begge signaltypane samtidig: ved omlasting held kjernaren på å køra, ved stopp kjem han ut.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signalregistreringa vert fullført synkront før fyrste await; signaler som kjem umiddelbart etter returneringa vert kød av backenden og tapast ikkje.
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

  // Injiser signal eitt og eit og køyr kjernaren mellom injectionane, slik at kvart levering vert observert einskild.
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

Demonstrasjonen køyrast på ein deterministisk simulert backend, med utdat av forma `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` er epochen som poll-tråden observerte; dersom ein ventar lenger, kan ein sjå den andre omlastinga, og han kan vere `Some(1)` eller `Some(2)`.

## Grensesnitt

### Vedvarande signalstrøm

`Signal<D>` gir `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` og `close`.

- `open` validerer strengt at mengda ikkje er tom og at alle signaler støttast av den gjeldande backenden; elles vert `SignalError::EmptySet` eller `SignalError::Unsupported` returnert.
- `open_supported` tek snittet av den forsaura mengda og backendevskapene; dersom snittet er tomt, vert `SignalError::Unsupported` returnert. `shutdown` svarer til `SignalSet::TERM`, `shutdown_all` svarer til `SignalSet::SHUTDOWN`, og `reload` svarer til `SignalSet::RELOAD`.

### Engangs asynkron venting

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` og `reload` armer handtakinga i løpet av éin `await` og slappar han ved returnering eller avbrott. `wait_any` validerer strengt inngangsmengda, medan dei andre letjefunksjonane automatisk filtrerer til delmengda som den gjeldande plattformen støttar.

### Samansette tenestekontrollstrøym

`Control<D>` samlar éin omlastingssignal-mengd og éin stoppssignal-mengd i same lyttinghandtaking.

- `open` brukar standardkombinasjonen: `SignalSet::SHUTDOWN` for stopp og `SignalSet::RELOAD` for omlasting.
- `with_set` accepterer to egendefinerte mengder; dersom unionen er tom, vert `SignalError::EmptySet` returnert, og dersom backenden ikkje støttar nokre av dei, vert `SignalError::Unsupported` returnert.
- `set` returnerer den faktiske armera signalmengda.
- `recv` ventar på neste hendelse og returnerer `ControlEvent::Reload` eller `ControlEvent::Shutdown(SignalKind)`. Når mengdene har snitt, vert signalet handtert som `Reload`, difor bør egendefinerte mengder vera disjunkte, elles vert stoppsignal nedgradert til omlasting.
- `recv` tek `&mut self`, så same handtak kan ikkje starte to `await`-kall samstundes. Avtalen om at drivaren berre registrerer éin vekkjar blir sikra av typesystemet.
- `close` slappar lyttinghandtakinga.

### Trådtverrgåande stopp- og omlastingsflagg

`ShutdownFlag` tilbyr `new`, `hit`, `kind`, `set`, `set_kind`, `reset` og dei knyttede funksjonane `watch`, `watch_shutdown` og `watch_shutdown_all`, som bind seg til den noverande eksekutoren.

`ReloadFlag` er ein monotont aukande epoch-teljard og gir `new`, `epoch`, `trigger`, `changed`, `watch` og `watch_set`. `changed(&mut seen)` oppdaterer visa og returnerer `true` når epochen aukar; fleire trådar kan kvar halda eiga cursor og uavhengig observera same omlasting, fleire omlastingar som kjem mellom to polling-økter vert samla til éin observasjon, men epochverdien vert ikkje tapt.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` og `watch_control_with` returnerer `SignalWatch`. `watch_control_with` kallar tilbake etter `ControlEvent` og svarar til å aktivere `Control` synkront og videresende hendingane éin etter éin. Når `SignalWatch` blir destruert, blir oppgåva skild frå overvakinga, som held fram med å vere gyldig. Ein kan òg kalle `cancel`, `abort` eller `is_finished` for aktivt å fjerne overvakinga og undersøkje status.

### Kanalbro

Når `chan`-funksjonen er aktivert, kan signal videresendast som asynkrone `hio_chan`-straumar.

- `watch_to_chan` opnar ein signalmengd og skriv kvar `SignalKind` inn i `MAsyncTx` som kallaren tilbyr.
- `watch_chan` returnerer `SignalKindChan`, det vil seie `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` returnerer `ControlChan`, det vil seie `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` og `watch_shutdown_all_close` returnerer både overvakingshandtaket og kanalstengingshandtaket, slik at nedstraumledd kan informerast ved nedstenging. Den første leveringa, ein feil i backenden eller avbrot/avslutting av overvakinga sender alle ei stengingsmelding.

Når alle mottakarar er frigjevne eller kallar `SignalWatch::cancel`/`abort`, blir videresendinga avslutta ved neste levering.

### Feil

`SignalError` skil mellom fire tilstandar: `Io` videresender systemfeil frå lågt nivå transparent, `EmptySet` tyder ei tom signalmengd, `Unsupported` tyder at backenden ikkje støttar det ønskjelege signalet, og `NoRuntime` tyder at den noverande tråden ikkje er i `hio_exec`-eksekusjonskonteksten. Typen implementerer òg `From<SignalError> for io::Error`.

## Detaljert prestasjonstesting

${ ./bench/detail.md }
