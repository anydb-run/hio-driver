# hio_signal

hio 的跨平台进程信号监听、热重载与优雅停机库。

底层不同操作系统通过 `hio_trait::SignalDriver` 对外提供统一信号契约。在此之上，`hio_signal` 屏蔽平台差异，提供持久多信号流、一次性异步等待、统一服务控制流 `Control`、跨线程无锁的重载与停机标志，以及同步武装的回调监听。

重载与停机在契约层就是两个互斥的信号集合：Unix 用 `SIGHUP` 重载，Windows 用控制台关闭事件停机。守护进程因此不会把关闭窗口误判为热重载，也不会把挂断误判为停机。

调用 `watch_with`、`ShutdownFlag::watch` 或 `ReloadFlag::watch` 会在返回前同步完成操作系统信号处理器注册。信号一旦在返回后立刻到达，也会由后端排入句柄队列，不会在异步任务首次调度前的窗口期丢失。

## 性能评测

${ ./bench.md }

## 核心特点

- 无平台条件编译：统一面向 `SignalDriver` 与 `SignalSet` 编写，仅 `chan` 特性（默认关闭）控制 `hio_chan` 通道桥接。
- 连续等待不丢信号：`Signal` 在生命周期内持续锁存已订阅信号，两次 `recv` 间隙到达的事件会在下一次等待立即返回。
- 统一控制流：`Control` 用一次 `recv` 同时接收重载与停机信号，按信号类别解析为 `ControlEvent`；同一信号同时落在两个集合时按重载处理。
- 跨线程无锁轮询：`ShutdownFlag` 用单字节原子状态记录是否停机及具体 `SignalKind`，`ReloadFlag` 用单调递增代际让多个线程各自维护游标检查重载。
- 同步武装防竞态：打开后端监听早于任务派生；若当前线程未运行 `hio_exec` 执行器，会立即释放句柄并返回 `SignalError::NoRuntime`。

## 文件布局

| 文件                | 内容                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | 包级概述与公开符号导出。                                                            |
| `src/error.rs`      | `SignalError` 错误定义与 `io::Error` 转换。                                         |
| `src/signal.rs`     | 持久信号流 `Signal`、一次性异步等待与统一控制流 `Control`。                         |
| `src/flag.rs`       | 停机标志 `ShutdownFlag`、重载代际 `ReloadFlag`、任务守卫 `SignalWatch` 与回调监听。 |
| `src/chan.rs`       | `chan` 特性下的通道桥接，将信号投递为 `hio_chan` 流。                              |
| `examples/watch.rs` | 在模拟后端上运行统一控制流、重载代际轮询与停机标志的演示。                          |

## 使用与接口

```rust
//! 在确定性模拟后端上运行统一服务控制流：用单个 [`Control`] 句柄分发重载与停机事件，
//! 用 [`ReloadFlag`] 跨线程追踪重载代际，用 [`ShutdownFlag`] 记录停机信号。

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

/// 轮询线程等待重载信号的超时上限。
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // 两个标志均为共享原子状态，工作线程可用独立游标轮询重载代际，执行器继续持有
  // 监听句柄；启动线程前先读取初始代际，避免线程晚启动时错过首次重载。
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

  // 单个控制句柄同时处理两类信号：收到重载继续运行，收到停机则退出。
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // 信号注册在首次 await 前同步完成，返回后立即到达的信号会由后端排队而不会丢失。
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

  // 逐个注入信号并在两次注入间驱动执行器，确保每次投递都被单独观测。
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

演示在确定性模拟后端上运行，输出形如 `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`。`polled` 是轮询线程观测到的代际，等待更久才会看到第二次重载，因此可能是 `Some(1)` 或 `Some(2)`。

## 接口

### 持久信号流

`Signal<D>` 提供 `open`、`open_supported`、`ctrl_c`、`shutdown`、`shutdown_all`、`reload`、`set`、`recv` 与 `close`。

- `open` 严格校验集合非空且全部信号受当前后端支持，否则分别返回 `SignalError::EmptySet` 或 `SignalError::Unsupported`。
- `open_supported` 将请求集合与后端能力求交集，交集为空时返回 `SignalError::Unsupported`；`shutdown` 对应 `SignalSet::TERM`，`shutdown_all` 对应 `SignalSet::SHUTDOWN`，`reload` 对应 `SignalSet::RELOAD`。

### 一次性异步等待

`ctrl_c`、`wait`、`wait_any`、`shutdown`、`shutdown_all` 与 `reload` 在单次 `await` 期间武装句柄并在返回或取消时释放。`wait_any` 严格校验输入集合，其余便捷函数自动过滤为当前平台受支持的子集。

### 统一服务控制流

`Control<D>` 把一个重载集合与一个停机集合合并到同一个监听句柄。

- `open` 使用默认组合：`SignalSet::SHUTDOWN` 停机，`SignalSet::RELOAD` 重载。
- `with_set` 接受自定义的两个集合；并集为空返回 `SignalError::EmptySet`，后端一个都不支持返回 `SignalError::Unsupported`。
- `set` 返回实际武装的信号集合。
- `recv` 等待下一个事件，返回 `ControlEvent::Reload` 或 `ControlEvent::Shutdown(SignalKind)`。集合有交集时该信号按 `Reload` 处理，因此自定义集合应保持不相交，否则停机信号会被降级为重载。
- `recv` 取 `&mut self`，同一句柄无法同时发起两个 await，驱动只登记一个唤醒器的契约由类型系统保证。
- `close` 释放监听句柄。

### 跨线程停机与重载标志

`ShutdownFlag` 提供 `new`、`hit`、`kind`、`set`、`set_kind`、`reset`，以及绑定当前执行器的 `watch`、`watch_shutdown`、`watch_shutdown_all`。

`ReloadFlag` 是单调代际计数器，提供 `new`、`epoch`、`trigger`、`changed`、`watch` 与 `watch_set`。`changed(&mut seen)` 在代际前进时更新游标并返回 `true`；多个线程各自持有游标即可独立观测同一次重载，两次轮询之间到达的多次重载会合并成一次观测，但代际值不会丢失。

`watch_with`、`watch_shutdown_with`、`watch_shutdown_all_with`、`watch_reload_with` 与 `watch_control_with` 返回 `SignalWatch`。`watch_control_with` 按 `ControlEvent` 回调，等价于同步打开 `Control` 再逐事件转发。`SignalWatch` 析构时分离任务并保持监听有效，也可调用 `cancel`、`abort` 或 `is_finished` 主动撤防与查询状态。

### 通道桥接

启用 `chan` 特性后，信号可转发为 `hio_chan` 异步流。

- `watch_to_chan` 打开信号集合并把每个 `SignalKind` 写入调用方提供的 `MAsyncTx`。
- `watch_chan` 返回 `SignalKindChan`，即 `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`。
- `watch_control_chan` 返回 `ControlChan`，即 `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`。
- `watch_shutdown_close`、`watch_shutdown_all_close` 同时返回监听句柄与通道关闭句柄，用于在停机时通知下游；首个投递、后端错误或取消/中止监听都会广播关闭。

接收端全部释放或调用 `SignalWatch::cancel`/`abort` 后，转发任务在下次投递时结束。

### 错误

`SignalError` 区分四类状态：`Io` 透明转发底层系统错误，`EmptySet` 表示空信号集合，`Unsupported` 表示后端不支持请求信号，`NoRuntime` 表示当前线程未进入 `hio_exec` 执行上下文，并实现 `From<SignalError> for io::Error`。

## 性能评测明细

${ ./bench/detail.md }
