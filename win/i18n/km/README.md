[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

ផ្នែកក្រោយ Windows របស់ hio runtime ដែលកែងទៅ MSVC toolchain អនុវត្តដោយផ្ទាល់លើ completion port និង Windows 11 `IoRing` ផ្តល់ processor group topology cross-thread wake TCP UDP Unix domain socket និង file primitives ដល់ single-core execution loop។

completion port របស់ Windows មិនបែងចែកប្រភេទព្រឹត្តិការណ៍ទេ ការរង់ចាំម្តង់អាចច្របាច់ completion record ច្រើនជាងមួយបាន។ `hio_win` បង្កើត private port ដែល concurrency 1 រាល់ loop ប្រមូល submit harvest និង wake ចូល thread តែមួយ ពេល logical processor លើស 64 អាសយដ្ឋានត្រូវបាន encode តាម processor group។ ផ្នែក file លើ Windows 11 បញ្ចូល completion event របស់ `IoRing` ចូល port តែមួយតាមរយៈ `NtAssociateWaitCompletionPacket` kernel សុច និងប្រតិបត្តិការមិនគាំទ្រ ត្រឡប់ទៅ Overlapped។

## ពិសេសស្នូល

- ច្រើន processor group៖ `WinTopo` អាន processor core NUMA node និង group affinity តាមរយៈ `GetLogicalProcessorInformationEx` ហើយប្រើ `GetProcessGroupAffinity` ចម្រាញ់ processor ដែល process មិនអាចប្រើបាន។ អត្តសញ្ញា CPU ត្រូវបាន encode ជា `group_no << 6 | bit_in_group` ពេល placement ហៅ `SetThreadGroupAffinity`។
- zero-allocation completion slot៖ ប្រតិបត្តិការកំពុងធ្វើម្តង់ មួយ មួយ slot 64 byte cache-line aligned 32 byte ដើមគ្របដណ្តប់ 64-bit `OVERLAPPED` ភាគលម្អិត គឺ slot address ផ្ទាល់។ 4KB page base cache បកប្រែ address ចូល slot ដែលមកពីក្រៅឬបំភាយ ត្រូវបាន drop ដោយផ្ទាល់ មិន dereference។ ការ `GetQueuedCompletionStatusEx` ម្តង់ មួយ ច្របាច់បាន completion record ច្រើនបំផុត 256។
- wake ដោយគ្មាន system call៖ `WinWake` ប្រើ shared flag 3-state (running, notified, idle) ដើម្បីកំណត់ sender និង target loop។ ពេល target loop កំពុង run ឬមាន pending notification គ្រាន់តែប្តូរ atomic flag តែពេល target ចូល idle ទើបត្រូវ `PostQueuedCompletionStatus` ដាក់ wake record។
- lazy resolution របស់ extended pointer៖ `AcceptEx` `GetAcceptExSockaddrs` `ConnectEx` `TransmitFile` `WSARecvMsg` `WSASendMsg` សរីរាង្គក្នុង loop មួយ មួយ ម្តង តាម address family ហើយ cache លទ្ធផល បរាជ័យក៏ cache ដែរ។ ពេល init ប្រើ `XP1_IFS_HANDLES` ប្រឡងស្តង់ address family គាំទ្រ កំណត់ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` និង `FILE_SKIP_SET_EVENT_ON_HANDLE` synchronous completion មិនបញ្ជាក់ record ទៀត។
- managed receive៖ `tcp_recv_managed` ជាដើម វា zero-byte `WSARecv` រង់ចាំ readable មិនចាយ buffer បន្ទាប់មក `FIONREAD` អាន readable byte count កម្មសិទ្ិ size class ដែលជិតបំផុត ប្រើ hint រួចមួយដង ទំាទយ។
- UDP segmentation និង coalescing៖ `UDP_SEND_MSG_SIZE` ផ្តល់ send-side segmentation (USO) ម្តង់ មួយ ច្រើនបំផុត 512 segments IPv4 payload ឥស្រី 65507 bytes IPv6 65487 bytes។ `UDP_RECV_MAX_COALESCED_SIZE` បើក receive-side coalescing (URO) `UDP_COALESCED_INFO` និង traffic class ត្រូវបាន decode ពី `WSAMSG` control buffer ដោយ boundary check។ ពេល adopt socket បិទ ICMP port unreachable error reporting តាមរយៈ `SIO_UDP_CONNRESET`។
- Unix domain socket៖ `AF_UNIX` stream socket ចាប់ពី Windows 10 ផ្លូវត្រូវបាន encode ជា UTF-8 និងបញ្ចប់ដោយ NUL រកាទាំងផ្លូវទទេ abstract name NUL កណ្តាល និងផ្លូវវែងពេក។  client connect មុន ត្រូវ bind three-byte empty address។ `WSAEADDRINUSE` ពេល គ្រាន់តែ delete stale socket files ដែលនៅជា reparse point ហើយ probe connection ត្រឡប់ `WSAECONNREFUSED`។
- file និង directory primitives៖ Windows 11 的 `IoRing` កំណត់ read/write និង flush 追加 write metadata ប្រតិបត្តិការ និង kernel សុច ទៅ Overlapped បើក path ពេលវេលា ប្តូរ length រាយ directory ប្រតិបត្តិការ blocking ផ្តល់ឱ្យ single-thread `FsOffload` ដែល start ពេល use ដើម។ `TransmitFile` ដាក់ file range ចូល socket ដើមឥស្រី 0x7FFF_FFFE bytes។

## feature gate

| ឈ្មោះ feature | បើកដំណើរការជាមួយ | សមត្ថភាពថ្មី |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| feature ទទេសម្រាប់ default | គ្មាន | `WinPlatform` `WinDriver` `WinWake` `WinTopo` `WinClock` `mono_now_ns` `AuxDrain` `WinError` |
| `net` | គ្មាន | ការអនុវត្ត `UnboundSock` `WinSock` `WinBufPool` `WinManagedBuf` `NetDriver` |
| `tcp` | `net` | ការអនុវត្ត `TcpDriver` ការ build connection `AcceptEx`/`ConnectEx` ការ send/receive វ៉ិចទ័រ ការ receive managed |
| `udp` | `net` | ការអនុវត្ត `UdpDriver` ការ send/receive batch 64 包 USO/URO ECN |
| `uds` | `net` | ការអនុវត្ត `UdsDriver` ការ encode ផ្លូវ `AF_UNIX` និងការ recycle ផ្លូវ stale |
| `fs` | គ្មាន | `WinFile` `IoRingSummary` ការអនុវត្ត `FsDriver` ការ probe `IoRing` និង `FsOffload` |
| `signal` | គ្មាន | `WinSignal` ការអនុវត្ត `SignalDriver` `simulate_ctrl_event` |

ពេលបើក `fs` និង `tcp` ជាមួយគ្នា `WinDriver` អនុវត្ត `SendFileDriver` បន្ថែម ហើយផ្តល់ `send_file_handle` និង `send_file_raw` ប្រើ `TransmitFile` ដើម្បីបញ្ចប់ការផ្ទេរពី file ទៅ socket។

## រចនាសម្ព័ន្ធភស្សាថ្នាក់

- `src/lib.rs`៖ ការរៀបចំ module feature gate និង public export នៅ crate root។
- `src/error.rs`៖ `WinError` និង conversion ទៅ `io::Error`។
- `src/iocp.rs`៖ `WinPlatform` `WinDriver` `AuxDrain` slot table page address cache និង completion port harvest។
- `src/topo.rs`៖ `WinTopo` processor group និង NUMA probe `WinClock` `mono_now_ns`។
- `src/wake.rs`៖ 3-state wake flag និង `PostQueuedCompletionStatus` wake អនុវត្ត `WinWake`។
- `src/ioring.rs`៖ `IoRing` dynamic loading `IoRingBridge` `IoRingSummary` និង wait completion packet association។
- `src/net.rs`៖ `UnboundSock` `WinSock` `WinBufPool` `WinManagedBuf` Winsock extension cache និង address encoding។
- `src/tcp.rs`៖ ការអនុវត្ត `TcpDriver` `AcceptEx`/`ConnectEx` ការ send/receive វ៉ិចទ័រ ការ receive managed និង `TransmitFile`។
- `src/udp.rs`៖ ការអនុវត្ត `UdpDriver` ការ send/receive batch USO/URO control message និង per-packet fallback។
- `src/uds.rs`៖ ការអនុវត្ត `UdsDriver` ការ encode អាសយដ្ឋាន local និងការ recycle ផ្លូវ stale។
- `src/fs.rs`៖ `WinFile` `FsDriver` `SendFileDriver` `FsOffload` និង Overlapped file primitives។
- `src/signal.rs`៖ ការ subscribe console event និង `WinSignal`។
- `examples/wake_cancel.rs`៖ ការបង្ហាញ cross-thread wake ការ drain 辅助 ការ staging submit និង idle reclamation។

## ការប្រើប្រាស់ និង interface

ខាងក្រោមជា complete runnable example ដែលត្រូវនឹង `examples/wake_cancel.rs`៖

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

### មូលដ្ឋាន driver និង cross-thread wake

- `WinPlatform` អនុវត្ត `Platform` `probe_topo` ត្រឡាប់ `WinTopo` `new_driver` បង្កើត `Rc<WinDriver>` ដែល bind ទៅ current thread និង `WinWake` ដែលអាច pass តាម thread បាន។ `WinDriver::new` មានសម្មតិកម្មពេលប្រើប្រាស់។
- `WinDriver` អនុវត្ត `IoDriver`៖ `flush_submit` ជាដើម drain 辅助 source និង signal delivery ពេលបើក `fs` ទើប flush ring queue បន្ទាប់។ `submit_wait(None)` រង់ចាំ completion wake ឬ signal `Some(d)` កំណត់ពេលរង់ចាំ zero duration គ្រាន់តែ harvest ម្តង់ មួយ blocking។ `reclaim_idle` ទាញ idle slot page orphan payload និង stale weak hooks វិញ។ បន្ថែមផ្តល់ `has_dirty_reclaim` `raw_poll_handle` និង `local_wake`។
- `WinDriver` មាន `cfg` `iocp_raw` `register_reclaim` `wake_event_cnt` `live_slot_cnt` `live_page_cnt` `orphan_cnt` `register_aux_drain` និង `nop` ដោយខ្លួន ឯក ឯង។ ពេលបើក `net` បន្ថែម `wsa_ext_query_cnt`។
- `AuxDrain::drain` ត្រឡាប់ចំនួន item ដែលបាន process ក្នុង round បច្ចុប្បន្ន។ `submit_wait` ធ្វើ drain registered source ម្តង់ មួយ មុនចូ
- `WinWake` អនុវត្ត `RemoteWake` `wake` អាច call បានពី thread ណាមួយ។ ពេល handle បាន close ហើយ ការ call ប្រែជា no-op។ ពេល target loop កំពុង run ឬមាន pending notification គ្រាន់តែប្តូរ shared flag តែពេល target idle ទើប post wake record។ `post_cnt` រាប់ចំនួន post ដែលចូល kernel មែន។

### ការ probe ទំព្រនានា និងកម្មនាឡិកា

- `WinTopo` អនុវត្ត `Topology` អាន processor core NUMA node និង processor group ចម្រាញ់តាម group ដែល process អាចប្រើបាន ហើយ sort `allowed_cpu_li` តាម node ពិសោធចម្បង ហើយទៀន។ `pin_current` ប្រើ group affinity ដើម្បី bind current thread `pin_verify` អានត្រឡប់ group លេខ និង mask ដើម្បី verify។
- `WinClock` អនុវត្ត `Clock` `now_ns` និង `mono_now_ns` គឺអាន performance counter ដូចគ្នា។ ប្រេកង់ត្រូវបានអាន និង cache តែពេល query ដំបូង ការបម្លែងប្រើ 128-bit intermediate value ដើម្បីជៀសវាង overflow។
- Module `platform` មានតែនៅពេល build Windows ឯក ឯង `IS_NATIVE` គឺ true ជានិច្ច។

### Socket ទូទៅ និង buffer

ត្រូវបើក feature `net`។

- `UnboundSock` ក្រមួត descriptor ដែលមិនទាន់ត្រូវបាន assign ទៅ loop ណាមួយ អនុវត្ត `AsRawSocket` និង `AsSocket` អាច use `domain` `sock_type` ដើម្បីមើល protocol family និង type ហើយអាច migrate តាម value ឆ្លង thread បាន។
- `WinSock` គឺ socket ដែលត្រូវបាន adopt ដោយ loop រួចហើយ ផ្តល់ `raw_socket` `raw_handle` `domain` `sock_type` `skip_iocp_on_success` និង `is_bound` អនុវត្ត `AsRawSocket` ពេលបើក `tcp` បន្ថែមអនុវត្ត `AsKtlsFd`។ ពេល destruct ជាដើម cancel ប្រតិបត្តិការកំពុងធ្វើទាំងអស់នៅ handle នោះ រួច close descriptor។
- `WinBufPool` ផ្តល់ `buf_cap` `buf_len` `live_block_cnt` `total_arena_cnt` និង `mapped_byte_cnt`។ `WinManagedBuf` ផ្តល់ `len` `cap` `is_empty` `class` `as_slice` ហើយអនុវត្ត `Deref<[u8]>` និង `AsRef<[u8]>`។
- `WinDriver` អនុវត្ត `NetDriver` ផ្តល់ `sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` និង `sock_close`។ Socket ទាំងអស់ត្រូវបាន open ជា overlapping មិន inherit ហើយដាក់ non-blocking។ ពេល adopt bind ទៅ port នៃ loop បច្ចុប្បន្ន ហើយ apply address reuse `TCP_NODELAY` send/recv buffer និង `IPV6_V6ONLY` តាម `SockCfg`។

### TCP transfer

- ពេលបើក feature `tcp` `WinDriver` អនុវត្ត `TcpDriver`៖ `tcp_bind` `tcp_listen` `tcp_local_addr` `tcp_peer_addr` `tcp_set_nodelay` `tcp_accept_unbound` `tcp_connect` `tcp_connect_with` `tcp_recv` `tcp_recv_managed` `tcp_recv_vec` `tcp_send` `tcp_send_zc` `tcp_send_vec` និង `tcp_shutdown`។
- `tcp_accept_unbound` ប្រើ `AcceptEx` ដើម្បី accept ដែល descriptor ថ្មីត្រូវបាន open ក្រៅ port អាច migrate ទៅ core ផ្សេង រួច adopt បាន។ `tcp_connect` និង `tcp_connect_with` ប្រើ `ConnectEx` ដើម្បី establish connection ដែលមួយក្រោយផ្ញើប៉ាខដំបូងរួមជាមួយ handshake។
- ការ send/recv vector មានដែន 16 inline `WSABUF` លើសពីនោះ move ទៅ heap។ `tcp_send_zc` ដូច `tcp_send` overlapping send ខ្លួនឯងមិន copy caller buffer ទៀត។
- `tcp_recv_managed` ប្រើ zero-byte `WSARecv` រង់ចាំ readable អាន `FIONREAD` រួច borrow មួយ block ពូជខ្នាតតូចបំផុតតាម hint។ ពេល data ត្រូវបានអ្នកអានផ្សេងយក ទូលបង្វែរ block ពូជ រួចរង់ចាំឡើងវិញ។
- ពេលបើក `fs` និង `tcp` ជាមួយគ្នា `WinDriver::send_file_handle` និង `SendFileDriver::send_file_raw` ប្រើ `TransmitFile` ដើម្បីដឹកជា chunk ដែនឥតខ្ចប់មួយ chunk 0x7FFF_FFFE bytes។ ពេល file បញ្ចប់មុន ត្រឡប់ចំនួន bytes ដែលបាន send។

### UDP batch ការ និង segmentation

ត្រូវបើក feature `udp`។

- `WinDriver` អនុវត្ត `UdpDriver` រួមទាំង sync config (`udp_bind` `udp_connect` `udp_local_addr` `set_gro` `gso_max_seg` `set_tos_ecn`) async single-packet និង batch send/recv (`udp_recv_from` `udp_send_to` `udp_recv_batch` `udp_send_batch` `udp_send_gso`) និង non-blocking fast path (`try_recv_from` `try_send_to` `try_recv_batch` `try_send_batch` `try_send_gso`)។
- ដែនឥតខ្ចប់មួយ batch ជា 64 datagrams ការ send ចំណាត់បានច្រើនបំផុត 512 segments។ `gso_max_seg` អាន `UDP_SEND_MSG_SIZE` ដើម្បីពិនិត្យមើលថា provider គាំទ្រ USO ឬទេ គាំទ្រ ត្រឡប់ payload budget ទាំងអស់ មិនគាំទ្រ ត្រឡប់ 1។ បរាជ័យមិនគាំទ្រ segmentation ឬលើសដែន ក្លិនត្រឡប់ per-packet send ដោយស្វ័យប្រវត្តិ។
- `set_gro` បើក/បិទ receive-side coalescing តាមរយៈ `UDP_RECV_MAX_COALESCED_SIZE`។ Provider មិនអាចប្រើបាន ចោល setting នេះ។ ការ control buffer នៃ receive message ត្រូវបាន verify តាម length និង offset ម្តងមួយ ពេល truncation ឬ corruption ឈប់ decode។
- `set_tos_ecn` សរសេរ `IP_TOS` សម្រាប់ IPv4 សរសេរ `IPV6_TCLASS` សម្រាប់ IPv6។ ខាង receive យក bit ពីរខ្លះបំផុតពី traffic class ដែល attach តាមរយៈ `IP_RECVTOS` ឬ `IPV6_RECVTCLASS` ជា ECN code point។
- Datagram socket ពេល adopt ប្រើ `SIO_UDP_CONNRESET = FALSE` ដើម្បីទប់ ICMP port unreachable មិនបង្ហាញជា `WSAECONNRESET` នៅពេល receive បន្ទាប់។ ពេលជាមួយគ្នាបើក `IP_RECVTOS` សម្រាប់ IPv6 បន្ថែមបើក `IPV6_RECVTCLASS` និង `IP_RECVTOS`។

### Unix domain socket

ត្រូវបើក feature `uds`។

- `WinDriver` អនុវត្ត `UdsDriver` ផ្តល់ `uds_bind` `uds_listen` `uds_accept_unbound` `uds_connect` `uds_recv` `uds_send` និង `uds_shutdown`។
- Path ត្រូវតែជា filesystem path ដែលអាច encode ជា UTF-8 បាន។ Path ទទេ abstract name ដែល byte ដំបូងជា NUL NUL កណ្តាល និង length ដែលរួមនឹង trailing NUL មិនដាក់វេចខ្ចប់នៅ `sun_path` ត្រូវបាន reject។
- Windows ទាមទារថា target socket នៃ `ConnectEx` ត្រូវមាន local address មុន ដូច្នេះ client ត្រូវ bind three-byte empty address មុន។ `AcceptEx` ពេល accept ម្តងមួយ ឃ្លុះ address storage ពេញលេញសម្រាប់ទាំងពីរ ដង ប្រមាណ ក្នុង documentation ទាមទារ។
- `uds_bind` ពេលជួប `WSAEADDRINUSE` ពិនិត្យ entry នោះ៖ តែ socket file ដែលនៅជា reparse point ហើយ probe connect ត្រឡប់ `WSAECONNREFUSED` ទើបត្រូវបាន delete រួច retry។ Active listener ធម្មតា file ឌីរេចទី ឬ symbolic link ឈុននៅដដែល។

### ប្រតិបត្តិការ file និង zero-copy send

ត្រូវបើក feature `fs`។

- `WinFile` អនុវត្ត `AsRawHandle` និង `Debug`។ Handle ត្រូវបាន save ជា `Rc<OwnedHandle>` ប្រតិបត្តិការកំពុងធ្វើ មួយមួយ ម្នាក់កាន់ clone របស់ខ្លួន ពេល cancel future ហើយ drop value ទើប last holder ជាអ្នក close។
- `WinDriver` អនុវត្ត `FsDriver`៖ `direct_supported` `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` រួមទាំង `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`។
- `file_read_at` និង `file_write_at` submit ទៅ `IoRing` ពេលអាចប្រើបាន append write និង file handle មិនគាំទ្រ ប្តូរទៅ Overlapped។ `file_sync` ជាចម្បងប្រើ ring flush បរាជ័យ ទើបផ្តល់ឱ្យ `FsOffload`។ `file_set_len` និង `file_alloc` ប្រើ `SetFileInformationByHandle` ជា `FileEndOfFileInfo` និង `FileAllocationInfo` ដំណើរការបន្ទាប់ពន្លាវ reservation មិនកាត់បន្ថយ។ `file_advise` មិនប្តូរ data គ្រាន់តែត្រឡប់ success។
- `overlapped_read_at` និង `overlapped_write_at` បង្ខំឱ្យទៅ completion port path ដើម្បីងាយ pin fallback branch ក្នុង kernel ដែលគាំទ្រ ring ដើម្បី verify។ `fs_offload_pending_cnt` និង `fs_offload_orphan_cnt` observe ការងារមិនទាន់បញ្ចប់ និងបាន cancel ប៉ុន្តែមិនទាន់ harvest។
- `FsOffload` start ពេល blocking file call ដំបូង single-thread ដំណើរការ open sync ប្តូរ length pre-allocate metadata និង directory ប្រតិបត្តិការ។ ការងារមកតាម channel លទ្ធផលបញ្ចប់ និង wake ម្តងមួយ ត្រឡប់ loop ពេល loop exit ជាដើម close channel រួចរង់ចាំ thread បញ្ចប់។
- `ioring_info` ត្រឡប់ `Option<IoRingSummary>` ដែល `version` `sq_size` `cq_size` រួមទាំង `can_read` `can_write` `can_flush` `can_cancel` ពណ៌នា ring បច្ចុប្បន្ន។ `ioring_sentinel_cnt` និង `ioring_cqe_cnt` រាប់ wake record និង completion item។ ពេល ring មិនអាចប្រើបាន ប្រតិបត្តិការទាំងអស់នៅ Overlapped fallback។

### គម្រោន console

ត្រូវបើក feature `signal`។

- `WinSignal` ជា subscription handle សម្រាប់ console event `WinDriver` អនុវត្ត `SignalDriver`៖ `signal_supported` ត្រឡប់ `SignalSet::SHUTDOWN` គ្របដណ្តប់ interrupt exit close logoff និង terminate (`CTRL_CLOSE_EVENT` map ទៅ `SignalKind::Close` ចំណែង `SignalKind::Hangup` មានតែ Unix ផ្តល់ នៅទីនេះត្រឡប់មិនគាំទ្រ)។ `signal_open` verify ចំណុបដែលបាន request `signal_next` រង់ចាំ投递ក្រោយ។ Handle ត្រឹមតែ weak reference ទៅ loop ដែលត្រូវការ ពេល loop destroy ហើយ call ត្រឡប់ error។ ប្រើ handle នេះតាមរយៈ driver នៃ loop ផ្សេង ត្រូវបាន reject `signal_close` idempotent release ការ subscribe។ មុន open handle ថ្មី ជាដើម harvest 投递ដែលមានពីមុន ព្រឹត្តិការណ៍មិន replay ទៅលើវាទេ។

### Cross-build មិនមែន Windows

លើ target មិនមែន Windows មិន compile ម៉ូឌុល driver network file និង signal ទេ គ្រាន់តែ export `WinError` និង `From<WinError> for io::Error` ម៉ូឌុល `platform` ក៏មិនមានដែរ។ Workspace ខាងលើ ដូច្នេះអាចធ្វើ cross-platform compile និង check បានលើ Linux macOS ជាដើម។
