# hio_signal

Biblioteka do wieloplatformowego nasłuchiwania sygnałów procesowych, gorącego przeładowywania i eleganckiego wyłączania usługi hio.

Na niższym poziomie różne systemy operacyjne udostępniają jednolity kontrakt sygnałowy poprzez `hio_trait::SignalDriver`. Na tej podstawie `hio_signal` ukrywa różnice platformowe, oferując trwałe strumienie wielu sygnałów, jednorazowe asynchroniczne oczekiwanie, jednolity przepływ sterowania usługą `Control`, bezblokadowe wskaźniki przeładowania i wyłączania między wątkami oraz zsynchronizowane nasłuchiwanie za pomocą wywołań zwrotnych.

Przeładowanie i zamknięcie na poziomie umowy to dwa wzajemnie wykluczające się zbiory sygnałów: w Unix `SIGHUP` służy do przeładowania, a w Windows do zamknięcia wykorzystywane jest zdarzenie zamykania konsoli. Dzięki temu daemon nie pomyli zamknięcia okna z ciepłym przeładowaniem ani rozłączenia z zamknięciem.

Wywołanie `watch_with`, `ShutdownFlag::watch` lub `ReloadFlag::watch` synchronicznie rejestruje obsłużcę sygnałów systemu operacyjnego przed zwróceniem. Sygnał nadeszły tuż po zwróceniu zostanie przez backend dodany do kolejki uchwytu i nie zginie w oknie przed pierwszym zaplanowaniem zadania asynchronicznego.

## Ocena wydajności

${ ./bench.md }

## Główne cechy

- Kompilacja warunkowa bez zależności od platformy: kod jest pisany jednolicie z myślą o `SignalDriver` i `SignalSet`; jedynie funkcjonalność `chan` (domyślnie wyłączona) kontroluje mostkowanie kanałów `hio_chan`.
- Ciągłe oczekiwanie bez utraty sygnałów: `Signal` przez cały cykl życia stale przetrzymuje zapisane sygnały; zdarzenia nadeszłe między dwoma `recv` zwracane są natychmiast przy kolejnym oczekiwaniu.
- Ujednolicony przepływ sterowania: `Control` przyjmuje sygnały przeładowania i zamknięcia jednorazowym `recv`, interpretując je jako `ControlEvent` według kategorii sygnału; gdy ten sam sygnał należy do obu zbiorów, traktowany jest jako przeładowanie.
- Bezlockowe opytywania międzywątkowe: `ShutdownFlag` używa jednobajtowego stanu atomowego do zapisania, czy nastąpiło zamknięcie i jaki konkretnie `SignalKind`, a `ReloadFlag` wykorzystuje monotonnie rosnącą epokę, by wiele wątków mogło niezależnie utrzymywać kursor do sprawdzania przeładowań.
- Zabezpieczenie przed wyścigami dzięki synchronizacji: nasłuchiwanie backendu jest uruchamiane przed tworzeniem zadań; jeśli bieżący wątek nie uruchomił wykonawcy `hio_exec`, uchwyt jest natychmiast zwalniany, a zwracany jest błąd `SignalError::NoRuntime`.

## Układ plików

| Plik                | Zawartość                                                                           |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Przegląd na poziomie pakietu i eksport publicznych symboli.                         |
| `src/error.rs`      | Definicja błędu `SignalError` i konwersja do `io::Error`.                          |
| `src/signal.rs`     | Trwały strumień sygnałów `Signal`, jednorazowe oczekiwanie asynchroniczne i ujednolicony przepływ sterowania `Control`. |
| `src/flag.rs`       | Flaga zamknięcia `ShutdownFlag`, epoka przeładowania `ReloadFlag`, strażnik zadania `SignalWatch` i nasłuchiwanie wywołań zwrotnych. |
| `src/chan.rs`       | Mostkowanie kanałów w ramach funkcjonalności `chan`, przekształcające dostarczanie sygnałów w strumień `hio_chan`.                              |
| `examples/watch.rs` | Demonstracja ujednoliconego przepływu sterowania, opytewania epoki przeładowania i flagi zamknięcia na symulowanym backendzie. |

## Użycie i interfejs

```rust
//! Uruchomienie ujednoliconego przepływu sterowania usługi na deterministycznym symulowanym backendzie: pojedynczy uchwyt [`Control`] do dystrybucji zdarzeń przeładowania i zamknięcia,
//! [`ReloadFlag`] do śledzenia epoki przeładowania między wątkami, [`ShutdownFlag`] do rejestracji sygnału zamknięcia.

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

/// Górna granica czasu oczekiwania wątku opytewania na sygnał przeładowania.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obie flagi to współdzielony stan atomowy; wątki robocze mogą opytewać epokę przeładowania własnym kursorem, a wykonawca nadal trzyma
  // uchwyt nasłuchu; przed startem wątku odczytaj początkową epokę, aby uniknąć pominięcia pierwszego przeładowania przy późniejszym starcie wątku.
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

  // Pojedynczy uchwyt sterowania obsługuje jednocześnie dwa typy sygnałów: po przeładowaniu kontynuacja pracy, po zamknięciu – wyjście.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Rejestracja sygnałów jest synchronicznie ukończona przed pierwszym `await`; sygnał nadeszły tuż po zwróceniu jest przez backend ustawiany w kolejce i nie zginie.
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

  // Wstrzykuj sygnały po kolei i między nimi napędzaj wykonawcę, aby każda dostawa była obserwowana osobno.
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

Demonstracja działa na deterministycznym symulowanym backendzie; wyjście ma postać `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` to epoka zaobserwowana przez wątek opytewania – drugie przeładowanie widać dopiero po dłuższym oczekiwaniu, więc może to być `Some(1)` lub `Some(2)`.

## Interfejs

### Trwały strumień sygnałów

`Signal<D>` oferuje `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` i `close`.

- `open` ściśle sprawdza, że zbiór jest niepusty i że wszystkie sygnały są wspierane przez bieżący backend; w przeciwnym razie zwraca odpowiednio `SignalError::EmptySet` lub `SignalError::Unsupported`.
- `open_supported` oblicza przecięcie żądanego zbioru z możliwościami backendu; gdy przecięcie jest puste, zwraca `SignalError::Unsupported`; `shutdown` odpowiada `SignalSet::TERM`, `shutdown_all` – `SignalSet::SHUTDOWN`, `reload` – `SignalSet::RELOAD`.

### Jednorazowe oczekiwanie asynchroniczne

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` i `reload` uzbrajają uchwyt w trakcie pojedynczego `await` i zwalniają go przy zwróceniu lub anulowaniu. `wait_any` ściśle sprawdza wejściowy zbiór, pozostałe funkcje wygody automatycznie filtrują do podzbioru wspieranego przez bieżącą platformę.

### Ujednolicony przepływ sterowania usługi

`Control<D>` łączy zbiór sygnałów przeładowania i zbiór sygnałów zamknięcia w jednym uchwycie nasłuchu.

- `open` używa domyślnego zestawu: `SignalSet::SHUTDOWN` do zamknięcia, `SignalSet::RELOAD` do przeładowania.
- `with_set` przyjmuje dwa niestandardowe zbiory; gdy suma jest pusta, zwraca `SignalError::EmptySet`, a gdy backend nie wspiera żadnego – `SignalError::Unsupported`.
- `set` zwraca faktycznie uzbrojony zbiór sygnałów.
- `recv` czeka na następne zdarzenie i zwraca `ControlEvent::Reload` lub `ControlEvent::Shutdown(SignalKind)`. Gdy zbiory mają wspólny element, ten sygnał jest traktowany jako `Reload`; dlatego niestandardowe zbiory powinny być rozłączne, w przeciwnym razie sygnał zamknięcia zostanie zdegradowany do przeładowania.
- Metoda `recv` przyjmuje `&mut self`, więc dla tego samego uchwytu nie można jednocześnie zainicjować dwóch wywołań `await`; system typów gwarantuje, że sterownik zarejestruje tylko jeden mechanizm budzenia.
- `close` zwalnia uchwyt nasłuchu.

### Międzywątkowe flagi zamknięcia i przeładowania

`ShutdownFlag` udostępnia metody `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, a także powiązane z bieżącym wykonawcą `watch`, `watch_shutdown` i `watch_shutdown_all`.

`ReloadFlag` to monotonnie rosnący licznik epok, oferujący `new`, `epoch`, `trigger`, `changed`, `watch` i `watch_set`. `changed(&mut seen)` aktualizuje kursor i zwraca `true`, gdy epoka się przesuwa; wiele wątków może trzymać własne kursory i niezależnie obserwować to samo przeładowanie – wiele przeładowań nadeszłych między dwoma opytowaniami łączy się w jedno zaobserwowanie, ale wartość epoki nie jest tracona.

Metody `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` i `watch_control_with` zwracają `SignalWatch`. `watch_control_with` wywołuje callback zgodnie z `ControlEvent` i jest równoznaczne z synchronicznym otwarciem `Control` oraz kolejnym przekazywaniem każdego zdarzenia. Podczas destrukcji `SignalWatch` oddziela zadanie, zachowując aktywność nasłuchiwania; można również wywołać `cancel`, `abort` lub `is_finished`, aby aktywnie zrezygnować z nasłuchiwania lub sprawdzić jego stan.

### Mostkowanie kanałów

Po włączeniu funkcjonalności `chan` sygnały mogą być przekazywane jako asynchroniczne strumienie `hio_chan`.

- `watch_to_chan` otwiera zbiór sygnałów i zapisuje każdy `SignalKind` do dostarczonego przez wywołującego `MAsyncTx`.
- `watch_chan` zwraca `SignalKindChan`, czyli `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` zwraca `ControlChan`, czyli `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` i `watch_shutdown_all_close` zwracają jednocześnie uchwyt nasłuchiwania oraz uchwyt zamknięcia kanału, służący do powiadamiania części downstream podczas wyłączania; pierwsze dostarczenie, błąd backendu lub anulowanie/zerwanie nasłuchiwania powodują rozpropagowanie informacji o zamknięciu.

Gdy wszyscy odbiorcy zwolnią zasoby lub wywołają `SignalWatch::cancel`/`abort`, zadanie przekazywania zakończy się przy następnym dostarczeniu.

### Błędy

`SignalError` rozróżnia cztery kategorie stanów: `Io` transparentnie przekazuje błędy systemowe niższego poziomu, `EmptySet` oznacza pusty zbiór sygnałów, `Unsupported` informuje, że backend nie obsługuje żądanego sygnału, a `NoRuntime` oznacza, że bieżący wątek nie znajduje się w kontekście wykonawczym `hio_exec`; zaimplementowano również `From<SignalError> for io::Error`.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
