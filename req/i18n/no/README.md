[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio sin trådslokale HTTP-klient.

Den plasserer URL, tilkoblingspulje, HTTP/1.1-meldinger, HTTP/2-multiplexing, HPACK, DNS, TLS og JSON i samme lag, men hver komponent er uavhengig av de øvrige: hver tilkobling tilhører bare én kjerne, tilstanden administreres med `Rc`, `RefCell` og `Cell`, og den varme stien inneholder ingen lås eller atomare operasjoner.

Øvre lag kan skrive `get`, `post` og `.await` som for vanlige klienter, mens bunnlaget fortsatt gjenbruker enkeltkjernetilkoblingspuljen og multiplexed tilkoblinger; mellomvare samles med Rust 2024 sin `AsyncFn`, hele kjeden monomorfiseres ved kompilerings tid, og det genereres ingen `Box<dyn ...>`.

## Kjernetrekk

- Enkelkjernelåsfris: tilkoblingspulje, strømmetabell og trafikkvindu modelleres etter trådeieskap og deles ikke over kjerner.
- Tilkoblingsgjenbruk: HTTP/1.1 ledige tilkoblinger gjenvinnes per sted; når en `keep-alive`-respons er helt tømmt, returneres tilkoblingen automatisk til puljen; HTTP/2-tilkoblinger holdes vedlikeholdt per sted og gjenbrukes.
- Automatisk protokollforhandling: TLS tilbyr `h2` og `http/1.1` i henhold til `AlpnPolicy`; etter håndtrykk velges multiplexing eller meldingstilkobling basert på `alpn_protocol`; i klartekst kan HTTP/2 for-kunnskap brukes direkte.
- Nullkopiering ved opplasting: `.body_file(file, offset, len)` bruker `send_file` på klartekst- eller kjerneavlastede tilkoblinger; med TLS i brukertilstand tilbakes automatisk til kryptert lese/skrive, og rekningsbeskyttelsen omgås aldri.
- Nullkopiering ved mottak: HTTP/2 sin `chunk_managed` returnerer puljerte rammestykker direkte; HTTP/1.1 kopierer én gang fra tilkoblingslesesvindu og leverer vinduet tilbake umiddelbart.
- Monomorfisert mellomvare: `AsyncFn`, `Next`, `pipe` og `Middleware` danner en boksingsfri kanal; nyprøving, tidsfrister og autentiseringsheaders blir alle inlinet ved kompilerings tid.
- Streng meldingsbeskyttelse: konflikt mellom `Content-Length`, samtilstedeværelse av `Transfer-Encoding` og `Content-Length`, obs-fold og andre risikoer for forespørselslurking blir alle avvist.
- Valgfri JSON: `sonic-rs` introduseres bare når `json`-funksjonen er aktivert; standardbygget inneholder ingen JSON-avhengighet.

## Hurtig start

Følgende eksempel samsvarer med `examples/req_basic.rs`, starter en keep-alive-server på en deterministisk simuleringsbakk og demonstrerer trinnvis nyprøving mellomvare, autentiseringsheader-mellomvare, trådslokal `get`/`post` og `into_buf`.

```rust
//! HTTP/1.1-demo som kjøres på en deterministisk simuleringsbakk.
//!
//! Programmet starter først en keep-alive-server i prosessen, kutter det første svaret bevisst for å gi nyprøving mellomvare noe å gjøre,
//! deretter sender forespørsler via både typet klient og trådslokale hjelpefunksjoner.
//! Berører aldri ekte sokler, derfor fullføres på hvilket som helst platform øyeblikkelig.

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

/// Maks antall bytes tjeneren leser per gang.
const READ_CHUNK: usize = 4096;

/// Responskroppen tjeneren returnerer ved korrekt tilkobling.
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

    // Den første forespørselen møter et kutt svar; nyprøving mellomvaren åpner en ny tilkobling og lykkes.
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

    // Header-mellomvaren injiserer et felt i vanlige forespørsler.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Hjelpeveien bruker den trådslokale standardklienten.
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

    // Mellomvare-konstruktøren er bare en vanlig verdi; denne linjen demonstrerer at en headerhjelpverdi kan bygges uten å holde en klient.
    let _mid = header_mid("x-example", "value");
  });
}

/// Fortsett å lese flere bytes til `buf`, returner `false` ved inngangsslutt.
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

/// Les en forespørselshode og returner dens lengde.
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

/// Tjen keep-alive-forespørsler; det første svaret er bevisst kuttet.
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

## Feature-brytere

Standard: ingen valgfrie avhengigheter aktiveres.

- `json`: aktiverer `sonic-rs` koding/avkoding, legger til `.json_body()`, `Response::json()` og `DefaultResponse::json()`.
- `tls`: aktiverer `hio_tls` og `rustls`, legger til HTTPS, ALPN-forhandling og `ClientBuilder::with_tls_cfg`.
- `ktls`: bygger TLS-reknelaget over `tls` til Linux-kjernen; etter håndtrykk opptar ikke tilkoblingen brukertilstand TLS-tilstand; hvis kjernen ikke har lastet `tls`-modulen, tilbakes automatisk til brukertilstand.

Slå på i avhengighetene i `Cargo.toml` etter behov, f.eks. aktivere både JSON og TLS: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` mottar en driver; etter bygging fås en klonbar `Client`. Kloning øker bare referanse tellingen med én; alle handler deler tilkoblingspulje, parser og TLS-konfigurasjon.

Vanlige konfigurasjoner:

- `with_timeout(Duration)`: standard frist for hele forespørselen; `.timeout()` kan overridden per forespørsel.
- `with_pool_cfg(PoolCfg)`: maks ledige tilkoblinger per sted og globalt, levetid for ledige tilkoblinger.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` eller `H2PriorKnowledge`.
- `with_default_header(name, value)`: injiseres når forespørselen mangler feltet.
- `with_max_redirect(u32)`: standard 5; satt til 0 følger ikke omdirigeringer.
- `with_resolver(Resolver)`: erstatter standard DNS-parser.
- `with_clock(Rc<dyn Clock>)`: erstatter klokka som brukes for ledige tidsstempler; i deterministiske tester injiseres en simuleringsdriver.
- `with_tls_cfg(ClientConfig)`: bruker rustls-konfigurasjonen bygget av kalleren; ved bygging overridden `alpn_protocols` og aktivert uttak av trafikknøtt.
- `with_root_cert(der)`: legger til et DER-tillitsankor i standardkonfigurasjonen.

Standard TLS-konfigurasjon har tomt rotsertifikatsett; HTTPS krever eksplisitt tillitsankor eller fullstendig konfigurasjon, ellers vil håndtrykket feile pga manglende servercertifikatvalidering.

```rust
// system_root_li() leser platformsertifikatlageret, returnerer CertificateDer-liste.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Kan også bare kalle .with_root_cert(der) for å legge til ett tillitsankor.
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

`Client` tilbyr `get`, `post`, `put`, `delete`, `head` og `request(method, url)`. Metoder på `RequestBuilder` er alle kjedebare:

- `header(name, value)`: legger til felt, navn normaliseres til små bokstaver.
- `body_buf(impl IoBuf)`: kopierer synlig prefiks til minnekropp.
- `body_local(LocalBuf)`: overleverer minnekropp direkte, uten kopiering.
- `body_file(file, offset, len)`: bruker filintervall som forespørselskropp.
- `timeout(Duration)`: overridden frist for denne forespørselen.
- `json_body(&T)`: serieliserer til JSON-kropp og setter innehaldstype.
- `send()`: sender via standardkanal.
- `send_with(mid)`: legger en ytterligere mellomvare utenfor `Client::execute`.
- `into_request()`: parser bare URL og returnerer `Request`, nyttig for egen tjenestesammensetning.

`Response` eksponerer:

- `status()`: `StatusCode` med `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` og `is_informational()`.
- `header(name)`: finner det første feltet etter navn, uavhengig av store/små.
- `header_li()`: returnerer alle felter i wire-ordning som visningsvinner.
- `chunk_managed()`: returnerer neste `LocalBuf`-stykke, `None` ved slutt.
- `into_buf()`: samler gjenværende responskropp i ett `LocalBuf`.
- `json::<T>()`: avkoder gjenværende responskropp som JSON.

Forespørselskropp og statuskodetype er henholdsvis `Body`, `Method`, `StatusCode` og `HeaderPair`; `Method::custom` validerer egendefinerte metoder etter RFC 9110 token-syntaks.

## Mellomvare

Mellomvare baserer seg på `AsyncFn`: tjeneste er vilkårlig `AsyncFn(Request) -> Result<Response>`, mellomvare er `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombinerer de to, `Middleware` pakker videre kombinasjonsresultatet; hele kjeden inneholder ingen dynamisk distribusjon.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Mellomvare som trenger å lagre konfigurasjon bruker `Mid`: dens `run`-metode tar intern tjeneste som generisk parameter, slik at hjelpefunksjoner ikke trenger å navngi spesifikke tjenestetyper, fortsatt fullstendig monomorf.

- `retry_mid(RetryCfg)`: nyprøver bare idempotente metoder; standard nyprøver to ganger. `RetryCfg` støtter `with_max_retry`, `with_delay`, `with_backoff` og `with_retry_if`; innebygd vurdering dekker `UnexpectedEof`, tilkoblingsreset, brudd på rør og timeout. Forespørsler med ikke-gjenopptakelig responskropp (åpne filer osv.) nyprøves ikke.
- `timeout_mid(Duration)`: frist per enkelt forsøk; timeout returnerer `ReqError::Timeout`.
- `header_mid(name, value)`: injiseres når feltet mangler.
- `bearer_auth_mid(token)`: injiserer `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` kobler til rå `AsyncFn`-mellomvare, `Middleware::with_mid` kobler til `Mid`-konstruktør; de to kan kombineres kjedebutte vekselsvis.

## Trådslokal standardklient

`install_default_client(client)` installerer en konkret klient til gjeldende tråd, `clear_default_client()` fjerner den. Deretter kan frie funksjoner kales direkte uten å holde klienten eksplisitt:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Frie funksjoner inkluderer `get`, `post`, `put`, `delete`, `head` og `request(method, url)`, returnerer `DefaultRequestBuilder`, og etter sending fås `DefaultResponse`. Standardplassen lagres med `thread_local! { LazyCell<RefCell<Option<...>>> }`, uten allokering når den ikke brukes.

Denne hjelpeveien krever at den konkrete drivertypen er utmatt; derfor pakkes et lokal fremtid i boks ved hvert kall; den typede `Client` og hele mellomvarekanalen forblir boksingsfri. Ved sending uten installert klient returneres `ReqError::NoDefaultClient`.

## Tilkoblingsgjenbruk og protokollforhandling

HTTP/1.1-tilkoblinger plasseres i `ConnPool` per sted. Når responskroppen er helt tømt og `keep-alive` er gyldig, leies tilbake til puljen med `mark_reusable`; tilkoblinger som kastes tidlig, har protokollfeil eller timeout stenges direkte. Et 1 Hz-gjenvinningshuk på eksekveren renser utgåtte ledige tilkoblinger; `Client::idle_conn_cnt()`, `idle_site_cnt()` kan observere puljetilstand.

HTTP/2-tilkoblinger lagres per sted i en enkeltkjernemapping; flere forespørsler på samme tilkobling har hver sin uavhengige `H2Stream`. Etter at tilkoblingen mottar `GOAWAY`, transportfeil eller stenging, fjernes den ved neste oppslag og ny opprettes ved behov; mappingen har en stedsbegrensning, ved overskridelse elimineres ubrukelige tilkoblinger først.

Ved protokollvalg:

- Klartekst med `H2PriorKnowledge`: deler direkte `TcpStream`, sender HTTP/2 for-kunnskap.
- Klartekst med andre strategier: bruker HTTP/1.1.
- TLS: leser ALPN etter håndtrykk; forhandles `h2` ut deles TLS-strømmen og HTTP/2 brukes, ellers HTTP/1.1.

Når URL-verten er et IPv4- eller IPv6-literal koples direkte uten DNS-oppslag; andre vertene behandles med RFC 8305 Happy Eyeballs v2: parallelle AAAA- og A-oppslag, familievekslingsortering, nytt tilkoblingsforsøk hver 250. millisekund, første suksess vinner og resten avbruttes. En familiens oppslagssvikt eller tomme resultater holder ikke opp den andre familien.

Omdirigeringer følger standard maks 5 hopp, støtter 301, 302, 303, 307, 308. 303 og 301/302 for ikke-idempotente forespørsler konverteres til `GET` og forespørselskroppen kastes, samtidig som feltene som beskriver kroppen slettes; 307/308 bevarer metode og gjenopptakelig kropp, og ved ikke-gjenopptakelig returneres responsen uendret. Relative `Location` samles etter RFC 3986, `#fragment`-referanser bevarer gjeldende sti og spørringsstreng; tverrgående hopp sletter `authorization`, `cookie`, `proxy-authorization` og gammelt `host`-felt. Ved uttømte hopp returneres `ReqError::TooManyRedirect`; med `with_max_redirect` satt til 0 følger ikke, og `3xx`-responsen returneres direkte.

## Modulstruktur

- `src/client.rs`: klient, bygger, forespørsel og respons, standardklient og protokollfordeling.
- `src/mid.rs`: `AsyncFn`-mellomvare, `Next`, `pipe`, `Middleware` og nyprøving, timeout, header-injeksjon.
- `src/auth.rs`: URL-parsing og 24-bytes inline authority.
- `src/pool.rs`: ledig tilkoblingspulje med steds- og totalkontroll og gjenvinningshuk.
- `src/h1.rs`: HTTP/1.1 meldingsskanning, header-parsing, stykkevis dekoding og forespørselkode.
- `src/hpack.rs`: RFC 7541 statisk tabell, normert Huffman koding/avkoding og 4 KB dynamisk tabell.
- `src/h2.rs`: RFC 9113 rammekode/avkode, bidireksjonell trafikk kontroll, strømstatismaskin og tilkoblingsinngang.
- `src/error.rs`: samlet `ReqError`, avhengighetsfeil videresendes gjennomsiktig.
- `tests/client.rs`: HTTP/1.1, HTTP/2, filopplastning, omdirigering, JSON, mellomvare, standardklient og TLS ende-til-ende tilfeller.
- `tests/h2.rs`: HPACK koding/avkoding, rammestatsmaskin, trafikk kontroll, avbrytelse og vekking regresjonstilfeller.
- `tests/miri_mem.rs`: avbrytelse, halv pakke nyprøving, hundredstrømmer avbrytelse, gjenvinn til null og tusen tilkoblings tetthets revisjon.

## Tester

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simuleringsdelen i `tests/miri_mem.rs` kjøres under Miri sine Tree Borrows og streng kildeinspeksjon; den ekte loopback-delen etablerer tusen keep-alive-tilkoblinger på Linux og macOS, skriver ut `ktls_cnt`, `user_tls_size`, `rss_delta_kb` og `kb_per_conn`, og validerer at deskriptorantallet returnerer til startpunktet. På Linux med `ktls` aktivert og `tls`-modulen lastet i kjernen, bør `ktls_cnt` være 1000 og `user_tls_size` være 0; ellers tilbakes til brukertilstand TLS, med mindre enn 2 KB per tilkobling.
