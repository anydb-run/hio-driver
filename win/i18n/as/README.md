[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime-ৰ Windows backend, MSVC toolchain-ৰ বাবে, completion port আৰু Windows 11 `IoRing`-ৰ ওপৰত প্ৰত্যক্ষভাৱে নিৰ্মিত, একক-কোৰ execution loop-ক processor group topology, cross-thread wake, TCP, UDP, Unix domain socket আৰু file primitive আগবঢ়ায়।

Windows-ৰ completion port-এ event type-ৰ পাৰ্থক্য নকৰে, এটা wait-ত একেলগে বহু completion record গ্ৰাহন কৰা যায়। `hio_win`-এ প্ৰতিটো loop-ৰ বাবে concurrency 1-ৰ private port সৃষ্টি কৰে, submit, harvest আৰু wake-ক একে thread-ত সংকুচিত কৰে; logical processor 64-তকৈ বেছি হ'লে affinity-ক processor group-ৰ মাধ্যমে encode কৰা হয়। File layer-ত Windows 11-ত `IoRing`-ৰ completion event-ক `NtAssociateWaitCompletionPacket`-ৰ জৰিয়তে একেই port-ত একত্ৰিত কৰা হয়, পুৰনো kernel আৰু unsupported operation-ৰ বাবে Overlapped-ত fallback কৰা হয়।

## মূল বৈশিষ্ট্য

- Multi processor group: `WinTopo`-এ `GetLogicalProcessorInformationEx`-ৰে processor core, NUMA node আৰু group affinity পঢ়ে, আৰু `GetProcessGroupAffinity`-ৰে প্ৰক্ৰিয়াৰ বাবে উপলব্ধ নথকা processor filter কৰে; CPU identifier-ক `group_no << 6 | in_group_bit` হিচাপে encode কৰা হয়, placement-ৰ সময়ত `SetThreadGroupAffinity` call কৰা হয়।
- Zero-allocation completion slot: প্ৰতিটো in-flight operation-এ এটা 64 byte, cache-line aligned slot ব্যৱহাৰ কৰে, প্ৰথম 32 byte-ই 64-bit `OVERLAPPED`-ক একেবাৰে আচ্ছাদিত কৰে, kernel-ৰ পৰা পোৱা address-ই slot-ৰ address হ'ল; 4KB page-based address cache-এ address-ক slot-লৈ resolve কৰে, বাহিৰী বা পুৰণি address-ক প্ৰত্যক্ষভাৱে দৰ্শন নকৰাকৈ drop কৰা হয়। এটা `GetQueuedCompletionStatusEx`-ত সৰ্বাধিক 256 টা record গ্ৰাহন কৰা যায়।
- No-syscall wake: `WinWake`-এ running, notified, idle ৰাষ্টৰ shared flag-ৰে sender আৰু target loop-ৰ সমন্বয় কৰে; target loop চলি থাকিলে বা already pending notice থাকিলে atomic flag-তকৈ আন কিহৰো সলনি নকৰে, কেৱল target idle-ত প্ৰৱেশ কৰিলেহে `PostQueuedCompletionStatus`-ৰে wake record post কৰা হয়।
- Extended pointer lazy resolve: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` — সকলো-ই প্ৰতিটো loop-ত address family অনুসৰি এবাৰ query কৰি cache কৰা হয়, fail হ'লেও cache কৰা হয়। Init-ৰ সময়ত `XP1_IFS_HANDLES`-ৰে প্ৰতিটো address family-ৰ support পৰীক্ষা কৰা হয়, support থাকিলে `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` আৰু `FILE_SKIP_SET_EVENT_ON_HANDLE` set কৰা হয়, synchronous completion-ত record post কৰা নহয়।
- Managed receive: `tcp_recv_managed`-এ প্ৰথমে zero-byte `WSARecv`-ৰে readable আৰু নকৰে, buffer নলগা; তাৰ পিছত `FIONREAD`-ৰে readable byte সংখ্যা পঢ়ে, hint-ৰ ওপৰত ভিত্তি কৰি নিকটাতকৈ নিকট size class ধৰে, তাৰ পিছত একেবাৰে read কৰে।
- UDP segmentation আৰু coalescing: `UDP_SEND_MSG_SIZE`-এ sender side segmentation (USO) আগবঢ়ায়, একেবাৰে সৰ্বাধিক 512 segment, IPv4 payload limit 65507 byte, IPv6-ৰ বাবে 65487 byte; `UDP_RECV_MAX_COALESCED_SIZE`-এ receiver side coalescing (URO) on কৰে, `UDP_COALESCED_INFO` আৰু traffic class-ক `WSAMSG` control buffer-ৰ পৰা boundary check-সহ decode কৰা হয়। Socket adoption-ৰ সময়ত `SIO_UDP_CONNRESET`-ৰে ICMP port unreachable error report বন্ধ কৰা হয়।
- Unix domain socket: Windows 10-ৰ পৰা `AF_UNIX` stream socket, path-ক UTF-8-ত encode কৰি NUL-ৰে শেষ কৰা হয়, খালি path, abstract name, internal NUL আৰু অতি-দীঘল path প্ৰত্যাখ্যান কৰা হয়; client connect-ৰ পূৰ্বত three-byte empty address-ত bind কৰে। `WSAEADDRINUSE`-ৰ সময়ত যি socket file এখন reparse point আৰু probe connect-ৰে `WSAECONNREFUSED` ঘূৰাই দিয়ে তেনেকুৱা stale file-হে delete কৰা হয়।
- File আৰু directory primitive: Windows 11-ত `IoRing`-এ positioned read/write আৰু flush সামৰ্ভব কৰে, append write, metadata operation আৰু পুৰনো kernel-ৰ বাবে Overlapped-ত যায়; blocking call যেনে timeout path-ত open, length rewrite, directory enumeration — প্ৰথম use-ৰ সময়ত on-হোৱা single-thread `FsOffload`-ক দিয়া হয়। `TransmitFile`-এ file range-ক socket-লৈ পাঠায়, একেবাৰে সৰ্বাধিক 0x7FFF_FFFE byte।

## Feature gate

| feature নাম     | linked enable | নতুন capability                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| default empty feature | none       | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net`      | none       | `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、`NetDriver` implement                           |
| `tcp`      | `net`    | `TcpDriver` implement, `AcceptEx`/`ConnectEx` connection, vector I/O, managed receive                                   |
| `udp`      | `net`    | `UdpDriver` implement, 64-packet batch I/O, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` implement, `AF_UNIX` path encoding আৰু stale path reclaim                                                  |
| `fs`       | none       | `WinFile`、`IoRingSummary`、`FsDriver` implement, `IoRing` detection আৰু `FsOffload`                            |
| `signal`   | none       | `WinSignal`、`SignalDriver` implement, `simulate_ctrl_event`                                             |

`fs` আৰু `tcp` দুটাই একেলগে on কৰিলে, `WinDriver`-এ `SendFileDriver` সম্বন্ধীয় implement কৰে, আৰু `send_file_handle` আৰু `send_file_raw` আগবঢ়ায়, `TransmitFile`-ৰে file-ৰ পৰা socket-লৈ transfer সম্পূৰ্ণ কৰে।

## File layout

- `src/lib.rs`: module organisation, feature gate আৰু crate root public export।
- `src/error.rs`: `WinError` আৰু `io::Error`-লৈ conversion।
- `src/iocp.rs`: `WinPlatform`、`WinDriver`、`AuxDrain`、slot table、page address cache আৰু completion port harvest।
- `src/topo.rs`: `WinTopo`、processor group আৰু NUMA detection, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: three-state awake flag আৰু `PostQueuedCompletionStatus` wake, `WinWake` implement।
- `src/ioring.rs`: `IoRing` dynamic load, `IoRingBridge`, `IoRingSummary` আৰু wait completion packet association।
- `src/net.rs`: `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`, Winsock extension cache আৰু address encoding।
- `src/tcp.rs`: `TcpDriver` implement, `AcceptEx`/`ConnectEx`, vector I/O, managed receive আৰু `TransmitFile`।
- `src/udp.rs`: `UdpDriver` implement, batch I/O, USO/URO control message আৰু per-packet fallback।
- `src/uds.rs`: `UdsDriver` implement, local address encoding আৰু stale path reclaim।
- `src/fs.rs`: `WinFile`、`FsDriver`、`SendFileDriver`、`FsOffload` আৰু Overlapped file primitive।
- `src/signal.rs`: console event subscription আৰু `WinSignal`।
- `examples/wake_cancel.rs`: cross-thread wake, auxiliary drain, staged submit আৰু idle reclaim demonstration।

## Use আৰু interface

তলত দিয়া সম্পূৰ্ণ runnable example-টো `examples/wake_cancel.rs`-ৰ সৈতে মিলে:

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

### Base driver আৰু cross-thread wake

- `WinPlatform`-এ `Platform` implement কৰে, `probe_topo`-এ `WinTopo` ঘূৰাই দিয়ে, `new_driver`-এ current thread-ত bind-কৰা `Rc<WinDriver>` আৰু cross-thread transferable `WinWake` সৃষ্টি কৰে; `WinDriver::new` সমতুল্য ৰূপত ব্যৱহাৰ কৰিব পাৰি।
- `WinDriver`-এ `IoDriver` implement কৰে: `flush_submit`-এ প্ৰথমে auxiliary source আৰু signal delivery drain কৰে, `fs` on কৰিলে ring queue flush কৰে; `submit_wait(None)`-এ completion, wake বা signal-ৰ বাৰু wait কৰে, `Some(d)`-এ wait duration সীমাবদ্ধ কৰে, zero duration-ত একেবাৰে non-blocking harvest কৰে; `reclaim_idle`-এ idle slot page, orphan payload আৰু expired weak hook reclaim কৰে; তাৰ বাপৰা `has_dirty_reclaim`, `raw_poll_handle` আৰু `local_wake` আগবঢ়ায়।
- `WinDriver`-ত স্বয়ংক্ৰিয়ভাৱে `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` আৰু `nop_with_buf` থাকে; `net` on কৰিলে `wsa_ext_query_cnt` আগবঢ়ায়।
- `AuxDrain::drain`-এ এই round-ত handle-কৰা entry সংখ্যা ঘূৰাই দিয়ে। `submit_wait`-এ kernel-ত প্ৰৱেশ কৰাৰ পূৰ্ব আৰু ঘূৰি অহাৰ পিছত প্ৰতিটোতে registered source drain কৰে, সেয়ে core thread-ৰ পৰা push-কৰা entry-ৰ timer-ৰ বাৰু নলাগে, অন্য thread-ৰ পৰা push-কৰা entry wake-ৰ সৈতে একেলগে আহে।
- `WinWake`-এ `RemoteWake` implement কৰে, `wake`-ক যিকোনো thread-ত call কৰিব পাৰি। Handle close-ৰ পিছত call-এক no-op হৈ পৰে; target loop চলি থাকিলে বা already pending notice থাকিলে shared flag-তকৈ আন কিহৰো সলনি নকৰে, target idle-ত হ'লেহে wake record post কৰা হয়। `post_cnt`-এ সঁচাকৈ kernel-ত প্ৰৱেশ কৰা post সংখ্যা গোণে।

### Topology detection আৰু clock

- `WinTopo`-এ `Topology` implement কৰে, processor core, NUMA node আৰু processor group পঢ়ে, process-available group-ৰে filter কৰে, আৰু node, physical core, number অনুসৰি `allowed_cpu_li` sort কৰে। `pin_current`-এ group affinity-ৰে current thread bind কৰে, `pin_verify`-এ group number আৰু mask পঢ়ি verify কৰে।
- `WinClock`-এ `Clock` implement কৰে, `now_ns` আৰু `mono_now_ns` দুয়ো performance counter পঢ়ে; frequency কেৱল প্ৰথম query-ত পঢ়ি cache কৰা হয়, conversion-ত 128-bit intermediate value ব্যৱহাৰ কৰি overflow ঠেকোৱা হয়।
- `platform` module-টো কেৱল Windows build-ত আছে, `IS_NATIVE` সদায় true।

### Generic socket আৰু buffer

`net` feature on কৰা আবশ্যক।

- `UnboundSock`-এ কোনো loop-ত assign নথকা descriptor wrap কৰে, `AsRawSocket` আৰু `AsSocket` implement কৰে, `domain` আৰু `sock_type`-ৰে protocol family আৰু type চাব পাৰি, আৰু cross-thread value move কৰিব পাৰি।
- `WinSock`-এ loop-ৰ পৰিগণিত socket, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` আৰু `is_bound` আগবঢ়ায়, `AsRawSocket` implement কৰে; `tcp` on কৰিলে `AsKtlsFd` implement কৰে। Destructor-ত প্ৰথমে handle-ৰ সকলো in-flight operation cancel কৰে, তাৰ পিছত descriptor close কৰে।
- `WinBufPool`-এ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` আৰু `mapped_byte_cnt` আগবঢ়ায়; `WinManagedBuf`-এ `len`, `cap`, `is_empty`, `class`, `as_slice` আগবঢ়ায়, আৰু `Deref<[u8]>` আৰু `AsRef<[u8]>` implement কৰে।
- `WinDriver`-এ `NetDriver` implement কৰে, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` আৰু `sock_close` আগবঢ়ায়। সকলো socket-ক overlapped, non-inherit ৰূপত open কৰি non-blocking set কৰা হয়; adoption-ৰ সময়ত current loop-ৰ port-ত bind কৰে, আৰু `SockCfg` অনুসৰি address reuse, `TCP_NODELAY`, send/receive buffer আৰু `IPV6_V6ONLY` apply কৰে।

### TCP transfer

- `tcp` feature on কৰিলে, `WinDriver`-এ `TcpDriver` implement কৰে: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown`।
- `tcp_accept_unbound`-এ `AcceptEx`-ৰে accept কৰে, নতুন descriptor-টো port-ৰ বাহিৰত open কৰা হয়, আগতে অন্য core-ত migrate কৰি তাৰ পিছত adopt কৰিব পাৰি; `tcp_connect` আৰু `tcp_connect_with`-এ `ConnectEx`-ৰে connection স্থাপন কৰে, পিছতটো-এ প্ৰথম packet-ক handshake-ৰ সৈতে পাঠায়।
- Vector I/O-ত 16টা inline `WSABUF` সীমা, অতিক্ৰম কৰিলে heap-লৈ স্থানান্তৰ কৰা হয়; `tcp_send_zc`-এ `tcp_send`-ৰ দৰে, overlapped send-ত caller-ৰ buffer copy নকৰে।
- `tcp_recv_managed`-এ zero-byte `WSARecv`-ৰে readable আৰু নকৰে, `FIONREAD` পঢ়ি hint-ৰ ওপৰত ভিত্তি কৰি সমান্য size-ৰ pool block ধৰে; data অন্য reader-ৰে ল'লে pool block ঘূৰাই দিয়ে আৰু পুনৰ wait কৰে।
- `fs` আৰু `tcp` দুটাই একেলগে on কৰিলে, `WinDriver::send_file_handle` আৰু `SendFileDriver::send_file_raw`-এ `TransmitFile`-ৰে chunk-বৰকৈ transfer কৰে, single chunk limit 0x7FFF_FFFE byte; file আগতে শেষ হ'লে sent byte সংখ্যা ঘূৰাই দিয়ে।

### UDP batch আৰু segmentation

`udp` feature on কৰা আবশ্যক।

- `WinDriver`-এ `UdpDriver` implement কৰে, synchronous config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronous single-packet আৰু batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) আৰু non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)।
- Single batch limit 64টা datagram, segmentation send-ত সৰ্বাধিক 512 segment। `gso_max_seg`-এ `UDP_SEND_MSG_SIZE` পঢ়ি provider-এ USO support কৰে নে নাই বিচাৰে, support থাকিলে সম্পূৰ্ণ payload budget ঘূৰাই দিয়ে, নাইলে 1; segmentation support নথকা বা limit-তকৈ বেছি হ'লে error-এ per-packet send-ত fallback কৰে।
- `set_gro`-এ `UDP_RECV_MAX_COALESCED_SIZE`-ৰে receive coalescing on কৰে; unavailable provider-এ setting ignore কৰে। Receive message-ৰ control buffer-ক length আৰু offset অনুসৰি entry-by-entry verify কৰা হয়, truncation বা corruption-ত decoding বন্ধ কৰা হয়।
- `set_tos_ecn`-এ IPv4-ত `IP_TOS` লেখে, IPv6-ত `IPV6_TCLASS` লেখে; receiver side-ত `IP_RECVTOS` বা `IPV6_RECVTCLASS`-ৰ পৰা আন-হোৱা traffic class-ৰ পৰা final 2-bit ECN codepoint লোৱা হয়।
- Datagram socket-ক adoption-ৰ সময়ত `SIO_UDP_CONNRESET = FALSE`-ৰে ICMP port unreachable-ক পৰৱৰ্তী receive-ত `WSAECONNRESET` ৰূপত দেখা দিয়াৰ পৰা ৰোধ কৰা হয়; একেলগে `IP_RECVTOS` on কৰা হয়, IPv6-ত `IPV6_RECVTCLASS` আৰু `IP_RECVTOS` on কৰা হয়।

### Unix domain socket

`uds` feature on কৰা আবশ্যক।

- `WinDriver`-এ `UdsDriver` implement কৰে, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` আগবঢ়ায়।
- Path-এ UTF-8-ত encode-যোগ্য file system path হ'ব লাগে; খালি path, প্ৰথম byte NUL-ৰ abstract name, internal NUL, আৰু শেষ NUL-সহ `sun_path`-ত না-যোৱা length-এ প্ৰত্যাখ্যান কৰা হয়।
- Windows-ত `ConnectEx`-ৰ target socket-ত আগতে local address থাকিব লাগে, সেয়ে client-এ আগতে three-byte empty address-ত bind কৰে; `AcceptEx`-এ প্ৰতিটো accept-ত দুপাকৈ সম্পূৰ্ণ address storage আৰু documentation-ৰ পৰামৰ্শিত margin reserve কৰে।
- `uds_bind`-এ `WSAEADDRINUSE` পালে entry-টো পৰীক্ষা কৰে: কেৱল এখন reparse point আৰু probe connect-ৰে `WSAECONNREFUSED` ঘূৰাই দিয়া socket file-হে delete কৰি retry কৰা হয়; active listener, regular file, directory আৰু symbolic link unchanged থাকে।

### File operation আৰু zero-copy send

`fs` feature on কৰা আবশ্যক।

- `WinFile`-এ `AsRawHandle` আৰু `Debug` implement কৰে। Handle-ক `Rc<OwnedHandle>`-ত ৰখা হয়, প্ৰতিটো in-flight operation-ই নিজৰ clone ৰাখে, future cancel কৰি value discard কৰাৰ পিছতো final holder-ই close কৰে।
- `WinDriver`-এ `FsDriver` implement কৰে: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, আৰু `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` আৰু `file_write_at` available থাকিলে `IoRing`-ত submit কৰে, append write আৰু unsupported file handle-ৰ বাবে Overlapped-ত যায়; `file_sync`-এ প্ৰথমে ring flush চেষ্টা কৰে, fail হ'লে `FsOffload`-ক দিয়া হয়; `file_set_len` আৰু `file_alloc`-এ `SetFileInformationByHandle`-ৰ `FileEndOfFileInfo` আৰু `FileAllocationInfo`-ৰে সম্পূৰ্ণ কৰে, পিছতটো-এ কেৱল reserve বঢ়ায়, সৰু কৰে নহয়; `file_advise`-এ data সলনি নকৰে, প্ৰত্যক্ষভাৱে success ঘূৰাই দিয়ে।
- `overlapped_read_at` আৰু `overlapped_write_at`-এ completion port path-ত force কৰে, fallback branch-ক ring-supported kernel-ত pin কৰি verify কৰিবলৈ। `fs_offload_pending_cnt` আৰু `fs_offload_orphan_cnt`-এ incomplete আৰু cancel-কৰা কিন্তু harvest নথকা task চায়।
- `FsOffload`-এ প্ৰথম blocking file call-ত on হয়, single-thread-ত open, sync, length change, pre-allocate, metadata আৰু directory operation কৰে; task-ক channel-ৰে পঠোৱা হয়, completion result আৰু এক wake loop-লৈ ঘূৰি আহে, loop exit-ৰ আগত channel close কৰি thread end wait কৰা হয়।
- `ioring_info`-এ `Option<IoRingSummary>` ঘূৰাই দিয়ে, য'ত `version`, `sq_size`, `cq_size` আৰু `can_read`, `can_write`, `can_flush`, `can_cancel`-এ current ring-ৰ বৰ্ণনা কৰে; `ioring_sentinel_cnt` আৰু `ioring_cqe_cnt`-এ wake record আৰু completion item গোণে। Ring available নথকাকৈ সকলো operation-এ Overlapped fallback ৰাখে।

### Console signal

`signal` feature on কৰা আবশ্যক।

- `WinSignal`-এ console event subscription handle, `WinDriver`-এ `SignalDriver` implement কৰে: `signal_supported`-এ `SignalSet::SHUTDOWN` ঘূৰাই দিয়ে, interrupt, exit, close, logoff আৰু terminate (`CTRL_CLOSE_EVENT` `SignalKind::Close`-ত map, `SignalKind::Hangup` কেৱল Unix-ত, ইয়াত unsupported ঘূৰাই দিয়া) cover কৰে; `signal_open`-এ requested set verify কৰে, `signal_next`-এ পৰৱৰ্তী delivery-ৰ বাৰু wait কৰে। Handle-ই owned loop-ক weak reference কৰে, loop destroy-ৰ পিছত call-এ error ঘূৰাই দিয়ে; অন্য loop-ৰ driver-ৰে handle-টো ব্যৱহাৰ কৰা-ত reject কৰা হয়, `signal_close`-এ idempotent ৰূপে subscription free কৰে। নতুন handle open-ৰ আগত historical delivery harvest কৰা হয়, event পুনৰ প্ৰাচুৰ নহয়।

### Non-Windows cross-build

Non-Windows target-ত driver, network, file আৰু signal module compile নহয়, কেৱল `WinError` আৰু `From<WinError> for io::Error` export কৰা হয়, `platform` module-টো নাথাকে। Upstream workspace-এ সেয়ে Linux, macOS আদি environment-ত cross-platform compile আৰু check সম্পূৰ্ণ কৰিব পাৰে।
