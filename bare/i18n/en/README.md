# hio_bare

The bare-metal and unikernel backends for hio. It replaces OS calls with a `BarePlatHook` provided by board-level code: a monotonic clock, `wfi` long-sleep and IPI, and two completion rings for block devices and NICs. Domain capabilities—volume enumeration, mount watching, shared memory, task isolation, console, and signals—are wired in through pluggable domain hooks, so all devices need not be crammed into a single interface.

The driver depends only on `core` and `alloc` and compiles directly on `target_os = "none"`. Submission is still owned by the loop thread: at runtime it pulls descriptors from the submit queues and programs the devices; on completion the device writes back a `BareDoneItem` into the hook's completion ring. The hook performs only allocation-free, non-blocking-lock interrupt-side operations. Domain hooks run synchronously on the owner core, may briefly hold board-level locks, but must not block or sleep.

## Core Features

- Two submit rings and two completion rings: block-device and network requests are queued separately; board-level code pulls descriptors per queue, and the interrupt side completes per slot key.
- On-demand slot-table growth: no slots are reserved at driver start; capacity grows page-by-page on first write up to the `sq_cap` ceiling, and slot addresses remain stable for the entire descriptor lifetime.
- Generation-number anti-reuse: the generation is incremented when a slot is freed; late completions after task cancellation are counted as stale because of a generation mismatch, so they never hit a reused slot.
- Lossless wakeup: the wakeup generation and completion count are packed into a single `AtomicU64`; a single CAS claims the notification and advances the generation. Validation happens within the same critical section before sleeping, and long waits use `wfi` plus IPI.
- Orthogonal features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, and `signal` are each independent; all are off by default and can be combined in any configuration to compile for `aarch64-unknown-none` and `x86_64-unknown-none`.
- Pluggable domain hooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` are mounted via `BareDriver::set_*_hook`; when a hook is missing, the corresponding capability returns `Unsupported`, and `cap()` also disables that capability accordingly.
- Handle-ownership validation: mount-watch and signal-watch handles carry an owner identifier; passing one to another driver returns `InvalidInput`, preventing accidental operations on unrelated slots.
- No stdlib dependency: driver-internal error types hand-roll a `Display` implementation and are converted to `hio_trait::IoError`, preserving the device's original status codes; domain hooks return `IoResult` directly, and the public interface does not expose internal error enums.

## Feature gating

| Feature name | Also enables | Newly added capabilities |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Default empty | None | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver`, and `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | None | `ShmDriver`, `BareShmRegion`, `BareShmHook`, and alignment constants |
| `proc` | None | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` is only pulled in by slices that need a reclaimable slot table; `shm` and `proc` are handled entirely by domain hooks and do not pull in this dependency.

## File Layout

| File                    | Contents                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`            | Module exports and public API.                                      |
| `src/hook.rs`           | `BarePlatHook`, `BareDoneItem`, and the portable `BareNullHook`.   |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, descriptor queues, and an on-demand growing slot table. |
| `src/future.rs`         | Completion-waiting operation tasks: state, fixed-length results, read buffers, and write buffers. |
| `src/error.rs`          | Internal error classification and completion-status decoding.      |
| `src/event_queue.rs`    | Event queue shared by mount, directory, and console.               |
| `src/op.rs`             | Descriptor opcodes, option bits, and completion flag bits.         |
| `src/fs.rs`             | `FsDriver` implementation and `BareFile`.                          |
| `src/fs_bulk.rs`        | `FsBulkDirDriver` implementation: bulk directory and volume info.  |
| `src/net.rs`            | `NetDriver` implementation, `BareSock`, `BareUnboundSock`, and `BareBufPool`. |
| `src/watch.rs`          | `WatchDriver` implementation, `BareDirWatch`, and directory event queue. |
| `src/mount.rs`          | `MountWatchDriver` implementation, `BareMountWatch`, and hot-swap event queue. |
| `src/shm.rs`            | `ShmDriver` implementation and `BareShmRegion`.                    |
| `src/proc.rs`           | `ProcSpawnDriver` implementation and exit-status query.            |
| `src/tty.rs`            | `TtyDriver` implementation, `BareRawGuard`, and console event queue. |
| `src/signal.rs`         | `SignalDriver` implementation, `BareSignal`, and interrupt-bitmap delivery. |
| `tests/bare_sim.rs`     | Deterministic simulation: completion injection, inter-core interrupts, timeouts, and cancellation. |
| `tests/bare_ext_sim.rs` | Domain-hook simulation: volume enumeration, mounts, shared pages, tasks, console, and signals. |

## Usage and API

Board-level code implements the hook first, then hands the driver to the loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Board-level hook skeleton: each method reads or drives the corresponding hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Read the board timer
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Re-validate the wake generation, then wfi or hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Trigger an inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move pending block completions into out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move pending network completions into out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // The loop thread first flushes staged descriptors, programs the devices with them, then waits for completions or a cross-core wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Program the block device with item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepts an `Arc<dyn BarePlatHook>`; board-level code can retain a handle to the same hook for interrupt injection while the loop thread keeps an `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: creates the driver and wake handle from a `DriverCfg`; logical processors default to zero.
- `with_shared_hook`: creates the driver with a shared hook, allowing the board-level side to retain an interrupt entry point.
- `now_ns`: reads the board-level monotonic clock, satisfying `Clock` as well.
- `flush_submit`: moves staged descriptors into the accessible submit queue; when `submit_all` is false, at most 32 are moved per call.
- `drain_blk_submit_li` / `drain_net_submit_li`: pulls descriptors out by device category and returns the number written.
- `submit_wait`: submit first, then drain the two completion rings; if no completions are available, enter `wfi` on a per-timeout basis, and return zero if woken by an IPI.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: counts of in-flight slots, stale completions, orphans released by completion after cancellation, staged descriptors, and descriptors pending pickup.
- `local_wake`: returns the `BareWake` pointing at this loop.
- `BareQueue` distinguishes block-device and network submission queues; `slot_leak_cnt` reports slots not yet returned when the driver is dropped, for board-level tests to check for leaks.

### Platform and Topology

- `BarePlatform<H>` implements `Platform`: `probe_topo` returns a single-core `BareTopo`, and `new_driver` constructs the hook with `H::default()`; boards that need runtime parameters use `BareDriver::new_on` directly.
- `BareTopo::new` (and `Default`) constructs a single-core homogeneous performance topology; `with_cpu_li` accepts the board's own processor table; `pin_current` records the current core, and `pin_verify` verifies the record.
- `BareWake` implements `RemoteWake`: `wake` increments the wakeup generation and fires an IPI; `wake_from_core` sets only the pending flag when the source core is the owner core, without firing an interrupt.

### Filesystem

When `fs` is enabled, `FsDriver` is implemented; the handle type is `BareFile` and `Cap::direct_io` is true.

- Open, read, write, sync, set-length, preallocate, access-hint, and close all go through the block submit queue; buffers and paths are held by the task until completion.
- `file_stat` and `fs_stat` copy the device-written-back `FileStat` out of the slot result buffer; the result buffer is fixed at 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, and `fs_sync_dir` write back status only.
- `fs_read_dir` returns `Unsupported`: directory entries carry variable-length filenames that the fixed-length descriptor ABI cannot express, so the board needs its own record format.

### Network

When `net` is enabled, `NetDriver` is implemented.

- `sock_open` allocates a socket number and enqueues a control descriptor on the network submit queue; option bits are defined in the `op` module. `sock_adopt` converts an unbound handle into a loop-owned `BareSock`.
- `buf_pool_new` returns a `BareBufPool`, recording the chunk count and bytes-per-chunk; it rejects when either value is zero. `ManagedBuf` is a `Vec<u8>`.
- `sock_close` goes through the network completion ring; the handle is returned after completion.

### Watch

When `watch` is enabled, `WatchDriver` is implemented.

- `dir_watch_open` stores the path and filter bits, rejecting an empty filter; the board calls `inject_dir_event` on the loop thread after detecting a directory change, and the driver latches the event and wakes the corresponding task.
- Dropping a watch handle clears its own events and waiters; even without an explicit `dir_watch_close`, nothing is left behind.
- `dir_watch_next` drains all events for the given watch in a single call; the same watch can be awaited by multiple tasks concurrently, each wait is registered independently, and cancellation removes only its own entry without leaving residual events.
- `dir_watch_close` is idempotent; events after close are discarded, and subsequent waits return `Closed`.
- `proc_wait_exit` and `raw_fd_wait` go through the network completion ring, decoding the exit status and readiness flag respectively; the raw descriptor watch handle is `BareRawHandle`. When a child process exits, the board posts a `PROC_WAIT` completion to the network ring; there is no synchronous polling branch.

### Domain Hooks

Domain hooks are all stored in the driver as `&'static dyn`, and installed with `set_*_hook`. An uninstalled hook makes the corresponding call return `Unsupported`, and `IoDriver::cap()` clears the corresponding bit; the `CAP` constant still reflects compile-time features. `BareNullHook` is an all-empty implementation of the platform hook, for tests and board bring-up before hardware is connected.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` and `volume_info` power `FsBulkDirDriver`; `mount_list` provides the initial snapshot for mount watching. Directory records are produced directly by the board-level read-only volume layer, not through block descriptors.
- `MountWatchDriver` (`watch`): `mount_watch_open` seeds the snapshot via a hook on first open; the board reports hot-plug events through `inject_mount_event`, and the driver updates the snapshot and wakes all waiting tasks — the same watch supports multiple concurrent waiters. When a single watch's backlog exceeds 8 events, they are folded into a single `Overflow`, and the caller should re-read `mount_list`. The handle carries an owner identifier; passing it to another driver returns `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returns a directly mapped base address and a physical handle from the reserved physical page pool; the driver validates alignment and length, and `BareShmRegion` returns the quota via `shm_free` when dropped. The default alignment is 4 KiB (`BARE_SHM_ALIGN`), and `shm_create_aligned` supports up to 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` takes over an already transferred region via `shm_adopt`, returning `Unsupported` by default.
- `BareProcHook` (`proc`): `spawn` returns the pid and standard stream pipe handles, `signal` posts `ProcSignal`; when a child process exits, the board posts a `PROC_WAIT` completion to the network ring, and `proc_wait_exit` decodes `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` returns `TtyInfo`; `set_raw` returns the raw state prior to the switch. `BareRawGuard` precisely restores that state on destruction and is safe to nest. The board reports key presses, abort keys, or window-resize events through `inject_tty_event`; `tty_next_event` wakes all waiting tasks — the same console supports multiple concurrent waiters. The per-call event cap is `BARE_TTY_EVENT_MAX`, and event types are `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): The interrupt handler only sets bits in an atomic bitmap; `take_pending` drains on the loop core. The driver latches each signal onto the listener that requested it and wakes the task; repeated signals are coalesced. `inject_signal` lets the loop thread deliver a signal directly. Listener handles also enforce ownership; foreign handles return `InvalidInput`.

## Descriptor ABI

`BareSubmitItem` is a `#[repr(C)]` 12-field descriptor (including an explicit `_pad` padding field); a `slot_key` of zero means control-only with no completion to reclaim. The `op` module defines stable opcodes:

- Filesystem ops 1 through 16, network ops 32 and 33, watch ops 48 and 49.
- `flag` carries open options, sync level, access hint, or readiness direction; `handle` is a file, socket, watch, or process handle; `off` and `arg0`/`arg1` carry an offset and additional scalars; `addr` and `len` describe the input, while `out_addr` and `out_len` describe fixed-length output.

`BareDoneItem` is a `#[repr(C)]` 16-byte record: `slot_key` points back to the slot, `res` is a byte count, handle, or negative status, and `flag` is a readiness or exit flag. Negative statuses map to `IoError` with the raw code preserved.
