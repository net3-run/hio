[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio sin trådlokal HTTP-klient.

Den set URL og tilkoplingspulje, HTTP/1.1-meldingar, HTTP/2-multiplexing, HPACK, DNS, TLS og JSON i same lag, men kvar komponent er uavhengig: kvar tilkopling tilhøyrer berre ein kjerne, tilstanden handterast med `Rc`, `RefCell` og `Cell`, og dei varmpassane er frie for lås og atomare operasjonar.

Øvlegget kan skrive `get`, `post` og `.await` som ein vanleg klient, medan underlaget likevel gjenbrukar enkjerntilkoplingspuljen og multiplexa tilkoplingar; middleware samansettast med Rust 2024 sin `AsyncFn`, heile kjeda monomorfiserast på kompiltid, og det oppstår ingen `Box<dyn ...>`.

## Kjerna eigenskapar

- Enkjerne utan lås: tilkoplingspulje, strømliste og trafikkvindu er modellerte etter trådeigedom og delast ikkje mellom kjernar.
- Tilkoplingsgjenbruk: HTTP/1.1-ledige tilkoplingar hentast attende per stad, `keep-alive`-responsar sendast automatisk tilbake i puljen etter at dei er leste ut; HTTP/2-tilkoplingar er permanente per stad og gjenbrukast.
- Automatisk protokollforhandling: TLS gjer `h2` og `http/1.1` tilgjengelege via `AlpnPolicy`, og etter handsake vel ein multiplexing eller meldingsbasert tilkopling basert på `alpn_protocol`; i klar tekst kan ein bruke HTTP/2-prioritetviss kunnskap direkte.
- Nullkopieringsoversending: `.body_file(file, offset, len)` går gjennom `send_file` på klare eller kjerneavlasta tilkoplingar; på brukarside TLS fell det automatisk attende til kryptert lesing og skriving, og går aldri forbi postbeskyttelse.
- Nullkopieringstak: HTTP/2 sin `chunk_managed` leverer puljerte rammestykke direkte; HTTP/1.1 kopierer éin gong frå lesevinduet i tilkoplinga og gjev vindaet att umiddelbart.
- Monomorfisert middleware: `AsyncFn`, `Next`, `pipe` og `Middleware` dannar eit nullboksingsrøyr; gjentaking, tidsavbrot og autentiseringshovud er alle innligna på kompiltid.
- Streng meldingssverje: stridande `Content-Length`, `Transfer-Encoding` med samtidige `Content-Length`, obs-fold og andre førespurningsforsmuglingsrisikoar blir avviste.
- Valfrå JSON: `sonic-rs` blir berre introdusert når `json`-egenskapen er slått på; standard bygd har ingen JSON-avhengigheit.

## Rask start

Følgjande døme samsvarer med `examples/req_basic.rs`, startar ein keep-alive-tenar på ein deterministisk simuleringsbackend og viser i rekkefølge gjentakingsmiddleware, autentiseringshovud-middleware, trådlokale `get`/`post` og `into_buf`.

```rust
//! HTTP/1.1-demo som køyrast på ein deterministisk simuleringsbackend.
//!
//! Programmet startar først ein in-prosess keep-alive-tenar og kuttar med vilje det første svaret slik at gjentakingsmiddleware har noko å gjere,
//! og sender deretter førespurningar via både den typede klienten og trådlokale hjaltefunksjonar.
//! Røyrar aldri sanne sokkalar, og kan difor fullførast umiddelbart på noka som plattform.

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

/// Maksimalt tal på byte ved éin enkelt lesing på demotenaren.
const READ_CHUNK: usize = 4096;

/// Responslegemet som tenaren returnerer etter at tilkoplinga er i orden.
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

    // Første førespurning treffer ein avkorta respons; gjentakingsmiddleware opnar ein annan tilkopling og klarar det.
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

    // Hovudmiddleware innsprutar eit felt i vanlege førespurningar.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Praktispassen brukar den trådlokale standardklienten.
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

    // Middleware-konstruktøren er berre ein vanleg verdi; denne linja viser berre at ein kan konstruere ein hovudhjelparverdi utan å halde ein klient.
    let _mid = header_mid("x-example", "value");
  });
}

/// Halde med å lese fleire byte inn i `buf`; returnerer `false` ved slutten av inndata.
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

/// Lese eit førespurningshovud og returnere lengda.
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

/// Tenest keep-alive-førespurningar; første respons er med vilje avkorta.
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

## Egenskapssjalter

Ingen valfrå avhengigheit er slått på som standard.

- `json`: Slår på `sonic-rs`-koddekoding og legg til `.json_body()`, `Response::json()` og `DefaultResponse::json()`.
- `tls`: Slår på `hio_tls` og `rustls`, og legg til HTTPS, ALPN-forhandling og `ClientBuilder::with_tls_cfg`.
- `ktls`: På `tls` overlèt ein TLS-postlaget til Linux-kjernen; etter handsake opnar ikkje lengre brukarside TLS-tilstand; om kjernen ikkje har lasta `tls`-modulen, fell det automatisk attende til brukarside TLS.

Slå på i avhengigheitsdelene i `Cargo.toml` etter behov, til dømes JSON og TLS samstundes: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` tek i mot ein drivar, og etter bygging får ein ein kopierbar `Client`. Kopiering aukar berre referansetalet éin gong; alle handtak deler tilkoplingspulje, parser og TLS-konfigurasjon.

Brueleg konfigurasjon:

- `with_timeout(Duration)`: Standardfrist for heile førespurningen; `.timeout()` kan overstyre per førespurning.
- `with_pool_cfg(PoolCfg)`: Grent for ledige tilkoplingar per stad og globalt, samt ledig levetid.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` eller `H2PriorKnowledge`.
- `with_default_header(name, value)`: Innsprutast når førespurninga manglar feltet.
- `with_max_redirect(u32)`: Standard er 5; sett til 0 for ikkje å følgje omdirigeringar.
- `with_resolver(Resolver)`: Býtter den standard DNS-parsersen.
- `with_clock(Rc<dyn Clock>)`: Býtter ura som brukast for ledige tidsstempel; i deterministiske testar gir ein ein simuleringsdrivar.
- `with_tls_cfg(ClientConfig)`: Bruk rustls-konfigurasjonen som kallarparten har bygd; ved bygging vert likevel `alpn_protocols` overskrive og trafikknøkkeluttrekking slått på.
- `with_root_cert(der)`: Legg til eitt DER-trustankor til standardkonfigurasjonen.

Rotsertifikatsettet i standard TLS-konfigurasjonen er tomt; HTTPS må gje eit trustankor eller ei full konfigurasjon eksplisitt, elles vil handsaket misslykkast fordi tenarsertifikatet ikkje kan verifierast.

```rust
// system_root_li() les plattformsertifikatbasen og returnerer ei CertificateDer-liste.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Ein kan òg berre kalle .with_root_cert(der) for å legge til eitt trustankor.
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

`Client` gir `get`, `post`, `put`, `delete`, `head` og `request(method, url)`. Metoda på `RequestBuilder` er alle kjedeformige:

- `header(name, value)`: Legg til felt; namn vert normalisert til små bokstavar.
- `body_buf(impl IoBuf)`: Kopierer det synlege prefikset til minnelag.
- `body_local(LocalBuf)`: Overlever minnelaget direkte utan kopiering.
- `body_file(file, offset, len)`: Bruk ein filintervall som førespurningslegeme.
- `timeout(Duration)`: Overstyr fristen for denne førespurningen.
- `json_body(&T)`: Seriale til eit JSON-legeme og set innhaldsptype.
- `send()`: Sender via standardrøyret.
- `send_with(mid)`: Pakk ein ekstra middleware-lag utanfor `Client::execute`.
- `into_request()`: Parser berre URL-en og returnerer `Request`, nytt for å tilpasse eigne tenarkombinasjonar.

`Response` opnar:

- `status()`: `StatusCode` med `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` og `is_informational()`.
- `header(name)`: Finn første felt etter namn; storleiksufølsom.
- `header_li()`: Returnerer visingar av alle felta i lineær rekkefølge.
- `chunk_managed()`: Returnerer neste `LocalBuf`-stykkje; returnerer `None` ved slutten.
- `into_buf()`: Samsler det attverande responslegemet i eitt `LocalBuf`.
- `json::<T>()`: Dekoder det attverande responslegemet til JSON.

Førespurningslegeme- og statuskodes-typane er høvesvis `Body`, `Method`, `StatusCode` og `HeaderPair`; `Method::custom` validerer tilpassa metodar etter RFC 9110 sin token-syntaks.

## Middleware

Middleware er basert på `AsyncFn`: tenesta er kva som helst `AsyncFn(Request) -> Result<Response>`, middleware er `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` samanreier desse to, og `Middleware` pakkast om det samanhengde resultatet; heile kjeda er fri for dynamisk diskriminering.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware som må lagre konfigurasjon implementerer `Mid`: `run`-metoden tek den indre tenesta som eit generisk parameter, slik at hjelpefunksjonar ikkje treng å nemne ei spesifikk tenestetype; alt heldst heilt monomorfisert.

- `retry_mid(RetryCfg)`: Gjentek berre idempotente metodar; standard er to gjentakingar. `RetryCfg` støttar `with_max_retry`, `with_delay`, `with_backoff` og `with_retry_if`; inngangskriteriane dekkar `UnexpectedEof`, tilkoplingsreset, brotne rør og tidsavbrot. Førespurningar med uliggjande legeme (som oppna filer) blir ikkje gjentekne.
- `timeout_mid(Duration)`: Frist for eitt enkelt forsøk; ved tidsavbrot returnerast `ReqError::Timeout`.
- `header_mid(name, value)`: Innsprutast når feltet manglar.
- `bearer_auth_mid(token)`: Innsprutar `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` koplar opprinnelige `AsyncFn`-middleware; `Middleware::with_mid` koplar `Mid`-konstruktørar; begge kan vekslast i kjedeform.

## Trådlokal standardklient

`install_default_client(client)` installerer ein spesifikk klient på gjeldande tråd; `clear_default_client()` raderar han. Deretter kan ein kalle frie funksjonar direkte utan å eksplisitt halde klienten:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

De frie funksjonane inkluderer `get`, `post`, `put`, `delete`, `head` og `request(method, url)`, og returnerer `DefaultRequestBuilder`; etter sending får ein `DefaultResponse`. Standard-slottet lagrast i `thread_local! { LazyCell<RefCell<Option<...>>> }` og tilsest ikkje medan han er ubrukt.

Denne praktispassen må fjerne den spesifikke drivartypen, og kvart kall boksar derfor ein lokal future; den typede `Client` og heile middleware-røyret heldst nullboksing. Ved sending utan installert klient returnerast `ReqError::NoDefaultClient`.

## Tilkoplingsgjenbruk og protokollforhandling

HTTP/1.1-tilkoplingar plasserast i `ConnPool` per stad. Når responslegemet er heilt leste og `keep-alive` er gyldig, leies leieutleiet i puljen attende med `mark_reusable`; tilkoplingar som blir forkasta tidleg, har protokollfeil eller har tida seg ut, stengjast direkte. Ein 1 Hz-ryddehook på køyren renser utgåande ledige tilkoplingar; `Client::idle_conn_cnt()` og `idle_site_cnt()` gjev observasjon av puljeavvik.

HTTP/2-tilkoplingar lagrast per stad i éin enkjernemapping; fleire førespurningar på same tilkopling held kvar sin eiga `H2Stream`. Etter at tilkoplinga mottar `GOAWAY`, transportfeil eller stengjing, vert ho fjerna ved neste søk og erstatta etter behov; mappinga har ein stadsgrænse, og ved overskriding vert ikkje-tilgjengelege tilkoplingar fjerna først.

Når ein vel protokoll:

- Klar tekst og `H2PriorKnowledge`: Skil `TcpStream` direkte og send HTTP/2-prioritetviss kunnskap.
- Klar tekst og andre politikk: Bruk HTTP/1.1.
- TLS: Etter handsake les ein ALPN; viss `h2` forhandlast fram, skil ein TLS-strøymen og går inn i HTTP/2, elles brukar ein HTTP/1.1.

Når URL-verten er eit IPv4- eller IPv6-literal, tilkoplar ein direkte utan DNS-søk; andre vertar handterast etter RFC 8305 sin Happy Eyeballs v2: parallelle AAAA- og A-søk, kryssa per familje, nytt tilkoplingsforsøk kvart 250. millisekund, fyrste vellykka vinn og andre forsøk blir avbrote. Svikt eller tomme resultat i éin familje held ikkje attende den andre.

Omdirigeringar følgjast som standard opp til 5 hopp, med støtte for 301, 302, 303, 307 og 308. 303 og ikkje-idempotente 301/302-førespurningar vert konverterte til `GET` og førespurningslegemet kastast, medan felta som skildrar legemet vert fjerna; 307/308 bevarer metode og gjenkjørbar førespurningslegeme, og ved uglegjenbruk returneres responsen som han er. Relativt `Location` samsjåast etter RFC 3986; `#fragment`-referansar berre beheldt gjeldande sløyfe og spørringstreng, og kryssande hopp fjernar `authorization`, `cookie`, `proxy-authorization` og gamal `host`. Når hopptala er utgått returnerast `ReqError::TooManyRedirect`; med `with_max_redirect` sett til 0 følgjer ein ikkje, og returnerer direkte `3xx`-responsen.

## Modulstruktur

- `src/client.rs`: Klient, byggjar, førespurningar og responsar, standardklient og protokollfordeling.
- `src/mid.rs`: `AsyncFn`-middleware, `Next`, `pipe`, `Middleware` og gjentaking, tidsavbrot, hovudinnsprutning.
- `src/auth.rs`: URL-parsing og 24 byte inline-authority.
- `src/pool.rs`: Ledig tilkoplingspulje styrt per stad og totalvolum, med ryddehook.
- `src/h1.rs`: HTTP/1.1-meldingsskanning, hovudparsing, stykkjdekoding og førespurningskodring.
- `src/hpack.rs`: RFC 7541 statisk bord, kanonisk Huffman-koddekoding og 4 KB dynamisk bord.
- `src/h2.rs`: RFC 9113-rammekoddekoding, todimensjonal strømkontroll, strømtilstandsautomat og tilkoplingsinngang.
- `src/error.rs`: Samla `ReqError` med gjennomsiktig forwarding av avhengigsfeil.
- `tests/client.rs`: HTTP/1.1, HTTP/2, filopplasting, omdirigering, JSON, middleware, standardklient og TLS ende-til-ende tilfelle.
- `tests/h2.rs`: HPACK-koddekoding, rammetilstandsautomat, strømkontroll, avbrot og våkne regresjonstilfelle.
- `tests/miri_mem.rs`: Avbrot, halvpakkegjentaking, hundre-straumavbrot, rydding-til-null og tusen-tilkoplingstetthetsoversyn.

## Testar

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simuleringsdelen i `tests/miri_mem.rs` køyrast under Miri sin Tree Borrows og streng kildekontroll; sanne løkkeporselenet på Linux og macOS oppretter tusen keep-alive-tilkoplingar, skriver ut `ktls_cnt`, `user_tls_size`, `rss_delta_kb` og `kb_per_conn`, og validerer at skriftemalet går attende til startverdien. Når Linux har `ktls` slått på og kjernen har lasta `tls`-modulen, skal `ktls_cnt` vere 1000 og `user_tls_size` vere 0; elles fell det attende til brukarside TLS, der kvar tilkopling opnar mindre enn 2 KB.
