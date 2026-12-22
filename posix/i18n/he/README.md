# hio_posix

הבסיס המשותף ל־POSIX של hio runtime — אוסף היכולות הבסיסיות של Unix המשותפות ל־backends של Linux ו־macOS: ניסוי חוזר לקריאות מערכת, כתובות ואופציות של שקיות, שקיות תחום Unix, קריאות מערכת למערכת הקבצים ומיפוי אותות. חיפוש טופולוגיה ייחודי ל־Linux, מנוע אותות, סריקת תיקיות בצביר, יצירת תהליכים ומעקב קבצים נמסרים עִי [hio_linux_sys](https://docs.rs/hio_linux_sys); החלקים הניתנים להעברה של מיפוי זיכרון משותף וקידוד סביבת תהליך־בן נותרים כאן; בריכת קבצים חוסמת וחוזה קבצים גנרי נמסרים עִי [hio_fsblock](https://docs.rs/hio_fsblock).

ל־backends של שתי מערכות ההפעלה יש לולאות readiness שונות, אך קריאות המערכת הבסיסיות כמעט זהות. ריכוז הקוד במיקום אחד מאפשר לכל backend לשמור רק על מנגנון השלמתו; הבדלי ההתאמה ל־kernel מבוטאים במרכז עִי ענפי `cfg`.

## מאפיינים מרכזיים

- קידוד חד־פעמי של כתובת שקית: `SockAddrBuf` תומך הן בכתובת באורך קבוע של Linux והן ב־`sin_len` prefix של Darwin; bind, connect, accept ואיתור שם משותפים.
- הסרת עותקים כפולים של נקודות קצה של דומיין Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` מטפלים באופן מאוחד בנתיבי קבצים, במרחב השמות המופשט של Linux ובזיהוי נקודות קצה שנותרו.
- מיפוי אותות מאוחד: ההמרה בין מספרי אותות POSIX ל־`SignalKind` מתוחזקת במיקום אחד בלבד. מתקן `sigaction` של Linux, חלונות descriptor לעורר והרשומה ברמת התהליך נשמרים ב־hio_linux_sys; `kqueue` של macOS שומר על מנגנון ההתקנה והעברתו עצמו.
- זיכרון משותף ניתנה להעברה: `PosixShm` מאחד את מיפוי `MAP_SHARED`, בדיקת אורך אובייקט הגיבוי, איסוף ושחרור descriptors; דרך היצירה נשארת בכל backend.
- בסיס תהליך־בן: `encode_env_pair` / `build_envp` מבצעים קידוד סביבה לפני fork או `posix_spawn`; `proc_kill` משדר אותות סטנדרטיים באופן אחיד.
- רשימת רישום של ווים חלשים: `AuxList` משתמשת ב־`WeakHookList` של [hio_slab](https://docs.rs/hio_slab) כדי לאחסן ווים חלשים; בכל מחזור היא משדרגת את הווים החיים ל־`Rc` וממסירה אותם לצד הקורא; קריאות החזרה מתבצעות לאחר תום ההשאלה ומאפשרות לולאות חדירה, והווים שמתו נסוכים במעבר הריקה באותו מחזור.

## שעור תכונות

- תכונות ריקות ברירת מחדל: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, אפשרויות נקודת קצה מספריות, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, גבול גלי ונתונים מסייעים
- `tcp` (מפעיל גם `net`): `connect_in_progress` / `take_sock_error` (משותף ל־`uds`)
- `udp` (מפעיל גם `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; ב־Linux גם `UdpAux`, `set_gro` ומצבי `GSO_OFF` / `GSO_STUCK`
- `uds` (מפעיל גם `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` של `uds_pass` (גבול `MAX_PASS_FD` מוגדר באמנת `hio_trait`) וכן קידוד/פענוח ובדיקות הודעות שליטת `SCM_RIGHTS`; `extract_pass_fd_into` מוסיף ישירות לרשימת המתארים של הצד הקורא ללא `Vec` זמני
- `fs`: תמיכת POSIX לפתיחה/סנכרון/הקצאה מראש/המלצה/נעילת טווח/קישור
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

במטרות שאינן Unix לא מתורגם מודול כלל; ה־crate עדיין נבנה בהצלחה, לשימוש בבדיקת slices בכל workspace.

## פריסת קבצים

- `src/lib.rs`: ארגון מודולים ושעור תכונות.
- `src/err.rs`: תפיסת שגיאות, ניסוי חוזר להפרעה עִי אותות ויצירת פרמטרים שגויים.
- `src/aux.rs`: רשומת hook־י השלמה עזרית `AuxList` (ברמה התחתונה: `hio_slab::WeakHookList`) ואיסוף רשימת העוררות.
- `src/guard.rs`: עזרים ל־descriptor גולמי — `check_raw_fd` ו־`set_cloexec`.
- `src/net.rs`: כתובות נקודת קצה, שאילתת שמות, אפשרויות מספריות, יישום הגדרות ודירוג גדלי שליחה/קבלה.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, גבול גלי ופענוח נתונים מסייעים.
- `src/udp.rs`: מצבי גילוי GSO/GRO של נתוגרמות Linux ב־`UdpAux` וכן `set_gro`.
- `src/uds.rs`: כתובות שקיות תחום Unix, פתיחה, bind ואיסוף קבצים נותרים.
- `src/uds_pass.rs`: העברת מתארים ב־`SCM_RIGHTS`, בופר שליטה של `CmsgPassBuf`, בדיקות ותמיכה בקידוד/פענוח הודעות שליטה.
- `src/fs.rs`: עזרים לקריאות מערכת של קבצים ותיקיות ב־POSIX.
- `src/signal.rs`: מיפוי בין מספרי אותות POSIX לסוגי אותות, משותף ל־backends ול־hio_linux_sys.
- `src/shm.rs`: מיפוי `MAP_SHARED` ואיסוף descriptors של זיכרון משותף.
- `src/proc.rs`: קידוד סביבת תהליך־בן ושליחת אותות.
- `src/tty.rs`: שאילתת מידע על מסוף ושמירה על מצב גולמי.

## שימוש וממשק

לדוגמה להלן יש להפעיל את תכונת `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // קידוד חד־פעמי של כתובות IPv4 ו־IPv6; bind, connect, accept משתמשים באותו buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // כאשר קריאת מערכת מפוכה עִי אות, מתבצע ניסוי חוזר; שגיאות אחרות מוחזרות ללא שינוי.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // דחיית descriptor סגור, כדי למנוע העברת −1 ל־kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### כתובת שקית

`SockAddrBuf` מכיל גם כתובות באורך קבוע של Linux וגם קידומת `sin_len` של Darwin; `from_addr`, `as_ptr`, `addr_len` ו־`to_addr` מכסים את bind, connect, accept ושאיילתת שמות. אחסון הכתובת מיוזם לפי הצורך: `from_addr` כותב רק את הגרסה הפעילה, `to_addr` קורא לפי אורך רק את הקידומת שכבר נכתבה, ונתיב השליחה אינו מנקי עוד את חלקו האחורי של האחסון.

### כוונון נקודת קצה

מודול `net` מספק פונקציות בסיסיות לקידוד כתובות ולאפשרויות מספריות; `net_ext` מוסיף עליו keepalive, linger, broadcast, TTL, multicast של IPv4, `sock_fionread` ו־`sock_peer`. `apply_sock_cfg` מחיל את `SockCfg` על המתאר, ואילו `connect_in_progress` ו־`take_sock_error` מטפלים בהקמת חיבור אסינכרונית; לאחר הפעלת `udp` מתווספים גם `set_sock_tos` / `set_sock_ttl` שכותבים שדות IPv4 או IPv6 בהתאם למשפחת הכתובת.

### פריקת נתוגרמה

`UdpAux` מאסדת מצב גילוי ה־`UDP_SEGMENT` של כל נקודת קעת נתוגרמה ב־Linux: `GSO_OFF` מציינת שהליבה דחתה או שכבתה, ו־`GSO_STUCK` מציינת שכשל באיפוס ניטרלי והליבה תמשיך לחלק לפי אורך הגילוי; שני המצבים נחשבים למושבתים, ו־`gso_max_seg` מחזירה בהתאמה 1 או `GSO_PROBE_SEG`. `set_gro` מפעיל/משבית מיזוג בצד הקבלה; כאשר הליבה אינה תומכת באפשרות זו היא שומרת על ההתנהגות המקורית.

### ניסוי חוזר לקריאות מערכת

`retry_eintr` רץ מחדש את ה־closure כאשר מוחזר `EINTR`; `retry_eintr_size` מטפל בקריאות מערכת המזדויות `isize`; שגיאות אחרות מוחזרות מיד כ־`IoError`; `interrupted` ו־`would_block` משמשים להבחין בין ניסוי חוזר למוכנות.

### עזר descriptors

`check_raw_fd` דוחה descriptor סגור לפני העברתו ל־kernel; `set_cloexec` מסמן את ה־descriptor כ־close־on־exec.

### העברת מתארים

מודול `uds_pass` עוטף את העברת מתארים באמצעות `SCM_RIGHTS`: `CmsgPassBuf` מספק בופר שליטה המיושר למילה, וכל הודעה יכולה לשאת לכל היותר `MAX_PASS_FD` מתארים כפי שמוגדר באמנה. `validate_send_pass` ו־`validate_recv_pass` בודקים לפני קריאת המערכת את אורך המטען, את רשימת הידיות ואת קיבולת הקבלה; `fill_pass_cmsg` כותב את הודעת `SCM_RIGHTS` אל `CmsgPassBuf` מבלי לבצע בדיקת גבול שנייה, ואילו `extract_pass_fd_li` מפיק מתארים ומסמן אותם ב־`FD_CLOEXEC` בפלטפורמות שאינן Linux. במקרה של קיצוץ `MSG_CTRUNC` או ביטול אסינכרוני (`close_pass_fd_li`), המתארים שהותקנו נסגרים במרחב O(1) וללא הקצאת ערימה.

### רשומת hook חלש

`AuxList` משתמש ב-`Weak<dyn AuxDrain>` כדי לרשום ווירי פינוי; `register` מוסיף אותם, `take_live` משדרג את הווירים הפעילים, `give_back` מחזיר אותם, `reclaim_idle` מסיר פריטים מתים בהתאם לקיבולת, `has_idle_capacity` מאפשר למעגל האירועים לבדוק אם נדרש פינוי, ו-`wake_li` מפעיל את קוראט-בק לאחר סיום ההשאלה.
