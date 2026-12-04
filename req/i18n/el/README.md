[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-local HTTP client του hio.

Συνεχύει URL και connection pool, HTTP/1.1 messages, HTTP/2 multiplexing, HPACK, DNS, TLS και JSON σε ένα επίπεδο, αλλά κάθε στοιχείο παραμένει ανεξάρτητο: κάθε σύνδεση ανήκει σε έναν πυρήνα, η κατάσταση διαχειρίζεται από `Rc`, `RefCell`, `Cell`, χωρίς locks και atomic operations στη hot path.

Το upper-level μπορεί να γράφει `get`, `post` και `.await` όπως σε συνηθισμένα client, ενώ το low-level επαναχρησιμοποιεί single-core connection pool και multiplexed connections; τα middleware συνδυάζονται με `AsyncFn` του Rust 2024, ολόκληρη η αλυσίδα monomorphizes σε compile time, χωρίς `Box<dyn ...>`.

## Βασικά χαρακτηριστικά

- Single-core lock-free: connection pool, stream table και flow window μοντελοποιούνται με βάση thread ownership, χωρίς cross-core sharing.
- Επαναχρησιμοποίηση συνδέσεων: HTTP/1.1 idle connections ανακλούνται ανά site, `keep-alive` responses επιστρέφουν αυτόματα στο pool μετά το drain; HTTP/2 connections παραμένουν ανά site και επαναχρησιμοποιούνται.
- Αυτόματη διαπραγμάτευση πρωτοκόλου: TLS παρέχει `h2` και `http/1.1` σύμφωνα με `AlpnPolicy`, μετά το handshake επιλέγεται multiplexing ή message connection βάσει `alpn_protocol`; plaintext μπορεί να χρησιμοποιήσει άμεσα HTTP/2 prior knowledge.
- Zero-copy upload: `.body_file(file, offset, len)` περνάει μέσω `send_file` σε plaintext ή kernel-offloaded connections; σε user-space TLS επιστρέφει αυτόματα σε encrypted read/write, ποτέ δεν παρακάμπτει την record protection.
- Zero-copy receive: HTTP/2 `chunk_managed` επιστρέφει απευθείας pooled frame chunks; HTTP/1.1 κάνει copy από το connection read window και αμέσως επιστρέφει το window.
- Monomorphized middleware: `AsyncFn`, `Next`, `pipe` και `Middleware` σχηματίζουν zero-boxing pipeline, retry, timeout και auth headers inline-ούνται σε compile time.
- Σκληρή προστασία μηνυμάτων: conflicting `Content-Length`, παράλληλη ύπαρξη `Transfer-Encoding` και `Content-Length`, obs-fold και άλλα request smuggling risks απορρίπτονται.
- Προαιρετικό JSON: το `sonic-rs` εφέρεται μόνο όταν η feature `json` είναι ενεργή, το default build δεν έχει JSON dependencies.

## Γρήγορη έναρξη

Το παρακάτω παράδειγμα αντιστοιχεί στο `examples/req_basic.rs`, запускаει keep-alive server σε deterministic mock backend, επιδεικνύει στη σειρά: retry middleware, auth header middleware, thread-local `get`/`post` και `into_buf`.

```rust
//! HTTP/1.1 demo που τρέχει σε deterministic mock backend.
//!
//! Το πρόγραμμα πρώτα λαμβάνει in-process keep-alive server, intentionally truncates το πρώτο response ώστε το retry middleware να έχει δουλειά,
//! μετά στέλνει requests μέσω typed client και thread-local convenience functions.
//! Δεν αγγίζει πραγματικά sockets καθόλου, οπότε τρέχει άμεσα σε οποιαδήποτε platform.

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

/// Μέγιστος αριθμός bytes ανά read στο demo server.
const READ_CHUNK: usize = 4096;

/// Response body που επιστρέφει ο server μετά από κανονική σύνδεση.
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

    // Το πρώτο request συναντά truncated response, το retry middleware ανοίγει νέα σύνδεση και επιτυγχάνει.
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

    // Το header middleware injects ένα field σε κανονικό request.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Η convenience path χρησιμοποιεί το thread-local default client.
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

    // Οι middleware constructors είναι απλά values; αυτή η γραμμή επιδεικνύει ότι μπορείς να controuσes header auxiliary values χωρίς να κρατάς client.
    let _mid = header_mid("x-example", "value");
  });
}

/// Συνέχεια ανάγνωσης περισσότερων bytes στο `buf`, επιστρέφει `false` στο τέλος της εισόδου.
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

/// Διαβάζει ένα request header και επιστρέφει το μήκος του.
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

/// Υπηρεσία keep-alive requests; το πρώτο response είναι intentionally truncated.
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

## Feature flags

Κανένα optional dependency δεν είναι ενεργό από προεπιλογή.

- `json`: ενεργοποιεί `sonic-rs` codec, προσθέτει `.json_body()`, `Response::json()` και `DefaultResponse::json()`.
- `tls`: ενεργοποιεί `hio_tls` και `rustls`, προσθέτει HTTPS, ALPN negotiation και `ClientBuilder::with_tls_cfg`.
- `ktls`: πάνω από το `tls` μετατρέπει το TLS record layer στο Linux kernel, μετά το handshake η σύνδεση δεν καταλαμβάνει user-space TLS state; όταν το kernel δεν έχει φορτώσει το `tls` module, επιστρέφει αυτόματα σε user-space.

Ενεργοποιήστε τα ανά ανάγκη στις dependencies του `Cargo.toml`, π.χ. JSON και TLS ταυτόχρονα: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` δέχεται ένα driver, μετά το build παίρνεις cloneable `Client`. Το clone απλώς αυξάνει μια reference count, όλα τα handles μοιράζονται connection pool, parser και TLS config.

Συνηθισμένες ρυθμίσεις:

- `with_timeout(Duration)`: default deadline για ολόκληρο request, `.timeout()` μπορεί να override ανά request.
- `with_pool_cfg(PoolCfg)`: ceiling idle connections ανά site και global, idle survival time.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ή `H2PriorKnowledge`.
- `with_default_header(name, value)`: injects το field όταν το request δεν το έχει.
- `with_max_redirect(u32)`: default 5; setting σε 0 δεν ακολουθεί redirects.
- `with_resolver(Resolver)`: αντικαθιστά τον default DNS resolver.
- `with_clock(Rc<dyn Clock>)`: αντικαθιστά το clock που χρησιμοποιείται για idle timestamps, σε deterministic tests περνάς mock driver.
- `with_tls_cfg(ClientConfig)`: χρησιμοποιεί rustls config που κατασκευάζει ο caller; κατά το build παραμένει override `alpn_protocols` και enable flow key extraction.
- `with_root_cert(der)`: προσθέτει ένα DER trust anchor στη default config.

Το root cert set της default TLS config είναι άδειο, HTTPS απαιτεί explicit trust anchor ή full config, αλλιώς το handshake αποτυγχάνει λόγω αδυναμίας verification του server certificate.

```rust
// system_root_li() διαβάζει το platform cert store, επιστρέφει list CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Μπορείς επίσης να καλέσεις μόνο .with_root_cert(der) για single trust anchor.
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

`Client` παρέχει `get`, `post`, `put`, `delete`, `head` και `request(method, url)`. Οι μέθοδοι του `RequestBuilder` είναι όλες chainable:

- `header(name, value)`: προσθέτει field, το όνομα κανονικοποιείται σε lowercase.
- `body_buf(impl IoBuf)`: copy το visible prefix ως in-memory body.
- `body_local(LocalBuf)`: μεταφέρει το in-memory body απευθείας, χωρίς copy.
- `body_file(file, offset, len)`: χρησιμοποιεί file range ως request body.
- `timeout(Duration)`: override το deadline για αυτό το request.
- `json_body(&T)`: serializes σε JSON body και sets content type.
- `send()`: στέλνει μέσω default pipeline.
- `send_with(mid)`: wrap ένα extra layer middleware έξω από `Client::execute`.
- `into_request()`: μόνο parse URL και επιστρέφει `Request`, χρήσιμο για custom service composition.

`Response` εκθέτει:

- `status()`: `StatusCode`, με `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` και `is_informational()`.
- `header(name)`: ψάχνει το πρώτο field ανά όνομα, case-insensitive.
- `header_li()`: επιστρέφει views όλων των fields σε wire order.
- `chunk_managed()`: επιστρέφει το επόμενο `LocalBuf` chunk, `None` στο τέλος.
- `into_buf()`: συσσωρεύει το υπόλοιπο response body σε ένα `LocalBuf`.
- `json::<T>()`: decode το υπόλοιπο response body ως JSON.

Τα types request body και status code είναι `Body`, `Method`, `StatusCode` και `HeaderPair`; το `Method::custom` validates custom methods σύμφωνα με τη token syntax του RFC 9110.

## Middleware

Τα middleware βασίζονται σε `AsyncFn`: service είναι arbitrary `AsyncFn(Request) -> Result<Response>`, middleware είναι `AsyncFn(Request, Next<&S>) -> Result<Response>`. Το `pipe` συνδυάζει τα δύο, το `Middleware` wrap περαιτέρω το αποτέλεσμα, ολόκληρη η αλυσίδα χωρίς dynamic dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware που χρειάζεται να αποθηκεύει config υλοποιεί `Mid`: η μέθοδος `run` του παίρνει το εσωτερικό service ως generic parameter, οπότε οι auxiliary functions δεν χρειάζεται να ονομάσουν συγκεκριμένο service type, παραμένει πλήρως monomorphized.

- `retry_mid(RetryCfg)`: retry μόνο idempotent methods; default retry δύο φορές. `RetryCfg` υποστηρίζει `with_max_retry`, `with_delay`, `with_backoff` και `with_retry_if`, built-in criteria καλύπτουν `UnexpectedEof`, connection reset, broken pipe και timeout. Requests με non-replayable response body (π.χ. ανοιχτό αρχείο) δεν retry.
- `timeout_mid(Duration)`: deadline για single attempt, timeout επιστρέφει `ReqError::Timeout`.
- `header_mid(name, value)`: injects το field όταν δεν υπάρχει.
- `bearer_auth_mid(token)`: injects `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` συνδέει raw `AsyncFn` middleware, `Middleware::with_mid` συνδέει `Mid` constructors, τα δύο μπορούν να alternate chainable composition.

## Thread-local default client

`install_default_client(client)` install specific client στο current thread, `clear_default_client()` καθαρίζει. Μετά μπορείς να καλέσεις απευθείας free functions χωρίς να κρατάς explicit client:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Οι free functions περιλαμβάνουν `get`, `post`, `put`, `delete`, `head` και `request(method, url)`, επιστρέφουν `DefaultRequestBuilder`, μετά send παίρνεις `DefaultResponse`. Το default slot αποθηκεύεται με `thread_local! { LazyCell<RefCell<Option<...>>> }`, δεν.allocate όταν δεν χρησιμοποιείται.

Αυτή η convenience path απαιτεί type erasure του specific driver, οπότε κάθε call box-ει ένα local future; το typed `Client` και ολόκληρο το middleware pipeline παραμένουν zero-boxing. When no client is installed, send επιστρέφει `ReqError::NoDefaultClient`.

## Επαναχρησιμοποίηση συνδέσεων και διαπραγμάτευση πρωτοκόλου

HTTP/1.1 connections τοποθετούνται στο `ConnPool` ανά site. Όταν το response body είναι fully drained και `keep-alive` είναι válido, το lease επιστρέφει στο pool μέσω `mark_reusable`; early drop, protocol error ή timeout connections κλείνουν άμεσα. Ένα 1 Hz reclaim hook στο executor καθαρίζει expired idle connections, `Client::idle_conn_cnt()`, `idle_site_cnt()` επιτρέπουν παρακολούθηση pool status.

HTTP/2 connections αποθηκεύονται σε single-core mapping ανά site, πολλαπλά requests στην ίδια σύνδεση κρατούν ανεξάρτητα `H2Stream`. Μετά από `GOAWAY`, transport failure ή close, η επόμενη lookup το αφαιρεί και δημιουργεί anew on demand; το mapping έχει site ceiling, όταν υπερβαίνεται πρώτα evict non-usable connections.

Όταν επιλέγεις protocol:

- Plaintext με `H2PriorKnowledge`: άμεσο split `TcpStream`, στέλνει HTTP/2 prior knowledge.
- Plaintext με άλλες policies: χρησιμοποιεί HTTP/1.1.
- TLS: μετά το handshake διαβάζει ALPN; αν negotiate `h2` split TLS stream σε HTTP/2, αλλιώς HTTP/1.1.

Όταν ο URL host είναι IPv4 ή IPv6 literal, άμεση σύνδεση χωρίς DNS query; άλλοι hosts επεξεργάζονται σύμφωνα με RFC 8305 Happy Eyeballs v2: παράλληλα queries AAAA και A, interleaved sorting ανά family, κάθε 250 ms ξεκινά επόμενη σύνδεση, ο πρώτος successful wins και cancel τα υπόλοιπα attempts. Απότυχη ή κενό query μιας family δεν blocks την άλλη.

Redirects default max 5 hops, υποστηρίζει 301, 302, 303, 307, 308. 303 και 301/302 non-idempotent requests γίνονται `GET` και απορρίπτουν request body, đồng thời αφαιρεί fields που περιγράφουν το body; 307/308 διατηρούν method και replayable request body, όταν non-replayable επιστρέφουν response as-is. Relative `Location` συνδέεται σύμφωνα με RFC 3986, `#fragment` fragment-only references διατηρούν current path και query string, cross-origin hops delete `authorization`, `cookie`, `proxy-authorization` και old `host` fields. Όταν εξαντληθούν οι hops επιστρέφει `ReqError::TooManyRedirect`; setting `with_max_redirect` σε 0 δεν follows, επιστρέφει άμεσα `3xx` response.

## Δομή modules

- `src/client.rs`: client, builder, request και response, default client και protocol dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` και retry, timeout, header injection.
- `src/auth.rs`: URL parsing και 24-byte inline authority.
- `src/pool.rs`: idle connection pool με site και total control και reclaim hooks.
- `src/h1.rs`: HTTP/1.1 message scanning, header parsing, chunked decoding και request encoding.
- `src/hpack.rs`: RFC 7541 static table, canonical Huffman codec και 4 KB dynamic table.
- `src/h2.rs`: RFC 9113 frame codec, bidirectional flow control, stream state machine και connection entry.
- `src/error.rs`: unified `ReqError`, transparent forwarding dependency errors.
- `tests/client.rs`: HTTP/1.1, HTTP/2, file upload, redirects, JSON, middleware, default client και TLS end-to-end test cases.
- `tests/h2.rs`: HPACK codec, frame state machine, flow control, cancellation και wakeup regression test cases.
- `tests/miri_mem.rs`: cancellation, partial packet retry, hundred-stream cancellation, reclaim-to-zero και thousand-connection density audit.

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Το simulated section του `tests/miri_mem.rs` τρέχει κάτω από Miri Tree Borrows και strict provenance checks; το real loopback section σε Linux και macOS δημιουργεί 1000 keep-alive connections, εκτυπώνει `ktls_cnt`, `user_tls_size`, `rss_delta_kb` και `kb_per_conn`, και επαληθεύει ότι το descriptor count επιστρέφει στην αρχή. Σε Linux με `ktls` ενεργό και kernel με `tls` module φορτωμένο, `ktls_cnt` πρέπει να είναι 1000 και `user_tls_size` να είναι 0; αλλιώς επιστρέφει σε user-space TLS, ανά σύνδεση < 2 KB.
