# hio_signal

Кросплатформна бібліотека hio для моніторингу сигналів процесів, гарячого перезавантаження та коректного завершення роботи.

На нижньому рівні різні операційні системи через `hio_trait::SignalDriver` надають єдиний контракт сигналізації. На його основі `hio_signal` приховує платформені відмінності та забезпечує стійкі багатоканальні потоки сигналів, одноразове асинхронне очікування, єдиний потік керування сервісом `Control`, безблокові прапорці перезавантаження та завершення роботи між потоками, а також синхронно захищені зворотні виклики для моніторингу.

Перезавантаження та зупинка на рівні контракту — це дві взаємно виключні колекції сигналів: в Unix перезавантаження виконує `SIGHUP`, а в Windows зупинку — подія завершення консолі. Тому демон не сплутує закриття вікна з гарячим перезавантаженням і не тлумачить відключення як зупинку.

Виклик `watch_with`, `ShutdownFlag::watch` або `ReloadFlag::watch` синхронно завершує реєстрацію обробника сигналів ОС до повернення. Якщо сигнал надходить одразу після повернення, бекенд ставить його в чергу дескриптора, тому він не втрачається у вікні до першого розподілу асинхронного завдання.

## Оцінювання продуктивності

${ ./bench.md }

## Ключові особливості

- Умовна компіляція без прив'язки до платформи: код пишеться уніфіковано щодо `SignalDriver` і `SignalSet`; лише можливість `chan` (вимкнена за замовчуванням) керує каналом-містком `hio_chan`.
- Безперервне очікування без втрат сигналів: `Signal` протягом всього життєвого циклу утримує у зафіксованому стані підписані сигнали; події, що надійшли між двома викликами `recv`, повертаються одразу при наступному очікуванні.
- Єдиний потік керування: `Control` за один `recv` приймає сигнали перезавантаження та зупинки, розрізняючи їх за категорією в `ControlEvent`; якщо один сигнал належить одночасно до двох колекцій, він обробляється як перезавантаження.
- Безблокове міжпотокове опитування: `ShutdownFlag` використовує однобайтовий атомарний стан для запису факту зупинки та конкретного `SignalKind`, а `ReloadFlag` — монотонно зростаючу епоху, щоб кілька потоків незалежно підтримували курсори для перевірки перезавантаження.
- Синхронний захист від перегонів: бекенд моніторингу запускається раніше за створення завдань; якщо поточний потік не запускав виконавець `hio_exec`, дескриптор негайно звільняється й повертається `SignalError::NoRuntime`.

## Структура файлів

| Файл                | Зміст                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Огляд пакета та експорт публічних символів.                                                            |
| `src/error.rs`      | Визначення помилки `SignalError` та перетворення в `io::Error`.                                         |
| `src/signal.rs`     | Персистентний сигнальний потік `Signal`, одноразове асинхронне очікування та єдиний потік керування `Control`.                         |
| `src/flag.rs`       | Прапорець зупинки `ShutdownFlag`, епоха перезавантаження `ReloadFlag`, охоронець завдання `SignalWatch` та колбек-монітори. |
| `src/chan.rs`       | Канал-міст за можливості `chan`, який передає сигнали як потік `hio_chan`.                              |
| `examples/watch.rs` | Демонстрація єдиного потоку керування, опитування епохи перезавантаження та прапорця зупинки на симуляційному бекенді.                          |

## Використання та інтерфейс

```rust
//! Запущення єдиного потоку керування службою на детермінованому симуляційному бекенді: розподіл подій перезавантаження та зупинки через один дескриптор [`Control`],
//! відстеження епох перезавантаження між потоками через [`ReloadFlag`], запис сигналу зупинки через [`ShutdownFlag`].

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

/// Час очікування потоку опитування на сигнал перезавантаження.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Обидва прапорці — спільний атомарний стан; робочі потоки можуть незалежно опитувати епоху перезавантаження,
  // тоді як виконавець утримує монітор відкритим. Перед запуском потоку прочитайте початкову епоху, щоб не пропустити перше перезавантаження.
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

  // Один дескриптор керування одночасно обробляє два типи сигналів: отримано перезавантаження — продовжити, отримано зупинку — завершити.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Реєстрація сигналів завершується синхронно до першого await; сигнали, що надходять одразу після повернення, ставляться бекендом в чергу.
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

  // Ініціюй сигнали по одному та рухай виконавця між ініціями, щоб кожна подія спостерігалась окремо.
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

Демонстрація працює на детермінованому симуляційному бекенді; виведене має вигляд `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` — епоха, яку спостеріг потік опитування; якщо чекати довше, буде видно друге перезавантаження, тож значення може бути `Some(1)` або `Some(2)`.

## Інтерфейс

### Персистентний сигнальний потік

`Signal<D>` надає `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` та `close`.

- `open` суворо перевіряє, що колекція не порожня і всі сигнали підтримуються поточним бекендом; інакше повертає `SignalError::EmptySet` або `SignalError::Unsupported`.
- `open_supported` бере перетин запитуваної колекції з можливостями бекенду; якщо перетин порожній, повертає `SignalError::Unsupported`; `shutdown` відповідає `SignalSet::TERM`, `shutdown_all` — `SignalSet::SHUTDOWN`, `reload` — `SignalSet::RELOAD`.

### Одноразове асинхронне очікування

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` та `reload` під час одного `await` зброють дескриптор і звільняють його при поверненні або скасуванні. `wait_any` суворо перевіряє вхідну колекцію; інші зручні функції автоматично відсікають не підтримувані поточною платформою сигнали.

### Єдиний потік керування службою

`Control<D>` об'єднує колекцію сигналів перезавантаження та колекцію сигналів зупинки в одному моніторі.

- `open` використовує типову комбінацію: `SignalSet::SHUTDOWN` для зупинки, `SignalSet::RELOAD` для перезавантаження.
- `with_set` приймає дві власні колекції; якщо об'єднання порожнє, повертає `SignalError::EmptySet`, якщо бекенд не підтримує жодного — `SignalError::Unsupported`.
- `set` повертає фактично зброєну колекцію сигналів.
- `recv` чекає наступну подію та повертає `ControlEvent::Reload` або `ControlEvent::Shutdown(SignalKind)`. Якщо колекції мають перетин, такий сигнал обробляється як `Reload`, тому власні колекції слід тримати неперетинними; інакше сигнал зупинки буде знецінений до перезавантаження.
- `recv` приймає `&mut self`, тому для одного й того самого дескриптора неможливо одночасно запустити два `await`; система типів гарантує, що драйвер реєструє лише один пробуджувач.
- `close` закриває монітор.

### Міжпотокові прапорці зупинки та перезавантаження

`ShutdownFlag` надає `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, а також прив'язані до поточного виконавця `watch`, `watch_shutdown` і `watch_shutdown_all`.

`ReloadFlag` — монотонний лічильник епох, що надає `new`, `epoch`, `trigger`, `changed`, `watch` та `watch_set`. `changed(&mut seen)` оновлює курсор і повертає `true`, коли епоха зсувається; кілька потоків незалежно тримають курсори та спостерігають одне й те саме перезавантаження окремо; кілька перезавантажень між двома опитуваннями об'єднуються в одну подію, але значення епохи не втрачається.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` і `watch_control_with` повертають `SignalWatch`. `watch_control_with` викликає зворотний виклик за `ControlEvent`, що еквівалентно синхронному відкриттю `Control` із подальшою передачею кожної події. Під час знищення `SignalWatch` завдання відокремлюється, а моніторинг залишається активним; також можна активно скасувати захист і перевірити стан за допомогою `cancel`, `abort` або `is_finished`.

### Канал-міст

Після увімкнення можливості `chan` сигнали можна пересилати як асинхронний потік `hio_chan`.

- `watch_to_chan` відкриває набір сигналів і записує кожен `SignalKind` у наданий викликачем `MAsyncTx`.
- `watch_chan` повертає `SignalKindChan`, тобто `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` повертає `ControlChan`, тобто `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` і `watch_shutdown_all_close` одночасно повертають дескриптор моніторингу та дескриптор закриття каналу, щоб повідомити нижчестоящі компоненти про завершення роботи; перша передача, помилка бекенду або скасування/припинення моніторингу спричиняють розсилання сигналу закриття.

Після того як усі одержувачі звільнять ресурси або викличуть `SignalWatch::cancel`/`abort`, завдання пересилання завершиться під час наступної передачі.

### Помилки

`SignalError` розрізняє чотири категорії станів: `Io` прозоро пересилає системні помилки нижчого рівня, `EmptySet` означає порожній набір сигналів, `Unsupported` — що бекенд не підтримує запитуваний сигнал, а `NoRuntime` — що поточний потік не перебуває в контексті виконання `hio_exec`; також реалізовано `From<SignalError> for io::Error`.

## Деталі оцінювання продуктивності

${ ./bench/detail.md }
