# hio_mac

الطرف الخلفي لوقت تشغيل hio على macOS، مُنفَّذ مباشرةً فوق واجهة `kevent64` في `kqueue`، يوفِّر لحلقة التنفيذ أحادية النواة: إدارة الطوبولوجيا وجودة الخدمة، والإيقاظ بين الخيوط، وذاكرة جاهزية المقابس، و TCP، و UDP، ومقابِس نطاق Unix، ومخزون ملفات يُشغَّل عند الطلب.

macOS لا يتوفَّر فيه `eventfd`، ولا يمكن تقديم طلبات غير متزامنة على المقابس. يحمل `hio_mac` الحلقة بموصِّف `kqueue` واحد؛ والتقديم والحصاد والإيقاظ كلها تلتقي في مسار واحد؛ والملفات الاعتيادية لا يمكن تشغيلها عبر `kqueue`، فتُسلَّم إلى خيط مخزون الملفات الذي يُشغَّل عند الطلب.

## المزايا الجوهرية

- حلقة أحداث بمُصِفّ واحد: الإرسال والحصاد والإيقاظ يشاركون مُصِفّ `kqueue` واحدًا؛ تُقسَّم التغييرات إلى دفعات من 128 تُمرَّر إلى النواة مع قراءة استجابة `EV_ERROR`، وحدُّ دفعة الأحداث 128 أيضًا.
- جاهزية محفَّزة بالحافة: عند التبني الأولي، تُحجز `EVFILT_READ` و`EVFILT_WRITE` (مع `EV_CLEAR`) مؤقتًا، وتُسجَّل دفعةً واحدةً في جولة `submit_wait` التالية؛ فلا تُقدَّم تغييرات جديدة في وضع الثبات عند الإرسال والاستقبال. يشارك مُغلِّف المقبض المحركَ المشترك `hio_reactor::Sock`، ويتصل مباشرةً بذاكرة `Rc<SockReady>` أحادية النواة، دون أقفال في المسار الساخن. بعد نجاح التقديم، يُكتَب `set_registered(true)` مباشرةً استنادًا إلى البادئة المستهلكة، دون فكّ ترميز `udata` أو استعلام عن الجدول؛ تكلفة تعليمات مرشّح الأزواج مستقلة عن طول التغيُّر. تُدفع البادئة المستهلكة عبر مؤشر `change_head`، دون نقل الذيل. عند اقتطاع البادئة في منتصف زوج، يبقى ذلك الزوج معلَّقًا ويُطرح منه العدد المستهلك فقط. عند تحرير المقبس، تُوضع علامة ضريح على تغييراته وتُزال العناصر المعلَّقة المقابلة، ويُضغط الذيل دفعةً واحدةً عند التقديم التالي، دون إعادة ترتيب مؤشرات أخرى لكل مقبس.
- تحرير مؤجَّل مقسَّم: عند إغلاق حلقة وهي تستعير مُعرِّفًا، تُرتَّب عناصر التحرير في طوابير مجمَّعة حسب الحلقة المالكة؛ كل جولة تأخذ فقط مجموعة حلقتها، وعناصر التحرير المعلَّقة لحلقات أخرى لا تشارك في الفحص، وتُحرَّر المجموعات للحلقات المختفية بواسطة هذا الخيط قبل إكمال النواة.
- تكيّف الصفحة الأساسية والمحاذاة: يُقرَّب المخزن المؤقت الدفعي لـ `getattrlistbulk` لأعلى وفقًا لـ `hio_buf::page_byte()`؛ ويُقرَّب نطاق `F_PREALLOCATE` للخارج وفقًا لـ `hio_buf::io_align()` (صفحة أساسية لا تقل عن 4 KiB)، ولم يعد يُعتبر 4 KiB حجم صفحة Apple Silicon.
- الإيقاظ بين الخيوط: `MacWake` يحتفظ بعلامة يقظة مشتركة وبـ `EVFILT_USER` المُسجَّل؛ عند تشغيل الحلقة المستهدفة يُغَيَّر العلم فقط، ولا يدخل `NOTE_TRIGGER` إلى النواة إلاّ إذا كان الهدف نائمًا أو على وشك السُّموت.
- توجيه جودة الخدمة: يحلّل `MacTopo` أنوية الأداء وأنوية الكفاءة من `hw.perflevel*`، ويضبط صنف `pthread` لجودة الخدمة عند التوجيه، مع إضافة تلميح تقارب ذاكرة Mach؛ حلقة الأحداث تأخذ `QOS_CLASS_USER_INTERACTIVE`، ويمكن لخيوط العمل المحاصرة أن تأخذ `QOS_CLASS_UTILITY` عبر `background_worker_init`، وعند رفض النواة يُحتفظ فقط بالصنف الموروث؛ صنف خيوط مخزون الأقراص يستكشفه `hio_fsblock` ذاتيًا.
- مخزون أقراص اختياري: يُشغَّل `hio_fsblock::FsPool` عند أول عملية ملفات، وتقيم خيوط العمل على أنوية الأداء بصنف `QOS_CLASS_USER_INITIATED`، لتجنُّب دفع تأخير الإيقاظ بين العناقيد أثناء الذروات المتزامنة؛ النواة والخيوط تتواصل عبر حلقتين SPSC بمحاذاة 128 بايت، وخانات الحلقة محدودة بسطر تخزين مؤقت واحد (`FsOp` ≤ 48 بايت، `SubJob` و`DoneJob` ≤ 64 بايت)، وتُعاد صناديق `OpenPath` و`IovSet` الخالية إلى المخزون لإعادة الاستخدام.
- الإتلاف المتزامن: ينفّذ `Drop` لكلٍ من `MacFile` و`MacSock` تحرير الواصفات وتسجيلات الجاهزية مباشرةً عبر `file_drop` / `sock_drop` الافتراضيين في خيط الاستدعاء، من دون تخصيص مهام أو الاعتماد على تشغيل الحلقة.
- شرائح ميزات متعامدة: `net` و`tcp` و`udp` و`uds` و`fs` و`watch` و`shm` و`proc` و`tty` و`signal` كل منها مُبوَّب على حدة، وتُستورد البدائيات المقابلة عند الحاجة.

## بوابة الميزات

- ميزات فارغة افتراضيًا: `MacPlatform` و`MacDriver` و`MacWake` و`MacTopo` و`MacClock` و`mono_now_ns` و`AuxDrain`
- `net` (يفعّل معه `hio_posix/net` و`hio_reactor/net` و`ihash` و`hio_slab`): `UnboundSock` و`MacSock` و`MacBufPool` و`MacManagedBuf` وجدول جاهزية مشترك لـ `hio_reactor`
- `tcp` (يفعّل معه `net` و`hio_posix/tcp` و`hio_reactor/tcp`): تنفيذ `TcpDriver`، وإنشاء الاتصال عبر `connectx`، والإرسال/الاستقبال المتجهي، والاستقبال المُدار وفق تلميح `kevent64_s::data`
- `idle` (يفعّل معه `tcp` و`hio_posix/idle` و`hio_slab/idle`): `IdlePoll`، مُستطلع `kqueue` خاص لمرة واحدة يُستخدم للاستماع الدفعي الخامل
- `udp` (يفعّل معه `net` و`hio_posix/udp` و`hio_reactor/udp`): تنفيذ `UdpDriver`، والإرسال/الاستقبال الدفعي، وإرسال/استقبال ECN، والتحقق من وجهة المقبس المتصل
- `uds` (يفعّل معه `net` و`hio_posix/uds` و`hio_reactor/uds`): `UdsDriver`، و`UdsHandlePassDriver` (نقل ذري متعدد المقابض عبر `SCM_RIGHTS`)
- `fs` (يفعّل معه `hio_fsblock` و`hio_posix/fs`): `MacFile`، و`FsOp`/`FsPool` الخاصان بـ `hio_fsblock`، والمجموعة الكاملة لملفات async و`FsExtDriver`، و`FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (يفعّل معه `hio_posix/fs` و`hio_fsblock` و`hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/أنبوب) و`MountWatchDriver` (`EVFILT_FS` + `getfsstat`)؛ ويُنفَّذ مسح الدلائل وجدول التحميلات على تجمّع القرص
- `shm` (يفعّل معه `hio_posix/shm`): `ShmDriver` و`MacShm` (`shm_open` + `mmap`)
- `proc` (يفعّل معه `hio_posix/proc`): `ProcSpawnDriver` (توريث القائمة البيضاء عبر `posix_spawnp`، و`Suspend`/`Resume`/`Kill`)
- `tty` (يفعّل معه `hio_posix/tty`): `TtyDriver` و`MacRawGuard`
- `signal` (يفعّل معه `hio_posix/signal` و`parking_lot` و`hio_slab`): `SignalDriver` و`MacSignal` (`EVFILT_SIGNAL`)

عند تفعيل `fs` و`tcp` معًا، يُنفّذ `MacDriver` إضافةً إلى ذلك `SendFileHost` و`SendFileDriver`، ويُرسل نطاق ملف إلى المقبس عبر `sendfile` في Darwin.

## تخطيط الملفات

- `src/lib.rs`: تنظيم الوحدات، وبوابات الميزات، والتصديرات العامة لجذر crate.
- `src/tune.rs`: استنتاجات بحتة غير مرتبطة بالمنصة: خرائط أصناف جودة الخدمة، تقريب فترات الانتظار إلى التقسيمات، تقريب فواصل `io_align` واسترجاع الاستكشاف، يمكن اختبارها وحيديًا على مضيف غير Darwin.
- `src/topo.rs`: تحليل طوبولوجيا `MacTopo` وتوجيه جودة الخدمة، استكشاف الصفحة الأساسية ونقص الطاقة، `MacClock`، `mono_now_ns`.
- `src/wake.rs`: علامة اليقظة المشتركة وتطبيق الإيقاظ عبر `EVFILT_USER` في `MacWake`.
- `src/kqueue.rs`: `MacPlatform` و`MacDriver` وحلقة أحداث `kevent64`، وحالة الجاهزية المشتركة `ReactorInner`؛ وتستخدم قائمة التدوين مؤشر `change_head` وعلامات شواهد القبور لإزالة نقل كل مقبس على حدة، ويضغط `compact_dead_change` دفعةً واحدة عند الإرسال التالي، وتدخل تغييرات التحرير واهتمام الكتابة إلى `hio_slab::DeferQueue`، ويعيد تفريغ التسجيل المساعد استخدام `hio_posix::aux`.
- `src/watch.rs`: تنفيذ `WatchDriver` لمراقبة الدلائل وخروج العمليات والواصفات الخام؛ وتعيد جدول الفتحات استخدام `hio_slab::GenSlab`، وتحتفظ رموز المراقبة بعلامة watch في البتات العليا، وتدخل المقابض المغلقة إلى قائمة التأجيل `DeferQueue`.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، تنفيذات `ReactorHost`، وتوجيه `NetDriver` / `NetStdDriver` إلى المحرك المشترك.
- `src/tcp.rs`: تمرير `TcpDriver`، وإنشاء الاتصال عبر `connectx`، وتنفيذ `SendFileHost` (عملية `sendfile` واحدة، بحد أقصى `u64::MAX`)، والإرسال المتجهي عبر `writev` في `StreamVecHost`.
- `src/udp.rs`: توجيه `UdpDriver` ومعالجة `recvmsg_x`/`sendmsg_x` الدفعية في `UdpBatchHost` مع تراجع حزمة-حزمة.
- `src/uds.rs`: توجيه `UdsDriver`؛ عناوين نطاق Unix والربط واسترداد المسارات البالية توفّرها المحرك المشترك و`hio_posix::uds`.
- `src/fs.rs`: مقبض `MacFile` عديم الشفافية، ربط `FsBlockHost`، توجيه `FsDriver` و`SendFileDriver`؛ `file_alloc` تقرّب الفواصل وفق `io_align` قبل تسليمها لمخزون الأقراص، ومخزون الأقراص والعمليات العامة للملفات من `hio_fsblock`، والمساعدات POSIX للملفات من `hio_posix`.
- `src/fs_bulk.rs`: مسح دفعة وقراءة معلومات الحجم في `getattrlistbulk` بواسطة `FsBulkDirDriver`؛ خانات التخزين المؤقَّت الدُّفعية تُقرَّب صعودًا إلى الصفحة الأساسية.
- `src/fs_ext.rs`: القراءة/الكتابة المتجهية لـ `FsExtDriver`، وأقفال النطاقات، والروابط، والطوابع الزمنية.
- `src/net_ext.rs`: ضبط المقابس في `NetExtDriver`، والاستطلاع غير الاستهلاكي، وحزم البيانات المتجهية.
- `src/uds_pass.rs`: نقل مقابض متعددة عبر `SCM_RIGHTS` و`MAX_PASS_FD`.
- `src/mount.rs`: لقطة جدول التحميلات عبر `EVFILT_FS` + `getfsstat` ودمج الفروقات (يعيد استخدام `hio_trait::diff_mount_li`، ولا تُحتسب تغيرات السعة المتبقية والإجمالية كإعادة تحميل)؛ وتعيد فتحات المقابض استخدام `hio_slab::GenSlab`، وتُؤخذ سعة الكتلة والسعة الإجمالية والسعة المتاحة مباشرةً من `statfs`؛ ويُسجَّل عامل التصفية قبل أول لقطة، وتُنفَّذ اللقطة و`pathconf` على تجمّع القرص.
- تغطي وحدات `tests/unit/`، وهي `kqueue.rs` و`net.rs` و`mount.rs` و`watch.rs` و`topo.rs` و`tune.rs` و`signal.rs` و`tcp.rs`، تحليل أهداف التسليم المؤقت وجدول الجاهزية واكتشاف المنصة وإشعارات الإشارات والتحرير المؤجل وإغلاق المقابض؛ بينما تقع اختبارات التكامل مثل `tests/net_ready.rs` في دليل الجذر `tests/`.
- `examples/wake_cancel.rs`: استعراض الإيقاظ بين الخيوط، والتفريغ المساعد، والإرسال المؤقَّت، واسترجاع الكسَل.

## الاستخدام والواجهات

يقابل المثال الكامل القابل للتشغيل أدناه [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! إيقاظ بين خيوط، وتفريغ مساعد، وتقديم حجز مؤقَّت على حلقة أحداث macOS واحدة.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// الوقت المسموح للمُرسِّل بالعمل في العرض.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// الفاصل بين إيقاظين للمُرسِّل.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// حد انتظار قصير لإنهاء العرض.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// عدد العناصر التي يدفعها المُنتج في كل إيقاظ.
  const ITEM_CNT: usize = 3;

  /// المصادر المساعدة التي تُفرَّغها الحلقة قبل وبعد كل انتظار.
  struct DrainHook {
    /// عدد العناصر التي دفعها المُنتج ولم تحرّرها الحلقة بعد.
    pending: Arc<AtomicUsize>,
    /// عدد العناصر التي حرّرها هذا الخطّاف خلال دورة حياة الحلقة.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// تشغيل العرض.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // لا يمكن في macOS تثبيت معرّف الخيط، عند التوجيه يُطلب صنف جودة الخدمة للنواة المختارة،
    // مع إضافة تلميح تقارب ذاكرة Mach بجانبها.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // الحلقة تحمل فقط مرجعًا ضعيفًا، والمصدر يدير دورة حياته ذاتيًا.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // خيط نظام تشغيل عادي لا يحمل الحلقة، لذا يرفع فقط عداد الإيقاظ،
    // ويدفع عملًا للتفريغ المساعد.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // الإيقاظات التي تصل قبل إعادة الحلقة إلى الخمول ستجعل الجولة التالية
    // مسحًا غير محاصر دون أحداث نواة، لذا يستمر المُرسِّل في الإيقاظ حتى حصاد حدث إيقاظ حقيقي.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // البناء الأساسي لا يحجز أي تغييرات نواة، لذا لا يقدّم الغسل أي شيء.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // الانتظار المحدود يُرجع بعد انتهاء المؤقّت حتى دون إكمال.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // استرداد الخمول يُحرّر الخانات المتروكة من ذروة التفريغ.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### المُشغِّل الأساسي والإيقاظ بين الخيوط

- `MacPlatform` ينفّذ `Platform`، `probe_topo` يُرجع `MacTopo`، `new_driver` ينشئ `Rc<MacDriver>` مرتبطًا بالخيط الحالي و`MacWake` قابلًا للتحويل بين الخيوط، مع محاولة ضبط الخيط الحالي على `QOS_CLASS_USER_INTERACTIVE`؛ `MacDriver::new` قابل للاستخدام بالتكافؤ؛ `new_with_tick` يستقبل تقسيم الانتظار مباشرةً.
- `MacDriver` ينفّذ `IoDriver`، يوفر `flush_submit`، `submit_wait`، `reclaim_idle` و`local_wake`؛ `submit_wait(None)` ينتظر حتى الإكمال أو الإيقاظ أو الإشارة، و`Some(d)` يحدِّد مدة الانتظار؛ بعد تثبيت التقسيم، تُقرَّب الانتظارات غير الصفرية صعودًا إليه، والانتظار الصفري أو التقسيم غير المثبَّت يحافظ على المدة الأصلية، ومدة تجاوز `i32::MAX` ثانية تُقتطع.
- `MacDriver` له أيضًا `cfg`، `timer_tick_ns`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` و`register_aux_drain`؛ عند تفعيل `net` يوفر `ready_live_cnt`، `ready_seg_cnt`؛ وعند تفعيل `fs` يوفر `fs_pool_started` و`fs_pool`.
- يعيد `AuxDrain::drain` عدد المدخلات المعالجة في الدورة الحالية. تُفرِّغ `submit_wait` المصادر المُسجَّلة مرةً قبل السُّموت ومرةً بعد العودة، لذا لا تحتاج المدخلات التي يدفعها الخيط الأساسي إلى انتظار مؤقِّت، بينما تصل مدخلات الخيوط الأخرى مع الإيقاظ.
- يُنفِّذ `MacWake` واجهة `RemoteWake`، ويمكن استدعاء `wake` من أيّ خيط. بعد إغلاق المعرِّف يصبح الاستدعاء عمليةً فارغة؛ وأثناء تشغيل الحلقة المستهدفة يُضبط العلم المشترك فقط، ولا يُثَّار `EVFILT_USER` إلاّ إذا كان الهدف خاملًا.

### اكتشاف البنية والساعة

- يُنفِّذ `MacTopo` واجهة `Topology`، ويقرأ `hw.nperflevels` إلى جانب `hw.perflevel{level}.logicalcpu` و `hw.perflevel{level}.physicalcpu`، ويعلِّم المستوى صفرًا كنوات أداء والبقية كنوات كفاءة؛ عند غياب هذه الشجرة يتراجع إلى `hw.logicalcpu` و `hw.ncpu` و `hw.physicalcpu`.
- يضبط `pin_current` فئة جودة الخدمة `QOS_CLASS_USER_INTERACTIVE` أو `QOS_CLASS_UTILITY` بحسب نوع النواة، ويكتب تلميح اتِّصاف الكاش عبر `thread_affinity_policy`؛ يقرأ `pin_verify` سياسة الاتِّصاف عكسيًا، وعند عدم دعم النواة للاستعلام يتّخذ تلميح جودة الخدمة الخاصّ بهذا الخيط.
- `probe_page_byte` يفضِّل قراءة `hw.pagesize`، عند الفشل يُرجَع إلى `hio_buf::page_byte()`، ثم 4 KiB؛ `probe_low_power` يقرأ فقط `HIO_LOW_POWER`، غيابه أو كونه `0` يعطيان `false`، ولن يُفعَّل الاستفسار النشط بسبب فشل الاستكشاف.
- `profile_env` يجمع الصفحة الأساسية ونقص الطاقة والإعدادات المسبقة في `ProfileEnv`؛ macOS لا يملك NUMA ولا cgroup، البقّان تبقى معطّلتين.
- `background_worker_init` يمكن تمريرها مباشرة إلى `hio_exec::BlockingCfg::with_worker_init`؛ عند إنشاء `MacDriver` يُضبط الخيط الحالي على صنف التفاعلي بنفس الأصل؛ كلاهما يستخدم `pthread_set_qos_class_np` لضبط الخيط الحالي، والفشل يحافظ فقط على الصنف الموروث.
- يُنفِّذ `MacClock` واجهة `Clock`، وتقرأ كلٌّ من `now_ns` و `mono_now_ns` قيمة `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. هذه الساعة يوفِّرها commpage، ولا تدخل القراءة أيَّ استدعاء نظام، وتبقى أحادية التزايد طوال دورة حياة العملية.
- وُجود وحدة `platform` في تجميعات macOS فقط، و `IS_NATIVE` ثابتةٌ صحيحة دائمًا.

### درجات تكيّف الأجهزة

- يُعتمد `hw.pagesize` كحجم الصفحة، و`io_align` يأخذ `max(4 KiB, page_byte)`؛ صفحة Apple Silicon البالغة 16 KiB تُقيِّد بالتالي مخازن I/O المباشرة وفواصل الحجز المسبق معًا.
- حلقة الأحداث تحافظ افتراضيًا على الانتظار الدقيق للطرف المستدعي؛ عند تمرير تقسيم غير صفري عبر `new_with_tick`، تُقرَّب فترات الانتظار المحدودة صعودًا إليه، والانتظار الصفري لا يزال ينفّذ مسحًا واحدًا غير محاصر.
- تُحدَّد أنوية P/E من `hw.perflevel*`، وعند الغياب تُرجَع كلها إلى أنوية الأداء؛ حلقة الأحداث تأخذ الصنف التفاعلي، والخيوط المحاصرة يمكنها تثبيت الصنف الأداة، والضبط يمكن أن يفشل بأمان أثناء التشغيل، والخيوط المرتبطة بالفعل بنواة تحتفظ بصنفها.
- يُعلَن نقص الطاقة من الطرف المُشغِّل عبر `HIO_LOW_POWER` (غير فارغ وغير `0` يعني مفعّلًا)؛ عند ضبطه تُفرض `Interrupt` في المنظومة ويُغلق NAPI، ولا يخمِّن الطرف الخلفي لـ macOS حالة البطارية ذاتيًا.

### المقابس والفرزات العامة

يتطلَّب تفعيل ميزة `net`.

- يغلّف `UnboundSock` مُصِفّات لم تُسنَد بعد إلى حلقة، ويُنفِّذ `AsRawFd` و `AsFd`، ويمكن الاطّلاع على عائلة البروتوكول والنوع عبر `domain` و `sock_type`، مع ترحيله بالقيمة بين النوى.
- يُمثِّل `MacSock` مقبسًا تبنّته الحلقة، ويوفّر `raw_fd` و `domain` و `sock_type` و `AsRawFd`. هذا النوع غير قابل للتمرير بين الخيوط، ويُعيد خانة الجاهزية عند التفكيك.
- `MacBufPool` و`MacManagedBuf` هما اسمان مستعاران لنوعى `hio_buf::ManagedBufPool` و`ManagedBuf` على التوالي، ويشاركان نفس التنفيذ مع الواجهات الخلفية الأخرى. توفر المجموعة `buf_cap` و`buf_len` و`live_buf_cnt` و`total_arena_cnt` و`mapped_byte_cnt`؛ بينما يوفر المخزن المؤقت `len` و`cap` و`is_empty` و`class` و`as_slice`، وينفّذ `Deref<[u8]>` و`AsRef<[u8]>` و`IoBuf` و`IoBufMut` و`SetLen`.
- تُنفّذ `MacDriver` واجهة `NetDriver`، وتوفر `sock_open` و`sock_adopt` و`sock_from_std_tcp` و`sock_from_std_udp` و`buf_pool_new` و`sock_close` و`sock_drop` الافتراضي. تُضبط جميع المُصفّفات الجديدة لتكون غير متعطلة مع تفعيل `FD_CLOEXEC` و`SO_NOSIGPIPE`، وتُطبَّق إعادة استخدام العنوان و`TCP_NODELAY` وذاكرة الإرسال والاستقبال المؤقتة و`IPV6_V6ONLY` وفقًا لـ`SockCfg`. وتتوفر أيضًا `suspend_sock` و`resume_sock`: عند الإيقاف الخامل يُزال المرشح من الحلقة الرئيسية فقط مع الاحتفاظ بالمقبض وخانة الجاهزية، وعند الاستئناف يُعاد ربطه في مكانه دون إعادة تبني أو تخصيص حالة جاهزية.
- يُرمَّز العنوان بكتابة `sin_len` أو `sin6_len`؛ عند فكّ الترميز يتحقَّق أولًا من كفاية الطول لتغطية عائلة العنوان ومتغيّره المقابل، ثمّ تُقرأ الحقول.

### نقل TCP وإرسال الملفات

- عند تفعيل `tcp`، يُنفِّذ `MacDriver` واجهة `TcpDriver`: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- يستدعي `tcp_connect_with` الدالة `connectx` لإرسال الحزمة الأولى مع SYN؛ وعند رفض النواة، يُرفع الخطأ مباشرةً دون المرور بإعادة المحاولة عبر `connect` الاعتيادي الذي قد يطمس السبب الأصلي. وبعد اكتمال إنشاء الاتصال غير المتزامن، يُستخدم `SO_ERROR` للتمييز بين النجاح والرفض.
- تستخدم الإرساليات المتجهية `readv` و `writev`؛ تُوضَع حتى 16 عنصر `iovec` على المعيل، وما يتجاوزها يُنقل إلى الكومة مع حدّ `IOV_MAX`. و `tcp_send_zc` لا يملك مسارًا بدون نسخ في Darwin، وهو مطابق لـ `tcp_send`.
- تقرأ `tcp_recv_managed` تلميح عدد البايتات الذي تحمله حدث الجاهزية، وعند الحاجة تتحقَّق عبر `FIONREAD` ومعطِّفة واحدة `MSG_PEEK`، ثمّ تستعير أصغر كتلة بركة تناسب التلميح؛ عند عدم دقّة التلميح تُعاد الكتلة إلى البركة وتُستأنف الحلقة في السُّموت.
- عند تفعيل `fs` و`tcp` معًا، يحتفظ `MacDriver::send_file_fd` بنقطة دخول الوصف الخام ويحوّل داخليًا إلى الهيكل المشترك `send_file_range`؛ أما `SendFileDriver::send_file_raw` فيحلّل مقبض الملف إلى وصف ثم يمرّ عبر نفس نقطة الدخول. تتم عمليات التحقق وتراجع البت القابل للكتابة وتصنيف الأخطاء في hio_reactor، بينما ينفّذ هذا الـ crate استدعاءً واحدًا فقط لـ `sendfile`: يسلّم الكمية المتبقية دفعةً واحدة (`SendFileHost::TRANSFER_MAX` تساوي `u64::MAX`)، وعند حدوث `EAGAIN` أو انقطاع إشارة في Darwin يُرجع عدد البايتات المتقدّمة فعليًا، ويُستخدم هذا العدد كمقدار التقدم في هذه الخطوة ليُسلَّم للهيكل.
- عند أن يكون الطول صفرًا، تُرجع العملية `Ok(0)` قبل أي اقتطاع: فسوف يفسّر `sendfile` ذلك على أنه إرسال حتى نهاية الملف. وعندما يكون الطول أكبر من صفر، يُسجَّل `InvalidInput` إذا تجاوزت الإزاحة الحد الأقصى لـ `off_t`، ويُقتطع النطاق عند `off_t::MAX` دون أن يلتفّ إلى إزاحة سالبة؛ وبعد كل انتظار، يُعاد تحليل وصف الهدف، وتُرجع `EBADF` قبل استدعاء النواة إذا كان المقبض مغلقًا.

### معالجة دفعات UDP و ECN

يتطلَّب تفعيل ميزة `udp`.

- ينفّذ `MacDriver` واجهة `UdpDriver`، ويشمل ذلك الإعداد المتزامن (`udp_bind` و`udp_connect` و`udp_local_addr` و`set_gro` و`gso_max_seg` و`set_tos_ecn` و`set_ttl` و`dont_frag_ok`)، والإرسال والاستقبال غير المتزامن للحزم المفردة والدفعات (`udp_recv_from` و`udp_recv_connected` و`udp_send_to` و`udp_recv_batch` و`udp_send_batch` و`udp_send_gso`)، والمسار السريع غير الحاجز (`try_recv_from` و`try_recv_connected` و`try_send_to` و`try_recv_batch` و`try_send_batch` و`try_send_gso`).
- يُحدَّد الحد الأقصى للدفعة الواحدة من سعة الدفعات. يُحلَّل `recvmsg_x` و`sendmsg_x` عبر `dlsym(RTLD_DEFAULT, ...)` مرةً واحدة عند أول استخدام داخل خيط الحلقة التابع لهما، ويُخزَّنان محليًا في خلية خاصة بالخيط؛ ولذلك لا تقرأ نقاط دخول الدفعات كمية ذرّية. وعند غياب الرمز أو إرجاع `ENOSYS` أو `ENOTSUP` أو `EOPNOTSUPP`، يُعاد إلى `recvmsg` و`sendmsg` على مستوى كل حزمة. ويمكن في بناء التصحيح ضبط `HIO_MAC_UDP_NO_MSG_X` لفرض المسار البديل، حيث تُقرأ المتغيرات والرموز معًا مرةً واحدة لكل خيط حلقة.
- يتجاهل `udp_send_connected` و`try_send_connected` عنوان الوجهة على المقابس المتصلة بالفعل، لتجنّب رفض XNU العنوان الصريح برمز `EISCONN`؛ بينما يتجاهل `udp_recv_connected` و`try_recv_connected` عنوان المصدر ولا يُرجعان سوى عدد البايتات، بما يتوافق مع دلالة الاتصال في الن
- يُعلَن `MsghdrX` مطابقًا لـ `struct msghdr_x` في XNU، وتُثبَّت إزاحة كل حقل من حقول `msghdr` العامة وحجم البنية ككلّ ومحاذاتها على تلك البنية عبر مُتأكيدات وقت الترجمة.
- تقرأ جهة الاستلام فئة التدفّق لكل حزمة عبر `IP_RECVTOS` أو `IPV6_RECVTCLASS`، وتأخذ الخانتين المنخفضتين كنقطة شيفرة ECN؛ و `set_tos_ecn` تكتب في `IP_TOS` و `IPV6_TCLASS` على التوالي.
- أرسل الدفعات على المقابس المتصلة يبدأ بقراءة الطرف المقابل عبر `getpeername` ومطابقة كل حزمة؛ عند عدم التطابق يُبلَّغ `EISCONN` لتجنُّب أن تتجاهل `sendmsg_x` عنوان الوجهة صامتًا في المسار السريع للاتصال.
- يقبل `set_gro` الطلب دون تنفيذ الدمج، وتعيد `gso_max_seg` القيمة 1؛ و `udp_send_gso` تمرِّر كل مقطع كحزمة مستقلة إلى استدعاء الدفعة.

### مقابس نطاق Unix

يتطلَّب تفعيل ميزة `uds`.

- يُنفِّذ `MacDriver` واجهة `UdsDriver`، ويوفّر `uds_bind` و `uds_listen` و `uds_accept_unbound` و `uds_connect` و `uds_recv` و `uds_send` و `uds_shutdown`.
- يجب أن يكون المسار مسار ملفات غير فارغ: الأسماء التجريدية التي يبدأ بايتها الأول بـ NUL تُرفَض، ويُرفَض أيضًا أيّ NUL داخليّ أو طول المسار مع NUL الختاميّ الذي لا يتّسع في `sun_path`؛ عند الترميز تُكتب `sun_len` بطول يغطي عائلة العنوان والمسار و NUL الختامي.
- عند مواجهة `EADDRINUSE` في `uds_bind`، يُصلُّ مجسّ حزم إلى المسار أولًا: فقط العنصر القديم الذي لا يزال ملف مقابس ويعيد `ECONNREFUSED` يُحذف ثم تُعاد المحاولة، بينما يبقى المُنصت النشط والملفات العادية والمجلدات والروابط الرمزية كما هي.

### الإفراج المؤجَّل عن المقابض

- عند تدمير مقابض مراقبة الدليل ومراقبة التثبيت أثناء استعارة حالة الحلقة، تُسَلَّم الخانة والوصف إلى طابور التأخير المحلّي على مستوى الخيط `hio_slab::DeferQueue` ليُغلق في الجولة التالية من `submit_wait`؛ ويبقى الوصف مفتوحًا حتى اكتمال `EV_DELETE`، لتجنُّب حذف مراقب جديد يعيد استخدام نفس رمز الوصف.
- عند تدمير `MacSignal` أثناء استعارة حالة الحلقة، تُدفع الخانة وعلامة الجيل إلى طابور التأخير المحلّي على مستوى الخيط، وتُنفَّذ الجولة التالية من `submit_wait` تحرير الخانة و`EV_DELETE` وخفض عداد `arm` على مستوى العملية؛ وعند إغلاق الحلقة، تُستبعد العناصر المتبقّية في طابور هذه الحلقة مباشرةً لأنّ الإيقاف قد حرّرها جميعًا بشكل موحد.
- عند فراغ طابور تحرير المقابس، يُتخطَّى التدهور إلى مرجع ضعيف ومقارنة المالك، فلا تدفع الجولات الخالية هذه التكلفة.
- يُنتج `MacDirWatch` فقط أحداث اتساخ على مستوى الدليل (حيث يكون `name` فارغًا، وبدون أي تخصيص من الكومة)، ويتولى الطرف المستدعي إعادة الفحص بالتعاون مع `FsBulkDirDriver`؛ ولا يوفّر `EVFILT_VNODE` في XNU أسماء الملفات الفرعية، لذا لا يحفظ المقبض المسار ولا يحمل حالة اللقطة. وعند الاشتراك في `RENAME` وحده يُشترَك أيضًا في `NOTE_WRITE` للدليل، فتؤدي إعادة تسمية عنصر داخل الدليل إلى إشعار إعادة فحص `RenameTo` باسم فارغ لمرة واحدة.
- تُسلَّم كل من `getfsstat` الخاصة بجدول التنصيب و`pathconf` الخاصة بكل نقطة تنصيب بالكامل إلى `MacDriver::fs_pool`، فلا تؤدي الاستدعاءات الحاجزة على وحدات التخزين الشبكية أو وحدات التخزين الخارجية المعلقة إلى تجميد خيط حلقة الأحداث.
- يسجّل مراقب التثبيت أولًا `EVFILT_FS` داخل `mount_watch_open`، ولا يقوم أول استدعاء لـ `mount_watch_next` إلا بإنشاء خط الأساس؛ وفي كل جولة لاحقة تُصفَّر `dirty` أولًا، ثم تُؤخذ لقطة جديدة وتُدمج الفروقات، ولا يُعلَّق الانتظار إلا عند عدم وجود تغييرات، كما أن الإشعارات التي تصل أثناء التقاط اللقطة توقظ الجولة التالية فورًا بدلًا من أن تُبتلع. وتُرقَّم اللقطات للانتظارات المتزامنة على المقبض نفسه حسب ترتيب تقديمها، وتُهمَل اللقطات القديمة التي تُستأنف بعد تحديث اللقطة، فلا يُرجَع خط الأساس إلى الوراء.
- تُسجَّل انتظارات الدليل الـ waker وفق رمز الانتظار: يكون الانتظار الأول مضمَّنًا، ولا يُستخدم `GenSlab<Waker>` إلا عند التنافس وبشكل كسول؛ وعند الإلغاء يُزال تسجيل الجهة نفسها فقط، وتوقظ الأحداث جميع الانتظارات الحيّة، ولا يزال `pending` يُستلم من منتظر واحد فقط؛ أما خانات انتظار التثبيت فتُسجَّل فيها `WaitSet` حسب المنتظر، ولا يُزال في الانتظار المتزامن أو الإلغاء إلا تسجيل الجهة نفسها.
- يتحقق كل من `dir_watch_close` و`mount_watch_close` من مالك المقبض، ويعيدان `InvalidInput` عند استدعائهما عبر `MacDriver` مختلف؛ أما المقبض الذي جرى استهلاكه فيظل خيط مالكه هو المسؤول عن تحريره عند التفكيك.

### عمليات الملفات وبركة الأقراص

يجب تمكين ميزة `fs` أو `watch`؛ ويعيد استخدام `watch` نفس مجمّع الأقراص لفحص الأدلة وجدول التنصيب.

- يوفّر `MacFile` كلًّا من `raw_fd` و `AsRawFd` و `Debug`. يُحفَظ المُصِفّ كـ `Rc<OwnedFd>`، وتحتفظ كل عملية قائمة بنسختها الخاصة؛ بعد إلغاء الـ future وإسقاط المعرِّف، يُغلق المُصِفّ بواسطة آخر مالك.
- يُشغَّل `hio_fsblock::FsPool` بواسطة `MacDriver::fs_pool` عند الطلب؛ `submit` يُرجع `FsFuture`، و`submit_batch` يُرجع `Vec<FsFuture<R>>` مرتَّبة حسب ترتيب المدخلات، ومخرجاتها كلها `(FsOutcome, R)`؛ وتُستخدم `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` و`worker_qos` للمراقبة.
- يوفّر `FsOp` كلًّا من `nop` و `callback`، وأيضًا مُنشِئَين غير آمنَين `read_at` و `write_at` يتطلَّبان من المُستدعي ضمان بقاء المُصِفّ والفرزة حيّين. عند إسقاط الـ future مبكرًا، تُختَصَر المسار بحسب علم الإلغاء في خانة الحلقة، والحمولة المتروكة تبقى ملاصقةً للخانة حتى يحرّرها الخيط الأساسي عند تفريغ أحداث الاكتمال.
- بين الخيط الأساسي وخيط العمل حلقتان من 256 خانة بمُنتِج واحد ومُستهلك واحد، وكلّ فهرس يشغل صفّ كاش 128 بايتًا؛ يُنفَّذ حاجز `SeqCst` قبل دخول خيط العمل في السُّموت وقبل رنين الجرس من الخيط الأساسي، لتجنُّب فقدان الإيقاظ بسبب إعادة ترتيب التخزين والتحميل على ARM64. يلتقط خيط العمل أيّ panic في العملية وينشر اكتمالًا خاطئًا لتجنُّب فقدان خانة الحلقة نهائيًا.
- `MacDriver` ينفّذ `FsDriver`：`file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، الافتراضي `file_drop`، بالإضافة إلى `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- لا يوجد في Darwin `O_DIRECT`، و`Cap::direct_io` حقيقي، عند الفتح تُغلق ذاكرة التخزين المؤقَّت الموحَّدة للموصِّف عبر `F_NOCACHE`، ورفض هذا التلميح يُفشل الفتح؛ `no_cache` يحاول فقط إغلاق التخزين المؤقَّت. القراءة والكتابة الاعتياديتان تُسلَّمان على التوالي عبر `pread` و`pwrite` إلى خيط العمل، بطول لا يتجاوز `i32::MAX` لكل عملية؛ المقبس مع `O_APPEND` يُستبدل بـ`write` لأن XNU يُلغي دلالة الإضافة في `pwrite`.
- تتّبع `SyncMode::Data` و `SyncMode::Barrier` في `file_sync` مسار `F_BARRIERFSYNC`، بينما `SyncMode::Full` يتّبع `F_FULLFSYNC`؛ عند عدم دعم القرص للأمر المقابل يُرجَع إلى `fsync`. وتفتح `fs_sync_dir` المجلد بـ `O_DIRECTORY` ثمّ تنفّذ `F_FULLFSYNC`.
- `file_alloc` تقرّب أولًا `[off, off + len)` خارجيًا وفق `io_align`، ثم تحجز حتى النهاية المستهدفة عبر `F_PREALLOCATE` و`F_PEOFPOSMODE`، تطلب الاستمرارية أولًا، وعند الفشل تُلغي الاستمرارية وتعيد المحاولة؛ عند تجاوز التقريب لـ`i64::MAX` تُحفَظ الفاصل الأصلية وتُسلَّم لفحص النطاق، والطلبات خارج النطاق أصلًا تُرجع إدخالًا غير صالح، دون التفاف.
- الموصِّفات المفتوحة عبر `F_NOCACHE` لا تمر عبر التخزين المؤقَّت الموحَّد، على أن تكون مخازن القراءة والكتابة وفواصل الملفات على حدود `io_align`؛ جانب المخزن تضمنه `hio_buf::AlignedBuf`، و`file_advise` يبدّل القراءة المسبقة التسلسلية عبر `F_RDAHEAD`، و`Advise::DontNeed` يُرجع مباشرةً.

### التجميع المتقاطع غير macOS

في الأهداف غير macOS لا تُجمَّع وحدات المحرك والشبكة والملفات، ولا توجد وحدة `platform`، والحزمة تحتفظ فقط بجذر فارغ. بذلك يمكن للأطرقة العليا إكمال الترجمة والفحص متعدد المنصات على بيئات Linux وWindows وما شابه.
