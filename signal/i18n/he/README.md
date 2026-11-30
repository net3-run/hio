[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

ספרייה רב-פלטפורמית לניטור אותות תהליךי, עדכון חם וכיבוי מנוהל עבור hio.

ברובד התחתון, מערכות ההפעלה השונות חושפות חוזה אותות אחיד באמצעות `hio_trait::SignalDriver`. מעליו, `hio_signal` מסתיר את הבדלי הפלטפורמות ומספק: זרימות אותות מתמשכות בערוץ רב, המתנה אסינקרונית חד-פעמית, זרם בקרת שירות אחיד `Control`, דגלי עדכון-חם וכיבוי בין-רדיוזיות ללא נעילה, וניטור קריאות-חזרה (callback) במצב מצויד בסנכרון.

ברובד החוזה, עדכון-חם וכיבוי הם שתי קבוצות אותות הדדיות (mutually exclusive): ב-Unix, `SIGHUP` לעדכון-חם; ב-Windows, אירוע סגירת קונסולה לכיבוי. כך ששירות אחראי (daemon) לא יטעה לסו

קריאה ל-`watch_with`, `ShutdownFlag::watch` או `ReloadFlag::watch` מסיימת באופן סנכרוני את הרשמת מתאמי האותות של מערכת ההפעלה לפני החזרה. אם אות מגיע מיד אחרי החזרה, הוא יוסיף על ידי השרת (backend) לטור היד של היד, ולא יאבד בפרצת הזמן לפני הזימון הראשון של המשימה האסינקרונית.

## עקרונות תכנון

- אין תרגום תנאי לפי פלטפורמה: החבילה אינה כוללת `#[cfg]`, וכל הקוד כתוב מול `SignalDriver` ו-`SignalSet` במאופן אחיד.
- המתנה רציפה ללא אובדן אותות: `Signal` ממשיך לאתח (latch) את האותות המנוקים לאורך כל זמן החיים; אירועים שהגיעו בין שתי קריאות `recv` יוחזרו מיד בהמתנה הבאה.
- זרם בקרה אחיד: `Control` מקבל אותות עדכון־חם וכיבוי יחד ב־`recv` יחיד, ומפרש אותם לפי סוג האות ל־`ControlEvent`; אם אות זהה נכלל בשתי הקבוצות, הוא יטופל כעדכון־חם。
- ניטור בין־רדיוזיות ללא נעילה: `ShutdownFlag` משתמש במצב אטומי של בת־סיבית אחת לתיעוד האם חל כיבוי ואיזה `SignalKind`; `ReloadFlag` משתמש במספר דור עולה מונוטונית המאפשר לרדיוזיות מרובות לשמור כל אחת צורר משלה לבדיקת עדכון־חם。
- צידוק סנכרוני למניעת מרוץ קריאות: פתיחת הניטור בשרת (backend) נעשה לפני יצירת המשימה; אם הרדיוזיה הנוכחית אינה פועלת תחת שולחן-הכלים `hio_exec`, היד נמסר מיד וחוזר `SignalError::NoRuntime`.

## פריסת קבצים

| קובץ                | תוכן                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | סקירה ברמת החבילה וייצוא סמלים ציבוריים.                                          |
| `src/error.rs`      | הגדרת שגיאות `SignalError` והמרה ל-`io::Error`.                                     |
| `src/signal.rs`     | זרם אותות מתמשך `Signal`, המתנה אסינקרונית חד-פעמית וזרם בקרה אחיד `Control`.     |
| `src/flag.rs`       | דגל כיבוי `ShutdownFlag`, דור עדכון-חם `ReloadFlag`, שומר משימה `SignalWatch` וניטור קריאות-חזרה. |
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
  let ctrl = exec.block_on(async {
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
- ביד נתון אמורה להיות בו־זמנית `recv` פעילה אחת בלבד; חוזה השרת רשם עורר אחד בלבד לכל יד。
- `close` משחרר את יד הניטור。

### דגלי כיבוי ועדכון־חם בין־רדיוזיות

`ShutdownFlag` מספק `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, וכן `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` הקושרים לשולחן־הכלים הנוכחי。

`ReloadFlag` הוא מד דורי מונוטוני המספק `new`, `epoch`, `trigger`, `changed`, `watch` ו־`watch_set`. `changed(&mut seen)` מעדכן את הצורר ומחזיר `true` כאשר הדור קודם; רדיוזיות מרובות המחזיקות צוררים משלהן יכולות לצפות באופן עצמאי באותו עדכון־חם, ומספר עדכונים שהגיעו בין שתי בדיקות ייחברו לצפייה אחת, אך ערך הדור לא יאבד。

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ו־`watch_control_with` מחזירים `SignalWatch`. `watch_control_with` קורא לקריאת־חזרה לפי `ControlEvent`, ומקביל לפתיחה סנכרונית של `Control` ואז העברה אירוע־אחרי־אירוע. `SignalWatch` בהרסו מנתק את המשימה ומשאיר את הניטור פעיל; ניתן גם לקרוא ל־`cancel`, `abort` או `is_finished` להורדה פעילה ובדיקת מצב。

### שגיאות

`SignalError` מבחין בארבעה מצבים: `Io` מעביר כשקיפות שגיאת מערכת תחתית, `EmptySet` מצוין קבוצת אותות ריקה, `Unsupported` מצוין שהשרת אינו תומך באות המבוקש, `NoRuntime` מצוין שהרדיוזיה הנוכחית אינה בתוך תיבת־הביצוע של `hio_exec`, ומממש `From<SignalError> for io::Error`。
