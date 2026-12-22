# hio_linux

hio 运行时的 Linux 后端，同时提供 `io_uring` 完成型事件循环与 `epoll` 就绪型事件循环，向单核执行循环提供拓扑探测、跨线程唤醒、固定文件槽位、TCP、内核 TLS、UDP 批处理与分段聚合、Unix 域套接字及文件异步原语。

一份发布物按运行环境自动选择后端：新内核走 `io_uring`，旧内核或受限容器回落 `epoll`。两种循环共享同一套公开类型，`LinuxDriver` 与各句柄都是编译期后端的枚举，协议层无需感知实际实现。

完成型内核请求在返回前一直持有缓冲区与描述状态，普通系统线程又不归属任何环。`hio_linux` 将环实例、在途槽与缓冲池固定于单个工作核，仅跨线程共享唤醒句柄 `LinuxWake`；唤醒优先走共享原子清醒标志，同进程工作核可直接通过消息环投递完成事件。

## 核心特点

- 双后端自动适配：`LinuxBackend` 区分自动、强制 `io_uring` 与强制 `epoll`；自动模式把探测结论存进进程级三态缓存（未知、可用、不可用）。未知时先查 `io_uring_disabled` 再实际建环，成功记可用、能力拒绝记不可用；可用时直接建环，运行期被禁用则改记不可用；不可用时直接走 `epoll`。瞬时资源短缺只回落，不改缓存。
- 失败即回落：`io_uring_setup` 返回 `ENOSYS`、`EPERM`、`EACCES` 或 `EINVAL` 时记为永久不可用并切换到 `epoll`；`io_uring_disabled=2` 的系统不探测。瞬时短缺之外的其余错误原样上抛且不缓存。
- 句柄跨后端即时报错：把 `epoll` 循环的套接字或文件交给 `io_uring` 驱动会得到 `InvalidInput`，不会触碰不属于该循环的描述符。
- 零封装内核接口：提交队列项、完成队列项与共享环头按内核 ABI 逐字节映射，由编译期尺寸与偏移断言校验，不经第三方封装库。
- 渐进特性协商：环初始化按内核版本支持程度回退 `EINVAL` 标志，操作码探测与环描述符注册均尽力启用并在缺失时退回通用路径。
- 混合跨核唤醒：`LinuxWake` 持有清醒标志、`eventfd` 与目标环描述符；目标核未休眠时不触发系统调用，跨工作核优先走 `IORING_OP_MSG_RING` 零句柄投递，普通线程回退 `eventfd`。
- 异步取消与孤儿回收：`OpFuture` 在在途状态被丢弃时移交缓冲所有权至槽上下文并排队异步取消，内核延迟返回后再释放缓冲区、缓冲环借块或新接收描述符。
- 单次提交等待：唤醒轮询与暂存提交随同一个 `submit_and_wait(1, ...)` 进入内核，等待轮次不再为提交多付一次系统调用。
- 复用临时缓冲：短路径打开与小型分散聚集共用驱动内的 `ScratchPool`，路径缓冲与 `iovec` 表随轮次复用，空闲时按保留上限节流回收。
- 单次槽位查找：完成事件用一次 `get_checked_mut` 同时校验代际并取得槽位，已释放或过期的完成直接丢弃，不重复查表。
- 同步析构：`LinuxFile` 与 `LinuxSock` 共享单核 `Rc<OwnedFd>`，在途操作各持克隆；`Drop` 经默认 `file_drop` / `sock_drop` 在调用线程取消安全地释放，不排队任务。
- 条件化空闲回收：`has_dirty_reclaim` 只在 slab 出现可回收页、注册了回收钩子或暂存缓冲超出保留上限时置真，空转循环因此可以无限阻塞而不空转。
- 正交特性切片：`uring`、`poll` 与 `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` 各自独立门控编译；非 Linux 目标编译为空库，保证上层工作区可完成跨平台检查。
- 硬件与环境探测：共享拓扑探测在同一次遍历中读取每个允许 CPU 的 `cpu_capacity`，快照直接给出最终的 Perf/Eff 分类（`/sys/devices/cpu_atom/cpus` 列表与 `cpu_capacity` 极值，均无信息则视为 Perf）；`tune` 模块沿本进程 cgroup v2 的 `cpu.max`（或 v1 `cpu,cpuacct` 挂载下的 `cpu.cfs_quota_us`）祖先链判断 CPU 配额，从 ACPI 平台档位或电池状态判断低功耗模式；`ProfileEnv` 由 `hio` 的运行构建器组装，只携带基础页大小与预设，配额、低功耗与拓扑快照在推导 `HardwareProfile` 时折算。`probe_eff_cpu_li` 在同一次探测内给出能效核列表，`confine_eff_cpu` 把阻塞 worker 限制在该集合上，`bind_local_numa` 为首个允许核的 NUMA 节点设置 `MPOL_PREFERRED`，已持有拓扑的调用方改用 `bind_local_numa_node` 直接指定节点；内核不支持、权限不足或节点越界时返回 `false` 而不失败。
- 共享 Linux 原语：拓扑、时钟、信号引擎、批量目录扫描、进程派生、共享内存、文件监听与内核 TLS 由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 集中实现，本 crate 只做契约绑定与重导出。

## 特性门控

- 默认特性（`uring`、`poll`）：双后端可选择
- `uring`（连带开启 `hio_uring`）：`io_uring` 完成型循环与 `hio_uring` 的原始环操作码常量
- `poll`（连带开启 `hio_epoll`）：`epoll` 就绪型循环
- `net`（连带开启 `hio_posix/net`、两后端 `net`）：两后端共用的 `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`、`LinuxManagedBufRaw`；`io_uring` 固定文件槽位表
- `tcp`（连带开启 `net`、`hio_posix/tcp`、两后端 `tcp`）：`TcpDriver`；`io_uring` 缓冲环托管收包（含 `ENOBUFS` 重补）与 `SEND_ZC`，`epoll` 就绪驱动收发
- `ktls`（连带开启 `hio_linux_sys/ktls`）：`SOL_TLS` / `TCP_ULP` 密钥安装；同开 `tcp` 时 `LinuxSock` 实现 `AsKtlsFd`，开启本特性后 `ktls_supported` 报告探测结果，`install_ktls` 经 `install_ktls_stream` 安装收发密钥
- `udp`（连带开启 `net`、`hio_posix/udp`、两后端 `udp`）：`UdpDriver`、批量收发、`set_ttl` / `dont_frag_ok` 与非阻塞突发快路径；`io_uring` 另有 GSO/GRO 分段聚合
- `uds`（连带开启 `net`、`hio_posix/uds`、两后端 `uds`）：`UdsDriver` 实现、`AF_UNIX` 路径与抽象套接字异步建连收发
- `fs`（连带开启 `hio_posix/fs`、`hio_linux_sys/fs`、两后端 `fs`）：`LinuxFile`、`FsDriver` 定点读写、`O_DIRECT`、`fsync`/`fdatasync`、预分配与目录管理
- `signal`（连带开启 `hio_posix/signal`、`hio_linux_sys/signal`、两后端 `signal`）：`SignalDriver`、`LinuxSignal`；两后端共用 `sigaction` 处理器与唤醒描述符槽位
- `shm`（连带开启 `hio_linux_sys/shm`、两后端 `shm`）：`ShmDriver` 与 `LinuxShm`
- `proc`（连带开启 `hio_linux_sys/proc`、两后端 `proc`）：`ProcSpawnDriver`、`proc_spawn` 与 `proc_kill`
- `tty`（连带开启 `hio_posix/tty`、两后端 `tty`）：`TtyDriver` 与 `PosixRawGuard`
- `watch`（连带开启 `hio_linux_sys/watch`、两后端 `watch`）：`WatchDriver`、目录监听、进程退出等待、原始描述符等待与 `LinuxMountWatch` / `LinuxMountWatchHandle`

至少需要 `uring` 或 `poll` 之一，否则 Linux 目标编译失败。同时开启 `fs` 与 `tcp` 时，`LinuxDriver` 额外实现 `SendFileDriver`：`io_uring` 走管道池 `splice`，`epoll` 走 `sendfile`。

## 文件布局

本 crate 只保留后端选择与便携句柄层，两种事件循环的实现位于各自的后端 crate。

- `src/lib.rs`：模块组织、特性门控与 crate 根公开导出。
- `src/tune.rs`：P/E 核类型与能效核列表、cgroup CPU 配额、低功耗状态与 NUMA 本地绑定探测。
- `src/select/mod.rs`：`LinuxBackend` 选择、一次性探测、`LinuxDriver` / `LinuxWake` / `LinuxPlatform` 与各句柄枚举的契约转发；`forward!`、`forward_pair!`、`forward_async_triple!` 等声明式宏按变体生成转发实现。
- `src/select/cache.rs`：进程级 `io_uring` 可用性三态缓存（未知、可用、不可用），各工作核共享同一次探测结论。
- `src/select/fut.rs`：按后端直投 future，不包一层协程，省去多一次轮询与重复的状态机。
- `src/select/net.rs`：两后端共用的 `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf` / `LinuxManagedBufRaw`，以及 `LinuxSock` 的 `AsKtlsFd` 按键安装。
- `src/select/tcp.rs`、`udp.rs`、`uds.rs`、`fs.rs`、`ext.rs`、`mount.rs`：把各驱动契约按当前后端转发到 `io_uring` 或 `epoll`。
- 拓扑、时钟、信号引擎、批量目录扫描、进程派生、共享内存、文件监听与内核 TLS 由 hio_linux_sys 实现，crate 根仅重导出 `LinuxTopo`、`LinuxClock`、`mono_now_ns`、`LinuxSignal`、`LinuxShm`、`LinuxDirWatch`、`LinuxMountWatch`、`LinuxMountWatchHandle` 与 kTLS 接口。
- `io_uring` 完成型实现（内核 ABI、环、取消、唤醒、套接字、缓冲环与文件原语）位于 [hio_uring](https://docs.rs/hio_uring)。
- `epoll` 就绪型实现位于 [hio_epoll](https://docs.rs/hio_epoll)。
- `examples/wake_cancel.rs`：跨线程唤醒、异步空操作与超时缓冲归还演示。

## 使用与接口

以下完整可运行示例对应 `examples/wake_cancel.rs`：

```rust
//! 单个 Linux 事件循环上的混合唤醒、异步空操作与超时缓冲归还。

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring 循环。
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// 运行演示。
  pub fn run() -> io::Result<()> {
    // 原始空操作与超时槽位只存在于完成型后端。
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // 普通系统线程不持有环，因此只能抬高事件计数。
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // 异步空操作经同一个循环完成。
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // 超时保持缓冲存活，到期后原样归还。
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 后端选择

- `LinuxBackend::Auto` 默认自动探测：环境变量 `HIO_LINUX_BACKEND` 优先，其次读取 `/proc/sys/kernel/io_uring_disabled`，最后用一次真实的 `io_uring_setup` 验证；成功建立的环直接投入使用，不额外创建探测环。
- `HIO_LINUX_BACKEND` 接受 `auto`、`uring`、`io_uring`、`epoll` 与 `poll`，其他取值返回 `InvalidInput`。
- `LinuxDriver::with_backend` 可显式强制后端；请求未编译进来的后端返回 `Unsupported`。
- `LinuxDriver::backend` 返回实际使用的 `IoUring` 或 `Epoll`。
- `LinuxPlatform::new_driver` 等价于 `LinuxDriver::new`，使用自动模式。

### 基础驱动与跨核唤醒

- `LinuxPlatform` 实现 `Platform`，通过 `new_driver` 创建绑定当前线程的 `Rc<LinuxDriver>` 与可跨线程传递的 `LinuxWake`。
- `LinuxDriver` 实现 `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`），并提供 `cfg`、`live_slot_cnt`、`as_uring` 与 `as_epoll`。完成型方法与环观测方法（`nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res`、`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）属于具体循环，通过 `as_uring()` 取到 `UringDriver` 后调用。
- `LinuxWake` 实现 `RemoteWake`，`wake` 供普通线程使用，`wake_from_core` 在调用线程持有驱动且两端都是 `io_uring` 时优先走消息环直投，否则回退 `eventfd`。

### 拓扑探测与时钟

- `LinuxTopo` 实现 `Topology`，读取系统 CPU、NUMA 节点、超线程组与 cpuset/cgroup 限制并提供核亲和性绑定。
- `LinuxClock` 实现 `Clock`，`mono_now_ns` 返回单调纳秒时间戳。
- `platform::IS_NATIVE` 标明当前构建是否面向 Linux 平台。

### 通用套接字与固定文件表

需开启 `net` 特性。

- `UnboundSock` 封装尚未绑定到具体事件循环的底层套接字描述符（实现 `AsRawFd` 与 `AsFd`，`domain` / `sock_type` 查看协议族与类型），可通过 `sock_adopt` 迁移至目标核。
- `LinuxSock` 由 `io_uring` 或 `epoll` 变体组成，提供 `raw_fd`、`domain`、`sock_type` 与 `detach_fd`；`io_uring` 变体还有固定文件槽位索引 `fixed_idx`，随所有权析构自动注销槽位并关闭描述符。
- `LinuxBufPool`、`LinuxManagedBuf` 与 `LinuxManagedBufRaw` 提供按页面竞技场管理的接收缓冲，观测 `buf_cap`、`buf_len`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`，并可直接 `alloc` 租用一块（返回 `IoResult`）；同开 `tcp` 时 `io_uring` 变体另有 `pbuf_active`、`pbuf_inc` 与 `enobuf_cnt`，三个观测在 `epoll` 的池子上返回 `None`（就绪型后端没有 provided buffer ring），完成型池子始终返回具体值；`epoll` 变体经内核字节提示按需租用。
- `LinuxDriver` 的两种后端都实现 `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、默认的 `sock_drop`）；固定文件表观测（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`）在 `epoll` 下返回零。

### TCP 传输与内核加密

- 开启 `tcp` 特性后，`LinuxDriver` 实现 `TcpDriver`，涵盖 `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`（支持 TFO 建连）、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 与 `tcp_shutdown`。
- 同时开启 `tcp` 与 `ktls` 时，导出 `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` 常量与 `TlsCryptoInfo` 系列结构。`LinuxSock` 的 `AsKtlsFd` 实现以 `ktls_supported` 报告 `probe_kernel_tls` 的缓存结果，`install_ktls` 经 `install_ktls_stream` 拒绝非流式句柄后注入收发密钥。

### UDP 批处理与分段聚合

需开启 `udp` 特性。

- `LinuxDriver` 实现 `UdpDriver`，包含同步配置（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）、异步单包与批收发（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻塞快路径（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 单批上限由批次容量决定，GSO 单包负载上限按协议族收敛至 IPv4 65507 字节 / 原生 IPv6 65487 字节（`gso_max_seg` 探针失败或降级后返回 1）；内核不支持 `UDP_SEGMENT` 或超限报错时自动切分或切换 `sendmmsg` 路径发送。

### Unix 域套接字

需开启 `uds` 特性。

- `LinuxDriver` 实现 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 与 `uds_shutdown`，支持路径与抽象命名空间套接字。

### 文件操作与零拷贝发送

- 开启 `fs` 特性后导出 `LinuxFile`（`raw_fd` 与 `AsRawFd`），`LinuxDriver` 实现 `FsDriver`，`Cap::direct_io` 为真、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`io_uring` 下 `SyncMode::Data` 与 `SyncMode::Barrier` 走 `IORING_FSYNC_DATASYNC`，`epoll` 下对应 `fdatasync`，`SyncMode::Full` 走 `fsync`）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、默认的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- 同时开启 `fs` 与 `tcp` 时，`LinuxDriver` 实现 `SendFileDriver::send_file_raw`：`io_uring` 缓存核内成对管道并通过 `splice` 异步搬运文件区间至流式套接字，`epoll` 改用 `sendfile(2)` 完成同样的零拷贝发送。
- `io_uring` 支持固定缓冲：`register_buf_li` 以 `IoSliceRaw` 列表注册 `IORING_REGISTER_BUFFERS`，`file_read_fixed_at` 与 `file_write_fixed_at` 按槽位索引走 `READ_FIXED` / `WRITE_FIXED`，省去每次传输的锁页开销；`unregister_buf_li` 注销，驱动析构时也会在关闭环之前自动注销。
- `register_buf_li` 是 `unsafe` 方法：注册期间缓冲区地址与长度必须保持有效，不能被释放或重分配。`epoll` 后端没有固定缓冲表，注册返回 `Unsupported`，注销为空操作。

### 非 Linux 交叉构建

非 Linux 目标下不导出驱动、网络与文件类型，crate 主体为空，保证上层工作区可在 macOS、Windows 等环境完成跨平台编译与检查。
