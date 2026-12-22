# hio_linux_sys

בסיס פרימיטיבי מערכתי ייחודי ל־Linux של רצת hio, המשותף לבאק־אנד השלמות `io_uring` ולבאק־אנד הכוננות `epoll`: חקירת טופולוגיה, שעון מונוטוני, TLS ליבה, סריקת תיקיות בהיקף, הפעלת תהליכים, זיכרון משותף אנונימי, מנוע אותות, וכן ניטור קבצים ותהליכים המבוסס על `inotify` ו־`pidfd`.

שני הבאק־אנדים של Linux בעלי מנגנוני השלמה שונים, אך הקריאות למערכת הבסיס מתחתיהם כמעט זהות. ריכוז הפרימיטיביים האלה במקום אחד — הבאק־אנדים שומרים רק על לולאת האירועים וקישור ההסכמים; הבדלי הליבה מובעים דרך `cfg` ושערות תכונה.

## תכונות ליבה

- קריאת טופולוגיה בבת־אחת: `probe_cpu_li` קוראת רק את מסקי האפיניות שדווחו על ידי הליבה ואת תכונות sysfs; מגבלות cpuset של מכולה ו־`taskset` אֶנְצְפוּ באופן טבעי; ליבות גדולות/קטנות, צמתני NUMA וקבוצות אחים SMT נִפְעָנְכוּ יחד; `LinuxTopo` ו־`LinuxClock` מַמְשִׁימִים ישירות את `Topology` ו־`Clock`.
- הפרדת קישור ליבות מִשעון: `pin_current` מְקִיֵּם מסך אפיניות ומדיניות זיכרון; `confine_current` מַצִּיר את החוט בקבוצת CPU ומניח גמישות תזמון; `pin_verify` בודק שוב אם החוט הנוכחי קשור רק ל־CPU היעד; `mono_now_ns` קוראת ננושניות מ־`CLOCK_MONOTONIC`.
- מיפוי TLS של הליבה כפי שהוא ל־ABI של הליבה: `TlsCryptoInfo` ושלושת מבני מפתחות ההקלטה ממוקמים בתצורה בת־בת לפי `linux/tls.h`; גודל, הישרות והיסט נבדקים בהנחות תקף בזמן הקומפילציה, ובתום החיים בתים של המפתח נמחקים בכתיסה `volatile`. `probe_kernel_tls` מטמנת פעם אחת את תוצאות הגילוי בתוך התהליך; `install_ktls_stream` דוחה ידיות שאינן זרם ומעבירה ל־`install_ktls_key`, ובהצלחה מנסה להפעיל `TLS_TX_ZEROCOPY` (בליבה: `TLS_TX_ZEROCOPY_RO`, 5.19+) ו־`TLS_RX_EXPECT_NO_PAD` (6.0+); דחייה בליבות ישנות אינה פוגעת בהתקנה.
- מנוע אותות ברמת תהליך: מנהל `sigaction` רק מגדיל את ספירת הדור החסרת־נעילה ומכתוב לתיאור ההתעוררות שהירשם; `LinuxSignalState` מנעיל לפי דור את ההשגרה לביתי ההמתנה; התקנה `0 -> 1` ושחזור `1 -> 0` שותפים בהחלטת תהליך אחת.
- סריקת ספרייה במעבר אחד: `read_dir_bulk` מחזירה על פני מתאר ספרייה אחד באמצעות `getdents64`, כל רשומה משלימה את המטא־נתונים באמצעות `statx` על אותו מתאר; בליבות ישנות נעשה fallback ל־`fstatat`. הזיכרון המטמון של החבילות מושב ומושתמש מחדש ברמת ה־thread, מוקצה ומאופס רק בפעם הראשונה. `volume_info` קובע את השטח הפנוי ואת המרת הגרשים באמצעות `statfs` ו־`FS_IOC_GETFLAGS`.
- הפעלת תהליך ללא מרוץ: חיפוש מסלול, מיזוג סביבה, קידוד פרמטרים, בדיקת תיאורים ירושים וחיבור זרמי ברירת מחדל — הכל לפני `fork`; הבן מנהל רק קריאות מערכת בטוחות־אותות א־סינכרון; כשלה ב־`execve` מועברת דרך צינור שגיאה close-on-exec והבן נאסף.
- זיכרון משותף אנונימי אטום: `shm_create` משקע באמצעות `memfd_create` ואטום עם `F_SEAL_SHRINK`, להימנע מִסתםות שם ב־`/dev/shm` ושאריות תקלה; `shm_from_raw` בודק תוקף התיאור לפני אימוץ הבעלות.
- צפייה במדד יחיד: `LinuxDirWatch` מחזיקה במדד `inotify` לא חוסם אחד ובמזהה צפייה אחד בליבה; שמות אירועים מפורשים לפי הבתים הגולמיים; `open_pidfd` ו-`reap_pidfd` ממתינים באמצעות `pidfd` לסיום תהליכי-בן, וליבות עתק חוזרות ל-`waitpid`. מספר המתנות על אותו ידית נרשמות כל אחורה בנפרד; ביטול מבטל רק את ההרשמה הנוכחית; כשעברת סמכות הסיקור טרם הושלמה, העברה למומתן החי הבא לפי הטוקן הרשום.

## שערות תכונה

| שם תכונה    | פתיחה קשורה         | יכולת חדשה                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| מאפיינים ברירת־מחדל ריקים | אין              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ומודול `topo` (טופולוגיה, קשירת ליבות, `parse_cpu_list`, שעון מונוטוני) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | אין               | מודול `ktls`: קבועי `SOL_TLS`, `TCP_ULP`, `TLS_*`, מבני מפתחות הקלטה, `probe_kernel_tls`, `install_ktls_stream` ו־`install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` ו-`POSIX_SUPPORTED` המיוצא מחדש                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

ביעדים שאינם Linux לא מתקמל מודול כלשהו, וה-crate עדיין מתבנית בצורה תקינה – לרווחה בבדיקות פסיקת כל תאי העבודה.

## פריסת קבצים

- `src/lib.rs`: ארגון מודולים ושערות תכונה.
- `src/topo.rs`: מסיכת קרבה, ניתוח ליבות גדולות/קטנות ו-NUMA ב-sysfs, קשירת ליבה, `parse_cpu_list` במעבר יחיד וללא הקצאה, ה-CPU הנוכחי, `LinuxTopo`, `LinuxClock` ו-`mono_now_ns`.
- `src/eventfd.rs`: יצירה וריקון מונה ההתעוררות משותף לשני הבאק־אנדים של Linux.
- `src/volume.rs`: גיאומטריית בלוקים של כונן וחקירת קיפול אותיות, משותף לסריקת תיקיות בהיקף ולצילום רכיב.
- `src/ktls.rs`: קבועי TLS בגרעין, מבני מפתח רשומה, `probe_kernel_tls`, `install_ktls_stream` ו-`install_ktls_key` (מאפיין `ktls`).
- `src/signal.rs`: מנהל `sigaction`, חלון תיאור ההתעוררות, רישום תהליכי וידת אותות (תכונת `signal`).
- `src/fs_bulk.rs`: סריקת `getdents64` בהיקף ומטא־נתוני `statx` (תכונת `fs`).
- `src/proc.rs`: הפעלת `fork`/`execve` ללא מרוץ, רשימת תיאורים מותרים והזנת אותות (תכונת `proc`).
- `src/shm.rs`: הקצה, יבוא ומיפוי של זיכרון משותף `memfd` אטום (תכונת `shm`).
- `src/watch.rs`: ניטור ספרייה באמצעות `inotify`, המתנה ליציאת תהליך באמצעות `pidfd` ומסכת polling של מתארים גולמיים (תכונת `watch`); `drive_dir_watch`, `wait_proc_exit` ו-`wait_raw_fd` מרכזים את ההבדלים היחידים שנותרו בזרימות ההמתנה בין שני ה-backends של Linux.
- `src/mount.rs`: צילום `/proc/self/mountinfo`, השוואה ממוינת וניטור הרכבות באמצעות `LinuxMountWatch` (מאפיין `watch`).

## שימוש וממשק

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // מחזיר רק ליבות לוגיות המותרות על ידי מסק אפיניות הליבה; מגבלות cpuset של מכולה ו־taskset אֶנְצְפוּ באופן טבעי.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // קישור החוט הנוכחי ו־בדיקת קריאה חוזרת.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // שעון ננושניות מונוטוני; מקור זמן שרירותי, השוואה רק עם קריאות מאותו שעון.
  let _now = mono_now_ns();
  Ok(())
}
```

### טופולוגיה ושעון

`probe_cpu_li` מחזיר ליבות לוגיות מותרות; `LinuxTopo` ו־`LinuxClock` מַמְשִׁימִים `Topology` ו־`Clock` בהתאמה. `pin_current` קוֹשֵׂר את החוט; `confine_current` מַצִּיר את החוט בקבוצת ליבות ומניח גמישות תזמון; `pin_verify` בודק שוב.

### TLS ליבה

`TlsCryptoInfo` ומפתחות רשומות לשליחה ולקליטה מאורגנים בהתאם למבנה ב-`linux/tls.h`; `probe_kernel_tls` מאחסן תוצאת בדיקה אחת, `install_ktls_stream` תחילה מאמת את handle הזרם, ואז `install_ktls_key` מתקין את המפתח על הסיכה.

### ניטור תיקיות ותהליכים

`LinuxDirWatch::open` יוצרת צפייה ב-`inotify`; `drain_event_li` מפרשת אירועים לפי הבתים הגולמיים; `open_pidfd` ו-`reap_pidfd` ממתינים לסיום תהליכי-בן, וליבות עתק חוזרות ל-`waitpid`. ידית המסרקת מדד משותף שנסגרה תקבל התעוררות ותחזיר מצב סגירה; ביטול צפיית הליבה קודם לכל קריאת חזרה להתעוררות, ופתיחת צפייה מחדש באותו נתיב בתוך קריאת החזרה נשארת תקפה.

### זיכרון משותף

`shm_create` משקע ב־`memfd_create` ואטום ב־`F_SEAL_SHRINK`; `shm_from_raw` בודק תוקף לפני אימוץ התיאור.
