# hio_fs

hio's async filesystem layer.

With a single open, a pair of positional transfers, and a set of free functions, it covers every requirement a storage engine places on disk: read/write at offset, three-tier persistence, space reservation, cache hints, directory creation, rename, and listing.

The entire interface carries no OS-specific conditional compilation; the same call site can drive an in-memory simulation as well as kqueue, io_uring, and IOCP backends.

Open options are bound to a specific driver and return a `File` directly. `File` implements the positional-rental trait, so generic helpers need not name a concrete driver type.

`DirectBufWriter` assembles arbitrary-length small slices into full sectors and writes to files opened in unbuffered mode. `FileBufReader` and `FileBufWriter` each borrow a single block from the buffer pool at a time; a paused handle no longer holds onto its buffer.

`send_file` initiates a kernel transfer only when the file and socket share the same driver; `send_file_fallback` provides pooled relay for backends without sendfile.

Every path parameter owns an independent lifetime. A short-lived local path can be handed directly to any operation without extending the driver's borrow.

Enabled by default, `std` provides convenient APIs for `Path`/`OsString` and conversion to and from `std::io::Error`; when disabled, the crate is built with `no_std + alloc`, and paths are passed via `PathArg`. `ext` enables extended metadata, range locking, scatter-gather I/O, and link operations, while `watch` enables `FileWatch`; both require `std`.

## Performance Evaluation

${ ./bench.md }

## Core Features

- Driver as context: `OpenOpt::new(driver)` remembers the driver, and `open` returns a `File` directly. `File` implements `AsyncReadAtRent`, `AsyncWriteAtRent`, and `AsDriverFile` simultaneously; offset-based reads do not advance a cursor, so multiple readers can share the same handle.
- Three-tier sync: `sync_data` flushes data only, `sync_barrier` persists data and metadata together, and `sync_all` goes past the device write cache (i.e. `F_FULLFSYNC` on macOS).
- Automatic sector assembly: `DirectBufWriter` holds a sector-aligned buffer internally; a full sector is flushed immediately. On `flush`, the final partial block is padded according to `FlushMode`—either zero-filled, or the original sector is read back to preserve its tail bytes. No heap allocation on the hot path.
- Pooled streaming I/O: `FileBufReader` and `FileBufWriter` borrow blocks from [BufPool](https://docs.rs/hio_buf) on demand, return them once drained, and idle handles consume no memory.
- Zero-copy with no cross-dependencies: `send_file` constrains only `SendFileDriver`, `AsDriverFile`, and `AsDriverSock`; it first verifies that the file and socket come from the same driver, then delegates to the backend to trigger `sendfile`, `SPLICE`, or `TransmitFile`. This crate therefore depends on no network-protocol crate.
- Handle linear ownership: `close` consumes the handle and waits for the driver's async close; the destructor releases the handle synchronously on the calling thread via `file_drop`, with zero allocation and no dependency on an executor.

## File Layout

- `src/error.rs`: `FsError` variants `Io`, `InvalidSectorSize`, and `DriverMismatch`; the `Result` alias and conversion to `std::io::Error`.
- `src/opt.rs`: the `OpenOpt` chainable builder, covering read/write, create, exclusive-create, truncate, append, direct-write, no-cache, and permission bits.
- `src/file.rs`: `File` open, positioned I/O, fill reads (including `read_to_end_with_stat`, which retrieves metadata and full content in a single call) and drain writes, sync, truncate, reserve, hint, metadata, and close.
- `src/op.rs`: free functions for whole-file read/write and directory management, taking a driver and a path.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut`, and `DEFAULT_MAX_INFLIGHT_COST`, which limit in-flight bytes by I/O class.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader`, and `FileBufWriter`, with shared interrupt-retry and staging loops.
- `src/ext.rs`: Extended operations available with the `ext` feature, including timestamps, inodes, range locking, and hard and symbolic links.
- `src/watch.rs`: `FileWatch`, available with the `watch` feature, narrows directory monitoring to a single filename.
- `src/send_file.rs`: `send_file` and `send_file_fallback`.
- `examples/fs_direct.rs`: a complete demo that writes odd-length fragments unbuffered and then reads them back through a pooled reader for verification.

## Usage and Interface

The following fully runnable example corresponds to `examples/fs_direct.rs`:

```rust
//! Write odd-length fragments to an unbuffered file via a sector-aligned writer, then read them back through a pooled reader.
//!
//! The simulated backend keeps the entire example in memory, so it runs in any environment without touching real file descriptors. Each future is
//! driven by the small polling loop below—no executor crate required.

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

/// Fragment sizes handed to the writer, none sector-aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Poll `fut` between loop steps, driving it to completion.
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
  // Before the backend declares support, the simulated backend rejects unbuffered opens.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragments of arbitrary length, streamed and concatenated into full sectors.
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
  // Trim the zero-padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Read it all back in a single pool block, yielding exactly those bytes.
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

## API

### Opening

Every method on `OpenOpt` consumes and returns the builder; `open` borrows the builder to complete the open. `direct(true)` requires the backend to natively enable unbuffered transfer; if the device cannot satisfy it, the open fails outright rather than silently falling back to the page cache, making the caller's degradation branch always reachable.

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

`raw_opt` extracts the underlying `hio_trait::OpenOpt`, and `driver` extracts the bound driver.

### Positional Transfers and Storage Governance

Each `File::read_at` and `write_at` call initiates a single transfer and returns the actual number of bytes and the buffer. `read_exact_at` and `write_all_at` loop internally, passing only the remaining unprocessed portion through a view of the same buffer on each iteration, without copying any bytes. `readv_at` and `writev_at` require the driver to implement `FsExtDriver`, accept scatter-gather buffers, and are called with `&self`; `read_to_end(off, prealloc_max)` reads from the specified offset to the end of the file.

`sync_data`, `sync_barrier`, and `sync_all` map to three persistence tiers; `set_len` truncates or extends, `allocate` reserves space without extending the file length, `advise` hints at the access pattern, `stat` reads metadata, and `close` consumes the handle and waits for release; the destructor returns it synchronously via `file_drop`—neither path leaks a descriptor.

`File::open` opens read-only; `File::create` opens for writing with truncation; `File::from_raw` takes over an already-open handle from the backend.

### I/O Scheduling

`IoSched` limits in-flight bytes by `IoClass` and `IoOpKind`. Requests that exceed the budget are suspended until completed I/O returns quota, after which they are allowed to proceed.

- `new(max_inflight_cost)` and `with_default` create a scheduler; `DEFAULT_MAX_INFLIGHT_COST` is 4 MiB.
- `acquire` returns an `IoPermitFut`; once it resolves to an `IoPermit`, the operation can begin.
- `read_at`, `write_at`, `readv_at`, and `writev_at` perform the corresponding fixed-position transfers within the allowed scope. All four accept only `&File<D>`, and reads/writes at different offsets on the same handle can be concurrent. `readv_at` and `writev_at` also require `FsExtDriver`.
- `set_share`, `share`, and `set_class_cfg` adjust the shares and cost parameters for each I/O class.

### Extended Operations

With `ext` enabled, `hio_fs::ext` provides `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time`, and `unsafe fn from_raw`. Range locking and link operations require `FsExtDriver`.

With `watch` enabled, `FileWatch::open` takes a driver, a path, and a `WatchFilter`; `next` writes directory events into the caller-provided `Vec<DirEvent>`, and `close` releases the watch.

### Sector Writing

`DirectBufWriter::new` uses 4 KB sectors; `with_sector` accepts any power-of-two value no smaller than 4 KB, and an illegal value returns `FsError::InvalidSectorSize`.

`write` accepts slices of any length; a full sector is flushed immediately. `flush` pads the final partial block, and writing can continue afterwards. `close` pads, truncates to the written length if needed, and closes. On a write failure the sector is still staged internally; the next `write` or `flush` retries it first, so the caller need not resubmit.

`flush_mode` selects the padding strategy: `FlushMode::ZeroPad` zero-fills only, while `FlushMode::ReadModifyWrite` reads back the original sector first, preserving bytes beyond the logical end. `sync_on_flush` makes every flush reach the device write cache. `exact_len` makes the file length equal to the logical written length; it is effective only with zero-padding—read-modify-write is meant to preserve the sector tail.

### Pooled Streaming I/O

`FileBufReader::new` uses 64 KB blocks; `with_class` specifies the `SizeClass`. `fill_buf` borrows the current window, `consume` returns the consumed prefix, and `read` / `read_exact` copy directly into the caller's slice. A fully drained window is returned to the pool immediately; `release_idle` also returns a not-yet-drained window to the pool and rewinds the file offset to the unread bytes, which will be picked up on the next read.

`FileBufWriter::new` and `with_class` work the same way. `write_all` stages bytes into a pooled block and commits when full; `flush` commits the remaining bytes and returns the buffer. A short read resumes from the stalled offset; `Interrupted` is retried internally, and the buffer block is not re-borrowed as a result.

Pair unbuffered files with `DirectBufWriter`: a pooled writer may commit a length shorter than one sector on `flush`.

### Zero-Copy File Transfer

`send_file` takes an `AsDriverFile` and an `AsDriverSock`; after verifying both belong to the same driver, it loops issuing kernel transfers until the requested length is delivered or EOF is reached, returning the number of bytes actually transferred.

`send_file_fallback` targets transfers that expose only `AsyncWriteRent`: it borrows 64 KB blocks from the buffer pool, writes each block as it is read, and returns the block after every commit. The writable range of each read is narrowed to the requested interval, so the driver never reads past it.

### Free Functions

`read` reads an entire file; `write` overwrites an entire file; `metadata` reads path metadata; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, and `read_dir` are the corresponding directory operations; `list_file_li` returns only the names of regular files under a directory.

## Performance Benchmark Details

${ ./bench/detail.md }
