[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio uchun yadro lokal HTTP mijoz.

U URL va ulanish havuzi, HTTP/1.1 xabarlar, HTTP/2 koʻp yoʻllama, HPACK, DNS, TLS hamda JSONni bir xil qatlamga joylashtiradi, lekin har bir qism mustaqil: har bir ulanish faqat bitta yadroga tegishli, holat `Rc`, `RefCell`, `Cell` orqali boshqariladi, issiq yoʻlda qulf va atom operatsiyalar yoʻq.

Yuqori qatlam odatdagi mijozlar kabi `get`, `post` va `.await` yozish imkoniga ega, pastki qatlam hali ham yadro ulanish havuzi va koʻp yoʻllama ulanishlarini qayta ishlatadi; oʻrtacha qatlam Rust 2024 `AsyncFn` orqali tuziladi, butun zanjir kompilyatsiya davrida monomorf qilinadi, `Box<dyn ...>` hosil qilinmaydi.

## Asosiy xususiyatlar

- Yadro boʻyicha qulflarsiz: ulanish havuzi, oqim jadvali, trafik oynasi barcha yadro egasligi asosida modellashtirilgan, yadrolar orasida ulashilmaydi.
- Ulanishlarni qayta ishlash: HTTP/1.1 boʻsh ulanishlar sayt boʻyicha qaytariladi, `keep-alive` javobi toʻliq boʻshatilgach avtomatik havuzga qaytadi; HTTP/2 ulanishlari sayt boʻyicha doimiy saqlanadi va qayta ishlatiladi.
- Protokolni avtomatik moslash: TLS `AlpnPolicy` asosida `h2` va `http/1.1` taklif qiladi, qoʻl silkitishdan keyin `alpn_protocol` boʻyicha koʻp yoʻllama yoki xabar ulanishini tanlaydi; ochiq matnda HTTP/2 old bilimini toʻgʻridan-toʻgʻri ishlatish mumkin.
- Nul-copy yuklash: `.body_file(file, offset, len)` ochiq matn yoki yadro yuklamasidan ozod qilingan ulanishlarda `send_file` orqali amalga oshiriladi; foydalanuvchi holati TLS da avtomatik shifrlangan oʻqish/yozishga qaytadi, yozuv himoyasini hech qachon atlashmaydi.
- Nul-copy qabul qilish: HTTP/2 `chunk_managed` havuzdagi kadr bloklarini toʻgʻridan-toʻgʻri qaytaradi; HTTP/1.1 ulanish oʻqish oynasidan bir nusxani koʻchirib darhol oynani qaytaradi.
- Monomorf oʻrtacha qatlam: `AsyncFn`, `Next`, `pipe` va `Middleware` nol qutulasi quyuvi tizimini tashkil qiladi, qayta urinish, muddat oʻtishi va autentifikatsiya sarlavhalari barchasi kompilyatsiya davrida ichkariga joylashtiriladi.
- Qatʼiy xabar himoyasi: toʻqnashuvchi `Content-Length`, `Transfer-Encoding` va `Content-Length` birga mavjudligi, obs-fold kabi soʻrov qamoq xavrlari rad etiladi.
- Ixtiyoriy JSON: `sonic-rs` faqat `json` xususiyati yoqilganda kiritiladi, standart build da JSON bogʻliqlik yoʻq.

## Tez boshlash

Quyidagi misol `examples/req_basic.rs` ga mos keladi, aniqsimulyatsion orqa qismda keep-alive serverni ishga tushiradi, ketma-ket qayta urinish oʻrtacha qatlamini, autentifikatsiya sarlavha oʻrtacha qatlamini, yadro lokal `get`/`post` va `into_buf` ni koʻrsatadi.

```rust
//! Aniqsimulyatsion orqa qismda ishlaydigan HTTP/1.1 namoyishi.
//!
//! Dast avval jarayon ichida keep-alive serverni ishga tushiradi, birinchi javobni umuman qisqartirib qayta urinish oʻrtacha qatlamiga ishlash imkonini beradi,
//! soʻng tiplashgan mijoz va yadro lokal qulay funksiyalar orqali alohida-soʻrov yuboradi.
//! Butun jarayonda haqiqiy soketlarga tegilmaydi, shuning uchun istalgan platformada darhol bajariladi.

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

/// Namoyish serveri bir marta oʻqishdagi maksimal baytlar soni.
const READ_CHUNK: usize = 4096;

/// Ulanish normal boʻlgach server qaytaradigan javob teli.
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

    // Birinchi soʻrov qisqartirilgan javobga duch keladi, qayta urinish oʻrtacha qatlami yangi ulanish ochib muvaffaqiyatga erishadi.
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

    // Sarlavha oʻrtacha qatlami oddiy soʻrovga bir maydon kiritadi.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Qulay yoʻl yadro lokal default mijozdan foydalanadi.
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

    // Oʻrtacha qatlam quruvchisi faqat oddiy qiymat; bu qator mijozni tutib turmasada ham sarlavha yordamchi qiymatini qurish mumkinligini koʻrsatadi.
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf` ga koʻproq bayt oʻqishni davom ettiradi, kirish tugagach `false` qaytaradi.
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

/// Bir soʻrov sarlavhasini oʻqib uning uzunligini qaytaradi.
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

/// Keep-alive soʻrovlarni xizmat qiladi; birinchi javob umuman qisqartirilgan.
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

## Xususiyatlar kalitlari

Standart holda ixtiyoriy bogʻliqliklar yoqilmaydi.

- `json`: `sonic-rs` kodlash/dekodlashni yoqadi, `.json_body()`, `Response::json()` va `DefaultResponse::json()` qoʻshiladi.
- `tls`: `hio_tls` va `rustls` ni yoqadi, HTTPS, ALPN moslashuvi va `ClientBuilder::with_tls_cfg` qoʻshiladi.
- `ktls`: `tls` asosida TLS yozuv qatlami Linux yadrosiga beriladi, qoʻl silkitishdan keyin ulanish foydalanuvchi holati TLS holatini egallamaydi; yadroda `tls` modul yuklanmagan boʻlsa avtomatik foydalanuvchi holatiga qaytadi.

`Cargo.toml` bogʻliqliklarida kerak boʻlgach yoqish, masalan JSON va TLS ni birga yoqish: `features = ["json", "tls"]`.

## Mijoz

`ClientBuilder::new(driver)` bitta haydovchini oladi, qurilgach klonlash mumkin `Client` hosil boʻladi. Klonlash faqat bitta referent hisobini oshiradi, barcha tutqichlar ulanish havuzi, parser va TLS sozlamalarini ulashadi.

Odatiy sozlamalar:

- `with_timeout(Duration)`: toʻliq soʻrov uchun standart muddat, `.timeout()` soʻrov boʻyicha oʻzgartirish mumkin.
- `with_pool_cfg(PoolCfg)`: har bir sayt va global boʻsh ulanishlar yuqori chegarasi, boʻsh turish vaqti.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` yoki `H2PriorKnowledge`.
- `with_default_header(name, value)`: soʻrovda ushbu maydon yoʻq boʻlsa kiritiladi.
- `with_max_redirect(u32)`: standart 5; 0 ga oʻtkazilsa qayta yoʻnaltirishlar kuzatilmaydi.
- `with_resolver(Resolver)`: standart DNS parserini almashtiradi.
- `with_clock(Rc<dyn Clock>)`: boʻsh timestamp uchun ishlatiladigan soatni almashtiradi, aniq testlarda simulyatsion haydovchi uzatiladi.
- `with_tls_cfg(ClientConfig)`: chaqiruvchi tomonda tuzilgan rustls sozlamalari ishlatiladi; qurishda hali ham `alpn_protocols` ustidan yozadi va trafik kalit chiqarishni yoqadi.
- `with_root_cert(der)`: standart sozlamaga bitta DER ishonch ankorini qoʻshadi.

Standart TLS sozlamasidagi ildiz sertifikatlari toʻplami boʻsh, HTTPS uchun ishonch ankorini yoki toʻliq sozlamani oshkor berish shart, aks holda qoʻl silkitish server sertifikatini tasdiqlay olmagani sababli muvaffaqiyatsizlikka uchraydi.

```rust
// system_root_li() platforma sertifikatlar kutubxonasini oʻqiydi, CertificateDer roʻyxatini qaytaradi.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) ni alohida chaqirib bitta ishonch ankorini qoʻshish ham mumkin.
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

`Client` `get`, `post`, `put`, `delete`, `head` va `request(method, url)` ni taqdim etadi. `RequestBuilder` metodlari hammasi zanjirli:

- `header(name, value)`: maydonni qoʻshadi, nom kichik harflarga aylantiriladi.
- `body_buf(impl IoBuf)`: koʻrinadigan old qismni xotira teli sifatida nusxalaydi.
- `body_local(LocalBuf)`: xotira teli toʻgʻridan-toʻgʻri topshiriladi, nusxa olinmaydi.
- `body_file(file, offset, len)`: fayl orqali soʻrov teli sifatida ishlatiladi.
- `timeout(Duration)`: ushbu soʻrov muddatini oʻzgartiradi.
- `json_body(&T)`: JSON teli sifatida ketma-ketlashtiriladi va kontent turi sozlanadi.
- `send()`: standart quyuvidan yuboradi.
- `send_with(mid)`: `Client::execute` tashqarisida yana bir qatlam oʻrtacha qatlam qoʻshadi.
- `into_request()`: faqat URL ni tahlil qilib `Request` qaytaradi, maxsus xizmat kombinatsiyasi uchun qulay.

`Response` quyidagilarni ochadi:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` va `is_informational()` bilan.
- `header(name)`: nom boʻyicha birinchi maydonni qidiradi, katta/kichik harflarga sezgisiz.
- `header_li()`: chiziqli tartibda barcha maydonlar koʻrinishini qaytaradi.
- `chunk_managed()`: keyingi `LocalBuf` boʻlimini qaytaradi, tugagach `None` qaytaradi.
- `into_buf()`: qolgan javob teli bir `LocalBuf` ga toʻplamadi.
- `json::<T>()`: qolgan javob teli JSON ga dekodalanadi.

Soʻrov teli va holat kodlari tipleri mos ravishda `Body`, `Method`, `StatusCode` va `HeaderPair`; `Method::custom` RFC 9110 token sintaksisiga koʻra maxsus metodni tekshiradi.

## Oʻrtacha qatlam

Oʻrtacha qatlam `AsyncFn` asosida: xizmat ixtiyoriy `AsyncFn(Request) -> Result<Response>`, oʻrtacha qatlam `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ikkalasini birlashtiradi, `Middleware` birlashtirilgan natijani qayta oʻramlaydi, butun zanjirda dinamik dispatch yoʻq.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Sozlamani saqlash talab qiladigan oʻrtacha qatlam `Mid` orqali amalga oshiriladi: uning `run` metodi ichki xizmat tipini generic argument sifatida oladi, shuning uchun yordamchi funksiya aniq xizmat tipini atamasada ham toʻliq monomorf qoladi.

- `retry_mid(RetryCfg)`: faqat idempotent metodlarni qayta urinish qiladi; standart holda ikki marta qayta urinish. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` va `with_retry_if` ni qoʻllab-quvvatlaydi, ichki tekshiruv `UnexpectedEof`, ulanish reseti, quvur uzilishi va muddat oʻtishini qamrab oladi. Javob teli qayta yuborib boʻlmaydigan soʻrovlarda (masalan, ochilgan fayl) qayta urinish qilinmaydi.
- `timeout_mid(Duration)`: yagona urinish muddati, muddat oʻtgach `ReqError::Timeout` qaytariladi.
- `header_mid(name, value)`: ushbu maydon yoʻq boʻlsa kiritiladi.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ni kiritadi.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` asl `AsyncFn` oʻrtacha qatlamini ulaydi, `Middleware::with_mid` `Mid` quruvchisini ulaydi, ikkalasi navbat bilan zanjirli birlashtirilishi mumkin.

## Yadro lokal default mijoz

`install_default_client(client)` aniq mijozni joriy yadroga oʻrnatadi, `clear_default_client()` uni tozaydi. Undan keyin erkin funksiyalarni toʻgʻridan-toʻgʻri chaqirish mumkin, mijozni oshkor tutib turish shart emas:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Erkin funksiya roʻyxati `get`, `post`, `put`, `delete`, `head` va `request(method, url)` ni oʻz ichiga oladi, `DefaultRequestBuilder` qaytaradi, yuborilgach `DefaultResponse` hosil boʻladi. Default slot `thread_local! { LazyCell<RefCell<Option<...>>> }` orqali saqlanadi, ishlamaganda ajratilmaydi.

Bu qulay yoʻl aniq haydovchi tipini oʻchirishni talab qiladi, shuning uchun har bir chaqiruvda bitta lokal future qutiladi; tiplashgan `Client` va butun oʻrtacha qatlam quyuvi nol qutulasi boʻlib qoladi. Mijoz oʻrnatilmagan boʻlsa, yuborish `ReqError::NoDefaultClient` qaytaradi.

## Ulanishlarni qayta ishlash va protokol moslashuvi

HTTP/1.1 ulanishlari sayt boʻyicha `ConnPool` ga joylashtiriladi. Javob teli toʻliq boʻshatilgach va `keep-alive` amal qilayotganda, ijara `mark_reusable` orqali havuzga qaytariladi; oldin tashlab yuborilgan, protokol xatoligʻi yoki muddat oʻtgan ulanishlar toʻgʻridan-toʻgʻri yopiladi. Ijrochi yadroda 1 Hz qayta ishlash qoʻndirgichi muddati oʻtgan boʻsh ulanishlarni tozalaydi, `Client::idle_conn_cnt()`, `idle_site_cnt()` orqali havuz holatini kuzatish mumkin.

HTTP/2 ulanishlari sayt boʻyicha yadro massivida saqlanadi, bir ulanishdagi bir necha soʻrov har biri mustaqil `H2Stream` ni ega boʻladi. Ulanish `GOAWAY` olgach, uzilish xatoligʻi yoki yopilgach, keyingi qidiruv uni oʻchirib kerak boʻlgach yangisini yaratadi; massivda sayt chegarasi mavjud, chekka oshilganda avval ishlaydigan ulanishlar chiqarib tashlanadi.

Protokol tanlanishida:

- Ochiq matn + `H2PriorKnowledge`: `TcpStream` ni toʻgʻridan-toʻgʻri ajratib HTTP/2 old bilimini yuboradi.
- Ochiq matn + boshqa strategiya: HTTP/1.1 ishlatiladi.
- TLS: qoʻl silkitishdan keyin ALPN oʻqiladi; `h2` moslashsa TLS oqimi ajratilib HTTP/2 ga oʻtiladi, aks holda HTTP/1.1 ishlatiladi.

URL tuzilishi IPv4 yoki IPv6 literal boʻlsa toʻgʻridan-toʻgʻri ulanadi, DNS soʻrovi yuborilmaydi; boshqa tuzilishlar RFC 8305 Happy Eyeballs v2 boʻyicha ishlanadi: AAAA va A parallel soʻrovi, oila boʻyicha almashinuv tartibi, har 250 millisekundda keyingi ulanishni boshlash, birinchi muvaffaqiyat qolganlarni bekor qiladi. Bitta oila soʻrovining xato yoki boʻsh boʻlishi ikkinchi oilani sekinlashtirmaydi.

Qayta yoʻnaltirish standart holda maksimal 5 qadam, 301, 302, 303, 307, 308 qoʻllab-quvvatlanadi. 303 va 301/302 dagi idempotent boʻlmagan soʻrovlar `GET` ga aylantirilib soʻrov teli tashlanadi, shu bilan teli tavsif maydonlari oʻchiriladi; 307/308 metod va qayta yuborish mumkin boʻlgan soʻrov telini saqlaydi, qayta yuborish mumkin boʻlmasa javob oʻzgarmas qaytariladi. Nisbiy `Location` RFC 3986 boʻyicha birlashtiriladi, `#fragment` kabi faqat fragment havolalari joriy yoʻl va soʻrov qatorini saqlaydi, manba orasidagi qayta yoʻnaltirishda `authorization`, `cookie`, `proxy-authorization` va eski `host` maydonlari oʻchiriladi. Qadamlar tugagach `ReqError::TooManyRedirect` qaytariladi; `with_max_redirect` ni 0 ga oʻtkazsa kuzatilmaydi, toʻgʻridan-toʻgʻri `3xx` javob qaytariladi.

## Modullar tuzilishi

- `src/client.rs`: mijoz, quruvchi, soʻrov va javob, default mijoz va protokol yoʻnaltirish.
- `src/mid.rs`: `AsyncFn` oʻrtacha qatlami, `Next`, `pipe`, `Middleware` va qayta urinish, muddat oʻtishi, sarlavha kiritish.
- `src/auth.rs`: URL tahlili va 24 bayt inline authority.
- `src/pool.rs`: sayt va umumiy hajm boʻyicha boshqariladigan boʻsh ulanish havuzi va qayta ishlash qoʻndirgichi.
- `src/h1.rs`: HTTP/1.1 xabar skanerlashi, sarlavha tahlili, boʻlakli dekodlash va soʻrov kodlash.
- `src/hpack.rs`: RFC 7541 statik jadval, standart Huffman kodlash/dekodlash va 4 KB dinamik jadval.
- `src/h2.rs`: RFC 9113 kadr kodlash/dekodlash, ikki tomonlama trafik nazorati, oqim holat mexanizmi va ulanish kirish nuqtasi.
- `src/error.rs`: birlashtirilgan `ReqError`, bogʻliqlik xatolari shaffof oʻtkaziladi.
- `tests/client.rs`: HTTP/1.1, HTTP/2, fayl yuklash, qayta yoʻnaltirish, JSON, oʻrtacha qatlam, default mijoz va TLS uchun uchdan uchga testlar.
- `tests/h2.rs`: HPACK kodlash/dekodlash, kadr holat mexanizmi, trafik nazorati, bekor qilish va uygʻotish regressiya testlari.
- `tests/miri_mem.rs`: bekor qilish, yarim kadr qayta urinishi, yuz oqim bekor qilish, qayta ishlash nolga tushirish va ming ulanish zichlik audit.

## Testlar

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` ni simulyatsion qismi Miri Tree Borrows va qatʼiy manba tekshiruvi ostida ishlaydi; haqiqiy loopback qismi Linux va macOS da ming keep-alive ulanish yaratadi, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` va `kb_per_conn` ni chop etadi, deskriptorlar soni boshlangan nuqtaga qaygani tekshiradi. Linux da `ktls` yoqilgan va yadroda `tls` modul yuklangan boʻlsa, `ktls_cnt` 1000, `user_tls_size` 0 boʻlishi kerak; aks holda foydalanuvchi holati TLS ga qaytadi, har ulanishga 2 KB dan kam joy band boʻladi.
