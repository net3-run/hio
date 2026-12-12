[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-ийн шигтгээний орон зайн HTTP клиент.

Тэр URL болон холболтын пул, HTTP/1.1 мессеж, HTTP/2 мультиплекс, HPACK, DNS, TLS болон JSON-ийг нэг давхард хамруулдаг, гэхдээ бүрэлдэхүүн хэсгүүд хоорондоо бие даасан: бүр холболт зөвхөн нэг цэгийнд хамаарна, төлөвийг `Rc`, `RefCell`, `Cell`-ээр удирддаг, эл нал замд хэргэлт болон атомар үйлдлүүд байхгүй.

Дээд давхарга ердийн клиентийн адил `get`, `post` болон `.await` бичиж болно; доод давхарга нэг цөмийн холболтын пул болон мультиплекс холболтыг үргэлжлүүлэн дахин ашиглана; дунд давхаргуудыг Rust 2024-ийн `AsyncFn`-ээр нэгтгэж, бүхэл хэлхээг компиляцийн үед мономорфжуулна, ингэснээр `Box<dyn ...>` үүсгэдэггүй.

## Үндсэн онцлог

- Ил хэдэн хэргэлтгүй: холболтын пул, урсгалын хүснэгт, урсгалын цонх бүгд шигтгээний эрх зүйн загвараар загварчлагдаж, цэгүүдийн хооронд хуваалдаггүй.
- Холболтыг дахин ашиглах: HTTP/1.1 хайртай холболтууд сайтаар цуглуулдаг, `keep-alive` хариу бүрэн цэвэрлэгдсэнийхүү автоматаар пул руу буцдаг; HTTP/2 холболтууд сайтаар байнга хадгалагдаж дахин ашиглагддаг.
- Протоколыг автоматаар зөвшилцөх: TLS `AlpnPolicy`-ээр `h2` болон `http/1.1`-ийг санал болгоно, гар хураалтын дараа `alpn_protocol`-ээр мультиплекс эсвэл мессеж холболт сонгоно; цэвэр текстээр шууд HTTP/2 өмнө мэдлэг ашиглах боломжтой.
- Нууцлахгүй илгээлт: `.body_file(file, offset, len)` цэвэр текст эсвэл дотоод буулгасан холболтууд дээр `send_file` ашигладаг; хэрэглэгчийн орчны TLS дээр автоматаар шифрлэгдсэн уншилт бичлэлд буцаж, бичлэгийн хамгааллыг хэзээ ч оролцохгүй.
- Нууцлахгүй хүлээлт: HTTP/2-ийн `chunk_managed` пуллагдсан фрейм блокүүдийг шууд буцаана; HTTP/1.1 холболтын уншлагын цонхноос нэг хуулбар хийгээд тухад цонхыг буцааж өгнө.
- Монотой дундаж хэсэг: `AsyncFn`, `Next`, `pipe` болон `Middleware` түүвэрлэхгүй хоолой бүрдүүлдэг, дахин оролдлого, хугацаа дуусалт болон эрхлэгчийн толгойн хэсгүүд бүгд компилацийн үед дотогшууд болдог.
- Хатуу мессежийн хамгаалалт: өрсөлдөөнтэй `Content-Length`, `Transfer-Encoding` ба `Content-Length` хооронд зэрэгцэх, obs-fold болон бусад хүсэлтийн сүлдлэлтийн эрсдлүүд бүгд үл хүлээгдэнэ.
- Сонголтой JSON: зөвхөн `json` онцлог идэвхжүүлсэн үед `sonic-rs`-ийг оруулна; үндсэн барилгад JSON хамааралгүй.

## Хурдан эхлэх

Дараах жишээ нь `examples/req_basic.rs`-тэй харгалзаж, тодорхойлогдсон загварчлалтын арын дээр keep-alive серверийг эхлүүлж, дараалан дахин оролдлогын дундаж хэсэг, эрхлэгчийн толгойн хэсгийн дундаж хэсэг, шигтгээний орон зайн `get`/`post` болон `into_buf`-ийг харуулна.

```rust
//! Тодорхойлогдсон загварчлалтын арын дээр ажиллаж буй HTTP/1.1 жишээ.
//!
//! Программа эхлүүлэлтээр процесс дотор keep-alive серверийг эхлүүлж, эхний хариуг гүйцэд огтолж дундаж хэсэгт ажил өгнө,
//! Дараа нь төрөлтэй клиент болон шигтгээний орон зайн дотор хялбарчлалт функсуудаар хүсэлт илгээнэ.
//! Бүх явцад бодит зэрэгнийг бүү хайрцдаггүй тул аливаа платформ дээр шууд гүйцэтгэгдэнэ.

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

/// Жишээ сервер нэг удаагийн уншилтад хамгийн их байтын тоо.
const READ_CHUNK: usize = 4096;

/// Холболт хэвийн бол серверийн буцааж өгдөг хариуны биел.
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

    // Эхний хүсэлт огтлосон хариутай таарна, дахин оролдлогын дундаж хэсэг өөр холболт нээж амжилттай болно.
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

    // Толгойн хэсгийн дундаж хэсэг ердийн хүсэлтэд нэг талбар оруулна.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Хялбарчлалтын зам шигтгээний орон зайн үндсэн клиент ашиглах.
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

    // Дундаж хэсгийн үүсгэгч нь зүгээр нэг утга; энэ мөр зөвхөн клиент барьж байгаагүй ч толгойн туслах утгийг бүрдүүлж болохыг харуулна.
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf`-д илүү байт унших, оролт дууссан үед `false` буцаана.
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

/// Хүсэлтийн толгойг унших ба үүний уртыг буцаана.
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

/// Keep-alive хүсэлтүүдийг үйлчилнэ; эхний хариуг гүйцэд огтосно.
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

## Онцлогын залгаагч

Үндсэнээр ямар ч сонголтой хамаарал идэвхжүүлэхгүй.

- `json`: `sonic-rs` кодлалт/декодлалтыг идэвхжүүлж, `.json_body()`, `Response::json()` ба `DefaultResponse::json()`-ийг нэмнэ.
- `tls`: `hio_tls` ба `rustls`-ийг идэвхжүүлж, HTTPS, ALPN зөвшилцэл ба `ClientBuilder::with_tls_cfg`-ийг нэмнэ.
- `ktls`: `tls`-ийн дээр TLS бичлэгийн давхаргыг Linux дотоодод шилжүүлдэг; гар хураалтын дараа холболт хэрэглэгчийн орчны TLS төлөвийг эзлэхгүй; дотоод `tls` модулийг ачаалаагүй үед автоматаар хэрэглэгчийн орныд буцна.

`Cargo.toml` хамаарлуудад хэрэгцээнээр нээх, жишээ нь JSON ба TLS-ийг нэгэн зэрэг идэвхжүүлэх: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` нэг драйвер хүлээн авч, барилгаалсны дараа хуулбарлагдах боломжтой `Client` гарна. Хуулбарлах нь зөвхөн нэг ишлэлийн тоог нэмэгдүүлдэг, бүх гаргууд холболтын пул, задлагч ба TLS тохиргоог хуваадаг.

Ерөнхий тохиргоо:

- `with_timeout(Duration)`: бүх хүсэлтийн үндсэн хугацаа, `.timeout()` хүсэлт бүрээр дайрах боломжтой.
- `with_pool_cfg(PoolCfg)`: сайт бүр ба ерөнхийд хайртай холболтын хязгаар, хайртай хугацаа.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` эсвэл `H2PriorKnowledge`.
- `with_default_header(name, value)`: хүсэлтэнд тухан талбар байхгүй үед оруулах.
- `with_max_redirect(u32)`: үндсэн 5; 0-д тохируулбал чирлийг дагахгүй.
- `with_resolver(Resolver)`: үндсэн DNS заагчийг солих.
- `with_clock(Rc<dyn Clock>)`: хайртай мөчлөгөөр хэрэглэгдэж буй цагийг солих, тодорхойлогдсон тест дээр загварчлалтын драйвер оруулах.
- `with_tls_cfg(ClientConfig)`: дуудагч бүтээсэн rustls тохиргоог ашиглах; барилгалах үед `alpn_protocols`-ийг дайран урсгалын түлхүүр задгаалтыг идэвхжүүлнэ.
- `with_root_cert(der)`: үндсэн тохиргоод нэг DER итгэх цэгийг нэмэх.

Үндсэн TLS тохиргооны язгуур гэр бүлийн цэс хоосон, HTTPS итгэх цэг эсвэл бүрэн тохиргоог тодорхой өгөх ёстой, эсвэл гар хураалт серверийн гэр бүл баталгаажуулах чадварт дутагдаж хохироно.

```rust
// system_root_li() платформын гэр бүл хадгалагчийг уншина, CertificateDer жагсаалтыг буцана.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Эсвэл зөвхөн .with_root_cert(der) дуудаж нэг итгэх цэг нэмж болно.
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

`Client` `get`, `post`, `put`, `delete`, `head` болон `request(method, url)` өгнө. `RequestBuilder`-ийн арга болгоо хэлхээтэй:

- `header(name, value)`: талбар нэмэх, нэр нэгдмэлээр бага үсэг рүү хөрвүүнэ.
- `body_buf(impl IoBuf)`: харагдах утгыг дотоодын биелд хуулбарлана.
- `body_local(LocalBuf)`: дотоодын биелийг шууд шилжүүлнэ, хуулбар хийхгүй.
- `body_file(file, offset, len)`: файл хайлтыг хүсэлтийн биелд ашиглах.
- `timeout(Duration)`: энэ хүсэлтийн хугацааг дайрах.
- `json_body(&T)`: JSON биелд цуврүүлж агууламжийн төрлийг тохируулах.
- `send()`: үндсэн хоолойгоор илгээх.
- `send_with(mid)`: `Client::execute`-ийн гадна дахин нэг давхар дундаж хэсэг ороох.
- `into_request()`: зөвхөн URL-ийг задлан `Request` буцаана, өөрийн үйлчилгээг нэгтгэхэд тохиромжтой.

`Response` дараахыг ил хэвтэнэ:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ба `is_informational()`-тэй.
- `header(name)`: нэрийгээр эхний талбарыг олох, цэг хаяггүй.
- `header_li()`: тавианы дарааллаар бүх талбарын үзлийг буцаана.
- `chunk_managed()`: дараах `LocalBuf` хэсгийг буцаана, дууссан үед `None`.
- `into_buf()`: үлдсэн хариуны биелд нэгтгэж `LocalBuf`-д хийх.
- `json::<T>()`: үлдсэн хариуны биелд JSON-д задалах.

Хүсэлтийн биел ба төлөвийн кодын төрлүүд тусгаарлан `Body`, `Method`, `StatusCode` ба `HeaderPair` юм; `Method::custom` RFC 9110-ийн маркийн дүрслэлээр өөрийн аргыг баталгаажуулна.

## Дундаж хэсэг

Дундаж хэсэг нь `AsyncFn`-д суурилсан: үйлчилгээ нь аливаа `AsyncFn(Request) -> Result<Response>`, дундаж хэсэг нь `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` хоёрыг нэгтгэнэ, `Middleware` нэгтгэсэн үр дүнг дахин орооно, бүх хэлхээ динамик жигнэлтгүй.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Тохиргоо хадгалах шаардлагатай дундаж хэсэг `Mid` хэрэгжүүлэлт ашигладаг: түүний `run` арга дотоод үйлчилгээг үеийн параметрээр авч, туслах функсүүд тодорхой үйлчилгээний төрлийг нэрлэх шаардлагагүй, гэхдээ бүрэн монотой.

- `retry_mid(RetryCfg)`: зөвхөн ил өөрчлөлтгүй аргыг дахин оролдох; үндсээр хоёр удаа дахин оролдоно. `RetryCfg` нь `with_max_retry`, `with_delay`, `with_backoff` ба `with_retry_if`-ийг дэмжинэ, дотоодын шалгалт `UnexpectedEof`, холболтын дахин эхлэлт, үргэлжилсэн хоолон болон хугацаа дуусалтыг хамарна. Дахин тоглуулах боломжгүй хариуны биелтэй хүсэлтүүд (нуулсан файл гэх мэт) дахин оролдохгүй.
- `timeout_mid(Duration)`: нэг оролдлогын хугацаа, хугацаа дуусахад `ReqError::Timeout` буцна.
- `header_mid(name, value)`: талбар дутагдахад оруулах.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` оруулах.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` хөдөө `AsyncFn` дундаж хэсгийг холбоно, `Middleware::with_mid` `Mid` үүсгэгчийг холбоно, хоёул нь аль алиныг нь дараалж хэлхээлж болно.

## Шигтгээний орон зайн үндсэн клиент

`install_default_client(client)` тодорхой клиентийг одоогоор зурхсан шигтгээнд суурина, `clear_default_client()` цэвэрлэнэ. Тэгсний дараа клиентийг илэрхийтэй барьж байхаас гадна эрх чөлөөт функсүүдийг шууд дуудж болно:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Эрх чөлөөт функсүүд нь `get`, `post`, `put`, `delete`, `head` ба `request(method, url)`, `DefaultRequestBuilder` буцааж, илгээсэн дараа `DefaultResponse` авна. Үндсэн хонгило `thread_local! { LazyCell<RefCell<Option<...>>> }`-ээр хадгалагдана, ашиглаагүй үед хуваагддаггүй.

Энэ хялбарчлалтын зам тодорхой драйверийн төрлийг устгах ёстой тул бүр дуудагууд бүрэлдэхүүн дотоод хувиар бүрлэгдэнэ; төрөлтэй `Client` болон бүх дундаж хэсгийн хоолой түүвэрлэхгүй хэвээр байна. Клиент сууриллаагүй үед илгээлт `ReqError::NoDefaultClient` буцана.

## Холболтыг дахин ашиглах болон протоколыг зөвшилцөх

HTTP/1.1 холболтууд сайтаар `ConnPool`-д хадгалагдана. Хариуны биел бүрэн цэвэрлэгдэж `keep-alive` хүчинтэй үед алга `mark_reusable`-ээр пул руу буцна; эхэнд нь орхиж, протоколын алдаатай эсвэл хугацаа дууссан холболтууд шууд хаагдана. Гүйцэтгэгч дээрх 1 Hz цуглуулагчийн хавч хорив хайртай холболтуудыг цэвэрлэнэ, `Client::idle_conn_cnt()`, `idle_site_cnt()` пулын төлөвийг харах боломжтой.

HTTP/2 холболтууд сайтаар ил хэдэн цэгийн зураглалд хадгалагдана, нэг холболт дээрх олон хүсэлт бүр бие даасан `H2Stream` хадгална. Холболт `GOAWAY` хүлээн авсан, зохион байгуулалтын хохирол авсан эсвэл хаагдсаны дараа дараагийн хайлт үүнийг хасах болон хэрэгцээнд шинэ үүсгэнэ; зураглалд сайтаар хязгаарлагдана, хэтэрвэл хэрэгжих боломжгүй холболтуудыг эхэнд нь цэвэрлэнэ.

Протоколыг сонгохдоо:

- Цэвэр текст нэмэлд `H2PriorKnowledge`: `TcpStream`-ийг шууд хуваах, HTTP/2 өмнө мэдлэгийг илгээх.
- Цэвэр текст бусад бодлогоор: HTTP/1.1 ашиглах.
- TLS: гар хураалтын дараа ALPN унших; `h2` зөвшилцөгдвөл TLS урсгалыг хувааж HTTP/2-д орно, эсвэл HTTP/1.1 ашиглах.

URL-ийн хост нь IPv4 эсвэл IPv6 бичвэр байхад DNS хайлтыг эхлүүлэхгүйгээр шууд холбоно; бусад хостууд RFC 8305-ийн Happy Eyeballs v2-ээр эмхэлэнэ: AAAA ба A-г параллель хайж, эрэлтээр үеийн дарааллаар шугамлуулна, 250 миллисекунд тутамд дараах холболтыг эхлүүлнэ, эхний амжилтат нь хожин үлдсэн оролдлогуудыг цуцална. Нэг эрэлтийн хайлт алдаа эсвэл хоосон үр дүнтэй бол нөгөө эрэлтийг хохироогүй болно.

Чирэлт үндсээр хамгийн их 5 шилжилт, 301, 302, 303, 307, 308-ийг дэмжинэ. 303 ба 301/302-ийн ил өөрчлөлтгүй бус хүсэлтүүд `GET`-р хөрвүүлж хүсэлтийн биелд орхино, нэгэн зэрэг тухан хүсэлтийн биелд тодорхойлсон талбаруудыг хасна; 307/308 арга болон дахин тоглуулах боломжтой хүсэлтийн биел хадгална, дахин тоглуулах боломжгүй үед хариуг өгөгдсөн хэвээр буцна. Харьцаат `Location` RFC 3986-ээр нэгтгэнэ, зөвхөн `#fragment` зүйл тэгшлэгүүд одоогийн зам болон асуултын олонлгийг хадгална, эрэлтийн хэлбэрийн шилжилтүүд `authorization`, `cookie`, `proxy-authorization` ба хуучин `host` талбаруудыг хасна. Шилжилтийн хязгаарт хүрвэл `ReqError::TooManyRedirect` буцна; `with_max_redirect`-ийг 0-д тохируулбал дагахгүй, шууд `3xx` хариуг буцаана.

## Модулийн бүтэц

- `src/client.rs`: клиент, бүтээгч, хүсэлт болон хариу, үндсэн клиент болон протоколын жигнэлт.
- `src/mid.rs`: `AsyncFn` дундаж хэсэг, `Next`, `pipe`, `Middleware` болон дахин оролдлого, хугацаа дуусалт, толгойн талбар оруулалт.
- `src/auth.rs`: URL задлал болон 24-байтын дотоод эрх.
- `src/pool.rs`: сайт ба нийт хяналттай хайртай холболтын пул болон цуглуулагчийн хавч.
- `src/h1.rs`: HTTP/1.1 мессеж скан, толгойн талбар задлал, хэсэгчилсэн декодлолт болон хүсэлтийн кодлолт.
- `src/hpack.rs`: RFC 7541 статик хүснэгт, стандарт Huffman кодлалт/декодлалт болон 4 KB динамик хүснэгт.
- `src/h2.rs`: RFC 9113 фрейм кодлалт/декодлалт, хоёр талын урсгалын удирдлага, урсгалын төлөвийн машин болон холболтын оролт.
- `src/error.rs`: нэгдмэл `ReqError`, хамаарлын алдууд тодорхойгүй илгээгдэнэ.
- `tests/client.rs`: HTTP/1.1, HTTP/2, файл илгээлт, чирэлт, JSON, дундаж хэсэг, үндсэн клиент болон TLS төгс хугацааны хугацааны тохиолдлууд.
- `tests/h2.rs`: HPACK кодлалт/декодлалт, фреймийн төлөвийн машин, урсгалын удирдлага, цуцалалт болон сэлмэрлэлтийн regression тохиолдлууд.
- `tests/miri_mem.rs`: цуцалалт, хагас пакет дахин оролдох, зуун урсгал цуцалалт, цуглуулагч тэрт буцах болон мянгын холболтын нягтралтын шалгалт.

## Шалгалт

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ийн загварчлалтын хэсэг Miri-ийн Tree Borrows болон хатуу гарал үүслийн шалгалт дор ажиллана; бодит эргэлт хэсэг Linux болон macOS дээр мянгын keep-alive холболт байгуулж, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ба `kb_per_conn`-ийг хэвлэх, талбайн тоо эхний цэгтээ буцаж шалгах. Linux дээр `ktls` идэвхжүүлсэн бөгөөд дотоод `tls` модулийг ачаалсан үед `ktls_cnt` 1000 байх ёстой, `user_tls_size` 0 байх ёстой; эсвэл хэрэглэгчийн орны TLS-д буцаж, холболт бүр 2 KB-ээс бага эзлэнэ.
