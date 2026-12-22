# hio_signal

hio ਦੀ ਕ੍ਰਾਸ-ਪਲੇਟਫਾਰਮ ਪ੍ਰੋਸੈਸ ਸਿਗਨਲ ਨਿਗਰਾਨੀ, ਹੌਟ ਰੀਲੋਡ ਅਤੇ ਸੁਚਾਰੂ ਸ਼ਟਡਾਊਨ ਲਾਇਬ੍ਰੇਰੀ।

ਵੱਖ-ਵੱਖ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਨੀਚਲੇ ਪੱਧਰ 'ਤੇ `hio_trait::SignalDriver` ਰਾਹੀਂ ਬਾਹਰੀ ਤੌਰ 'ਤੇ ਇੱਕ ਸਮਾਨ ਸਿਗਨਲ ਕਾਂਟ੍ਰੈਕਟ ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ। ਇਸ ਦੇ ਉੱਪਰ, `hio_signal` ਪਲੇਟਫਾਰਮ ਭਿੰਨਤਾਵਾਂ ਨੂੰ ਲੁਕਾ ਕੇ ਸਥਾਈ ਬਹੁ-ਸਿਗਨਲ ਸਟ੍ਰੀਮਾਂ, ਇੱਕ-ਬਾਰੀ ਅਸਿੰਕਰੋਨਸ ਉਡੀਕ, ਸਮਾਨ ਸਰਵਿਸ ਕੰਟਰੋਲ ਫਲੋ `Control`, ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਲੌਕ-ਰਹਿਤ ਰੀਲੋਡ ਅਤੇ ਸ਼ਟਡਾਊਨ ਫਲੈਗ, ਅਤੇ ਸਿੰਕਰਨ-ਸ਼ੁਸ਼ੋਭਿਤ ਕਾਲਬੈਕ ਨਿਗਰਾਨੀ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਰੀਲੋਡ ਅਤੇ ਥਮਾਉਣ ਕਾਨੂੰਨ ਦੇ ਪੱਧਰ 'ਤੇ ਹੀ ਦੋ ਐਕਸਕਲੂਸਿਵ ਸਿਗਨਲ ਸੈੱਟ ਹਨ: Unix `SIGHUP` ਨਾਲ ਰੀਲੋਡ ਕਰਦਾ ਹੈ, Windows ਕੰਟਰੋਲ ਕਰਨ ਵਾਲੇ ਕਲੋਜ਼ ਇਵੈਂਟ ਨਾਲ ਥਮਾਉਂਦਾ ਹੈ। ਇਸ ਲਈ ਡੈਮਨ ਪ੍ਰਕਿਰਿਆ ਵਿੰਡੋ ਕਲੋਜ਼ ਨੂੰ ਹਾਟ ਰੀਲੋਡ ਦੇ ਤੌਰ 'ਤੇ ਗਲਤ ਨਹੀਂ ਸਮਝੇਗੀ, ਅਤੇ ਨਾ ਹੀ ਹੈਂਗਅਪ ਨੂੰ ਥਮਾਉਣ ਦੇ ਤੌਰ 'ਤੇ ਗਲਤ ਸਮਝੇਗੀ।

`watch_with`, `ShutdownFlag::watch` ਜਾਂ `ReloadFlag::watch` ਨੂੰ ਕਾਲ ਕਰਨਾ ਵਾਪਸੀ ਤੋਂ ਪਹਿਲਾਂ ਆਪਰੇਟਿੰਗ ਸਿਸਟਮ ਸਿਗਨਲ ਹੈਂਧਲਰ ਰਜਿਸਟਰੀਕੇਸ਼ਨ ਨੂੰ ਸਿੰਕਰੋਨਾਈਜ਼ਡ ਰੂਪ ਵਿੱਚ ਪੂਰਾ ਕਰਦਾ ਹੈ। ਸਿਗਨਲ ਜਦੋਂ ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ ਤੁਰੰਤ ਪਹੁੰਚਦਾ ਹੈ, ਇਹ ਬੇਕੰਡ ਦੁਆਰਾ ਹੈਂਡਲ ਕੁਐਂਟ ਵਿੱਚ ਪਾ ਦਿੱਤਾ ਜਾਵੇਗਾ, ਅਸੰਕਲਪ ਕਾਰਜ ਦੀ ਪਹਿਲੀ ਸਕੈਡਿਊਲਿੰਗ ਤੋਂ ਪਹਿਲਾਂ ਦੀ ਵਿੰਡੋ ਦੇ ਦੌਰਾਨ ਨਹੀਂ ਲੁਪਤ ਹੋਵੇਗਾ।

## ਪ੍ਰਦਰਸ਼ਨ ਮੁਲਾਂਕਣ

${ ./bench.md }

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਬਿਨਾਂ ਪਲੇਟਫਾਰਮ-ਸ਼ਰਤੀ ਕੰਪਾਈਲੇਸ਼ਨ: ਸਭ ਕੁਝ `SignalDriver` ਅਤੇ `SignalSet` ਲਈ ਇੱਕੋ ਜਿਹਾ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ; ਕੇਵਲ `chan` ਫੀਚਰ (ਡਿਫੌਲਟ 'ਤੇ ਬੰਦ) `hio_chan` ਚੈਨਲ ਬ੍ਰਿਜ ਨੂੰ ਨਿਯੰਤਰਿਤ ਕਰਦਾ ਹੈ।
- ਲਗਾਤਾਰ ਵੇਟ ਵਿੱਚ ਸਿਗਨਲ ਨਹੀਂ ਲੁਪਤ ਹੁੰਦੇ: `Signal` ਜੀਵਨ ਕਾਲ ਦੌਰਾਨ ਲਗਾਤਾਰ ਸਬਸਕਰਾਈਬ ਕੀਤੇ ਸਿਗਨਲਾਂ ਨੂੰ ਲਾਕ ਕਰਕੇ ਰੱਖਦਾ ਹੈ, ਦੋ `recv` ਦੇ ਦਰਮਿਆਨ ਪਹੁੰਚਣ ਵਾਲੇ ਇਵੈਂਟ ਹੇਠਾਂ ਆਉਣ ਵਾਲੇ ਵੇਟ 'ਤੇ ਤੁਰੰਤ ਵਾਪਸੀ ਕਰਦੇ ਹਨ。
- ਸਦਭਾਵਨਾ ਕੰਟਰੋਲ ਫਲੋ: `Control` ਇੱਕ ਵਾਰ ਦੇ `recv` ਦੇ ਨਾਲ ਨਾਲ ਰੀਲੋਡ ਅਤੇ ਥਮਾਉਣ ਸਿਗਨਲ ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ, ਸਿਗਨਲ ਕੈਟੇਗਰੀ ਦੇ ਅਨੁਸਾਰ `ControlEvent` ਵਿੱਚ ਪਾਰਸ ਕਰਦਾ ਹੈ; ਜਦੋਂ ਇੱਕ ਹੀ ਸਿਗਨਲ ਦੋਨਾਂ ਸੈੱਟਾਂ ਵਿੱਚ ਦਿੱਤਾ ਹੋਵੇ ਤਾਂ ਇਸਨੂੰ ਰੀਲੋਡ ਦੇ ਤੌਰ 'ਤੇ ਸੰਭਾਲਿਆ ਜਾਂਦਾ ਹੈ。
- ਕਰੋਸ-ਥ੍ਰੈਡ ਲਾਕ-ਫਰੀ ਪਾਲਿੰਗ: `ShutdownFlag` ਇੱਕ-ਬੀਟ ਐਟਾਮਿਕ ਸਟੇਟਸ ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਥਮਾਉਣ ਹੋਈ ਹੈ ਜਾਂ ਨਹੀਂ ਅਤੇ ਖਾਸ `SignalKind` ਨੂੰ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ, `ReloadFlag` ਮੋਨੋਟੋਨਿਕ ਤੌਰ 'ਤੇ ਵੱਧਦੀ ਐਪੋਕ ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਬਹੁਤ ਸਾਰੇ ਥ੍ਰੈਡਾਂ ਨੂੰ ਅਲੱਗ-ਅਲੱਗ ਕਰਸਰ ਸੰਭਾਲਣ ਲਈ ਰੀਲੋਡ ਦੀ ਪਰੀਕਸ਼ਾ ਕਰਦਾ ਹੈ。
- ਸਿੰਕਰਨ-ਸ਼ੁਸ਼ੋਭਿਤ ਰੇਸ-ਕੰਡੀਸ਼ਨ ਰੋਕਥਾਮ: ਬੈਕਐਂਡ ਨਿਗਰਾਨੀ ਟਾਸਕ ਬਣਾਉਣ ਤੋਂ ਪਹਿਲਾਂ ਹੀ ਚਾਲੂ ਕਰ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ; ਜੇ ਮੌਜੂਦਾ ਥ੍ਰੈਡ 'ਤੇ `hio_exec` ਐਗਜ਼ੀਕਿਊਟਰ ਨਹੀਂ ਚਲ ਰਿਹਾ ਹੈ, ਤਾਂ ਹੈਂਡਲ ਤੁਰੰਤ ਛੁੱਟਾ ਕੇ `SignalError::NoRuntime` ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

## ਫਾਈਲ ਅਮਲਾਂ

| ਫਾਈਲ                | ਸਮੱਗਰੀ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ਪੈਕੇਜ-ਪੱਧਰ ਦੇ ਸੰਖੇਪ ਵਿਵਰਣ ਅਤੇ ਪਬਲਿਕ ਸਿੰਬੋਲ ਐਕਸਪੋਰਟ।                                                            |
| `src/error.rs`      | `SignalError` ਦੇ ਭੁਲੇਖੇ ਦੀ ਪਰਿਭਾਸ਼ਾ ਅਤੇ `io::Error` ਟ੍ਰਾਂਜ਼ਿਸ਼ਨ।                                         |
| `src/signal.rs`     | ਸਥਾਈ ਸਿਗਨਲ ਵਹਾਈ `Signal`, ਇੱਕ-ਵਾਰ ਅਸੰਕਲਪ ਵੇਟ ਅਤੇ ਸਦਭਾਵਨਾ ਕੰਟਰੋਲ ਫਲੋ `Control`।                         |
| `src/flag.rs`       | ਥਮਾਉਣ ਫਲਾਗ `ShutdownFlag`, ਰੀਲੋਡ ਐਪੋਕ `ReloadFlag`, ਕਾਰਜ ਰੱਖਿਆ `SignalWatch` ਅਤੇ ਕਾਲਬਾਕ ਨਿਗਰਾਨੀ。 |
| `src/chan.rs`       | `chan` ਫੀਚਰ 'ਚ ਚੈਨਲ ਬ੍ਰਿਜ, ਜੋ ਸਿਗਨਲਾਂ ਨੂੰ `hio_chan` ਸਟ੍ਰੀਮ ਵਜੋਂ ਡਿਲੀਵਰ ਕਰਦਾ ਹੈ।                              |
| `examples/watch.rs` | ਸਿਮੂਲੇਟਡ ਬੇਕੰਡ 'ਤੇ ਸਦਭਾਵਨਾ ਕੰਟਰੋਲ ਫਲੋ, ਰੀਲੋਡ ਐਪੋਕ ਪਾਲਿੰਗ ਅਤੇ ਥਮਾਉਣ ਫਲਾਗ ਨੂੰ ਚਲਾਉਣ ਦਾ ਪ੍ਰਦਰਸ਼ਨ。                          |

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

```rust
//! ਤੈਅ ਸਿਮੂਲੇਟਡ ਬੇਕੰਡ 'ਤੇ ਸਦਭਾਵਨਾ ਸੇਵਾ ਕੰਟਰੋਲ ਫਲੋ ਚਲਾਉਣਾ: ਇੱਕ ਹੀ [`Control`] ਹੈਂਡਲ ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਰੀਲੋਡ ਅਤੇ ਥਮਾਉਣ ਇਵੈਂਟ ਵੰਡਣਾ,
//! [`ReloadFlag`] ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਕਰੋਸ-ਥ੍ਰੈਡ ਰੀਲੋਡ ਐਪੋਕ ਦਾ ਪਤਾ ਲਗਾਉਣਾ, [`ShutdownFlag`] ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਥਮਾਉਣ ਸਿਗਨਲ ਨੂੰ ਰਿਕਾਰਡ ਕਰਨਾ。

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

/// ਪਾਲਿੰਗ ਥ੍ਰੈਡ ਰੀਲੋਡ ਸਿਗਨਲ ਦੀ ਵੇਟ ਕਰਨ ਦੀ ਟਾਈਮਾਉਟ ਦੀ ਸੀਮਾ।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ਦੋਨਾਂ ਫਲਾਗ ਸ਼ੇਅਰ ਕੀਤੇ ਐਟਾਮਿਕ ਸਟੇਟਸ ਹਨ, ਕਾਰਜਕਰਤਾ ਥ੍ਰੈਡ ਅਲੱਗ-ਅਲੱਗ ਕਰਸਰ ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਰੀਲੋਡ ਐਪੋਕ ਦੀ ਪਰੀਕਸ਼ਾ ਕਰ ਸਕਦੇ ਹਨ, ਐਕਜ਼ੀਕਉਟਰ ਲਗਾਤਾਰ
  // ਨਿਗਰਾਨੀ ਹੈਂਡਲ ਸੰਭਾਲਦਾ ਹੈ; ਥ੍ਰੈਡ ਸ਼ੁਰੂ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਸ਼ੁਰੂਆਤੀ ਐਪੋਕ ਪੜ੍ਹਨਾ, ਤਾਂ ਜੋ ਥ੍ਰੈਡ ਦੇ ਦੇਰ ਨਾਲ ਸ਼ੁਰੂ ਹੋਣ 'ਤੇ ਪਹਿਲੇ ਰੀਲੋਡ ਨੂੰ ਨਹੀਂ ਛੁੱਟੇਗਾ。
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

  // ਇੱਕ ਹੀ ਕੰਟਰੋਲ ਹੈਂਡਲ ਦੋ ਪ੍ਰਕਾਰ ਦੇ ਸਿਗਨਲਾਂ ਨੂੰ ਨਾਲ ਨਾਲ ਸੰਭਾਲਦਾ ਹੈ: ਰੀਲੋਡ ਪ੍ਰਾਪਤ ਕਰਨ 'ਤੇ ਲਗਾਤਾਰ ਚੱਲਦਾ ਹੈ, ਥਮਾਉਣ ਪ੍ਰਾਪਤ ਕਰਨ 'ਤੇ ਬਾਹਰ ਆ ਜਾਂਦਾ ਹੈ。
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ਸਿਗਨਲ ਰਜਿਸਟਰੀਕੇਸ਼ਨ ਪਹਿਲੇ await ਤੋਂ ਪਹਿਲਾਂ ਸਿੰਕਰੋਨਾਈਜ਼ਡ ਰੂਪ ਵਿੱਚ ਪੂਰੀ ਹੁੰਦੀ ਹੈ, ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ ਤੁਰੰਤ ਪਹੁੰਚਣ ਵਾਲੇ ਸਿਗਨਲਾਂ ਨੂੰ ਬੇਕੰਡ ਦੁਆਰਾ ਕਤਾਰ ਵਿੱਚ ਪਾ ਦਿੱਤਾ ਜਾਵੇਗਾ ਅਤੇ ਨਹੀਂ ਲੁਪਤ ਹੋਵੇਗਾ。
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

  // ਸਿਗਨਲ ਇੱਕ-ਇੱਕ ਕਰਕੇ ਇੰਜੈਕਟ ਕਰੋ ਅਤੇ ਦੋਵਾਂ ਇੰਜੈਕਸ਼ਨਾਂ ਦੇ ਦਰਮਿਆਨ ਐਕਜ਼ੀਕਉਟਰ ਨੂੰ ਚਲਾਵੋ, ਇਹ ਤਸਦੀਕ ਕਰਦਾ ਹੈ ਕਿ ਹਰੇਕ ਡੇਲੀਵਰੀ ਨੂੰ ਵਿਅਕਤੀਗਤ ਤੌਰ 'ਤੇ ਨਿਰੀਖਣ ਕੀਤਾ ਜਾਂਦਾ ਹੈ。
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

ਪ੍ਰਦਰਸ਼ਨ ਤੈਅ ਸਿਮੂਲੇਟਡ ਬੇਕੰਡ 'ਤੇ ਚਲਦਾ ਹੈ, ਆਉੱਟਦਾ ਰੂਪ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ਵਰਗਾ ਹੈ। `polled` ਪਾਲਿੰਗ ਥ੍ਰੈਡ ਦੁਆਰਾ ਨਿਰੀਖਣ ਕੀਤੀ ਐਪੋਕ ਹੈ, ਦੂਜੇ ਰੀਲੋਡ ਨੂੰ ਦੇਖਣ ਲਈ ਵੱਧ ਦੇਰ ਵੇਟ ਕਰਨੀ ਪੈਂਦੀ ਹੈ, ਇਸ ਲਈ ਇਹ `Some(1)` ਜਾਂ `Some(2)` ਹੋ ਸਕਦਾ ਹੈ。

## ਇੰਟਰਫੇਸ

### ਸਥਾਈ ਸਿਗਨਲ ਵਹਾਈ

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ਅਤੇ `close` ਪੇਸ਼ ਕਰਦਾ ਹੈ。

- `open` ਸੈੱਟ ਖਾਲੀ ਨਾ ਹੋਣ ਅਤੇ ਸਾਰੇ ਸਿਗਨਲਾਂ ਦੇ ਮੌਜੂਦਾ ਬੇਕੰਡ ਦੁਆਰਾ ਸਪੋਰਟ ਕੀਤੇ ਜਾਣ ਦੀ ਸ਼ਾਟੀ ਪਰੀਕਸ਼ਾ ਕਰਦਾ ਹੈ, ਨਹੀਂ ਤਾਂ ਅਲੱਗ-ਅਲੱਗ `SignalError::EmptySet` ਜਾਂ `SignalError::Unsupported` ਵਾਪਸ ਕਰਦਾ ਹੈ。
- `open_supported` ਬਾਹਰੀ ਸੈੱਟ ਅਤੇ ਬੇਕੰਡ ਯੋਗਤਾ ਦਾ ਇੰਤਰਾਜ਼ ਕਰਦਾ ਹੈ, ਇੰਤਰਾਜ਼ ਖਾਲੀ ਹੋਣ 'ਤੇ `SignalError::Unsupported` ਵਾਪਸ ਕਰਦਾ ਹੈ; `shutdown` `SignalSet::TERM` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ, `shutdown_all` `SignalSet::SHUTDOWN` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ, `reload` `SignalSet::RELOAD` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ。

### ਇੱਕ-ਵਾਰ ਅਸੰਕਲਪ ਵੇਟ

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ਅਤੇ `reload` ਇੱਕ ਵਾਰ ਦੇ `await` ਦੌਰਾਨ ਹੈਂਡਲ ਨੂੰ ਹਥਿਆਰ ਕਰਦੇ ਹਨ ਅਤੇ ਵਾਪਸੀ ਜਾਂ ਰਦ ਕਰਨ 'ਤੇ ਛੱਡ ਦਿੰਦੇ ਹਨ। `wait_any` ਇਨਟ ਸੈੱਟ ਦੀ ਸ਼ਾਟੀ ਪਰੀਕਸ਼ਾ ਕਰਦਾ ਹੈ, ਬਾਕੀ ਸੁਵਿਧਾ ਫੰਕਸ਼ਨ ਮੌਜੂਦਾ ਪਲੇਟਫਾਰਮ ਦੁਆਰਾ ਸਪੋਰਟ ਕੀਤੇ ਜਾਣ ਵਾਲੇ ਸਬਸੈੱਟ ਵਿੱਚ ਆਪਣੇ ਆਪ ਫਿਲਟਰ ਕਰਦੇ ਹਨ。

### ਸਦਭਾਵਨਾ ਸੇਵਾ ਕੰਟਰੋਲ ਫਲੋ

`Control<D>` ਇੱਕ ਰੀਲੋਡ ਸੈੱਟ ਅਤੇ ਇੱਕ ਥਮਾਉਣ ਸੈੱਟ ਨੂੰ ਇੱਕ ਹੀ ਨਿਗਰਾਨੀ ਹੈਂਡਲ ਵਿੱਚ ਜੋੜਦਾ ਹੈ。

- `open` ਡਿਫੌਲਟ ਰੂਪਾਂਤਰਣ ਦੀ ਵਰਤੋਂ ਕਰਦਾ ਹੈ: `SignalSet::SHUTDOWN` ਥਮਾਉਣ, `SignalSet::RELOAD` ਰੀਲੋਡ。
- `with_set` ਕਸਟਮ ਦੋ ਸੈੱਟ ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ; ਜੋੜ ਖਾਲੀ ਹੋਣ 'ਤੇ `SignalError::EmptySet` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਬੇਕੰਡ ਇੱਕ ਵੀ ਨਾ ਸਪੋਰਟ ਕਰਨ 'ਤੇ `SignalError::Unsupported` ਵਾਪਸ ਕਰਦਾ ਹੈ。
- `set` ਅਸਲ ਵਿੱਚ ਹਥਿਆਰ ਕੀਤੇ ਸਿਗਨਲ ਸੈੱਟ ਵਾਪਸ ਕਰਦਾ ਹੈ。
- `recv` ਹੇਠਾਂ ਆਉਣ ਵਾਲੇ ਇਵੈਂਟ ਦੀ ਵੇਟ ਕਰਦਾ ਹੈ, `ControlEvent::Reload` ਜਾਂ `ControlEvent::Shutdown(SignalKind)` ਵਾਪਸ ਕਰਦਾ ਹੈ。 ਜਦੋਂ ਸੈੱਟਾਂ ਵਿੱਚ ਇੰਤਰਾਜ਼ ਹੋਵੇ ਤਾਂ ਉਹ ਸਿਗਨਲ `Reload` ਦੇ ਤੌਰ 'ਤੇ ਸੰਭਾਲਿਆ ਜਾਂਦਾ ਹੈ, ਇਸ ਲਈ ਕਸਟਮ ਸੈੱਟ ਅਲੱਗ ਰੱਖੇ ਜਾਣੇ ਚਾਹੀਦੇ ਹਨ, ਨਹੀਂ ਤਾਂ ਥਮਾਉਣ ਸਿਗਨਲ ਨੂੰ ਰੀਲੋਡ ਦੇ ਤੌਰ 'ਤੇ ਘੱਟ ਦਿੱਤਾ ਜਾਵੇਗਾ。
- `recv` `&mut self` ਲੈਂਦਾ ਹੈ, ਇੱਕੋ ਹੈਂਡਲ ਨਾਲ ਇੱਕੋ ਸਮੇਂ ਦੋ await ਸ਼ੁਰੂ ਨਹੀਂ ਕੀਤੇ ਜਾ ਸਕਦੇ; ਡ੍ਰਾਈਵਰ ਕੇਵਲ ਇੱਕ ਵੇਕਅਪਰ ਦਰਜ ਕਰੇਗਾ—ਇਹ ਕਾਂਟ੍ਰੈਕਟ ਟਾਈਪ ਸਿਸਟਮ ਦੁਆਰਾ ਸੁਨਿਸ਼ਚਿਤ ਹੈ।
- `close` ਨਿਗਰਾਨੀ ਹੈਂਡਲ ਨੂੰ ਛੱਡ ਦਿੰਦਾ ਹੈ。

### ਕਰੋਸ-ਥ੍ਰੈਡ ਥਮਾਉਣ ਅਤੇ ਰੀਲੋਡ ਫਲਾਗ

`ShutdownFlag` ਵਿੱਚ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ਅਤੇ ਮੌਜੂਦਾ ਐਗਜ਼ੀਕਿਊਟਰ ਨਾਲ ਜੁੜੇ ਹੋਏ `watch`, `watch_shutdown`, `watch_shutdown_all` ਹਨ।

`ReloadFlag` ਮੋਨੋਟੋਨਿਕ ਐਪੋਕ ਕਾਉਂਟਰ ਹੈ, `new`, `epoch`, `trigger`, `changed`, `watch` ਅਤੇ `watch_set` ਪੇਸ਼ ਕਰਦਾ ਹੈ。`changed(&mut seen)` ਐਪੋਕ ਅੱਗੇ ਵਧਣ 'ਤੇ ਕਰਸਰ ਨੂੰ ਅਪਡੇਟ ਕਰਦਾ ਹੈ ਅਤੇ `true` ਵਾਪਸ ਕਰਦਾ ਹੈ; ਬਹੁਤ ਸਾਰੇ ਥ੍ਰੈਡ ਅਲੱਗ-ਅਲੱਗ ਕਰਸਰ ਸੰਭਾਲ ਸਕਦੇ ਹਨ ਅਤੇ ਇੱਕ ਹੀ ਰੀਲੋਡ ਦਾ ਵਿਅਕਤੀਗਤ ਨਿਰੀਖਣ ਕਰ ਸਕਦੇ ਹਨ, ਦੋ ਪਾਲਿੰਗਾਂ ਦੇ ਦਰਮਿਆਨ ਪਹੁੰਚਣ ਵਾਲੇ ਬਹੁਤ ਸਾਰੇ ਰੀਲੋਡ ਇੱਕ ਨਿਰੀਖਣ ਵਿੱਚ ਜੁੜ ਜਾਂਦੇ ਹਨ, ਪਰ ਐਪੋਕ ਮੁੱਲ ਨਹੀਂ ਲੁਪਤ ਹੁੰਦਾ。

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ਅਤੇ `watch_control_with` ਵਾਪਸ `SignalWatch` ਕਰਦੇ ਹਨ। `watch_control_with` `ControlEvent` ਅਨੁਸਾਰ ਕਾਲਬੈਕ ਕਰਦਾ ਹੈ, `Control` ਨੂੰ ਸਿੰਕਰੋਨਸ ਤੌਰ 'ਤੇ ਖੋਲ੍ਹ ਕੇ ਹਰ ਘਟਨਾ ਨੂੰ ਅੱਗੇ ਫਾਰਵਰਡ ਕਰਨ ਦੇ ਬਰਾਬਰ ਹੈ। `SignalWatch` ਦੇ ਡਿਸਟ੍ਰਕਟ ਹੋਣ 'ਤੇ ਟਾਸਕ ਵੱਖ ਹੋ ਜਾਂਦਾ ਹੈ ਪਰ ਨਿਗਰਾਨੀ ਚਾਲੂ ਰਹਿੰਦੀ ਹੈ; `cancel`, `abort` ਜਾਂ `is_finished` ਕਾਲ ਕਰਕੇ ਨਿਗਰਾਨੀ ਨੂੰ ਸਰਗਰਮੀ ਨਾਲ ਰੱਦ ਜਾਂ ਸਥਿਤੀ ਜਾਂਚ ਵੀ ਕੀਤੀ ਜਾ ਸਕਦੀ ਹੈ।

### ਚੈਨਲ ਬ੍ਰਿਜ

`chan` ਫੀਚਰ ਚਾਲੂ ਹੋਣ ਤੋਂ ਬਾਅਦ, ਸਿਗਨਲਾਂ ਨੂੰ `hio_chan` ਅਸਿੰਕਰੋਨਸ ਸਟ੍ਰੀਮ ਵਜੋਂ ਫਾਰਵਰਡ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।

- `watch_to_chan` ਸਿਗਨਲ ਸੈੱਟ ਖੋਲ੍ਹਦਾ ਹੈ ਅਤੇ ਹਰ `SignalKind` ਨੂੰ ਕਾਲਰ ਵੱਲੋਂ ਦਿੱਤੇ `MAsyncTx` ਵਿੱਚ ਲਿਖਦਾ ਹੈ।
- `watch_chan` ਵਾਪਸ `SignalKindChan` ਕਰਦਾ ਹੈ, ਅਰਥਾਤ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`।
- `watch_control_chan` ਵਾਪਸ `ControlChan` ਕਰਦਾ ਹੈ, ਅਰਥਾਤ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`।
- `watch_shutdown_close`, `watch_shutdown_all_close` ਨਿਗਰਾਨੀ ਹੈਂਡਲ ਅਤੇ ਚੈਨਲ ਕਲੋਜ਼ ਹੈਂਡਲ ਦੋਵੇਂ ਵਾਪਸ ਕਰਦੇ ਹਨ, ਤਾਂ ਜੋ ਸ਼ਟਡਾਊਨ ਵੇਲੇ ਡਾਊਨਸਟ੍ਰੀਮ ਨੂੰ ਸੂਚਿਤ ਕੀਤਾ ਜਾ ਸਕੇ; ਪਹਿਲੀ ਡਿਲੀਵਰੀ, ਬੈਕਐਂਡ ਗਲਤੀ ਜਾਂ ਨਿਗਰਾਨੀ ਰੱਦ/ਬੰਦ ਹੋਣ 'ਤੇ ਕਲੋਜ਼ ਸੰਕੇਤ ਬ੍ਰੌਡਕਾਸਟ ਹੁੰਦਾ ਹੈ।

ਰਿਸੀਵਰ ਪਾਸੇ ਸਾਰੇ ਰਿਊਰਸ ਜਾਰੀ ਹੋ ਜਾਣ ਜਾਂ `SignalWatch::cancel`/`abort` ਕਾਲ ਹੋ ਜਾਣ ਤੋਂ ਬਾਅਦ, ਫਾਰਵਰਡਿੰਗ ਟਾਸਕ ਅਗਲੀ ਡਿਲੀਵਰੀ 'ਤੇ ਸਮਾਪਤ ਹੋ ਜਾਂਦਾ ਹੈ।

### ਭੁਲੇਖੇ

`SignalError` ਚਾਰ ਕਿਸਮਾਂ ਦੀਆਂ ਸਥਿਤੀਆਂ ਵਿੱਚ ਵੱਖ ਕਰਦਾ ਹੈ: `Io` ਨੀਚਲੇ ਪੱਧਰ ਦੀਆਂ ਸਿਸਟਮ ਗਲਤੀਆਂ ਨੂੰ ਪਾਰਦਰਸ਼ੀ ਢੰਗ ਨਾਲ ਫਾਰਵਰਡ ਕਰਦਾ ਹੈ, `EmptySet` ਖਾਲੀ ਸਿਗਨਲ ਸੈੱਟ ਦਰਸਾਉਂਦਾ ਹੈ, `Unsupported` ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ ਬੈਕਐਂਡ ਅਨੁਰੋਧਿਤ ਸਿਗਨਲ ਨੂੰ ਸਮਰਥਨ ਨਹੀਂ ਦਿੰਦਾ, ਅਤੇ `NoRuntime` ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ ਮੌਜੂਦਾ ਥ੍ਰੈਡ `hio_exec` ਐਗਜ਼ੀਕਿਊਸ਼ਨ ਕੰਟੈਕਸਟ ਵਿੱਚ ਨਹੀਂ ਹੈ; ਇਹ `From<SignalError> for io::Error` ਵੀ ਲਾਗੂ ਕਰਦਾ ਹੈ।

## ਪ੍ਰਦਰਸ਼ਨ ਮੁਲਾਂਕਣ ਦਾ ਵੇਰਵਾ

${ ./bench/detail.md }
