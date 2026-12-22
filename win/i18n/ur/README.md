[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio رن ٹائم کا ونڈوز بیک اینڈ، MSVC ٹول چین کے لیے، کمپلیشن پورٹ اور ونڈوز 11 `IoRing` پر براہِ راست مبنی، سنگل کور ایکسیکوشن لوپ کو پروسیسر گروپ ٹوپولاجی، کراس تھریڈ واکنگ، TCP، UDP، یونیکس ڈومین سوکٹ اور فائل پرامیٹیاں فراہم کرتا ہے۔

ونڈوز کا کمپلیشن پورٹ ایونٹ کی قسم میں تمیز نہیں کرتا؛ ایک انتظار میں متعدد کمپلیشن ریکارڈز اکٹھے کیے جا سکتے ہیں۔ `hio_win` ہر لوپ کے لیے کنکارینسی درجہ 1 والا ذاتی پورٹ تخلیق کرتا ہے، سبمٹ، ہاروِسٹ اور واکنگ کو ایک ہی تھریڈ میں مرکوز کرتا ہے؛ جے لوگیکل پروسیسرز کی تعداد 64 سے تجاوز کرے تو افنیتی پروسیسر گروپ کے مطابق اینکوڈ کی جاتی ہے۔ فائل لیول ونڈوز 11 پر `IoRing` کے کمپلیشن ایونٹس کو `NtAssociateWaitCompletionPacket` کے ذریعے اسی پورٹ میں ضم کرتا ہے، پرانے کورنلز اور سپورٹڈ نہ ہونے والی آپریشنز Overlapped پر واپس جاتی ہیں۔

## بنیادی خصوصیات

- ملٹی پروسیسر گروپس: `WinTopo` `GetLogicalProcessorInformationEx` کے ذریعے پروسیسر کورز، NUMA نڈز اور گروپ افنیتی پڑھتا ہے، اور `GetProcessGroupAffinity` سے اُس پروسیس کے لیے دستیاب نہ ہونے والے پروسیسرز کو فلٹر کرتا ہے؛ CPU شناخت کو `گروپ نمبر << 6 | گروپ اندر پوزیشن` کی صورت میں اینکوڈ کیا جاتا ہے، پلیسمنٹ کے وقت `SetThreadGroupAffinity` درکار کیا جاتا ہے۔
- زیرو الوکیشن کمپلیشن سلوٹس: ہر انِ فی آپریشن 64 بائٹ کا، کیش لائن علیگڈ ایک سلوٹ سمیٹا ہے، پہلے 32 بائٹ 64-بٹ `OVERLAPPED` کو بالکل ڈھکتے ہیں؛ کورنل سے واپس آنے والا پتہ اسی سلوٹ کا پتہ ہوتا ہے؛ 4KB پیج بیس ایڈریس کیش پتے کو سلوٹ میں واپس ریزولف کرتا ہے، بیرونی یا مرّے ہوئے پتے براہِ راست نظرانداز کر دیے جاتے ہیں بغیر ڈی ریفرنس کے۔ ایک `GetQueuedCompletionStatusEx` میں زیادہ سے زیادہ 256 ریکارڈز اکٹھے کیے جا سکتے ہیں۔
- بغیر سسٹم کال واکنگ: `WinWake` رننگ، نوٹیفائیڈ، آئیڈل—تین حالت والے مشترکہ فلگ کے ذریعے ایسیںڈر اور ٹارگٹ لوپ کو تنزیم کرتا ہے؛ جے ٹارگٹ لوپ رننگ ہو یا پہلے سے پینڈنگ نوٹیفیکیشن موجود ہو تو صرف ایٹمک فلگ تبدیل ہوتا ہے، صرف جے ٹارگٹ آئیڈل حالت میں پہلے سے گھوسا ہو تو `PostQueuedCompletionStatus` کے ذریعے واکی ورڈکٹر ڈلیور کیا جاتا ہے۔
- ایکسٹینڈڈ پوائنٹرز کی لےزِ ریزولیشن: `AcceptEx`، `GetAcceptExSockaddrs`، `ConnectEx`، `TransmitFile`، `WSARecvMsg`، `WSASendMsg` سب ایڈریس فیملی کے لحاظ سے ہر لوپ اندر ایک بار دریافت کیے اور نتیجہ کیش کیا جاتا ہے، ناکامی کو بھی کیش کیا جاتا ہے۔ آئی نیشلائزیشن کے وقت `XP1_IFS_HANDLES` کے ذریعے ہر ایڈریس فیملی کی ٹیسٹنگ کی جاتی ہے، سپورٹ ہونے پر `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` اور `FILE_SKIP_SET_EVENT_ON_HANDLE` سیٹ کیے جاتے ہیں، سینکرونیس کمپلیشن پر اب ریکارڈ ڈلیور نہیں کیے جاتے۔
- مینیجنڈ ریسیپشن: `tcp_recv_managed` پہلے زیرو بائٹ `WSARecv` سے ریڈیبل ہونے کا انتظار کرتا ہے، کوئی بفر نہیں لیتا؛ پھر `FIONREAD` سے ریڈیبل بائٹس کی تعداد پڑھتا ہے، ہنٹ کے مطابق قریب ترین سائز کلاس بطورِ قرض اٹھاتا ہے، اور بعد میں ایک بار میں پڑھ لیتا ہے۔
- UDP سیگمینٹیشن اور کوئلیشن: `UDP_SEND_MSG_SIZE` سینڈنگ سائیڈ سیگمینٹیشن (USO) فراہم کرتا ہے، ایک بار میں زیادہ سے زیادہ 512 سیکشنز، IPv4 لوڈ کی حد 65507 بائٹس، IPv6 کی 65487 بائٹس؛ `UDP_RECV_MAX_COALESCED_SIZE` ریسیونگ سائیڈ کوئلیشن (URO) فعال کرتا ہے، `UDP_COALESCED_INFO` اور ٹریفک کلاس `WSAMSG` کنٹرول بفر سے باؤنڈری ویلیڈیشن کے ساتھ ڈی کوڈ کیے جاتے ہیں۔ سوکٹ اپوژیشن کے وقت `SIO_UDP_CONNRESET` کے ذریعے ICMP پورٹ نان رِچ ایبل ایرر رپورٹنگ بند کر دی جاتی ہے۔
- یونیکس ڈومین سوکٹس: ونڈوز 10 سے `AF_UNIX` اسٹریم سوکٹس، پاتھ UTF-8 میں اینکوڈ اور NUL سے ختم ہوتی ہے، خالی پاتھ، ایب اسٹریکٹ نیم، اندرونی NUL اور لمبی پاتھز مسترد کی جاتی ہیں؛ کلائنٹ کنکشن سے پہلے تین بائٹس خالی ایڈریس بائنڈ کی جاتی ہے۔ `WSAEADDRINUSE` پر صرف وہ پرانی سوکٹ فائلز حذف کی جاتی ہیں جو ابھی بھی ری ریسلشن پوائنٹ ہوں اور پروب کنکشن `WSAECONNREFUSED` لوٹائے۔
- فائل اور ڈائریکٹری پرامیٹیاں: ونڈوز 11 کی `IoRing` پوزیشنڈ ریڈ/لک اور فلیش سنبھالتی ہے، ایپینڈ رائیٹنگ، میٹا ڈیٹا آپریشنز اور پرانے کورنلز Overlapped پر جاتے ہیں؛ اوپن ٹائم آؤٹ پاتھز، لینتھ ری رائیٹ، ڈائریکٹری ایممیویشن وغیرہ بلکنگ کالز پہلی بار استعمال پر شروع ہونے والے سنگل تھریڈ `FsOffload` پر دے دی جاتی ہیں۔ `TransmitFile` فائل رینج کو سوکٹ میں بھیجتی ہے، ایک بار کی حد 0x7FFF_FFFE بائٹس۔

## فیچر گٹنگ

| فیچر نام     | وابستہ فعال | نئی صلاحیتیں |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ڈیفالٹ خالی فیچر | کوئی نہیں       | `WinPlatform`، `WinDriver`، `WinWake`، `WinTopo`، `WinClock`، `mono_now_ns`، `AuxDrain`، `WinError` |
| `net`      | کوئی نہیں       | `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، `NetDriver` امپلیمنٹیشن |
| `tcp`      | `net`    | `TcpDriver` امپلیمنٹیشن، `AcceptEx`/`ConnectEx` کنکشن، ویکٹر سینڈ/ریس، مینیجنڈ ریسپشن |
| `udp`      | `net`    | `UdpDriver` امپلیمنٹیشن، 64 پیکیٹ بیچ سینڈ/ریس، USO/URO، ECN |
| `uds`      | `net`    | `UdsDriver` امپلیمنٹیشن، `AF_UNIX` پاتھ اینکوڈنگ اور پرانی پاتھز کی ری کوری |
| `fs`       | کوئی نہیں       | `WinFile`، `IoRingSummary`، `FsDriver` امپلیمنٹیشن، `IoRing` پروبینگ اور `FsOffload` |
| `signal`   | کوئی نہیں       | `WinSignal`، `SignalDriver` امپلیمنٹیشن، `simulate_ctrl_event` |

جے `fs` اور `tcp` دونوں ایک ساتھ فعال ہوں، تو `WinDriver` اضافی طور پر `SendFileDriver` امپلیمنٹ کرتا ہے، اور `send_file_handle` اور `send_file_raw` فراہم کرتا ہے، `TransmitFile` کے ذریعے فائل سے سوکٹ کی منتقلی مکمل ہوتی ہے۔

## فائل لائوٹ

- `src/lib.rs` ماڈیول آرگنائزیشن، فیچر گٹنگ اور crate روٹ عوامی ایکسپورٹس۔
- `src/error.rs` `WinError` اور `io::Error` میں کنورژن۔
- `src/iocp.rs` `WinPlatform`، `WinDriver`، `AuxDrain`، سلوٹ ٹیبلز، پیج ایڈریس کیش اور کمپلیشن پورٹ ہاروِسٹنگ۔
- `src/topo.rs` `WinTopo`، پروسیسر گروپ اور NUMA پروبینگ، `WinClock`، `mono_now_ns`۔
- `src/wake.rs` تین حالتوں والا واکی فلگ اور `PostQueuedCompletionStatus` واکنگ، `WinWake` امپلیمنٹیشن۔
- `src/ioring.rs` `IoRing` ڈائنامک لوڈنگ، `IoRingBridge`، `IoRingSummary` اور واٹنگ کمپلیشن پیکٹ ایسوس ایشن۔
- `src/net.rs` `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، ون ساک ایکسٹینشن کیش اور ایڈریس اینکوڈنگ۔
- `src/tcp.rs` `TcpDriver` امپلیمنٹیشن، `AcceptEx`/`ConnectEx`، ویکٹر سینڈ/ریس، مینیجنڈ ریسپشن اور `TransmitFile`۔
- `src/udp.rs` `UdpDriver` امپلیمنٹیشن، بیچ سینڈ/ریس، USO/URO کنٹرول میسیجز اور پیکیٹ-بائ-پیکیٹ فیل بیک۔
- `src/uds.rs` `UdsDriver` امپلیمنٹیشن، لوکل ایڈریس اینکوڈنگ اور پرانی پاتھز کی ری کوری۔
- `src/fs.rs` `WinFile`، `FsDriver`، `SendFileDriver`، `FsOffload` اور Overlapped فائل پرامیٹیاں۔
- `src/signal.rs` کنسول ایونٹ سبسکرپشن اور `WinSignal`۔
- `examples/wake_cancel.rs` کراس تھریڈ واکنگ، آکسلییری ڈریین، اسٹیجڈ سبمٹ اور آئیڈل ری کوری کا ڈیمو۔

## استعمال اور انٹرفیس

ذیل میں مکمل قابلِ چالو مثال `examples/wake_cancel.rs` کے مطابق ہے:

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

### بنیادی ڈرائیور اور کراس تھریڈ واکنگ

- `WinPlatform` `Platform` امپلیمنٹ کرتا ہے، `probe_topo` `WinTopo` لوٹاتے ہیں، `new_driver` موجودہ تھریڈ سے بائنڈ `Rc<WinDriver>` اور کراس تھریڈ ٹرانسفر قابل `WinWake` تخلیق کرتا ہے؛ `WinDriver::new` مساوی طور پر دستیاب ہے۔
- `WinDriver` `IoDriver` امپلیمنٹ کرتا ہے: `flush_submit` پہلے آکسلییری ذرائع اور سگنل ڈلیوریز کو خالی کرتا ہے، `fs` فعال ہونے پر رِنگ کوئولوشن بھی فلش ہوتی ہے؛ `submit_wait(None)` تکمیل، واکنگ یا سگنل کا انتظار کرتا ہے، `Some(d)` انتظار کی مدت مقرر کرتا ہے، زیرو مدت صرف ایک غیر بلکنگ ہاروِسٹ کرتا ہے؛ `reclaim_idle` آئیڈل سلوٹ پیجز، اوریفن لوڈز اور ایکسپائرڈ ویک ہکس ری کور کرتا ہے؛ ساتھ میں `has_dirty_reclaim`، `raw_poll_handle` اور `local_wake` بھی دستیاب ہیں۔
- `WinDriver` بطورِ اپنی `cfg`، `iocp_raw`، `register_reclaim`، `wake_event_cnt`، `live_slot_cnt`، `live_page_cnt`، `orphan_cnt`، `register_aux_drain`، `nop` اور `nop_with_buf` شامل ہے؛ `net` فعال کرنے پر `wsa_ext_query_cnt` دستیاب ہوتا ہے۔
- `AuxDrain::drain` حاضر راؤند میں پروسیس کیے گئے انٹریز کی تعداد لوٹاتا ہے۔ `submit_wait` کورنل میں داخل ہونے سے پہلے اور واپس آنے کے بعد ہر بار رجسٹرڈ ذرائع کو ایک بار خالی کرتا ہے، اس لیے کور تھریڈ میں ڈالے گئے انٹریز کو ٹائمر کا انتظار نہیں کرنا، دیگر تھریڈز میں ڈالے گئے انٹریز واکنگ کے ساتھ مل کر پہنچتے ہیں۔
- `WinWake` `RemoteWake` امپلیمنٹ کرتا ہے، `wake` کسی بھی تھریڈ سے درکار کیا جا سکتا ہے۔ ہینڈل بند ہوئے کے بعد کال خالی آپریشن بن جاتا ہے؛ ٹارگٹ لوپ رننگ ہو یا پہلے سے پینڈنگ نوٹیفیکیشن ہو تو صرف شیئرڈ فلگ تبدیل ہوتا ہے، ٹارگٹ آئیڈل ہو تو واکی ورڈکٹر ڈلیور ہوتا ہے۔ `post_cnt` اصل میں کورنل میں داخل ہونے والی ڈلیوریز کی گنتی کرتا ہے۔

### ٹوپولاجی پروبینگ اور کلک

- `WinTopo` `Topology` امپلیمنٹ کرتا ہے، پروسیسر کورز، NUMA نڈز اور پروسیسر گروپس پڑھتا ہے، پروسیس کے دستیاب گروپس سے فلٹر کرتا ہے، اور نڈ، فزیکل کور، نمبر کے حساب سے `allowed_cpu_li` کو ترتیب دیتا ہے۔ `pin_current` گروپ افنیتی سے موجودہ تھریڈ کو بائنڈ کرتا ہے، `pin_verify` گروپ نمبر اور ماسک کو پڑھ کر ویلیڈیشن کرتا ہے۔
- `WinClock` `Clock` امپلیمنٹ کرتا ہے، `now_ns` اور `mono_now_ns` دونوں پرفارمنس کانٹر پڑھتے ہیں؛ فریکوئنسی صرف پہلی بار دریافت پر پڑھی اور کیش کی جاتی ہے، کنورژن 128-بٹ انٹرمیڈیٹ ویلیو سے ہوتی ہے تاکہ اوور فلو سے بچا جا سکے۔
- `platform` ماڈیول صرف ونڈوز بلڈ میں موجود ہے، `IS_NATIVE` ہمیشہ سچ (true) ہے۔

### عمومی سوکٹس اور بفرز

`net` فیچر فعال ہونا ضروری ہے۔

- `UnboundSock` اُس ڈیسکرپٹر کو وراپ کرتا ہے جو ابھی کسی لوپ سے منسلک نہیں، `AsRawSocket` اور `AsSocket` امپلیمنٹ کرتا ہے، `domain` اور `sock_type` سے پراٹوکول فیملی اور قسم دیکھی جا سکتی ہے، اور تھریڈ سے تھریڈ ویلیو ٹرانسفر بھی ممکن ہے۔
- `WinSock` وہ سوکٹ ہے جسے لوپ نے اپنایا ہے، `raw_socket`، `raw_handle`، `domain`، `sock_type`، `skip_iocp_on_success` اور `is_bound` فراہم کرتا ہے، `AsRawSocket` امپلیمنٹ کرتا ہے؛ `tcp` فعال ہونے پر `AsKtlsFd` بھی امپلیمنٹ ہوتا ہے۔ ڈیسٹرکشن کے وقت پہلے اُس ہینڈل کی تمام انِ فی آپریشنز منسوخ کی جاتی ہیں، پھر ڈیسکرپٹر بند کیا جاتا ہے۔
- `WinBufPool` `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` اور `mapped_byte_cnt` فراہم کرتا ہے؛ `WinManagedBuf` `len`، `cap`، `is_empty`، `class`، `as_slice` فراہم کرتا ہے، اور `Deref<[u8]>` اور `AsRef<[u8]>` امپلیمنٹ کرتا ہے۔
- `WinDriver` `NetDriver` امپلیمنٹ کرتا ہے، `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` اور `sock_close` فراہم کرتا ہے۔ تمام سوکٹس اوورلیپنگ، نان ہیریٹیبل طریقے سے کھولے جاتے ہیں اور نان بلکنگ سیٹ کیے جاتے ہیں؛ اپوژیشن پر اسی لوپ کے پورٹ سے بائنڈ ہوتے ہیں، اور `SockCfg` کے مطابق ایڈریس ری یوز، `TCP_NODELAY`، سینڈ/ریس بفرز اور `IPV6_V6ONLY` لاگو کیے جاتے ہیں۔

### TCP ٹرانسفر

- `tcp` فیچر فعال ہونے کے بعد، `WinDriver` `TcpDriver` امپلیمنٹ کرتا ہے: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` اور `tcp_shutdown`۔
- `tcp_accept_unbound` `AcceptEx` سے ریسیپشن کرتا ہے، نیا ڈیسکرپٹر پورٹ کے باہر کھولا جاتا ہے، پہلے دوسرے کور پر منتقل کیا جا سکتا ہے پھر اپنایا جا سکتا ہے؛ `tcp_connect` اور `tcp_connect_with` `ConnectEx` سے کنکشن بناتے ہیں، دوسرا پہلا پیکیٹ ہینڈ شیک کے ساتھ بھیجتا ہے۔
- ویکٹر سینڈ/ریس کی حد 16 ان لائن `WSABUF` ہے، اس سے اوپر ہِپ پر منتقل ہو جاتا ہے؛ `tcp_send_zc` اور `tcp_send` ایک جیسے ہیں، اوورلیپنگ سینڈ خود سے کالر بفر کی نقل نہیں کرتا۔
- `tcp_recv_managed` زیرو بائٹ `WSARecv` سے ریڈیبل ہونے کا انتظار کرتا ہے، `FIONREAD` پڑھنے کے بعد ہنٹ کے مطابق سب سے چھوٹے سائز کے پول بلاک کو بطورِ قرض اٹھاتا ہے؛ ڈیٹا دوسرے ریڈرز لے لیں تو پول بلاک واپس کیا جاتا ہے اور دوبارہ انتظار کیا جاتا ہے۔
- جے `fs` اور `tcp` دونوں فعال ہوں، تو `WinDriver::send_file_handle` اور `SendFileDriver::send_file_raw` `TransmitFile` سے بلاک وار منتقلی کرتے ہیں، ایک بلاک کی حد 0x7FFF_FFFE بائٹس؛ فائل آگے ختم ہو تو بھیجے گئے بائٹس کی تعداد لوٹی جاتی ہے۔

### UDP بیچ پروسیسنگ اور سیگمینٹیشن

`udp` فیچر فعال ہونا ضروری ہے۔

- `WinDriver` `UdpDriver` امپلیمنٹ کرتا ہے، شامل سینکرونیس کانفیگریشن (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، اسنکرونس سنگل پیکیٹ اور بیچ سینڈ/ریس (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) اور نان بلکنگ فاسٹ پاتھ (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`)۔
- ایک بیچ کی حد 64 ڈیٹا گرامز ہے، سیگمینٹڈ سینڈنگ زیادہ سے زیادہ 512 سیکشنز۔ `gso_max_seg` `UDP_SEND_MSG_SIZE` پڑھ کر چیک کرتا ہے کہ پراوائیڈر USO سپورٹ کرتا ہے یا نہیں، سپورٹ پر پورا لوڈ بجٹ لوٹایا جاتا ہے، ورنہ 1 لوٹایا جاتا ہے؛ سیگمینٹیشن کی سپورٹ نہ ہونے یا حد سے تجاوز کی خطا خود بخود پیکیٹ-بائ-پیکیٹ سینڈنگ پر واپس جاتی ہے۔
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` سے ریسیونگ کوئلیشن چالو/بند کرتا ہے؛ دستیاب نہ ہونے والے پراوائیڈرز اُس سیٹنگ کو نظرانداز کرتے ہیں۔ ریسیوڈ میسج کے کنٹرول بفرز کو لمبائی اور آف سیٹ کے حساب سے ایک ایک کر کے ویلیڈیٹ کیا جاتا ہے، ٹرنکیٹ یا کارپٹ ہونے پر ڈی کوڈنگ رک جاتی ہے۔
- `set_tos_ecn` IPv4 کے لیے `IP_TOS` لکھتا ہے، IPv6 کے لیے `IPV6_TCLASS`؛ ریسیونگ اینڈ `IP_RECVTOS` یا `IPV6_RECVTCLASS` سے ملنے والے ٹریفک کلاس کے آخری دو بٹس کو ECN کوڈ پوائنٹ کے طور پر استعمال کرتا ہے۔
- ڈیٹا گرام سوکٹس اپوژیشن پر `SIO_UDP_CONNRESET = FALSE` سے ICMP پورٹ نان رِچ ایبل کو بعد کی ریسیپشن میں `WSAECONNRESET` کی شکل میں ظاہر ہونے سے روکتا ہے؛ ساتھ میں `IP_RECVTOS` فعال ہوتا ہے، IPv6 کے لیے اضافی طور پر `IPV6_RECVTCLASS` اور `IP_RECVTOS` بھی فعال کیے جاتے ہیں۔

### یونیکس ڈومین سوکٹس

`uds` فیچر فعال ہونا ضروری ہے۔

- `WinDriver` `UdsDriver` امپلیمنٹ کرتا ہے، `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` اور `uds_shutdown` فراہم کرتا ہے۔
- پاتھ لازمی طور پر UTF-8 میں اینکوڈ ہو سکنے والی فائل سسٹم پاتھ ہونی چاہیے؛ خالی پاتھ، پہلا بائٹ NUL ہونے والا ایب اسٹریکٹ نیم، اندرونی NUL، اور آخری NUL سمیت `sun_path` میں نہ جانیے والا لمبائی—سب مسترد کی جاتی ہیں۔
- ونڈوز کا تقاضا ہے کہ `ConnectEx` کا ٹارگٹ سوکٹ پہلے لوکل ایڈریس رکھتا ہو، اس لیے کلائنٹ پہلے تین بائٹس خالی ایڈریس بائنڈ کرتا ہے؛ `AcceptEx` ہر ریسیپشن پر دونوں طرف مکمل ایڈریس اسٹوریج اور دستاویزات میں مطلوبہ اضافی جگہ مخصوص رکھتا ہے۔
- `uds_bind` `WSAEADDRINUSE` سے ٹکرا کر اُس انٹری کو چیک کرتا ہے: صرف وہ پرانی سوکٹ فائلز حذف کر کے دوبارہ کوشش کی جاتی ہے جو ابھی بھی ری ریسلشن پوائنٹ ہوں اور پروب کنکشن `WSAECONNREFUSED` لوٹائے؛ فعال لسنر، عام فائلیں، ڈائریکٹریاں اور سیمبولک لنکس ویسے ہی رکھ دیے جاتے ہیں۔

### فائل آپریشنز اور زیرو-کاپی سینڈنگ

`fs` فیچر فعال ہونا ضروری ہے۔

- `WinFile` `AsRawHandle` اور `Debug` امپلیمنٹ کرتا ہے۔ ہینڈل `Rc<OwnedHandle>` میں محفوظ ہوتا ہے، ہر انِ فی آپریشن اپنا کلون رکھتا ہے، فیوچر منسوخ اور ویلیو دور ہو کے بعد بھی آخری ہولڈر بند کرتا ہے۔
- `WinDriver` `FsDriver` امپلیمنٹ کرتا ہے: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔
- `file_read_at` اور `file_write_at` دستیاب ہونے پر `IoRing` میں سبمٹ ہوتے ہیں، ایپینڈ رائیٹنگ اور سپورٹڈ نہ ہونے والے فائل ہینڈلز Overlapped پر جاتے ہیں؛ `file_sync` پہلے رِنگ فلیش استعمال کرتا ہے، ناکام ہونے پر `FsOffload` کو دیتا ہے؛ `file_set_len` اور `file_alloc` `SetFileInformationByHandle` کے `FileEndOfFileInfo` اور `FileAllocationInfo` سے مکمل ہوتے ہیں، دوسرا صرف ریزرو اتارنا ہے، چھوٹا نہیں کرتا؛ `file_advise` ڈیٹا تبدیل نہیں کرتا، براہِ راست کامیابی لوٹاتا ہے۔
- `overlapped_read_at` اور `overlapped_write_at` لازماً کمپلیشن پورٹ پاتھ پر جاتے ہیں، تاکہ فیل بیک برانچ کو رِنگ سپورٹ والے کورنل پر ثابت کر کے ویلیڈیٹ کیا جا سکے۔ `fs_offload_pending_cnt` اور `fs_offload_orphan_cnt` نامکمل اور منسوخ شدہ لیکن ہاروِسٹ نہ ہونے والے ٹاسکس کو نذیر کرتے ہیں۔
- `FsOffload` پہلی بلکنگ فائل کال پر شروع ہوتا ہے، سنگل تھریڈ اوپن، سینک، لینتھ ایڈجسٹمنٹ، پری آلوکیشن، میٹا ڈیٹا اور ڈائریکٹری آپریشنز انجام دیتا ہے؛ ٹاسکس چینل کے ذریعے پہنچتے ہیں، تکمیل کا نتیجہ اور ایک واکی لوپ میں لوٹتا ہے، لوپ نکلنے پر پہلے چینل بند کیا جاتا ہے پھر تھریڈ کے اختتام کا انتظار کیا جاتا ہے۔
- `ioring_info` `Option<IoRingSummary>` لوٹاتا ہے، جس میں `version`، `sq_size`، `cq_size` اور `can_read`، `can_write`، `can_flush`، `can_cancel` موجودہ رِنگ کی وضاحت کرتے ہیں؛ `ioring_sentinel_cnt` اور `ioring_cqe_cnt` واکی ورڈکٹرز اور کمپلیشن آئٹمز کی گنتی کرتے ہیں۔ رِنگ دستیاب نہ ہونے پر تمام آپریشنز Overlapped فیل بیک برقرار رہتے ہیں۔

### کنسول سگنل

`signal` فیچر فعال ہونا ضروری ہے۔

- `WinSignal` کنسول ایونٹ سبسکرپشن ہینڈل ہے، `WinDriver` `SignalDriver` امپلیمنٹ کرتا ہے: `signal_supported` `SignalSet::SHUTDOWN` لوٹاتا ہے، جو انٹرنپٹ، اگزٹ، کلوز، لاگ آؤٹ اور ٹیرمینیٹ کو ڈھکتا ہے (`CTRL_CLOSE_EVENT` `SignalKind::Close` میں ماپیا جاتا ہے، `SignalKind::Hangup` صرف یونیکس فراہم کرتا ہے، یہاں سپورٹڈ نہ ہونا لوٹایا جاتا ہے)؛ `signal_open` درخواست شدہ سیٹ کی تصدیق کرتا ہے، `signal_next` اگلی ڈلیوری کا انتظار کرتا ہے۔ ہینڈل اپنی متعلقہ لوپ کو صرف ویک ریفرنس رکھتا ہے، لوپ تخریب کے بعد کال خطا لوٹاتی ہے؛ دوسرے لوپ کے ڈرائیور کے ذریعے اُس ہینڈل کا استعمال مسترد کیا جاتا ہے، `signal_close` آئیڈیمپوٹنٹ طور پر سبسکرپشن کو آزاد کرتا ہے۔ نیا ہینڈل کھولنے سے پہلے تاریخی ڈلیوریز اکٹھی کی جاتی ہیں، ایونٹس اُس پر دوبارہ نہیں چلائی جاتیں۔

### غیر-ونڈوز کراس بلڈ

غیر-ونڈوز ٹارگٹس میں ڈرائیور، نیٹ ورکنگ، فائل اور سگنل ماڈیولز کامپائل نہیں ہوتیں، صرف `WinError` اور `From<WinError> for io::Error` ایکسپورٹ ہوتے ہیں، `platform` ماڈیول بھی موجود نہیں ہوتا۔ اسی لیے اوپر وارک اسپیس Linux، macOS وغیرہ ماحولوں میں کراس پلیٹ فارم کمپائلیشن اور چیک مکمل کر سکتا ہے۔
