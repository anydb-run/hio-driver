# hio_signal

hio: biblioteca multiplataforma para la supervisión de señales de procesos, la recarga en caliente y el apagado elegante.

En el nivel inferior, los distintos sistemas operativos ofrecen una interfaz de señales unificada a través de `hio_trait::SignalDriver`. Sobre esta base, `hio_signal` oculta las diferencias entre plataformas y proporciona flujos persistentes de múltiples señales, espera asíncrona de un solo uso, un flujo unificado de control de servicios `Control`, indicadores de recarga y apagado sin bloqueos entre hilos, así como supervisión de callbacks protegida por sincronización.

At the contract level, reload and shutdown are two mutually exclusive signal sets: Unix uses `SIGHUP` for reload, Windows uses the console close event for shutdown. Daemons therefore will not misinterpret a window close as a hot reload, nor a hangup as a shutdown.

Calling `watch_with`, `ShutdownFlag::watch`, or `ReloadFlag::watch` synchronously completes the OS signal handler registration before returning. If a signal arrives immediately after the return, the backend enqueues it into the handle queue, so it will not be lost in the window before the async task's first scheduling.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Compilación condicional sin dependencias de plataforma: el código se escribe de forma unificada orientado a `SignalDriver` y `SignalSet`; únicamente la característica `chan` (desactivada por defecto) controla el puente de canales `hio_chan`.
- Continuous waiting without signal loss: `Signal` continuously latches subscribed signals within its lifetime; events arriving between two `recv` calls are returned immediately on the next wait.
- Unified control flow: `Control` receives both reload and shutdown signals in a single `recv` call, resolving them into `ControlEvent` by signal category; when the same signal falls into both sets, it is treated as a reload.
- Cross-thread lock-free polling: `ShutdownFlag` uses a single-byte atomic state to record whether shutdown has occurred and the specific `SignalKind`; `ReloadFlag` uses a monotonically increasing epoch so that multiple threads each maintain a cursor to check for reloads.
- Protección contra condiciones de carrera mediante sincronización: la activación de la supervisión del backend precede a la creación de tareas; si el hilo actual no está ejecutando el ejecutor `hio_exec`, se libera inmediatamente el manejador y se devuelve `SignalError::NoRuntime`.

## File layout

| File                | Content                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Package-level overview and public symbol exports.                                   |
| `src/error.rs`      | `SignalError` error definition and conversion to `io::Error`.                       |
| `src/signal.rs`     | Persistent signal stream `Signal`, one-shot async waiting, and unified control flow `Control`. |
| `src/flag.rs`       | Shutdown flag `ShutdownFlag`, reload epoch `ReloadFlag`, task guard `SignalWatch`, and callback listeners. |
| `src/chan.rs`       | Puente de canales bajo la característica `chan`, que entrega las señales como flujos `hio_chan`.                              |
| `examples/watch.rs` | Demo running unified control flow, reload epoch polling, and shutdown flags on a simulated backend. |

## Usage and interfaces

```rust
//! Run a unified service control flow on a deterministic simulated backend: dispatch reload and shutdown events with a single [`Control`] handle,
//! track reload epochs across threads with [`ReloadFlag`], and record shutdown signals with [`ShutdownFlag`].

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

/// Timeout limit for the polling thread waiting on reload signals.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Both flags are shared atomic state; worker threads can poll reload epochs with independent cursors while the executor continues to hold
  // the listening handles; read the initial epoch before spawning threads to avoid missing the first reload when threads start late.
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

  // A single control handle processes both signal types: on reload, continue running; on shutdown, exit.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal registration is completed synchronously before the first await; signals arriving immediately after the return are queued by the backend and will not be lost.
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

  // Inject signals one by one and drive the executor between injections, ensuring each delivery is observed individually.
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

The demo runs on a deterministic simulated backend, producing output like `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` is the epoch observed by the polling thread; waiting longer will reveal the second reload, so it may be `Some(1)` or `Some(2)`.

## Interfaces

### Persistent signal streams

`Signal<D>` provides `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, and `close`.

- `open` strictly validates that the set is non-empty and all signals are supported by the current backend, otherwise returning `SignalError::EmptySet` or `SignalError::Unsupported` respectively.
- `open_supported` computes the intersection of the requested set with backend capabilities, returning `SignalError::Unsupported` when the intersection is empty; `shutdown` maps to `SignalSet::TERM`, `shutdown_all` maps to `SignalSet::SHUTDOWN`, and `reload` maps to `SignalSet::RELOAD`.

### One-shot async waiting

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, and `reload` arm the handle during a single `await` and release it upon return or cancellation. `wait_any` strictly validates the input set; the other convenience functions automatically filter down to the subset supported by the current platform.

### Unified service control flow

`Control<D>` merges a reload set and a shutdown set into the same listening handle.

- `open` uses the default combination: `SignalSet::SHUTDOWN` for shutdown, `SignalSet::RELOAD` for reload.
- `with_set` accepts two custom sets; an empty union returns `SignalError::EmptySet`, and if the backend supports none of them it returns `SignalError::Unsupported`.
- `set` returns the signal set actually armed.
- `recv` waits for the next event, returning `ControlEvent::Reload` or `ControlEvent::Shutdown(SignalKind)`. When the sets overlap, that signal is treated as `Reload`; therefore, custom sets should remain disjoint, otherwise shutdown signals will be downgraded to reload.
- `recv` toma `&mut self`, por lo que un mismo manejador no puede iniciar dos `await` simultáneamente; el sistema de tipos garantiza que el controlador registre únicamente un único despertador.
- `close` releases the listening handle.

### Cross-thread shutdown and reload flags

`ShutdownFlag` ofrece `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, así como `watch`, `watch_shutdown` y `watch_shutdown_all`, que se vinculan al ejecutor actual.

`ReloadFlag` is a monotonically increasing epoch counter, providing `new`, `epoch`, `trigger`, `changed`, `watch`, and `watch_set`. `changed(&mut seen)` updates the cursor and returns `true` when the epoch advances; multiple threads each holding a cursor can independently observe the same reload event, and multiple reloads arriving between two polls are coalesced into a single observation, but the epoch value is never lost.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` y `watch_control_with` devuelven un `SignalWatch`. `watch_control_with` invoca callbacks según `ControlEvent` y equivale a activar síncronamente `Control` y reenviar cada evento. Al desestructurarse, `SignalWatch` desvincula la tarea y mantiene la supervisión activa; también se pueden llamar a `cancel`, `abort` o `is_finished` para desactivarla activamente o consultar su estado.

### Puente de canales

Al activar la característica `chan`, las señales pueden reenviarse como flujos asíncronos `hio_chan`.

- `watch_to_chan` activa un conjunto de señales y escribe cada `SignalKind` en el `MAsyncTx` proporcionado por el llamador.
- `watch_chan` devuelve un `SignalKindChan`, es decir, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` devuelve un `ControlChan`, es decir, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` y `watch_shutdown_all_close` devuelven simultáneamente el manejador de supervisión y el manejador de cierre del canal, para notificar a los componentes posteriores durante el apagado; el primer envío, un error del backend o la cancelación/aborto de la supervisión provocan la difusión de un cierre.

Una vez que todos los receptores se liberan o llaman a `SignalWatch::cancel`/`abort`, la tarea de reenvío finaliza en el siguiente envío.

### Errors

`SignalError` distingue cuatro tipos de estados: `Io` reenvía transparentemente los errores subyacentes del sistema, `EmptySet` indica un conjunto de señales vacío, `Unsupported` indica que el backend no admite la señal solicitada, y `NoRuntime` indica que el hilo actual no se encuentra en el contexto de ejecución de `hio_exec`; además, implementa `From<SignalError> for io::Error`.

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
