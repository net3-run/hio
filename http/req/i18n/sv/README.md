[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hios trådspecifika HTTP-klient.

Den sätter URL:er och anslutningspoolar, HTTP/1.1-meddelanden, HTTP/2-multiplexering, HPACK, DNS, TLS och JSON i samma lager, men varje komponent är oberoende: varje anslutning tillhör endast en kärna, tillstånd hanteras av `Rc`, `RefCell` och `Cell`, och den heta sökvägen saknar lås och atomära operationer.

Övre lager kan skriva `get`, `post` och `.await` på samma sätt som vanliga klienter, medan grunden fortfarande återanvänder enskärna anslutningspoolar och multiplexerade anslutningar; mellanskikt kombineras med Rust 2024s `AsyncFn`, och hela kedjan monomorfiseras vid kompileringstid utan att generera `Box<dyn ...>`.

## Huvudkaraktäristiska

- Enskärnig och låsfri: anslutningspool, strömtabeller och flödesfönster modelleras efter trådäganderätt och delas inte mellan kärnor.
- Anslutningsåteranvändning: HTTP/1.1-inaktiva anslutningar återvinns per site; när ett `keep-alive`-svar är dränerat återgår det automatiskt till poolen; HTTP/2-anslutningar hålls permanenta per site och återanvänds.
- Automatisk protokollförhandling: TLS erbjuder `h2` och `http/1.1` enligt `AlpnPolicy`; efter handskakning väljs multiplexering eller meddelandebaserad anslutning utifrån `alpn_protocol`; i klartext kan HTTP/2-prior knowledge användas direkt.
- Nollkopieringsuppladdning: `.body_file(file, offset, len)` använder `send_file` på anslutningar i klartext eller med kärnaoffload; med användarstatus-TLS återgår automatiskt till krypterad läsning/skrivning och kringgår aldrig skyddet av TLS-postar.
- Nollkopieringsmottagning: HTTP/2s `chunk_managed` returnerar poolade ramblock direkt; HTTP/1.1 kopierar en del från anslutningens läsfönster och återger fönstret omedelbart.
- Monomorfiserade mellanskikt: `AsyncFn`, `Next`, `pipe` och `Middleware` utgör en paketeringsfri pipeline; återsökning, tidsgräns och autentiseringshuvuden inlinas alla vid kompileringstid.
- Strikt meddelandeskydd: konfliktande `Content-Length`, samexisterande `Transfer-Encoding` och `Content-Length`, obs-fold samt andra risker för request smuggling avvisas.
- Valfritt JSON: `sonic-rs`引入 endast när egenskapen `json` är aktiverad; standardbygget har inga JSON-beroenden.

## Snabbstart

Följande exempel motsvarar `examples/req_basic.rs`; den startar en keep-alive-server på en deterministisk simulerad backend och demonstrerar stegvis återförsöksmellanskikt, autentiseringshuvudmellanskikt, trådspecifika `get`/`post` samt `into_buf`.

```rust
//! HTTP/1.1-demonstration som körs på en deterministisk simulerad backend.
//!
//! Programmet startar först en keep-alive-server in-process, avskär med flit det första svaret så att återförsöksmellanskiktet har att göra,
//! och skickar sedan request via respektive typad klient och trådspecifika bekvämhetsfunktioner.
//! Ingen faktisk socket röras under hela körningen, så den kan slutföras omedelbart på vilken plattform som helst.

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

/// Maximalt antal byte som demonstrationsservern läser per läsning.
const READ_CHUNK: usize = 4096;

/// Svarskroppen som servern returnerar när anslutningen fungerar korrekt.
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

    // Första request stöter på ett avskuret svar; återförsöksmellanskiktet öppnar en ny anslutning och lyckas.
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

    // Huvudmellanskiktet injicerar ett fält i en vanlig request.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Bekvämhetsvägen använder den trådspecifika standardklienten.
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

    // Mellanskiktskonstruktorn är bara ett vanligt värde; denna rad visar att man kan konstruera en hjälpsvärde för huvuden utan att hålla en klient.
    let _mid = header_mid("x-example", "value");
  });
}

/// Läser in fler byte till `buf`; returnerar `false` när inmatningen är slut.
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

/// Läser en requesthuvud och returnerar dess längd.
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

/// Hanterar keep-alive-request; det första svaret avskärs med flit.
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

## Egenhetsswitchar

Inga valfria beroenden är aktiverade som standard.

- `json`: aktiverar `sonic-rs`-koder/däkoder, lägger till `.json_body()`, `Response::json()` och `DefaultResponse::json()`.
- `tls`: aktiverar `hio_tls` och `rustls`, lägger till HTTPS, ALPN-förhandling och `ClientBuilder::with_tls_cfg`.
- `ktls`: ovanför `tls` överlåter TLS-postlagret till Linux-kärnan; efter handskakning upptar anslutningen längre inget användarstatus-TLS-tillstånd; om kärnan inte har modulen `tls` inladdad, återgår automatiskt till användarstatus.

Slå på i beroendefältet i `Cargo.toml` efter behov, t.ex. aktivera JSON och TLS samtidigt: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` tar emot en drivrutin; efter bygget fås en klonbar `Client`. En klon ökar bara referensräknaren en gång; alla handtag delar anslutningspool, parser och TLS-konfiguration.

Vanliga konfigurationer:

- `with_timeout(Duration)`: standardtidsgräns för hela request; `.timeout()` kan åsidosätta per request.
- `with_pool_cfg(PoolCfg)`: max antal inaktiva anslutningar per site och globalt, samt inaktiv leverantid.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` eller `H2PriorKnowledge`.
- `with_default_header(name, value)`: injiceras om request saknar fältet.
- `with_max_redirect(u32)`: standard 5; vid 0 följs inga omdirigeringar.
- `with_resolver(Resolver)`: ersätter den standard DNS-resolver.
- `with_clock(Rc<dyn Clock>)`: ersätter klockan som används för inaktiva tidsstämplar; i deterministiska tester skickas en simulerad drivrutin.
- `with_tls_cfg(ClientConfig)`: använder rustls-konfigurationen som anroparen bygger; vid byggtid åsidoskrivs `alpn_protocols` och extraktion av flödesslutar aktiveras.
- `with_root_cert(der)`: lägger till en DER-förtroendeankare i standardkonfigurationen.

Standard TLS-konfigurationens rotcertifikatsamling är tom; för HTTPS måste en förtroendeankare eller komplett konfiguration anges explicit, annars misslyckas handskakningen på grund av att serverns certifikat inte kan verifieras.

```rust
// system_root_li() läser plattformens certifikatbibliotek och returnerar en lista med CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Man kan även bara anropa .with_root_cert(der) för att lägga till en enskild förtroendeankare.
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

`Client` tillhandahåller `get`, `post`, `put`, `delete`, `head` och `request(method, url)`. Metoder i `RequestBuilder` är alla kedjbara:

- `header(name, value)`: lägger till ett fält; namnet normaliseras till versaler.
- `body_buf(impl IoBuf)`: kopierar det synliga prefixet till en minneskropp.
- `body_local(LocalBuf)`: överlåter minneskroppen direkt utan ytterligare kopiering.
- `body_file(file, offset, len)`: använder en filintervall som requestkropp.
- `timeout(Duration)`: åsidosätter tidsgränsen för denna request.
- `json_body(&T)`: serialiserar till JSON-kropp och sätter innehållstypen.
- `send()`: skickar via standardpipen.
- `send_with(mid)`: lager ytterligare ett mellanskikt utanför `Client::execute`.
- `into_request()`: parser endast URL:en och returnerar `Request`, underlättar anpassade tjänstekombinationer.

`Response` exponerar:

- `status()`: `StatusCode` med `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` och `is_informational()`.
- `header(name)`: hittar första fältet efter namn, skiftlägesokänsligt.
- `header_li()`: returnerar vy över alla fält i trådläge.
- `chunk_managed()`: returnerar nästa `LocalBuf`-bit; returnerar `None` vid slut.
- `into_buf()`: samlar den kvarvarande svarskroppen i en `LocalBuf`.
- `json::<T>()`: avkodar den kvarvarande svarskroppen till JSON.

Requestkropp, statuskod och typsorter är `Body`, `Method`, `StatusCode` och `HeaderPair`; `Method::custom` validerar anpassade metoder enligt token-syntaxen i RFC 9110.

## Mellanskikt

Mellanskikt baseras på `AsyncFn`: tjänsten är godtycklig `AsyncFn(Request) -> Result<Response>`, mellanskikt är `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombinerar dem, `Middleware` packar in kombinationen ytterligare; hela kedjan saknar dynamisk dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Mellanskikt som behöver lagra konfiguration implementeras via `Mid`: dess `run`-metod tar den inre tjänsten som generisk parameter, så hjälpfunktioner behöver inte namnge den specifika tjänstetypen och förblir helt monomorfiserade.

- `retry_mid(RetryCfg)`: återförsöker bara idempotenta metoder; standard är två återförsök. `RetryCfg` stödjer `with_max_retry`, `with_delay`, `with_backoff` och `with_retry_if`; inbyggda kriterier täcker `UnexpectedEof`, anslutningstillbakaställning, bruten pipe och tidsgräns. Request med icke-återspeglarbar svarskropp (t.ex. öppnad fil) återförsöks ej.
- `timeout_mid(Duration)`: tidsgräns per enskilt försök; vid tidsgränsoverskridning returneras `ReqError::Timeout`.
- `header_mid(name, value)`: injiceras om fältet saknas.
- `bearer_auth_mid(token)`: injicerar `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ansluter ett rakt `AsyncFn`-mellanskikt, `Middleware::with_mid` ansluter en `Mid`-konstruktorn; de kan växla kedjbart.

## Trådspecifik standardklient

`install_default_client(client)` installerar en specifik klient på den aktuella tråden, `clear_default_client()` tar bort den. Därefter kan fria funktioner anropas direkt utan att explicit hålla en klient:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

De fria funktionerna inkluderar `get`, `post`, `put`, `delete`, `head` och `request(method, url)`; de returnerar `DefaultRequestBuilder` och skickning ger `DefaultResponse`. Standardfältet lagras i `thread_local! { LazyCell<RefCell<Option<...>>> }` och allokera först när det används.

Denna bekvämhetssväg kräver typavlägsnande av den specifika drivrutinens typ, så varje anrop paketerar en lokal future; den typade `Client` och hela mellanskiktspipen förblir paketeringsfria. Vid skick utan installerad klient returneras `ReqError::NoDefaultClient`.

## Anslutningsåteranvändning och protokollförhandling

HTTP/1.1-anslutningar placeras i `ConnPool` per site. När svarskroppen är helt dränerad och `keep-alive` gäller, återvinner licensen till poolen via `mark_reusable`; anslutningar som förslagsvis släpps, har protokollfel eller tidsgräns överskrids stängs direkt. En 1 Hz-återvinningshook på utföraren rensar utgångna inaktiva anslutningar; `Client::idle_conn_cnt()` och `idle_site_cnt()` visar poolstatus.

HTTP/2-anslutningar lagras per site i en enskärnig mappning; flera request på samma anslutning håller varsin egen `H2Stream`. När en anslutning mottar `GOAWAY`, överföringsfel eller stängs, tas den bort vid nästa uppslag och en ny skapas efter behov; mappningen har en sitegräns och ofungerbara anslutningar rensas först när den överskrids.

Vid protokollval:

- Klartext med `H2PriorKnowledge`: splittar `TcpStream` direkt och skickar HTTP/2-prior knowledge.
- Klartext med andra policyer: använder HTTP/1.1.
- TLS: läser ALPN efter handskakning; om `h2` förhandlas fram, splittas TLS-flödet in i HTTP/2, annars används HTTP/1.1.

När URL-värden är ett IPv4- eller IPv6-literal, ansluts direkt utan DNS-query; övriga värden hanteras enligt RFC 8305s Happy Eyeballs v2: parallella AAAA- och A-queries, växelvis ordnade per familj, nästa anslutning initieras var 250:e millisekund; den första som lyckas vinner och de övriga försöken avbryts. En familjens queryfel eller tomt resultat dröjer inte den andra familjen.

Omdirigeringar följs som standard maximalt 5 hoppel; 301, 302, 303, 307 och 308 stödjs. Vid 303 samt 301/302 konverteras icke-idempotenta request till `GET` och requestkroppen kasseras, medan fält som beskriver kroppen tas bort; 307/308 bevarar metoden och återspeglarbar kropp, vid ej återspeglarbar returneras svaret oförändrat. Relativa `Location`-värden sammanfogas enligt RFC 3986; fragmentreferenser som `#fragment` behåller aktuell sökväg och frågesträng, källöverskridande hopp raderar `authorization`, `cookie`, `proxy-authorization` och den tidigare `host`. När max antal hoppel nås returneras `ReqError::TooManyRedirect`; med `with_max_redirect` satt till 0 följs inga omdirigeringar och `3xx`-svaret returneras direkt.

## Modulstruktur

- `src/client.rs`: klient, byggnadskap, request och svar, standardklient och protokollfördelning.
- `src/mid.rs`: `AsyncFn`-mellanskikt, `Next`, `pipe`, `Middleware` samt återförsök, tidsgräns och huvudinjicering.
- `src/auth.rs`: URL-parsning och 24 bytes inline authority.
- `src/pool.rs`: inaktiva anslutningspool styrd per site och totalvolym med återvinningshooks.
- `src/h1.rs`: HTTP/1.1-meddelandesskanning, huvudparsning, delad avkodning och requestkoder.
- `src/hpack.rs`: RFC 7541 statiska tabeller, standardiserad Huffman-kodning/avkodning och 4 KB dynamisk tabell.
- `src/h2.rs`: RFC 9113 ramkodning/avkodning, dubbelriktad flödeskontroll, strömtillståndsmaskin och anslutningsingång.
- `src/error.rs`: enhetlig `ReqError`, beroendefel forwarderas transparent.
- `tests/client.rs`: HTTP/1.1, HTTP/2, filuppladdning, omdirigeringar, JSON, mellanskikt, standardklient och TLS end-to-end-testfall.
- `tests/h2.rs`: HPACK-kodning/avkodning, rammaskin, flödeskontroll, avbrott och väckning – regressionstestfall.
- `tests/miri_mem.rs`: avbrott, delvispaket-återförsök, hundraströms-avbrott, återvinningsnollställning och tusenanslutningstäthetsrevision.

## Test

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Den simulerade delen av `tests/miri_mem.rs` körs under Miris Tree Borrows och strikt provenienskontroll; den faktiska loopback-delen etablerar tusen keep-alive-anslutningar på Linux och macOS, skriver ut `ktls_cnt`, `user_tls_size`, `rss_delta_kb` och `kb_per_conn`, samt verifierar att deskriptorantalet återgår till startvärdet. På Linux med `ktls` aktiverat och kärnan med modulen `tls` inladdad, ska `ktls_cnt` vara 1000 och `user_tls_size` vara 0; annars återgår till användarstatus-TLS med under 2 KB per anslutning.
