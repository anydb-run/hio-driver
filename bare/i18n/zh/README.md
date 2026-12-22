# hio_bare

hio 的裸机与 unikernel 后端。它用一块由板级代码提供的 `BarePlatHook` 取代操作系统调用：单调时钟、`wfi` 长睡眠与核间中断，以及两条块设备与网卡的完成环。卷枚举、挂载监听、共享内存、任务隔离、控制台与信号这些领域能力则通过可插拔的领域钩子接入，无需把所有设备塞进同一个接口。

驱动只依赖 `core` 与 `alloc`，在 `target_os = "none"` 上可直接编译。提交仍由循环线程掌握：运行时从提交队列取走描述符并编程设备，设备完成后向钩子的完成环回填 `BareDoneItem`，钩子只做无分配、无阻塞锁的中断侧操作。领域钩子在属主核上同步执行，可短暂持有板级锁，但不得阻塞或休眠。

## 核心特点

- 两条提交环与两条完成环：块设备与网络请求分别排队，板级代码按队列取描述符，中断侧按槽键回填完成。
- 按需增长槽表：驱动启动时不预留槽，容量随首次写入按页增长至 `sq_cap` 上限，槽地址在整个描述符生命周期内保持稳定。
- 代号防复用：槽释放时递增代号，任务取消后迟到的完成因为代号不符被计为陈旧完成，不会命中复用槽。
- 零丢失唤醒：唤醒代号与完成计数压进一个 `AtomicU64`，以单次 CAS 认领通知并推进代际；睡眠前在同一临界区校验，长等待用 `wfi` 加核间中断。
- 正交特性：`fs`、`net`、`watch`、`shm`、`proc`、`tty`、`signal` 各自独立；默认全部关闭，可任意组合编译到 `aarch64-unknown-none` 与 `x86_64-unknown-none`。
- 可插拔领域钩子：`BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` 通过 `BareDriver::set_*_hook` 挂载；缺钩子时对应能力返回 `Unsupported`，`cap()` 也会随之关闭该能力。
- 句柄归属校验：挂载监听与信号监听句柄携带属主标识，交给另一驱动使用时返回 `InvalidInput`，不会误操作无关槽位。
- 无标准库依赖：驱动内部错误实现手写 `Display` 并转换为 `hio_trait::IoError`，保留设备原始状态码；领域钩子直接返回 `IoResult`，公开接口不暴露内部错误枚举。

## 特性门控

| 特性名   | 连带开启     | 新增能力                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| 默认空   | 无           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` 与 `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | 无           | `ShmDriver`、`BareShmRegion`、`BareShmHook` 与对齐常量                    |
| `proc`   | 无           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` 只在需要可回收槽表的切片中引入；`shm` 与 `proc` 完全由领域钩子承担，不拉入该依赖。

## 文件布局

| 文件                     | 内容                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | 模块导出与公开接口。                                                 |
| `src/hook.rs`            | `BarePlatHook`、`BareDoneItem` 与可移植的 `BareNullHook`。           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、描述符队列与按需增长的槽表。 |
| `src/future.rs`          | 等待完成的操作任务：状态、定长结果、读缓冲与写缓冲。                 |
| `src/error.rs`           | 内部错误分类与完成状态解码。                                         |
| `src/event_queue.rs`     | 挂载、目录与控制台共用的事件队列。                                   |
| `src/op.rs`              | 描述符操作码、选项位与完成标志位。                                   |
| `src/fs.rs`              | `FsDriver` 实现与 `BareFile`。                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` 实现：批量目录与卷信息。                           |
| `src/net.rs`             | `NetDriver` 实现、`BareSock`、`BareUnboundSock` 与 `BareBufPool`。    |
| `src/watch.rs`           | `WatchDriver` 实现、`BareDirWatch` 与目录事件队列。                  |
| `src/mount.rs`           | `MountWatchDriver` 实现、`BareMountWatch` 与热插拔事件队列。         |
| `src/shm.rs`             | `ShmDriver` 实现与 `BareShmRegion`。                                 |
| `src/proc.rs`            | `ProcSpawnDriver` 实现与退出状态查询。                               |
| `src/tty.rs`             | `TtyDriver` 实现、`BareRawGuard` 与控制台事件队列。                  |
| `src/signal.rs`          | `SignalDriver` 实现、`BareSignal` 与中断位图投递。                   |
| `tests/bare_sim.rs`      | 确定性模拟：完成注入、核间中断、超时与取消。                         |
| `tests/bare_ext_sim.rs`  | 领域钩子模拟：卷枚举、挂载、共享页、任务、控制台与信号。             |

## 使用与接口

板级代码先实现钩子，再把驱动交给循环线程：

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// 板级钩子骨架：每个方法读取或驱动对应的硬件。
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // 读取板级定时器
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // 重新校验唤醒代号，然后 wfi 或 hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // 触发核间中断
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 把待处理的块完成搬到 out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 把待处理的网络完成搬到 out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // 循环线程先刷出暂存描述符，用它们编程设备，然后等待完成或跨核唤醒。
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // 用 item_li[..n] 编程块设备。
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` 接受 `Arc<dyn BarePlatHook>`，板级代码可保留同一钩子的句柄用于中断注入，而循环线程继续持有 `Rc<BareDriver>`。

### 驱动

- `new` / `new_on`：按 `DriverCfg` 创建驱动与唤醒句柄，逻辑处理器缺省为零。
- `with_shared_hook`：用共享钩子创建驱动，便于板级侧保留中断入口。
- `now_ns`：读取板级单调时钟，同时满足 `Clock`。
- `flush_submit`：把暂存描述符搬到可取的提交队列；`submit_all` 为假时每次最多搬 32 条。
- `drain_blk_submit_li` / `drain_net_submit_li`：按设备类别取出描述符，返回写入条数。
- `submit_wait`：先提交，再排空两条完成环；无完成时按超时进入 `wfi`，被核间中断唤醒则返回零。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`：在途槽、陈旧完成、取消后由完成释放的孤儿、暂存描述符与待取描述符的计数。
- `local_wake`：返回指向本循环的 `BareWake`。
- `BareQueue` 区分块设备与网络提交队列；`slot_leak_cnt` 报告驱动析构时仍未归还的槽位，供板级测试核查泄漏。

### 平台与拓扑

- `BarePlatform<H>` 实现 `Platform`：`probe_topo` 返回单核 `BareTopo`，`new_driver` 用 `H::default()` 构造钩子；需要运行期参数的板子直接用 `BareDriver::new_on`。
- `BareTopo::new`（及 `Default`）构造单核同构性能拓扑，`with_cpu_li` 接受板子自带的处理器表；`pin_current` 记录当前核，`pin_verify` 核对记录。
- `BareWake` 实现 `RemoteWake`：`wake` 递增唤醒代号并触发核间中断；`wake_from_core` 在来源核就是属主核时只置待处理标志，不触发中断。

### 文件系统

启用 `fs` 后实现 `FsDriver`，句柄类型为 `BareFile`，`Cap::direct_io` 为真。

- 打开、读、写、同步、调整长度、预分配、访问建议与关闭都走块提交队列，缓冲区与路径在完成前由任务持有。
- `file_stat` 与 `fs_stat` 把设备写回的 `FileStat` 从槽结果缓冲复制出来；结果缓冲固定 128 字节。
- `fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename` 与 `fs_sync_dir` 只回填状态。
- `fs_read_dir` 返回 `Unsupported`：目录记录带变长文件名，定长描述符 ABI 无法表达，板子需要自己的记录格式。

### 网络

启用 `net` 后实现 `NetDriver`。

- `sock_open` 分配套接字编号并向网络提交队列投递控制描述符，选项位见 `op` 模块；`sock_adopt` 把未绑定句柄转成循环拥有的 `BareSock`。
- `buf_pool_new` 返回 `BareBufPool`，记录分块数量与每块字节数；分块数量或每块字节数为零时拒绝。`ManagedBuf` 为 `Vec<u8>`。
- `sock_close` 走网络完成环，完成后交回句柄。

### 监听

启用 `watch` 后实现 `WatchDriver`。

- `dir_watch_open` 保存路径与过滤位，拒绝空过滤；板子在循环线程上取到目录变化后调用 `inject_dir_event`，驱动锁存事件并唤醒对应任务。
- 监听句柄析构时清除自己的事件与等待者，未显式 `dir_watch_close` 也不会残留。
- `dir_watch_next` 单次取走该监听的全部事件；同一监听可被多个任务同时等待，每个等待独立登记，取消只移除自身且不残留事件。
- `dir_watch_close` 幂等，关闭后的事件被丢弃，后续等待返回 `Closed`。
- `proc_wait_exit` 与 `raw_fd_wait` 走网络完成环，分别解码退出状态与就绪标志；原始描述符监听句柄为 `BareRawHandle`。子进程退出时由板子向网络环投递 `PROC_WAIT` 完成，没有同步查询分支。

### 领域钩子

领域钩子均以 `&'static dyn` 形式保存在驱动内，用 `set_*_hook` 挂载。未挂载的钩子让对应调用返回 `Unsupported`，`IoDriver::cap()` 会清掉对应位；`CAP` 常量仍反映编译期特性。`BareNullHook` 是平台钩子的全空实现，供测试与尚未接硬件的板级启动使用。

- `BareBlkVolumeHook`（`fs`/`watch`）：`read_dir_bulk` 与 `volume_info` 支撑 `FsBulkDirDriver`；`mount_list` 为挂载监听提供初始快照。目录记录由板级只读卷层直接产出，不走块描述符。
- `MountWatchDriver`（`watch`）：`mount_watch_open` 首次打开时用钩子播种快照；板子用 `inject_mount_event` 上报热插拔，驱动更新快照并唤醒全部等待任务，同一监听支持多个并发等待。单个监听积压超过 8 条时折叠为一条 `Overflow`，调用方应重新读取 `mount_list`。句柄携带属主标识，交给其他驱动返回 `InvalidInput`。
- `BareShmHook`（`shm`）：`shm_alloc` 从保留物理页池返回直接映射基址与物理句柄；驱动校验对齐与长度，`BareShmRegion` 析构时经 `shm_free` 归还配额。默认对齐 4 KiB（`BARE_SHM_ALIGN`），`shm_create_aligned` 支持到 16 KiB（`BARE_SHM_ALIGN_MAX`）；`shm_from_raw` 经 `shm_adopt` 接管已转移的区域，缺省返回 `Unsupported`。
- `BareProcHook`（`proc`）：`spawn` 返回 pid 与标准流管道句柄，`signal` 投递 `ProcSignal`；子进程退出时板子在网络环投递 `PROC_WAIT` 完成，由 `proc_wait_exit` 解码 `ProcExitStatus`。
- `BareConsoleHook`（`tty`）：`info` 返回 `TtyInfo`，`set_raw` 返回切换前的原始态；`BareRawGuard` 析构时精确恢复该状态，可安全嵌套。板子用 `inject_tty_event` 上报按键、中止键或窗口尺寸变化，`tty_next_event` 唤醒全部等待任务，同一控制台支持多个并发等待；单次事件上限为 `BARE_TTY_EVENT_MAX`，事件类型为 `BareTtyEvent` / `BareTtyEventKind`。
- `BareSignalHook`（`signal`）：中断处理程序只置位原子位图，`take_pending` 在循环核上排空；驱动把每种信号锁存到请求了它的监听上并唤醒任务，重复信号会合并。`inject_signal` 供循环线程直接投递。监听句柄同样校验属主，外部句柄返回 `InvalidInput`。

## 描述符 ABI

`BareSubmitItem` 是 `#[repr(C)]` 的 12 字段描述符（含 `_pad` 显式填充字段），`slot_key` 为零表示只做控制、不回收完成。`op` 模块给出稳定操作码：

- 文件操作 1 到 16，网络操作 32 与 33，监听操作 48 与 49。
- `flag` 承载打开选项、同步级别、访问建议或就绪方向；`handle` 是文件、套接字、监听或进程句柄；`off` 与 `arg0`、`arg1` 承载偏移量与附加标量；`addr` 与 `len` 描述输入，`out_addr` 与 `out_len` 描述定长输出。

`BareDoneItem` 是 `#[repr(C)]` 的 16 字节记录：`slot_key` 回指槽，`res` 为字节数、句柄或负状态，`flag` 为就绪或退出标志。负状态映射到 `IoError`，原始码保留。
