# hio_signal

hio библиотека за међуплатформско праћење сигнала процеса, топло учитавање и елегантно заустављање.

На нижем нивоу различити оперативни системи преко `hio_trait::SignalDriver` излажу уједињен уговор о сигналма. На основу тога, `hio_signal` прикрива платформске разлике и пружа трајне токове више сигнала, асинхрно чекање које се активира само једном, уједињен ток управљања услугом `Control`, ознаке за топло учитавање и заустављање без браве између нити, као и синхронизовано заштићено праћење преко повратних позива.

Преусмеравање и заустављање на нивоу уговора су два међусобно искључујућа скупа сигнала: Unix користи `SIGHUP` за преусмеравање, а Window користи догађај затварања конзоле за заустављање. Послужник због тога неће погрешно интерпретирати затварање прозора као топло преусмеравање, ни прекид као заустављање.

Позив `watch_with`, `ShutdownFlag::watch` или `ReloadFlag::watch` синхрони завршава регистровање сигналног процесора оперативног система пре повратка. Ако сигнал стигне одмах након повратка, backend га убацује у ред ручке, тако да не долази до губитка у временском прозору пре првог распоређивања асинхротног задатка.

## Оцена перформанси

${ ./bench.md }

## Кључне карактеристике

- Без платформског условног компилирања: код се уједињено пише за `SignalDriver` и `SignalSet`, а само функција `chan` (подразумевано искључена) контролише мост канала `hio_chan`.
- Непрекидно чекање без губитка сигнала: `Signal` током целог живота континуирано лачира претплате сигнале, а догађаји који стигну у размаку између два `recv`-а враћају се одмах при наредном чекању.
- Јединствени контролни ток: `Control` једним `recv`-ом прима и преусмеравање и заустављање истовремено и пребацује их у `ControlEvent` према категорији сигнала; исти сигнал који припада оба скупа третира се као преусмеравање.
- Беззакључноополовљање између нити: `ShutdownFlag` користи атомски један бајт стања за евиденцију да ли је заустављено и која врста `SignalKind`, а `ReloadFlag` користи монотоно растући епох да више нити независно одржавају показиваче за проверу преусмеравања.
- Синхронизована заштита од трка: праћење позадине покреће се пре стварања задатка; ако тренутна нит не покреће извршиоц `hio_exec`, рука се одмах ослобађа и враћа се `SignalError::NoRuntime`.

## Распоред фајлова

| Датотека                | Садржај                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакетски преглед и извоз јавних симбола.                                                            |
| `src/error.rs`      | Дефиниција грешке `SignalError` и претворба у `io::Error`.                                         |
| `src/signal.rs`     | Трајан проток сигнала `Signal`, једнократно асинхрно чекање и јединствени контролни ток `Control`.                         |
| `src/flag.rs`       | Ознака заустављања `ShutdownFlag`, епохе преусмеравања `ReloadFlag`, стражар задатка `SignalWatch` и колбек слушалац. |
| `src/chan.rs`       | Мост канала када је функција `chan` укључена, који доставља сигнале као ток `hio_chan`.                              |
| `examples/watch.rs` | Демонстрација јединственог контролног тока, пополовљања епоха преусмеравања и ознаке заустављања на симулираном backend-у.                          |

## Користење и интерфејс

```rust
//! Кретање јединственог контролног тока услуга на детерминистичком симулираном backend-у: једном [`Control`] руком се расподељују догађаји преусмеравања и заустављања,
//! [`ReloadFlag`] прати епохе преусмеравања између нити, [`ShutdownFlag`] евидентира сигнале заустављања.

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

/// Врхно ограничење времена чекања пополовљајуће нити за сигнале преусмеравања.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Обе ознаке деле атомско стање; радне нити могу независним показивачима пополовати епохе преусмеравања, док извршиоц наставља да држи
  // ручку слушања; пре покретања нити прво се чита почетни епох, да се избегне пропуштање првог преусмеравања ако нит касније почне.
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

  // Једна контролна рука истовремено обрађује две врсте сигнала: преусмеравање наставља рад, заустављање излази.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Регистровање сигнала синхрони се завршава пре првог `await`-а; сигнали који стигну одмах након повратка уредују backend и не губе се.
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

  // Сигнали се убацују један по један, извршиоц се покреће између две уметнутости, тако да се свака испорука посматра појединачно.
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

Демонстрација се изводи на детерминистичком симулираном backend-у; излаз је у облику `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` је епох који пополовљајућа нит посматра; дужег чекања би се видео друго преусмеравање, па може бити `Some(1)` или `Some(2)`.

## Интерфејс

### Трајан проток сигнала

`Signal<D>` обезбеђује `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` и `close`.

- `open` строго проверава да скуп није празан и да сви сигнали подржава текући backend, у супротном враћа `SignalError::EmptySet` или `SignalError::Unsupported`.
- `open_supported` пресјека захтевани скуп са могућностима backend-а; ако пресек је празан, враћа `SignalError::Unsupported`. `shutdown` одговара `SignalSet::TERM`, `shutdown_all` одговара `SignalSet::SHUTDOWN`, `reload` одговара `SignalSet::RELOAD`.

### Једнократно асинхрно чекање

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` и `reload` током једног `await`-а активирају руку и ослобађају је при повратку или отказу. `wait_any` строго проверава улазни скуп, остале функције брзине аутоматски филтрују на подржани подскуп за текућу платформу.

### Јединствени контролни ток услуга

`Control<D>` спаја један скуп преусмеравања и један скуп заустављања на исту ручку слушања.

- `open` користи подразумевану комбинацију: `SignalSet::SHUTDOWN` за заустављање, `SignalSet::RELOAD` за преусмеравање.
- `with_set` прихвата прилагодљива два скупа; празна унија враћа `SignalError::EmptySet`, ако backend не подржава ниједан, враћа `SignalError::Unsupported`.
- `set` враћа стварно активирани скуп сигнала.
- `recv` чека наредни догађај и враћа `ControlEvent::Reload` или `ControlEvent::Shutdown(SignalKind)`. Ако скупови имају пресек, тај сигнал се третира као `Reload`, због чега прилагодљиви скупови треба да буду дисјунктни, у супротном би сигнали заустављања били деградирани у преусмеравање.
- `recv` узима `&mut self`, па се преко исте руке не могу истовремено покренути два `await`; систем типова гарантује да погон региструје само један пробудитељ.
- `close` ослобађа ручку слушања.

### Беззакључне ознаке заустављања и преусмеравања између нити

`ShutdownFlag` пружа `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, као и `watch`, `watch_shutdown` и `watch_shutdown_all` везане за тренутни извршиоц.

`ReloadFlag` је монотоно растући брояч епоха; обезбеђује `new`, `epoch`, `trigger`, `changed`, `watch` и `watch_set`. `changed(&mut seen)` при напретку епоха ажурира показивач и враћа `true`; више нити које држе сопствене показиваче независно посматрају исто преусмеравање, више преусмеравања међу два пополовљавања се споје у једно посматрање, али вредност епоха се не губи.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` и `watch_control_with` враћају `SignalWatch`. `watch_control_with` позива повратни позив на основу `ControlEvent` и еквивалентан је синхронизованом отварању `Control` затим прослеђивању сваког догађаја. При уништавању `SignalWatch` задатак се одваја, а праћење остаје активно; могу се позвати и `cancel`, `abort` или `is_finished` за активно уклањање заштите и проверу стања.

### Мост канала

Након укључивања функције `chan`, сигнали се могу прослеђивати као асинхрони ток `hio_chan`.

- `watch_to_chan` отвара скуп сигнала и сваки `SignalKind` уписује у `MAsyncTx` који пружа позивалац.
- `watch_chan` враћа `SignalKindChan`, односно `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` враћа `ControlChan`, односно `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` и `watch_shutdown_all_close` истовремено враћају ручку праћења и ручку затварања канала, ради обавештавања доњег тока при заустављању; прва достава, грешка у позадини или отказивање/прекид праћења шаљу обавештење о затварању.

Када сви примачи ослободе ресурсе или позову `SignalWatch::cancel`/`abort`, задатак прослеђивања завршава се при следећој достави.

### Грешке

`SignalError` разликује четири врсте стања: `Io` прозирно прослеђује грешке система на нижем нивоу, `EmptySet` означава празан скуп сигнала, `Unsupported` означава да позадина не подржава захтевани сигнал, а `NoRuntime` означава да тренутна нит није у извршном контексту `hio_exec`; такође имплементира `From<SignalError> for io::Error`.

## Детаљи оцене перформанси

${ ./bench/detail.md }
