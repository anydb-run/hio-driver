# hio_linux_sys

hio 运行时的 Linux 专属系统原语底座，由 `io_uring` 完成型后端与 `epoll` 就绪型后端共同复用：拓扑探测、单调时钟、内核 TLS、目录批量扫描、进程派生、匿名共享内存、信号引擎，以及基于 `inotify` 与 `pidfd` 的文件与进程监听。

两个 Linux 后端的完成机制不同，但底下的系统调用几乎一致。把这些原语集中到一处，后端只保留事件循环与契约绑定，内核差异由 `cfg` 与特性门控表达。

## 核心特点

- 拓扑一次读完：`probe_cpu_li` 只读取内核报告的亲和掩码与 sysfs 属性，容器 cpuset 与 `taskset` 限制天然生效；大小核、NUMA 节点与 SMT 同核组一并解析，`LinuxTopo` 与 `LinuxClock` 直接实现 `Topology` 与 `Clock`。
- 绑核与时钟分离：`pin_current` 设置亲和掩码与内存策略，`confine_current` 把线程限制在一组 CPU 上并保留调度弹性，`pin_verify` 复核当前线程是否只绑定目标 CPU，`mono_now_ns` 读取 `CLOCK_MONOTONIC` 纳秒。
- 内核 TLS 原样映射内核 ABI：`TlsCryptoInfo` 与三种记录密钥结构按 `linux/tls.h` 逐字节布局，尺寸、对齐与偏移由编译期断言校验，密钥字节在析构时以 volatile 写清零。`probe_kernel_tls` 在进程内缓存一次探测结果；`install_ktls_stream` 拒绝非流式句柄后转交 `install_ktls_key`，成功后尽力开启 `TLS_TX_ZEROCOPY`（内核 `TLS_TX_ZEROCOPY_RO`，5.19+）与 `TLS_RX_EXPECT_NO_PAD`（6.0+），旧内核拒绝不影响安装。
- 进程级信号引擎：`sigaction` 处理器只递增无锁代际计数并写入已登记的唤醒描述符；`LinuxSignalState` 按代际把投递锁存到待处理位，`0 -> 1` 安装与 `1 -> 0` 还原共享一份进程处置。
- 单趟目录扫描：`read_dir_bulk` 在一个目录描述符上循环 `getdents64`，每个条目用同描述符上的 `statx` 补齐元数据，旧内核回退 `fstatat`；批次缓冲由线程局部复用，只在首次分配并清零。`volume_info` 由 `statfs` 与 `FS_IOC_GETFLAGS` 判断空间与大小写折叠。
- 无竞态进程派生：路径搜索、环境合并、参数编码、继承描述符校验与标准流接线都在 `fork` 前完成；子进程只走异步信号安全系统调用，`execve` 失败经 close-on-exec 错误管道回传并回收子进程。
- 密封匿名共享内存：`shm_create` 用 `memfd_create` 分配并以 `F_SEAL_SHRINK` 密封，避免 `/dev/shm` 命名冲突与崩溃残留；`shm_from_raw` 在接管所有权前先探测描述符有效性。
- 单描述符监听：`LinuxDirWatch` 只持有一个非阻塞 `inotify` 描述符与一个内核 watch 标识，事件名按原始字节解析；`open_pidfd` 与 `reap_pidfd` 以 `pidfd` 等待子进程退出，旧内核回退 `waitpid`。同一句柄上的多个等待各自登记，取消只撤销本次登记；轮询领导权交接未完成时，按登记令牌转交给下一个存活等待者。

## 特性门控

| 特性名    | 连带开启         | 新增能力                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| 默认空特性 | 无              | `eventfd`（`new_event_fd` / `signal_event_fd` / `drain_event_fd`）与 `topo` 模块（拓扑、绑核、`parse_cpu_list`、单调时钟） |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`、`volume_info`                                                                  |
| `ktls`    | 无               | `ktls` 模块：`SOL_TLS`、`TCP_ULP`、`TLS_*` 常量、记录密钥结构、`probe_kernel_tls`、`install_ktls_stream` 与 `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` 与重导出的 `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

非 Linux 目标不编译任何模块，crate 仍可正常构建，便于全工作区切片检查。

## 文件布局

- `src/lib.rs`：模块组织与特性门控。
- `src/topo.rs`：亲和掩码、sysfs 大小核与 NUMA 解析、绑核、单趟零分配的 `parse_cpu_list`、当前 CPU、`LinuxTopo`、`LinuxClock` 与 `mono_now_ns`。
- `src/eventfd.rs`：两个 Linux 后端共用的唤醒计数器创建与排空。
- `src/volume.rs`：卷块几何与大小写折叠探测，供批量目录扫描与挂载快照共用。
- `src/ktls.rs`：内核 TLS 常量、记录密钥结构体、`probe_kernel_tls`、`install_ktls_stream` 与 `install_ktls_key`（`ktls` 特性）。
- `src/signal.rs`：`sigaction` 处理器、唤醒描述符槽位、进程级注册表与信号句柄（`signal` 特性）。
- `src/fs_bulk.rs`：`getdents64` 批量扫描与 `statx` 元数据（`fs` 特性）。
- `src/proc.rs`：无竞态 `fork`/`execve` 派生、描述符白名单与信号投递（`proc` 特性）。
- `src/shm.rs`：`memfd` 密封共享内存的分配、导入与映射（`shm` 特性）。
- `src/watch.rs`：`inotify` 目录监听、`pidfd` 进程退出等待与原始描述符轮询掩码（`watch` 特性）；`drive_dir_watch`、`wait_proc_exit` 与 `wait_raw_fd` 收拢两个 Linux 后端仅剩的等待流程差异。
- `src/mount.rs`：`/proc/self/mountinfo` 快照、排序差分与 `LinuxMountWatch` 挂载监听（`watch` 特性）。

## 使用与接口

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // 只返回内核亲和掩码允许的逻辑核，容器 cpuset 与 taskset 天然生效。
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // 绑定当前线程，并回读校验。
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // 单调纳秒时钟，原点任意，只可与同一时钟的读数比较。
  let _now = mono_now_ns();
  Ok(())
}
```

### 拓扑与时钟

`probe_cpu_li` 返回允许的逻辑核；`LinuxTopo` 与 `LinuxClock` 分别实现 `Topology` 与 `Clock`。`pin_current` 绑定线程，`confine_current` 把线程限制在一组核上并保留调度弹性，`pin_verify` 回读校验。

### 内核 TLS

`TlsCryptoInfo` 与收发记录密钥按 `linux/tls.h` 布局，`probe_kernel_tls` 缓存一次探测结果，`install_ktls_stream` 先校验流式句柄，再由 `install_ktls_key` 在套接字上安装密钥。

### 目录与进程监听

`LinuxDirWatch::open` 创建 `inotify` 监听，`drain_event_li` 按原始字节解析事件；`open_pidfd` 与 `reap_pidfd` 等待子进程退出，旧内核回退 `waitpid`。正在轮询共享描述符的句柄被关闭时会收到唤醒并返回关闭状态；注销内核监听先于任何唤醒回调，回调中重开同一路径的监听保持有效。

每个句柄和整个 `InotifyMux` 都限制待处理事件数。队列溢出时，受影响的句柄丢弃明细，只保留一条 `DirEventKind::Overflow`。收到通知后应重新扫描目录。共享描述符每轮分批读取，达到上限后让出执行权，再继续处理剩余事件。

### 共享内存

`shm_create` 用 `memfd_create` 分配并以 `F_SEAL_SHRINK` 密封，`shm_from_raw` 在接管描述符前先校验有效性。
