# hio_signal

A cross-platform library for hio that provides process signal listening, hot reload, and graceful shutdown.

Underneath, different operating systems expose a unified signal contract via `hio_trait::SignalDriver`. On top of that, `hio_signal` abstracts away platform differences and provides persistent multi-signal streams, one-shot async waits, a unified service control flow `Control`, lock-free cross-thread reload and shutdown flags, and synchronously armed callback listeners.

At the contract level, reload and shutdown are two mutually exclusive signal sets: Unix uses `SIGHUP` for reload, and Windows uses console-close events for shutdown. Daemons therefore will not misinterpret a window-close as a hot-reload, nor a hang-up as a shutdown.

Calling `watch_with`, `ShutdownFlag::watch`, or `ReloadFlag::watch` synchronously completes OS signal-handler registration before returning. If a signal arrives immediately after the call returns, the backend enqueues it into the handle queue so it will not be lost in the window before the async task is first scheduled.

## Performance Evaluation

${ ./bench.md }

## Key Features

- No platform-specific conditional compilation: written uniformly against `SignalDriver` and `SignalSet`; only the `chan` feature (disabled by default) gates the `hio_chan` channel bridge.
- Continuous waiting without signal loss: `Signal` continuously latches subscribed signals over its lifetime; events arriving between two `recv` calls are returned immediately on the next wait.
- Unified control flow: `Control` receives both reload and shutdown signals in a single `recv` call, resolving them into `ControlEvent` by signal category; if a signal belongs to both sets simultaneously, it is treated as reload.
- Lock-free cross-thread polling: `ShutdownFlag` uses a single-byte atomic state to record whether shutdown has occurred and the specific `SignalKind`; `ReloadFlag` uses a monotonically increasing epoch so that multiple threads can each maintain a cursor to check for reload.
- Synchronous arming prevents races: the backend listener is opened before task spawning; if the current thread does not run the `hio_exec` executor, the handle is released immediately and `SignalError::NoRuntime` is returned.

## File Layout

| File                | Content                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Crate-level overview and public symbol exports.                                       |
| `src/error.rs`      | `SignalError` definition and `io::Error` conversion.                                  |
| `src/signal.rs`     | Persistent signal stream `Signal`, one-shot async wait, and unified control flow `Control`. |
| `src/flag.rs`       | Shutdown flag `ShutdownFlag`, reload epoch `ReloadFlag`, task guard `SignalWatch`, and callback watchers. |
| `src/chan.rs`       | Channel bridging under the `chan` feature; delivers signals as `hio_chan` streams.   |
| `examples/watch.rs` | Demo running unified control flow, reload-epoch polling, and shutdown flags on a simulated backend. |

## Usage and Interface

```rust
//! Run a unified service control flow on a deterministic simulated backend: dispatch reload and shutdown events
//! with a single [`Control`] handle, track reload epochs across threads with [`ReloadFlag`], and record shutdown signals with [`ShutdownFlag`].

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

/// Timeout ceiling for the polling thread waiting on a reload signal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Both flags are shared atomic states; worker threads can poll the reload epoch with independent cursors while the executor retains
  // the listener handle; read the initial epoch before spawning a thread to avoid missing the first reload if the thread starts late.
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

  // A single control handle processes both signal categories: continue on reload, exit on shutdown.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal registration completes synchronously before the first await; signals arriving immediately after return are queued by the backend and will not be lost.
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

  // Inject signals one at a time and drive the executor between injections to ensure each delivery is observed individually.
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

The demo runs on a deterministic simulated backend and produces output like `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` is the epoch observed by the polling thread; waiting longer before observing the second reload means it may be `Some(1)` or `Some(2)`.

## API

### Persistent Signal Stream

`Signal<D>` provides `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, and `close`.

- `open` strictly validates that the set is non-empty and that every signal is supported by the current backend; otherwise it returns `SignalError::EmptySet` or `SignalError::Unsupported` respectively.
- `open_supported` intersects the requested set with backend capabilities, returning `SignalError::Unsupported` when the intersection is empty; `shutdown` maps to `SignalSet::TERM`, `shutdown_all` maps to `SignalSet::SHUTDOWN`, and `reload` maps to `SignalSet::RELOAD`.

### One-Shot Async Wait

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, and `reload` arm the handle for the duration of a single `await` and release it on return or cancellation. `wait_any` strictly validates the input set; the remaining convenience functions automatically filter to the subset supported by the current platform.

### Unified Service Control Flow

`Control<D>` merges a reload set and a shutdown set into a single listener handle.

- `open` uses the default combination: `SignalSet::SHUTDOWN` for shutdown and `SignalSet::RELOAD` for reload.
- `with_set` accepts two custom sets; if the union is empty it returns `SignalError::EmptySet`, and if the backend supports none of them it returns `SignalError::Unsupported`.
- `set` returns the signal set actually armed.
- `recv` waits for the next event, returning `ControlEvent::Reload` or `ControlEvent::Shutdown(SignalKind)`. When sets overlap, the signal is treated as `Reload`; therefore custom sets should remain disjoint, otherwise shutdown signals will be downgraded to reload.
- `recv` takes `&mut self`, so two `await`s cannot be initiated concurrently on the same handle; the contract that the driver registers only one wake-up handler is enforced by the type system.
- `close` releases the listener handle.

### Cross-Thread Shutdown and Reload Flags

`ShutdownFlag` provides `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, as well as `watch`, `watch_shutdown`, and `watch_shutdown_all`, which are bound to the current executor.

`ReloadFlag` is a monotonic epoch counter providing `new`, `epoch`, `trigger`, `changed`, `watch`, and `watch_set`. `changed(&mut seen)` advances the cursor and returns `true` when the epoch moves forward; multiple threads each holding a cursor can independently observe the same reload, multiple reloads arriving between two polls collapse into a single observation, but the epoch value is never lost.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, and `watch_control_with` return `SignalWatch`. `watch_control_with` invokes `ControlEvent`-based callbacks, equivalent to synchronously opening a `Control` handle and forwarding events sequentially. On drop, `SignalWatch` detaches the task while keeping the listener active; you can also call `cancel`, `abort`, or `is_finished` to actively disarm and query the status.

### Channel Bridging

Once the `chan` feature is enabled, signals can be forwarded as `hio_chan` async streams.

- `watch_to_chan` opens a signal set and writes each `SignalKind` to the caller-provided `MAsyncTx`.
- `watch_chan` returns `SignalKindChan`, i.e. `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` returns `ControlChan`, i.e. `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` and `watch_shutdown_all_close` return both the watch handle and the channel-close handle, used to notify downstream consumers on shutdown; the first delivery, a backend error, or cancelling the watch all broadcast close.

After all receivers are dropped or `SignalWatch::cancel`/`abort` is called, the forwarding task terminates on the next delivery.

### Errors

`SignalError` distinguishes four states: `Io` transparently forwards underlying system errors, `EmptySet` indicates an empty signal set, `Unsupported` indicates the backend does not support the requested signal, and `NoRuntime` indicates the current thread has not entered the `hio_exec` execution context. It implements `From<SignalError> for io::Error`.

## Performance Benchmark Details

${ ./bench/detail.md }
