# hio_signal

hio: platformno neovisna biblioteka za praćenje signala procesa, vruće ponovno učitavanje i elegantno gašenje.

Na nižoj razini različiti operativni sustavi putem `hio_trait::SignalDriver` pružaju jedinstveni ugovor o signalima. Na temelju toga `hio_signal` skriva platformne razlike te nudi trajne višesignalne tokove, jednokratno asinkrono čekanje, jedinstven tijek upravljanja uslugom `Control`, bezbrave zastavice za ponovno učitavanje i gašenje između niti te sinhrono zaštićeno praćenje povratnih poziva.

Ponovno učitavanje i gašenje na razini sporazuma predstavljaju dva uzajamno isključiva skupa signala: Unix koristi `SIGHUP` za ponovno učitavanje, dok Windows koristi događaj zatvaranja konzole za gašenje. Daemon stoga neće pogrešno protumačiti zatvaranje prozora kao toplo ponovno učitavanje, niti prekid veze kao gašenje.

Poziv `watch_with`, `ShutdownFlag::watch` ili `ReloadFlag::watch` sinhroni završava registraciju obrađivača signala operativnog sistema prije povratka. Ako signal stigne odmah nakon povratka, pozadinski sistem će ga smestiti u red za obradu, te neće biti izgubljen u vremenskom prozoru prije prvog raspoređivanja asinhronih zadataka.

## Procjena performansi

${ ./bench.md }

## Ključne značajke

- Bez platformnog uvjetnog prevođenja: kod se ujednačeno piše za `SignalDriver` i `SignalSet`, a samo značajka `chan` (zadano isključena) upravlja mostovanjem kanala `hio_chan`.
- Kontinualno čekanje bez gubitka signala: `Signal` tokom svog životnog ciklusa kontinuirano lačuje pretplaćene signale, a događaji koji stignu u razmaku između dva `recv` poziva će se odmah vratiti prilikom sledećeg čekanja.
- Ujednačeni tok kontrole: `Control` putem jednog `recv` poziva istovremeno prima signale za ponovno učitavanje i gašenje, te ih razlaže u `ControlEvent` prema kategoriji signala; ako se isti signal nađe u oba skupa, obrađuje se kao ponovno učitavanje.
- Lock-free upit između niti: `ShutdownFlag` koristi jednobajtno atomsko stanje za bilježenje da li je došlo do gašenja i konkretni `SignalKind`, dok `ReloadFlag` koristi monotoni rastuću generaciju kako bi više niti moglo zadržavati vlastite pokazivače za provjeru ponovnog učitavanja.
- Sinhrono zaštićeno sprječavanje utrke: praćenje pozadinskog sustava pokreće se prije izvođenja zadataka; ako trenutačna nit ne izvršava izvršavač `hio_exec`, ručka se odmah oslobađa i vraća se `SignalError::NoRuntime`.

## Raspored datoteka

| Datoteka            | Sadržaj                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pregled na nivou paketa i izvoz javnih simbola.                                     |
| `src/error.rs`      | Definicija grešaka `SignalError` i konverzija u `io::Error`.                         |
| `src/signal.rs`     | Trajni tok signala `Signal`, jednokratno asinhrono čekanje i ujednačeni tok kontrole `Control`. |
| `src/flag.rs`       | Zastavica gašenja `ShutdownFlag`, generacija ponovnog učitavanja `ReloadFlag`, čuvar zadatka `SignalWatch` i praćenje pozivima povratne funkcije. |
| `src/chan.rs`       | Mostovanje kanala uz značajku `chan`, kojim se signali dostavljaju kao tokovi `hio_chan`.                              |
| `examples/watch.rs` | Demonstracija pokretanja ujednačenog toka kontrole, upita generacije ponovnog učitavanja i zastavica gašenja na simuliranom pozadinskom sistemu. |

## Korištenje i interfejsi

```rust
//! Pokretanje ujednačenog toka kontrole usluge na determinističkom simuliranom pozadinskom sistemu: prosleđivanje događaja ponovnog učitavanja i gašenja putem pojedinačnog rukavica [`Control`],
//! Praćenje generacije ponovnog učitavanja među niti putem [`ReloadFlag`] i evidentiranje signala gašenja putem [`ShutdownFlag`].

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

/// Maksimalni vremenski limit za čekanje signala ponovnog učitavanja za niti koja ih upituje.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obe zastavice su zajednička atomarna stanja, radne niti mogu upitati generaciju ponovnog učitavanja koristeći zasebne pokazivače, a executor nastavlja da drži
  // rukavicu za nadgledanje; prije pokretanja niti prvo pročitajte početnu generaciju kako biste izbjegli propuštanje prvog ponovnog učitavanja pri kasnom pokretanju niti.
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

  // Pojedinačni rukavica kontrole istovremeno obrađuje obe kategorije signala: nastavlja sa radom ako primi signal ponovnog učitavanja, a izlazi ako primi signal gašenja.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registracija signala je sinhroni završena prije prvog `await` poziva, a signali koji stignu odmah nakon povratka će biti poređani u red od strane pozadinskog sistema te neće biti izgubljeni.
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

  // Ubacivanje signala pojedinačno i upravljanje executorom između dva ubacivanja kako bi se osiguralo da je svako dostavljanje nadgledano pojedinačno.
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

Demonstracija se izvršava na determinističkom simuliranom pozadinskom sistemu, a izlaz izgleda kao `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` predstavlja generaciju koju je nit za upit uočila; da bi se uočilo drugo ponovno učitavanje, potrebno je čekati duže, pa može biti `Some(1)` ili `Some(2)`.

## Interfejsi

### Trajni tok signala

`Signal<D>` nudi `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` i `close`.

- `open` strogo provjerava da skup nije prazan i da su svi signali podržani od strane aktuelnog pozadinskog sistema, u suprotnom vraća `SignalError::EmptySet` ili `SignalError::Unsupported`.
- `open_supported` izračunava presjek između zahtevanog skupa i mogućnosti pozadinskog sistema, a vraća `SignalError::Unsupported` ako je presjek prazan; `shutdown` odgovara `SignalSet::TERM`, `shutdown_all` odgovara `SignalSet::SHUTDOWN`, a `reload` odgovara `SignalSet::RELOAD`.

### Jednokratno asinhrono čekanje

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` i `reload` aktiviraju rukavicu tijekom jednog `await` poziva i oslobađaju je pri povratku ili prekidu. `wait_any` strogo provjerava ulazni skup, dok ostali pomoćne funkcije automatski filtriraju podskup podržan na aktuelnoj platformi.

### Ujednačeni tok kontrole usluge

`Control<D>` spaja skup za ponovno učitavanje i skup za gašenje u jednu rukavicu za nadgledanje.

- `open` koristi podrazumijevanu kombinaciju: `SignalSet::SHUTDOWN` za gašenje, `SignalSet::RELOAD` za ponovno učitavanje.
- `with_set` prihvata dva korisnički zadana skupa; vraća `SignalError::EmptySet` ako je unija prazna, te `SignalError::Unsupported` ako pozadinski sistem ne podržava niti jedan.
- `set` vraća stvarno aktivirani skup signala.
- `recv` čeka sljedeći događaj, vraća `ControlEvent::Reload` ili `ControlEvent::Shutdown(SignalKind)`. Ako skupovi imaju presjek, taj signal se obrađuje kao `Reload`, stoga bi korisnički zadani skupovi trebali biti razdvojeni, inače će signal gašenja biti degradiran u ponovno učitavanje.
- `recv` prima `&mut self`, pa se s istom ručkom ne mogu istodobno pokrenuti dva `await`; ugovor o tome da upravljač registrira samo jedan mehanizam buđenja jamči sustav tipova.
- `close` oslobađa rukavicu za nadgledanje.

### Zastavice za gašenje i ponovno učitavanje među niti

`ShutdownFlag` pruža `new`, `hit`, `kind`, `set`, `set_kind`, `reset` te vezanje na trenutačni izvršavač putem `watch`, `watch_shutdown` i `watch_shutdown_all`.

`ReloadFlag` je monotoni brojač generacija koji nudi `new`, `epoch`, `trigger`, `changed`, `watch` i `watch_set`. `changed(&mut seen)` ažurira pokazivač kada generacija napreduje i vraća `true`; više niti mogu zadržati zasebne pokazivače kako bi samostalno nadgledale isto ponovno učitavanje, višestruka ponovna učitavanja koja stignu između dva upita će se objediniti u jedno uočavanje, ali vrijednost generacije neće biti izgubljena.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` i `watch_control_with` vraćaju `SignalWatch`. `watch_control_with` poziva povratni poziv prema `ControlEvent`, što je ekvivalentno sinhronom otvaranju `Control` i zatim proslijeđivanju svakog događaja. Pri uništavanju `SignalWatch` zadatak se odvaja, a praćenje ostaje aktivno; mogu se i pozvati `cancel`, `abort` ili `is_finished` radi aktivnog povlačenja zaštite i provjere stanja.

### Mostovanje kanala

Nakon uključivanja značajke `chan`, signali se mogu proslijeđivati kao asinkroni tokovi `hio_chan`.

- `watch_to_chan` otvara skup signala i svaki `SignalKind` upisuje u `MAsyncTx` koji pruža pozivatelj.
- `watch_chan` vraća `SignalKindChan`, odnosno `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` vraća `ControlChan`, odnosno `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` i `watch_shutdown_all_close` istodobno vraćaju ručku praćenja i ručku zatvaranja kanala, koja se koristi za obavješćivanje nizvodnih komponenti pri gašenju; prva dostava, pogreška u pozadini ili otkazivanje/obustava praćenja izazivaju širenje zatvaranja.

Nakon što svi primatelji oslobode resurse ili pozovu `SignalWatch::cancel`/`abort`, zadatak proslijeđivanja završava pri sljedećoj dostavi.

### Greške

`SignalError` razlikuje četiri vrste stanja: `Io` prozirno proslijeđuje pogreške sustava na nižoj razini, `EmptySet` označava prazan skup signala, `Unsupported` označava da pozadinski sustav ne podržava traženi signal, a `NoRuntime` označava da trenutačna nit nije u izvršnom kontekstu `hio_exec`; također implementira `From<SignalError> for io::Error`.

## Detalji procjene performansi

${ ./bench/detail.md }
