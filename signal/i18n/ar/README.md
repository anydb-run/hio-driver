# hio_signal

مكتبة hio لمراقبة إشارات العمليات متعددة المنصات وإعادة التحميل الساخن والإيقاف المنظم.

توفّر أنظمة التشغيل المختلفة في الطبقة السفلية عقدًا موحّدًا للإشارات عبر `hio_trait::SignalDriver`. وبناءً على ذلك، تحجب `hio_signal` اختلافات المنصّات وتوفّر تدفّقات إشارات متعدّدة ومستدامة، وانتظارًا غير متزامن لمرة واحدة، وتدفّق تحكم موحّد بالخدمات عبر `Control`، وعلامات إعادة تحميل وإيقاف خالية من الأقفال عبر الخيوط، بالإضافة إلى مراقبات استدعاءات متزامنة ومحسّنة.

إعادة التحميل والتوقف عند مستوى العقد هما مجموعتا إشارتين متنافيتان: يستخدم Unix إشارة `SIGHUP` لإعادة التحميل، وينتقل Windows إلى الوضع غير النشط عند حدث إغلاق وحدة التحكم. لذا لن يخطئ خادم الخلفية في اعتبار نافذة الإغلاق إعادة تحميل فورية، ولن يخطئ في اعتبار الإيقاف المؤقت توقفًا.

استدعاء `watch_with` أو `ShutdownFlag::watch` أو `ReloadFlag::watch` يُكمل تسجيل مُعالج إشارات نظام التشغيل مزامنة قبل الإرجاع. حتى إذا وصلت إشارة مباشرة بعد الإرجاع، فإن الخلفية تُسقطها في طابور المقبض ولن تضيع خلال نافذة الانتظار قبل أول جدولة للمهمة غير المتزامنة.

## تقييم الأداء

${ ./bench.md }

## الميزات الأساسية

- تجميع شرطي عديم المنصّة: يُكتب الكود بشكل موحّد استنادًا إلى `SignalDriver` و`SignalSet`، ولا يتحكّم سوى خاصية `chan` (المعطّلة افتراضيًا) في جسر القنوات `hio_chan`.
- انتظار مستمر دون فقدان إشارة: تحجز `Signal` الإشارات المُشترَك بها باستمرار طوال دورة حياتها، والحدث الوارد بين استدعَيتي `recv` يُرجَع فورًا في الانتظار التالي.
- تدفق تحكم موحّد: يستقبل `Control` إشارة إعادة التحميل والتوقف معًا عبر استدعاء `recv` واحد، ويُفسّرها إلى `ControlEvent` حسب نوع الإشارة؛ إذا وقعت الإشارة نفسها في المجموعتين معًا تُعامل كإعادة تحميل.
- استطلاع خالٍ من القفلات عبر الخيوط: تسجّل `ShutdownFlag` حالة ذرّية أحادية البايت لتسجيل ما إذا كان التوقف قد حدث ونوع `SignalKind` المحدد، بينما تستخدم `ReloadFlag` جيلًا أحادي التزايد ليتيح لخيوط متعددة كلٌّ منها حافظ مؤشر مستقل لتفقد إعادة التحميل.
- منع حالات السباق عبر التزامن المحسّن: يبدأ تشغيل المراقبة الخلفية قبل إنشاء المهام؛ وإذا لم يكن الخيط الحالي يشغّل منفّذ `hio_exec`، فسيتمّ تحرير المقبض فورًا وإرجاع `SignalError::NoRuntime`.

## تخطيط الملفات

| الملف                | المحتوى                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | نظرة عامة على مستوى الحزمة وتصدير الرموز العامة.                                                            |
| `src/error.rs`      | تعريف خطأ `SignalError` والتحويلة إلى `io::Error`.                                         |
| `src/signal.rs`     | تدفق الإشارة الدائم `Signal`، الانتظار غير المتزامن لمرة واحدة، وتدفق التحكم الموحّد `Control`.                         |
| `src/flag.rs`       | علم التوقف `ShutdownFlag`، جيل إعادة التحميل `ReloadFlag`، حارس المهمة `SignalWatch`، والمراقبة الاسترجاعية. |
| `src/chan.rs`       | جسر القنوات ضمن خاصية `chan`، حيث يحوّل تسليم الإشارات إلى تدفّق `hio_chan`.                              |
| `examples/watch.rs` | عرض لتشغيل تدفق التحكم الموحّد، استطلاع جيل إعادة التحميل، وعلم التوقف على خلفية محاكاة.                          |

## الاستخدام والواجهة

```rust
//! تشغيل تدفق تحكم الخدمة الموحّد على خلفية محاكاة حتمية: توزيع أحداث إعادة التحميل والتوقف عبر مقبض [`Control`] واحد،
//! تتبع جيل إعادة التحميل عبر الخيوط باستخدام [`ReloadFlag`]، وتسجيل إشارة التوقف باستخدام [`ShutdownFlag`].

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

/// حدّ مهلة انتظار خيط الاستطلاع لإشارة إعادة التحميل.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // كلا العلمين حالة ذرّية مشتركة، ويمكن لخيوط العمل استخدام مؤشرات مستقلة لاستطلاع جيل إعادة التحميل، بينما يستمر المنفّذ في الاحتفاظ
  // بمقبض المراقبة؛ اقرأ الجيل الأولي قبل بدء الخيط لتفادي تفويت أول إعادة تحميل إذا تأخر بدء الخيط.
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

  // مقبض تحكم واحد يعالج كلا النوعَين من الإشارات: عند استلام إعادة التحميل يواصل التشغيل، وعند استلام التوقف ينتهي.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // يُستكمل تسجيل الإشارات مزامنة قبل أول `await`، والإشارات الواردة مباشرة بعد الإرجاع تُصفَّ في الخلفية دون أن تضيع.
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

  // حقن الإشارات واحدًا تلو الآخر وتشغيل المنفّذ بين الحقنَين لضمان رصد كل تسليم على حدة.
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

يعمل العرض على خلفية محاكاة حتمية، والشكل المتوقع للمخرج هو `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` هو الجيل الذي رصده خيط الاستطلاع؛ قد يستغرق وقتًا أطول لرؤية ثاني إعادة تحميل، لذا قد يكون `Some(1)` أو `Some(2)`.

## الواجهة

### تدفق الإشارة الدائم

يوفر `Signal<D>` الدوال `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` و`close`.

- يتحقق `open` بصرامة من أن المجموعة غير فارغة وأن كل الإشارات مدعومة من الخلفية الحالية، وإلا يعيد `SignalError::EmptySet` أو `SignalError::Unsupported` حسب الحالة.
- يأخذ `open_supported` التقاطع بين المجموعة المطلوبة وقدرة الخلفية، ويعيد `SignalError::Unsupported` إذا كان التقاطع فارغًا؛ `shutdown` يقابل `SignalSet::TERM`، `shutdown_all` يقابل `SignalSet::SHUTDOWN`، و`reload` يقابل `SignalSet::RELOAD`.

### انتظار غير متزامن لمرة واحدة

تسلّح `ctrl_c` و`wait` و`wait_any` و`shutdown` و`shutdown_all` و`reload` المقبض خلال `await` واحد وتُطلقه عند الإرجاع أو الإلغاء. يتحقق `wait_any` بصرامة من المجموعة المدخلة، بينما تُصفّي الدوال السهلة الأخرى تلقائيًا إلى الجزء المدعوم من المنصة الحالية.

### تدفق تحكم الخدمة الموحّد

يدمج `Control<D>` مجموعة إعادة تحميل ومجموعة توقف في مقبض مراقبة واحد.

- يستخدم `open` التركيبة الافتراضية: `SignalSet::SHUTDOWN` للتوقف و`SignalSet::RELOAD` لإعادة التحميل.
- يقبل `with_set` مجموعتين مخصصتين؛ يعيد `SignalError::EmptySet` إذا كان الاتحاد فارغًا، ويعيد `SignalError::Unsupported` إذا لم تدعم الخلفية أيًّا منهما.
- يعيد `set` المجموعة الفعلية المسلّحة.
- ينتظر `recv` الحدث التالي ويعيد `ControlEvent::Reload` أو `ControlEvent::Shutdown(SignalKind)`. عند تقاطع المجموعتين تُعامل الإشارة كـ`Reload`، لذا يجب إبقاء المجموعات المخصصة غير متقاطعة، وإلا تُنزل إشارة التوقف إلى إعادة تحميل.
- تأخذ `recv` مرجعًا متغيّرًا `&mut self`، لذا لا يمكن لمقبض واحد إطلاق عمليّتي `await` في الوقت نفسه، ويضمن نظام الأنواع أن يسجّل المحرّك منبّهًا واحدًا فقط وفقًا للعقد.
- يُطلق `close` مقبض المراقبة.

### أعلام التوقف وإعادة التحميل عبر الخيوط

توفّر `ShutdownFlag` الدوالّ `new` و`hit` و`kind` و`set` و`set_kind` و`reset`، بالإضافة إلى `watch` و`watch_shutdown` و`watch_shutdown_all` المرتبطة بالمنفّذ الحالي.

`ReloadFlag` عدّاد أجيال أحادي التزايد، يوفر `new` و`epoch` و`trigger` و`changed` و`watch` و`watch_set`. تحدّث `changed(&mut seen)` المؤشر وتعيد `true` عندما يتقدّم الجيل؛ الخيوط المتعددة التي تحمل مؤشرات مستقلة يمكنها رصد نفس إعادة التحميل بشكل مستقل، وإعادة التحميل المتعددة الواردة بين استطلاعَين تُدمج في رصد واحد، لكن قيمة الجيل لا تضيع.

تُرجع `watch_with` و`watch_shutdown_with` و`watch_shutdown_all_with` و`watch_reload_with` و`watch_control_with` كائن `SignalWatch`. وتعمل `watch_control_with` عبر استدعاءات `ControlEvent`، بما يعادل فتح `Control` بشكل متزامن ثمّ تمرير كل حدث على حدة. وعند تفكيك `SignalWatch`، يُفصل عنه المهمة مع بقاء المراقبة فعّالة؛ كما يمكن استدعاء `cancel` أو `abort` أو `is_finished` لإلغاء المراقبة استباقيًا والاستعلام عن حالتها.

### جسر القنوات

بعد تمكين خاصية `chan`، يمكن إعادة توجيه الإشارات إلى تدفّق `hio_chan` غير متزامن.

- تفتح `watch_to_chan` مجموعة الإشارات وتكتب كل `SignalKind` في `MAsyncTx` الذي يقدّمه المستدعي.
- تُرجع `watch_chan` كائن `SignalKindChan`، أي `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- تُرجع `watch_control_chan` كائن `ControlChan`، أي `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- تُرجع `watch_shutdown_close` و`watch_shutdown_all_close` في الوقت نفسه مقبض المراقبة ومقبض إغلاق القناة، وذلك لإخطار الطبقة التابعة عند الإيقاف؛ ويتمّ بثّ إشارة الإغلاق عند أوّل تسليم، أو عند حدوث خطأ في الطبقة الخلفية، أو عند إلغاء المراقبة أو إيقافها.

بعد أن يحرّر جميع المستلمين مواردهم أو يستدعوا `SignalWatch::cancel`/`abort`، تنتهي مهمة إعادة التوجيه عند عمليّة التسليم التالية.

### الأخطاء

تميّن `SignalError` أربع فئات من الحالات: `Io` التي تعيد توجيه أخطاء النظام السفليّة بشكل شفاف، و`EmptySet` التي تشير إلى مجموعة إشارات فارغة، و`Unsupported` التي تشير إلى أنّ الطبقة الخلفية لا تدعم الإشارة المطلوبة، و`NoRuntime` التي تشير إلى أنّ الخيط الحالي لم يدخل سياق تنفيذ `hio_exec`؛ كما تنفّذ `From<SignalError> for io::Error`.

## تفاصيل تقييم الأداء

${ ./bench/detail.md }
