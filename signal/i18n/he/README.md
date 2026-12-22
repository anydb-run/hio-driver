# hio_signal

ספריית hio לפיקוח על אותות תהליכים בין-פלטפורמיים, טעינה מחדש חמה וכיבוי מסודר.

בשכבה התחתונה, מערכות הפעולה השונות מספקות חוזה אותות אחיד דרך `hio_trait::SignalDriver`. על יסודו, `hio_signal` מסתיר את ההבדלים בין הפלטפורמות ומספק זרמי אותות רב-אותות קבועים, המתנה אסינכרונית חד-פעמית, זרם שליטה אחיד בשירותים `Control`, סימני טעינה מחדש וכיבוי ללא נעילה בין-חוטית, וכן פיקוח באמצעות קריאות חוזר המצוידות בסנכרון.

ברובד החוזה, עדכון-חם וכיבוי הם שתי קבוצות אותות הדדיות (mutually exclusive): ב-Unix, `SIGHUP` לעדכון-חם; ב-Windows, אירוע סגירת קונסולה לכיבוי. כך ששירות אחראי (daemon) לא יטעה לסו

קריאה ל-`watch_with`, `ShutdownFlag::watch` או `ReloadFlag::watch` מסיימת באופן סנכרוני את הרשמת מתאמי האותות של מערכת ההפעלה לפני החזרה. אם אות מגיע מיד אחרי החזרה, הוא יוסיף על ידי השרת (backend) לטור היד של היד, ולא יאבד בפרצת הזמן לפני הזימון הראשון של המשימה האסינקרונית.

## הערכת ביצועים

${ ./bench.md }

## מאפיינים מרכזיים

- הכתיבה ללא סינון לפי פלטפורמה: כתיבה אחידה פנימה `SignalDriver` ו-`SignalSet`; רק התכונה `chan` (כבויה ברירת מחדל) שולטת בגישור ערוצי `hio_chan`.
- המתנה רציפה ללא אובדן אותות: `Signal` ממשיך לאתח (latch) את האותות המנוקים לאורך כל זמן החיים; אירועים שהגיעו בין שתי קריאות `recv` יוחזרו מיד בהמתנה הבאה.
- זרם בקרה אחיד: `Control` מקבל אותות עדכון־חם וכיבוי יחד ב־`recv` יחיד, ומפרש אותם לפי סוג האות ל־`ControlEvent`; אם אות זהה נכלל בשתי הקבוצות, הוא יטופל כעדכון־חם。
- ניטור בין־רדיוזיות ללא נעילה: `ShutdownFlag` משתמש במצב אטומי של בת־סיבית אחת לתיעוד האם חל כיבוי ואיזה `SignalKind`; `ReloadFlag` משתמש במספר דור עולה מונוטונית המאפשר לרדיוזיות מרובות לשמור כל אחת צורר משלה לבדיקת עדכון־חם。
- פיקוח סינכרוני למניעת תנאי תחרות: פתיחת הפיקוח האחורי מתבצעת לפני יצירת המשימות; אם החוט הנוכחי אינו מפעיל את מפעיל `hio_exec`, הידית משוחררת מיד ומוחזר `SignalError::NoRuntime`.

## פריסת קבצים

| קובץ                | תוכן                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | סקירה ברמת החבילה וייצוא סמלים ציבוריים.                                          |
| `src/error.rs`      | הגדרת שגיאות `SignalError` והמרה ל-`io::Error`.                                     |
| `src/signal.rs`     | זרם אותות מתמשך `Signal`, המתנה אסינקרונית חד-פעמית וזרם בקרה אחיד `Control`.     |
| `src/flag.rs`       | דגל כיבוי `ShutdownFlag`, דור עדכון-חם `ReloadFlag`, שומר משימה `SignalWatch` וניטור קריאות-חזרה. |
| `src/chan.rs`       | גישור ערוצים בתכונה `chan`, הממיר אותות לזרמי `hio_chan`.                              |
| `examples/watch.rs` | הדגמה להרצת זרם בקרה אחיד, ניטור דורי עדכון-חם ודגל כיבוי על שרת מדמה.           |

## שימוש וממשק

```rust
//! הרצת זרם בקרת שירות אחיד על שרת מדמה דטרמיניסטי: שימוש ב-[`Control`] יחיד להפצת אירועי עדכון-חם וכיבוי,
//! מעקב דורי עדכון-חם בין-רדיוזיות באמצעות [`ReloadFlag`], ותיעוד אותות כיבוי באמצעות [`ShutdownFlag`].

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

/// גבול זמן ההמתנה של רדיוזיית הניטור לקבלת אות עדכון-חם.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // שני הדגלים הם מצבים אטומיים משותפים; רדיוזיית עבודה יכולה להשתמש בצורר עצמאי לניטור דורי עדכון-חם, תוך שהשולחן-הכלים ממשיך להחזיק
  // ביד הניטור; לקריאת הדור הראשוני לפני יצירת הרדיוזיה, כדי למנוע פספוס של עדכון-החם הראשון אם הרדיוזיה מוהה להתחיל.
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

  // יד בקרה יחידה מטפלת בשני סוגי אותות: קבלת עדכון-חם ממשיכה בריצה, קבלת כיבוי יוצאת.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // הרשמת האותות מושלמת באופן סנכרוני לפני `await` הראשון; אותות המגיעים מיד אחרי החזרה יועברו על ידי השרת ויטפלו ללא אובדן.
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

  // הזרקת אותות אחד־אחד והריצת השולחן־הכלים בין הזרקות, כדי שהכל זירוף יצפה בו בנפרד.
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

הדגמה מורצת על שרת מדמה דטרמיניסטי; הפלט בעל צורה דומה ל-`watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` הוא הדור שרדיוזיית הניטור צפה בו; אם ממתינים יותר זמן, יראה את עדכון־החם השני, ולכן עשוי להיות `Some(1)` או `Some(2)`.

## ממשק

### זרם אותות מתמשך

`Signal<D>` מספק `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ו־`close`。

- `open` בודק בקפדנות שהקבוצה אינה ריקה וכל האותות נתמכים על־ידי השרת הנוכחי, אחרת מחזיר `SignalError::EmptySet` או `SignalError::Unsupported` בהתאם。
- `open_supported` מחשב חיתוך בין הקבוצה המבוקשת ליכולות השרת; אם החיתוך ריק, מחזיר `SignalError::Unsupported`; `shutdown` מתאים ל־`SignalSet::TERM`, `shutdown_all` ל־`SignalSet::SHUTDOWN`, `reload` ל־`SignalSet::RELOAD`。

### המתנה אסינקרונית חד־פעמית

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ו־`reload` מצידקים את היד לאורך `await` יחיד ומשחררים אותו בחזרה או בביטול. `wait_any` בודק בקפדנות את קבוצת הקלט; פונקציות נוחות אחרות מסייפות אוטומטית לתת־קבוצה נתמכת על־ידי הפלטפורמה הנוכחית。

### זרם בקרת שירות אחיד

`Control<D>` מאחד קבוצת עדכון־חם אחת עם קבוצת כיבוי אחת תחת יד ניטור משותפת。

- `open` משתמש בשילוב כברירת־מחדל: `SignalSet::SHUTDOWN` לכיבוי, `SignalSet::RELOAD` לעדכון־חם。
- `with_set` מקבל שתי קבוצות מותאמות אישית; איחוד ריק מחזיר `SignalError::EmptySet`, ואם השרת אינו תומך באף אחד מהאותות מחזיר `SignalError::Unsupported`。
- `set` מחזיר את קבוצת האותות שצודקה בפועל。
- `recv` ממתינה לאירוע הבא, ומחזירה `ControlEvent::Reload` או `ControlEvent::Shutdown(SignalKind)`. אם לקבוצות יש חיתוך, אות משותף יטופל כ־`Reload`; על־כן יש לשמור על קבוצות מותאמות אישית כלא־חותכות, אחרת אות כיבוי ידרדר לעדכון־חם。
- `recv` מקבל `&mut self`; לא ניתן להפעיל שתי המתנות `await` בו-זמנית על אותה ידית, ומערכת הסוגים מבטיחה שהמפעיל ירשום רק מתריס אחד.
- `close` משחרר את יד הניטור。

### דגלי כיבוי ועדכון־חם בין־רדיוזיות

`ShutdownFlag` מספק את `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, וכן את `watch`, `watch_shutdown` ו-`watch_shutdown_all` הקשורים למפעיל הנוכחי.

`ReloadFlag` הוא מד דורי מונוטוני המספק `new`, `epoch`, `trigger`, `changed`, `watch` ו־`watch_set`. `changed(&mut seen)` מעדכן את הצורר ומחזיר `true` כאשר הדור קודם; רדיוזיות מרובות המחזיקות צוררים משלהן יכולות לצפות באופן עצמאי באותו עדכון־חם, ומספר עדכונים שהגיעו בין שתי בדיקות ייחברו לצפייה אחת, אך ערך הדור לא יאבד。

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ו-`watch_control_with` מחזירים `SignalWatch`. `watch_control_with` מפעיל קריאה חוזרת לפי `ControlEvent`, שקולה לפתיחה סינכרונית של `Control` ולאחר מכן העברה אירוע-אירוע. בעת ההרס, `SignalWatch` מנתק את המשימה אך משאיר את הפיקוח פעיל; ניתן גם לקרוא ל-`cancel`, `abort` או `is_finished` כדי לבטל את ההגנה באופן פעיל ולבדוק את המצב.

### גישור ערוצים

לאחר הפעלת התכונה `chan`, ניתן להעביר אותות כזרמים אסינכרוניים של `hio_chan`.

- `watch_to_chan` פותח קבוצת אותות וכותב כל `SignalKind` אל `MAsyncTx` שמספק הקורא.
- `watch_chan` מחזיר `SignalKindChan`, כלומר `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` מחזיר `ControlChan`, כלומר `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` ו-`watch_shutdown_all_close` מחזירים גם ידית פיקוח וגם ידית לסגירת ערוץ, להודיע לצד התחתון בעת הכיבוי; מסירת האות הראשונה, שגיאה בצד האחורי או ביטול/הפסקת הפיקוח יפעילו שידור סגירה.

לאחר שכל הצד המקבל משחרר את הידיות או קורא ל-`SignalWatch::cancel`/`abort`, משימת ההעברה מסתיימת במסירה הבאה.

### שגיאות

`SignalError` מבדיל בין ארבעה סוגי מצבים: `Io` מעביר בשקיפות שגיאות מערכת תחתונות, `EmptySet` מצביע על קבוצת אותות ריקה, `Unsupported` מצביע על כך שהצד האחורי אינו תומך באות המבוקש, ו-`NoRuntime` מצביע על כך שהחוט הנוכחי אינו נמצא בהקשר הביצוע של `hio_exec`; כמו כן, מיושם `From<SignalError> for io::Error`.

## פרטי הערכת הביצועים

${ ./bench/detail.md }
