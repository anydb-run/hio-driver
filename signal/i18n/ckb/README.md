# hio_signal

کتخانەی چاودێریکردنی سیگناڵی پرۆسە، بارکردنی گەرم و داخستنی نەرم بۆ پلاتفۆرمە جیاوازەکانی hio.

لە لایەنی ژێرەوە، سیستەمە جیاوازەکانی کارپێکردن بە `hio_trait::SignalDriver` ڕێکخستنێکی یەکگرتووی سیگناڵ بۆ دەرەوە دابین دەکەن. لەسەر ئەم بنەمایە، `hio_signal` جیاوازییەکانی پلاتفۆرم دەشارێتەوە و ڕەوتی چەند سیگناڵی پایدار، چاوەڕوانییەکی ئەسینکڕۆنی یەکجارە، ڕەوتی یەکگرتووی کۆنترۆڵی خزمەتگوزاری `Control`، نیشانەی بارکردنەوە و داخستنی بێ‌قوفڵ لە نێوان تەڕێدەکان، هەروەها چاودێریکردنی کالباک بە شێوەی هەماهەنگی دەستپێک دابین دەکات.

بارکردنەوە و وەستاندن لە قاتە ڕێککەوتنیان هەردوو کۆمەڵەی سیگناڵی یەکتر هەڵبەسەرن: Unix `SIGHUP` بۆ بارکردنەوە بەکاردەهێنێت، Windows ڕووداوی داخستنی کۆنسۆڵ بۆ وەستاندن. پرۆسای دیێمۆن بۆیە پەنجەرەی داخستن بە هەڵە نادرێژێت بۆ بارکردنەوەی گەرم، و ڕاکردنیش بە هەڵە نادرێژێت بۆ وەستاندن.

گەڕان بە `watch_with`، `ShutdownFlag::watch` یان `ReloadFlag::watch` پێش گەڕانەوە، تۆمارکردنی دەستکاریکاری سیگناڵی سیستەمە کارپێکەر بە هەمان کاتی تەواو دەکات. سیگناڵێک پاش گەڕانەوەی بەم زووانی بگات، ڕووەنی پشتەوە دەخاتە ڕیزبەندیی دەستە، و لە دەوی چاوەڕوانیی یەکەمی کرداری هاوسەنگی لەناو نایات.

## هەڵسەنگاندنی کارایی

${ ./bench.md }

## تایبەتمەندییە سەرەکییەکان

- بێ مەرجی پلاتفۆرم لە کۆمایلکردندا: هەموو کۆدەکە بە شێوەیەکی یەکگرتوو بۆ `SignalDriver` و `SignalSet` دەنووسرێت؛ تەنها تایبەتمەندیی `chan` (کە بە بنەڕەت داخراوە) پەیوەندیی کەناڵی `hio_chan` کۆنترۆڵ دەکات.
- چاوەڕوانیی بەردەوام سیگناڵ لەناو نایات: `Signal` لە ماوەی ژیانیان سیگناڵە ڕێکدراوەکان بەردەوام ڕاکەوتووێن، و ڕووداوەکانی دێن لە نێوان دوو `recv` لە چاوەڕوانیی داهاتوودا بە خێرایی گەڕدراونەوە.
- ڕوودای کۆنترۆڵی یەکگرتوو: `Control` بە یەک `recv` سیگناڵە بارکردنەوە و وەستاندنیان هەمان کاتی وەردەگرێت و بەپێی جۆری سیگناڵ بۆ `ControlEvent` وەردەگۆڕدرێت؛ سیگناڵێک هەمان کاتی لە دوو کۆمەڵدا بێت بە بارکردنەوە دەدرێژدرێتەوە.
- گەڕانەوەی بێ قوفڵی نێوان تڕیدەکان: `ShutdownFlag` بە بارۆمێکی ئاتۆمی یەک بایت تۆمار دەکات ئایا وەستاوە یان نا و `SignalKind`ی دیاریکراو، `ReloadFlag` بە نەوەی بەردەوام بەرزبوونەوە، چەند تڕیدێک هەر یەک ڕاستەووی خۆی بۆ پشکنینی بارکردنەوە ڕادەڕێژن.
- پاراستنی هەماهەنگ لە کێشەی داتاییدا: چاودێریکردنی لای دواوە پێش دروستکردنی تاسک دەکرێتەوە؛ ئەگەر تەڕێدی ئێستا جێبەجێکەری `hio_exec` نەبێت، دەستەویەکە بە دەستی دەست ڕەوانە دەکرێت و `SignalError::NoRuntime` دەگەڕێتەوە.

## ڕیزبەندیی فایلەکان

| فایل                | ناوەڕۆک                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | تێکڕای پاکێتی و گەڕاندنەوەی نیشانە کراوەکان.                                                            |
| `src/error.rs`      | پێناسەی هەڵەی `SignalError` و گۆڕینی `io::Error`.                                         |
| `src/signal.rs`     | ڕووەنی سیگناڵی پەرچێنراوی `Signal`، چاوەڕوانیی هاوسەنگی یەک جار و ڕوودای کۆنترۆڵی یەکگرتووی `Control`.                         |
| `src/flag.rs`       | نیشانەی وەستاندنی `ShutdownFlag`، نەوەی بارکردنەوەی `ReloadFlag`، پاسەوانی کرداری `SignalWatch` و چاودێری گەڕاندنەوە. |
| `src/chan.rs`       | پەیوەندیی کەناڵ لەژێر تایبەتمەندیی `chan`، کە سیگناڵەکان وەک ڕەوتی `hio_chan` دەنێرێت.                              |
| `examples/watch.rs` | نموونەی ڕاهێنانی ڕوودای کۆنترۆڵی یەکگرتوو، گەڕانەوەی نەوەی بارکردنەوە و نیشانەی وەستاندن لەسەر پشتەوەی شیکاری.                          |

## بەکارهێنان و ڕووبەر

```rust
//! ڕاهێنانی ڕوودای کۆنترۆڵی خزمەتگوزاری یەکگرتوو لەسەر پشتەوەی شیکاریی دیاقاری: بە دەستەیەک [`Control`] ڕووداوە بارکردنەوە و وەستاندنیان بڵاو دەکرێنەوە،
//! بە [`ReloadFlag`] نەوەی بارکردنەوە بە نێوان تڕیدەکان دەڕادێژرێتەوە، بە [`ShutdownFlag`] سیگناڵی وەستاندن تۆمار دەکرێت.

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

/// خولیانی کاتی چاوەڕوانیی تڕیدی گەڕانەوە بۆ سیگناڵی بارکردنەوە.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // هەردوو نیشانە بارۆمێکی ئاتۆمی هاوبەشن، تڕیدی کەرێستان دەتوانێت بە ڕاستەووی جیاواز نەوەی بارکردنەوە بپشکنێت، ڕاکێشەری ڕادەگەڵ دەستەیەک هەڵدەگرێت
  // چاودێری دەستەی؛ پێش دەستپێکردنی تڕید نەوەی سەرەتا بخوێنەرەوە، بۆی ئەگەر تڕید دواکەوت کە بارکردنەوەی یەکەم لەناو نەچێت.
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

  // دەستەی کۆنترۆڵی تاکە جۆری سیگناڵی هەر دوو جۆر دەڕادڕێژێت: سیگناڵی بارکردنەوە وەرگیرا بەردەوامبە، سیگناڵی وەستاندن وەرگیرا دەرچە.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // تۆمارکردنی سیگناڵ پێش یەکەم `await` بە هەمان کاتی تەواو دەبێت، سیگناڵەکانی دێن لەگەڵ گەڕانەوەدا پشتەوە ڕیزبەندی دەکات و لەناو ناچێت.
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

  // سیگناڵەکان یەک بە یەک لەناو دەخەن و لە نێوان دوو چوونەناو ڕاکێشەری ڕادەبەخژن، بۆی هەر بڵاوکردنەوەیەک بە تەنیا دەرکەوت.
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

نموونە لەسەر پشتەوەی شیکاریی دیاقاری ڕادەڕێژێت، دەرکردن شێوەی `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` دەکات. `polled` نۆییەکە کە تڕیدی گەڕانەوە دیکەوت، چاوەڕوانی زیاتر پێویستە بۆ بینینی بارکردنەوەی دووەم، بۆیە `Some(1)` یان `Some(2)` دەبێت.

## ڕووبەر

### ڕووەنی سیگناڵی پەرچێنراو

`Signal<D>` ئەمانە دەپەخشت: `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` و `close`.

- `open` بە توندی پشکنین دەکات کە کۆمەڵەکە valider نەبێت و هەموو سیگناڵەکان پشتەوەی ئێستا پشتگیریان بکات، ئەگرنەکە `SignalError::EmptySet` یان `SignalError::Unsupported` گەڕدراوە.
- `open_supported` کۆمەڵەی داواکراو و توانای پشتەوە دەکاتە ڕەوتی هاوبەش، ئەگەر ڕەوتی هاوبەش بەتا بێت `SignalError::Unsupported` گەڕدراوە؛ `shutdown` ڕەوتەکەی `SignalSet::TERM`، `shutdown_all` ڕەوتەکەی `SignalSet::SHUTDOWN`، `reload` ڕەوتەکەی `SignalSet::RELOAD`。

### چاوەڕوانیی هاوسەنگی یەک جار

`ctrl_c`، `wait`، `wait_any`، `shutdown`، `shutdown_all` و `reload` لە ماوەی `await` یەکیاندا دەستە ئامادە دەکەن و لە کاتی گەڕانەوە یان هەڵوەشاندنەوە ئازاد دەکەن. `wait_any` بە توندی کۆمەڵەی داخراو پشکنین دەکات، فەنکشنە ڕەوانەکانی تر بە خۆکارانە بۆ ژێrkۆمەڵەی پشتگیریکراوی پلاتفۆمی ئێستا دەڕواننەوە.

### ڕوودای کۆنترۆڵی خزمەتگوزاری یەکگرتوو

`Control<D>` کۆمەڵەیەکی بارکردنەوە و کۆمەڵەیەکی وەستاندن دەکاتە یەک دەستەی چاودێری.

- `open` ڕەوتە ڕەوانەکان بەکاردەهێنێت: `SignalSet::SHUTDOWN` بۆ وەستاندن، `SignalSet::RELOAD` بۆ بارکردنەوە.
- `with_set` دوو کۆمەڵەی ڕوونکراو دەگەڕێنێتەوە؛ ئەگەر ڕەوتی هاوبەش valider بێت `SignalError::EmptySet` گەڕدراوە، ئەگەر پشتەوە هیچیان پشتگیری نەکات `SignalError::Unsupported` گەڕدراوە.
- `set` کۆمەڵەی سیگناڵی ڕاستەقینەی ئامادەکراو گەڕدراوە.
- `recv` چاوەڕوانی ڕووداوی داهاتووە، `ControlEvent::Reload` یان `ControlEvent::Shutdown(SignalKind)` گەڕدراوە. ئەگەر کۆمەڵەکان ڕەوتی هاوبەش هەبێت ئەو سیگناڵە بە `Reload` ڕادەڕێژێت، بۆیە کۆمەڵەی ڕوونکراو دەبێت ڕەوتی هاوبەش نەبێت، ئەگرنەکە سیگناڵی وەستاندن دەبێتە بارکردنەوە.
- `recv` بە `&mut self` وەرگیراوە؛ بۆیە ناتوانرێت بە هەمان دەستەویەکە دوو `await` لە هەمان کاتدا دەست پێ بکرێت، و ڕێکخستنی ئەوەی درایڤەر تەنها یەک هۆکاری هەستاندن تۆمار دەکات، لەلایەن سیستەمی جۆرەکان دڵنیایی دەکرێت.
- `close` دەستەی چاودێری ئازاد دەکات.

### نیشانەی وەستاندن و بارکردنەوەی نێوان تڕیدەکان

`ShutdownFlag` فەنکشنەکان `new`، `hit`، `kind`، `set`، `set_kind`، `reset`، هەروەها `watch`، `watch_shutdown` و `watch_shutdown_all` کە بە جێبەجێکەری ئێستا بەستراونەتەوە دابین دەکات.

`ReloadFlag` ژمێری نەوەی بەردەوامی نۆژەنەوەیە، ئەمانە دەپەخشت: `new`، `epoch`، `trigger`، `changed`، `watch` و `watch_set`. `changed(&mut seen)` کاتێک نەوە پێشەوە بچێت ڕاستەووی نوێ دەکات و `true` گەڕدراوە؛ چەند تڕیدێک هەر یەک ڕاستەووی خۆی هەڵدەگرێت بۆی بارکردنەوەیەکی هەمانی بە جیاوازی دەدۆزیتەوە، بارکردنەوەی چەند جار لە نێوان دوو گەڕانەوەدا ڕەوتی هاوبەش دەکات بۆ یەک دۆزینەوە، بەڵام ژمارەی نەوە لەناو ناچێت.

`watch_with`، `watch_shutdown_with`، `watch_shutdown_all_with`، `watch_reload_with` و `watch_control_with` هەموویان `SignalWatch` دەگەڕێنەوە. `watch_control_with` بەپێی `ControlEvent` کالباک دەدات و هاوتای کردنەوەی هەماهەنگی `Control` و پێشاندانی ڕووداوەکان یەک بە یەکە. کاتێک `SignalWatch` وێنا دەکرێت، تاسکەکە لێک جیا دەکاتەوە بەڵام چاودێریکردن چالاک دەهێڵێت؛ هەروەها دەتوانرێت بە `cancel`، `abort` یان `is_finished` بە دەستی ڕێگری بکرێت و دۆخەکە بپشکنرێت.

### پەیوەندیی کەناڵ

دوای چالاککردنی تایبەتمەندیی `chan`، سیگناڵەکان دەتوانرێت وەک ڕەوتی ئەسینکڕۆنی `hio_chan` پێش بخرێن.

- `watch_to_chan` کۆمەڵەی سیگناڵ دەکاتەوە و هەر `SignalKind`ێک دەنووسێتە ناو `MAsyncTx`ی دابینکراو لەلایەن بانگکەرەوە.
- `watch_chan`، `SignalKindChan` دەگەڕێنێتەوە، واتە `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan`، `ControlChan` دەگەڕێنێتەوە، واتە `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` و `watch_shutdown_all_close` هەردووکیان دەستەویەی چاودێریکردن و دەستەویەی داخستنی کەناڵ دەگەڕێنەوە، بۆ ئەوەی لە کاتی داخستندا لای دابەزراو ئاگادار بکرێتەوە؛ ناردنی یەکەمی سیگناڵ، هەڵەی لای دواوە، یان هەڵوەشاندنەوە/وەستاندنی چاودێریکردن، هەموویان داخستن بڵاو دەکەنەوە.

دوای ئەوەی هەموو لای وەرگر ئازاد بکرێت یان `SignalWatch::cancel`/`abort` بانگ بکرێت، تاسکی پێشاندان لە ناردنی داهاتوودا کۆتایی دێت.

### هەڵە

`SignalError` چوار جۆری دۆخ جیا دەکاتەوە: `Io` هەڵەکانی سیستەمی ژێرەوە بە شێوەیەکی شەفاف دەگوازێتەوە، `EmptySet` نیشانەی کۆمەڵەی سیگناڵی بەتاڵە، `Unsupported` نیشانەی ئەوەیە کە لای دواوە سیگناڵی داواکراو پشتگیری ناکات، و `NoRuntime` نیشانەی ئەوەیە کە تەڕێدی ئێستا لە چوارچێوەی جێبەجێکردنی `hio_exec`دا نییە؛ هەروەها `From<SignalError> for io::Error` جێبەجێ دەکات.

## وردەکاریی هەڵسەنگاندنی کارایی

${ ./bench/detail.md }
