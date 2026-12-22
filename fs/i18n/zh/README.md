# hio_fs

hio 的异步文件系统层。

它以一次打开、一对定点传输与一组自由操作，覆盖存储引擎对磁盘的全部要求：按偏移读写、三档持久化、空间预留、缓存提示、目录创建、改名与列举。

整套接口里没有任何操作系统条件编译，同一份调用既能驱动内存模拟，也能驱动 kqueue、io_uring 与 IOCP 后端。

打开选项绑定到某个驱动，并直接返回 `File`。`File` 实现了定点租赁特征，通用助手不必指名具体的驱动类型。

`DirectBufWriter` 把任意长度的小切片拼成整扇区，写入以非缓冲方式打开的文件。`FileBufReader` 与 `FileBufWriter` 每次只向缓冲池借一块，句柄暂停使用时不再占住缓冲。

`send_file` 只在文件与套接字同属一个驱动时才发起内核传输，`send_file_fallback` 为没有 sendfile 的后端提供池化中转。

所有路径参数各自拥有独立生命周期。短生命周期的局部路径可以直接交给任一操作，不必延长驱动的借用。

默认启用 `std`，提供 `Path`/`OsString` 便捷接口与 `std::io::Error` 互转；关闭后以 `no_std + alloc` 构建，路径经 `PathArg` 传入。`ext` 开启扩展元数据、区间锁、分散聚集 I/O 与链接操作，`watch` 开启 `FileWatch`，两者都要求 `std`。

## 性能评测

${ ./bench.md }

## 核心特点

- 驱动即上下文：`OpenOpt::new(driver)` 记住驱动，`open` 直接返回 `File`；`File` 同时实现 `AsyncReadAtRent`、`AsyncWriteAtRent` 与 `AsDriverFile`，按偏移读不推进游标，多个读者可以共用同一句柄。
- 三档同步：`sync_data` 只刷数据，`sync_barrier` 连元数据一起落盘，`sync_all` 走到设备写缓存之后（macOS 上即 `F_FULLFSYNC`）。
- 扇区自动拼接：`DirectBufWriter` 内部持有一块扇区对齐缓冲，写满整扇区立即落盘，`flush` 时按 `FlushMode` 补齐最后一块——零填充，或读回原扇区保留其尾部字节。热路径上没有堆分配。
- 池化流式读写：`FileBufReader` 与 `FileBufWriter` 从 [BufPool](https://docs.rs/hio_buf) 按需借块，排空即归还，闲置句柄不占内存。
- 无交叉依赖的零拷贝：`send_file` 只约束 `SendFileDriver`、`AsDriverFile` 与 `AsDriverSock`，先校验文件与套接字来自同一驱动，再交给后端触发 `sendfile`、`SPLICE` 或 `TransmitFile`；本包因此不依赖任何网络协议包。
- 句柄线性所有权：`close` 消费句柄并等待驱动异步关闭；析构则经 `file_drop` 在调用线程同步释放句柄，零分配，也不依赖执行器。

## 文件布局

- `src/error.rs`：`FsError` 的 `Io`、`InvalidSectorSize`、`DriverMismatch` 分支，`Result` 别名与到 `std::io::Error` 的转换。
- `src/opt.rs`：`OpenOpt` 链式构建器，覆盖读写、创建、排他创建、截断、追加、直写、免缓存与权限位。
- `src/file.rs`：`File` 的打开、定点传输、填充读（含一次取出元数据与全部内容的 `read_to_end_with_stat`）与排空写、同步、截断、预留、提示、元数据与关闭。
- `src/op.rs`：整文件读写与目录管理自由函数，接收驱动与路径。
- `src/sched.rs`：`IoSched`、`IoPermit`、`IoPermitFut` 与 `DEFAULT_MAX_INFLIGHT_COST`，按 I/O 类别限制在途字节。
- `src/buf_io/`：`DirectBufWriter`、`FlushMode`、`FileBufReader` 与 `FileBufWriter`，共享的中断重试与暂存循环。
- `src/ext.rs`：`ext` 特性下的扩展操作，包括时间戳、inode、区间锁与硬链接、符号链接。
- `src/watch.rs`：`watch` 特性下的 `FileWatch`，把目录监视收窄到单个文件名。
- `src/send_file.rs`：`send_file` 与 `send_file_fallback`。
- `examples/fs_direct.rs`：非缓冲写入奇数碎块、再经池化读者读回校验的完整演示。

## 使用与接口

以下完整可运行示例对应 `examples/fs_direct.rs`：

```rust
//! 通过扇区对齐写入器把奇数长度的碎块写入非缓冲文件，再经池化读取器读回。
//!
//! 模拟后端把整个示例保存在内存中，因此无需触碰真实描述符即可在任何环境运行。每个 future 都由
//! 下面的小循环驱动，不需要执行器 crate。

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// 交给写入器的碎块大小，均非扇区对齐。
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// 示例写入的目录。
const DIR: &str = "/demo";

/// 在循环步骤之间轮询 `fut`，驱动其直至完成。
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // 在后端声明支持之前，模拟后端会拒绝非缓冲打开。
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // 任意长度的碎块，被流式拼接成整扇区。
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // 把最后一个扇区的零填充裁回到逻辑长度。
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // 一次经一个池块读回，正好得到那些字节。
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## 接口

### 打开

`OpenOpt` 的每个方法消费并返回构建器，`open` 借用构建器完成打开。`direct(true)` 要求后端原生开启非缓冲传输；设备无法满足时打开直接失败，而不是悄悄退回页缓存，调用方的降级分支因此总是可达。

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` 取出底层的 `hio_trait::OpenOpt`，`driver` 取出绑定的驱动。

### 定点传输与存储治理

`File::read_at` 与 `write_at` 各发起一次传输，返回实际字节数与缓冲。`read_exact_at` 与 `write_all_at` 在内部循环，每次只把尚未处理的一段交给同一缓冲的视图，全程不复制字节。`readv_at` 与 `writev_at` 要求驱动实现 `FsExtDriver`，接受分散聚集缓冲且以 `&self` 调用；`read_to_end(off, prealloc_max)` 从指定偏移读到文件末尾。

`sync_data`、`sync_barrier`、`sync_all` 对应三档持久化；`set_len` 截断或扩展，`allocate` 预留空间而不延长文件，`advise` 提示访问模式，`stat` 读取元数据，`close` 消费句柄并等待释放；析构则经 `file_drop` 同步归还，两条轨道都不泄漏描述符。

`File::open` 以只读方式打开，`File::create` 写入并截断，`File::from_raw` 接管后端已经打开的句柄。

### I/O 调度

`IoSched` 按 `IoClass` 与 `IoOpKind` 限制在途字节，超过预算的请求先挂起，待已完成的 I/O 归还额度后再放行。

- `new(max_inflight_cost)` 与 `with_default` 创建调度器，`DEFAULT_MAX_INFLIGHT_COST` 为 4 MiB。
- `acquire` 返回 `IoPermitFut`，等待到 `IoPermit` 后即可发起操作。
- `read_at`、`write_at`、`readv_at`、`writev_at` 在许可内执行对应的定点传输，四者都只接收 `&File<D>`，同一句柄上不同偏移的读写可并发；`readv_at`、`writev_at` 还要求 `FsExtDriver`。
- `set_share`、`share`、`set_class_cfg` 调整各 I/O 类别的份额与成本参数。

### 扩展操作

启用 `ext` 后，`hio_fs::ext` 提供 `birthtime_ns`、`ino`、`try_lock_range`、`unlock_range`、`read_link`、`symlink`、`hard_link`、`set_time` 与 `unsafe fn from_raw`。区间锁和链接操作要求 `FsExtDriver`。

启用 `watch` 后，`FileWatch::open` 接收驱动、路径与 `WatchFilter`，`next` 把目录事件写入调用方提供的 `Vec<DirEvent>`，`close` 释放监视。

### 扇区写入

`DirectBufWriter::new` 使用 4KB 扇区，`with_sector` 接受任何不小于 4KB 的 2 的幂，非法值返回 `FsError::InvalidSectorSize`。

`write` 接受任意长度切片，写满整扇区即落盘；`flush` 补齐最后一块，之后仍可继续写入；`close` 补齐、按需截断到写入长度并关闭。写入失败时该扇区仍暂存在内部，下一次 `write` 或 `flush` 会先重试，调用方不必重新提交。

`flush_mode` 选择补齐方式：`FlushMode::ZeroPad` 只做零填充，`FlushMode::ReadModifyWrite` 先读回原扇区，保住逻辑末尾之后的已存字节。`sync_on_flush` 让每次落盘都走到设备写缓存。`exact_len` 让文件长度等于逻辑写入长度，只在零填充下生效——读-改-写本就是为了保留扇区尾部。

### 池化流式读写

`FileBufReader::new` 使用 64KB 块，`with_class` 指定 `SizeClass`。`fill_buf` 借出当前窗口，`consume` 归还前缀，`read` 与 `read_exact` 直接复制进调用方切片。窗口读空即刻归还缓冲；`release_idle` 把尚未读空的窗口也还给缓冲池，并把文件偏移回退到未读字节，下次读取会重新取到它们。

`FileBufWriter::new` 与 `with_class` 用法相同。`write_all` 把字节暂存进池块，写满即提交；`flush` 提交剩余字节并归还缓冲。短读从停下的偏移续读，`Interrupted` 在内部重试，缓冲块不会因此重新借取。

非缓冲文件请配 `DirectBufWriter`：池化写者在 `flush` 时可能只提交不足一个扇区的长度。

### 零拷贝传文件

`send_file` 接受 `AsDriverFile` 与 `AsDriverSock`，校验两者同属一个驱动后循环发起内核传输，直到请求长度送达或遇到文件末尾，返回实际传输字节数。

`send_file_fallback` 面向只有 `AsyncWriteRent` 的传输：按 64KB 从缓冲池借块，读出即写出，块在每次提交后归还。每次读取的可写范围会收窄到请求区间，驱动不会读进区间之外。

### 自由操作

`read` 读入整个文件，`write` 覆盖整个文件，`metadata` 读路径元数据，`create_dir`、`create_dir_all`、`remove_file`、`remove_dir`、`rename`、`sync_dir` 与 `read_dir` 对应同名目录操作，`list_file_li` 只返回目录下常规文件的名字。

## 性能评测明细

${ ./bench/detail.md }
