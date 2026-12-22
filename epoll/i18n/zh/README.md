# hio_epoll

hio 运行时的 Linux 就绪型后端。它以单个 `epoll` 描述符承载单核事件循环，提供跨线程唤醒、拓扑与时钟、套接字就绪管理、TCP、UDP、Unix 域套接字、文件操作、信号监听与 `sendfile` 发送。

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) 可以直接使用本 crate，也可以在自动模式下于内核不支持 `io_uring`（如低于 5.1）或容器权限受限时回落到本 crate。两者共享同一套公开类型与 [hio_trait](https://docs.rs/hio_trait) 驱动契约，上层协议无需感知实际后端。

`epoll` 不能驱动常规文件，涉及磁盘的调用交给按需启动的共享磁盘池线程，完成事件随唤醒回到事件循环。

## 核心特点

- 单描述符事件循环：`epoll_create1` 创建循环，`epoll_pwait2` 以纳秒超时收割就绪（旧内核回退到向上取整毫秒的 `epoll_wait`），单轮最多 128 个事件，空闲回收后保留 32 个槽位。
- 边沿触发：套接字收养时注册一次 `EPOLLIN | EPOLLET | EPOLLRDHUP` 读兴趣，读侧边沿只上报真正的状态跃迁。`EPOLLET` 按注册项生效而不是按事件位生效，因此写兴趣 `EPOLLOUT` 也是边沿触发：它在写者第一次停驻时并入同一条注册并常驻，此后每次写遇到 `EAGAIN` 由内核上报新的可写边沿，稳态写停等不再产生 `EPOLL_CTL_MOD`。每套接字记录内核已登记的兴趣模式，只在首次装备时改动注册；修改失败会清除缓存的就绪位并把错误交给下一次等待，绝不当作就绪。
- 读侧就绪缓存门控：一次读取短于缓冲容量时证明套接字已排空，立刻清除 `RD_READY` / `RD_ASSUMED`，下一次接收停在 `epoll_pwait2`；读满整窗时保留缓存位，边沿触发的内核不会再为同一可读状态重复上报，缓存位让下一次接收直接进入内核而不会永久停驻。零字节结果（对端半关闭）也保留缓存位，后续读取继续直接返回 0。模块文档写明了这条“排空到 `EAGAIN` 或保留满窗”的不变式。
- 就绪缓存与代际校验：句柄包装共享引擎的 [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`，直接持有 `Rc<SockReady>`，热路径读取缓存位，不借用驱动也不查表；`SockReadyTable` 为每个槽位校验 `ReadyKey` 代际，迟到的内核事件不会命中已释放或复用的槽位。
- 半关闭与过期错误隔离：`EPOLLRDHUP` 记为 `RD_EOF`，只表示对端关闭写侧，不唤醒写等待；遇到 `WouldBlock` 时清除缓存位与过期的 `RD_ERR`，仍然存在的错误由下一次 `EPOLLERR` 上报。
- 无信号发送：`send` 路径统一带 `MSG_NOSIGNAL`，对端重置以错误返回，不产生 `SIGPIPE`。
- 套接字忙轮询：`DriverCfg.net_busy_poll_us` 非零时，收养套接字（含 `sock_from_std_tcp` / `sock_from_std_udp`）一次性设置 `SO_BUSY_POLL`，并按调用线程当前所在核设置 `SO_INCOMING_CPU`，让网络栈把该套接字的收包软中断留在同一核。内核不支持或拒绝任一选项时仅保持默认中断路径，收养仍然成功。
- 跨线程唤醒：`EpollWake` 由 `eventfd` 与共享 `AwakeFlag` 组成。目标循环运行中只置标志，目标即将休眠时才写计数器；循环关闭后的唤醒为空操作。
- 干净轮零借用：信号布防状态缓存在 `EpollDriver` 上，没有监听时整轮跳过信号状态借用；四条线程本地延迟释放队列先判空，空轮不做弱引用降级也不取队列借用。
- 代际槽表复用：目录 / 进程 / 原始描述符监听与挂载监听的槽位由 [hio_slab](https://docs.rs/hio_slab) 的 `GenSlab` 维护，按索引与代际 O(1) 定位，迟到的内核事件不会命中已释放或复用的槽位。
- 共享监听常驻注册：驱动自有的目录监听共享一个 `inotify` 描述符，首次使用时注册一次，之后只重武装一次性兴趣，等待结束不再增删内核注册；外部 `LinuxDirWatch` 每次等待以独立槽位注册自己的描述符，关闭即随描述符释放，多路并发各有 waker；延迟释放队列携带描述符所有权，迟到的注销不会误删复用同号的新注册。
- 复用共享底座：[hio_posix](https://docs.rs/hio_posix) 提供文件线程池与套接字辅助，[hio_linux_sys](https://docs.rs/hio_linux_sys) 提供拓扑、时钟、信号引擎、批量目录扫描、进程派生、共享内存、文件监听与原始描述符轮询，两个 Linux 后端共用同一份实现。
- 内核内零拷贝：同时开启 `fs` 与 `tcp` 时实现 `SendFileHost`，经 `libc::sendfile` 把文件区间送入流式套接字，单次上限由该钩子的 `TRANSFER_MAX` 给出（1 MiB）；每块调用前先查缓存可写位，未就绪才停驻，发送缓冲满后由下一轮写就绪续传。
- 同步析构：`EpollSock` 的 `Drop` 在调用线程取消安全地注销兴趣、归还槽位、关闭描述符并唤醒停驻任务；`EpollFile` 以 `Rc<OwnedFd>` 共享描述符，在途操作各持克隆，最后一个持有者关闭。上层经默认的 `sock_drop` / `file_drop` 直接丢弃句柄，释放不派发任务。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` 各自门控，按需引入对应原语；非 Linux 目标仍可编译。

## 特性门控

- 默认空特性：`EpollPlatform`、`EpollDriver`、`EpollWake`
- `net`（连带开启 `hio_posix/net`、`hio_reactor/net`、`hio_buf`）：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、套接字就绪状态与 `NetDriver` / `NetStdDriver`
- `tcp`（连带开启 `net`、`hio_posix/tcp`、`hio_reactor/tcp`）：`TcpDriver` 实现、向量收发、按自适应尺寸类租块的托管收包
- `udp`（连带开启 `net`、`hio_posix/udp`、`hio_reactor/udp`）：`UdpDriver` 实现、批量收发、ECN 收发与分段发送
- `uds`（连带开启 `net`、`hio_posix/uds`、`hio_reactor/uds`）：`UdsDriver` 实现、路径与抽象命名空间套接字
- `fs`（连带开启 `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock`）：`EpollFile`、`FsDriver`、`FsExtDriver`，共享 [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) 引擎
- `ktls`（连带开启 `hio_linux_sys/ktls`）：同开 `tcp` 时 `EpollSock` 实现 `AsKtlsFd`，`ktls_supported` 报告探测结果，`install_ktls` 经 `install_ktls_stream` 安装收发密钥
- `signal`（连带开启 `hio_posix/signal`、`hio_linux_sys/signal`）：`SignalDriver`，信号句柄为 hio_linux_sys 的 `LinuxSignal`
- `shm`（连带开启 `hio_linux_sys/shm`）：`ShmDriver` 与 `EpollShm`
- `proc`（连带开启 `hio_linux_sys/proc`）：`ProcSpawnDriver`、`proc_spawn` 与 `proc_kill`
- `tty`（连带开启 `hio_posix/tty`）：`TtyDriver` 与 `EpollRawGuard`
- `watch`（连带开启 `hio_linux_sys/watch`）：`WatchDriver`、目录监听、进程退出等待、原始描述符等待与挂载表监听 `EpollMountWatch`

同时开启 `fs` 与 `tcp` 时，`EpollDriver` 额外实现 `SendFileHost` 与 `SendFileDriver`。

## 文件布局

- `src/lib.rs`：模块组织、特性门控与 crate 根公开导出。
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` 事件循环、共享就绪状态 `ReactorInner`、辅助排空与 `hio_slab::DeferQueue` 延迟队列（写兴趣变更、套接字/监听释放）。
- `src/wake.rs`：`eventfd` 与 `AwakeFlag` 组成的 `EpollWake`。
- `src/net.rs`：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost` 实现、`NetDriver` / `NetStdDriver` 到共享引擎的转发，以及读侧就绪缓存门控（`note_stream_read`）。
- `src/tcp.rs`：`TcpDriver` 转发与 `StreamVecHost` 的 `MSG_NOSIGNAL` 散列发送。
- `src/udp.rs`：`UdpDriver` 转发与 `UdpBatchHost` 的逐包回退。
- `src/uds.rs`：`UdsDriver` 转发；路径与抽象命名空间由共享引擎编码。
- `src/fs.rs`：不透明 `EpollFile` 句柄、`FsBlockHost` 绑定与 `FsDriver` 转发；通用操作由 `hio_fsblock::op` 提供。
- `src/fs_ext.rs`：`FsExtDriver`、分散聚集读写、区间锁、链接与时间戳。
- `src/fs_bulk.rs`：把 hio_linux_sys 的批量目录扫描与卷信息查询交给磁盘池执行。
- `src/signal.rs`：`SignalDriver`，连接 hio_linux_sys 的进程级信号注册表。
- `src/watch.rs`：`WatchDriver` 与基于 `GenSlab` 的令牌槽表；目录、进程退出与原始描述符等待。
- `src/mount.rs`：挂载表监听 `EpollMountWatch` 与基于 `GenSlab` 的挂载槽表；同一监听上的多路等待各有一条 `hio_slab::wait::WaitSet` 登记，取消只移除自身，事件到达唤醒全部存活等待。
- `src/proc.rs`：`ProcSpawnDriver`，绑定 hio_linux_sys 的进程派生实现。
- `src/shm.rs`：`ShmDriver` 与 `EpollShm`。
- `src/splice.rs`：`SendFileHost` 实现，单次上限 1 MiB 与一次 `libc::sendfile`；`SendFileDriver` 转发到共享骨架 `send_file_range`，重试与退避在 hio_reactor。
- `src/net_ext.rs`：`NetExtDriver` 的套接字调优与原生句柄导出。
- `src/uds_pass.rs`：多描述符传递，`MAX_PASS_FD` 与收发辅助来自共享引擎。
- `src/tty.rs`：终端原始模式与尺寸读写。
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` 与 `epoll.rs` 覆盖就绪门控、槽表与延迟队列；集成测试位于 `tests/` 根目录。
- 拓扑与时钟由 hio_linux_sys 提供，本 crate 不重复导出。

## 使用与接口

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // 其他线程可克隆 EpollWake 后调用 wake。
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 基础驱动与跨线程唤醒

- `EpollPlatform` 实现 `Platform`：`probe_topo` 返回 hio_linux_sys 的 `LinuxTopo`，`new_driver` 创建绑定当前线程的 `Rc<EpollDriver>` 与可跨线程克隆的 `EpollWake`。`EpollDriver::new` 为私有，构造统一走该入口。
- `EpollDriver` 实现 `IoDriver`：`flush_submit`（就绪模型没有提交队列，返回本轮已锁存的信号投递数）、`submit_wait`、`reclaim_idle`、`has_dirty_reclaim`、`raw_poll_handle`（返回 `epoll` 描述符）与 `local_wake`。
- `EpollDriver::cfg()` 返回生效的 `DriverCfg`：构造前先校验参数，`SqPoll`、`IoPoll` 与 `napi` 归一化为中断等待，套接字忙轮询预算与 `setup_tier` 原样保留；`register_aux_drain` 注册弱引用辅助排空钩子；开启 `fs` 后，`fs_pool_started` 与 `fs_pool` 分别报告和启动本循环的磁盘池。
- `EpollWake` 实现 `RemoteWake`，`wake` 可在任意线程调用。句柄由 `new_driver` 生成，克隆共享同一 `eventfd`；循环关闭后调用变为空操作。
- `hio_posix::aux::AuxDrain::drain` 返回本轮处理的条目数。`submit_wait` 在休眠前与返回后各排空一次已注册来源，核心线程推入的条目无需等待定时器。

### 拓扑与时钟

- hio_linux_sys 的 `LinuxTopo` 实现 `Topology`，读取允许使用的逻辑 CPU 并提供 `pin_current`、`pin_verify` 绑核。
- hio_linux_sys 的 `LinuxClock` 实现 `Clock`，`now_ns` 读取单调时钟；`mono_now_ns` 返回同一时钟的纳秒时间戳。
- `platform::IS_NATIVE` 标明当前构建是否面向 Linux 平台。

### 套接字与缓冲区

需开启 `net` 特性。

- `UnboundSock` 封装尚未归属某个循环的描述符，实现 `AsRawFd` 与 `AsFd`，可用 `domain`、`sock_type` 查看协议族与类型，并按值迁移到目标核。
- `EpollSock` 是已被循环收养的套接字，提供 `raw_fd`、`domain`、`sock_type` 与 `AsRawFd`。该类型不可跨线程；关闭后 `raw_fd` 返回 `-1`。
- `EpollBufPool` 与 `EpollManagedBuf` 分别是 [hio_buf](https://docs.rs/hio_buf) 中 `ManagedBufPool` 与 `ManagedBuf` 的类型别名，与其它后端共用同一实现。
- `EpollDriver` 实现 `NetDriver`：`sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` 与默认的 `sock_drop`；另实现 `NetStdDriver`，提供 `sock_from_std_tcp` 与 `sock_from_std_udp`。
- 新建描述符统一设为非阻塞与 `FD_CLOEXEC`，并按 `SockCfg` 应用地址复用、收发缓冲与 `IPV6_V6ONLY` 等选项。

### TCP 与发送文件

需开启 `tcp` 特性。

- `EpollDriver` 实现 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 与 `tcp_shutdown`。
- `tcp_connect_with` 先完成普通建连再发送首包；异步建连以可写就绪为信号，并用 `SO_ERROR` 区分成功与拒绝。
- `tcp_recv_managed` 只接受内核投递的读就绪，按每套接字 3 位自适应尺寸类（K1/K2/K4/K16/K64，初始 K4）租用池块：读满块容量时升一档，连续短读后降一档，`EAGAIN` 保持档位。热路径不再调用 `FIONREAD`，也不再需要 `MSG_PEEK` 复核陈旧边沿；`FIONREAD` 仅保留为 `NetExtDriver::sock_fionread` 公开能力查询接口。
- 向量接收使用 `readv`、向量发送使用带 `MSG_NOSIGNAL` 的 `sendmsg`，16 个以内 `iovec` 放在栈上，超出后移到堆并受 `UIO_MAXIOV` 限制。`tcp_send_zc` 在 `epoll` 上没有零拷贝路径，与 `tcp_send` 相同。
- 同时开启 `fs` 与 `tcp` 时，`SendFileDriver::send_file_raw` 把文件区间交给共享骨架 `send_file_range`，校验、可写位退避与错误分类都在 hio_reactor，本 crate 只做一次 `sendfile`。零长在夹取之前返回 `Ok(0)`，`sendfile` 会把它解释成发送到文件末尾；长度按 `i64` 可表示区间截断，偏移越界只在长度大于零时报错。
- 开启 `ktls` 后，`EpollSock` 的 `AsKtlsFd` 实现以 `ktls_supported` 报告 `probe_kernel_tls` 的缓存结果，`install_ktls` 经 `install_ktls_stream` 拒绝非流式句柄后安装收发密钥；`EpollDriver` 的能力位 `ktls` 等于 `all(tcp, ktls)`，未开启时为假。

### UDP 传输

需开启 `udp` 特性。

- `EpollDriver` 实现 `UdpDriver`：同步配置 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；异步收发 `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；非阻塞快路径 `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- 单批上限由批次容量决定。批收发优先用一次 `recvmmsg`、`sendmmsg` 完成整批，内核未实现时回退为逐包 `recvmsg`、`sendmsg`。
- `set_gro` 设置 `UDP_GRO`；`gso_max_seg` 以一次试探设置探测 `UDP_SEGMENT` 支持，按地址族返回载荷上限（IPv4 65507、IPv6 65487），探测失败或复位失败时返回 1；`udp_send_gso` 把分段合并进一次带 `UDP_SEGMENT` 的 `sendmsg`，段数受分段容量约束。
- 已连接套接字的目的地址由收养与 `udp_connect` 缓存的对端校验，批量发送不逐批调用 `getpeername`；目的地址不匹配时仍按 `EISCONN` 拒绝。

### Unix 域套接字

需开启 `uds` 特性。

- `EpollDriver` 实现 `UdsDriver`：`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 与 `uds_shutdown`，支持文件系统路径与首字节为 NUL 的抽象名称。
- `uds_bind` 遇到 `EADDRINUSE` 时先探测路径；只有仍为套接字文件且拒绝连接的陈旧条目会被删除后重试，活动监听者与普通文件保持原样。

### 文件操作

需开启 `fs` 特性。

- `EpollFile` 提供 `raw_fd`、`AsRawFd` 与 `Debug`。关闭后 `raw_fd` 返回 `-1`。
- `EpollDriver` 实现 `FsDriver`：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、默认的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_open` 支持 `O_DIRECT` 与关闭缓存的提示；定位读写使用 `pread` 与 `pwrite`，不移动共享文件游标；`file_sync` 的 `SyncMode::Data` 与 `Barrier` 走 `fdatasync`，`Full` 走 `fsync`。
- `EpollDriver` 实现 `FsExtDriver`：`file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link` 与 `fs_set_time`。

### 信号

需开启 `signal` 特性。

- `EpollDriver` 实现 `SignalDriver`，`Cap::signal` 为 `POSIX_SUPPORTED`，并提供 `signal_open`、`signal_next` 与 `signal_close`；信号句柄就是 `hio_linux_sys::signal::LinuxSignal`，与 `io_uring` 后端共用同一份进程级信号注册与处理器。
- 布防状态缓存在驱动上，`signal_open` 置真、`signal_close` 与关闭循环时按真实状态刷新；没有监听的轮次不借用信号状态。

### 跨平台构建

非 Linux 目标下 crate 主体为空，驱动、网络、文件与信号类型都不存在。上层工作区因此可以在 macOS、Windows 等环境完成跨平台编译与检查。
