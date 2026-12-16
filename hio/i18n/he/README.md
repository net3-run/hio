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

### אותות ו-Ctrl+C

`hio::signal` חושף זרמי אותות, המתנה חד-פעמית, עומסים חוזרים ונעילת סגירה, וכן קישור סמוי של Ctrl+C לזמן הריצה הנוכחי. `ShutdownFlag` רושם את Ctrl+C (`watch_ctrl_c_shutdown` כולל גם את `SIGTERM` של Unix) בנעילה הניתנת לשיתוף בין ליבות; לולאות פריימים שאינן יכולות להמתין נדרשות רק לבדוק את `hit` בין פריים לפריים.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // קריאה מחוץ לזמן הריצה מחזירה שגיאה, ואינה מצומצמת עוד ל-false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // שחזור המסוף, הדפסת סיכום ולאחר מכן יציאה.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: יצירת נעילה, בדיקה, קריאת סוג האות, הגדרה וביטול ידניים.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: הקשבה ל-Ctrl+C ולאותות הסגירה, בהתאמה, בזמן הריצה הנוכחי; רישום ההפצה בנעילה קיימת והחזרת `SignalWatch` של הממשק האחורי. קריאה מחוץ לזמן הריצה מחזירה שגיאה.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ביצוע קראוץ' פעם אחת בעת ההפצה הראשונה, בעוד שהמשימה נותרת שייכת לזמן הריצה הנוכחי.

`SignalWatch` בעת השלכתו מבטל רק את הידית; משימת ההקשבה נשארת פעילה יחד עם זמן הריצה. לצורך ביטול יש לקרוא ל-`abort` שלה.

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

### שרת HTTP

לאחר הפעלת התכונה `srv`, `hio::srv` קושר את `hio_srv` למפעיל הפלטפורמה הנוכחית ומספק את `Server::bind` ואת `with_ctrl_c` המשיגים באופן סמוי את זמן הריצה הנוכחי:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // הכתובת המאזינה נקשרת לליבת זמן הריצה, ונעילת Ctrl+C מותקנת יחד איתה.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: קישור לליבת זמן הריצה הנוכחית, לליבת רשת מפורשת או לנתב שכבר מאזין.
- `with_ctrl_c`: התקנת מעקב על Ctrl+C / `SIGTERM` שמופעל פעם אחת בלבד על ידי `serve`; שקול להעברת `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: החזרת `hio_srv::Server` שבה פרמטרי המפעיל מפורשים.
- `with_tls` ו-`serve_h3` מובאות בהתאמה באמצעות התכונות `srv-tls` ו-`srv-h3`.

### רמות חומרה

`ProfilePreset` כולל `Balanced`, `Latency`, `Throughput` ו`LowMemory`. `Runtime::profile` מחזיר את עומק ה-ring, `poll_mode`, `napi`, `page_byte` וכו' שהמפעיל קיבל בפועל; בקשות שנדחו על ידי הkernel מופיעות בערכי גיבוי, ולא כערכים המבוקשים.

### ייצוא חוזר של מודולים

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ו-`hio::tty` חושפים את סוגי ה-crate המתאים לפי התכונה הרלוונטית. `hio::rt` מספק את `Runtime`, `CoreCtx`, `run_each` וברית מחדל סטטיים לפלטפורמה (כולל `PlatWake`); תת-המודול `tuning` חושף קבוצות תזמון, התערבות וכוונון מצב ליבות; `hio::r#trait` מספק חוזי backend כגון `DriverCfg`, `PollMode` ו-`SetupTier`. `hio::time` מספק את `sleep`, `timeout`, `interval`, `TimerSlot` וקריאת שעון קיר; `hio::slab` מוסיף ייצוא מחדש של רשימות מקושרות חד-פעמיות, `WakerSlot`, `WeakHookList` וטור המתנה המאוחר; `hio::buf` מוסיף ייצוא מחדש של `ManagedBuf` ופרימיטיבי העתקה מאוגרים; `hio::sync` כולל את ערוץ השידור `watch`; `hio::topo` מספק גילוי טופולוגיה, רשימת ליבות זמינות וקישור ליבות. `hio::tcp` מספק גם את `listen`, `listen_reused`, `connect` ו-`connect_host`; `hio::idle`, תחת תכונת `idle`, מספק את `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ו-`idle_set_on`; `hio::dns`, תחת תכונת `tcp`, מייצא מחדש את `connect_happy` ו-`connect_happy_with`; `hio::tls` מייצא מחדש את `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ו-`ktls_compiled`; `hio::cert`, תחת תכונת `cert`, מאגד ומייצא מחדש את `hio_cert` ו-`hio_cert_trait`; `hio::signal` מספק גם את `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ו-`watch_ctrl_c*`. מגיבי גישה להקשר השריון וגושי התעוררות נלקחים כולם משרש ה-crate: `current_driver`, `current_net_core`, `current_resolver` (כולל צורת ה-`try_` שלהם) וכן `register_wake_hook` / `unregister_wake_hook`.

## שערות תכונות

| תכונה | נפתחת יחד | יכולת חדשה |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ברירת מחדל       | `macro`, `epoll`, `uring`       | `Runtime`, כינויים לפלטפורמה, נקודות כניסה למקרו ומעגל אירועים ברירת מחדל            |
| `macro`    | אין                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | אין                              | פרימיטיבי סנכרון בליבה יחידה של `hio::sync`                             |
| `mesh`     | אין                              | שיבוץ בין־ליבות של `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | ערוצים בלוקיים ואסינכרוניים של `hio::chan`                           |
| `net`      | מפלס אחורי `net`                      | בסיס שקעים של `hio::net`                                |
| `tcp`      | `net`                           | זרמי TCP והאזנות של `hio::tcp`                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` — האזנה מקובצת וצפופה ל-TCP כבוי (ללא עלות בנתיב החם) |
| `udp`      | `net`                           | דאטגרמות ושליחה/קבלה בלטים של `hio::udp`                          |
| `uds`      | `net`                           | שקעי דומיין Unix של `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | פרסר של `hio::dns`                                    |
| `fs`       | מפלס אחורי `fs`                       | קבצים אסינכרוניים של `hio::fs`                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` — זרמי TLS בממשק המשתמש                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | חוזה מטמון תעודות דינמי וטעינה בליבה יחידה של `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | פירוק TLS במערכת ההפעלה, כרצון, לאחר החתימה                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | לקוח HTTP של `hio::req`                               |
| `req-json` | `req` | גוף בקשת JSON |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` — שרת HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` — תוכנת ביניים כללית ל-HTTP                          |
| `srv-tls`  | `srv`、`tls`                   | צימוד TLS צד שרת                                      |
| `srv-h2`   | `srv`                           | שרת HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | שרת HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | שרת TLS המנתח תעודות דינמית לפי SNI                      |
| `signal`   | `hio_signal`、backend `signal`  | `hio::signal` זרם אותות                                 |
| `shm`      | `hio_queue`                     | זיכרון משותף `hio::shm`                                  |
| `watch`    | מפלס אחורי `watch`                    | ניטור תיקיות והצמדות של `hio::watch`                          |
| `proc`     | מפלס אחורי `proc`                     | תהליכי משנה של `hio::proc`                                   |
| `tty`      | מפלס אחורי `tty`                      | מידע מסך של `hio::tty`                                  |
| `ext`      | `hio_fs`                       | פונקציות נוחות להרחבת מערכת קבצים `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | מפלס אחורי bare-metal                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | כולל `srv-h2`/`srv-h3`/`srv-cert`, אך ללא `mock` ו-`bare` |

עבור `target_os = "none"` ניתן לקמפל את הפרוסים `bare`、`net`、`fs`、`watch`、`proc`、`tty` ו-`shm`; ה-`Runtime` הייעודי למארח וכן שכבות המארח `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` אינן זמינות — הפעלתן מונעת קימפול (`unresolved import` או `std` חסר).
