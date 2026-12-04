# hio_ctrl_c

ממשקי צ'ריפֿס, לולאות משחק או תוכניות רינדור בדרך כלל אינן יכולות לבצע `.await` באמצע מסגרת; כאשר התהליך מקבל `Ctrl+C`, הוא נקטל באמצע הפלט ולמצב הצ'ריפֿס אין זמן להשתקם.

`hio_ctrl_c` מותקן מאזין סיגנל חד-פעמי לרנטיימית של [hio](https://crates.io/crates/hio) ורשם `Ctrl+C` (וגם `SIGTERM` ב-Unix) ללולס ללא נעיל המשותף בין ליבות; קוד העסקה פשוט סוקר אותו יזמונית לאחר סיום כל מסגרת.

החלפת הסיגנל רק מותירה את תזמון היציאה; היא אינה בלעת את בקשת היציאה: לאחר זיהוי הסיגנל, הצורן מחליט בין שיקום הצ'ריפֿס, שמירת התקדמות או יציאה מיידית.

## שימוש

לדוגמה ראו [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

פקודת הרצאה: `cargo run -p hio_ctrl_c --example watch`

```rust
//! ! המתנה ל-Ctrl+C והדפסת התוצאה
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` חייב לרוץ בתוך רנטיימית hio; אם מוחזר `false` משמעו שאין רנטיימית נוכחית וההתנהגות המבררת של מערכת ההפעלה נשמרת ללא שינוי.

### סקר בתוך לולאת מסגרות

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // ציור מסגרת ואז בדיקה האם נקלט הפרעה
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` מבצע קריאת acquire חד-פעמית בלבד — ללא ייזום מחדש וללא נעילה — והוא בטוח להזמנה בכל מסגרת במסלול החם.

### הודעה בין-ליבתית

`flag()` מחזיר את `hio::signal::ShutdownFlag` הבסיסי; עלות קלאון היא הגברת ספירת הפניות אחת, והוא ניתן למסור ליבות הרצות אחרות או תהליים חוסמים לסקר.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // # העברת ה-flag לליבות אחרות שצריכות להיות מודעות ליציאה
  while !flag.hit() {
    // ...
  }
}
```

### ניקוי חד-פעמי לפני יציאה

`watch_with` קורא את הקלזור בעת קליטת הסיגנל הראשונה; מתאים לשקמת הצ'ריפֿס, שפיכת דיסק או הדפסת סטטיסטיקה; סיגנלים חוזרים אינם מפעילים שוב。

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // # שיקום הצ'ריפֿס ושמירת התקדמות
  }));
  // # לולאה הראשית
}
```

כאשר יש צורך לזכך גם `SIGTERM` של Unix, יש להשתמש ב-`watch_shutdown` או `watch_shutdown_with`.

## ממשק

### CtrlC

לולס מותאם-לקלאון ונקודת כניסה למאיין.

- `CtrlC::new()`: יוצר לולס שוֶׁלש (idle) ללא התקנת מטפל סיגנלים.
- `watch()`: מתקין מאיין `Ctrl+C` ברנטיימית hio הנוכחית; מחזיר האם ההתקנה הצליחה.
- `watch_shutdown()`: מוסיף מעקב אחרי `SIGTERM` של Unix; ב-Windows מותקן מעקב אחרי `Ctrl+C` בלבד.
- `hit()`: האם הלולס הוֹגה כבר על-ידי סיגנל או בקשה ידנית.
- `set()`: הגהה ידנית, שימושית לבדיקות, מקשים מותאמים אישית או העברה ממקורות יציאה אחרים.
- `flag()`: קלאון של `ShutdownFlag` הבסיסי, מיועד לסקירה על-ידי ליבות אחרות.

כל קריאה ל-`watch` / `watch_shutdown` מתקינה משימת מאין עצמאית, השייכת לרנטיימית הנוכחית, ששורדת לאורך חיי הרנטיימית.

### watch_with ו-watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

מתקין מאזין ברנטיימית הנוכחית ומבצע את `on_signal` פעם אחת בעת קליטת הסיגנל הראשון. הקלזור רץ במשימת הסיגנל ואסור לו לחסום; לניקוי אסינכרוני יש לעורר את משימות העסקה דרך ערוץ。

מחזר `false` כאשר אין רנטיימית hio נוכחית; המאין לא הותקן.

## היחס ל-hio::signal

הלולס שוחזר ישירות את `hio::signal::ShutdownFlag`; אין ערוץ או נעיל שני:

- `CtrlC` אינו אלא מעטפת דקה סביב `ShutdownFlag`, המטפלת באיתור דרייבר הרנטיימית הנוכחית בזמן `watch`.
- באר-הסיגנלים, הסרה של כפילויות והעוררות בין-ליבתית מסופקים עי `hio::signal`; קרט זה לא רשם שום מצב גלובלי.
- נתמכים Unix ו-Windows; מטרות אחרות מביאות לשגיאת הקומפּילציה.
