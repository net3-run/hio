[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

הבסיס המשותף לסטק הרשת של hio. הוא מרכז את החלקים המשותפים לאחורי הטרנספורט השונים בשכבה אחת: פרשנות כתובות-מילות במקום, בריכות זיכרון לטינטיביות-לכל-ליבה, משביר אפשרויות סוקט, וידוי סוקט ליניארי שעדיין לא נטל על-ידי אף ליבה.

הממשקים מיועדים לסביבת לולאת אירועים ליבה-בד. `NetCore<D>` מחזיק נהג אחד ובריכת זיכרון אחת, `Unbound<D>` מסמן סוקט שחויג אך עדיין לא נרשם, ו-`ToSockAddr` פותר כתובות מספריות בלבד, ללא בדיקת דומיין.

## מאפיינים מרכזיים

- פרשנות כתובות ללא שיוך-זיכרון: `to_sock_addr` ו-`first_sock_addr` של `ToSockAddr` פותרים טקסט ל-`SocketAddr` במקום, ללא פרשנות דומיין. `SingleAddrIter` שומר את התוצאה ב-`Option<SocketAddr>` על הסטאק; `size_hint`, `count` ו-`ExactSizeIterator::len` נגזרים כולם משדה יחיד זה. מיושמים: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ו-`&T`; טקסט לא-חוקי מחזיר `NetError::InvalidAddr`, ומקור ריק מחזיר `NetError::EmptyAddr`.
- בריכת זיכרון לטינטיבית: `NetBufPool<D>` משתמש בשני `OnceCell` – אחד לבריכת הנהג המנוהלת ואחד לבריכת ה-arena המקומית. `NetBufPool::new` ו-`NetCore::new` בונים סלטים ריקים בלבד, ללא שיוך-זיכרון; `driver_pool` מבקש מ-`NetDriver::buf_pool_new` רק בפנייה הראשונה, כישלון אינו נשמר והפנייה הבאה מנסה שוב; `local_pool` בונה בריכה באמצעות `BufPool::with_cfg` רק בפנייה הראשונה. `alloc(size)` בוחר את `SizeClass` הקטן ביותר שמכיל את `size`, ו-`alloc_class(class)` לוקח ישירות את סוג הגודל המצוין.
- וו גבייה בתדירות 1 Hz: בריכת ה-arena המקומית, אם נוצרה בתוך `hio_exec::CoreContext`, נרשמת כ-`ReclaimHook` באמצעות `hio_exec::try_register_reclaim`, וטיק הגבייה הקצבי של המריץ קורא ל-`on_reclaim` כדי לשחרר arena ריקה. `is_reclaim_registered` מדווח על תוצאת ההרשמה; כאשר לא נכנסים לקונטקסט, הבריכה נשארת לא-רשומה, וניתן לבנות אותה לפני לולאת ההתנעה. `trim_idle_rss(now_ns)` מגביר ידנית את תהליך הגבייה זהה אם הבריכה כבר קיימת; בריכה שלא נוצרה אינה יוצרת בשל כך; `NetBufPool` מבטל את הרשמת הוו בעת שחרור.
- ידוי סוקט ליניארי לא-קשור: `Unbound<D>` מעטף `NetDriver::UnboundSock`, שומר את `Domain` ו-`SockType`, ומועבר כערך בין דירקטוריים. `adopt` צורך את הידוי ומקריא `NetDriver::sock_adopt` על הליבה-יעד; כתוצאה מכך, מאפיין זה אינו ניתן להרשמה פעמיים. `SockOpt` הוא משביר ניתן-להעתקה של `SockCfg`, ומספק `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ו-`with_v6_only`. `NetCore<D>` משתף נהג ובריכה באמצעות שני `Rc`; `clone` מגביר את מונה ההפניות בלבד.
- קיפאון נמוך וללא סינכרון בין-דירקטוריים: ה-crate תלוי רק ב-`hio_trait`, `hio_buf` ו-`hio_exec` (חוץ מ-`thiserror`), ולא ב-`hio_sync`, `hio_dns` או ב-crate פרוטוקול. `NetBufPool` משתמש ב-`PhantomData<*mut ()>` כדי לשמור על `!Send + !Sync`; `NetCore<D>` יורש את האילוצים הללו דרך `Rc<NetBufPool<D>>` הגלוי בו. בין דירקטוריים מוזזת בעלות של `Unbound<D>` בלבד. מצב פנימי של הבריכה מאורגן באמצעות `Rc`, `Cell` ו-`RefCell`, ללא פקודות אטומיות או נעילות.

## מבנה המודולים

- `src/lib.rs`: הצהרות מודול, מסמכים ברמת ה-crate, אילוצי lint גלובליים והגדרות יצוא מחדש שורש.
- `src/error.rs`: ענפי כישלון של `NetError`, alias של `Result<T>` והמרה ל-`std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` וכל יישומי מקורות כתובות.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ו-`DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ו-`NetCore<D>`.
- `examples/net_base.rs`: הדמיה מלאה של פרשנות כתובות, בריכת זיכרון לטינטיבית וסוקט לא-קשור.

## דוגמאות שימוש

הדוגמה המלאה והריצה-ליציאה הבאה מתאימה ל-`examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## רקע עיצובי

`ToSocketAddrs` בספרייה התקנית מעביר טקסט לפרשנות דומיין, שעשויה לשאת-זיכרון ועשויה לחסום, ומקשרת את הפרשנות המספרית עם הפרשנות השמותית באותו מסלול. `hio_net` מטפלת רק בכתובות מספריות: הטקסט עובר ישירות ל-`SocketAddr::parse`, ומחרוזות דומיין נשארות ל-`hio_dns` בשכבה העליונה. `ToSockAddr` מאחד בממשק (trait) מקורות שונים – טקסט, `SocketAddr`, זוגות כתובת-פורט ומטריצות – כך שקוד פרוטוקול אינו צריך להבדיל בין סוגי הקריאה; `SingleAddrIter` מאפשר להחזיר תוצאה יחידה כ-iterator, ללא צורך ב-boxing או שיוך `Vec`.

בחירת בריכת הזיכרון תלויה בהאם החיבור אכן משתמש בקליטה מנוהלת. תוכנות שמשדרות ומקליטות דרך סוקטים רגילים אינן זוכות לבריכת נהג; תוכנות שמפצרות פרוטוקול בלבד אינן זוכות ל-arena גדולה. שני `OnceCell` דוחים את זמן היצירה לפנייה הראשונה; `NetBufPool::new` אינו מייצר שיוכי-זיכרון עצמאיים, ו-`NetCore::new` משותק רק `Rc` אחד לידוי משותף. כישלון של `driver_pool` אינו נרשם לסלט, כדי למנוע משגיאה זמנית להפוך את הבריכה ללא-זמינה לתמיד. בריכת הנהג משותקת על-ידי האחורי לפי מספר חלקים קבוע, והבריכה המקומית משתתקת arena לפי כיתות גודל – שתיהן בעלות תפקידים שונים ולכן אינן מגבירות זו את זו.

ה-arena מתרחב בעת התפרצויות תעבורה; לאחר ההתפרצות, חלקים ריקים עדיין תופסים עמודות. לכל ליבה יש כבר טיק גבייה במריץ, ולכן הבריכה רק צריכה להירשם כ-`ReclaimHook`, ללא צורך במצבי זמן או דירקטורי רקע; גרינוליות של שנייה מספיקה לגביית זיכרון פנוי, מבלי שהגבייה עצמה תהיה עומס. הגבייה תלויה במריץ ולא בבריכה: קביעת מלואה מנוהלת ממקור זמן אחיד, והבריכה עצמה אינה צריכה לשאת מצבי זמן או להניח שהיא נמצאת בתוך לולאה פעילה.

מאפיין סוקט ניתן להרשמה פעם אחת בלבד; `Unbound` כופה את האילוץ הזה במערכת הסוגים דרך `adopt` בשימוש צורכי: הידוי מועבר כערך, ולאחר אימוץ הערך המקורי לא קיים עוד. מצב הבריכה שייך לליבה בודדת; `!Send + !Sync` של `NetBufPool` הופך שיתוף בין-דירקטורי לשגיאת קומפילציה; בין ליבות מוזזת בעלות של `Unbound` בלבד, והידוי הגולמי שהוא מחזיק הוא `Send`. כך אין צורך במצבים אטומיים או נעילות, והנכונות מובטחת על-ידי בעלות ולא על-ידי אפיליות סינכרון.
