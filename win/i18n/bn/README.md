[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio রানটাইমের উইন্ডোজ ব্যাকএন্ড, MSVC টুলচেইনের জন্য, কমপ্লিশন পোর্ট ও উইন্ডোজ 11 `IoRing`-এর সরাসরি ভিত্তিতে নির্মিত, সিঙ্গেল-কোর এক্সিকিউশন লুপে প্রসেসর গ্রুপ টপোলজি, ক্রস-থ্রেড ওয়েকআপ, TCP, UDP, Unix ডোমেইন সোকেট ও ফাইল প্রাইমিটিভ প্রদান করে।

উইন্ডোজের কমপ্লিশন পোর্ট ইভেন্টের ধরন আলাদা করে না, একটি রিটেইটে একসাথে একাধিক কমপ্লিশন রেকর্ড সংগ্রহ করা যায়। `hio_win` প্রতিটি লুপের জন্য কনকারেন্সি 1 বিশিষ্ট একটি প্রাইভেট পোর্ট তৈরি করে, সাবমিশন, হারভেস্ট ও ওয়েকআপকে একই থ্রেডে কেন্দ্রীভূত করে; লজিক্যাল প্রসেসর 64-এর বেশি হলে অ্যাফিনিটি প্রসেসর গ্রুপ অনুযায়ী এনকোড হয়। ফাইল লেয়ার উইন্ডোজ 11-এ `IoRing`-এর কমপ্লিশন ইভেন্টকে `NtAssociateWaitCompletionPacket`-এর মাধ্যমে একই পোর্টে একত্র করে, পুরনো কার্নেল ও সাপোর্ট করা না এমন অপারেশন Overlapped-এ ফিরে যায়।

## মূল বৈশিষ্ট্য

- মাল্টি-প্রসেসর গ্রুপ: `WinTopo` `GetLogicalProcessorInformationEx`-এর মাধ্যমে প্রসেসর কোর, NUMA নোড ও গ্রুপ অ্যাফিনিটি পড়ে, এবং `GetProcessGroupAffinity` ব্যবহার করে প্রসেসের জন্য উপলব্ধ নয় এমন প্রসেসর ছাঁটাই করে; CPU আইডি `গ্রুপ_নম্বর << 6 | গ্রুপ_এন্ডার_বিট` হিসেবে এনকোড, প্লেসমেন্টের সময় `SetThreadGroupAffinity` কল করা হয়।
- জিরো-অ্যালোকেশন কমপ্লিশন স্লট: প্রতিটি ইন-ফ্লাইট অপারেশন একটি 64 বাইটের, ক্যাশ-লাইন অ্যালাইনড স্লট দখল করে, প্রথম 32 বাইট ঠিক এক 64-বিট `OVERLAPPED`-কে কভার করে, কার্নেল থেকে ফিরে আসা ঠিকানাটিই স্লটের ঠিকানা; 4KB পেজ-বেস ঠিকানা ক্যাশ ঠিকানাটি স্লটে রিভার্স-ম্যাপ করে, বিদেশী বা মেয়াদোত্তীর্ণ ঠিকানা সরাসরি উপেক্ষা করা হয় ডি-রিফারেন্স ছাড়াই। একবার `GetQueuedCompletionStatusEx`-এ সর্বোচ্চ 256 রেকর্ড হারভেস্ট হয়।
- সিস্টেম কল ছাড়া ওয়েকআপ: `WinWake` রানিং, নোটিফাইড, আইডল—এই ত্রি-অবস্থার শেয়ার্ড ফ্ল্যাগ দিয়ে সেন্ডার ও টার্গেট লুপের সমন্বয় করে; টার্গেট লুপ চলাকালীন বা আগে থেকেই পেন্ডিং নোটিফিকেশন থাকলে শুধু অ্যাটমিক ফ্ল্যাগ পরিবর্তন হয়, কেবল টার্গেট আইডলে চলে গেলে `PostQueuedCompletionStatus` দিয়ে ওয়েকআপ রেকর্ড পোস্ট করা হয়।
- এক্সটেন্সন পয়েন্টার লে-রিজলিউশন: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg`—প্রতিটি ঠিকানা পরিবার অনুযায়ী প্রতি লুপে একবার অনুসন্ধান করে ফলাফল ক্যাশ করা হয়, ব্যর্থতাও ক্যাশ হয়। ইনিশিয়ালাইজেশনে `XP1_IFS_HANDLES` দিয়ে প্রতিটি ঠিকানা পরিবার প্‌robe করা হয়, সাপোর্ট থাকলে `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ও `FILE_SKIP_SET_EVENT_ON_HANDLE` সেট করা হয়, সিঙ্ক্রোনাস কমপ্লিশনে আর রেকর্ড পোস্ট হয় না।
- ম্যানেজড রিসিভ: `tcp_recv_managed` প্রথমে শূন্য-বাইট `WSARecv` দিয়ে রিডেবল অপেক্ষা করে, কোনো বুফার দখল করে না; এরপর `FIONREAD` দিয়ে রিডেবল বাইট সংখ্যা পড়ে, হিন্ট অনুযায়ী সবচেয়ে কাছের সাইজ ক্লাস বোর করে, একবারে পুরোটা পড়ে আনে।
- UDP সেগমেন্টেশন ও কোলেসেন্স: `UDP_SEND_MSG_SIZE` সেন্ড সাইড সেগমেন্টেশন (USO) প্রদান করে, একবারে সর্বোচ্চ 512 সেগমেন্ট, IPv4 পেইলড সীমা 65507 বাইট, IPv6-এ 65487 বাইট; `UDP_RECV_MAX_COALESCED_SIZE` রিসিভ সাইড কোলেসেন্স (URO) চালু করে, `UDP_COALESCED_INFO` ও ট্রাফিক ক্লাস `WSAMSG` কন্ট্রোল বুফার থেকে বর্ডার ভেরিফিকেশনসহ ডিকোড হয়। সোকেট অ্যাডপশনে `SIO_UDP_CONNRESET` দিয়ে ICMP পোর্ট আনরিচ্যেবল এরর রিপোর্টিং বন্ধ রাখা হয়।
- Unix ডোমেইন সোকেট: উইন্ডোজ 10-এর পর `AF_UNIX` স্ট্রিমিং সোকেট, পথ UTF-8 এনকোডেড ও NUL-এ সমাপ্ত, খালি পথ, অ্যাবস্ট্রেক্ট নাম, ইনটার্নাল NUL ও অতিরিক্ত লম্বা পথ প্রত্যাখ্যান করা হয়; ক্লায়েন্ট কানেক্টের আগে তিন-বাইট খালি ঠিকানায় বাইন্ড করে। `WSAEADDRINUSE` হলে শুধুমাত্র এখনও রি-রেসলভ পয়েন্ট এবং প্রোব কানেকশনে `WSAECONNREFUSED` ফেরত দেওয়া পুরনো সোকেট ফাইল মুছে ফেলা হয়।
- ফাইল ও ডিরেক্টরি প্রাইমিটিভ: উইন্ডোজ 11-এ `IoRing` পজিশনাল রিড/রাইট ও ফ্ল্যাশ হ্যান্ডল করে, অ্যাপেন্ড রাইট, মেটাডেটা অপারেশন ও পুরনো কার্নেল Overlapped দিয়ে যায়; ওপেন টাইমআউট পথ, লেনগথ পরিবর্তন, ডিরেক্টরি এনামারেশন ইত্যাদি ব্লকিং কল প্রথম ব্যবহারের সময় স্টার্ট হওয়া সিঙ্গেল-থ্রেড `FsOffload`-এ দায়িত্ব দেওয়া হয়। `TransmitFile` ফাইল রেঞ্জকে সোকেটে পাঠায়, একবারের সর্বোচ্চ 0x7FFF_FFFE বাইট।

## ফিচার গেটিং

| ফিচার নাম | সাথে চালু | নতুন সক্ষমতা |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ডিফল্ট খালি ফিচার | নেই | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | নেই | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` ইমপ্লিমেন্টেশন |
| `tcp` | `net` | `TcpDriver` ইমপ্লিমেন্টেশন, `AcceptEx`/`ConnectEx` কানেকশন, ভেক্টরাল সেন্ড/রিসিভ, ম্যানেজড রিসিভ |
| `udp` | `net` | `UdpDriver` ইমপ্লিমেন্টেশন, 64-প্যাকেট ব্যাচ সেন্ড/রিসিভ, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` ইমপ্লিমেন্টেশন, `AF_UNIX` পথ এনকোডিং ও পুরনো পথ রিক্লাইম |
| `fs` | নেই | `WinFile`, `IoRingSummary`, `FsDriver` ইমপ্লিমেন্টেশন, `IoRing` প্রোব ও `FsOffload` |
| `signal` | নেই | `WinSignal`, `SignalDriver` ইমপ্লিমেন্টেশন, `simulate_ctrl_event` |

`fs` ও `tcp` একসাথে চালু থাকলে `WinDriver` অতিরিক্তভাবে `SendFileDriver` ইমপ্লিমেন্ট করে, এবং `send_file_handle` ও `send_file_raw` প্রদান করে, `TransmitFile` দিয়ে ফাইল-থেকে-সোকেট ট্রান্সফার সম্পন্ন করে।

## ফাইল লেআউট

- `src/lib.rs`: মডিউল সংগঠন, ফিচার গেটিং ও ক্রেট রুট পাবলিক এক্সপোর্ট।
- `src/error.rs`: `WinError` ও `io::Error`-এর দিকে কনভার্সন।
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, স্লট টেবিল, পেজ ঠিকানা ক্যাশ ও কমপ্লিশন পোর্ট হারভেস্ট।
- `src/topo.rs`: `WinTopo`, প্রসেসর গ্রুপ ও NUMA প্রোব, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: ত্রি-অবস্থার ওয়্যাক ফ্ল্যাগ ও `PostQueuedCompletionStatus` ওয়েকআপ, `WinWake` ইমপ্লিমেন্টেশন।
- `src/ioring.rs`: `IoRing` ডাইনামিক লোডিং, `IoRingBridge`, `IoRingSummary` ও উয়েইট-কমপ্লিশন-প্যাকেট অ্যাসোসিয়েশন।
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock এক্সটেনশন ক্যাশ ও ঠিকানা এনকোডিং।
- `src/tcp.rs`: `TcpDriver` ইমপ্লিমেন্টেশন, `AcceptEx`/`ConnectEx`, ভেক্টরাল সেন্ড/রিসিভ, ম্যানেজড রিসিভ ও `TransmitFile`।
- `src/udp.rs`: `UdpDriver` ইমপ্লিমেন্টেশন, ব্যাচ সেন্ড/রিসিভ, USO/URO কন্ট্রোল মেসেজ ও প্যাকেট-অ-প্যাকেট ফলব্যাক।
- `src/uds.rs`: `UdsDriver` ইমপ্লিমেন্টেশন, লোকাল ঠিকানা এনকোডিং ও পুরনো পথ রিক্লাইম।
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ও Overlapped ফাইল প্রাইমিটিভ।
- `src/signal.rs`: কন্সোল ইভেন্ট সাবস্ক্রিপশন ও `WinSignal`।
- `examples/wake_cancel.rs`: ক্রস-থ্রেড ওয়েকআপ, অক্সিলিয়ারি ড্রেন, স্টেজড সাবমিশন ও আইডল রিক্লাইম ডেমো।

## ব্যবহার ও ইন্টারফেস

নিম্নলিখিত সম্পূর্ণ চলনযোগ্য উদাহরণ `examples/wake_cancel.rs`-এর সাথে মিলে:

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

### মৌলিক ড্রাইভার ও ক্রস-থ্রেড ওয়েকআপ

- `WinPlatform` `Platform` ইমপ্লিমেন্ট করে, `probe_topo` `WinTopo` ফেরত দেয়, `new_driver` ক্রেন্টাল থ্রেডে বাইন্ড করা `Rc<WinDriver>` ও ক্রস-থ্রেড পাসযোগ্য `WinWake` তৈরি করে; `WinDriver::new` সমতুল্যভাবে ব্যবহারযোগ্য।
- `WinDriver` `IoDriver` ইমপ্লিমেন্ট করে: `flush_submit` প্রথমে অক্সিলিয়ারি সোর্স ও সিগন্যাল ডেলিভারি ড্রেন করে, `fs` চালু থাকলে তারপর রিং ক্যু ফ্লাশ করে; `submit_wait(None)` কমপ্লিশন, ওয়েকআপ বা সিগন্যাল পর্যন্ত অপেক্ষা করে, `Some(d)` অপেক্ষার সময় সীমিত করে, শূন্য সময় একবার নন-ব্লকিং হারভেস্ট করে; `reclaim_idle` আইডল স্লট পেজ, অরিফান পেইলোড ও মেয়াদোত্তীর্ণ ওয়েক হুইক রিক্লাইম করে; এছাড়া `has_dirty_reclaim`, `raw_poll_handle` ও `local_wake` প্রদান করে।
- `WinDriver`-এ `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ও `nop_with_buf` স্বয়ংক্রিয়ভাবে আছে; `net` চালু করলে `wsa_ext_query_cnt` প্রদান করে।
- `AuxDrain::drain` বর্তমান রাউন্ডে প্রসেস করা আইটেমের সংখ্যা ফেরত দেয়। `submit_wait` কার্নেলে প্রবেশের আগে এবং ফেরার পরে একবার করে নিবন্ধিত সোর্স ড্রেন করে, তাই কোর থ্রেড থেকে পুশ করা আইটেম টাইমারের অপেক্ষা করতে不得, অন্য থ্রেড থেকে পুশ করা আইটেম ওয়েকআপের সাথে একসাথে পৌঁছায়।
- `WinWake` `RemoteWake` ইমপ্লিমেন্ট করে, `wake` যেকোনো থ্রেডে কল করা যায়। হ্যান্ডল বন্ধের পর কলটি নপ-অপারেশন হয়ে যায়; টার্গেট লুপ চলাকালীন বা আগে থেকেই পেন্ডিং নোটিফিকেশন থাকলে শুধু শেয়ার্ড ফ্ল্যাগ পরিবর্তন হয়, টার্গেট আইডলে চলে গেলে ওয়েকআপ রেকর্ড পোস্ট হয়। `post_cnt` কার্নেলে প্রবেশ করা প্রকৃত ডেলিভারির সংখ্যা গণনা করে।

### টপোলজি প্রোব ও ঘড়ি

- `WinTopo` `Topology` ইমপ্লিমেন্ট করে, প্রসেসর কোর, NUMA নোড ও প্রসেসর গ্রুপ পড়ে, প্রসেসের জন্য উপলব্ধ গ্রুপ দিয়ে ছাঁটাই করে, এবং নোড, ফিজিক্যাল কোর, নম্বর অনুসারে `allowed_cpu_li` সর্ট করে। `pin_current` গ্রুপ অ্যাফিনিটি দিয়ে ক্রেন্টাল থ্রেড বাইন্ড করে, `pin_verify` গ্রুপ নম্বর ও মাস্ক পড়ে যাচাই করে।
- `WinClock` `Clock` ইমপ্লিমেন্ট করে, `now_ns` ও `mono_now_ns` দুটোই পারফরম্যান্স কাউন্টার পড়ে; ফ্রিকোয়েন্সি শুধুমাত্র প্রথম কোয়েরির সময় পড়ে ও ক্যাশ করে, কনভার্সনে 128-বিট ইন্টারমিডিয়েট ভ্যালো ব্যবহার করে ওভারফ্লো এড়ায়।
- `platform` মডিউল শুধুমাত্র উইন্ডোজ বিল্ডে বিদ্যমান, `IS_NATIVE` সর্বদা সত্য।

### জেনারেল সোকেট ও বুফার

`net` ফিচার চালু থাকা আবশ্যক।

- `UnboundSock` কোনো লুপের নিয়ন্ত্রণে আসেনা ডেস্ক্রিপ্টরকে এনক্যাপসুলেট করে, `AsRawSocket` ও `AsSocket` ইমপ্লিমেন্ট করে, `domain`, `sock_type` দিয়ে প্রোটোকল পরিবার ও ধরন দেখা যায়, এবং ক্রস-থ্রেড ভ্যালু-বাই-ভ্যালু ট্রান্সফার সম্ভব।
- `WinSock` লুপ দ্বারা অ্যাডপ্ট করা সোকেট, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ও `is_bound` প্রদান করে, `AsRawSocket` ইমপ্লিমেন্ট করে; `tcp` চালু করলে `AsKtlsFd` ও ইমপ্লিমেন্ট করে। ডিস্ট্রাকশনে প্রথমে হ্যান্ডলটির সব ইন-ফ্লাইট অপারেশন বাতিল করে, তারপর ডেস্ক্রিপ্টর বন্ধ করে।
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ও `mapped_byte_cnt` প্রদান করে; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` প্রদান করে এবং `Deref<[u8]>` ও `AsRef<[u8]>` ইমপ্লিমেন্ট করে।
- `WinDriver` `NetDriver` ইমপ্লিমেন্ট করে, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ও `sock_close` প্রদান করে। সব সোকেট ওভারল্যাপিং, নন-ইনহেরিটেবল মোডে খোলা হয় ও নন-ব্লকিং সেট করা হয়; অ্যাডপশনে বর্তমান লুপের পোর্টে বাইন্ড করা হয়, এবং `SockCfg` অনুযায়ী ঠিকানা রিইউজ, `TCP_NODELAY`, সেন্ড/রিসিভ বুফার ও `IPV6_V6ONLY` প্রয়োগ করা হয়।

### TCP ট্রান্সমিশন

- `tcp` ফিচার চালু করলে `WinDriver` `TcpDriver` ইমপ্লিমেন্ট করে: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ও `tcp_shutdown`।
- `tcp_accept_unbound` `AcceptEx` দিয়ে রিসিভ করে, নতুন ডেস্ক্রিপ্টর পোর্টের বাইরে খোলা হয়, অন্য কোরে ট্রান্সফার করে তারপর অ্যাডপ্ট করা যায়; `tcp_connect` ও `tcp_connect_with` `ConnectEx` দিয়ে কানেকশন তৈরি করে, পছন্দটি প্রথম প্যাকেট হ্যান্ডশেকের সাথে পাঠিয়ে দেয়।
- ভেক্টরাল সেন্ড/রিসিভ ১৬টি ইনলাইন `WSABUF` সীমা পর্যন্ত, তার বেশি হলে হীপে সরিয়ে দেওয়া হয়; `tcp_send_zc` ও `tcp_send` অভিন্ন, ওভারল্যাপিং সেন্ড নিজেই কলারের বুফার কপি করে না।
- `tcp_recv_managed` শূন্য-বাইট `WSARecv` দিয়ে রিডেবল অপেক্ষা করে, `FIONREAD` পড়ে হিন্ট অনুযায়ী সর্বনিম্ন সাইজের পুুল ব্লক বোর করে; ডেটা অন্য রিডার নিলে পুুল ব্লক ফেরত দিয়ে আবার অপেক্ষা করে।
- `fs` ও `tcp` একসাথে চালু থাকলে `WinDriver::send_file_handle` ও `SendFileDriver::send_file_raw` `TransmitFile` দিয়ে চাবুক-ভিত্তিক ট্রান্সফার করে, এক চাবুকের সর্বোচ্চ 0x7FFF_FFFE বাইট; ফাইল আগে শেষ হলে পাঠানো বাইট সংখ্যা ফেরত দেয়।

### UDP ব্যাচিং ও সেগমেন্টেশন

`udp` ফিচার চালু থাকা আবশ্যক।

- `WinDriver` `UdpDriver` ইমপ্লিমেন্ট করে, সিঙ্ক্রোনাস কনফিগারেশন (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), অ্যাসিঙ্ক সিঙ্গেল-প্যাকেট ও ব্যাচ সেন্ড/রিসিভ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) এবং নন-ব্লকিং ফাস্ট প্যাথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) সহ।
- এক ব্যাচের সর্বোচ্চ ৬৪টি ডেটাগ্রাম, সেগমেন্টেড সেন্ডে সর্বোচ্চ ৫১২ সেগমেন্ট। `gso_max_seg` `UDP_SEND_MSG_SIZE` পড়ে প্রোভাইডার USO সাপোর্ট করে কিনা দেখে, সাপোর্ট থাকলে পুরো পেইলড বাজেট ফেরত দেয়, নাহলে ১ ফেরত দেয়; সেগমেন্টেশন সাপোর্ট না থাকা বা লিমিট ট্রাঞ্চগ্রেশন এরর অটোমেটিক প্যাকেট-অ-প্যাকেট সেন্ডে ফেরে।
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` দিয়ে রিসিভ কোলেসেন্স টগল করে; উপলব্ধ নয় এমন প্রোভাইডার সেটিংনগ্নোরো ইগনোর করে। রিসিভ মেসেজের কন্ট্রোল বুফার লেন্থ ও অফসেট অনুযায়ী আইটেম-বাই-আইটেম ভেরিফাই করা হয়, ট্রাংকেট বা করাপ্ট হলে ডিকোডিং থেমে যায়।
- `set_tos_ecn` IPv4-এ `IP_TOS` রাখে, IPv6-এ `IPV6_TCLASS` রাখে; রিসিভার পান্ডে `IP_RECVTOS` বা `IPV6_RECVTCLASS` সংযুক্ত ট্রাফিক ক্লাসের নীচের দুই বিট ECN কোডপয়েন্ট হিসেবে নেয়।
- ডেটাগ্রাম সোকেট অ্যাডপশনে `SIO_UDP_CONNRESET = FALSE` সেট করে, যাতে ICMP পোর্ট আনরিচ্যেবল পরবর্তী রিসিভে `WSAECONNRESET` আকারে না দেখা যায়; একসাথে `IP_RECVTOS` চালু, IPv6-এ `IPV6_RECVTCLASS` ও `IP_RECVTOS` আলাদাভাবে চালু।

### Unix ডোমেইন সোকেট

`uds` ফিচার চালু থাকা আবশ্যক।

- `WinDriver` `UdsDriver` ইমপ্লিমেন্ট করে, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ও `uds_shutdown` প্রদান করে।
- পথ অবশ্যই UTF-8 এনকোডযোগ্য ফাইলসিস্টেম পথ হতে হবে; খালি পথ, প্রথম বাইট NUL অ্যাবস্ট্রেক্ট নাম, ইনটার্নাল NUL, এবং শেষ NUL সহ `sun_path`-এ ফুটতে না পারা লেন্থ সবই প্রত্যাখ্যাত হয়।
- উইন্ডোজ `ConnectEx`-এর টার্গেট সোকেটের আগে থেকে লোকাল ঠিকানা থাকা চাই, তাই ক্লায়েন্ট প্রথমে তিন-বাইট খালি ঠিকানায় বাইন্ড করে; `AcceptEx` প্রতিটি অ্যাকসেপ্টে উভয় পাশের সম্পূর্ণ ঠিকানা স্টোরেজ ও ডকুমেন্টেশনে প্রয়োজনীয় মার্জিন রিজারভ করে।
- `uds_bind` `WSAEADDRINUSE` দেখলে ওই এন্ট্রি পরীক্ষা করে: শুধুমাত্র এখনও রি-রেসলভ পয়েন্ট এবং প্রোব কানেকশনে `WSAECONNREFUSED` ফেরত দেওয়া সোকেট ফাইল মুছে রিট্রাই হয়; সক্রিয় লিস্টেনার, সাধারণ ফাইল, ডিরেক্টরি ও সিম্বলিক লিংক অপরিবর্তিত থাকে।

### ফাইল অপারেশন ও জিরো-কপি সেন্ড

`fs` ফিচার চালু থাকা আবশ্যক।

- `WinFile` `AsRawHandle` ও `Debug` ইমপ্লিমেন্ট করে। হ্যান্ডল `Rc<OwnedHandle>`-এ সংরক্ষিত, প্রতিটি ইন-ফ্লাইট অপারেশন নিজের ক্লোন রাখে, ফিউচার ক্যানসেল করে ভ্যালো ফেললেও সর্বশেষ হোল্ডার হ্যান্ডল বন্ধ করে।
- `WinDriver` `FsDriver` ইমপ্লিমেন্ট করে: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, এবং `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` ও `file_write_at` উপলব্ধ থাকলে `IoRing`-এ সাবমিট হয়, অ্যাপেন্ড রাইট ও সাপোর্ট করা না এমন ফাইল হ্যান্ডল Overlapped দিয়ে যায়; `file_sync` প্রথমে রিং ফ্লাশ চেষ্টা করে, ব্যর্থ হলে `FsOffload`-এ দায়িত্ব দেয়; `file_set_len` ও `file_alloc` `SetFileInformationByHandle`-এর `FileEndOfFileInfo` ও `FileAllocationInfo` দিয়ে সম্পন্ন হয়, পছন্দটি শুধু রিজার্ভ বাড়ায়, কমায় না; `file_advise` ডেটা পরিবর্তন করে না, সরাসরি সফলতা ফেরত দেয়।
- `overlapped_read_at` ও `overlapped_write_at` জোর করে কমপ্লিশন পোর্ট প্যাথ ব্যবহার করে, যাতে রিং-সাপোর্টিং কার্নেলে ফলব্যাক ব্রাঞ্চটি পিন করে ভেরিফাই করা যায়। `fs_offload_pending_cnt` ও `fs_offload_orphan_cnt` অসম্পন্ন ও ক্যানসেল করা কিন্তু হারভেস্ট হয়নি এমন টাস্ক নিরীক্ষা করে।
- `FsOffload` প্রথম ব্লকিং ফাইল কলে স্টার্ট হয়, সিঙ্গেল-থ্রেডে ওপেন, সিঙ্ক, লেন্থ পরিবর্তন, প্রি-অ্যালোকেশন, মেটাডেটা ও ডিরেক্টরি অপারেশন চালায়; টাস্ক চ্যানেলে পাঠানো হয়, সম্পন্ন ফলাফল ও একটি ওয়েকআপ লুপে ফেরে, লুপ বের হওয়ার আগে চ্যানেল বন্ধ করে তারপর থ্রেড শেষ হওয়া অপেক্ষা করে।
- `ioring_info` `Option<IoRingSummary>` ফেরত দেয়, যার মধ্যে `version`, `sq_size`, `cq_size` এবং `can_read`, `can_write`, `can_flush`, `can_cancel` বর্তমান রিং বর্ণনা করে; `ioring_sentinel_cnt` ও `ioring_cqe_cnt` ওয়েকআপ রেকর্ড ও কমপ্লিশন আইটেম গণনা করে। রিং উপলব্ধ না থাকলে সব অপারেশন Overlapped ফলব্যাক ধরে রাখে।

### কন্সোল সিগন্যাল

`signal` ফিচার চালু থাকা আবশ্যক।

- `WinSignal` কন্সোল ইভেন্ট সাবস্ক্রিপশন হ্যান্ডল, `WinDriver` `SignalDriver` ইমপ্লিমেন্ট করে: `signal_supported` `SignalSet::SHUTDOWN` ফেরত দেয়, যা ইন্টারাপ্ট, এক্সিট, ক্লোজ, লগআফ ও টার্মিনেশন (`CTRL_CLOSE_EVENT` `SignalKind::Close`-এ ম্যাপ, `SignalKind::Hangup` শুধু Unix দেয়, এখানে সাপোর্ট করা হয় না) কভার করে; `signal_open` রিকেস্টেড সেট ভ্যালিডেট করে, `signal_next` পরবর্তী ডেলিভারির অপেক্ষা করে। হ্যান্ডল শুধুমাত্র ওয়াক রেফারেন্সে নিজের লুপকে হোল্ড করে, লুপ ধ্বংসের পর কলে এরর ফেরত দেয়; অন্য লুপের ড্রাইভারের মাধ্যমে এই হ্যান্ডল ব্যবহার করা রিজেক্ট হয়, `signal_close` আইডেমপটেন্টভাবে সাবস্ক্রিপশন মুক্ত করে। নতুন হ্যান্ডল ওপেনের আগে ইতিহাসের ডেলিভারি হারভেস্ট করা হয়, ইভেন্ট সেখানে রিপ্লে হয় না।

### নন-উইন্ডোজ ক্রস-বিল্ড

নন-উইন্ডোজ টার্গেটে ড্রাইভার, নেটওয়ার্ক, ফাইল ও সিগন্যাল মডিউল কম্পাইল হয় না, শুধুমাত্র `WinError` ও `From<WinError> for io::Error` এক্সপোর্ট করা হয়, `platform` মডিউলও বিদ্যমান থাকে না। এভাবে উপরের ওয়ার্কস্পেস Linux, macOS ইত্যাদি পরিবেশে ক্রস-প্ল্যাটফর্ম কম্পাইল ও চেক সম্পন্ন করতে পারে।
