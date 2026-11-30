# hio

ממשק רץ אסינכרוני במודל רדף-לכל-ליבה. האפליקציה תלויה רק בקראטה יחיד זה; מצע הפלטפורמה נבחר סטטית בשלב תרגום: Linux משתמש ב-io_uring או ב-epoll, macOS ב-kqueue, Windows ב-IOCP, וליבה-בארה ב-ring השלמות שמספקת הלוח.

שכבות נפתחות לפי דרישה: רשת (TCP/UDP/UDS), קבצים, DNS, TLS, לקוח HTTP, אותות, טיימרים, אדמינה בין-ליבות וערוצים. אין גניבת עבודה גלובלית ואין מצב משותף בין-ליבות; כל ליבה מחזיקה את המפעיל, אגף הביפרים וצבר המשימות שלה, ושיתוף פעולה בין-ליבות מתבצע רק באמצעות הודעות והתעוררות.

## מאפיינים מרכזיים

- תלות יחידה: האפליקציה כותבת רק `use hio::...`, המפלס האחורי וחבילות התחום נספרים סטטית באמצעות תכונות, ובחירת הפלטפורמה אינה נכפת על כל קריאה.
- ייחוד לכל ליבה: `Runtime` אחד מגייס ליבה אחת, המשימות אינן מחובות להיות `Send`, המפעילים, אגפי הביפרים והצברים אינם חורגים מהרדף.
- כינאוים סטטיים של הפלטפורמה: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` קשורים למערכת היעד בשלב תרגום, וקוד העסק נמונורפיזצ'ה בהתאם.
- רמות חומרה: `RuntimeBuilder` מנתב את עומק ה-ring, מצב המתנה ומגבלת אגף החסימה מתוך הגדרות מוקדמות וחקירת חומרה, ו`Runtime::profile` מדווח את הערכים המעמדים בפועל.
- נקודת כניסה דו־מודוסית: `Runtime::block_on` מונע ידנית, `#[hio::main]` ו־`#[hio::test]` מספרים בשלב הקומפילציה כניסה בעבור ליבה יחידה או ליבות סימטריות.
- תכונות אורתוגונליות: רשת, קבצים, DNS, TLS, HTTP, אותות, ערוצים, רשת בין-ליבות – כל אחת בשער נפרד; שכבות שלא נפתחו אינן נכנסות לתרשים התלויות.
- ממשק ליבה-בארה: תחת `target_os = "none"` מתרגם עם `#![no_std]` + `alloc`, שומר על סוגי הדומיין, ומוריד את ה`Runtime` היועוד למוסד.

## שימוש וממשק

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // בניית רץ ליבה-יחידה, לולאת האירועים קשורה לרדף הנוכחי.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // המשימות אינן מחובות להיות Send, ויכולות לכבוש מצבים יחיד-רדף כמו Rc ו-RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### רץ ליבה-יחידה

`Runtime::new` בונה בהגדרת ברירת המחדל; כאשר יש צורך לציין מוצע, רמה או קיפוי ליבה – משתמשים ב`RuntimeBuilder`.

- `RuntimeBuilder::new`: ברירת המחדל `Backend::Auto`, `ProfilePreset::Balanced`, ללא קיפוי ליבה.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ו`Iocp`; ציין לולאה שאינה נתמכת על ידי הפלטפורמה הנוכחית גורם ל`build` להחזיר `Unsupported`.
- `preset` / `profile`: בחירת רמה, או התקנת `HardwareProfile` מונבח ישירות.
- `pin_cpu` / `pin_li` / `numa_local`: קיפוי ליבה לוגית בודדת, קבוצת ליבות, או צומת NUMA הקרוב ביותר.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: גלגל הזמן וגיאומטריית ה-ring.
- `build`: יוצר `Runtime`; פולאין או רישום שנדחו על ידי הkernel יופעלו בערכי גיבוי, ו`profile` מדווח את הערכים המעמדים בפועל.

`Runtime` מספק:

- `block_on`: מניע future ברדף הנוכחי, ומתקין שערון מפעיל פעיל בעת הכניסה.
- `spawn` / `spawn_in`: מקבעים משימת `!Send` לצבר אדמינה של הליבה הנוכחית, ומחזירים `JoinHandle` המתנה.
- `spawn_blocking`: נותן לסגירה חוסמת לאגף רדפי עבודה באיחור של הליבה הנוכחית.
- `set_group_share` / `group_share`: התאמת חלק ההוגנות של צבר האדמינה.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: קריאת המפעיל, היכולות, הרמה והידית להתעוררות של הליבה הנוכחית.
- `current_driver` / `try_current_driver`: איסוף מפעיל הליבה הנוכחית מתוך הרץ.

### רב-ליבות ונקודות כניסת מקרו

`run_each` מקים `Runtime` קשור לכל ליבה, מריץ סימטרי על אותה סגירה, ולבסוף אוסף תוצאות לפי סדר הליבות.

```rust
use hio_trait::Placement;

// 4 ליבות, כל אחת מחזירה את האינדקס שלה.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ו־`#[hio::test]` מיוצאים מחדש על־ידי [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) תחת תכונת `macro`. ברירת המחדל היא `mode = "master"`; ב־`mode = "each"` כל ליבה מריצה עותק משלה, ומחזירה את הערך של ליבה 0.

```rust
use std::io;

// עימוד נקודת כניסה לליבה יחידה בשלב תרגום.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### רמות חומרה

`ProfilePreset` כולל `Balanced`, `Latency`, `Throughput` ו`LowMemory`. `Runtime::profile` מחזיר את עומק ה-ring, `poll_mode`, `napi`, `page_byte` וכו' שהמפעיל קיבל בפועל; בקשות שנדחו על ידי הkernel מופיעות בערכי גיבוי, ולא כערכים המבוקשים.

### ייצוא חוזר של מודולים

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ו־`hio::tty` חושפים סוגים מה־crate המתאים לפי תכונה. `hio::time` מספקת `sleep`, `timeout` ו־`interval`; `hio::topo` מספקת גילוי טופולוגיה, רשימת ליבות זמינות וקישור ליבה.

## שערות תכונות

| תכונה | נפתחת יחד | יכולת חדשה |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ברירת המחדל | `macro` | `Runtime`, כינויי פלטפורמה ונקודות כניסת מקרו |
| `macro`    | אין                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | אין                              | פרימיטיבי סנכרון בליבה יחידה של `hio::sync`                             |
| `mesh`     | אין                              | שיבוץ בין־ליבות של `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | ערוצים בלוקיים ואסינכרוניים של `hio::chan`                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | מפלס אחורי `net`                      | בסיס שקעים של `hio::net`                                |
| `tcp`      | `net`                           | זרמי TCP והאזנות של `hio::tcp`                              |
| `udp`      | `net`                           | דאטגרמות ושליחה/קבלה בלטים של `hio::udp`                          |
| `uds`      | `net`                           | שקעי דומיין Unix של `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | פרסר של `hio::dns`                                    |
| `fs`       | מפלס אחורי `fs`                       | קבצים אסינכרוניים של `hio::fs`                                   |
| `tls`      | `hio_tls/ktls`                  | זרם TLS של `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | לקוח HTTP של `hio::req`                               |
| `req-json` | `req` | גוף בקשת JSON |
| `signal`   | `hio_signal`                    | זרם אותות של `hio::signal`                                 |
| `shm`      | `chan`                          | זיכרון שיתופי של `hio::shm`                                  |
| `watch`    | מפלס אחורי `watch`                    | ניטור תיקיות והצמדות של `hio::watch`                          |
| `proc`     | מפלס אחורי `proc`                     | תהליכי משנה של `hio::proc`                                   |
| `tty`      | מפלס אחורי `tty`                      | מידע מסך של `hio::tty`                                  |
| `ext` | `fs`, `net` – הרחבות | אפשרויות קבצים ו-socket מורחבות |
| `pass` | `uds` | העברת מזהה Unix domain |
| `bare`     | `hio_bare`                      | מפלס אחורי bare-metal                                             |
| `full` | הכל | עימוד מלא |

`target_os = "none"` מאפשר רק את החיתוכים `bare`, `net`, `fs` ו`watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ו`mock` היועודים למוסד אינם זמינים על ליבה-בארה, והפעלתם תיתן אבחנה ברורה באמצעות `compile_error!`.
