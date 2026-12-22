[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

الخلفية الخاصة بويندوز في وقت تشغيل `hio`، موجهة نحو سلسلة أدوات MSVC، مُنفَّذة مباشرةً فوق منفذ الإكمال وميزة `IoRing` في Windows 11، وتوفّر لمخطط التنفيذ أحادي النواة: طوبولوجيا مجموعات المعالجات، الاستيقاظ العابر للخيوط، وTCP وUDP ومقابس Unix domain والعمليات الأساسية للملفات.

لا يميّز منفذ الإكمال في ويندوز بين أنواع الأحداث؛ إذ يحصد انتظار واحد عدة سجلات إكمال في آنٍ واحد. يُنشئ `hio_win` منفذًا خاصًا لكل مخطط بموازاة قدرها 1، ويُدمج التسليم والحصاد والاستيقاظ في خيط واحد؛ وعند تجاوز المعالجات المنطقية 64، تُشفَّر القرابة وفق مجموعة المعالجات. في Windows 11، تُروِي طبقة الملفات أحداث إكمال `IoRing` عبر `NtAssociateWaitCompletionPacket` إلى المنفذ نفسه، بينما تعود النوى القديمة والعمليات غير المدعومة إلى المسار المتداخل (Overlapped).

## أبرز الخصائص

- مجموعات معالجات متعددة: تقرأ `WinTopo` عبر `GetLogicalProcessorInformationEx` أنوية المعالجات وعقد NUMA وقرابة المجموعات، وتُصفّي المعالجات غير المتاحة للعملية باستخدام `GetProcessGroupAffinity`؛ يُشفَّر معرّف المعالج بالصيغة `رقم_المجموعة << 6 | خانة_المجموعة`، وتُستدعى `SetThreadGroupAffinity` عند التثبيت.
- فتحات إكمال بلا إسناد: يشغل كل عمل قيد التنفيذ فتحة واحدة بحجم 64 بايت ومحاذاة إلى سطر الكاش، تغطي أول 32 بايت بنية `OVERLAPPED` بـ64 بتًا، والعنوان الذي يُرجعه النوى هو عنوان الفتحة نفسها؛ مخزّن مؤقت لعناوين الصفحات (4KB) يُرجِع العنوان إلى الفتحة، وتُرمى العناوين الخارجية أو منتهية الصلاحية مباشرةً دون فكّ الإحالة. تحصد نداءة واحدة من `GetQueuedCompletionStatusEx` ما يصل إلى 256 سجلًا.
- استيقاظ بلا نداء نظامي: تُنسّق `WinWake` بين المُرسِل والمخطط المستهدف عبر علم مشترك بثلاث حالات: نشط، مُبلَّغ، خامل؛ عند نشوط الهدف أو وجود إشعار قيد المعالجة يُعدَّل العلم الذرّي فقط، ولا يُرسَل سجل استيقاظ عبر `PostQueuedCompletionStatus` إلّا إذا دخل الهدف حالة الخمول.
- تحلُّل مؤجَّل لإشاراتي الامتداد: تُستفسَر عن `AcceptEx` و`GetAcceptExSockaddrs` و`ConnectEx` و`TransmitFile` و`WSARecvMsg` و`WSASendMsg` مرّة واحدة لكل عائلة عناوين داخل كل مخطط، وتُخزَّن النتائج في ذاكرة مؤقتة، مع تخزين الفشل أيضًا. عند التهيئة، تُستكشف عائلات العناوين عبر `XP1_IFS_HANDLES`، وعند التوفّر تُعيَّن `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` و`FILE_SKIP_SET_EVENT_ON_HANDLE`، فيُستثنى الإكمال المتزامن من إرسال السجلات.
- استقبال مُدار: يستدعي `tcp_recv_managed` أولًا `WSARecv` بحجم صفر بايت للانتظار حتى القابلية للقراءة دون احتلال مخزّن مؤقت؛ ثم يقرأ عدد البايتات المقروءة عبر `FIONREAD`، ويستعير أصنف الأبعاد الأقرب وفق التلميح، ثم يقرأ البيانات دفعة واحدة.
- تجزئة UDP ودمجها: توفّر `UDP_SEND_MSG_SIZE` تجزئة جانب الإرسال (USO)، بحد أقصى 512 مقطعًا لكل نداءة، وسقف حمولة IPv4 هو 65507 بايت وIPv6 هو 65487 بايت؛ يفعّل `UDP_RECV_MAX_COALESCED_SIZE` دمج جانب الاستقبال (URO)، وتُفكَّ `UDP_COALESCED_INFO` وفئة الحركة من مخزّن مؤقّت `WSAMSG` للتحكّم مع تحقّق من الحدود. عند تبنّي المقبس، تُغلق `SIO_UDP_CONNRESET` إبلاغ أخطاء ICMP غير القابلية للوصول.
- مقابس Unix domain: مقابس تدفّقية من `AF_UNIX` متاحة من Windows 10، تُشفَّر المسارات بتشفير UTF-8 وتنتهي بـNUL، وتُرفَض المسارات الفارغة والأسماء التجريدية وNUL الداخلي والمسارات الطويلة جدًا؛ يربط العميل عنوانًا فارغًا من ثلاثة بايتات قبل الاتصال. عند ظهور `WSAEADDRINUSE`، تُحذف فقط ملفات المقابس القديمة التي لا تزال نقاط إعادة تحليل وتُرجِع مخطّط الاتصال `WSAECONNREFUSED`.
- عمليات الملفات والمجلدات الأساسية: تتولّى `IoRing` في Windows 11 القراءة والكتابة الموضعية واللمس، بينما تتبع الكتابة بالإلحاق والعمليات الوصفية والنوى القديمة المسار المتداخل (Overlapped)؛ تُسند النداءات العاّمة (فتح المسارات المنقضية، تغيير الطول، تعداد المجلدات) إلى خيط أحادي يُستشغَل عند الاستخدام الأول اسمه `FsOffload`. تنقل `TransmitFile` مقاطع من ملف إلى مقبس، بحد أقصى 0x7FFF_FFFE بايت لكل نداءة.

## بوابات الميزات

| اسم الميزة  | تفعيل مرتبط | القدرات الجديدة |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ميزة افتراضية فارغة | لا شيء | `WinPlatform`، `WinDriver`، `WinWake`، `WinTopo`، `WinClock`، `mono_now_ns`، `AuxDrain`، `WinError` |
| `net`      | لا شيء | تنفيذ `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، `NetDriver` |
| `tcp`      | `net`    | تنفيذ `TcpDriver`، إنشاء اتصالات عبر `AcceptEx`/`ConnectEx`، إرسال واستقبال متجهي، استقبال مُدار |
| `udp`      | `net`    | تنفيذ `UdpDriver`، إرسال واستقبال جماعي حتى 64 حزمة، USO/URO، ECN |
| `uds`      | `net`    | تنفيذ `UdsDriver`، تشفير مسارات `AF_UNIX` واسترجاع المسارات القديمة |
| `fs`       | لا شيء | `WinFile`، `IoRingSummary`، تنفيذ `FsDriver`، كشف `IoRing` و`FsOffload` |
| `signal`   | لا شيء | `WinSignal`، تنفيذ `SignalDriver`، `simulate_ctrl_event` |

عند تفعيل `fs` و`tcp` معًا، ينفّذ `WinDriver` أيضًا `SendFileDriver`، ويوفّر `send_file_handle` و`send_file_raw` لنقل ملف إلى مقبس عبر `TransmitFile`.

## تخطيط الملفات

- `src/lib.rs`: تنظيم الوحدات، بوابات الميزات، والتصدير العام من جذر crate.
- `src/error.rs`: `WinError` والتحويل إلى `io::Error`.
- `src/iocp.rs`: `WinPlatform`، `WinDriver`، `AuxDrain`، جدول الفتحات، مخزّن المؤقّت لعناوين الصفحات، وحصاد منفذ الإكمال.
- `src/topo.rs`: `WinTopo`، كشف مجموعات المعالجات وNUMA، `WinClock`، `mono_now_ns`.
- `src/wake.rs`: علم الاستيقاظ ثلاثي الحالة والاستيقاظ عبر `PostQueuedCompletionStatus`، تنفيذ `WinWake`.
- `src/ioring.rs`: التحميل الديناميكي لـ`IoRing`، `IoRingBridge`، `IoRingSummary`، وربط حزم الانتظار بالإكمال.
- `src/net.rs`: `UnboundSock`، `WinSock`، `WinBufPool`، `WinManagedBuf`، مخزّن المؤقّت لامتدادات Winsock وتشفير العناوين.
- `src/tcp.rs`: تنفيذ `TcpDriver`، `AcceptEx`/`ConnectEx`، إرسال واستقبال متجهي، استقبال مُدار و`TransmitFile`.
- `src/udp.rs`: تنفيذ `UdpDriver`، إرسال واستقبال جماعي، رسائل تحكّم USO/URO والتراجع حزمة حزمة.
- `src/uds.rs`: تنفيذ `UdsDriver`، تشفير العناوين المحلية واسترجاع المسارات القديمة.
- `src/fs.rs`: `WinFile`، `FsDriver`، `SendFileDriver`، `FsOffload` والعمليات الأساسية للملفات عبر Overlapped.
- `src/signal.rs`: اشتراك أحداث وحدة التحكم و`WinSignal`.
- `examples/wake_cancel.rs`: عرض للاستيقاظ العابر للخيوط، تصريف المساعد، التسليم المؤقّت واسترجاع الخمول.

## الاستخدام والواجهات

المثال الكامل القابل للتشغيل أدناه يقابل `examples/wake_cancel.rs`:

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

### السائق الأساسي والاستيقاظ العابر للخيوط

- ينفّذ `WinPlatform` سمة `Platform`، تُرجِع `probe_topo` نوع `WinTopo`، يُنشئ `new_driver` كائن `Rc<WinDriver>` مرتبطًا بالخيط الحالي و`WinWake` قابل للنقل عبر الخيوط؛ `WinDriver::new` متاح كبديل مكافئ.
- ينفّذ `WinDriver` سمة `IoDriver`: يستدعي `flush_submit` أولًا تصريف المصادر المساعدة وإرسال الإشارات، وعند تفعيل `fs` يُفرّغ أيضًا الطابور الحلقي؛ تنتظر `submit_wait(None)` الإكمال أو الاستيقاظ أو الإشارة، تحدّد `Some(d)` مدّة الانتظار، ومدّة صفر تحصد مرّة واحدة دون حَبس؛ يسترجع `reclaim_idle` صفحات الفتحات الخاملة والأحمال اليتيمة والخطافات الضعيفة منتهية الصلاحية؛ يُوفَّر أيضًا `has_dirty_reclaim` و`raw_poll_handle` و`local_wake`.
- يتضمن `WinDriver` بصفة افتراضية: `cfg` و`iocp_raw` و`register_reclaim` و`wake_event_cnt` و`live_slot_cnt` و`live_page_cnt` و`orphan_cnt` و`register_aux_drain` و`nop` و`nop_with_buf`؛ وعند تفعيل `net` يُوفَّر `wsa_ext_query_cnt`.
- تُرجِع `AuxDrain::drain` عدد البنود المعالجة في هذه الدورة. تُفرّغ `submit_wait` المصادر المسجَّلة مرّة قبل دخول النوى ومرّة بعد العودة، لذا لا تنتظر البنود التي يدفعها خيط المعالجة المؤقّت، بينما تصل بنود الخيوط الأخرى مع الاستيقاظ.
- ينفّذ `WinWake` سمة `RemoteWake`، يمكن استدعاء `wake` من أي خيط. بعد إغلاق المؤشر، يصبح الاستدعاء عملية فارغة؛ عند نشوط الهدف أو وجود إشعار قيد المعالجة يُعدَّل العلم المشترك فقط، ولا يُرسَل سجل استيقاظ إلّا عند خمول الهدف. تحصي `post_cnt` عدد المرّات التي دخلت فيها السجلات فعليًا إلى النوى.

### كشف الطوبولوجيا والساعة

- ينفّذ `WinTopo` سمة `Topology`، يقرأ أنوية المعالجات وعقد NUMA ومجموعات المعالجات، يُصفّيها حسب المجموعات المتاحة للعملية، ويرتّب `allowed_cpu_li` حسب العقدة ثم النواة المادية ثم الرقم. يثبّت `pin_current` الخيط الحالي عبر قرابة المجموعة، وتعيد `pin_verify` قراءة رقم المجموعة والقفز (mask) للتحقّق.
- ينفّذ `WinClock` سمة `Clock`، تقرأ `now_ns` و`mono_now_ns` عدّاد الأداء؛ تُقرأ التردد وتُخزَّن مؤقتًا عند الاستعلام الأول فقط، ويُستخدم وسيط من 128 بتًا في التحويل لتفادي تجاوز النطاق.
- وحدة `platform` موجودة فقط في تجميعات ويندوز، و`IS_NATIVE` دائمًا صحيحة.

### المقابس والمخازن المؤقّتة العامة

تتطلب تفعيل ميزة `net`.

- تغلّف `UnboundSock` وصف (descriptor) لم تُلحق بعد بمخطط، تنفّذ `AsRawSocket` و`AsSocket`، ويمكن الاطلاع على عائلة البروتوكول والنوع عبر `domain` و`sock_type`، كما تنقل بالقيمة عبر الخيوط.
- `WinSock` مقبس تبنّاه مخطط، يوفّر `raw_socket` و`raw_handle` و`domain` و`sock_type` و`skip_iocp_on_success` و`is_bound`، وينفّذ `AsRawSocket`؛ عند تفعيل `tcp` ينفّذ أيضًا `AsKtlsFd`. عند التدمير، يُلغى كل عمل قيد التنفيذ على هذا المؤشر ثم يُغلق الوصف.
- يوفّر `WinBufPool`: `buf_cap` و`buf_len` و`live_block_cnt` و`total_arena_cnt` و`mapped_byte_cnt`؛ يوفّر `WinManagedBuf`: `len` و`cap` و`is_empty` و`class` و`as_slice`، وينفّذ `Deref<[u8]>` و`AsRef<[u8]>`.
- ينفّذ `WinDriver` سمة `NetDriver`، يوفّر `sock_open` و`sock_adopt` و`sock_from_std_tcp` و`sock_from_std_udp` و`buf_pool_new` و`sock_close`. تُفتَح كل المقابس بطريقة متداخلة (Overlapped) وغير مُورَثة وتُعيَّن عدم الانسداد؛ عند التبنّي تُربَط بمنفذ المخطط الحالي وتُطبَّق وفقًا لـ`SockCfg`: إعادة استخدام العنوان و`TCP_NODELAY` ومخازن الإرسال والاستقبال المؤقّتة و`IPV6_V6ONLY`.

### نقل TCP

- بعد تفعيل `tcp`، ينفّذ `WinDriver` سمة `TcpDriver`: `tcp_bind` و`tcp_listen` و`tcp_local_addr` و`tcp_peer_addr` و`tcp_set_nodelay` و`tcp_accept_unbound` و`tcp_connect` و`tcp_connect_with` و`tcp_recv` و`tcp_recv_managed` و`tcp_recv_vec` و`tcp_send` و`tcp_send_zc` و`tcp_send_vec` و`tcp_shutdown`.
- تستقبل `tcp_accept_unbound` عبر `AcceptEx`، يُفتَح الوصف الجديد خارج المنفذ فيُمكن نقله إلى نواة أخرى قبل التبنّي؛ تُنشئ `tcp_connect` و`tcp_connect_with` الاتصال عبر `ConnectEx`، والأخيرة تُرسل الحزمة الأولى مع مصافحة (handshake).
- حدّ الإرسال والاستقبال المتجهي 16 من `WSABUF` مضمّنة، وما يتجاوز ذلك يُنقَل إلى الكومة؛ `tcp_send_zc` مكافئ لـ`tcp_send`، فالإرسال المتداخل لا يُنسخ مخزّن المُستدعي الأصلي.
- ينتظر `tcp_recv_managed` القابلية للقراءة عبر `WSARecv` بحجم صفر، يقرأ `FIONREAD` ثم يستعير أصغر كتلة من المخزّن المؤقّت حسب التلميح؛ إذا أخذ قارئ آخر البيانات، تُرجَع الكتلة ويُعاد الانتظار.
- عند تفعيل `fs` و`tcp` معًا، ينقل `WinDriver::send_file_handle` و`SendFileDriver::send_file_raw` الملف إلى مقسّطات عبر `TransmitFile`، بحد أقصى 0x7FFF_FFFE بايت لكل قسّطة؛ عند انتهاء الملف مبكرًا يُرجَع عدد البايتات المرسلَة.

### معالجة UDP بالجملة والتجزئة

تتطلب تفعيل ميزة `udp`.

- ينفّذ `WinDriver` سمة `UdpDriver`، يتضمن: تهيئة متزامنة (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، إرسال واستقبال غير متزامن لحزمة واحدة وبمجموعات (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، ومسارات سريعة غير حابِسة (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- حدّ المجموعة الواحدة 64 باقترًا (datagram)، والتجزئة حتى 512 مقطعًا. تقرأ `gso_max_seg` من `UDP_SEND_MSG_SIZE` لتحديد ما إذا كان الموفّر يدعم USO، عند الدعم تُرجَع ميزانية الحمولة كاملة، وإلّا تُرجَع 1؛ أخطاء عدم دعم التجزئة أو تجاوز الحد تعود تلقائيًا إلى الإرسال حزمة حزمة.
- تُبدّل `set_gro` دمج الاستقبال عبر `UDP_RECV_MAX_COALESCED_SIZE`؛ يُتجاهل هذا الإعداد لدى الموفّرين غير الداعمين. تُتحقَّق مخازن مؤقّت التحكّم في رسائل الاستقبال بند بند حسب الطول والإزاحة، ويتوقَّف التفكيك عند القِصّ أو التلف.
- تكتب `set_tos_ecn` إلى `IP_TOS` لـIPv4 وإلى `IPV6_TCLASS` لـIPv6؛ يستخرج المستقبل آخر بتّين من فئة الحركة المُرفَقة عبر `IP_RECVTOS` أو `IPV6_RECVTCLASS` كنقطة رمز ECN.
- يُعدّل مقبس الباقتر عند التبنّي بـ`SIO_UDP_CONNRESET = FALSE` لمنع ظهور أخطاء ICMP غير القابلية للوصول كـ`WSAECONNRESET` في الاستقبال اللاحق؛ ويُفعَّل `IP_RECVTOS`، ولـIPv6 يُفعَّل `IPV6_RECVTCLASS` إضافةً إلى `IP_RECVTOS`.

### مقابس Unix domain

تتطلب تفعيل ميزة `uds`.

- ينفّذ `WinDriver` سمة `UdsDriver`، يوفّر `uds_bind` و`uds_listen` و`uds_accept_unbound` و`uds_connect` و`uds_recv` و`uds_send` و`uds_shutdown`.
- يجب أن تكون المسار مسار نظام ملفات قابل للتشفير بـUTF-8؛ تُرفَض المسارات الفارغة والأسماء التجريدية (تبدأ بـNUL) وNUL الداخلي والطول الذي لا يتّسع مع NUL الختامي في `sun_path`.
- تطلب ويندوز أن يكون لمقبس الهدف في `ConnectEx` عنوان محلي مسبقًا، لذا يربط العميل عنوانًا فارغًا من ثلاثة بايتات أولًا؛ تحجز `AcceptEx` عند كل استقبال مخزّنًا كاملًا للعناوين الجانبين مع الهامش المطلوب في التوثيق.
- عند مواجهة `uds_bind` لـ`WSAEADDRINUSE`، تفحص البند: تُحذف وتُعاد فقط ملفات المقابس التي لا تزال نقاط إعادة تحليل وتُرجِع مخطّط الاتصال `WSAECONNREFUSED`؛ يبقى المُصغي النشط والملفات العادية والمجلدات والروابط الرمزية دون تغيير.

### عمليات الملفات والإرسال بدون نسخ

تتطلب تفعيل ميزة `fs`.

- ينفّذ `WinFile` سمتي `AsRawHandle` و`Debug`. يُحفظ المؤشر في `Rc<OwnedHandle>`، يشغل كل عمل قيد التنفيذ نسخة مطابقة خاصة به؛ عند إلغاء المستقبِل (future) والتخلّص من القيمة، يُغلقه آخر حامل له.
- ينفّذ `WinDriver` سمة `FsDriver`: `direct_supported` و`file_open` و`file_read_at` و`file_write_at` و`file_sync` و`file_set_len` و`file_alloc` و`file_advise` و`file_stat` و`file_close`، إضافةً إلى `fs_stat` و`fs_mkdir` و`fs_mkdir_all` و`fs_unlink` و`fs_rmdir` و`fs_rename` و`fs_sync_dir` و`fs_read_dir`.
- تُسلَّم `file_read_at` و`file_write_at` إلى `IoRing` عند التوفّر، بينما تتبع الكتابة بالإلحاق والمؤشرات غير المدعومة المسار المتداخل (Overlapped)؛ تُفضِّل `file_sync` اللمس الحلقي، وعند الفشل تُسند إلى `FsOffload`؛ تُنجَز `file_set_len` و`file_alloc` عبر `SetFileInformationByHandle` باستخدام `FileEndOfFileInfo` و`FileAllocationInfo` على التوالي، والثانية لا تقلّص المساحة المحجوزة بل توسّعها فقط؛ لا تُغيِّر `file_advise` البيانات وتُرجِع النجاح مباشرة.
- تُجبَر `overlapped_read_at` و`overlapped_write_at` على المسار المتداخل عبر منفذ الإكمال، لتثبيت فرع التراجع على نوى تدعم الحلقة للتحقّق. تُراقب `fs_offload_pending_cnt` و`fs_offload_orphan_cnt` المهام غير المنتهية والملغاة غير المحصودة.
- يستشغَل `FsOffload` عند أول نداء ملفات عائق، وينفّذ بخيط أحادي: الفتح والمزامنة وتغيير الطول والإسناد المسبق وعمليات الوصفية والمجلدات؛ تصل المهام عبر قناة، وتعود النتيجة مع استيقاظ واحد إلى المخطط، وعند خروجه تُغلق القناة أولًا ثم يُنتظر انتهاء الخيط.
- تُرجِع `ioring_info` قيمة `Option<IoRingSummary>`، تُصفّي `version` و`sq_size` و`cq_size` و`can_read` و`can_write` و`can_flush` و`can_cancel` الحلقة الحالية؛ تحصي `ioring_sentinel_cnt` و`ioring_cqe_cnt` سجلات الاستيقاظ وبند الإكمال. عند عدم توفّر الحلقة، تبقى كل العمليات على التراجع المتداخل (Overlapped).

### إشارات وحدة التحكم

تتطلب تفعيل ميزة `signal`.

- `WinSignal` مؤشّر اشتراك في أحداث وحدة التحكم، ينفّذ `WinDriver` سمة `SignalDriver`: تُرجِع `signal_supported` قيمة `SignalSet::SHUTDOWN` مغطّية القطع والانسحاب والإغلاق وإلغاء تسجيل الخروج والإنهاء (`CTRL_CLOSE_EVENT` تُرسَم كـ`SignalKind::Close`، بينما `SignalKind::Hangup` خاص بـUnix فقط وتُرجِع غير مدعومة)؛ تتحقّق `signal_open` من المجموعة المطلوبة، وتنتظر `signal_next` الإرسال التالي. يشير المؤشر بشكل ضعيف فقط إلى المخطط التابع له، واستدعاؤه بعد تدميره يُرجِع خطأً؛ استخدام المؤشر عبر سائق مخطط آخر يُرفَض، وتُفرِّج `signal_close` الاشتراك بشكل قابل للتكرار. قبل فتح مؤشّر جديد، تُحصَد الإرسالات التاريخية، ولا تُعاد الأحداث إليه.

### التجميع لأهداف غير ويندوز

في الأهداف غير ويندوز، لا تُجمَّع وحدات السائق والشبكة والملفات والإشارات، ويُصدَّر فقط `WinError` و`From<WinError> for io::Error`، كما أن وحدة `platform` غير موجودة. يُتيح هذا للمساحات (workspaces) الأم إتمام التجميع والفحص عبر المنصات على Linux وmacOS وغيرها.
