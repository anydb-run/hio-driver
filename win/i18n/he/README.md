[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

קצה Windows של רץ hio, מכוון לשרשרת־כלי MSVC, מבוסס ישירות על פורטי השלמה ו־`IoRing` של Windows 11, מספק ללולאת־ביצוע יחידת־ליבה את טופולוגיית קבוצות המעבדים, עירור בין־חוטים, TCP, UDP, שקעי דומן Unix ופרימיטיבי קבצים.

פורטי ההשלמה של Windows אינם מבחינים בין סוגי אירועים, ומתינה בודדת יכולה לקטוף רשומות השלמה מרובות בו־זמנית. `hio_win` יוצר פורט פרטי בעוצמת־תחרות 1 לכל לולאה, ומרכז את הגשה, הקטיף והעירור באותו חוט; כאשר מספר המעבדים הלוגיים עולה על 64, ההתאמה מקודדת לפי קבוצת מעבדים. שכבת הקבצים ב־Windows 11 מניעה את אירועי השלמה של `IoRing` דרך `NtAssociateWaitCompletionPacket` לזהה הפורט; גרעינים ישנים ומבצעים שאינם נתמכים חוזרים ל־Overlapped.

## יתרונות עיקריים

- קבוצות מעבדים מרובות: `WinTopo` קורא ליבות, צמתני NUMA והתאמות קבוצה דרך `GetLogicalProcessorInformationEx`, ומפעיל `GetProcessGroupAffinity` לסינון מעבדים שאינם זמינים לתהליך; מזהה ה־CPU מקודד כ־`מספר_קבוצה << 6 | מסיב_בקבוצה`, ובשמה נקרא `SetThreadGroupAffinity`.
- חלונות התהיה ללא הקצה: כל מבצע בתהליך תופס חלון בן 64 בתים, מיושר ל־cache line; 32 הבתים הראשונים מכסים בדיוק `OVERLAPPED` ב־64־ביות, והכתובת שהגרעין מפנה היא כתובת החלון; מטמון כתובת־בסיס עמודת 4KB מפרש את הכתובת חזרה לחלון, וכתובות זרות או פג־תוקף נזרקות בלי dereference. קריאה בודדת של `GetQueuedCompletionStatusEx` מקטפת עד 256 רשומות.
- עירור ללא שיאוד מערכת: `WinWake` מתאם בין שולחן ללולאת היעד בדגל משותף בתלת־מצבים (רץ, הודעה, רגוע); כשלולאת היעד רצה או שקיימת הודעה ממתינה, משתנה רק הדגל האטומי, ועל־ידי `PostQueuedCompletionStatus` נשלחת רשומת עירור רק כשהיעד נכנס למצב רגוע.
- פירוש עצמי של מצבי־הרחבה: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` — כולם נשאגים פעם אחת לכל משפחת כתובות בתוך כל לולאה והתוצאה נשמרת במטמון, כולל כשל. בתחלואה בודק `XP1_IFS_HANDLES` את כל משפחות הכתובות; כשנתמך, מוגדרים `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ו־`FILE_SKIP_SET_EVENT_ON_HANDLE`, והשלמה סנכרונית אינה שולחת יותר רשומות.
- קליטה מנוהלת: `tcp_recv_managed` ממתינה תחילה לקריאות ב־`WSARecv` אפס־ביתי, בלי תפוגה; אחר־כך קוראת את מספר הבתים הקריאים ב־`FIONREAD`, שואלת את מחלקת־הגודל הקרובה ביותר לפי רמז, ואז קוראת בשלב אחד.
- חלוקה וצפיפות UDP: `UDP_SEND_MSG_SIZE` מספק חלוקה בצד השולח (USO), עד 512 פרגמנטים בחד־פעמי, תקרת תמלואה ל־IPv4 65507 בתים, ל־IPv6 65487 בתים; `UDP_RECV_MAX_COALESCED_SIZE` מפעיל צפיפות בצד הקולט (URO), `UDP_COALESCED_INFO` ומחלק התעבורה נפרשים מ־control buffers של `WSAMSG` עם בדיקת גבולות. באימוץ שקע, `SIO_UDP_CONNRESET` כובד את דיווח שגיאות ICMP port unreachable.
- שקעי דומן Unix: שקעי זרם `AF_UNIX` מ־Windows 10 ואילך; נתיבים מקודדים ב־UTF-8 ונסתיימים ב־NUL, דוחים נתיב ריק, שם אבסטרקטי, NUL פנימי ונתיב ארוך מדי; הצד המשתמש קודם מבצע bind לכתובת ריקה בת שלושה בתים. במקרה `WSAEADDRINUSE`, נמחקים רק קבצי שקע ישנים שעדיין נקודת reparse ושונחית חיפוש מחזירה `WSAECONNREFUSED`.
- פרימיטיבי קבצים ותיקייה: `IoRing` של Windows 11 מבצע קריאה וכתיבה ממוקמות ורענון; כתיבה במצטרף, מבצעי מטא־נתונים וגרעינים ישנים עוברים דרך Overlapped; קריאות חוסמות כמו פתיחת נתיבים עם timeout, שינוי אורך, סריקת תיקייה — מועברים ל־`FsOffload` חד־חוטי שמתחיל בשימוש הראשון. `TransmitFile` שולח טווחי קבצים לשקע, תקרה לחד־פעמי 0x7FFF_FFFE בתים.

## שפטי תכונות

| שם תכונה | תלויות | יכולות חדשות |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| תכונה ריקה כברירת־מסירה | אין | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | אין | יישום `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` |
| `tcp` | `net` | יישום `TcpDriver`, חיבור ב־`AcceptEx`/`ConnectEx`, שליחה/קליטה וקטורית, קליטה מנוהלת |
| `udp` | `net` | יישום `UdpDriver`, שליחה/קליטה חבירונית עד 64, USO/URO, ECN |
| `uds` | `net` | יישום `UdsDriver`, קידוד נתיב `AF_UNIX` וניצול נתיב ישן |
| `fs` | אין | `WinFile`, `IoRingSummary`, יישום `FsDriver`, בדיקת `IoRing` ו־`FsOffload` |
| `signal` | אין | `WinSignal`, יישום `SignalDriver`, `simulate_ctrl_event` |

כאשר `fs` ו־`tcp` מופעלים יחד, `WinDriver` מיישם גם את `SendFileDriver`, ומספק `send_file_handle` ו־`send_file_raw`, המשתמשים ב־`TransmitFile` להעברה מקובץ לשקע.

## מבנה הקבצים

- `src/lib.rs`: ארגון מודולרי, שפטי תכונות וייצוא ציבורי משורש ה־crate.
- `src/error.rs`: `WinError` והמרה ל־`io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, טבלת חלונות, מטמון כתובות עמודה וקטיף מפורט ההשלמה.
- `src/topo.rs`: `WinTopo`, זיהוי קבוצות מעבדים ו־NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: דגל ערנות בתלת־מצבים ועירור דרך `PostQueuedCompletionStatus`, מיישם `WinWake`.
- `src/ioring.rs`: טעינה דינמית של `IoRing`, `IoRingBridge`, `IoRingSummary` ושידוך חבילת המתנה.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, מטמון הרחבות Winsock וקידוד כתובות.
- `src/tcp.rs`: יישום `TcpDriver`, `AcceptEx`/`ConnectEx`, שליחה/קליטה וקטורית, קליטה מנוהלת ו־`TransmitFile`.
- `src/udp.rs`: יישום `UdpDriver`, שליחה/קליטה חבירונית, הודעות שליטה ל־USO/URO ופילוח חבירה־ל־חבירה.
- `src/uds.rs`: יישום `UdsDriver`, קידוד כתובת מקומית וניצול נתיב ישן.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ופרימיטיבי קבצי Overlapped.
- `src/signal.rs`: מנוי אירועי קונסולה ו־`WinSignal`.
- `examples/wake_cancel.rs`: הדגמת עירור בין־חוטים, איפוס עזר, הגשה נאגרת וניצול חלון רגוע.

## שימוש וממש

הדוגמה המלאה הבאה תואמת את `examples/wake_cancel.rs`:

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

### דרייבר בסיסי ועירור בין־חוטים

- `WinPlatform` מיישם את `Platform`, `probe_topo` מחזיר `WinTopo`, `new_driver` יוצר `Rc<WinDriver>` קשור לחוט הנוכחי ו־`WinWake` שניתן להעביר בין חוטים; `WinDriver::new` שקול וזמין.
- `WinDriver` מיישם `IoDriver`: `flush_submit` תחילה מרוקן מקורות עזר ושליחותות אות, ומפעיל `fs` שופך גם תור טבעתי; `submit_wait(None)` ממתינה להשלמה, עירור או אות, `Some(d)` מגביל את משך ההמתנה, אפס־משך מבצע קטיף לא־חסום בודד; `reclaim_idle` אוסף עמודות חלונות רגועות, תמלואות יתומים ו־weak hooks פג־תוקף; בנוסף מספק `has_dirty_reclaim`, `raw_poll_handle` ו־`local_wake`.
- `WinDriver` כולל את עצמו `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ו־`nop_with_buf`; אחרי הפעלת `net` זמין גם `wsa_ext_query_cnt`.
- `AuxDrain::drain` מחזיר את מספר הפריטים שעובדו במחזור הנוכחי. `submit_wait` מרוקן את המקורות הרשומים פעם אחת לפני כניסה לגרעין ופעם אחת בחזרה, כך שפריטים שחוט הליבה דוחף לא צריכים להמתין ל־timer, ופריטים מחוטים אחרים מגיעים יחד עם העירור.
- `WinWake` מיישם `RemoteWake`, ו־`wake` ניתן לקריאה מכל חוט. סגירת היסוד הופכת את הקריאה ל־no-op; כשלולאת היעד רצה או שקיימת הודעה ממתינה משתנה רק הדגל המשותף, ורק כשהיעד רגוע נשלחת רשומת עירור. `post_cnt` סופר את מספר השליחויות שהגיעו אמת לגרעין.

### זיהוי טופולוגיה ושעון

- `WinTopo` מיישם `Topology`, קורא ליבות, צמתני NUMA וקבוצות מעבדים, מסנן לפי קבוצות זמינות לתהליך, וממין `allowed_cpu_li` לפי צומת, ליבה פיזית ומספר. `pin_current` קובע את החוט הנוכחי באמצעות התאמת קבוצה, `pin_verify` קורא חזרה את מספר הקבוצה והמסכה לאימות.
- `WinClock` מיישם `Clock`, ו־`now_ns` ו־`mono_now_ns` קוראים את מונה הביצועים; התדירות נקראת ונשמרת במטמון רק בשאלה הראשונה, וההמרה משתמשת בערך ביני 128־ביתי למניעת overflow.
- מודול `platform` קיים רק בניבוי ל־Windows, ו־`IS_NATIVE` תמיד אמיתי.

### שקעים ובלניות כלליים

דורש הפעלת תכונת `net`.

- `UnboundSock` מאספה מטען שעדיין לא שייך ללולאה, מיישמת `AsRawSocket` ו־`AsSocket`, מאפשרת בדיקת משפחת הפרוטוקול והסוג ב־`domain` ו־`sock_type`, וניתנת להעברה בין־חוטים ע"י ערך.
- `WinSock` הוא שקע שאומץ על־ידי לולאה, מספק `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ו־`is_bound`, מיישם `AsRawSocket`; אחרי הפעלת `tcp` מיישם גם `AsKtlsFd`. בפירוק תחילה מבטלים את כל המבצעים בתהליך על היסוד, ואז סוגרים את המטען.
- `WinBufPool` מספק `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ו־`mapped_byte_cnt`; `WinManagedBuf` מספק `len`, `cap`, `is_empty`, `class`, `as_slice`, ומיישם `Deref<[u8]>` ו־`AsRef<[u8]>`.
- `WinDriver` מיישם `NetDriver`, ומספק `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ו־`sock_close`. כל השקעים נפתחים במצב overlapped, לא־מוורש, ולא־חסום; באימוץ מקושרים לפורט של הלולאה הנוכחית, ומפעילים לפי `SockCfg` החזרת כתובות, `TCP_NODELAY`, בלוני שליחה/קליטה ו־`IPV6_V6ONLY`.

### העברת TCP

- עם הפעלת `tcp`, `WinDriver` מיישם `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו־`tcp_shutdown`.
- `tcp_accept_unbound` מקבל ב־`AcceptEx`; המטען החדש נפתח מחוץ לפורט, ניתן להעביר לידי ליבות אחרות ואז לאמץ; `tcp_connect` ו־`tcp_connect_with` מחברים ב־`ConnectEx`, השני שולח את החבילה הראשונה יחד עם ההנחותה.
- שליחה/קליטה וקטורית מגבלת 16 `WSABUF` פנימיים; מעבר לתחום עובר ל־heap; `tcp_send_zc` זהה ל־`tcp_send`, משום שהעברה overlapped כבר לא מעתיקה את בלון הקורא.
- `tcp_recv_managed` ממתינה לקריאות ב־`WSARecv` אפס־ביתי, קוראת `FIONREAD` ושותה את גודל־הבלוק מינימלי מהבס; אם הנתונים נלקחו על־ידי קורא אחר, הבלוק מוחזר וההמתנה חוזרת.
- עם הפעלת `fs` ו־`tcp` יחד, `WinDriver::send_file_handle` ו־`SendFileDriver::send_file_raw` משתמשים ב־`TransmitFile` להעברה חלקית, תקרה לבלוק בודד 0x7FFF_FFFE בתים; סיום קובץ מוקדם מחזיר את מספר הבתים שהועברו.

### חבירונית וחלוקת UDP

דורש הפעלת תכונת `udp`.

- `WinDriver` מיישם `UdpDriver`, כולל התאמות סנכרניות (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), שליחה/קליטה א־סינכרית חבירה־בודדת וחבירונית (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ומסלול מהיר לא־חסום (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- תקרה לחבילה בודדת 64 דאטגרמות, חלוקה עד 512 פרגמנטים. `gso_max_seg` קורא את `UDP_SEND_MSG_SIZE` כדי לקבוע האם המספק תומך ב־USO; אם כן, מחזיר את תקרת התמלואה כולה, אחרת 1; שגיאות שאינן נתמכות או יתר־תקרה חוזרים אוטומטית לשליחה חבירה־ל־חבירה.
- `set_gro` מפעיל צפיפות קליטה דרך `UDP_RECV_MAX_COALESCED_SIZE`; מספקים שאינם תומכים התעלמו. control buffers של הודעת קליטה נבדקים בנפרד לפי אורך ומיקום; חיתוך או פגום מעצרים את הפירוש.
- `set_tos_ecn` כותב `IP_TOS` ל־IPv4 ו־`IPV6_TCLASS` ל־IPv6; בצד הקולט, מחלק התעבורה מ־`IP_RECVTOS` או `IPV6_RECVTCLASS` נלקחים שני ה־bit התחתונים כ־ECN codepoint.
- שקעי דאטגרמה סוגרים את דיווח ICMP port unreachable כ־`WSAECONNRESET` בקלימות עתידיות באמצעות `SIO_UDP_CONNRESET = FALSE` בעת אימוץ; גם מופעל `IP_RECVTOS`, ו־IPv6 יוסיף `IPV6_RECVTCLASS` ו־`IP_RECVTOS`.

### שקעי דומן Unix

דורש הפעלת תכונת `uds`.

- `WinDriver` מיישם `UdsDriver`, ומספק `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו־`uds_shutdown`.
- הנתיב חייב להיות נתיב מערכת־קבצים קודד ב־UTF-8; נתיב ריק, שם אבסטרקטי שמוצו הראשון NUL, NUL פנימי, ואורך שמלא עם NUL הסוף לא נכנס ל־`sun_path` — כולם מדווחים.
- Windows דורש שלשקע היעד של `ConnectEx` תהיה כתובת מקומית, ולכן הצד המשתמש קודם מבצע bind לכתובת ריקה בת שלושה בתים; `AcceptEx` משאיר בכל קליטה אחסון כתובות מלא לשני הצדדים וסחובת עודף כדורש המסמך.
- `uds_bind` המפגש `WSAEADDRINUSE` בוחן את הפריט: רק קובץ שקע שעדיין נקודת reparse ושונחית חיפוש מחזירה `WSAECONNREFUSED` יימחק וינסה שוב; מקריין פעילים, קבצים רגילים, תיקיות ולינקים סמליים נשארים ככל־שטח.

### פעולות קבצים ושליחת zero-copy

דורש הפעלת תכונת `fs`.

- `WinFile` מיישם `AsRawHandle` ו־`Debug`. היסוד נשמר כ־`Rc<OwnedHandle>`; כל מבצע בתהליך מחזיק עותק משלו, ובביטול future והטילת הערך, האחרון החזיק סוגר.
- `WinDriver` מיישם `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ו־`file_write_at` נשלחות ל־`IoRing` בזמין; כתיבה במצטרף וידי קבצים לא נתמכים עוברים ל־Overlapped; `file_sync` מעדיף רענון טבעתי, וכשל נמסר ל־`FsOffload`; `file_set_len` ו־`file_alloc` משתמשים ב־`SetFileInformationByHandle` עם `FileEndOfFileInfo` ו־`FileAllocationInfo`, השני מגדיל רק שומרים ולא מקטין; `file_advise` לא שונה את הנתונים ומחזירה הצלחה.
- `overlapped_read_at` ו־`overlapped_write_at` מכריחות מסלול פורט השלמה, כדי לאמת ענף fallback על גרעין תומך טבעת. `fs_offload_pending_cnt` ו־`fs_offload_orphan_cnt` מודדים משימות לא־מסתיימות ומבוטלות אך לא נקטפו.
- `FsOffload` מתחיל בראשון קריאת קובץ חוסמת, ורץ בחד־חוטי לפתיחה, סנכרון, שינוי אורך, preallocation, מטא־נתונים ותיקייה; משימות מגיעות דרך channel, תוצאה והעירור חוזרים ללולאה, וביציאה מהלולאה נסגרות תחילה ה־channel ואז ממתינים לסיום החוט.
- `ioring_info` מחזירה `Option<IoRingSummary>`, שבה `version`, `sq_size`, `cq_size` וכן `can_read`, `can_write`, `can_flush`, `can_cancel` מתארות את הטבעת הנוכחית; `ioring_sentinel_cnt` ו־`ioring_cqe_cnt` סופרים רשומות עירור ופריטי השלמה. כשהטבעת לא־זמינה, כל המבצעים נשארים ב־Overlapped fallback.

### אותות קונסולה

דורש הפעלת תכונת `signal`.

- `WinSignal` הוא יסוד מנוי אירועי קונסולה, ו־`WinDriver` מיישם `SignalDriver`: `signal_supported` מחזיר `SignalSet::SHUTDOWN`, מכסה הפרעה, יציאה, סגירה, התנתקות וסיום (`CTRL_CLOSE_EVENT` מיוצב ל־`SignalKind::Close`, ו־`SignalKind::Hangup` זמין רק ב־Unix ומדווח כלא־נתמך); `signal_open` בודק את קבוצת הבקשה, `signal_next` ממתינה להעברה הבאה. היסוד מחזיק weak ref בלבד ללולאה הבסיסית, וביציאה מהלולאה הקריאה מחזירה שגיאה; שימוש ביסוד דרך דרייבר של לולאה אחרת נדחה, ו־`signal_close` שחרור חזרי. פתיחת יסוד חדש קודם מקטפת העברות היסטוריות, והאירועים לא משוחפים אליו.

### בנייה צולבת לא־Windows

במטרת לא־Windows, מודולי הדרייבר, הרשת, הקבצים והאותות אינם מתורגמים; נמסרים רק `WinError` ו־`From<WinError> for io::Error`, ומודול `platform` אינו קיים. לכן workspace העליונה יכולה לבצע בנייה ובדיקה בין־פלטפורמות בסביבות Linux, macOS וכו'.
