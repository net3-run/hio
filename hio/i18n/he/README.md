# hio

חזית של runtime אסינכרוני עם thread יחיד לכל ליבה. היישום תלוי רק ב-crate הזה; backend הפלטפורמה נבחר סטטית בזמן ההידור: Linux משתמש ב-io_uring או ב-epoll, macOS משתמש ב-kqueue, Windows משתמש ב-IOCP, וב-bare-metal משתמשים בטבעת ההשלמה שמספק הלוח.

שם החבילה ושם הספרייה הם שניהם `hio`. סימני חיווט כגון קבוצות תזמון, תגי סוגי ערוצים והמרות kTLS מסומנים כ-`#[doc(hidden)]`; חוזי backend כגון `DriverCfg`, `PollMode` נחשפים כעת דרך `hio::r#trait`, והמשטח הציבורי נקבע לפי המודולים שלהלן.

שכבות נפתחות לפי דרישה: רשת (TCP/UDP/UDS), קבצים, DNS, TLS, לקוח HTTP, אותות, טיימרים, אדמינה בין-ליבות וערוצים. אין גניבת עבודה גלובלית ואין מצב משותף בין-ליבות; כל ליבה מחזיקה את המפעיל, אגף הביפרים וצבר המשימות שלה, ושיתוף פעולה בין-ליבות מתבצע רק באמצעות הודעות והתעוררות.

## מאפיינים מרכזיים

- תלות יחידה: האפליקציה כותבת רק `use hio::...`, המפלס האחורי וחבילות התחום נספרים סטטית באמצעות תכונות, ובחירת הפלטפורמה אינה נכפת על כל קריאה.
- ייחוד לכל ליבה: `Runtime` אחד מגייס ליבה אחת, המשימות אינן מחובות להיות `Send`, המפעילים, אגפי הביפרים והצברים אינם חורגים מהרדף.
- כינויים סטטיים של הפלטפורמה: `PlatPlatform`, `PlatDriver` ו-`PlatTopo` נקושרים למערכת היעד בזמן ההידור, וקוד העסקי עובר מונומורפיזציה לפיהם; `PlatWake` הוא ידית ההתעוררות המוחזרת על ידי `local_wake`.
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
- `spawn` / `spawn_in`: מכניסים משימות `!Send` לקבוצת התזמון של הליבה הנוכחית ומחזירים `JoinHandle` שניתן להמתין עליו; קבוצות התזמון ורכיבי כוונון המכסה נלקחים מ-`hio::rt::tuning`.
- `spawn_blocking`: נותן לסגירה חוסמת לאגף רדפי עבודה באיחור של הליבה הנוכחית.
- `set_group_share` / `group_share`: התאמת חלק ההוגנות של צבר האדמינה.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: קריאת המפעיל, היכולות, הרמה והידית להתעוררות של הליבה הנוכחית.
- `current_driver` / `try_current_driver`: איסוף מפעיל הליבה הנוכחית מתוך הרץ.

### חוצץ קבוע

`hio::fs` חושף פעולות קריאה/כתיבה של חוצצים רשומים שכבר מיושמות ב-backend, והקורא אינו צריך למנות טיפוסי `io_uring`:

- `fixed_buf`: האם הדרייבר הנוכחי מקבע חוצצים רשומים; `epoll`, `kqueue` ו-IOCP מחזירים `false`, וב-bare-metal קבוצת החזיתות הזו אינה מסופקת.
- `register_buf_li` / `unregister_buf_li`: רושמים מקטע זיכרון רציף כחוצץ קבוע; במהלך הרישום אסור לשחרר או להקצות מחדש את מקטע הזיכרון הזה.

לאחר הרישום, `read_at` / `write_at` רגילים יעברו אוטומטית ל-`READ_FIXED` / `WRITE_FIXED` כאשר החוצץ כולו נמצא בתוך חריץ רשום כלשהו, בעוד חוצצים שנמצאים מחוץ לו ימשיכו במסלול הרגיל. העברות קבועות עדיין נושאות בעלות על החוצץ; כאשר future מבוטל, הדרייבר משמר את החוצץ עד להשלמה, ולכן אין צורך בממשק מצביעים גולמיים נוסף. סיבה נפוצה לכשל ברישום היא מגבלת ה-locked-memory של הקרנל; במקרה כזה `fixed_buf` עדיין `true`, ועל הקורא להחליט לפי ערך ההחזרה של `register_buf_li` אם להמשיך ברישום. `unregister_buf_li` הוא `unsafe`: יש להמתין שכל ההעברות הקבועות יסתיימו לפני ביטול הרישום.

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

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` ו־`hio::tty` חושפים את סוגי ה-crate המתאימים בהתאם לתכונה. `hio::rt` מספק `Runtime`, `CoreCtx`, `run_each` וכליאת פלטפורמה סטטיות; תת-מודול ה-`tuning` חושף התאמת קבוצות זימון, preemption ומצב ליבה; `hio::r#trait` מספק חוזי backend כגון `DriverCfg`, `PollMode` ו־`SetupTier`. `hio::time` מספק `sleep`, `timeout` ו־`interval`; `hio::topo` מספק גילוי טופולוגיה, רשימת ליבות זמינות וקישור ליבה. `hio::tcp` מספק כמו כן `listen`, `listen_reused`, `connect` ו־`connect_host`; `hio::idle` בתכונת `idle-poll` מספק `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ו־`idle_set_on`; `hio::dns` בתכונת `tcp` מייצא מחדש את `connect_happy` ו־`connect_happy_with`; `hio::tls` מייצא מחדש את `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` ו־`ktls_compiled`.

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
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` ניטור שרופי TCP ריק בצפיפות גבוהה (אפס עלות נתיב חם רגיל) |
| `udp`      | `net`                           | דאטגרמות ושליחה/קבלה בלטים של `hio::udp`                          |
| `uds`      | `net`                           | שקעי דומיין Unix של `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | פרסר של `hio::dns`                                    |
| `fs`       | מפלס אחורי `fs`                       | קבצים אסינכרוניים של `hio::fs`                                   |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` זרם TLS                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | לקוח HTTP של `hio::req`                               |
| `req-json` | `req` | גוף בקשת JSON |
| `signal`   | `hio_signal`、backend `signal`  | `hio::signal` זרם אותות                                 |
| `shm`      | `chan`                          | זיכרון שיתופי של `hio::shm`                                  |
| `watch`    | מפלס אחורי `watch`                    | ניטור תיקיות והצמדות של `hio::watch`                          |
| `proc`     | מפלס אחורי `proc`                     | תהליכי משנה של `hio::proc`                                   |
| `tty`      | מפלס אחורי `tty`                      | מידע מסך של `hio::tty`                                  |
| `ext` | `fs`, `net` – הרחבות | אפשרויות קבצים ו-socket מורחבות |
| `pass` | `uds` | העברת מזהה Unix domain |
| `bare`     | `hio_bare`                      | מפלס אחורי bare-metal                                             |
| `full` | הכל | עימוד מלא |

`target_os = "none"` מאפשר רק את החיתוכים `bare`, `net`, `fs` ו`watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ו`mock` היועודים למוסד אינם זמינים על ליבה-בארה, והפעלתם תיתן אבחנה ברורה באמצעות `compile_error!`.
