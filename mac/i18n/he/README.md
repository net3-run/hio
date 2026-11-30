[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

הבאק־אנד של macOS לתשגיית hio, מוממש ישירות על ממשק ה־`kevent64` של `kqueue`, ומספק למעגל־ביצוע ל־ליבה־יחידה ניהול טופולוגיה ואיכות־שירות, מעוררות בין־חוטים, מטופס מוכנות סוקטים, TCP, UDP, סוקטי תחום־Unix ובריכת קבצים בהפעלה לפי־ביקוש.

ב־macOS אין `eventfd`, ואי אפשר להגיש הגשות א־סינכרוניות לסוקטים. `hio_mac` נושא את המעגל במזהה `kqueue` יחיד; הגשה, קיטוף ומעוררות כולם מתכנסים לאותו מסלול; קבצים רגילים אינם ניתנים לניעול על ידי `kqueue` ומועברים לחוט בריכת־קבצים המופעל לפי־ביקוש.

## מאפיינים מרכזיים

- לולאת אירועים עם מתאר יחיד: ההגשה, הקציר וההערה חולקים `kqueue` אחד; השינויים מועברים לגרעין באצוות של 128 רשומות ונס receipt ה-`EV_ERROR` נקרא, וגם תקרת אצוות האירועים היא 128.
- מוכנות בטריגר־קצה: בהסכמה הראשונה מאוחסנים זמנית `EVFILT_READ` ו־`EVFILT_WRITE` (`EV_CLEAR`), והרשמה נערכת בהגשה־צמודה בפקודת `submit_wait` הבאה; במצב יציב אין הגשות שינויים; לכל סוקט מחובר מטופס־מטמון ל־ליבה־יחידה `Rc<SockReady>`, ובמסלול החום אין נעילה.
- הערה חוצת-תהליכים: `MacWake` מחזיק דגל ערות משותף ו-`EVFILT_USER` רשום; כאשר לולאת היעד פועלת משנים רק את הדגל, ורק כאשר היעד רדום או עומד להירדם נכנסים לגרעין עם `NOTE_TRIGGER`.
- מיקום לפי איכות שירות: `MacTopo` מפרסר ליבות ביצועים וליבות יעילות מתוך `hw.perflevel*`, בעת המיקום מגדיר מחלקת איכות שירות של `pthread`, ומצרף רמז זיקה למטמון של Mach.
- בריכת דיסקים אופציונלית: `FsPool` נפלט בהפעלת הקובץ הראשונה; חוט העובד מיושב במעמד `QOS_CLASS_USER_INITIATED` על ליבות הביצוע, ומייעל את עיכוב המעוררות בין־קבוצות בהתפרצות סנכרונית; הליבה וחוט העובד מתקשרים דרך שתי טבעות יצרן־בודד־צרכן־בודד ביוכי 128 בתים, תאי הטבעת מוגבלים לליניית־מטמון בודדת (`FsOp` ≤ 48 בתים, `SubJob` ו־`DoneJob` ≤ 64 בתים), וקופסאות `OpenPath` ו־`IovSet` פנויות מוחזרות לבריכה.
- הרס סנכרוני: `Drop` של `MacFile` ו־`MacSock` משחרר ישירות דרך `file_drop` / `sock_drop` ברירת־המחדל בחוט הקורא את המזהה וההרשמת־מוכנות, ללא הקצאת משימות, וללא תלות בריצת המעגל.
- פרוסות תכונות אורתוגונליות: `net`, `tcp`, `udp`, `uds`, `fs` כל אחת נשערת בנפרד, והפרימיטיבים המתאימים מיובאים לפי דרישה.

## שערי תכונות

| שם התכונה | הפעלה משתמעויה | יכולות חדשות                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| תכונה ריקה ברירת המחדל | אין | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | אין | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, טבלת מוכנות שקעים                                |
| `tcp`      | `net`    | מימוש `TcpDriver`, חיבור באמצעות `connectx`, שידור/קליטה וקטורית, קליטה מנוהלת בהתאם לרמז ב-`kevent64_s::data`                    |
| `udp`      | `net`    | מימוש `UdpDriver`, שידור/קליטה בבת של 64 חבילות, שידור/קליטת ECN, אימות יעד של שקע מחובר                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (העברת רבות ידיות באופן אטומי באמצעות `SCM_RIGHTS`)                                    |
| `fs`       | אין | `MacFile`, `FsOp`, `FsPool`, קבצים לא-סנכרונים במלואם עם `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | אין | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/צינורות) ו-`MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | אין | `ShmDriver` ו-`MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | אין | `ProcSpawnDriver` (ירושת רשימת מופע של `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | אין | `TtyDriver` ו-`MacRawGuard`                                                                         |
| `signal`   | אין | `SignalDriver` ו-`MacSignal` (`EVFILT_SIGNAL`)                                                     |

כאשר `fs` ו-`tcp` מופעלות בו-זמנית, `MacDriver` מממש בנוסף `SendFileDriver`, ומעביר קטעי קובץ אל socket באמצעות `sendfile` של Darwin.

## פריסת קבצים

- `src/lib.rs`: ארגון מודולים, שערי תכונות וייצוא ציבורי של שורש ה-crate.
- `src/error.rs`: `MacError` והמרה אל `io::Error`.
- `src/topo.rs`: פלסון טופולוגיה והשמה לפי איכות שירות של `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: דגל ערות משותף ומימוש הערה `EVFILT_USER` של `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ולולאת האירועים `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, קידוד כתובות sockets והמתנה למוכנות.
- `src/tcp.rs`: `TcpDriver`, חיבור עם `connectx`, קליטה ושליחה וקטוריות, קליטה מנוהלת ו-`sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, עיבוד אצוות של `recvmsg_x`/`sendmsg_x` ונפילה חזרה לחבילה-חבילה.
- `src/uds.rs`: `UdsDriver`, קידוד כתובות Unix domain ואיסוף נתיבים מיושנים.
- `src/fs_pool.rs`: `FsPool`, טבעת מיוצר-יחיד/צרכן-יחיד, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ו-`SendFileDriver`.
- `examples/wake_cancel.rs`: הדגמה של הערה חוצת-תהליכים, ניקוז עזר, הגשה מאוחסנת ואיסוף בזמן סרק.

## שימוש וממשק

הדוגמה המלאה הניתנת להרצה שלהלן מתאימה ל-`examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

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

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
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

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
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

- `MacPlatform` מממש את `Platform`, `probe_topo` מחזיר `MacTopo`, `new_driver` יוצר `Rc<MacDriver>` הקשור לתהליך הנוכחי ו-`MacWake` הניתן להעברה בין תהליכים. `MacDriver::new` זמין באופן שקול.
- `MacDriver` מממש את `IoDriver`, ומספק `flush_submit`, `submit_wait`, `reclaim_idle` ו-`local_wake`. `submit_wait(None)` ממתין להשלמה, הערה או אות, `Some(d)` מגביל את משך ההמתנה; פסק זמן העולה על `i32::MAX` שניות נחתך.
- `MacDriver` כולל בנוסף `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ו-`register_aux_drain`. לאחר הפעלת `net` מסופקים `ready_live_cnt`, `ready_seg_cnt`; לאחר הפעלת `fs` מסופקים `fs_pool_started` ו-`fs_pool`.
- `AuxDrain::drain` מחזיר את מספר הפריטים שעובדו בסבב זה. `submit_wait` מרוקן פעם אחת לפני השינה ופעם אחת לאחר החזרה את המקורות הרשומים, כך שפריטים שנדחפו על ידי תהליך הליבה אינם זקוקים להמתנה לטיימר, ופריטים שנדחפו על ידי תהליכים אחרים מגיעים יחד עם ההערה.
- `MacWake` מממש את `RemoteWake`, וניתן לקרוא ל-`wake` מכל תהליך. לאחר סגירת ה-handle הקריאה הופכת לפעולה ריקה; כאשר לולאת היעד פועלת רק הדגל המשותף מוגדר, ורק כאשר היעד סרק מופעל `EVFILT_USER`.

### גילוי טופולוגיה ושעון

- `MacTopo` מממש את `Topology`, קורא את `hw.nperflevels` וכן `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ומסמן את רמה אפס כליבות ביצועים ואת השאר כליבות יעילות; בהיעדר העץ הזה נופל חזרה אל `hw.logicalcpu`, `hw.ncpu` ו-`hw.physicalcpu`.
- `pin_current` מגדיר לפי סוג הליבה `QOS_CLASS_USER_INTERACTIVE` או `QOS_CLASS_UTILITY`, וכותב תגית זיקת מטמון עם `thread_affinity_policy`; `pin_verify` קורא חזרה את מדיניות הזיקה, וכאשר הגרעין אינו תומך בשאילתה עובר לרמז איכות השירות של התהליך הנוכחי.
- `MacClock` מממש את `Clock`, וגם `now_ns` וגם `mono_now_ns` קוראים את `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. השעון הזה מסופק על ידי commpage, הדגימה אינה נכנסת לקריאת מערכת, והוא נשאר מונוטוני לאורך חיי התהליך.
- המודול `platform` קיים רק בבנייה ל-macOS, ו-`IS_NATIVE` תמיד אמיתי.

### Sockets וקשרים כלליים

יש להפעיל את התכונה `net`.

- `UnboundSock` עוטף מתאר שטרם שויך ללולאה כלשהי, מממש `AsRawFd` ו-`AsFd`, ומאפשר לצפות במשפחת הפרוטוקולים ובסוג באמצעות `domain`, `sock_type`, ולהעבירו בין ליבות לפי ערך.
- `MacSock` הוא socket שכבר אומץ על ידי הלולאה, ומספק `raw_fd`, `domain`, `sock_type` ו-`AsRawFd`. טיפוס זה אינו ניתן להעברה בין תהליכים, ובהריסה מחזיר את משבצת המוכנות.
- `MacBufPool` מספק `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ו-`mapped_byte_cnt`; `MacManagedBuf` מספק `len`, `cap`, `is_empty`, `class`, `as_slice`, ומממש `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ו-`SetLen`.
- `MacDriver` מיישם את `NetDriver`, ומספק `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ו־`sock_drop` ברירת־המחדל. מזהים חדשים נגדרים כולם כבל־חוסם, `FD_CLOEXEC` ו־`SO_NOSIGPIPE`, ונפלאים לפי `SockCfg` חזירת־כתובת, `TCP_NODELAY`, בופרי קלט/פלט ו־`IPV6_V6ONLY`.
- קידוד הכתובת כותב אל `sin_len` או `sin6_len`; בעת הפענוח נבדק תחילה שהאורך מספיק כדי לכסות את משפחת הכתובות ואת הווריאנט המתאים, ורק אחר כך נקראים השדות.

### תעבורת TCP ושליחת קבצים

- לאחר הפעלת התכונה `tcp`, `MacDriver` מממש את `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו-`tcp_shutdown`.
- `tcp_connect_with` מעדיף לקרוא ל-`connectx` ולשלוח את החבילה הראשונה יחד עם SYN; כאשר הגרעין דוחה את הקריאה נופל חזרה ל-`connect` רגיל בתוספת שליחה. לאחר השלמת חיבור אסינכרוני מבחינים בין הצלחה לדחייה באמצעות `SO_ERROR`.
- קליטה ושליחה וקטוריות משתמשות ב-`readv` ו-`writev`; עד 16 `iovec` מונחים על המחסנית, ומעבר לכך עוברים לערימה בכפוף ל-`IOV_MAX`. ל-`tcp_send_zc` אין נתיב העתקה-אפס ב-Darwin, והוא זהה ל-`tcp_send`.
- `tcp_recv_managed` קורא את רמז הבתים הנלווה לאירוע המוכנות, בעת הצורך מאמת מחדש עם `FIONREAD` ועם `MSG_PEEK` יחיד, ואז שואל ממאגר הבלוק בגודל המינימלי לפי הרמז; כאשר הרמז לא מתממש מחזיר את הבלוק למאגר ונרדם再度.
- כאשר `fs` ו-`tcp` מופעלות בו-זמנית, `MacDriver::send_file_fd` ו-`SendFileDriver::send_file_raw` מעבירים קטעי קובץ באמצעות `sendfile`. גם ב-`EAGAIN` או בהפסקת אות הגרעין כותב את מספר הבתים שכבר התקדם, והלולאה מקדמת את ההיסט בהתאם; בקשה באורך אפס מוחזרת ישירות לפני הקריאה.

### עיבוד אצוות UDP ו-ECN

יש להפעיל את התכונה `udp`.

- `MacDriver` מממש את `UdpDriver`, וכולל תצורה סינכרונית (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), קליטה ושליחה אסינכרוניות של חבילה בודדת ושל אצוות (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ונתיבים מהירים לא-חוסמים (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- תקרת אצווה בודדת היא 64 דאטהגרמות. `recvmsg_x` ו-`sendmsg_x` נפתרים דרך `dlsym(RTLD_DEFAULT, ...)` בשימוש הראשון ונשמרים במטמון לפי תהליך; כאשר הסמל חסר או מחזיר `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, נופלים חזרה חבילה-חבילה אל `recvmsg` ו-`sendmsg`. בניית דיבוג המגדירה `HIO_MAC_UDP_NO_MSG_X` כופה את נתיב הנפילה חזרה.
- `MsghdrX` מוצהר לפי `struct msghdr_x` של XNU, והצהרות קומפילציה מצמידות אליו את היסט כל שדה של `msghdr` הציבורי ואת הגודל והיישור הכולל.
- הצד הקולט קורא את סיווג התעבורה לכל חבילה דרך `IP_RECVTOS` או `IPV6_RECVTCLASS`, ולוקח את שתי הסיביות הנמוכות כקוד ECN; `set_tos_ecn` כותב בנפרד אל `IP_TOS` ואל `IPV6_TCLASS`.
- שליחה באצווה ב-socket מחובר קוראת תחילה את הצד האחר עם `getpeername` ומשווה אותו חבילה-חבילה, ובאי-התאמה מדווחת `EISCONN`, כדי למנוע מ-`sendmsg_x` להתעלם בשקט מכתובת היעד בנתיב המהיר של החיבור.
- `set_gro` מקבל את הבקשה אך אינו מבצע מיזוג, `gso_max_seg` מחזיר 1; `udp_send_gso` מעביר כל מקטע כדאטהגרמה עצמאית לקריאה האצוותית.

### Unix domain sockets

יש להפעיל את התכונה `uds`.

- `MacDriver` מממש את `UdsDriver`, ומספק `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו-`uds_shutdown`.
- הנתיב חייב להיות נתיב במערכת קבצים שאינו ריק: שם מופשט שהבית הראשון שלו הוא NUL נדחה, וכן נתיב המכיל NUL פנימי או שאורכו יחד עם ה-NUL המסיים אינו נכנס ל-`sun_path` מדווח שגיאה; בעת הקידוד נכתב `sun_len`, והאורך מכסה את משפחת הכתובות, הנתיב וה-NUL המסיים.
- כאשר `uds_bind` נתקל ב-`EADDRINUSE` הוא מתחבר תחילה אל הנתיב עם בדיקת דאטהגרמה: רק רשומה מיושנת שהיא עדיין קובץ socket ומחזירה `ECONNREFUSED` נמחקת ונוסה שוב, בעוד מאזין פעיל, קובץ רגיל, תיקייה וקישור סמלי נותרים כפי שהם.

### פעולות קבצים ומאגר דיסק

יש להפעיל את התכונה `fs`.

- `MacFile` מספק `raw_fd`, `AsRawFd` ו-`Debug`. המתאר נשמר כ-`Rc<OwnedFd>`, פעולות בתעופה מחזיקות עותק משלהן, ולאחר ביטול ה-future והשלכת ה-handle הוא עדיין נסגר על ידי המחזיק האחרון.
- `FsPool` מופעל לפי דרישה על ידי `MacDriver::fs_pool`. `submit` מחזיר `FsFuture`, `submit_batch` מחזיר `Vec<FsFuture<R>>` מסודר לפי סדר הקלט, וכל הפלטים שלהם הם `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ו-`worker_qos` משמשים לתצפית.
- `FsOp` מספק `nop`, `callback`, וכן בנאים לא-בטוחים `read_at`, `write_at` המחייבים את הקורא להבטיח את חיות המתאר והקשר. כאשר future מושלך לפני זמנו מקצרים דרך דגל הביטול של משבצת הטבעת, המטען הננטש חונה לצד המשבצת ומשוחרר על ידי תהליך הליבה בעת ניקוז אירועי ההשלמה.
- בין הליבה לתהליכי העבודה ישנן שתי טבעות מיוצר-יחיד/צרכן-יחיד בנות 256 משבצות, וכל אחד משני האינדקסים תופס שורת מטמון נפרדת בת 128 בתים; תהליך העבודה מבצע מחסום `SeqCst` לפני הכניסה לשינה, ותהליך הליבה מבצע מחסום `SeqCst` לפני צלצול הפעמון, כדי למנוע איבוד הערה עקב סידור מחדש של אחסון וטעינה ב-ARM64. תהליך העבודה תופס panic בפעולה ומפרסם השלמה שגויה, כדי למנוע אובדן קבוע של משבצת טבעת.
- `MacDriver` מיישם את `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ברירת־המחדל, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- ל-Darwin אין `O_DIRECT`, `direct_supported` מחזיר אמת, ובפתיחה מכבים את מטמון האחידות של המתאר באמצעות `F_NOCACHE`, ודחיית הרמז תגרום לכשל הפתיחה; `no_cache` רק מנסה לסגור את המטמון. קריאה וכתיבה רגילות נמסרות לתהליכי העבודה עם `pread` ו-`pwrite` בהתאמה, באורך בודד שאינו עולה על `i32::MAX`; מ�Handle עם `O_APPEND` עוברים ל-`write`, מפני ש-XNU מפיל את סמנטיקת ההוספה ב-`pwrite`.
- `SyncMode::Data` ו-`SyncMode::Barrier` של `file_sync` עוברים ב-`F_BARRIERFSYNC`, ו-`SyncMode::Full` עובר ב-`F_FULLFSYNC`; כאשר הכרך אינו תומך בפקודה המתאימה נופלים חזרה אל `fsync`. `fs_sync_dir` פותח תיקייה עם `O_DIRECTORY` ואז מבצע `F_FULLFSYNC`.
- `file_alloc` משתמש ב-`F_PREALLOCATE` ו-`F_PEOFPOSMODE` כדי להקצות מראש עד סוף היעד, תחילה דורש רציפות, ואם נכשל מנסה שוב ללא רציפות; `file_advise` מפעיל ומכבה קריאה מראש סדרתית עם `F_RDAHEAD`, ו-`Advise::DontNeed` מוחזר ישירות.

### בנייה צולבת שאינה ל-macOS

ביעדים שאינם macOS אינם נבנים מודולי הדרייבר, הרשת והקבצים, ורק `MacError` ו-`From<MacError> for io::Error` מיוצאים, וגם המודול `platform` אינו קיים. כך יכולה סביבת העבודה העליונה להשלים בנייה ובדיקה חוצות-פלטפורמות גם ב-Linux, Windows וכדומה.
