# hio_linux

צד האחורי של hio ללינוקס, המספק לולאת אירועים מבוססת-השלמה של `io_uring` ולולאת אירועים מבוססת-מוכנות של `epoll`, ומעניק ללולאת ריצה של ליבה יחידה: זיהוי טופולוגיה, עוררות בין־שנתיים, משבצות קובץ קבועות, TCP, TLS בגרעין, קבוצתיות ותجميع חבילות UDP, שקעי דומיין Unix ופרימטיביים אסינכרוניים לקבצים.

כל גרסת פריסה בוחרת באופן אוטומטי בצד אחורי בהתאם לסביבת הריצה: לינוקס חדש רוכן `io_uring`, לינוקס ישן או קונטיינים מוגבלים נפלים ל-`epoll`. שתי הלולאות מחלקות את אותם הטיפוסים הציבוריים; `LinuxDriver` וכל הידיות הן enum של צד האחורי בשלב הקומפילציה, ורמת הפרוטוקול אינה צריכה להכיר ביישום הספציפי.

בקשות גרעין מבוססות-השלמה מחזיקות בחביות הנתונים ובמצב המית עד לחזרה; שרתי מערכת רגילים אינם שייכים לשום חוג. `hio_linux` קובע את דוגמאות החוג, המשבצות הפעילות ובריכות החביות בליבת עבודה יחידה, ומשכין בין־שנתיים רק את ידית העוררות `LinuxWake`; עוררות רוכנת תחילה דרך דגל עוררות אטומי משותף, וליבת עבודה בתהליך זהה יכולה להעביר אירועי השלמה ישירות דרך חוג הודעות.

## מִיּוֹדֵי לֶבָה

- התאמה אוטומטית לשני צדי אחורי: `LinuxBackend` מבחינה בין מצב אוטומטי, `io_uring` באיפוי, ו-`epoll` באיפוי; במצב האוטומטי, תוצאת הזיהוי נשמרת במטמון תהליכי תלת־מצבי (לא־ידוע, זמין, לא־זמין). במצב לא־ידוע, תחילה נבדק `io_uring_disabled` ואז נבנה חוג בפועל; הצלחה מסומנת כזמין, דחייה בשל היעדר יכולת מסומנת כלא־זמין; כשמסומן כזמין, נבנה חוג ישירות; אם נחסם בריצה, יומסר ללא־זמין; כשמסומן כלא־זמין, נעבור ישירות ל-`epoll`. חוסר משאבים זמני גורם להפכה בלבד, ללא שינוי במטמון.
- כישלון מוביל להפכה: כש-`io_uring_setup` מחזיר `ENOSYS`, `EPERM`, `EACCES` או `EINVAL`, המערכת מסומנת כלא־זמינה לצמיתות ומעברת ל-`epoll`; מערכות עם `io_uring_disabled=2` אינן נבדקות. שגיאות אחרות, מלבד חוסר משאבים זמני, מועלות כן־כשהן ללא קישור למטמון.
- שגיאה מידית בעברת ידית בין צדי אחורי: העברת שקע או קובץ מלולאת `epoll` ל-driver של `io_uring` תחזיר `InvalidInput`, ולא תפגע במית שאינם שייכים ללולאה.
- ממשקי ליבה באפס אריזה: פריטי תור ההגשה, פריטי תור ההשלמה וראש הטבעת המשותף ממופים בייט אחר בייט לפי ABI של הליבה, ונבדקים בטענות גודל והיסט בזמן תרגום, ללא מעבר דרך ספריות אריזה של צד שלישי.
- משא ומתן הדרגתי על יכולות: בעת אתחול הטבעת, לפי רמת התמיכה של גרסת הליבה, מוחזר דגל `EINVAL` כמעבר אחורי; גילוי קודי הפעולה ורישום מתארי הטבעת פועלים להפעלה מלאה ככל האפשר, ובמקרה של היעדר תמיכה חוזרים למסלול הכללי.
- הערה היברידית בין ליבות: `LinuxWake` מחזיקה בדגל העירות, ב-`eventfd` ובמתאר הטבעת היעד; כאשר הליבה היעד אינה בשינה, אין הפעלת קריאת מערכת. בין ליבות עבודה שונות מועדפת שליחה ללא ידית באמצעות `IORING_OP_MSG_RING`, ואילו תהליכים רגילים חוזרים ל-`eventfd`.
- ביטול אסינכרוני ושחזור יתומים: כאשר `OpFuture` נזרק במצב מתבצע, הוא מעביר את בעלות המטמון להקשר החריץ וממין ביטול אסינכרוני; הליבה מאחרת את ההחזרה ורק לאחר מכן משחררת את אזור המטמון, את בלוקי השאלה מטבעת המטמון או את מתאר הקליטה החדש.
- המתנה להגשה יחידה: אימות הערור והגשה הזמנית נכנסים לגרעין באמצעות אותו `submit_and_wait(1, ...)`, וסבב ההמתנה אינו נטען עוד בהזמנת מערכת נוספת עבור ההגשה.
- מחזור מזוגיות חסונית: פתיחת מסלול קצר ופיזור־אגירה קטנים חולקים את אותו `ScratchPool` בדרייבר, מזוגיות המסלול וטבלאות ה־`iovec` מחזוריות בין סבבים, ונאספות בקצב מוגבל לפי גבול הרב־קוימות בעת המנוחה.
- חיפוש חניה יחיד: אירועי השלמה משתמשים בהזמנת `get_checked_mut` אחת לבדיקת הדור ולשליפת החניה בו־זמנית, השלמות ששוחררו או שתפוגו נזרקות ישר, ללא חיפוש חוזר בטבלה.
- הרסית סנכרונית: `LinuxFile` ו־`LinuxSock` שותפים ל־`Rc<OwnedFd>` בעקרון יחיד, פעולות במסלול מחזיקות כל אחת סככה; `Drop` דרך `file_drop` / `sock_drop` המוגדרים משחרר את המשאב בצורה בטוחה גם בעת ביטול, בבית־ההזמנה, ללא צפיחת משימות.
- איסוף המנוחה המותנה: `has_dirty_reclaim` נגדר כ־true רק כאשר מופיעות דפים ניתנים לאיסוף ב־slab, נרשם צמד איסוף, או שמזוגיות הזמנית חרגה מגבול הרב־קוימות, ולכן סבב המנוחה יכול לחסום ללא הגבלה ללא סיבובים חסרי תועלת.
- פרוסי יכולות מקבילים: `uring`, `poll` ו-`net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` - כל אחד מוגדר כ-feature gate נפרד לקומפילציה; יעדים שאינם לינוקס מקומפלים כספריה ריקה, ומבטיחים שה-workspace העליון יכול לעבור בדיקות בין־פלטפורמיות.
- גילוי חומרה וסביבה: גילוי הטופולוגיה המשותף קורא במעבר אחד את `cpu_capacity` של כל מעבד מותר; הצילום מספק ישירות את הסיווג הסופי של Perf/Eff (רשימת `/sys/devices/cpu_atom/cpus` וערכי קיצון של `cpu_capacity`; אם אין מידע, נחשב ל-Perf). מודול `tune` בודק לאורך שרשור cgroup v2 של התהליך הנוכחי את `cpu.max` (או ב-v1 `cpu.cfs_quota_us` תחת התקנת `cpu,cpuacct`) לקביעת מכסת ה-CPU, ומקובע מצב חיסכון באנרגיה לפי תיבת רמת הפלטפורמה של ACPI או מצב הסוללה. `ProfileEnv` מורכב על ידי בונה הרצה של `hio` ונושא רק את גודל העמוד הבסיסי והגדרות מראש; המכסה, מצב החיסכון והצילום הטופולוגי ממומשים בעת גזירת `HardwareProfile`. `probe_eff_cpu_li` מספק רשימת ליבות יעילות באנרגיה באותו גילוי; `confine_eff_cpu` מגביל את עובדי החסימה לאוסף זה; `bind_local_numa` מגדיר `MPOL_PREFERRED` לצומת NUMA של הליבה המותרת הראשונה, ואילו קוראים שכבר מחזיקים טופולוגיה משתמשים ב-`bind_local_numa_node` לציין את הצומת ישירות; אם הליבה אינה תומכת, ההרשאה אינה מספקת או הצומת חורג מהטווח, מוחזר `false` ללא כישלון.
- פרימטיביים משותפים ללינוקס: טופולוגיה, שעון, מנוע אותות, סריקת ספרייה בלוקים, יליד תהליך, זיכרון משותף, ניטור קבצים ו-TLS בגרעין - כולם מיושמים במרכז ב-[hio_linux_sys](https://docs.rs/hio_linux_sys); ה-crate הנוכחי מבצע רק קישור חוזים ורי־יצואה.

## תּוֹדֶרֶת ְּכַלְיָה

- יכולות ברירת מחדל (`uring`, `poll`): ניתן לבחור בין שני סופי קצה.
- `uring` (מפעיל גם `hio_uring`): מעגל השלמה של `io_uring` וקבועי קודי הפעולה של הטבעת הגולמית של `hio_uring`.
- `poll` (מפעיל גם `hio_epoll`): מעגל הכנות של `epoll`.
- `net` (מפעיל גם `hio_posix/net` ו-`net` של שני סופי הקצה): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` המשותפים לשני סופי הקצה; טבלת חריצי קבצים קבועה של `io_uring`.
- `tcp` (מפעיל גם `net`, `hio_posix/tcp` ו-`tcp` של שני סופי הקצה): `TcpDriver`; קליטה מנוהלת דרך טבעת המטמון של `io_uring` (כולל תגבור `ENOBUFS`) ו-`SEND_ZC`, שליחה וקליטה מונעות על ידי הכנות של `epoll`.
- `ktls` (מפעיל גם `hio_linux_sys/ktls`): התקנת מפתחות דרך `SOL_TLS` / `TCP_ULP`; כאשר `tcp` מופעל במקביל, `LinuxSock` מיישם `AsKtlsFd`; לאחר הפעלת היכולת, `ktls_supported` מדווח על תוצאות הגילוי, ו-`install_ktls` מתקין מפתחות שליחה וקליטה דרך `install_ktls_stream`.
- `udp` (מפעיל גם `net`, `hio_posix/udp` ו-`udp` של שני סופי הקצה): `UdpDriver`, שליחה וקליטה בהמונים, `set_ttl` / `dont_frag_ok` ומסלול מהיר לא-חסום לפיצוץ נתונים; `io_uring` מספק גם אגודת חיתוך GSO/GRO.
- `uds` (מפעיל גם `net`, `hio_posix/uds` ו-`uds` של שני סופי הקצה): יישום `UdsDriver`, נתיבי `AF_UNIX` וסווקטים מופשטים להקמת חיבורים אסינכרוניים ושליחה/קליטה.
- `fs` (מפעיל גם `hio_posix/fs`, `hio_linux_sys/fs` ו-`fs` של שני סופי הקצה): `LinuxFile`, קריאה וכתיבה ממוקמת של `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, הקצאה מראש וניהול ספריות.
- `signal` (מפעיל גם `hio_posix/signal`, `hio_linux_sys/signal` ו-`signal` של שני סופי הקצה): `SignalDriver`, `LinuxSignal`; שני סופי הקצה משתפים מעבד `sigaction` וחריץ מתאר ההערה.
- `shm` (מפעיל גם `hio_linux_sys/shm` ו-`shm` של שני סופי הקצה): `ShmDriver` ו-`LinuxShm`.
- `proc` (מפעיל גם `hio_linux_sys/proc` ו-`proc` של שני סופי הקצה): `ProcSpawnDriver`, `proc_spawn` ו-`proc_kill`.
- `tty` (מפעיל גם `hio_posix/tty` ו-`tty` של שני סופי הקצה): `TtyDriver` ו-`PosixRawGuard`.
- `watch` (מפעיל גם `hio_linux_sys/watch` ו-`watch` של שני סופי הקצה): `WatchDriver`, ניטור ספריות, המתנה לסיום תהליכים, המתנה למתארים גולמיים, `LinuxMountWatch` / `LinuxMountWatchHandle`.

נדרשת לפחות `uring` או `poll` אחת, אחרת הקומפילציה ליעד לינוקס תיכשל. כשגם `fs` ו-`tcp` נפתחים יחד, `LinuxDriver` מיישם גם את `SendFileDriver`: `io_uring` דרך `splice` בבריכת צינורות, `epoll` דרך `sendfile`.

## ּפַנִּיָּה

ה-crate הנוכחי שומר רק על בחירת צד האחורי ורמת הידיות הניידות; היישום של שתי לולאות האירועים נמצא ב-crate של כל צד אחורי.

- `src/lib.rs`: הִתְקָּבְלֵי מְפַנִּיָּה, עַלְיֵי تּוֹדֶרֶת וּפֵעוּלִי צָרִיךְ crate root.
- `src/tune.rs`: סוגי ליבות P/E ורשימת ליבות אנרגיה־יעילות, התקציב ה-CPU ב-cgroup, מצב אנרגיה נמוכה וזיהוי NUMA קרן־מקומי.
- `src/select/mod.rs`: בחירת `LinuxBackend`, גילוי חד-פעמי, והעברת חוזים של `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ושל כל אפיוני הידיות; מקרו הצהרתיים כגון `forward!`, `forward_pair!`, `forward_async_triple!` מייצרים יישומי העברה לפי הגרסה.
- `src/select/cache.rs`: מטמון תלת-מצבי ברמת התהליך לזמינות `io_uring` (לא ידוע, זמין, לא זמין); כל ליבות העבודה משתפות את אותה מסקנת גילוי.
- `src/select/fut.rs`: הפנייה ישירה לפיצ'ר דרך הצד האחורי, ללא עטיפה בקורוטינה נוספת, ובכך נחסך סבב בדיקה נוסף ומכונת מצבים כפולה.
- `src/select/net.rs`: ה-`UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` המשותפים לשני הצדדים האחוריים, וכן ההתקנה לפי מקלדת `AsKtlsFd` של `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: העברת חוזי הדרייברים לפי צד האחורי הנוכחי אל `io_uring` או `epoll`.
- הטופולוגיה, השעון, מנוע האותות, סריקת ספריות במשקוף, יצירת תהליכים, זיכרון משותף, ניטור קבצים ו-TLS של הליבה – כל אלה מיושמים ב-hio_linux_sys; שורש ה-crate מייצא מחדש בלבד את `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` וממשק kTLS.
- יישום `io_uring` מבוסס-השלמה (ABI גרעין, חוג, ביטול, עוררות, שקעים, בריכת חביות ופרימטיביי קובץ) נמצא ב-[hio_uring](https://docs.rs/hio_uring).
- יישום `epoll` מבוסס-מוכנות נמצא ב-[hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: הדגמה של עוררות בין-חוטיות, פעולה ריקה אסינכרונית והחזרת מרזב בעת תפוגה.

## ּפֵעוּל ותfpمּשׂ

ּפֶּהְרָאָה שלמלאה הרצה מַלּוּאַת ל نەگىزدىك `examples/wake_cancel.rs`:

```rust
//! עוררות מעורבת, no-op אסינכרוני והחזרת חבית תפוגה על לולאת אירועי לינוקס אחת.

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

  /// לולאת io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// הדגמת ריצה.
  pub fn run() -> io::Result<()> {
    // no-op גולמי ומשבצת תפוגה קיימים רק בצד האחורי המבוסס-השלמה.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // שרתי מערכת רגילים אינם מחזיקים חוג, ולכן יכולים רק להגדיל את מונה האירועים.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // no-op אסינכרוני מבוצע דרך אותה לולאה.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // תפוגה מחזיקה את החבית בחיים; בסיום התפוגה היא מוחזרת כמות שהייתה.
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

### בחירת צד אחורי

- `LinuxBackend::Auto` מזהה באופן אוטומטי: משתנה הסביבה `HIO_LINUX_BACKEND` נבדק קודם, לאחר מכן נקרא `/proc/sys/kernel/io_uring_disabled`, ולבסוף מתבצעת בדיקה אמיתית של `io_uring_setup`; חוג שהוקם בהצלחה נכנס לשימוש מיידי, ללא יצירת חוג זיהוי נוסף.
- `HIO_LINUX_BACKEND` מקבל `auto`, `uring`, `io_uring`, `epoll` ו-`poll`; ערכים אחרים מחזירים `InvalidInput`.
- `LinuxDriver::with_backend` מאפשר לכפות צד אחורי במפורש; בקשת צד אחורי שלא כולל בקומפילציה מחזירה `Unsupported`.
- `LinuxDriver::backend` מחזיר את `IoUring` או `Epoll` בפועל בשימוש.
- `LinuxPlatform::new_driver` שקול ל-`LinuxDriver::new`, במצב אוטומטי.

### ּפַעֲלֵי הַנּוֹהִים الجذر ודהצהציה عبر גרעיני

- `LinuxPlatform` מיישם את `Platform`, ודרך `new_driver` יוצר `Rc<LinuxDriver>` הקשור לחוט הנוכחי וכן `LinuxWake` הניתן להעברה בין חוטים.
- `LinuxDriver` מיישם את `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ומספק גם את `cfg`, `live_slot_cnt`, `as_uring` ו-`as_epoll`. שיטות סוג ההשלמה ושיטות התצפית במעגל (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) שייכות ללולאה הספציפית ונקראות לאחר קבלת `UringDriver` באמצעות `as_uring()`.
- `LinuxWake` מיישם `RemoteWake`; `wake` מיועד לשנתיים רגילים, ו-`wake_from_core` מעדיף העברה ישירה דרך חוג הודעות כשהשנית מריצה מחזיקה את הdriver ושתיהן `io_uring`; אחרת - הפכה ל-`eventfd`.

### ּפָּשָׂה טוֹפּוֹלֿוֹגִיָּה ווירוּח

- `LinuxTopo` ּפְעִילוּת `Topology`, מקראו CPUs משתzione, אֱגוֹת NUMA, ּפוֹאֶלים hyperthreading וחִיּוּב cpuset/cgroup, מציע יסָר ּפַשִּׂר גרעין.
- `LinuxClock` מיישם את `Clock`, ו-`mono_now_ns` מחזיר טמ্পון מונוטוני בננו-שניות.
- `platform::IS_NATIVE` מְסַמֶּה האם פִּרְיָההַקְרָבָה הַקְּרָבָה הַמְפַנְּנֵה Linux.

### Sockets וגרן שליחֵי קבצים קבועים pad

חִיבוב ַע לְהַעֲלוֹת תכונות `net`.

- `UnboundSock` מאגד מית שקע בסיסי שעדיין לא קושר ללולאת אירועים ספציפית (מיישם `AsRawFd` ו-`AsFd`; `domain` / `sock_type` להצגת משפחת הפרוטוקול וסוג השקע), וניתן להעבירו לליבת יעד דרך `sock_adopt`.
- `LinuxSock` מורכב מ-`io_uring` או `epoll`, ומספק `raw_fd`, `domain`, `sock_type` ו-`detach_fd`; וריאציית `io_uring` כוללת גם אינדקס משבצת קובץ קבועה `fixed_idx`, שנורסת אוטומטית ב-fall מבעלות ומסגרת המית.
- `LinuxBufPool`, `LinuxManagedBuf` ו-`LinuxManagedBufRaw` מספקים מרזבי קליטה המנוהלים לפי ארנה של עמודות, עם תצפית ב-`buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, וכן אפשרות להשכיר ישירות עמודה דרך `alloc` (מחזיר `IoResult`). כאשר `tcp` פועל במקביל, לגרסת io_uring יש גם `pbuf_active`, `pbuf_inc` ו-`enobuf_cnt`; שלוש התצפיות האלה מחזירות `None` על גבי המאגר של epoll (לצד אחורי מסוג readiness אין provided buffer ring), ואילו המאגר מסוג completion מחזיר תמיד ערך מפורש; גרסת epoll משכירה לפי צורך, בהתבסס על רמזי בתים מהליבה.
- שני צדי האחורי של `LinuxDriver` ממשים `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ברירת־החדש `sock_drop`); תצפית טבלת הקבצים הקבועה (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) מחזירה אפס תחת `epoll`.

### העברת TCP והצפנה בליבה

- بشكلעהលো תכונות `tcp`, `LinuxDriver` ּפְעִיلُوت `TcpDriver`, מᠮᠦطָה `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (протаובי טָבוּעַ קשר TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו`tcp_shutdown`.
- כאשר `tcp` ו-`ktls` מופעלים בו-זמנית, מיוצאים הקבועים `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` וכן סדרת מבני `TlsCryptoInfo`. יישום `AsKtlsFd` של `LinuxSock` מדווח באמצעות `ktls_supported` על תוצאת המטמון של `probe_kernel_tls`; `install_ktls` דוחה דרך `install_ktls_stream` ידיות שאינן זרם ולאחר מכן מזריק את מפתחות השליחה והקליטה.

### פִּשְׁרָה בתים יתְּמָה קטעים UDP

חִיבוב ַע לְהַעֲלוֹת תכונות `udp`.

- `LinuxDriver` מיישם את `UdpDriver`, הכולל הגדרות סנכרוניות (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), שליחה וקליטה אסינכרוניות של חבילה יחידה ובמשקוף (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), וכן מסלולים מהירים ללא חסימה (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- הגבול העליון של משקוף יחיד נקבע לפי קיבולת המשקוף; הגבול העליון של עומס חבילה יחידה ב-GSO מתכווץ לפי משפחת הפרוטוקול ל-65507 בתים ב-IPv4 או 65487 בתים ב-IPv6 מקורי (אם בדיקת `gso_max_seg` נכשלת או יורדת גרסה, היא מחזירה 1); כאשר הליבה אינה תומכת ב-`UDP_SEGMENT` או מתקבלת שגיאת חריגה מהגבול, התהליך מחלק אוטומטית או עובר לשליחה דרך מסלול `sendmmsg`.

### Sockets של domain Unix

חִיבוב ַע לְהַעֲלוֹת תכונות `uds`.

- `LinuxDriver` מיישם את `UdsDriver`, ומספק את `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו-`uds_shutdown`, תוך תמיכה בסוכטים של נתיב ושל מרחב שמות מופשט.

### פְּעוּלוֹת קבצים וּפִשְׁרָה פְּרֻיָה אַזְכּוּר

- לאחר פתיחת ה-feature `fs`, נייצא `LinuxFile` (`raw_fd` ו-`AsRawFd`); `LinuxDriver` מיישם `FsDriver`: `Cap::direct_io` אמת, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (ב-`io_uring` - `SyncMode::Data` ו-`SyncMode::Barrier` דרך `IORING_FSYNC_DATASYNC`; ב-`epoll` - `fdatasync`; `SyncMode::Full` דרך `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ברירת־החדש `file_drop`, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- כשגם `fs` ו-`tcp` נפתחים יחד, `LinuxDriver` מיישם `SendFileDriver::send_file_raw`: `io_uring` שומר צינורות מותאמים בליבה ומועבר באופן אסינכרוני טווחי קובץ לשקע זרם דרך `splice`; `epoll` מבצע את ההעברה הריקה-מקריאה זו דרך `sendfile(2)`.
- `io_uring` תומך בחביות קבועות: `register_buf_li` רשם `IORING_REGISTER_BUFFERS` ברשימת `IoSliceRaw`; `file_read_fixed_at` ו-`file_write_fixed_at` עובדים לפי אינדקס משבצת דרך `READ_FIXED` / `WRITE_FIXED`, ומחסכים את עלות נעילת העמודות בכל העברה; `unregister_buf_li` מבטל הרשמה, והשחתת הdriver מבטלת אוטומטית לפני סגירת החוג.
- `register_buf_li` היא שיטה `unsafe`: בזמן הרשמה, כתובת ואורך החבית חייבים להישאר תקפים - לא ניתן לשחרר או להשקיע מחדש. בצד האחורי `epoll` אין טבלת חביות קבועה; הרשמה מחזירה `Unsupported`, וביטול הוא no-op.

### בְּנִיָּה עֵצָה لّا Linux

ביעדים שאינם לינוקס, לא נייצאו דרייברים, טיפוסים לרשת וקבצים; גוף ה-crate ריק, ומבטיח שה-workspace העליון יכול לעבור קומפילציה ובדיקות בין־פלטפורמיות בסביבות כמו macOS ו-Windows.
