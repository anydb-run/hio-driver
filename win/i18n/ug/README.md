[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime نىڭ Windows ئارقا قىسىمى، MSVC toolchain غە يۆنىلگەن، تامام پورتى ۋە Windows 11 `IoRing` ئاساسىدا قۇرۇلغان؛ بىر يادرولىق ئىجرا دەۋرىگە پروسېسور گۇرۇپپىسى توپولوگىيەسى، تېرېد ئارىسىدا ئۇيرىتىش، TCP، UDP، Unix دۆمېن سوكېتى ۋە ھۆججەت پرىمىتىڭلىرىنى بېرىدۇ.

Windows تامام پورتى ئېھتىماللىق تىپىنى پۈتۈنلەشتۈرمەيدۇ، بىر قېتىملىق كۈتۈشتە بىر قانچە تامام خاتىرىسىنى بىرگە يىغىدۇ. `hio_win` ھەر بىر دەۋەر ئۈچۈن كونكۇرېنتلىق دەرىجىسى 1 بولغان خوسۇسىي پورت قۇرىدۇ، يوللاش، يىغىش ۋە ئۇيرىتىشنى بىر تېرېدكە جەملىيدۇ؛ لوقىكىي پروسېسور 64 تىن ئاشقاندا، ئافىنىتسىڭ پروسېسور گۇرۇپپىسى كودلىشى ئارقىلىق بەلگىلىنىدۇ. ھۆججەت قاتلىمى Windows 11 دە `IoRing` نىڭ تامام ئېھتىماللىقلىرى `NtAssociateWaitCompletionPacket` ئارقىلىق شۇ پورتقا يىغىلىدۇ، كونا كېنېرلار ۋە قوللىنىش مۇمكۈن بولمىغان ئەمەللەر Overlapped قىلىنىدۇ.

## ئاساسىي ئالاھىدىلىكلەر

- كۆپ پروسېسور گۇرۇپپىسى: `WinTopo` `GetLogicalProcessorInformationEx` ئارقىلىق پروسېسور يادىرى، NUMA تۈيۈنى ۋە گۇرۇپپا ئافىنىتسىڭنى ئۆقىدۇ، `GetProcessGroupAffinity` ئارقىلىق جارىانغا قوللىنىش مۇمكۈن بولمىغان پروسېسورلارنى سۈزۈدۇ؛ CPU بەلگىسى `گۇرۇپپا نومېرى << 6 | گۇرۇپپا ئىچىدىكى بىت` شەكلىدە كودلىنىدۇ، ئورۇنلاشتۇرۇش ۋاقتىدا `SetThreadGroupAffinity` چاقۇرىلىدۇ.
- نۆل تەقسىمات تامام ئورنى: ھەر بىر داۋامدا بولۇۋاتقان ئامېرىئاتسىيە بىر 64 بېيت، كېش لىنى تەڭشەلگەن ئورۇننى ئىشلىتىدۇ، ئالدىنقى 32 بېيت 64 بىتلىك `OVERLAPPED` نى تولۇق قاپلايدۇ، كېنېر قايتۇرغان ئادرېس ئۇ ئورۇن ئادرېسىدۇر؛ 4KB بەت ئاساس ئادرېس كېشى ئادرېسنى ئورۇنغا قايتۇرىدۇ، سىرتقى ياكى كونىغان ئادرېسلار بىۋاسىتە تاشلىنىپ دېرېپېرېنسىيە قىلىنمايدۇ. بىر قېتىم `GetQueuedCompletionStatusEx` ئەڭ كۆپ 256 خاتىرىنى يىغىدۇ.
- سىستېما چاقىرىشى بولمىغان ئۇيرىتىش: `WinWake` ئىجرا، ئۇقتۇرۇلغان، بوش ئۈچ ھالەتلىك ئورتاق بەلگە ئارقىلىق يوللاشچى ۋە نىشان دەۋرنى ئۇلايدۇ؛ نىشان دەۋەر ئىجرا قىلىۋاتقان ياكى دەۋر كۈتۈلۈۋاتقان ئۇقتۇرۇش بولغاندا پەقەت ئاتوم بېلگىنى ئۆزگەرتىدۇ، پەقەت نىشان دەۋەر بوش ھالەتكە كىرگەندە `PostQueuedCompletionStatus` بىلەن ئۇيرىتىش خاتىرىسىنى يوللايدۇ.
- كەڭەيتىلگەن كۇرسور كېچىككەن ھەل قىلىنىشى: `AcceptEx`، `GetAcceptExSockaddrs`، `ConnectEx`، `TransmitFile`، `WSARecvMsg`، `WSASendMsg` ھەممىسى ئادرېس پائالىيىتى ھەر دەۋەر ئىچىدە بىر قېتىم سوراپ نەتىجىنى كېشلىدۇ، مەغلۇبىيەت مۇ كېشلىنىدۇ. باشلىنىش ۋاقتىدا `XP1_IFS_HANDLES` بىلەن ھەر بىر ئادرېس پائالىيىتى تەكشۈرۈلىدۇ، قوللىنىشقا بولغاندا `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ۋە `FILE_SKIP_SET_EVENT_ON_HANDLE` تەڭشەلىدۇ، سىنگرون تامام خاتىرىسى يوللانمايدۇ.
- باشقۇرۇلغان قوبۇل: `tcp_recv_managed` ئالدىن نۆل بېيت `WSARecv` بىلەن ئوقۇشقا تەييارلىققا كۈتىدۇ، بۇفرنى ئىشلىتمەيدۇ؛ ئانان `FIONREAD` بىلەن ئوقۇشقا بولغان بېيت سانىنى ئۆقىدۇ، ئىشارەتكە ئەڭ يېقىن بولغان ھەجىم تۈرىنى ئىجارىگە ئالىدۇ، ئانان بىر قېتىمدا ئوقۇپ ئالىدۇ.
- UDP بۆلۈنۈش ۋە بىرلەشتۈرۈش: `UDP_SEND_MSG_SIZE` يوللاش تەرىپى بۆلۈنۈش (USO) بېرىدۇ، بىر قېتىمدا ئەڭ كۆپ 512 سېگمېنت، IPv4 يۈك چەكلىمىسى 65507 بېيت، IPv6 ئۈچۈن 65487 بېيت؛ `UDP_RECV_MAX_COALESCED_SIZE` قوبۇل تەرىپى بىرلەشتۈرۈش (URO) ئېچىدۇ، `UDP_COALESCED_INFO` ۋە تېرەك تۈرى `WSAMSG` كونترول بۇفرىدىن چېگرا تەكشۈرۈش ئارقىلىق دېكوودلىنىدۇ. سوكېت قوبۇل قىلىنغاندا `SIO_UDP_CONNRESET` بىلەن ICMP پورت ئېرىشپ بولماسلىق خاتا ئۇچۇرى تۇتۇلىدۇ.
- Unix دۆمېن سوكېتى: Windows 10 دىن باشلاپ `AF_UNIX` ستىرېم سوكېتى، يول UTF-8 كودلىنىدۇ ۋە NUL بىلەن تاماملىنىدۇ، بوش يول، ئابسترات ئات، ئىچكى NUL ۋە ئۇزۇن يول رەت قىلىنىدۇ؛ كىلېنت ئۇلىنىشتىن بۇرۇن ئۈچ بېيت بوش ئادرېسنى بىندلەيدۇ. `WSAEADDRINUSE` دا پەقەت يەنە reparse point بولۇپ تۇرۇۋاتقان ۋە تەكشۈرۈش ئۇلىنىشى `WSAECONNREFUSED` قايتۇرغان كونا سوكېت ھۆججىتى ئۆچۈرۈلۈپ قايتا ئۇرۇنۇلىدۇ.
- ھۆججەت ۋە دېرىكتۇرى پرىمىتىڭلىرى: Windows 11 نىڭ `IoRing` نى بەلگىلەنمىش ئوقۇش-يېزىش ۋە flush نى قاپلايدۇ، append يېزىش، metadata ئەمەللەر ۋە كونا كېنېرلار Overlapped يولىدىن كېتىدۇ؛ ئېچىش ۋاقتى ئۆتۈش يولى، ئۇزۇنلۇق ئۆزگەرتىش، دېرىكتۇرى ساناش قاتارلىق بلىكىرلىغان چاقىرىشلار بىرىنچى قېتىم ئىشلىتىلگەندە باشلىنىدىغان بىر تېرېدلۇق `FsOffload` غە بېرىلىدۇ. `TransmitFile` ھۆججەت ئارىلىقىنى سوكېتكە ئۆتكۈزىدۇ، بىر قېتىم ئەڭ كۆپ 0x7FFF_FFFE بېيت.

## ئالاھىدىلىك كاپىسى

| ئالاھىدىلىك ئاتى | بىرگە ئېچىلىدىغان | يېڭى قوشۇلغان ئىمكىنىيەت |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| بۆسەندە ھېچقانداق ئالاھىدىلىك | يوق | `WinPlatform`، `WinDriver`، `WinWake`، `WinTopo`، `WinClock`، `mono_now_ns`، `AuxDrain`، `WinError` |
| `net`      | يوق       | `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، `NetDriver` ئىجرا قىلىنىشى |
| `tcp`      | `net`    | `TcpDriver` ئىجرا قىلىنىشى، `AcceptEx`/`ConnectEx` ئۇلىنىش، ۋېكتور يوللاش-قوبۇل، باشقۇرۇلغان قوبۇل |
| `udp`      | `net`    | `UdpDriver` ئىجرا قىلىنىشى، 64 پاكېت تۈركۈم يوللاش-قوبۇل، USO/URO، ECN |
| `uds`      | `net`    | `UdsDriver` ئىجرا قىلىنىشى، `AF_UNIX` يول كودلىشى ۋە كونا يول قايتۇرۇش |
| `fs`       | يوق       | `WinFile`، `IoRingSummary`، `FsDriver` ئىجرا قىلىنىشى، `IoRing` تەكشۈرۈش ۋە `FsOffload` |
| `signal`   | يوق       | `WinSignal`، `SignalDriver` ئىجرا قىلىنىشى، `simulate_ctrl_event` |

`fs` بىلەن `tcp` نى بىرلەشتۈرۈپ ئېچقاندا، `WinDriver` قوشۇمچە `SendFileDriver` نى ئىجرا قىلىدۇ، `send_file_handle` ۋە `send_file_raw` نى بېرىدۇ، `TransmitFile` بىلەن ھۆججەتتىن سوكېتكە يوللاشنى تاماملايدۇ.

## ھۆججەت تەكشىلىكى

- `src/lib.rs`: مودۇل تەكشىلىكى، ئالاھىدىلىك كاپىسى ۋە crate بوشۇقى ئېلان قىلىش.
- `src/error.rs`: `WinError` ۋە `io::Error` غە ئايلاندۇرۇش.
- `src/iocp.rs`: `WinPlatform`، `WinDriver`، `AuxDrain`، ئورۇن جەدۋىلى، بەت ئادرېس كېشى ۋە تامام پورتى يىغىش.
- `src/topo.rs`: `WinTopo`، پروسېسور گۇرۇپپىسى ۋە NUMA تەكشۈرۈش، `WinClock`، `mono_now_ns`.
- `src/wake.rs`: ئۈچ ھالەتلىك ئۇيرىتىش بېلگىسى ۋە `PostQueuedCompletionStatus` ئۇيرىتىش، `WinWake` ئىجرا قىلىنىشى.
- `src/ioring.rs`: `IoRing` دىنامىك يۈكلەش، `IoRingBridge`، `IoRingSummary` ۋە كۈتۈش تامام پاكېت تۇتاشتۇرۇش.
- `src/net.rs`: `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، Winsock كەڭەيتىش كېشى ۋە ئادرېس كودلىشى.
- `src/tcp.rs`: `TcpDriver` ئىجرا قىلىنىشى، `AcceptEx`/`ConnectEx`، ۋېكتور يوللاش-قوبۇل، باشقۇرۇلغان قوبۇل ۋە `TransmitFile`.
- `src/udp.rs`: `UdpDriver` ئىجرا قىلىنىشى، تۈركۈم يوللاش-قوبۇل، USO/URO كونترول ئۇچۇرى ۋە پاكېت بىر-بىرلىك قايتۇرۇش.
- `src/uds.rs`: `UdsDriver` ئىجرا قىلىنىشى، يەرلىك ئادرېس كودلىشى ۋە كونا يول قايتۇرۇش.
- `src/fs.rs`: `WinFile`، `FsDriver`، `SendFileDriver`، `FsOffload` ۋە Overlapped ھۆججەت پرىمىتىڭلىرى.
- `src/signal.rs`: كونسول ئېھتىماللىق تۇتۇش ۋە `WinSignal`.
- `examples/wake_cancel.rs`: تېرېد ئارىسىدا ئۇيرىتىش، ياردەمچى بوش قىلىش، مەۋجۇتلاش ۋە بوش قايتۇرۇش كۆرسىتىلىشى.

## ئىشلىتىش ۋە ئارايۈز

تۆۋەندىكى تولۇق ئىجرا قىلىنىدىغان مىسال `examples/wake_cancel.rs` بىلەن ماس كېلىدۇ:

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

### ئاساسىي ھەيدرىۋېر ۋە تېرېد ئارىسىدا ئۇيرىتىش

- `WinPlatform` `Platform` نى ئىجرا قىلىدۇ، `probe_topo` `WinTopo` قايتۇرىدۇ، `new_driver` نۆۋەتتىكى تېرېدكە باغلانغان `Rc<WinDriver>` ۋە تېرېد ئارىسىدا ئۆتۈرۈشكە بولغان `WinWake` نى قۇرىدۇ؛ `WinDriver::new` ئوخشاش ئىشلىتىشكە بولىدۇ.
- `WinDriver` `IoDriver` نى ئىجرا قىلىدۇ: `flush_submit` ئالدىدا ياردەمچى مەنبە ۋە سىگنال يوللاشنى بوش قىلىدۇ، `fs` ئېچىلغاندا يەنە ھالق ئۈستىتىكىنى تومۇرىدۇ؛ `submit_wait(None)` تاماملىنىش، ئۇيرىتىش ياكى سىگنال كەلگۈچە كۈتىدۇ، `Some(d)` كۈتۈش ۋاقتىنى چەكلەيدۇ، نۆل ۋاقىتتا پەقەت بىر قېتىملىق بلىكنەمىس بولمىغان يىغىش قىلىنىدۇ؛ `reclaim_idle` بوش ئورۇن بەتلىرى، يالتاق يۈك ۋە كونىغان كۈچسىز خۇكۇملىرىنى قايتۇرىدۇ؛ شۇنداقلا `has_dirty_reclaim`، `raw_poll_handle` ۋە `local_wake` نى بېرىدۇ.
- `WinDriver` ھاسىتىدا `cfg`، `iocp_raw`، `register_reclaim`، `wake_event_cnt`، `live_slot_cnt`، `live_page_cnt`، `orphan_cnt`، `register_aux_drain`، `nop` ۋە `nop_with_buf` نى ئۆز ئىچىگە ئالىدۇ؛ `net` ئېچىلغاندا `wsa_ext_query_cnt` نى بېرىدۇ.
- `AuxDrain::drain` بۇ دەۋەردە مۇناسىۋەتلىك بولغان تەڭشەك سانىنى قايتۇرىدۇ. `submit_wait` كېنېرگە كىرىشتىن بۇرۇن ۋە قايتىشتىن كېيىن تىزىلغان مەنبەلەرنى بىر-بىر بوش قىلىدۇ، شۇڭا يادرولىق تېرېد قوشقان تەڭشەكلەر ۋاقىت ئۆلچىگۈچكە كۈتمەيدۇ، باشقا تېرېدلار قوشقان تەڭشەكلەر ئۇيرىتىش بىلەن بىرگە كېلىدۇ.
- `WinWake` `RemoteWake` نى ئىجرا قىلىدۇ، `wake` ھەر قانداق تېرېددا چاقۇرۇشقا بولىدۇ. ھوسۇلا بىلەنگەندىن كېيىن چاقىرىش بوش ئېمىلىك بولىدۇ؛ نىشان دەۋەر ئىجرا قىلىۋاتقان ياكى كۈتۈلۈۋاتقان ئۇقتۇرۇش بار بولغاندا پەقەت ئورتاق بېلگىنى ئۆزگەرتىدۇ، نىشان بوش بولغاندا ئۇيرىتىش خاتىرىسىنى يوللايدۇ. `post_cnt` رەئىلىدە كېنېرگە كىرگەن يوللاش سانىنى ھېسابلايدۇ.

### توپولوگىيە تەكشۈرۈش ۋە ۋاقىت ئۆلچىگۈچ

- `WinTopo` `Topology` نى ئىجرا قىلىدۇ، پروسېسور يادىرى، NUMA تۈيى ۋە پروسېسور گۇرۇپپىسىنى ئۆقىدۇ، جارىان قوللىنىشقا بولغان گۇرۇپپىلار بويىچە سۈزۈپ، تۈيى، فىزىكىي يادرۆ، نومېر بويىچە `allowed_cpu_li` نى تەرتىپلەيدۇ. `pin_current` گۇرۇپپا ئافىنىتسىڭ بىلەن نۆۋەتتىكى تېرېدنى باغلايدۇ، `pin_verify` گۇرۇپپا نومېرى ۋە ماسكا ئوقۇپ تەكشۈرىدۇ.
- `WinClock` `Clock` نى ئىجرا قىلىدۇ، `now_ns` ۋە `mono_now_ns` ھەر ئىككىسى Performance Counter نى ئۆقىدۇ؛ چاستوتا پەقەت بىرىنچى قېتىم سورالغاندا ئوقۇلۇپ كېشلىنىدۇ، ئايلاندۇرۇشتا 128 بىتلىق ئارىلىق قىممەت ئاشېر ئۆتۈرمىسىنىڭ ئالدىنى ئالىدۇ.
- `platform` مودۇلى پەقەت Windows قۇرۇلۇشتىلا مەۋجۇت، `IS_NATIVE` ھەمىشە ھەق.

### ئومۇمىي سوكېت ۋە بۇفر

`net` ئالاھىدىلىكىنى ئېچىش كېرەك.

- `UnboundSock` ھەر قانداق بىر دەۋەرگە تەۋە بولمىغان ئېلان تەسلىكىنى ئوراپ قويىدۇ، `AsRawSocket` ۋە `AsSocket` نى ئىجرا قىلىدۇ، `domain`، `sock_type` بىلەن پروتوكول ئائىلىسى ۋە تۈرىنى كۆرۈشكە بولىدۇ، تېرېد ئارىسىدا قىممەت بويىچە يۆتكەشكە بولىدۇ.
- `WinSock` دەۋەر تەرىپىدىن قوبۇل قىلىنغان سوكېت، `raw_socket`، `raw_handle`، `domain`، `sock_type`، `skip_iocp_on_success` ۋە `is_bound` نى بېرىدۇ، `AsRawSocket` نى ئىجرا قىلىدۇ؛ `tcp` ئېچىلغاندا قوشۇمچە `AsKtlsFd` نى ئىجرا قىلىدۇ. ۋاپا بولغاندا ئالدىدا شۇ ھوسۇلادىكى ھەممە داۋامدىكى ئامېرىئاتسىيىلەرنى بىكار قىلىدۇ، ئانان ئېلان تەسلىكىنى يېپىدۇ.
- `WinBufPool` `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` ۋە `mapped_byte_cnt` نى بېرىدۇ؛ `WinManagedBuf` `len`، `cap`، `is_empty`، `class`، `as_slice` نى بېرىدۇ، `Deref<[u8]>` ۋە `AsRef<[u8]>` نى ئىجرا قىلىدۇ.
- `WinDriver` `NetDriver` نى ئىجرا قىلىدۇ، `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` ۋە `sock_close` نى بېرىدۇ. ھەممە سوكېتلار ئوڭشىشچان، نەسلىلەنمەس شەكىلدە ئېچىلىپ بلىكنەمىس بولۇپ تەڭشەلىدۇ؛ قوبۇل قىلىنغاندا شۇ دەۋەر پورتىغا باغلانىدۇ، `SockCfg` بويىچە ئادرېس قايتا ئىشلىتىش، `TCP_NODELAY`، يوللاش-قوبۇل بۇفرى ۋە `IPV6_V6ONLY` ئۇرغۇنۇلىدۇ.

### TCP يەتكۈزۈش

- `tcp` ئالاھىدىلىكى ئېچىلغاندا، `WinDriver` `TcpDriver` نى ئىجرا قىلىدۇ: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` ۋە `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` بىلەن قوبۇل قىلىدۇ، يېڭى ئېلان تەسلىك پورت سىرتىدا ئېچىلىدۇ، باشقا يادرلارغا يۆتكىلىپ قوبۇل قىلىنالايدۇ؛ `tcp_connect` ۋە `tcp_connect_with` `ConnectEx` بىلەن ئۇلىنىدۇ، ئىككىنچىسى تۇنجى پاكېتنى قولىشىش بىلەن بىرگە يوللايدۇ.
- ۋېكتور يوللاش-قوبۇل 16 دانە ئىچكى `WSABUF` چەكلىمىسىدۇر، ئۇيدىن ئېشىپ كەتسە ھاسقا يۆتكىلىدۇ؛ `tcp_send_zc` `tcp_send` بىلەن ئوخشاش، ئوڭشىش يوللاش ئۆزى ئاللايىچى بۇفرىنى قايتا كۆچۈرمەيدۇ.
- `tcp_recv_managed` نۆل بېيت `WSARecv` بىلەن ئوقۇشقا تەييارلىققا كۈتىدۇ، `FIONREAD` نى ئوقۇپ ئىشارەتكە ئەڭ كىچىك ھەجىمدىكى بۇفر بۆلىكىنى ئىجارىگە ئالىدۇ؛ مەلۇمات باشقا ئوقۇغۇچى تەرىپىدىن ئېلىنسا بۇفر بۆلىكى قايتۇرۇلۇپ يەنە كۈتىلىدۇ.
- `fs` بىلەن `tcp` بىرلەشتۈرۈپ ئېچىلغاندا، `WinDriver::send_file_handle` ۋە `SendFileDriver::send_file_raw` `TransmitFile` بىلەن بۆلەك-بۆلەك يۆتكەيدۇ، بىر بۆلەك ئەڭ كۆپ 0x7FFF_FFFE بېيت؛ ھۆججەت ئەگدەم ئاخىرلىشىپ كەتسە يوللانغان بېيت سانى قايتۇرۇلىدۇ.

### UDP تۈركۈم بىر تۈزۈك ۋە بۆلۈنۈش

`udp` ئالاھىدىلىكىنى ئېچىش كېرەك.

- `WinDriver` `UdpDriver` نى ئىجرا قىلىدۇ، سىنگرون تەڭشەش (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، ئاسىنگرون يەككە پاكېت ۋە تۈركۈم يوللاش-قوبۇل (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) ۋە بلىكنەمىس تېز يول (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) نى ئۆز ئىچىگە ئالىدۇ.
- بىر تۈركۈم ئەڭ كۆپ 64 دىتگرام، بۆلۈنمە يوللاش ئەڭ كۆپ 512 سېگمېنت. `gso_max_seg` `UDP_SEND_MSG_SIZE` نى ئوقۇپ تەمىنلىگۈچىڭ USO نى قوللايدۇ-قوللامايدۇغە بەلگىلەيدۇ، قوللايدۇ دەپ پۈتىن يۈك بۇجىتىنى قايتۇرىدۇ، ئەمەس دەپ 1 نى قايتۇرىدۇ؛ بۆلۈنمە قوللاقمىغان ياكى چەكلەمدىن ئېشىپ كەتسە خاتا ئاپتوماتىك پاكېت بىر-بىرلىك يوللاشقا قايتىدۇ.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` بىلەن قوبۇل بىرلەشتۈرۈشنى ئېچىدۇ؛ قوللىنىشقا بولمىغان تەمىنلىگۈچى بۇ تەڭشەكنى بېسىپ قويىدۇ. قوبۇل قىلىنغان ئۇچۇرنىڭ كونترول بۇفرى ئۇزۇنلۇق ۋە ئورۇن بويىچە بىر-بىر تەكشۈرۈلىدۇ، كېسىلگەن ياكى بۇزۇلغاندا دېكوود توختىتىلىدۇ.
- `set_tos_ecn` IPv4 ئۈچۈن `IP_TOS` نى يېزىدۇ، IPv6 ئۈچۈن `IPV6_TCLASS` نى يېزىدۇ؛ قوبۇل قىلغۇچى تەرەپ `IP_RECVTOS` ياكى `IPV6_RECVTCLASS` قوشۇلغان تېرەك تۈرىدىن تۆۋەن ئىككى بىتنى ECN كودى سۈپىتىدە ئالىدۇ.
- دىتگرام سوكېتلىرى قوبۇل قىلىنغاندا `SIO_UDP_CONNRESET = FALSE` بىلەن ICMP پورت ئېرىشپ بولماسلىقنى كېيىنكى قوبۇلدا `WSAECONNRESET` سۈپىتىدە كۆرۈنۈشىنى توسىدۇ؛ شۇنداقلا `IP_RECVTOS` ئېچىلىدۇ، IPv6 دا قوشۇمچە `IPV6_RECVTCLASS` ۋە `IP_RECVTOS` ئېچىلىدۇ.

### Unix دۆمېن سوكېتى

`uds` ئالاھىدىلىكىنى ئېچىش كېرەك.

- `WinDriver` `UdsDriver` نى ئىجرا قىلىدۇ، `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` ۋە `uds_shutdown` نى بېرىدۇ.
- يول UTF-8 كودلىغىلى بولىدىغان ھۆججەت سىستېمىسى يولى بولۇشى كېرەك؛ بوش يول، بىرىنچى بېتى NUL بولغان ئابسترات ئات، ئىچكى NUL، ۋە ئاخىرقى NUL بىلەن بىرگە `sun_path` قا سىغمايدىغان ئۇزۇنلۇق ھەممىسى رەت قىلىنىدۇ.
- Windows دا `ConnectEx` نىڭ نىشان سوكېتى ئالدىدا يەرلىك ئادرېسى بار بولۇشى تەلەپ قىلىنىدۇ، شۇڭا كىلېنت ئالدىدا ئۈچ بېيت بوش ئادرېسنى بىندلايدۇ؛ `AcceptEx` ھەر قېتىم قوبۇلدا ئىككى تەرەپ تولا ئادرېس ساقلىقى ۋە ھۆججەتتە تەلەپ قىلىنغان سىغىم مۇشۇرۇنىلىدۇ.
- `uds_bind` `WSAEADDRINUSE` كۆرۈلگەندە شۇ ئېلان تەسلىكنى تەكشۈرىدۇ: پەقەت يەنە reparse point بولۇپ تۇرۇۋاتقان ۋە تەكشۈرۈش ئۇلىنىشى `WSAECONNREFUSED` قايتۇرغان سوكېت ھۆججىتى ئۆچۈرۈلۈپ قايتا ئۇرۇنۇلىدۇ؛ ئىجرا قىلىۋاتقان قارشىلاشقۇچى، ئادەتتىكى ھۆججەت، دېرىكتۇرى ۋە سىمبولىك باغلار ئەسلىدە قالدۇرىلىدۇ.

### ھۆججەت ئوپېراتسىيەسى ۋە نۆل كۆچۈرۈش يوللاش

`fs` ئالاھىدىلىكىنى ئېچىش كېرەك.

- `WinFile` `AsRawHandle` ۋە `Debug` نى ئىجرا قىلىدۇ. ھوسۇلا `Rc<OwnedHandle>` بىلەن ساقلىنىدۇ، ھەر بىر داۋامدىكى ئامېرىئاتسىيە ئۆزىنىڭ كوپىيەسىنى ساقلايدۇ، future بىكار قىلىنغان ۋە قىممەت تاشلانغاندىن كېيىن يەنە ئاخىرقى تۇتقۇچى تەرىپىدىن يېپىلىدۇ.
- `WinDriver` `FsDriver` نى ئىجرا قىلىدۇ: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، شۇنداقلا `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- `file_read_at` بىلەن `file_write_at` قوللىنىشقا بولغاندا `IoRing` غە يوللىنىدۇ، قوشۇپ يېزىش ۋە قوللانمىغان ھۆججەت ھوسۇلىسى Overlapped يولىغا ئۆتىدۇ؛ `file_sync` ئالدى بىلەن ھالق ئارقىلىق flush قىلىدۇ، مەغلۇپ بولسا `FsOffload` غە بېرىلىدۇ؛ `file_set_len` بىلەن `file_alloc` `SetFileInformationByHandle` نىڭ `FileEndOfFileInfo` ۋە `FileAllocationInfo` ئارقىلىق بىر تەرەپ قىلىنىدۇ، كېيىنكىسى پەقەت ئالدىن ئاجرىتىلغان بوشلۇقنى كېڭەيتىدۇ، كىچىكلەتمەيدۇ؛ `file_advise` مەلۇماتنى ئۆزگەرتمەيدۇ، بىۋاسىتە مۇۋەپپەقىيەت قايتۇرىدۇ.
- `overlapped_read_at` بىلەن `overlapped_write_at` تامام پورت يولىدىن مەجبۇرىي ماڭىدۇ، بۇ قايتۇرۇش تارمىقىنى ھالقىنى قوللايدىغان كېنېرلاردا بېكىتىپ تەكشۈرۈشكە قولايلىق؛ `fs_offload_pending_cnt` بىلەن `fs_offload_orphan_cnt` تاماملانمىغان ۋە بىكار قىلىنغان بىراق يىغىپ ئېلىنمىغان ۋەزىپىلەرنى كۆزىتىدۇ.
- `FsOffload` تۇنجى قېتىم بلىكىرلىغان ھۆججەت چاقىرىقىدا قوزغىتىلىدۇ، بىر تېرېد ئىچىدە ئېچىش، سىنگرونلاش، ئۇزۇنلۇق ئۆزگەرتىش، ئالدىن تەقسىملەش، metadata ۋە دېرىكتۇرىيە ئوپېراتسىيەلىرىنى ئىجرا قىلىدۇ؛ ۋەزىپىلەر كانال ئارقىلىق يەتكۈزۈلىدۇ، نەتىجە بىلەن بىر قېتىملىق ئۇيرىتىش دەۋەرگە قايتىدۇ، دەۋەر چىققاندا ئالدى بىلەن كانال يېپىلىپ ئاندىن تېرېدنىڭ ئاخىرلىشىشى كۈتىلىدۇ.
- `ioring_info` `Option<IoRingSummary>` نى قايتۇرىدۇ، بۇنىڭ ئىچىدە `version`، `sq_size`، `cq_size` شۇنداقلا `can_read`، `can_write`، `can_flush`، `can_cancel` نۆۋەتتىكى ھالقىنى تەسۋىرلەيدۇ؛ `ioring_sentinel_cnt` بىلەن `ioring_cqe_cnt` ئۇيرىتىش خاتىرىلىرى ۋە تاماملىنىش تۈرلىرىنى سانايدۇ. ھالقە ئىشلىتىشكە بولمىغاندا ھەممە ئوپېراتسىيە Overlapped قايتۇرۇشىدا تۇرىدۇ.

### كونسول سىگنالى

`signal` ئالاھىدىلىكىنى ئېچىش كېرەك.

- `WinSignal` كونسول ئېھتىماللىقى تۇتۇش ھوسۇلىسى، `WinDriver` `SignalDriver` نى ئىجرا قىلىدۇ: `signal_supported` `SignalSet::SHUTDOWN` نى قايتۇرىدۇ، ئۈزۈلۈش، چىقىش، تاقىلىش، ھېساباتتىن چېكىنىش ۋە سىستېمىنى تاقاشنى قاپلايدۇ (`CTRL_CLOSE_EVENT` `SignalKind::Close` غە ئايلاندۇرۇلىدۇ، `SignalKind::Hangup` پەقەت Unix تەرەپىدىن بېرىلىدۇ، بۇ يەردە قوللانمايدىغان دەپ قايتۇرۇلىدۇ)؛ `signal_open` تەلەپ قىلىنغان يىغىندىنى تەكشۈرىدۇ، `signal_next` كېيىنكى يوللاشنى كۈتىدۇ. ھوسۇلا ئۆزى تەۋە دەۋەرگە پەقەت ئاجىز ئىشارە قىلىدۇ، دەۋەر يوقىتىلغاندىن كېيىن چاقىرىش خاتا قايتۇرىدۇ؛ باشقا دەۋەرنىڭ ھەيدرىۋېرى بۇ ھوسۇلانى ئىشلەتسە رەت قىلىنىدۇ، `signal_close` ئىدېمپوتېنتلىق بىلەن مۇشتەرىلىكنى بوشىتىدۇ. يېڭى ھوسۇلا ئېچىشتىن بۇرۇن تارىخىي يوللاشلارنى يىغىپ تاشلايدۇ، ۋەقەلەر ئۇنىڭغا قايتا قويۇپ بېرىلمەيدۇ.

### Windows بولمىغان كروسس قۇرۇلۇش

Windows بولمىغان نىشانلاردا ھەيدرىۋېرى، تور، ھۆججەت ۋە سىگنال مودۇللىرى كومپىيلىياتسىيە قىلىنمايدۇ، پەقەت `WinError` ۋە `From<WinError> for io::Error` ئېلان قىلىنىدۇ، `platform` مودۇلىمۇ مەۋجۇت ئەمەس. شۇڭا يۇقىرى قاتلام خىزمەت رايونى Linux، macOS قاتارلىق مۇھىتلاردا كروسس-پلاتفورما كومپىيلىياتسىيە ۋە تەكشۈرۈشنى تاماملىيالايدۇ.
