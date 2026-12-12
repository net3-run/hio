# hio_queue

רכיב התורים ללא נעילה והזיכרון השותף בין תהליכים בזמנית ההפעלה של hio. הוא מספק טבעות מוגבלות, העברה בקיבולת 1, תורי חלקים ללא גבול, רשימות מקשרות חדירה, וכן טבעות וסלבים מדורגים על מיפוי זיכרון שותף. צד ההעשרה מספק דגלי מצב משולש, איטי מודע לטופולוגיה, המתנה לכתובת בתוך תהליך, וכן דרייבי futex ו-wait-on-address בין תהליכים.

התורים משתמשים רק בפעולות אטומיות ובקריאות מערכת של הפלטפורמה, ואינם מחזיקים נעילה גלובלית. טבעות, תורי טיפה בודדת ותורי חלקים בתוך התהליך מתאחדים תחת ממשק `RawQueue`; המבוחר (selector) ולוגיקת ההמתנה אינם צריכים להבחין בין סוגי התורים.

## הערכות ביצועים

${ ./bench.md }

## מאפיינים מרכזיים

- בידוד שורות מטמון: `CachePad` יושב בהתאם לגודל שורת המטמון של הארכיטקטורה היעד (x86_64, aarch64, arm64ec, powerpc64 - 128 בתים); סמני (cursors) המייצר והצרכן נמצאים בשורות שונות, כדי למנוע שיתוף כוזב (false sharing).
- טבעות מוגבלות: מصفוי הטיפות (slots) של `SpscRing`, `MpscRing`, `MpmcRing` מסודרים לפי הקיבולת הלוגית; מספרי הכרטיסים (tickets) מדלגים על המיקומים הלא-מנוצלים בסוף כל סיבוב; המייצר בנתיב המהיר אינו קורא את סמן הצרכן. `SpscRing` ו-`LazySpscRing` תומכים בדחיפה והוצאה בצוותים (batch), `MpscRing` תומך בהוצאה בצוותים; `LazySpscRing` אינו מסיים זיכרון לטיפות לפני הכתיבה הראשונה.
- העברה בטיפה בודדת: `OneSpsc` משתמש בטיפה בודדת ובמיל מצב אטומי, `OneMpsc` ו-`OneMpmc` משתמשים בשיש טיפות ובמספרי כרטיס; הקיבולת הלוגית קבועה ב-1, האחסון מוטמע (inline) ואינו מסיים זיכרון מהגבעה (heap).
- תורי חלקים: `SpscSeg`, `MpscSeg`, `MpmcSeg` - הקיבולת ללא גבול. בלוקים של SPSC ו-MPSC הם 128 טיפות, בלוקים של MPMC הם 63 טיפות; בלוקים שהושלמו במלואם נכנסים לבריכת תחליפים, ובמצב יציב לא פונים שוב ושוב לממסר (allocator). כל טיפה ב-MPMC נושאת מצבים של `WRITE`, `READ`, `DESTROY`; הקורא האחרון שומר על שחרור בלוק שלם; המייצר תופס מספרי כרטיס באמצעות CAS, המייצר של הטיפה האחרונה הזמינה מציב את הבלוק העוקב לפני כתיבת הערך, והצרכן לוקח רק טיפות שנוצו (published), ולכן מייצר איטי שמחפש בלוק לא יעבור מעבר לבלוק שכבר שוחרר. MPMC ללא גבול כולל גם `MpmcShardSeg` מחולק לפי אשורי מייצרים: 16 נתיבי `MpmcSeg` עצמאיים, כל אחד שומר על פרוטוקול השחרור המלא; המייצרים והצרכנים אינם מתחרים על שורת הכרטיס האותה; הצרכן סורק רק נתיבים נעשבים לפי תרשים ה-`used`. נתיבי שברים מוצבים לפי צורך, כל נתיב שומר על 1 / 2 בלוקים תחליפיים; `MpscShardSeg` / `MpmcShardSeg` של נתיב ריק נעוה 1.2 KB / 0.9 KB (עומס `u64`), נתיב יחיד של `SegFifo` נעוה 2.0 KB / 1.4 KB; נתיבים בלתי-נעשבים אינם מסיימים בלוקי הודעה, כל נתיב נעשב מסיים קליפה של נתיב ובלוק ראשון רק בנתייה הראשונה (ב-`u64` - קליפה 512 בתים, בלוק 2072 / 1024 בתים).
- MPSC חדיר: `IntrusiveMpsc` שוקע את `MpscNode` בתוך עצמי העסק, נתייה היא `swap` אחד, הוצאה מחזירה `PopRes::Item`, `PopRes::Empty` או `PopRes::Busy`, ו-`drain_batch` מעבד צמתנים בצוותים.
- דגל העשרה: `AwakeFlag` שומר על שלוש מצבים: `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` מחזיר במיידת כשהיעד כבר ער, אם מצא שההעשרה של אחר עוד בדרך - ממתין לתפיסה להשלים, אם נסגה - תופס מחדש ומפעיל קריאת מערכת; `reset_to_idle` מחזיר את ההעשרה המתחרה עם השינה, כדי למנוע אובדן העשרה.
- שער שינה מאוחד: `SleepGate` אוסף יחד את מצב השער, מילוי שורת מטמון, וצירופי `light_barrier` / `heavy_barrier` - זמינים למבוחר, ליבת זמנית ההפעלה ולמבולבול ה-UI. המצבים: `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: לאחר תפיסה עוצר במצב `PENDING`, רק בהצלחת העשרה עובר ל-`SIGNALED`, כישלון חוזר ל-`ARMED`; לכן הצד שרואה תפיסה בדרך ממתין שהיא תושלם, ולא טוען שההעשרה שלא הועברה היא כבר הודעה. `AwakeFlag` מסיר את הביט של `NOTIFIED` כשההעשרה נכשלת, כך שניסיון חוזר לא ייחסם על ידי סימון קודם משלו.
- העברה חד-פעמית: `oneshot` מפרסם ערך והעשרה ב-`fetch_or` אחד; בצד הקלט קריאה בודדת מספיקה לקיחת הערך; תומך בבלוק, אסינכרוני, תעריב זמן ומבטל.
- איטי והשעה: `Backoff` ו-`BackoffCfg` מתקדמים לפי סדרי תקציב של סיבוב (spin) ו-yield; הערכים כברירת-מחדל נבחרים לפי הארכיטקטורה ומספר עורכי ה-CPU הזמינים; `set_cfg` מאפשר לחפות על הגדרה גלובלית. מודול `park` מספק בתוך התהליך: `wait`, `wait_timeout`, `wake_one`, `wake_all`, וכן `Doorbell` עם מחסום לא-סימטרי מצורף.
- ממשק תור גלוי: `RawQueue` מאחד דחיפה, הוצאה, ואילתת אורך וקיבולת; `RawSelectQueue` משתמש ב-`try_select` לקיחת טוקן, `read_token` להזזת אלמנט; יישום MPMC תופס טיפה בשלב select.
- טביעת האצבע של פריסת כותרת הזיכרון השותף מחושבת על-ידי FNV-1a מקומי; טבעות וסלב שותפים אינם משתמשים בספריית השה; `ihash` משמש רק למסך טבלת המתנה של סינמטולוגים בשמות ב-Windows.
- המתנה בין תהליכים: `OsSharedPark` מממש את `SharedPark` של [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs); macOS משתמש ב-`os_sync_wait_on_address`, Linux משתמש ב-`FUTEX_WAIT_BITSET` ועת תעריב של שעון מונוטוני. `ShmParkTable` ו-`ShmParkCtx` מניחים את טבלת ספירת המהמתנים במיפוי שותף, וממירים את ההזזה על-פי כתובת-הבסיס של המיפוי.
- טבעות וסלב בזיכרון שותף: `ShmSpscRing` ו-`ShmMpscRing` מציינים סומות פנימיות כהזזה במילים יחסית לכתובת-הבסיס של המיפוי; ניתן לצרף לתהליכים שונים בעגמ"מ שונים; `ShmPagedSlab` מספק קריאת תמונה (snapshot) באמצעות עמודות קבועים, תרשים בטים ו-seqlock דורי.

## שער אפיונים (feature gates)

| שם אפיון | פותח גם | יכולת חדשה |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm` | פותח את שתי הפריטים הבאים |
| `std` | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (רק Windows) | המתנה לכתובת בתוך תהליך ומבשר (`park`, `Doorbell`, `OsSharedPark`), העברה חד-פעמית `Oneshot`, המרה של `ShmError` ל-`std::io::Error`, וכן זיהוי איטי לפי מספר עורכי ה-CPU; טבלת המתנה של סינמטולוגים בשמות ב-Windows משתמשת ב-`ihash` |
| `shm` | מוסיף `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` וקבועי `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

כשסוגרים `std` (`--no-default-features`), כל החבילה מתקמפל ב-`#![no_std]` + `alloc`: טבעות בתוך תהליך, תורי טיפה בודדת, תורי חלקים, MPSC חדיר, `Backoff`, `AwakeFlag` ו-`ShmParkTable`/`ShmParkCtx` נשארים זמינים; שלב ה-yield באיטי מצטמצם ל-`core::hint::spin_loop()`, מחסומים עוברים דרך `fence` חומתי בלבד; `park`, `Doorbell`, `OsSharedPark` והמרה של `std::io::Error` מוסרים. סגירת `shm` מסירה גם טבעות זיכרון שותף, סלב זיכרון שותף, `ShmError` ותלות ב-`thiserror`; במצב זה עץ התלויות אינו כולל `std`, `libc` או `windows-sys`.

## פריסת קבצים

רק יישומונים שנעשים בהם שימוש חיצוני לפי מסלול שומרים `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); שאר המודולים פרטיים, ופריטים גלויים מיוצאים שטוחים מגדר הקרייט.

- `src/lib.rs`: הצהרת מודולים, גייטינג אפיונים וייצואים גלויים.
- `src/raw.rs`: טריטים `RawQueue` ו-`RawSelectQueue`.
- `src/pad.rs`: מעטפת יישור שורת מטמון `CachePad`.
- `src/lap.rs`: פעולות מספרי כרטיס ומיפוי טיפות לטבעות מוגבלות.
- `src/spsc_ring.rs`: טבעות SPSC מוגבלות וצורה של ייחור עצל.
- `src/mpsc_ring.rs`: טבעות MPSC מוגבלות.
- `src/mpmc_ring.rs`: טבעות MPMC מוגבלות.
- `src/one.rs`: תורים SPSC, MPSC, MPMC בקיבולת 1.
- `src/seg_spsc.rs`: תורי חלקים SPSC ללא גבול.
- `src/seg_mpsc.rs`: תורי חלקים MPSC ללא גבול, שרשרת כרטיסים בודדת, FIFO גלובלי בין מייצרים.
- `src/seg_shard.rs`: מנגנון נתיים משותף לתורי MPSC ו-MPMC מחולקים: מטמון נתיי אשור, טבלת התקנה עצלת של 16 טיפות, תחרות בהתקנה ראשונה, שחרור בלוקי תחליף, סריקת תרשים ומאבד (`std` feature).
- `src/seg_mpsc_shard.rs`: גרסת MPSC ללא גבול מחולקת לפי אשורי מייצרים, 16 נתיבי `MpscSeg` עצמאיים; FIFO בתוך אשור זהה, ללא סדר בין אשורים (`std` feature).
- `src/seg_mpmc.rs`: תורי חלקים MPMC ללא גבול, שרשרת כרטיסים בודדת, FIFO גלובלי בין מייצרים.
- `src/seg_mpmc_shard.rs`: גרסת MPMC ללא גבול מחולקת לפי אשורי מייצרים, 16 נתיבי `MpmcSeg` עצמאיים; הצרכן סורק את כל הנתיים; FIFO בתוך אשור זהה, ללא סדר בין אשורים (`std` feature).
- `src/intrusive.rs`: תור MPSC חדיר וצמתנים.
- `src/awake.rs`: דגל העשרה במצב משולש.
- `src/sleep_gate.rs`: שער שינה `SleepGate`, כולל מצב תפיסה בדרך `PENDING`.
- `src/oneshot.rs`: העברה חד-פעמית של ערך בודד `OneshotTx`, `OneshotRx` ו-`oneshot` (`std` feature).
- `src/backoff.rs`: איטי של סיבוב (spin) ו-yield.
- `src/park.rs`: המתנה לכתובת, העשרה ומבשר בתוך תהליך (`std` feature).
- `src/barrier.rs`: מחסומי זיכרון בגבולות ההעשרה. `light_barrier` / `heavy_barrier` יוצרים זוג לא-סימטרי (ב-Linux, כשמרומז `membarrier` מהיר, נתיב חם ללא גדר חומית; ב-Windows - `compiler_fence` + נתיב קר `FlushProcessWriteBuffers`); `sc_fence` הוא גדר חומית בודדת לפרוטוקול SC סימטרי; `light_barrier_free` מדווח האם החצי הקל של הפרוטוקול הלא-סימטרי המקומי פטור מגדר חומית (הקורא בוחר בין שני הפרוטוקולים בהתאם).
- `src/park_shared.rs`: דרייב `SharedPark` בין תהליכים (`std` feature) וטבלת המתנה שותפת ללא `std`.
- `src/shm_ring.rs`: טבעות SPSC ו-MPSC בזיכרון שותף (`shm` feature).
- `src/shm_slab.rs`: סלב מדורג בזיכרון שותף (`shm` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## שימוש וממשקים

כל טבעות, תורי טיפה בודדת ותורי חלקים בתוך התהליך מממשים את `hio_queue::RawQueue`. לאחר ייבוא הטריט משתמשים ב-`try_push` ו-`try_pop`. `LazySpscRing` מממש רק `RawQueue`; שאר הטבעות המוגבלות, תורי טיפה בודדת ותורי חלקים מממשים גם `RawSelectQueue`, לקריאה דו-שלבים למבוחר.

### טבעות מוגבלות

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` - יצירת תור בקיבולת לוגית של `cap`.

`SpscRing` ו-`LazySpscRing` מספקים `push_batch` ו-`pop_batch`; `MpscRing` מספק `pop_batch`. `LazySpscRing` אינו מסיים את מصفוי הטיפות לפני הכתיבה הראשונה; `is_allocated` מדווח על המצב.

`MpscRing` ו-`MpmcRing` מפרסמים אלמנטים באמצעות חותמת `Release` על הטיפה, עם מחסום לא-סימטרי (מחסום קל לצד המייצר, מחסום כבד לצד הצרכן); צירף לזמתי-הריק של המבוחר; בצד הצריכה של `MpscRing` כותב רק את מיל המטמון שלו, ללא CAS.

### העברת טיפה בודדת ותורי חלקים

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` - אינם מקבלים קיבולת; הקיבולת הלוגית קבועה ב-1, מצב וטיפה מוטמעים במבנה.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` - יצירת תור ללא גבול. `push` אינו מחזיר כישלון; `trim_spare` משחרר בלוקים מבריכת התחליף ומחזיר את המספר. מספר בלוקי התחליף בשלושת סוגי התורים: 1, 8, 4 בהתאמה.

### תורים חדירים

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node בלעדי והכתובת נשארת תקפה עד הוצאה מהתור
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` מסיים צומת stub בגבעה. `push` מקשר את הצומת ב-`swap` אחד; `try_pop` מחזיר `PopRes::Busy` כשהמייצר עוד לא השלים את הקישור; `drain_batch(limit, on_item)` עושה spin על `Busy` ומחזיר את המספר לאחר הוצאה בצוותים, תחת מגבלה של צרכן יחיד.

### העשרה, איטי והשעה

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// צד השולח: מחזיר true כשהיעד כבר ער, ללא קריאת מערכת; אם העשרה בדרך טרם הושלמה - מפעיל בעצמו קריאת מערכת
let already_awake = flag.mark_notified();
// לולאת היעד: מפרסם IDLE, מחזיר האם קיימת העשרה מתחרה
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` של `AwakeFlag` מחזיר מצב `AWAKE`; `set_awake` מנקה הודעות ממתינות, `reset_to_idle` מפרסם `IDLE` לפני שינה. `mark_notified` רושם את ההעשרה ומדווח האם נדרשת קריאת מערכת כעת: כשהיעד ער - מחזיר true; רק ביט `NOTIFIED` משמעו שקריאה של שולח אחר עוד בדרך - קודם spin גבולי עם yield עד שתסתיים; אם היעד עבר ל-`AWAKE` - נחשב שהועבר, אם התפיסה נסגה - תופס מחדש ומחזיר false, הקורא מפעיל קריאת מערכת.

`BackoffCfg::new(spin_limit, yield_limit)` מגדיר תקציב; `Backoff::new` משתמש בהגדרה הגלובלית הנוכחית, `with_cfg` משתמש בהגדרה מפורשת, `with_profile` מקבל עומק סיבוב ו-yield שמורגשים מ-`HardwareProfile`, `for_selector_wait` מיועד להמתנה בלוקית של המבוחר. `spin`, `snooze`, `yield_now` מזיזים את הרצף, `is_done` מדווח על אי-ספיקת תקציב, `reset` מחדש. `set_cfg` מחפות על הגדרה ברמת התהליך, `active_cfg` מחזיר את ההגדרה הפעילה.

`wait`, `wait_timeout`, `wake_one`, `wake_all` במודול `hio_queue::park` פועלים על `AtomicU32`. `Doorbell` מספק `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ו-`park_until`.

### ממשק תור גלוי

`RawQueue` מגדיר `Item` ו-`IS_BOUNDED`, ומספק את המתודים הבאים:

- `unsafe try_push_ptr`: מזיז אלמנט מסימן (pointer); בהצלחה, הרשות עוברת אל התור.
- `try_push`, `try_push_one`: דחיפה לפי ערך; בכישלון מחזיר את הערך המקורי. `try_push_one` בודק פעם בודדת: טבעה מלאה נכשלת מייד, לא מפעיל spin של גבול טבעה-מלאה של צד השולח הבלוקי; מיועד לשליחה אסינכרונית ול-`try_send` שהמשתמש שולט בתקציב הניסיונות.
- `try_pop`, `try_pop_final`, `try_pop_cached`: הוצאת אלמנט; שניים האחרונים מיועדים לבדיקה חוזרת בנתיבי המתנה והבחירה.
- `len`, `cap`, `is_empty`, `is_full`: שאילתת אורך וקיבולת; `cap` של תור ללא גבול מחזירה `None`.

`RawSelectQueue` מוסיף `Token` ו-`CLAIM_ON_SELECT`, ומספק:

- `try_select`: מנסה לבחור את האלמנט הבא הקריא ומחזיר טוקן; כש-`CLAIM_ON_SELECT` true - תופס טיפה בו-זמנית.
- `unsafe read_token`: מוציא אלמנט לפי הטוקן.
- `unsafe drop_token`: זורק טוקן תופס-טיפה שלא נקרא; נדרש כש-`CLAIM_ON_SELECT` true.

`CLAIM_ON_SELECT` של `MpmcRing`, `OneMpmc` ו-`MpmcSeg` הוא true; בכל היישומים האחרים - false.

`CachePad<T>` יושב ערך בהתאם לשורת מטמון; `CachePad::new` בונה, `into_inner` מחזיר את הערך הפנימי.

### המתנה בין תהליכים

`OsSharedPark` מממש את `wait_u32`, `wake_one` ו-`wake_all` של `hio_trait::SharedPark`. macOS מצל את `os_sync_wait_on_address` באמצעות `dlsym`, Linux משתמש ב-`FUTEX_WAIT_BITSET` עם עת תעריב של שעון מונוטוני, Miri משתמש בטבלה פנימית בתהליך; מערכות אחרות מחזירות `Unsupported`.

`ShmParkTable<BUCKET>` היא טבלת ספירת מהמתנים בכותרת אזור שותף, הכוללת `magic`, `region_hash` ו-`wait_cnt_li`; `init_in_place(region_hash)` מבצע יזום. כל מיל בבוק יושב את ה-epoch מסתובב (rotating) ב-16 הבטים העליונים, וספירת המהמתנים של ה-epoch הנוכחי ב-16 הבטים התחתונים; `waiter_epoch` ו-`waiter_count` קוראים כל חצי; `pack_waiter(epoch, cnt)` אוזר לפי פריסה זו. המתנה בין תהליכים ב-Windows מסתובבת דרך 16 סינמטולוגים בשמות לפי `epoch & 15`; כתובות שונות באותו בוק אינן גונבות זו מזו העשרה.

`ShmParkCtx { table, base_addr }` מקשר את טבלת המתנה עם כתובת-בסיס המיפוי של התהליך הנוכחי; `rel_offset` ממיר כתובת אטומית להזזה בתוך המיפוי.

### טבעות זיכרון שותף ופריסת עמודות

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

כתובת-בסיס האזור השותף של `ShmSpscRing` ו-`ShmMpscRing` יושבת לפחות ל-128 בתים; `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` נמצאים בהזזה 0, 128, 256 בהתאמה. סוג האלמנט בשתי הטבעות וב-`ShmPagedSlab` דורש `Copy`.

בנייה והצמדה:

- `required_byte_len(cap)` מחזיר את מספר הבתים המדויק.
- `init_in_slice` מאזם בתוך פרוסה (slice) נכתב.
- `unsafe init_raw` מאזם על סימן מיפוי גלוי.
- `unsafe attach_raw` ו-`unsafe attach_shm` מצמידים למיפוי שכבר אוזם; `attach_shm` מקבל `hio_trait::ShmRegion`.

`ShmSpscRing` מספק `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` מספק `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

טבעת SPSC מבודדת את מצב המייצר והצרכן, מתאימה לכל תהליך עבודה (PID) עם טבעת בודדת. טבעת MPSC מניחה אמון בין המייצרים: אם מייצר מתרסק לאחר תפיסת `tail` ולפני פרסום `slot.turn`, הצרכן יעצור בטיפה הלא-השלמה.

`ShmPagedSlab` מסיים טיפות באזור מיפוי קבוע מראש; מספק `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ו-`for_each_live`.

מצב טיפה מסומן על-ידי `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; לאחר שהדור מגיע ל-`GEN_MAX` - מנוטרל לצמיתות. `ShmHandle` אוזר מספר עמודה, מספר טיפה ודור; מספק `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ו-`from_u64`.

`ShmError` כולל `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ו-`SlabFull`. `ShmSlabHdr` ו-`ShmSlabSlot` הם מבני כותרת סלב וטיפה גלויים.

## פרטי הערכות ביצועים

${ ./bench/detail.md }
