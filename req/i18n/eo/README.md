[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Fadil-lokala HTTP-kliento de hio.

Ĝi metas URL-n, konektopuljon, HTTP/1.1-mesaĝojn, HTTP/2-multiplexadon, HPACK, DNS, TLS kaj JSON en la saman nivelon, sed ĉiu parto estas memstara: ĉiu konekto apartenas al nur unu kerno, stato estas administrata per `Rc`, `RefCell`, `Cell`, kaj sur la varma vojo ne estas nek blokoj nek atomaj operacioj.

La supra nivelo povas skribi `get`, `post` kaj `.await` kiel ĉe kutimaj klientoj; sube plu reuzas unukernan konektopuljon kaj multiplexadajn konektojn; meziprocesoj kombiniĝas per `AsyncFn` de Rust 2024, la tuta ĉeno monomorfiiĝas en kompil-epoko, ne produktante `Box<dyn ...>`.

## Kernaj trajtoj

- Unukerna senbloka: konektopuljo, flu-tabelo kaj trafika fenestro ĉiuj estas modeligitaj laŭ fadila propraĵo, ne dividataj trans kernoj.
- Konekto-reuzo: HTTP/1.1 liberaj konektoj estas rekupritaj laŭ stacio; post kiam `keep-alive`-respondo estas malplenigita, ĝi aŭtomate revenas al la puljo; HTTP/2 konektoj daŭre loĝas laŭ stacio kaj estas reuzitaj.
- Aŭtomata protokola interkonsento: TLS laŭ `AlpnPolicy` ofertas `h2` kaj `http/1.1`; post mansakoj, laŭ `alpn_protocol` oni elektas multiplexadon aŭ mesaĝan konekton; klara tekstuo povas rekte uzi HTTP/2-an antaŭscion.
- Nul-kopiea alsendo: `.body_file(file, offset, len)` uzas `send_file` sur klaraj aŭ nukle-elŝutitaj konektoj; sur uzanta TLS, ĝi aŭtomate reiras al ĉifrita lego- kaj skribo-vojo, neniam preterpasante la registro-protektadon.
- Nul-kopiea ricevo: HTTP/2 `chunk_managed` rekte rendimento puljanan kadran blokon; HTTP/1.1 kopias unu ekzempleron el la konekta legfenestro kaj tuj revenigas la fenestron.
- Monomorfismaj meziprocesoj: `AsyncFn`, `Next`, `pipe` kaj `Middleware` formas nul-ksigan tubon; ripeto, tempo-transiro kaj aŭtentikigaj ŝovoj ĉiuj estas enliniigitaj en kompil-epoko.
- Rigoraj mesaĝaj protektoj: konfliktaj `Content-Length`, konkure ekzistantaj `Transfer-Encoding` kaj `Content-Length`, obs-fold kaj aliaj peto-ŝmugadaj riskoj estas rifitaj.
- Elektata JSON: `sonic-rs` estas enkondukata nur kiam la `json` trajto estas aktivigita; la implicita konstruado ne havas JSON-dependecon.

## Rapida komenco

La jena ekzemplo korespondas al `examples/req_basic.rs`; ĝi komencas keep-alive servilon sur determinisma simulacia malantaŭo kaj sekvence demonstras ripeto-meziproceson, aŭtentikiga-ŝovo-meziproceson, fadil-lokalan `get`/`post` kaj `into_buf`.

```rust
//! HTTP/1.1-demonstrado rulumanta sur determinisma simulacia malantaŭo.
//!
//! La programo unue en-proceso komencas keep-alive servilon, intence trankeas la unuan respondon por doni taskon al la ripeto-meziproceso,
//! poste sendas petojn tra la tipeigita kliento kaj la fadil-lokaj konvena funkcioj respektive.
//! Tra la tuta procezo ne tuŝas verajn ŝprucilojn, do ĝi tuj rulumas sur iu ajn platformo.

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

/// Maksimumaj bajtoj por unufoja legado de la demonstrada servilo.
const READ_CHUNK: usize = 4096;

/// Korpa respondo kiu la servilo revenas post sukcesa konekto.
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

    // La unua peto renkontas trankeitan respondon; la ripeto-meziproceso malfermas alian konekton kaj sukcesas.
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

    // La ŝova meziproceso enmetas unu kampaĵon en normalan peton.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // La konvena vojo uzas fadil-lokalan implicitan klienton.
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

    // La meziprocesa konstrufunkcio estas nur normala valoro; ĉi-tiu linio nur montras ke eblas konstrui ŝovan helpvaloron sen teni klienton.
    let _mid = header_mid("x-example", "value");
  });
}

/// Daŭrigas legi pliajn bajtojn en `buf`, revenas `false` kiam la enigo finiĝas.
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

/// Legas unu pet-ŝovon kaj revenas ĝian longon.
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

/// Servas keep-alive petojn; la unua respondo estas intence trankeita.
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

## Trajo-ŝaltiloj

Implicitaj neniu elektata dependeco estas aktivigita.

- `json`: aktivigas `sonic-rs`-kodadon kaj -dekodadon, aldonante `.json_body()`, `Response::json()` kaj `DefaultResponse::json()`.
- `tls`: aktivigas `hio_tls` kaj `rustls`, aldonante HTTPS, ALPN-interkonsenton kaj `ClientBuilder::with_tls_cfg`.
- `ktls`: super `tls`, transdonas la TLS-registran nivelon al la Linux-nuklo; post mansakoj, konektoj plu ne okupas uzantan TLS-staton; kiam la nuklo ne elŝutis la `tls`-modulon, aŭtomate reiras al uzanta.

En la dependeoj de `Cargo.toml`, aktivigu laŭ bezono, ekzemple samtempe JSON kaj TLS: `features = ["json", "tls"]`.

## Kliento

`ClientBuilder::new(driver)` ricevas driveron; post konstruado oni ricevas kloneblan `Client`. Klado aldonas nur unu referent-nombro, ĉiuj poŝtoj dividas konektopuljon, analiziston kaj TLS-agordon.

Kutimaj agordoj:

- `with_timeout(Duration)`: implicita tempo-limigo por la tuta peto; `.timeout()` povas ĝin superi laŭ peto.
- `with_pool_cfg(PoolCfg)`: maksimumo de liberaj konektoj per stacio kaj globala, kiel ankaŭ libera daŭro.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` aŭ `H2PriorKnowledge`.
- `with_default_header(name, value)`: enmetas kampaĵon kiam la peto ĝin mankas.
- `with_max_redirect(u32)`: implicita 5; se metita al 0, ne sekvas direktojn.
- `with_resolver(Resolver)`: anstataŭas la implicitan DNS-analiziston.
- `with_clock(Rc<dyn Clock>)`: anstataŭas la horloĝon uzitan por liberaj tempomarkoj; en determinismaj testoj oni enmetas simulan driveron.
- `with_tls_cfg(ClientConfig)`: uzas rustls-agordon konstruitan de la vokanto; dum konstruado, `alpn_protocols` estas plukovrita kaj trafika ŝlosila eltiro estas aktiva.
- `with_root_cert(der)`: aldonas DER-truston-ankron al la implicita agordo.

La implicita TLS-agordo havas maldelan radan ĉifripaĝaron; por HTTPS, oni devas eksplicite provizi truston-ankron aŭ plenan agordon, alie la mansakoj fiaskos pro nekapablo validigi la servilan ĉifripaĝon.

```rust
// system_root_li() legas la platforman ĉifripaĝar-arkivon kaj revenas liston de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Oni ankaŭ povas nur voki .with_root_cert(der) por aldoni unu truston-ankron.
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

`Client` ofertas `get`, `post`, `put`, `delete`, `head` kaj `request(method, url)`. Metodoj de `RequestBuilder` estas ĉenaj:

- `header(name, value)`: aldonas kampaĵon; la nomo estas unue konvertata al malgrandaj literoj.
- `body_buf(impl IoBuf)`: kopias la videblan antaŭsufikson kiel memori-korpon.
- `body_local(LocalBuf)`: transdonas memori-korpon rekte, sen plu kopii.
- `body_file(file, offset, len)`: uzas dosieran sekcian kiel petan korpon.
- `timeout(Duration)`: superas la limigon por ĉi tiu peto.
- `json_body(&T)`: serialigas al JSON-korpo kaj metas la enhav-tipon.
- `send()`: sendas tra la implicita tubo.
- `send_with(mid)`: aldonas plian meziprocesan ŝronon ĉirkaŭ `Client::execute`.
- `into_request()`: nur analizis la URL-on kaj revenas `Request`, facile por propraj servaj kombinoj.

`Response` ekspozas:

- `status()`: `StatusCode`, kun `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` kaj `is_informational()`.
- `header(name)`: serĉas la unuan kampaĵon laŭ nomo, grandec-malgrava.
- `header_li()`: revenas ĉiujn kampajn vidlaĵojn laŭ linia ordo.
- `chunk_managed()`: revenas la sekvantan `LocalBuf`-pecon; je fino revenas `None`.
- `into_buf()`: kolektas la restan respondan korpon en unu `LocalBuf`.
- `json::<T>()`: dekodas la restan respondan korpon kiel JSON.

Peta korpo kaj stato-tipoj estas `Body`, `Method`, `StatusCode` kaj `HeaderPair`; `Method::custom` kontrolas custom metodon laŭ la RFC 9110 tokena sintakso.

## Meziprocesoj

Meziprocesoj bazas sur `AsyncFn`: servo estas iu ajn `AsyncFn(Request) -> Result<Response>`, meziproceso estas `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombinas la du, `Middleware` plu envolvas la kombinitan rezulton; la tuta ĉeno ne havas dinamikan dissendon.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Meziprocesoj kiuj bezas konservi agordon estas faritaj per `Mid`: ĝia `run` metodo metas la internan servon kiel ĝeneralan parametron, do helpaj funkcioj ne devas nomi specifan servan tipon, restante tute monomorfismaj.

- `retry_mid(RetryCfg)`: ripetas nur idempotentajn metodojn; implicite ripetas dufoje. `RetryCfg` subtenas `with_max_retry`, `with_delay`, `with_backoff` kaj `with_retry_if`; enkonstruitaj juĝoj kovras `UnexpectedEof`, konekto-reigon, rota-tubo-eraron kaj tempo-transiron. Petoj kun ne-reprealeblaj respondecaj korpoj (ekz. malfermita dosiero) ne estas ripetataj.
- `timeout_mid(Duration)`: tempo-limigo por ununura provo; je tempo-transiro revenas `ReqError::Timeout`.
- `header_mid(name, value)`: enmetas kampaĵon kiam ĝi mankas.
- `bearer_auth_mid(token)`: enmetas `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` alprenas praman `AsyncFn`-meziproceson, `Middleware::with_mid` alprenas `Mid`-konstrufunkcion; la du povas alterni ĉenan kombinaĵon.

## Fadil-lokala implicita kliento

`install_default_client(client)` instalas konkretan klienton al la nuna fadilo; `clear_default_client()` forigas ĝin. Poste oni povas rekte voki liberajn funkciojn sen eksplicite teni klienton:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Liberaj funkcioj inkludas `get`, `post`, `put`, `delete`, `head` kaj `request(method, url)`, revenante `DefaultRequestBuilder`; post sendado oni ricevas `DefaultResponse`. La implicitaj lokoj estas konservitaj per `thread_local! { LazyCell<RefCell<Option<...>>> }`, sen alokado kiam ne uzata.

Ĉi tiu konvena vojo bezas forviŝi la konkretan driver-tipon, do ĉiu voko enkasigas lokalan estontan; la tipeigita `Client` kaj la tuta meziprocesa tubo restas sen-ksaj. Se kliento ne estas instalita, sendado revenas `ReqError::NoDefaultClient`.

## Konekto-reuzo kaj protokola interkonsento

HTTP/1.1 konektoj estas metataj en `ConnPool` laŭ stacio. Kiam la respondeca korpo estas tute malplenigita kaj `keep-alive` estas valida, la uzo revenas al la puljo per `mark_reusable`; konektoj kiuj estas frue forigitaj, havas protokolan eraron aŭ superis la limigon estas fermitaj rekte. La 1 Hz rekuprado-ŝirpo sur la ekzekutanto puras malvalidajn liberajn konektojn; `Client::idle_conn_cnt()` kaj `idle_site_cnt()` permesas observi la puljan staton.

HTTP/2 konektoj estas konservataj en unukerna mapo laŭ stacio; pluraj petoj sur sama konekto ĉiu tenas memstaran `H2Stream`. Post kiam konekto ricevas `GOAWAY`, transporta fiasko aŭ fermo, la sekvanta serĉo forviŝas ĝin kaj kreas novan laŭ bezono; la mapo havas stacian maksimumon, kaj super ĝi unue forigas neuzeteblajn konektojn.

Ĉe protokola elektado:

- Klara tekstuo kun `H2PriorKnowledge`: rekte disdividas `TcpStream` kaj sendas HTTP/2 antaŭscion.
- Klara tekstuo kun aliaj strategioj: uzas HTTP/1.1.
- TLS: post mansakoj, legas ALPN; se interkonsentita `h2`, disdividas la TLS-fluong kaj eniras HTTP/2, alie uzas HTTP/1.1.

Kiam la URL-gasto estas IPv4- aŭ IPv6-literalo, konektas rekte, sen DNS-demando; aliaj gastoj estas traktataj laŭ RFC 8305 Happy Eyeballs v2: paralela demando de AAAA kaj A, intermiksa ordigo laŭ familio, ĉiu 250 ms komencas la sekvan konekton; la unua sukceso venkas kaj nuligas la restajn. Fiasko aŭ malpleneco de demando de unu familio ne malakcelas la alian.

Redirektoj implicite maksimume 5 saltojn, subtenante 301, 302, 303, 307, 308. Por 303 kaj 301/302, ne-idempotentaj petoj estas konvertitaj al `GET` kaj la peta korpo estas forigita, samtempe forigante la kampaĵojn priskribantajn tiun korpon; 307/308 konservas la metodon kaj reprealeblan petan korpon, se ne reprealebla, la respondo estas revente sen ŝanĝo. Relative `Location` estas kunmetata laŭ RFC 3986; `#fragment`-tipaj fragment-ruĝoj konservas la nunan vojon kaj demandan ĉenon; transfontaj saltoj forigas `authorization`, `cookie`, `proxy-authorization` kaj malnovan `host` kampaĵon. Kiam la salto-kvoto estas uzita, revenas `ReqError::TooManyRedirect`; se `with_max_redirect` estas metita al 0, ne sekvas, kaj rekte revenas `3xx` respondon.

## Modula strukturo

- `src/client.rs`: kliento, konstruilo, petoj kaj respondoj, implicita kliento kaj protokola dissendo.
- `src/mid.rs`: `AsyncFn`-meziprocesoj, `Next`, `pipe`, `Middleware` kaj ripeto, tempo-transiro, ŝova enmetado.
- `src/auth.rs`: URL-analizo kaj 24-bajta enlinia aŭtoritato.
- `src/pool.rs`: libera konektopuljo kontrolata laŭ stacio kaj tuta kvoto, kaj rekuprado-ŝirpoj.
- `src/h1.rs`: HTTP/1.1-mesaĝa skanado, ŝova analizo, blokita dekodado kaj peta kodigo.
- `src/hpack.rs`: RFC 7541 statika tabelo, normita Huffman-kodado- kaj -dekodado kaj 4 KB dinamika tabelo.
- `src/h2.rs`: RFC 9113-kadra kodigo- kaj -dekodado, duplektava trafika kontrolo, flua ŝtatemaj kaj konekta eniro.
- `src/error.rs`: unuigita `ReqError`, dependaj eraroj estas transparente transferataj.
- `tests/client.rs`: HTTP/1.1, HTTP/2, dosiera alsendo, redirektoj, JSON, meziprocesoj, implicita kliento kaj TLS-kaj-ŝprucilo testoj.
- `tests/h2.rs`: HPACK-kodado- kaj -dekodado, kadra ŝtatemaj, trafika kontrolo, nuligo kaj vekado regresiaj testoj.
- `tests/miri_mem.rs`: nuligo, duonpaketa ripeto, cent-flua nuligo, rekuprado al nulo kaj mil-konekta denseca revizio.

## Testoj

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

La simulacia parto de `tests/miri_mem.rs` rulas sub Miri Tree Borrows kaj rigoraj fontaj kontroloj; la vera bukle-tubo parto en Linux kaj macOS establas mil keep-alive konektojn, printas `ktls_cnt`, `user_tls_size`, `rss_delta_kb` kaj `kb_per_conn`, kaj kontrolas ke la priskribilo-kvoto revenas al la komenco. Kiam Linux aktivas `ktls` kaj la nuklo jam elŝutis la `tls`-modulon, `ktls_cnt` devus esti 1000, `user_tls_size` devus esti 0; alie, ĝi reiras al uzanta TLS, kun sub-2 KB por ĉiu konekto.
