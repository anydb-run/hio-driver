[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime-ର Windows backend, MSVC toolchain ପାଇଁ, completion port ଓ Windows 11 `IoRing` ଉପରେ ପ୍ରତ୍ୟକ୍ଷ ଭାବରେ ଆଧାରିତ, single-core execution loop-କୁ processor group topology, cross-thread wake-up, TCP, UDP, Unix domain socket ଓ file primitives ପ୍ରଦାନ କରେ।

Windows-ର completion port event type-କୁ ପାର୍ଥକ୍ୟ ନ କରେ, ଗୋଟିଏ wait-ରେ ଏକସାଥେ ଅନେକ completion records harvest କରାଯାଇପାରେ। `hio_win` ପ୍ରତ୍ୟେକ loop ପାଇଁ concurrency 1-ର private port ସୃଷ୍ଟି କରେ, submit, harvest ଓ wake-up-କୁ ଗୋଟିଏ thread-କୁ ସଂଯୁକ୍ତ କରେ; logical processors 64-ରୁ ଅଧିକ ଥିଲେ, affinity processor group code ଦ୍ୱାରା encode କରାଯାଏ। File layer Windows 11-ରେ `IoRing`-ର completion events କୁ `NtAssociateWaitCompletionPacket` ମାଧ୍ୟମରେ ସେହି port-କୁ ଯୋଡ଼େ, ପୁରାତନ kernel ଓ ଅସମର୍ଥିତ operations Overlapped-କୁ fallback କରେ।

## ମୂଳ ଗୁଣ

- Multi processor group: `WinTopo` `GetLogicalProcessorInformationEx` ମାଧ୍ୟମରେ processor cores, NUMA nodes ଓ group affinity ପଢ଼େ, `GetProcessGroupAffinity` ଦ୍ୱାରା process-କୁ ଅପ୍ରାପ୍ୟ processors filter କରେ; CPU identifier `group_no << 6 | intra_group_bit` ଭାବରେ encode କରାଯାଏ, placement ସମୟରେ `SetThreadGroupAffinity` call ହୁଏ।
- Zero-allocation completion slots: ପ୍ରତ୍ୟେକ in-flight operation 64 byte, cache-line aligned ଏକ slot use କରେ, ପ୍ରଥମ 32 bytes 64-bit `OVERLAPPED`-କୁ ଠିକ୍ କଭର୍ କରେ, kernel-ଦ୍ୱାରା ପଠାଯାଇଥିବା address ହିଁ slot address; 4KB page-based address cache ମାଧ୍ୟମରେ address-କୁ slot-କୁ resolve କରାଯାଏ, ଅଜ୍ଞାତ କିମ୍ବା ଅବମିହିତ address-କୁ ପ୍ରତ୍ୟକ୍ଷ ଭାବରେ discard କରାଯାଏ reference ନ କରି। ଗୋଟିଏ `GetQueuedCompletionStatusEx`-ରେ ସର୍ବାଧିକ 256 records harvest ହୁଏ।
- Syscall-free wake-up: `WinWake` running, notified, idle ତିନି-state shared flag ଦ୍ୱାରା sender ଓ target loop-କୁ coordinate କରେ; target loop running କିମ୍ବା pending notification ଥିଲେ କେବଳ atomic flag modify କରେ, କେବଳ target idle-କୁ ପ୍ରବେଶ କଲେ `PostQueuedCompletionStatus` ଦ୍ୱାରା wake-up record post କରେ।
- Lazy resolution of extended pointers: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ପ୍ରତ୍ୟେକ address family-କୁ ପ୍ରତ୍ୟେକ loop ଭିତରେ ଗୋଥର ଖୋଜି cache କରେ, fail ମଧ୍ୟ cache ହୁଏ। Initialization ସମୟରେ `XP1_IFS_HANDLES` ଦ୍ୱାରା ପ୍ରତ୍ୟେକ address family probe କରାଯାଏ, support ଥିଲେ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ଓ `FILE_SKIP_SET_EVENT_ON_HANDLE` set କରାଯାଏ, synchronous completion-ରେ record post ନ ହୁଏ।
- Managed receive: `tcp_recv_managed` ପ୍ରଥମେ zero-byte `WSARecv` ଦ୍ୱାରା readable ଅପେକ୍ଷା କରେ, buffer ନ ନିଏ; ତାପରେ `FIONREAD` ଦ୍ୱାରା readable byte count ପଢ଼େ, hint ଅନୁସାରେ ନିକଟତମ size class borrow କରେ, ତାପରେ ଗୋଥରରେ ପଢ଼ିଏ।
- UDP segmentation ଓ coalescing: `UDP_SEND_MSG_SIZE` send-side segmentation (USO) ଦେଇଥାଏ, ଗୋଥରରେ ସର୍ବାଧିକ 512 segments, IPv4 payload limit 65507 bytes, IPv6 65487 bytes; `UDP_RECV_MAX_COALESCED_SIZE` receive-side coalescing (URO) on କରେ, `UDP_COALESCED_INFO` ଓ traffic class `WSAMSG` control buffer-ରୁ boundary-validated decode କରାଯାଏ। Socket adoption ସମୟରେ `SIO_UDP_CONNRESET` ଦ୍ୱାରା ICMP port unreachable error reporting band କରାଯାଏ।
- Unix domain socket: Windows 10 ସୁଦ୍ଧା `AF_UNIX` stream socket, path UTF-8-ରେ encode କରାଯାଏ ଓ NUL-ରେ ଶେଷ ହୁଏ, empty path, abstract name, internal NUL ଓ ଅଧିକ path reject କରାଯାଏ; client connect ପୂର୍ବରୁ three-byte empty address-କୁ bind କରେ। `WSAEADDRINUSE` ପାଇଁ କେବଳ reparse point ଓ probe connection `WSAECONNREFUSED` return କରୁଥିବା stale socket file delete କରାଯାଏ।
- File ଓ directory primitives: Windows 11-ର `IoRing` positioned read/write ଓ flush ସଂଭାଳେ, append write, metadata operations ଓ ପୁରାତନ kernel Overlapped-କୁ ଯାଆନ୍ତି; open timeout paths, set length, directory enumerate ଇତ୍ୟାଦି blocking calls ପ୍ରଥମ use ସମୟରେ start ହେଉଥିବା single-thread `FsOffload`-କୁ ଦିଆଯାଏ। `TransmitFile` file range-କୁ socket-କୁ ପଠାଏ, single call limit 0x7FFF_FFFE bytes।

## Feature gates

| Feature name | Enables | New capabilities |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Default empty feature | None | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | None | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` implementation |
| `tcp`      | `net` | `TcpDriver` implementation, `AcceptEx`/`ConnectEx` connect, vector I/O, managed receive |
| `udp`      | `net` | `UdpDriver` implementation, 64-packet batch I/O, USO/URO, ECN |
| `uds`      | `net` | `UdsDriver` implementation, `AF_UNIX` path encoding ଓ stale path cleanup |
| `fs`       | None | `WinFile`, `IoRingSummary`, `FsDriver` implementation, `IoRing` probe ଓ `FsOffload` |
| `signal`   | None | `WinSignal`, `SignalDriver` implementation, `simulate_ctrl_event` |

`fs` ଓ `tcp` ଏକସାଥେ on ଥିଲେ, `WinDriver` ଅତିରିକ୍ତ ଭାବରେ `SendFileDriver` implement କରେ, `send_file_handle` ଓ `send_file_raw` ପ୍ରଦାନ କରେ, `TransmitFile` ଦ୍ୱାରା file-to-socket transfer ସମ୍ପୂର୍ଣ୍ଣ କରେ।

## File layout

- `src/lib.rs`: module organization, feature gates ଓ crate root public exports।
- `src/error.rs`: `WinError` ଓ `io::Error`-କୁ conversion।
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slot table, page address cache ଓ completion port harvest।
- `src/topo.rs`: `WinTopo`, processor group ଓ NUMA probe, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: three-state awake flag ଓ `PostQueuedCompletionStatus` wake-up, `WinWake` implement।
- `src/ioring.rs`: `IoRing` dynamic loading, `IoRingBridge`, `IoRingSummary` ଓ wait completion packet association।
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock extension cache ଓ address encoding।
- `src/tcp.rs`: `TcpDriver` implementation, `AcceptEx`/`ConnectEx`, vector I/O, managed receive ଓ `TransmitFile`।
- `src/udp.rs`: `UdpDriver` implementation, batch I/O, USO/URO control messages ଓ per-packet fallback।
- `src/uds.rs`: `UdsDriver` implementation, local address encoding ଓ stale path cleanup।
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ଓ Overlapped file primitives।
- `src/signal.rs`: console event subscription ଓ `WinSignal`।
- `examples/wake_cancel.rs`: cross-thread wake-up, auxiliary drain, staged submit ଓ idle reclaim demonstration।

## Usage ଓ interface

ନିମ୍ନରେ ପୂର୍ଣ୍ଣ runnable example `examples/wake_cancel.rs` ସହ match କରେ:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Basic driver ଓ cross-thread wake-up

- `WinPlatform` `Platform` implement କରେ, `probe_topo` `WinTopo` return କରେ, `new_driver` current thread-କୁ bind-ଥିବା `Rc<WinDriver>` ଓ cross-thread pass-ସକ୍ୟ `WinWake` ସୃଷ୍ଟି କରେ; `WinDriver::new` ସମତuly available।
- `WinDriver` `IoDriver` implement କରେ: `flush_submit` ପ୍ରଥମେ auxiliary sources ଓ signal delivery drain କରେ, `fs` on ଥିଲେ ring queue flush କରେ; `submit_wait(None)` completion, wake-up କିମ୍ବା signal ପର୍ଯ୍ୟନ୍ତ wait କରେ, `Some(d)` wait duration limit କରେ, zero duration-ରେ ଗୋଥର non-blocking harvest କରେ; `reclaim_idle` idle slot pages, orphan payloads ଓ expired weak hooks reclaim କରେ; ଅତିରିକ୍ତ `has_dirty_reclaim`, `raw_poll_handle` ଓ `local_wake` ପ୍ରଦାନ କରେ।
- `WinDriver`-ରେ `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ଓ `nop_with_buf` ସାଙ୍ଗରେ; `net` on-ପରେ `wsa_ext_query_cnt` available।
- `AuxDrain::drain` ଏହି round-ରେ process-ଥିବା entry count return କରେ। `submit_wait` kernel-କୁ ପ୍ରବେଶ ପୂର୍ବରୁ ଓ return ପରେ registered sources ଗୋଥର drain କରେ, ତେଣୁ core thread-ଦ୍ୱାରା push-ଥିବା entries timer ଅପେକ୍ଷା କରେ ନାହିଁ, ଅନ୍ୟ thread-ରୁ push-ଥିବା entries wake-up ସହ ଆସେ।
- `WinWake` `RemoteWake` implement କରେ, `wake` କୌଣସି thread-ରୁ call-ସକ୍ୟ। Handle close ପରେ call no-op ହୁଏ; target loop running କିମ୍ବା pending notification ଥିଲେ କେବଳ shared flag modify କରେ, target idle-ରେ ହିଁ wake-up record post କରେ। `post_cnt` actually kernel-କୁ ପ୍ରବେଶ-ଥିବା post count tally କରେ।

### Topology probe ଓ clock

- `WinTopo` `Topology` implement କରେ, processor cores, NUMA nodes ଓ processor groups ପଢ଼େ, process-available groups filter କରେ, node, physical core, number କ୍ରମରେ `allowed_cpu_li` sort କରେ। `pin_current` group affinity ଦ୍ୱାରା current thread bind କରେ, `pin_verify` group number ଓ mask read-back validate କରେ।
- `WinClock` `Clock` implement କରେ, `now_ns` ଓ `mono_now_ns` 둘େ performance counter ପଢ଼ନ୍ତି; frequency କେବଳ ପ୍ରଥମ query-ରେ ପଢ଼ି cache ହୁଏ, conversion-ରେ 128-bit intermediate value overflow ରୋଧ କରେ।
- `platform` module କେବଳ Windows build-ରେ ଅଛି, `IS_NATIVE` ସର୍ବଦା true।

### Generic socket ଓ buffer

`net` feature on କରିବା ଆବଶ୍ୟକ।

- `UnboundSock` loop-କୁ ଅନୁବନ୍ଧିତ ନଥିବା descriptor-କୁ encapsulate କରେ, `AsRawSocket` ଓ `AsSocket` implement କରେ, `domain`, `sock_type` ଦ୍ୱାରା protocol family ଓ type ଦେଖିପାରେ, cross-thread by-value move-ସକ୍ୟ।
- `WinSock` loop-ଦ୍ୱାରା adopt-ଥିବା socket, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ଓ `is_bound` ପ୍ରଦାନ କରେ, `AsRawSocket` implement କରେ; `tcp` on-ପରେ `AsKtlsFd` ମଧ୍ୟ implement କରେ। Destructor-ରେ ପ୍ରଥମେ handle-ର ସମସ୍ତ in-flight operations cancel କରେ, ତାପରେ descriptor close କରେ।
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ଓ `mapped_byte_cnt` ପ୍ରଦାନ କରେ; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ପ୍ରଦାନ କରେ, `Deref<[u8]>` ଓ `AsRef<[u8]>` implement କରେ।
- `WinDriver` `NetDriver` implement କରେ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ଓ `sock_close` ପ୍ରଦାନ କରେ। ସମସ୍ତ socket overlapped, non-inheritable ଭାବରେ open କରାଯାଏ ଓ non-blocking set କରାଯାଏ; adoption ସମୟରେ current loop port-କୁ bind କରେ, `SockCfg` ଅନୁସାରେ address reuse, `TCP_NODELAY`, I/O buffers ଓ `IPV6_V6ONLY` apply କରାଯାଏ।

### TCP transfer

- `tcp` feature on-ପରେ, `WinDriver` `TcpDriver` implement କରେ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ଓ `tcp_shutdown`।
- `tcp_accept_unbound` `AcceptEx` ଦ୍ୱାରା accept କରେ, new descriptor port ବାହାରେ open ହୁଏ, ପ୍ରଥମେ ଅନ୍ୟ core-କୁ move କରି ପରେ adopt-ସକ୍ୟ; `tcp_connect` ଓ `tcp_connect_with` `ConnectEx` ଦ୍ୱାରା connect କରେ, ପଶ୍ଚାତ୍-ଟି first packet-କୁ handshake ସହ ପଠାଏ।
- Vector I/O 16-ଟି inline `WSABUF` limit ସହ, ସେହି ସୀମା ଅତିକ୍ରମ-ପରେ heap-କୁ move; `tcp_send_zc` ଓ `tcp_send` ସମାନ, overlapped send-ରେ caller buffer-ର copy ନ ହୁଏ।
- `tcp_recv_managed` zero-byte `WSARecv` ଦ୍ୱାରା readable ଅପେକ୍ଷା କରେ, `FIONREAD` ପଢ଼ି hint ଅନୁସାରେ minimum size pool block borrow କରେ; data-କୁ ଅନ୍ୟ reader-ଦ୍ୱାରା ନେଲା ଯାଇଲେ pool block-କୁ return କରି ପୁଣି ଅପେକ୍ଷା କରେ।
- `fs` ଓ `tcp` ଏକସାଥେ on ଥିଲେ, `WinDriver::send_file_handle` ଓ `SendFileDriver::send_file_raw` `TransmitFile` ଦ୍ୱାରା chunked transfer କରେ, single chunk limit 0x7FFF_FFFE bytes; file early-end-ରେ sent byte count return କରେ।

### UDP batch ଓ segmentation

`udp` feature on କରିବା ଆବଶ୍ୟକ।

- `WinDriver` `UdpDriver` implement କରେ, synchronous config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ଓ batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ଓ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)।
- Single batch limit 64 datagrams, segmented send maximum 512 segments। `gso_max_seg` `UDP_SEND_MSG_SIZE` ପଢ଼ି provider-କୁ USO support ଅଛି କି ନାହିଁ check କରେ, support ଥିଲେ entire payload budget return କରେ, ନଥିଲେ 1 return କରେ; segmentation-ଅସମର୍ଥିତ କିମ୍ବା limit-exceed error-ରେ automatically per-packet send-କୁ fallback।
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` ଦ୍ୱାରା receive coalescing on କରେ; unavailable provider-କୁ ignore। Received message-ର control buffer length ଓ offset-ପ୍ରତି validate କରେ, truncation କିମ୍ବା corruption-ରେ decode-ରୁ stop।
- `set_tos_ecn` IPv4-ରେ `IP_TOS`, IPv6-ରେ `IPV6_TCLASS` write କରେ; receiver-ଟି `IP_RECVTOS` କିମ୍ବା `IPV6_RECVTCLASS`-ରେ attach-ଥିବା traffic class-ରୁ lower 2 bits ECN codepoint ଭାବରେ ନିଏ।
- Datagram socket adoption ସମୟରେ `SIO_UDP_CONNRESET = FALSE` ଦ୍ୱାରା ICMP port unreachable-କୁ subsequent receive-ରେ `WSAECONNRESET` ଭାବରେ ଦେଖିବା band କରେ; ଏକସାଥେ `IP_RECVTOS` on କରେ, IPv6-ରେ `IPV6_RECVTCLASS` ଓ `IP_RECVTOS` ମଧ୍ୟ on।

### Unix domain socket

`uds` feature on କରିବା ଆବଶ୍ୟକ।

- `WinDriver` `UdsDriver` implement କରେ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ଓ `uds_shutdown` ପ୍ରଦାନ କରେ।
- Path UTF-8-ରେ encode-ସକ୍ୟ filesystem path ହେବା ଆବଶ୍ୟକ; empty path, first-byte NUL abstract name, internal NUL, ଓ ending NUL-ସହ `sun_path`-ରେ fit-ନହେବା length reject ହୁଏ।
- Windows-ରେ `ConnectEx`-ର target socket-କୁ ପ୍ରଥମେ local address ଆବଶ୍ୟକ, ତେଣୁ client ପ୍ରଥମେ three-byte empty address-କୁ bind କରେ; `AcceptEx` ପ୍ରତ୍ୟେକ accept-ରେ both-side complete address storage ଓ documentation-ଦ୍ୱାରା ଆବଶ୍ୟକ headroom reserve କରେ।
- `uds_bind` `WSAEADDRINUSE` ଦେଖିଲେ entry check କରେ: କେବଳ reparse point ଓ probe connection `WSAECONNREFUSED` return କରୁଥିବା socket file delete କରି retry; active listener, regular file, directory ଓ symbolic link unchanged ରହେ।

### File operations ଓ zero-copy send

`fs` feature on କରିବା ଆବଶ୍ୟକ।

- `WinFile` `AsRawHandle` ଓ `Debug` implement କରେ। Handle `Rc<OwnedHandle>`-ରେ store ହୁଏ, ପ୍ରତ୍ୟେକ in-flight operation-ର own clone-ଥାଏ, future cancel କରି value drop-ପରେ ମଧ୍ୟ last holder-ଦ୍ୱାରା close ହୁଏ।
- `WinDriver` `FsDriver` implement କରେ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ଏବଂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` ଓ `file_write_at` available ଥିଲେ `IoRing`-କୁ submit ହୁଏ, append write ଓ unsupported file handles Overlapped-କୁ ଯାଆନ୍ତି; `file_sync` ପ୍ରଥମେ ring flush-କୁ prioritize, fail-ପରେ `FsOffload`-କୁ ଦିଏ; `file_set_len` ଓ `file_alloc` `SetFileInformationByHandle`-ର `FileEndOfFileInfo` ଓ `FileAllocationInfo` ଦ୍ୱାରା complete, ପଶ୍ଚାତ୍-ଟି reservation-କୁ ବଢ଼ାଏ କିନ୍ତୁ କମାଏ ନାହିଁ; `file_advise` data-କୁ ପରିବର୍ତ୍ତନ ନ କରେ, ପ୍ରତ୍ୟକ୍ଷ success return।
- `overlapped_read_at` ଓ `overlapped_write_at` forced-ଭାବେ completion port path-ରେ ଯାଆନ୍ତି, ring-supporting kernel-ରେ fallback branch-କୁ validate-ପାଇଁ। `fs_offload_pending_cnt` ଓ `fs_offload_orphan_cnt` incomplete ଓ cancelled-but-unharvested tasks observe କରେ।
- `FsOffload` ପ୍ରଥମ blocking file call ସମୟରେ start ହୁଏ, single-thread-ରେ open, sync, set length, preallocate, metadata ଓ directory operations execute କରେ; tasks channel-ଦ୍ୱାରା ପହଞ୍ଚନ୍ତି, completion result ଓ ଗୋଥର wake-up loop-କୁ return, loop exit-ରେ ପ୍ରଥମେ channel close କରି thread-end ଅପେକ୍ଷା କରେ।
- `ioring_info` `Option<IoRingSummary>` return କରେ, `version`, `sq_size`, `cq_size` ଓ `can_read`, `can_write`, `can_flush`, `can_cancel` current ring-କୁ ବର୍ଣ୍ଣନା କରେ; `ioring_sentinel_cnt` ଓ `ioring_cqe_cnt` wake-up records ଓ completion items tally କରେ। Ring unavailable-ରେ ସମସ୍ତ operations Overlapped fallback-ରେ ରହନ୍ତି।

### Console signal

`signal` feature on କରିବା ଆବଶ୍ୟକ।

- `WinSignal` console event subscription handle, `WinDriver` `SignalDriver` implement କରେ: `signal_supported` `SignalSet::SHUTDOWN` return କରେ, interrupt, exit, close, logoff ଓ terminate-କୁ cover କରେ (`CTRL_CLOSE_EVENT` `SignalKind::Close`-କୁ map, `SignalKind::Hangup` କେବଳ Unix-ରେ available, ଏଠାରେ unsupported return); `signal_open` request set validate କରେ, `signal_next` next delivery ପର୍ଯ୍ୟନ୍ତ wait। Handle loop-କୁ weak reference-ରେ hold କରେ, loop destroy-ପରେ call error return; ଅନ୍ୟ loop-ର driver-ଦ୍ୱାରା handle-କୁ use-କୁ reject, `signal_close` idempotent ଭାବରେ subscription release। New handle open-ପୂର୍ବରୁ historical deliveries harvest, event-କୁ replay ନ ହୁଏ।

### Non-Windows cross-build

Non-Windows targets-ରେ driver, network, file ଓ signal modules compile ନ ହୁଏ, କେବଳ `WinError` ଓ `From<WinError> for io::Error` export, `platform` module ମଧ୍ୟ ନାହିଁ। Upper workspace ତେଣୁ Linux, macOS ଇତ୍ୟାଦି environments-ରେ cross-platform compilation ଓ check complete କରିପାରେ।
