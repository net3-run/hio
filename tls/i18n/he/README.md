[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

שכבת ה-TLS של hio. היא מפעילה ישירות את מכונת המצבים של [rustls](https://docs.rs/rustls) ללא חציצה, מעל כל זרם `AsyncReadRent + AsyncWriteRent`, ואינה מחזיקה יותר חוצצי קבלה ושליחה קבועים של 16 KB לכל חיבור.

טקסט מוצפן נקרא לתוך בלוק ממאגר החוצצים ומועבר במקומו ל-rustls לעיבוד, והטקסט הגלוי שפוענח נכתב ישירות לחוצץ של הקורא; כל בלוק מוחזר למאגר מיד כשהוא מוצה. חיבורי keep-alive בטלים אינם תופסים אף בלוק חציצה, ומכונת המצבים במרחב המשתמש תופסת כ-1.2 KB.

ב-Linux, לאחר הפעלת תכונת `ktls`, מפתחות הקבלה והשליחה מועברים לליבה מיד עם השלמת לחיצת הידיים: הגנת הרשומות עוברת לתוך הסוקט, זיכרון ה-TLS במרחב המשתמש יורד ל-0, ומנגנוני שליחה ללא העתקה, כגון `send_file`, יכולים לפעול ישירות על החיבור המוצפן.

## תכונות עיקריות

- מכונת מצבים ללא חציצה: החיבור שומר רק את המצב ואת טבלת המפתחות של rustls, ללא חציצה כפולה של רשומות שיכולה לגדול.
- אפס תפיסה במצב בטלה: חלון הטקסט המוצפן (`rx_buf`) והטקסט הגלוי הזמני (`PlainBuf`) הם שני בלוקים עצמאיים המוקצים לפי דרישה. כל אחד מהם מוחזר מיד ל-`BufPool` כשהוא מתרוקן או בטל, ו-`live_block_cnt` חוזר ל-0; חלון הטקסט המוצפן מתחיל מ-4 KB וגדל לפי הצורך.
- קריאה וכתיבה זורמות ברמת הרשומה: כל פעולת קריאה או כתיבה מעבדת רשומה אחת, חוצצים גדולים מחולקים אוטומטית, ואם החוצץ קטן, שארית הטקסט הגלוי נשמרת זמנית לקריאה הבאה.
- סגירה חלקית נקייה: בנתיב מרחב המשתמש, `shutdown` שולח תחילה `close_notify` ולאחר מכן סוגר את כיוון הכתיבה של השכבה התחתונה; לאחר שהצד השני נסגר, הקריאה מחזירה 0, וקיטוע מדווח כ-`UnexpectedEof`.
- העברה לליבה: בעת הפעלת תכונת `ktls`, המערכת מזהה אוטומטית את מודול `tls` של הליבה ועוברת לליבה כשלחיצת הידיים הושלמה ואין נתונים שאריים; אם הליבה אינה תומכת, החיבור נשאר במרחב המשתמש בצורה חלקה.
- העברה שקופה של מנהל ההתקן: `TlsStream` מעביר את `AsDriverSock`, ו-`hio_fs::send_file` יכול לכתוב ישירות על זרם TLS.
- המשא ומתן של ALPN: `alpn_protocol` מחזיר את פרוטוקול היישום שנבחר בלחיצת הידיים; `h2` ו-`http/1.1` נשמרים כסמן של בית אחד, שניתן לקרוא גם לאחר ההעברה לליבה.
- פיצול דופלקס מלא: `into_split_with` מפצל את החיבור למחצית קריאה ומחצית כתיבה באמצעות פונקציית closure שמספק הקורא. שתי המחצויות חולקות את אותו מצב TLS, לכל כיוון יש שער חד-ליבתי משלו, והקריאה והכתיבה יכולות להתקדם במקביל.

## הסמנטיקה לאחר ההעברה לליבה

לאחר שהגנת הרשומות מועברת לליבה, מרחב המשתמש אינו מנתח יותר אף רשומת TLS, ומכך נובעים שלושה הבדלים:

- אם שכבת התעבורה אינה תומכת בהודעת הבקרה `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), רשומות בקרה שלאחר לחיצת הידיים (כגון `NewSessionTicket` ו-`close_notify` ב-TLS 1.3) יגרמו לקריאות הליבה להיכשל עם `EIO`, במקום שיוחזרו כטקסט גלוי. בשרת שהועבר לליבה, אם הצד השני קורא באמצעות `recv`/`read` רגילים, יש להגדיר `send_tls13_tickets = 0`.
- הליבה אינה יכולה לשלוח `close_notify` מיוזמתה, ולכן `shutdown` לאחר ההעברה מבצע רק סגירה חלקית של TCP.
- KeyUpdate ומטמון כרטיסי ההפעלה משוחררים יחד עם מכונת המצבים במרחב המשתמש, ואינם מתוחזקים יותר לאחר ההעברה.

## מבנה המודולים

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` והמנגנון המפעיל את מכונת המצבים.
- `src/ktls.rs`: המרה ב-Rust טהור של מפתחות תעבורה ל-`KtlsKey`, וגילוי פרוטוקול השכבה העליונה `tls` בליבת Linux.
- `src/error.rs`: `TlsError` והמיפוי ממנו ל-`io::Error`.
- `examples/tls_echo.rs`: הדגמה מלאה של לחיצת ידיים, הד וסגירה.

## שימוש

הלקוח משתמש ב-`TlsConnector::connect`, והשרת ב-`TlsAcceptor::accept`. שניהם מקבלים כל זרם המממש את `TlsIo`, ויכולים לחלוק את אותו `BufPool`.

כדי להפעיל העברה לליבה, יש תחילה לאפשר חילוץ מפתחות, ולאחר מכן להפעיל את תכונת `ktls` בבנייה ל-Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

לאחר הגדרת `alpn_protocols` בתצורת rustls, אפשר לתשאל את תוצאת המשא ומתן עם סיום לחיצת הידיים:

```rust
let proto = tls.alpn_protocol();
```

## פיצול קריאה וכתיבה

לאחר השלמת לחיצת הידיים אפשר לפצל את `TlsStream` לשתי מחצויות, כך שהקריאה והכתיבה יתקדמו כל אחת בנפרד:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` מקבל רק `FnOnce(S) -> (R, W)` אחד, ולכן שכבת TLS אינה תלויה בסוג סוקט מסוים, וכל פונקציית closure שמסוגלת לפצל את התעבורה מתאימה.

שתי המחצויות חולקות את מצב ה-TLS ושני שערים חד-ליבתיים, אחד לכל כיוון: קריאת טקסט מוצפן תופסת רק את שער הקריאה, שליחת רשומות תופסת רק את שער הכתיבה, וכאשר צד אחד ממתין לרשת הצד האחר עדיין יכול לשלוח. כל מחצית מספקת את `is_ktls_offloaded`, `user_tls_size` ו-`alpn_protocol`. לאחר הפיצול, שאילתות ALPN נענות ממטמון של בית אחד; פרוטוקולים שאינם `h2` או `http/1.1` מדווחים על ידי `TlsStream` רק לפני הפיצול.

הדוגמה המלאה והניתנת להרצה שלהלן תואמת את `examples/tls_echo.rs`:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
