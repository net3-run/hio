[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-lokaler HTTP-Client von hio.

Es fasst URL und Connection-Pool, HTTP/1.1-Nachrichten, HTTP/2-Multiplexing, HPACK, DNS, TLS und JSON in einer Ebene zusammen, wobei jeder Baustein unabhängig voneinander ist: Jede Verbindung gehört ausschließlich einem Core, der Zustand wird über `Rc`, `RefCell` und `Cell` verwaltet; auf dem Hot Path gibt es keine Locks und atomaren Operationen.

In der oberen Ebene kann man wie bei gängigen Clients `get`, `post` und `.await` schreiben; unter der Haube werden weiterhin ein-Core-Connection-Pools und Multiplexing-Verbindungen wiederverwendet. Middleware werden über `AsyncFn` aus Rust 2024 komponiert, die gesamte Kette wird zur Compile-Zeit monomorphisiert und erzeugt kein `Box<dyn ...>`.

## Kernmerkmale

- Ein-Core lock-frei: Connection-Pool, Stream-Tabelle und Flow-Window werden nach Thread-Eigentümerschaft modelliert und werden nicht zwischen Cores geteilt.
- Verbindungs-Wiederverwendung: HTTP/1.1-Idle-Verbindungen werden pro Site recycelt, nach dem Abarbeiten einer `keep-alive`-Antwort automatisch in den Pool zurückgegeben; HTTP/2-Verbindungen sind pro Site persistent und werden wiederverwendet.
- Automatische Protokollverhandlung: TLS bietet gemäß `AlpnPolicy` `h2` und `http/1.1` an; nach dem Handshake wird anhand von `alpn_protocol` zwischen Multiplexing und Nachrichtenverbindung entschieden; im Klartextfall kann HTTP/2 Prior-Knowledge direkt verwendet werden.
- Zero-Copy-Upload: `.body_file(file, offset, len)` nutzt auf Klartext- oder Kernel-Offload-Verbindungen `send_file`; bei User-Space-TLS wird automatisch auf verschlüsselte Lese-/Schreiboperationen zurückgefallen, ohne die Record-Sicherheit zu umgehen.
- Zero-Copy-Empfang: `chunk_managed` bei HTTP/2 gibt gepoolte Frame-Blöcke direkt zurück; HTTP/1.1 kopiert eine Kopie aus dem Verbindungs-Lesefenster und gibt das Fenster sofort zurück.
- Monomorphe Middleware: `AsyncFn`, `Next`, `pipe` und `Middleware` bilden eine Boxing-freie Pipeline; Retry, Timeout und Auth-Header werden zur Compile-Zeit inline ausgemustet.
- Striktes Request-Smuggling-Schutz: Konfliktende `Content-Length`, koexistierende `Transfer-Encoding` und `Content-Length` sowie obs-fold und andere Request-Smuggling-Risiken werden abgewiesen.
- Optionales JSON: `sonic-rs` wird nur bei aktiviertem `json`-Feature eingebunden; der Default-Build hat keine JSON-Abhängigkeit.

## Schnellstart

Das folgende Beispiel entspricht `examples/req_basic.rs`; es startet einen Keep-Alive-Server auf einer deterministischen simulierten Backend und demonstriert nacheinander die Retry-Middleware, die Auth-Header-Middleware, thread-lokales `get`/`post` sowie `into_buf`.

```rust
//! HTTP/1.1-Demo auf einer deterministischen simulierten Backend.
//!
//! Das Programm startet zunächst einen in-Process Keep-Alive-Server und trennt die erste Antwort absichtlich ab, damit die Retry-Middleware etwas zu tun hat,
//! anschließend werden Anfragen sowohl über den typisierten Client als auch über die thread-lokalen Komfortfunktionen gesendet.
//! Es wird kein echtes Socket berührt, daher läuft die Demo auf jeder Plattform sofort durch.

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

/// Maximale Anzahl an Bytes, die der Demo-Server pro Lesevorgang liest.
const READ_CHUNK: usize = 4096;

/// Antwortkörper, den der Server nach erfolgreicher Verbindung zurückgibt.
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

    // Die erste Anfrage trifft auf eine abgeschnittene Antwort; die Retry-Middleware öffnet eine neue Verbindung und der Versuch gelingt.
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

    // Die Header-Middleware injiziert ein Feld in eine normale Anfrage.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Der Komfortpfad verwendet den thread-lokalen Default-Client.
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

    // Der Middleware-Constructor ist nur ein gewöhnlicher Wert; diese Zeile demonstriert lediglich, dass ein Header-Hilfswert auch ohne gehaltenen Client konstruiert werden kann.
    let _mid = header_mid("x-example", "value");
  });
}

/// Weitere Bytes in `buf` lesen, gibt am Ende der Eingabe `false` zurück.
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

/// Einen Request-Header lesen und dessen Länge zurückgeben.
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

/// Keep-Alive-Anfragen bedienen; die erste Antwort wird absichtlich abgeschnitten.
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

## Feature-Schalter

Keine optionalen Abhängigkeiten ist standardmäßig aktiviert.

- `json`: Aktiviert `sonic-rs` für Encodierung und Decodierung, ergänzt `.json_body()`, `Response::json()` und `DefaultResponse::json()`.
- `tls`: Aktiviert `hio_tls` und `rustls`, ergänzt HTTPS, ALPN-Verhandlung und `ClientBuilder::with_tls_cfg`.
- `ktls`: Überträgt die TLS-Record-Ebene auf den Linux-Kernel zusätzlich zu `tls`; nach dem Handshake belegt die Verbindung keinen User-Space-TLS-Zustand mehr; ist das `tls`-Kernelmodul nicht geladen, wird automatisch auf User-Space-TLS zurückgefallen.

Die gewünschten Features in der `Cargo.toml`-Abhängigkeit aktivieren, z. B. JSON und TLS gleichzeitig: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` nimmt einen Driver entgegen; nach dem Bauen erhält man einen klonbaren `Client`. Ein Clone erhöht nur den Referenzzähler um eins; alle Handles teilen sich Connection-Pool, Resolver und TLS-Konfiguration.

Häufige Konfigurationen:

- `with_timeout(Duration)`: Default-Timeout für die gesamte Anfrage, `.timeout()` überschreibbar pro Anfrage.
- `with_pool_cfg(PoolCfg)`: Obergrenzen für Idle-Verbindungen pro Site und global sowie Idle-Lebensdauer.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` oder `H2PriorKnowledge`.
- `with_default_header(name, value)`: Wird injiziert, wenn die Anfrage das Feld nicht enthält.
- `with_max_redirect(u32)`: Standard 5; bei 0 werden Redirects nicht verfolgt.
- `with_resolver(Resolver)`: Ersetzt den Default-DNS-Resolver.
- `with_clock(Rc<dyn Clock>)`: Ersetzt die Uhr für Idle-Zeitstempel; in deterministischen Tests wird ein simulierter Driver übergeben.
- `with_tls_cfg(ClientConfig)`: Verwendet die vom Aufrufer erstellte rustls-Konfiguration; beim Bauen werden `alpn_protocols` überschrieben und die Traffic-Key-Extraktion aktiviert.
- `with_root_cert(der)`: Fügt einen DER-Trust-Anchor zur Default-Konfiguration hinzu.

Der Root-Zertifikat-Satz der Default-TLS-Konfiguration ist leer; für HTTPS muss ein Trust-Anchor oder eine vollständige Konfiguration explizit bereitgestellt werden, andernfalls schlägt der Handshake wegen fehlender Serverzertifikat-Verifizierung fehl.

```rust
// system_root_li() liest die Plattform-Zertifikatspeicher und gibt eine CertificateDer-Liste zurück.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Alternativ kann auch nur .with_root_cert(der) aufgerufen werden, um einen einzelnen Trust-Anchor hinzuzufügen.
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

`Client` bietet `get`, `post`, `put`, `delete`, `head` und `request(method, url)`. Alle Methoden von `RequestBuilder` sind chainable:

- `header(name, value)`: Fügt ein Feld hinzu, der Name wird einheitlich kleingeschrieben.
- `body_buf(impl IoBuf)`: Kopiert das sichtbare Präfix als In-Memory-Body.
- `body_local(LocalBuf)`: Übergibt den In-Memory-Body direkt ohne Kopie.
- `body_file(file, offset, len)`: Verwendet einen Dateiabschnitt als Request-Body.
- `timeout(Duration)`: Überschreibt den Timeout für diese Anfrage.
- `json_body(&T)`: Serialisiert den Body als JSON und setzt den Content-Type.
- `send()`: Sendet über die Default-Pipeline.
- `send_with(mid)`: Wickelt zusätzlich eine Middleware-Schicht um `Client::execute`.
- `into_request()`: Parst nur die URL und gibt `Request` zurück, für die eigene Service-Komposition.

`Response` stellt bereit:

- `status()`: `StatusCode` mit `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` und `is_informational()`.
- `header(name)`: Findet das erste Feld nach Name, case-insensitiv.
- `header_li()`: Gibt alle Felder in Wire-Ordnung als View zurück.
- `chunk_managed()`: Gibt den nächsten `LocalBuf`-Chunk zurück, am Ende `None`.
- `into_buf()`: Aggregiert den restlichen Antwortkörper in einen `LocalBuf`.
- `json::<T>()`: Dekodiert den restlichen Antwortkörper als JSON.

Die Typen für Request-Body und Statuscode sind `Body`, `Method`, `StatusCode` und `HeaderPair`; `Method::custom` validiert benutzerdefinierte Methoden gemäß der Token-Syntax von RFC 9110.

## Middleware

Middleware basiert auf `AsyncFn`: Ein Service ist eine beliebige `AsyncFn(Request) -> Result<Response>`, eine Middleware ist `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombiniert beide, `Middleware` kapselt das Ergebnis weiter; die gesamte Kette enthält keine dynamische Dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware, die Konfiguration speichern müssen, implementieren `Mid`: Die `run`-Methode nimmt den internen Service als generischen Parameter, sodass Hilfsmethoden keinen konkreten Service-Typ benennen müssen – es bleibt vollständig monomorph.

- `retry_mid(RetryCfg)`: Retryt nur idempotente Methoden; standardmäßig werden zwei Retry-Versuche durchgeführt. `RetryCfg` unterstützt `with_max_retry`, `with_delay`, `with_backoff` und `with_retry_if`; die eingebauten Kriterien decken `UnexpectedEof`, Connection-Reset, Broken Pipe und Timeout ab. Anfragen mit nicht-wiederspielbarem Response-Body (z. B. eine geöffnete Datei) werden nicht retryt.
- `timeout_mid(Duration)`: Timeout pro Einzelversuch; bei Ablauf wird `ReqError::Timeout` zurückgegeben.
- `header_mid(name, value)`: Injiziert das Feld, falls es fehlt.
- `bearer_auth_mid(token)`: Injiziert `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` nimmt eine rohe `AsyncFn`-Middleware entgegen, `Middleware::with_mid` einen `Mid`-Constructor; beide können abwechselnd chainable kombiniert werden.

## Thread-lokaler Default-Client

`install_default_client(client)` installiert einen konkreten Client für den aktuellen Thread, `clear_default_client()` entfernt ihn. Danach können Free-Functions direkt aufgerufen werden, ohne einen Client explizit zu halten:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Die Free-Functions umfassen `get`, `post`, `put`, `delete`, `head` und `request(method, url)`, geben `DefaultRequestBuilder` zurück und nach dem Senden `DefaultResponse`. Der Default-Slot wird per `thread_local! { LazyCell<RefCell<Option<...>>> }` gespeichert und ist erst bei Verwendung allokiert.

Dieser Komfortpfad erfordert Typerasure des konkreten Drivers, daher wird pro Aufruf ein lokales Future geboxt; der typisierte `Client` und die gesamte Middleware-Pipeline bleiben Boxing-frei. Ohne installierten Client gibt das Senden `ReqError::NoDefaultClient` zurück.

## Verbindungs-Wiederverwendung und Protokollverhandlung

HTTP/1.1-Verbindungen werden pro Site im `ConnPool` abgelegt. Wenn der Response-Body vollständig abgearbeitet und `keep-alive` gültig ist, wird das Lease via `mark_reusable` in den Pool zurückgegeben; früh verworfene, protokollierfehlerhafte oder abgelaufene Verbindungen werden direkt geschlossen. Ein 1-Hz-Recovery-Hook am Executor räumt abgelaufene Idle-Verbindungen auf; `Client::idle_conn_cnt()` und `idle_site_cnt()` ermöglichen die Beobachtung des Pool-Zustands.

HTTP/2-Verbindungen werden pro Site in einem ein-Core-Map gespeichert; mehrere Anfragen auf derselben Verbindung halten jeweils einen eigenen `H2Stream`. Nach einem `GOAWAY`, Übertragungsfehler oder Schließen wird die Verbindung beim nächsten Lookup entfernt und bei Bedarf neu erstellt; die Map hat eine Site-Obergrenze, bei Überschreitung werden zuerst nicht verfügbare Verbindungen entfernt.

Bei der Protokollauswahl:

- Klartext mit `H2PriorKnowledge`: `TcpStream` direkt aufspalten und HTTP/2 Prior-Knowledge senden.
- Klartext mit anderer Policy: HTTP/1.1 verwenden.
- TLS: Nach dem Handshake wird ALPN gelesen; bei verhandelter `h2` wird der TLS-Stream aufgespalten und HTTP/2 aktiviert, andernfalls HTTP/1.1.

Ist der URL-Host ein IPv4- oder IPv6-Literal, wird direkt verbunden ohne DNS-Abfrage; andere Hosts werden gemäß RFC 8305 (Happy Eyeballs v2) behandelt: parallele AAAA- und A-Abfragen, familienweises Interleaving, alle 250 ms nächste Verbindung aufbauen; der erste erfolgreiche Versuch gewinnt und die übrigen werden abgebrochen. Ein Fehlschlag oder leeres Ergebnis einer Familie blockiert die andere nicht.

Redirects werden standardmäßig maximal 5 Hops verfolgt; unterstützt werden 301, 302, 303, 307, 308. Nicht-idempotente Anfragen bei 303 und 301/302 werden zu `GET` umgestellt und der Request-Body verworfen, gleichzeitig werden die Felder gelöscht, die den Body beschreiben; 307/308 erhalten die Methode und einen wiederspielbaren Body, ist das nicht möglich, wird die Antwort unverändert zurückgegeben. Relative `Location`-Werte werden gemäß RFC 3986 gemergt, reine Fragment-Referenzen wie `#fragment` behalten aktuellen Pfad und Query-String; bei Cross-Origin-Hops werden `authorization`, `cookie`, `proxy-authorization` und das alte `host`-Feld entfernt. Bei aufgebrauchter Hops-Zahl wird `ReqError::TooManyRedirect` zurückgegeben; `with_max_redirect` auf 0 gesetzt deaktiviert die Weiterverfolgung und gibt direkt die `3xx`-Antwort zurück.

## Modulstruktur

- `src/client.rs`: Client, Builder, Request und Response, Default-Client und Protokoll-Dispatch.
- `src/mid.rs`: `AsyncFn`-Middleware, `Next`, `pipe`, `Middleware` sowie Retry, Timeout und Header-Injektion.
- `src/auth.rs`: URL-Parsing und 24-Byte-Inline-Authority.
- `src/pool.rs`: Idle-Connection-Pool mit Site- und Gesamtkontrollen sowie Recycling-Hook.
- `src/h1.rs`: HTTP/1.1-Message-Scanning, Header-Parsing, Chunked-Decoding und Request-Encoding.
- `src/hpack.rs`: RFC 7541 statische Tabelle, normkonformes Huffman-Coding und 4-kB-dynamische Tabelle.
- `src/h2.rs`: RFC 9113 Frame-Coding/Decoding, bidirektionale Flow-Kontrolle, Stream-Zustandsmaschine und Connection-Einstiegspunkt.
- `src/error.rs`: Unified `ReqError`, Abhängigkeitsfehler werden transparent weitergereicht.
- `tests/client.rs`: End-to-End-Fallbeispiele für HTTP/1.1, HTTP/2, Datei-Upload, Redirects, JSON, Middleware, Default-Client und TLS.
- `tests/h2.rs`: HPACK-Codecs, Frame-Zustandsmaschine, Flow-Kontrolle, Cancel- und Wakeup-Regressionstests.
- `tests/miri_mem.rs`: Cancel, Partial-Packet-Retry, Hundert-Stream-Cancel, Recycling-Nullausgleich und Tausend-Verbindungen-Dichte-Audit.

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Der Simulationsanteil von `tests/miri_mem.rs` läuft unter Miris Tree Borrows und strikter Provenance-Prüfung; der echte Loopback-Anteil baut auf Linux und macOS eintausend Keep-Alive-Verbindungen auf, gibt `ktls_cnt`, `user_tls_size`, `rss_delta_kb` und `kb_per_conn` aus und verifiziert, dass die Descriptor-Anzahl zum Ausgangspunkt zurückkehrt. Unter Linux mit aktiviertem `ktls` und geladenem `tls`-Kernelmodul sollte `ktls_cnt` bei 1000 und `user_tls_size` bei 0 liegen; andernfalls fällt das System auf User-Space-TLS zurück, mit einem Speicherverbrauch unter 2 KB pro Verbindung.
