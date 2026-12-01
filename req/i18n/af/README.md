[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio se draad-lokale HTTP-kliënt.

Dit plaas URL's en verbindingspoele, HTTP/1.1-boodskappe, HTTP/2-multipleksing, HPACK, DNS, TLS en JSON op dieselfde vlak, maar elke komponent is onafhanklik: elke verbinding behoort aan een kern, en staat word bestuur deur `Rc`, `RefCell` en `Cell`; die warmbaan bevat geen sluite of atomêre operasies nie.

Op die boonse vlak kan jy `get`, `post` en `.await` skryf soos by gewone kliënte; onderaan word die enkele-kern-verbindingspoel en gemultiplekseerde verbindings steeds hergebruik; middleware word saamgevoeg met Rust 2024 se `AsyncFn`, en die hele ketting word op kompiltydstip monomorfiseer sonder om `Box<dyn ...>` te genereer.

## Kernkenmerke

- Enkel-kern sonder sluite: verbindingspoel, stroomtabelle en stroombeheervensters word volgens draadeienaarskap gemodelleer en word nie oor kerne gedeel nie.
- Verbindingshergebruik: HTTP/1.1-vrye verbindings word per webwerf herwin; na `keep-alive`-respons geleedheid word hulle outomaties terug na die poel gestuur; HTTP/2-verbindings bly permanent per webwerf en word hergebruik.
- Outomatiese protokolonderhandelings: TLS verskaf `h2` en `http/1.1` volgens `AlpnPolicy`; na die handdruk word of multipleksing of boodskapverbinding gekies volgens `alpn_protocol`; in-the-clear kan HTTP/2-voorafkennis direk gebruik word.
- Nul-kopie-oplaai: `.body_file(file, offset, len)` gebruik `send_file` op in-the-clear of kern-ontlaaide verbindings; op gebruikersruimte-TLS word outomaties teruggevra na versleutelde lees/skryf, en reeksbeskerming word nooit omseil nie.
- Nul-kopie-ontvanger: HTTP/2 se `chunk_managed` retourneer direk gepoolde raamblokke; HTTP/1.1 kopieer een keer uit die verbinding-leesvenster en gee die venster onmiddellik terug.
- Monomorfiseerde middleware: `AsyncFn`, `Next`, `pipe` en `Middleware` vorm 'n nul-box-pyp; herpoging, oorloop en outentisering-koppe word almal op kompiltydstip ingebou.
- Streng boodskapbeskerming: konflikte in `Content-Length`, gelyktydige `Transfer-Encoding` en `Content-Length`, obs-fold en ander versoek-smokkeler-risiko's word geweier.
- Opsionele JSON: `sonic-rs` word slegs ingevat wanneer die `json`-eieenskap geaktiveer is; die standaardopbou het geen JSON-afhanklikhede nie.

## Vinnige begin

Die volgende voorbeeld, soos in `examples/req_basic.rs`, begin 'n keep-alive-dienaar op 'n deterministiese gesimuleerde agterkant en wys herpoging-middleware, outentisering-kop-middleware, draad-lokale `get`/`post` en `into_buf` in volgorde.

```rust
//! 'n HTTP/1.1-demonstrasie wat op 'n deterministiese gesimuleerde agterkant loop.
//!
//! Die program begin eers 'n keep-alive-dienaar binne die proses en snip die eerste respons opdoelmatig af sodat die herpoging-middleware werk het,
//! en stuur dan versoeke onderskeidelik deur die getipeerde kliënt en die draad-lokale gemakfunksies.
//! Werklikke sokkels word nie aangeraak nie, dus kan dit op enige platform onmiddellik voltooi word.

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

/// Maksimale aantal byte wat die demo-dienaar in 'n enkele lees kan.
const READ_CHUNK: usize = 4096;

/// Die responslyf wat die dienaar na 'n geslaagde verbinding terugkeer.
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

    // Die eerste versoek loop in 'n afgesnyde respons; die herpoging-middleware open 'n nuwe verbinding en slaag.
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

    // Die kop-middleware spuit 'n veld in 'n gewone versoek in.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Die gemakpad gebruik die draad-lokale verstek-kliënt.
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

    // Middleware-konstruktors is net gewone waardes; hierdie lyn wys slegs dat kop-hulpswaardes geskep kan word sonder 'n kliënt te hou.
    let _mid = header_mid("x-example", "value");
  });
}

/// Gaan voort om meer byte na `buf` te skryf; retourneer `false` by einde van invoer.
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

/// Lees 'n versoekkop en retourneer sy lengte.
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

/// Bedien keep-alive-versoeke; die eerste respons word opdoelmatig afgesny.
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

## Eieenskap-kommutators

Geen opsionele afhanklikhede is nie standaard geaktiveer nie.

- `json`: aktiveer `sonic-rs` kodeer/ontkodeer, voeg `.json_body()`, `Response::json()` en `DefaultResponse::json()` by.
- `tls`: aktiveer `hio_tls` en `rustls`, voeg HTTPS, ALPN-onderhandelings en `ClientBuilder::with_tls_cfg` by.
- `ktls`: bou op `tls` om die TLS-reeksvlak aan die Linux-kern oor te dra; na die handdruk beslaan die verbinding geen gebruikersruimte-TLS-staat nie; as die kern die `tls`-modul nie gelaai het nie, word outomaties na gebruikersruimte teruggeval.

Aktiveer in `Cargo.toml` se afhanklikhede na versoek, byvoorbeeld JSON en TLS gelyktydig: `features = ["json", "tls"]`.

## Kliënt

`ClientBuilder::new(driver)` neem 'n drywer aan; na opbou word 'n kloonbare `Client` verkry. Klonering verhoog slegs die verwysingsgetellike een keer, en alle handvatsels deel die verbindingspoel, ontleder en TLS-konfigurasie.

Gewone konfigurasie:

- `with_timeout(Duration)`: die verstektermyn vir 'n volledige versoek; `.timeout()` kan per versoek oorreg word.
- `with_pool_cfg(PoolCfg)`: per-webwerf en globale vry-verbindingslimite en vry-bestaanstyd.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` of `H2PriorKnowledge`.
- `with_default_header(name, value)`: spuit in as die versoek die veld ontbreek.
- `with_max_redirect(u32)`: verstek 5; as op 0 gestel, word nie aan herstuurings gevolg nie.
- `with_resolver(Resolver)`: vervang die verstek-DNS-ontleder.
- `with_clock(Rc<dyn Clock>)`: vervang die klok wat vir vry-tydstempels gebruik word; in deterministiese toetse word 'n gesimuleerde drywer oorgegee.
- `with_tls_cfg(ClientConfig)`: gebruik die roeper se rustls-konfigurasie; tydens opbou word `alpn_protocols` steeds oorreg en stroom-sleutel-ekstraksie geaktiveer.
- `with_root_cert(der)`: voeg 'n DER-vertrouingsanker by die verstek-konfigurasie.

Die verstek-TLS-konfigurasie se wortelsertifikat-versameling is leeg; HTTPS moet eksplisiet 'n vertrouingsanker of volledige konfigurasie verskaf, anders sal die handdruk misluk weens gebrek aan bediener-sertifikatverifikasie.

```rust
// system_root_li() lees die platform-sertifikatbliebuis en retourneer 'n CertificateDer-lys.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Daar kan ook slegs .with_root_cert(der) aangeroep word om 'n enkele vertrouingsanker by te voeg.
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

`Client` verskaf `get`, `post`, `put`, `delete`, `head` en `request(method, url)`. `RequestBuilder` se metodes is almal ketting:

- `header(name, value)`: voeg 'n veld by; die naam word na kleinletters omgeskryf.
- `body_buf(impl IoBuf)`: kopieer die sigbare vooraf as geheue-liggaam.
- `body_local(LocalBuf)`: oorhandig die geheue-liggaam direk sonder verdere kopie.
- `body_file(file, offset, len)`: gebruik 'n lêer-intervalliggaam as versoekliggaam.
- `timeout(Duration)`: oorreg die versoek se termyn.
- `json_body(&T)`: kodeer na 'n JSON-liggaam en stel die inhoudtipe.
- `send()`: stuur deur die verstek-pyp.
- `send_with(mid)`: pak 'n verdere middleware-laag om `Client::execute`.
- `into_request()`: ontleed slegs die URL en retourneer 'n `Request`, gebruik vir aangepasde dienarsamestelling.

`Response` bloot:

- `status()`: `StatusCode`, met `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` en `is_informational()`.
- `header(name)`: soek die eerste veld volgens naam, hoof-/kleinletter-insensitief.
- `header_li()`: retourneer alle veld-aansigte in lynvolgorde.
- `chunk_managed()`: retourneer die volgende `LocalBuf`-stuk; `None` by einde.
- `into_buf()`: versamel die res van die responslyf in 'n `LocalBuf`.
- `json::<T>()`: onkodeer die res van die responslyf as JSON.

Versoekliggaam- en statuskode-tipes is onderskeidelik `Body`, `Method`, `StatusCode` en `HeaderPair`; `Method::custom` valideer aangepaste metodes volgens RFC 9110 se token-sintaks.

## Middleware

Middleware is gebaseer op `AsyncFn`: die diens is enige `AsyncFn(Request) -> Result<Response>`, middleware is `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombineer die twee, `Middleware` pak die kombinasie-uitslag verder, en die hele ketting het geen dinamiese verspreiding nie.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware wat konfigurasie moet stoor, implementeer `Mid`: sy `run`-metode neem die interne diens as 'n generiese parameter, sodat hulpsfunksies die spesifieke dienstipe nie benoem hoef nie, en tog volledig monomorfiseer bly.

- `retry_mid(RetryCfg)`: herpog slegs idempotente metodes; verstek twee keer. `RetryCfg` ondersteun `with_max_retry`, `with_delay`, `with_backoff` en `with_retry_if`; ingeboude bepalings dek `UnexpectedEof`, verbinding-hersatting, verbrote pype en oorloop. Versoeke met nie-her-speelbare liggame (soos oop lêers) word nie herpog nie.
- `timeout_mid(Duration)`: termyn vir 'n enkele poging; oorloop retourneer `ReqError::Timeout`.
- `header_mid(name, value)`: spuit in as die veld ontbreek.
- `bearer_auth_mid(token)`: spuit `authorization: Bearer <token>` in.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` sluit 'n ruwe `AsyncFn`-middleware aan; `Middleware::with_mid` sluit 'n `Mid`-konstruktor aan; die twee kan omganglik ketting word.

## Draad-lokale verstek-kliënt

`install_default_client(client)` installeer 'n spesifieke kliënt op die huidige draad; `clear_default_client()` maak dit skoon. Daarna kan vrye funksies direk aangeroep word sonder om 'n kliënt eksplisiet te hou:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Vrye funksies sluit in `get`, `post`, `put`, `delete`, `head` en `request(method, url)`, wat `DefaultRequestBuilder` retourneer; na stuur word `DefaultResponse` verkry. Die verstek-slot word met `thread_local! { LazyCell<RefCell<Option<...>>> }` gestoor en word nie toegewys as nie in gebruik nie.

Hierdie gemakpad moet die spesifieke drywertype wysmaak, dus word 'n plaaslike future per roeping ingebak; die getipeerde `Client` en die hele middleware-pyp bly nul-box. As geen kliënt geïnstalleer is nie, retourneer stuur `ReqError::NoDefaultClient`.

## Verbindingshergebruik en protokolonderhandelings

HTTP/1.1-verbindings word per webwerf in `ConnPool` geplaas. As die responslyf volledig geledig is en `keep-alive` geldig is, word die leasa met `mark_reusable` na die poel teruggegee; vroeë verwerping, protokolfoute of oorloop-verbindings word direk gesluit. Die 1 Hz herwin-ankerpunt op die uitvoerder skoon ou vrye verbindings op; `Client::idle_conn_cnt()` en `idle_site_cnt()` stel die poel-staat te beskou.

HTTP/2-verbindings word per webwerf in 'n enkele-kern-kaart gestoor; versoeke op dieselfde verbinding hou elk 'n onafhanklike `H2Stream`. Nadat die verbinding `GOAWAY` ontvang, 'n oordragfout gehad of gesluit het, word dit by die volgende opsoek verwyder en na versoek nuut geskep; die kaart het 'n webwerflimiet, en as dit oorskry word, word onbeskikbare verbindings eerste uitgeskakel.

Protokolkeuse:

- In-the-clear met `H2PriorKnowledge`: breek `TcpStream` direk op en stuur HTTP/2-voorafkennis.
- In-the-clear met ander beleid: gebruik HTTP/1.1.
- TLS: na die handdruk word ALPN gelees; as `h2` onderhandel is, word die TLS-stroom opgebreek na HTTP/2, anders word HTTP/1.1 gebruik.

As die URL-houer 'n IPv4- of IPv6-letterlik is, word direk verbind sonder DNS-opvrag; ander houers word per RFC 8305 se Happy Eyeballs v2 behandel: AAAA en A-opvragte word parallel gedoen, per familie omganglik gesorteer, elke 250 ms word die volgende verbinding gepog; die eerste sukses wen en die res word gekanselleer. 'n Mislukte of leë familiereeks hou die ander nie op nie.

Herstuurings word verstek tot 5 hoppe gevolg, met ondersteuning vir 301, 302, 303, 307 en 308. 303 en 301/302 se nie-idempotente versoeke word na `GET` omgeskakel en die versoekliggaam word verwerp, saam met die veld wat daardie liggaam beskryf; 307/308 behou die metode en her-speelbare liggaam, en as nie-her-speelbaar word die respons ongewysig teruggegee. Relatiewe `Location` word per RFC 3986 saamgesmelt; `#fragment`-slegs-fragmentverwysings behou die huidige pad en soekreeks; kruis-bron-opspronge verwyder `authorization`, `cookie`, `proxy-authorization` en ou `host`-velder. As die hoppe op is, retourneer `ReqError::TooManyRedirect`; as `with_max_redirect` op 0 gestel word, word nie gevolg nie en die `3xx`-respons word direk teruggegee.

## Modulusstruktuur

- `src/client.rs`: kliënt, bouwer, versoek en respons, verstek-kliënt en protokolverdeling.
- `src/mid.rs`: `AsyncFn`-middleware, `Next`, `pipe`, `Middleware` en herpoging, oorloop, kop-inspuiting.
- `src/auth.rs`: URL-ontleed en 24-byte-inlyn outoriteit.
- `src/pool.rs`: per-webwerf en totaal-beheerde vry-verbindingspoel en herwin-ankerpunte.
- `src/h1.rs`: HTTP/1.1-boodskap-skandeer, kop-ontleed, stuk-ontkodering en versoek-kodeer.
- `src/hpack.rs`: RFC 7541 statiese tabel, standaard Huffman kodeer/ontkodeer en 4 KB dinamiese tabel.
- `src/h2.rs`: RFC 9113 raam kodeer/ontkodeer, tweerigtinge stroombeheer, stroom-staatmasien en verbinding-ingang.
- `src/error.rs`: verenigde `ReqError`; afhanklikheidsfoute word deurskikkend vervoer.
- `tests/client.rs`: HTTP/1.1, HTTP/2, lêeroplaai, herstuurings, JSON, middleware, verstek-kliënt en TLS-end-na-end-gevalle.
- `tests/h2.rs`: HPACK kodeer/ontkodeer, raam-staatmasien, stroombeheer, kansellasie en wakker-regressiegevalle.
- `tests/miri_mem.rs`: kansellasie, halfpak-herpoging, honderd-stroom-kansellasie, herwin-na-nul en duisend-verbinding-digtheidaudit.

## Toetse

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` se gesimuleerde deel word onder Miri se Tree Borrows en streng oorsprongkontroles uitgevoer; die werklike lusbaandeel bou duisend keep-alive-verbindings op Linux en macOS op, druk `ktls_cnt`, `user_tls_size`, `rss_delta_kb` en `kb_per_conn` uit, en kontroleer dat die beskriveraantekenaal terug na die begin is. Op Linux met `ktls` geaktiveer en die kern het `tls`-modul gelaai, moet `ktls_cnt` 1000 wees en `user_tls_size` 0; anders word teruggeval na gebruikersruimte-TLS, per-verbinding beslag minder as 2 KB.
