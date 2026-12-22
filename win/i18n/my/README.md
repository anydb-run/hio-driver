[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime ၏ Windows backend၊ MSVC toolchain အတွက် support ပြုလုပ်ထားပြီး၊ completion port နှင့် Windows 11 `IoRing` ပေါ်တွင် တိုက်ရိုက်အခြေခံကာ၊ single-core execution loop သို့ processor group topology၊ cross-thread wakeup၊ TCP၊ UDP၊ Unix domain socket နှင့် file primitive များကို ဆောင်ရွက်ပေးသည်။

Windows completion port မှာ event type မခွဲခြားဘဲ၊ wait တစ်ကြိမ်ဖြင့် completion record များကို တစ်ပြိုင်နက် harvest လုပ်နိုင်သည်။ `hio_win` သည် loop တစ်ခုစီအတွက် concurrency 1 ရှိသော private port ထုတ်လုပ်ပြီး၊ submit၊ harvest နှင့် wakeup များကို thread တစ်ခုတည်းတွင် ပေါင်းစပ်ထားသည်။ logical processor ၆၄ ကျော်လျှင် affinity ကို processor group အလိုက် encode လုပ်သည်။ File layer သည် Windows 11 ပေါ်တွင် `IoRing` completion event များကို `NtAssociateWaitCompletionPacket` မှတစ်ဆင့် port အစဉ်ထဲ ပေါင်းစည်းပေးပြီး၊ kernel ခေဟနှင့် support မပြုလုပ်သော operation များအတွက် Overlapped သို့ fallback ပြုလုပ်သည်။

## အဓိက ထင်ရှားချက်များ

- Multi-processor group: `WinTopo` သည် `GetLogicalProcessorInformationEx` ဖင့် processor core၊ NUMA node နှင့် group affinity ကို ဖတ်တင်ပြီး၊ `GetProcessGroupAffinity` ဖင့် process ၏ မသုံးနိုင်သော processor များကို filter လုပ်သည်။ CPU identifier ကို `group number << 6 | intra-group bit` အဖြစ် encode လုပ်ပြီး၊ placement ပြုလုပ်သောအခါ `SetThreadGroupAffinity` ကို call လုပ်သည်။
- Zero-allocation completion slot: in-flight operation တစ်ခုစီသည် ၆၄ byte၊ cache-line aligned slot တစ်ခုကို ဖြင့်အသုံးပြုသည်။ ယင်း၏ ပထမ ၃၂ byte သည် ၆၄-bit `OVERLAPPED` ကို အပြည့်အဝ cover လုပ်ပြီး၊ kernel မှ ပြန်ပို့သော address သည် slot address ဖြစ်သည်။ 4KB page base address cache သည် address ကို slot သို့ ပြန်လည် resolve လုပ်ပေးပြီး၊ foreign သို့မဟုတ် stale address များကို dereference မလုပ်ဘဲ တိုက်ရိုက် discard လုပ်သည်။ `GetQueuedCompletionStatusEx` တစ်ကြိမ်အတွက် record ၂၅၆ ခုအထိ harvest လုပ်နိုင်သည်။
- No-syscall wakeup: `WinWake` သည် running၊ notified၊ idle ဟူသော state ၃စဉ်ရှိ shared flag ဖင့် sender နှင့် target loop ကို coordinate လုပ်သည်။ target loop က running သို့မဟုတ် pending notification ရှိနေသည့်အခါ atomic flag ပုံသက်သာပြောင်းလဲပြီး၊ target က idle သို့ရောက်မှသာ `PostQueuedCompletionStatus` ဖင့် wakeup record မျှလ်သည်။
- Extended pointer lazy resolution: `AcceptEx`၊ `GetAcceptExSockaddrs`၊ `ConnectEx`၊ `TransmitFile`၊ `WSARecvMsg`၊ `WSASendMsg` တို့သည် address family အလိုက် loop တစ်ခုစီတွင် query ၁ကြိမ်တည်း ပြုလုပ်ပြီး result ကို cache လုပ်သည်၊ fail သည်လည်း cache လုပ်သည်။ initialization အချိန်တွင် `XP1_IFS_HANDLES` ဖင့် address family များကို probe လုပ်ပြီး၊ support ပြုလုပ်သောအခါ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` နှင့် `FILE_SKIP_SET_EVENT_ON_HANDLE` ကို set လုပ်ကာ၊ synchronous completion မှာ record မမျှတတော့တည်း။
- Managed receive: `tcp_recv_managed` သည် စတင်အဖြစ် zero-byte `WSARecv` ဖင့် readable ဖြစ်သည်ကို ချိန်ခေါ်စောင့်ကြည့်ပြီး၊ buffer မသုံးဘဲ။ ထို့နောက် `FIONREAD` ဖင့် readable byte သဏ္ဉာန်ကို ဖတ်ပြီး၊ hint အရ အနီးစပ်ဆုံး size class ကို borrow လုပ်ကာ တစ်ကြိမ်တည်း ပြန်ဖတ်သည်။
- UDP segmentation and coalescing: `UDP_SEND_MSG_SIZE` သည် sender-side segmentation (USO) ကို ဖွင့်လှစ်ပေးပြီး၊ ကြိမ်တစ်ကြိမ်အတွက် segment ၅၁၂ ခုအထိ၊ IPv4 payload limit ၆၅၅၀၇ byte၊ IPv6 မှာ ၆၅၄၈၇ byte ဖြစ်သည်။ `UDP_RECV_MAX_COALESCED_SIZE` သည် receiver-side coalescing (URO) ကို ဖွင့်ပေးပြီး၊ `UDP_COALESCED_INFO` နှင့် traffic class ကို `WSAMSG` control buffer မှ boundary check ပြုလုပ်ကာ decode လုပ်သည်။ socket adoption အချိန်တွင် `SIO_UDP_CONNRESET` ဖင့် ICMP port unreachable error report ကို ပိတ်ထားသည်။
- Unix domain socket: Windows 10 စတင်၍ `AF_UNIX` stream socket ကို support ပြုလုပ်ထားပြီး၊ path ကို UTF-8 encoding ဖင့် encode လုပ်ကာ NUL ဖင့် ကွတ်သည်။ empty path၊ abstract name၊ internal NUL နှင့် over-length path များကို reject လုပ်သည်။ client connect ပြုလုပ်ရန် အဓိကမှ ၃-byte empty address သို့ bind လုပ်ရသည်။ `WSAEADDRINUSE` ဖစ်သောအခါ reparse point ဖစ်နေဆဲဖြစ်ပြီး probe connection က `WSAECONNREFUSED` ပြန်လျှင် stale socket file သာ လွှဲချသည်။
- File and directory primitives: Windows 11 ၏ `IoRing` သည် seek-based read/write နှင့် flush ကို ဆောင်ရွက်ပြီး၊ append write၊ metadata operation နှင့် kernel ခေဟအတွက် Overlapped ကို သုံးသည်။ open timeout path၊ length truncation၊ directory enumeration စသည်ဖြင့် blocking call များကို first use တွင် စတင်သော single-threaded `FsOffload` သို့ မอบပေးသည်။ `TransmitFile` သည် file range ကို socket သို့ မှီးပို့ပြီး၊ ကြိမ်တစ်ကြိမ်အတွက် limit 0x7FFF_FFFE byte ဖစ်သည်။

## Feature gate များ

| Feature အမည် | Cascade ဖွင့်သော | အသစ်ရသော capability |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Default empty feature | မရှိ | `WinPlatform`၊ `WinDriver`၊ `WinWake`၊ `WinTopo`၊ `WinClock`၊ `mono_now_ns`၊ `AuxDrain`၊ `WinError` |
| `net` | မရှိ | `UnboundSock`၊ `WinSock`၊ `WinBufPool`၊ `WinManagedBuf`၊ `NetDriver` implementation |
| `tcp` | `net` | `TcpDriver` implementation၊ `AcceptEx`/`ConnectEx` connection၊ vector I/O၊ managed receive |
| `udp` | `net` | `UdpDriver` implementation၊ ၆၄ packet batch I/O၊ USO/URO၊ ECN |
| `uds` | `net` | `UdsDriver` implementation၊ `AF_UNIX` path encoding နှင့် stale path reclamation |
| `fs` | မရှိ | `WinFile`၊ `IoRingSummary`၊ `FsDriver` implementation၊ `IoRing` detection နှင့် `FsOffload` |
| `signal` | မရှိ | `WinSignal`၊ `SignalDriver` implementation၊ `simulate_ctrl_event` |

`fs` နှင့် `tcp` ကို တစ်ပြိုင်နက် ဖွင့်လျှင်၊ `WinDriver` သည် `SendFileDriver` ကို addition ဖင့် implement လုပ်ပြီး၊ `send_file_handle` နှင့် `send_file_raw` ကို supply လုပ်ကာ၊ `TransmitFile` ဖင့် file-to-socket transfer ကို ပြီးဆုံးစေသည်။

## File layout

- `src/lib.rs`：module organization၊ feature gating နှင့် crate root public export။
- `src/error.rs`：`WinError` နှင့် `io::Error` သို့ conversion။
- `src/iocp.rs`：`WinPlatform`၊ `WinDriver`၊ `AuxDrain`၊ slot table၊ page address cache နှင့် completion port harvesting။
- `src/topo.rs`：`WinTopo`၊ processor group နှင့် NUMA detection၊ `WinClock`၊ `mono_now_ns`။
- `src/wake.rs`：state ၃စဉ်ရှိ wakeup flag နှင့် `PostQueuedCompletionStatus` wakeup၊ `WinWake` implementation။
- `src/ioring.rs`：`IoRing` dynamic loading၊ `IoRingBridge`၊ `IoRingSummary` နှင့် wait completion packet association။
- `src/net.rs`：`UnboundSock`၊ `WinSock`၊ `WinBufPool`၊ `WinManagedBuf`၊ Winsock extension cache နှင့် address encoding။
- `src/tcp.rs`：`TcpDriver` implementation၊ `AcceptEx`/`ConnectEx`၊ vector I/O၊ managed receive နှင့် `TransmitFile`။
- `src/udp.rs`：`UdpDriver` implementation၊ batch I/O၊ USO/URO control message နှင့် per-packet fallback。
- `src/uds.rs`：`UdsDriver` implementation၊ local address encoding နှင့် stale path reclamation။
- `src/fs.rs`：`WinFile`၊ `FsDriver`၊ `SendFileDriver`၊ `FsOffload` နှင့် Overlapped file primitives。
- `src/signal.rs`：console event subscription နှင့် `WinSignal`။
- `examples/wake_cancel.rs`：cross-thread wakeup၊ auxiliary drain၊ staged submit နှင့် idle reclamation demonstration။

## Usage and interface

အောက်ပါ full runnable example သည် `examples/wake_cancel.rs` နှင့် correspondence ရှိသည်：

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

### Basic driver and cross-thread wakeup

- `WinPlatform` သည် `Platform` ကို implement လုပ်ပြီး၊ `probe_topo` သည် `WinTopo` ကို ပြန်ဆို့ကာ၊ `new_driver` သည် current thread ကို bind လုပ်ထားသော `Rc<WinDriver>` နှင့် cross-thread passable `WinWake` ကို create လုပ်သည်။ `WinDriver::new` သည် equivalent အဖြစ် သုံးနိုင်သည်။
- `WinDriver` သည် `IoDriver` ကို implement လုပ်သည်: `flush_submit` သည် auxiliary source နှင့် signal delivery ကို စတင်အဖြစ် drain လုပ်ပြီး၊ `fs` ကို ဖွင့်ထားလျှင် ring buffer ကို flush လုပ်သည်။ `submit_wait(None)` သည် completion၊ wakeup သို့မဟုတ် signal အထိ စောင့်ပြီး၊ `Some(d)` သည် wait duration ကို limit လုပ်ကာ၊ zero duration အတွက် non-blocking harvest တစ်ကြိမ်သာ လုပ်သည်။ `reclaim_idle` သည် idle slot pages၊ orphan loads နှင့် stale weak hooks များကို reclaim လုပ်သည်။ ထို့အပြင် `has_dirty_reclaim`၊ `raw_poll_handle` နှင့် `local_wake` ကို ထုတ်ပေးသည်။
- `WinDriver` သည် built-in `cfg`၊ `iocp_raw`၊ `register_reclaim`၊ `wake_event_cnt`၊ `live_slot_cnt`၊ `live_page_cnt`၊ `orphan_cnt`၊ `register_aux_drain`၊ `nop` နှင့် `nop_with_buf` ကို ပေးအပ်ထားပြီး၊ `net` ကို ဖွင့်လျှင် `wsa_ext_query_cnt` ကို ထပ်မံထုတ်ပေးသည်။
- `AuxDrain::drain` သည် round တစ်ခုအတွက် process လုပ်ထားသော entry သဏ္ဉာန်ကို ပြန်ဆို့သည်။ `submit_wait` သည် kernel သို့ ဝင်ရမယ့်အချိန်နှင့် return လုပ်ပြီးနောက် တစ်ခုချင်းစီ registered source ကို drain လုပ်သောကြောင့်၊ core thread မှ push လုပ်သော entries များကို timer မစောင့်ဘဲ ရရှိနိုင်ပြီး၊ သာခြား thread များမှ push လုပ်သော entries များက wakeup နှင့် ပြန်လည်ရောက်ရှိသည်။
- `WinWake` သည် `RemoteWake` ကို implement လုပ်ပြီး၊ `wake` ကို thread မည်သည့်အရာတွင်မဆို call လုပ်နိုင်သည်။ handle ပိတ်ထားပြီးနောက် call သည် no-op ဖစ်သွားပြီး၊ target loop က running သို့မဟုတ် pending notification ရှိနေလျှင် shared flag ပုံသက်သာပြောင်းလဲပြီး၊ target idle သို့မှသာ wakeup record မျှလ်သည်။ `post_cnt` သည် kernel သို့ တစ်ရိုးတမ်း ဝင်ရောက်သော post ကိရိယာသဏ္ဉာန်ကို count လုပ်သည်။

### Topology detection and clock

- `WinTopo` သည် `Topology` ကို implement လုပ်ပြီး၊ processor core၊ NUMA node နှင့် processor group များကို ဖတ်တင်ကာ၊ process ၏ available groups အရ filter လုပ်ပြီး၊ node၊ physical core၊ number အရ `allowed_cpu_li` ကို sort လုပ်သည်။ `pin_current` သည် group affinity ဖင့် current thread ကို bind လုပ်ပြီး၊ `pin_verify` သည် group number နှင့် mask ကို ပြန်ဖတ်ကာ verify လုပ်သည်။
- `WinClock` သည် `Clock` ကို implement လုပ်ပြီး၊ `now_ns` နှင့် `mono_now_ns` နှစ်ခုလုံးက performance counter ကို ဖတ်တင်သည်။ frequency သည် initial query တွင်သာ ဖတ်တင်ပြီး cache လုပ်ကာ၊ conversion အတွက် 128-bit intermediate value သုံး၍ overflow ကို ခြင်းကွင်းသည်။
- `platform` module သည် Windows build တွင်သာ ရှိပြီး၊ `IS_NATIVE` သည် အမြဲ true ဖစ်သည်။

### General sockets and buffers

`net` feature ကို ဖွင့်ရမည်။

- `UnboundSock` သည် loop တစ်ခုတည်းနှင့် မသက်ဆိုင်သေးသော descriptor ကို wrap လုပ်ပြီး၊ `AsRawSocket` နှင့် `AsSocket` ကို implement လုပ်ကာ၊ `domain`၊ `sock_type` ဖင့် protocol family နှင့် type ကို စစ်ဆေးနိုင်ပြီး၊ cross-thread pass-by-value migration ဖင့် သုံးနိုင်သည်။
- `WinSock` သည် loop ၏ adoption ရပြီးသော socket ဖစ်ပြီး၊ `raw_socket`၊ `raw_handle`၊ `domain`၊ `sock_type`၊ `skip_iocp_on_success` နှင့် `is_bound` ကို supply လုပ်ကာ၊ `AsRawSocket` ကို implement လုပ်သည်။ `tcp` ကို ဖွင့်လျှင် `AsKtlsFd` ကို ထပ်မံ implement လုပ်သည်။ destructor တွင် handle ၏ in-flight operation များလုံးကို စတင်အဖြစ် cancel လုပ်ပြီး၊ ထို့နောက် descriptor ကို close လုပ်သည်။
- `WinBufPool` သည် `buf_cap`၊ `buf_len`၊ `live_block_cnt`၊ `total_arena_cnt` နှင့် `mapped_byte_cnt` ကို supply လုပ်ပြီး၊ `WinManagedBuf` သည် `len`၊ `cap`၊ `is_empty`၊ `class`၊ `as_slice` ကို supply လုပ်ကာ၊ `Deref<[u8]>` နှင့် `AsRef<[u8]>` ကို implement လုပ်သည်။
- `WinDriver` သည် `NetDriver` ကို implement လုပ်ပြီး၊ `sock_open`၊ `sock_adopt`၊ `sock_from_std_tcp`၊ `sock_from_std_udp`၊ `buf_pool_new` နှင့် `sock_close` ကို supply လုပ်သည်။ socket များလုံးကို overlapped၊ non-inheritable ဖင့် open လုပ်ပြီး non-blocking သို့ set လုပ်သည်။ adoption တွင် current loop port သို့ bind လုပ်ကာ၊ `SockCfg` အရ address reuse၊ `TCP_NODELAY`၊ send/receive buffer နှင့် `IPV6_V6ONLY` ကို apply လုပ်သည်။

### TCP transport

- `tcp` feature ကို ဖွင့်လျှင်၊ `WinDriver` သည် `TcpDriver` ကို implement လုပ်သည်: `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with`၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown`။
- `tcp_accept_unbound` သည် `AcceptEx` ဖင့် accept လုပ်ပြီး၊ new descriptor ကို port အပြင်တွင် open လုပ်ကာ၊ core အခြားသို့ migrate လုပ်ပြီးမှ adopt လုပ်နိုင်သည်။ `tcp_connect` နှင့် `tcp_connect_with` သည် `ConnectEx` ဖင့် connection တည်ဆောက်ပြီး၊ နောက်တစ်ခုက initial packet ကို handshake နှင့် အတူ ပို့စေသည်။
- Vector I/O သည် inline `WSABUF` ၁၆ ခုအထိ limit လုပ်ပြီး၊ ကျော်လွန်လျှင် heap သို့ move လုပ်သည်။ `tcp_send_zc` သည် `tcp_send` နှင့် အတူတူပင်ဖြစ်ပြီး၊ overlapped send မှာ caller buffer ကို ထပ်မံ copy မလုပ်တော့တည်း။
- `tcp_recv_managed` သည် zero-byte `WSARecv` ဖင့် readable ဖစ်သောအထိ ချိန်ခေါ်စောင့်ကြည့်ပြီး၊ `FIONREAD` ကို ဖတ်ပြီး hint အရ minimum size pool block ကို borrow လုပ်သည်။ data ကို သာခြား reader များက ယူထားသွားသောအခါ pool block ကို ပြန်ထုတ်ပြီး ပြန်စောင့်သည်။
- `fs` နှင့် `tcp` ကို တစ်ပြိုင်နက် ဖွင့်လျှင်၊ `WinDriver::send_file_handle` နှင့် `SendFileDriver::send_file_raw` သည် `TransmitFile` ဖင့် chunk-by-chunk transfer လုပ်ပြီး၊ single chunk limit 0x7FFF_FFFE byte ဖစ်သည်။ file ကို အဓိကက ပြီးဆုံးလျှင် sent byte သဏ္ဉာန်ကို ပြန်ဆို့သည်။

### UDP batching and segmentation

`udp` feature ကို ဖွင့်ရမည်။

- `WinDriver` သည် `UdpDriver` ကို implement လုပ်ပြီး၊ synchronous configuration（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、async single-packet နှင့် batch I/O（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）နှင့် non-blocking fast path（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）တို့ကို ပါဝင်သည်။
- Batch တစ်ခုအတွက် limit datagram ၆၄ ခုဖြစ်ပြီး၊ segmentation send အတွက် segment ၅၁၂ ခုအထိဖြစ်သည်။ `gso_max_seg` သည် `UDP_SEND_MSG_SIZE` ကို ဖတ်တင်ပြီး provider သည် USO ကို support ပြုလုပ်သွားသို့မသွားသို့ကို သိရှိရမည်၊ support ပြုလုပ်လျှင် entire payload budget ကို ပြန်ဆို့ပြီး၊ မsupport လျှင် ၁ ကို ပြန်ဆို့သည်။ Segmentation မsupport လုပ်သော သို့မဟုတ် limit ကျော်သော error များသည် per-packet send သို့ auto-fallback လုပ်သည်။
- `set_gro` သည် `UDP_RECV_MAX_COALESCED_SIZE` ဖင့် receive-side coalescing ကို toggle လုပ်ပြီး၊ unavailable provider များက သဘောမထားဘူးလုပ်သည်။ Received message ၏ control buffer ကို length နှင့် offset အရ entry-by-entry verify လုပ်ပြီး၊ truncated သို့မဟုတ် corrupted လျှင် decode ကို ရပ်တန့်သည်။
- `set_tos_ecn` သည် IPv4 အတွက် `IP_TOS` ကို write လုပ်ပြီး၊ IPv6 အတွက် `IPV6_TCLASS` ကို write လုပ်သည်။ Receiver side သည် `IP_RECVTOS` သို့မဟုတ် `IPV6_RECVTCLASS` မှ attached traffic class တွင် low ၂ bits များကို ECN codepoint အဖြစ် take လုပ်သည်။
- Datagram socket များကို adoption အချိန်တွင် `SIO_UDP_CONNRESET = FALSE` ဖင့် ICMP port unreachable ကို subsequent receive တွင် `WSAECONNRESET` အဖြစ် ပေါ်ထွန်းလျက် ပိတ်ထားပြီး၊ `IP_RECVTOS` ကို တစ်ပြိုင်နက်ဖွင့်ကာ၊ IPv6 အတွက် `IPV6_RECVTCLASS` နှင့် `IP_RECVTOS` ကို ထပ်မံဖွင့်သည်။

### Unix domain socket

`uds` feature ကို ဖွင့်ရမည်။

- `WinDriver` သည် `UdsDriver` ကို implement လုပ်ပြီး၊ `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` ကို supply လုပ်သည်။
- Path သည် UTF-8 encoding နှင့် filesystem path အဖြစ် encode လုပ်နိုင်ရမည်၊ empty path၊ first-byte NUL ဖစ်သော abstract name၊ internal NUL၊ ending NUL ဖင့် `sun_path` တွင် နေရာမဝင်သော length များကို reject လုပ်သည်။
- Windows က `ConnectEx` ၏ target socket သည် local address ရှိရန် ဖစ်စေသောကြောင့်၊ client သည် ၃-byte empty address သို့ bind လုပ်ရသည်။ `AcceptEx` သည် receive တစ်ကြိမ်အတွက် both sides ၏ complete address storage နှင့် documentation အရ margin ကို reserve လုပ်သည်။
- `uds_bind` သည် `WSAEADDRINUSE` ကို တွေ့သောအခါ entry ကို check လုပ်သည်။ reparse point ဖစ်နေဆဲဖြစ်ပြီး probe connection က `WSAECONNREFUSED` ပြန်သော socket file သာ delete လုပ်ပြီး retry လုပ်သည်။ Active listener၊ regular file၊ directory နှင့် symlink များကို original state တွင် ထားရှိသည်။

### File operations and zero-copy send

`fs` feature ကို ဖွင့်ရမည်။

- `WinFile` သည် `AsRawHandle` နှင့် `Debug` ကို implement လုပ်သည်။ Handle သည် `Rc<OwnedHandle>` ဖင့် store လုပ်ထားပြီး၊ in-flight operation တစ်ခုစီက သက်ဆိုင်ရာ clone ကို hold လုပ်ကာ၊ cancel future နှင့် value ကို drop လုပ်ပြီးနောက်လည်း final holder က close လုပ်သည်။
- `WinDriver` သည် `FsDriver` ကို implement လုပ်သည်: `direct_supported`၊ `file_open`၊ `file_read_at`၊ `file_write_at`၊ `file_sync`၊ `file_set_len`၊ `file_alloc`၊ `file_advise`၊ `file_stat`၊ `file_close`၊ ထို့အပြင် `fs_stat`၊ `fs_mkdir`၊ `fs_mkdir_all`၊ `fs_unlink`၊ `fs_rmdir`၊ `fs_rename`၊ `fs_sync_dir`၊ `fs_read_dir`။
- `file_read_at` နှင့် `file_write_at` သည် available ဖစ်သောအခါ `IoRing` တွင် submit လုပ်ပြီး၊ append write နှင့် support မပြုလုပ်သော file handle များသည် Overlapped သို့ ပြောင်းသွားသည်။ `file_sync` သည် ring flush ကို prioritize လုပ်ပြီး၊ fail လျှင် `FsOffload` သို့ မ
- `overlapped_read_at` နှင့် `overlapped_write_at` သည် completion port path ကို force လုပ်ပြီး၊ fallback branch ကို ring-supporting kernel ပေါ်တွင် pin လုပ်ကာ verify လုပ်ရန် လွယ်ကူစေသည်။ `fs_offload_pending_cnt` နှင့် `fs_offload_orphan_cnt` သည် မပြီးဆုံးသောနှင့် cancel လုပ်ထားသော်လည်း harvest မပြုလုပ်ရသေးသော task များကို observe လုပ်သည်။
- `FsOffload` သည် initial blocking file call တွင် စတင်ကာ၊ single-thread အဖြစ် open၊ sync၊ length modification၊ preallocation၊ metadata နှင့် directory operations များကို execute လုပ်သည်။ Task များကို channel မှတစ်ဆင့် deliver လုပ်ပြီး၊ completion result နှင့် wakeup တစ်ကြိမ်ကို loop သို့ ပြန်ဆို့ကာ၊ loop exit တွင် channel ကို စတင်အစွဲ ပိတ်ပြီးမှ thread ကုန်ဆုံးသောအထိ စောင့်ကြည့်သည်။
- `ioring_info` သည် `Option<IoRingSummary>` ကို ပြန်ဆို့ပြီး၊ ၎င်းတွင် `version`、`sq_size`、`cq_size` နှင့် `can_read`、`can_write`、`can_flush`、`can_cancel` များက current ring ကို describe လုပ်သည်။ `ioring_sentinel_cnt` နှင့် `ioring_cqe_cnt` သည် wakeup records နှင့် completion entries များကို count လုပ်သည်။ Ring မavailable ဖစ်သောအခါ operation များလုံးသည် Overlapped fallback တွင် ပြန်လည်ရပ်တည်သည်။

### Console signals

`signal` feature ကို ဖွင့်ရမည်။

- `WinSignal` သည် console event subscription handle ဖစ်ပြီး၊ `WinDriver` သည် `SignalDriver` ကို implement လုပ်သည်: `signal_supported` သည် `SignalSet::SHUTDOWN` ကို ပြန်ဆို့ကာ၊ interruption၊ exit၊ close၊ logoff နှင့် termination ကို cover လုပ်သည်（`CTRL_CLOSE_EVENT` သည် `SignalKind::Close` သို့ map လုပ်ပြီး၊ `SignalKind::Hangup` သည် Unix မှသာ provide လုပ်ကာ၊ ဤနေရာတွင် unsupported ပြန်ဆို့သည်）။ `signal_open` သည် requested set ကို validate လုပ်ပြီး၊ `signal_next` သည် next delivery အထိ စောင့်သည်။ Handle သည် weak reference ဖင့် သက်ဆိုင်ရာ loop ကို hold လုပ်ပြီး၊ loop destroy ပြီးနောက် call သည် error ပြန်ဆို့သည်။ သာခြား loop ၏ driver မှတစ်ဆင့် handle ကို သုံးလျှင် reject လုပ်ပြီး၊ `signal_close` သည် idempotent အဖြစ် subscription ကို release လုပ်သည်။ New handle ကို open လုပ်ရန် အဓိကမှ historical deliveries များကို harvest လုပ်ပြီး၊ event များကို ၎င်းပေါ်တွင် replay မပြုလုပ်တော့တည်း။

### Non-Windows cross-compilation

Non-Windows target များအတွက် driver၊ network၊ file နှင့် signal modules များကို compile မပြုလုပ်ဘဲ၊ `WinError` နှင့် `From<WinError> for io::Error` ကိုသာ export လုပ်ပြီး၊ `platform` module မှာလည်း မရှိတော့တည်း။ ထို့ကြောင့် upper-level workspace သည် Linux၊ macOS စသော environment များတွင် cross-platform compilation နှင့် check များကို ပြီးစီးစေနိုင်သည်။
