# hio_signal

hio — bibliotecă multiplatformă pentru monitorizarea semnalelor de proces, reîncărcarea la cald și oprirea elegantă.

La nivel inferior, sistemele de operare diferite expun o interfață unificată pentru semnale prin `hio_trait::SignalDriver`. Peste aceasta, `hio_signal` ascunde diferențele dintre platforme și oferă fluxuri persistente cu mai multe semnale, așteptare asincronă unică, un flux unificat de control al serviciului `Control`, semne de reîncărcare și oprire fără blocare între fire, precum și monitorizarea callback-urilor activate sincron.

Reîncărcarea și oprirea sunt, la nivelul contractului, două mulțimi disjunte de semnale: Unix folosește `SIGHUP` pentru reîncărcare, iar Windows folosește evenimentul de închidere a consolii pentru oprire. Dămonii nu vor interpreta deci o închidere de fereastră ca reîncărcare caldă, nici o deconectare ca oprire.

Apelarea `watch_with`, `ShutdownFlag::watch` sau `ReloadFlag::watch` înregistrează în mod sincron handler-ul de semnale al sistemului de operare înainte de returnare. Dacă un semnal sosește imediat după returnare, backend-ul îl va încadra în coada handle-ului, fără să fie pierdut în fereastra dintre prima programare a task-ului asincron.

## Evaluarea performanței

${ ./bench.md }

## Caracteristici principale

- Compilare fără condiționare de platformă: codul se scrie în mod unificat pentru `SignalDriver` și `SignalSet`; doar funcționalitatea `chan` (dezactivată implicit) controlează puntea de canale `hio_chan`.
- Așteptare continuă fără pierdere de semnale: `Signal` latch-izează în mod continuu semnalele abonate pe toată durata vieții sale; evenimentele sosit între două apeluri `recv` vor fi returnate imediat la următoarea așteptare.
- Flux de control unitar: `Control` primește simultan semnale de reîncărcare și de oprire printr-un singur apel `recv` și le interpretează ca `ControlEvent` în funcție de categoria semnalului; dacă un semnal aparține ambelor mulțimi, este tratat ca reîncărcare.
- Polling fără blocare inter-threads: `ShutdownFlag` folosește o stare atomică de un singur byte pentru a înregistra dacă oprirea a fost declanșată și care `SignalKind` anume, iar `ReloadFlag` folosește un generație monoton crescătoare, fiecare thread menținând propriul cursor pentru a verifica reîncărcarea.
- Protecție sincronizată împotriva condițiilor de cursă: monitorizarea de backend se activează înainte de crearea sarcinilor; dacă firul curent nu rulează executantul `hio_exec`, handle-ul este eliberat imediat și se returnează `SignalError::NoRuntime`.

## Structură de fișiere

| Fișier              | Conținut                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Prezentare generală la nivel de pachet și exportul simbolurilor publice.            |
| `src/error.rs`      | Definiția erorii `SignalError` și conversia către `io::Error`.                      |
| `src/signal.rs`     | Fluxul persistent de semnale `Signal`, așteptare asincronă unică și fluxul de control unitar `Control`. |
| `src/flag.rs`       | Flag-ul de oprire `ShutdownFlag`, generația de reîncărcare `ReloadFlag`, gardianul task-ului `SignalWatch` și supravegherea cu callback-uri. |
| `src/chan.rs`       | puntea de canale sub funcționalitatea `chan`, care livrează semnalele ca fluxuri `hio_chan`.                              |
| `examples/watch.rs` | Demo care rulează fluxul de control unitar, polling-ul generațiilor de reîncărcare și flag-ul de oprire pe un backend simulat. |

## Utilizare și interfață

```rust
//! Rulează fluxul de control de serviciu unitar pe un backend simulat determinist: distribuie evenimente de reîncărcare și oprire printr-un singur handle [`Control`],
//! urmărește generațiile de reîncărcare inter-threads cu [`ReloadFlag`] și înregistrează semnalul de oprire cu [`ShutdownFlag`].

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

/// Limita de timeout pentru thread-ul de polling care așteaptă semnalul de reîncărcare.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ambele flag-uri sunt stări atomice partajate; thread-urile de lucru pot polla generațiile de reîncărcare cu cursori independenți, iar executorul continuă să dețină
  // handle-ul de monitorizare; citiți generația inițială înainte de a porni thread-ul, pentru a evita pierderea primei reîncărcări dacă thread-ul pornește târziu.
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

  // Un singur handle de control gestionează simultan două tipuri de semnale: la reîncărcare continuă, la oprire iese.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Înregistrarea semnalului se completează sincron înainte de primul await; semnalele sosit imediat după returnare sunt încadrate de backend și nu se pierd.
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

  // Injectați semnalele unul câte unul și rulați executorul între injecții, asigurând că fiecare livrare este observată individual.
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

Demo-ul rulează pe un backend simulat determinist, cu o ieșire de forma `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` este generația observată de thread-ul de polling; dacă așteptarea este mai lungă, a doua reîncărcare va fi vizibilă, deci poate fi `Some(1)` sau `Some(2)`.

## Interfață

### Flux persistent de semnale

`Signal<D>` oferă `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` și `close`.

- `open` validează strict ca mulțimea să fie nevidă și ca toate semnalele să fie suportate de backend-ul curent, altfel returnează `SignalError::EmptySet` sau `SignalError::Unsupported`.
- `open_supported` calculează intersecția dintre mulțimea solicitată și capacitățile backend-ului; dacă intersecția este vidă, returnează `SignalError::Unsupported`. `shutdown` corespunde la `SignalSet::TERM`, `shutdown_all` la `SignalSet::SHUTDOWN`, iar `reload` la `SignalSet::RELOAD`.

### Așteptare asincronă unică

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` și `reload` armează handle-ul pe durata unui singur `await` și îl eliberează la returnare sau anulare. `wait_any` validează strict mulțimea de intrare, iar celelalte funcții de comoditate filtrează automat submulțimea suportată de platforma curentă.

### Flux de control de serviciu unitar

`Control<D>` unifică o mulțime de reîncărcare și o mulțime de oprire în același handle de monitorizare.

- `open` folosește combinația implicită: `SignalSet::SHUTDOWN` pentru oprire, `SignalSet::RELOAD` pentru reîncărcare.
- `with_set` acceptă două mulțimi personalizate; dacă reuniunea este vidă returnează `SignalError::EmptySet`, iar dacă backend-ul nu suportă niciuna, returnează `SignalError::Unsupported`.
- `set` returnează mulțimea de semnale efectiv armată.
- `recv` așteaptă următorul eveniment și returnează `ControlEvent::Reload` sau `ControlEvent::Shutdown(SignalKind)`. Dacă mulțimile au intersecție, semnalul este tratat ca `Reload`; deci mulțimile personalizate trebuie să rămână disjuncte, altfel semnalul de oprire va fi degradat la reîncărcare.
- `recv` primește `&mut self`; același handle nu poate iniția simultan două apeluri `await`, iar contractul conform căruia driverul înregistrează un singur notificator este garantat de sistemul de tipuri.
- `close` eliberează handle-ul de monitorizare.

### Flag-uri de oprire și reîncărcare inter-threads

`ShutdownFlag` oferă `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, precum și `watch`, `watch_shutdown` și `watch_shutdown_all`, care se leagă de executantul curent.

`ReloadFlag` este un contor de generație monotone crescătoare, oferind `new`, `epoch`, `trigger`, `changed`, `watch` și `watch_set`. `changed(&mut seen)` actualizează cursorul și returnează `true` când generația progresează; mai multe thread-uri, fiecare cu propriul cursor, pot observa independent aceeași reîncărcare, iar mai multe reîncărcări sosit între două polling-uri se unifică într-o singură observare, dar valoarea generației nu se pierde.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` și `watch_control_with` returnează `SignalWatch`. `watch_control_with` apelează callback-ul conform `ControlEvent` și este echivalent cu activarea sincronă a lui `Control` și redirecționarea ulterioară a fiecărui eveniment. La distrugere, `SignalWatch` desparte sarcina, menținând monitorizarea activă; de asemenea, se pot apela `cancel`, `abort` sau `is_finished` pentru a dezactiva activ și a verifica starea.

### Puntea de canale

După activarea funcționalității `chan`, semnalele pot fi redirecționate ca fluxuri asincrone `hio_chan`.

- `watch_to_chan` activează un set de semnale și scrie fiecare `SignalKind` în `MAsyncTx` furnizat de apelant.
- `watch_chan` returnează `SignalKindChan`, adică `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` returnează `ControlChan`, adică `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` și `watch_shutdown_all_close` returnează simultan handle-ul de monitorizare și handle-ul de închidere a canalului, pentru a notifica componentele din aval la oprire; prima livrare, o eroare de backend sau anularea/întreruperea monitorizării vor declanșa o notificare de închidere broadcast.

După ce toți receptorii sunt eliberați sau se apelează `SignalWatch::cancel`/`abort`, sarcina de redirecționare se termină la următoarea livrare.

### Erori

`SignalError` distinge patru categorii de stări: `Io` redirecționează transparent erorile de sistem de nivel inferior, `EmptySet` indică un set de semnale gol, `Unsupported` indică faptul că backend-ul nu suportă semnalul solicitat, iar `NoRuntime` indică faptul că firul curent nu se află în contextul de execuție `hio_exec`; implementează, de asemenea, `From<SignalError> for io::Error`.

## Detalii privind evaluarea performanței

${ ./bench/detail.md }
