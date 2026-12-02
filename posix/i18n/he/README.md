# hio_posix

הבסיס המשותף ל־POSIX של hio runtime — אוסף היכולות הבסיסיות של Unix המשותפות ל־backends של Linux ו־macOS: ניסוי חוזר לקריאות מערכת, כתובות ואופציות של שקיות, שקיות תחום Unix, קריאות מערכת למערכת הקבצים ומיפוי אותות. חיפוש טופולוגיה ייחודי ל־Linux, מנוע אותות, סריקת תיקיות בצביר, יצירת תהליכים ומעקב קבצים נמסרים עִי [hio_linux_sys](https://docs.rs/hio_linux_sys); החלקים הניתנים להעברה של מיפוי זיכרון משותף וקידוד סביבת תהליך־בן נותרים כאן; בריכת קבצים חוסמת וחוזה קבצים גנרי נמסרים עִי [hio_fsblock](https://docs.rs/hio_fsblock).

ל־backends של שתי מערכות ההפעלה יש לולאות readiness שונות, אך קריאות המערכת הבסיסיות כמעט זהות. ריכוז הקוד במיקום אחד מאפשר לכל backend לשמור רק על מנגנון השלמתו; הבדלי ההתאמה ל־kernel מבוטאים במרכז עִי ענפי `cfg`.

## מאפיינים מרכזיים

- קידוד חד־פעמי של כתובת שקית: `SockAddrBuf` תומך הן בכתובת באורך קבוע של Linux והן ב־`sin_len` prefix של Darwin; bind, connect, accept ואיתור שם משותפים.
- הסרת שלוש העתקים של קוד שקיות תחום Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` מטפלים באופן אחיד בנתיבי קבצים, במרחב השמות האבסטרקטי של Linux ובזיהוי שקיות נותרות.
- מיפוי אותות מאוחד: ההמרה בין מספרי אותות POSIX ל־`SignalKind` מתוחזקת במיקום אחד בלבד. מתקן `sigaction` של Linux, חלונות descriptor לעורר והרשומה ברמת התהליך נשמרים ב־hio_linux_sys; `kqueue` של macOS שומר על מנגנון ההתקנה והעברתו עצמו.
- זיכרון משותף ניתנה להעברה: `PosixShm` מאחד את מיפוי `MAP_SHARED`, בדיקת אורך אובייקט הגיבוי, איסוף ושחרור descriptors; דרך היצירה נשארת בכל backend.
- בסיס תהליך־בן: `encode_env_pair` / `build_envp` מבצעים קידוד סביבה לפני fork או `posix_spawn`; `proc_kill` משדר אותות סטנדרטיים באופן אחיד.
- רשומת hook חלש: `AuxList` משתמש ב־`WeakHookList` של [hio_slab](https://docs.rs/hio_slab) לאחסון hook־י ריקון; בכל סיבוב, hook־ים חיים מועלים ל־`Rc` ומסורים לצד הקורא; callback־ים מתבצעים לאחר סיום ההשאלה, ומותרת כניסה מחדש ללולאה; hook־ים מתים נחתכים באותו ריקון.

## שעור תכונות

| שם תכונה     | מפעילה גם | יכולות חדשות                                                               |
| ------------ | -------- | -------------------------------------------------------------------------- |
| תכונה ריקה כברירת מחדל | אין | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net`        | אין      | `SockAddrBuf`, `sock_name`, אופציות שקית במספר שלם, הגדרה לא־חסומה, עזר ל־listen ו־`sock_fionread` מפורש |
| `tcp`        | `net`    | `iov_dst` ו־`class_for_hint`                                              |
| `udp`        | `net`    | אופצית קליטה של קטגוריית תזרים datagram                                       |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                    |
| `fs`         | אין      | עזרים POSIX: פתיחה/סנכרון/הקצאה מראש/advisory/נעילת טווח/קישור            |
| `signal`     | אין      | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                          |
| `shm`        | אין      | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`          |
| `proc`       | אין      | `encode_env_pair`, `build_envp`, `proc_kill`                              |

במטרות שאינן Unix לא מתורגם מודול כלל; ה־crate עדיין נבנה בהצלחה, לשימוש בבדיקת slices בכל workspace.

## פריסת קבצים

- `src/lib.rs`: ארגון מודולים ושעור תכונות.
- `src/err.rs`: תפיסת שגיאות, ניסוי חוזר להפרעה עִי אותות ויצירת פרמטרים שגויים.
- `src/aux.rs`: רשומת hook־י השלמה עזרית `AuxList` (ברמה התחתונה: `hio_slab::WeakHookList`) ואיסוף רשימת העוררות.
- `src/guard.rs`: עזרים ל־descriptor גולמי — `check_raw_fd` ו־`set_cloexec`.
- `src/net.rs`: כתובות שקיות, איתור שם, אופציות במספר שלם והדרת גודלי שליחה/קליטה.
- `src/uds.rs`: כתובות שקיות תחום Unix, פתיחה, bind ואיסוף קבצים נותרים.
- `src/fs.rs`: עזרים לקריאות מערכת של קבצים ותיקיות ב־POSIX.
- `src/signal.rs`: מיפוי בין מספרי אותות POSIX לסוגי אותות, משותף ל־backends ול־hio_linux_sys.
- `src/shm.rs`: מיפוי `MAP_SHARED` ואיסוף descriptors של זיכרון משותף.
- `src/proc.rs`: קידוד סביבת תהליך־בן ושליחת אותות.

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

`SockAddrBuf` מכיל הן כתובת באורך קבוע של Linux והן `sin_len` prefix של Darwin; `from_addr`, `as_ptr`, `addr_len` ו־`to_addr` מכסים את bind, connect, accept ואיתור שם.

### ניסוי חוזר לקריאות מערכת

`retry_eintr` רץ מחדש את ה־closure כאשר מוחזר `EINTR`; `retry_eintr_size` מטפל בקריאות מערכת המזדויות `isize`; שגיאות אחרות מוחזרות מיד כ־`IoError`; `interrupted` ו־`would_block` משמשים להבחין בין ניסוי חוזר למוכנות.

### עזר descriptors

`check_raw_fd` דוחה descriptor סגור לפני העברתו ל־kernel; `set_cloexec` מסמן את ה־descriptor כ־close־on־exec.

### רשומת hook חלש

`AuxList` מרשם hook־י ריקון דרך `Weak<dyn AuxDrain>`; `register` מוסיף, `reclaim_idle` חותך פריטים מתים לפי קיבולת, `has_idle_capacity` מאפשר לולאת אירועים להחליט אם נדרש ריקון.
