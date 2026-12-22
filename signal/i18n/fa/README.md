# hio_signal

کتابخانه hio برای نظارت بر سیگنال‌های فرآیندی، بارگذاری مجدد گرم و خاموش‌سازی منظم در پلتفرم‌های مختلف.

سیستم‌عامل‌های مختلف در لایهٔ پایین از طریق `hio_trait::SignalDriver` یک قرارداد یکپارچهٔ سیگنال ارائه می‌دهند. در بستر این قرارداد، `hio_signal` تفاوت‌های پلتفرمی را پوشش می‌دهد و جریان‌های چندسیگنالی پایدار، انتظار تک‌بارهٔ غیرهمگام، جریان کنترل یکپارچهٔ سرویس `Control`، نشانگرهای بارگذاری مجدد و خاموش‌سازی بدون قفل بین رشته‌ها و نظارت بازخوردی با آماده‌سازی همگام را فراهم می‌کند.

در لایه‌ی قرارداد، بارگذاری مجدد و ترمز دو مجموعه سیگنالِ مجزای متقابل هستند: Unix از `SIGHUP` برای بارگذاری مجدد و Windows از رویداد بسته‌شدن کنسول برای ترمز استفاده می‌کند. این‌گونه یک دِمن، بستن پنجره را به‌جای بارگذاری مجدد گرم تفسیر نمی‌کند و قطع تماس را به‌جای ترمز.

فراخوانی `watch_with`، `ShutdownFlag::watch` یا `ReloadFlag::watch` ثبت‌دهنده‌ی سیگنال سیستم‌عامل را به‌صورت هم‌گام و پیش از بازگشت به‌پایان می‌رساند. اگر سیگنالی بلافاصله پس از بازگشت برسد، بک‌اند آن را در صفِ دستگیره ردیف می‌کند، بنابراین در بازه‌ی زمانی پیش از نخستین زمان‌بندی وظیفه‌ی ناهمگام از دست نمی‌رود.

## ارزیابی عملکرد

${ ./bench.md }

## ویژگی‌های اصلی

- بدون کامپایل شرطی به‌جای پلتفرم: کد به‌صورت یکپارچه بر پایهٔ `SignalDriver` و `SignalSet` نوشته می‌شود و تنها ویژگی `chan` (پیش‌فرض غیرفعال) پل کانالی `hio_chan` را کنترل می‌کند.
- انتظار پیوسته بدون از دست دادن سیگنال: `Signal` در طول عمر خود سیگنال‌های مشترک‌شده را به‌طور مداوم قفل می‌کند، رویدادهایی که در فاصله‌ی دو فراخوانی `recv` برسند، در انتظار بعدی فوراً برمی‌گردند.
- جریان کنترلِ منسجم: `Control` با یک `recv` هم‌زمان سیگنال‌های بارگذاری مجدد و ترمز را دریافت کرده و بر اساس دسته‌ی سیگنال، آن‌ها را به `ControlEvent` تجزیه می‌کند؛ اگر سیگنالی در هر دو مجموعه قرار بگیرد، به‌عنوان بارگذاری مجدد در نظر گرفته می‌شود.
- نظارت بدون قفل بین‌ریزی: `ShutdownFlag` با یک وضعیت اتمیِ تک‌بایتی ثبت می‌کند که آیا ترمز رخ داده و چه نوع `SignalKind` است؛ `ReloadFlag` از نسلِ افزایشیِ تک‌جهت بهره می‌گیرد تا چندین رشته هرکدام نشانگر مستقلی برای بررسی بارگذاری مجدد داشته باشند.
- جلوگیری از ناهنجاری رقابتی با آماده‌سازی همگام: فعال‌سازی نظارت در پس‌زمینه پیش از ایجاد وظیفه انجام می‌شود؛ اگر رشتهٔ جاری اجراکنندهٔ `hio_exec` را اجرا نکرده باشد، دستگیره بلافاصله آزاد شده و `SignalError::NoRuntime` برمی‌گردد.

## چیدمان فایل‌ها

| فایل                  | محتوا                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | نمای کلیِ سطحِ بسته و خروجی نمادهای عمومی.                                        |
| `src/error.rs`      | تعریف خطای `SignalError` و تبدیل به `io::Error`.                                   |
| `src/signal.rs`     | جریان سیگنال پایدار `Signal`، انتظار ناهمگام تک‌بار و جریان کنترلِ منسجم `Control`. |
| `src/flag.rs`       | پرچم ترمز `ShutdownFlag`، نسل بارگذاری مجدد `ReloadFlag`، محافظ وظیفه `SignalWatch` و پایشگر بازمحور. |
| `src/chan.rs`       | پل کانالی در حالت فعال‌شدن ویژگی `chan` که سیگنال‌ها را به‌صورت جریان `hio_chan` تحویل می‌دهد.                              |
| `examples/watch.rs` | نمونه‌ای از اجرای جریان کنترل منسجم، نظارت نسل بارگذاری مجدد و پرچم ترمز بر بک‌اند شبیه‌سازی‌شده. |

## استفاده و رابط

```rust
//! اجرای جریان کنترلِ منسجم سرویس بر بک‌اند شبیه‌سازی‌شده‌ی قطعی: رویدادهای بارگذاری مجدد و ترمز را با یک [`Control`] تک توزیع کنید،
//! نسل بارگذاری مجدد را با [`ReloadFlag`] بین‌ریزی دنبال کنید و سیگنال‌های ترمز را با [`ShutdownFlag`] ثبت نمایید.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// سقف زمان‌بر برای انتظار رشته‌ی نظارتی روی سیگنال بارگذاری مجدد.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // هر دو پرچم وضعیت اتمیِ به‌اشتراک‌گذاری‌شده‌اند؛ رشته‌های کاری می‌توانند نسل بارگذاری مجدد را با نشانگر مستقل نظارت کنند در حالی که اجرایی همچنان
  // دستگیره‌ی پایشگر را در اختیار دارد؛ پیش از راه‌اندازی رشته، نسل اولیه را بخوانید تا در صورت تأخیرِ راه‌اندازی، نخستین بارگذاری مجدد از دست نرود.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // یک دستگیره‌ی کنترل هم‌زمان دو دسته سیگنال را مدیریت می‌کند: با دریافت بارگذاری مجدد، ادامه می‌دهد؛ با دریافت ترمز، خروج می‌کند.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ثبت سیگنال به‌صورت هم‌گام و پیش از نخستین `await` انجام می‌شود؛ سیگنالی که بلافاصله پس از بازگشت برسد، توسط بک‌اند در صف قرار می‌گیرد و از دست نمی‌رود.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // سیگنال‌ها را یکی‌یکی تزریق و بین دو تزریق، اجرایی را هدایت کنید تا هر تحویل به‌طور جداگانه مشاهده شود.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

نمونه بر بک‌اند شبیه‌سازی‌شده‌ی قطعی اجرا می‌شود و خروجی شبیه `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` است. `polled` نسل مشاهده‌شده توسط رشته‌ی نظارتی است؛ برای دیدن دومین بارگذاری مجدد باید مدت بیشتری انتظار کشید، بنابراین ممکن است `Some(1)` یا `Some(2)` باشد.

## رابط

### جریان سیگنال پایدار

`Signal<D>` عمل‌های `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` و `close` را ارائه می‌دهد.

- `open` به‌دقت اعتبارسنجی می‌کند که مجموعه خالی نباشد و همه سیگنال‌ها توسط بک‌اند فعلی پشتیبانی شوند؛ در غیر این صورت به‌ترتیب `SignalError::EmptySet` یا `SignalError::Unsupported` برمی‌گرداند.
- `open_supported` تقاطع مجموعه‌ی درخواستی با قابلیت بک‌اند را می‌گیرد؛ اگر تقاطع خالی باشد، `SignalError::Unsupported` برمی‌گرداند. `shutdown` معادل `SignalSet::TERM`، `shutdown_all` معادل `SignalSet::SHUTDOWN` و `reload` معادل `SignalSet::RELOAD` است.

### انتظار ناهمگام تک‌بار

`ctrl_c`، `wait`، `wait_any`، `shutdown`، `shutdown_all` و `reload` در طول یک `await` دستگیره را تسلیح و هنگام بازگشت یا انصراف رها می‌کنند. `wait_any` مجموعه‌ی ورودی را به‌دقت اعتبارسنجی می‌کند؛ بقیه‌ی توابع آسان، ورودی را به‌طور خودکار به زیرمجموعه‌ی پشتیبانی‌شده در پلتفرم فعلی محدود می‌کنند.

### جریان کنترلِ منسجم سرویس

`Control<D>` یک مجموعه بارگذاری مجدد و یک مجموعه ترمز را در یک دستگیره‌ی پایشگر مشترک ادغام می‌کند.

- `open` ترکیب پیش‌فرض را به‌کار می‌برد: `SignalSet::SHUTDOWN` برای ترمز و `SignalSet::RELOAD` برای بارگذاری مجدد.
- `with_set` دو مجموعه‌ی سفارشی را می‌پذیرد؛ اگر اتحاد خالی باشد، `SignalError::EmptySet` و اگر بک‌اند هیچ‌کدام را پشتیبانی نکند، `SignalError::Unsupported` برمی‌گرداند.
- `set` مجموعه‌ی سیگنال‌های واقعاً تسلیح‌شده را برمی‌گرداند.
- `recv` برای رویداد بعدی منتظر می‌ماند و `ControlEvent::Reload` یا `ControlEvent::Shutdown(SignalKind)` برمی‌گرداند. اگر مجموعه‌ها همپوشانی داشته باشند، سیگنال به‌عنوان `Reload` در نظر گرفته می‌شود؛ بنابراین مجموعه‌های سفارشی باید نامتناوب بمانند، وگرنه سیگنال ترمز به بارگذاری مجدد تنزل خواهد یافت.
- `recv` یک `&mut self` می‌گیرد؛ بنابراین با یک دستگیره نمی‌توان همزمان دو `await` آغاز کرد و تضمین اینکه درایور تنها یک فراخوانندهٔ بیدارکننده ثبت کند، توسط سیستم نوع تأمین می‌شود.
- `close` دستگیره‌ی پایشگر را رها می‌کند.

### پرچم‌های ترمز و بارگذاری مجدد بین‌ریزی

`ShutdownFlag` عملکردهای `new`، `hit`، `kind`، `set`، `set_kind` و `reset` را ارائه می‌دهد؛ همچنین `watch`، `watch_shutdown` و `watch_shutdown_all` برای اتصال به اجراکنندهٔ جاری در دسترس هستند.

`ReloadFlag` شمارنده‌ی نسلِ تک‌جهت است و `new`، `epoch`، `trigger`، `changed`، `watch` و `watch_set` را ارائه می‌دهد. `changed(&mut seen)` هنگام پیشروی نسل، نشانگر را به‌روزرسانی و `true` برمی‌گرداند؛ چندین رشته با داشتن نشانگر مستقل، می‌توانند یک بارگذاری مجدد را به‌صورت مستقل مشاهده کنند. چند بارگذاری مجدد بین دو نظارت، در یک مشاهده ادغام می‌شوند، ولی مقدار نسل از دست نمی‌رود.

`watch_with`، `watch_shutdown_with`، `watch_shutdown_all_with`، `watch_reload_with` و `watch_control_with` یک `SignalWatch` برمی‌گردانند. `watch_control_with` بر اساس `ControlEvent` فراخوانی می‌کند و معادل آماده‌سازی همگام `Control` و سپس انتقال تک‌تک رویدادهاست. هنگام ویرایش `SignalWatch`، وظیفه جدا می‌شود اما نظارت همچنان فعال باقی می‌ماند؛ همچنین می‌توان با `cancel`، `abort` یا `is_finished` نظارت را فعالانه لغو کرد و وضعیت آن را بررسی کرد.

### پل کانالی

پس از فعال‌کردن ویژگی `chan`، سیگنال‌ها را می‌توان به‌صورت جریان غیرهمگام `hio_chan` منتقل کرد.

- `watch_to_chan` مجموعهٔ سیگنال‌ها را فعال می‌کند و هر `SignalKind` را در `MAsyncTx` ارائه‌شده توسط فراخواننده می‌نویسد.
- `watch_chan` یک `SignalKindChan` برمی‌گرداند؛ یعنی `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` یک `ControlChan` برمی‌گرداند؛ یعنی `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` و `watch_shutdown_all_close` هم‌زمان دستگیرهٔ نظارت و دستگیرهٔ بستن کانال را برمی‌گردانند تا هنگام خاموش‌سازی به بخش‌های پایین‌دست اطلاع داده شود؛ اولین تحویل، خطای پس‌زمینه یا لغو/توقف نظارت همگی پیام بستن را پخش می‌کنند.

پس از آزادشدن تمام گیرنده‌ها یا فراخوانی `SignalWatch::cancel`/`abort`، وظیفهٔ انتقال در تحویل بعدی به پایان می‌رسد.

### خطاها

`SignalError` چهار دستهٔ وضعیت را تفکیک می‌کند: `Io` خطاهای سیستمی لایهٔ پایین را شفاف انتقال می‌دهد، `EmptySet` نشان‌دهندهٔ مجموعهٔ سیگنال خالی است، `Unsupported` نشان می‌دهد پس‌زمینه سیگنال درخواستی را پشتیبانی نمی‌کند و `NoRuntime` نشان می‌دهد رشتهٔ جاری وارد زمینهٔ اجرای `hio_exec` نشده است. همچنین `From<SignalError> for io::Error` پیاده‌سازی شده است.

## جزئیات ارزیابی عملکرد

${ ./bench/detail.md }
