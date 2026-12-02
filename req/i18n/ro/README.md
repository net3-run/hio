[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Client HTTP thread-local pentru hio.

Această componentă unește URL-urile cu pool-uri de conexiuni, mesaje HTTP/1.1, multiplexare HTTP/2, HPACK, DNS, TLS și JSON într-un singur nivel, dar fiecare componentă este independentă de celelalte: fiecare conexiune aparține exclusiv unui singur nucleu, starea este gestionată de `Rc`, `RefCell`, `Cell`, iar calele fierbinți nu conțin lock-uri sau operații atomice.

Stratul superior poate scrie `get`, `post` și `.await` ca la un client obișnuit, iar sub strat se continuă reutilizarea pool-urilor de conexiuni pe un singur nucleu și a conexiunilor multiplexate; middleware-urile se compun cu `AsyncFn` din Rust 2024, întreaga lanț fiind monomorfizată la compilare, fără a produce `Box<dyn ...>`.

## Caracteristici principale

- Fără lock-uri pe un singur nucleu: pool-ul de conexiuni, tabela de fluxuri și ferestrele de control al traficului sunt modelate conform proprietății firului de execuție, fără partajare între nuclee.
- Reutilizarea conexiunilor: conexiunile HTTP/1.1 inactive sunt recuperate pe site; după evacuarea completă a unui răspuns cu `keep-alive`, conexiunea revine automat în pool; conexiunile HTTP/2 rezidă permanent pe site și sunt reutilizate.
- Negocierea automată a protocolului: TLS oferă `h2` și `http/1.1` conform `AlpnPolicy`; după handshake se alege multiplexarea sau conexiunea de mesaje în funcție de `alpn_protocol`; pentru conexiuni în clar se poate folosi direct prior knowledge HTTP/2.
- Încărcare cu zero-copy: `.body_file(file, offset, len)` folosește `send_file` pe conexiuni în clar sau offload-ate în kernel; pe TLS în user-space trece automat la citire/scriere criptată, fără a ocoli niciodată protecția la nivel de record.
- Recepție cu zero-copy: `chunk_managed` din HTTP/2 returnează direct cadrele de pe pool; HTTP/1.1 copiază o porțiune din fereastra de citire a conexiunii și o eliberează imediat.
- Middleware monomorfizat: `AsyncFn`, `Next`, `pipe` și `Middleware` formează o pipă fără boxing; retry, timeout și antetele de autentificare sunt inline-ate la compilare.
- Protecție strictă a mesajelor: riscurile de request smuggling, cum ar fi `Content-Length` conflictual, `Transfer-Encoding` și `Content-Length` coexistente, obs-fold, sunt respinse.
- JSON opțional: `sonic-rs` este inclus doar când trăsătura `json` este activată; build-ul implicit nu are dependențe JSON.

## Început rapid

Exemplul de mai jos corespunde fișierului `examples/req_basic.rs`; pornește un server keep-alive pe un backend simulat determinist și demonstrează pe rând middleware-ul de retry, middleware-ul de antet de autentificare, `get`/`post` thread-local și `into_buf`.

```rust
//! Demo HTTP/1.1 pe un backend simulat determinist.
//!
//! Programul pornește mai întâi un server keep-alive în proces, taie deliberat primul răspuns ca middleware-ul de retry să aibă de lucru,
//! apoi trimite cereri prin clientul tipat și, respectiv, prin funcțiile convenience thread-local.
//! Nu se atinge nicio socke reală, deci rulează instant pe orice platformă.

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

/// Numărul maxim de octeți citiți o singură dată de serverul demo.
const READ_CHUNK: usize = 4096;

/// Corpul răspunsului întors de server după conectarea normală.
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

    // Prima cerere întâlnește un răspuns tăiat; middleware-ul de retry deschide o conexiune nouă și reușește.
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

    // Middleware-ul de antet injectează un câmp într-o cerere obișnuită.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Calea convenience folosește clientul implicit thread-local.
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

    // Constructorul middleware este doar o valoare simplă; această linie demonstrează că se poate construi o valoare auxiliară de antet fără a deține un client.
    let _mid = header_mid("x-example", "value");
  });
}

/// Continuă citirea a mai mulți octeți în `buf`; la finalul intrării, returnează `false`.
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

/// Citește un antet de cerere și returnează lungimea sa.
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

/// Servizează cererile keep-alive; primul răspuns este tăiat deliberat.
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

## Comutatoare de trăsături

Nu se activează nicio dependență opțională implicit.

- `json`: activează codificarea/decodificarea cu `sonic-rs`, adăugând `.json_body()`, `Response::json()` și `DefaultResponse::json()`.
- `tls`: activează `hio_tls` și `rustls`, adăugând HTTPS, negociere ALPN și `ClientBuilder::with_tls_cfg`.
- `ktls`: deasupra `tls`, delegă stratul de record TLS către nucleul Linux; după handshake, conexiunea nu mai ocupă stări TLS în user-space; dacă nucleul nu a încărcat modulul `tls`, se revine automat la TLS în user-space.

Activați-le în dependențele din `Cargo.toml` după necesitate, de exemplu activarea simultană a JSON și TLS: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` primește un driver; după construire rezultă un `Client` clonabil. Clonarea doar incrementează numărul de referințe, iar toate handle-urile împart pool-ul de conexiuni, parserul și configurația TLS.

Configurări frecvente:

- `with_timeout(Duration)`: termenul implicit pentru cererea completă; `.timeout()` poate fi suprascris per cerere.
- `with_pool_cfg(PoolCfg)`: limita de conexiuni inactive pe site și global, timpul de viață al conexiunilor inactive.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` sau `H2PriorKnowledge`.
- `with_default_header(name, value)`: injectează câmpul dacă lipsește din cerere.
- `with_max_redirect(u32)`: implicit 5; la 0 nu se urmăresc redirect-urile.
- `with_resolver(Resolver)`: înlocuiește rezolvatorul DNS implicit.
- `with_clock(Rc<dyn Clock>)`: înlocuiește ceasul folosit pentru timestamp-urile de idle; în testele deterministe se transmite un driver simulat.
- `with_tls_cfg(ClientConfig)`: folosește configurația rustls construită de apelant; la construire se suprascrie totuși `alpn_protocols` și se activează extragerea cheilor de trafic.
- `with_root_cert(der)`: adaugă un ancor de încredere DER în configurația implicită.

Setul de certificate rădăcină din configurația TLS implicită este gol; pentru HTTPS trebuie furnizate explicit ancore de încredere sau o configurație completă, altfel handshake-ul va eșua pentru că nu poate valida certificatul serverului.

```rust
// system_root_li() citește biblioteca de certificate a platformei și returnează o listă de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Se poate chema doar .with_root_cert(der) pentru a adăuga un singur ancor de încredere.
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

`Client` oferă `get`, `post`, `put`, `delete`, `head` și `request(method, url)`. Metodele `RequestBuilder` sunt toate în lanț:

- `header(name, value)`: adaugă un câmp; numele este normalizat la litere mici.
- `body_buf(impl IoBuf)`: copiază prefixul vizibil într-un corp în memorie.
- `body_local(LocalBuf)`: transferă direct corpul în memorie, fără copiere suplimentare.
- `body_file(file, offset, len)`: folosește o porțiune de fișier drept corp al cererii.
- `timeout(Duration)`: suprascrie termenul pentru cererea curentă.
- `json_body(&T)`: serializează într-un corp JSON și setează tipul de conținut.
- `send()`: trimite prin pipa implicită.
- `send_with(mid)`: învelește încă un strat de middleware în jurul `Client::execute`.
- `into_request()`: doar analizează URL-ul și returnează `Request`, util pentru compoziții de servicii custom.

`Response` expună:

- `status()`: `StatusCode`, cu `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` și `is_informational()`.
- `header(name)`: găsește primul câmp după nume, insensibil la majuscule/minuscule.
- `header_li()`: returnează vederi ale tuturor câmpurilor în ordinea pe linie.
- `chunk_managed()`: returnează următorul fragment `LocalBuf`; la final, returnează `None`.
- `into_buf()`: agregă restul corpului răspunsului într-un `LocalBuf`.
- `json::<T>()`: decodează restul corpului răspunsului ca JSON.

Tipurile pentru corpul cererii, metoda și codul de status sunt, respectiv, `Body`, `Method`, `StatusCode` și `HeaderPair`; `Method::custom` validează metodele custom conform sintaxei token din RFC 9110.

## Middleware

Middleware-ul se bazează pe `AsyncFn`: un serviciu este orice `AsyncFn(Request) -> Result<Response>`, iar un middleware este `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` le compune, `Middleware` continuă să le învelească; întreaga lanț nu are dispatch dinamic.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware-urile care necesită stocarea configurației folosesc `Mid`: metoda sa `run` ia serviciul intern ca parametru generic, astfel încât funcțiile auxiliare nu trebuie să numească un tip de serviciu concret, păstrând monomorfizarea completă.

- `retry_mid(RetryCfg)`: retrieră doar metode idempotente; implicit retrieră de două ori. `RetryCfg` suportă `with_max_retry`, `with_delay`, `with_backoff` și `with_retry_if`; criteriile integrate acoperă `UnexpectedEof`, resetare de conexiune, pipe rupt și timeout. Cererile al căror corp nu poate fi rejucat (de ex. un fișier deschis) nu sunt retriate.
- `timeout_mid(Duration)`: termen pentru o singură încercare; la expirare returnează `ReqError::Timeout`.
- `header_mid(name, value)`: injectează dacă câmpul lipsește.
- `bearer_auth_mid(token)`: injectează `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` conectează middleware-uri `AsyncFn` primitive, `Middleware::with_mid` conectează constructori `Mid`; cele două se pot combina alternat în lanț.

## Client implicit thread-local

`install_default_client(client)`: instalează un client concret pe firul curent; `clear_default_client()`: îl elimină. Ulterior, funcțiile libere pot fi apelate direct, fără a deține explicit un client:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Funcțiile libere includ `get`, `post`, `put`, `delete`, `head` și `request(method, url)`, returnând `DefaultRequestBuilder`; după trimitere se obține `DefaultResponse`. Slotul implicit este stocat cu `thread_local! { LazyCell<RefCell<Option<...>>> }` și nu alocă resurse atâta timp cât nu este folosit.

Această cale convenience necesită ștergerea tipului concret de driver, deci fiecare apel boxează un local future; `Client`-ul tipat și întreaga pipă de middleware rămân fără boxing. Dacă nu este instalat niciun client, trimiterea returnează `ReqError::NoDefaultClient`.

## Reutilizarea conexiunilor și negocierea protocolului

Conexiunile HTTP/1.1 sunt stocate în `ConnPool` pe site. Când corpul răspunsului este complet evacuat și `keep-alive` este valid, lease-ul revine în pool prin `mark_reusable`; conexiunile abandonate prematur, cu eroare de protocol sau timeout sunt închise direct. Un hook de colectare la 1 Hz pe executor elimină conexiunile inactive expirate; starea pool-ului se poate observa cu `Client::idle_conn_cnt()` și `idle_site_cnt()`.

Conexiunile HTTP/2 sunt păstrate pe site într-un map pe un singur nucleu; mai multe cereri pe aceeași conexiune dețin fiecare un `H2Stream` independent. După primirea `GOAWAY`, o eroare de transfer sau închiderea conexiunii, următorul lookup o elimină și creează una nouă la nevoie. Map-ul are o limită pe site; la depășire se elimină mai întâi conexiunile indisponibile.

La alegerea protocolului:

- În clar cu `H2PriorKnowledge`: se despărge direct `TcpStream` și se trimite prior knowledge HTTP/2.
- În clar cu alte politici: se folosește HTTP/1.1.
- TLS: după handshake se citește ALPN; dacă s-a negociat `h2`, se despărge fluxul TLS și se intră în HTTP/2, altfel se folosește HTTP/1.1.

Dacă gazda din URL este un literal IPv4 sau IPv6, se conectează direct, fără interogare DNS; pentru alte gazde se aplică Happy Eyeballs v2 din RFC 8305: interogări paralele AAAA și A, intercalate pe familie, se inițiază următoarea conexiune la fiecare 250 de milisecunde, primul succes câștigă și se anulează celelalte încercări. Eșecul sau golul unei familii nu blochează cealaltă.

Redirect-urile au implicit maximum 5 sărituri, acceptând 301, 302, 303, 307, 308. Pentru 303 și pentru cereri neidempotente la 301/302, cererea se convertește în `GET` și corpul este aruncat, împreună cu câmpurile care îl descriu; 307/308 păstrează metoda și corpul re-jucabil, iar dacă nu poate fi rejucat, se returnează răspunsul neschimbat. `Location` relativ se unește conform RFC 3986; referințele doar la fragment (`#fragment`) păstrează calea și query string-urile curente, iar o săritură inter-source elimină `authorization`, `cookie`, `proxy-authorization` și `host` vechi. La epuizarea numărului de sărituri se returnează `ReqError::TooManyRedirect`; cu `with_max_redirect` setat la 0, nu se urmăresc redirect-urile și se returnează direct răspunsul `3xx`.

## Structura modulului

- `src/client.rs`: client, builder, cereri și răspunsuri, client implicit și dispatch-ul de protocol.
- `src/mid.rs`: middleware `AsyncFn`, `Next`, `pipe`, `Middleware` și retry, timeout, injectare anteturi.
- `src/auth.rs`: parsarea URL-ului și authority inline de 24 de octeți.
- `src/pool.rs`: pool de conexiuni inactive controlat pe site și total, cu hook de colectare.
- `src/h1.rs`: scanarea mesajelor HTTP/1.1, parsarea antetelor, decodificarea chunked și codificarea cererilor.
- `src/hpack.rs`: tabela statică RFC 7541, codificare/decodificare Huffman conform standardului și tabela dinamică de 4 KB.
- `src/h2.rs`: codificare/decodificare a cadrelor RFC 9113, controlul traficului pe ambele direcții, mașina de stare a fluxului și punctul de intrare al conexiunii.
- `src/error.rs`: `ReqError` unitar, cu forwardare transparentă a erorilor din dependențe.
- `tests/client.rs`: cazuri end-to-end pentru HTTP/1.1, HTTP/2, încărcare fișiere, redirect-uri, JSON, middleware, client implicit și TLS.
- `tests/h2.rs`: cazuri de regresie pentru codificare/decodificare HPACK, mașina de stare a cadrelor, controlul traficului, anulare și trezire.
- `tests/miri_mem.rs`: anulare, retry pe pachet parțial, anulare a sutelor de fluxuri, colectare la zero și audit de densitate pentru o mie de conexiuni.

## Teste

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Partea simulată din `tests/miri_mem.rs` rulează sub Tree Borrows și verificarea strictă a provenienței din Miri; partea loopback reală stabilește pe Linux și macOS o mie de conexiuni keep-alive, afișează `ktls_cnt`, `user_tls_size`, `rss_delta_kb` și `kb_per_conn`, și verifică că numărul de descriptori revine la valoarea inițială. Pe Linux cu `ktls` activat și modulul `tls` încărcat în nucleu, `ktls_cnt` ar trebui să fie 1000, iar `user_tls_size` să fie 0; altfel se revine la TLS în user-space, cu sub 2 KB pe conexiune.
