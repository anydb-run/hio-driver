[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

پشتیبان ویندوز برای زمان اجرای hio، با هدف زنجیرهٔ ابزار MSVC، مستقیماً بر پورت‌های تکمیل و `IoRing` ویندوز 11 پیاده‌سازی شده است و توپولوژی گروه‌های پردازنده، بیدارسازی میان‌رشته‌ای، TCP، UDP، سوکت‌های دامنهٔ Unix و عملیات پایهٔ فایل را در اختیار حلقهٔ اجرای تک‌هسته‌ای قرار می‌دهد.

پورت تکمیل ویندوز میان انواع رویداد تفاوتی قائل نمی‌شود و یک انتظار می‌تواند هم‌زمان چند رکورد تکمیل را برداشت کند. `hio_win` برای هر حلقه یک پورت خصوصی با درجهٔ هم‌زمانی 1 ایجاد می‌کند و ارسال، برداشت و بیدارسازی را در همان رشته متمرکز می‌سازد؛ هنگامی که تعداد پردازنده‌های منطقی از 64 بیشتر باشد، وابستگی پردازنده بر اساس گروه‌های پردازنده کدگذاری می‌شود. لایهٔ فایل در ویندوز 11 رویدادهای تکمیل `IoRing` را از طریق `NtAssociateWaitCompletionPacket` به همان پورت هدایت می‌کند و هسته‌های قدیمی‌تر و عملیات پشتیبانی‌نشده به Overlapped بازمی‌گردند.

## ویژگی‌های اصلی

- چند گروه پردازنده: `WinTopo` از طریق `GetLogicalProcessorInformationEx` هسته‌های پردازنده، گره‌های NUMA و وابستگی گروه‌ها را می‌خواند و با `GetProcessGroupAffinity` پردازنده‌هایی را که برای فرایند در دسترس نیستند فیلتر می‌کند؛ شناسهٔ CPU به‌صورت `شمارهٔ گروه << 6 | بیت درون گروه` کدگذاری می‌شود و هنگام جایگذاری، `SetThreadGroupAffinity` فراخوانی می‌شود.
- جایگاه‌های تکمیل بدون تخصیص حافظه: هر عملیات در جریان یک جایگاه 64 بایتی با ترازبندی خط کش را اشغال می‌کند و 32 بایت نخست آن دقیقاً `OVERLAPPED` شصت‌وچهاربیتی را پوشش می‌دهد؛ نشانی‌ای که هسته بازمی‌گرداند همان نشانی جایگاه است. کش نشانی پایهٔ صفحات 4KB نشانی را دوباره به جایگاه تبدیل می‌کند و نشانی‌های بیرونی یا کهنه بدون ارجاع‌زدایی مستقیماً دور ریخته می‌شوند. هر فراخوانی `GetQueuedCompletionStatusEx` حداکثر 256 رکورد را برداشت می‌کند.
- بیدارسازی بدون فراخوانی سیستمی: `WinWake` با یک پرچم مشترک سه‌حالته شامل در حال اجرا، مطلع‌شده و بیکار، فرستنده و حلقهٔ مقصد را هماهنگ می‌کند؛ هنگامی که حلقهٔ مقصد در حال اجراست یا از قبل اعلانی در انتظار دارد، فقط پرچم اتمی تغییر می‌کند و تنها زمانی که مقصد وارد حالت بیکار شده باشد، با `PostQueuedCompletionStatus` یک رکورد بیدارسازی ارسال می‌شود.
- تفکیک تنبل اشاره‌گرهای الحاقی: برای هر یک از `AcceptEx`، `GetAcceptExSockaddrs`، `ConnectEx`، `TransmitFile`، `WSARecvMsg` و `WSASendMsg` در هر حلقه و برای هر خانوادهٔ نشانی یک بار پرس‌وجو انجام می‌شود و نتیجه، از جمله شکست، کش می‌شود. هنگام مقداردهی اولیه، خانواده‌های نشانی با `XP1_IFS_HANDLES` بررسی می‌شوند و در صورت پشتیبانی، `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` و `FILE_SKIP_SET_EVENT_ON_HANDLE` تنظیم می‌شوند تا تکمیل‌های هم‌زمان دیگر رکوردی ارسال نکنند.
- دریافت مدیریت‌شده: `tcp_recv_managed` نخست با `WSARecv` صفربایتی منتظر خواندنی‌شدن می‌ماند و بافری اشغال نمی‌کند؛ سپس تعداد بایت‌های قابل خواندن را با `FIONREAD` می‌خواند، بر اساس این راهنما نزدیک‌ترین کلاس اندازه را قرض می‌گیرد و داده را یک‌جا می‌خواند.
- قطعه‌بندی و ادغام UDP: `UDP_SEND_MSG_SIZE` قطعه‌بندی سمت ارسال (USO) را فراهم می‌کند؛ هر عملیات حداکثر 512 قطعه دارد و سقف بار مفید در IPv4 برابر 65507 بایت و در IPv6 برابر 65487 بایت است. `UDP_RECV_MAX_COALESCED_SIZE` ادغام سمت دریافت (URO) را فعال می‌کند و `UDP_COALESCED_INFO` و کلاس ترافیک با اعتبارسنجی مرزها از بافر کنترلی `WSAMSG` رمزگشایی می‌شوند. هنگام پذیرش سوکت، گزارش خطای ICMP port unreachable با `SIO_UDP_CONNRESET` غیرفعال می‌شود.
- سوکت‌های دامنهٔ Unix: سوکت‌های جریانی `AF_UNIX` از ویندوز 10 پشتیبانی می‌شوند؛ مسیر با UTF-8 کدگذاری و با NUL پایان می‌یابد و مسیر خالی، نام انتزاعی، NUL درونی و مسیر بیش‌ازحد طولانی رد می‌شوند. کلاینت پیش از اتصال، یک نشانی خالی سه‌بایتی را bind می‌کند. هنگام دریافت `WSAEADDRINUSE`، فقط فایل سوکت کهنه‌ای حذف می‌شود که همچنان reparse point باشد و اتصال آزمایشی به آن `WSAECONNREFUSED` بازگرداند.
- عملیات پایهٔ فایل و دایرکتوری: `IoRing` ویندوز 11 خواندن و نوشتن مکان‌دار و flush را انجام می‌دهد؛ نوشتن الحاقی، عملیات فراداده و هسته‌های قدیمی از Overlapped استفاده می‌کنند. فراخوانی‌های مسدودکننده‌ای مانند باز کردن مسیرها با مهلت زمانی، تغییر طول و شمارش دایرکتوری به `FsOffload` تک‌رشته‌ای سپرده می‌شوند که نخستین بار هنگام استفاده راه‌اندازی می‌شود. `TransmitFile` بازه‌ای از فایل را به سوکت می‌فرستد و سقف هر عملیات 0x7FFF_FFFE بایت است.

## کنترل ویژگی‌ها

| نام ویژگی | فعال‌سازی همراه | قابلیت‌های افزوده |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ویژگی‌های خالی پیش‌فرض | هیچ‌کدام | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net` | هیچ‌کدام | `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf` و پیاده‌سازی `NetDriver` |
| `tcp` | `net` | پیاده‌سازی `TcpDriver`، برقراری اتصال با `AcceptEx`/`ConnectEx`، ارسال و دریافت برداری و دریافت مدیریت‌شدهٔ بسته‌ها |
| `udp` | `net` | پیاده‌سازی `UdpDriver`، ارسال و دریافت دسته‌ای 64 بسته، USO/URO و ECN |
| `uds` | `net` | پیاده‌سازی `UdsDriver`، کدگذاری مسیر `AF_UNIX` و بازیابی مسیرهای کهنه |
| `fs` | هیچ‌کدام | `WinFile`، `IoRingSummary`، پیاده‌سازی `FsDriver`، بررسی `IoRing` و `FsOffload` |
| `signal` | هیچ‌کدام | `WinSignal`، پیاده‌سازی `SignalDriver` و `simulate_ctrl_event` |

هنگام فعال‌بودن هم‌زمان `fs` و `tcp`، `WinDriver` علاوه بر موارد دیگر `SendFileDriver` را پیاده‌سازی می‌کند و `send_file_handle` و `send_file_raw` را ارائه می‌دهد تا انتقال فایل به سوکت با `TransmitFile` انجام شود.

## چیدمان فایل‌ها

- `src/lib.rs`: سازماندهی ماژول‌ها، کنترل ویژگی‌ها و صادرات عمومی ریشهٔ crate.
- `src/error.rs`: `WinError` و تبدیل آن به `io::Error`.
- `src/iocp.rs`: `WinPlatform`، `WinDriver`، `AuxDrain`، جدول جایگاه‌ها، کش نشانی صفحات و برداشت از پورت تکمیل.
- `src/topo.rs`: `WinTopo`، شناسایی گروه‌های پردازنده و NUMA، `WinClock` و `mono_now_ns`.
- `src/wake.rs`: پرچم بیداری سه‌حالته و بیدارسازی با `PostQueuedCompletionStatus`؛ پیاده‌سازی `WinWake`.
- `src/ioring.rs`: بارگذاری پویای `IoRing`، `IoRingBridge`، `IoRingSummary` و مرتبط‌سازی بسته‌های انتظار تکمیل.
- `src/net.rs`: `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، کش الحاقات Winsock و کدگذاری نشانی.
- `src/tcp.rs`: پیاده‌سازی `TcpDriver`، `AcceptEx`/`ConnectEx`، ارسال و دریافت برداری، دریافت مدیریت‌شدهٔ بسته‌ها و `TransmitFile`.
- `src/udp.rs`: پیاده‌سازی `UdpDriver`، ارسال و دریافت دسته‌ای، پیام‌های کنترلی USO/URO و بازگشت به حالت بسته‌به‌بسته.
- `src/uds.rs`: پیاده‌سازی `UdsDriver`، کدگذاری نشانی محلی و بازیابی مسیرهای کهنه.
- `src/fs.rs`: `WinFile`، `FsDriver`، `SendFileDriver`، `FsOffload` و عملیات پایهٔ فایل مبتنی بر Overlapped.
- `src/signal.rs`: اشتراک رویدادهای کنسول و `WinSignal`.
- `examples/wake_cancel.rs`: نمایش بیدارسازی میان‌رشته‌ای، تخلیهٔ کمکی، ارسال‌های موقتاً ذخیره‌شده و بازپس‌گیری منابع بیکار.

## استفاده و رابط‌ها

نمونهٔ کامل و قابل اجرای زیر مربوط به `examples/wake_cancel.rs` است:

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

### درایور پایه و بیدارسازی میان‌رشته‌ای

- `WinPlatform` رابط `Platform` را پیاده‌سازی می‌کند، `probe_topo` مقدار `WinTopo` بازمی‌گرداند و `new_driver` یک `Rc<WinDriver>` مقید به رشتهٔ جاری و یک `WinWake` قابل انتقال میان رشته‌ها ایجاد می‌کند؛ `WinDriver::new` نیز به‌عنوان معادل قابل استفاده است.
- `WinDriver` رابط `IoDriver` را پیاده‌سازی می‌کند: `flush_submit` نخست منابع کمکی و تحویل‌های سیگنال را تخلیه می‌کند و با فعال‌بودن `fs`، صف حلقه را نیز flush می‌کند؛ `submit_wait(None)` تا تکمیل، بیدارسازی یا سیگنال منتظر می‌ماند، `Some(d)` مدت انتظار را محدود می‌کند و مدت صفر فقط یک برداشت غیرمسدودکننده انجام می‌دهد؛ `reclaim_idle` صفحات جایگاه‌های بیکار، بارهای مفید یتیم و قلاب‌های ضعیف کهنه را بازپس می‌گیرد. `has_dirty_reclaim`، `raw_poll_handle` و `local_wake` نیز ارائه شده‌اند.
- `WinDriver` دارای `cfg`، `iocp_raw`، `register_reclaim`، `wake_event_cnt`، `live_slot_cnt`، `live_page_cnt`، `orphan_cnt`، `register_aux_drain`، `nop` و `nop_with_buf` است؛ پس از فعال‌سازی `net` نیز `wsa_ext_query_cnt` ارائه می‌شود.
- `AuxDrain::drain` تعداد ورودی‌های پردازش‌شده در این نوبت را بازمی‌گرداند. `submit_wait` پیش از ورود به هسته و پس از بازگشت، هر یک بار منابع ثبت‌شده را تخلیه می‌کند؛ بنابراین ورودی‌هایی که رشتهٔ هسته وارد می‌کند نیازی به انتظار برای تایمر ندارند و ورودی‌های رشته‌های دیگر همراه با بیدارسازی می‌رسند.
- `WinWake` رابط `RemoteWake` را پیاده‌سازی می‌کند و `wake` را می‌توان از هر رشته‌ای فراخوانی کرد. پس از بسته‌شدن handle، فراخوانی به عملیات بی‌اثر تبدیل می‌شود؛ هنگام اجرای حلقهٔ مقصد یا وجود اعلان در انتظار، فقط پرچم مشترک تغییر می‌کند و رکورد بیدارسازی تنها هنگام بیکاربودن مقصد ارسال می‌شود. `post_cnt` تعداد ارسال‌هایی را می‌شمارد که واقعاً وارد هسته شده‌اند.

### شناسایی توپولوژی و ساعت

- `WinTopo` رابط `Topology` را پیاده‌سازی می‌کند، هسته‌های پردازنده، گره‌های NUMA و گروه‌های پردازنده را می‌خواند، بر اساس گروه‌های در دسترس فرایند فیلتر می‌کند و `allowed_cpu_li` را بر حسب گره، هستهٔ فیزیکی و شماره مرتب می‌سازد. `pin_current` رشتهٔ جاری را با وابستگی گروه مقید می‌کند و `pin_verify` شمارهٔ گروه و mask را برای اعتبارسنجی دوباره می‌خواند.
- `WinClock` رابط `Clock` را پیاده‌سازی می‌کند و هر دو `now_ns` و `mono_now_ns` شمارندهٔ کارایی را می‌خوانند؛ فرکانس فقط در نخستین پرس‌وجو خوانده و کش می‌شود و برای جلوگیری از سرریز، تبدیل با مقادیر میانی 128 بیتی انجام می‌شود.
- ماژول `platform` فقط در ساخت‌های ویندوز وجود دارد و `IS_NATIVE` همیشه درست است.

### سوکت‌ها و بافرهای عمومی

ویژگی `net` باید فعال باشد.

- `UnboundSock` توصیف‌گری را که هنوز به حلقه‌ای تخصیص نیافته کپسوله می‌کند، `AsRawSocket` و `AsSocket` را پیاده‌سازی می‌کند، امکان مشاهدهٔ خانوادهٔ پروتکل و نوع را با `domain` و `sock_type` فراهم می‌آورد و می‌تواند به‌صورت مقداری میان رشته‌ها منتقل شود.
- `WinSock` سوکتی است که حلقه پذیرفته است و `raw_socket`، `raw_handle`، `domain`، `sock_type`، `skip_iocp_on_success` و `is_bound` را ارائه می‌دهد و `AsRawSocket` را پیاده‌سازی می‌کند؛ با فعال‌سازی `tcp`، رابط `AsKtlsFd` نیز پیاده‌سازی می‌شود. هنگام تخریب، نخست همهٔ عملیات در جریان این handle لغو و سپس توصیف‌گر بسته می‌شود.
- `WinBufPool` شامل `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` و `mapped_byte_cnt` است؛ `WinManagedBuf` نیز `len`، `cap`، `is_empty`، `class` و `as_slice` را ارائه می‌دهد و `Deref<[u8]>` و `AsRef<[u8]>` را پیاده‌سازی می‌کند.
- `WinDriver` رابط `NetDriver` را پیاده‌سازی می‌کند و `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و `sock_close` را ارائه می‌دهد. همهٔ سوکت‌ها به‌صورت overlapped و غیرقابل‌ارث‌بری باز و غیرمسدودکننده تنظیم می‌شوند؛ هنگام پذیرش به پورت همین حلقه متصل می‌شوند و استفادهٔ مجدد از نشانی، `TCP_NODELAY`، بافرهای ارسال و دریافت و `IPV6_V6ONLY` مطابق `SockCfg` اعمال می‌شوند.

### انتقال TCP

- پس از فعال‌سازی ویژگی `tcp`، `WinDriver` رابط `TcpDriver` را با این موارد پیاده‌سازی می‌کند: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- `tcp_accept_unbound` با `AcceptEx` اتصال را می‌پذیرد و توصیف‌گر جدید خارج از پورت باز می‌شود، بنابراین می‌توان پیش از پذیرش، آن را به هسته‌ای دیگر منتقل کرد؛ `tcp_connect` و `tcp_connect_with` با `ConnectEx` اتصال برقرار می‌کنند و دومی نخستین بسته را همراه با handshake ارسال می‌کند.
- ارسال و دریافت برداری تا 16 `WSABUF` درون‌خط انجام می‌شود و در صورت تجاوز به heap منتقل می‌شود؛ `tcp_send_zc` همانند `tcp_send` است، زیرا ارسال overlapped خودش بافر فراخوان را دوباره کپی نمی‌کند.
- `tcp_recv_managed` با `WSARecv` صفربایتی منتظر خواندنی‌شدن می‌ماند و پس از خواندن `FIONREAD`، کوچک‌ترین بلوک استخر متناسب با راهنما را قرض می‌گیرد؛ اگر خواننده‌ای دیگر داده را بردارد، بلوک استخر بازگردانده می‌شود و انتظار از سر گرفته می‌شود.
- هنگام فعال‌بودن هم‌زمان `fs` و `tcp`، `WinDriver::send_file_handle` و `SendFileDriver::send_file_raw` داده را با `TransmitFile` به‌صورت تکه‌تکه منتقل می‌کنند و سقف هر تکه 0x7FFF_FFFE بایت است؛ اگر فایل زودتر به پایان برسد، تعداد بایت‌های ارسال‌شده بازگردانده می‌شود.

### پردازش دسته‌ای و قطعه‌بندی UDP

ویژگی `udp` باید فعال باشد.

- `WinDriver` رابط `UdpDriver` را پیاده‌سازی می‌کند که شامل پیکربندی هم‌زمان (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، ارسال و دریافت ناهم‌زمان تک‌بسته و دسته‌ای (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) و مسیرهای سریع غیرمسدودکننده (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) است.
- سقف هر دسته 64 دیتاگرام و سقف ارسال قطعه‌بندی‌شده 512 قطعه است. `gso_max_seg` با خواندن `UDP_SEND_MSG_SIZE` بررسی می‌کند که ارائه‌دهنده از USO پشتیبانی می‌کند یا نه؛ در صورت پشتیبانی، کل بودجهٔ بار مفید و در غیر این صورت 1 بازگردانده می‌شود. خطاهای ناشی از نبود پشتیبانی از قطعه‌بندی یا عبور از حد، به‌طور خودکار به ارسال بسته‌به‌بسته بازمی‌گردند.
- `set_gro` ادغام دریافت را با `UDP_RECV_MAX_COALESCED_SIZE` فعال یا غیرفعال می‌کند؛ ارائه‌دهنده‌هایی که از آن پشتیبانی نمی‌کنند این تنظیم را نادیده می‌گیرند. ورودی‌های بافر کنترلی پیام دریافتی یکی‌یکی بر اساس طول و offset اعتبارسنجی می‌شوند و در صورت قطع‌شدن یا خرابی، رمزگشایی متوقف می‌شود.
- `set_tos_ecn` برای IPv4 در `IP_TOS` و برای IPv6 در `IPV6_TCLASS` می‌نویسد؛ گیرنده دو بیت کم‌ارزش کلاس ترافیک پیوست‌شده از `IP_RECVTOS` یا `IPV6_RECVTCLASS` را به‌عنوان code point مربوط به ECN برمی‌دارد.
- هنگام پذیرش سوکت دیتاگرام، مقدار `SIO_UDP_CONNRESET = FALSE` جلوی ظاهرشدن ICMP port unreachable به‌صورت `WSAECONNRESET` در دریافت‌های بعدی را می‌گیرد؛ `IP_RECVTOS` نیز فعال می‌شود و برای IPv6 علاوه بر آن `IPV6_RECVTCLASS` و `IP_RECVTOS` فعال می‌شوند.

### سوکت‌های دامنهٔ Unix

ویژگی `uds` باید فعال باشد.

- `WinDriver` رابط `UdsDriver` را پیاده‌سازی می‌کند و `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` را ارائه می‌دهد.
- مسیر باید یک مسیر فایل‌سیستم قابل کدگذاری به UTF-8 باشد؛ مسیر خالی، نام انتزاعی با بایت نخست NUL، NUL درونی و طولی که همراه با NUL پایانی در `sun_path` جا نشود، همگی رد می‌شوند.
- ویندوز می‌خواهد سوکت مقصد `ConnectEx` پیش از آن نشانی محلی داشته باشد، بنابراین کلاینت نخست یک نشانی خالی سه‌بایتی را bind می‌کند؛ `AcceptEx` برای هر پذیرش، فضای کامل ذخیره‌سازی نشانی هر دو طرف و حاشیهٔ لازم طبق مستندات را رزرو می‌کند.
- هنگام مواجهه با `WSAEADDRINUSE`، تابع `uds_bind` آن ورودی را بررسی می‌کند: فقط فایل سوکتی حذف و عملیات دوباره انجام می‌شود که همچنان reparse point باشد و اتصال آزمایشی به آن `WSAECONNREFUSED` بازگرداند؛ شنونده‌های فعال، فایل‌های معمولی، دایرکتوری‌ها و پیوندهای نمادین دست‌نخورده می‌مانند.

### عملیات فایل و ارسال بدون کپی

ویژگی `fs` باید فعال باشد.

- `WinFile` رابط‌های `AsRawHandle` و `Debug` را پیاده‌سازی می‌کند. handle در `Rc<OwnedHandle>` نگهداری می‌شود و هر عملیات در جریان clone مخصوص خود را دارد؛ حتی پس از لغو future و دورریختن مقدار، آخرین دارنده آن را می‌بندد.
- `WinDriver` رابط `FsDriver` را با این موارد پیاده‌سازی می‌کند: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close` و همچنین `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir` و `fs_read_dir`.
- `file_read_at` و `file_write_at` در صورت در دسترس‌بودن به `IoRing` ارسال می‌شوند و نوشتن الحاقی و handleهای فایل پشتیبانی‌نشده از Overlapped استفاده می‌کنند؛ `file_sync` ابتدا flush حلقه را امتحان می‌کند و در صورت شکست به `FsOffload` سپرده می‌شود؛ `file_set_len` و `file_alloc` به‌ترتیب با `FileEndOfFileInfo` و `FileAllocationInfo` از `SetFileInformationByHandle` انجام می‌شوند و دومی فقط فضای رزروشده را افزایش می‌دهد و آن را کاهش نمی‌دهد؛ `file_advise` داده را تغییر نمی‌دهد و مستقیماً موفقیت بازمی‌گرداند.
- `overlapped_read_at` و `overlapped_write_at` مسیر پورت تکمیل را اجباری می‌کنند تا شاخه‌های بازگشتی را بتوان روی هسته‌هایی که از حلقه پشتیبانی می‌کنند تثبیت و راستی‌آزمایی کرد. `fs_offload_pending_cnt` و `fs_offload_orphan_cnt` به‌ترتیب وضعیت کارهای ناتمام و کارهای لغوشده‌ای را نشان می‌دهند که هنوز برداشت نشده‌اند.
- `FsOffload` هنگام نخستین فراخوانی مسدودکنندهٔ فایل راه‌اندازی می‌شود و باز کردن، sync، تغییر طول، پیش‌تخصیص، عملیات فراداده و دایرکتوری را در یک رشته انجام می‌دهد؛ کارها از طریق کانال تحویل می‌شوند و نتیجهٔ تکمیل همراه با یک بیدارسازی به حلقه بازمی‌گردد. هنگام خروج حلقه، نخست کانال بسته و سپس منتظر پایان رشته می‌شود.
- `ioring_info` مقدار `Option<IoRingSummary>` بازمی‌گرداند که `version`، `sq_size`، `cq_size` و همچنین `can_read`، `can_write`، `can_flush` و `can_cancel` آن حلقهٔ جاری را توصیف می‌کنند؛ `ioring_sentinel_cnt` و `ioring_cqe_cnt` نیز رکوردهای بیدارسازی و ورودی‌های تکمیل را می‌شمارند. هنگام در دسترس‌نبودن حلقه، همهٔ عملیات در حالت بازگشت به Overlapped باقی می‌مانند.

### سیگنال‌های کنسول

ویژگی `signal` باید فعال باشد.

- `WinSignal` یک handle اشتراک رویدادهای کنسول است و `WinDriver` رابط `SignalDriver` را پیاده‌سازی می‌کند: `signal_supported` مقدار `SignalSet::SHUTDOWN` را بازمی‌گرداند که وقفه، خروج، بستن، خروج از نشست و خاتمه را پوشش می‌دهد (`CTRL_CLOSE_EVENT` به `SignalKind::Close` نگاشت می‌شود و `SignalKind::Hangup` فقط در Unix ارائه می‌شود، بنابراین در اینجا پشتیبانی‌نشده گزارش می‌شود)؛ `signal_open` مجموعهٔ درخواستی را اعتبارسنجی می‌کند و `signal_next` منتظر تحویل بعدی می‌ماند. handle فقط ارجاع ضعیفی به حلقهٔ مالک دارد و پس از تخریب حلقه، فراخوانی خطا بازمی‌گرداند؛ استفاده از این handle از طریق درایور حلقه‌ای دیگر رد می‌شود و `signal_close` اشتراک را به‌صورت idempotent آزاد می‌کند. پیش از بازکردن handle جدید، تحویل‌های پیشین برداشت می‌شوند و رویدادها روی آن بازپخش نمی‌شوند.

### ساخت متقاطع برای غیرویندوز

در اهداف غیرویندوز، ماژول‌های درایور، شبکه، فایل و سیگنال کامپایل نمی‌شوند و فقط `WinError` و `From<WinError> for io::Error` صادر می‌شوند؛ ماژول `platform` نیز وجود ندارد. بدین ترتیب، فضای کاری سطح بالا می‌تواند در محیط‌هایی مانند Linux و macOS کامپایل و بررسی چندسکویی را انجام دهد.
