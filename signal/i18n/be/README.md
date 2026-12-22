# hio_signal

Бібліятэка hio для кросплатформенага маніторынгу сігналаў працэсаў, гарачага перазапуску і карэктнага завяршэння працы.

На ніжэйшым узроўні розныя аперацыйныя сістэмы праз `hio_trait::SignalDriver` прапануюць адзіны кантракт сігналаў. На яго аснове `hio_signal` маскіруе платформавыя адрозненні і забяспечвае даўгавечныя шматсігнальныя патокі, аднаразовае асінхроннае чаканне, адзіны паток кіравання сэрвісам `Control`, безбар'ерныя прыкметы перазапуску і завяршэння працы паміж патокі, а таксама сінхронна абароненыя слухачы на аснове зваротных выклікаў.

Перазагрузка і апыненне на ўзроўні кантрактуацыі — гэта два узаемна выключальныя наборы сігналаў: Unix выкарыстоўвае `SIGHUP` для перазагрузкі, Windows — падзею зачынення кансолі для апынення. Дзякуючы гэтаму дэман не памыліць акно зачынення на цеплую перазагрузку і не прыме падачу за апыненне.

Выклік `watch_with`, `ShutdownFlag::watch` або `ReloadFlag::watch` сінхронна завершае рэгістрацыю сігнальнага апрабатары аператыўнай сістэмы да вяртання. Калі сігнал прыйдзе адразу пасля вяртання, бэкэнд устаўляе яго ў чаргу дэскрыптара, і ён не страчваецца ў прамежку перад першым запланаваннем асінхроннага задання.

## Ацэнка прадукцыйнасці

${ ./bench.md }

## Асноўныя асаблівасці

- Без умоўнай кампіляцыі па платформах: код напісаны з разлікам на `SignalDriver` і `SignalSet`; толькі магчымасць `chan` (па змаўчанні выключаная) кантралюе каналавы мост `hio_chan`.
- Без страты сігналаў пры бесперапынным чакаванні: `Signal` на працягу жыццёвага цыкла непарыўна фіксуе падпісаныя сігналы; падзеі, што прыйшлі паміж двума `recv`, вярнуцца неўхільліва пры наступным чакаванні.
- Адзіны кіраўнічы патокаў: `Control` адным `recv` адначасова прымае сігналы перазагрузкі і апынення і раскоўвае іх па катэгорыі сігналаў у `ControlEvent`; калі адзін і той жа сігнал трапляе ў абодва наборы, ён апрацоўваецца як перазагрузка.
- Бесабароннае міжніткавае апытанне: `ShutdownFlag` захоўвае аднабайтовым атамарным станам, ці адбылося апыненне і канкрэтны `SignalKind`; `ReloadFlag` выкарыстоўвае манатанна нарастаючы пакаленне, каб некалькі нітак кожная вядзе ўласны курсор для праверкі перазагрузкі.
- Сінхроннае ўзбраенне супраць гонкі за аб'екты: задні слухач адкрываецца раней за стварэнне задачы; калі ў бягучым паток не запускаўся выканаўца `hio_exec`, ручка адразу вызваляецца і вяртаецца `SignalError::NoRuntime`.

## Структура файлаў

| Файл                | Змест                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Агляднасць на ўзроўні пакета і экспарт публічных сімвалаў.                          |
| `src/error.rs`      | Азначэнне памылкі `SignalError` і канверсія ў `io::Error`.                         |
| `src/signal.rs`     | Перстыянае сігнальнае патокавое `Signal`, аднаразовае асінхроннае чакаванне і адзіны кіраўнічы патокаў `Control`. |
| `src/flag.rs`       | Сэрвыяны знак апынення `ShutdownFlag`, пакаленне перазагрузкі `ReloadFlag`, ахоўнік задання `SignalWatch` і зваротны назіральнік. |
| `src/chan.rs`       | каналавы мост пры ўключанай магчымасці `chan`, які перадае сігналы як паток `hio_chan`.                              |
| `examples/watch.rs` | Дэманстрацыя аднаго кіраўнічага патокаў, апыту пакалення перазагрузкі і сэрвыянога знаку апынення на мадэльным бэкэндзе. |

## Выкарыстанне і інтэрфейс

```rust
//! Запуск адзінага сэрвіснага кіраўнічага патокаў на дэтэрмінаваным мадэльным бэкэндзе: адным дэскрыптаром [`Control`] распаўсюджваюцца падзеі перазагрузкі і апынення,
//! [`ReloadFlag`] слідуе міжнітава за пакаленнем перазагрузкі, а [`ShutdownFlag`] фіксуе сігнал апынення.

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

/// Верхні ліміт чакавання ніткі апыту на сігнал перазагрузкі.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Абодва знакі — агульны атамарны стан; працуючыя ніткі могуць незалежным курсорам апытаць пакаленне перазагрузкі, пакуль выканаўчы
  // працягвае трымаць дэскрытар назіральніка; перад запускам ніткі прачытаць пачатковае пакаленне, каб не прапусціць першую перазагрузку, калі нітка паставіцца позна.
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

  // Адзін кіраўнічы дэскрыпар апрацоўвае абедзвю тыпаў сігналаў адначасова: пры перазагрузцы праца працягваецца, пры апыненні — выхад.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Рэгістрацыя сігналаў сінхронна завершаецца да першага await; сігналы, што прыйдуць адразу пасля вяртання, паставяцца ў чаргу бэкэндам і не страчацца.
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

  // Уводзіць сігналы па адным і паміж двума ўводамі рухаць выканаўчы, каб кожная дастаўка назіралася ізалявана.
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

Дэманстрацыя працуе на дэтэрмінаваным мадэльным бэкэндзе; выхад мае выгляд `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`。`polled` — гэта пакаленне, назіранае ніткай апыту; другі раз перазагрузка бачыцца пры доўжэйшым чакаванні, таму магчыма `Some(1)` або `Some(2)`。

## Інтэрфейс

### Перстыянае сігнальнае патокавое

`Signal<D>` прапануе `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` і `close`.

- `open` строга правервае, што набор не пусты і ўсе сігналы падтрымліваюцца бягучым бэкэндам; інакш вяртаецца `SignalError::EmptySet` або `SignalError::Unsupported`.
- `open_supported` знаходзіць перасячэнне запрашанага набору і магчымасцяў бэкэнду; калі перасячэнне пусты, вяртаецца `SignalError::Unsupported`; `shutdown` адпавядае `SignalSet::TERM`, `shutdown_all` — `SignalSet::SHUTDOWN`, `reload` — `SignalSet::RELOAD`.

### Аднаразовае асінхроннае чакаванне

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` і `reload` падчас аднаго `await` зброююць дэскрытар і вызваляюць яго пры вяртанні або адмене. `wait_any` строга правервае ўваходны набор; астатнія зручныя функцыі аўтаматычна фільтруюць яго да паднабору, падтрыманнага бягучай платформой.

### Адзіны сэрвісны кіраўнічы патокаў

`Control<D>` аб'ядноўвае адзін набор перазагрузкі і адзін набор апынення ў адзін і той жа дэскрытар назіральніка.

- `open` выкарыстоўвае зыходнае спалучэнне: `SignalSet::SHUTDOWN` для апынення, `SignalSet::RELOAD` для перазагрузкі.
- `with_set` прымае два ўласна вызначаныя наборы; калі іх аб'яднанне пусты, вяртаецца `SignalError::EmptySet`; калі бэкэнд не падтрымлівае ніводнага, вяртаецца `SignalError::Unsupported`.
- `set` вяртае рэальна зброены набор сігналаў.
- `recv` чакае наступную падзею і вяртае `ControlEvent::Reload` або `ControlEvent::Shutdown(SignalKind)`。Калі наборы маюць перасячэнне, такі сігнал апрацоўваецца як `Reload`; таму ўласныя наборы павінны заставацца няперасякальнымі, інакш сігнал апынення будзе паніжаны да перазагрузкі。
- `recv` прымае `&mut self`, таму з адной і той жа ручкай нельга адначасова запускаць два `await`; сістэма тыпаў гарантуе, што драйвер зарэгіструе толькі адзін будзільнік.
- `close` вызваляе дэскрытар назіральніка.

### Міжніткавыя знакі апынення і перазагрузкі

`ShutdownFlag` прапануе `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, а таксама звязаныя з бягучым выканаўцам `watch`, `watch_shutdown` і `watch_shutdown_all`.

`ReloadFlag` — манатанны лічыльнік пакаленняў, прапануе `new`, `epoch`, `trigger`, `changed`, `watch` і `watch_set`. `changed(&mut seen)` абнаўляе курсор і вяртае `true`, калі пакаленне пасунулася; некалькі нітак, кожная з уласным курсорам, могуць незалежна назіраць адну і тую ж перазагрузку, некалькі перазагрузак, што прыйшлі паміж двума апытамі, аб'ядноўваюцца ў адно назіранне, але значэнне пакалення не страчваецца.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` і `watch_control_with` вяртаюць `SignalWatch`. `watch_control_with` выклікае зваротны выклік паводле `ControlEvent` і эквівалентна сінхроннаму адкрыццю `Control` з наступным перасыланнем кожнай падзеі. Пры дэструкцыі `SignalWatch` задача аддзяляецца, а маніторынг застаецца актыўным; таксама можна выклікаць `cancel`, `abort` або `is_finished` для актыўнага спынення і праверкі стану.

### каналавы мост

Пасля ўключэння магчымасці `chan` сігналы можна перасылаць як асінхронны паток `hio_chan`.

- `watch_to_chan` адкрывае набор сігналаў і запісвае кожны `SignalKind` у прададзены выклікальнікам `MAsyncTx`.
- `watch_chan` вяртае `SignalKindChan`, гэта значыць `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` вяртае `ControlChan`, гэта значыць `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` і `watch_shutdown_all_close` адначасова вяртаюць ручку маніторынгу і ручку закрыцця канала, каб пры завяршэнні працы апавясціць наступныя звёны; першая перадача, памылка задняга канца або адмена/спыненне маніторынгу — усё гэта выклікае распаўсюджванне сігналу закрыцця.

Пасля таго як усе атрымальнікі вызваляюць рэсурсы або выклікаюць `SignalWatch::cancel`/`abort`, задача перасылкі завершыцца пры наступнай перадачы.

### Памылкі

`SignalError` адрознівае чатыры катэгорыі станаў: `Io` празрыста перадае памылкі ніжэйшай сістэмы, `EmptySet` азначае пусты набор сігналаў, `Unsupported` — што задні бок не падтрымлівае запатрабаваны сігнал, а `NoRuntime` — што бягучы паток не знаходзіцца ў кантэксце выканання `hio_exec`; таксама рэалізавана `From<SignalError> for io::Error`.

## Падрабязнасці ацэнкі прадукцыйнасці

${ ./bench/detail.md }
