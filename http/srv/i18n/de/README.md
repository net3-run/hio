# hio_srv

HTTP-Server von hio; standardmäßig bereitgestellt über HTTP/1.1, mit aktivierbaren HTTP/2- und HTTP/3-Features.

Anfragekopfzeilen werden in-place im Lesebereich analysiert; Routing und Middleware werden zur Compile-Zeit zu generischen Typen komponiert; Antworten unterstützen Pufferung und Streaming. Jede Verbindung bleibt auf dem Core, der sie akzeptiert hat; im Anfragepfad gibt es keine `Arc`, keine Sperren, keine `dyn`-Objekte und keine boxed Futures.

## Kernfunktionen

- Zero-Copy-Header-Analyse: Feldnamen und -werte sind Byte-Spans im Lesebereich und werden nicht in `String` kopiert; SIMD-Scans, RFC-9110-Token-Tabellen und Chunked-Decoding stammen aus `hio_http1` und teilen sich mit dem Client dieselbe sichere Kernimplementierung.
- Strenger Schutz vor Request Smuggling: Ablehnung von gleichzeitiger Verwendung von `Content-Length` und `Transfer-Encoding`, doppelten Längen, obs-fold und Steuerzeichen; Begrenzung der Header-Größe und -feldanzahl.
- Unterstützung leerrer Request-Bodies sowie `Content-Length`- und `Transfer-Encoding: chunked`-Request-Bodies; einheitliche Dekodierung in `LocalBuf`.
- `H1Conn` kann den Anfragekörper in ein `LocalBuf` laden oder ihn blockweise ausgeben; `Router`-Pfade sammeln den vollständigen Anfragekörper vor der Weitergabe zusammen, sodass die Handler immer den vollständigen Inhalt erhalten.
- Antworten unterstützen sowohl Puffern in einem Zug als auch blockweises Streaming; der Streaming-Sende-Handle ist `ChunkTx`.
- `StreamBody::deferred` und `ChunkTx::write_head` unterstützen das verzögerte Schreiben der Antwortköpfe; das synchrone `ChunkTx::release_head` dient `Drop`-Guardien, und beide ermöglichen auf höherer Ebene eine Header-Schreibbarriere.
- Bei einem Schreibfehler der Verbindung wird der Kanal sofort geschlossen, `ChunkTx` meldet umgehend einen Fehler, und die Geschäftskoroutine kann sofort abgebrochen werden.
- Der generische `Router` unterstützt `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` und `layer`.
- Optionales `tls`-Feature, das den Server-Handshake auf Basis von `hio_tls` durchführt.
- Optionales `h2`-Feature, das einen HTTP/2-Server bereitstellt: HPACK, Multiplexing-Ströme, Flusskontrolle, `PRIORITY`-Parsing, `PING`, `RST_STREAM` und `GOAWAY`.
- Optionales `h3`-Feature, das auf Basis von `hio_quic` einen HTTP/3-Server bereitstellt: RFC-9114-Rahmen, RFC-9204-QPACK, Dual-Stack-Listen auf demselben Port für TCP und UDP sowie `Alt-Svc`-Entdeckung. Wenn dieses Feature deaktiviert ist, wird weder HTTP/3- noch QUIC-Code kompiliert.
- TLS-Verbindungen werden anhand von ALPN zugewiesen; Klartext-Verbindungen prüfen zunächst die h2c-Verbindungspreface, und HTTP/1.1-Anfragen können dem HTTP/1.1-Parser übergeben werden, ohne auf die Preface warten zu müssen.
- HTTP/2-Streaming-Antworten nutzen weiterhin `ChunkTx` und die verzögerte Header-Barriere mit Flusskontroll-Backpressure; wenn die Gegenparty den Stream zurücksetzt, wird die Anwendung sofort abgebrochen.
- Geordnetes Herunterfahren über den Ctrl+C/SIGTERM-Latch, der von `hio_signal::ShutdownFlag` und `watch_ctrl_c` bereitgestellt wird; dabei wird auf das Ende in Bearbeitung befindlicher Verbindungen innerhalb des Drain-Fensters gewartet.

## Verwendung

Die folgenden Beispiele entsprechen `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

Dieses Crate stellt ausschließlich die explizit auf Empfang gesteuerten `Server::on` und `Server::with_listener` bereit. Die impliziten `bind` und `with_ctrl_c` für die aktuelle Runtime werden von der Fassade [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md) bereitgestellt, um eine umgekehrte Abhängigkeit des Protokollpakets von der Fassade zu vermeiden.

## Schnittstelle

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; QUIC-Endpunkt- und QPACK-Tabelle-Parameter für `serve_h3`; Verbindungsgrenzen und Timeouts werden einheitlich aus `SrvCfg` übernommen.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` und `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; vor dem verzögerten Header-Schreiben können weiterhin `header`, `set_cookie` und `set_status` aufgerufen werden.
- `Layer` und `Service`: Middleware-Vertrag, der den inneren Service per Wert umschließt.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: Obergrenzen für Anfragekopf und -körper, Keep-Alive, Einzel-Lesetimeout, Gesamtbudget für den Kopf, Drain-Fenster und `with_max_stream_limit`; `with_head_timeout` setzt das `head_timeout`-Gesamtbudget für den Kopf, das den TLS-Handshake, die Klartext-HTTP/2-Erkundung, die Preface nach dem Handshake sowie von der ersten Kopfbyte bis zum vollständigen Anfragekopf begrenzt; HTTP/3-Anfrageköpfe unterliegen demselben Budget; die Keep-Alive-Idle-Wartezeit auf etablierten Verbindungen wird weiterhin ausschließlich durch `read_timeout` begrenzt.
## Dateistruktur

- `src/server.rs`: `Server`-Bindung, Listen, geordnetes Herunterfahren und Protokollverteilung.
- `src/router.rs`, `src/layer.rs`: Generisches Routing, Methodeneinordnung und Middleware-Schichten.
- Gemeinsame Typen wie Request-Kontext, Request-Body und HTTP-Versionen.
- Gebufferte Antworten, `StreamBody`, `ChunkTx` und die Header-Schreib-Barriere.
- HTTP/1.1-Verbindungen und Header-Ansichten; Frame-Grammatik, Feldaufteilung und chunked-Decoding stammen aus `hio_http1`, `scan.rs` behält nur die serverseitige Spezialisierung bei.
- HTTP/2-Verbindungen und Stream-Tabellen; `conn/` ist nach_dispatch, Frames, Lebenszyklus, Pump und Zustand aufgeteilt.
- HTTP/3-Header-Ansichten und Write-Coroutinen.

## TLS

Wenn das `tls`-Feature aktiviert ist, wird `hio_tls::TlsAcceptor` an `Server::with_tls` übergeben. Ohne Aktivierung werden keine TLS-Abhängigkeiten eingeführt.

## HTTP/2

Das `h2`-Feature aktivieren. Der Standard-Build enthält weiterhin nur HTTP/1.1; ohne Aktivierung werden keine zusätzlichen Abhängigkeiten hinzugefügt.

TLS-Verbindungen werden über ALPN verteilt: Die Aushandlung von `h2` führt in eine HTTP/2-Verbindung, `http/1.1` oder keine protokoll-Aushandlung in HTTP/1.1, andere Protokolle werden sofort geschlossen. Der Server erklärt seine unterstützte Protokollliste über eine eingebaute Konstante:

```rust
// Die rustls-Serverkonfiguration listet die von diesem Dienst unterstützten ALPN-Protokolle.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Klar-text-Verbindungen prüfen die HTTP/2-Verbindungspräambel Byte für Byte und stoppen beim ersten Nichtübereinstimmung, sodass kurze HTTP/1.1-Anfragen ohne Warten auf weitere Bytes an den HTTP/1.1-Parser übergeben werden; während der Erkennung gelesene Bytes werden diesem Parser unverändert zurückgespielt.

Handler-Funktionen lesen `Version::Http2` in HTTP/2-Anfragen und setzen dieselben `Ctx`, `Router`, `Response`, `StreamBody` und `ChunkTx` weiter ein. Gebufferte Antworten werden als ein `HEADERS`-Frame und an Flow-Control gebundene `DATA`-Frames kodiert; Streaming-Antworten respektieren vor dem Senden der Headers die verzögerte Header-Barriere und teilen anschließend jedes Datenblock anhand der Gegenstellen-Frame-Größe sowie der zweistufigen Sendefenster (Verbindung und Stream) auf. Sendet die Gegenseite `RST_STREAM`, wird der Stream sofort abgebrochen und der nächste `ChunkTx::send` auf der Anwendungseebene liefert `StreamClosed`. `SrvCfg::with_max_stream_limit` legt das nach außen gemeldete Limit für parallele Streams fest.

Beim Herunterfahren sendet die Verbindung ein `GOAWAY` mit der ersten abgelehnten Stream-ID, lehnt neue Streams ab und wartet auf den Abschluss bereits akzeptierter Streams; die Verbindung wird geschlossen, wenn die Stream-Tabelle leer ist oder das Drain-Fenster abläuft.

## HTTP/3

Das Aktivieren des `h3`-Features integriert den QUIC-Transport und den HTTP/3-Protokoll-Stack; ohne Aktivierung enthält der Build keinen HTTP/3- oder QUIC-Code.

`Server::serve_h3` bindet einen UDP-Socket auf derselben Adresse wie der TCP-Listener und steuert beide Transporte gleichzeitig. HTTP/1.1- und HTTP/2-Verbindungen laufen über TCP, QUIC-Verbindungen über UDP und werden in HTTP/3-Request-Streams umgewandelt. Beide Transporte teilen sich denselben `Router`, denselben Shutdown-Schalter sowie dieselben `Ctx`, `Response`, `StreamBody` und `ChunkTx`: Handler-Funktionen lesen `Version::Http3`, das übrige Verhalten ist identisch mit HTTP/1.1 und HTTP/2. Verzögerte Response-Header und Streaming-Response-Body folgen denselben Header-Schreib-Barriere- und Abbruch-Regeln.

Endet ein beliebiger Loop, stoppt `serve_h3` die übrigen Transporte und liefert den Fehler, der das Beenden verursacht hat. Normales Herunterfahren und abgeschlossener QUIC-Drain liefern `Ok`.

Die TLS-Konfiguration für QUIC muss `hio_h3::ALPN_H3` auflisten. Hat ein Client den Endpunkt über `Alt-Svc` erfahren, verbindet er denselben Port über UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` und `Response::with_alt_svc` fügen HTTP/1.1-, HTTP/2- und HTTP/3-Antworten `Alt-Svc: h3=":PORT"; ma=86400` hinzu. Existiert bereits ein `alt-svc`-Feld, bleibt der ursprüngliche Wert erhalten; ein Port von 0 wird ignoriert. Wenn ein Reverse-Proxy QUIC terminiert, wird einfach der eigene Port des Proxys übergeben.

Sendet ein Client `STOP_SENDING` auf einem Response-Stream, wird die HTTP/3-Write-Coroutine sofort aufgeweckt. Die Write-Coroutine verwirft den Response-Body-Empfänger, der nächste `ChunkTx::send` auf der Anwendungseebene liefert umgehend `StreamClosed`, sodass Streaming-RPC-Generatoren nicht auf eine Anfrage warten müssen, die nie abgeschlossen wird.

Während eines Hot-Restarts enthält die vom Server ausgestellte DCID eine Generation und eine Kern-Nummer. Das eBPF-`SK_REUSEPORT`-Programm leitet Short-Header-Pakete der alten Generation an den Socket zurück, der den zugehörigen Schlüssel hält; neue Initial-Pakete folgen der aktuellen Generation. Wird der Shutdown-Schalter ausgelöst, sendet der alte Endpunkt ein `GOAWAY` mit der ersten abgelehnten Stream-ID, lehnt neue Anfragen ab, bedient alle akzeptierten Streams weiter und beendet sich nach dem vollständigen Drain des Endpunkts.
