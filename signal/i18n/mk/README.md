# hio_signal

hio е повеќеплатформска библиотека за следење сигнали на процеси, вжештено вчитување и елегантно запирање.

На понизок ниво, различните оперативни системи преку `hio_trait::SignalDriver` обезбедуваат единствен договор за сигнали. Врз таа основа, `hio_signal` ги прикрива платформските разлики и нуди трајни повеќесигнални текови, асинхрон чекање само еднаш, единствен тек за контрола на службите `Control`, ознаки за вжештено вчитување и запирање без заклучување меѓу нишки, како и синхронски заштитени слушалки за повратни повици.

Вчитување и завршување, на ниво на договор, се двајте взаемно исклучени сигнални множества: Unix користи `SIGHUP` за вчитување, а Windows настан за затворање на конзолата за завршување. Демон-процесите затоа немаат да го протолкуваат затворањето на прозорецот како тепло вчитување, ниту ќе го протолкуваат висиокакот како завршување.

Повикот на `watch_with`, `ShutdownFlag::watch` или `ReloadFlag::watch` синхронски го завршува регистерирањето на OS сигнален обработувач пред враќање. Ако сигналот пристигне веднаш по враќањето, бекендот го става во редот на handle-от и не се губи во прозорецот пред првото распоредување на асинхронска задача.

## Оцена на перформансите

${ ./bench.md }

## Клучни карактеристики

- Без платформско условно компилирање: кодот се пишува единствено во однос на `SignalDriver` и `SignalSet`, а само карактеристиката `chan` (дефолтно исклучена) го контролира каналскиот мост `hio_chan`.
- Континуирани чекања без губење на сигнали: `Signal` низ целиот животен век континуирано ги лашира абонираните сигнали; настаните што пристигнуваат меѓу двајте `recv` веднаш се враќаат на следното чекање.
- Унифициран контролен тек: `Control` со еден `recv` истовремено ги прима сигналите за вчитување и за завршување, ги разложува во `ControlEvent` според категоријата на сигналот; кога ист сигналот паѓа во двете множества, се третира како вчитување.
- Меѓунитково безбранично претресување: `ShutdownFlag` користи еднобајтна атомска состојба за да забележи дали завршува и конкретниот `SignalKind`; `ReloadFlag` користи монотоно растечка епоха за повеќе нитки да одржуваат сопствени курсори за проверка на вчитувања.
- Синхрона заштита од трки: заднинското следење се активира пред создавањето на задачите; ако тековната нишка не го извршува извршувачот `hio_exec`, рачката веднаш се ослободува и се враќа `SignalError::NoRuntime`.

## Распоред на датотеки

| Датотека                | Содржина                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакетен преглед и извоз на јавни симболи.                                                            |
| `src/error.rs`      | Дефиниција на `SignalError` грешка и конверзија кон `io::Error`.                                         |
| `src/signal.rs`     | Перзистентен сигнален тек `Signal`, еднократен асинхрон чек и унифициран контролен тек `Control`.                         |
| `src/flag.rs`       | Знак за завршување `ShutdownFlag`, епоха за вчитување `ReloadFlag`, чувар на задача `SignalWatch` и повик-слушачи. |
| `src/chan.rs`       | Каналски мост кога е вклучена карактеристиката `chan`, кој ги доставува сигналите како тек `hio_chan`.                              |
| `examples/watch.rs` | Демонстрација на унифициран контролен тек, претресување на епоха за вчитување и знак за завршување на симулиран бекенд.                          |

## Користење и интерфејс

```rust
//! Извршување на унифициран сервисен контролен тек на детерминистички симулиран бекенд: со еден [`Control`] handle се дисперзираат настаните за вчитување и за завршување,
//! со [`ReloadFlag`] се следи епохата за вчитување меѓу нитки, а со [`ShutdownFlag`] се забележуваат сигналите за завршување.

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

/// Горна временска граница за претресувањето на нитката да чека сигнал за вчитување.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Двојцата знаци се заедничка атомска состојба; работната нитка може со независен курсор да претресува епоха за вчитување, извршувачот продолжува да го држи
  // слушачкиот handle; пред стартување на нитката прво се чита почетната епоха за да се избегне пропуск на првото вчитување при доцно стартување.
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

  // Еден контролен handle истовремено обработува две категории сигнали: при вчитување продолжува да работи, при завршување излегува.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Регистрацијата на сигнали е синхронски завршена пред првиот await; сигналот што пристигнува веднаш по враќањето се подредува од бекендот и не се губи.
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

  // Сигналите се ињектираат поединечно, а извршувачот се води меѓу двете ињекции, осигнувајќи дека секоја доставба се набљудува поединечно.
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

Демонстрацијата се извршува на детерминистички симулиран бекенд, со излез во облик на `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` е епохата што ја набљудува нитката за претресување; при поголема чекање се гледа второто вчитување, па може да биде `Some(1)` или `Some(2)`.

## Интерфејс

### Перзистентен сигнален тек

`Signal<D>` нуди `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` и `close`.

- `open` строго проверува дека множеството не е празно и дека сите сигнали се поддржани од тековниот бекенд; иначе се враќа `SignalError::EmptySet` или `SignalError::Unsupported`.
- `open_supported` го пресечува бараното множество со можностите на бекендот; кога пресекот е празен се враќа `SignalError::Unsupported`. `shutdown` одговара на `SignalSet::TERM`, `shutdown_all` на `SignalSet::SHUTDOWN`, а `reload` на `SignalSet::RELOAD`.

### Еднократен асинхрон чек

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` и `reload` го активираат handle-от за време на еден `await` и го ослободуваат при враќање или отказување. `wait_any` строго проверува внесено множество, а останатите појасни функции автоматски го филтрираат во потмножество поддржано од тековната платформа.

### Унифициран сервисен контролен тек

`Control<D>` ги спојува множеството за вчитување и множеството за завршување во иста слушачка handle.

- `open` користи комбинисано по дефолт: `SignalSet::SHUTDOWN` за завршување, `SignalSet::RELOAD` за вчитување.
- `with_set` прифаќа два сопствени множества; кога унијата е празна се враќа `SignalError::EmptySet`, кога бекендот не поддржува ниту еден се враќа `SignalError::Unsupported`.
- `set` враќа ефикасно активираниот сигнален множества.
- `recv` чека на наредниот настан и враќа `ControlEvent::Reload` или `ControlEvent::Shutdown(SignalKind)`. Кога множествата имаат пресек, тој сигнал се третира како `Reload`; Затоа сопствените множества треба да останат дисјунктни, инаку сигналот за завршување ќе се деградира во вчитување.
- `recv` зема `&mut self`, па со истата рачка не може истовремено да се иницираат две `await`; договорот дека погонот регистрира само еден будилник е гарантиран од системот на типови.
- `close` го ослободува слушачкиот handle.

### Меѓуниткови знаци за завршување и вчитување

`ShutdownFlag` ги нуди `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, како и `watch`, `watch_shutdown` и `watch_shutdown_all`, кои се врзуваат за тековниот извршувач.

`ReloadFlag` е монотон бројач на епохи и нуди `new`, `epoch`, `trigger`, `changed`, `watch` и `watch_set`. `changed(&mut seen)` ја ажурира курсорот и враќа `true` кога епохата напредува; повеќе нитки, држејќи сопствени курсори, независно ја набљудуваат истата епоха на вчитување; повеќе вчитувања што пристигнуваат меѓу две претресувања се спојуваат во една набљудување, но вредноста на епохата не се губи.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` и `watch_control_with` враќаат `SignalWatch`. `watch_control_with` повикува повратен повик според `ControlEvent` и е еквивалентно на синхронно отворање на `Control` со последователно проследување на секој настан. При деструктирање, `SignalWatch` ја одвојува задачата и го одржува следењето активно; исто така може да се повикаат `cancel`, `abort` или `is_finished` за активно отстранување на заштитата и проверка на состојбата.

### Каналски мост

По вклучувањето на карактеристиката `chan`, сигналите можат да се проследуваат како асинхрон тек `hio_chan`.

- `watch_to_chan` отвора збирка сигнали и секој `SignalKind` го запишува во `MAsyncTx` што го дава повикувачот.
- `watch_chan` враќа `SignalKindChan`, односно `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` враќа `ControlChan`, односно `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` и `watch_shutdown_all_close` истовремено враќаат рачка за следење и рачка за затворање на каналот, за да се известат понатамошните компоненти при запирање; првата достава, грешка во заднината или откажување/прекинување на следењето предизвикува ширење на затворањето.

Откако сите примачи ќе се ослободат или ќе повикаат `SignalWatch::cancel`/`abort`, задачата за проследување завршува при следната достава.

### Грешки

`SignalError` разликува четири категории состојби: `Io` транспарентно ги проследува системските грешки од пониско ниво, `EmptySet` означува празна збирка сигнали, `Unsupported` означува дека заднината не го поддржува бараниот сигнал, а `NoRuntime` означува дека тековната нишка не е во извршниот контекст на `hio_exec`; исто така е имплементирано `From<SignalError> for io::Error`.

## Детали за оцената на перформансите

${ ./bench/detail.md }
