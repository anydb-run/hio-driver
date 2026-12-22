# hio_mac

hio 运行时的 macOS 后端，直接基于 `kqueue` 的 `kevent64` 接口实现，向单核执行循环提供拓扑与服务质量管理、跨线程唤醒、套接字就绪缓存、TCP、UDP、Unix 域套接字及按需启动的文件池。

macOS 没有 `eventfd`，也不能对套接字发起异步提交。`hio_mac` 以一个 `kqueue` 描述符承载循环，提交、收割与唤醒都收敛到同一条路径；常规文件无法由 `kqueue` 驱动，交给按需启动的文件池线程。

## 核心特点

- 单描述符事件循环：提交、收割与唤醒共用一个 `kqueue`；变更按 128 条分批交给内核并读取 `EV_ERROR` 回执，事件批次上限同为 128。
- 边沿触发就绪：首次收养时暂存 `EVFILT_READ` 与 `EVFILT_WRITE`（`EV_CLEAR`），随下一轮 `submit_wait` 批量提交注册，稳态收发不再提交变更；句柄包装共享引擎的 `hio_reactor::Sock`，直连 `Rc<SockReady>` 单核缓存，热路径无锁。提交成功后按已消费前缀直接写 `set_registered(true)`，不再解码 `udata` 或查表，配对过滤器的标记开销与变更长度无关；已消费前缀由 `change_head` 游标推进，不再搬移尾部。前缀在配对中间截断时该配对保持待定并只减去已消费数；释放套接字只给它的变更打墓碑并移除对应待定项，尾部在下次提交时一次压缩，不再为每个套接字重排其余索引。
- 分区延迟释放：描述符被借用中的循环关闭时，释放项按所属循环分组排队；每轮只取走本循环的分组，其他循环的待释放项不参与扫描，已消失循环的分组在内核完成前由本线程统一释放。
- 基页与对齐自适应：`getattrlistbulk` 的批量缓冲按 `hio_buf::page_byte()` 向上取整；`F_PREALLOCATE` 区间按 `hio_buf::io_align()`（不小于 4 KiB 的基页）向外取整，不再把 4 KiB 当成 Apple Silicon 的页大小。
- 跨线程唤醒：`MacWake` 持有共享清醒标志和已注册的 `EVFILT_USER`；目标循环运行时只改标志，目标休眠或即将休眠时才以 `NOTE_TRIGGER` 进入内核。
- 服务质量放置：`MacTopo` 从 `hw.perflevel*` 解析性能核与效率核，放置时设置 `pthread` 服务质量类，并附加 Mach 缓存亲和提示；事件循环取 `QOS_CLASS_USER_INTERACTIVE`，阻塞工作线程可经 `background_worker_init` 取 `QOS_CLASS_UTILITY`，内核拒绝时只保留继承的类别；磁盘池的 worker 类别由 `hio_fsblock` 自行探测。
- 可选磁盘池：`hio_fsblock::FsPool` 在首次文件操作时启动，工作线程以 `QOS_CLASS_USER_INITIATED` 驻留性能核，避免同步突发支付跨簇唤醒延迟；核心与工作线程通过两条 128 字节对齐的单生产者单消费者环通信，环槽限制在单缓存行（`FsOp` ≤ 48 字节、`SubJob` 与 `DoneJob` ≤ 64 字节），空闲的 `OpenPath` 与 `IovSet` 盒回池复用。
- 同步析构：`MacFile` 与 `MacSock` 的 `Drop` 直接经默认 `file_drop` / `sock_drop` 在调用线程释放描述符与就绪登记，不分配任务，也不依赖循环运行。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`watch`、`shm`、`proc`、`tty`、`signal` 各自门控，按需引入对应原语。

## 特性门控

- 默认空特性：`MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`
- `net`（连带开启 `hio_posix/net`、`hio_reactor/net`、`ihash`、`hio_slab`）：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`hio_reactor` 共享就绪表
- `tcp`（连带开启 `net`、`hio_posix/tcp`、`hio_reactor/tcp`）：`TcpDriver` 实现、`connectx` 建连、向量收发、按 `kevent64_s::data` 提示的托管收包
- `idle`（连带开启 `tcp`、`hio_posix/idle`、`hio_slab/idle`）：`IdlePoll`，供空闲批量监听使用的私有一次性 `kqueue` 轮询器
- `udp`（连带开启 `net`、`hio_posix/udp`、`hio_reactor/udp`）：`UdpDriver` 实现、批量收发、ECN 收发、连接套接字目的地校验
- `uds`（连带开启 `net`、`hio_posix/uds`、`hio_reactor/uds`）：`UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` 多句柄原子传递）
- `fs`（连带开启 `hio_fsblock`、`hio_posix/fs`）：`MacFile`、`hio_fsblock` 的 `FsOp`/`FsPool`、全套异步文件与 `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（连带开启 `hio_posix/fs`、`hio_fsblock` 与 `hio_slab`）：`WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/管道）与 `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）；目录与挂载表扫描都在磁盘池上执行
- `shm`（连带开启 `hio_posix/shm`）：`ShmDriver` 与 `MacShm`（`shm_open` + `mmap`）
- `proc`（连带开启 `hio_posix/proc`）：`ProcSpawnDriver`（`posix_spawnp` 白名单继承、`Suspend`/`Resume`/`Kill`）
- `tty`（连带开启 `hio_posix/tty`）：`TtyDriver` 与 `MacRawGuard`
- `signal`（连带开启 `hio_posix/signal`、`parking_lot`、`hio_slab`）：`SignalDriver` 与 `MacSignal`（`EVFILT_SIGNAL`）

同时开启 `fs` 与 `tcp` 时，`MacDriver` 额外实现 `SendFileHost` 与 `SendFileDriver`，通过 Darwin `sendfile` 把文件区间送入套接字。

## 文件布局

- `src/lib.rs`：模块组织、特性门控与 crate 根公开导出。
- `src/tune.rs`：平台无关的纯推导：服务质量类映射、等待超时按刻度取整、`io_align` 区间取整与探测回退，可在非 Darwin 宿主机单测。
- `src/topo.rs`：`MacTopo` 拓扑解析与服务质量放置、基页与低电量探测、`MacClock`、`mono_now_ns`。
- `src/wake.rs`：共享清醒标志与 `EVFILT_USER` 唤醒实现 `MacWake`。
- `src/kqueue.rs`：`MacPlatform`、`MacDriver` 与 `kevent64` 事件循环、共享就绪状态 `ReactorInner`；暂存列表用 `change_head` 游标与墓碑标记消除逐个套接字的搬移，`compact_dead_change` 在下一次提交时一次压缩，释放与写兴趣变更进入 `hio_slab::DeferQueue`，辅助排空注册复用 `hio_posix::aux`。
- `src/watch.rs`：目录、进程退出与裸描述符监听的 `WatchDriver` 实现；槽位表复用 `hio_slab::GenSlab`，监听令牌保留高位的 watch 标记，关闭句柄进入 `DeferQueue` 延迟队列。
- `src/net.rs`：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`ReactorHost` 实现，以及 `NetDriver` / `NetStdDriver` 到共享引擎的转发。
- `src/tcp.rs`：`TcpDriver` 转发、`connectx` 建连、`SendFileHost` 实现（一次 `sendfile`，上限为 `u64::MAX`）与 `StreamVecHost` 的 `writev` 散列发送。
- `src/udp.rs`：`UdpDriver` 转发与 `UdpBatchHost` 的 `recvmsg_x`/`sendmsg_x` 批处理及逐包回退。
- `src/uds.rs`：`UdsDriver` 转发；Unix 域地址、绑定与陈旧路径回收由共享引擎与 `hio_posix::uds` 提供。
- `src/fs.rs`：不透明 `MacFile` 句柄、`FsBlockHost` 绑定、`FsDriver` 与 `SendFileDriver` 转发；`file_alloc` 在交给磁盘池前把区间按 `io_align` 取整，磁盘池与通用文件操作来自 `hio_fsblock`，POSIX 文件辅助来自 `hio_posix`。
- `src/fs_bulk.rs`：`FsBulkDirDriver` 的 `getattrlistbulk` 批量扫描与卷信息读取；批量缓冲按基页向上取整。
- `src/fs_ext.rs`：`FsExtDriver` 的散列读写、范围锁、链接与时间戳。
- `src/net_ext.rs`：`NetExtDriver` 的套接字调优、非消费窥探与散列数据报。
- `src/uds_pass.rs`：`SCM_RIGHTS` 多句柄传递与 `MAX_PASS_FD`。
- `src/mount.rs`：`EVFILT_FS` + `getfsstat` 挂载表快照与差异合并（复用 `hio_trait::diff_mount_li`，剩余与总容量变化均不计为重挂载）；句柄槽位复用 `hio_slab::GenSlab`，块大小、总容量与可用容量直接取自 `statfs`；过滤器先于首次快照注册，快照与 `pathconf` 都在磁盘池上执行。
- `tests/unit/`：`kqueue.rs`、`net.rs`、`mount.rs`、`watch.rs`、`topo.rs`、`tune.rs`、`signal.rs` 与 `tcp.rs` 覆盖暂存提交、就绪表、平台探测、信号回执与延迟释放与关闭句柄的目标解析；`tests/net_ready.rs` 等集成测试位于 `tests/` 根目录。
- `examples/wake_cancel.rs`：跨线程唤醒、辅助排空、暂存提交与空闲回收演示。

## 使用与接口

以下完整可运行示例对应 [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs)：

```rust
//! 单个 macOS 事件循环上的跨线程唤醒、辅助排空与暂存提交。

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// 演示允许发送方运行的时间。
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// 发送方两次唤醒之间的间隔。
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// 结束演示的短等待上限。
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// 生产者每次唤醒推入的条目数。
  const ITEM_CNT: usize = 3;

  /// 循环在每次等待前后排空的辅助来源。
  struct DrainHook {
    /// 生产者已推入但循环尚未释放的条目数。
    pending: Arc<AtomicUsize>,
    /// 本钩子在循环生命周期内释放的条目数。
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// 运行演示。
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS 无法固定线程 id，放置时改为请求所选核心的服务质量类，
    // 并在其旁附加 Mach 缓存亲和提示。
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // 循环只持有弱引用，来源自行掌管自身生命周期。
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // 普通操作系统线程不持有循环，因此只抬高唤醒计数，
    // 并为辅助排空推入工作。
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // 循环复位到空闲之前到达的唤醒，只会让下一轮变成没有内核事件的
    // 非阻塞扫描，因此发送方持续唤醒，直到真正收割到一个唤醒事件。
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // 基础构建不暂存任何内核变更，因此冲刷不递交任何内容。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 有界等待即使没有完成，也会在计时器到期后返回。
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // 空闲回收释放已排空突发留下的缓冲。
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### 基础驱动与跨线程唤醒

- `MacPlatform` 实现 `Platform`，`probe_topo` 返回 `MacTopo`，`new_driver` 创建绑定当前线程的 `Rc<MacDriver>` 与可跨线程传递的 `MacWake`，并尽力把当前线程设为 `QOS_CLASS_USER_INTERACTIVE`。`MacDriver::new` 等价可用；`new_with_tick` 直接接收等待刻度。
- `MacDriver` 实现 `IoDriver`，提供 `flush_submit`、`submit_wait`、`reclaim_idle` 与 `local_wake`。`submit_wait(None)` 等到完成、唤醒或信号，`Some(d)` 限定等待时长；安装刻度后非零等待向上取整到该刻度，未安装刻度或零等待保持原时长，超过 `i32::MAX` 秒的超时会被截断。
- `MacDriver` 另有 `cfg`、`timer_tick_ns`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt` 与 `register_aux_drain`。开启 `net` 后提供 `ready_live_cnt`、`ready_seg_cnt`；开启 `fs` 后提供 `fs_pool_started` 与 `fs_pool`。
- `AuxDrain::drain` 返回本轮处理的条目数。`submit_wait` 在休眠前与返回后各排空一次已注册来源，所以核心线程推入的条目无需等待定时器，其他线程推入的条目随唤醒一起到达。
- `MacWake` 实现 `RemoteWake`，`wake` 可在任意线程调用。句柄关闭后调用变为空操作；目标循环正在运行时只设置共享标志，目标处于空闲时才触发 `EVFILT_USER`。

### 拓扑探测与时钟

- `MacTopo` 实现 `Topology`，读取 `hw.nperflevels` 以及 `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu`，把级别零标为性能核、其余标为效率核；缺少该树时回退到 `hw.logicalcpu`、`hw.ncpu` 与 `hw.physicalcpu`。
- `pin_current` 按核类型设置 `QOS_CLASS_USER_INTERACTIVE` 或 `QOS_CLASS_UTILITY`，并以 `thread_affinity_policy` 写入缓存亲和标签；`pin_verify` 读回亲和策略，内核不支持查询时改用本线程的服务质量提示。
- `probe_page_byte` 优先读 `hw.pagesize`，失败回退 `hio_buf::page_byte()`，再回退 4 KiB；`probe_low_power` 只读 `HIO_LOW_POWER`，缺失或为 `0` 即 `false`，不会因探测失败而误开忙轮询。
- `profile_env` 把基页、低电量与预设组合为 `ProfileEnv`；macOS 没有 NUMA 与 cgroup，两项保持关闭。
- `background_worker_init` 可直接传给 `hio_exec::BlockingCfg::with_worker_init`；`MacDriver` 创建时以同一原语把当前线程设为交互类。两者都用 `pthread_set_qos_class_np` 设置当前线程，失败只保留继承类别。
- `MacClock` 实现 `Clock`，`now_ns` 与 `mono_now_ns` 都读取 `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。该时钟由 commpage 提供，采样不进入系统调用，并在进程生命周期内保持单调。
- `platform` 模块仅在 macOS 构建中存在，`IS_NATIVE` 恒为真。

### 硬件自适应档位

- 页大小以 `hw.pagesize` 为准，`io_align` 取 `max(4 KiB, page_byte)`；Apple Silicon 的 16 KiB 页因此同时约束直接 I/O 缓冲与预分配区间。
- 事件循环默认保留调用方的精确等待；由 `new_with_tick` 传入非零刻度时，有界超时向上取整到该刻度，零超时仍只做一次非阻塞扫描。
- P/E 核由 `hw.perflevel*` 判定，缺失时全部回退为性能核；事件循环取交互类，阻塞线程可安装工具类，设置可在运行中安全失败，已有绑核的线程保留其核心类别。
- 低电量由启动方通过 `HIO_LOW_POWER` 声明（非空且不为 `0` 即开启）；置位后运行时强制 `Interrupt` 并关闭 NAPI，macOS 后端不自行猜测电池状态。

### 通用套接字与缓冲区

需开启 `net` 特性。

- `UnboundSock` 封装尚未归属某个循环的描述符，实现 `AsRawFd` 与 `AsFd`，可用 `domain`、`sock_type` 查看协议族与类型，并在核心间按值迁移。
- `MacSock` 是已被循环收养的套接字，提供 `raw_fd`、`domain`、`sock_type` 与 `AsRawFd`。该类型不可跨线程，析构时归还就绪槽位。
- `MacBufPool` 与 `MacManagedBuf` 分别是 `hio_buf::ManagedBufPool` 与 `ManagedBuf` 的类型别名，与其它后端共用同一实现。池提供 `buf_cap`、`buf_len`、`live_buf_cnt`、`total_arena_cnt` 与 `mapped_byte_cnt`；缓冲区提供 `len`、`cap`、`is_empty`、`class`、`as_slice`，并实现 `Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` 与 `SetLen`。
- `MacDriver` 实现 `NetDriver`，提供 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` 与默认的 `sock_drop`。新建描述符统一设为非阻塞、`FD_CLOEXEC` 与 `SO_NOSIGPIPE`，并按 `SockCfg` 应用地址复用、`TCP_NODELAY`、收发缓冲与 `IPV6_V6ONLY`。另有 `suspend_sock` 与 `resume_sock`：空闲停泊时只摘除主循环的过滤器并保留句柄与就绪槽，解泊时原地重挂，不重新收养、不分配就绪状态。
- 地址编码写入 `sin_len` 或 `sin6_len`；解码时先校验长度足够覆盖地址族与对应变体，再读取字段。

### TCP 传输与发送文件

- 开启 `tcp` 特性后，`MacDriver` 实现 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 与 `tcp_shutdown`。
- `tcp_connect_with` 调用 `connectx` 把首包随 SYN 送出；内核拒绝时直接上抛该错误，不再经普通 `connect` 重试而覆盖原始原因。异步建连完成后以 `SO_ERROR` 区分成功与拒绝。
- 向量收发使用 `readv` 与 `writev`；16 个以内 `iovec` 放在栈上，超出后移到堆并受 `IOV_MAX` 限制。`tcp_send_zc` 在 Darwin 上没有零拷贝路径，与 `tcp_send` 相同。
- `tcp_recv_managed` 读取就绪事件携带的字节提示，必要时用 `FIONREAD` 与一次 `MSG_PEEK` 复核，再按提示借用最小尺寸的池块；提示落空时归还池块并重新休眠。
- 同时开启 `fs` 与 `tcp` 时，`MacDriver::send_file_fd` 保留裸描述符入口，内部转发共享骨架 `send_file_range`；`SendFileDriver::send_file_raw` 把文件句柄解析成描述符后走同一入口。校验、可写位退避与错误分类在 hio_reactor，本 crate 只做一次 `sendfile`：单次交剩余量（`SendFileHost::TRANSFER_MAX` 为 `u64::MAX`），Darwin 在 `EAGAIN` 或信号中断时也写回已推进的字节数，该数作为本步推进量交给骨架。
- 零长在夹取之前返回 `Ok(0)`：`sendfile` 会把它解释成发送到文件末尾。长度大于零时，偏移超过 `off_t` 上限报 `InvalidInput`，区间在 `off_t::MAX` 处截断，不会回绕成负偏移；每次等待后重新解析目标描述符，已关闭的句柄在调用内核前返回 `EBADF`。

### UDP 批处理与 ECN

需开启 `udp` 特性。

- `MacDriver` 实现 `UdpDriver`，包含同步配置（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）、异步单包与批收发（`udp_recv_from`、`udp_recv_connected`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻塞快路径（`try_recv_from`、`try_recv_connected`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 单批上限由批次容量决定。`recvmsg_x` 与 `sendmsg_x` 通过 `dlsym(RTLD_DEFAULT, ...)` 在所属循环线程首次使用时解析一次并缓存在线程本地单元里，批量入口因此不读原子量；符号缺失或返回 `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP` 时逐包回退 `recvmsg` 与 `sendmsg`。调试构建设置 `HIO_MAC_UDP_NO_MSG_X` 可强制走回退路径，变量与符号一起按循环线程读取一次。
- `udp_send_connected` 与 `try_send_connected` 在已连接套接字上省略目的地址，避免 XNU 以 `EISCONN` 拒绝显式地址；`udp_recv_connected` 与 `try_recv_connected` 省略源地址并只返回字节数，与内核的已连接语义一致。
- `MsghdrX` 按 XNU 的 `struct msghdr_x` 声明，编译期断言把公开 `msghdr` 的每个字段偏移与整体的尺寸、对齐钉到该结构上。
- 接收端通过 `IP_RECVTOS` 或 `IPV6_RECVTCLASS` 读取每包流量类别，取低两位作为 ECN 码点；`set_tos_ecn` 分别写入 `IP_TOS` 与 `IPV6_TCLASS`。
- 已连接套接字的批量发送先以 `getpeername` 读出对端并逐包比对，不匹配时报告 `EISCONN`，避免 `sendmsg_x` 在连接快路径上静默忽略目的地址。
- `set_gro` 接受请求但不执行合并，`gso_max_seg` 返回 1；`udp_send_gso` 把每段作为独立数据报交给批量调用。

### Unix 域套接字

需开启 `uds` 特性。

- `MacDriver` 实现 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 与 `uds_shutdown`。
- 路径必须为非空的文件系统路径：首字节为 NUL 的抽象名称被拒绝，内部 NUL 与路径连同结尾 NUL 放不进 `sun_path` 的长度同样报错；编码时写入 `sun_len`，长度覆盖地址族、路径与结尾 NUL。
- `uds_bind` 遇到 `EADDRINUSE` 时先用数据报探针连接该路径：只有仍为套接字文件且返回 `ECONNREFUSED` 的陈旧条目会被删除后重试，活动监听者、普通文件、目录与符号链接保持原样。

### 句柄的延迟释放

- 目录监听与挂载监听的句柄在循环状态被借用时析构，会把槽位与描述符交给线程本地 `hio_slab::DeferQueue` 延迟队列，下一轮 `submit_wait` 关闭；描述符保持打开到 `EV_DELETE` 完成，避免删除复用同一描述符号的新监听。
- `MacSignal` 在循环状态被借用时析构，把槽位与世代标记推入线程本地延迟队列，由下一轮 `submit_wait` 完成槽位释放、`EV_DELETE` 与进程级 arm 计数递减；循环关闭时直接丢弃本循环残留的队列项，因为关机已统一释放。
- 套接字释放队列为空时跳过弱引用降级与属主比对，空闲轮次不再付出这部分开销。
- `MacDirWatch` 只产生目录级脏事件（`name` 为空，零堆分配），调用方配合 `FsBulkDirDriver` 重新扫描；XNU 的 `EVFILT_VNODE` 不提供子文件名，句柄因此不保存路径，也不携带快照状态。只订阅 `RENAME` 时同时订阅目录的 `NOTE_WRITE`，目录内条目改名由此产生一次空名称的 `RenameTo` 重扫提示。
- 挂载表的 `getfsstat` 与每个挂载点的 `pathconf` 全部交给 `MacDriver::fs_pool`，网络挂载或休眠外置卷上的阻塞调用不会卡住事件循环线程。
- 挂载监听在 `mount_watch_open` 中先注册 `EVFILT_FS`，首次 `mount_watch_next` 只建立基线；之后每轮先清 `dirty`、再取新快照做差异合并、无变化才挂起，快照期间到达的通知会让下一轮立即唤醒而不是被吞掉。同一句柄上的并发等待按提交顺序为快照编号，晚于更新快照恢复的旧快照会被丢弃，不会倒退基线。
- 目录等待按等待令牌登记 waker：首个等待内联、出现竞争才惰性使用 `GenSlab<Waker>`，取消只移除自己的登记，事件唤醒全部存活等待，`pending` 仍只由一个等待者取走；挂载等待槽按等待者登记 `WaitSet`，并发等待与取消只移除自己的登记。
- `dir_watch_close` 与 `mount_watch_close` 校验句柄属主，跨 `MacDriver` 调用返回 `InvalidInput`；被消费的句柄仍由其属主循环在析构时释放。

### 文件操作与磁盘池

需开启 `fs` 或 `watch` 特性；`watch` 的目录与挂载表扫描复用同一个磁盘池。

- `MacFile` 提供 `raw_fd`、`AsRawFd` 与 `Debug`。描述符以 `Rc<OwnedFd>` 保存，在途操作持有自己的克隆，取消 future 并丢弃句柄后仍由最后一个持有者关闭。
- `hio_fsblock::FsPool` 由 `MacDriver::fs_pool` 按需启动。`submit` 返回 `FsFuture`，`submit_batch` 返回按输入顺序排列的 `Vec<FsFuture<R>>`，其输出均为 `(FsOutcome, R)`；`live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt` 与 `worker_qos` 用于观测。
- `FsOp` 提供 `nop`、`callback`，以及要求调用方保证描述符与缓冲区存活的不安全构造器 `read_at`、`write_at`。future 被提前丢弃时按环槽取消标志短路，被放弃的负载停靠在槽位旁，由核心线程在排空完成事件时释放。
- 核心与工作线程之间是两条 256 槽单生产者单消费者环，两个索引各占一条 128 字节缓存行；工作线程进入休眠前与核心线程敲门铃前都执行 `SeqCst` 栅栏，避免 ARM64 上存储与载入的重排丢失唤醒。工作线程捕获操作 panic 并发布错误完成，避免环槽永久丢失。
- `MacDriver` 实现 `FsDriver`：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、默认的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Darwin 没有 `O_DIRECT`，`Cap::direct_io` 为真，打开时以 `F_NOCACHE` 关掉该描述符的统一缓冲缓存，拒绝该提示会让打开失败；`no_cache` 只尽力关闭缓存。普通读写分别以 `pread` 与 `pwrite` 交给工作线程，单次长度不超过 `i32::MAX`；带 `O_APPEND` 的句柄改用 `write`，因为 XNU 会在 `pwrite` 上丢弃追加语义。
- `file_sync` 的 `SyncMode::Data` 与 `SyncMode::Barrier` 走 `F_BARRIERFSYNC`，`SyncMode::Full` 走 `F_FULLFSYNC`；卷不支持对应命令时回退到 `fsync`。`fs_sync_dir` 以 `O_DIRECTORY` 打开目录后执行 `F_FULLFSYNC`。
- `file_alloc` 先把 `[off, off + len)` 按 `io_align` 向外取整，再用 `F_PREALLOCATE` 与 `F_PEOFPOSMODE` 预留到目标末尾，先要求连续，失败后去掉连续性再试；取整会越过 `i64::MAX` 时保留原区间交范围检查裁决，原本就越界的请求返回无效输入，不会回绕。
- 经 `F_NOCACHE` 打开的描述符不经过统一缓存，读写缓冲与文件区间应落在 `io_align` 边界；缓冲一侧由 `hio_buf::AlignedBuf` 保证，`file_advise` 则用 `F_RDAHEAD` 开关顺序预读，`Advise::DontNeed` 直接返回。

### 非 macOS 交叉构建

非 macOS 目标下不编译驱动、网络与文件模块，`platform` 模块也不存在，crate 只保留空的根模块。上层工作区因此可以在 Linux、Windows 等环境完成跨平台编译与检查。
