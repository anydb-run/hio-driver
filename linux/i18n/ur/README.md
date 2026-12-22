# hio_linux

hio رن ٹائم کا Linux بیک اینڈ، جو `io_uring` کمپلیشن ایونٹ لوپ اور `epoll` ریڈی ایونٹ لوپ دونوں فراہم کرتا ہے؛ سینگل کور ایگزیکشن لوپ کے لیے ٹوپولوجی پروجیکشن، کراس تھریڈ ویکنگ، فکسڈ فائل سلاٹس، TCP، کئرnel TLS، UDP بچ پروسیسنگ اور سیکمنٹ اگیگریٹن، Unix ڈومین سوکیٹس اور فائل اسیںکریوس پرائمیریز فراہم کرتا ہے۔

ایک پبلش شدہ آرٹیفیکٹ رن ٹائم ماحول کی بنیاد پر بیک اینڈ خودکار انتخاب کرتا ہے: نیا کئرnel `io_uring` استعمال کرتا ہے، پرانا کئرnel یا محدود کنٹینر `epoll` پر واپس آتے ہیں۔ دونوں لوپس ایک ہی سیٹ پبلک ٹائپس شیئر کرتے ہیں؛ `LinuxDriver` اور ہر ہینڈل کمپائل ٹائم بیک اینڈ اینیومز ہیں، پروٹوکول لیول کو عملی امپلیمنٹیشن کے بارے میں جاننے کی ضرورت نہیں۔

کمپلیشن ایونٹ کئرnel درخواستیں واپس آئے بغیر بافرز اور دیسکرپٹر اسٹیٹ کو مسلسل برقرار رکھتی ہیں، عام سسٹم تھریڈز کسی بھی رنگ سے منسلک نہیں ہوتے۔ `hio_linux` رنگ انسٹانسز، ان تھریڈ سلاٹس اور بافر پولز کو ایک ورکنگ کور پر فکس کرتا ہے، صرف کراس تھریڈ شیئر ویکنگ ہینڈل `LinuxWake` شیئر کیا جاتا ہے؛ ویکنگ ترجیحی طور پر شیئرڈ اٹمک ویک فلگ سے گزرتا ہے، اسی پروسیس کے ورکنگ کور سیدھا پیج لوپ کے ذریعے کمپلیشن ایونٹس بھیج سکتے ہیں۔

## بنیادی خصوصیات

- ڈوئل بیک اینڈ خودکار ڈپٹیشن: `LinuxBackend` اتوٹامیک، فورسڈ `io_uring` اور فورسڈ `epoll` کے درمیان تمایز کرتا ہے؛ اتوٹامیک موڈ پروجیکشن نتیجے کو پروسیس لیول تھری اسٹیٹ کیش میں محفوظ کرتا ہے (نامعلوم، دستیاب، غیر دستیاب)۔ نامعلوم ہو تو پہلے `io_uring_disabled` چیک کر کے پھر عملی رنگ بناتا ہے، کامیابی پر دستیاب، کیپبلٹی ریکٹرشن پر غیر دستیاب درج؛ دستیاب ہو تو براہِ راست رنگ بناتا ہے، رن ٹائم میں غیر فعال ہو تو غیر دستیاب درج کر دیتا ہے؛ غیر دستیاب ہو تو براہِ راست `epoll` استعمال کرتا ہے۔ عارضی ریسورس کیشمنٹی صرف واپسی کرتا ہے، کیش تبدیل نہیں کرتا۔
- ناکامی پر واپسی: `io_uring_setup` `ENOSYS`، `EPERM`، `EACCES` یا `EINVAL` واپس کرے تو مستقل غیر دستیاب درج ہو کر `epoll` پر سوئچ کیا جاتا ہے؛ `io_uring_disabled=2` والا سسٹم پروجیکشن نہیں کرتا۔ عارضی کیشمنٹی کے علاوہ باقی دیگر ارٹس براہِ راست اوپر چھوڑے جاتے ہیں اور کیش نہیں ہوتے۔
- ہینڈلز بیک اینڈ کراس برائے فوری ارر: `epoll` لوپ کا سوکیٹ یا فائل `io_uring` ڈرائیور کو دینے پر `InvalidInput` ملتا ہے، اسی لوپ سے تعلق نہ رکھنے والے دیسکرپٹرز کا کوئی تعامل نہیں ہوتا۔
- صفر انکیپسل کورنل انٹرفیس: سبمٹ کویو ائٹمز، کمپلیشن کویو ائٹمز اور شیئرڈ رِنگ ہیڈرز کو کورنل ABI کے مطابق بائٹ-ڈی-بائٹ میپ کیا جاتا ہے، کمپائل ٹائم سائز اور آفیسٹ ایسرنشنز سے تصدیق کی جاتی ہے، کوئی تھرڈ پارٹی انکیپسل لائبریری استعمال نہیں ہوتی۔
- تدریجی فیچر نیگوشیشن: رِنگ انیشلائزیشن کورنل ورژن کے سپورٹ لیول کے مطابق `EINVAL` فلیگز کو ریگرید کرتا ہے؛ آپریٹر کوڈ پروبنگ اور رِنگ ڈیسکرپٹر رجسٹریشن دونوں کے لیے ممکن حد تک اکتیویٹ کی کوشش کی جاتی ہے اور موجودگی نہ ہونے پر جنرل پاتھ پر فول بیک ہوتی ہے۔
- ہائبرڈ کراس کور ویک: `LinuxWake` میں آوارن اسٹیٹ فلیگ، `eventfd` اور ٹارگٹ رِنگ ڈیسکرپٹر ہوتے ہیں؛ جب ٹارگٹ کور سلپ میں نہ ہو تو کوئی سسٹم کل نہیں ہوتی، کراس ورکنگ کور پر ترجیح `IORING_OP_MSG_RING` زیرو ہینڈل ڈیلیوری کو دی جاتی ہے، اور عام تھریڈز `eventfd` پر فول بیک کرتے ہیں۔
- ایسینکرنس کنسل اور اورفان ریکوری: `OpFuture` جب ان-ٹرانزٹ اسٹیٹ میں چھوڑا جائے تو بافر آونرزپ کو سلاٹ کنٹیکسٹ میں منتقل کرتا ہے اور ایسینکرنس کنسل کو کویو میں رکھتا ہے؛ کورنل کی تاخیر سے واپسی کے بعد بافرز، بافر رِنگ کے قرض شدہ بلاکس یا نئے وصول شدہ ڈیسکرپٹرز آزاد کیے جاتے ہیں۔
- واحد جمع انتظار: بیدارکنی پولنگ اور مرحلہ وار جمع اسی `submit_and_wait(1, ...)` کے ذریعے کرنل میں داخل ہوتے ہیں، انتظار کا دور اب جمع کے لیے ایک اضافی سسٹم کال کی قیمت نہیں دیتا۔
- عارضی بفر کی از سرِ نو استعمال: مختصر راستے کھولنا اور چھوٹا اسکیٹر-گتھر ڈرائیو کے اندر `ScratchPool` کا اشتراک کرتے ہیں، راستے بفر اور `iovec` جدول دور کے ساتھ از سرِ نو استعمال ہوتے ہیں، سستی میں رِٹینشن حد کے مطابق ٹھوٹ بازیابی کی جاتی ہے۔
- واحد سلاٹ تلاش: مکمل واقعہ ایک `get_checked_mut` سے ایک ساتھ جنریشن کی تصدیق کرتا ہے اور سلاٹ حاصل کرتا ہے، خارج شدہ یا گزرے مکملیات کو براہِ راست پھینک دیا جاتا ہے، دوبارہ جدول نہیں دیکھا جاتا۔
- مزامنہ تحلیل: `LinuxFile` اور `LinuxSock` ایک کور `Rc<OwnedFd>` کا اشتراک کرتے ہیں، زیرِ عمل آپریشنز میں سے ہر ایک کلون رکھتا ہے؛ `Drop` ڈیفالٹ `file_drop` / `sock_drop` کے ذریعے کالنگ تھریڈ میں منسوخی کے محفوظ طریقے سے آزاد کرتا ہے، ٹاسک قطار نہیں لگاتا۔
- مشروط سستی بازیابی: `has_dirty_reclaim` صرف اس وقت سچ کیا جاتا ہے جب slab میں قابلِ بازیابی صفحے ہوں، بازیابی ہک رجسٹرڈ ہو، یا مرحلہ وار بفر رِٹینشن حد سے بڑھ جائے، اسی لیے سستی لوپ لامحدود وقت تک بلاک ہو سکتا ہے بغیر پھینے کے۔
- اورٹوگونل فیچر سلائیسز: `uring`، `poll` اور `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` ہر ایک آزادانہ گٹنگ کمپائل کرتا ہے؛ غیر Linux ٹارگیٹس خالی لائبریری میں کمپائل ہوتے ہیں، اوپر لیول ورک اسپیس کی کراس پلیٹ فارم چیکس مکمل ہو سکتی ہیں۔
- ہارڈویئر اور ماحول کی کھوج: مشترکہ ٹوپولوجی کھوج ایک ہی طرز میں ہر قابلِ اجازت CPU کی `cpu_capacity` پڑھتی ہے؛ اسنیشاٹ براہِ راست حتمی Perf/Eff درجہ بندی پیش کرتا ہے (`/sys/devices/cpu_atom/cpus` فہرست اور `cpu_capacity` کی انتہائی قدریں؛ دونوں معلومات نہ ہوں تو Perf مانا جاتا ہے)؛ `tune` ماڈیول اس عمل کے cgroup v2 کے `cpu.max` (یا v1 `cpu,cpuacct` ماؤنٹ کے تحت `cpu.cfs_quota_us`) کے آبائی زنجیر کے ذریعے CPU کوٹا کا تعین کرتا ہے، اور ACPI پلیٹ فارم کی توانائی کی سطح یا بیٹری کی حالت سے کم توانائی والا موڈ طے کرتا ہے؛ `ProfileEnv` کو `hio` کا رن ٹائم بلڈر مرتب کرتا ہے، جس میں صرف بنیادی پیج سائز اور طے شدہ ترتیبات ہوتی ہیں؛ کوٹا، کم توانائی والا موڈ اور ٹوپولوجی اسنیشاٹ کا حساب `HardwareProfile` اخذ کرتے وقت لگایا جاتا ہے۔ `probe_eff_cpu_li` اسی کھوج کے دوران توانائی کارکردگی والے جوہروں کی فہرست پیش کرتا ہے، `confine_eff_cpu` بلاکنگ ورکرز کو اسی مجموعے تک محدود کرتا ہے، `bind_local_numa` پہلے قابلِ اجازت جوہر کے NUMA نوڈ کے لیے `MPOL_PREFERRED` مقرر کرتا ہے؛ جو کال کرنے والے پہلے ہی ٹوپولوجی رکھتے ہیں وہ `bind_local_numa_node` استعمال کرکے نوڈ براہِ راست مقرر کرتے ہیں؛ اگر کرنل حمایت نہ کرے، اختیارات ناکافی ہوں، یا نوڈ حد سے باہر ہو تو `false` واپس کیا جاتا ہے، ناکامی نہیں۔
- شیئرڈ Linux پرائمیریز: ٹوپولوجی، کلکس، سیگنال انجن، بچ ڈائریکٹری اسکن، پروسیس سپان، شیئرڈ میموری، فائل واچنگ اور کئرnel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) میں منظم طور پر عملی ہیں، یہ کرٹ صرف کنٹریکٹ بائنڈنگ اور ری ایکسپورٹ کرتا ہے۔

## فیچر گیت کنگ

- ڈیفالٹ خصوصیات (`uring`، `poll`): دونوں بیک اینڈز میں سے انتخاب ممکن ہے
- `uring` (ساتھ میں `hio_uring` فعال ہو جاتی ہے): `io_uring` مکملیت مبنی سرکل اور `hio_uring` کے خام رِنگ آپ کوڈ مستقلات
- `poll` (ساتھ میں `hio_epoll` فعال ہو جاتی ہے): `epoll` تیاری مبنی سرکل
- `net` (ساتھ میں `hio_posix/net` اور دونوں بیک اینڈز کا `net` فعال ہو جاتا ہے): دونوں بیک اینڈز کے مشترکہ `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`، `LinuxManagedBufRaw`؛ `io_uring` کا مقررہ فائل سلاٹ ٹیبل
- `tcp` (ساتھ میں `net`، `hio_posix/tcp` اور دونوں بیک اینڈز کا `tcp` فعال ہو جاتا ہے): `TcpDriver`؛ `io_uring` کے بفر رِنگ کے ذریعے پیکیج وصولی کی میزبانی (جس میں `ENOBUFS` پر دوبارہ بھراؤ شامل ہے) اور `SEND_ZC`؛ `epoll` تیاری ڈرائیور ارسال و وصولی کو چلاتا ہے
- `ktls` (ساتھ میں `hio_linux_sys/ktls` فعال ہو جاتی ہے): `SOL_TLS` / `TCP_ULP` کلیدی انسٹالیشن؛ جب `tcp` بھی ساتھ فعال ہو تو `LinuxSock`، `AsKtlsFd` کو نافذ کرتا ہے؛ اس خصوصیت فعال ہونے کے بعد `ktls_supported` کھوج کے نتائج رپورٹ کرتا ہے، اور `install_ktls`، `install_ktls_stream` کے ذریعے ارسال و وصولی کی کلیدیں انسٹال کرتا ہے
- `udp` (ساتھ میں `net`، `hio_posix/udp` اور دونوں بیک اینڈز کا `udp` فعال ہو جاتا ہے): `UdpDriver`، بڑے پیمانے پر ارسال و وصولی، `set_ttl` / `dont_frag_ok` اور غیر بلاکنگ بجری تیز رفتار پاتھ؛ `io_uring` میں مزید GSO/GRO تقسیم و یکجائی بھی موجود ہے
- `uds` (ساتھ میں `net`، `hio_posix/uds` اور دونوں بیک اینڈز کا `uds` فعال ہو جاتا ہے): `UdsDriver` کا نفاذ، `AF_UNIX` پاتھز اور ابسٹریکٹ سوکٹس کے ذریعے غیر متناظر کنکشن بنانا، ارسال و
- `fs` (ساتھ ہی `hio_posix/fs`، `hio_linux_sys/fs` اور دونوں بیک اینڈز `fs` فعال ہوتے ہیں): `LinuxFile`، `FsDriver` کا مقررہ مقام پر پڑھنا لکھنا، `O_DIRECT`، `fsync`/`fdatasync`، پیشگی تخصیص اور ڈائریکٹری کا انتظام
- `signal` (ساتھ ہی `hio_posix/signal`، `hio_linux_sys/signal` اور دونوں بیک اینڈز `signal` فعال ہوتے ہیں): `SignalDriver`، `LinuxSignal`؛ دونوں بیک اینڈز `sigaction` ہینڈلر اور ویک اپ ڈسکرپٹر سلاٹس مشترکہ استعمال کرتے ہیں
- `shm` (ساتھ ہی `hio_linux_sys/shm` اور دونوں بیک اینڈز `shm` فعال ہوتے ہیں): `ShmDriver` اور `LinuxShm`
- `proc` (ساتھ ہی `hio_linux_sys/proc` اور دونوں بیک اینڈز `proc` فعال ہوتے ہیں): `ProcSpawnDriver`، `proc_spawn` اور `proc_kill`
- `tty` (ساتھ ہی `hio_posix/tty` اور دونوں بیک اینڈز `tty` فعال ہوتے ہیں): `TtyDriver` اور `PosixRawGuard`
- `watch` (ساتھ ہی `hio_linux_sys/watch` اور دونوں بیک اینڈز `watch` فعال ہوتے ہیں): `WatchDriver`، ڈائریکٹری کی نگرانی، پروسیس کے خروج کا انتظار، خام ڈسکرپٹر کا انتظار اور `LinuxMountWatch` / `LinuxMountWatchHandle`

کم از کم `uring` یا `poll` میں سے ایک ضروری ہے، ورنہ Linux ٹارگیٹ کمپائل ناکام۔ `fs` اور `tcp` دونوں اینبل ہوں تو `LinuxDriver` اضافی طور پر `SendFileDriver` امپلیمنٹ کرتا ہے: `io_uring` پائپ پول `splice` استعمال کرتا ہے، `epoll` `sendfile` استعمال کرتا ہے۔

## فائل لائوٹ

یہ کرٹ صرف بیک اینڈ سلیکشن اور پورٹیبل ہینڈل لیول برقرار رکھتا ہے، دونوں ایونٹ لوپس کی امپلیمنٹیشن اپنی اپنی بیک اینڈ کرٹس میں ہیں۔

- `src/lib.rs`: ماڈیول آرگنائزیشن، فیچر گیت کنگ اور crate روٹ پبلک ایکسپورٹس۔
- `src/tune.rs`: P/E کور ٹائپس اور ایف سسینسی کور لسٹ، cgroup CPU کوٹا، لو پاور اسٹیٹ اور NUMA لوکل بائنڈنگ پروجیکشن۔
- `src/select/mod.rs`: `LinuxBackend` کا انتخاب، ایک بار کی جانچ، `LinuxDriver` / `LinuxWake` / `LinuxPlatform` اور مختلف ہینڈل اینمز کی معاہداتی فارورڈنگ؛ `forward!`، `forward_pair!`، `forward_async_triple!` وغیرہ اعلانیہ میکروز مختلف اقسام کے مطابق فارورڈنگ کی تنفیذ تیار کرتے ہیں۔
- `src/select/cache.rs`: پروسیس سطح پر `io_uring` کی دستیابی کی سہ حالتی کیش (نامعلوم، دستیاب، غیر دستیاب)، تمام ورک کورز اسی ایک بار کی جانچ کا نتیجہ مشترکہ رکھتے ہیں۔
- `src/select/fut.rs`: بیک اینڈ کے مطابق future براہِ راست بھیجتا ہے، کورٹن کی ایک اضافی پرت نہیں لپیٹتا، جس سے ایک اضافی پولنگ اور دہرائی گئی اسٹیٹ مشین بچ جاتی ہے۔
- `src/select/net.rs`: دونوں بیک اینڈز کے مشترکہ `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf` / `LinuxManagedBufRaw`، نیز `LinuxSock` کے `AsKtlsFd` کی کلید کے ذریعے تنصیب۔
- `src/select/tcp.rs`، `udp.rs`، `uds.rs`، `fs.rs`، `ext.rs`، `mount.rs`: ہر ڈرائیور کنٹریکٹ کو موجودہ بیک اینڈ کے مطابق `io_uring` یا `epoll` پر فارورڈ کرتا ہے۔
- ٹوپولوجی، کلاک، سگنل انجن، بچہ وار ڈائریکٹری اسکیننگ، پروسیس فیوژن، شئیرڈ میموری، فائل لسننگ اور کرنل TLS کو hio_linux_sys میں نفاذ کیا جاتا ہے؛ کریٹ کا روٹ صرف `LinuxTopo`، `LinuxClock`، `mono_now_ns`، `LinuxSignal`، `LinuxShm`، `LinuxDirWatch`، `LinuxMountWatch`، `LinuxMountWatchHandle` اور kTLS انٹرفیس کو دوبارہ ایکسپورٹ کرتا ہے۔
- `io_uring` کمپلیشن امپلیمنٹیشن (کئرnel ABI، رنگ، کیل، ویکنگ، سوکیٹس، بافر رنگ اور فائل پرائمیریز) [hio_uring](https://docs.rs/hio_uring) میں ہے۔
- `epoll` ریڈی امپلیمنٹیشن [hio_epoll](https://docs.rs/hio_epoll) میں ہے۔
- `examples/wake_cancel.rs`: کراس تھریڈ ویک، ایسینکرنس ناپ اور ٹائم آؤٹ بافر ریٹرن کا ڈیمو۔

## استعمال اور انٹرفیس

ذیل میں مکمل چلنے والا نمونہ `examples/wake_cancel.rs` کے مطابق ہے:

```rust
//! ایک Linux ایونٹ لوپ پر مکسڈ ویکنگ، اسیںکریوس ناپ اور ٹائماؤٹ بافر ریٹرن۔

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring لوپ۔
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ڈیمو چلائیں۔
  pub fn run() -> io::Result<()> {
    // خام ناپ اور ٹائماؤٹ سلاٹ صرف کمپلیشن بیک اینڈ میں موجود ہیں۔
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // عام سسٹم تھریڈز رنگ نہیں رکھتے، اس لیے صرف ایونٹ کاؤنٹ بڑھا سکتے ہیں۔
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // اسیںکریوس ناپ اسی لوپ سے مکمل ہوتا ہے۔
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ٹائماؤٹ بافر کو برقرار رکھتا ہے، میٹر پر براہِ راست واپس کرتا ہے۔
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### بیک اینڈ سلیکشن

- `LinuxBackend::Auto` ڈیفالٹ اتوٹامیک پروجیکشن: ایونیرن میوینٹ ویریئبل `HIO_LINUX_BACKEND` ترجیحی، پھر `/proc/sys/kernel/io_uring_disabled` پڑھتا ہے، آخر میں ایک حقیقی `io_uring_setup` سے تصدیق؛ کامیابی سے بنایا گیا رنگ براہِ راست استعمال ہوتا ہے، اضافی پروجیکشن رنگ نہیں بنایا جاتا۔
- `HIO_LINUX_BACKEND` `auto`، `uring`، `io_uring`، `epoll` اور `poll` قبول کرتا ہے، دیگر قدریں `InvalidInput` واپس کرتی ہیں۔
- `LinuxDriver::with_backend` بیک اینڈ کو صریح طور پر فورس کر سکتا ہے؛ کمپائل نہ کیے گئے بیک اینڈ کی درخواست `Unsupported` واپس کرتی ہے۔
- `LinuxDriver::backend` عملی استعمال شدہ `IoUring` یا `Epoll` واپس کرتا ہے۔
- `LinuxPlatform::new_driver` `LinuxDriver::new` کے مساوی ہے، اتوٹامیک موڈ استعمال کرتا ہے۔

### بنیادی ڈرائیور اور کراس کور ویک

- `LinuxPlatform` `Platform` نافذ کرتا ہے، `new_driver` کے ذریعے موجودہ تھریڈ سے بائنڈ شدہ `Rc<LinuxDriver>` اور کراس تھریڈ پاس ہونے والا `LinuxWake` تخلیق ہوتا ہے۔
- `LinuxDriver`، `IoDriver` کو نفاذ کرتا ہے (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، اور `cfg`، `live_slot_cnt`، `as_uring` اور `as_epoll` فراہم کرتا ہے۔ مکملی میٹھوڈز اور رِنگ آبزرویشن میٹھوڈز (`nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res`، `setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) مخصوص لوپ سے تعلق رکھتے ہیں، `as_uring()` کے ذریعے `UringDriver` حاصل کرنے کے بعد انہیں کال کیا جاتا ہے۔
- `LinuxWake` `RemoteWake` امپلیمنٹ کرتا ہے، `wake` عام تھریڈز کے لیے ہے، `wake_from_core` جب کالنگ تھریڈ ڈرائیور ہولڈ کرے اور دونوں انت `io_uring` ہوں تو ترجیحی طور پر پیج لوپ ڈائریکٹ ڈیلیوری استعمال کرتا ہے، ورنہ `eventfd` پر واپس آتا ہے۔

### ٹوپولوجی ڈٹیکشن اور کلاک

- `LinuxTopo` `Topology` نافذ کرتا ہے، سسٹم CPU، NUMA نوڈس، ہائپر تھریڈنگ گروپس اور cpuset/cgroup لمٹس پڑتا ہے اور کور ایفائنٹی بائنڈنگ فراہم کرتا ہے۔
- `LinuxClock` `Clock` نافذ کرتا ہے؛ `mono_now_ns` مونوٹونک نینو سیکنڈ ٹائم اسٹیمپ واپس کرتا ہے۔
- `platform::IS_NATIVE` ظاہر کرتا ہے کہ موجودہ بلڈ Linux پلیٹ فارم کے لیے ہے یا نہیں۔

### جنرل ساکٹس اور فکسڈ فائل ٹیبل

اس کے لیے `net` فیچر فعال ہونا ضروری ہے۔

- `UnboundSock` کسی مخصوص ایونٹ لوپ سے منسلک نہ ہونے والے اُندر سوکیٹ دیسکرپٹر کو وریپ کرتا ہے (امپلیمنٹ `AsRawFd` اور `AsFd`، `domain` / `sock_type` پروٹوکول فیملی اور ٹائپ دیکھتا ہے)، `sock_adopt` کے ذریعے ٹارگیٹ کور پر منتقل کیا جا سکتا ہے۔
- `LinuxSock` `io_uring` یا `epoll` ویریئنٹس سے مشتمل ہے، `raw_fd`، `domain`، `sock_type` اور `detach_fd` فراہم کرتا ہے؛ `io_uring` ویریئنٹ کے اضافے میں فکسڈ فائل سلاٹ انڈیکس `fixed_idx` ہے، اوینر شیپ اویومپریشن پر سلاٹ خودکار غیر رجسٹر اور دیسکرپٹر بند ہو جاتا ہے۔
- `LinuxBufPool`، `LinuxManagedBuf` اور `LinuxManagedBufRaw` پیج اَرینا کے مطابق مینج کیے گئے ریسیو بفرز فراہم کرتے ہیں، `buf_cap`، `buf_len`، `live_buf_cnt`، `live_arena_cnt`، `mapped_byte_cnt` کا مشاہدہ کرتے ہیں، اور براہِ راست `alloc` کرکے ایک بفر کرائے پر لیا جا سکتا ہے (واپسی `IoResult` کے طور پر)؛ جب `tcp` بھی فعال ہو تو `io_uring` ویریئنٹ میں اضافی طور پر `pbuf_active`، `pbuf_inc` اور `enobuf_cnt` ہوتے ہیں، یہ تینوں آبزرویشنز `epoll` کے پول پر `None` واپس کرتی ہیں (ریڈی بیک اینڈ میں provided buffer ring موجود نہیں)، مکملی پول ہمیشہ مخصوص قدریں واپس کرتے ہیں؛ `epoll` ویریئنٹ کرنل کے بائٹ پرومپٹ کے مطابق حسبِ ضرورت بفر کرائے پر لیتا ہے۔
- `LinuxDriver` کے دونوں بیک اینڈز `NetDriver` امپلیمنٹ کرتے ہیں (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، ڈیفالٹ `sock_drop`)؛ فکسڈ فائل ٹیبل آبزیرویشن (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`) `epoll` پر زیرو واپس کرتا ہے۔

### TCP ٹرانسفر اور کورنل انکرپشن

- `tcp` فیچر فعال ہونے کے بعد، `LinuxDriver` `TcpDriver` نافذ کرتا ہے، جس میں `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with` (TFO کنیکٹ سپورٹ کے ساتھ)、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` اور `tcp_shutdown` شامل ہیں۔
- `tcp` اور `ktls` دونوں کو ایک ساتھ فعال کرنے پر `install_ktls_key`، `SOL_TLS`، `TCP_ULP`، `TLS_TX`/`TLS_RX`، `TLS_1_2_VERSION`/`TLS_1_3_VERSION`، `TLS_CIPHER_*` مستقلات اور `TlsCryptoInfo` سیریز کی ساختیں ایکسپورٹ ہوتی ہیں۔ `LinuxSock` کا `AsKtlsFd` نفاذ `ktls_supported` کے ذریعے `probe_kernel_tls` کے کیشڈ نتائج رپورٹ کرتا ہے، جبکہ `install_ktls`، `install_ktls_stream` کے ذریعے غیر اسٹریم ہینڈلز کو مسترد کرنے کے بعد ارسال اور وصولی کی کلیدیں داخل کرتا ہے۔

### UDP بیچ پروسیسنگ اور سیکمنٹ اگریگیشن

اس کے لیے `udp` فیچر فعال ہونا ضروری ہے۔

- `LinuxDriver`، `UdpDriver` کو نفاذ کرتا ہے، جس میں ہم وقت کنفیگریشن (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`)، غیر ہم وقت واحد پیکیج اور بچ وار ارسال/وصولی (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، اور غیر بلاکنگ تیز راستے (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) شامل ہیں۔
- ایک بچ کی زیادہ سے زیادہ حد بچ کی گنجائش سے متعین ہوتی ہے؛ GSO کے ایک پیکیج کی زیادہ سے زیادہ لوڈ حد پروٹوکول فیملی کے مطابق IPv4 کے 65507 بائٹس / اصل IPv6 کے 65487 بائٹس تک محدود ہوتی ہے (`gso_max_seg` کی جانچ ناکام یا ڈاؤن گریڈ ہونے پر 1 واپس آتا ہے)؛ اگر کرنل `UDP_SEGMENT` کی حمایت نہ کرے یا حد سے تجاوز پر خطأ دے تو خودکار طور پر تقسیم یا `sendmmsg` راستے پر منتقل ہوکر ارسال کیا جاتا ہے۔

### Unix ڈومین ساکٹس

اس کے لیے `uds` فیچر فعال ہونا ضروری ہے۔

- `LinuxDriver` `UdsDriver` نافذ کرتا ہے، جس میں `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` اور `uds_shutdown` شامل ہیں؛ پاتھ اور ایبسٹریکٹ نیمنگ اسپیس ساکٹس دونوں سپورٹڈ ہیں۔

### فائل آپریشنز اور زیرو کاپی سینڈ

- `fs` فیچر اینبل ہونے پر `LinuxFile` (`raw_fd` اور `AsRawFd`) ایکسپورٹ ہوتا ہے، `LinuxDriver` `FsDriver` امپلیمنٹ کرتا ہے، `Cap::direct_io` سچ، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`io_uring` پر `SyncMode::Data` اور `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` استعمال کرتے ہیں، `epoll` پر متعلقہ `fdatasync`، `SyncMode::Full` `fsync` استعمال کرتا ہے)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ڈیفالٹ `file_drop`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔
- `fs` اور `tcp` دونوں اینبل ہوں تو `LinuxDriver` `SendFileDriver::send_file_raw` امپلیمنٹ کرتا ہے: `io_uring` کور اندر پیئرڈ پائپس کیش کرتا ہے اور `splice` کے ذریعے فائل رینج کو اسٹرمنگ سوکیٹ پر اسیںکریوس ٹرانسفر کرتا ہے، `epoll` `sendfile(2)` سے اسی زیرو کاپی سِنڈ مکمل کرتا ہے۔
- `io_uring` فکسڈ بافرز سپورٹ کرتا ہے: `register_buf_li` `IoSliceRaw` لسٹ کے ذریعے `IORING_REGISTER_BUFFERS` رجسٹر کرتا ہے، `file_read_fixed_at` اور `file_write_fixed_at` سلاٹ انڈیکس کے ذریعے `READ_FIXED` / `WRITE_FIXED` استعمال کرتے ہیں، ہر ٹرانسفر پر پیج لوکنگ لاگت سے بچتا ہے؛ `unregister_buf_li` غیر رجسٹر کرتا ہے، ڈرائیور ڈیسٹرکشن پر بھی رنگ بند کرنے سے پہلے خودکار غیر رجسٹر ہوتی ہے۔
- `register_buf_li` `unsafe` میتھڈ ہے: رجسٹریشن دوران بافر ایڈریسز اور لینتھس درست برقرار رکھنی ہیں، فری یا ری الائک کیے نہیں جا سکتے۔ `epoll` بیک اینڈ کے فکسڈ بافر ٹیبل نہیں ہیں، رجسٹریشن `Unsupported` واپس کرتی ہے، غیر رجسٹریشن ایک ناپ ہے۔

### غیر Linux کراس بلڈ

غیر Linux ٹارگیٹ پر ڈرائیورس، نیٹ ورکنگ اور فائل ٹائپس ایکسپورٹ نہیں ہوتے، کرٹ باڈی خالی ہوتی ہے، اوپر لیول ورک اسپیس کو macOS، Windows وغیرہ ماحول میں کراس پلیٹ فارم کمپائلنگ اور چیکس مکمل کرنے کی اجازت ملتی ہے۔
