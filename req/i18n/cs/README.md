[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-local HTTP klient v hio.

Integruje URL a connection pool, HTTP/1.1 zprávy, HTTP/2 multiplexing, HPACK, DNS, TLS i JSON do jedné vrstvy, přičemž každá součást zůstává nezávislá: každé spojení náleží přesně jednomu jádru, stav se spravuje přes `Rc`, `RefCell`, `Cell` a na horké cestě nejsou žádné závo

Horní vrstva umožňuje psát `get`, `post` i `.await` stejně jako u běžných klientů; spodní vrstva stále využívá jednovýkonové connection pool a multiplexovaná spojení. Middleware se skládá pomocí Rust 2024 `AsyncFn`, celý řetězec je v době kompilace monomorfizován a negeneruje `Box<dyn ...>`.

## Klíčové vlastnosti

- Jednovýkonové a bez závor: connection pool, stream tabulky i okna toku se modelují podle vlastnictví vlákna a nesdílejí se mezi jádry.
- Využívání spojení: volná HTTP/1.1 spojení se per site recyklují; po vyprázdnění `keep-alive` odpovědi se automaticky vrátí do poolu. HTTP/2 spojení zůstávají per site trvale a opakovaně se využívají.
- Automatické vyjednávání protokolu: TLS podle `AlpnPolicy` nabízí `h2` i `http/1.1`; po handshaku se podle `alpn_protocol` vybere multiplexované nebo zprávo-
- Zero-copy upload: `.body_file(file, offset, len)` na plaintext nebo kernel-offloaded spojení využívá `send_file`; na user-space TLS automaticky přepne na šifrovaný vstup/vý
- Zero-copy příjem: HTTP/2 `chunk_managed` přímo vrací poolované frame bloky; HTTP/1.1 z okna pro čtení spojení zkopíruje jednu porci a okno okamžitě v
- Monomorfizované middleware: `AsyncFn`, `Next`, `pipe` a `Middleware` tvoří zero-boxing potrubí; retry, timeout i auth hlavičky se inlineují v době komp
- Přísná ochrana zpráv: rizika request smugglingu, jako konfliktové `Content-Length`, soužití `Transfer-Encoding` a `Content-Length`, obs-fold aj., se veškerá zamítnou.
- Volitelné JSON: `sonic-rs` se tahne pouze při zapnutí feature `json`; výchozí build nemá žádnou JSON závislost.

## Rychlý start

Následující příklad odpovídá `examples/req_basic.rs`; na deterministickém simulovaném backendu spustí keep-alive server a po sobě ukazuje retry middlewar

```rust
//! Ukázka HTTP/1.1 běžící na deterministickém simulovaném backendu.
//!
//! Program nejdřív v procesu spustí keep-alive server a záměrně zkrácí první odpověď, aby měl retry middleware práci,
//! poté odešle požadavky přes typovaného klienta i thread-local utility funkce.
//! Po celý běh se nedotýká skutečných socketů, proto se na jakékoli platformě okamžitě spustí.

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

/// Maximální počet bajtů, které ukázkový server přečte najednou.
const READ_CHUNK: usize = 4096;

/// Tělo odpovědi, kterou server vrátí po správně navázání spojení.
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

    // První požadavek narazí na zkrácenou odpověď; retry middleware otevře nové spojení a dokončí úspěšně.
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

    // Header middleware vloží jedno pole do běžného požadavku.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Utility cesta používá thread-local výchozího klienta.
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

    // Konstruktory middleware jsou jen obyčejné hodnoty; tento řádek jen ukazuje, že lze konstruovat header helper bez držení klienta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Pokračuje v čtení dalších bajtů do `buf`; na konci vstupu vrací `false`.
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

/// Přečte jeden request header a vrátí jeho délku.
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

/// Obsluhuje keep-alive požadavky; první odpověď je záměrně zkrácena.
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

## Přepínače funkcí

Ve výchozím nastavení se žádná volitelná závislost neaktivuje.

- `json`: Aktivuje kódování/dekódování přes `sonic-rs`, přidává `.json_body()`, `Response::json()` a `DefaultResponse::json()`.
- `tls`: Aktivuje `hio_tls` a `rustls`, přidává HTTPS, ALPN vyjednávání a `ClientBuilder::with_tls_cfg`.
- `ktls`: Navrstvené na `tls`, předává vrstvu TLS záznamů Linuxovému jáдру; po handshaku spojení již nezabírá user-space TLS stav; pokud jádro nemá načtený modul `tls`, automaticky se vrátí do user-space.

V závislostech v `Cargo.toml` se otevírají dle potřeby, např. zároveň JSON i TLS: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` přijímá driver; po sestavení vzniká klonovatelný `Client`. Klonování pouze zvýší referenční počet o jedno; všechny handl

Časté konfigurace:

- `with_timeout(Duration)`: Výchozí expirace celého požadavku; `.timeout()` umožňuje přepsat per-request.
- `with_pool_cfg(PoolCfg)`: Limit volných spojení per site i globálně, doba životnosti volných spojení.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` nebo `H2PriorKnowledge`.
- `with_default_header(name, value)`: Vloží se, pokud požadavek toto pole nemá.
- `with_max_redirect(u32)`: Výchozí 5; nastavení na 0 znamená, že se redirecty nesledují.
- `with_resolver(Resolver)`: Nahrazuje výchozí DNS resolver.
- `with_clock(Rc<dyn Clock>)`: Nahrazuje hodinky používané pro volná časová razítka; v deterministických testech se předává simulovaný driver.
- `with_tls_cfg(ClientConfig)`: Používá rustls konfiguraci sestavenou volající stranou; při sestavení se přesto přepíše `alpn_protocols` a zapne extrakce datový
- `with_root_cert(der)`: Přidá jeden DER důvěryhodný kořen do výchozí konfigurace.

Výchozí TLS konfigurace má prázdnou množinu kořenových certifikátů; pro HTTPS je nutné explicitně poskytnout důvěryhodný kořen nebo plnou konfiguraci, jin

```rust
// system_root_li() přečte platformní certifikátové úložiště a vrátí seznam CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Stačí i jen volat .with_root_cert(der) pro přidání jednoho důvěryhodného kořene.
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

`Client` nabízí `get`, `post`, `put`, `delete`, `head` a `request(method, url)`. Metody `RequestBuilder` jsou řetězové:

- `header(name, value)`: Přidá pole; název se uniformně převádí na malá písmena.
- `body_buf(impl IoBuf)`: Zkopíruje viditelný prefix jako paměťové tělo.
- `body_local(LocalBuf)`: Převádí paměťové tělo přímo bez dalšího kopírování.
- `body_file(file, offset, len)`: Používá souborový úsek jako tělo požadavku.
- `timeout(Duration)`: Přepíše expiraci tohoto požadavku.
- `json_body(&T)`: Serializuje do JSON těla a nastaví obsahový typ.
- `send()`: Odešle výchozím potrubím.
- `send_with(mid)`: Obalí další vrstvu middleware kolem `Client::execute`.
- `into_request()`: Pouze zanalyzuje URL a vrátí `Request`, usnadňuje tak vlastní servisní kompozice.

`Response` nabízí:

- `status()`: `StatusCode` s `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` a `is_informational()`.
- `header(name)`: Najde první pole podle názvu, nezávisle na velikosti písmen.
- `header_li()`: Vrátí zobrazení všech polí v wire pořadí.
- `chunk_managed()`: Vrátí další `LocalBuf` fragment; na konci vrací `None`.
- `into_buf()`: Agreguje zbývající tělo odpovědi do jednoho `LocalBuf`.
- `json::<T>()`: Dekóduje zbývající tělo odpovědi jako JSON.

Tělo požadavku a typy stavových kódů jsou `Body`, `Method`, `StatusCode` a `HeaderPair`; `Method::custom` validuje vlastní metody dle token syntaxe RFC 91

## Middleware

Middleware je postaveno na `AsyncFn`: služba je libovolná `AsyncFn(Request) -> Result<Response>`, middleware je `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` sloučí oba, `Middleware` dále obaluje složený výsledek; celý řetězec nepoužívá žádnou dynamickou dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware potřebující uchovat konfiguraci se implementuje přes `Mid`: její metoda `run` bere vnitřní službu jako generic parametr, takže helper funkce ne

- `retry_mid(RetryCfg)`: Opakuje pouze idempotentní metody; výchozí počet opakování je 2. `RetryCfg` podporuje `with_max_retry`, `with_delay`, `with_backo
- `timeout_mid(Duration)`: Expirace jednoho pokusu; při timeoutu vrací `ReqError::Timeout`.
- `header_mid(name, value)`: Vloží se, pokud toto pole chybí.
- `bearer_auth_mid(token)`: Vloží `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` přijímá raw `AsyncFn` middleware, `Middleware::with_mid` přijímá konstruktory `Mid`; oba lze střídavě řetězit.

## Thread-local výchozí klient

`install_default_client(client)` nainstaluje konkrétního klienta do aktuálního vlákna, `clear_default_client()` ho smaže. Následně lze volat free funkc

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free funkce zahrnují `get`, `post`, `put`, `delete`, `head` a `request(method, url)`, vracejí `DefaultRequestBuilder`; po odeslání se získá `DefaultResponse`. Výchozí slot se ukládá v `thread_local! { LazyCell<RefCell<Option<...>>> }` a při neaktivaci se nealokuje.

Tato utility cesta potřebuje smazat konkrétní typ driveru, takže každé volání zabalí jeden lokální future; typovaný `Client` i celé middleware pot

## Využívání spojení a vyjednávání protokolu

HTTP/1.1 spojení se ukládají do `ConnPool` per site. Když je tělo odpovědi zcela vyprázdněno a `keep-alive` je platné, lease se přes `mark_reusab

HTTP/2 spojení se ukládají do single-core mapy per site; více požadavků na stejném spojení drží nezávislé `H2Stream`. Po obdržení `GOAWAY`, tra

Při výběru protokolu:

- Plaintext s `H2PriorKnowledge`: Přímo rozdělit `TcpStream` a odeslat HTTP/2 prior knowledge.
- Plaintext s ostatními politikami: Použít HTTP/1.1.
- TLS: Po handshaku přečíst ALPN; pokud se vyjedná `h2`, rozdělit TLS stream do HTTP/2, jinak použít HTTP/1.1.

Pokud je host v URL IPv4 nebo IPv6 literál, spojí se přímo bez DNS dotazu; ostatní hosty se zpracovávají dle Happy Eyeballs v2 z RFC 8305: paral

Redirecty se výchozí sledují maximálně 5 skoků; podporují se 301, 302, 303, 307, 308. 303 a 301/302 pro neidempotentní požadavky převedou na `G

## Struktura modulů

- `src/client.rs`: Klient, builder, požadavky a odpovědi, výchozí klient a protokolová dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` a retry, timeout, header injection.
- `src/auth.rs`: Parsování URL a 24-bytové inline authority.
- `src/pool.rs`: Pool volných spojí omezený per site i celkovým množstvím a reclamation hooky.
- `src/h1.rs`: Skenování HTTP/1.1 zpráv, parsování hlaviček, chunked dekódování a kódování požadavků.
- `src/hpack.rs`: Statická tabulka RFC 7541, normální Huffman kódování/dekódování a 4 KB dynamická tabulka.
- `src/h2.rs`: Kódování/dekódování frame dle RFC 9113, obousměrné řízení toku, stromový automat a vstupní bod spojení.
- `src/error.rs`: Uniﬁkovaný `ReqError`, chyby závislostí se transparentně forwardují.
- `tests/client.rs`: End-to-end testy HTTP/1.1, HTTP/2, upload souborů, redirecty, JSON, middleware, výchozí klient a TLS.
- `tests/h2.rs`: Regresní testy HPACK kódování/dekódování, frame automat, řízení toku, zrušení a wake.
- `tests/miri_mem.rs`: Zrušení, retry při polovině paketu, zrušení 100 streamů, resetování poolu a audit hustoty 1000 spojení.

## Testy

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simulovaná část `tests/miri_mem.rs` se spustí pod Miri s Tree Borrows a přísným source checkem; reálná loopback část vytvoří na Linuxu i macOS
