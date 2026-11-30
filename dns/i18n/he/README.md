[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

שכבת פיענוח DNS של hio. היא מבצעת שאילתות שמות מתחם בתוך רצה אסינכרוני לליבה יחידה, ולא משליכה עוד קריאות סנכרוניות חוסמות כמו `getaddrinfo` לבריכת נדנדים. הסוקטים מגיעים מ־[hio_net](https://docs.rs/hio_net), וחוזה ניהול הנהג שליחה/קליטה מגיע מ־[hio_trait](https://docs.rs/hio_trait).

חבילות השאילתה נכתבות לזיכרון מרוץ קבוע; תגובות נפיענות באתר על החבילה המקורית. תוצאות הפיענוח נשמרות במטמון בליבה לפי TTL, ושאיילתות מקביליות באותו שם שולחות חבילת רשת אחת בלבד. בשמות מתחם דו־סטאק, פיענוח `A` ו־`AAAA` מתבצע במקביל לפי RFC 8305, ולאחר מכן רשימת כתובות מתחלפת מובילה למרוץ הקמת חיבורים.

## תכונות מרכזיות

- קידוד ופענוח ללא השאלות מה־heap: `encode_query` כותב את השאלה למערך מרוץ של 512 בתים, `decode_reply` קורא את התגובה באתר. צ'יינים מוצמטים מאפשרים רק קפיצות אחוריות מחמירות; מספר הקפיצות, גבול היעד ואורך השם כולם כפופים לגבול עליון. צ'ייני מעגל זדוניים יניבו `PointerLoop` או `MalformedPkt`.
- מטמון TTL קומפקטי: LRU דו־קישורי בגודל קבוע; תאים ממוצאים מרשימה פנויה, והמטמון אינו צומח מעבר לגבול. כל רשום רושם רגע תפוגה מוחלט; הוק רחשה בתדירות 1 Hz פוער רשומות תפוגות.
- מיזוג שאילתות בדרך: שאילתות מקביליות לאותו `(שם_מתחם, סוג)` משתפות צ'יין `Notify` אחד; רק הלקוח הראשון פונה לרשת, והשאר קוראים את אותה תוצאה לאחר עירור. גם אם המוביל בוטל, תוצאת תפוגה נפרסמת; קוראים מאוחרים לא ייתקעו לנצח.
- מרוץ דו־סטאק: קודם כל, שאילתות `AAAA` ו־`A` יוצאות בו־זמנית; המשפחה הצלחתה נשמשת מיד. אם `A` מצליחה קודם, המשפחה השנייה מקבלת זמן רדוף של 50 מילי־שניות. אם משפחה נכשלת או ריקה, השנייה ממשיכה עד תפוגת השאילתה שלה, ולא מתירה נטישה מוקדמת בשל כשל משפחה בודדת. בהקמת חיבור, IPv6 ו־IPv4 מתחלפים במרווח 250 מילי־שניות בין ניסיונות; כשל הניסיון היחיד בדרך, הכתובת הבאה מופעלת מיד; החיבור הצליחה הראשון מביא ביטול כל המשימות הפסולות ומאפשר החזרת הסוקטים שלהן.
- שני נתיבים – UDP ו־TCP: תגובות רגילות עודות ב־UDP; כשתכונת `tcp` פעילה והנהג מיישם `TcpDriver`, תגובות עם דגל קיצוץ מתחלפות אוטומטית לשהיית TCP עם קידומת אורכה של שני בתים.
- תצורת מערכת: `load_system_cfg` קורא את `/etc/resolv.conf` ו־`/etc/hosts`. כאשר קבצים חסרים, נופלים ל־`127.0.0.1:53` ולטבלת מארבים ריקה; סביבות ארגז חול ו־Miri מתנהגות באופן עקבי.

## מבנה מודול

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` והגנת צ'יינים מוצמטים.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ו־`load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, טבלת תאים LRU ומיזוג שאילתות בדרך.
- `src/resolver.rs`: `Resolver`, אחראי על טבלת מארבים, מטמון, שהיות UDP ונפילה ל־TCP.
- `src/eyeball.rs`: החלפת כתובות, מרוץ פיענוח דו־סטאק ומרוץ הקמת חיבורים.
- `examples/dns_resolve.rs`: הדגמה מלאה של פיענוח, החלפת כתובות ומרוץ.

## דוגמת שימוש

הדוגמה המלאה והניתנת להפעלה להלן מתאימה ל־`examples/dns_resolve.rs`:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## ממשק פיענוח

`Resolver::resolve` מושך ערכים בסדר: טבלת מארבים, מטמון TTL, מיזוג בדרך, שהיית UDP, ומחזיר רשימת כתובות לסוג ש־נבקש. שמות מתחם מנורמלים לאותיות קטנות ונקודה אחרונה מוסרת; פורמט IP מחזיר את עצמו ישירות.

`Resolver::resolve_auto` זמין כשתכונת `tcp` פעילה. הוא קודם כל עובר על נתיב UDP זהה; עם קבלת דגל קיצוץ, הוא מתחלף אוטומטית לשהיית TCP וכותב את התוצאה המלאה לאותו מטמון.

`connect_happy` גם כן מפיענך כתובות דו־סטאק דרך `Resolver::resolve_auto`, ולכן תגובות UDP קצוצות עוברות קודם ל־TCP לפני כניסה למרוץ הקמת חיבורים.

`Resolver::new` משתמש בשעון המערכת ובמטמון ברירת המחדל; `Resolver::with_cache` מקבל מטמון מותאם, נוח לבדיקות או לשתף תוצאות קיימות.

## ממשק קידוד/פענוח

`QType` מסמן `A` או `AAAA`. `encode_query` כותב שהיית ריקורסיבי למערך 512 בתים של הלקוח ומחזיר את האורך; `decode_reply` מאמת מזהה עסקה, ביטים של תגובה וצ'יינים מוצמטים, ומחלץ דגל קיצוץ, TTL מינימלי ורשומות כתובות.

## ממשק תצורה

`DnsCfg` שומר רשימת שרתי שמות, טבלת מארבים, תפוגה חד־פעמית ומספר סיבובי ניסיונות. ברירת המחדל: תפוגה של 250 מילי־שניות, שני סיבובי ניסיונות.

`parse_resolv_conf` ו־`parse_host_file` הן פונקציות פיענוח טקסט טהורות, ללא גישה למערכת הקבצים. `load_system_cfg` קורא קבצי פלטפורמה וממלא את התצורה; קבצים חסרים משאירים שרת לולאת משוב וטבלת מארבים ריקה.

## ממשק מטמון

`DnsCache` שומר רשימות כתובות עם מפתח `QueryKey`. `insert` כותב עם TTL לשנייה, `get` קורא ומרענן סדר LRU, `evict_expired` מנקה מיד רשומות תפוגות. אם המטמון נוצר בתוך הקשר של ליבה, הוא רשם אוטומטית הוק רחשה בתדירות 1 Hz.

## ממשק מרוץ

`interleave_addr_li` מייצר רשימת כתובות יעד בהחלפה של IPv6, IPv4.

`race_resolve` מפיענך שתי משפחות כתובות במקביל; הראשונה להגיע נעשית שימוש בה מיד, והשנייה מקבלת זמן רדוף של 50 מילי־שניות.

`race_connect` מופעל ניסיונות חיבור אחד אחרי השני במרווח נתון; עם קבלת התוצאה הצלחה הראשונה, שאר המשימות מבוטלות.

`connect_happy` זמין כשתכונת `tcp` פעילה; הוא שולב פיענוח, החלפת כתובות ומרוץ הקמת חיבורים בקריאה אחת, ומחזיר את הזרם המנצח ואת כתובת הצד השני.
