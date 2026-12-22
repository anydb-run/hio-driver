# hio_fsblock

hio 就绪型后端共享的阻塞文件引擎，由 Linux `epoll` 与 macOS `kqueue` 复用：惰性启动的单工作线程磁盘池、跨线程取消安全的文件句柄，以及 `FsDriver` 与 `FsExtDriver` 的通用实现。

就绪循环无法直接驱动普通文件，因此所有可能阻塞的调用都交给磁盘池的工作线程。引擎集中在一处后，两个后端只保留事件循环与就绪表，不再各存一份文件系统代码。

## 核心特点

- 懒启动磁盘池：`FsPool` 在首次文件操作时才创建唯一工作线程，纯网络循环不占用磁盘线程与环内存。
- 排空钩子：`FsPool` 实现 `hio_trait::AuxDrain`（由 `hio_posix::aux` 重导出），就绪循环在入睡前排空完成项。
- 单缓存行环槽：核心与工作线程通过两条 128 B 对齐的单生产者/单消费者环交接任务，`FsOp`、`SubJob` 与 `DoneJob` 都限制在单个缓存行内。
- 取消安全句柄：`BlockFile` 以 `Rc<OwnedFd>` 共享描述符，未来被丢弃时在途操作仍固定描述符，最后一个所有者才真正关闭。
- 缓冲留在所属核：拆解的缓冲由 [hio_slab](https://docs.rs/hio_slab) 还原守卫在完成或取消时重建并释放；被放弃的负载停靠在槽位旁，并始终在创建它的核心析构。
- 统一文件契约：`FsBlockHost` 抽象出后端循环与磁盘池，`op` 模块以泛型实现 open/read/write/sync/alloc/advise/stat、目录操作、散列读写、字节范围锁与链接操作。
- 追加写语义：追加句柄的散列写走 `writev`，`O_APPEND` 不会因 `pwritev` 在 XNU 上被丢弃，偏移参数也不会覆盖已有内容。
- 平台差异内聚：`sync`、`alloc`、`advise`、`O_DIRECT`/`F_NOCACHE` 等 Linux 与 Darwin 差异保留在 `hio_posix` 的 `cfg` 分支中，本包只负责调度与句柄生命周期。

## 特性门控

| 特性名     | 连带开启 | 新增能力                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| 默认空特性 | 无       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

非 Unix 目标不编译任何模块，crate 仍可正常构建，便于全工作区切片检查。

## 文件布局

- `src/lib.rs`：模块组织与平台门控。
- `src/pool.rs`：懒启动磁盘池、两条 SPSC 环、提交、取消、回收与工作线程。
- `src/file.rs`：跨取消共享描述符的 `BlockFile` 句柄。
- `src/op/`：`FsBlockHost`、`file.rs` / `dir.rs` 的泛型 `FsDriver`/`FsExtDriver` 操作，以及 `macros.rs` 中的 `impl_fsblock_file!`、`fs_driver_impl!` 与 `fs_ext_driver_impl!`。

## 使用与接口

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// 最小唤醒句柄：磁盘池完成操作后用它叫醒所属事件循环。
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // 构造即启动工作线程；后续文件操作统一提交到两条 SPSC 环。
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### 磁盘池

`FsPool::start` 启动唯一工作线程；`submit` 与 `submit_batch` 返回 `FsFuture`，丢弃 future 即取消。`in_flight_cnt`、`live_slot_cnt`、`skipped_cancel_cnt` 与 `worker_qos` 暴露运行状态，`reclaim_idle` 回收空闲槽位。

### 文件句柄

`BlockFile::from_owned_fd` 包装描述符，`cloned_fd` 在途操作各持一个 `Rc<OwnedFd>`，`detach_fd` 在关闭前摘下描述符；`belongs_to` 判断句柄是否属于当前驱动。

### 驱动操作

`FsBlockHost` 抽象出后端循环与磁盘池；`hio_fsblock::op` 的 `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_stat`、`fs_read_dir` 等泛型函数把请求提交到池，并交回完整的 `FsDriver`/`FsExtDriver` 实现。`run_fd_blocking` 让一次闭包在持有 `Rc<OwnedFd>` 的情况下进入工作线程，`file_target` 先校验句柄归属再取描述符。

返回 `()` 或 `bool` 的操作走 `run_blocking_unit_with` / `run_blocking_bool_with`（`run_fd_blocking_unit` / `run_fd_blocking_bool` 是其描述符版本）：结果随完成项返回，不再单独分配结果槽。

散列读写把缓冲直接分解进池化的段表，段表布局与内核 `iovec` 一致，超出行内容量的向量也不再构造中间切片表。
