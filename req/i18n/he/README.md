[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

לקוח HTTP מקומי-לינייה של hio.

מציב את URL, את בריכת החיבורים, חבילות HTTP/1.1, ריבוי-מסלול HTTP/2, HPACK, DNS, TLS ו-JSON באותה שכבה, אך כל רכיב עצמאי: כל חיבור שייך לליבה בלעדית, והמחזיק מנוהל על ידי `Rc`, `RefCell` ו-`Cell`; בנתיב החם אין נעילות או פעולות אטומיות.

שכבת העל כותבת `get`, `post` ו-`.await` בדומה ללקוחות נפוצים; השכבה התחתונה עדיין מחדשת את בריכת החיבורים לליבה-יחידה ואת חיבורי ריבוי-מסלול; המדיא-וור משתלב באמצעות `AsyncFn` של Rust 2024, וכל השרשרת עוברת מונומורפיזציה בזמן התרגום, ללא יצירת `Box<dyn ...>`.

## מאפיינים מרכזיים

- ליבה-יחידה ללא נעילה: בריכת החיבורים, טבלת הזרמים וחדרי התזרים ממוגדרים על פי בעלות לינייה, ואינם משותפים בין ליבות.
- שימוש חוזר בחיבורים: חיבורי HTTP/1.1 פנויים נאספים על פי אתר, ותגובות `keep-alive` חוזרות אוטומטית לבריכה לאחר שהתרוקנו; חיבורי HTTP/2 נשארים תמיד על פי אתר ומונצלים שוב.
- משא ומתן אוטומטי של פרוטוקול: TLS מציע `h2` ו-`http/1.1` לפי `AlpnPolicy`, ולאחר המעטפת נבחר ריבוי-מסלול או חיבור חבילות לפי `alpn_protocol`; בטקסט רגיל ניתן להשתמש ישירות ב-H2 Prior Knowledge.
- העלאה ללא העתקה: `.body_file(file, offset, len)` עובר דרך `send_file` בחיבורי טקסט-רגיל או בהעברה לגרעין; ב-TLS בצד המשתמש חוזרים אוטומטית לקריאה/כתיבה מוצפנים, ולעולם אינם עוקפים את הגנת ההרשמים.
- קבלה ללא העתקה: `chunk_managed` ב-HTTP/2 מחזיר ישירות חלקי פריימים מהבריכה; ב-HTTP/1.1 נעתיקה מהחלון הקורא של החיבור ומיד החלון מוחזר.
- מדיא-וור ממונומורפ: `AsyncFn`, `Next`, `pipe` ו-`Middleware` יוצרים צינור ללא אריזה; ניסיון-חזרה, זמן-תפוגה וכותרות מصادה נכתבים בתרגום.
- הגנה קפדנית על חבילות: סתירות ב-`Content-Length`, קיום `Transfer-Encoding` ו-`Content-Length` במקביל, obs-fold וסיכונים אחרים של "סחיפת בקשות" נדחים.
- JSON אופציונלי: `sonic-rs` נכלל רק כאשר מאופשרת התכונה `json`; בבניית ברירת-המחדר אין תלות ב-JSON.

## התחלה מהירה

הדוגמה להלן מתאימה ל-`examples/req_basic.rs`, מריצה שרת keep-alive על מודול הדמייה דטרמיניסטי, ומדגימה לפי סדר: מדיא-וור של ניסיון-חזרה, מדיא-וור של כותרת מصادה, `get`/`post` מקומי-לינייה ו-`into_buf`.

```rust
//! הדגמת HTTP/1.1 הרצה על מודול הדמייה דטרמיניסטי.
//!
//! התוכנה מריצה תחילה שרת keep-alive בתוך התהליך, ומקצרת מכוון את התגובה הראשונה כדי שיהיה לעבוד המדיא-וור של ניסיון-חזרה,
//! ואז שולחת בקשות דרך לקוח מתוגג ודרך פונקציות עזר מקומיות-לינייה.
//! לא נוגעים בשוקטים אמיתיים כלל, ולכן ניתן להריץ בכל פלטפורמה מיד.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// מספר הבייטים המרבי לקריאה יחידה של שרת ההדגמה.
const READ_CHUNK: usize = 4096;

/// גוף התגובה שהשרת מחזיר לאחר שהחיבור תקין.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // הבקשה הראשונה נתקלת בתגובה מקוצרת; המדיא-וור של ניסיון-חזרה פותח חיבור חדש ומצליח.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // מדיא-וור של כותרות מזרים שדה לבקשה רגילה.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // מסלול העזר משתמש בלקוח ברירת-המחדר המקומי-לינייה.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // פונקציית בניית המדיא-וור היא ערך רגיל; השורה הזו מדגימה שניתן לבנות ערך עזר לכותרות גם ללא החזקת לקוח.
    let _mid = header_mid("x-example", "value");
  });
}

/// להמשיך לקרוא בייטים נוספים ולהעתיק ל-`buf`; בסיום הקלט להחזיר `false`.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// לקרוא כותרת בקשה אחת ולהחזיר את אורכה.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// לספק שירות לבקשות keep-alive; התגובה הראשונה מקוצרת מכוון.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## מתגי תכונות

כברירת-המחדר לא מאופשרות תלויות אופציונליות.

- `json`: מאפשר קידוד/פיענוח עם `sonic-rs`, מוסיף `.json_body()`, `Response::json()` ו-`DefaultResponse::json()`.
- `tls`: מאפשר `hio_tls` ו-`rustls`, מוסיף HTTPS, משא ומתן ALPN ו-`ClientBuilder::with_tls_cfg`.
- `ktls`: על גבי `tls`, מעביר את שכבת ההרשמים של TLS לגרעין Linux; לאחר המעטפת החיבור אינו תופס מצב TLS בצד המשתמש. אם הגרעין לא טוען את מודול `tls`, חוזרים אוטומטית לצד המשתמש.

מאפשרים לפי הצורך בשדה התלויות ב-`Cargo.toml`, למשל להפעיל JSON ו-TLS יחד: `features = ["json", "tls"]`.

## לקוח

`ClientBuilder::new(driver)` מקבל מנוע, ואחרי הבנייה מתקבל `Client` שניתן להעתקה. העתקה רק מוסיפה התייחסות אחת; כל המדליות משותפות לבריכת החיבורים, לחיישן ולתצורת TLS.

תצורות נפוצות:

- `with_timeout(Duration)`: מועד ברירת-המחדר לכל הבקשה; `.timeout()` ניתן להחלפה per-request.
- `with_pool_cfg(PoolCfg)`: גבול חיבורים פנויים לכל אתר וכללי, וזמן חיים של חיבור פנוי.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` או `H2PriorKnowledge`.
- `with_default_header(name, value)`: מזרים את השדה כאשר הבקשה חסרה אותו.
- `with_max_redirect(u32)`: ברירת-המחדר 5; הגדרה ל-0 = לא לעקוב אחר הפניות.
- `with_resolver(Resolver)`: מחליף את חיישן ה-DNS כברירת-המחדר.
- `with_clock(Rc<dyn Clock>)`: מחליף את השעון המשתמש בחותמות-זמן פנויות; בבדיקות דטרמיניסטיות מועבר מנוע הדמייה.
- `with_tls_cfg(ClientConfig)`: משתמש בתצורת rustls שבונה הקורא; בזמן הבנייה עדיין נכתב `alpn_protocols` ונפתח חילוט מפתות זרם.
- `with_root_cert(der)`: מוסיף עוגן אמינות DER אחד לתצורת ברירת-המחדר.

סט תעודות השורש בתצורת TLS כברירת-המחדר ריק; HTTPS חייב לספק עוגן אמינות או תצורה מלאה במפורש, אחרת המעטפת תיכשל עקב אי-יכולת לאמת את תעודת השרת.

```rust
// system_root_li() קורא את מאגר תעודות הפלטפורמה ומחזיר רשימת CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// ניתן גם לקרוא .with_root_cert(der) כדי להוסיף עוגן אמינות יחיד.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` מספק `get`, `post`, `put`, `delete`, `head` ו-`request(method, url)`. שיטות `RequestBuilder` הן ברשרת:

- `header(name, value)`: מוסיף שדה; השם מומר תמיד לאותיות קטנות.
- `body_buf(impl IoBuf)`: מעתיק את הקידמת המבטא הנראית לגוף זיכרון.
- `body_local(LocalBuf)`: מעביר ישירות את גוף הזיכרון ללא העתקה.
- `body_file(file, offset, len)`: משתמש בקטע קובץ כגוף הבקשה.
- `timeout(Duration)`: מחליף את המועד לבקשה הנוכחית.
- `json_body(&T)`: סידוק לגוף JSON ומגדיר את סוג התוכן.
- `send()`: שולח דרך הצינור כברירת-המחדר.
- `send_with(mid)`: יוצר שכבת מדיא-וור נוספת מחוץ ל-`Client::execute`.
- `into_request()`: פוענך רק את ה-URL ומחזיר `Request`; נוח לצירוף שירותים מותאמים.

`Response` חושף:

- `status()`: `StatusCode` עם `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ו-`is_informational()`.
- `header(name)`: מחפש את השדה הראשון לפי שם, ללא תלות באותיות.
- `header_li()`: מחזיר תצוגה של כל השדות בסדר השורה.
- `chunk_managed()`: מחזיר את חלקת `LocalBuf` הבאה; בסיום מחזיר `None`.
- `into_buf()`: מאגד את שאר גוף התגובה ל-`LocalBuf` יחיד.
- `json::<T>()`: מפענך את שאר גוף התגובה ל-JSON.

סוגי גוף הבקשה והקוד הם `Body`, `Method`, `StatusCode` ו-`HeaderPair`; `Method::custom` מאמת שיטות מותאמות לפי תחילת טוקן של RFC 9110.

## מדיא-וור

המדיא-וור מבוסס `AsyncFn`: השירות הוא כל `AsyncFn(Request) -> Result<Response>`, והמדיא-וור הוא `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` שולב את שניהם, `Middleware` ממשיך לעטוף את תוצאת השילוב, ובכל השרשרת אין הפצה דינמית.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

מדיא-וור הדורש שמירת תצורה ממומש ב-`Mid`: שיטת ה-`run` מקבלת את השירות הפנימי כפרמטר גנרי, ולכן פונקציות עזר אינן צריכות לציין סוג שירות ספציפי, ועדיין מומזזת לחלוטין.

- `retry_mid(RetryCfg)`: ניסיון-חזרה רק לשיטות אידמטנטיים; כברירת-המחדר שני ניסיונות. `RetryCfg` תומך ב-`with_max_retry`, `with_delay`, `with_backoff` ו-`with_retry_if`; ההחלטה המובנית מכסה `UnexpectedEof`, איפוס חיבור, Pipe Broken וזמן-תפוגה. בקשות עם גוף שאינו ניתן לחזרה (כגון קובץ פתוח) לא יוחזרו-ניסיון.
- `timeout_mid(Duration)`: מועד לניסיון יחיד; זמן-תפוגה מחזיר `ReqError::Timeout`.
- `header_mid(name, value)`: מזרים את השדה כאשר הוא חסר.
- `bearer_auth_mid(token)`: מזרים `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` מחבר מדיא-וור `AsyncFn` גולמי, `Middleware::with_mid` מחבר פונקציית בניית `Mid`; ניתן לשלב את שניהם ברשרת מתחלפת.

## לקוח ברירת-המחדר המקומי-לינייה

`install_default_client(client)`: מתקין לקוח ספציפי בלינייה הנוכחית; `clear_default_client()` מסיר. לאחר מכן ניתן לקרוא ישירות לפונקציות חופשיות, ללא צורך להחזיק לקוח במפורש:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

פונקציות החופשיות כוללות `get`, `post`, `put`, `delete`, `head` ו-`request(method, url)`; מחזירות `DefaultRequestBuilder`, ואחרי שליטה מתקבלת `DefaultResponse`. תא ברירת-המחדר נשמר ב-`thread_local! { LazyCell<RefCell<Option<...>>> }` ואינו מוקצה כשלא בשימוש.

מסלול העזר הזה דורש מחיקת סוג המנוע הספציפי, ולכן כל קריאה אורזת עתיד מקומי אחד; `Client` מתוגג וכל צינור המדיא-וור נשארים ללא אריזה. שליטה ללא לקוח מתוקן מחזירה `ReqError::NoDefaultClient`.

## שימוש חוזר בחיבורים ומשא ומתן פרוטוקול

חיבורי HTTP/1.1 מושמים ב-`ConnPool` על פי אתר. כאשר גוף התגובה התרוקן לחלוטין ו-`keep-alive` תקף, הריזא חוזר לבריכה עם `mark_reusable`; חיבור שנזרק מוקדם, עם שגיאת פרוטוקול או זמן-תפוגה נסגר. גזר אסוף בתדר 1 Hz במריץ נקה חיבורים פנויים פגים; `Client::idle_conn_cnt()` ו-`idle_site_cnt()` מאפשרים לעקוב אחרי מצב הבריכה.

חיבורי HTTP/2 נשמרים במפת ליבה-יחידה על פי אתר, ומספר בקשות באותו חיבור מחזיקות כל אחת `H2Stream` נפרד. לאחר קבלת `GOAWAY`, כישלון העברה או סגירה, החיפוש הבא מסיר את החיבור ויוצר חדש לפי הצורך; למפה יש גבול אתרים, ועודף מרחיב תחילה חיבורים בלתי-פועלים.

בחירת פרוטוקול:

- טקסט-רגיל עם `H2PriorKnowledge`: פירוק ישיר של `TcpStream`, שידור H2 Prior Knowledge.
- טקסט-רגיל עם אסטרטגיה אחרת: שימוש ב-HTTP/1.1.
- TLS: לאחר המעטפת קוראים את ALPN; אם הוסכם `h2` — מפרקים את זרם TLS ונכנסים ל-HTTP/2, אחרת משתמשים ב-HTTP/1.1.

כשמארח ה-URL הוא IPv4 או IPv6 מפורש, מתחברים ישירות בלי שאילתת DNS; מארחים אחרים נהלים לפי Happy Eyeballs v2 של RFC 8305: שאילתות AAAA ו-A במקביל, סידור מעוצב לפי משפחה, חיבור הבא כל 250 מילי-שניות, הראשון הצליח מנצח ומבטל את שאר הניסיונות. כישלון או ריקות בשאילתה של משפחה אחת אינם מעכבים את המשפחה האחרת.

הפניות כברירת-המחדר עד 5 קופסאות; תומכות 301, 302, 303, 307, 308. בקשה לא-אידמטנטיים עם 303 ו-301/302 הופכת ל-`GET` עם דחיפת גוף הבקשה, ונמחקים השדות המתארים את הגוף; 307/308 שומרים על השיטה ועל גוף בקשה שניתן לחזרה — ואם אי-אפשר, מחזירים את התגובה כמות שהיא. `Location` יחסי נמזג לפי RFC 3986; `#fragment` (ציין קטע בלבד) שומר על הנתיב ורצף השאילתה הנוכחיים, קפיצה בין-מקורות מוחקת `authorization`, `cookie`, `proxy-authorization` ו-`host` ישן. כשגמרו הקופסאות מחזירים `ReqError::TooManyRedirect`; הגדרת `with_max_redirect` ל-0 = לא לעקוב, מחזירים ישירות תגובת `3xx`.

## מבנה מודולים

- `src/client.rs`: לקוח, בניין, בקשות ותגובות, לקוח ברירת-המחדר והפצת פרוטוקול.
- `src/mid.rs`: מדיא-וור `AsyncFn`, `Next`, `pipe`, `Middleware` וניסיון-חזרה, זמן-תפוגה והזרקת כותרות.
- `src/auth.rs`: פיענוח URL ו-authority מוטמע של 24 באיטים.
- `src/pool.rs`: בריכת חיבורים פנויים עם בקרה לפי אתר וכולל, וגזר אסוף.
- `src/h1.rs`: סריקת חבילות HTTP/1.1, פיענוח כותרות, פיענוח חלקים וקידוד בקשות.
- `src/hpack.rs`: טבלה סטטית לפי RFC 7541, קידוד/פיענוח Huffman תקני וטבלה דינמית של 4 KB.
- `src/h2.rs`: קידוד/פיענוח פריימים לפי RFC 9113, בקרת זרם דו-כיוונית, אוטומט מצבי זרם ונקודת כניסת חיבור.
- `src/error.rs`: `ReqError` מאוחד, העברת שגיאות תלויות בצורה שקופה.
- `tests/client.rs`: מקרי שימוש סוף-לסוף: HTTP/1.1, HTTP/2, העלאת קובץ, הפניות, JSON, מדיא-וור, לקוח ברירת-המחדר ו-TLS.
- `tests/h2.rs`: מקרי רגרסיה: קידוד/פיענוח HPACK, אוטומט מצבי פריימים, בקרת זרם, ביטול והעירה.
- `tests/miri_mem.rs`: ביטול, ניסיון-חזרה חבילה-חצי, ביטול מאות זרמים, איפוס אסוף וביקורת צפיפות אלף חיבורים.

## בדיקות

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

חלק ההדמייה ב-`tests/miri_mem.rs` נעשה תחת Tree Borrows ובדיקת מקור קפדנית של Miri; חלק לולאת האמת יוצר על Linux ו-macOS אלף חיבורי keep-alive, מדפיס `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ו-`kb_per_conn`, ומאמת שמספר הצ'רטים חזר לנקודת הפתיחה. ב-Linux עם `ktls` מופעל והגרעין טען את מודול `tls`, `ktls_cnt` צריך להיות 1000 ו-`user_tls_size` צריך להיות 0; אחרת חוזרים ל-TLS בצד המשתמש, עם השקעה נמוכה מ-2 KB לכל חיבור.
