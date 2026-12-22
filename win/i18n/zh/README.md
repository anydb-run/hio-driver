# hio_win

hio 运行时的 Windows 后端，面向 MSVC 工具链，直接基于完成端口与 Windows 11 `IoRing` 实现，向单核执行循环提供处理器组拓扑、跨线程唤醒、TCP、UDP、Unix 域套接字与文件原语。

Windows 的完成端口不区分事件类型，一次等待可以同时收割多条完成记录。`hio_win` 为每个循环创建并发度为 1 的私有端口，把提交、收割与唤醒收敛到同一线程；逻辑处理器超过 64 个时，亲和性按处理器组编码。文件层在 Windows 11 上把 `IoRing` 的完成事件经 `NtAssociateWaitCompletionPacket` 汇入同一端口；`WinFile` 的定位读写因句柄绑定端口只能走 Overlapped，环形路径服务于刷盘与固定文件/固定缓冲入口，每个请求在提交前选定唯一路径，不再于失败后改道重试。

## 核心特点

- 多处理器组：`WinTopo` 通过 `GetLogicalProcessorInformationEx` 读取处理器核、NUMA 节点与组亲和性，并用 `GetProcessGroupAffinity` 过滤进程不可用的处理器；CPU 标识编码为 `组号 << 6 | 组内位`，放置时调用 `SetThreadGroupAffinity`。
- 零分配完成槽位：每个在途操作占用一个 64 字节、缓存行对齐的槽位，前 32 字节正好覆盖 64 位 `OVERLAPPED`，内核回传的地址就是槽位地址；4KB 页基址缓存把地址解析回槽位，外来或过期地址被直接丢弃而不解引用。一次 `GetQueuedCompletionStatusEx` 最多收割 256 条记录。
- 零分配重叠状态：`WSARecvMsg`/`WSASendTo`/`WSASendMsg`/`AcceptEx`/`ConnectEx` 与流式 `WSARecv`/`WSASend` 的内核可见状态（`WSABUF` 表项与字节计数、收发地址、控制缓冲区、accept 地址缓冲）放在线程局部的 `OpPool` 槽位中，地址在提交到完成之间固定；状态随负载一起进入孤儿表，取消后排空完成时才归还池，稳态每包不再 `Box::new`。散列收发的 `WSABUF` 表在 16 段以内同样取自池，超过窗口才分配向量。
- 无系统调用唤醒：`WinWake` 以运行、已通知、空闲三态共享标志协调发送方与目标循环；目标运行或通知已送达时只改原子标志，仅当目标空闲才用 `PostQueuedCompletionStatus` 投递唤醒记录；撞上在途认领的发送方等待其落定，认领失败撤回后由等待者补发唤醒。
- 扩展指针懒解析：`AcceptEx`、`GetAcceptExSockaddrs`、`ConnectEx`、`TransmitFile`、`WSARecvMsg`、`WSASendMsg` 均按地址族在首次用到时解析。解析出的非空指针写入进程级共享表，本进程的其它循环直接取用；本循环记住成功（含提供程序返回的空指针）与提供程序明确不支持这两类答复，不再重复询问；其它失败不写缓存，留给下一次调用重试。初始化时以 `XP1_IFS_HANDLES` 探测各地址族，支持时设置 `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` 与 `FILE_SKIP_SET_EVENT_ON_HANDLE`，同步完成不再投递记录。
- 托管接收：`ZeroRecvProbe` 以 RAII 持有零字节 `WSARecv` 的槽位，析构即取消，槽位不会泄漏；探测值在整个生命周期内借用套接字，取消永远不会指向已关闭或已复用的句柄，零长度描述符使用静态地址。随后用 `FIONREAD` 读取可读字节数，按提示借用最小可容纳的尺寸类，再一次性读入。
- UDP 分段与合并：`UDP_SEND_MSG_SIZE` 提供发送侧分段（USO），单次分段数受提供程序上限约束，IPv4 负载上限 65507 字节、IPv6 为 65487 字节；`UDP_RECV_MAX_COALESCED_SIZE` 开启接收侧合并（URO），`UDP_COALESCED_INFO` 与流量类别从 `WSAMSG` 控制缓冲区按边界校验解码。套接字收养时以 `SIO_UDP_CONNRESET` 关闭 ICMP 端口不可达错误上报。
- Unix 域套接字：Windows 10 起的 `AF_UNIX` 流式套接字，路径按 UTF-8 编码并以 NUL 结尾，拒绝空路径、抽象名称、内部 NUL 与超长路径；客户端连接前先绑定三字节空地址。`WSAEADDRINUSE` 时只删除仍为重解析点且探测连接返回 `WSAECONNREFUSED` 的陈旧套接字文件。
- 文件与目录原语：`WinFile` 的定位读写固定走 Overlapped（句柄已绑定完成端口，而 `IoRing` 读写与 `ReadFileEx` 一样拒绝绑定端口的句柄），Windows 11 的 `IoRing` 承担刷盘与固定文件/固定缓冲入口的定位读写；元数据操作走 Overlapped，打开超时路径、改写长度、枚举目录等阻塞调用交给首次使用时启动的单线程文件 offload 工作线程。`TransmitFile` 把文件区间送入套接字，单次上限 0x7FFF_FFFE 字节。
- 挂载监听：卷接口变更经 `CM_Register_Notification` 投递到完成端口；`GetLogicalDriveStringsW` 与逐卷查询放在共享 offload 工作线程执行，首次轮询把完整快照与空表求差，直接产出一批 `Mounted` 事件。
- 硬件自适应与 QoS：处理器核按 `PROCESSOR_RELATIONSHIP.EfficiencyClass` 区分 P/E 核（值越高越偏性能）；`low_power` 读取系统电源状态判断电池省电与交流电离线；`set_eco_qos` 为线程开启 `ThreadPowerThrottling` 的 `EXECUTION_SPEED`，`apply_worker_qos` 仅在进程显式启用 `request_worker_eco_qos` 或系统处于 `low_power` 时才开启 EcoQoS，默认平衡模式让阻塞/文件线程与事件循环保持相同正常优先级。所有探测与设置失败都静默回退，不改变编译期 `Cap`。

## 特性门控

- 默认空特性：`WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`low_power`、`eco_qos_enabled`、`set_eco_qos`、`request_worker_eco_qos`、`worker_eco_qos`、`apply_worker_qos`、`set_normal_priority`、`set_preferred_node`
- `net`（连带开启 `hio_buf`、Winsock 与文件系统绑定）：`UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、`NetDriver`、`NetStdDriver` 与 `NetExtDriver` 实现
- `tcp`（连带开启 `net`）：`ZeroRecvProbe`、`TcpDriver` 实现、`AcceptEx`/`ConnectEx` 建连、向量收发、托管收包
- `idle`（连带开启 `tcp`、`hio_trait/idle`）：`WinIdleSet` 与 `IdlePollDriver` 实现
- `udp`（连带开启 `net`）：`UdpDriver` 实现、批量收发、USO/URO、ECN
- `uds`（连带开启 `net`）：`UdsDriver` 与 `UdsHandlePassDriver` 实现、`AF_UNIX` 路径编码、陈旧路径回收与句柄传递
- `fs`（连带开启 `hio_buf`、安全与文件系统绑定）：`WinFile`、`FixedIoRef`、`IoRingSummary`、`FsDriver`、`FsExtDriver` 与 `FsBulkDirDriver` 实现、`IoRing` 探测与文件 offload 工作线程
- `proc`（连带开启安全、控制台、文件系统与库加载绑定）：`ProcSpawnDriver` 实现、`CreateProcessW` 句柄白名单与进程信号
- `shm`（连带开启内存与安全绑定）：`WinShm`、`ShmDriver` 实现
- `signal`（连带开启 `parking_lot`、控制台绑定）：`WinSignal`、`SignalDriver` 实现
- `tty`（连带开启控制台与文件系统绑定）：`WinRawGuard`、`TtyDriver` 实现
- `watch`（连带开启安全、文件系统、库加载与系统服务绑定）：`WinDirWatch`、`WinMountWatch`、`WatchDriver` 与 `MountWatchDriver` 实现
- `test-support`：测试专用的 `simulate_ctrl_event` 与诊断计数器（`teardown_leak_cnt`、槽位/页/孤儿/等待包/offload 计数），让集成测试直接驱动控制台事件与资源路径

同时开启 `fs` 与 `tcp` 时，`WinDriver` 额外实现 `SendFileDriver`，并提供 `send_file_handle` 与 `send_file_raw`，用 `TransmitFile` 完成文件到套接字的传输。

## 文件布局

- `src/lib.rs`：模块组织、特性门控与 crate 根公开导出。
- `src/error.rs`：文件、监听、进程、共享内存、信号与控制台的错误构造统一收口。
- `src/path.rs`：`WidePath` 与 `path_view_to_wide`，在构建 future 前把路径编码为 NUL 结尾的 UTF-16，短路径留在栈上。
- `src/iocp/`：`WinPlatform`、`WinDriver`、来自 `hio_trait` 的 `AuxDrain`、基于 `ihash` 的页地址与孤儿表、基于 `hio_slab::WeakHookList` 的排空与回收注册、完成端口收割。
- `src/fs.rs` / `src/fs/`：`WinFile`、`FsDriver`、`SendFileDriver` 入口；`driver/` 按打开、环形定位读写与 Overlapped 定位读写拆分，`buf.rs` 管理固定缓冲引用。
- `src/fs_ext.rs`、`src/fs_bulk.rs`：`FsExtDriver`（散列读写、范围锁、链接与时间戳）与 `FsBulkDirDriver`（单遍批量目录扫描与卷信息）。
- `src/handle.rs`：文件、目录与批量扫描共用的句柄打开辅助函数、共享模式与卷块大小探测。
- `src/idle.rs`：`WinIdleSet` 与 `IdlePollDriver` 实现，结合对齐唤醒页与 `ZeroRecvProbe` 监听批量空闲连接。
- `src/offload.rs`：首次使用时启动的共享阻塞工作线程，承接文件打开/枚举与挂载快照。
- `src/slice_table.rs`：散列收发共用的内联或堆溢出 `WSABUF` 分片表。
- `src/tcp/`：`TcpDriver` 实现，按职责拆为 `mod.rs`（驱动与流）、`accept.rs`（`AcceptEx` 与 `ConnectEx`）、`file.rs`（`TransmitFile`）、`probe.rs`（`ZeroRecvProbe` 与托管收包）、`vec.rs`（向量收发）。
- `src/mount/` / `src/watch/`：卷接口监听与会话内目录/进程/句柄监听；挂载快照、通知表与目录槽位分属 `snapshot.rs`、`watch_table.rs`、`cm.rs`。
- `src/raw_guard.rs`：包装 `hio_slab::RawGuard` 的缓冲区恢复标记，取消路径与完成路径共用同一次重建。
- `src/topo.rs`：`WinTopo`、处理器组与 P/E 核探测、电源与 EcoQoS 探测、软绑核提示、`WinClock`、`mono_now_ns`。
- `src/wake.rs`：三态清醒标志与 `PostQueuedCompletionStatus` 唤醒，实现 `WinWake`。
- `src/op_pool.rs`：按状态类型分块预分配的 `OpPool`/`OpCell`，为重叠操作提供地址稳定的槽位。
- `src/ioring/`：`IoRing` 动态加载、直接复用 `windows-sys` 生成布局的 `IoRingBridge`、`IoRingSummary` 与等待完成包关联；固定句柄/固定缓冲注册，`FileRef`/`BufRef` 同时支持原始与注册引用。
- `src/key.rs`：完成端口哨兵键；普通提交靠重叠指针解析，唤醒、`IoRing` 与等待完成包各占一个保留键。
- `src/net.rs` / `src/net/`：`UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、Winsock 扩展缓存与地址编码，按地址、缓冲、错误、扩展、选项与 `WSA` 调用拆分。
- `src/net_ext.rs`：`NetExtDriver` 的套接字调优、`FIONREAD` 与散列数据报。
- `src/udp.rs` / `src/udp/`：`UdpDriver` 实现，按职责拆为 `driver/mod.rs`（trait 委派）、`driver/caps.rs`（能力探测与套接字选项）、`driver/recv.rs` 与 `driver/send.rs`（单包与批收发）、`driver/gso.rs`（USO 与逐包回退），`batch.rs`、`cmsg.rs`、`offload.rs`、`ov.rs` 提供底层收发与叠加操作。
- `src/uds.rs`：`UdsDriver` 实现、本地地址编码与陈旧路径回收。
- `src/uds_pass.rs`：用 `DuplicateHandle` 与帧格式在 `AF_UNIX` 上传送多个句柄，`MAX_PASS_FD` 限制单帧数量。
- `src/wait_packet.rs`：`IoRing` 与目录、进程、原始描述符监听共用的 `ntdll` 等待完成包入口。
- `src/proc.rs`：`ProcSpawnDriver` 实现、`CreateProcessW` 句柄白名单、进程信号映射与 `ntdll` 暂停/恢复。每次派生都用 `CREATE_NEW_PROCESS_GROUP` 建立独立控制台进程组，`Interrupt` 以 `CTRL_BREAK_EVENT` 只投递给该组，不波及父进程或其他进程。
- `src/shm.rs`：`WinShm`、`ShmDriver` 实现与页文件节映射。
- `src/tty.rs`：`WinRawGuard`、`TtyDriver` 实现、控制台几何与原始终端模式。
- `src/signal.rs`：控制台事件订阅与 `WinSignal`；订阅槽、待投递位图与唤醒替换复用 `hio_slab::SignalTable`。
- `examples/wake_cancel.rs`：跨线程唤醒、辅助排空、暂存提交与空闲回收演示。

## 使用与接口

以下完整可运行示例对应 `examples/wake_cancel.rs`：

```rust
//! 单个 Windows 事件循环上的跨线程唤醒、辅助排空与暂存提交。

#[cfg(target_os = "windows")]
use hio_trait::IoResult;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{AuxDrain, Clock, DriverCfg, IoDriver, IoResult, Platform, RemoteWake, Topology};
  use hio_win::{WinClock, WinPlatform, WinTopo, mono_now_ns};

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
  pub fn run() -> IoResult<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows 每个处理器组最多寻址 64 个 CPU，因此放置使用拓扑已编码进
    // CPU 标识中的组感知亲和性。
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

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
    let sender = thread::spawn(move || -> IoResult<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // 循环复位到空闲之前到达的唤醒，只会让下一轮变成没有内核记录的
    // 非阻塞扫描，因此发送方持续唤醒，直到真正收割到一条唤醒记录。
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // 没有向内核暂存任何操作，因此冲刷不递交任何内容。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 有界等待即使没有完成，也会在计时器到期后返回。
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // 空闲回收归还所有槽位与被放弃的负载。
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> IoResult<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### 基础驱动与跨线程唤醒

- `WinPlatform` 实现 `Platform`，`probe_topo` 返回 `WinTopo`，`new_driver` 创建绑定当前线程的 `Rc<WinDriver>` 与可跨线程传递的 `WinWake`；`WinDriver::new` 等价可用。
- `WinDriver` 实现 `IoDriver`：`flush_submit` 先排空辅助来源与信号投递，开启 `fs` 时再冲刷环形队列；`submit_wait(None)` 等到完成、唤醒或信号，`Some(d)` 限定等待时长，零时长只做一次非阻塞收割；`reclaim_idle` 回收空闲槽位页、孤儿负载与过期弱钩子；另提供 `has_dirty_reclaim`、`raw_poll_handle` 与 `local_wake`。
- `WinDriver` 自带 `cfg`、`iocp_raw`、`register_reclaim`、`register_aux_drain`、`init_blocking_thread`、`nop` 与 `nop_with_buf`；`wake_event_cnt`、`live_slot_cnt`、`live_page_cnt`、`orphan_cnt` 等诊断计数器仅在 `test-support` 下编译。
- `WinDriver::cfg` 返回实际生效的几何与等待策略：完成端口没有内核提交轮询线程与 I/O 轮询队列，所以 `PollMode::SqPoll`/`PollMode::IoPoll` 回退为 `Interrupt`；电池或电池省电模式下 `BusyPoll` 也强制回退。NAPI 与其预算清零，`sq_cap`、`cq_mult` 按内核报告的 `IoRing` 队列上限收紧。`PollMode::BusyPoll { us }` 保留为用户态空转预算；`IoRing` 提交始终不等待，环形完成经等待完成包汇入同一端口，由端口等待按调用方超时统一收割，慢速文件 I/O 不会拖住已就绪的网络完成、唤醒或亚毫秒超时。
- `WinDriver::init_blocking_thread` 供阻塞池 worker 在启动时调用，执行 `set_normal_priority` 与 `apply_worker_qos`；仅在进程通过 `request_worker_eco_qos(true)` 显式启用或系统处于 `low_power` 时切入 EcoQoS，否则维持正常优先级。
- `AuxDrain::drain` 返回本轮处理的条目数。`submit_wait` 在进入内核前与返回后各排空一次已注册来源，所以核心线程推入的条目无需等待定时器，其他线程推入的条目随唤醒一起到达。
- `WinWake` 实现 `RemoteWake`，`wake` 可在任意线程调用。句柄关闭后调用变为空操作；目标循环运行或通知已送达时只改共享标志，目标空闲时才投递唤醒记录；撞上在途认领则等待其落定，认领失败撤回后由等待者补发唤醒。`post_cnt` 统计真正进入内核的投递次数。

### 拓扑探测与时钟

- `WinTopo` 实现 `Topology`，读取处理器核、NUMA 节点与处理器组，按进程可用组过滤，并以节点、物理核、编号排序 `allowed_cpu_li`。`EfficiencyClass` 的最高值映射为 `CoreKind::Perf`，其余为 `CoreKind::Eff`，同构机器全部视为 P 核。`pin_current` 用组亲和性硬绑当前线程，`pin_verify` 读回组号与掩码校验。
- `low_power` 读取 `GetSystemPowerStatus`：`SystemStatusFlag` 的电池省电位或交流电离线都视为低功耗状态，查询失败返回 `false`。
- `eco_qos_enabled` 与 `set_eco_qos` 通过 `GetThreadInformation`/`SetThreadInformation(ThreadPowerThrottling)` 读写当前线程的 EcoQoS 执行速度控制；`request_worker_eco_qos` 设置进程级工作线程 EcoQoS 开关（默认关闭），`worker_eco_qos` 返回工作线程是否应启用 EcoQoS（进程显式开启或 `low_power` 为真时启用），`apply_worker_qos` 按该策略为当前线程应用 EcoQoS。文件 offload 工作线程已在启动时接入 `apply_worker_qos`，`WinDriver::init_blocking_thread` 供其他阻塞池使用；内核或电源策略拒绝时静默保持原状。
- `set_normal_priority` 把调用线程恢复到正常优先级，`WinDriver::new` 用它确保事件循环不会被阻塞线程抢占优先级。
- `set_preferred_node` 提供软绑核提示。Windows 的公开接口没有 `SetThreadPreferredNode` 导出，因此用 `SetThreadIdealProcessorEx` 指定理想处理器：调度器在不设硬亲和的前提下优先把线程放在该 CPU 上。它只是调度提示，不设置 NUMA 内存策略；需要确定的内存局部性时用 `pin_current` 的组亲和性硬绑。失败时线程保持未绑定。
- `WinClock` 实现 `Clock`，`now_ns` 与 `mono_now_ns` 都读取性能计数器；频率只在首次查询时读取并缓存，换算用 128 位中间值避免溢出。
- `platform` 模块仅在 Windows 构建中存在，`IS_NATIVE` 恒为真。

### 通用套接字与缓冲区

需开启 `net` 特性。

- `UnboundSock` 封装尚未归属某循环的描述符，实现 `AsRawSocket` 与 `AsSocket`，可用 `domain`、`sock_type` 查看协议族与类型，并可跨线程按值迁移。
- `WinSock` 是已被循环收养的套接字，提供 `raw_socket`、`raw_handle`、`domain`、`sock_type`、`skip_iocp_on_success` 与 `is_bound`，实现 `AsRawSocket`；开启 `tcp` 后另实现 `AsKtlsFd`，但 Windows 没有内核 TLS 路径，`ktls_supported` 恒为假。析构时先取消该句柄的全部在途操作，再关闭描述符。
- `WinBufPool` 与 `WinManagedBuf` 分别是 `hio_buf::ManagedBufPool` 与 `ManagedBuf` 的类型别名，与其它后端共用同一实现。池提供 `buf_cap`、`buf_len`、`live_buf_cnt`、`total_arena_cnt` 与 `mapped_byte_cnt`；缓冲区提供 `len`、`cap`、`is_empty`、`class`、`as_slice`，并实现 `Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` 与 `SetLen`。
- `WinDriver` 实现 `NetDriver`、`NetStdDriver` 与 `NetExtDriver`：`NetDriver` 提供 `sock_open`、`sock_adopt`、`buf_pool_new`、`buf_acquire` 与 `sock_close`；`NetStdDriver` 提供 `sock_from_std_tcp`、`sock_from_std_tcp_listener`、`sock_from_std_udp` 与 `sock_from_std_udp_with_cfg`；`NetExtDriver` 提供套接字选项调优、`FIONREAD` 探测与散列数据报收发。所有套接字以重叠、非继承方式打开并设为非阻塞；收养时绑定到本循环端口，并按 `SockCfg` 应用地址复用、`TCP_NODELAY`、收发缓冲与 `IPV6_V6ONLY`。

### TCP 传输

- 开启 `tcp` 特性后，`WinDriver` 实现 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 与 `tcp_shutdown`。
- `tcp_accept_unbound` 用 `AcceptEx` 接收，新描述符在端口外打开，可先迁移到其他核心再收养；`tcp_connect` 与 `tcp_connect_with` 用 `ConnectEx` 建连，后者把首包随握手送出。
- 向量收发以 16 个内联 `WSABUF` 为界，超出后移到堆；`tcp_send_zc` 与 `tcp_send` 相同，重叠发送本身不再复制调用方缓冲。
- `WSARecv` 的完成标志写入在途槽位的重叠记录，而不放在异步栈帧，取消后内核仍可安全写回。
- `tcp_recv_managed` 以零字节 `WSARecv` 等待可读，读取 `FIONREAD` 后按提示借用最小尺寸的池块；数据被其他读者取走时归还池块并重新等待。
- 同时开启 `fs` 与 `tcp` 时，`WinDriver::send_file_handle` 与 `SendFileDriver::send_file_raw` 用 `TransmitFile` 分块搬运，单块上限 0x7FFF_FFFE 字节；文件提前结束时返回已发送字节数。
- `ZeroRecvProbe`（开启 `tcp` 后于 crate 根导出）封装可取消的零字节 `WSARecv` 就绪探测；开启 `idle` 特性时，`WinIdleSet` 与 `WinDriver` 的 `IdlePollDriver` 实现借助它和对齐唤醒页在单次等待中批量回收并重装空闲套接字探测。

### UDP 批处理与分段

需开启 `udp` 特性。

- `WinDriver` 实现 `UdpDriver`，包含同步配置（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、异步单包与批收发（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻塞快路径（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 已连接套接字用 `udp_send_connected` 与 `try_send_connected` 发送，省略目的地址；`sock_from_std_udp_with_cfg` 收养标准 UDP 套接字并尽力应用配置。
- 单批上限由批次容量决定，分段发送受单次 `WSASendMsg` 的分段数上限约束。`gso_max_seg` 读取 `UDP_SEND_MSG_SIZE` 判断提供程序是否支持 USO，支持时返回整个负载预算，否则返回 1；不支持分段或超限的错误自动退回逐包发送。
- `set_gro` 以 `UDP_RECV_MAX_COALESCED_SIZE` 开关接收合并；不可用的提供程序忽略该设置。接收消息的控制缓冲区按长度与偏移逐条校验，截断或损坏时停止解码。
- `set_tos_ecn` 对 IPv4 写入 `IP_TOS`，对 IPv6 写入 `IPV6_TCLASS`；接收端从 `IP_RECVTOS` 或 `IPV6_RECVTCLASS` 附加的流量类别中取低两位作为 ECN 码点。
- 数据报套接字在收养时以 `SIO_UDP_CONNRESET = FALSE` 阻止 ICMP 端口不可达在后续接收中表现为 `WSAECONNRESET`；同时开启 `IP_RECVTOS`，IPv6 另开 `IPV6_RECVTCLASS` 与 `IP_RECVTOS`。

### Unix 域套接字

需开启 `uds` 特性。

- `WinDriver` 实现 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 与 `uds_shutdown`。
- 路径必须是可编码为 UTF-8 的文件系统路径；空路径、首字节为 NUL 的抽象名称、内部 NUL、以及连同结尾 NUL 放不进 `sun_path` 的长度都会被拒绝。
- Windows 要求 `ConnectEx` 的目标套接字先有本地地址，因此客户端先绑定三字节空地址；`AcceptEx` 每次接收预留两侧完整地址存储及文档要求的余量。
- `uds_bind` 遇到 `WSAEADDRINUSE` 时检查该条目：只有仍为重解析点且探测连接返回 `WSAECONNREFUSED` 的套接字文件会被删除后重试；活动监听者、普通文件、目录与符号链接保持原样。
- `WinDriver` 实现 `UdsHandlePassDriver`（`uds_send_with_handle`、`uds_recv_with_handle`、`uds_peer_pid`），`uds_recv_with_handle` 直接把帧读入调用方缓冲，不再中转临时分配；空负载帧在复制任何句柄之前作为无效数据拒绝，因为流上的零长度结果表示对端 EOF。负载超过缓冲容量时先排空整帧再报错，避免后续帧错位。

### 文件操作与零拷贝发送

需开启 `fs` 特性。

- `WinFile` 实现 `AsRawHandle` 与 `Debug`。句柄以 `Rc<OwnedHandle>` 保存，每个在途操作持有自己的克隆，取消 future 并丢弃值后仍由最后一个持有者关闭。
- `WinDriver` 实现 `FsDriver`（`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`）、`FsExtDriver`（散列读写、范围锁、链接与时间戳）与 `FsBulkDirDriver`（单遍批量目录扫描与卷属性）。
- `file_read_at` 与 `file_write_at` 只走 Overlapped：`WinFile` 句柄已绑定完成端口，而 `IoRing` 读写与 `ReadFileEx` 一样拒绝端口绑定的句柄；提交前一次选定路径，不再于失败后改道重试。`file_sync` 在环支持刷新时只用环形刷新，否则只交给文件 offload 工作线程的 `FlushFileBuffers`；`file_set_len` 与 `file_alloc` 用 `SetFileInformationByHandle` 的 `FileEndOfFileInfo` 与 `FileAllocationInfo` 完成，后者只扩大预留而不缩小；`file_advise` 不改变数据，直接返回成功。
- 定位读写只经 `file_read_at` / `file_write_at` 走 Overlapped 完成端口路径。`fs_offload_pending_cnt` 与 `fs_offload_orphan_cnt` 观测未完成与已取消但未收割的任务。
- 文件 offload 工作线程在首次阻塞文件调用时启动，单线程执行打开、同步、改长、预分配、元数据与目录操作；worker 启动时调用 `apply_worker_qos`，按进程 Opt-in 与系统低功耗状态决定是否开启 EcoQoS；任务经通道送达，完成结果与一次唤醒返回循环，循环退出时先关闭通道再等待线程结束。
- `ioring_info` 返回 `Option<IoRingSummary>`，其中 `version`、`sq_size`、`cq_size` 以及 `can_read`、`can_write`、`can_flush`、`can_cancel`、`can_register_file`、`can_register_buf` 描述当前环；`ioring_sentinel_cnt` 与 `ioring_cqe_cnt` 统计唤醒记录与完成项。环不可用时 `ioring_read_fixed`/`ioring_write_fixed` 返回错误，`file_sync` 改走文件 offload 工作线程。
- `ioring_register_file_li` 与 `ioring_register_buf_li` 分别把文件句柄数组与 `IORING_BUFFER_INFO` 数组注册为固定项，完成后返回固定表的基索引（注册会整体替换旧表，因此当前恒为 0）；内核未导出对应入口或 `IsIoRingOpSupported` 不支持时返回 `Ok(None)`，调用方继续使用原始句柄与指针。`ioring_read_fixed` 与 `ioring_write_fixed` 用 `FixedIoRef` 同时指定固定文件与固定缓冲区索引，经 `IORING_REF_REGISTERED` 提交，内核不再解析原始句柄与用户指针。缓冲区注册要求地址满足 `hio_buf::io_align()`（`max(ALIGN_4K, page_byte())`），否则返回 `InvalidInput`，因为内核会直接读取这块固定内存。两者都是 `unsafe`：调用方须保证句柄在完成前保持打开、缓冲区地址在完成前保持可读；记录数组本身先复制进注册项，future 被取消时副本随孤儿表存活到完成，内核不会读到已释放的数组。注册项本身也走环形提交队列，队列满时先提交再重试。

### 目录、进程与句柄监听

需开启 `watch` 特性。

- `WinDriver` 实现 `WatchDriver`：目录用重叠 `ReadDirectoryChangesW` 双缓冲读取，子进程退出与原始句柄就绪经 `NtAssociateWaitCompletionPacket` 汇入同一完成端口，不启动后台线程。
- `raw_fd_wait` 对重叠管道提交零字节读并把事件关联到等待完成包；未以 `FILE_FLAG_OVERLAPPED` 打开的同步管道无法异步等待，直接返回 `Unsupported`，不再以“未就绪”结果让调用方空转。
- 等待完成包 future 取消时先 `CancelIoEx` 管道读，重叠记录随关联事件上报的完成一起释放，循环线程不调用阻塞的 `GetOverlappedResult`。关联在注册瞬间已信号时以 `RemoveWaitCompletionPacket = TRUE` 撤销陈旧完成，避免收割计数虚增。
- 等待完成包在 future 建立前创建或关联失败时，已提交的管道读同样先取消并结算；仍报告 `ERROR_IO_INCOMPLETE` 的记录连同事件句柄一并泄漏，不在内核仍可能写入时释放。
- 取消发生在循环状态已被借用时，句柄进入基于 `hio_slab::DeferQueue` 的线程本地延迟队列，下一轮 `flush_submit`/`submit_wait` 结算。取消或关闭产生的完成状态映射为关闭句柄错误，不映射成超时。

### 控制台信号

需开启 `signal` 特性。

- `WinSignal` 是控制台事件订阅句柄，`WinDriver` 实现 `SignalDriver`：`Cap::signal` 为 `SignalSet::SHUTDOWN`，覆盖中断、退出、关闭、注销与终止（`CTRL_CLOSE_EVENT` 映射为 `SignalKind::Close`，`SignalKind::Hangup` 仅由 Unix 提供，在此返回不支持）；`signal_open` 校验请求集合，`signal_next` 等待下一次投递。句柄只弱引用所属循环，循环销毁后调用返回错误；经其他循环的驱动使用该句柄会被拒绝，`signal_close` 幂等释放订阅。打开新句柄前先收割历史投递，事件不会重放到它上面。

### 非 Windows 交叉构建

非 Windows 目标下不编译驱动、网络、文件与信号模块，`platform` 模块与全部公开导出都不存在，crate 编译为空库。上层工作区因此可以在 Linux、macOS 等环境完成跨平台编译与检查。
