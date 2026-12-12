[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Klîyenta HTTP-a herêma xêzî ya hio.

Ew URL û komeka girêdanan, peyamên HTTP/1.1, bihêlçandina HTTP/2, HPACK, DNS, TLS û JSON dikişîne heman rêzê, lê her beş bi xwe serbixwe ye: her girêdan tenê serekeke yekê e, rewş ji hêla `Rc`, `RefCell`, `Cell` ve tên birêvebirîn, serê rêya germ bê bawer û bê operasyonên atomîk e.

Lêhêr dikare wekî klîyentên asayî `get`, `post` û `.await` binivîse; li binê hîn komeka girêdanên yeksereke û girêdanên bihêlçandî tên dîsa bikaranîn; navber bi `AsyncFn` a Rust 2024 ve tên komkirin, hemû zincîr di dema kompasînê de monamîz dibe, `Box<dyn ...>` çênakire.

## Taybetmendiyên sereke

- Yeksereke bê bawer: komeka girêdanan, tabloya çeman, pencewawenda qewerê hemû li gorî xwedîbûna xêzî tên modelkirin, ne di nav serekan de tên parvekirin.
- Dîsa bikaranîna girêdanê: girêdanên vala yên HTTP/1.1 li gorî cihê nameyî tên veguhastin, piştî valakirina bersiva `keep-alive` bi xweber vedigerin komê; girêdanên HTTP/2 li gorî cihê nameyî tên domandîn û dîsa tên bikaranîn.
- Têkilîya protokolê ya xweber: TLS li gorî `AlpnPolicy` `h2` û `http/1.1` peyda dike, piştî destdanê (handshake) li gorî `alpn_protocol` bihêlçandin an girêdana peyaman tê hilbijartin; li guherbarê (plain text) dikare rasterast agahdariya pêşîn a HTTP/2 bikar bîne.
- Bê-kopyakirina barkirinê: `.body_file(file, offset, len)` li ser girêdanên guherbar an valakirina kernelê diçe `send_file`; li ser TLS-a rewşa bikarhênerê bi xweber vedigerê xwendin-şîfrkirî, qet ji parastina tomarê derbas nabe.
- Bê-kopyakirina wergirtinê: `chunk_managed` a HTTP/2 rasterast beşa çarçeveya komî dide; HTTP/1.1 ji pencewawenda xwendinê ya girêdanê kopyeke dikişîne û di heman demê de pencewawendê vedigerîne.
- Navbera monamîz: `AsyncFn`, `Next`, `pipe` û `Middleware` lûleyek bê-qutiyê (zero-boxing) çêdikin; weşandina dîsa, derbasbûna demê û sernavên îstîmarê hemû di dema kompasînê de tên navxwekirin.
- Parastina peyaman a hişk: rîska kirîna daxwazê wek `Content-Length` li hember hev, `Transfer-Encoding` û `Content-Length` bi hev re, obs-fold û hwd. hemû tên redkirin.
- JSON-a bijîn: tenê dema taybetmendiya `json` vebehatibe `sonic-rs` tê têandin; avahiya bijîn bê girêdana JSON e.

## Destpêka lezgîn

Mînakên jêrîn li gorî `examples/req_basic.rs` in; serxweza parastina destan li ser paşxaneya simulasyonê ya diyar tê destpêkirin, bi rêzê navbera weşandina dîsa, navbera sernava îstîmarê, `get`/`post` a herêma xêzî û `into_buf` tên nîşandan.

```rust
//! Nîşandana HTTP/1.1 ya li ser paşxaneya simulasyonê ya diyar.
//!
//! Bername pêşî serxweza parastina destan di nav pêvajoyê de destpêk dike, bersiva yekem bi qasîdê kûr dike da ku navbera weşandina dîsa kar hebe,
//! pişî daxwazên bi klîyenta bi-tîp û fonksiyonên hêsan ên herêma xêzî bişîne.
//! Di meylekê de nayê temkîna soketên rastîn, lewma li ser her pergalê dikare bi awayekî zû bi dawî bibe.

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

/// Hejmara herî zêde ya baytan ji bo xwenda yekcar a serxweza nîşandana.
const READ_CHUNK: usize = 4096;

/// Laşê bersivê ku serxwezê piştî girêdana normal dide vegerandin.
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

    // Daxwaza yekem li bersiva kûrkirî digihêje, navbera weşandina dîsa girêdaneke din vedibe û bi serkeftî dibe.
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

    // Navbera sernavê qadek di daxwaza asayî de dixe.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Rêya hêsan klîyenta bijîn a herêma xêzî bikar tîne.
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

    // Fonksiyona avakirina navberê tenê nirxek asayî ye; ev rûn tenê nîşan dide ku bê xwedîbûna klîyentê jî nirxên alîkariyê yên sernavê dikarin bên avakirin.
    let _mid = header_mid("x-example", "value");
  });
}

/// Zêdetir bayt bixwîne û bide `buf`, dema dawîbûna derketinê `false` dide.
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

/// Sernavê daxwazekê bixwîne û dirêjahiya wê bide vegerandin.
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

/// Daxwazên parastina destan xizmet bike; bersiva yekem bi qasîdê kûr dibe.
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

## Valavîên taybetmendiyan

Bi bijîn ti girêdana bijîn veqetîn nayê çalîkkirin.

- `json`: `sonic-rs` ji bo kodekirin-şikirdinê çalîk dike, `.json_body()`, `Response::json()` û `DefaultResponse::json()` zêde dike.
- `tls`: `hio_tls` û `rustls` çalîk dike, HTTPS, têkiliya ALPN û `ClientBuilder::with_tls_cfg` zêde dike.
- `ktls`: li ser `tls` qata tomarkirina TLS dide kernelê Linux, piştî destdanê girêdan ji rewşa TLS-a bikarhênerê vala nabe; dema kernel modûla `tls` nekaribe barkir, bi xweber vedigerê rewşa bikarhênerê.

Li nav girêdanên `Cargo.toml` li gorî hewlê ve binivîsînin, mînakê bi hev re JSON û TLS çalîk bikin: `features = ["json", "tls"]`.

## Klîyent

`ClientBuilder::new(driver)` ajek wer digire, piştî avakirinê `Client`-a berhevkirî derdikeve. Berhevkirin tenê hejmarhejmara referansê carekê zêde dike, hemû destgiran komê girêdanan, şiroveyê û mûhîtebta TLS parve dikin.

Mûhîtebtyên asayî:

- `with_timeout(Duration)`: derengdariya bijîn a daxwaza tevahî, `.timeout()` li gorî daxwazê dikare guherîne.
- `with_pool_cfg(PoolCfg)`: sînorê herî zêde yê girêdanên vala ji bo her cihê nameyî û giştî, dema mayîna vala.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` an `H2PriorKnowledge`.
- `with_default_header(name, value)`: dema daxwaz qada wê nîne dixe.
- `with_max_redirect(u32)`: bijîn 5; dema wekî 0 tê dan, guherîna rêyê nayê şopandin.
- `with_resolver(Resolver)`: şiroveya DNS-a bijîn bi cih dike.
- `with_clock(Rc<dyn Clock>)`: saeta ku ji bo nîşana dema vala tê bikaranîn bi cih dike, di testên diyarkirinê de ajek simulasyonê tê xistin.
- `with_tls_cfg(ClientConfig)`: mûhîtebta rustls-a ji hêla bixwêner ve hatiye avakirin bikar tîne; dema avakirinê hîn `alpn_protocols` diguherîne û derxistina kîlika qewerê vedihewîne.
- `with_root_cert(der)`: baskerekê baweriya DER li mûhîtebta bijîn zêde dike.

Koma sertîfîkatên bingehîn a mûhîtebta TLS-a bijîn vala ye; HTTPS divê baskera baweriyan an mûhîtebta tevahî bi awayekî zelal peyda bike, ji na destdana ji ber nekarîna piştrastkirina sertîfîkata serxweza bi serkeftî nabe.

```rust
// system_root_li() pirtûka sertîfîkatên platformê dixwîne, lîsteya CertificateDer dide.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Her wiha dikare tenê .with_root_cert(der) bixwîne û baskereke yekane ya baweriyan zêde bike.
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

`Client` `get`, `post`, `put`, `delete`, `head` û `request(method, url)` peyda dike. Metoda `RequestBuilder` hemû zincîrkirinê ne:

- `header(name, value)`: qadek zêde dike, nav yekgirtî vediguherîne tiptirxî.
- `body_buf(impl IoBuf)`: pêşbûna naskirî ya nîşanbar wekî laşê bîranînê kopya dike.
- `body_local(LocalBuf)`: laşê bîranînê rasterast dide ferhênan, dîsa nake.
- `body_file(file, offset, len)`: navbera pelê wekî laşê daxwazê bikar tîne.
- `timeout(Duration)`: derengdariya vê daxwazê diguherîne.
- `json_body(&T)`: wekî laşê JSON serialîze dike û mûhîtebta naverê dide.
- `send()`: bi lûleya bijîn dişîne.
- `send_with(mid)`: li derveyî `Client::execute` qateke din a navberê zêde dike.
- `into_request()`: tenê URL-ê şirove dike û `Request` dide vegerandin, ji bo kombûna xizmetên xwe-sazkirî hêsan dike.

`Response` van vedihewîne:

- `status()`: `StatusCode`, bi `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` û `is_informational()`.
- `header(name)`: li gorî navê qada yekem diguhêre, ji mezin-tiştî bêdeng e.
- `header_li()`: li gorî rêza xetê hemû dîtina qadan dide.
- `chunk_managed()`: parçeya `LocalBuf`-a din dide, dema dawî `None` dide.
- `into_buf()`: beşa mayî ya laşê bersivê dixe `LocalBuf`-ek.
- `json::<T>()`: beşa mayî ya laşê bersivê wekî JSON şikirdîn dike.

Tiştên laşê daxwazê û kodekê rewşê bi rêzê `Body`, `Method`, `StatusCode` û `HeaderPair` in; `Method::custom` li gorî sîntaksê token a RFC 9110 metodên xwe-sazkirî piştrast dike.

## Navber (Middleware)

Navber li ser `AsyncFn` ye: xizmet her `AsyncFn(Request) -> Result<Response>` ye, navber `AsyncFn(Request, Next<&S>) -> Result<Response>` ye. `pipe` her duyan dike yek, `Middleware` encama kombûnê hîn li ser qutî dike, hemû zincîr bê belavkirina dinamîk e.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Navberên ku mûhîtebta xwe dihêlin bi `Mid` tên ceribandin: metodê wê yê `run` xizmeta navxweyî wekî parametreya jenerîk digire, lewma fonksiyonên alîkar ne divê tîpa xizmeta taybet navbidin, hîn tam monamîzê dimîne.

- `retry_mid(RetryCfg)`: tenê metodên hêza-xeterî (idempotent) dîsa dixwîne; bijîn du caran dixwîne. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` û `with_retry_if` piştgirî dike, destpêka bingehîn `UnexpectedEof`, nûvekirina girêdanê, qutbûna lûleyê û derbasbûna demê dihewîne. Daxwazên ku laşê bersivê nabe dîsa bên kirî (wek pel vekirî) nayên weşandina dîsa.
- `timeout_mid(Duration)`: derengdariya hewlê yekcar, dema derbasbûna demê `ReqError::Timeout` dide.
- `header_mid(name, value)`: dema qada wê nîne dixe.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` dixe.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` navbera `AsyncFn`-a orjînal têxîn dike, `Middleware::with_mid` fonksiyona avakirina `Mid` têxîn dike, her du dikarin bi gorî zincîrê li dû hev tên komkirin.

## Klîyenta bijîn a herêma xêzî

`install_default_client(client)` klîyenteke taybet li ser xêza niha saz dike, `clear_default_client()` paşde dike. Piştî vê dikare fonksiyonên azad rasterast bixwînin, ne divê klîyent bi awayekî zelal bên xwedîkirin:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Fonksiyonên azad nav `get`, `post`, `put`, `delete`, `head` û `request(method, url)` in, `DefaultRequestBuilder` dide, piştî şandinê `DefaultResponse` distîne. Qutika bijîn bi `thread_local! { LazyCell<RefCell<Option<...>>> }` tê parastin, dema neyê bikaranîn nayê belavkirin.

Ev rêya hêsan hewcedariya jêbirina tîpa ajerê ya taybet e, lewma her bixwîn qutîkek ji bo future-a herêmî çêdike; `Client`-a bi tîp û hemû lûleya navberê bê-qutî dimîne. Dema klîyent nehatibe sazkirin şandin `ReqError::NoDefaultClient` dide.

## Dîsa bikaranîna girêdanê û têkiliya protokolê

Girêdanên HTTP/1.1 li gorî cihê nameyî di nav `ConnPool` de tên danîn. Dema laşê bersivê tam valabûye û `keep-alive` heye, kirîya bi `mark_reusable` vedigerê komê; girêdanên ku pêş ve tên qutkirin, xebla protokolê an derbasbûna demê rasterast tên girtin. Qutika veguhastinê ya 1 Hz li ser ajerê girêdanên vala yên derbasbûyî paşde dike, `Client::idle_conn_cnt()` û `idle_site_cnt()` rewşa komê dikarin bibînin.

Girêdanên HTTP/2 li gorî cihê nameyî di nexşeya yeksereke de tên parastin, çend daxwaz li ser girêdaneke heman her yek `H2Stream`-a xwe ya serbixwe hewl dike. Piştî wergirtina `GOAWAY`, xebla veguhastinê an girtina girêdanê, lûtneya din wê derdixe û li gorî hewlê nû çêdike; nexeş sînora cihê nameyî heye, dema derbas kirinê pêşî girêdanên nekarbar tên derxistin.

Dema protokol tê hilbijartin:

- Guherbar bi `H2PriorKnowledge`: `TcpStream` rasterast parçe dike, agahdariya pêşîn a HTTP/2 dişîne.
- Guherbar bi polîtîka din: HTTP/1.1 bikar tîne.
- TLS: piştî destdanê ALPN dixwîne; dema `h2` tê gotûbêjkirin, rêya TLS parçe dike û diçe HTTP/2, ji na HTTP/1.1 bikar tîne.

Dema lîsteya xwêna URL-ê navê IPv4 an IPv6 ye, rasterast girê dayê, lûtneya DNS nayê destpêkirin; lîsteyên din li gorî Happy Eyeballs v2 ya RFC 8305 tên berçawgirtin: lûtneyên AAAA û A bi hev re tên xwestin, li gorî malbatê bi rêzê tên rêzkirin, her 250 ms girêdana din tê destpêkirin, yekem serkeftî wê tê birîn û hewlên mayî tên betal kirin. Xebla lûtneya malbatekê an valabûna wê malbata din nagelê.

Guherîna rêyê bi bijîn herî zêde 5 gavan e, 301, 302, 303, 307, 308 piştgirî dike. Daxwazên ne-idempotent yên 303 û 301/302 vediguherin `GET` û laşê daxwazê qut dike, bi heman demê qadên ku laşê daxwazê nîşan didin jî tên derxistin; 307/308 metoda û laşê daxwaza dîsa-şandbar diparêze, dema nabe dîsa were şandin bersiv wekî xwe tê vegerandin. `Location`-a li hember bi RFC 3986 tên berhevdan, `#fragment` wekî referansa tenê beşî path û xeta pirsê ya niha diparêze, gavbarê navber çavkaniyan `authorization`, `cookie`, `proxy-authorization` û qada `host`-a kevn qut dike. Dema hejmara gavan qet dibe `ReqError::TooManyRedirect` tê dîtin; dema `with_max_redirect` wekî 0 tê dan nayê şopandin, rasterast bersiva `3xx` tê vegerandin.

## Avahiya modulan

- `src/client.rs`: klîyent, avaker, daxwaz û bersiv, klîyenta bijîn û parçeya protokolê.
- `src/mid.rs`: navbera `AsyncFn`, `Next`, `pipe`, `Middleware` û weşandina dîsa, derbasbûna demê, danîna sernavê.
- `src/auth.rs`: şiroveya URL û 24 bayt li nav xwe authority.
- `src/pool.rs`: komê girêdanên vala li gorî cihê nameyî û hejmara giştî tê birêvebirîn û qutika veguhastinê.
- `src/h1.rs`: lêkolîna peyaman a HTTP/1.1, şiroveya sernavê, şikirdina parçeyan û kodekirina daxwazê.
- `src/hpack.rs`: tabloya statîk a RFC 7541, kodekirin-şikirdina Huffman-a normalkirî û tabloya dinamîk a 4 KB.
- `src/h2.rs`: kodekirin-şikirdina çarçevayan a RFC 9113, kontrola qewerê ya du-alî, makîneya rewşa çemê û bingeha girêdanê.
- `src/error.rs`: `ReqError`-a yekgirtî, xebla girêdanê bi awayekî şefaf tên dirêjkirin.
- `tests/client.rs`: testên dawî-dawî yên HTTP/1.1, HTTP/2, barkirina pelan, guherîna rêyê, JSON, navber, klîyenta bijîn û TLS.
- `tests/h2.rs`: testeke veguhastinê ji bo kodekirin-şikirdina HPACK, makîneya rewşa çarçevayê, kontrola qewerê, betalkirin û vekirin.
- `tests/miri_mem.rs`: betalkirin, weşandina nîm-pakêtê ya dîsa, betalkirina sed çem, veguhastina sifirê û şêrvekirina tûjiya hezîran girêdanan.

## Test

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Beşa simulasyonê ya `tests/miri_mem.rs` li ser Tree Borrows û lêkolîna çavkaniyê ya hişk a Miri kar dike; beşa rastîn a loopback li ser Linux û macOS hezîran girêdanên parastina destan çêdike, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` û `kb_per_conn` çap dike û kontrol dike ku hejmara nîşandanên vegerin xala destpêkê. Dema Linux `ktls` çalîk dike û kernel modûla `tls` barkiribe, `ktls_cnt` divê 1000 be, `user_tls_size` divê 0 be; ji na vedigerê TLS-a rewşa bikarhênerê, her girêdan ji 2 KB kêmtir hewl dike.
