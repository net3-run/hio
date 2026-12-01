[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Vláknový lokálny HTTP klient pre hio.

Zosobuje URL spolu s poolom pripojení, HTTP/1.1 správami, HTTP/2 multiplexovaním, HPACK, DNS, TLS a JSON na rovnakej vrstve, no každá zložka zostáva nezávislá: každé pripojenie patrí len jednému jadru, stav sa riadi cez `Rc`, `RefCell` a `Cell`, horúca cesta neobsahuje žiadne zámky ani atómové operácie.

Horná vrstva umožňuje písať `get`, `post` a `.await` ako u bežných klientov, zatiaľ čo spodná vrstva opäť využíva jednotlačkové pooly pripojení a multiplexované pripojenia; middleware sa skladá pomocou `AsyncFn` z Rust 2024, celý reťazec sa monomorfizuje v čase kompilácie a nevytvorí žiadny `Box<dyn ...>`.

## Kľúčové vlastnosti

- Jednotlačkové a bez zámkov: pool pripojení, tabuľka prúdov a okná prenosu sú modelované podľa vlastníctva vlákna, nie sa zdieľajú medzi jadrami.
- Opätovné použitie pripojení: voľné HTTP/1.1 pripojenia sa zbierajú podľa stanice; po vysnívaní odpovede s `keep-alive` sa automaticky vrátia do poolu. HTTP/2 pripojenia zostávajú trvalo priradené stanici a opakovaně sa používajú.
- Automatické vyjednávanie protokolu: TLS podľa `AlpnPolicy` ponúka `h2` aj `http/1.1`, po handshake sa podľa `alpn_protocol` vyberie multiplexované alebo správové pripojenie; v plainmode je priamo použiteľné HTTP/2 predznanie.
- Upload bez kopírovanie: `.body_file(file, offset, len)` na plain alebo odľahčenom jadrovoom pripojení prechádza cez `send_file`; na userspace TLS sa automaticky prepne na šifrované čítanie a zapisovanie, nikdy neobíja ochranu záznamov.
- Prijímanie bez kopírovanie: `chunk_managed` pre HTTP/2 vracia priamo poolované frame bloky; HTTP/1.1 skopíruje kópiu z okna pripojenia a ihneď ho vráti.
- Monomorfizované middleware: `AsyncFn`, `Next`, `pipe` a `Middleware` tvoria pipeline bez boxovania; retry, timeout a auth hlavičky sa inlinujú v čase kompilácie.
- Prísna ochrana správ: konflikt medzi `Content-Length` a `Transfer-Encoding`, ich súbežné vyskytovanie, obs-fold a iné riziká request smuggling sa odmietnu.
- Voliteľné JSON: `sonic-rs` sa zahrnie iba pri zapnutom feature `json`, výchozí build nemá žiadnu JSON závislosť.

## Rýchly začiatok

Nasledujúci príklad zodpovedá `examples/req_basic.rs`, spúšťa keep-alive server na deterministickom simulačnom backende a postupne ukáže retry middleware, auth hlavičkové middleware, vláknový lokálny `get`/`post` a `into_buf`.

```rust
//! HTTP/1.1 demo bežiace na deterministickom simulačnom backende.
//!
//! Program najprv spustí in-proces keep-alive server, zámerné skracuje prvú odpoveď, aby malo retry middleware čo robiť,
//! potom odosiela požiadavky cez typovaný klient aj vláknové lokálne convenience funkcie.
//! Po celý čas neinteraguje s reálnymi socketmi, takže sa dá okamžite spustiť na ľubovoľnej platforme.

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

/// Maximálny počet bajtov, ktoré demo server prečíta pri jednom čítaní.
const READ_CHUNK: usize = 4096;

/// Telo odpovede, ktoré server vráti po úspešnom pripojení.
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

    // Prvá požiadavka narazí na skrátenú odpoveď, retry middleware otvorí nové pripojenie a úspešne dokončí.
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

    // Hlavičkové middleware vloží do bežnej požiadavky jedno pole.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Convenience cesta používa vláknový lokálny výchozí klient.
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

    // Middleware konštruktor je bežná hodnota; tento riadok len ilustruje, že sa dá vytvoriť hlavičkové auxiliary value bez držania klienta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Pokračuje v čítaní ďalších bajtov do `buf`, pri konci vstupu vráti `false`.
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

/// Prečíta jednu požiadavkovú hlavičku a vráti jej dĺžku.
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

/// Slúži keep-alive požiadavkám; prvá odpoveď je zámerné skrátená.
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

## Feature prepínače

Výchozit sa neaktivujú žiadne voliteľné závislosti.

- `json`: zapne `sonic-rs` kódovanie a dekódovanie, pridá `.json_body()`, `Response::json()` a `DefaultResponse::json()`.
- `tls`: zapne `hio_tls` a `rustls`, pridá HTTPS, ALPN vyjednávanie a `ClientBuilder::with_tls_cfg`.
- `ktls`: nad `tls` odovzdáva TLS záznamovú vrstvu Linuxovému jadru, po handshake pripojenie už neobsahuje userspace TLS stav; ak kernel nemá načítaný modul `tls`, automaticky sa prepne na userspace.

V `Cargo.toml` sa závislosti zapínajú podľa potreby, napr. súčasné zapnutie JSON a TLS: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` prijíma driver, po build sa získa klonovateľný `Client`. Klonovanie zvýši iba referenčný počet o jedna, všetky handles zdieľajú pool pripojení, parser a TLS konfiguráciu.

Bežné konfigurácie:

- `with_timeout(Duration)`: výchozí limit celého requestu, `.timeout()` ho môže prepísať per request.
- `with_pool_cfg(PoolCfg)`: limit voľných pripojení per stanica a globálne, doba voľného života.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` alebo `H2PriorKnowledge`.
- `with_default_header(name, value)`: vloží sa, ak požiadavka nemá toto pole.
- `with_max_redirect(u32)`: výchozit 5; nastavením 0 sa sledovanie presmerovaní vypne.
- `with_resolver(Resolver)`: nahradí výchozí DNS resolver.
- `with_clock(Rc<dyn Clock>)`: nahradí hodiny používané pre voľné timestampy, v deterministickom teste sa podá simulačný driver.
- `with_tls_cfg(ClientConfig)`: použije rustls konfiguráciu postavenú volateľom; pri build sa stále prepíše `alpn_protocols` a zapne extrakciu prenosových kľúčov.
- `with_root_cert(der)`: pridá do výchozej konfigurácie jeden DER dôveryhodný kotva.

Výchozí TLS konfigurácia má prázdnu sadu koreňových certifikátov, pre HTTPS je potrebné explicitne poskytnúť dôveryhodnú kotvu alebo kompletnú konfiguráciu, inak handshake zlyhá pre nemožnosť overiť certifikát servera.

```rust
// `system_root_li()` prečíta platformný certifikátový úložiská a vráti zoznam `CertificateDer`.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Môže sa volať aj samostatné `.with_root_cert(der)` na prídanie jednej dôveryhodnej kotvy.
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

`Client` ponúka `get`, `post`, `put`, `delete`, `head` a `request(method, url)`. Metódy `RequestBuilder` sú reťazové:

- `header(name, value)`: pridá pole, menovo sa normalizuje na malé písmená.
- `body_buf(impl IoBuf)`: skopíruje viditeľnú predponu do pamäťového tela.
- `body_local(LocalBuf)`: prehodí pamäťové telo priamo bez kopírovanie.
- `body_file(file, offset, len)`: použije súborový interval ako telo požiadavky.
- `timeout(Duration)`: prepíše limit tohto konkrétneho requestu.
- `json_body(&T)`: serializuje do JSON tela a nastaví content type.
- `send()`: odosielame cez výchozí pipeline.
- `send_with(mid)`: obalí `Client::execute` ešte jednou vrstvou middleware.
- `into_request()`: len parsi URL a vráti `Request`, vhodné pre vlastné service kompozície.

`Response` expozuje:

- `status()`: `StatusCode` s `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` a `is_informational()`.
- `header(name)`: nájde prvé pole podľa mena, nekazí rozlišovanie veľkosti a malej písmena.
- `header_li()`: vráti všetky polia v linkovej poradí.
- `chunk_managed()`: vráti ďalší `LocalBuf` chunk, na konci vráti `None`.
- `into_buf()`: zozbierá zvyšné telo odpovede do jedného `LocalBuf`.
- `json::<T>()`: dekóduje zvyšné telo odpovede do JSON.

Typy pre požiadavkové telo a status kód sú `Body`, `Method`, `StatusCode` a `HeaderPair`; `Method::custom` overí vlastné metódy podľa token syntaxe RFC 9110.

## Middleware

Middleware sú postavené na `AsyncFn`: service je ľubovoľný `AsyncFn(Request) -> Result<Response>`, middleware je `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ich skombinuje, `Middleware` ďalej zabali výsledok kompozície, celý reťazec nemá žiadny dynamický dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware, ktoré musia ukladať konfiguráciu, sa implementujú cez `Mid`: ich `run` metóda berie interný service ako generický parameter, takže aux funkcia nemusí menovať konkrétny typ service a stále je plne monomorfizovaná.

- `retry_mid(RetryCfg)`: retry iba idempotentné metódy; výchozit dva retry. `RetryCfg` podporuje `with_max_retry`, `with_delay`, `with_backoff` a `with_retry_if`, builtin rozhodovanie pokrýva `UnexpectedEof`, reset pripojenia, EPIPE a timeout. Request s nereplayovateľným telom (napr. otvorený súbor) sa neresy.
- `timeout_mid(Duration)`: limit pre jeden pokus, po prekročení vráti `ReqError::Timeout`.
- `header_mid(name, value)`: vloží sa, ak požiadavka nemá toto pole.
- `bearer_auth_mid(token)`: vloží `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` pripojí raw `AsyncFn` middleware, `Middleware::with_mid` pripojí `Mid` konštruktor, dajú sa striedavo reťazovo kombinovať.

## Vláknový lokálny výchozí klient

`install_default_client(client)` nainštaluje konkrétny klient do aktuálneho vlákna, `clear_default_client()` ho odstráni. Následne sa dajú volať free funkcie bez explicitného držania klienta:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free funkcie zahŕňajú `get`, `post`, `put`, `delete`, `head` a `request(method, url)`, vracajú `DefaultRequestBuilder`, po odoslaní dostanete `DefaultResponse`. Výchozí slot sa uchováva cez `thread_local! { LazyCell<RefCell<Option<...>>> }`, keď sa nepoužíva, nepriradí sa.

Táto convenience cesta musí smažať konkrétny typ drivera, preto sa pri každom volaní zaobalí jeden lokálny future; typizovaný `Client` a celý middleware pipeline zostávajú bez boxovania. Bez nainštalovaného klienta odoslanie vráti `ReqError::NoDefaultClient`.

## Opätovné použitie pripojení a vyjednávanie protokolu

HTTP/1.1 pripojenia sa podľa stanice ukladajú do `ConnPool`. Keď sa telo odpovede úplne vysní a `keep-alive` platí, lease sa vráti do poolu cez `mark_reusable`; vopred zahodené, protocol error alebo timeout pripojenia sa hneď zavre. 1 Hz reclamation hook na executorovi upratuje expirované voľné pripojenia, `Client::idle_conn_cnt()` a `idle_site_cnt()` umožňujú sledovať stav poolu.

HTTP/2 pripojenia sa podľa stanice ukladajú v jednotlačkovom mappingu, viacero requestov na tom istom pripojení má každý nezávislý `H2Stream`. Po prijatí `GOAWAY`, transport fail alebo zavretí sa pri ďalšej lookupe odstráni a vytvorí nové podľa potreby; mapping má limit staníc, prekročením sa najprv vyberú nedostupné pripojenia.

Pri výbere protokolu:

- Plain + `H2PriorKnowledge`: priamo sa rozdelí `TcpStream`, odosle sa HTTP/2 predznanie.
- Plain + iná policy: použije sa HTTP/1.1.
- TLS: po handshake sa prečíta ALPN; ak sa vyjedná `h2`, rozdelí sa TLS stream do HTTP/2, inak sa použije HTTP/1.1.

Ak je URL host IPv4 alebo IPv6 literal, pripojenie sa vykoná priamo bez DNS dotazu; ostatné hosty sa spracujú podľa RFC 8305 Happy Eyeballs v2: paralelný dotaz AAAA a A, prekrížené zoradenie podľa famílie, každých 250 ms sa spustí ďalšie pripojenie, prvý úspech vyhrá a zruší zvyšné pokusy. Zlyhanie alebo prázdna odpoveď jednej famílie nebrzdí druhú.

Presmerovanie výchozitne sleduje najviac 5 skokov, podporuje 301, 302, 303, 307, 308. Pri 303 a 301/302 sa neidempotentné requesty zmenia na `GET` a telo požiadavky sa zahodí, súčasne sa odstránia polia opisujúce toto telo; 307/308 zachová metódu a replayovateľné telo, keď sa nedá replayovať, vráti odpoveď nezmienenú. Relatívny `Location` sa merge podľa RFC 3986, len fragment referencie ako `#fragment` zachovávajú aktuálny path a query string, cross-origin skok odstráni polia `authorization`, `cookie`, `proxy-authorization` a staré `host`. Po vyčerpaní skokov vráti `ReqError::TooManyRedirect`; nastavením `with_max_redirect` na 0 sa presmerovanie nesleduje, vráti sa priamo `3xx` odpoveď.

## Štruktúra modulov

- `src/client.rs`: klient, builder, request a response, výchozí klient a protokolové dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` a retry, timeout, hlavičkové inject.
- `src/auth.rs`: URL parsing a 24-bajtový inline authority.
- `src/pool.rs`: voľný pool pripojení s kontrolou per stanica a celkovým limitom a reclamation hook.
- `src/h1.rs`: scan HTTP/1.1 správ, parsing hlavičiek, chunked dekodovanie a kódovanie requestov.
- `src/hpack.rs`: RFC 7541 statická tabuľka, štandardné Huffman kódovanie/dekódovanie a 4 KB dynamická tabuľka.
- `src/h2.rs`: RFC 9113 frame kódovanie/dekódovanie, obojsmerné prenosové riadenie, stream stavový automat a entry point pripojenia.
- `src/error.rs`: jednotný `ReqError`, transparentné forwardovanie závislých chýb.
- `tests/client.rs`: HTTP/1.1, HTTP/2, súborové upload, presmerovanie, JSON, middleware, výchozí klient a TLS end-to-end testy.
- `tests/h2.rs`: HPACK kódovanie/dekódovanie, frame stavový automat, prenosové riadenie, cancel a wake regression testy.
- `tests/miri_mem.rs`: cancel, half-packet retry, stotisíc stream cancel, reclamation na nulu a audit tisíc pripojení hustoty.

## Testy

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simulačná časť `tests/miri_mem.rs` beží pod Miri Tree Borrows a striktným origin checkom; reálna loopback časť na Linux a macOS vytvorí tisíc keep-alive pripojení, vytlačí `ktls_cnt`, `user_tls_size`, `rss_delta_kb` a `kb_per_conn` a overí, že počet deskriptorov sa vráti na východiskovú hodnotu. Na Linuxe s povoleným `ktls` a načítaným modulom `tls` v kerneli má byť `ktls_cnt` 1000 a `user_tls_size` 0; inak sa prepne na userspace TLS, kde obsadenie per pripojenie zostane pod 2 KB.
