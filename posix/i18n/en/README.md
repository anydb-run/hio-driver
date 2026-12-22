# hio_posix

The shared POSIX foundation of the hio runtime, housing the plain Unix capabilities shared by the Linux and macOS backends: syscall retry, socket addresses and options, Unix domain sockets, filesystem calls, and signal mapping. Linux-specific topology probing, the signal engine, batch directory scanning, process spawning, and file watching are provided by [hio_linux_sys](https://docs.rs/hio_linux_sys); the portable portions of shared-memory mapping and child-process environment encoding live here. The blocking file pool and the generic file contract are provided by [hio_fsblock](https://docs.rs/hio_fsblock).

The two system backends differ in their readiness loops, but the underlying syscalls are nearly identical. Keeping this code in one place means each backend retains only its own completion mechanism, and kernel-adaptation differences are expressed centrally through `cfg` branches.

## Core Features

- One-time socket address encoding: `SockAddrBuf` supports both Linux fixed-length addresses and Darwin's `sin_len` prefix, shared across bind, connect, accept, and name lookup.
- Eliminate duplicated Unix domain socket code: `SockAddrUn`, `bind_fd`, and `reclaim_stale` now uniformly handle file paths, the Linux abstract namespace, and stale-socket detection.
- Unified signal mapping: the conversion between POSIX signal numbers and `SignalKind` is maintained in a single place. Linux's `sigaction` handler, wakeup-descriptor slots, and process-level registry are carried by hio_linux_sys; macOS `kqueue` retains its own installation and propagation mechanism.
- Portable shared memory: `PosixShm` unifies `MAP_SHARED` mapping, backing-object length validation, descriptor adoption, and release; the creation method is still provided by each backend.
- Child-process foundation: `encode_env_pair` / `build_envp` complete environment encoding before fork or `posix_spawn`; `proc_kill` delivers standard signals uniformly.
- Weak hook registry: `AuxList` stores weak hooks in [`WeakHookList`](https://docs.rs/hio_slab) from `hio_slab`; each round promotes surviving hooks to `Rc` for the caller; callbacks run after the borrow ends and may re-enter the loop; dead hooks are pruned in the same drain.

## Feature Gates

- Default (empty) feature: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, integer socket options, `configure_fd`, `apply_sock_cfg`, `iov_dst`; keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limits, and auxiliary-data helpers for `net_ext`
- `tcp` (also enables `net`): `connect_in_progress` / `take_sock_error` (shared with `uds`)
- `udp` (enables `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; on Linux additionally `UdpAux`, `set_gro`, and `GSO_OFF` / `GSO_STUCK` states
- `uds` (also enables `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` for `uds_pass` (`MAX_PASS_FD` limit defined in the `hio_trait` contract) and `SCM_RIGHTS` control-message encoding, decoding, and validation helpers; `extract_pass_fd_into` appends directly to the caller's descriptor list, no temporary `Vec` required
- `fs`: POSIX open / sync / fallocate / fadvise / range-lock / link helpers
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Non-Unix targets compile no modules; the crate still builds cleanly, facilitating workspace-wide slice checks.

## File Layout

- `src/lib.rs`: Module organization and feature gating.
- `src/err.rs`: Error capture, signal-interruption retry, and invalid-argument construction.
- `src/aux.rs`: auxiliary completion hook registry `AuxList` (backed by `hio_slab::WeakHookList`) and wakeup-list reclamation.
- `src/guard.rs`: raw file descriptor helpers `check_raw_fd` and `set_cloexec`.
- `src/net.rs`: Socket address, name lookup, integer options, configuration application and I/O size classification.
- `src/net_ext.rs`: Keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limits and auxiliary data decoding.
- `src/udp.rs`: GSO/GRO probe state `UdpAux` and `set_gro` for Linux datagrams.
- `src/uds.rs`: Unix domain socket addresses, open, bind, and stale file reclamation.
- `src/uds_pass.rs`: `SCM_RIGHTS` descriptor passing, `CmsgPassBuf` control buffer, validation, and control-message codec helpers.
- `src/fs.rs`: POSIX file and directory syscall helpers.
- `src/signal.rs`: Mapping between POSIX signal numbers and signal kinds, shared across backends and hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapping and shared-memory descriptor adoption.
- `src/proc.rs`: Child-process environment encoding and signal delivery.
- `src/tty.rs`: Terminal information lookup and raw-mode guard.

## Usage and Interfaces

The following example requires the `net` feature to be enabled:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encode IPv4 and IPv6 addresses in one pass; bind, connect, and accept share the same buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Retry when a syscall is interrupted by a signal; return other errors as-is.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Reject closed descriptors to avoid handing -1 to the kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket Addresses

`SockAddrBuf` accommodates both Linux fixed-length addresses and Darwin's `sin_len` prefix; `from_addr`, `as_ptr`, `addr_len`, and `to_addr` cover bind, connect, accept, and name lookup.

### Socket Tuning

The `net` module provides basic functions for address encoding and integer options; `net_ext` builds on it to implement keepalive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` and `sock_peer`. `apply_sock_cfg` applies `SockCfg` to a file descriptor; `connect_in_progress` and `take_sock_error` handle async connection establishment. With `udp` enabled, `set_sock_tos` / `set_sock_ttl` additionally write IPv4 or IPv6 fields based on the address family.

### Datagram Offload

`UdpAux` caches the `UDP_SEGMENT` probe state for each Linux datagram socket: `GSO_OFF` means the kernel rejected or disabled it; `GSO_STUCK` means the neutral reset failed and the kernel will segment at the probed length from then on. Both states are treated as disabled; `gso_max_seg` returns 1 and `GSO_PROBE_SEG` respectively. `set_gro` toggles receive-side coalescing; when the kernel does not implement the option, the original behavior is preserved.

### Syscall Retry

`retry_eintr` re-executes the closure when `EINTR` is returned; `retry_eintr_size` handles syscalls returning `isize`. Other errors are returned immediately as `IoError`; `interrupted` and `would_block` distinguish retry from readiness.

### File Descriptor Helpers

`check_raw_fd` rejects already-closed descriptors before they are handed to the kernel; `set_cloexec` marks descriptors as close-on-exec.

### Descriptor Passing

`uds_pass` module encapsulates `SCM_RIGHTS` descriptor passing: `CmsgPassBuf` provides a word-aligned control buffer; a single message carries at most `MAX_PASS_FD` descriptors per the contract. `validate_send_pass` and `validate_recv_pass` validate payload length, handle list, and receive capacity before entering the system call; `fill_pass_cmsg` writes the `SCM_RIGHTS` message into `CmsgPassBuf` without a second bounds check. `extract_pass_fd_li` extracts descriptors and marks `FD_CLOEXEC` on non-Linux platforms; on `MSG_CTRUNC` truncation or async cancellation (`close_pass_fd_li`), installed descriptors are closed in O(1) space with zero heap allocation.

### Weak Hook Registry

`AuxList` registers drain hooks via `Weak<dyn AuxDrain>`; `register` adds a hook, `take_live` upgrades live hooks, `give_back` returns them, `reclaim_idle` prunes dead entries by capacity, `has_idle_capacity` lets the event loop decide whether a drain is needed, and `wake_li` runs callbacks after the borrow ends.
