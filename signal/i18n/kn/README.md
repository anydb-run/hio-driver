# hio_signal

hio ನ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್-ವ್ಯಾಪಿ ಪ್ರಕ್ರಿಯಾ ಸಂಕೇತ ನಿಗಾ, ಹಾಟ್-ರೀಲೋಡ್ ಮತ್ತು ಸುಗಮ ಶಟ್‌ಡೌನ್ ಲೈಬ್ರರಿ.

ಅಡಿಪಾಯದ ವಿಭಿನ್ನ ಕಾರ್ಯಾಚರಣಾ ವ್ಯವಸ್ಥೆಗಳು `hio_trait::SignalDriver` ಮೂಲಕ ಏಕೀಕೃತ ಸಂಕೇತ ಒಪ್ಪಂದವನ್ನು ಹೊರಗೆ ಒದಗಿಸುತ್ತವೆ. ಇದರ ಮೇಲೆ, `hio_signal` ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ವ್ಯತ್ಯಾಸಗಳನ್ನು ಮರೆಮಾಚಿ, ಸ್ಥಾಯಿ ಬಹು-ಸಂಕೇತ ಪ್ರವಾಹಗಳು, ಒಮ್ಮೆ ಮಾತ್ರ ನಡೆಯುವ ಅಸಿಂಕ್ರೋನಸ್ ಕಾಯುವಿಕೆ, ಏಕೀಕೃತ ಸೇವಾ ನಿಯಂತ್ರಣ ಪ್ರವಾಹ `Control`, ಥ್ರೆಡ್‌ಗಳ ನಡುವೆ ಲಾಕ್-ರಹಿತ ರೀಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಸಂಕೇತಗಳು, ಹಾಗೆಯೇ ಸಮಕಾಲೀನ ಸಂರಕ್ಷಣೆಯೊಂದಿಗೆ ಕಾಲ್‌ಬ್ಯಾಕ್ ನಿಗಾವನ್ನು ಒದಗಿಸುತ್ತದೆ.

ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಒಪ್ಪಂದ ಲೇಯರ್‌ನಲ್ಲಿ ಎರಡು ಪರಸ್ಪರ ವಿನಾಶಕಾರಿ ಸಿಗ್ನಲ್ ಸೆಟ್‌ಗಳಾಗಿವೆ: Unix `SIGHUP` ಬಳಸಿ ರಿಲೋಡ್ ಮಾಡುತ್ತದೆ, Windows ಕನ್ಸೋಲ್ ಮುಚ್ಚುವ ಘಟನೆ ಬಳಸಿ ಶಟ್‌ಡೌನ್ ಮಾಡುತ್ತದೆ. ಇದರಿಂದ ಡೀಮನ್ ಪ್ರಕ್ರಿಯೆ ಮುಚ್ಚುವ ಕಿಟಕಿಯನ್ನು ಹಾಟ್ ರಿಲೋಡ್ ಎಂದು ತಪ್ಪಾಗಿ ಪರಿಗಣಿಸುವುದಿಲ್ಲ, ಸ್ಪ್ಲೀಟ್ ಅನ್ನು ಶಟ್‌ಡೌನ್ ಎಂದು ತಪ್ಪಾಗಿ ಪರಿಗಣಿಸುವುದಿಲ್ಲ.

`watch_with`, `ShutdownFlag::watch` ಅಥವಾ `ReloadFlag::watch` ಕರೆಯುವುದು ರಿಟರ್ನ್ ಮೊದಲು ಆಪರೇಟಿಂಗ್ ಸಿಸ್ಟಮ್ ಸಿಗ್ನಲ್ ಹ್ಯಾಂಡ್ಲರ್ ನೋಂದಣಿಯನ್ನು ಸಿಂಕ್ರೋನಸ್‌ಾಗಿ ಪೂರ್ಣಗೊಳಿಸುತ್ತದೆ. ಸಿಗ್ನಲ್ ರಿಟರ್ನ್ ನಂತೆ ತಕ್ಷಣ ಬಂದರೂ, ಹಿಂಭಾಗದಿಂದ ಹ್ಯಾಂಡಲ್ ಕ್ಯೂ‌ಗೆ ರೇಂಗ್ ಆಗುತ್ತದೆ; ಅಸಿಂಕ್ರೋನಸ್ ಟಾಸ್ಕ್ ಮೊದಲ ಸ್ಕೆಡ್ಯೂಲಿಂಗ್ ಮೊದಲಿನ ವೈನ್ಡೋ ಅವಧಿಯಲ್ಲಿ ಕಳೆಯುವುದಿಲ್ಲ.

## ಕಾರ್ಯಕ್ಷಮತಾ ಮೌಲ್ಯಮಾಪನ

${ ./bench.md }

## ಮುಖ್ಯ ವೈಶಿಷ್ಟ್ಯಗಳು

- ಪ್ಲಾಟ್‌ಫಾರ್ಮ್-ನಿರಪೇಕ್ಷ ಕಂಡಿಷನಲ್ ಕಂಪೈಲೇಷನ್: `SignalDriver` ಮತ್ತು `SignalSet` ಗಳಿಗೆ ಏಕೀಕೃತವಾಗಿ ಬರೆಯಲಾಗುತ್ತದೆ; `hio_chan` ಚಾನೆಲ್ ಬ್ರಿಡ್ಜಿಂಗ್ ಅನ್ನು `chan` ಫೀಚರ್ (ಡೀಫಾಲ್ಟ್ ಆಗಿ ನಿಷ್ಕ್ರಿಯ) ಮಾತ್ರ ನಿಯಂತ್ರಿಸುತ್ತದೆ.
- ನಿರಂತರ ಏಟ್‌ನಲ್ಲಿ ಸಿಗ್ನಲ್ ಕಳೆಯುವುದಿಲ್ಲ: `Signal` ಆದ್ಯಾವಯದ ಜೀವನಕಾಲದಲ್ಲಿ ಸ್ಥಿರವಾಗಿ ಸಬ್‌ಸ್ಕ್ರೈಬ್ ಮಾಡಿದ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಲಾಚ್ ಮಾಡುತ್ತದೆ; ಎರಡು `recv` ಗ್ಯಾಪ್‌ಗಳ ನಡುವೆ ಬರುವ ಘಟನೆಗಳು ಮುಂದಿನ ಏಟ್‌ನಲ್ಲಿ ತಕ್ಷಣ ರಿಟರ್ನ್ ಆಗುತ್ತವೆ.
- ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ: `Control` ಒಂದೇ `recv` ಇಂದ ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಟ್ಟಿಗೆ ಸ್ವೀಕರಿಸುತ್ತದೆ, ಸಿಗ್ನಲ್ ಪ್ರಕಾರದ ಪ್ರಕಾರ `ControlEvent` ಆಗಿ ಪಾರ್ಸ್ ಮಾಡುತ್ತದೆ; ಒಂದೇ ಸಿಗ್ನಲ್ ಎರಡೂ ಸೆಟ್‌ಗಳಲ್ಲಿ ಒಂದೇ ಸಮಯದಲ್ಲಿದ್ದರೆ ರಿಲೋಡ್ ಆಗಿ ಸಂಸ್ಕರಿಸಲಾಗುತ್ತದೆ.
- ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಲಾಕ್-ಫ್ರೀ ಪಾಲಿಂಗ್: `ShutdownFlag` ಒಂದು-ಬೈಟ್ ಅಟಾಮಿಕ್ ಸ್ಟೇಟ್ ಬಳಸಿ ಶಟ್‌ಡೌನ್ ಆದಿದೆಯೇ ಮತ್ತು ನಿರ್ದಿಷ್ಟ `SignalKind` ನಮೂದಿಸುತ್ತದೆ; `ReloadFlag` ಏಕಮಾನ ಏರಿಕೆ ಜನರೇಶನ್ ಬಳಸಿ ಬಹು ಥ್ರೆಡ್‌ಗಳು ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್‌ಗಳನ್ನು ಪಾಲಿಸಿಕೊಂಡು ರಿಲೋಡ್ ಪರಿಶೀಲಿಸಲು ಅನುವು ಮಾಡಿಕೊಡುತ್ತದೆ.
- ಸಮಕಾಲೀನ ಸಂರಕ್ಷಣೆಯೊಂದಿಗೆ ರೇಸ್-ಕಂಡಿಷನ್ ತಡೆ: ಬ್ಯಾಕೆಂಡ್ ನಿಗಾವನ್ನು ಟಾಸ್ಕ್ ಸೃಷ್ಟಿಸುವ ಮೊದಲೇ ಸಕ್ರಿಯಗೊಳಿಸಲಾಗುತ್ತದೆ; ಪ್ರಸ್ತುತ ಥ್ರೆಡ್‌ನಲ್ಲಿ `hio_exec` ಎಕ್ಸಿಕ್ಯೂಟರ್ ನಡೆಯುತ್ತಿಲ್ಲದಿದ್ದರೆ, ಹ್ಯಾಂಡಲ್ ಅನ್ನು ತಕ್ಷಣ ಬಿಡುಗಡೆ ಮಾಡಿ `SignalError::NoRuntime` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.

## ಫೈಲ್ ಲೇಔಟ್

| ಫೈಲ್                | ವಿಷ್ಯ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ಪ್ಯಾಕೇಜ್-ಲ್ಯಾವ್ ಪ್ರಬಂಧ ಮತ್ತು ಪಬ್ಲಿಕ್ ಸಿಂಬಲ್ ಎಕ್ಸ್‌ಪೋರ್ಟ್‌ಗಳು.                                                            |
| `src/error.rs`      | `SignalError` ದೋಷ ವ್ಯಾಖ್ಯಾನ ಮತ್ತು `io::Error` ಟ್ರಾನ್ಸ್‌ಫಾರ್ಮ್‌ಗಳು.                                         |
| `src/signal.rs`     | ಸ್ಥಿರ ಸಿಗ್ನಲ್ ಪ್ರವಹ `Signal`, ಒನ್-ಟೈಮ್ ಅಸಿಂಕ್ರೋನಸ್ ಏಟ್ ಮತ್ತು ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ `Control`.                         |
| `src/flag.rs`       | ಶಟ್‌ಡೌನ್ ಫ್ಲಾಗ್ `ShutdownFlag`, ರಿಲೋಡ್ ಜನರೇಶನ್ `ReloadFlag`, ಟಾಸ್ಕ್ ಗಾರ್ಡ್ `SignalWatch` ಮತ್ತು ಕ್ಯಾಬ್‌ಬಾಕ್ ಮನವಣ್ಣ. |
| `src/chan.rs`       | `chan` ಫೀಚರ್‌ನಡಿಯಲ್ಲಿನ ಚಾನೆಲ್ ಬ್ರಿಡ್ಜಿಂಗ್; ಸಂಕೇತಗಳನ್ನು `hio_chan` ಪ್ರವಾಹವಾಗಿ ವಿತರಿಸುತ್ತದೆ.                              |
| `examples/watch.rs` | ಸಿಮ್ಯುಲೇಟೆಡ್ ಹಿಂಭಾಗದಲ್ಲಿ ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ, ರಿಲೋಡ್ ಜನರೇಶನ್ ಪಾಲಿಂಗ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಫ್ಲಾಗ್‌ಗಳ ಡೆಮೋ.                          |

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

```rust
//! ಖಚಿತ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದಲ್ಲಿ ಸಾಮಾನ್ಯ ಸರ್ವಿಸ್ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ ಚಾಲನೆ: ಒಂದೇ [`Control`] ಹ್ಯಾಂಡಲ್ ಇಂದ ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಘಟನೆಗಳನ್ನು ವಿತರಿಸುತ್ತದೆ,
//! [`ReloadFlag`] ಇಂದ ಕ್ರಾಸ್-ಥ್ರೆಡ್ ರಿಲೋಡ್ ಜನರೇಶನ್ ಟ್ರ್ಯಾಕ್ ಮಾಡಲಾಗುತ್ತದೆ, [`ShutdownFlag`] ಇಂದ ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್ ದಾಖಲಿಸಲಾಗುತ್ತದೆ.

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

/// ಪಾಲಿಂಗ್ ಥ್ರೆಡ್ ರಿಲೋಡ್ ಸಿಗ್ನಲ್ ಏಟ್ ಮಾಡುವುದಕ್ಕೆ ಸುಪರ್ಟೈಮ್ ಮಿತಿ.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ಎರಡೂ ಫ್ಲಾಗ್‌ಗಳು ಶೇರ್ಡ್ ಅಟಾಮಿಕ್ ಸ್ಟೇಟ್ ಆಗಿವೆ; ವರ್ಕರ್ ಥ್ರೆಡ್ ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್ ಬಳಸಿ ರಿಲೋಡ್ ಜನರೇಶನ್ ಪಾಲಿಸಿಕೊಳ್ಳಬಹುದು, ಎಕ್ಸೆಕ್ಯೂಟರ್ ಮುಂದುವರಿಸಿ
  // ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್ ಹೊಂದಿರುತ್ತದೆ; ಥ್ರೆಡ್ ಸ್ಟಾರ್ಟ್ ಮಾಡುವ ಮೊದಲು ಮೊದಲ ಜನರೇಶನ್ ಪಠಿಸಿ, ಥ್ರೆಡ್ ವಿಳಂಬದಿಂದ ಸ್ಟಾರ್ಟ್ ಆದಾಗ ಮೊದಲ ರಿಲೋಡ್ ಕಳೆಯುವುದನ್ನು ತಡೆಯಿರಿ.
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

  // ಒಂದೇ ಕಂಟ್ರೋಲ್ ಹ್ಯಾಂಡಲ್ ಎರಡು ಪ್ರಕಾರದ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಟ್ಟಿಗೆ ನಿರ್ವಹಿಸುತ್ತದೆ: ರಿಲೋಡ್ ಬಂದರೆ ಮುಂದುವರಿಸಿ ಚಲಿಸಿ, ಶಟ್‌ಡೌನ್ ಬಂದರೆ ನಿರ್ಗಮಿಸಿ.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ಸಿಗ್ನಲ್ ನೋಂದಣಿ ಮೊದಲ await ಮೊದಲು ಸಿಂಕ್ರೋನಸ್‌ಾಗಿ ಪೂರ್ಣಗೊಳ್ಳುತ್ತದೆ; ರಿಟರ್ನ್ ನಂತೆ ತಕ್ಷಣ ಬರುವ ಸಿಗ್ನಲ್ ಹಿಂಭಾಗದಿಂದ ಕ್ಯೂ ಮಾಡಲ್ಪಡುತ್ತದೆ, ಕಳೆಯುವುದಿಲ್ಲ.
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

  // ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಂದೊಂದಾಗಿ ಇಂಜೆಕ್ಟ್ ಮಾಡಿ ಮತ್ತು ಎರಡು ಇಂಜೆಕ್ಶನ್‌ಗಳ ನಡುವೆ ಎಕ್ಸೆಕ್ಯೂಟರ್‌ನ್ನು ಚಾಲಿಸಿ, ಪ್ರತಿ ಡೆಲಿವರಿ ಪ್ರತ್ಯೇಕವಾಗಿ ಅನ್ವೇಶಿಸಲ್ಪಡುವುದನ್ನು ಖಚಿತಪಡಿಸಿಕೊಳ್ಳಿ.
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

ಡೆಮೋ ಖಚಿತ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದಲ್ಲಿ ಚಾಲನೆಯಾಗುತ್ತದೆ; ಔಟ್‌ಪುಟ್ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ರೂಪದಲ್ಲಿದೆ. `polled` ಪಾಲಿಂಗ್ ಥ್ರೆಡ್ ಅನ್ವೇಶಿಸಿದ ಜನರೇಶನ್; ಹೆಚ್ಚು ಏಟ್‌ಮಾಡಿದರೆ ಎರಡನೇ ರಿಲೋಡ್ ಕಾಣುತ್ತದೆ, ಆದ್ದರಿಂದ `Some(1)` ಅಥವಾ `Some(2)` ಆಗಿರಬಹುದು.

## ಇಂಟರ್ಫೇಸ್

### ಸ್ಥಿರ ಸಿಗ್ನಲ್ ಪ್ರವಹ

`Signal<D>` ಗೆ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ಮತ್ತು `close` ಲಭ್ಯವಿದೆ.

- `open` ಸೆಟ್ ಕೂಡಲಿಲ್ಲ ಮತ್ತು ಎಲ್ಲ ಸಿಗ್ನಲ್‌ಗಳು ಪ್ರಸ್ತುತ ಹಿಂಭಾಗದಿಂದ ಬೆಂಬಲಿತವೆಂದು ಕಠಿಣ ಪರಿಶೀಲನೆ ಮಾಡುತ್ತದೆ; ಇಲ್ಲದಿದ್ದರೆ `SignalError::EmptySet` ಅಥವಾ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `open_supported` ಬೇಡಿಕೆ ಸೆಟ್ ಮತ್ತು ಹಿಂಭಾಗದ ಸಾಮರ್ಥ್ಯದ ಸಂಕೇತವನ್ನು ಲೆಕ್ಕಹಾಕುತ್ತದೆ; ಸಂಕೇತ ಖಾಲಿಯಾಗಿದ್ದಾಗ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ; `shutdown` `SignalSet::TERM` ಗೆ, `shutdown_all` `SignalSet::SHUTDOWN` ಗೆ, `reload` `SignalSet::RELOAD` ಗೆ ಅನುರೂಪ.

### ಒನ್-ಟೈಮ್ ಅಸಿಂಕ್ರೋನಸ್ ಏಟ್

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ಮತ್ತು `reload` ಒಂದೇ `await` ಅವಧಿಯಲ್ಲಿ ಹ್ಯಾಂಡಲ್ ಆರ್ಮ್ ಮಾಡಿ, ರಿಟರ್ನ್ ಅಥವಾ ಕ್ಯಾನ್ಸಲ್ ಆದಾಗ ಬಿಡುಗಡೆ ಮಾಡುತ್ತವೆ. `wait_any` ಇನ್‌ಪುಟ್ ಸೆಟ್‌ನ ಕಠಿಣ ಪರಿಶೀಲನೆ ಮಾಡುತ್ತದೆ; ಉಳಿದ ಕನ್ವೀನಿಯೆಂಟ್ ಫಂಕ್ಷನ್‌ಗಳು ಪ್ರಸ್ತುತ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಬೆಂಬಲಿತ ಅಡ್‌ಸೆಟ್‌ಗೆ ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಫಿಲ್ಟರ್ ಮಾಡುತ್ತವೆ.

### ಸಾಮಾನ್ಯ ಸರ್ವಿಸ್ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ

`Control<D>` ಒಂದು ರಿಲೋಡ್ ಸೆಟ್ ಮತ್ತು ಒಂದು ಶಟ್‌ಡೌನ್ ಸೆಟ್ ಅನ್ನು ಒಂದೇ ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್‌ನಲ್ಲಿ ಜೋಡಿಸುತ್ತದೆ.

- `open` ಡೀಫಾಲ್ಟ್ ಸಂಯೋಜನೆಯನ್ನು ಬಳಸುತ್ತದೆ: `SignalSet::SHUTDOWN` ಶಟ್‌ಡೌನ್, `SignalSet::RELOAD` ರಿಲೋಡ್.
- `with_set` ಕಸ್ಟಮ್ ಎರಡು ಸೆಟ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; ಯೂನಿಯನ್ ಖಾಲಿಯಾಗಿದ್ದರೆ `SignalError::EmptySet` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, ಹಿಂಭಾಗ ಯಾವುದನ್ನೂ ಬೆಂಬಲಿಸದಿದ್ದರೆ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `set` ನೈಜ ಆರ್ಮ್ ಮಾಡಿದ ಸಿಗ್ನಲ್ ಸೆಟ್ ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `recv` ಮುಂದಿನ ಘಟನೆಗೆ ಏಟ್ ಮಾಡಿ, `ControlEvent::Reload` ಅಥವಾ `ControlEvent::Shutdown(SignalKind)` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ. ಸೆಟ್‌ಗಳಿಗೆ ಒಪ್ಪಂದವಿದ್ದರೆ ಆ ಸಿಗ್ನಲ್‌ನನ್ನು `Reload` ಆಗಿ ಸಂಸ್ಕರಿಸಲಾಗುತ್ತದೆ; ಆದ್ದರಿಂದ ಕಸ್ಟಮ್ ಸೆಟ್‌ಗಳು ಒಪ್ಪಂದರಹಿತವಾಗಿರುತ್ತಿರಬೇಕು, ಇಲ್ಲದಿದ್ದರೆ ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್ ರಿಲೋಡ್‌ಗೆ ಡೌನ್‌ಗ್ರೇಡ್ ಆಗುತ್ತದೆ.
- `recv` `&mut self` ಅನ್ನು ಪಡೆಯುತ್ತದೆ; ಅದೇ ಹ್ಯಾಂಡಲ್‌ನಿಂದ ಒಂದೇ ಸಮಯದಲ್ಲಿ ಎರಡು await ಅನ್ನು ಪ್ರಾರಂಭಿಸಲು ಸಾಧ್ಯವಿಲ್ಲ. ಡ್ರೈವರ್ ಒಂದೇ ವೇಕ್‌ನರ್ ಅನ್ನು ನೋಂದಾಯಿಸುವ ಒಪ್ಪಂದವನ್ನು ಟೈಪ್ ಸಿಸ್ಟಮ್ ಖಚಿತಪಡಿಸುತ್ತದೆ.
- `close` ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.

### ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಶಟ್‌ಡೌನ್ ಮತ್ತು ರಿಲೋಡ್ ಫ್ಲಾಗ್‌ಗಳು

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ಮತ್ತು ಪ್ರಸ್ತುತ ಎಕ್ಸಿಕ್ಯೂಟರ್‌ಗೆ ಬಂಧಿಸಿದ `watch`, `watch_shutdown`, `watch_shutdown_all` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ.

`ReloadFlag` ಏಕಮಾನ ಜನರೇಶನ್ ಕೌಂಟರ್ ಆಗಿದೆ; `new`, `epoch`, `trigger`, `changed`, `watch` ಮತ್ತು `watch_set` ಒದಗಿಸುತ್ತದೆ. `changed(&mut seen)` ಜನರೇಶನ್ ಮುಂದೆ ಸಾಗಿದಾಗ ಕರ್ಸರ್ ಅಪ್ಡೇಟ್ ಮಾಡಿ `true` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ; ಬಹು ಥ್ರೆಡ್‌ಗಳು ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್‌ಗಳನ್ನು ಹೊಂದಿ ಒಂದೇ ರಿಲೋಡ್ ಅನ್ನು ಸ್ವತಂತ್ರವಾಗಿ ಅನ್ವೇಶಿಸಬಹುದು; ಎರಡು ಪಾಲಿಂಗ್‌ಗಳ ನಡುವೆ ಬರುವ ಬಹು ರಿಲೋಡ್‌ಗಳು ಒಂದೇ ಅನ್ವೇಶನವಾಗಿ ಒಂದುಗೂಡುತ್ತವೆ, ಆದರೆ ಜನರೇಶನ್ ಮೌಲ್ಯ ಕಳೆಯುವುದಿಲ್ಲ.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ಮತ್ತು `watch_control_with` `SignalWatch` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತವೆ. `watch_control_with` `ControlEvent` ಪ್ರಕಾರ ಕಾಲ್‌ಬ್ಯಾಕ್ ಮಾಡುತ್ತದೆ; ಇದು `Control` ಅನ್ನು ಸಮಕಾಲೀನವಾಗಿ ಸಕ್ರಿಯಗೊಳಿಸಿ ಪ್ರತಿಯೊಂದು ಇವೆಂಟ್ ಅನ್ನು ಮುಂದಕ್ಕೆ ರವಾನಿಸುವುದಕ್ಕೆ ಸಮಾನವಾಗಿದೆ. `SignalWatch` ಡಿಸ್ಟ್ರಕ್ಟ್ ಆಗುವಾಗ ಟಾಸ್ಕ್ ಅನ್ನು ವಿಭಜಿಸಿ ನಿಗಾವನ್ನು ಸಕ್ರಿಯವಾಗಿಯೇ ಉಳಿಸುತ್ತದೆ; `cancel`, `abort` ಅಥವಾ `is_finished` ಅನ್ನು ಕರೆ ಮಾಡಿ ಸಕ್ರಿಯವಾಗಿ ರದ್ದುಪಡಿಸುವುದು ಮತ್ತು ಸ್ಥಿತಿಯನ್ನು ಪರಿಶೀಲಿಸುವುದೂ ಸಾಧ್ಯ.

### ಚಾನೆಲ್ ಬ್ರಿಡ್ಜಿಂಗ್

`chan` ಫೀಚರ್ ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿದ ನಂತರ, ಸಂಕೇತಗಳನ್ನು `hio_chan` ಅಸಿಂಕ್ರೋನಸ್ ಪ್ರವಾಹವಾಗಿ ಮುಂದಕ್ಕೆ ರವಾನಿಸಬಹುದು.

- `watch_to_chan` ಸಂಕೇತ ಸಮೂಹವನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿ, ಪ್ರತಿಯೊಂದು `SignalKind` ಅನ್ನು ಕರೆ ಮಾಡುವವರು ಒದಗಿಸಿದ `MAsyncTx` ಗೆ ಬರೆಯುತ್ತದೆ.
- `watch_chan` `SignalKindChan` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ; ಅಂದರೆ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` `ControlChan` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ; ಅಂದರೆ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close`, `watch_shutdown_all_close` ನಿಗಾ ಹ್ಯಾಂಡಲ್ ಮತ್ತು ಚಾನೆಲ್ ಮುಚ್ಚುವ ಹ್ಯಾಂಡಲ್ ಎರಡನ್ನೂ ಹಿಂತಿರುಗಿಸುತ್ತವೆ; ಇದು ಶಟ್‌ಡೌನ್ ಸಮಯದಲ್ಲಿ ಡೌನ್‌ಸ್ಟ್ರೀಮ್‌ಗೆ ತಿಳಿಸಲು ಬಳಸಲಾಗುತ್ತದೆ. ಮೊದಲ ವಿತರಣೆ, ಬ್ಯಾಕೆಂಡ್ ದೋಷ ಅಥವಾ ನಿಗಾ ರದ್ದು/ಅಬಾರ್ಟ್ ಆದಾಗಲೆಲ್ಲ ಮುಚ್ಚುವಿಕೆಯನ್ನು ಪ್ರಸಾರ ಮಾಡಲಾಗುತ್ತದೆ.

ಸ್ವೀಕರಿಸುವ ಪಕ್ಷದ ಎಲ್ಲ ಹ್ಯಾಂಡಲ್‌ಗಳು ಬಿಡುಗಡೆಯಾದ ನಂತರ ಅಥವಾ `SignalWatch::cancel`/`abort` ಅನ್ನು ಕರೆ ಮಾಡಿದ ನಂತರ, ಮುಂದಕ್ಕೆ ರವಾನಿಸುವ ಟಾಸ್ಕ್ ಮುಂದಿನ ವಿತರಣೆಯಲ್ಲಿ ಮುಗಿಯುತ್ತದೆ.

### ದೋಷಗಳು

`SignalError` ನಾಲ್ಕು ವಿಧದ ಸ್ಥಿತಿಗಳನ್ನು ವಿಭಜಿಸುತ್ತದೆ: `Io` ಅಡಿಪಾಯದ ವ್ಯವಸ್ಥಾ ದೋಷಗಳನ್ನು ಪಾರದರ್ಶಕವಾಗಿ ಮುಂದಕ್ಕೆ ರವಾನಿಸುತ್ತದೆ; `EmptySet` ಖಾಲಿ ಸಂಕೇತ ಸಮೂಹವನ್ನು ಸೂಚಿಸುತ್ತದೆ; `Unsupported` ಬ್ಯಾಕೆಂಡ್ ಅನುರೋಧಿತ ಸಂಕೇತವನ್ನು ಬೆಂಬಲಿಸುವುದಿಲ್ಲ ಎಂದು ತಿಳಿಸುತ್ತದೆ; `NoRuntime` ಪ್ರಸ್ತುತ ಥ್ರೆಡ್ `hio_exec` ಎಕ್ಸಿಕ್ಯೂಷನ್ ಸಂದರ್ಭದಲ್ಲಿಲ್ಲ ಎಂದು ಸೂಚಿಸುತ್ತದೆ. ಇದು `From<SignalError> for io::Error` ಅನ್ನೂ ಅನುಷ್ಠಾನಗೊಳಿಸುತ್ತದೆ.

## ಕಾರ್ಯಕ್ಷಮತಾ ಮೌಲ್ಯಮಾಪನದ ವಿವರಗಳು

${ ./bench/detail.md }
