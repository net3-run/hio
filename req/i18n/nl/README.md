[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-lokale HTTP-client van hio.

Het plaatst URL's en verbindingpools, HTTP/1.1-berichten, HTTP/2-multiplexing, HPACK, DNS, TLS en JSON op hetzelfde niveau, maar elk onderdeel is van de andere onafhankelijk: elke verbinding hoort bij één core, de staat wordt beheerd door `Rc`, `RefCell` en `Cell`, en op de hot path zijn er geen sloten of atomaire operaties.

Op hoger niveau kun je `get`, `post` en `.await` schrijven zoals bij gangbare clients; onderliggend worden nog steeds enkelkernverbindingpools en gemultiplexte verbindingen hergebruikt; middleware wordt gecombineerd met `AsyncFn` uit Rust 2024, de hele keten is op compileertijd gemonomorpiseerd en er ontstaat geen `Box<dyn ...>`.

## Kernkenmerken

- Enkelkern zonder sloten: verbindingpool, stroomtabellen en datavloei-vensters worden allemaal gemodelleerd op draadeigenheid en niet over cores gedeeld.
- Verbindinghergebruik: HTTP/1.1-verbindingen in standby worden per station hergebruikt; na het leeglezen van een `keep-alive`-antwoord gaan ze automatisch terug in de pool; HTTP/2-verbindingen blijven per station aanwezig en worden hergebruikt.
- Automatische protocolonderhandeling: TLS biedt per `AlpnPolicy` `h2` en `http/1.1` aan; na de handshak wordt op basis van `alpn_protocol` gekozen tussen multiplexing of berichtverbindingen; in de plaintextmodus kan HTTP/2 prior knowledge rechtstreeks worden toegepast.
- Zero-copy upload: `.body_file(file, offset, len)` gebruikt `send_file` op plaintext- of kernel-offload-verbindingen; bij user-space TLS wordt automatisch terugggevallen op versleutelde lees/schrijf, met nooit omzeiling van recordbeveiliging.
- Zero-copy ontvangst: `chunk_managed` van HTTP/2 geeft gepoolde frameblokjes rechtstreeks terug; HTTP/1.1 kopieert één exemplaar uit het leesvenster van de verbinding en geeft het venster direct terug.
- Gemonomorpiseerde middleware: `AsyncFn`, `Next`, `pipe` en `Middleware` vormen een zero-boxing-pijplijn; retries, time-outs en authenticatieheaders worden allemaal op compileertijd inline geplaatst.
- Strikte berichtbeveiliging: contradictoire `Content-Length`-headers, gelijktijdig gebruik van `Transfer-Encoding` en `Content-Length`, obs-fold en andere request-smuggling-risico's worden allemaal afgewezen.
- Optionele JSON: `sonic-rs` wordt alleen geïntroduceerd wanneer de `json`-feature is ingeschakeld; de standaardbuild heeft geen JSON-afhankelijkheid.

## Snelstart

Het onderstaande voorbeeld komt overeen met `examples/req_basic.rs` en start een keep-alive-server op een deterministische gesimuleerde backend; achtereenvolgens worden de retry-middleware, de auth-header-middleware, thread-lokale `get`/`post` en `into_buf` geïllustreerd.

```rust
//! Een HTTP/1.1-demo die draait op een deterministische gesimuleerde backend.
//!
//! Het programma start eerst in het proces een keep-alive-server en knipt het eerste antwoord opzettelijk af zodat de retry-middleware iets te doen heeft,
//! en stuurt vervolgens respectievelijk via een getypeerde client en thread-lokale handige functies verzoeken.
//! Er wordt geen enkel echt socket aangetikt, dus de demo draait op elk platform onmiddellijk tot het einde.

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

/// Het maximale aantal bytes dat de demo-server per leesoperatie leest.
const READ_CHUNK: usize = 4096;

/// Het antwoordlichaam dat de server na een normale verbinding teruggeeft.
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

    // Het eerste verzoek stuitt op een afgeknipt antwoord; de retry-middleware opent een nieuwe verbinding en slaagt.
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

    // De header-middleware injecteert een veld in een gewoon verzoek.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Het handige pad gebruikt de thread-lokale standaardclient.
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

    // De middleware-constructor is gewoon een waarde; deze regel demonstreert alleen dat je een helperwaarde voor headers kunt construeren zonder een client aan te houden.
    let _mid = header_mid("x-example", "value");
  });
}

/// Lees verder en schrijf extra bytes naar `buf`; geeft `false` terug bij einde van invoer.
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

/// Lees een verzoekheader in en geef de lengte terug.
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

/// Diens keep-alive-verzoeken af; het eerste antwoord is opzettelijk afgeknipt.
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

## Featurevlaggen

Standaard is geen enkele optionele afhankelijkheid ingeschakeld.

- `json`: schakelt codering/decodering met `sonic-rs` in en voegt `.json_body()`, `Response::json()` en `DefaultResponse::json()` toe.
- `tls`: schakelt `hio_tls` en `rustls` in, voegt HTTPS, ALPN-onderhandeling en `ClientBuilder::with_tls_cfg` toe.
- `ktls`: bouwt op `tls` voort en geeft de TLS-recordlaag aan de Linux-kernel; na de handshak gebruiken verbindingen geen user-space-TLS-staat meer; als de kernel de `tls`-module niet heeft geladen, wordt automatisch terugggevallen op user-space.

Schakel in de afhankelijkheid in `Cargo.toml` naar behoefte in, bijvoorbeeld JSON en TLS tegelijk: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` accepteert een driver en levert na bouwen een klonbare `Client`; klonen verhoogt alleen de referentietelling en alle handvatten delen de verbindingpool, de resolver en de TLS-configuratie.

Veelgebruikte configuratie:

- `with_timeout(Duration)`: de standaardtermijn voor het hele verzoek; `.timeout()` kan dit per verzoek overschrijven.
- `with_pool_cfg(PoolCfg)`: het aantal verbindingen in standby per station en globaal, plus de standby-tijd.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` of `H2PriorKnowledge`.
- `with_default_header(name, value)`: wordt ingezet als het verzoek dit veld mist.
- `with_max_redirect(u32)`: standaard 5; op 0 ingesteld worden redirects niet gevolgd.
- `with_resolver(Resolver)`: vervangt de standaard DNS-resolver.
- `with_clock(Rc<dyn Clock>)`: vervangt de klok voor standby-tijdstempels; in deterministische tests wordt een gesimuleerde driver doorgerekend.
- `with_tls_cfg(ClientConfig)`: gebruikt de rustls-configuratie die de aanroeper heeft gebouwd; bij het bouwen worden `alpn_protocols` nog steeds overschreven en wordt key-extractie voor datavloei geactiveerd.
- `with_root_cert(der)`: voegt een DER-trouwanker toe aan de standaardconfiguratie.

In de standaard TLS-configuratie is de set van wortelcertificaten leeg; bij HTTPS moet een trouwanker of volledige configuratie expliciet worden aangeboden, anders faalt de handshak omdat het servercertificaat niet geverifieerd kan worden.

```rust
// system_root_li() leest het platformcertificaatarchief en geeft een lijst CertificateDer terug.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Je kunt ook alleen .with_root_cert(der) aanroepen om een enkel trouwanker toe te voegen.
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

`Client` biedt `get`, `post`, `put`, `delete`, `head` en `request(method, url)`; de methoden van `RequestBuilder` zijn allemaal kettingbaar:

- `header(name, value)`: voegt een veld toe; de naam wordt doorlopend naar kleine letters omgezet.
- `body_buf(impl IoBuf)`: kopieert het zichtbare voorschot als geheugenlichaam.
- `body_local(LocalBuf)`: overdraagt het geheugenlichaam direct, zonder kopiëren.
- `body_file(file, offset, len)`: gebruikt een bestandsinterval als verzoeklichaam.
- `timeout(Duration)`: overschrijft de termijn voor dit verzoek.
- `json_body(&T)`: serialiseert naar een JSON-lichaam en stelt het content-type in.
- `send()`: verzendt via de standaardpijplijn.
- `send_with(mid)`: wrapt een extra middleware-laag rond `Client::execute`.
- `into_request()`: parseert alleen de URL en geeft een `Request` terug, handig voor eigen servicesamenstellingen.

`Response` exposeert:

- `status()`: `StatusCode`, met `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` en `is_informational()`.
- `header(name)`: zoekt het eerste veld per naam, onafhankelijk van hoofd- en kleine letters.
- `header_li()`: geeft alle veldweergaven terug in draadvolgorde.
- `chunk_managed()`: geeft het volgende `LocalBuf`-fragment terug; bij het einde `None`.
- `into_buf()`: bundelt het restant van het antwoordlichaam in één `LocalBuf`.
- `json::<T>()`: decodeert het restant van het antwoordlichaam als JSON.

De types voor verzoeklichaam en statuscode zijn respectievelijk `Body`, `Method`, `StatusCode` en `HeaderPair`; `Method::custom` valideert aangepaste methoden volgens de token-syntaxis van RFC 9110.

## Middleware

Middleware is gebaseerd op `AsyncFn`: een service is een willekeurige `AsyncFn(Request) -> Result<Response>`, een middleware is `AsyncFn(Request, Next<&S>) -> Result<Response>`; `pipe` combineert de twee, `Middleware` verpakt het gecombineerde resultaat verder; de hele keten heeft geen dynamische dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware die configuratie moet opslaan, implementeert `Mid`: de `run`-methode gebruikt de interne service als generische parameter, zodat helperfuncties geen concrete servicetype hoeven te noemen en volledig gemonomorpiseerd blijven.

- `retry_mid(RetryCfg)`: probeert alleen idempotente methoden opnieuw; standaard twee herhaalingen. `RetryCfg` ondersteunt `with_max_retry`, `with_delay`, `with_backoff` en `with_retry_if`; de ingebouwde criteria dekken `UnexpectedEof`, verbinding gereset, gebroken pipe en time-out. Verzoeken met een niet-herhaalbaar antwoordlichaam (zoals een open bestand) worden niet opnieuw geprobeerd.
- `timeout_mid(Duration)`: de termijn per poging; bij time-out wordt `ReqError::Timeout` teruggegeven.
- `header_mid(name, value)`: injecteert het veld als het ontbreekt.
- `bearer_auth_mid(token)`: injecteert `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` sluit een ruwe `AsyncFn`-middleware aan; `Middleware::with_mid` sluit een `Mid`-constructor aan; beide kunnen om de beurt in ketting worden gecombineerd.

## Thread-lokale standaardclient

`install_default_client(client)` installeert een concrete client in de huidige draad; `clear_default_client()` verwijdert die. Vervolgens kun je vrijstaande functies rechtstreeks aanroepen zonder expliciet een client aan te houden:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

De vrijstaande functies omvatten `get`, `post`, `put`, `delete`, `head` en `request(method, url)` en retourneren een `DefaultRequestBuilder`; na verzending krijg je een `DefaultResponse`. Het standaardvak wordt opgeslagen in `thread_local! { LazyCell<RefCell<Option<...>>> }` en wordt alleen toegewezen bij gebruik.

Dit handige pad vereist typeverwijdering van de concrete driver, dus er wordt per aanroep een lokale future ingebakt; de getypeerde `Client` en de hele middlewarepijplijn blijven zero-boxing. Als er geen client geïnstalleerd is, geeft verzending `ReqError::NoDefaultClient` terug.

## Verbindinghergebruik en protocolonderhandeling

HTTP/1.1-verbindingen worden per station in de `ConnPool` opgeslagen. Als het antwoordlichaam volledig is leeggeleegd en `keep-alive` van kracht is, gaat de lease via `mark_reusable` terug in de pool; verbindingen die voortijdig zijn verwerpen, een protocolfout bevatten of zijn verlopen, worden direct gesloten. Een 1 Hz-ophaloghaak op de executor ruimt verouderde verbindingen in standby op; met `Client::idle_conn_cnt()` en `idle_site_cnt()` kun je de pooltoestand observeren.

HTTP/2-verbindingen worden per station in een enkelkernmapping opgeslagen; meerdere verzoeken op dezelfde verbinding hebben elk een onafhankelijke `H2Stream`. Na ontvangst van `GOAWAY`, een transportfout of sluiting wordt de verbinding bij de volgende opvraag verwijderd en zo nodig op nieuw; de mapping heeft een stationlimiet en bij overschrijding worden eerst onbruikbare verbindingen uitgesloten.

Bij het kiezen van het protocol:

- Plaintext met `H2PriorKnowledge`: de `TcpStream` rechtstreeks splitsen en HTTP/2 prior knowledge zenden.
- Plaintext met een ander beleid: HTTP/1.1 gebruiken.
- TLS: na de handshak de ALPN lezen; als `h2` is onderhandeld, de TLS-stroom splitsen en overgaan op HTTP/2, anders HTTP/1.1 gebruiken.

Als de URL-host een IPv4- of IPv6-literal is, wordt rechtstreeks verbonden zonder DNS-opvraag; andere hosts worden behandeld met Happy Eyeballs v2 conform RFC 8305: gelijktijdige AAAA- en A-opvragen, per familie geïnterleave gesorteerd, elke 250 ms een nieuwe poging; de eerste geslaagde wint en de overige pogingen worden geannuleerd. Een mislukte of lege opvraag van één familie houdt de andere niet op.

Redirects worden standaard maximaal 5 hopen gevolgd, met ondersteuning voor 301, 302, 303, 307 en 308. Niet-idempotente verzoeken bij 303 en 301/302 worden naar `GET` omgezet en het verzoeklichaam wordt verworpen, inclusief de velden die dat lichaam beschrijven; 307/308 behoudt de methode en een herhaalbaar verzoeklichaam; als het niet herhaald kan worden, wordt het antwoord zo teruggestuurd. Relatieve `Location`-waarden worden gecombineerd conform RFC 3986; `#fragment`-verwijzingen alleen behouden de huidige pad en query; bij een overbrugging over oorsprong worden `authorization`, `cookie`, `proxy-authorization` en het oude `host`-veld verwijderd. Bij opgebruikte hoppen wordt `ReqError::TooManyRedirect` teruggegeven; `with_max_redirect` op 0 ingesteld houdt redirectvolging uit en geeft rechtstreeks een `3xx`-antwoord.

## Modulestructuur

- `src/client.rs`: client, builder, verzoeken en antwoorden, standaardclient en protocoldispatch.
- `src/mid.rs`: `AsyncFn`-middleware, `Next`, `pipe`, `Middleware` en retry, time-out en headerinjectie.
- `src/auth.rs`: URL-parsing en inline authority van 24 bytes.
- `src/pool.rs`: verbindingenpool in standby met per-station- en totaalbeheer plus ophaloghaak.
- `src/h1.rs`: HTTP/1.1-berichtskenning, headerparsing, chunk-ontcoding en verzoekencodering.
- `src/hpack.rs`: RFC 7541 statische tabel, canonieke Huffman-codering/-decodering en 4 KB dynamische tabel.
- `src/h2.rs`: RFC 9113 frame-codering/-decodering, bidirectionele datavloeibeheersing, stroomstatusautomaten en verbindingsingang.
- `src/error.rs`: uniforme `ReqError` met transparante doorsturing van afhankelijkheidsfouten.
- `tests/client.rs`: HTTP/1.1, HTTP/2, bestandsupload, redirect, JSON, middleware, standaardclient en TLS eind-naar-eind-testen.
- `tests/h2.rs`: HPACK-codering/-decodering, frame-statusautomaten, datavloeibeheersing, annulering en wake-up regressionstests.
- `tests/miri_mem.rs`: annulering, halfpakket-retry, honderd stroomannuleringen, recycling naar nul en dichtheidaudit bij duizend verbindingen.

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Het gesimuleerde gedeelte van `tests/miri_mem.rs` draait onder Miri met Tree Borrows en strikte broncontrole; het echte loopback-gedeelte legt op Linux en macOS duizend keep-alive-verbindingen aan, print `ktls_cnt`, `user_tls_size`, `rss_delta_kb` en `kb_per_conn` en controleert of het aantal descriptors terug is naar het startpunt. Wanneer op Linux `ktls` is ingeschakeld en de kernel de `tls`-module heeft geladen, moet `ktls_cnt` 1000 zijn en `user_tls_size` 0; anders wordt terugggevallen op user-space TLS, met per verbinding minder dan 2 KB inname.
