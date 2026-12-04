[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio'nun thread-local HTTP istemcisi.

URL ile bağlantı havuzunu, HTTP/1.1 mesajlarını, HTTP/2 çoklu demlemeyi, HPACK'ı, DNS'i, TLS'i ve JSON'u aynı katmanda birleştirir; ancak her bileşen birbirinden bağımsızdır: Her bağlantı yalnızca tek bir çekirdeğe aittir, durum `Rc`, `RefCell` ve `Cell` ile yönetilir; sıcak yolda kilit ve atomik işlem yoktur.

Üst katman, yaygın istemcilerde olduğu gibi `get`, `post` ve `.await` yazabilir; alt katman hâlâ tek-çekirdek bağlantı havuzunu ve çoklu demleme bağlantılarını yeniden kullanır; ara katmanlar Rust 2024'ün `AsyncFn`'i ile birleştirilir, tüm zincir derleme zamanında monomorfize edilir ve `Box<dyn ...>` üretmez.

## Temel Özellikler

- Tek-çekirdek ve kilit yok: Bağlantı havuzu, akış tablosu ve bant genişliği pencereleri thread sahipliğine göre modellenir; çekirdekler arasında paylaşılmaz.
- Bağlantı yeniden kullanımı: HTTP/1.1 boşta bekleyen bağlantılar site bazında geri alınır; `keep-alive` yanıtları tamamen tüketildikten sonra otomatik olarak havuza döner; HTTP/2 bağlantıları site bazında kalıcıdır ve yeniden kullanılır.
- Otomatik protokol müzakeresi: TLS, `AlpnPolicy`'ye göre `h2` ve `http/1.1` sunar; el sıkışma sonrası `alpn_protocol`'a göre çoklu demleme veya mesaj bağlantısı seçilir; düz metinde HTTP/2 önbilgisi doğrudan kullanılabilir.
- Sıfır kopya yükleme: `.body_file(file, offset, len)`, düz metin veya çekirdek devralma bağlantılarında `send_file` üzerinden ilerler; kullanıcı uzayı TLS'te otomatik olarak şifreli okuma/yazmaya düşer; kayıt koruması asla atlanmaz.
- Sıfır kopya indirme: HTTP/2'nin `chunk_managed`'i havuzlanmış çerçeve bloklarını doğrudan döndürür; HTTP/1.1 bağlantıdan okuma penceresini bir kez kopyaladıktan sonra hemen pencereyi iade eder.
- Monomorfize edilmiş ara katmanlar: `AsyncFn`, `Next`, `pipe` ve `Middleware` sıfır kutulama boru hattı oluşturur; yeniden deneme, zaman aşımı ve kimlik doğrulama başlıkları derleme zamanında satır içi uygulanır.
- Katı mesaj koruması: Çatışan `Content-Length`, `Transfer-Encoding` ile `Content-Length`'in bir arada bulunması, obs-fold gibi istek gizli gönderim (request smuggling) riskleri reddedilir.
- İsteğe bağlı JSON: `sonic-rs`, yalnızca `json` özelliği etkinleştirildiğinde eklenir; varsayılan derlemede JSON bağımlılığı yoktur.

## Hızlı Başlangıç

Aşağıdaki örnek `examples/req_basic.rs` dosyasına karşılık gelir; deterministik simülasyon arka ucu üzerinde keep-alive sunucusunu başlatır ve sırasıyla yeniden deneme ara katmanını, kimlik doğrulama başlığı ara katmanını, thread-local `get`/`post`'ı ve `into_buf`'u gösterir.

```rust
//! Deterministik simülasyon arka ucunda çalışan HTTP/1.1 demo.
//!
//! Program önce süreç içi keep-alive sunucusunu başlatır, ilk yanıtı bilinçli olarak kesintiye uğratarak yeniden deneme ara katmanına iş verir,
//! ardından sırayla tipli istemci ve thread-local yardımcı işlevler üzerinden istek gönderir.
//! Gerçek soketlere hiç dokunulmadığından herhangi bir platformda anında tamamlanır.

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

/// Demo sunucunun tek okuma işleminde alabileceği maksimum bayt sayısı.
const READ_CHUNK: usize = 4096;

/// Bağlantı normal olduğunda sunucunun döndürdüğü yanıt gövdesi.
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

    // İlk istek kesik yanıtla karşılaşır; yeniden deneme ara katmanı yeni bir bağlantı açarak başarılı olur.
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

    // Başlık ara katmanı sıradan isteklere bir alan enjekte eder.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Yardımcı yol, thread-local varsayılan istemciyi kullanır.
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

    // Ara katman yapılandırıcısı sıradan bir değerdir; bu satır yalnızca istemci tutulmadan başlık yardımcı değeri oluşturulabileceğini gösterir.
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf`'e daha fazla bayt okumaya devam eder; giriş bittiğinde `false` döndürür.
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

/// Bir istek başlığını okur ve uzunluğunu döndürür.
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

/// Keep-alive istekleri işler; ilk yanıt bilinçli olarak kesiktir.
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

## Özellik Anahtarları

Varsayılan olarak herhangi bir isteğe bağlı bağımlılık etkinleştirilmez.

- `json`: `sonic-rs` kodlama/çözme işlevini etkinleştirir; `.json_body()`, `Response::json()` ve `DefaultResponse::json()` eklenir.
- `tls`: `hio_tls` ve `rustls`'i etkinleştirir; HTTPS, ALPN müzakeresi ve `ClientBuilder::with_tls_cfg` eklenir.
- `ktls`: `tls` üzerine TLS kayıt katmanını Linux çekirdeğine devrederek, el sıkışma sonrası bağlantının kullanıcı uzayı TLS durumunu işgal etmesini engeller; çekirdek `tls` modülünü yüklememişse otomatik olarak kullanıcı uzayı moduna döner.

`Cargo.toml` bağımlılıklarında gerektiğinde etkinleştirin; örneğin JSON ve TLS'yi aynı anda etkinleştirmek için: `features = ["json", "tls"]`.

## İstemci

`ClientBuilder::new(driver)` bir sürücü alır ve derlendiğinde klonlanabilir bir `Client` üretir. Klonlama yalnızca bir atıf sayacı artırır; tüm sapalar bağlantı havuzunu, ayrıştırıcıyı ve TLS yapılandırmasını paylaşır.

Sık kullanılan yapılandırmalar:

- `with_timeout(Duration)`: İsteğin tamamı için varsayılan süre sınırı; `.timeout()` istek bazında geçersiz kılabilir.
- `with_pool_cfg(PoolCfg)`: Site bazında ve genel boşta bağlantı sınırı, boşta yaşama süresi.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` veya `H2PriorKnowledge`.
- `with_default_header(name, value)`: İstek bu alana sahip değilse enjekte edilir.
- `with_max_redirect(u32)`: Varsayılan 5; 0'a ayarlanınca yönlendirmeler izlenmez.
- `with_resolver(Resolver)`: Varsayılan DNS ayrıştırıcısını değiştirir.
- `with_clock(Rc<dyn Clock>)`: Boşta zaman damgalarında kullanılan saati değiştirir; deterministik testlerde simülasyon sürücüsü geçirilir.
- `with_tls_cfg(ClientConfig)`: Çağıran tarafın oluşturduğu rustls yapılandırmasını kullanır; derleme sırasında yine de `alpn_protocols`'u geçersiz kılar ve trafik anahtarı çıkarmayı etkinleştirir.
- `with_root_cert(der)`: Varsayılan yapılandırmaya bir DER güvenim çapası ekler.

Varsayılan TLS yapılandırmasında kök sertifika kümesi boştur; HTTPS için güvenim çapası veya tam yapılandırma açıkça sağlanmalıdır, yoksa el sıkışma sunucu belgesi doğrulanamadığı için başarısız olur.

```rust
// system_root_li() platform sertifika deposunu okur, CertificateDer listesi döndürür.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Tek bir güvenim çapası eklemek için yalnızca .with_root_cert(der) çağrılabilir.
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

`Client`, `get`, `post`, `put`, `delete`, `head` ve `request(method, url)` sunar. `RequestBuilder` işlevleri zincirleme biçimdedir:

- `header(name, value)`: Alan ekler; ad küçük harfe dönüştürülür.
- `body_buf(impl IoBuf)`: Görünür öneki bellek gövdesi olarak kopyalar.
- `body_local(LocalBuf)`: Bellek gövdesini doğrudan devreder, kopyalamaz.
- `body_file(file, offset, len)`: Dosya aralığını istek gövdesi olarak kullanır.
- `timeout(Duration)`: Bu istek için süre sınırını geçersiz kılar.
- `json_body(&T)`: JSON gövdesi olarak dizileştirir ve içerik türünü ayarlar.
- `send()`: Varsayılan boru hattından gönderir.
- `send_with(mid)`: `Client::execute`'in dışına ek bir ara katman sarmalayıcısı ekler.
- `into_request()`: Yalnızca URL'yi ayrıştırır ve `Request` döndürür; özel servis birleşimleri için uygundur.

`Response` şunları açığa vurur:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ve `is_informational()` içerir.
- `header(name)`: Ada göre ilk alanı bulur; büyük/küçük harf duyarlı değildir.
- `header_li()`: Hat sırasına göre tüm alanların görüntüsünü döndürür.
- `chunk_managed()`: Sonraki `LocalBuf` parçasını döndürür; bitince `None` döndürür.
- `into_buf()`: Kalan yanıt gövdesini tek bir `LocalBuf`'a birleştirir.
- `json::<T>()`: Kalan yanıt gövdesini JSON olarak çözer.

İstek gövdesi ve durum kodu tipleri sırasıyla `Body`, `Method`, `StatusCode` ve `HeaderPair`'dır; `Method::custom`, RFC 9110'un token sözdizimine göre özel yöntemleri doğrular.

## Ara Katmanlar

Ara katmanlar `AsyncFn` üzerine inşa edilir: Hizmet herhangi bir `AsyncFn(Request) -> Result<Response>` iken, ara katman `AsyncFn(Request, Next<&S>) -> Result<Response>` biçimindedir. `pipe` ikisini birleştirir, `Middleware` birleşik sonucu sarmalamaya devam eder; tüm zincirde dinamik dağıtım yoktur.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Yapılandırma saklaması gereken ara katmanlar `Mid` ile uygulanır: `run` yöntemi dahili hizmeti genel (generic) parametre olarak alır, dolayısıyla yardımcı işlevler belirli bir hizmet türünü adlandırmak zorunda değildir; yine de tamamen monomorfize kalır.

- `retry_mid(RetryCfg)`: Yalnızca idempotent yöntemleri yeniden dener; varsayılan olarak iki kez dener. `RetryCfg`, `with_max_retry`, `with_delay`, `with_backoff` ve `with_retry_if` destekler; yerleşik kararlar `UnexpectedEof`, bağlantı sıfırlama, broken pipe ve zaman aşımını kapsar. Yanıt gövdesi yeniden oynatılamayan istekler (açık dosya gibi) yeniden denenmez.
- `timeout_mid(Duration)`: Tek denemenin süre sınırı; zaman aşımında `ReqError::Timeout` döndürür.
- `header_mid(name, value)`: Alan eksikse enjekte eder.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` enjekte eder.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ham `AsyncFn` ara katmanlarını, `Middleware::with_mid` ise `Mid` yapılandırıcılarını bağlar; ikisi zincirleme biçimde dönüşümlü olarak birleştirilebilir.

## Thread-Local Varsayılan İstemci

`install_default_client(client)` belirli bir istemciyi mevcut thread'e yerleştirir; `clear_default_client()` kaldırır. Sonraki adımlarda serbest işlevler doğrudan çağrılabilir, istemci açıkça tutulmak zorunda değildir:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Serbest işlevler `get`, `post`, `put`, `delete`, `head` ve `request(method, url)` içermektedir; `DefaultRequestBuilder` döndürür, gönderimden sonra `DefaultResponse` elde edilir. Varsayılan yuva, `thread_local! { LazyCell<RefCell<Option<...>>> }` ile saklanır; kullanılmadığında bellek ayrılmaz.

Bu yardımcı yol, belirli sürücü türünü silme (type erasure) gerektirdiğinden her çağrıda yerel bir future kutulanır; tipli `Client` ve tüm ara katman boru hattı sıfır kutulama ile kalır. İstemci yerleştirilmemişse gönderim `ReqError::NoDefaultClient` döndürür.

## Bağlantı Yeniden Kullanımı ve Protokol Müzakeresi

HTTP/1.1 bağlantıları site bazında `ConnPool`'a yerleştirilir. Yanıt gövdesi tamamen tüketilmiş ve `keep-alive` geçerliyse, kira `mark_reusable` ile havuza döner; erken bırakma, protokol hatası veya zaman aşımındaki bağlantılar doğrudan kapatılır. Çalıştırıcının 1 Hz geri dönüşüm kancası, süresi dolmuş boşta bağlantıları temizler; `Client::idle_conn_cnt()` ve `idle_site_cnt()` havuz durumunu gözlemlemek için kullanılabilir.

HTTP/2 bağlantıları site bazında tek çekirdekli bir eşlemede tutulur; aynı bağlantıdaki birden çok istek bağımsız `H2Stream`'ler taşır. Bağlantı `GOAWAY` aldığında, aktarım hatası olduğunda veya kapatıldığında, sonraki aramada kaldırılır ve gerekirse yenisini oluşturur; eşlemede site sınırı vardır, aşım durumunda önce kullanılamayan bağlantılar elenir.

Protokol seçimi sırasında:

- Düz metin + `H2PriorKnowledge`: `TcpStream` doğrudan ayrılır, HTTP/2 önbilgisi gönderilir.
- Düz metin + diğer politikalar: HTTP/1.1 kullanılır.
- TLS: El sıkışma sonrası ALPN okunur; `h2` müzakere edilirse TLS akışı ayrılarak HTTP/2'ye geçilir, aksi halde HTTP/1.1 kullanılır.

URL ana makinesi IPv4 veya IPv6 literalıysa doğrudan bağlanılır, DNS sorgusu başlatılmaz; diğer ana makineler RFC 8305 Happy Eyeballs v2'ye göre işlenir: AAAA ve A paralel sorgulanır, aileye göre dönüşümlü sıralanır, 250 milisaniye aralıklarla sıradaki bağlantı başlatılır; ilk başarılı olan kazanır ve kalan denemeler iptal edilir. Bir ailenin sorgusunun başarısız olması veya boş dönmesi, diğer aileyi bekletmez.

Yönlendirmeler varsayılan olarak en fazla 5 atlamaya izin verir; 301, 302, 303, 307, 308 desteklenir. 303 ile 301/302'nin idempotent olmayan istekleri `GET`'e dönüştürülür ve istek gövdesi atılır; bu gövdesi tanımlayan alanlar silinir. 307/308 yöntem ve yeniden oynatılabilir gövdeyi korur; yeniden oynatılamıyorsa yanıt olduğu gibi döndürülür. Göreceli `Location` RFC 3986'ya göre birleştirilir; `#fragment` gibi yalnızca parça referansları mevcut yol ve sorgu dizesini korur; kaynak dışı yönlendirmeler `authorization`, `cookie`, `proxy-authorization` ve eski `host` alanlarını siler. Atrama sayısı tükenince `ReqError::TooManyRedirect` döndürülür; `with_max_redirect` 0'a ayarlanırsa yönlendirme izlenmez, doğrudan `3xx` yanıtı döndürülür.

## Modül Yapısı

- `src/client.rs`: İstemci, yapılandırıcı, istek ve yanıt, varsayılan istemci ve protokol dağıtımı.
- `src/mid.rs`: `AsyncFn` ara katmanları, `Next`, `pipe`, `Middleware` ile yeniden deneme, zaman aşımı ve başlık enjeksiyonu.
- `src/auth.rs`: URL ayrıştırma ve 24 baytlık satır içi yetki (authority).
- `src/pool.rs`: Site ve genel kontrolle boşta bağlantı havuzu ve geri dönüşüm kançaları.
- `src/h1.rs`: HTTP/1.1 mesaj taraması, başlık ayrıştırma, parçalı kodlama çözme ve istek kodlama.
- `src/hpack.rs`: RFC 7541 statik tablosu, standart Huffman kodlama/çözme ve 4 KB dinamik tablo.
- `src/h2.rs`: RFC 9113 çerçeve kodlama/çözme, çift yönlü trafik kontrolü, akış durum makineleri ve bağlantı girişi.
- `src/error.rs`: Birleşik `ReqError`; bağımlılık hataları saydam biçimde ileri aktarılır.
- `tests/client.rs`: HTTP/1.1, HTTP/2, dosya yükleme, yönlendirme, JSON, ara katmanlar, varsayılan istemci ve TLS uçtan uca test vakaları.
- `tests/h2.rs`: HPACK kodlama/çözme, çerçeve durum makinesi, trafik kontrolü, iptal ve uyandırma regresyon vakaları.
- `tests/miri_mem.rs`: İptal, yarı paket yeniden deneme, yüz akış iptali, geri dönüşüm sıfırlama ve bin bağlantı yoğunluk denetimi.

## Testler

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` simülasyon kısmı Miri'nin Tree Borrows ve katı kaynak denetimi altında çalışır; gerçek döngü (loopback) kısmı Linux ve macOS üzerinde bin keep-alive bağlantısı kurar, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ve `kb_per_conn` değerlerini yazdırır ve tanımlayıcı (descriptor) sayısının başlangıca dönüp dönmediğini doğrular. Linux'ta `ktls` etkinleştirilmiş ve çekirdek `tls` modülünü yüklemişse, `ktls_cnt` 1000, `user_tls_size` 0 olmalıdır; aksi halde kullanıcı uzayı TLS'ine dönülür ve bağlantı başına kullanım 2 KB'nin altında kalır.
