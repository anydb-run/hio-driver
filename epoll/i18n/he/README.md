# hio_epoll

גב רדינות ללינוקס של רץ hio. נושא לולאת אירועים חד-ליבה באמצעות תיאור `epoll` יחיד; מספק הערות בין-שרופים, טופולוגיה ושעונים, ניהול רדינות סוקטים, TCP, UDP, סוקטי דומיין-Unix, פעולות קבצים, ניטור אותות ושליחה דרך `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) ניתן להשתמש בו ישירות, או במצב אוטומטי לרדת אליו כאשר הגרעין אינו תומך ב־`io_uring` (למשל, גרסה נמוכה מ־5.1) או כאשר הרשאות המכולה מוגבלות. השניים משתפים סט זהה של סוגים פומביים וחוזה ההנעלה של [hio_trait](https://docs.rs/hio_trait); פרוטוקולים ברמה העליונה אינם צריכים לדעת מה המנוע האחורי בפועל.

`epoll` אינו יכול להניע קבצים רגילים; קריאות הכוללות כונן מועברות לחוט בריכת הדיסקים המשותפת המופעל לפי דרישה, ואירועי השלמה חוזרים ללולאת האירועים יחד עם ההערה.

## מאפיינים מרכזיים

- לולאת אירועים בתיאור יחיד: `epoll_create1` יוצר את הלולאה; `epoll_pwait2` קוצר רדינות עם תוקף-נגד-זמן בננו-שניות (בגרעינים ישנים חוזרים ל-`epoll_wait` עם עיגול כלפי מעלה למילי-שניות); עד 128 אירועים בסיבוב יחיד, ואחרי החזרת מרוקן נשמרים 32 תאים.
- הפעלה בשולי מעבר: בעת קליטת סוקט נרשם פעם אחת עניין בקריאה באמצעות `EPOLLIN | EPOLLET | EPOLLRDHUP`, ובעanal הקריאה מדווחים רק מעברי מצב אמיתיים. `EPOLLET` נכנס לתוקף לפריט הרישום ולא לפי ביט האירוע, ולכן עניין בכתיבה `EPOLLOUT` הוא גם הוא בשולי מעבר: הוא נכנס לרישום אותו פעם ראשונה שהכותב נעצר ונשאר בו; מאז, בכל פעם שהכתיבה נתקלת ב־`EAGAIN` הגרעין מדווח על שולי כתיבה חדש; הפסקת כתיבה במצב יציב אינה יוצרת יותר `EPOLL_CTL_MOD`. לכל סוקט נרשם תבנית העניין שהגרעין הכיר, והרישום משתנה רק בעת הטעינה הראשונה; כשל בשינוי מנקה את ביט המוכנות המאוחסן ומעביר את השגיאה להמתנה הבאה, ולא כולל אותה כמוכנות.
- גיט קישה של רדינות קריאה: קריאה קצרה מנפח הבזר מוכיחה שהסוקט הופך, ומיד נמחקים `RD_READY` / `RD_ASSUMED` — הקליטה הבאה תעצור ב-`epoll_pwait2`; קריאה שממלאת את החלון כולו שומרת על ביטי הקישה — הגרעין המופעל על-ידי שפה לא ידווח שוב על מצב "קריאות-זמינה" זהה, וביט הקישה מאפשר לקליטה הבאה לחדור לגרעין ישירות מבלי לעצור לנצח. תוצאה של אפס בתים (סגירה חלקית של הצד השני) שומרת גם כן על ביטי הקישה, והקריאות הבאות ממשיכות להחזיר 0 ישירות. תיעוד המודול מצהיר על האינוריאנט הזה — "הפכה עד `EAGAIN` או שמירת חלון מלא".
- זיכרון מטמון למוכנות ויידוא דורות: עטיפת הידית משתתפת ב־`Sock` של מנוע [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) ומחזיקה ישירות `Rc<SockReady>`; בנתיב החם נקראים ביטי המטמון בלי להשאל את ההנעלה ובלי לחפש בטבלה; `SockReadyTable` מוודא את דור ה־`ReadyKey` לכל חריץ, כך שאירוע גרעין מאוחר לא יפגע בחריץ ששוחרר או שחודש לשימוש.
- בידוד סגירה חלקית ושגיאות פג-תוקף: `EPOLLRDHUP` נרשם כ-`RD_EOF` — מצין רק שהצד השני סגר את צד הכתיבה, אינו מעיר המתנות לכתיבה; ב-`WouldBlock` ננקים ביטי הקישה ו-`RD_ERR` פג-תוקף; שגיאות שעדיין קיימות ידווחו על-ידי `EPOLLERR` הבא.
- שליחה ללא אות: מסלולי `send` מורכבים תמיד עם `MSG_NOSIGNAL`; אפסון הצד השני חוזר כשגיאה ולא יוצר `SIGPIPE`.
- גלילת סוקטים עסוקה (Busy-Polling): כשהערך `DriverCfg.net_busy_poll_us` אינו אפס, סוקטים נקלטים (כולל `sock_from_std_tcp` / `sock_from_std_udp`) מוגדרים חד-פעמית עם `SO_BUSY_POLL`, וכן עם `SO_INCOMING_CPU` לפי הליבה שבה נמצא חוט הקריאה — כך שערימת הרשת שומרת את קטיעת התוכנה של קלט החבילות על אותה ליבה. אם הגרעין אינו תומך או דוחה אפשרות כלשהי, נשמר מסלול הקטיעה התקני בלבד והקליטה עדיין מצליחה.
- הערה בין-שרופים: `EpollWake` מורכב מ-`eventfd` ודגל `AwakeFlag` משותף. בעת פעילות של הלולאה היעד מוגדר דגל בלבד; הערך נכתב למצבר רק לקראת שנתנו של היעד; הערה לאחר סגירת הלולאה היא פעולה ריקה.
- סיבוב נקי ללא השאלות: מצב ניטור האותות מקוש ב-`EpollDriver`; כשאין ניטור, הסיבוב כולו דולג את השאלת מצב האותות. ארבעת תורי השחרור-המושהה המקומיים-לחוט נבדקים קודם לריק; בסיבוב ריק לא מתבצעת ירידת הפניה-חלשה ולא נלקחת השאלה מהתור.
- שימוש חוזר בטבלת תאים דורית: תאיו ניטור ספריות / תהליכים / תיאורים גולמיים וניטור ריבוי מנוהלים על-ידי `GenSlab` ב-[hio_slab](https://docs.rs/hio_slab), עם זיהוי O(1) לפי אינדקס ודור; אירועי גרעין מאוחרים אינם פוגעים בתאים ששוחררו או שנוצלו מחדש.
- רישום קבוע משותף להאזנה: האזנת הספריה של ההנעלה משתתפת במתאר `inotify` אחד; בפעם הראשונה נרשם פעם אחת, ומאז רק מתבצעת הזרקה מחדש של עניין חד־פעמי; בתום ההמתנה אין הוספה או הסרה של רישום בגרעין. `LinuxDirWatch` חיצוני רושם בכל המתנה את המתאר שלו בחריץ נפרד; עם הסגירה הוא משוחרר יחד עם המתאר, ולכל פעולה מקבילה יש waker משלה. תור שחרור מאוחר נושא את הבעלות על המתאר, כך שביטול רישום מאוחר לא ימחק בטעות רישום חדש שחודש באותו מספר.
- ניצול בסיס משותף: [hio_posix](https://docs.rs/hio_posix) מספק בריכת חוטי קבצים ועזרי סוקטים; [hio_linux_sys](https://docs.rs/hio_linux_sys) מספק טופולוגיה, שעונים, מנוע אותות, סריקת ספריות ב-bulk, יצירת תהליכים, זיכרון משותף, ניטור קבצים וגלילת תיאורים גולמיים — שני גבי הלינוקס משתמשים באותה יצירה.
- העתקה אפסית בתוך הגרעין: כאשר `fs` ו־`tcp` מופעלים יחד, מיושמת `SendFileHost` המשליחה טווח קובץ לסוקט זורם באמצעות `libc::sendfile`; הגביל העליון לכל קריאה נקבע ע"י `TRANSFER_MAX` של ה־hook (1 MiB). לפני כל קריאה נבדקים תחילה ביטי הכתיבה במטמון; הפעלה נעצרת רק אם אין מוכנות. לאחר שמעטפת השליחה מלאה, ההמשך מתבצע בתור הכתיבה הבא.
- השמדה סינכרונית: `Drop` של `EpollSock` מבטל-בטוח בחוט הקריאה — מבטל עניינים, מחזיר תא, סוגר את התיאור ומעיר משימות עוצרות. `EpollFile` שותף בתיאור באמצעות `Rc<OwnedFd>`; כל פעולה בדי מחזיקה העתק, והשומר האחרון סוגר. השכבה העליונה משלימה ידית ישירות דרך `sock_drop` / `file_drop` כברירת מחדל, והשחרור אינו שולח משימות.
- שליפות תכונות אורתוגונליות: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` - כל אחת ממוגברת בנפרד, פרימיטיבים מוצגים לפי הצורך; יעדים שאינם Linux עדיין מתקמפלים.

## השגת פיצ'רים

- תכונות ריקות ברירת מחדל: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (מפעיל גם `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, מצב מוכנות הסוקט ו־`NetDriver` / `NetStdDriver`
- `tcp` (מפעיל גם `net`, `hio_posix/tcp`, `hio_reactor/tcp`): יישום `TcpDriver`, שליחה וקליטה וקטורית, וקליטה מנוהלת בשכירת בלוקים לפי מחלקות גודל אדפטיביות
- `udp` (מפעיל גם `net`, `hio_posix/udp`, `hio_reactor/udp`): יישום `UdpDriver`, שליחה וקליטה בשקל, שליחה וקליטת ECN ושליחה מקוטלת
- `uds` (מפעיל גם `net`, `hio_posix/uds`, `hio_reactor/uds`): יישום `UdsDriver`, סוקטים לפי נתיב ולפי מרחב שם מופשט
- `fs` (מפעיל גם `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, משותפים את מנוע [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (מפעיל גם `hio_linux_sys/ktls`): כאשר `tcp` מופעל גם, `EpollSock` מיישם `AsKtlsFd`; `ktls_supported` מדווח על תוצאות הגילוי, ו־`install_ktls` מתקיין מפתחות שליחה וקליטה באמצעות `install_ktls_stream`
- `signal` (מפעיל גם `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`; ידית האות היא `LinuxSignal` של hio_linux_sys
- `shm` (מפעיל גם `hio_linux_sys/shm`): `ShmDriver` ו־`EpollShm`
- `proc` (מפעיל גם `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` ו־`proc_kill`
- `tty` (מפעיל גם `hio_posix/tty`): `TtyDriver` ו־`EpollRawGuard`
- `watch` (מפעיל גם `hio_linux_sys/watch`): `WatchDriver`, האזנה לספריות, המתנה לסיום תהליך, המתנה למתאר גולמי והאזנה לטבלת ההרכבות באמצעות `EpollMountWatch`

כאשר `fs` ו־`tcp` מופעלים יחד, `EpollDriver` מיישם בנוסף גם את `SendFileHost` ואת `SendFileDriver`.

## מבנה הקבצים

- `src/lib.rs`: ארגון מודולים, השגת פיצ'רים ויצוא פומבי בשרש ה-crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, לולאת אירועים `epoll`, סטטוס מוכנות משותף `ReactorInner`, ריקון עזר ותור מקופא `hio_slab::DeferQueue` (שינוי עניין כתיבה, שחרור סוקט/אזן).
- `src/wake.rs`: `EpollWake` המורכב מ-`eventfd` ו-`AwakeFlag` משותף.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, יישום `ReactorHost`, הפניית `NetDriver` / `NetStdDriver` למנוע המשותף, וכן גיט קישה של רדינות קריאה (`note_stream_read`).
- `src/tcp.rs`: הפניית `TcpDriver` ושליחה מפוזרת של `MSG_NOSIGNAL` דרך `StreamVecHost`.
- `src/udp.rs`: הפניית `UdpDriver` וחזרה חבילה-בחבילה דרך `UdpBatchHost`.
- `src/uds.rs`: הפניית `UdsDriver`; נתיבים ו-namespace מופשט מקודדים ע"י המנוע המשותף.
- `src/fs.rs`: ידית `EpollFile` לא-שקופה, חיבור `FsBlockHost` והפניית `FsDriver`; פעולות כלליות מסופקות ע"י `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, קריאה/כתיבה מפוזרת-מרוכזת (scatter-gather), נעלי מרווח, קישורים ותאריכי עדכון.
- `src/fs_bulk.rs`: העברת סריקת ספריות ב-bulk ושגילון מידע על כוננים מ-hio_linux_sys לביצוע בבריכת הדיסקים.
- `src/signal.rs`: `SignalDriver`, מחובר לרישום האותות ברמת-התהליך של hio_linux_sys.
- `src/watch.rs`: `WatchDriver` וטבלת תאיו-שיוך מבוססת `GenSlab`; ניטור ספריות, המתנה לסיום תהליך והמתנה לתיאורים גולמיים.
- `src/mount.rs`: מעקב טבלת ההרשאות באמצעות `EpollMountWatch` וטבלת מרווחי הרשאה מבוססת `GenSlab`; לכל אחת מההמתנות המרובות באותו מעקב נרשמת `hio_slab::wait::WaitSet`; ביטול מסיר רק את עצמו, וכאשר אירוע מתקבל, כל ההמתנות החיות מתעוררות.
- `src/proc.rs`: `ProcSpawnDriver`, מחובר ליישום יצירת התהליכים של hio_linux_sys.
- `src/shm.rs`: `ShmDriver` ו-`EpollShm`.
- `src/splice.rs`: יישום `SendFileHost` עם גביל עליון של 1 MiB לכל קריאה וקריאה יחידה ל־`libc::sendfile`; `SendFileDriver` מעביר אל `send_file_range` המשותף, ניסיונות חוזרים ומנגנון התחמקות נמצאים ב־hio_reactor.
- `src/net_ext.rs`: יישום סוקטים מותאם אישית ויצוא ידית-לחומרה דרך `NetExtDriver`.
- `src/uds_pass.rs`: העברת תיאורים מרובים; `MAX_PASS_FD` ועזרי קליטה/שליחה מגיעים מהמנוע המשותף.
- `src/tty.rs`: מצב גולמי של מסוף וקריאה/כתיבת ממדים.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ו-`epoll.rs` מכסים שערת מוכנות, טבלת מרחים ותור מקופא; מבדקי אינטגרציה ממוקמים בשורש `tests/`.
- טופולוגיה ושעונים מסופקים ע"י hio_linux_sys; ה-crate הנוכחי אינו יוצא אותם שוב.

## שימוש וממשקים

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // חוט אחר יכול להעתיק את EpollWake ולקרות wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### נהג בסיסי והערה בין-שרופים

- `EpollPlatform` מיישם `Platform`: `probe_topo` מחזיר את `LinuxTopo` מ-hio_linux_sys; `new_driver` יוצר `Rc<EpollDriver>` קשור לחוט הנוכחי ו-`EpollWake` ניתנות להעתקה בין-שרופים. `EpollDriver::new` פרטי; יצירה תמיד דרך שער הכניסה הזה.
- `EpollDriver` מיישם `IoDriver`: `flush_submit` (במודל רדינות אין תור הגשות; מחזיר את מספר משלוחי האותות שהתחסנו בסיבוב זה), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (מחזיר את התיאור של `epoll`) ו-`local_wake`.
- `EpollDriver::cfg()` מחזיר את `DriverCfg` החל: לפני הבנייה נבדקים הפרמטרים; `SqPoll`, `IoPoll` ו-`napi` מוסדרים להמתנה בסימון קטיעה; תקציב הגלילה התפוסה של התקעי הרשת ו-`setup_tier` נשמרים כפי שהם; `register_aux_drain` רושם וו עזר לריקון באמצעות הפניה חלשה; לאחר הפעלת `fs`, `fs_pool_started` ו-`fs_pool` מדווחים ומפעילים בהתאמה את מאגר הדיסקים של המחזור הנוכחי.
- `EpollWake` מיישם `RemoteWake`; `wake` ניתן לקריאה מכל חוט. הידית נוצרת ע"י `new_driver`, והעתק שותף באותו `eventfd`; קריאה לאחר סגירת הלולאה היא פעולה ריקה.
- `hio_posix::aux::AuxDrain::drain` מחזיר את מספר הפריטים שהתפרסו בסיבוב זה. `submit_wait` מנקה את המקורות הרשומים פעם אחת לפני שנתנו ופעם אחת לאחר החזרה; פריטים שחוטי ליבה הזניכו אינם דורשים המתנה למסל.

### טופולוגיה ושעונים

- `LinuxTopo` מ-hio_linux_sys מיישם `Topology`; קורא את ה-CPUs הלוגיות המותרות ומספק `pin_current`, `pin_verify` לקשירה לליבה.
- `LinuxClock` מ-hio_linux_sys מיישם `Clock`; `now_ns` קורא את השעון המונוטוני; `mono_now_ns` מחזיר חותם זמן בננו-שניות מאותו שעון.
- `platform::IS_NATIVE` מצוין אם הקומפילציה הנוכחית מיועדת ללינוקס.

### סוקטים ובזרים

דורש הפעלת הפיצ'ר `net`.

- `UnboundSock` מעטף תיאור שעוד לא שויך ללולאה; מיישם `AsRawFd` ו-`AsFd`; ניתן לבדוק משפחת פרוטוקול וסוג עם `domain`, `sock_type`, ולהעביר בערך לליבת יעד.
- `EpollSock` הוא סוקט שכבר נקלט על-ידי הלולאה; מספק `raw_fd`, `domain`, `sock_type` ו-`AsRawFd`. הסוג אינו ניתן להעתקה בין-שרופים; לאחר סגירה `raw_fd` מחזיר `-1`.
- `EpollBufPool` ו-`EpollManagedBuf` הם alias לסוגים `ManagedBufPool` ו-`ManagedBuf` ב-[hio_buf](https://docs.rs/hio_buf); שותפים עם גבים אחרים באותה יצירה.
- `EpollDriver` מיישם `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` וגם `sock_drop` כברירת מחדל; ומיישם גם `NetStdDriver` המספק `sock_from_std_tcp` ו-`sock_from_std_udp`.
- תיאורים חדשים מוגדרים תמיד כלא-חסם עם `FD_CLOEXEC`, ומותאמים לפי `SockCfg` — שימוש חוזר בכתובות, בזרי קלט/פלט ו-`IPV6_V6ONLY` וכדומה.

### TCP ושליחת קבצים

דורש הפעלת הפיצ'ר `tcp`.

- `EpollDriver` מיישם `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו-`tcp_shutdown`.
- `tcp_connect_with` קודם כל משלים חיבור רגיל ואז שולח את החבילה הראשונה; חיבור א-סינכרוני משתמש ברדינות-כתיבה כאות ומבחין בין הצלחה לرفض עם `SO_ERROR`.
- `tcp_recv_managed` מקבל רק רדינות קריאה שהגרעין העביר, ומשכיר בלוקים מהבריכה לפי מחלקי גודל אדפטיביים של 3-ביט לכל סוקט (K1/K2/K4/K16/K64, התחלתי K4): קריאה שממלאת את נפח הבלוק מעלה רמה, קריאות קצרות רצופות מורידות רמה, ו-`EAGAIN` שומר על הרמה. במסלול החם אין עוד קריאה ל-`FIONREAD`, ואין צורך ב-`MSG_PEEK` לבדיקת שפות פגות; `FIONREAD` נשמר רק כממשק בדיקת-יכולת פומבי דרך `NetExtDriver::sock_fionread`.
- קליטה וקטורית משתמשת ב-`readv`; שליחה וקטורית משתמשת ב-`sendmsg` עם `MSG_NOSIGNAL`; עד 16 `iovec` נשמרים על ה-stack, מעבר לזה מועברים ל-heap ומגובילים על-ידי `UIO_MAXIOV`. `tcp_send_zc` ב-`epoll` אין מסלול קופיה-אפסית — ההתנהגות זהה ל-`tcp_send`.
- כאשר `fs` ו-`tcp` מופעלים יחד, `SendFileDriver::send_file_raw` מעביר את טווח הקובץ לשדכן `send_file_range` המשותף; האימות, ההנמכה של סימן הכתיבה והסיווג השגיאות נעשים כולם ב-hio_reactor, וה-crate הזה מבצע `sendfile` יחיד. אורך אפס מחזיר `Ok(0)` לפני החפיפה (clamping), ו-`sendfile` יפרש זאת כשליחה עד סוף הקובץ; האורך נחתך לפי הטווח הניתן לייצוג ב-`i64`, וחריגה מהתזוזה מדווחת כשגיאה רק כאשר האורך גדול מאפס.
- לאחר הפעלת `ktls`, יישום `AsKtlsFd` של `EpollSock` מדווח באמצעות `ktls_supported` על תוצאת המטמון של `probe_kernel_tls`; `install_ktls` דוחה באמצעות `install_ktls_stream` ידיות שאינן זרם, ולאחר מכן מתקין את מפתחות השליחה והקבלה; סימן היכולת `ktls` של `EpollDriver` שווה ל-`all(tcp, ktls)`, ואם לא הופעל, ערכו שגוי.

### העברת UDP

דורש הפעלת הפיצ'ר `udp`.

- `EpollDriver` מיישם `UdpDriver`: קונפיגורציה סונכרונית `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; שידור/קליטה אסינכרניים `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; מסלול מהיר לא-חסום `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- הגבול העליון למקבץ נקבע על פי קיבולת המקבץ. קליטה ושליחה מקובצות מנסות תחילה להשלים את המקבץ כולו באמצעות `recvmmsg` או `sendmmsg` יחידים; כאשר הליבה אינה תומכת בכך, מתבצעת נסיגה ל-`recvmsg` ו-`sendmsg` חבילה-אחרי-חבילה.
- `set_gro` מגדיר את `UDP_GRO`; `gso_max_seg` בודק באמצעות הגדרה-ניסיון אחת את התמיכה ב-`UDP_SEGMENT`, מחזיר את הגבול העליון של נטל השליחה לפי משפחת הכתובות (65507 עבור IPv4, 65487 עבור IPv6), ומחזיר 1 כאשר הניסוי או האיפוס נכשלים; `udp_send_gso` מאחד את המקטעים ל-`sendmsg` יחידה הכוללת `UDP_SEGMENT`, ומספר המקטעים מוגבל לפי קיבולת המקטעים.
- כתובת היעד של סוקט מקוון נבדקת מול הצד השני המקושה מהקליטה ו-`udp_connect`; שליחה ב-batch אינה קוראת ל-`getpeername` בכל batch; כשכתובת היעד אינה תואמת, הדחה מופעלת עם `EISCONN`.

### סוקטי דומיין-Unix

דורש הפעלת הפיצ'ר `uds`.

- `EpollDriver` מיישם `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו-`uds_shutdown`; תומך בנתיבי מערכת-קבצים ובשמות מופשטים שבת-הראשון בהם NUL.
- `uds_bind` ב-`EADDRINUSE` מקדים בדיקת הנתיב; רק פריט מיושן שעדיין קובע סוקט ומסרב לחיבור יוסר ויישוא; מאזינים פעילים וקבצים רגילים נשארים כשואה.

### פעולות קבצים

דורש הפעלת הפיצ'ר `fs`.

- `EpollFile` מספק `raw_fd`, `AsRawFd` ו-`Debug`. לאחר סגירה `raw_fd` מחזיר `-1`.
- `EpollDriver` מיישם `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` כברירת מחדל; וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` תומך ב-`O_DIRECT` ובנתינת אינדיקציה לסגירת cache; קריאה/כתיבה ממוקדות משתמשות ב-`pread` ו-`pwrite` ללא הזזת מד-הקריאה המשותף; ב-`file_sync`: `SyncMode::Data` ו-`Barrier` דרך `fdatasync`, ו-`Full` דרך `fsync`.
- `EpollDriver` מיישם `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ו-`fs_set_time`.

### אותות

דורש הפעלת הפיצ'ר `signal`.

- `EpollDriver` מיישם `SignalDriver`; `Cap::signal` הוא `POSIX_SUPPORTED`; מספק `signal_open`, `signal_next` ו-`signal_close`. הידית של האות היא `hio_linux_sys::signal::LinuxSignal`, שותפה עם גב ה-`io_uring` ברישום אותות ובמטפל ברמת-התהליך.
- מצב ניטור האותות מקוש בנהג; `signal_open` סומן אמת, `signal_close` וסגירת הלולאה מעדכנים לפי המצב האמיתי; בסיבוב ללא ניטור — לא מתבצעת השאלה של מצב האותות.

### בנייה רב-פלטפורמית

ביעדים שאינם לינוקס גוף ה-crate ריק — אין נהגים, רשת, קבצים או סוגי אותות. לכן אזור העבודה העליון יכול להשלים קומפילציה ובדיקה רב-פלטפורמית בסביבות כמו macOS ו-Windows.
