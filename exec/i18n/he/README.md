[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

גלען התזמון של ליבה אחת ב־hio. חוט מערכת הפעלה אחד שולט בליבת פעולה אחת בלבד; משימות, תורים מוכנים, גלגל תזמון ובריכת חסימה – כולם שייכים לחוט זה. מסלול התזמון החם אינו נעול ואינו מנפיק פקודות אטומיות.

הוא מספק לשכבות העליונות שלוש יכולות: יצירה והערכה של משימה, הערה משימה לפי יעד זמן, ומסור מסורות חסימה לחוטי ליבה חיצוניים. אירועי השלמה מוזרמים על־ידי הדריבר של הקורא, ולכן אותו גלען פועל הן בדריברי פלטפורמה אמיתיים והן במערכת בדיקות דטרמיניסטית מבוססת זיכרון טהור.

## תכונות מרכזיות

- ספירת התייחסויות מוטה: כותרת משימה של 56 בתים משתמשת בספירה רגילה בליבת המהנה; רק העוררים המשוערים בין־ליבות עושים שימוש בספירה מרוחקת. הערה מקומית, העתקה ושיחרור – כולם קריאה/כתבה רגילה。
- משימה אינה מחזיקה התייחסויות: משימה שמופעלת דרך הקשר ליבתי רוקמת רק את המזהה של החוט והקשר שבה שייכת, ומפחיתה ספירה אחת ביצירה ואחת בשיחרור; תיבת המייל נפתחת לפי המזהה רק כאשר הצ'ק חוזר.
- תור מוכן ללא הקצאה: טבעת קבועה של 2 KB תמיד ב־L1, בנוסף תא "הערה אחרונה" ורשימת יובן פרזיטית שמשחזרת שדות מכותרת המשימה. לאחר שעומס שופך מתפוגג, התור חוזר לתפס קבוע.
- תזמון בזמן קבוע: גלגל תזמון של ארבע רמות עם 64 תאים במפת־סימנים תופס 4 KB סה"כ; יעד הזמן הבא נקבע בשלב אחד – סיבוב המפה ומניית אפסים בזנב; תאים ריקים מדולגים כולם。
- אשף זיכרון פנוי: צמיד אשף בתדר 1 Hz מתקדם יחד עם הלולאה; טבלאות תאים, בריכות מטמון או דריבר יכולים באמצעותו להחזיר זיכרון פיזי פנוי, ללא משימת תזמון ייעודית。
- הפעלה מעוכבת של בריכת חסימה: חוט עובד נוצר רק בעת משימת החסימה הראשונה; לאחר תום זמן לחוסר פעילות החוט יוצא מעצמו. ליבות שלא משתמשות בחסימה אינן מותירות חוטים עודפים。
- סגירה מסודרת: הריצן תחילה סוגר את האות השורש, אחר כך מבטל משימות פעילות, מאפס את גלגל התזמון, מחבר חוטי עובד, ובסוף משחרר את הדריבר. הערות מאוחרות פוגעות רק באות סגור.

## פריסת קבצים

| קובץ                    | תוכן                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | תקציר ברמת החבילה וייצוא הממשקים הציבוריים.                  |
| `src/task.rs`           | כותרת משימה, ספירה מותה, אוטומט מצבים ומפתח משימה גולמי.     |
| `src/waker.rs`          | טבלאות הערה דו־מסלול, עורר משולב ותיבת הצ'קים בין־ליבות.     |
| `src/queue.rs`          | טבעת מוכנים, רשימת יובן, תקציב שיתופי והקשר ליבתי.           |
| `src/timer.rs`          | גלגל תזמון, קצוות שינה ותום־זמן, תזמון מחזורי וצמדי אשף.     |
| `src/blocking.rs`       | בריכת חוטי חסימה שנבנית לפי הצרכן ויוצא בחוסר פעילות.        |
| `src/exec.rs`           | לולאת הריצן, שעון מערכת וסדר הסגירה.                         |
| `src/join.rs`           | מפתח חיבור משימה והרחבות תוצאה.                              |
| `src/error.rs`          | סיבות כישלון משימה.                                          |
| `examples/exec_loop.rs` | הדגמה מלאה: הפעלת משימות, ויתור, תזמון, חסימה וניקוי בסגירה. |

## שימוש וממשקים

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

לדוגמה מלאה ראו `examples/exec_loop.rs`, הפועלת על מערכת בדיקות דטרמיניסטית.

## ממשקים

### ריצן

`Executor<D, C = SystemClock>` קושר קשר ליבתי לדריבר אחד.

- `new`, `with_driver_clock`, `with_clock`: בנייה בשעון מערכת, בשעון הדריבר עצמו, או בשעון произвол, בהתאם.
- `driver`, `ctx`, `local_wake`, `enter`: שליפת הדריבר, הקשר הליבתי, מפתח ההערה של הלולאה, או כניסה להקשר.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: הפעלת משימה, הגשת עוצרת חסימה, והגדרת קונפיגורציה לפני יצירת הבריכה.
- `register_reclaim`, `unregister_reclaim`: הוספה/הסרה של צמדי אשף בתדר 1 Hz.
- `block_on`：מניע את ה-future השורש. בכל סיבוב, תחילה מנקים את הטוקנים הבין-ליבות, מקדים את גלגל הזמן ובת הפינוי, ומריץ סיבוב תקציב שיתופי אחד; במסלול המהיר לליבה בודדת, כל עוד לתור המקומי, לטוקנים המתוחים או להערת ה-root יש עבודה, עוברים ישירות לסיבוב הבא; רק כאשר כולם ריקים, ממתינים. כאשר אין טיימרים ו`has_dirty_reclaim()` של הנהג מחזיר שקר, עוברים `None` לחסימה ללא גבול; אחרת, מתינה מוגבלת לפי הדדליין הקרוב ביותר. בדיקת תור מקומי ריק קוראת רק את ספירת האורך, ללא סריקת טבעת המוכנים. כניסה חוזרת בתוך ה-future אותו הוא עצמו מניע תעורר שגיאה מיידית.
- מבצע `Clock` ו־`LocalSpawn`; הפירוק סוגר אותות, מבטל משימות, מחבר חוטי עובד ומשחרר את הדריבר בסדר קבוע.

`SystemClock` מאונח ב־`Instant`; הקריאה היא ננו־שניות מונוטוניות, ללא תחשבון זמן שנת מערכת.

### הקשר הליבתי והמשימות

`CoreContext` מחזיק את התור המוכן, את טבלת המשימות הפעילות, את גלגל התזמון, את תיבת הצ'קים בין־ליבות ואת בריכת החסימה.

- `new`, `with_now_ns`: יצירה מאפס או מקריאה נתונה.
- `enter`: כניסה להקשר עד פירוק השומר; `spawn`: הפעלת משימה.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ביצוע סיבוב תקציב שיתופי, ריצה עד מנוחה, או טיפול בצ'קים מרוחקים בלבד.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: הקדמה ושאילתה של ציר הזמן.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` הוא תור מוכן ללא הקצאה, המספק `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ושאלת אורך; `drive_budget` מחזיר `DriveStat { polled, has_more }`. הצורה הקבועה מתוארת על־ידי הקבועים `L1_RING_CAP`, `LIFO_STREAK_MAX` ו־`COOP_BUDGET`.

`spawn_local` ו־`try_spawn_local` מפעילים משימה בהקשר הכניסה הנוכחי; `yield_now` מוותר פעם אחת וממסר את ההזרמה לצד ה־FIFO. `RawTask` ו־`LocalWakeHandle` מספקים תזמון, ביטול, הערה וחיבור ברמת המשימה; `TaskSched` הוא חוזה המזמון שמובל עם המשימה, `TaskHdr` הוא כותרת משימה קבועה של 56 בתים, ו־`current_owner_id` מחזיר את מזהה המהנה של החוט הנוכחי.

`JoinHandle<T>` מבצע `Future<Output = io::Result<T>>`, ומספק `is_finished`, `cancel`, `detach` ו־`abort`. `JoinResultExt` מספק על התוצאה `exec_error`, `is_cancelled`, `is_panicked` ו־`unwrap_or_cancel`, ומאפשר להבחין בין ביטול לקריסה.

### תזמון

`TimerWheel` הוא גלגל תזמון של ארבע רמות מפת־סימנים; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` מכסים תלייה, ביטול, הקדמה ושאילתה; `TOTAL_SLOT`, `WHEEL_SPAN` ו־`NS_PER_TICK` מתארים את הסולם הקבוע.

`sleep` ו־`sleep_until` מחזירים `Sleep` המכיל `TimerNode` מובנה, ללא הקצאת זיכרון; `timeout` ו־`timeout_at` מחזירים `Timeout<F>` ומדווחים `Elapsed` בעת תום זמן; `interval` מחזיר `Interval`, ו־`tick` מתקדם לפי מחזור ומדלג על קצבים מצטברים. `Deadline` מקבל `Instant` או קריאה בננו־שניות.

`register_reclaim`, `try_register_reclaim` ו־`unregister_reclaim` מנהלים צמדי אשף 1 Hz בהקשר הכניסה, במחזור `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` מדווח מספר צמדים שהופעלו ומספר צמדים שהונצו סיבוב אחד.

### בריכת חסימה

`BlockingPool` יוצר את חוט העובד הראשון רק ב־`spawn` הראשון; חוט שפוגע ב־`idle_timeout` יוצא מעצמו.

- `new`, `with_wake`: יצירה ללא או עם מקור הערת לולאה.
- `spawn`: הגשת עוצרת והחזרת `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ניטור ספירות או סגירת הבריכה.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: גבול ברירת מחדל `DEFAULT_MAX_THREAD`, חוסר־פעילות ברירת מחדל `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` מבצע `Future<Output = io::Result<R>>`, ומספק `is_finished`, `cancel` ו־`abort`; זריקת המפתח מבטלת את המשימה.
- `spawn_blocking` ו־`try_spawn_blocking`: הגשת עוצרת להקשר הכניסה הנוכחי.

### הערה בין־ליבות ושגיאות

`WakeDrainQueue` היא תיבת הצ'קים בצד חוט המהנה; `set_remote_wake` מתקין מקור הערת לולאה; `WakeReturn` הוא מפתח היצרן המועבר לחוט הרחוק; `WakerRef` הוא עורר משולב שאינו מוסיף לספירה.

תיבת הצ'קים של כל הקשר ליבתי רשומה בטבלת רישום חלקית לפי חוט המהנה ומזהה הקשר; מפתח היצרן נלקח לפי המזהה רק כאשר צ'ק משימה חוזר. התיבה מתבטלת רק בנעילה; צ'קים מאוחרים משוחררים במקום על־ידי השולח.

`ExecError` מבחין בין ביטול משימה, קריסת משימה, חוסר ריצן וריצן נסגור, ומתהפך ל־`std::io::Error`.
