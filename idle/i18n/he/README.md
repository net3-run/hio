# hio_idle

שכבת ניטור אגרגטיבית לחיבורי TCP במצב ריק בצפיפות גבוהה ב-hio, המרכזת את המתנה הריקה של כמות אדירה של חיבורי אורך-חיים ארוכים מ"משימה אסינכרנית אחת לכל חיבור" לטבלת דפים יחידה עם ריבוי מסלולים אגרגטיבי ברמת מערכת ההפעלה.

נתיב החם של `TcpStream` לחיבורים עמוסים תקינים אינו מחדיר שום גיבויי תכונה או בתים נוספים כלל; רק לאחר העברת חיבורים שותקים ל-`IdleTcpSet<D, T>` נאגרים שקעים נייטיביים ומטא-נתונים פנימיים אופציונליים `T` בחבילות דף, ותומך נתיב מהיר לפריימים קצרים ל-`try_recv` / `try_send` / `rearm` ללא ביטול חניה וללא יצירת משימה.

## השוואת מדידת זיכרון בפועל

עם סוּיט [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) בגלגל מבודד נפרד (כולל סטטיסטיקות heap גלובליות באמצעות `CountingAlloc` ודגימות RSS מערכת, עם אימות סכמי XOR הדדיים זהים ברמת runtime):

Linux x86_64 (`sea` Ubuntu, 20,000 חיבורים ריקים, 8 פורטי האזנה):

| שגרת הרצה | גידול heap במצב ריק (KiB) | גידול heap בשיא (KiB) | צריכת heap לכל חיבור (B) | גידול RSS במצב ריק (KiB) | פינוי heap בסגירה מלאה |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (משימה לכל חיבור + מרפד 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` ללא מרפד לכל חיבור) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (משימה ללא מרפד לכל חיבור) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle`** (`IdleTcpSet`, ללא משימה לכל חיבור) | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (מכונה מקומית, 2,000 חיבורים ריקים, 8 פורטי האזנה):

| שגרת הרצה | גידול heap במצב ריק (KiB) | גידול heap בשיא (KiB) | צריכת heap לכל חיבור (B) | גידול RSS במצב ריק (KiB) | פינוי heap בסגירה מלאה |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

בגודל של 20,000 חיבורים, זיכרן ה-heap במצב ריק בתהליך המשתמש של `hio-idle` מהווה רק 1/305 מ-`tokio-buf` ו-1/48 מ-`tokio-readable`; לאחר ששיא הרכב חוזר למצב ריק סטטי, משוחרר יותר מ-98% מזיכרן ה-heap הזמני.

## תכנון ליבה

- אחסון סלטים צפוף: `ParkedUnix<()>` קבוע ב-8 בתים, `ParkedWin<()>` עד 40 בתים; מתבסס על `[MaybeUninit<T>; 64]` ללא discriminant ושימוש חוזר ב-$O(1)$ של `hole_li` ב-`PagedGenSlab<T>`, לאחר חניה אגרגטיבית של חיבורים אינם נשמרים פריימי משימה או מרפדי קליטה.
- Linux (`epoll_ctl_mod`): משתמש במאפיין `epoll` מוטמע יחד עם `EPOLLONESHOT`, `clear_read_ready` מפעיל ריקון משני רק כאשר באמת נמחק סימן מוכנות מטופל; נתיבי העבודה הראשיים של `io_uring` ו-`epoll` לחיבורים תקינים - ללא שינויים וללא בדיקות.
- macOS (פיקיבאק של `EV_ONESHOT`): `kqueue` מוטמע נרשם כפעולה חד-פעמית, אירוע מופעל מוסר אוטומטית בגרעין, שינויי `rearm` מצורבים בצבירה ומגדשים בפעם אחת בזמן שליפת `kevent64` הבאה, בסגירה `close` נסגר ה-fd ישירות וחוסך קריאת מערכת `EV_DELETE`.
- Windows (`WakePage` מוגברת ל-512 בתים + בדיקת חיים באפס בתים): מנצל `WSARecv` ללא מרפד באפס בתים דרך IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), ללא נעילת אגף זיכרון לא-מופצל; כל 64 סלטים משתפים `WakePage` מוגברת ל-512 בתים, `RawWaker` מסתיר את 9 ה-bits התחתונים באמצעות תיחום מצביע קפדני עד בסיס הדף ובדוק דור, ומבטיח כי `Waker` לא ייתלה ולא יהיה ABA.
- נתיב מהיר פנימי: `try_recv`, `try_send`, `rearm` מבצעים שליחה/קליטה לא-חוסמת והתקנה באתר ישירות על הסלט החניוני; תשובות לפקודות קצרות אינן מגישות ביטול חניה, דגימה מחדש או הרשמה מחדש.
- פנוי ברמת דף: לאחר ש-`close` או `unpark` מרוקים דף שלם, נקראת `reclaim_idle()` המשוחררת באופן סינכרוני דפי `Slab` ריקים לחלוטין ו-`WakePageHandle` של Windows בחזרה למקצב.

## גיבויי תכונה

- בנייה ברירת מחדל: מתרגם רק את פלטפורמת המענן הנוכחית ותומך `PagedGenSlab`.
- `mock`: מפעיל את מאגר הזיכרון הדטרמיניסטי `MockIdleSet` למבחנים ולדוגמאות רב-פלטפורמיות ללא גרעין.

## פריסת קבצים

- `src/lib.rs`: חוזה `IdleKey`, `IdleEvent`, `IdlePollDriver` ונקודת כניסה מאוחדת `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` ב-8 בתים משותף ל-Linux ול-macOS, סימני מצב ולולאת `UnixPoller` ראשית.
- `src/linux.rs`: `LinuxIdleSet<T>` המבוסס על `epoll` מוטמע.
- `src/macos.rs`: `MacIdleSet<T>` המבוסס על `EV_ONESHOT` ותור פיקיבאק בצבירה.
- `src/windows.rs`: `WakePage` מוגברת ל-512B, שומר ביטול `ZeroRecvOwner` ו-`WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` תחת תכונת `mock`.
- `examples/basic.rs`: דוגמה מלאה ניתנת להרצה: חניה, המתנה למוכנות, קריאה לאחר ביטול חניה ופנוי דפים.

## שימוש וממשק

הדוגמה המלאה הבאה ניתנת להרצה ומתאימה ל-`examples/basic.rs`:

```rust
//! דוגמה מינימלית לחניית חיבורי TCP ריקים ל-`IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
