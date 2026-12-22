# hio_linux

خادم Linux لبيئة تشغيل hio، يوفِّر حلقة أحداث `io_uring` بنمط الاكتمال وحلقة أحداث `epoll` بنمط الجاهزية معًا، مقدِّمًا لِحلقات التنفيذ أحادية النواة: استكشاف البنية، استيقاظًا عبر الخيوط، فتحات ملفات ثابتة، TCP، TLS في النظام، معالجة دفعات وتجميع تقطيع UDP، واسات مجال Unix، ومبادئ ملفات غير متزامنة.

تختار حزمة النشر الواحد الخادم تلقائيًّا حسب بيئة التشغيل: الأنظمة الأحدث تستخدم `io_uring`، بينما تعود الأنظمة الأقدم أو الحاويات المقيدة إلى `epoll`. تشارك حلقتا الأحداث نفس مجموعة الأنواع العامة، `LinuxDriver` وكل المقابض عدّات مرمية على مستوى الخادم وقت الترجمة، فلا تحتاج طبقة البروتوكول إلى معرفة بالتنفيذ الفعلي.

تبقى طلبات النظام بنمط الاكتمال حائزةً على حالة المخزن والمعرِّفات حتى عودتها، بينما لا تنتمي خيوط النظام العادية إلى أي حلقة. تُثبِّت `hio_linux` أمثلة الحلقات والفتحات الجارية وجمع المخازن على نواة عاملة واحدة، وتشارك عبر الخيوط مقبض الاستيقاظ `LinuxWake` فقط؛ يعطي الاستيقاظ الأولوية لعلامة اليقظة الذرّية المشتركة، وتستطيع نوى التشغيل في نفس العملية استثمار أحداث الاكتمال مباشرة عبر حلقة الرسائل.

## المزايا الأساسية

- تكيّف تلقائي بين خادمين: يميّز `LinuxBackend` بين الوضع التلقائي والإجبار على `io_uring` والإجبار على `epoll`؛ يخزِّن الوضع التلقائي نتيجة الاستكشاف في مخزن مؤقت ثلاثي الحالة على مستوى العملية (غير معروف، متاح، غير متاح). عند عدم المعرفة يتحقق من `io_uring_disabled` ثم ينشئ حلقة فعلية، يَسجِّل النجاح متاحًا والرفض قدرائيًّا غير متاح؛ عند التوفر ينشئ الحلقة مباشرة، وإن عُبِّئت وقت التشغيل يُغيَّر السجل إلى غير متاح؛ عند عدم التوفر يهبط مباشرة إلى `epoll`. عجز الموارد اللحظي لا يُسبِّب سوى الهبوط دون تعديل المخزن المؤقت.
- عند الفشل يهبط فورًا: إذا أرجعت `io_uring_setup` قيمة `ENOSYS` أو `EPERM` أو `EACCES` أو `EINVAL` تُسجَّل غير متاحة دائمًا ويُتحوَّل إلى `epoll`؛ لا تستكشف الأنظمة التي `io_uring_disabled=2`. الأخطاء الأخرى غير العجز اللحظي تُمرَّر كما هي دون تخزين مؤقت.
- المقابض بين الخادمتين تُبلِّغ خطأً فوريًّا: تسليم واسات أو ملفات من حلقة `epoll` إلى مُشغِّل `io_uring` يُرجِع `InvalidInput`، ولا تُلمَس معرِّفات لا تنتمي إلى تلك الحلقة.
- واجهة نواة بلا غلاف: تُرتَّب عناصر طابور التسليم وعناصر طابور الإكمال ورأس الحلقة المشتركة على مستوى بايت وفق ABI النواة، مع تحقق عبر ادعاءات الحجم والإزاحة وقت التجميع، دون المرور بمكتبة غلاف ثالثة.
- تفاوض تدريجي على الميزات: عند تهيئة الحلقة، تُستَخدَم علامات `EINVAL` تراجعًا حسب مستوى دعم إصدار النواة؛ يُستَكشف كودُ العمليات وتُسجَّل مُعرِّفاتُ الحلقة بأقصى قدر ممكن، مع التراجع إلى المسار العام عند النقصان.
- استيقاظ هجين عبر النوى: تحفظ `LinuxWake` راية الاستيقاظ و`eventfd` ومعرّف الحلقة الهدف؛ عندما لا تكون النواة الهدف في سبات، لا تُستدعى أي مكالمة نظام. يُفضَّل عبر نوى العمل التسليم بدون مقبض عبر `IORING_OP_MSG_RING`، مع تراجع الخيوط العادية إلى `eventfd`.
- إلغاء غير متزامن واستعادة العُزَلاء: عند إهمال حالة قيد التنفيذ، تنقل `OpFuture` ملكية الحاجز إلى سياق الحقل وتُرتِّب الإلغاء غير المتزامن، ثم تُطلِق منطقة الحجز بعد عودة النواة المتأخرة: خلية مستعارة من حلقة الحواجز أو مُعرِّف استقبال جديد.
- استدعاء وانتظار وحيد: يدخل الاستطلاع للاستيقاظ والعمليات المرحّلة معًا إلى النواة عبر استدعاء واحد لـ `submit_and_wait(1, ...)`، فلا تعود جولة الانتظار تكلّف استدعاءَ نظامٍ إضافيًا.
- إعادة استخدام المخازن المؤقتة: تشارك عمليات فتح المسارات القصيرة والتجميع المتناثر/المجتمّع الصغير مخزن `ScratchPool` داخل السائق، وتُعاد استخدام مخازن المسارات وجداول `iovec` بين الجولات، مع استرجاع مُقيَّد حسب حد الاحتفاظ عند الخمول.
- بحث وحيد عن الخانة: يستخدم حدث الاكتمال استدعاءً واحدًا لـ `get_checked_mut` للتحقق من الجيل واكتساب الخانة معًا، وتُستبعد عمليات الاكتمال المُحرَّرة أو منتهية الصلاحية مباشرةً دون إعادة استعلام الجدول.
- تدمير متزامن: تشارك `LinuxFile` و `LinuxSock` نواة واحدة من `Rc<OwnedFd>`، حيث تحمل كل عملية جارية نسخةً مُكرَّرةً؛ يحرّر `Drop` بأمان عبر `file_drop` / `sock_drop` الافتراضيَين في خيط الاستدعاء دون طابور مهام.
- استرجاع خمول مشروط: يُشعَر `has_dirty_reclaim` بالصواب فقط عند ظهور صفحات قابلة للاسترجاع في الطبقة، أو تسجيل خطاف استرجاع، أو تجاوز المخزن المرحّل حدّ الاحتفاظ؛ فيمكن لحلقة الخمول أن تنتظر بلا حدودٍ دون دوران خامل.
- مقاطع ميزات متعامدة: `uring`، `poll`، و`net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` يتحكَّم في ترجمتها كلٌّ على حدة؛ تُترجَم أهداف غير Linux كحزمة فارغة، مما يضمن إكمال المناطق العليا فحصها عبر المنصات.
- استكشاف الأجهزة والبيئة: تقرأ عملية استكشاف الطوبولوجيا المشتركة قيمة `cpu_capacity` لكل وحدة معالجة مركزية مسموح بها ضمن مرور واحد، وتُرجِع اللقطة التصنيف النهائي لطبقتي الأداء/الكفاءة (Perf/Eff) مباشرةً (قائمة `/sys/devices/cpu_atom/cpus` والقيم القصوى لـ `cpu_capacity`؛ فإن غابت المعلومات جميعًا، اعتُبر Perf افتراضًا)؛ يتتبّع مُوجِّه `tune` سلسلة أصول cgroup v2 للعملية الحالية من خلال `cpu.max` (أو `cpu.cfs_quota_us` تحت تثبيت v1 لـ `cpu,cpuacct`) لتحديد حصة المعالجة المركزية، ويحدّد وضع استهلاك الطاقة المنخفض من مستويات منصة ACPI أو حالة البطارية؛ يُجمَّع `ProfileEnv` بواسطة منشئ التشغيل الخاص بـ `hio`، ولا يحمل سوى حجم الصفحة الأساسي والإعدادات المسبقة، بينما تُحوَّل الحصة ووضع استهلاك الطاقة المنخفض ولقطة الطوبولوجيا عند اشتقاق `HardwareProfile`. تُرجِع `probe_eff_cpu_li` قائمة الأنوية الموفّرة للطاقة ضمن نفس عملية الاستكشاف، وتُقيّد `confine_eff_cpu` عمال الحظر ضمن تلك المجموعة، وتضبط `bind_local_numa` سياسة `MPOL_PREFERRED` على عقدة NUMA الخاصة بأول نواة مسموح بها؛ أما المستدعي الحافظ على الطوبولوجيا فيلجأ إلى `bind_local_numa_node` لتحديد العقدة مباشرةً؛ وعند عدم دعم ذلك من النواة أو نقص الصلاحيات أو تجاوز حدود العقدة، تُرجِع `false` دون الإبلاغ عن فشل.
- مبادئ Linux مشتركة: البنية، الساعة، محرك الإشارات، مسح المجلدات الدفعاتي، اشتقاق العمليات، الذاكرة المشتركة، مراقبة الملفات، وTLS في النظام تُنفَّذ مركزيًّا في [hio_linux_sys](https://docs.rs/hio_linux_sys)؛ هذا الـ crate يقوم فقط بربط العقود وإعادة التصدير.

## بوابات الميزات

- الميزات الافتراضية (`uring`، `poll`): يمكن اختيار أيٍّ من الخلفيتين
- `uring` (مع تفعيل `hio_uring` كذلك): عجلة الإكمال الخاصة بـ `io_uring` وثوابت رموز العمليات الخام للعجلة في `hio_uring`
- `poll` (مع تفعيل `hio_epoll` كذلك): عجلة الاستعداد الخاصة بـ `epoll`
- `net` (مع تفعيل `hio_posix/net` وميزة `net` في الخلفيتين كذلك): `UnboundSock` و`LinuxSock` و`LinuxBufPool` و`LinuxManagedBuf` و`LinuxManagedBufRaw` المشتركة بين الخلفيتين؛ وجدول فتحات الملفات الثابتة الخاص بـ `io_uring`
- `tcp` (مع تفعيل `net` و`hio_posix/tcp` وميزة `tcp` في الخلفيتين كذلك): `TcpDriver`؛ وإدارة حلقة التخزين المؤقّت لاستقبال الحزم في `io_uring` (شاملًا إعادة ملء `ENOBUFS`) و`SEND_ZC`، ونموذج الاستعداد في `epoll` للإرسال والاستقبال
- `ktls` (مع تفعيل `hio_linux_sys/ktls` كذلك): تثبيت مفاتيح `SOL_TLS` / `TCP_ULP`؛ وعند تفعيل `tcp` معًا، تنفّذ `LinuxSock` واجهة `AsKtlsFd`، وبعد تفعيل هذه الميزة تُبلِغ `ktls_supported` عن نتائج الاستكشاف، وتُثبّت `install_ktls` مفاتيح الإرسال والاستقبال عبر `install_ktls_stream`
- `udp` (مع تفعيل `net` و`hio_posix/udp` وميزة `udp` في الخلفيتين كذلك): `UdpDriver` والإرسال والاستقبال الدفعي و`set_ttl` / `dont_frag_ok` ومسار الاندفاع السريع غير المتزامن؛ كما توفر `io_uring` تجميع التجزئة عبر GSO/GRO
- `uds` (مع تفعيل `net` و`hio_posix/uds` وميزة `uds` في الخلفيتين كذلك): تنفيذ `UdsDriver` وإنشاء الاتصالات وإرسالها واستقبالها بشكل غير متزامن لمسارات `AF_UNIX` والمقابس المجردة
- `fs` (مع تفعيل `hio_posix/fs` و`hio_linux_sys/fs` وميزة `fs` في الخلفيتين كذلك): `LinuxFile` والقراءة والكتابة الموضعية عبر `FsDriver` و`O_DIRECT` و`fsync`/`fdatasync` والتخصيص المسبق وإدارة الدلائل
- `signal` (مع تفعيل `hio_posix/signal` و`hio_linux_sys/signal` وميزة `signal` في الخلفيتين كذلك): `SignalDriver` و`LinuxSignal`؛ ويتشارك الخلفيتان معالج `sigaction` وفتحات واصفات التنبيه
- `shm` (مع تفعيل `hio_linux_sys/shm` وميزة `shm` في الخلفيتين كذلك): `ShmDriver` و`LinuxShm`
- `proc` (مع تفعيل `hio_linux_sys/proc` وميزة `proc` في الخلفيتين كذلك): `ProcSpawnDriver` و`proc_spawn` و`proc_kill`
- `tty` (مع تفعيل `hio_posix/tty` وميزة `tty` في الخلفيتين كذلك): `TtyDriver` و`PosixRawGuard`
- `watch` (مع تفعيل `hio_linux_sys/watch` وميزة `watch` في الخلفيتين كذلك): `WatchDriver` ومراقبة الدلائل وانتظار انتهاء العمليات وانتظار واصفات الإدخال/الإخراج الخام و`LinuxMountWatch` / `LinuxMountWatchHandle`

مطلوب تفعيل `uring` أو `poll` على الأقل، وإلا فشل ترميز هدف Linux. عند تفعيل `fs` و`tcp` معًا، يُنفِّذ `LinuxDriver` سمة `SendFileDriver` إضافيًّا: `io_uring` يستخدم `splice` عبر مجموعة أنابيب، و`epoll` يستخدم `sendfile`.

## تخطيط الملفات

يحتفظ هذا الـ crate بطبقة اختيار الخادم والمقابض المنقولة فقط؛ يقع تنفيذ حلقتي الأحداث في الـ crate الخاص بكل خادم.

- `src/lib.rs`: تنظيم الوحدات، بوابات الميزات، والتصديرات العامة على مستوى جذر crate.
- `src/tune.rs`：أنواع نوى P/E وقائمة نوى الكفاءة، حصة المعالج عبر cgroup، وضع توفير الطاقة، واستكشاف الربط المحلي لـ NUMA.
- `src/select/mod.rs`: اختيار `LinuxBackend` والاستكشاف لمرة واحدة وإعادة توجيه عقود `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ومختلف تعدادات المقابض؛ وتُنشئ الماكرو التصريحية مثل `forward!` و`forward_pair!` و`forward_async_triple!` تطبيقات إعادة التوجيه وفق المتغيرات.
- `src/select/cache.rs`: ذاكرة تخزين مؤقت ثلاثية الحالة لتوافر `io_uring` على مستوى العملية (غير معروف، متاح، غير متاح)، وتتشارك جميع أنوية العمل في نتيجة الاستكشاف ذاتها.
- `src/select/fut.rs`: توجيه مباشر للـ future حسب الخلفية دون تغليفه بطبقة كوروتين إضافية، مما يُغني عن جولة استطلاع زائدة وآلة حالات مكررة.
- `src/select/net.rs`: `UnboundSock` و`LinuxSock` و`LinuxBufPool` و`LinuxManagedBuf` / `LinuxManagedBufRaw` المشتركة بين الخلفيتين، بالإضافة إلى تثبيت مفتاح `AsKtlsFd` الخاص بـ `LinuxSock`.
- `src/select/tcp.rs`، `udp.rs`، `uds.rs`، `fs.rs`، `ext.rs`، `mount.rs`：تحويل اتفاقيات كل مشغِّل حسب الخادم الحالي إلى `io_uring` أو `epoll`.
- تُنفَّذ الطوبولوجيا والساعة ومحرك الإشارات والمسح الدفعي للدلائل وتوليد العمليات والذاكرة المشتركة ومراقبة الملفات وTLS في النواة بواسطة `hio_linux_sys`، ولا يعيد جذر الـ crate تصدير سوى واجهات `LinuxTopo` و`LinuxClock` و`mono_now_ns` و`LinuxSignal` و`LinuxShm` و`LinuxDirWatch` و`LinuxMountWatch` و`LinuxMountWatchHandle` وkTLS。
- تنفيذ `io_uring` بنمط الاكتمال (ABI النظام، الحلقة، الإلغاء، الاستيقاظ، الواسات، حلقة التخزين، ومبادئ الملفات) يقع في [hio_uring](https://docs.rs/hio_uring).
- تنفيذ `epoll` بنمط الجاهزية يقع في [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: عرض الاستيقاظ عبر الخيوط، العمليات الفارغة غير المتزامنة، وإرجاع حواجز المهلة الزمنية.

## الاستخدام والواجهات

المثال الكامل القابل للتشغيل أدناه يقابل `examples/wake_cancel.rs`:

```rust
//! استيقاظ مختلط، عمليات فارغة غير متزامنة، وإرجاع مخزن مؤقَّت بمهلة على حلقة أحداث Linux واحدة.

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

  /// حلقة io_uring。
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// عرض تشغيلي.
  pub fn run() -> io::Result<()> {
    // العمليات الفارغة الخام وفتحات المهلة موجودة فقط في الخادم بنمط الاكتمال.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // خيوط النظام العادية لا تحمل حلقة، لذا يمكنها فقط زيادة عداد الأحداث.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // تُنجز العمليات الفارغة غير المتزامنة عبر نفس الحلقة.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // تُبقي المهلة المخزن نشطًا، وتُرجعه كما هو عند الانتهاء.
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

### اختيار الخادم

- يكتشف `LinuxBackend::Auto` تلقائيًّا افتراضيًا: تُعطى الأولوية لمتغير البيئة `HIO_LINUX_BACKEND`، ثم يقرأ `/proc/sys/kernel/io_uring_disabled`، وأخيرًا يتحقق باستدعاء `io_uring_setup` حقيقي واحد؛ الحلقة التي أُنشئت بنجاح تُستخدَم مباشرةً دون إنشاء حلقة استكشاف إضافية.
- يقبل `HIO_LINUX_BACKEND` القيم `auto`، `uring`، `io_uring`، `epoll`، و`poll`، والقيم الأخرى تُرجِع `InvalidInput`.
- يفرض `LinuxDriver::with_backend` خادمًا صراحةً؛ إذا طُلب خادم لم يُدرَج في البناء تُرجِع `Unsupported`.
- تُرجِع `LinuxDriver::backend` القيمة الفعلية المستخدمة: `IoUring` أو `Epoll`.
- تُكافئ `LinuxPlatform::new_driver` عن `LinuxDriver::new`، وتستخدم وضع الاكتشاف التلقائي.

### السائق الأساسي والاستيقاظ عبر النوى

- ينفّذ `LinuxPlatform` الواجهة `Platform`، وينشئ عبر `new_driver` كائن `Rc<LinuxDriver>` مرتبطًا بالخييط الحالي مع `LinuxWake` قابل للتسليم بين الخيوط.
- ينفّذ `LinuxDriver` واجهة `IoDriver` (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، ويوفّر `cfg` و`live_slot_cnt` و`as_uring` و`as_epoll`。 أما طرق الإنجاز وطرق مراقبة الحلقة (`nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res`، `setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) فتخصّ الحلقة الملموسة، وتُستدعى بعد الحصول على `UringDriver` عبر `as_uring()`。
- يُنفِّذ `LinuxWake` سمة `RemoteWake`؛ تُستخدَم `wake` من الخيوط العادية، وتُعطي `wake_from_core` الأولوية للاستثمار المباشر عبر حلقة الرسائل عندما يملك الخيط الداعي المُشغِّل وطرفا الاتصال كلاهما `io_uring`، وإلا تعود إلى `eventfd`.

### اكتشاف البنية والساعة

- ينفّذ `LinuxTopo` الواجهة `Topology`، ويقرأ معالجات النظام وعقد NUMA ومجموعات الخيوط الفائضة وحدود cpuset/cgroup، مع توفير ربط تفضيلي للنوى.
- ينفّذ `LinuxClock` الواجهة `Clock`؛ تُرجِع `mono_now_ns` طابع وقت أحادي الاتجاه بالنانو ثانية.
- تُبيِّن `platform::IS_NATIVE` ما إذا كان التجميع الحالي موجّهًا لمنصة لينوكس.

### المقابس العامة وجدول الملفات الثابتة

يتطلب تفعيل ميزة `net`.

- يغلف `UnboundSock` معرِّف الواسة الأساسية غير المرتبطة بعد بحلقة أحداث محددة (يُنفِّذ `AsRawFd` و`AsFd`، وتُستخدَم `domain` / `sock_type` لاستعراض عائلة البروتوكول والنوع)، ويمكن نقلها إلى النواة المستهدفة عبر `sock_adopt`.
- يتكوَّن `LinuxSock` من متغيِّر `io_uring` أو `epoll`، ويوفِّر `raw_fd`، `domain`، `sock_type`، و`detach_fd`؛ متغيِّر `io_uring` يملك أيضًا فهرس فتحة الملف الثابت `fixed_idx`، وعند تفكيك الملكية تُسجَّل الفتحة تلقائيًّا ويُغلق المعرِّف.
- توفّر `LinuxBufPool` و`LinuxManagedBuf` و`LinuxManagedBufRaw` مخازن استقبال مؤقتة تُدار كساحات صفحات، وتتيح مراقبة `buf_cap` و`buf_len` و`live_buf_cnt` و`live_arena_cnt` و`mapped_byte_cnt`، ويمكنها حجز كتلة مباشرة عبر `alloc` (مع إرجاع `IoResult`)؛ وعند تفعيل `tcp` أيضًا، يضمّ متغيّر `io_uring` إضافيًا `pbuf_active` و`pbuf_inc` و`enobuf_cnt`، وتُرجع المراقبات الثلاث `None` على مخازن `epoll` (لأن الواجهات الخلفية القائمة على الجاهزية لا تملك provided buffer ring)، بينما تُرجع مخازن الإنجاز قيمًا محددة دائمًا؛ ويحجز متغيّر `epoll` حسب الطلب عبر إشارات البايت من النواة。
- يُنفِّذ كلٌّ من الخادمتين في `LinuxDriver` سمة `NetDriver` (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، و`sock_drop` الافتراضي)؛ مراقبة جدول الملفات الثابت (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`) تُرجِع صفرًا في `epoll`.

### نقل TCP وتشفير النواة

- عند تفعيل ميزة `tcp`، ينفّذ `LinuxDriver` الواجهة `TcpDriver`، بما في ذلك `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with` (يدعم إنشاء اتصال TFO)، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec`، و`tcp_shutdown`.
- عند تفعيل `tcp` و`ktls` معًا، تُصدَّر الثوابت `install_ktls_key` و`SOL_TLS` و`TCP_ULP` و`TLS_TX`/`TLS_RX` و`TLS_1_2_VERSION`/`TLS_1_3_VERSION` و`TLS_CIPHER_*` وسلسلة هياكل `TlsCryptoInfo`。 ويُبلِّغ تنفيذ `AsKtlsFd` في `LinuxSock` عبر `ktls_supported` عن النتيجة المخزّنة مؤقتًا لـ `probe_kernel_tls`، بينما تحقن `install_ktls` مفاتيح الإرسال والاستقبال بعد أن يرفض `install_ktls_stream` المقابض غير التدفقية。

### المعالجة الدفعية لـ UDP وتجميع التقسيمات

يتطلب تفعيل ميزة `udp`.

- ينفّذ `LinuxDriver` واجهة `UdpDriver`، وتشمل الإعداد المتزامن (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`)، والإرسال والاستقبال غير المتزامن للحزم الفردية والدفعية (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، والمسارات السريعة غير الحاجزة (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`)。
- يُحدَّد الحد الأقصى للدفعة الواحدة بسعة الدفعة، ويقتصر الحد الأقصى لحمولة الحزمة الواحدة في GSO حسب عائلة البروتوكول على 65507 بايت لـ IPv4 / 65487 بايت لـ IPv6 الأصلي (تُرجع 1 عند فشل مسبار `gso_max_seg` أو بعد التخفيض)؛ وعندما لا تدعم النواة `UDP_SEGMENT` أو تُبلّغ عن تجاوز الحد، يتم التقسيم تلقائيًا أو التبديل إلى مسار `sendmmsg` للإرسال。

### مقابس Domain الخاصة بنظام Unix

يتطلب تفعيل ميزة `uds`.

- ينفّذ `LinuxDriver` الواجهة `UdsDriver`، وتوفّر `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send`، و`uds_shutdown`، مع دعم مقابس المسارات ومساحة الأسماء التجريدية.

### عمليات الملفات والإرسال بدون نسخ

- عند تفعيل ميزة `fs`، يُصدَّر `LinuxFile` (`raw_fd` و`AsRawFd`)، ويُنفِّذ `LinuxDriver` سمة `FsDriver` مع `Cap::direct_io` حقيقيًا، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (في `io_uring` يتبع `SyncMode::Data` و`SyncMode::Barrier` مسار `IORING_FSYNC_DATASYNC`، وفي `epoll` يُقابلهما `fdatasync`، بينما `SyncMode::Full` يتبع `fsync`)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، و`file_drop` الافتراضي، بالإضافة إلى `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- عند تفعيل `fs` و`tcp` معًا، يُنفِّذ `LinuxDriver` سمة `SendFileDriver::send_file_raw`: `io_uring` يُخزِّن أنابيبًا زوجية داخل النواة وينقل مقاطع الملف بشكل غير متزامن إلى واسات التدفق عبر `splice`، بينما `epoll` يستخدم `sendfile(2)` لإتمام نفس الإرسال بدون نسخة.
- يدعم `io_uring` التخزين الثابت: يسجِّل `register_buf_li` قائمة `IoSliceRaw` عبر `IORING_REGISTER_BUFFERS`، وتعمل `file_read_fixed_at` و`file_write_fixed_at` حسب فهرس الفتحة عبر `READ_FIXED` / `WRITE_FIXED`، مما يوفِّر نفقة قفل الصفحات في كل نقل؛ يسجِّل `unregister_buf_li` إلغاء التسجيل، وعند تفكيك المُشغِّل يُنفَّذ الإلغاء تلقائيًّا قبل إغلاق الحلقة.
- `register_buf_li` هي طريقة `unsafe`: يجب أن تظل عناوين وأطوال مناطق التخزين سارية أثناء التسجيل، ولا يجوز تحريرها أو إعادة تخصيصها. لا يحتوي خادم `epoll` على جدول تخزين ثابت، فيُرجِع التسجيل `Unsupported`، والإلغاء عملية فارغة.

### تجميع متقاطع غير لينوكس

لا تُصدَّر أنواع المُشغِّلات والشبكات والملفات على أهداف غير Linux، ويتكوَّن جسم الـ crate من فراغ، مما يضمن أن المناطق العليا يمكنها إكمال الترميز والفحص عبر المنصات في بيئات مثل macOS وWindows.
