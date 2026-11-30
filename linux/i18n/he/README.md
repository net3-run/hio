# hio_linux

צד האחורי של hio ללינוקס, המספק לולאת אירועים מבוססת-השלמה של `io_uring` ולולאת אירועים מבוססת-מוכנות של `epoll`, ומעניק ללולאת ריצה של ליבה יחידה: זיהוי טופולוגיה, עוררות בין־שנתיים, משבצות קובץ קבועות, TCP, TLS בגרעין, קבוצתיות ותجميع חבילות UDP, שקעי דומיין Unix ופרימטיביים אסינכרוניים לקבצים.

כל גרסת פריסה בוחרת באופן אוטומטי בצד אחורי בהתאם לסביבת הריצה: לינוקס חדש רוכן `io_uring`, לינוקס ישן או קונטיינים מוגבלים נפלים ל-`epoll`. שתי הלולאות מחלקות את אותם הטיפוסים הציבוריים; `LinuxDriver` וכל הידיות הן enum של צד האחורי בשלב הקומפילציה, ורמת הפרוטוקול אינה צריכה להכיר ביישום הספציפי.

בקשות גרעין מבוססות-השלמה מחזיקות בחביות הנתונים ובמצב המית עד לחזרה; שרתי מערכת רגילים אינם שייכים לשום חוג. `hio_linux` קובע את דוגמאות החוג, המשבצות הפעילות ובריכות החביות בליבת עבודה יחידה, ומשכין בין־שנתיים רק את ידית העוררות `LinuxWake`; עוררות רוכנת תחילה דרך דגל עוררות אטומי משותף, וליבת עבודה בתהליך זהה יכולה להעביר אירועי השלמה ישירות דרך חוג הודעות.

## מִיּוֹדֵי לֶבָה

- התאמה אוטומטית לשני צדי אחורי: `LinuxBackend` מבחינה בין מצב אוטומטי, `io_uring` באיפוי, ו-`epoll` באיפוי; במצב האוטומטי, תוצאת הזיהוי נשמרת במטמון תהליכי תלת־מצבי (לא־ידוע, זמין, לא־זמין). במצב לא־ידוע, תחילה נבדק `io_uring_disabled` ואז נבנה חוג בפועל; הצלחה מסומנת כזמין, דחייה בשל היעדר יכולת מסומנת כלא־זמין; כשמסומן כזמין, נבנה חוג ישירות; אם נחסם בריצה, יומסר ללא־זמין; כשמסומן כלא־זמין, נעבור ישירות ל-`epoll`. חוסר משאבים זמני גורם להפכה בלבד, ללא שינוי במטמון.
- כישלון מוביל להפכה: כש-`io_uring_setup` מחזיר `ENOSYS`, `EPERM`, `EACCES` או `EINVAL`, המערכת מסומנת כלא־זמינה לצמיתות ומעברת ל-`epoll`; מערכות עם `io_uring_disabled=2` אינן נבדקות. שגיאות אחרות, מלבד חוסר משאבים זמני, מועלות כן־כשהן ללא קישור למטמון.
- שגיאה מידית בעברת ידית בין צדי אחורי: העברת שקע או קובץ מלולאת `epoll` ל-driver של `io_uring` תחזיר `InvalidInput`, ולא תפגע במית שאינם שייכים ללולאה.
- ממשק 内核 ללא חִיּוב: מַנּוּעוֹת submission queue, מַנּוּעוֹת completion queue והראש הַחַיָּה השְׁתּוּחִי מֻיָּהּים חוֹבַר-חֹובַר לפי ABI ה内核, מְסֻכָּנים בעזרת תhpמאות גודל וזְרוּעַ בּעתּ הִקְבָּשָׂה, ללא biblioteka חִיּוב צד שלישי.
- כּלְיוֹן מִיּוֹדֵי הדרגָתִי: אתחול הַחַיָּה ּפַיֵּסַת תֻּנָּה `EINVAL` לפי גִּיל ה内核, מְסָרֵב opcode ותhpמין descriptor הַחַיָּה מְדַחֲלִים לְהַעֲלוֹת ובהִפְסָדַיִת תּוֹדֶרֶת לפֶּרַע אֲזַל.
- הָאַזָּה היברידית בין גרעיני: `LinuxWake` מחזיק בדגל מודעות, `eventfd` ותhpמין descriptor הַחַיָּה הַמְפַנֶּה; כאשר גרעין הַמְפַנֶּה לא ּפאַשׁ אַזָּה אינות spawns calls שִׁרְוָה, בין גרעיני עבודה מְדַחֲלִים לְהַקְדִּיםִית קָטֶה handle של `IORING_OP_MSG_RING`, וּמִישורִי 线程 פִּסְחוֹת ל`eventfd`.
- פִּסְחָה לא רציפה ורישום יַתִּים: `OpFuture` בִּפְעִילַת ִ丢弃 בּמצב מֻחְבָּר פִּסֵחַ ּפְרָטִי של ּפוֹאֶלְקֶטֶר וסימון לּפִסְחָה לא רציפה, ובהַאַחֲרָה return מנוवָּה של ה内核 משחררת ּפוֹאֶלְקֶטֶר, שליחֵי ּפוֹאֶלִירִיָּה borrowed or descriptors מקבילָה מְקֻבֶּלֶתחֲדָשָׁה.
- המתנה להגשה יחידה: אימות הערור והגשה הזמנית נכנסים לגרעין באמצעות אותו `submit_and_wait(1, ...)`, וסבב ההמתנה אינו נטען עוד בהזמנת מערכת נוספת עבור ההגשה.
- מחזור מזוגיות חסונית: פתיחת מסלול קצר ופיזור־אגירה קטנים חולקים את אותו `ScratchPool` בדרייבר, מזוגיות המסלול וטבלאות ה־`iovec` מחזוריות בין סבבים, ונאספות בקצב מוגבל לפי גבול הרב־קוימות בעת המנוחה.
- חיפוש חניה יחיד: אירועי השלמה משתמשים בהזמנת `get_checked_mut` אחת לבדיקת הדור ולשליפת החניה בו־זמנית, השלמות ששוחררו או שתפוגו נזרקות ישר, ללא חיפוש חוזר בטבלה.
- הרסית סנכרונית: `LinuxFile` ו־`LinuxSock` שותפים ל־`Rc<OwnedFd>` בעקרון יחיד, פעולות במסלול מחזיקות כל אחת סככה; `Drop` דרך `file_drop` / `sock_drop` המוגדרים משחרר את המשאב בצורה בטוחה גם בעת ביטול, בבית־ההזמנה, ללא צפיחת משימות.
- איסוף המנוחה המותנה: `has_dirty_reclaim` נגדר כ־true רק כאשר מופיעות דפים ניתנים לאיסוף ב־slab, נרשם צמד איסוף, או שמזוגיות הזמנית חרגה מגבול הרב־קוימות, ולכן סבב המנוחה יכול לחסום ללא הגבלה ללא סיבובים חסרי תועלת.
- פרוסי יכולות מקבילים: `uring`, `poll` ו-`net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` - כל אחד מוגדר כ-feature gate נפרד לקומפילציה; יעדים שאינם לינוקס מקומפלים כספריה ריקה, ומבטיחים שה-workspace העליון יכול לעבור בדיקות בין־פלטפורמיות.
- זיהוי חומרה וסביבה: המודול `tune` קורא את `topology/core_type` ו-`cpu_capacity` להבחנה בין ליבות Perf/Eff (כשאין קובץ או שהערך לא־ידוע, כולן נחשבות Perf), סורק את שרשרת האבות של `cpu.max` ב-cgroup v2 (או `cpu.cfs_quota_us` תחת עיקור `cpu,cpuacct` ב-cgroup v1) לקביעת התקציב ה-CPU, וזיהוי מצב אנרגיה נמוכה מתוך סרגל ACPI או מצב סוללה; `profile_env` מאגד את התוצאות ל-`ProfileEnv`. `probe_eff_cpu_li` מספק רשימת ליבות אנרגיה־יעילות באותו זיהוי, `confine_eff_cpu` מגביל עובדי blocking לקבוצה זו, ו-`bind_local_numa` מגדיר `MPOL_PREFERRED` ל-NUMA node של הליבה המותרת הראשונה; קוראים המחזיקים טופולוגיה משתמשים ב-`bind_local_numa_node` להצבעה ישירה על node; כשהגרעין לא תומך, אין הרשאות, או node חורג - מוחזר `false` ללא כישלון.
- פרימטיביים משותפים ללינוקס: טופולוגיה, שעון, מנוע אותות, סריקת ספרייה בלוקים, יליד תהליך, זיכרון משותף, ניטור קבצים ו-TLS בגרעין - כולם מיושמים במרכז ב-[hio_linux_sys](https://docs.rs/hio_linux_sys); ה-crate הנוכחי מבצע רק קישור חוזים ורי־יצואה.

## תּוֹדֶרֶת ְּכַלְיָה

| שם האפשרות | נפתח גם              | יכולות חדשות                                                                                   |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| אפשרויות ברירת־החדש | `uring`, `poll`   | שני צדי אחורי לבחירה                                                                            |
| `uring`  | אין                   | לולאת `io_uring` מבוססת-השלמה, קודי פעולה גולמיים של החוג `op_code`                           |
| `poll`   | `hio_epoll`           | לולאת `epoll` מבוססת-מוכנות                                                                   |
| `net`    | אין                   | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` משותפים לשני צדי האחורי; טבלת משבצות קובץ קבועה ל-`io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; ב-`io_uring` קליטת חביות מנוהלת דרך בריכת חביות (כולל השלמת `ENOBUFS`) ו-`SEND_ZC`; ב-`epoll` שליחה וקליטה מבוססות-מוכנות |
| `ktls`   | אין                   | התקנת מפתח דרך `SOL_TLS` / `TCP_ULP`; כשגם `tcp` נפתח, `LinuxSock` מיישם `AsKtlsFd`            |
| `udp`    | `net`                 | `UdpDriver`, שליחה וקליטה בקבוצות של 64 חביות ומסלול מהיר לא־בלוקי ל-burst; ב-`io_uring` גם תجميع GSO/GRO |
| `uds`    | `net`                 | יישום `UdsDriver`, יצירת חיבור, שליחה וקליטה אסינכרוניים דרך נתיבי `AF_UNIX` ושקעים אבסטרקטיים |
| `fs`     | אין                   | `LinuxFile`, `FsDriver` לקריאה וכתבה בנקודתית, `O_DIRECT`, `fsync`/`fdatasync`, שינה מראש וניהול ספריה |
| `signal` | אין                   | `SignalDriver`, `LinuxSignal`; שני צדי האחורי משתמשים באותו מנוהל `sigaction` ובמשבצת מית עוררות |
| `shm`    | אין                   | `ShmDriver` ו-`LinuxShm`                                                                        |
| `proc`   | אין                   | `ProcSpawnDriver`, `proc_spawn` ו-`proc_kill`                                                   |
| `tty`    | אין                   | `TtyDriver` ו-`LinuxRawGuard`                                                                    |
| `watch`  | אין                   | `WatchDriver`, ניטור ספריה, המתנה לסיום תהליך והמתנה למית גולמי                              |

נדרשת לפחות `uring` או `poll` אחת, אחרת הקומפילציה ליעד לינוקס תיכשל. כשגם `fs` ו-`tcp` נפתחים יחד, `LinuxDriver` מיישם גם את `SendFileDriver`: `io_uring` דרך `splice` בבריכת צינורות, `epoll` דרך `sendfile`.

## ּפַנִּיָּה

ה-crate הנוכחי שומר רק על בחירת צד האחורי ורמת הידיות הניידות; היישום של שתי לולאות האירועים נמצא ב-crate של כל צד אחורי.

- `src/lib.rs`: הִתְקָּבְלֵי מְפַנִּיָּה, עַלְיֵי تּוֹדֶרֶת וּפֵעוּלִי צָרִיךְ crate root.
- `src/tune.rs`: סוגי ליבות P/E ורשימת ליבות אנרגיה־יעילות, התקציב ה-CPU ב-cgroup, מצב אנרגיה נמוכה וזיהוי NUMA קרן־מקומי.
- `src/select/mod.rs`: בחירת `LinuxBackend`, זיהוי חד־פעמי, והעברת חוזים של `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ו-enum הידיות השונים.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` משותפים לשני צדי האחורי; `LinuxSock` תומך בהתקנת `AsKtlsFd` דרך מפתח.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: העברת חוזי הדרייברים לפי צד האחורי הנוכחי אל `io_uring` או `epoll`.
- טופולוגיה, שעון, מנוע אותות, סריקת ספרייה בלוקים, יליד תהליך, זיכרון משותף, ניטור קבצים ו-TLS בגרעין - כולם מיושמים ב-hio_linux_sys; שורש ה-crate רק משכפל את `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ומסגרת kTLS.
- יישום `io_uring` מבוסס-השלמה (ABI גרעין, חוג, ביטול, עוררות, שקעים, בריכת חביות ופרימטיביי קובץ) נמצא ב-[hio_uring](https://docs.rs/hio_uring).
- יישום `epoll` מבוסס-מוכנות נמצא ב-[hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: ּפֶּהְרָאָה של מודעות عبر 线程, noops לא רציפים וּpfְרָט ּפוֹאֶלְקֶטֶר של时限.

## ּפֵעוּל ותfpمּשׂ

ּפֶּהְרָאָה שלמלאה הרצה מַלּוּאַת ל نەگىزدىك `examples/wake_cancel.rs`:

```rust
//! עוררות מעורבת, no-op אסינכרוני והחזרת חבית תפוגה על לולאת אירועי לינוקס אחת.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// הדגמת ריצה.
  pub fn run() -> io::Result<()> {
    // no-op גולמי ומשבצת תפוגה קיימים רק בצד האחורי המבוסס-השלמה.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // שרתי מערכת רגילים אינם מחזיקים חוג, ולכן יכולים רק להגדיל את מונה האירועים.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // no-op אסינכרוני מבוצע דרך אותה לולאה.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // תפוגה מחזיקה את החבית בחיים; בסיום התפוגה היא מוחזרת כמות שהייתה.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### בחירת צד אחורי

- `LinuxBackend::Auto` מזהה באופן אוטומטי: משתנה הסביבה `HIO_LINUX_BACKEND` נבדק קודם, לאחר מכן נקרא `/proc/sys/kernel/io_uring_disabled`, ולבסוף מתבצעת בדיקה אמיתית של `io_uring_setup`; חוג שהוקם בהצלחה נכנס לשימוש מיידי, ללא יצירת חוג זיהוי נוסף.
- `HIO_LINUX_BACKEND` מקבל `auto`, `uring`, `io_uring`, `epoll` ו-`poll`; ערכים אחרים מחזירים `InvalidInput`.
- `LinuxDriver::with_backend` מאפשר לכפות צד אחורי במפורש; בקשת צד אחורי שלא כולל בקומפילציה מחזירה `Unsupported`.
- `LinuxDriver::backend` מחזיר את `IoUring` או `Epoll` בפועל בשימוש.
- `LinuxPlatform::new_driver` שקול ל-`LinuxDriver::new`, במצב אוטומטי.

### ּפַעֲלֵי הַנּוֹהִים الجذر ודהצהציה عبر גרעיני

- `LinuxPlatform` ּפְעִילוּת `Platform`, crét הַמְיָּרֵר `new_driver` `Rc<LinuxDriver>`مەكتەبط ל线程 הַפּוֹעֵל ו`LinuxWake` ที่ può לעבור عبر 线程.
- `LinuxDriver` מיישם `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ומספק `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ושיטות תצפית על מצב (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). בצד האחורי `epoll` אין משבצות חוג גולמיות; שיטות התצפית מחזירות אפס או `false`, ושיטות השליחה מחזירות `Unsupported`.
- `LinuxWake` מיישם `RemoteWake`; `wake` מיועד לשנתיים רגילים, ו-`wake_from_core` מעדיף העברה ישירה דרך חוג הודעות כשהשנית מריצה מחזיקה את הdriver ושתיהן `io_uring`; אחרת - הפכה ל-`eventfd`.
- `op_code` פוֹרֵחַ כּנּוּת opcode `io_uring` לְמְסָרֵבים מְלַחְמִיתִים.

### ּפָּשָׂה טוֹפּוֹלֿוֹגִיָּה ווירוּח

- `LinuxTopo` ּפְעִילוּת `Topology`, מקראו CPUs משתzione, אֱגוֹת NUMA, ּפוֹאֶלים hyperthreading וחִיּוּב cpuset/cgroup, מציע יסָר ּפַשִּׂר גרעין.
- `LinuxClock` ּפְעִיلُوت `Clock`, `mono_now_ns` מְשִׁיבְבְּגָּל timestamp מוֹנוֹטוני נּנּוֹ秒.
- `platform::IS_NATIVE` מְסַמֶּה האם פִּרְיָההַקְרָבָה הַקְּרָבָה הַמְפַנְּנֵה Linux.

### Sockets וגרן שליחֵי קבצים קבועים pad

חִיבוב ַע לְהַעֲלוֹת תכונות `net`.

- `UnboundSock` מאגד מית שקע בסיסי שעדיין לא קושר ללולאת אירועים ספציפית (מיישם `AsRawFd` ו-`AsFd`; `domain` / `sock_type` להצגת משפחת הפרוטוקול וסוג השקע), וניתן להעבירו לליבת יעד דרך `sock_adopt`.
- `LinuxSock` מורכב מ-`io_uring` או `epoll`, ומספק `raw_fd`, `domain`, `sock_type` ו-`detach_fd`; וריאציית `io_uring` כוללת גם אינדקס משבצת קובץ קבועה `fixed_idx`, שנורסת אוטומטית ב-fall מבעלות ומסגרת המית.
- `LinuxBufPool` ו-`LinuxManagedBuf` מספקים חביות קליטה מנוהלות לפי עריסה עמודתית, עם תצפית על `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; וריאציית `io_uring` כוללת גם `pbuf_active`, `enobuf_cnt` ו-`alloc` ישיר; וריאציית `epoll` שוכרת לפי רמזי עמודות מהגרעין.
- שני צדי האחורי של `LinuxDriver` ממשים `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ברירת־החדש `sock_drop`); תצפית טבלת הקבצים הקבועה (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) מחזירה אפס תחת `epoll`.

### פִּשְׁרָה TCP וּצִפּוּף 内核

- بشكلעהលো תכונות `tcp`, `LinuxDriver` ּפְעִיلُوت `TcpDriver`, מᠮᠦطָה `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (протаובי טָבוּעַ קשר TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו`tcp_shutdown`.
- בִּפְעִيلַת כּלּוּי `tcp` ו`ktls`, oshirilishi `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` undinar và גרסאות Struk `TlsCryptoInfo`, `LinuxSock` מציע `AsKtlsFd` ngugemתהילְפַיִת 鰒癸 内核 key.

### פִּשְׁרָה בתים יתְּמָה קטעים UDP

חִיבוב ַע לְהַעֲלוֹת תכונות `udp`.

- `LinuxDriver` ּפְעִיلُوت `UdpDriver`, מחsavים הַנְּבִיִית (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), קבּלָה וּפִשְׁרָה בּdá and وجملة (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) וּgranة سريع בלתי מונע (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- מַגְבִּיהַת בַּת של 64 datagrams, מַגְבִּיהַת בעלויות packets של GSO מְקַצֵּב לפי ּפוֹרָटкол ל‑ 65507 bytes IPv4 / 65487 bytes נטִי IPv6 ($`gso_max_seg$` probe בּוף אוֹ degrades לсегкод 1); במקרה 内核 tidak משלים `UDP_SEGMENT` אוֹ פוֹצֵר Errors ologiquement, cuts כהַצִּיעַשלא auto-splits hoặc crosses path pundiׁית `sendmmsg`.

### Sockets של domain Unix

חִיבוב ַע לְהַעֲלוֹת תכונות `uds`.

- `LinuxDriver` ּפְעִיلُوت `UdsDriver`, מציע `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו`uds_shutdown`, משלים path웍域 sockets аបstrack namespace.

### פְּעוּלוֹת קבצים וּפִשְׁרָה פְּרֻיָה אַזְכּוּר

- לאחר פתיחת ה-feature `fs`, נייצא `LinuxFile` (`raw_fd` ו-`AsRawFd`); `LinuxDriver` מיישם `FsDriver`: `Cap::direct_io` אמת, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (ב-`io_uring` - `SyncMode::Data` ו-`SyncMode::Barrier` דרך `IORING_FSYNC_DATASYNC`; ב-`epoll` - `fdatasync`; `SyncMode::Full` דרך `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ברירת־החדש `file_drop`, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- כשגם `fs` ו-`tcp` נפתחים יחד, `LinuxDriver` מיישם `SendFileDriver::send_file_raw`: `io_uring` שומר צינורות מותאמים בליבה ומועבר באופן אסינכרוני טווחי קובץ לשקע זרם דרך `splice`; `epoll` מבצע את ההעברה הריקה-מקריאה זו דרך `sendfile(2)`.
- `io_uring` תומך בחביות קבועות: `register_buf_li` רשם `IORING_REGISTER_BUFFERS` ברשימת `IoSliceRaw`; `file_read_fixed_at` ו-`file_write_fixed_at` עובדים לפי אינדקס משבצת דרך `READ_FIXED` / `WRITE_FIXED`, ומחסכים את עלות נעילת העמודות בכל העברה; `unregister_buf_li` מבטל הרשמה, והשחתת הdriver מבטלת אוטומטית לפני סגירת החוג.
- `register_buf_li` היא שיטה `unsafe`: בזמן הרשמה, כתובת ואורך החבית חייבים להישאר תקפים - לא ניתן לשחרר או להשקיע מחדש. בצד האחורי `epoll` אין טבלת חביות קבועה; הרשמה מחזירה `Unsupported`, וביטול הוא no-op.

### בְּנִיָּה עֵצָה لّا Linux

ביעדים שאינם לינוקס, לא נייצאו דרייברים, טיפוסים לרשת וקבצים; גוף ה-crate ריק, ומבטיח שה-workspace העליון יכול לעבור קומפילציה ובדיקות בין־פלטפורמיות בסביבות כמו macOS ו-Windows.
