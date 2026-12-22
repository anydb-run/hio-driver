# hio_signal

hio نىڭ كۆپ پلاتفورمىلىق جەريان سىگناللىرىنى كۆزىتىش، قىزىق قايتا يۈكلەش ۋە نەپىس ئۆچۈرۈش كىتابخانىسى.

تۆۋەن قاتلامدىكى ئوخشاش بولمىغان ئوپېراتسىيە سىستېمىلىرى `hio_trait::SignalDriver` ئارقىلىق سىرتقا بىر تۇتاش سىگنال توختامى تەمىنلەيدۇ. شۇنىڭ ئاساسىدا، `hio_signal` پلاتفورما پەرقلىرىنى توسۇپ، داۋاملىق كۆپ سىگنال ئېقىمى، بىر قېتىملىق ئاسىنخرون ساقلاش، بىر تۇتاش مۇلازىمەت كونترول ئېقىمى `Control`، تارماقلار ئارا قۇلۇپسىز قايتا يۈكلەش ۋە ئۆچۈرۈش بەلگىلىرى، شۇنداقلا سىنخرون قوراللاندۇرۇلغان قايتا چاقىرىش كۆزىتىشىنى تەمىنلەيدۇ.

قايتا يۈكلىش بىلەن توساشتۇرۇش مۇلازىمەت قاتلامىدا ئىككى ئۆزئارا بىرلىكسىز سىگنال توپلىمىدۇر: Unix `SIGHUP` بىلەن قايتا يۈكلىشنى ئىجرا قىلىدۇ، Windows كونسول تاقاش ۋەقەسى بىلەن توساشتۇرۇشنى ئىجرا قىلىدۇ. دېمۇن جەريان شۇڭا تەككۈرۈك تاقاشنى خاتا قىزىق قايتا يۈكلىش سۈپىتىدە چۈشەندۈرمەيدۇ، ھەم ۋىسوتنى خاتا توساشتۇرۇش سۈپىتىدە چۈشەندۈرمەيدۇ.

`watch_with`، `ShutdownFlag::watch` ياكى `ReloadFlag::watch` نى چاقىرغاندا، قايتۇرۇشتىن بۇرۇن ئوپېراتسىيە سىستېمىسى سىگنال بىر تەرپ قىلغۇچى تىزىملىتىش ھەمزامەن تاماملانيدۇ. سىگنال قايتۇرۇلۇشتىن كېيىن دەرھال كەلسە، ئارقا قاتلام ئەمىنە قۇلىسىغا رەتلىگىلىدۇ، ھەمزامەن ئەمەس ۋەزىپەنىڭ تۇنجى قېتىم تەقسىملىنىشتىن بۇرۇنقى كۆزنىك مەزگىلىدە يوقالمايدۇ.

## ئىقتىدار باھالاش

${ ./bench.md }

## ئاساسىي ئالاھىدىلىكلەر

- پلاتفورما شەرتلىك كومپىلياتسىيە يوق: ھەممىسى `SignalDriver` ۋە `SignalSet` نى نىشان قىلىپ يېزىلىدۇ، پەقەت `chan` ئالاھىدىلىكى (كۆڭۈلدىكىدە ئېتىلمىغان) `hio_chan` يول كۆۋرۈكىنى كونترول قىلىدۇ.
- ئۈزلۈكسىز كۈتۈشتە سىگنال يوقالمايدۇ: `Signal` ئۆمرى داۋامىدا جەزبە قىلغان سىگناللارنى داۋاملىق ساقلاپ تۇرىدۇ، ئىككى `recv` ئارىلىقىدا كەلگەن ۋەقەلەر كېيىنكى كۈتۈشتە ئازار قايتۇرۇلىدۇ.
- بىرلىك كونترول ئۆيمى: `Control` بىر قېتىم `recv` ئارقىلىق قايتا يۈكلىش ۋە توساشتۇرۇش سىگناللىرىنى ھاياۋان قوبۇل قىلىدۇ، سىگنال خىللىرى بويىچە `ControlEvent` غا پەرقلەشتۈرىدۇ؛ بىر خىل سىگنال بىردەمدە ئىككى توپلىمغا ئۇچرىسى قايتا يۈكلىش سۈپىتىدە بىر تەرپ قىلىنىدۇ.
- تىلخىز ئاراسى قۇلۇپسىز سۆرەش: `ShutdownFlag` بىر بېيتلىق ئاتوم ھالىتى بىلەن توساشتۇرۇلغان ياكى توساشتۇرۇلمىغان ۋە كۆزىتىلگەن `SignalKind` نى خاتىرىلەيدۇ، `ReloadFlag` بىر يۆنىلىشلىك ئاشقان نەسىللەر بىلەن كۆپ تىلخىز ئالدىراش ۋۇرۇتۇش بەلگىسى ساقلاپ قايتا يۈكلىشنى تەكشۈرىدۇ.
- سىنخرون قوراللاندۇرۇش بىلەن رېيس-كوندېتسىيەنىڭ ئالدىنى ئېلىش: ئارقا تەرەپ كۆزىتىشى ۋەزىپە ھاسىل قىلىنىشتىن بۇرۇن ئېچىلىدۇ؛ ئەگەر ھازىرقى تارماقتا `hio_exec` ئىجراچىسى ئىجرا قىلىنمىغان بولسا، تۇتقۇچ دەرھال قويۇپ بېرىلىپ `SignalError::NoRuntime` قايتۇرۇلىدۇ.

## ھۆججەت تارقىلىشى

| ھۆججەت              | مەزمۇن                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | پاكېت سەۋىيىسىدە ئومۇمىي چۈشەندۈرۈش ۋە ئامما قىممەت سىمۋوللىرىنى تاپشۇرۇش.        |
| `src/error.rs`      | `SignalError` خاتالىق ئېنىقلىمى ۋە `io::Error` گە ئايلاندۇرۇش.                     |
| `src/signal.rs`     | ئۇدا سىگنال ئۆيمى `Signal`، بىر قېتىملىق ھەمزامەن ئەمەس كۈتۈش ۋە بىرلىك كونترول ئۆيمى `Control`.  |
| `src/flag.rs`       | توساشتۇرۇش بەلگىسى `ShutdownFlag`، قايتا يۈكلىش نەسىلى `ReloadFlag`، ۋەزىپە ساقلىغۇچ `SignalWatch` ۋە ھالقى رىسەپلىگۈچى. |
| `src/chan.rs`       | `chan` ئالاھىدىلىكىدىكى يول كۆۋرۈكى، سىگناللارنى `hio_chan` ئېقىمىغا تاپشۇرىدۇ.                              |
| `examples/watch.rs` | سىناق ئارقا قاتلامدا بىرلىك كونترول ئۆيمى، قايتا يۈكلىش نەسىلى سۆرەش ۋە توساشتۇرۇش بەلگىسىنى كۆرسىتىش. |

## ئىشلىتىش ۋە ئارائۈزى

```rust
//! بېكىتىلگەن سىناق ئارقا قاتلامدا بىرلىك مۇخىم خىزمەت كونترول ئۆيمىنى ئىجرا قىلىش: بىرلا [`Control`] ئەمىنى ئارقىلىق قايتا يۈكلىش ۋە توساشتۇرۇش ۋەقەلىرىنى تارقىتىش،
//! [`ReloadFlag`] ئارقىلىق تىلخىز ئاراسى قايتا يۈكلىش نەسىلىنى تاقىپ، [`ShutdownFlag`] ئارقىلىق توساشتۇرۇش سىگناللىرىنى خاتىرىلەش.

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

/// سۆرەش تىلخىزى قايتا يۈكلىش سىگناللىرىنى كۈتۈشتە ۋاقىت تۇتاشتۇرۇش يۇقىرى چەكلىمىسى.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ئىككى بەلگىمۇ ھەمبەھىر ئاتوم ھالەتتۇر، خىزمەت تىلخىزى مۇستەقىل ۋۇرۇتۇش بەلگىسى بىلەن قايتا يۈكلىش نەسىلىنى سۆرەيدۇ، ئىجرا قىلغۇچ تېخى
  // رىسەپ ئەمىنىنى ساقلاپ تۇرىدۇ؛ تىلخىزنى قوزغىتىشتىن بۇرۇن باشلانغۇچ نەسىلنى ئوقۇۋېلىش، تىلخىز كېچ قوزغاتقاندا تۇنجى قايتا يۈكلىشنى ئەينەپ قويۇشنى ئالدىن ئالىدۇ.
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

  // بىرلا كونترول ئەمىسى ئىككى خىل سىگنالنى ھاياۋان بىر تەرپ قىلىدۇ: قايتا يۈكلىش كەلسە ئىجرا داۋاملاشتۇرىدۇ، توساشتۇرۇش كەلسە چىقىدۇ.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // سىگنال تىزىملىتىش تۇنجى قېتىم await دىن بۇرۇن ھەمزامەن تاماملانيدۇ، قايتۇرۇلۇشتىن كېيىن دەرھال كەلگەن سىگناللار ئارقا قاتلامدا رەتلىگىلىدۇ يوقالمايدۇ.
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

  // سىگناللارنى بىر-بىر قىلىپ سىناق قىلىپ، ئىككى سىناق ئارىلىقىدا ئىجرا قىلغۇچنى يۆتكەش، ھەر قېتىم يەتكۈزۈشنى ئايرىم كۆزىتىشنى كاپالەتكە ئىگەلەشتۈرۈش.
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

سىناق بېكىتىلگەن سىناق ئارقا قاتلامدا ئىجرا قىلىنىدۇ، ئىخچىپ چىقىش شەكلىدە: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` سۆرەش تىلخىزى كۆزىتىگەن نەسىل، تېخىمۇ ئۇزۇن كۈتسە ئىككىنچى قايتا يۈكلىشنى كۆرەلەيدۇ، شۇڭا `Some(1)` ياكى `Some(2)` بولۇشى مۇمكىن.

## ئارائۈزى

### ئۇدا سىگنال ئۆيمى

`Signal<D>` تۆۋەندىكى ئۇسۇللارنى تەمىنلەيدۇ: `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` ۋە `close`.

- `open` توپلىم بوش ئەمەسلىكىنى ۋە بارلىق سىگناللار ھازىرقى ئارقا قاتلام تەرىپىدىن قوللىنىلىدىغانلىقىنى قاتتىق تەكشۈرىدۇ، بولمىسا `SignalError::EmptySet` ياكى `SignalError::Unsupported` قايتۇرىدۇ.
- `open_supported` تەلەپ قىلىنغان توپلىم بىلەن ئارقا قاتلام ئىقتىدارىنىڭ ئورتاق قىسىمىنى ھېسابلايدۇ، ئورتاق قىسىم بوش بولسا `SignalError::Unsupported` قايتۇرىدۇ؛ `shutdown` `SignalSet::TERM` گە، `shutdown_all` `SignalSet::SHUTDOWN` غا، `reload` `SignalSet::RELOAD` غا ماس كېلىدۇ.

### بىر قېتىملىق ھەمزامەن ئەمەس كۈتۈش

`ctrl_c`، `wait`، `wait_any`، `shutdown`، `shutdown_all` ۋە `reload` بىر قېتىملىق `await` داۋامىدا ئەمىنى ئارملايدۇ ۋە قايتۇرۇلغاندا ياكى بىكار قىلىنغاندا قويۇپ بېرىدۇ. `wait_any` كىرىش توپلىمىنى قاتتىق تەكشۈرىدۇ، قالغان قولايلىق ئۇسۇللار ھازىرقى پۇلتفورما قوللىنىدىغان ئاستا توپلىمغا ئاپتوماتىق سۈزۈلۈپ قالىدۇ.

### بىرلىك مۇخىم خىزمەت كونترول ئۆيمى

`Control<D>` بىر قايتا يۈكلىش توپلىمى بىلەن بىر توساشتۇرۇش توپلىمىنى بىر رىسەپ ئەمىسىگە بىرلەشتۈرىدۇ.

- `open` ئالدىن بەلگىلەنگەن بىرىكمىنى ئىشلىتىدۇ: `SignalSet::SHUTDOWN` توساشتۇرۇش، `SignalSet::RELOAD` قايتا يۈكلىش.
- `with_set` ئۆزلەشتۈرۈلگەن ئىككى توپلىمنى قوبۇل قىلىدۇ؛ بىرىشمى بوش بولسا `SignalError::EmptySet` قايتۇرىدۇ، ئارقا قاتلام بىرىنىمۇ قوللانماسا `SignalError::Unsupported` قايتۇرىدۇ.
- `set` ھەقىقىي ئارملىغان سىگنال توپلىمىنى قايتۇرىدۇ.
- `recv` كېيىنكى ۋەقەنى كۈتىدۇ، `ControlEvent::Reload` ياكى `ControlEvent::Shutdown(SignalKind)` قايتۇرىدۇ. توپلىملاردا ئورتاق قىسىم بولسا شۇ سىگنال `Reload` سۈپىتىدە بىر تەرپ قىلىنىدۇ، شۇڭا ئۆزلەشتۈرۈلگەن توپلىملار ئۆزئارا بىرلىكسىز بولۇشى كېرەك، بولمىسا توساشتۇرۇش سىگناللىرى قايتا يۈكلىشكە تۆۋەنلەيدۇ.
- `recv` ئۈچۈن `&mut self` ئېلىنىدۇ، شۇڭا بىرلا تۇتقۇچ بىرلا ۋاقىتتا ئىككى `await` نى باشلىيالمايدۇ؛ ك
- `close` رىسەپ ئەمىنىنى قويۇپ بېرىدۇ.

### تىلخىز ئاراسى توساشتۇرۇش ۋە قايتا يۈكلىش بەلگىلىرى

`ShutdownFlag` `new`، `hit`، `kind`، `set`، `set_kind`، `reset` ھەمدە ھازىرقى ئىجراچىغا باغلانغان `watch`، `watch_shutdown`، `watch_shutdown_all` نى تەمىنلەيدۇ.

`ReloadFlag` بىر يۆنىلىشلىك نەسىل ھېسابلىغۇچى بولۇپ، `new`، `epoch`، `trigger`، `changed`، `watch` ۋە `watch_set` نى تەمىنلەيدۇ. `changed(&mut seen)` نەسىل ئالغا بارغاندا ۋۇرۇتۇش بەلگىسىنى يېڭىلايدۇ ۋە `true` قايتۇرىدۇ؛ كۆپ تىلخىز ھەر بىر ئالدىراش ۋۇرۇتۇش بەلگىسى تۇتۇپ بىر خىل قايتا يۈكلىشنى مۇستەقىل كۆزىتەلەيدۇ، ئىككى سۆرەش ئارىلىقىدا كەلگەن كۆپ قايتا يۈكلىشلەر بىر قېتىم كۆزىتىشكە بىرلەشتۈرۈلىدۇ، ئەمما نەسىل قىممىتى يوقالمايدۇ.

`watch_with`، `watch_shutdown_with`، `watch_shutdown_all_with`، `watch_reload_with` ۋە `watch_control_with` `SignalWatch` قايتۇرىدۇ. `watch_control_with` `ControlEvent` بويىچە كۆرۈك قىلىدۇ، سىنخرون ھالدا `Control` نى ئېچىپ ھەر بىر ۋەقەنى ئارقىمۇ-ئارقى يەتكۈزۈشكە تەڭ. `SignalWatch` يېرىلگەندە ۋەزىپە ئايرىلىدۇ ۋە ئاڭلاش ئۈنۈملۈك قالىدۇ؛ `cancel`، `abort` ياكى `is_finished` نى چاقىرىپ ئاكتىپ ھالدا ئاڭلاشنى بىكار قىلىش ۋە ھالەتنى سۈرۈشتۈرۈشكە بولىدۇ.

### قانال كۆپۈرىشى

`chan` ئالاھىدىلىكى قوزغىتىلغاندىن كېيىن، سىگناللار `hio_chan` ئاسىنخرون ئېقىمىغا يەتكۈزۈشكە بولىدۇ.

- `watch_to_chan` سىگنال توپلىمىنى ئېچىپ، ھەر بىر `SignalKind` نى چاقىرغۇچى تەمىنلىگەن `MAsyncTx` غا يېزىدۇ.
- `watch_chan` `SignalKindChan` قايتۇرىدۇ، يەنى `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` `ControlChan` قايتۇرىدۇ، يەنى `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` ۋە `watch_shutdown_all_close` بىرلا ۋاقىتتا ئاڭلاش تۇتقۇسى بىلەن قانال يېپىلىش تۇتقۇسىنى قايتۇرىدۇ، بۇ ئۆچۈرۈش ۋاقتىدا تۆۋەنكى تەرەپكە ئۇقتۇرۇش ئۈچۈن ئىشلىتىلىدۇ؛ تۇنجى يەتكۈزۈش، ئارقا تەرەپ خاتالىقى ياكى ئاڭلاشنى بىكار قىلىش/توختىتىش ھەر قايسىسىدا يېپىلىش ئۇقتۇرۇشى تارقىتىلىدۇ.

قوبۇل تەرەپ ھەممىسى ئاجرىتىلغاندىن ياكى `SignalWatch::cancel`/`abort` چاقىرىلغاندىن كېيىن، يەتكۈزۈش ۋەزىپىسى كېيىنكى يەتكۈزۈشتە ئاخىرلىشىدۇ.

### خاتالىق

`SignalError` تۆت خىل ھالەتنى پەرقلەندۈرىدۇ: `Io` ئاستى قاتلام سىستېما خاتالىقىنى شەپەرسىز يەتكۈزۈپ ئەپتىرىدۇ؛ `EmptySet` بوش سىگنال توپلىمىنى بىلدۈرىدۇ؛ `Unsupported` ئارقا تەرەپ تەلەپ قىلىنغان سىگنالنى قوللىمايدىغانلىقىنى بىلدۈرىدۇ؛ `NoRuntime` بولسا ھازىرقى تارماق `hio_exec` ئىجرا مۇھىتىگە كىرمىگەنلىكىنى بىلدۈرىدۇ؛ شۇنداقلا `From<SignalError> for io::Error` ئىجرا قىلىنغان.

## ئىقتىدار باھالاش تەپسىلاتلىرى

${ ./bench/detail.md }
