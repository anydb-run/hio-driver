[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

بەشی Windows-ی دوایین یەکەی hio، ڕێکخراو بۆ زنجیرەی ئامرازی MSVC، ڕاستەوخۆ بنچینەکراو لەسەر ڕووی تەواوکردن و `IoRing`-ی Windows 11، بۆ لووپە ڕەوتەی یەک-ڕەوتەری توپۆلۆژیای گروپی پرۆسێسر، هەوڵی نێوان-هێڤ، TCP، UDP، ڕیوڵی ناوچەی Unix و بنەماکانی فایل دابنێت.

ڕووی تەواوکردنی Windows جۆری ڕووداوان جیا ناکاتەوە، لە ڕوونی یەکدا چەند تۆمارێکی تەواوکردن لە هەمان کاتی کۆدەکرێنەوە. `hio_win` بۆ هەر لووپێک پۆرتێکی تایبەت دروستدەکات بە یەکڕیزای 1، ڕادەستی، کۆکردنەوە و هەوڵی هەموو لە هێڤێکی هەمان کۆدەبنەوە؛ کاتێک پرۆسێسەرە لۆژیکییەکان ڕەوتی 64 بۆنەوەن، ئەفیڤینیتێت بە گروپی پرۆسێسر کۆد کرابێتەوە. قاتی فایل لە Windows 11-دا ڕووداوە تەواوکردنی `IoRing` بەڕێگەی `NtAssociateWaitCompletionPacket` بەو پۆرتە هەمان دەکاتەوە، کێرنە کۆنەکان و کارە نا-پشتگیرکراوەکان بۆ Overlapped دەگەڕێنەوە.

## تایبەتمەندییە سەرەکییەکان

- گروپی پرۆسێسەری زۆر: `WinTopo` بە `GetLogicalProcessorInformationEx` لاپەڕەکانی پرۆسێسر، نۆدی NUMA و ئەفیڤینیتێتی گروپ دەخوێنێتەوە، و بە `GetProcessGroupAffinity` پرۆسێسرە نا-دەستبەدەستەکانی پرۆسیس دەپارێزێتەوە؛ ناسنامەی CPU وەک `ژمارەی گروپ << 6 | پۆزیشنی ناو گروپ` کۆد کرابێتەوە، لە کاتی دانان `SetThreadGroupAffinity` داوا دەکرێت.
- قازانی تەواوکردنی بێ-دەوامکردن: هەر کارێکی ڕاچێکراو قازانێکی 64 بایتی بۆ هێڵی گەڕانەوە ڕیزکراو دەگرێت، 32 بایتی یەکەم بە تەواوی لەسەر 64 بیت `OVERLAPPED` دەکاتەوە، ناونیشانی گەڕاوەی کێرن هەمان ناونیشانی قازانە؛ کێشی بنچینەی پەڕەی 4KB ناونیشانەکان دەگەڕێنێتەوە بۆ قازان، ناونیشانە بۆرەکان یان کۆنەکان بەبێ سەلماندنەوە دەڕۆن. ڕوونی `GetQueuedCompletionStatusEx` لە زۆرترین 256 تۆمار کۆدەکاتەوە.
- هەوڵی بێ-دەوامی سیستەم: `WinWake` بە پەلکەی هاوبەشی سێ-دۆخ (بەکاربوون، ڕاگەیاندن کراوە، بێ‌کاربوون) نێوان بنێر و لووپە ئامانجییەکە ڕێکدەخات؛ کاتێک لووپە ئامانجییەکە بەکارە یان هەواڵی چاوەڕوانی هەیە تەنها پەلکەی ئەتۆمی دەگۆڕێت، تەنها کاتێک ئامانج بۆ بێ‌کاربوون چووە ناو `PostQueuedCompletionStatus` تۆماری هەوڵ دەنێرێت.
- شیکردنەوەی هێواشی نیشانەی پسڕاڤ: `AcceptEx`، `GetAcceptExSockaddrs`، `ConnectEx`، `TransmitFile`، `WSARecvMsg`، `WSASendMsg` هەموو بە ژێدەری ناونیشان لە هەر لووپێک جارێک پرسیار دەکرێنەوە و ئەنجامەکان دەپاشێنەوە، شکستیش دەپاشێنرێتەوە. لە کاتی سەرووکارکردن `XP1_IFS_HANDLES` بۆ ڕاڤکردنی هەر ژێدەری ناونیشان بەکاردهێنرێت، کاتێک پشتگیریکراو `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` و `FILE_SKIP_SET_EVENT_ON_HANDLE` دێنرێننەوە، تەواوکردنی ڕەتەوخۆ تۆمار نەدەنێرێت.
- وەرگرتنی بەڕێوەبەری: `tcp_recv_managed` سەرەتا بە `WSARecv`ی سفر بایت چاوەڕووی خوێندنەوە دەکات، بووفەر نییە؛ دواتر بە `FIONREAD` ژمارەی بایتە خوێندراوەکان دەخوێنێتەوە، بەپێی ئاماژە نەزمینە نزیکترین دەگرێت، دواتر یەکجار دەخوێنێتەوە.
- پارچەکردن و یەکگرتنی UDP: `UDP_SEND_MSG_SIZE` پارچەکردنی لای نێر (USO) دابنێت، لە زۆرترین 512 پارچە لە یەک جار، بەردی IPv4 سەروو 65507 بایت، IPv6 65487 بایتە؛ `UDP_RECV_MAX_COALESCED_SIZE` یەکگرتنی لای وەرگر (URO) دادەخاتەوە، `UDP_COALESCED_INFO` و جۆری ڕەوت لە بووفەری کۆنترۆڵی `WSAMSG` بەپێی سنوور پشکنین و دەکوڤن دەکرێن. کاتێک ڕیوڵ پەرگە دەکرێتەوە، `SIO_UDP_CONNRESET` ڕاپۆرتی هەڵەی ناپێویستی پۆرتی ICMP دادەخات.
- ڕیوڵی ناوچەی Unix: ڕیوڵی ڕەوایی `AF_UNIX` لە Windows 10-ەوە، ڕێچکەکان بە UTF-8 کۆد کرابێتەوە و بە NUL کۆتایی دێت، ڕێچکەی بەتاڵ، ناوینی ئابستراكت، NULی ناوەندی و ڕێچکەی زۆر درێژ لە دەرگاوە دێنرێنەوە؛ کڵێنت پێش پەیوەندی پێوستێنی ناونیشانی سێ-بایتی بەتاڵ دەکاتەوە. کاتێک `WSAEADDRINUSE`، تەنها فایلی ڕیوڵی کۆن کە هێشتا خاڵی ڕەشاندنەوەیە و پەیوەندی ڕاڤکراو `WSAECONNREFUSED` دەگەڕێنێتەوە دەسڕدرێتەوە.
- بنەماکانی فایل و پەڕگە: `IoRing`-ی Windows 11 خوێندنەوە و نووسینە بنچینەییەکان و ڕازاندنەوەی گرتووە، نووسینی زیادە، کارەکانی مێتاداتای و کێرنە کۆنەکان بۆ Overlapped دەڕۆن؛ پەیوەندی ڕێچکەی ماوەی تەواوکراو، نووسینەوەی درێژی، ڕوونکردنەوەی پەڕگە و کارە قەرەباڵقەکان بۆ `FsOffload`ی هێڤ-تکای دروستکراو لە کاتی یەکەم بەکارهێنانەوە دەڕوانرێن. `TransmitFile` ناوچەی فایل دەنێرێت بۆ ڕیوڵ، لە زۆرترین 0x7FFF_FFFE بایت لە یەک جار.

## گەیتکۆنتی تایبەتمەندی

| ناوی تایبەتمەندی | کراوەنەوەی هاوبەش | توانای نوێ |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| تایبەتمەندی بەتاڵی بنچینەیی | هیچ | `WinPlatform`، `WinDriver`، `WinWake`، `WinTopo`، `WinClock`، `mono_now_ns`، `AuxDrain`، `WinError` |
| `net` | هیچ | جێبەجێکردنی `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، `NetDriver` |
| `tcp` | `net` | جێبەجێکردنی `TcpDriver`، پەیوەندی `AcceptEx`/`ConnectEx`، نێوین و وەرگرتنی ڤێکتۆری، وەرگرتنی بەڕێوەبەری |
| `udp` | `net` | جێبەجێکردنی `UdpDriver`، نێوین و وەرگرتنی بڕگەی 64 پۆڵا، USO/URO، ECN |
| `uds` | `net` | جێبەجێکردنی `UdsDriver`، کۆدکردنی ڕێچکەی `AF_UNIX` و گەڕانەوەی ڕێچکە کۆنەکان |
| `fs` | هیچ | جێبەجێکردنی `WinFile`، `IoRingSummary`، `FsDriver`، ڕاڤکردنی `IoRing` و `FsOffload` |
| `signal` | هیچ | جێبەجێکردنی `WinSignal`، `SignalDriver`، `simulate_ctrl_event` |

کاتێک `fs` و `tcp` هەردووکیان دادەخرێن، `WinDriver` بەشێکی زیادەی `SendFileDriver` جێبەجێدەکات، و `send_file_handle` و `send_file_raw` دابنێت، بە `TransmitFile` گواستنەوەی فایل بۆ ڕیوڵ تەواو دەکات.

## ڕیزبەندی فایل

- `src/lib.rs`: ڕێکخستنی مۆدیوولەکان، گەیتکۆنتی تایبەتمەندی و دەرکردنی ئاسایی لە ڕەگی crate.
- `src/error.rs`: `WinError` و گۆڕین بۆ `io::Error`.
- `src/iocp.rs`: `WinPlatform`، `WinDriver`، `AuxDrain`، خشتەی قازانەکان، کێشی ناونیشانی پەڕە و کۆکردنەوەی ڕووی تەواوکردن.
- `src/topo.rs`: `WinTopo`، ڕاڤکردنی گروپی پرۆسێسر و NUMA، `WinClock`، `mono_now_ns`.
- `src/wake.rs`: پەلکەی سێ-دۆخی ژیان و هەوڵی `PostQueuedCompletionStatus`، جێبەجێکردنی `WinWake`.
- `src/ioring.rs`: بارکردنی داینامیکی `IoRing`، `IoRingBridge`، `IoRingSummary` و پەیوەندی بە پاکێتی چاوەڕوانی تەواوکردن.
- `src/net.rs`: `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، کێشی پسڕاڤی Winsock و کۆدکردنی ناونیشان.
- `src/tcp.rs`: جێبەجێکردنی `TcpDriver`، `AcceptEx`/`ConnectEx`، نێوین و وەرگرتنی ڤێکتۆری، وەرگرتنی بەڕێوەبەری و `TransmitFile`.
- `src/udp.rs`: جێبەجێکردنی `UdpDriver`، نێوین و وەرگرتنی بڕگەیی، نامەی کۆنترۆڵی USO/URO و گەڕانەوەی پۆڵا-بە-پۆڵا.
- `src/uds.rs`: جێبەجێکردنی `UdsDriver`، کۆدکردنی ناونیشانی ناوخۆیی و گەڕانەوەی ڕێچکە کۆنەکان.
- `src/fs.rs`: `WinFile`، `FsDriver`، `SendFileDriver`، `FsOffload` و بنەماکانی Overlappedی فایل.
- `src/signal.rs`: بێژاندنەوەی ڕووداوەکانی کۆنسۆڵ و `WinSignal`.
- `examples/wake_cancel.rs`: نموونەی هەوڵی نێوان-هێڤ، ڕەوانکردنی یارمەتیدەر، ڕادەستکردنی ناوچەی وەرگیراو و گەڕانەوەی بێ‌کار.

## بەکارهێنان و ڕووی کار

ئەم نموونەی تەواو و چالاککراو لە خوارەوە ڕووبەڕووی `examples/wake_cancel.rs`-ەوە:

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

### ڕەوتەری بنچینەیی و هەوڵی نێوان-هێڤ

- `WinPlatform` `Platform` جێبەجێدەکات، `probe_topo` `WinTopo` گەڕێنێتەوە، `new_driver` `Rc<WinDriver>`ی بۆستکراو بە هێڤی ئێستا و `WinWake`ی گواستنەوەیی نێوان-هێڤ دروستدەکات؛ `WinDriver::new` هەمان کاتە.
- `WinDriver` `IoDriver` جێبەجێدەکات: `flush_submit` سەرەتا سەرچاوە یارمەتیدەران و ناردنی سیگناڵ ڕەوان دەکات، کاتێک `fs` دادەخرێت دواتر ڕیزکاری خولگ ڕەوان دەکات؛ `submit_wait(None)` چاوەڕووی تەواوکردن، هەوڵ یان سیگناڵ دەکات، `Some(d)` ماوەی چاوەڕوانی سنوور دەداتەوە، ماوەی سفر تەنها جارێکی نە-قەرەباڵق کۆدەکاتەوە؛ `reclaim_idle` پەڕە قازانە بێ‌کارەکان، بارە داتەڵەکان و قاپسەرە کۆنەکان دەگەڕێنێتەوە؛ هەروەها `has_dirty_reclaim`، `raw_poll_handle` و `local_wake` دابنێت.
- `WinDriver` لە خۆیەوە `cfg`، `iocp_raw`، `register_reclaim`، `wake_event_cnt`، `live_slot_cnt`، `live_page_cnt`، `orphan_cnt`، `register_aux_drain`، `nop` و `nop_with_buf` هەیە؛ کاتێک `net` دادەخرێت `wsa_ext_query_cnt` دابنێت.
- `AuxDrain::drain` ژمارەی نێوەڕۆکەکانی ئەم خولگە دەگەڕێنێتەوە. `submit_wait` پێش چوونە ناو کێرن و دوای گەڕانەوە جارێک هەر یەک سەرچاوە تۆمارکراوەکان ڕەوان دەکات، بۆیە نێوەڕۆکە بنێرکراوەکان لەلایەن هێڤی بنچینەیی پێویست بە چاوەڕوانی ڕووپۆڵ نییە، نێوەڕۆکە بنێرکراوەکان لەلایەن هێڤی ترەکان لەگەڵ هەوڵ دەگەن.
- `WinWake` `RemoteWake` جێبەجێدەکات، `wake` لە هەر هێڤێک داوا دەکرێت. دوای داخستنی دەست، داواکردن بوو بە کارە بەتاڵ؛ کاتێک لووپە ئامانجییەکە بەکارە یان هەواڵی چاوەڕوانی هەیە تەنها پەلکەی هاوبەش دەگۆڕێت، تەنها کاتێک ئامانج بێ‌کارە تۆماری هەوڵ دەنێرێت. `post_cnt` ژمارەی ناردنی ڕاستەقینە بۆ کێرن ژمارەدەکات.

### ڕاڤکردنی توپۆلۆژی و کاتژمێر

- `WinTopo` `Topology` جێبەجێدەکات، لاپەڕەکانی پرۆسێسر، نۆدی NUMA و گروپی پرۆسێسر دەخوێنێتەوە، بە گروپە دەستبەدەستەکانی پرۆسیس دەپارێزێتەوە، و بە نۆد، لاپەڕەی فیزیکی، ژمارە ڕیزبەندی `allowed_cpu_li` دەکات. `pin_current` ئەفیڤینیتێتی گروپ بۆ بۆستنەوەی هێڤی ئێستا بەکارهێنێت، `pin_verify` ژمارەی گروپ و ماسک دەخوێنێتەوە بۆ پشکنین.
- `WinClock` `Clock` جێبەجێدەکات، `now_ns` و `mono_now_ns` هەردووکیان ژمارەگری کارایی دەخوێننەوە؛ فریکوێنس تەنها لە یەکەم داواکردن دا دەخوێنرێتەوە و دەپاشێنرێتەوە، گۆڕین بە 128 بیت نێوانی بۆ ڕێگری لە تێچوونەوە بەکارهێنرێت.
- مۆدیوولی `platform` تەنها لە دروستکردنی Windows-دا هەیە، `IS_NATIVE` هەمیشە ڕاستە.

### ڕیوڵی گشتی و بووفەرەکان

پێویستە تایبەتمەندی `net` دا بدرێتەوە.

- `UnboundSock` دێسکریپتۆرێکی نە-بۆستنراو بۆ لووپێک بەبەر یەکەوە کۆدەکاتەوە، `AsRawSocket` و `AsSocket` جێبەجێدەکات، `domain` و `sock_type` بۆ بینینی بنەما و جۆر بەکارهێنرێن، و دەکرێت بە نەخۆشی نێوان-هێڤ بگوازردرێتەوە.
- `WinSock` ڕیوڵێکی پەرگاکراو لەلایەن لووپە، `raw_socket`، `raw_handle`، `domain`، `sock_type`، `skip_iocp_on_success` و `is_bound` دابنێت، `AsRawSocket` جێبەجێدەکات؛ کاتێک `tcp` دادەخرێت `AsKtlsFd`یش جێبەجێدەکات. لە خۆڕامانەوەی دەست، سەرەتا هەموو کارە ڕاچێکراوەکانی ئەو دەستە دەڕوونەوە، دواتر دێسکریپتۆر دادەخێتەوە.
- `WinBufPool` `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` و `mapped_byte_cnt` دابنێت؛ `WinManagedBuf` `len`، `cap`، `is_empty`، `class`، `as_slice` دابنێت، و `Deref<[u8]>` و `AsRef<[u8]>` جێبەجێدەکات.
- `WinDriver` `NetDriver` جێبەجێدەکات، `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و `sock_close` دابنێت. هەموو ڕیوڵەکان بە شێوەی ڕاوێژی، نا-میراتەوە و بە شێوەی نە-قەرەباڵق دەکرێنەوە و ڕێکخراوەن؛ کاتێک پەرگەکرێن بە پۆرتی ئەم لووپە دەبۆسترێن، و بەپێی `SockCfg` ڕەوەڵکردنی ناونیشان، `TCP_NODELAY`، بووفەری نێوین و وەرگرتن و `IPV6_V6ONLY` جێبەجێ دەکرێن.

### گواستنەوەی TCP

- کاتێک تایبەتمەندی `tcp` دادەخرێت، `WinDriver` `TcpDriver` جێبەجێدەکات: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- `tcp_accept_unbound` بە `AcceptEx` وەردەگرێت، دێسکریپتۆری نوێ لە دەرەوەی پۆرت دادەخرێتەوە، دەکرێت سەرەتا بۆ ڕەوتەری تر بگوازردرێتەوە و دواتر پەرگە بکات؛ `tcp_connect` و `tcp_connect_with` بە `ConnectEx` پەیوەندییەکە دروستدەکەن، دووەمەکە پۆڵای یەکەم لەگەڵ دەستی دەرکەوتندا دەنێرێتەوە.
- نێوین و وەرگرتنی ڤێکتۆری بە 16 `WSABUF` ناوخۆیی سنووردارن، گەورەتر بڕوان بۆ کێشی دەرەکی دێت؛ `tcp_send_zc` و `tcp_send` یەکسانن، ناردنی ڕاوێژخۆ ڕاستەوخۆ کۆپیی بووفەری داواکەری ناکاتەوە.
- `tcp_recv_managed` بە `WSARecv`ی سفر بایت چاوەڕووی خوێندنەوە دەکات، دوای خوێندنەوەی `FIONREAD` بەپێی ئاماژە بچووکترین بلۆکی پۆڵ دەگرێت؛ کاتێک داتاکان خاوەنێکی تر دەیگرنەوە بلۆکی پۆڵ دەگەڕێنێتەوە و دووبارە چاوەڕۆ دەکات.
- کاتێک `fs` و `tcp` هەردووکیان دادەخرێن، `WinDriver::send_file_handle` و `SendFileDriver::send_file_raw` بە `TransmitFile` بە پارچە گواشتنەوە دەکەن، لە زۆرترین 0x7FFF_FFFE بایت بۆ هەر پارچەیەک؛ کاتێک فایل زووتر تەواو بۆت ژمارەی بایتە نێردراوەکان دەگەڕێنێتەوە.

### کارکردنی بڕگەیی و پارچەکردنی UDP

پێویستە تایبەتمەندی `udp` دا بدرێتەوە.

- `WinDriver` `UdpDriver` جێبەجێدەکات، تێکەڵاوی ڕەتەوخۆ (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، نێوین و وەرگرتنی پۆڵای تاک و بڕگەیی (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) و ڕێڕەوی نە-قەرەباڵقی خێرا (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) هەیە.
- زۆرترین بڕگە 64 داتاپۆڵایە، ناردنی پارچەدار لە زۆرترین 512 پارچەیە. `gso_max_seg` `UDP_SEND_MSG_SIZE` دەخوێنێتەوە بۆ دۆزینەوەی ئەوەی پڕۆڤایدرەکان USO پشتگیری دەکەن یان نەخێر، کاتێک پشتگیریکراو زەبەکانی بەردی تەواو دەگەڕێنێتەوە، ئەگینا 1 دەگەڕێنێتەوە؛ هەڵەکانی نا-پشتگیرکردنی پارچەکردن یان تێچوونەوەی سنوور خۆکارانە دەگەڕێنەوە بۆ ناردنی پۆڵا-بە-پۆڵا.
- `set_gro` بە `UDP_RECV_MAX_COALESCED_SIZE` یەکگرتنی وەرگرتن دادەخاتەوە؛ پڕۆڤایدرە نا-دەستڕاگەیشتووەکان ئەم ڕێکخستنە دەمەرجێنن. بووفەری کۆنترۆڵی نامەی وەرگرتن بە درێژی و ڕیزبەندی یەک-بە-یەک پشکنین دەکرێتەوە، کاتێک ڕەوان کرا یان خراپ بوو کۆدکردن وایەستێت.
- `set_tos_ecn` بۆ IPv4 `IP_TOS` نووسین دەکاتەوە، بۆ IPv6 `IPV6_TCLASS` نووسین دەکاتەوە؛ لای وەرگر لە جۆری ڕەوتی پەیوەستکراو لە `IP_RECVTOS` یان `IPV6_RECVTCLASS` دوو بیتی خوارەوە وەک نیشانەی ECN دەگرێت.
- ڕیوڵی داتاپۆڵا لە کاتی پەرگاکردنەوە `SIO_UDP_CONNRESET = FALSE` ڕێگری لە دەرکەوتنی هەڵەی ناپێویستی پۆرتی ICMP وەک `WSAECONNRESET` لە وەرگرتنە داهاتووەکان دەکات؛ هەروەها `IP_RECVTOS` دادەخرێتەوە، بۆ IPv6 `IPV6_RECVTCLASS` و `IP_RECVTOS`یش دادەخرێنەوە.

### ڕیوڵی ناوچەی Unix

پێویستە تایبەتمەندی `uds` دا بدرێتەوە.

- `WinDriver` `UdsDriver` جێبەجێدەکات، `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` دابنێت.
- ڕێچکە دەبێت ڕێچکەی سیستەمی فایلێک بێت کە بۆ UTF-8 کۆد کرابێتەوە؛ ڕێچکەی بەتاڵ، ناوینی ئابستراكت بە یەکەم بایت NUL، NULی ناوەندی، و درێژی کە بەگەڵ NULی کۆتایی ناچێتە `sun_path` هەموو لە دەرگاوە دێنرێنەوە.
- Windows داواکە ڕیوڵی ئامانجی `ConnectEx` سەرەتا ناونیشانی ناوخۆیی بێت، بۆیە کڵێنت سەرەتا ناونیشانی سێ-بایتی بەتاڵ دەبەستێتەوە؛ `AcceptEx` لە هەر وەرگرتنێک بۆشایی ناونیشانی تەواوی هەردوو لایەک و کەمێکی داواکراو لە بەڵگەنامە جێدەبێتەوە.
- `uds_bind` کاتێک `WSAEADDRINUSE` ڕوودەدات ئەو نێوەڕۆکە پشکنین دەکات: تە

### کارگێڕانی فایل و ناردنی بەبێ کۆپیکردن

پێویستە تایبەتمەندی `fs` دا بدرێتەوە.

- `WinFile` `AsRawHandle` و `Debug` جێبەجێدەکات. دەست بە `Rc<OwnedHandle>` پاشەکەوت دەکرێتەوە، هەر کارێکی ڕاچێکراو کۆپی تایبەتی خۆی هەیە، دوای ڕوونی future و لاخستنەوەی بڕوانا هێشتا دوایین خاوەن دەستێک دادەخاتەوە.
- `WinDriver` `FsDriver` جێبەجێدەکات: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، و هەروەها `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- `file_read_at` و `file_write_at` لە کاتی دەستبەدەستبووندا بۆ `IoRing` دەنێرنەوە، نووسینی زیادە و دەستە نا-پشتگیرکراوەکان بۆ Overlapped دەڕۆن؛ `file_sync` سەرەتا ڕازاندنەوەی خولگ بەکاردهێنێت، شکست دوای ئەوە بۆ `FsOffload` دەڕوات؛ `file_set_len` و `file_alloc` بە `FileEndOfFileInfo` و `FileAllocationInfo`-ی `SetFileInformationByHandle` تەواودەکرێنەوە، دووەمەکە تەنها ڕیزشکەپێش گەورەدەکات و بچووک ناکاتەوە؛ `file_advise` داتاکان نەگۆڕێت و ڕاستەوخۆ سەرکەوتوو دەگەڕێنێتەوە.
- `overlapped_read_at` و `overlapped_write_at` بۆرگەڕان بە ڕێڕەوی ڕووی تەواوکردن جێبەجێدەکرێنەوە، بۆیە قەسەرە گەڕانەوەییەکان لەسەر کێرنە پشتگیرکەرە خولگەکان ڕەوت دەکرێن. `fs_offload_pending_cnt` و `fs_offload_orphan_cnt` کارە نە-تەواوکراوەکان و ڕوونراوە-بۆت-خۆ-نە-کۆکراوەکان ڕاکاردەن.
- `FsOffload` لە یەکەم پەیوەندی قەرەباڵقی فایل دەستپێدەکات، هێڤ-تکای جێبەجێکردنی کردنەوە، ڕازاندنەوە، گۆڕینی درێژی، پێش-دەوامکردن، مێتاداتا و کارەکانی پەڕگە؛ ئەرکەکان بە ڕەنێوە دەگەن، ئەنجامی تەواو و هەوڵێک بۆ لووپ دەگەڕێنەوە، کاتێک لووپ دەرچوو سەرەتا ڕەنێوە دادەخاتەوە دواتر چاوەڕوانی کۆتایی هێڤ دەکات.
- `ioring_info` `Option<IoRingSummary>` دەگەڕێنێتەوە، لە ناویدا `version`، `sq_size`، `cq_size` و هەروەها `can_read`، `can_write`، `can_flush`، `can_cancel` خولگی ئێستا ڕوون دەکەنەوە؛ `ioring_sentinel_cnt` و `ioring_cqe_cnt` تۆماری هەوڵ و بڕگەکانی تەواوکردن ژمارەدەکەن. کاتێک خولگ نا-دەستڕاگەیشتووە هەموو کارەکان ڕەوتە گەڕانەوەی Overlapped هەڵدەگرن.

### سیگناڵی کۆنسۆڵ

پێویستە تایبەتمەندی `signal` دا بدرێتەوە.

- `WinSignal` دەستی بێژاندنەوەی ڕووداوەکانی کۆنسۆڵە، `WinDriver` `SignalDriver` جێبەجێدەکات: `signal_supported` `SignalSet::SHUTDOWN` دەگەڕێنێتەوە، دواوەی قەرەباڵق، کۆتایی، داخستن، نا-بێژاندن و کۆتاییهێنان (`CTRL_CLOSE_EVENT` بۆ `SignalKind::Close` ڕەوت دەکرێتەوە، `SignalKind::Hangup` تەنها لەلایەن Unix-ەوە دێت، لێرە نا-پشتگیر دەگەڕێتەوە)؛ `signal_open` کۆمەڵەی داواکراو پشکنین دەکات، `signal_next` چاوەڕوانی ناردنی داهاتوو دەکات. دەست تەنها بە ڕەفتاری لاواز بۆ لووپە خاوەنەکەی تێدەکات، دوای تۆزاندنی لووپ داواکردن هەڵە دەگەڕێنێتەوە؛ بەکارهێنانی ئەو دەستە لەلایەن ڕەوتەری لووپێکی تر ڕەت دەکرێتەوە، `signal_close` بێژاندنەوە بە شێوەی هێدا-یەکسان بەرچاو دەکات. پێش کردنەوەی دەستی نوێ سەرەتا ناردنە مێژووییەکان کۆدەکرێنەوە، ڕووداوەکان دووبارە لەسەر ناگەڕێنەوە.

### دروستکردنی خولگە-پلاتفۆرمی نا-Windows

لە ئامانجە نا-Windows-ەکاندا مۆدیوولی ڕەوتەر، تۆڕ، فایل و سیگناڵ کۆمپایل ناکرێن، تەنها `WinError` و `From<WinError> for io::Error` دەردەکەنەوە، مۆدیوولی `platform`یش نییە. بۆیە کارگێڕی سەرەوە دەتوانێت لە ژینگەکان وەک Linux، macOS و تر کۆمپایل و پشکنینی خولگە-پلاتفۆرم تەواو بکات.
