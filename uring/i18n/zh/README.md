# hio_uring

hio 运行时的 Linux `io_uring` 完成型后端：每个工作核独占一个环，套接字、文件、跨核唤醒与全部域操作都通过提交队列项进入内核。

本 crate 只承载完成型循环及其内核 ABI。双后端选择（`io_uring` / `epoll` 自动回落、公开句柄枚举、`HIO_LINUX_BACKEND` 覆盖）由 [hio_linux](https://docs.rs/hio_linux) 负责，它把 `UringDriver` 与各句柄类型作为一层后端接入。

## 核心特点

- 零封装内核接口：提交队列项、完成队列项与共享环头按内核 ABI 逐字节映射，由编译期尺寸与偏移断言校验，不经第三方封装库。
- 固定文件槽位：套接字与打开的文件共用一张稀疏 `IORING_REGISTER_FILES2` 表（`src/fixedfd.rs`），`read`/`write`/`readv`/`writev`/`fsync`/`fallocate` 在拿到槽位后使用 `IOSQE_FIXED_FILE`，热路径省去每次操作的文件引用计数；注册失败或表满时退回普通描述符。句柄只预留槽号，内核表在真正需要时才更新：文件在首次传输前提交 `IORING_REGISTER_FILES_UPDATE`，套接字则在第 8 次提交后才注册，因此只建连、往返一两次就关闭的短命套接字全程走裸描述符、不产生注册与清空调用，长期连接仍享受固定槽；注册失败时槽位保持待注册、下次操作重试，不会把槽号提前还给别的句柄。关闭前先摘除槽位，避免内核持有已关闭的描述符号，槽位随后可被下一次句柄复用。
- 内联快路径：buffered 传输先在同一线程用 `preadv2`/`pwritev2` 加 `RWF_NOWAIT` 试一次，命中即返回，省掉「提交 → 内核 worker → 完成回执」的双跳。写连续 3 次被 `EAGAIN` 拒绝即改在提交线程做阻塞写（与 `std::fs` 相同）；这类写若连续 2 次超过按长度缩放的阈值（100 MB/s，下限 2 ms，1 MiB 封顶约 10 ms），说明已被设备或网络文件系统接管，句柄退回 ring 让内核 worker 吸收等待。读连续 8 次探测未命中则退休该句柄的探测，冷数据流不必每读多付一次系统调用。open 同样在提交线程完成，单次超过 500 µs 记一次、连续 2 次则整环回到 ring。Direct I/O 一律留在 ring；`DriverCfg.inline_open`、`inline_probe` 可整体关闭。
- 套接字描述符槽表：`UringSock` 不再为每个套接字分配 `Rc<OwnedFd>`，驱动把描述符与引用计数连续存入 `fd_slab: Slab<FdEntry>`，句柄只记槽位与裸描述符；在途操作按槽计数，末个引用离开时关闭描述符。孤儿回收、固定槽与句柄析构在完成回调内遇到借用时进入 `hio_slab::DeferQueue`，本轮提交结束后统一释放，避免析构重入驱动。
- 托管缓冲池：缓冲池把回收钩子登记到所属循环，空闲时收缩已映射的 arena；TCP 提供缓冲环收包并对 `ENOBUFS` 突发自动补块。
- 异步取消与孤儿回收：`OpFuture` 在在途状态被丢弃时把缓冲所有权移交槽上下文并排队异步取消，内核延迟返回后再释放缓冲区、缓冲环借块或新接收描述符。
- 混合跨核唤醒：`UringWake` 持有清醒标志、`eventfd` 与目标环描述符；同进程工作核优先通过 `IORING_OP_MSG_RING` 投递完成事件，普通线程回退 `eventfd`。
- 单次提交等待：唤醒轮询与暂存提交随同一个 `submit_and_wait(1, ...)` 进入内核，等待轮次不再为提交多付一次系统调用；`flush_submit` 先补齐接受项与多发型收包项再统一冲刷，同样不额外拆分 `io_uring_enter`。无超时时 `io_uring_enter` 不携带 `IORING_ENTER_EXT_ARG`，只按 `IORING_ENTER_GETEVENTS` 等待；有超时时仅在内核报告 `IORING_FEAT_EXT_ARG` 后才带该参数，旧内核改为零超时提交再用 `poll` 等待环描述符。
- 分层 setup：`UringDriver::new` 按 `DriverCfg.setup_tier` 与 `SetupTier::fallback_li()` 从最高档逐级生成候选，依次尝试 `SINGLE_ISSUER + DEFER_TASKRUN + TASKRUN_FLAG` 及其 `NO_MMAP`、`NO_SQARRAY` 组合，最后回落到协作式 taskrun 与裸 setup。`IOPOLL` 先走同一套档位链，内核支持时保留 `DEFER_TASKRUN`/`NO_MMAP`/`NO_SQARRAY`。实际成功的档位写入 `driver.cfg().setup_tier`，环深度与 `cq_mult` 也以内核返回的几何为准。
- 轮询模式与回退：`PollMode::SqPoll` 只追加 `IORING_SETUP_SQPOLL`，不设置 `IORING_SETUP_SQ_AFF`/`sq_thread_cpu`，避免轮询线程与执行核争用同一 CPU；需要独立轮询核时由内核策略或显式配置决定。`PollMode::IoPoll` 追加 `IORING_SETUP_IOPOLL`。内核或权限拒绝（`EPERM`/`EACCES`/`EINVAL`/`ENOMEM`）时自动改用中断等待，构建不会失败；`driver.cfg().poll_mode` 与 `cap().sqpoll`/`cap().iopoll` 报告实际生效值。`SQPOLL` 下提交后先释放写入共享队尾，再以全屏障读取 `IORING_SQ_NEED_WAKEUP`：内核线程已休眠时带 `IORING_ENTER_SQ_WAKEUP` 唤醒，未休眠且无人等待时跳过 `io_uring_enter`。`IOPOLL` 环的每个进入都携带 `IORING_ENTER_GETEVENTS` 轮询设备完成队列，非阻塞等待同样能收割完成；空闲的中断环零超时轮询不发起系统调用。
- 内联超时：`poll_in_timeout` 把 `IORING_OP_LINK_TIMEOUT` 链接到目标项，截止时间由内核直接取消目标操作，用户态不再为它挂时间轮节点；目标项以 `-ECANCELED` 完成时映射为 `io::ErrorKind::TimedOut`，`-ECANCELED` 不会泄漏给调用方。`KernelTimespec` 由驱动持有到内核回报链接项标签，future 被取消也不会提前释放内核仍在读取的内存；future 丢弃时以 `abandon` 标记标签，过期记录已到达就当场消费，否则完成到达即释放槽位。过期记录在被请求取走之前标签不复用，避免旧记录把另一操作的 `-ECANCELED` 误判成超时。
- 独立超时：`timeout_standalone(dur)` 以独立 `IORING_OP_TIMEOUT` 条目武装一个可提前结束的批量等待截止期，`tag()` 报告编码槽键供 `timeout_remove` 提前解除与 `timeout_update` 改期（内核回报项已消失时两者都按正常结束处理）。提前丢弃等待会排队 `TIMEOUT_REMOVE` 并随本轮提交冲刷，截止时间存于槽上下文，内核仍在读取时条目转孤儿、完成时再释放。
- NAPI 忙轮询：`DriverCfg.napi` 或 `PollMode::BusyPoll { us }` 在驱动构建时自动注册一次 `IORING_REGISTER_NAPI`，`busy_poll_to` 取忙轮询预算；`register_napi` 也可显式调用，重复调用不叠加注册。注册参数带 `const` 尺寸/偏移断言；旧内核返回 `EINVAL`/`EOPNOTSUPP` 或权限拒绝时清空 `cap().napi` 并保持中断路径，`DriverInner` 析构时以 `IORING_UNREGISTER_NAPI` 注销，不泄漏网络栈状态。`cfg().net_busy_poll_us` 只在注册成功后记录实际 `busy_poll_to`，被拒绝或失败时归零，因为本后端不向已收养的套接字设置 `SO_BUSY_POLL`。NAPI 只影响网络完成路径，文件 I/O 仍由 `IOPOLL` 或中断驱动。
- 多发型接受：TCP 与 Unix 域监听器使用 `IORING_ACCEPT_MULTISHOT`，一次提交持续上报新连接，调用方停驻在条目自身；待领取队列上限 64，达到上限时取消条目、待调用方取走连接后重新装备，避免无人接收时描述符无限堆积。旧内核以 `EINVAL` 拒绝时条目退役，调用方透明回退到单发接受。条目存于代际槽表，`user_data` 直接编码 `slot|gen`，完成回传 O(1) 定位；脏队列只把待装备条目交给提交泵。多发型条目不携带对端地址缓冲（同一缓冲无法容纳多次接受的地址），对端由接受到的描述符经 `getpeername` 解析。
- 多发型收包：TCP 托管收包使用 `IORING_OP_RECV` + `IOSQE_BUFFER_SELECT` + `IORING_RECV_MULTISHOT`（`src/recvm.rs`），缓冲块由 `PBUF_RING` 提供，完成项以 `IORING_CQE_F_BUFFER` 携带块号、以 `IORING_CQE_F_MORE` 表示条目仍在核内；条目按连接常驻驱动，调用方丢弃 future 也不会丢块。条目与接受共用代际槽表与脏装备队列，首个等待者内联存 waker，多等待者才溢出到堆。连接转入空闲托管时先取消并等待条目完成，已选中的块、EOF 与终止错误保留给下一次托管收包，确认无未读结果后才移除条目并分离描述符。旧内核以 `EINVAL`/`EOPNOTSUPP` 拒绝时该连接永久退役并回退单发；`ENOBUFS` 结束本条多发型项，调用方补块后以单发完成当前调用，下一次托管收包再重新装备，避免单发与多发型同时争抢同一字节流。
- 多发型数据报收包：UDP 托管收包按套接字常驻一条 `IORING_OP_RECVMSG` + `IORING_RECV_MULTISHOT` 条目，内核同样从 `PBUF_RING` 选块；完成项就地解出 `io_uring_recvmsg_out` 头部、对端地址以及 `IP_TOS`/`UDP_GRO` 辅助数据，载荷复制进池块后随元数据交给调用方，逐包零堆分配。该路径需同时开启 `udp` 与 `tcp`。`EINVAL`/`EOPNOTSUPP` 或旧内核的单发签名把整个环降级为单发托管收包；缓冲环按增量方式消费时条目不装备（完成解析按整块读取），同样走单发。
- 增量缓冲环：注册 `PBUF_RING` 时先尝试 `IOU_PBUF_RING_INC`，旧内核拒绝则回退普通整块模式。增量模式下完成项可带 `IORING_CQE_F_BUF_MORE`，块留在核内继续写入，驱动按偏移复制本次新增区间，直到最后一块完成才回收；回收的块批量发布队尾，一次 Release 覆盖整批，而不是每丢一块写一次。
- 零分配数据报元数据：UDP 单发 `send_to` / `recv_from` 与批收发首包把 `msghdr`、`sockaddr_storage`、控制缓冲与 `iovec` 放进按核复用的池化槽位，稳态下每个数据报不再产生一次堆分配；槽位地址在内核完成前保持固定。批处理的 `slice`/`meta`/`addr` 临时表放到堆上，future 只持有紧凑的槽位与守卫，不再把数 KB 栈表塞进异步状态机。
- 复用临时缓冲：打开、`statx`、`mkdir`、`unlink`、`rmdir`、`rename` 与小型分散聚集共用驱动内的 `ScratchPool`，短路径不再为 `CString` 分配；路径缓冲与 `iovec` 表随轮次复用，空闲时按保留上限节流回收。
- 磁盘池回退：开启 `fs` 后，无法由环表达或收益不足的打开、元数据与目录操作交给 [hio_fsblock](https://docs.rs/hio_fsblock) 的惰性磁盘池，完成随唤醒回到环；`has_dirty_reclaim` 同时纳入池的回收需求。
- 单次槽位查找：完成事件用一次 `get_checked_mut` 同时校验代际并取得槽位，已释放或过期的完成直接丢弃，不重复查表。
- 同步析构：`UringFile` 用单核 `Rc<OwnedFd>`，`UringSock` 用驱动槽表的 `SharedFd`，在途操作各持一个引用；`Drop` 经默认 `file_drop` / `sock_drop` 在调用线程取消安全地释放，不排队任务。
- 条件化空闲回收：`has_dirty_reclaim` 只在 slab 出现可回收页、注册了回收钩子或暂存缓冲超出保留上限时置真，空转循环因此可以无限阻塞而不空转。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` 各自独立门控编译；非 Linux 目标编译为空库，保证上层工作区可完成跨平台检查。
- 共享 Linux 原语：拓扑、时钟、信号引擎、批量目录扫描、进程派生、共享内存、文件监听与内核 TLS 由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 集中实现，本 crate 只做契约绑定。

## 特性门控

- 默认空：裸环、槽位表、取消、跨核唤醒与 `UringDriver`
- `net`（连带开启 `hio_posix/net`）：`UringUnboundSock`、`UringSock`、`UringBufPool`、`UringManagedBuf`、稀疏固定描述符表、`register_napi`
- `tcp`（连带开启 `net`、`hio_posix/tcp`）：`TcpDriver`、`IORING_ACCEPT_MULTISHOT` 多发型接受、`IORING_RECV_MULTISHOT` + `PBUF_RING` 托管收包（含 `ENOBUFS` 单发回退与增量环）与 `SEND_ZC` 零拷贝发送（已注册固定缓冲时走 fixed 形式）
- `udp`（连带开启 `net`、`hio_posix/udp`）：`UdpDriver`、已连接发送、批量收发、GSO 分段与 GRO 聚合；多发型 `recvmsg` 托管收包还需同开 `tcp`
- `uds`（连带开启 `net`、`hio_posix/uds`）：`UdsDriver`、多发型接受与 `SCM_RIGHTS` 描述符传递
- `fs`（连带开启 `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock`）：`UringFile`、定点读写、`O_DIRECT`、固定缓冲（`register_buf_li` 同时供 TCP/UDP 零拷贝发送）、固定文件槽位、`fsync`、预分配、批量目录扫描与 splice
- `ktls`（连带开启 `hio_linux_sys/ktls`）：能力位中的内核 TLS 承诺；同开 `tcp` 时 `UringSock` 实现 `AsKtlsFd`：`ktls_supported` 报告探测结果，`install_ktls` 经 `install_ktls_stream` 拒绝非流式句柄后安装收发密钥
- `proc`（连带开启 `hio_linux_sys/proc`）：进程派生与信号投递
- `signal`（连带开启 `hio_posix/signal`、`hio_linux_sys/signal`）：signalfd 信号引擎
- `shm`（连带开启 `hio_linux_sys/shm`）：memfd 共享内存
- `tty`（连带开启 `hio_posix/tty`）：终端信息与原始终端模式
- `watch`（连带开启 `hio_linux_sys/watch`、`hio_posix`）：目录、进程退出、原始描述符与挂载表监听

## 文件布局

- `src/lib.rs`：模块组织、平台门控与 `UringPlatform`。
- `src/uring/`：内核 ABI（`abi/`，提交项按核心、网络、文件系统分模块）、共享环（`ring/`）、驱动主体（`mod.rs`）、完成项回收（`reap.rs`，阻塞等待与取消队列分置于 `reap/`）、链接超时的 `KernelTimespec` 表（`link_ts.rs`）与内部辅助状态（`aux.rs`、`deadline.rs`）。
- `src/accept.rs`：TCP 与 Unix 域监听器的多发型接受泵、有界待领取队列与 `EINVAL` 单发回退。
- `src/cancel/`：在途槽、`OpFuture` 与异步取消。
- `src/waiter.rs`：多等待者共享唤醒、溢出 waker 与停驻条目的延迟释放。
- `src/wake.rs`：清醒标志、`eventfd`、`MSG_RING` 跨核唤醒。
- `src/fixedfd.rs`：网络与文件共用的稀疏固定描述符表。
- `src/net/`（模块入口 `net.rs`）与 `net_ext.rs`：套接字句柄、托管缓冲池、池化消息槽与扩展选项。
- `src/tcp.rs`、`tcp_zc.rs`、`recvm.rs`、`multishot.rs`、`bufring.rs`：流操作、零拷贝发送、多发型托管收包、流接收与数据报共用的多 shot 状态机以及缓冲环。
- `src/udp.rs`、`uds.rs`、`uds_pass.rs`：数据报、Unix 域与描述符传递。
- `src/fs.rs`、`fs_ext.rs`、`fs_bulk.rs`、`scratch.rs`、`splice.rs`：文件、批量目录、暂存缓冲与文件到套接字传输。
- `src/signal.rs`、`shm.rs`、`proc.rs`、`tty.rs`、`watch.rs`、`mount.rs`：辅助域。
- `tests/unit/` 覆盖环、取消、多发型接受与收包、缓冲环、固定缓冲、文件写、链接超时与等待者的状态机；集成测试位于 `tests/` 根目录。

## 使用与接口

```rust
use std::time::Duration;

use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};
use hio_uring::UringPlatform;

fn run() -> std::io::Result<()> {
  // 每个核独占一个环；内核不支持时由 hio_linux 回退到 epoll。
  let (driver, wake) = UringPlatform::new_driver(&DriverCfg::new())?;
  // 唤醒句柄可克隆到其他线程。
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 驱动

`UringPlatform` 实现 `Platform`，`new_driver` 创建绑定当前线程的 `Rc<UringDriver>` 与可跨线程克隆的 `UringWake`。`UringDriver` 实现 `IoDriver`，`cfg` 报告构造时的配置，`cap` 报告内核实际接受的能力。

### 句柄

`UringSock`、`UringUnboundSock`、`UringFile`、`UringBufPool` 与 `UringManagedBuf` 分别对应套接字、未注册套接字、文件与托管缓冲；`UringWake` 实现 `RemoteWake`，同一进程的核优先用 `MSG_RING`，普通线程回退 `eventfd`。

### 平台门控

非 Linux 目标下 crate 编译为空库，`platform::IS_NATIVE` 为假；双后端自动回落与 `HIO_LINUX_BACKEND` 覆盖由 [hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) 负责。
