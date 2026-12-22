# hio_fsblock

A blocking file engine shared by hio readiness-based backendsbin and reused by Linux `epoll` and macOS `kqueue`: a lazily started single-worker-thread disk pool, file handles that are cancellation-safe across threads, and generic implementations of `FsDriver` and `FsExtDriver`.

Readiness loops cannot directly drive regular files, so all potentially blocking calls are handed off to the disk pool's worker thread. With the engine centralized in one place, the two backends retain only their event loops and readiness tablesbin and no longer each carry a copy of the filesystem code.

## Core Features

- Lazy-start disk pool: `FsPool` creates its single worker thread only on the first file operation; pure network loops occupy no disk threads or ring memory.
- Drain hook: `FsPool` implements `hio_trait::AuxDrain` (re-exported by `hio_posix::aux`), and the readiness loop drains completions before going to sleep.
- Single-cache-line ring slots: the core and worker thread hand off tasks through two 128 B-aligned single-producer/single-consumer rings, and `FsOp`, `SubJob`, and `DoneJob` are all confined to a single cache line.
- Cancellation-safe handles: `BlockFile` shares descriptors via `Rc<OwnedFd>`; when a future is dropped, in-flight operations still pin the descriptor, and only the last owner actually closes it.
- Buffers stay on their owning core: torn-down buffers are rebuilt and released by the [hio_slab](https://docs.rs/hio_slab) restoration guard on completion or cancellation; abandoned loads park beside their slot and always destruct on the core that created them.
- Unified file contract: `FsBlockHost` abstracts the backend loop and disk pool; the `op` module generically implements open/read/write/sync/alloc/advise/stat, directory operations, scatter/gather reads and writes, byte-range locks, and link operations.
- Append-write semantics: scatter/gather writes on append handles go through `writev`; `O_APPEND` is not discarded on XNU because of `pwritev`, and the offset argument does not overwrite existing content.
- Platform differences are localized: Linux and Darwin differences such as `sync`, `alloc`, `advise`, and `O_DIRECT`/`F_NOCACHE` remain in `cfg` branches within `hio_posix`; this crate handles only scheduling and handle lifetimes.

## Feature Gates

| Feature name | Also enables | Added capability |
| ---------- | -------- | -------------------------------------------------------------- |
| Default empty feature | None       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Non-Unix targets compile no modules, but the crate still builds normally, which facilitates whole-workspace slice checks.

## File Layout

- `src/lib.rs`: module organization and platform gating.
- `src/pool.rs`: lazily started disk pool, two SPSC rings, submission, cancellation, reclamation, and worker thread.
- `src/file.rs`: `BlockFile` handles that share descriptors across cancellation.
- `src/op/`: `FsBlockHost`, the generic `FsDriver`/`FsExtDriver` operations in `file.rs` / `dir.rs`, and `impl_fsblock_file!`, `fs_driver_impl!`, and `fs_ext_driver_impl!` in `macros.rs`.

## Usage and Interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal wake handle: used by the disk pool to wake its owning event loop after an operation completes.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Construction starts the worker thread; subsequent file operations are all submitted to the two SPSC rings.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk Pool

`FsPool::start` launches the single worker thread; `submit` and `submit_batch` return a `FsFuture`—dropping the future cancels it. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt`, and `worker_qos` expose runtime state, and `reclaim_idle` reclaims idle slots.

### File Handles

`BlockFile::from_owned_fd` wraps a descriptor; with `cloned_fd`, in-flight operations each hold an `Rc<OwnedFd>`; `detach_fd` detaches the descriptor before closing; `belongs_to` determines whether the handle belongs to the current driver.

### Driver Operations

`FsBlockHost` abstracts the backend loop and disk pool; generic functions in `hio_fsblock::op`, such as `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, and `fs_read_dir`, submit requests to the pool and hand back complete `FsDriver`/`FsExtDriver` implementations. `run_fd_blocking` lets a closure run on a worker thread while holding an `Rc<OwnedFd>`, and `file_target` verifies handle ownership before retrieving the descriptor.

Operations that return `()` or `bool` go through `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` are their descriptor counterparts): the result is returned with the completion entry, and no separate result slot is allocated.

Scatter/gather I/O decomposes buffers directly into pooled segment tables whose layout matches the kernel `iovec`; vectors exceeding a row's content size no longer require intermediate slice tables.
