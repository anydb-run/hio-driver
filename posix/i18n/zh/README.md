# hio_posix

hio 运行时的 POSIX 公共底座，收纳 Linux 与 macOS 后端共享的普通 Unix 能力：系统调用重试、套接字地址与选项、Unix 域套接字、文件系统调用与信号映射。Linux 专属的拓扑探测、信号引擎、批量目录扫描、进程派生与文件监听由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 提供，共享内存映射与子进程环境编码的可移植部分留在这里；阻塞文件池与通用文件契约由 [hio_fsblock](https://docs.rs/hio_fsblock) 提供。

两个系统后端的就绪循环不同，但底层系统调用几乎一致。把这些代码放在一处，后端只保留各自的完成机制，内核适配的差异由 `cfg` 分支集中表达。

## 核心特点

- 一次编码套接字地址：`SockAddrBuf` 同时支持 Linux 的定长地址与 Darwin 的 `sin_len` 前缀，bind、connect、accept 与名称查询共用。
- 消除重复 Unix 域套接字副本：`SockAddrUn`、`bind_fd`、`reclaim_stale` 统一处理文件路径、Linux 抽象命名空间与残留套接字探测。
- 统一信号映射：POSIX 信号编号与 `SignalKind` 的转换只维护一份。Linux 的 `sigaction` 处理器、唤醒描述符槽位与进程级注册表由 hio_linux_sys 承载；macOS `kqueue` 保留自己的安装与传递机制。
- 可移植共享内存：`PosixShm` 统一 `MAP_SHARED` 映射、后备对象长度校验、描述符收编与释放，创建方式仍由各后端提供。
- 子进程底座：`encode_env_pair` / `build_envp` 在 fork 或 `posix_spawn` 前完成环境编码，`proc_kill` 统一投递标准信号。
- 弱钩子注册表：`AuxList` 用 [hio_slab](https://docs.rs/hio_slab) 的 `WeakHookList` 存放弱钩子，每轮把存活钩子升级成 `Rc` 交给调用方；回调在借用结束后运行、可重入循环，已死钩子随同一次排空剪除。

## 特性门控

- 默认空特性：`retry_eintr`、`retry_eintr_size`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`、`MAX_IOV_CNT`
- `net`：`SockAddrBuf`、`sock_name`、整数套接字选项、`configure_fd`、`apply_sock_cfg`、`iov_dst`；`net_ext` 的保活、linger、广播、TTL、组播、`sock_fionread`、批量上限与辅助数据辅助
- `tcp`（连带开启 `net`）：`connect_in_progress` / `take_sock_error`（与 `uds` 共用）
- `udp`（连带开启 `net`）：`enable_dgram_ecn`、`is_dont_frag`、`set_sock_tos` / `set_sock_ttl`；Linux 另有 `UdpAux`、`set_gro` 与 `GSO_OFF` / `GSO_STUCK` 状态
- `uds`（连带开启 `net`）：`SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`、`connect_in_progress` / `take_sock_error`、`uds_pass` 的 `CmsgPassBuf`（`MAX_PASS_FD` 上限定义在 `hio_trait` 契约中） 与 `SCM_RIGHTS` 控制报文编解码及校验辅助；`extract_pass_fd_into` 直接追加到调用方的描述符列表，无需临时 `Vec`
- `fs`：POSIX 打开/同步/预分配/建议/范围锁/链接辅助
- `signal`：`POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`
- `shm`：`PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`
- `proc`：`encode_env_pair`、`build_envp`、`proc_kill`
- `tty`：`PosixRawGuard`、`tty_info`、`tty_set_raw`

非 Unix 目标不编译任何模块，crate 仍可正常构建，便于全工作区切片检查。

## 文件布局

- `src/lib.rs`：模块组织与特性门控。
- `src/err.rs`：错误捕获、信号中断重试与无效参数构造。
- `src/aux.rs`：辅助完成钩子注册表 `AuxList`（底层为 `hio_slab::WeakHookList`）与唤醒列表回收。
- `src/guard.rs`：原始描述符辅助 `check_raw_fd` 与 `set_cloexec`。
- `src/net.rs`：套接字地址、名称查询、整数选项、配置应用与收发尺寸分级。
- `src/net_ext.rs`：保活、linger、广播、TTL、组播、`sock_fionread`、批量上限与辅助数据解码。
- `src/udp.rs`：Linux 数据报的 GSO/GRO 探测状态 `UdpAux` 与 `set_gro`。
- `src/uds.rs`：Unix 域套接字地址、打开、绑定与残留文件回收。
- `src/uds_pass.rs`：`SCM_RIGHTS` 描述符传递、`CmsgPassBuf` 控制缓冲、校验与控制报文编解码辅助。
- `src/fs.rs`：POSIX 文件与目录系统调用辅助。
- `src/signal.rs`：POSIX 信号编号与信号种类映射，供各后端与 hio_linux_sys 共用。
- `src/shm.rs`：`MAP_SHARED` 映射与共享内存描述符收编。
- `src/proc.rs`：子进程环境编码与信号投递。
- `src/tty.rs`：终端信息查询与原始模式守卫。

## 使用与接口

以下示例需开启 `net` 特性：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // 一次编码 IPv4 与 IPv6 地址，bind、connect、accept 共用同一缓冲。
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 系统调用被信号打断时重试，其他错误原样返回。
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 拒绝已关闭的描述符，避免把 -1 交给内核。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 套接字地址

`SockAddrBuf` 同时容纳 Linux 的定长地址与 Darwin 的 `sin_len` 前缀，`from_addr`、`as_ptr`、`addr_len` 与 `to_addr` 覆盖 bind、connect、accept 与名称查询。地址存储按需初始化：`from_addr` 只写活跃变体，`to_addr` 按长度只读已写入的前缀，发送路径不再清空存储尾部。

### 套接字调优

`net` 模块提供地址编码与整数选项的基础函数；`net_ext` 在其上实现保活、linger、广播、TTL、IPv4 组播、`sock_fionread` 与 `sock_peer`。`apply_sock_cfg` 把 `SockCfg` 落到描述符，`connect_in_progress` 与 `take_sock_error` 处理异步建连；开启 `udp` 后另有 `set_sock_tos` / `set_sock_ttl`，按地址族写入 IPv4 或 IPv6 字段。

### 数据报卸载

`UdpAux` 缓存每个 Linux 数据报套接字的 `UDP_SEGMENT` 探测状态：`GSO_OFF` 表示内核拒绝或已关闭，`GSO_STUCK` 表示中性复位失败、内核从此按探测段长切分；两种状态都视为禁用，`gso_max_seg` 分别返回 1 与 `GSO_PROBE_SEG`。`set_gro` 开关接收侧合并，内核不实现该选项时保持原行为。

### 系统调用重试

`retry_eintr` 在返回 `EINTR` 时重跑闭包，`retry_eintr_size` 处理返回 `isize` 的系统调用；其他错误立即以 `IoError` 返回，`interrupted` 与 `would_block` 用于区分重试与就绪。

### 描述符辅助

`check_raw_fd` 在交给内核前拒绝已关闭的描述符，`set_cloexec` 把描述符标记为关闭即释放。

### 描述符传递

`uds_pass` 模块封装 `SCM_RIGHTS` 描述符传递：`CmsgPassBuf` 提供词对齐控制缓冲，单条消息最多携带契约中的 `MAX_PASS_FD` 个描述符。`validate_send_pass` 与 `validate_recv_pass` 在进入系统调用前校验载荷长度、句柄列表与接收容量；`fill_pass_cmsg` 将 `SCM_RIGHTS` 消息写入 `CmsgPassBuf`，不再做第二次边界检查，`extract_pass_fd_li` 提取描述符并在非 Linux 平台标记 `FD_CLOEXEC`，遇到 `MSG_CTRUNC` 截断或异步取消（`close_pass_fd_li`）时按 O(1) 空间、零堆分配关闭已安装的描述符。

### 弱钩子注册表

`AuxList` 用 `Weak<dyn AuxDrain>` 登记排空钩子，`register` 加入，`take_live` 升级存活钩子，`give_back` 归还，`reclaim_idle` 按容量剪除已死项，`has_idle_capacity` 供事件循环判断是否需要排空，`wake_li` 在借用结束后运行回调。
