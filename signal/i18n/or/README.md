# hio_signal

hio ର କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ ପ୍ରୋସେସ୍ ସିଗ୍ନାଲ୍ ଲିସେନିଂ, ହଟ୍-ରିଲୋଡ୍ ଓ ଗ୍ରାସୀୟ ଶଟ୍‌ଡାଉନ୍ ଲାଇବ୍ରେରି।

ନିମ୍ନସ୍ତରରେ ବିଭିନ୍ନ ଅପରେଟିଂ ସିଷ୍ଟମ୍ `hio_trait::SignalDriver` ମାଧ୍ୟମରେ ବାହ୍ୟ ପକ୍ଷକୁ ଏକକ ସିଗ୍ନାଲ୍ ଚୁକ୍ତି ଯୋଗାଏ। ଏହା ଉପରେ, `hio_signal` ପ୍ଲାଟଫର୍ମଗତ ପାର୍ଥକ୍ୟକୁ ଲୁଚାଇ ଦିଏ ଏବଂ ସ୍ଥାୟୀ ବହୁ-ସିଗ୍ନାଲ୍ ଧାରା, ଏକକାଳୀନ ଆସିଙ୍କ୍ରୋନସ୍ ପ୍ରତୀକ୍ଷା, ଏକକ ସେବା ନିୟନ୍ତ୍ରଣ ଧାରା `Control`, ଥ୍ରେଡ୍-ଅନ୍ତଃ ଲକ୍-ମୁକ୍ତ ରିଲୋଡ୍ ଓ ଶଟ୍‌ଡାଉନ୍ ଫ୍ଲାଗ୍, ଏବଂ ସିଙ୍କ୍ରୋନସ୍ ଅସ୍ତ୍ରୋଦ୍ଧୃତ କଲବ୍ୟାକ୍ ଲିସେନିଂ ପ୍ରଦାନ କରେ।

ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ କନ୍ଟ୍ରାକ୍ଟ ସ୍ତରରେ ଦୁଇଟି ପାରସ୍ପରିକ-ବୈକଳ୍ପିକ ସିଗ୍ନାଲ୍ ସେଟ୍: Unix `SIGHUP` ଦ୍ୱାରା ରିଲୋଡ୍, Windows କନସୋଲ୍ ବନ୍ଦ ଘଟଣା ଦ୍ୱାରା ଷଟଡାଉନ୍। ତେଣୁ ଡାଏମନିକ୍ ପ୍ରକ୍ରିୟା କନସୋଲ୍ ବନ୍ଦକୁ ହଟ୍ ରିଲୋଡ୍ ଭାବରେ ଭୁଲ ବ୍ୟାଖ୍ୟା ନକରିବ, ଏବଂ ହାଙ୍ଗଅପ୍ କୁ ଷଟଡାଉନ୍ ଭାବରେ ଭୁଲ ବ୍ୟାଖ୍ୟା ନକରିବ।

`watch_with`, `ShutdownFlag::watch` କିମ୍ବା `ReloadFlag::watch` କୁକଲ କରିବା ଦ୍ୱାରା ଅପରେଟିଂ ସିସ୍ଟମ୍ ସିଗ୍ନାଲ୍ ହ୍ୟାଣ୍ଡଲର୍ ପଞ୍ଜୀକରଣ ଫେରଣ ପୂର୍ବରୁ ସିଂକ୍ରୋନସ୍ ଭାବରେ ସମ୍ପୃକ୍ତ ହୁଏ। ଫେରଣ ପରେ ତୁରନ୍ତ ଉପସ୍ଥିତ ସିଗ୍ନାଲ୍ ମଧ୍ୟ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା ହ୍ୟାଣ୍ଡଲ୍ କ୍ୟୁରେ ଯୁକ୍ତ ହୁଏ, ଅସିଂକ୍ରୋନସ୍ ଟାସ୍କ ପ୍ରଥମ ଚାଳନା ପୂର୍ବରୁ ଇନ୍ଡୋ ଖଣ୍ଡରେ ହରାଇବ ନାହିଁ।

## ପ୍ରଦର୍ଶନ ମୂଲ୍ୟାନ୍ତକଣ

${ ./bench.md }

## ମୁଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ପ୍ଲାଟଫର୍ମ-ନିର୍ବିଶେଷ କଣ୍ଡିସନାଲ୍ କମ୍ପାଇଲେସନ୍: ସମସ୍ତ କୋଡ୍ `SignalDriver` ଓ `SignalSet` ପାଇଁ ଏକରୂପ ଭାବେ ଲେଖାଯାଏ; କେବଳ `chan` ଫିଚର୍‌ଟି (ଡିଫଲ୍ଟରେ ନିଷ୍କରିତ) `hio_chan` ଚ୍ୟାନେଲ୍ ବ୍ରିଜ୍‌କୁ ନିୟନ୍ତ୍ରଣ କରେ।
- ସମ୍ଭିତ ଅପେକ୍ଷାରେ ସିଗ୍ନାଲ୍ ହରାଏ ନାହିଁ: `Signal` ତାହାର ଜୀବନକାଳରେ ସର୍ବଦା ସବସ୍କ୍ରାଇବ୍ କରାଯାଇଥିବା ସିଗ୍ନାଲ୍ଗୁଡ଼ିକୁ ଲକ୍ସନ୍ କରି ରଖେ, ଦୁଇଟି `recv` ମଧ୍ୟରେ ଉପସ୍ଥିତ ଘଟଣାଗୁଡ଼ିକ ପରବର୍ତ୍ତୀ ଅପେକ୍ଷାରେ ତୁରନ୍ତ ଫେରତ ହୁଏ।
- ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ: `Control` ଦ୍ୱାରା ଏକ `recv` ରେ ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ଉଭୟକୁ ଗ୍ରହଣ କରେ, ସିଗ୍ନାଲ୍ ପ୍ରକାର ଅନୁସାରେ `ControlEvent` ରେ ବ୍ୟାଖ୍ୟା କରେ; ଗୋଟିଏ ସିଗ୍ନାଲ୍ ଉଭୟ ସେଟ୍‌ରେ ଥିଲେ ତାହାକୁ ରିଲୋଡ୍ ଭାବରେ ବିଚାର କରେ।
- କ୍ରସ୍-ଥ୍ରେଡ୍ ଲକ୍-ମୁକ୍ତ ପୋଲିଂ: `ShutdownFlag` ଏକକ-ପାଇଟ୍ ଆଟମିକ୍ ଅବସ୍ଥାରେ ଷଟଡାଉନ୍ ଥିବା-ନଥିବା ଓ ନିର୍ଦ୍ଦିଷ୍ଟ `SignalKind` ସ୍ତୁତ କରି ରଖେ, `ReloadFlag` ଏକକ ଅଭିବୃଦ୍ଧ ଗୋଷ୍ଠୀ ମାଧ୍ୟମରେ କେତେକ ଥ୍ରେଡ୍ ପ୍ରତ୍ୟେକ ନିଜର ଯୁକ୍ତ ଡାମିନ୍ ଯାଞ୍ଚ କରି ରିଲୋଡ୍ ଟ୍ରାକ୍ କରେ।
- ସିଙ୍କ୍ରୋନସ୍ ଅସ୍ତ୍ରୋଦ୍ଧୃତ ରେସ୍-କଣ୍ଡିସନ୍ ରୋକ: ବ୍ୟାକଏଣ୍ଡ ଲିସେନିଂ ଟାସ୍କ୍ ଉତ୍ପାଦନ ପୂର୍ବରୁ ଚାଲୁ କରାଯାଏ; ଯଦି ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍‌ରେ `hio_exec` ଏକ୍ଜିକ୍ୟୁଟର୍ ଚାଲୁନାହିଁ, ତେବେ ହ୍ୟାଣ୍ଡଲ୍‌ଟି ତୁରନ୍ତ ମୁକ୍ତ କରାଯାଏ ଏବଂ `SignalError::NoRuntime` ଫେରାଯାଏ।

## ଫାଇଲ୍ ବିନ୍ୟାସ

| ଫାଇଲ୍                | ସଂଯୋଗ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ପ୍ୟାକେଜ୍-ସ୍ତରୀୟ ସାରଂଶୀକ୍ରଣ ଓ ପ୍ରଚାର ସିମ୍ବଲ୍ ଏକସ୍ପୋର୍ଟ।                                                            |
| `src/error.rs`      | `SignalError` ତ୍ରୁଟି ପରିବୃତ୍ତି ଓ `io::Error` ରୂପାନ୍ତର।                                         |
| `src/signal.rs`     | ଦୀର୍ଘ-କାଳୀନ ସିଗ୍ନାଲ୍ ପ୍ରବାହ `Signal`, ଏକକ-ଥର ଅସିଂକ୍ରୋନସ୍ ଅପେକ୍ଷା ଓ ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ `Control`।                         |
| `src/flag.rs`       | ଷଟଡାଉନ୍ ଫ୍ଲାଗ୍ `ShutdownFlag`, ରିଲୋଡ୍ ଗୋଷ୍ଠୀ `ReloadFlag`, ଟାସ୍କ ଗାର୍ଡ `SignalWatch` ଓ କାଲ୍ବ୍ୟାକ୍ ଲିସ୍ଟେନିଂ। |
| `src/chan.rs`       | `chan` ଫିଚର୍ ଅଧୀନରେ ଚ୍ୟାନେଲ୍ ବ୍ରିଜ୍, ଯାହା ସିଗ୍ନାଲ୍‌କୁ `hio_chan` ଧାରା ଭାବେ ପହଞ୍ଚାଏ।                              |
| `examples/watch.rs` | ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ, ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ପୋଲିଂ ଓ ଷଟଡାଉନ୍ ଫ୍ଲାଗ୍ ଚାଲାଣ।                          |

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

```rust
//! ନିର୍ଦ୍ଧାରକ ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଏକୀକୃତ ସର୍ଭିସ୍ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ ଚାଳନା: ଗୋଟିଏ [`Control`] ହ୍ୟାଣ୍ଡଲ୍ ଦ୍ୱାରା ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ ଘଟଣା ବଣ୍ଟନ,
//! [`ReloadFlag`] ଦ୍ୱାରା କ୍ରସ୍-ଥ୍ରେଡ୍ ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ଟ୍ରାକ୍, [`ShutdownFlag`] ଦ୍ୱାରା ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ରେକର୍ଡ।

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

/// ପୋଲିଂ ଥ୍ରେଡ୍ ରିଲୋଡ୍ ସିଗ୍ନାଲ୍ ଅପେକ୍ଷାର ସର୍ବାଧିକ ଟାଇମ୍ଆଉଟ୍।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ଦୁଇଟି ଫ୍ଲାଗ୍ ଉଭୟେ ସେୟାର୍ଡ ଆଟମିକ୍ ଅବସ୍ଥା, ଓର୍କିଂ ଥ୍ରେଡ୍ ସ୍ୱାଧୀନ ଯୁକ୍ତ ଡାମିନ୍ ଦ୍ୱାରା ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ଯାଞ୍ଚ କରେ, ଏକସିୟୁଟର ଲିସ୍ଟେନିଂ
  // ହ୍ୟାଣ୍ଡଲ୍ ରଖେ; ଥ୍ରେଡ୍ ଚାଳନା ପୂର୍ବରୁ ପ୍ରାରମ୍ବିକ ଗୋଷ୍ଠୀ ପଢ଼ିନିଅନ୍, ଥ୍ରେଡ୍ ମେଧୁର ଚାଲିଲେ ପ୍ରଥମ ରିଲୋଡ୍ ମିସ୍ ନ ହୋଇବ।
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

  // ଗୋଟିଏ କଣ୍ଟ୍ରୋଲ୍ ହ୍ୟାଣ୍ଡଲ୍ ଦ୍ୱୟ ପ୍ରକାର ସିଗ୍ନାଲ୍ ସମ୍ପୃକ୍ତ: ରିଲୋଡ୍ ପାଇଲେ ଚାଳନା ଆଗକୁ ବଢ଼ନ୍, ଷଟଡାଉନ୍ ପାଇଲେ ନିରାକରଣ।
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ସିଗ୍ନାଲ୍ ପଞ୍ଜୀକରଣ ପ୍ରଥମ await ପୂର୍ବରୁ ସିଂକ୍ରୋନସ୍ ଭାବରେ ସମ୍ପୃକ୍ତ, ଫେରଣ ପରେ ତୁରନ୍ତ ଉପସ୍ଥିତ ସିଗ୍ନାଲ୍ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା କ୍ୟୁରେ ଯୁକ୍ତ ହୋଇ ହରାଇବ ନାହିଁ।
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

  // ପ୍ରତ୍ୟେକ ସିଗ୍ନାଲ୍ ଅଲଗା ଅଲଗା ଇଞ୍ଜେକ୍ଟ କରି ଦୁଇଟି ଇଞ୍ଜେକ୍ଟିଂ ମଧ୍ୟରେ ଏକସିୟୁଟର ଚାଳିତ କରନ୍, ପ୍ରତ୍ୟେକ ଡିଲିଭେରୀ ଅଲଗା ଭାବରେ ପର୍ଯ୍ୟବେକ୍ଷିତ ହେବାର ନିଶ୍ଚିତତା।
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

ଡେମୋ ନିର୍ଦ୍ଧାରକ ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଚାଳିତ, ଆଉଟପୁଟ୍ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ଭଳି। `polled` ହେଉଛି ପୋଲିଂ ଥ୍ରେଡ୍ ପର୍ଯ୍ୟବେକ୍ଷିତ ଗୋଷ୍ଠୀ, ଅଧିକ ଅପେକ୍ଷା କଲେ ଦ୍ୱିତୀୟ ରିଲୋଡ୍ ଦେଖାଯିବ, ତେଣୁ `Some(1)` କିମ୍ବା `Some(2)` ହୋଇପାରେ।

## ଇଣ୍ଟରଫେସ୍

### ଦୀର୍ଘ-କାଳୀନ ସିଗ୍ନାଲ୍ ପ୍ରବାହ

`Signal<D>` ରେ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ଓ `close` ଅଛି।

- `open` କଠୋର ଭାବରେ ସେଟ୍ ଶୂନ୍ୟ ନହେବା ଓ ସମସ୍ତ ସିଗ୍ନାଲ୍ ବର୍ତ୍ତମାନ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା ସମ୍ପୂର୍ଣ୍ଣ ସମର୍ଥିତ ଯାଞ୍ଚ କରେ, ନହେଲେ ପ୍ରତ୍ୟେକ `SignalError::EmptySet` କିମ୍ବା `SignalError::Unsupported` ଫେରତ କରେ।
- `open_supported` ଆବେଦନ ସେଟ୍ ଓ ବ୍ୟାକେଣ୍ଡ୍ ସମର୍ଥନକୁ ଛେଦନିର୍ଣ୍ଣ କରେ, ଛେଦନିର୍ଣ୍ଣ ଶୂନ୍ୟ ହେଲେ `SignalError::Unsupported` ଫେରତ କରେ; `shutdown` ହେଉଛି `SignalSet::TERM`, `shutdown_all` ହେଉଛି `SignalSet::SHUTDOWN`, `reload` ହେଉଛି `SignalSet::RELOAD`।

### ଏକକ-ଥର ଅସିଂକ୍ରୋନସ୍ ଅପେକ୍ଷା

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ଓ `reload` ଏକ `await` ସମୟରେ ହ୍ୟାଣ୍ଡଲ୍ ଅର୍ମ୍ କରେ ଓ ଫେରଣ କିମ୍ବା କ୍ୟାନ୍ସେଲ୍ ସମୟରେ ମୁକ୍ତ କରେ। `wait_any` ଆବେଦନ ସେଟ୍ କଠୋର ଭାବରେ ଯାଞ୍ଚ କରେ, ଅନ୍ୟ ସୁବିଧା ଫଙ୍କସନ୍ ବର୍ତ୍ତମାନ ପ୍ଲାଟଫର୍ମରେ ସମର୍ଥିତ ଉପ-ସେଟ୍‌ରେ ସ୍ୱତଃ ଛାଣିଦିଏ।

### ଏକୀକୃତ ସର୍ଭିସ୍ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ

`Control<D>` ଗୋଟିଏ ରିଲୋଡ୍ ସେଟ୍ ଓ ଗୋଟିଏ ଷଟଡାଉନ୍ ସେଟ୍ ଏକମାତ୍ର ଲିସ୍ଟେନିଂ ହ୍ୟାଣ୍ଡଲ୍‌ରେ ମିଶାଏ।

- `open` ମୌଳିକ ସଂଯୋଗ ବ୍ୟବହାର କରେ: `SignalSet::SHUTDOWN` ଷଟଡାଉନ୍, `SignalSet::RELOAD` ରିଲୋଡ୍।
- `with_set` ସ୍ୱାଧୀନ ଦୁଇଟି ସେଟ୍ ଗ୍ରହଣ କରେ; ସଂଯୋଜନ ଶୂନ୍ୟ ହେଲେ `SignalError::EmptySet` ଫେରତ, ବ୍ୟାକେଣ୍ଡ୍ ଗୋଟିଏ ମଧ୍ୟ ସମର୍ଥନ ନକଲେ `SignalError::Unsupported` ଫେରତ।
- `set` ବାସ୍ତବରେ ଅର୍ମ୍ କରାଯାଇଥିବା ସିଗ୍ନାଲ୍ ସେଟ୍ ଫେରତ।
- `recv` ପରବର୍ତ୍ତୀ ଘଟଣା ଅପେକ୍ଷା କରେ, `ControlEvent::Reload` କିମ୍ବା `ControlEvent::Shutdown(SignalKind)` ଫେରତ। ସେଟ୍ ଛେଦନିର୍ଣ୍ଣ ଥିଲେ ସେହି ସିଗ୍ନାଲ୍ `Reload` ଭାବରେ ବିଚାର ହୁଏ, ତେଣୁ ସ୍ୱାଧୀନ ସେଟ୍ ଅସଂଗାମୀ ରହିବା ଉଚିତ, ନହେଲେ ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ରିଲୋଡ୍‌କୁ ଅବନୀତ ହେବ।
- `recv` ଗୁଡ଼ିହ `&mut self` ନେଇଥାଏ; ସମାନ ହ୍ୟାଣ୍ଡଲ୍‌ରୁ ଏକା ସମୟରେ ଦୁଇଟି `await` ଆରମ୍ଭ କରାଯାଇପାରିବ ନାହିଁ, ଏବଂ ଡ୍ରାଇଭର୍ କେବଳ ଗୋଟିଏ ୱେକ୍‌ଅପର୍ ପଞ୍ଜୀକରଣ କରେ ବୋଲି ଟାଇପ୍ ସିଷ୍ଟମ୍ ସୁନିଶ୍ଚିତ କରେ।
- `close` ଲିସ୍ଟେନିଂ ହ୍ୟାଣ୍ଡଲ୍ ମୁକ୍ତ କରେ।

### କ୍ରସ୍-ଥ୍ରେଡ୍ ଷଟଡାଉନ୍ ଓ ରିଲୋଡ୍ ଫ୍ଲାଗ୍

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ଏବଂ ବର୍ତ୍ତମାନର ଏକ୍ଜିକ୍ୟୁଟର୍‌ ସହିତ ବାନ୍ଧାଯାଇଥିବା `watch`, `watch_shutdown`, `watch_shutdown_all` ପ୍ରଦାନ କରେ।

`ReloadFlag` ହେଉଛି ଏକକ ଅଭିବୃଦ୍ଧ ଗୋଷ୍ଠୀ ଗଣନାକାରୀ, `new`, `epoch`, `trigger`, `changed`, `watch` ଓ `watch_set` ପ୍ରଦାନ କରେ। `changed(&mut seen)` ଗୋଷ୍ଠୀ ଆଗକୁ ବଢ଼ିଲେ ଯୁକ୍ତ ଡାମିନ୍ ଅପଡେଟ୍ କରି `true` ଫେରତ କରେ; କେତେକ ଥ୍ରେଡ୍ ପ୍ରତ୍ୟେକ ନିଜର ଯୁକ୍ତ ଡାମିନ୍ ରଖି ଏକ ରିଲୋଡ୍ ଅଲଗା ଭାବରେ ପର୍ଯ୍ୟବେକ୍ଷଣ କରେ, ଦୁଇଟି ପୋଲିଂ ମଧ୍ୟରେ ଆସିଥିବା ବହୁ ରିଲୋଡ୍ ଗୋଟିଏ ପର୍ଯ୍ୟବେକ୍ଷଣରେ ମିଶିଯାଏ, କିନ୍ତୁ ଗୋଷ୍ଠୀ ମାନ ହରାଇବ ନାହିଁ।

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ଏବଂ `watch_control_with` `SignalWatch` ଫେରାଏ। `watch_control_with` `ControlEvent` ଅନୁସାରେ କଲବ୍ୟାକ୍ କରେ, ଯାହା ସିଙ୍କ୍ରୋନସ୍ ଭାବେ `Control` ଖୋଲି ପ୍ରତ୍ୟେକ ଇଭେଣ୍ଟକୁ କ୍ରମେ ଫରୱାର୍ଡ କରିବା ସହ ସମତୁଲ୍ୟ। `SignalWatch` ବିନଷ୍ଟ ହେବାବେଳେ ଟାସ୍କ୍‌କୁ ପୃଥକ କରି ଲିସେନିଂକୁ ପ୍ରଭାବଶାଳୀ ରଖେ; `cancel`, `abort` କିମ୍ବା `is_finished` କଲ୍ କରି ସକ୍ରିୟ ଭାବେ ଅସ୍ତ୍ରୋଦ୍ଧୃତି ଉତ୍ସର୍ପଣ କରି ଏବଂ ସ୍ଥିତି ପୃଷ୍ଟା କରି ମଧ୍ୟ ସମ୍ଭବ।

### ଚ୍ୟାନେଲ୍ ବ୍ରିଜ୍

`chan` ଫିଚର୍ ସକ୍ରିୟ କଲେ, ସିଗ୍ନାଲ୍‌କୁ `hio_chan` ଆସିଙ୍କ୍ରୋନସ୍ ଧାରା ଭାବେ ଫରୱାର୍ଡ କରାଯାଇପାରେ।

- `watch_to_chan` ସିଗ୍ନାଲ୍ ସେଟ୍‌କୁ ଖୋଲି ପ୍ରତ୍ୟେକ `SignalKind`କୁ କଲର୍ ଦ୍ୱାରା ଯୋଗାଇଥିବା `MAsyncTx`ରେ ଲେଖେ।
- `watch_chan` `SignalKindChan` ଫେରାଏ, ଅର୍ଥାତ୍ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`।
- `watch_control_chan` `ControlChan` ଫେରାଏ, ଅର୍ଥାତ୍ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`।
- `watch_shutdown_close` ଏବଂ `watch_shutdown_all_close` ଲିସେନିଂ ହ୍ୟାଣ୍ଡଲ୍ ସହିତ ଚ୍ୟାନେଲ୍ କ୍ଲୋଜ୍ ହ୍ୟାଣ୍ଡଲ୍ ମଧ୍ୟ ଫେରାଏ, ଯାହା ଶଟ୍‌ଡାଉନ୍ ସମୟରେ ଡାଉନଷ୍ଟ୍ରିମ୍‌କୁ ସୂଚନା ଦେବା ପାଇଁ ବ୍ୟବହୃତ ହୁଏ; ପ୍ରଥମ ଡେଲିଭରି, ବ୍ୟାକଏଣ୍ଡ ତ୍ରୁଟି, କିମ୍ବା ଲିସେନିଂ ବାତିଲ/ବନ୍ଧନ—କେବଳ ଯେକୌଣସି ଘଟଣାରେ କ୍ଲୋଜ୍ ବ୍ରଡ୍‌କାଷ୍ଟ ହୁଏ।

ରିସିଭର୍ ପକ୍ଷର ସମସ୍ତ ହ୍ୟାଣ୍ଡଲ୍ ମୁକ୍ତ ହେବା କିମ୍ବା `SignalWatch::cancel`/`abort` କଲ୍ ହେବା ପରେ, ଫରୱାର୍ଡିଂ ଟାସ୍କ୍ ପରବର୍ତ୍ତୀ ଡେଲିଭରି ସମୟରେ ସମାପ୍ତ ହୁଏ।

### ତ୍ରୁଟି

`SignalError` ଚାରୁ ପ୍ରକାରର ସ୍ଥିତିକୁ ପୃଥକ କରେ: `Io` ନିମ୍ନସ୍ତରୀୟ ସିଷ୍ଟମ୍ ତ୍ରୁଟିକୁ ସ୍ୱଚ୍ଛ ଭାବେ ଫରୱାର୍ଡ କରେ, `EmptySet` ଖାଲି ସିଗ୍ନାଲ୍ ସେଟ୍ ସୂଚାଏ, `Unsupported` ବ୍ୟାକଏଣ୍ଡ ଦ୍ୱାରା ଅନୁରୋଧିତ ସିଗ୍ନାଲ୍ ସମର୍ଥିତ ନୁହେଁ ବୋଲି ସୂଚାଏ, ଏବଂ `NoRuntime` ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍ `hio_exec` ଏକ୍ଜିକ୍ୟୁସନ୍ କଣ୍ଟେକ୍ସ୍‌ରେ ନାହିଁ ବୋଲି ସୂଚାଏ; ଏହା `From<SignalError> for io::Error` ମଧ୍ୟ ଲାଗୁ କରେ।

## ପ୍ରଦର୍ଶନ ମୂଲ୍ୟାନ୍ତକଣର ବିସ୍ତୃତ ବିବରଣୀ

${ ./bench/detail.md }
