# hio_signal

hio-bibliotek för plattformsoberoende processignaler, hot reload och elegant nedstängning.

På låg nivå tillhandahåller olika operativsystem ett enhetligt signalavtal via `hio_trait::SignalDriver`. Ovanpå detta döljer `hio_signal` plattformsskillnader och erbjuder bestående flersignalsströmmar, engångsasynkront väntande, enhetligt tjänstekontrollflöde `Control`, trådöverskridande låsfria flaggor för reload och nedstängning samt synkroniserade callback-lyssnare.

Omladdning och nedstängning är på avtalsnivå två disjunkta signaluppsättningar: Unix använder `SIGHUP` för omladdning, Windows använder konsolstängningshändelse för nedstängning. Demonprocesser misstolkar därför inte en fönsterstängning som varm omladdning, och ett avslutande som nedstängning.

Anrop av `watch_with`, `ShutdownFlag::watch` eller `ReloadFlag::watch` slutför registrering av operativsystemets signalhanterare synkront innan retur. En signal som anländer omedelbart efter retur köas av backenden i handtaget och tappas inte under fönstret före asynkron uppgifts schemaläggning.

## Prestandautvärdering

${ ./bench.md }

## Huvuddrag

- Ingen plattformsvillkorad kompilering: All kod skrivs enhetligt mot `SignalDriver` och `SignalSet`. Endast funktionen `chan` (inaktiverad som standard) styr kanalbryggan `hio_chan`.
- Kontinuerligt väntande tappar inga signaler: `Signal` latching prenumererade signaler under hela sin livscykeln, händelser som anländer mellan två `recv`-anrop returneras omedelbart vid nästa väntande.
- Enhetligt kontrollflöde: `Control` tar emot omladdnings- och nedstängningssignaler samtidigt vid ett enda `recv`-anrop och tolkar dem som `ControlEvent` efter signaltyp; om en signal tillhör båda uppsättningarna behandlas den som omladdning.
- Låsfri polling mellan trådar: `ShutdownFlag` använder en bytes atomär status för att spara om nedstängning skett och vilken `SignalKind`, medan `ReloadFlag` använder en monotont ökande generation så att flera trådar var och en kan underhålla en pekare för att kontrollera omladdning.
- Synkroniserat armning skyddar mot tillståndstävlingar: Backend-lyssnaren aktiveras före uppgiftsskapandet. Om den aktuella tråden inte kör `hio_exec`-exekutorn, frigörs handtaget omedelbart och `SignalError::NoRuntime` returneras.

## Filsstruktur

| Fil                 | Innehåll                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paketnivåöversikt och export av publika symboler.                                   |
| `src/error.rs`      | `SignalError`-felsdefinition och konvertering till `io::Error`.                     |
| `src/signal.rs`     | Bestående signalström `Signal`, enskild asynkron väntning och enhetligt kontrollflöde `Control`. |
| `src/flag.rs`       | Nedstängningsflagga `ShutdownFlag`, omladdningsgeneration `ReloadFlag`, uppgiftsskydd `SignalWatch` och kallbackövervakning. |
| `src/chan.rs`       | Kanalbrygga under funktionen `chan` som levererar signaler som `hio_chan`-strömmar.                              |
| `examples/watch.rs` | Demonstration av enhetligt kontrollflöde, omladdningsgeneration-polling och nedstängningsflagga på en simulerad backend. |

## Användning och gränssnitt

```rust
//! Kör enhetligt tjänstekontrollflöde på en deterministisk simulerad backend: distribuera omladdnings- och nedstängningshändelser via ett enskilt [`Control`]-handtag,
//! spåra omladdningsgeneration mellan trådar med [`ReloadFlag`], registrera nedstängningssignaler med [`ShutdownFlag`].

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

/// Övre gräns för timeout när pollningstråden väntar på omladdningssignal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Båda flaggorna är delad atomär status; arbetstrådar kan polla omladdningsgeneration med oberoende pekare medan exekveraren fortan håller
  // övervakningshandtaget. Läs initial generation innan tråden startas för att undvika att missa första omladdning vid sen start.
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

  // Ett enskilt kontrollhandtag hanterar båda signaltyperna: vid omladdning fortsätter körningen, vid nedstängning avslutas.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signalregistrering slutförs synkront före första await; signaler som anländer omedelbart efter retur köas av backenden och tappas inte.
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

  // Injicera signaler en och en och driv exekveraren mellan injektionerna så att varje leverans observeras separat.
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

Demonstrationen körs på en deterministisk simulerad backend med utdata av typen `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` är generationen som pollningstråden observerar; den andra omladdningen syns först efter längre väntan och kan därför vara `Some(1)` eller `Some(2)`.

## Gränssnitt

### Bestående signalström

`Signal<D>` tillhandahåller `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` och `close`.

- `open` validerar strikt att uppsättningen inte är tom och att alla signaler stöds av nuvarande backend, annars returneras `SignalError::EmptySet` respektive `SignalError::Unsupported`.
- `open_supported` beräknar snittet mellan begärd uppsättning och backends kapacitet; om snittet är tomt returneras `SignalError::Unsupported`. `shutdown` motsvarar `SignalSet::TERM`, `shutdown_all` motsvarar `SignalSet::SHUTDOWN`, `reload` motsvarar `SignalSet::RELOAD`.

### Enskild asynkron väntning

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` och `reload` aktiverar handtaget under en enskild `await` och släpper det vid retur eller avbrott. `wait_any` validerar ingångsuppsättningen strikt; övriga bekvämfunktioner filtrerar automatiskt till den delmängd som stöds av aktuell plattform.

### Enhetligt tjänstekontrollflöde

`Control<D>` slår ihop en omladdningsuppsättning och en nedstängningsuppsättning i samma övervakningshandtag.

- `open` använder defaultkombinationen: `SignalSet::SHUTDOWN` för nedstängning, `SignalSet::RELOAD` för omladdning.
- `with_set` accepterar anpassade uppsättningar; om unionen är tom returneras `SignalError::EmptySet`, om backenden inte stöder någon returneras `SignalError::Unsupported`.
- `set` returnerar den faktiskt aktiverade signaluppsättningen.
- `recv` väntar på nästa händelse och returnerar `ControlEvent::Reload` eller `ControlEvent::Shutdown(SignalKind)`. Om uppsättningarna har snitt behandlas signalen som `Reload`; anpassade uppsättningar bör därför vara disjunkta, annars nedgraderas nedstängningssignaler till omladdning.
- `recv` tar `&mut self`, vilket förhindrar att två `await`-anrop startas samtidigt med samma handtag. Typsystemet garanterar att drivrutinen endast registrerar en väckare.
- `close` släpper övervakningshandtaget.

### Nedstängnings- och omladdningsflaggor mellan trådar

`ShutdownFlag` erbjuder `new`, `hit`, `kind`, `set`, `set_kind`, `reset` samt `watch`, `watch_shutdown` och `watch_shutdown_all` som binder till den aktuella exekutorn.

`ReloadFlag` är en monotont ökande generationsräknare som tillhandahåller `new`, `epoch`, `trigger`, `changed`, `watch` och `watch_set`. `changed(&mut seen)` uppdaterar pekaren och returnerar `true` när generationen avancerar; flera trådar kan var och en hålla en pekare för att oberoende observera samma omladdning – flera omladdningar som anländer mellan två pollningar slås samman till en observation, men generationsvärdet tappas aldrig.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` och `watch_control_with` returnerar `SignalWatch`. `watch_control_with` anropar en callback enligt `ControlEvent` och motsvarar att synkront aktivera `Control` och vidarebefordra varje händelse. När en `SignalWatch` destrueras separeras uppgiften medan lyssnaren förblir aktiv. Man kan även anropa `cancel`, `abort` eller `is_finished` för att aktivt avbryta skyddet eller kontrollera status.

### Kanalbrygga

När funktionen `chan` aktiveras kan signaler vidarebefordras som asynkrona `hio_chan`-strömmar.

- `watch_to_chan` aktiverar en signalsamling och skriver varje `SignalKind` till den `MAsyncTx` som anroparen tillhandahåller.
- `watch_chan` returnerar `SignalKindChan`, det vill säga `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` returnerar `ControlChan`, det vill säga `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` och `watch_shutdown_all_close` returnerar både ett lyssnarhandtag och ett kanalstängningshandtag, vilket används för att meddela nedströmskomponenter vid nedstängning. Den första leveransen, ett backend-fel eller avbrytning/avslutning av lyssnaren sänder ett stängningsmeddelande.

När alla mottagare har frigjorts eller anropat `SignalWatch::cancel`/`abort` avslutas vidarebefordringsuppgiften vid nästa leverans.

### Fel

`SignalError` skiljer på fyra tillstånd: `Io` vidarebefordrar transparent systemfel från underliggande lager, `EmptySet` indikerar en tom signalsamling, `Unsupported` indikerar att backenden inte stöder den begärda signalen, och `NoRuntime` indikerar att den aktuella tråden inte befinner sig i `hio_exec`-exekveringskontext. Dessutom implementeras `From<SignalError> for io::Error`.

## Detaljerad prestandautvärdering

${ ./bench/detail.md }
