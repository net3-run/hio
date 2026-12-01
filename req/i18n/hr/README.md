[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-localni HTTP klijent za hio.

Obuhvaća URL, pool veza, HTTP/1.1 poruke, HTTP/2 multiplexiranje, HPACK, DNS, TLS i JSON u istom sloju, ali svaka komponenta je neovisna: svaka veza pripada isključivo jednoj jezgri, a stanje upravljaju `Rc`, `RefCell` i `Cell`; na toplim stazama nema zaključavanja niti atomskih operacija.

Gornji sloj omogućuje pisanje `get`, `post` i `.await` kao u uobičajenim klijentima, a u pozadini se i dalje ponovno koristi jednojezgreni pool veza i multiplexirane veze; posrednici se sastoje s `AsyncFn` iz Rusta 2024, cijeli lanac monomorfizira se u vrijeme kompilacije i ne stvara se `Box<dyn ...>`.

## Ključne značajke

- Jednojezgreno bez zaključavanja: pool veza, tablica tokova i prozori prometa modelirani su prema vlasništvu niti, bez dijeljenja preko jezgri.
- Ponovna upotreba veza: HTTP/1.1 prazne veze vraćaju se u pool po stanici; nakon ispraznjivanja `keep-alive` odgovora automatski se vraćaju u pool; HTTP/2 veze su trajno prisutne po stanici i ponovno se koriste.
- Automatski pregovori o protokolu: TLS prema `AlpnPolicy`u nudi `h2` i `http/1.1`; nakon ručeca prema `alpn_protocolu` bira se multiplexiranje ili veza s porukama; za otvoreni promet može se izravno koristiti HTTP/2 prior knowledge.
- Nultkopirni upload: `.body_file(file, offset, len)` na otvorenim ili kernel-offload vezama koristi `send_file`; kod userspace TLS-a automatski se vraća na šifrirano čitanje i pisanje, nikada ne zaobilazeći zaštitu zapisa.
- Nultkopirni download: HTTP/2 `chunk_managed` izravno vraća poolirane okvire; HTTP/1.1 kopira jedan primjerak iz prozora veze i odmah ga vraća.
- Monomorfizirani posrednici: `AsyncFn`, `Next`, `pipe` i `Middleware` čine pipeline bez kutija (zero-boxing); ponavljanje, istek i autentikacijska zaglavlja ugrađena su u vrijeme kompilacije.
- Stroga zaštita poruka: sukobljeni `Content-Length`, koegzistencija `Transfer-Encoding` i `Content-Length`, obs-fold te slični rizici od request smugglinga svi se odbijaju.
- Opcionalni JSON: `sonic-rs` uvodi se tek pri uključivanju značajke `json`; zadana izgradnja nema ovisnosti o JSON-u.

## Brzi početak

Donji primjer odgovara `examples/req_basic.rs`; pokreće keep-alive poslužitelj na determinističkoj simuliranoj pozadini, a zatim redom prikazuje posrednika za ponavljanje, posrednika za autentikacijska zaglavlja, thread-local `get`/`post` i `into_buf`.

```rust
//! HTTP/1.1 demo na determinističkoj simuliranoj pozadini.
//!
//! Program prvo pokreće keep-alive poslužitelj u procesu, namjerno presijeca prvi odgovor da posrednik za ponavljanje ima posla,
//! zatim redom šalje zahtjeve kroz tipizirani klijent i thread-local pomoćne funkcije.
//! Ne dodiruje prave soketove, pa se može odmah pokrenuti na bilo kojoj platformi.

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

/// Maksimalan broj bajtova koji demo poslužitelj očita po jednom čitanju.
const READ_CHUNK: usize = 4096;

/// Tijelo odgovora koje poslužitelj vraća nakon uspostave veze.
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

    // Prvi zahtjev nailazi na presječeni odgovor; posrednik za ponavljanje otvori novu vezu i uspije.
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

    // Posrednik zaglavlja ubacuje jedno polje u običan zahtjev.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Pomoćna staza koristi thread-local zadani klijent.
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

    // Konstruktorske funkcije posrednika su obične vrijednosti; ova linija samo demonstrira da se pomoćne vrijednosti zaglavlja mogu konstruirati bez držanja klijenta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Nastavi čitati više bajtova u `buf`; vraća `false` na kraju ulaza.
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

/// Očita jedno zaglavlje zahtjeva i vraća njegovu duljinu.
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

/// Obrađuje keep-alive zahtjeve; prvi odgovor namjerno je presječen.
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

## Preklopnici značajki

Zadano nisu uključene opcione ovisnosti.

- `json`: uključuje `sonic-rs` kodiranje i dekodiranje, dodaje `.json_body()`, `Response::json()` i `DefaultResponse::json()`.
- `tls`: uključuje `hio_tls` i `rustls`, dodaje HTTPS, ALPN pregovore i `ClientBuilder::with_tls_cfg`.
- `ktls`: iznad `tls` prebacuje TLS sloj zapisa na Linux jezgru; nakon ručeca veza više ne zauzima userspace TLS stanje; ako jezgra nije učitala `tls` modul, automatski se vraća u userspace.

U ovisnostima `Cargo.toml` uključite prema potrebi, npr. JSON i TLS istodobno: `features = ["json", "tls"]`.

## Klijent

`ClientBuilder::new(driver)` prima drajver; nakon izgradnje dobiva se klonabilan `Client`. Kloniranje samo povećava brojač referenci, a svi ručci dijele pool veza, analizere i TLS postavke.

Uobičajene postavke:

- `with_timeout(Duration)`: zadano razdoblje za cijeli zahtjev; `.timeout()` premješta ga po zahtjevu.
- `with_pool_cfg(PoolCfg)`: gornja granica praznih veza po stanici i globalno, te vrijeme života praznih veza.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ili `H2PriorKnowledge`.
- `with_default_header(name, value)`: ubacuje se ako zahtjev nema to polje.
- `with_max_redirect(u32)`: zadano 5; ako se postavi na 0, presmjeravanje se ne slijedi.
- `with_resolver(Resolver)`: zamjenjuje zadani DNS analizator.
- `with_clock(Rc<dyn Clock>)`: zamjenjuje sat za prazne vremenske oznake; u determinističkim testovima provlači se simulirani drajver.
- `with_tls_cfg(ClientConfig)`: koristi rustls postavku koju je pozivač izgradio; prilikom izgradnje ipak se prepiše `alpn_protocols` i uključi izdvajanje ključeva prometa.
- `with_root_cert(der)`: dodaje jedan DER povjereni sidro na zadane postavke.

Skupni certifikati zadanih TLS postavki prazni su; za HTTPS treba izričito pružiti povjerene sidre ili potpune postavke, inače će ručec propasti jer se poslužiteljski certifikat ne može provjeriti.

```rust
// system_root_li() očitava platformski skup certifikata i vraća popis CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Može se i samo pozvati .with_root_cert(der) za dodavanje jednog povjerenog sidra.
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

`Client` pruža `get`, `post`, `put`, `delete`, `head` i `request(method, url)`. Sve metode `RequestBuildera` su u lancu:

- `header(name, value)`: dodaje polje; naziv se ujednačeno pretvara u mala slova.
- `body_buf(impl IoBuf)`: kopira vidljivi prefiks kao tijelo u memoriji.
- `body_local(LocalBuf)`: izravno preuzima tijelo u memoriji, bez kopiranja.
- `body_file(file, offset, len)`: koristi dio datoteke kao tijelo zahtjeva.
- `timeout(Duration)`: premješta razdoblje za ovaj zahtjev.
- `json_body(&T)`: serializira u JSON tijelo i postavlja tip sadržaja.
- `send()`: šalje kroz zadani pipeline.
- `send_with(mid)`: dodatni omotač posrednika izvan `Client::execute`.
- `into_request()`: samo analizira URL i vraća `Request`, za lakše sastavljanje prilagođenih servisa.

`Response` izlaže:

- `status()`: `StatusCode` s `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` i `is_informational()`.
- `header(name)`: traži prvo polje po nazivu, neovisno o velikim i malim slovima.
- `header_li()`: vraća prikaz svih poljeva u kablovskom redoslijedu.
- `chunk_managed()`: vraća sljedeći `LocalBuf` komad; na kraju vraća `None`.
- `into_buf()`: akumulira preostalo tijelo odgovora u jedan `LocalBuf`.
- `json::<T>()`: dekodira preostalo tijelo odgovora kao JSON.

Tipovi tijela zahtjeva i statusnih kodova su redom `Body`, `Method`, `StatusCode` i `HeaderPair`; `Method::custom` provjerava prilagođene metode prema RFC 9110 token sintaksi.

## Posrednici

Posrednici se temelje na `AsyncFn`: servis je proizvoljan `AsyncFn(Request) -> Result<Response>`, a posrednik je `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` spaja oboje, `Middleware` nadalje omata kombinirani rezultat, a cijeli lanac nema dinamičke distribucije.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Posrednici koji moraju spremiti postavke koriste `Mid`: njegova `run` metoda uzima unutarnji servis kao generički parametar, pa pomoćne funkcije ne moraju imenovati konkretni tip servisa – ostaje potpuno monomorfizirano.

- `retry_mid(RetryCfg)`: ponavlja samo idempotentne metode; zadano ponavlja dva puta. `RetryCfg` podržava `with_max_retry`, `with_delay`, `with_backoff` i `with_retry_if`; ugrađena pravila pokrivaju `UnexpectedEof`, reset veze, obijanje cijevke i istek. Zahtjevi s neponovljivim tijelom (npr. otvorena datoteka) ne ponavljaju se.
- `timeout_mid(Duration)`: razdoblje za jedan pokušaj; pri isteku vraća `ReqError::Timeout`.
- `header_mid(name, value)`: ubacuje polje ako nedostaje.
- `bearer_auth_mid(token)`: ubacuje `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` spaja sirovi `AsyncFn` posrednik, `Middleware::with_mid` spaja `Mid` konstruktor; oba se mogu izmjenično kombinirati u lancu.

## Thread-local zadani klijent

`install_default_client(client)` instalira konkretan klijent na trenutnu nit, a `clear_default_client()` ga uklanja. Nakon toga mogu se izravno pozvati slobodne funkcije bez izričitog držanja klijenta:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Slobodne funkcije uključuju `get`, `post`, `put`, `delete`, `head` i `request(method, url)`; vraćaju `DefaultRequestBuilder`, a nakon slanja dobiva se `DefaultResponse`. Zadani utor sprema se s `thread_local! { LazyCell<RefCell<Option<...>>> }`, a ne alocira se ako se ne koristi.

Ova pomoćna staza zahtijeva brisanje konkretnog tipa drajvera, pa se pri svakom pozivu stvara lokalni future u kutiji; tipizirani `Client` i cijeli posrednički pipeline ostaju bez kutija. Ako klijent nije instaliran, slanje vraća `ReqError::NoDefaultClient`.

## Ponovna upotreba veza i pregovori o protokolu

HTTP/1.1 veze smještaju se u `ConnPool` po stanici. Kada je tijelo odgovora potpuno ispraznjeno i `keep-alive` vrijedi, zakup se vraća u pool pomoću `mark_reusable`; veze koje se prerano odustanu, s pogreškom protokola ili istekom zatvaraju se izravno. 1 Hz hook za oslobađanje na izvršitelju čisti istekle prazne veze; `Client::idle_conn_cnt()` i `idle_site_cnt()` omogućuju praćenje stanja poola.

HTTP/2 veze po stanici čuvaju se u jednojezgrenoj mapi; više zahtjeva na istoj vezi svaki drži vlastiti `H2Stream`. Nakon `GOAWAY`a, neuspjelog prijenosa ili zatvaranja, sljedeća potraga uklanja vezu i po potrebi stvara novu; mapa ima gornju granicu po stanici – prije toga prvo se odbacuju nedostupne veze.

Prilikom odabira protokola:

- Otvoreni + `H2PriorKnowledge`: izravno se razdvoji `TcpStream` i pošalje se HTTP/2 prior knowledge.
- Otvoreni + ostale strategije: koristi se HTTP/1.1.
- TLS: nakon ručeca čita se ALPN; ako se dogodi `h2`, TLS tok se razdvoji i ulazi se u HTTP/2, inače se koristi HTTP/1.1.

Ako je URL domaćin IPv4 ili IPv6 literala, veza se uspostavlja izravno bez DNS upita; ostali domaćini obrađuju se prema RFC 8305 Happy Eyeballs v2: paralelni upiti AAAA i A, naizmjenično po obitelji, svake 250 ms otvara se sljedeća veza; prvi uspješni pobjeđuje i otkaže ostale pokušaje. Neuspjeli ili prazan upit jedne obitelji ne usporava drugu.

Presmjeravanje zadano dozvoljava najviše 5 skokova, podržani su 301, 302, 303, 307 i 308. Neidempotentni zahtjevi na 303 te 301/302 pretvaraju se u `GET` s odbacivanjem tijela zahtjeva, a istovremeno se brišu polja koja opisuju to tijelo; 307/308 zadržavaju metodu i ponovljivo tijelo – ako se ne može ponoviti, odgovor se vraća nepromijenjen. Relativni `Location` spaja se prema RFC 3986; reference tipa samo-fragмент (`#fragment`) zadržavaju trenutni put i upitni niz; preskakanje između izvora briše `authorization`, `cookie`, `proxy-authorization` i stara `host` polja. Kada se broj skokova potroši, vraća se `ReqError::TooManyRedirect`; ako je `with_max_redirect` postavljen na 0, presmjeravanje se ne slijedi, već se izravno vraća `3xx` odgovor.

## Struktura modula

- `src/client.rs`: klijent, izgraditelj, zahtjevi i odgovori, zadani klijent i usmjeravanje protokola.
- `src/mid.rs`: `AsyncFn` posrednici, `Next`, `pipe`, `Middleware` te ponavljanje, istek i ubacivanje zaglavlja.
- `src/auth.rs`: analiza URL-a i inline authority od 24 bajta.
- `src/pool.rs`: pool praznih veza s kontrolom po stanici i ukupno, te hook za oslobađanje.
- `src/h1.rs`: skeniranje HTTP/1.1 poruka, analiza zaglavlja, dekodiranje po komadima i enkodiranje zahtjeva.
- `src/hpack.rs`: statička tablica RFC 7541, standardno Huffman kodiranje i dekodiranje te dinamička tablica od 4 KB.
- `src/h2.rs`: enkodiranje i dekodiranje okvira prema RFC 9113, dvosmjerna kontrola prometa, konačni automati tokova i ulaz veze.
- `src/error.rs`: jedinstven `ReqError` s prozirnim proslijeđivanjem grešaka ovisnosti.
- `tests/client.rs`: end-to-end slučajevi za HTTP/1.1, HTTP/2, upload datoteka, presmjeravanje, JSON, posrednike, zadani klijent i TLS.
- `tests/h2.rs`: HPACK kodiranje i dekodiranje, konačni automati okvira, kontrola prometa, poništavanje i budjenje – regresijski slučajevi.
- `tests/miri_mem.rs`: poništavanje, ponavljanje polupakova, poništavanje stotina tokova, resetiranje oslobađanja na nulu i revizija gustoće tisuću veza.

## Testiranje

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simulirani dio `tests/miri_mem.rs` pokreće se pod Miri Tree Borrows i strogom provjerom izvora; stvarni loopback dio na Linuxu i macOS-u uspostavlja tisuću keep-alive veza, ispisuje `ktls_cnt`, `user_tls_size`, `rss_delta_kb` i `kb_per_conn`, te provjerava da se broj deskriptora vratio na početnu vrijednost. Na Linuxu s uključenim `ktls` i učitanim `tls` modulom jezgre, `ktls_cnt` treba biti 1000, a `user_tls_size` 0; inače se vraća na userspace TLS, pri čemu svaka veza zauzima manje od 2 KB.
