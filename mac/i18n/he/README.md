# hio_mac

ה־backend של hio ל־macOS, המומש ישירות על בסיס ממשכת `kevent64` של `kqueue`, מספק למעגל ההנצה בערעון יחיד ניהול טופולוגיה ו־QoS, עירור בין־חוטים, מטבעת מוכנות sockets, TCP, UDP, sockets בתחום Unix וחוסן קבצים בביקוש.

ל־macOS אין `eventfd`, ואי אפשר להגיש הוראות א־סנכרוניות על sockets. `hio_mac` נושא את המעגל בתיאור `kqueue` יחיד; הגשה, קציר ועירור נמעילים לערוץ אחד. קבצים רגילים לא ניתן להנעים דרך `kqueue` — הם מועברים לחוטי החוסן המופעלים בביקוש.

## מאפיינים מרכזיים

- לולאת אירועים עם מתאר יחיד: ההגשה, הקציר וההערה חולקים `kqueue` אחד; השינויים מועברים לגרעין באצוות של 128 רשומות ונס receipt ה-`EV_ERROR` נקרא, וגם תקרת אצוות האירועים היא 128.
- מוכנות בקצה (edge-triggered): בהשמת הראשונה, `EVFILT_READ` ו־`EVFILT_WRITE` (`EV_CLEAR`) נשמרים באופן זמני ונרשמים בכמות עם `submit_wait` של המעגל הבא; במצב יציב לא נשלחות עוד שינויים. עטיפת המיתאר לומשת את `hio_reactor::Sock` של המנוע המשותף ומחוברת ישירות למטבעת `Rc<SockReady>` ב־CPU יחיד — נתיב חם ללא נעולות. לאחר הצלחת הגשה, `set_registered(true)` נכתב ישירות על בסיס הקידומת שנצרכה, ללא פעיפת `udata` או חיפוש בטבלה; עלות סימון מסנן זוגות אינה תלויה באורך השינוי; הקידומת שנצרכה מתקדמת סמן `change_head` — ללא העברת שפה. כאשר קידומת נכרתת באמצע זוג, הזוג נשאר במצב ממתינה ונחסרים רק היחידות שנצרכו; שחרור socket מסמן רק את השינויים שלו ב־tombstone ומסיר את פריטי המתנה התואמים, והשפה נדחסת בבת אחת בהגשה הבאה — ללא מיזוג מחדש עבור כל socket.
- שחרור אחרון מחולק: כשתיאור מושאל במעגל הנסגר, פריטי השחרור ממוזגים לפי המעגל השייך; כל מעגל לוקח רק את הקבוצה שלו, פריטי המתנה למעגלים אחרים אינם נספרים, קבוצות של מעגלים שאינם קיימים עוד משוחררות מאוחדת על ידי החוט הנוכחי לפני שהגרעין סיים.
- התאמה עצמית של דף בסיסי ויישור: בזר המוני של `getattrlistbulk` מעוגן כלפי מעלה ל־`hio_buf::page_byte()`; מידע כונן חוזר לדף בסיסי כאשר `statfs` לא מדווח גודל בלוקים; טווח `F_PREALLOCATE` מעוגן כלפי חוץ ל־`hio_buf::io_align()` (דף בסיסי לא פחות מ־4 KiB) — 4 KiB אינו מתואר עוד כגודל דף ב־Apple Silicon.
- הערה חוצת-תהליכים: `MacWake` מחזיק דגל ערות משותף ו-`EVFILT_USER` רשום; כאשר לולאת היעד פועלת משנים רק את הדגל, ורק כאשר היעד רדום או עומד להירדם נכנסים לגרעין עם `NOTE_TRIGGER`.
- הנחת QoS: `MacTopo` מפרש ערעוני ביצוע וערעוני יעילות מ־`hw.perflevel*`; בהנחה מוגדרת מדגש QoS של `pthread` ונוספים רמזי קרבויות Mach; מעגל אירועים לוקח `QOS_CLASS_USER_INTERACTIVE`, חוטי עבודה חוסמים יכולים לקבל `QOS_CLASS_UTILITY` דרך `background_worker_init`; כשהגרעין דוחה — נשמר רק המדגש המורשה. מדגש worker של חוסן הקבצים נמדד על ידי `hio_fsblock` עצמו.
- חוסן קבצים אופציונלי: `hio_fsblock::FsPool` מופעל בפעולת הקבצים הראשונה; חוט ה־worker יושב על ערעון הביצועים במדגש `QOS_CLASS_USER_INITIATED`, ובכך עוקף עיכוב עירור בין־קלאסטרים ב־burst סנכרוני; הגרעין וה־worker מתקשרים דרך שני טבעות SPSC משופעות ב־128 בתים; תאי הטבעות מוגבלים ל־cache line יחידה (`FsOp` ≤ 48 בתים, `SubJob` ו־`DoneJob` ≤ 64 בתים); קופסאות `OpenPath` ו־`IovSet` פנויות מוחזרות לחוסן לשימוש חוזר.
- הרס סנכרוני: `Drop` של `MacFile` ו־`MacSock` משחרר ישירות דרך `file_drop` / `sock_drop` ברירת־המחדל בחוט הקורא את המזהה וההרשמת־מוכנות, ללא הקצאת משימות, וללא תלות בריצת המעגל.
- פרוסות תכונות אורתוגונליות: `net`, `tcp`, `udp`, `uds`, `fs` כל אחת נשערת בנפרד, והפרימיטיבים המתאימים מיובאים לפי דרישה.

## שערי תכונות

| שם התכונה | הפעלה משתמעויה | יכולות חדשות                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| תכונות ריקה ברירת מחדל | אין       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | אין       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, טבלת מוכנות משותפת של `hio_reactor`                    |
| `tcp`      | `net`    | מימוש `TcpDriver`, חיבור באמצעות `connectx`, שידור/קליטה וקטורית, קליטה מנוהלת בהתאם לרמז ב-`kevent64_s::data`                    |
| `udp`      | `net`    | מימוש `UdpDriver`, שידור/קליטה בבת של 64 חבילות, שידור/קליטת ECN, אימות יעד של שקע מחובר                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (העברת רבות ידיות באופן אטומי באמצעות `SCM_RIGHTS`)                                    |
| `fs`       | אין       | `MacFile`, `FsOp`/`FsPool` של `hio_fsblock`, קבצים א־סנכרונים מלאים ו־`FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | אין | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/צינורות) ו-`MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | אין | `ShmDriver` ו-`MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | אין | `ProcSpawnDriver` (ירושת רשימת מופע של `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | אין | `TtyDriver` ו-`MacRawGuard`                                                                         |
| `signal`   | אין | `SignalDriver` ו-`MacSignal` (`EVFILT_SIGNAL`)                                                     |

כאשר `fs` ו-`tcp` מופעלות בו-זמנית, `MacDriver` מממש בנוסף `SendFileDriver`, ומעביר קטעי קובץ אל socket באמצעות `sendfile` של Darwin.

## פריסת קבצים

- `src/lib.rs`: ארגון מודולים, שערי תכונות וייצוא ציבורי של שורש ה-crate.
- `src/tune.rs`: נגזרות טהורות שאינן תלויות ב־platform: מיפוי מדגשי QoS, עיגון wait timeout לפי tick, עיגון טווחי `io_align` וחזרה נסיעה — ניתן לבדוק בבדיקות יחידה על host שאינו Darwin.
- `src/topo.rs`: `MacTopo` — ניתוח טופולוגיה והנחת QoS, זיהוי דף בסיסי ו־low power, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: דגל ערות משותף ומימוש הערה `EVFILT_USER` של `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ומעגל אירועים של `kevent64`; מצב מוכנות משותף `ReactorInner`; רשימת שמירה מונעת העברות socket־ל־socket בעזרת סמן `change_head` ו־tombstone marks; הרשמת auxiliary drain משחזרת את `hio_posix::aux`.
- `src/watch.rs`: יישום `WatchDriver` לעקבויות תיקיות, סיום תהליך ותיאורים חשופים; טבלת תאים משחזרת את `hio_slab::GenSlab`; token של watch שומר סימון watch בביתי העליונים.
- `src/net.rs`: יישומי `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, והזרמת `NetDriver` / `NetStdDriver` למנוע המשותף.
- `src/tcp.rs`: הזרמת `TcpDriver`, חיבור דרך `connectx`, `sendfile` ושליחה מפוזרת של `writev` דרך `StreamVecHost`.
- `src/udp.rs`: הזרמת `UdpDriver` והעבאה דרך `UdpBatchHost` — `recvmsg_x`/`sendmsg_x` עם חזרה חבית־ל־חבית.
- `src/uds.rs`: הזרמת `UdsDriver`; כתובות בתחום Unix, binding ואיסוף נתיבים פגים מסופקים על ידי המנוע המשותף ועל ידי `hio_posix::uds`.
- `src/fs.rs`: תיאור `MacFile` שקוף, קישור `FsBlockHost`, הזרמת `FsDriver` ו־`SendFileDriver`; `file_alloc` מעוגן ל־`io_align` לפני העברה לחוסן הקבצים; חוסן הקבצים והפעולות הגנריות מגיעות מ־`hio_fsblock`, עזרים POSIX מגיעים מ־`hio_posix`.
- `src/fs_bulk.rs`: סריקה המונית של `getattrlistbulk` וקריאת מידע כונן של `FsBulkDirDriver`; בזר המוני מעוגן כלפי מעלה לדף בסיסי.
- `src/mount.rs`: הצלמת mount table באמצעות `EVFILT_FS` + `getfsstat` ומז'ג diff (משחזר את `hio_trait::diff_mount_li`; שינויי נותר וכולל אינם נספרים כ־remount); תאי תיאורים משחזרים את `hio_slab::GenSlab`; כאשר גודל בלוק כונן חסר — חזרה ל־`hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: הדגמה של הערה חוצת-תהליכים, ניקוז עזר, הגשה מאוחסנת ואיסוף בזמן סרק.

## שימוש וממשק

הדוגמה המלאה הניתנת להרצה שלהלן מתאימה ל-`examples/wake_cancel.rs`:

```rust
//! עירור בין־חוטים, auxiliary drain והגשה זמנית על מעגל אירועים macOS יחיד.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// מציג את הזמן המותר לשולח לפעול.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// הפרד בין שני עירויות של השולח.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// מגבלת המתנה הקצרה לסיום הדמו.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// מספר הרשמים שה־producer דוחף בכל עירור.
  const ITEM_CNT: usize = 3;

  /// מקורות auxiliary שהמעגל מרוקן לפני ואחרי כל המתנה.
  struct DrainHook {
    /// הרשמים שה־producer דחף אך המעגל עדיין לא שחרר.
    pending: Arc<AtomicUsize>,
    /// הרשמים שה־hook הזה שחרר במהלך חיי המעגל.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// הרצת הדמו.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // ב־macOS אי אפשר לקבוע thread id; בהנחה מוגדרת מדגש QoS של הערעון הנבחר,
    // ונוספים רמזי קרבויות Mach לצידו.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // המעגל שומר רק weak reference; המקור מנהל את אורך החיים שלו עצמו.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // חוט OS רגיל אינו מחזיק את המעגל, ולכן רק מעלה את ספירת העירור,
    // ודוחף עבודה ל־auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // עירויות שמגיעות לפני שהמעגל חוזר ל־idle יפילו את המעגל הבא
    // לסריקה לא־חסמה ללא אירועי גרעין, ולכן השולח ממשיך לעורר עד שיתקבל באמת אירוע עירור.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // build בסיסי אינו שומר שינויי גרעין, ולכן flush לא מגיש כלום.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // המתנה המוגבלת תחזור גם אם לא הושלמה, אחרי תום התמרור.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // איסוף idle משחרר בזרים שנותרו מה־burst שהופרד.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### דרייבר בסיסי והערה חוצת-תהליכים

- `MacPlatform` מממש `Platform`; `probe_topo` מחזיר `MacTopo`; `new_driver` יוצר `Rc<MacDriver>` כשוי לחוט הנוכחי ו־`MacWake` שמעבירים בין חוטים, ומנסה להגדיר את החוט הנוכחי ל־`QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` שקול ושימושי; `new_with_tick` מקבל ישירות את סמן המתנה.
- `MacDriver` מממש `IoDriver` ומספק `flush_submit`, `submit_wait`, `reclaim_idle` ו־`local_wake`. `submit_wait(None)` ממתין להשלמה, עירור או אות; `Some(d)` מגביל את אורך המתנה; אחרי התקנת tick, המתנה לא־אפס מעוגנת כלפי מעלה ל־tick; ללא tick או עם מתנה אפס — שומר את האורך המקורי; timeout העובר את `i32::MAX` שניות נקטע.
- ל־`MacDriver` יש גם `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ו־`register_aux_drain`. עם `net` פועל — זמינים `ready_live_cnt`, `ready_seg_cnt`; עם `fs` — `fs_pool_started` ו־`fs_pool`.
- `AuxDrain::drain` מחזיר את מספר הפריטים שעובדו בסבב זה. `submit_wait` מרוקן פעם אחת לפני השינה ופעם אחת לאחר החזרה את המקורות הרשומים, כך שפריטים שנדחפו על ידי תהליך הליבה אינם זקוקים להמתנה לטיימר, ופריטים שנדחפו על ידי תהליכים אחרים מגיעים יחד עם ההערה.
- `MacWake` מממש את `RemoteWake`, וניתן לקרוא ל-`wake` מכל תהליך. לאחר סגירת ה-handle הקריאה הופכת לפעולה ריקה; כאשר לולאת היעד פועלת רק הדגל המשותף מוגדר, ורק כאשר היעד סרק מופעל `EVFILT_USER`.

### גילוי טופולוגיה ושעון

- `MacTopo` מממש את `Topology`, קורא את `hw.nperflevels` וכן `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ומסמן את רמה אפס כליבות ביצועים ואת השאר כליבות יעילות; בהיעדר העץ הזה נופל חזרה אל `hw.logicalcpu`, `hw.ncpu` ו-`hw.physicalcpu`.
- `pin_current` מגדיר לפי סוג הליבה `QOS_CLASS_USER_INTERACTIVE` או `QOS_CLASS_UTILITY`, וכותב תגית זיקת מטמון עם `thread_affinity_policy`; `pin_verify` קורא חזרה את מדיניות הזיקה, וכאשר הגרעין אינו תומך בשאילתה עובר לרמז איכות השירות של התהליך הנוכחי.
- `probe_page_byte` מעדיף לקרוא את `hw.pagesize`; כישלון — חזרה ל־`hio_buf::page_byte()`, ואז ל־4 KiB; `probe_low_power` קורא רק את `HIO_LOW_POWER`; חסר או `0` פירושו `false` — לא תופעל busy polling בשגגה.
- `profile_env` שוכן דף בסיסי, low power ו־preset ל־`ProfileEnv`; ב־macOS אין NUMA ולא cgroup — שני הפרמטרים נשארים כבויים.
- `background_worker_init` ניתן להעביר ישירות ל־`hio_exec::BlockingCfg::with_worker_init`; בחיווט `MacDriver` באותו אמצעי מגדירים את החוט הנוכחי למדגש interact. שניהם משתמשים ב־`pthread_set_qos_class_np`; כישלון — נשמר המדגש המורשה.
- `MacClock` מממש את `Clock`, וגם `now_ns` וגם `mono_now_ns` קוראים את `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. השעון הזה מסופק על ידי commpage, הדגימה אינה נכנסת לקריאת מערכת, והוא נשאר מונוטוני לאורך חיי התהליך.
- המודול `platform` קיים רק בבנייה ל-macOS, ו-`IS_NATIVE` תמיד אמיתי.

### שלבי התאמה עצמית של חומרה

- גודל דף לפי `hw.pagesize`; `io_align` שווה ל־`max(4 KiB, page_byte)`; דף של 16 KiB ב־Apple Silicon מגביל בו־זמנית בזרים I/O ישיר וטווחי preallocation.
- מעגל אירועים בשכברית מחדל שומר על המתנה המדויקת של הקורא; כאשר `new_with_tick` מעביר tick לא־אפס, timeout מוגבל מעוגן כלפי מעלה ל־tick; מתנה אפס — סריקה לא־חסמה אחת.
- ערעוני P/E נקבעים לפי `hw.perflevel*`; חסר — כולם מוגדרים כביצוע. מעגל אירועים לוקח מדגש interact; חוטי חסימה יכולים להתקין מדגש utility; הגדרה יכולה לשגות ב־runtime ללא השפעה; חוט שכבר קושר ערעון שומר את המדגש שלו.
- low power מומלל על ידי המפעיל דרך `HIO_LOW_POWER` (לא ריק ולא `0` — פעיל); כשמוגדר, ה־runtime מכריח `Interrupt` ומכבה NAPI; backend של macOS אינו מנחש בעצמו מצב סוללה.

### Sockets וקשרים כלליים

יש להפעיל את התכונה `net`.

- `UnboundSock` עוטף מתאר שטרם שויך ללולאה כלשהי, מממש `AsRawFd` ו-`AsFd`, ומאפשר לצפות במשפחת הפרוטוקולים ובסוג באמצעות `domain`, `sock_type`, ולהעבירו בין ליבות לפי ערך.
- `MacSock` הוא socket שכבר אומץ על ידי הלולאה, ומספק `raw_fd`, `domain`, `sock_type` ו-`AsRawFd`. טיפוס זה אינו ניתן להעברה בין תהליכים, ובהריסה מחזיר את משבצת המוכנות.
- `MacBufPool` ו־`MacManagedBuf` הן type alias ל־`hio_buf::ManagedBufPool` ול־`ManagedBuf` בהתאמה, ומשתמשות באותה יישום כמו backend אחרים. החוסן מספק `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ו־`mapped_byte_cnt`; הבזר מספק `len`, `cap`, `is_empty`, `class`, `as_slice`, ומממש `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ו־`SetLen`.
- `MacDriver` מיישם את `NetDriver`, ומספק `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ו־`sock_drop` ברירת־המחדל. מזהים חדשים נגדרים כולם כבל־חוסם, `FD_CLOEXEC` ו־`SO_NOSIGPIPE`, ונפלאים לפי `SockCfg` חזירת־כתובת, `TCP_NODELAY`, בופרי קלט/פלט ו־`IPV6_V6ONLY`.
- קידוד הכתובת כותב אל `sin_len` או `sin6_len`; בעת הפענוח נבדק תחילה שהאורך מספיק כדי לכסות את משפחת הכתובות ואת הווריאנט המתאים, ורק אחר כך נקראים השדות.

### תעבורת TCP ושליחת קבצים

- לאחר הפעלת התכונה `tcp`, `MacDriver` מממש את `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו-`tcp_shutdown`.
- `tcp_connect_with` מעדיף לקרוא ל-`connectx` ולשלוח את החבילה הראשונה יחד עם SYN; כאשר הגרעין דוחה את הקריאה נופל חזרה ל-`connect` רגיל בתוספת שליחה. לאחר השלמת חיבור אסינכרוני מבחינים בין הצלחה לדחייה באמצעות `SO_ERROR`.
- קליטה ושליחה וקטוריות משתמשות ב-`readv` ו-`writev`; עד 16 `iovec` מונחים על המחסנית, ומעבר לכך עוברים לערימה בכפוף ל-`IOV_MAX`. ל-`tcp_send_zc` אין נתיב העתקה-אפס ב-Darwin, והוא זהה ל-`tcp_send`.
- `tcp_recv_managed` קורא את רמז הבתים הנלווה לאירוע המוכנות, בעת הצורך מאמת מחדש עם `FIONREAD` ועם `MSG_PEEK` יחיד, ואז שואל ממאגר הבלוק בגודל המינימלי לפי הרמז; כאשר הרמז לא מתממש מחזיר את הבלוק למאגר ונרדם再度.
- כאשר `fs` ו־`tcp` פועלים יחד, `MacDriver::send_file_fd` ו־`SendFileDriver::send_file_raw` משתמשים ב־`sendfile` להעברת טווחי קבצים. הגרעין כותב גם בתים שנעברו במצב `EAGAIN` או קיטור אות; המעגל מקדים את offset בהתאם; בקשת אורך אפס חוזרת ישירות לפני הקריאה; socket לא־stream מדווח `InvalidInput`.

### עיבוד אצוות UDP ו-ECN

יש להפעיל את התכונה `udp`.

- `MacDriver` מממש את `UdpDriver`, וכולל תצורה סינכרונית (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), קליטה ושליחה אסינכרוניות של חבילה בודדת ושל אצוות (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ונתיבים מהירים לא-חוסמים (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- מגבלת batch יחידה — 64 datagrams. `recvmsg_x` ו־`sendmsg_x` נפעים דרך `dlsym(RTLD_DEFAULT, ...)` בפעולה הראשונה ונשמרים per process; כאשר symbol חסר או מחזיר `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` — חזרה חבית־ל־חבית דרך `recvmsg` ו־`sendmsg`. ב־debug build, הגדרת `HIO_MAC_UDP_NO_MSG_X` מכריחה נתיב חזרה; המשתנה נקרא פעם אחת per process.
- `udp_send_connected` ו־`try_send_connected` מופעים את כתובת היעד ב־socket מחובר, כדי למנוע מ־XNU לדחות כתובות מפורשות עם `EISCONN`.
- `MsghdrX` מוצהר לפי `struct msghdr_x` של XNU, והצהרות קומפילציה מצמידות אליו את היסט כל שדה של `msghdr` הציבורי ואת הגודל והיישור הכולל.
- הצד הקולט קורא את סיווג התעבורה לכל חבילה דרך `IP_RECVTOS` או `IPV6_RECVTCLASS`, ולוקח את שתי הסיביות הנמוכות כקוד ECN; `set_tos_ecn` כותב בנפרד אל `IP_TOS` ואל `IPV6_TCLASS`.
- שליחה באצווה ב-socket מחובר קוראת תחילה את הצד האחר עם `getpeername` ומשווה אותו חבילה-חבילה, ובאי-התאמה מדווחת `EISCONN`, כדי למנוע מ-`sendmsg_x` להתעלם בשקט מכתובת היעד בנתיב המהיר של החיבור.
- `set_gro` מקבל את הבקשה אך אינו מבצע מיזוג, `gso_max_seg` מחזיר 1; `udp_send_gso` מעביר כל מקטע כדאטהגרמה עצמאית לקריאה האצוותית.

### Unix domain sockets

יש להפעיל את התכונה `uds`.

- `MacDriver` מממש את `UdsDriver`, ומספק `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו-`uds_shutdown`.
- הנתיב חייב להיות נתיב במערכת קבצים שאינו ריק: שם מופשט שהבית הראשון שלו הוא NUL נדחה, וכן נתיב המכיל NUL פנימי או שאורכו יחד עם ה-NUL המסיים אינו נכנס ל-`sun_path` מדווח שגיאה; בעת הקידוד נכתב `sun_len`, והאורך מכסה את משפחת הכתובות, הנתיב וה-NUL המסיים.
- כאשר `uds_bind` נתקל ב-`EADDRINUSE` הוא מתחבר תחילה אל הנתיב עם בדיקת דאטהגרמה: רק רשומה מיושנת שהיא עדיין קובץ socket ומחזירה `ECONNREFUSED` נמחקת ונוסה שוב, בעוד מאזין פעיל, קובץ רגיל, תיקייה וקישור סמלי נותרים כפי שהם.

### שחרור אחרון של תיאורי watch

- תיאורי directory watch ו־mount watch הנדסים כשמצב המעגל מושאל, מגישים את התא והתיאור לתור delay thread-local; `submit_wait` הבא סוגר אותם; התיאור נשאר פתוח עד לסיום `EV_DELETE`, כדי למנוע מחיקה שמשמשת את תג התיאור הזה ל־watch חדש.
- כאשר תור שחרור sockets ריק — מופעל downgrade של weak ref והשוואת בעלים; מעגלים פנויים לא משלמים עוד את העלות הזו.

### פעולות קבצים ומאגר דיסק

יש להפעיל את התכונה `fs`.

- `MacFile` מספק `raw_fd`, `AsRawFd` ו-`Debug`. המתאר נשמר כ-`Rc<OwnedFd>`, פעולות בתעופה מחזיקות עותק משלהן, ולאחר ביטול ה-future והשלכת ה-handle הוא עדיין נסגר על ידי המחזיק האחרון.
- `hio_fsblock::FsPool` מופעל לפי ביקוש על ידי `MacDriver::fs_pool`. `submit` מחזיר `FsFuture`; `submit_batch` מחזיר `Vec<FsFuture<R>>` בסדר הקלט; הפקטים כולם `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ו־`worker_qos` לשקיפות.
- `FsOp` מספק `nop`, `callback`, וכן בנאים לא-בטוחים `read_at`, `write_at` המחייבים את הקורא להבטיח את חיות המתאר והקשר. כאשר future מושלך לפני זמנו מקצרים דרך דגל הביטול של משבצת הטבעת, המטען הננטש חונה לצד המשבצת ומשוחרר על ידי תהליך הליבה בעת ניקוז אירועי ההשלמה.
- בין הליבה לתהליכי העבודה ישנן שתי טבעות מיוצר-יחיד/צרכן-יחיד בנות 256 משבצות, וכל אחד משני האינדקסים תופס שורת מטמון נפרדת בת 128 בתים; תהליך העבודה מבצע מחסום `SeqCst` לפני הכניסה לשינה, ותהליך הליבה מבצע מחסום `SeqCst` לפני צלצול הפעמון, כדי למנוע איבוד הערה עקב סידור מחדש של אחסון וטעינה ב-ARM64. תהליך העבודה תופס panic בפעולה ומפרסם השלמה שגויה, כדי למנוע אובדן קבוע של משבצת טבעת.
- `MacDriver` מממש `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ברירת המחדל `file_drop`, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- אין ב־Darwin `O_DIRECT`; `Cap::direct_io` הוא true; באיפוס משתמשים ב־`F_NOCACHE` לכבות cache מופעל של התיאור; דחיית הרמז גורמת לכישלון איפוס; `no_cache` רק מנסה לכבות cache. קריאה וכתיבה רגילה עוברים דרך `pread` ו־`pwrite` לחוט ה־worker; אורך יחיד לא עובר את `i32::MAX`; תיאורים עם `O_APPEND` משתמשים ב־`write`, כי XNU זורק סמנטיקת append ב־`pwrite`.
- `SyncMode::Data` ו-`SyncMode::Barrier` של `file_sync` עוברים ב-`F_BARRIERFSYNC`, ו-`SyncMode::Full` עובר ב-`F_FULLFSYNC`; כאשר הכרך אינו תומך בפקודה המתאימה נופלים חזרה אל `fsync`. `fs_sync_dir` פותח תיקייה עם `O_DIRECTORY` ואז מבצע `F_FULLFSYNC`.
- `file_alloc` קודם כל מעוגן את `[off, off + len)` כלפי חוץ ל־`io_align`, ואז משתמש ב־`F_PREALLOCATE` ו־`F_PEOFPOSMODE` לרזרבה עד סוף היעד; קודם דורש רציפות, כישלון — מוסר רציפות ומנסה שוב; כאשר עיגון עובר את `i64::MAX` — נשמר הטווח המקורי לפי בדיקת טווח; בקשה שהייתה מתחילה מחוץ לגבול מחזירה invalid input — ללא wraparound.
- תיאורים שנפתחו דרך `F_NOCACHE` לא עוברים דרך cache מופעל; בזרים קריאה/כתיבה וטווחי קבצים צריכים להיות מופעלים על גבולות `io_align`; צד הבזרים מבוטח על ידי `hio_buf::AlignedBuf`; `file_advise` משתמש ב־`F_RDAHEAD` להפעלת/כבית prefetch רצף; `Advise::DontNeed` חוזר מיד.

### בנייה צולבת שאינה ל-macOS

ביעדים שאינם macOS, מודולי driver, network ו־files אינם מומרים, ומודול `platform` אינו קיים; ה־crate שומר רק root module ריק. לכן workspace עליון יכול לבצע compilation ובדיקות cross-platform על Linux, Windows וכו'.
