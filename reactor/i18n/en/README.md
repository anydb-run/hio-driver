# hio_reactor

The shared socket engine for hio readiness backends, reused by Linux `epoll` and macOS `kqueue`: per-core readiness cache, generational readiness table, all stream / datagram / Unix domain operations, and managed buffer pool return hooks.

Readiness waiting, `EAGAIN` retry, batch metadata decoding, and buffer leasing logic are exactly the same in both backends; the differences lie only in registration calls and a few policy constants. With the engine centralized in one place, the backends retain only the event loop, public handle types, and platform system calls.

## Key Features

- Per-core readiness cache: each socket carries cached readiness bits and a waker; the hot path reads the handle directly, neither borrowing the driver nor doing a table lookup; the loop keeps only weak slots to map kernel events back to handles.
- Per-segment generation-ready table: slots are allocated in segments of `READY_PER_SEG`, generations increment and wrap around to prevent stale events from hitting reused slots; free segments at the tail are truncated in the reclamation round, empty middle segments are reused in place, and the active loop is not woken by the reclamation timer.
- Static monomorphization integration: `ReactorHost` describes only registration, write-readiness arming, reclamation hooks, and platform policy; shared types such as `Sock<H>` and `SockReadyTable` are monomorphized for each backend at compile time, with no dynamic dispatch.
- Unified protocol implementation: streams, datagrams, Unix domains, extended options, and `SCM_RIGHTS` descriptor passing are each written only once; backends need only reference the `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, and `net_driver_impl!` macros, with contract forwarding generated at compile time.
- Platform divergence encapsulated: Linux's on-demand write readiness, `MSG_NOSIGNAL`, and `MSG_CMSG_CLOEXEC`, alongside Darwin's persistent dual filters, `SO_NOSIGPIPE`, and `recvmsg_x` / `sendmsg_x` / `writev`, are all consolidated into `ReactorHost` constants and `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hooks; `SendFileHost` declares only the per-transfer limit and a single kernel call.
- Managed buffers stay on their owning core: the buffer pool only registers weak reclamation hooks (`hio_slab::WeakHookList`); actual blocks are still owned by the pool and reclaimed on the core that created them, and idle connections do not occupy read buffers.
- Connected datagrams: `udp_send_connected` / `try_send_connected` omit the destination address and go directly through `send`, avoiding `EISCONN` on connected sockets.
- Peer cache: adoption and `udp_connect` record the peer of connected datagram sockets; on send, the recorded peer is used to validate the destination address, eliminating the need to call `getpeername` each time; on connection failure the kernel is re-read, and the cache reflects only real state.
- Datagram tuning ownership: `SockReady` holds the GSO probe state for Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, and `dont_frag_ok` are delegated to `hio_posix::udp` and `hio_posix::net`, with both backends reaching consistent conclusions for the same socket.
- Speculative read fast path: managed receive first tries a read before parking while the cached kernel read readiness is still valid; leftover data after a full-window read does not need to wait for the next kernel event; rejected interest changes still report the error first.

## Feature Gating

- Default: empty — `ReactorInner` (trivially empty when no network features are included)
- `net` (enables `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, readiness table, stream I/O and extended options
- `tcp` (transitively enabling `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP bind/listen/connect, managed receive, scatter-gather I/O, `StreamVecHost`, and the send-file skeleton `send_file_range`
- `udp` (enables `net`, `hio_posix/udp`): datagram I/O, batch window, ECN, GSO (Linux; no-op on macOS), `UdpBatchHost`
- `uds` (enables `net`, `hio_posix/uds`): Unix domain bind/connect/listen and `SCM_RIGHTS` descriptor passing

No modules are compiled for non-Unix targets, and the crate still builds normally, facilitating workspace-wide slicing checks.

## File Layout

- `src/lib.rs`: module organization and platform gating.
- `src/host.rs`: the `ReactorHost` contract and `ReactorInner` shared state.
- `src/ready.rs`: `SockReady` cache (including Linux GSO probe state and datagram peer cache), `ReadyEvent` decoding, and `SockReadyTable` generational table.
- `src/net.rs`: `Sock`, `UnboundSock`, socket open/adopt/close, readiness waiting and the managed buffer pool, and peer cache access.
- `src/op.rs`: the shared readiness retry loop across all socket operations (readiness bit → syscall → retry on `EINTR` / park on `EAGAIN`).
- `src/send_file.rs`: the `SendFileHost` hooks and `send_file_range` — file-range validation, writable-flag backoff, short-transfer accumulation, EOF detection, and error classification are all consolidated here.
- `src/tcp.rs`: stream operations and the `StreamVecHost` vectored send hook.
- `src/udp.rs`: datagram batch table, ECN decoding, GSO window, connected send, and the `UdpBatchHost` hook.
- `src/uds.rs`: Unix domain stream operations.
- `src/net_ext.rs`: extended socket options, non-consuming peek, and vectored datagrams.
- `src/uds_pass.rs`: `SCM_RIGHTS` descriptor passing.
- `tests/unit/ready.rs`: unit tests for the ready cache and generation slot table; `tests/ready.rs`, `tests/udp.rs`, and `tests/tcp_vec.rs` cover the public paths.

## Usage and Interface

The following examples require the `net` feature to be enabled:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Open a socket that does not yet belong to a loop; it can be migrated across threads to the target core and adopted there.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Socket Handles

`UnboundSock` represents a descriptor that has not yet been registered and can be moved across threads; `sock_adopt` adopts it on the target core, while `sock_from_std_tcp` and `sock_from_std_udp` take over standard library handles. `Sock<H>` belongs to only one core; `ready` returns its own readiness cache, and `belongs_to` verifies ownership.

### Readiness Table

`SockReadyTable` stores handles using segmented slots and generation tags, and `ReadyKey` encodes kernel event keys; `SockReady` caches read/write readiness, EOF, and error bits, and the hot path reads the handle directly without borrowing the driver.

### Send File

Requires the `tcp` feature. `send_file_range` writes a file range into a stream socket with one kernel call per chunk; the payload never passes through user space:

- Handle ownership and closed-state checks precede any blocking: if the handle does not belong to this loop or the descriptor has already been closed, an error is returned immediately.
- Only stream sockets are accepted; datagram handles return `InvalidInput`.
- A zero length returns `Ok(0)` before clamping: `sendfile` interprets zero length as "send to end of file," which must not be passed to the kernel, so an out-of-range offset with zero length also does not error.
- Length is clamped to the remaining representable range of the kernel's signed offset; an offset beyond that range errors out, and a post-clamp zero likewise returns `Ok(0)`.
- Each iteration first checks the cached writable flag and blocks for write readiness only when not yet ready; a spurious wakeup will not trigger a guaranteed-failing kernel call.
- Each chunk starts at `off + sent` with a length no greater than `SendFileHost::TRANSFER_MAX`; after each wait the target descriptor is re-resolved, so a closed handle will not pass a stale descriptor to the kernel.
- Accumulate the step's advance before checking for EOF: if the call succeeded but made no progress, finish with the amount already sent.
- `EINTR` is retried immediately; `WouldBlock` clears the writable flag and yields to the next iteration; all other errors are propagated.
- The backend provides only `SendFileHost::TRANSFER_MAX` and `send_file_step`: the former is the per-chunk limit, and the latter returns the kernel call result along with the number of bytes it advanced; signal interruptions are reported as-is, and classification is handled uniformly by the skeleton.

### Backend Integration

`ReactorHost` describes only registration, write-readiness arming, reclamation hooks, and platform policy; `ReactorInner` stores shared state and weak reclamation hooks. After each backend implements `ReactorHost`, stream, datagram, and Unix domain operations are generated by this crate via monomorphization.

`tcp_driver_impl!`, `udp_driver_impl!`, and `net_driver_impl!` generate forwarding implementations for `*Driver`; backends retain only public handles, platform system calls, and a few hooks. Descriptor tuning upon adoption is handled by `ReactorHost::tune_adopted`, which makes no changes by default. Unix domain and filesystem contracts are generated by `uds_driver_impl!` and `hio_fsblock::fs_driver_impl!`.
