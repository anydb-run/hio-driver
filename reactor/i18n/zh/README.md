# hio_reactor

hio 就绪型后端共享的套接字引擎，由 Linux `epoll` 与 macOS `kqueue` 复用：单核就绪缓存、代际就绪表、流 / 数据报 / Unix 域的全部操作，以及托管缓冲池的归还钩子。

两个后端的就绪等待、`EAGAIN` 重试、批量元数据解码与缓冲租借逻辑完全相同，差异只在注册调用与少数策略常量。引擎集中在一处后，后端只保留事件循环、公开句柄类型和平台系统调用。

## 核心特点

- 单核就绪缓存：每个套接字自带缓存的就绪位与唤醒器，热路径直接读句柄，既不借用驱动也不查表；循环只保留弱槽位把内核事件还原成句柄。
- 分段代际就绪表：槽位按 `READY_PER_SEG` 分段分配，代际递增并回绕，避免旧事件命中复用槽位；尾部空闲段在回收轮截断，中部空段原地复用，活跃循环不会被回收定时器唤醒。
- 静态单态化接入：`ReactorHost` 只描述注册、写就绪布防、回收钩子与平台策略，`Sock<H>`、`SockReadyTable` 等共享类型在编译期为每个后端单态化，没有动态分发。
- 统一协议实现：流、数据报、Unix 域、扩展选项与 `SCM_RIGHTS` 描述符传递都只写一份；后端只需引用 `uds_driver_impl!`、`tcp_driver_impl!`、`udp_driver_impl!`、`net_driver_impl!` 宏，契约转发在编译期生成。
- 平台差异内聚：Linux 的按需写就绪、`MSG_NOSIGNAL`、`MSG_CMSG_CLOEXEC`，与 Darwin 的常驻双过滤器、`SO_NOSIGPIPE`、`recvmsg_x` / `sendmsg_x` / `writev` 都收敛为 `ReactorHost` 常量与 `UdpBatchHost` / `StreamVecHost` / `SendFileHost` 钩子；`SendFileHost` 只声明单次上限与一次内核调用。
- 托管缓冲留在所属核：缓冲池只登记弱回收钩子（`hio_slab::WeakHookList`），实际块仍由池拥有并在创建它的核心回收，空闲连接不占读缓冲。
- 已连接数据报：`udp_send_connected` / `try_send_connected` 省略目的地址，直接走 `send`，避免已连接套接字上的 `EISCONN`。
- 对端缓存：收养与 `udp_connect` 记录已连接数据报套接字的对端，发送时用它校验目的地址，不再每次调用 `getpeername`；连接失败时重新读取内核，缓存只反映真实状态。
- 数据报调优归口：`SockReady` 保存 Linux `UdpAux` 的 GSO 探测状态；`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl` 与 `dont_frag_ok` 转给 `hio_posix::udp` 与 `hio_posix::net`，两个后端对同一套接字得到一致结论。
- 投机读快路：托管收包在缓存的内核读就绪仍有效时先试读再停驻，读满整窗留下的数据无需等下一次内核事件；被拒绝的兴趣变更仍先上报错误。

## 特性门控

- 默认空：`ReactorInner`（不含网络部分时为空状态）
- `net`（连带开启 `hio_posix/net`、`hio_buf`、`hio_slab`、`libc`）：`ReactorHost`、`Sock`、`UnboundSock`、就绪表、流式收发与扩展选项
- `tcp`（连带开启 `net`、`hio_posix/tcp`、`hio_posix/fs`）：TCP 绑定/监听/连接、托管接收、散列收发、`StreamVecHost` 与发送文件骨架 `send_file_range`
- `udp`（连带开启 `net`、`hio_posix/udp`）：数据报收发、批量窗口、ECN、GSO（Linux；macOS 为等价空操作）、`UdpBatchHost`
- `uds`（连带开启 `net`、`hio_posix/uds`）：Unix 域绑定/连接/监听与 `SCM_RIGHTS` 描述符传递

非 Unix 目标不编译任何模块，crate 仍可正常构建，便于全工作区切片检查。

## 文件布局

- `src/lib.rs`：模块组织与平台门控。
- `src/host.rs`：`ReactorHost` 契约与 `ReactorInner` 共享状态。
- `src/ready.rs`：`SockReady` 缓存（含 Linux GSO 探测状态与数据报对端缓存）、`ReadyEvent` 解码与 `SockReadyTable` 代际表。
- `src/net.rs`：`Sock`、`UnboundSock`、套接字打开/收编/关闭、就绪等待与托管缓冲池、对端缓存访问。
- `src/op.rs`：所有套接字操作共享的就绪重试循环（就绪位 → 系统调用 → `EINTR` 重试 / `EAGAIN` 停驻）。
- `src/send_file.rs`：`SendFileHost` 钩子与 `send_file_range`，文件区间的校验、可写位退避、短传输累加、文件末尾判定与错误分类都收在这一处。
- `src/tcp.rs`：流操作与 `StreamVecHost` 散列发送钩子。
- `src/udp.rs`：数据报批量表、ECN 解码、GSO 窗口、已连接发送与 `UdpBatchHost` 钩子。
- `src/uds.rs`：Unix 域流操作。
- `src/net_ext.rs`：扩展套接字选项、非消费窥探与散列数据报。
- `src/uds_pass.rs`：`SCM_RIGHTS` 描述符传递。
- `tests/unit/ready.rs`：就绪缓存与代际槽表的单元测试；`tests/ready.rs`、`tests/udp.rs` 与 `tests/tcp_vec.rs` 覆盖公开路径。

## 使用与接口

以下示例需开启 `net` 特性：

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // 打开尚未归属循环的套接字，可跨线程迁移到目标核再收养。
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### 套接字句柄

`UnboundSock` 表示尚未注册的描述符，可跨线程移动；`sock_adopt` 在目标核收养，`sock_from_std_tcp` 与 `sock_from_std_udp` 接管标准库句柄。`Sock<H>` 只属于一个核，`ready` 返回自带的就绪缓存，`belongs_to` 校验归属。

### 就绪表

`SockReadyTable` 用分段槽位与代号保存句柄，`ReadyKey` 编码内核事件键；`SockReady` 缓存读写就绪、EOF 与错误位，热路径直接读句柄，不借用驱动。

### 发送文件

需开启 `tcp` 特性。`send_file_range` 把文件区间送进流式套接字，每块一次内核调用，载荷不经过用户空间：

- 句柄归属与关闭检查先于任何等待：句柄不属于本循环或描述符已被关闭时直接报错。
- 只接受流式套接字，数据报句柄返回 `InvalidInput`。
- 零长在夹取之前返回 `Ok(0)`：`sendfile` 把零长解释成发送到文件末尾，不能交给内核，因此偏移越界但长度为零时也不报错。
- 长度按内核有符号偏移的剩余可表示区间夹取，偏移超出该范围时报错，夹取后为零同样返回 `Ok(0)`。
- 每轮先查缓存可写位，未就绪才等待写就绪，虚假唤醒不会换来一次注定失败的内核调用。
- 每块从 `off + 已发送` 起算，长度不超过 `SendFileHost::TRANSFER_MAX`；每轮等待后重新解析目标描述符，已关闭的句柄不会把旧描述符交给内核。
- 先累加本步推进量再判文件末尾：调用成功却未推进时，按已发送量结束。
- `EINTR` 直接重试，`WouldBlock` 清可写位后停驻到下一轮，其余错误上抛。
- 后端只提供 `SendFileHost::TRANSFER_MAX` 与 `send_file_step`：前者是单块上限，后者返回内核调用结果与它推进的字节数，信号中断也原样上报，分类统一由骨架完成。

### 后端接入

`ReactorHost` 只描述注册、写就绪布防、回收钩子与平台策略；`ReactorInner` 保存共享状态与弱回收钩子。各后端实现 `ReactorHost` 后，流、数据报与 Unix 域操作由本 crate 单态化生成。

`tcp_driver_impl!`、`udp_driver_impl!`、`net_driver_impl!` 生成 `*Driver` 的转发实现，后端只保留公开句柄、平台系统调用与少数钩子；收养时的描述符调优由 `ReactorHost::tune_adopted` 承担，默认不做任何改动。Unix 域与文件系统的契约由 `uds_driver_impl!` 与 `hio_fsblock::fs_driver_impl!` 生成。
