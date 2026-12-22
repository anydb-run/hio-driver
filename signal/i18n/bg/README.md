# hio_signal

hio — кросплатформена библиотека за прослушване на процесни сигнали, горещо презареждане и елегантно спиране.

Ниско ниво: различните операционни системи предоставят единен сигнален договор чрез `hio_trait::SignalDriver`. Върху него `hio_signal` прикрива платформените различия и предлага трайни многосигнални потоци, еднократно асинхронно очакване, единен поток за управление на услугата `Control`, безключови междинни знаци за презареждане и спиране между нишки, както и синхронно активирано прослушване чрез обратни повиквания.

Презареждането и спирането на ниво договор са две взаимно изключващи се множества сигнали: Unix използва `SIGHUP` за презареждане, а Windows – събитието за затваряне на конзолата за спирање. По този начин демоничните процеси не биха погрешно тълкували затварянето на прозореца като топло презареждане, нито прекъсването като спирање.

Позиването на `watch_with`, `ShutdownFlag::watch` или `ReloadFlag::watch` синхронно завършва регистрацията на обработчика на сигнали на ОС преди връщане. Ако сигнал стигне веднага след връщането, той все ще бъде поставен в опашката на дръжката от задената част и няма да се загуби през прозореца преди първото планиране на асинхронната задача.

## Оценка на производителността

${ ./bench.md }

## Основни характеристики

- Без платформено условна компилация: кодът се пише единно спрямо `SignalDriver` и `SignalSet`; единствено функцията `chan` (деактивирана по подразбиране) управлява каналния мост на `hio_chan`.
- Непрекъснато изчакване без загуба на сигнали: `Signal` непрекъснато запазва абонираните сигнали през целия си животен цикъл; събитията, пристигнали между две `recv`, се връщат незабавно при следващото изчакване.
- Единен поток за управление: `Control` приема сигнали за презареждане и спирање едновременно с едно `recv` и ги тълкува като `ControlEvent` според категорията на сигнала; ако един и същ сигнал попадне едновременно в двете множества, се обработва като презареждане.
- Между-нишково беззаключно полене: `ShutdownFlag` използва един-байтово атомарно състояние за отчитане на дали е настъпило спирање и конкретния `SignalKind`, а `ReloadFlag` използва монотонно нарастващо поколение, за да поддържа множество нишки с независими курсори за проверка на презареждането.
- Синхронно активиране против състезателни състояния: бекендът се включва преди създаването на задачите; ако текущата нишка не изпълнява изпълнителя `hio_exec`, дръжката незабавно се освобождава и се връща `SignalError::NoRuntime`.

## Структура на файловете

| Файл                | Съдържание                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Обобщение на ниво пакет и експорт на общосвидими символи.                           |
| `src/error.rs`      | Дефиниция на грешката `SignalError` и преобразуване към `io::Error`.               |
| `src/signal.rs`     | Персистентен сигнален поток `Signal`, еднократно асинхронно изчакване и единен поток за управление `Control`. |
| `src/flag.rs`       | Флаг за спирање `ShutdownFlag`, поколение за презареждане `ReloadFlag`, охрана на задача `SignalWatch` и callback наблюдение. |
| `src/chan.rs`       | Канален мост при включена функция `chan`, който предава сигналите като поток на `hio_chan`.                              |
| `examples/watch.rs` | Демо за изпълнение на единен поток за управление, полене на поколение за презареждане и флаг за спирање върху симулирана задена част. |

## Използване и интерфейс

```rust
//! Изпълняване на единен поток за управление на службата върху детерминирана симулирана задена част: разпределение на събития за презареждане и спирање чрез единствен [`Control`] дръжка,
//! проследяване на поколения за презареждане между нишки чрез [`ReloadFlag`] и отчитане на сигнали за спирање чрез [`ShutdownFlag`].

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

/// Горна граница на изчакване за нишката за полене, докато чака сигнал за презареждане.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // И двата флага са споделено атомарно състояние; работните нишки могат да полуват поколения за презареждане с независими курсори, докато изпълнителят продължава да държи
  // дръжката за наблюдение; четете първоначалното поколение преди стартиране на нишката, за да не се пропусне първото презареждане поради късно стартиране.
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

  // Един контролен дръжка едновременно обработва два вида сигнали: при презареждане продължава работа, при спирање излиза.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Регистратата на сигналите завършва синхронно преди първото `await`; сигналите, пристигнали веднага след връщането, се поставят в опашка от задената част и не се губят.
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

  // Инжектиране на сигнали поединично и волене на изпълнителя между два инжекта, за да се гарантира, че всяка доставка се наблюдава отделно.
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

Демо-изпълнението се тича върху детерминирана симулирана задена част, с изход като `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` е поколението, наблюдавано от нишката за полене; при по-дълго изчакване ще се види второто презареждане, затова може да е `Some(1)` или `Some(2)`.

## Интерфейс

### Персистентен сигнален поток

`Signal<D>` предоставя `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` и `close`.

- `open` строго валидира, че множеството е непразно и че всички сигнали са поддържани от текущата задена част; в противен случай връща съответно `SignalError::EmptySet` или `SignalError::Unsupported`.
- `open_supported` изчислява пресечната част между заявеното множество и възможностите на задената част; ако пресечната част е празна, връща `SignalError::Unsupported`; `shutdown` съответства на `SignalSet::TERM`, `shutdown_all` на `SignalSet::SHUTDOWN`, а `reload` на `SignalSet::RELOAD`.

### Еднократно асинхронно изчакване

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` и `reload` активират дръжката през единичното `await` и я освобождават при връщане или отмяна. `wait_any` строго валидира входното множество, а останалите удобни функции автоматично филтърят до поддържаното от текущата платформа подмножество.

### Единен поток за управление на службата

`Control<D>` обединява множество за презареждане и множество за спирање в една и съща дръжка за наблюдение.

- `open` използва комбинация по подразбиране: `SignalSet::SHUTDOWN` за спирање, `SignalSet::RELOAD` за презареждане.
- `with_set` приема два потребителски определени множества; ако обединението е празно, връща `SignalError::EmptySet`, а ако задената част не поддържа нито едно — `SignalError::Unsupported`.
- `set` връща наистина активираното множество сигнали.
- `recv` изчаква следващото събитие и връща `ControlEvent::Reload` или `ControlEvent::Shutdown(SignalKind)`. Когато множествата имат пресечна част, съответният сигнал се обработва като `Reload`; затова потребителските множества трябва да се поддържат несечещи се, иначе сигнал за спирање би бил понижен до презареждане.
- `recv` приема `&mut self`, поради което една и съща дръжка не може едновременно да стартира два `await`; договорът, че драйвърът регистрира само един събуждащ механизъм, се гарантира от системата за типове.
- `close` освобождава дръжката за наблюдение.

### Флагове за между-нишково спирање и презареждане

`ShutdownFlag` предлага `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, както и свързаните с текущия изпълнител `watch`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` е монотонно нарастващ брояч на поколения, предоставящ `new`, `epoch`, `trigger`, `changed`, `watch` и `watch_set`. `changed(&mut seen)` актуализира курсора и връща `true`, когато поколението напредне; множество нишки, всяка със собствен курсор, могат независимо да наблюдават едно и също презареждане, а няколко презареждания между два полувания се сливат в едно наблюдение, но стойността на поколението не се губи.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` и `watch_control_with` връщат `SignalWatch`. `watch_control_with` извиква обратното повикване според `ControlEvent` и е еквивалентно на синхронно активиране на `Control`, последвано от поотделно пренасочване на всяко събитие. При разрушаване `SignalWatch` отделя задачата, но запазва прослушването активно; може също така да се извикат `cancel`, `abort` или `is_finished` за активно премахване и проверка на състоянието.

### Канален мост

След активиране на функцията `chan` сигналите могат да се пренасочват като асинхронен поток на `hio_chan`.

- `watch_to_chan` активира набор от сигнали и записва всеки `SignalKind` в предоставения от извикващия `MAsyncTx`.
- `watch_chan` връща `SignalKindChan`, т.е. `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` връща `ControlChan`, т.е. `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` и `watch_shutdown_all_close` връщат едновременно дръжка за прослушване и дръжка за затваряне на канала, за да уведомяват следващите компоненти при спиране; първото доставяне, грешка в бекенда или отмяна/прекратяване на прослушването изпращат известие за затваряне.

След като всички получатели бъдат освободени или се извика `SignalWatch::cancel`/`abort`, задачата за пренасочване приключва при следващото доставяне.

### Грешки

`SignalError` разграничава четири типа състояние: `Io` прозрачно пренасочва системни грешки от ниско ниво, `EmptySet` означава празен набор от сигнали, `Unsupported` означава, че бекендът не поддържа искания сигнал, а `NoRuntime` означава, че текущата нишка не се намира в контекста на изпълнителя `hio_exec`; реализирано е и `From<SignalError> for io::Error`.

## Подробности за оценка на производителността

${ ./bench/detail.md }
