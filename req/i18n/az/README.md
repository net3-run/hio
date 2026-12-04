[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-nun thread-lokal HTTP müştərisi.

O, URL-i, bağlantı havuzunu, HTTP/1.1 mesajlarını, HTTP/2 multiplexingini, HPACK, DNS, TLS və JSON-ı eyni mərtəbəyə yerləşdirir, lakin hər komponent bir-birindən müstəqildir: hər bağlantı yalnız bir nüvəyə aid olub, vəziyyət `Rc`, `RefCell`, `Cell` ilə idarə olunur; sıx yolda heç bir qıf və atomik əməliyyat yoxdur.

Yuxarı təbəqə adətən müştərilərdəki kimi `get`, `post` və `.await` yaza bilər; aşağı təbəqədə isə hələ də tək-nüvəli bağlantı havuzu və multiplexing bağlantıları təkrar istifadə olunur. Vasitəçilər Rust 2024-ün `AsyncFn`-i ilə birləşdirilir, bütün zəncir kompiliasiya vaxtında monomorfikləşdirilir və `Box<dyn ...>` yaranmır.

## Əsas xüsusiyyətlər

- Tək-nüvəli qıfsız: bağlantı havuzu, axın cədvəli və axın pəncərələri həmişə thread mülkiyyəti modelinə görə qurulur, nüvələr arasında paylaşılmır.
- Bağlantı təkrar istifadəsi: HTTP/1.1 boş bağlantıları sayt görə toplanır, `keep-alive` cavabı boşaldıqdan sonra avtomatik havuza qaytarılır; HTTP/2 bağlantıları sayt görə qalıcı saxlanır və təkrar istifadə olunur.
- Protokol avtomatik danışıq: TLS `AlpnPolicy` əsasən `h2` və `http/1.1` təklif edir, əl sıxışdıqdan sonra `alpn_protocol`-a görə multiplexing və ya mesaj bağlantısı seçilir; düz yazıda HTTP/2 öncədan bilik birbaşa istifadə oluna bilər.
- Sıfır kopya yükləmə: `.body_file(file, offset, len)` düz yazı və ya kernel ofload bağlantılarında `send_file` ilə keçir; istifadəçi sahəsi TLS-də avtomatik şifrəli oxu-yazmağa qaytarır, heç vaxt qeyd müdafiəsini atlamır.
- Sıfır kopya qəbuz: HTTP/2-nin `chunk_managed` metodu havuzlu çərçivə bloqlarını birbaşa qaytarır; HTTP/1.1 bağlantıdan oxu pəncərəsindən bir kopya çıxarıb dərhal pəncərəni qaytarır.
- Monomorfik vasitəçilər: `AsyncFn`, `Next`, `pipe` və `Middleware` sıfır qablamalı boru xəttini təşkil edir; təkrar sınama, zaman aşımı və autentifikasiya başlıqları kompiliasiya vaxtında daxilinə qoyulur.
- Qatı mesaj müdafiəsi: ziddiyyətli `Content-Length`, `Transfer-Encoding` ilə `Content-Length`-in eyni vaxt mövcudluğu, obs-fold kimi istək təxribatı riskləri rədd edilir.
- İstifadə olunan JSON: yalnız `json` xüsusiyyəti aktivləşdirildikdə `sonic-rs` daxil edilir; defolt qurulumda JSON asılılığı yoxdur.

## Sürətli başlanğıc

Aşağıdakı nümunə `examples/req_basic.rs`-ə uyğun gəlir; deterministik simulyasiya backend-də keep-alive serveri işə salır və ardıcıl olaraq təkrar sınama vasitəçisini, autentifikasiya başlığı vasitəçisini, thread-lokal `get`/`post` və `into_buf`-u nümayiş etdirir.

```rust
//! Deterministik simulyasiya backend-də icra olunan HTTP/1.1 nümayişi.
//!
//! Proqram əvvəlcə proses daxilində keep-alive serveri işə salır, birinci cavabı məqsədli qisəldir ki, təkrar sınama vasitəçisinin işi olsun,
//! sonra tip-lənmiş müştəri və thread-lokal rahat funksiya vasitəsilə tələbləri göndərır.
//! Bütün prosesdə real soketlere toxunulmur, buna görə istənilən platformada dərhal icra oluna bilər.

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

/// Nümayiş serverinin tək oxuma zamanı oxuya biləcəyi maksimum bayt sayı.
const READ_CHUNK: usize = 4096;

/// Bağlantı normal olduqda serverin qaytardığı cavab bədənii.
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

    // Birinci tələb kəsilmiş cavabla üzləşir; təkrar sınama vasitəçisi yeni bağlantı açaraq uğur qazanır.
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

    // Başlıq vasitəçisi adətən istəklərə bir sahə əlavə edir.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Rahat yol thread-lokal defolt müştəridən istifadə edir.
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

    // Vasitəçi konstruksiya sadə qiymətlərdir; bu sətir müştəri tutmadan başlıq köməkçi qiymətinin qurulmasını nümayiş etdirir.
    let _mid = header_mid("x-example", "value");
  });
}

/// Daha çox bayt oxuyub `buf`-a yazır; giriş bitdikdə `false` qaytarır.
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

/// Bir istək başlığını oxuyub uzunluğunu qaytarır.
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

/// Keep-alive tələblərini xidmət edir; birinci cavab məqsədli qisəldir.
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

## Xüsusiyyət açğışı

Defolt halda heç bir istifadə olunan asılılığı aktivləşdirilmir.

- `json`: `sonic-rs` kodlaşdırma-dekodlaşdırması aktivləşdirilir; `.json_body()`, `Response::json()` və `DefaultResponse::json()` əlavə olunur.
- `tls`: `hio_tls` və `rustls` aktivləşdirilir; HTTPS, ALPN danışıq və `ClientBuilder::with_tls_cfg` əlavə olunur.
- `ktls`: `tls`-in üzərində TLS qeyd təbəəsini Linux kernelinə ötürür; əl sıxışdıqdan sonra bağlantı daha istifadəçi sahəsi TLS vəziyyətini tutmur. Kernel `tls` modulunu yükləməyibsə avtomatik istifadəçi sahəsinə qaytarılır.

`Cargo.toml`-un asılılıqlarında lazım olduqda aktivləşdirin, məsələn JSON və TLS-i eyni anda: `features = ["json", "tls"]`.

## Müştəri

`ClientBuilder::new(driver)` bir sürücünü qəbul edir; qurulumdan sonra klonlana bilən `Client` əldə olunur. Klonlama yalnız bir referans sayğacını artırır; bütün əllər bağlantı havuzunu, parser-ləri və TLS konfiqurasiyasını paylaşır.

Adətən istifadə olunan qurulumlar:

- `with_timeout(Duration)`: bütün tələbin defolt müddəti; `.timeout()` tələb görə örtə bilər.
- `with_pool_cfg(PoolCfg)`: hər sayt üçün və global boş bağlantı limiti, boş qalma müddəti.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` və ya `H2PriorKnowledge`.
- `with_default_header(name, value)`: tələbdə bu sahə yoxdursa əlavə olunur.
- `with_max_redirect(u32)`: defolt 5; 0-ə qoyulduqda yönəndirmə izlənilmir.
- `with_resolver(Resolver)`: defolt DNS resolver-ı əvəz edir.
- `with_clock(Rc<dyn Clock>)`: boş zaman damğası üçün istifadə olunan saatı əvəz edir; təsdiqlənmiş testlərdə simulyasiya sürücüsü keçirilir.
- `with_tls_cfg(ClientConfig)`: çağırıcının qurduğu rustls konfiqurasiyasını istifadə edir; qurulumda yenə `alpn_protocols` əvəz edilir və axın açar çıxarılması aktivləşdirilir.
- `with_root_cert(der)`: defolt konfiqurasiyaya bir DER etibarlılıq anqoru əlavə edilir.

Defolt TLS konfiqurasiyasında kök sertifikat dəsti boşdur; HTTPS üçün etibarlılıq anqoru və ya tam konfiqurasiya açıq-aydın təqdim edilməlidir, əks halda əl sıxışma server sertifikatını doğrulaya bilməmə səbəbindən uğursuz olar.

```rust
// system_root_li() platforma sertifikat mənbəzini oxuyur, CertificateDer siyahısını qaytarır.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Həmçinin yalnız .with_root_cert(der) çağırıb tək etibarlılıq anqoru əlavə oluna bilər.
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

`Client` `get`, `post`, `put`, `delete`, `head` və `request(method, url)` təqdim edir. `RequestBuilder`-in bütün metodları zəncərli formadadır:

- `header(name, value)`: sahə əlavə edir, ad bərk kiçik hərflərə çevrilir.
- `body_buf(impl IoBuf)`: görünən prefiksi yaddaş bədənii kimi kopyalayır.
- `body_local(LocalBuf)`: yaddaş bədənini birbaşa ötürür, daha kopyalamaır.
- `body_file(file, offset, len)`: fayl intervalı istək bədənii kimi təyin olunur.
- `timeout(Duration)`: bu tələb müddətini örtür.
- `json_body(&T)`: JSON bədənii kimi seriyalaşdırır və məzmun növünü təyin edir.
- `send()`: defolt boru xətti ilə göndərır.
- `send_with(mid)`: `Client::execute`-in xaricində bir vasitəçi qatı daha əlavə edir.
- `into_request()`: yalnız URL-i təhlil edib `Request` qaytarır; fərdi xidmət birləşmələri üçün.

`Response` açıqlayır:

- `status()`: `StatusCode`; `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` və `is_informational()` ilə.
- `header(name)`: adı ilə birinci sahəni axtarır; böyük-kiçik hərflərə həssas deyil.
- `header_li()`: xətt sırası ilə bütün sahələrin görünüşünü qaytarır.
- `chunk_managed()`: növbəti `LocalBuf` parçasını qaytarır; bitəndə `None`.
- `into_buf()`: qalan cavab bədənini bir `LocalBuf`-a birləşdirir.
- `json::<T>()`: qalan cavab bədənini JSON kimi dekodlaşdırır.

İstek bədənii və status kodu tipləri müvafiq olaraq `Body`, `Method`, `StatusCode` və `HeaderPair`-dir; `Method::custom` RFC 9110-un token sintaksisi ilə fərdi metodları yoxlayır.

## Vasitəçilər

Vasitəçilər `AsyncFn` əsasındadır: xidmət istənilən `AsyncFn(Request) -> Result<Response>`-dir, vasitəçi isə `AsyncFn(Request, Next<&S>) -> Result<Response>`-dir. `pipe` ikisini birləşdirir, `Middleware` birləşmə nəticəsini daha sarğılayır; bütün zəncirdə dinamik yayıma yoxdur.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Konfiqurasiya saxlamalı vasitəçilər `Mid` ilə reallaşdırılır: onun `run` metodu daxili xidməti universal parametr kimi götürür, buna görə köməkçi funksiyalar konkret xidmət tipini adlandırmadan tam monomorfik qalır.

- `retry_mid(RetryCfg)`: yalnız idempotent metodları təkrar sınayır; defolt iki dəfə təkrar sınayır. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` və `with_retry_if`-i dəstəkləyir; daxili müəyyən edici `UnexpectedEof`, bağlantı sıfırlanması, boru qırılması və zaman aşımını əhatə edir. Cavab bədənii təkrar oynadıla bilməyən istəklər (məsələn, açılmış fayl) təkrar sınanmır.
- `timeout_mid(Duration)`: tək cəhdin müddəti; zaman aşımı `ReqError::Timeout` qaytarır.
- `header_mid(name, value)`: sahə yoxdursa əlavə olunur.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` əlavə edir.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` xam `AsyncFn` vasitəçisini qoşur, `Middleware::with_mid` `Mid` konstruksiya funksiyasını qoşur; ikisi növbə ilə zəncərli birləşdirilə bilər.

## Thread-lokal defolt müştəri

`install_default_client(client)` konkret müştəriyi cari thread-ə quraşdırır, `clear_default_client()` isə təmizləyir. Bundan sonra sərbəst funksiyalar birbaşa çağırıla bilər, müştəri açıq tutulmur:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Sərbəst funksiyalar `get`, `post`, `put`, `delete`, `head` və `request(method, url)`-dir; `DefaultRequestBuilder` qaytarır, göndərildikdən sonra `DefaultResponse` alınır. Defolt slot `thread_local! { LazyCell<RefCell<Option<...>>> }` ilə saxlanılır; istifadə olunmadıqda aloqasiya edilmir.

Bu rahat yol konkret sürücü tipini silməli olduğundan hər çağırışda bir lokal future qablanılır; tip-lənmiş `Client` və bütün vasitəçi boru xətti isə sıfır qablamalı qalır. Müştəri quraşdırılmadığında göndərmə `ReqError::NoDefaultClient` qaytarır.

## Bağlantı təkrar istifadəsi və protokol danışıq

HTTP/1.1 bağlantıları sayt görə `ConnPool`-a yerləşdirilir. Cavab bədənii tam boşaldıqda və `keep-alive` etibarlı olduqda, icara `mark_reusable` ilə havuza qaytarılır; irəli atılan, protokol səhvi və ya zaman aşımı bağlantıları birbaşa bağlanır. İcraçı üzərində 1 Hz toplayıcı qançısı qoca boş bağlantıları təmizləyir; `Client::idle_conn_cnt()` və `idle_site_cnt()` havuz vəziyyətini müşahidə üçün istifadə olunur.

HTTP/2 bağlantıları sayt görə tək-nüvəli xəritədə saxlanılır; eyni bağlantıdakı bir neçə istək hər biri müstəqil `H2Stream` tutur. Bağlantı `GOAWAY` qəbul etdikdə, ötürmə uğursuz olduqda və ya bağlandıqda növbəti axtarış onu silib lazım olduqda yeni yaradır; xəritədə sayt limiti qoyulub, keçdikdə əvvəl işləməyən bağlantılar seleksiya olunur.

Protokol seçilərkən:

- Düz yazı + `H2PriorKnowledge`: `TcpStream`-i birbaşa böl, HTTP/2 öncədan bilik göndər.
- Düz yazı + digər siyasət: HTTP/1.1 istifadə et.
- TLS: əl sıxışdıqdan sonra ALPN-ı oxu; `h2` danışılsa TLS axını bölüb HTTP/2-ə keç, əks halda HTTP/1.1 istifadə et.

URL sahibindən IPv4 və ya IPv6 literal olduqda birbaşa bağlanılır, DNS sorğusu aparılmır; digər sahiblər RFC 8305-un Happy Eyeballs v2 ilə işlənir: AAAA və A paralel sorğulanır, ailələr arası çalçaq sıralanır, hər 250 millisaniyədə növbəti bağlantı başlatılır, ilk uğur qazanan qalır və qalan cəhdlər ləğv olunur. Bir ailənin sorğusunun uğursuz olması və ya boşluğu digər ailəni tutmır.

Yönəndirmə defolt ən çox 5 skok; 301, 302, 303, 307, 308 dəstəklənir. 303 və 301/302-nin idempotent olmayan istəkləri `GET`-ə çevrilir və istək bədənii atılır, eyni vaxt bu bədən təsvir edən sahələr silinir; 307/308 metod və təkrar oynadıla bilən istək bədənini saxlayır, oynadıla bilmədikdə cavab olduğu kimi qaytarılır. Nisbi `Location` RFC 3986 ilə birləşdirilir; `#fragment` kimi yalnız parça referansları cari yol və sorğu zəncirini saxlayır, qaynaqarası yönəndirmələr `authorization`, `cookie`, `proxy-authorization` və köhnə `host` sahələrini silir. Skok sayı tükəndikdə `ReqError::TooManyRedirect` qaytarılır; `with_max_redirect` 0-ə qoyulsa yönəndirmə izlənilmir, birbaşa `3xx` cavab qaytarılır.

## Modul strukturu

- `src/client.rs`: müştəri, qurucucu, istək və cavab, defolt müştəri və protokol yönləndirmə.
- `src/mid.rs`: `AsyncFn` vasitəçisi, `Next`, `pipe`, `Middleware` və təkrar sınama, zaman aşımı, başlıq ineksiyası.
- `src/auth.rs`: URL təhlili və 24 bayt daxilinə gömülən authority.
- `src/pool.rs`: sayt və ümumi miqdar nəzarətli boş bağlantı havuzu və toplayıcı qançaları.
- `src/h1.rs`: HTTP/1.1 mesaj skanlanması, başlıq təhlili, parça dekodlaşdırma və istək kodlaşdırma.
- `src/hpack.rs`: RFC 7541 statik cədvəl, normal Huffman kodlaşdırma-dekodlaşdırma və 4 KB dinamik cədvəl.
- `src/h2.rs`: RFC 9113 çərçivə kodlaşdırma-dekodlaşdırma, iki istiqamətli axın nəzarəti, axın vəziyyət mexanizmi və bağlantı girişi.
- `src/error.rs`: bərq `ReqError`; asılılıq səhvləri şffaf ötürülür.
- `tests/client.rs`: HTTP/1.1, HTTP/2, fayl yükləmə, yönəndirmə, JSON, vasitəçilər, defolt müştəri və TLS uc-ucdan halları.
- `tests/h2.rs`: HPACK kodlaşdırma-dekodlaşdırma, çərçivə vəziyyət mexanizmi, axın nəzarəti, ləğv və oyatma qayıtma halları.
- `tests/miri_mem.rs`: ləğv, yarı paket təkrar sınama, yüzlərlə axın ləğvi, toplayıcı sıfır qayıtması və min bağlantı sıxlıq auditi.

## Testlər

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-in simulyasiya hissəsi Miri-nin Tree Borrows və qatı mənşə yoxlaması altında işləyir; real loopback hissəsi Linux və macOS-da min keep-alive bağlantısı yaradır, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` və `kb_per_conn` çap edir, təsvirci sayının başlanğıc nöqtəyə qayıtdığını təsdiqləyir. Linux-da `ktls` aktivdir və kernel `tls` modulunu yükləyibsə, `ktls_cnt` 1000, `user_tls_size` 0 olmalıdır; əks halda istifadəçi sahəsi TLS-ə qaytarılır, hər bağlantı 2 KB-dan az tutum tələb edir.
