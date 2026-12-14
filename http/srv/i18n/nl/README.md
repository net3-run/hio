# hio_srv

hio HTTP-server, biedt standaard HTTP/1.1 en kan HTTP/2 en HTTP/3 inschakelen via features.

Requestheaders worden ter plekke geparseerd binnen het leesvenster; routing en middleware worden op compile-tijd samengevoegd tot generieke types. Responses ondersteunen zowel buffering in één keer als gestreamde push. Elke verbinding blijft op de core die deze heeft aanvaard; in het requestpad komen geen `Arc`, locks, `dyn`-objecten of ingepakte futures voor.

## Kernkenmerken

- Zero-copy parsing van requestheaders: zowel veldnamen als -waarden zijn byte-ranges binnen het leesvenster en worden niet naar `String` gekopieerd. SIMD-scanning, de RFC 9110-token-tabel en chunked-decodering komen uit `hio_http1` en delen dezelfde beveiligingskernel als de client.
- Strikte bescherming tegen request smuggling: het combineren van `Content-Length` en `Transfer-Encoding`, dubbele lengtes, obs-fold en besturingskarakters worden geweigerd. De grootte van de headers en het aantal velden worden beperkt.
- Ondersteunt lege request bodies, `Content-Length`-bodies en `Transfer-Encoding: chunked`-bodies, die allemaal worden gedecodeerd tot een `LocalBuf`.
- `H1Conn` kan de request body in een `LocalBuf` lezen of blok voor blok produceren. Het pad van de `Router` verzamelt de volledige request body voordat deze wordt gedistribueerd; de verwerkingsfunctie ontvangt altijd de complete inhoud.
- Responses ondersteunen zowel éénmalige buffering als gestroomde aflevering in chunks; de stroomsendhandler is `ChunkTx`.
- `StreamBody::deferred` en `ChunkTx::write_head` ondersteunen het uitstellen van het uitsturen van response-headers; de synchrone `ChunkTx::release_head` is bedoeld voor de `Drop`-guard. Samen kunnen ze op een hoger niveau een schrijfheaderbarrière implementeren.
- Als het schrijven naar een verbinding mislukt, wordt het kanaal onmiddellijk gesloten; het verzenden via `ChunkTx` meldt daarop direct een fout en de zakelijke co-routine kan meteen worden geannuleerd.
- De generieke `Router` ondersteunt `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` en `layer`.
- Optionele `tls`-feature die de server-side TLS-handshak voltooit via `hio_tls`.
- Optionele `h2`-feature die een HTTP/2-server biedt: HPACK, gemultiplexte stromen, stromingsbeheer, `PRIORITY`-ontlezing, `PING`, `RST_STREAM` en `GOAWAY`.
- Optionele `h3`-feature die via `hio_quic` een HTTP/3-server biedt: RFC 9114-fraames, RFC 9204 QPACK, dubbelstack-luisteren op TCP en UDP op hetzelfde poortnummer, en `Alt-Svc`-detectie. Wanneer deze feature is uitgeschakeld, wordt geen enkele HTTP/3- of QUIC-code gecompileerd.
- TLS-verbindingen worden via ALPN gerouteerd; plaintext-verbindingen controleren eerst de h2c-connectiepreface. HTTP/1.1-verzoeken worden zonder op de preface te wachten direct aan de HTTP/1.1-parser doorgegeven.
- HTTP/2-gestreamde responses gebruiken `ChunkTx` en de uitgestelde headerbarrière, met backpressure via stromingsbeheer; wanneer de tegenpartij de stroom reset, wordt de zakelijke zijde onmiddellijk gestopt.
- Een gegleide shutdown via het Ctrl+C/SIGTERM-sluitvel dat door `hio_signal::ShutdownFlag` en `watch_ctrl_c` wordt aangeboden, met afwachten dat lopende verbindingen binnen het afloopvenster zijn afgerond.

## Gebruik

Het onderstaande voorbeeld komt overeen met `examples/hello.rs`.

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

Deze crate biedt alleen de expliciet ontvangersgedreven `Server::on` en `Server::with_listener`. De impliciete `bind` en `with_ctrl_c` die de huidige runtime opvragen, worden aangeboden door de voorgevel [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), zodat het protocolpakket geen omgekeerde afhankelijkheid van de voorgevel krijgt.

## Interface

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; QUIC-eindpunt- en QPACK-tabelparameters voor `serve_h3`; verbindingsslimiet en time-out worden uniform uit `SrvCfg` gehaald.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` en `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; vóór het uitgestelde uitsturen van headers kunnen `header`, `set_cookie` en `set_status` nog worden aangeroepen.
- `Layer` en `Service`: het middleware-contract; verpakt de binnendienst per waarde.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: limieten voor request-headers en request-body, persistente verbindingen, time-out per leesbewerking, totaal budget voor de volledige header, afloopvenster en `with_max_stream_limit`; `with_head_timeout` stelt het `head_timeout`-totaalbudget in, dat respectievelijk de TLS-handshak, de plaintext-HTTP/2-detectie, de preface na de handshak en de periode van het eerste headerbyte tot de volledige request-header beperkt; een HTTP/3-request-header valt eveneens onder dit budget; de keep-alive-afwachtijd op een gevestigde verbinding wordt uitsluitend beperkt door `read_timeout`.
## Bestandsindeling

- `src/server.rs`: binding, luisteren, gegleide shutdown en protocolfanout voor `Server`.
- `src/router.rs` en `src/layer.rs`: generieke routing, methodematching en middleware-lagen.
- `src/ctx.rs`, `src/body.rs` en `src/http.rs`: algemene typen zoals requestcontext, requestbody en HTTP-versie.
- `src/response.rs` en `src/write.rs`: gebufferde responses, `StreamBody`, `ChunkTx` en de header-schrijfbarrière.
- `src/h1/`: HTTP/1.1-verbindingen en headerweergaven; de frame-indelingsgrammatica, veldsegmentatie en chunked-decodering komen uit `hio_http1`, `scan.rs` behoudt alleen de serverspecifieke onderdelen.
- `src/h2/`: HTTP/2-verbindingen en stroomtabellen; `conn/` is opgedeeld in dispatching, frames, levenscyclus, pomp en status.
- `src/h3/`: HTTP/3-headerweergaven en schrijfcoroutines.

## TLS

Schakel de `tls`-feature in en geef `hio_tls::TlsAcceptor` door aan `Server::with_tls`. Als de feature niet is ingeschakeld, worden geen TLS-afhankelijkheden geïntroduceerd.

## HTTP/2

Schakel de `h2`-feature in. De standaardbuild bevat nog steeds alleen HTTP/1.1; als de feature niet is ingeschakeld, worden er geen extra afhankelijkheden toegevoegd.

TLS-verbindingen worden op basis van ALPN gerouteerd: bij onderhandeling van `h2` wordt een HTTP/2-verbinding geopend, bij `http/1.1` of zonder protocolonderhandeling wordt HTTP/1.1 gebruikt, en andere protocollen worden direct gesloten. De server verklaart de lijst met ondersteunde protocollen via ingebouwde constanten:

```rust
// De rustls-serverconfiguratie vermeldt de ALPN-protocollen die door deze service worden ondersteund.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Onversleutelde verbindingen detecteren de HTTP/2-verbindingpreambule door byte voor byte te vergelijken en te stoppen bij de eerste mismatch. Hierdoor kunnen korte HTTP/1.1-verzoeken direct aan de HTTP/1.1-parser worden doorgegeven zonder te wachten op volgende bytes; de tijdens de detectie gelezen bytes worden ongewijzigd aan die parser teruggegeven.

Wanneer de verwerkingsfunctie in een HTTP/2-verzoek `Version::Http2` leest, blijven dezelfde `Ctx`, `Router`, `Response`, `StreamBody` en `ChunkTx` in gebruik. Gebufferde responses worden gecodeerd als één `HEADERS`-frame en door flow control beperkte `DATA`-frames; bij gestreamde responses wordt vóór het verzenden van headers de header-schrijfbarrière nageleefd. Daarna wordt elk datablok opgesplitst op basis van de framegrootte van de tegenpartij en de verzendvensters op verbindings- en stroomniveau. Als de tegenpartij `RST_STREAM` verstuurt, wordt de stroom onmiddellijk afgebroken en geeft de volgende `ChunkTx::send` aan de businesslaag `StreamClosed` terug. `SrvCfg::with_max_stream_limit` stelt de extern gepubliceerde limiet voor gelijktijdige stromen in.

Bij het afsluiten zendt de verbinding een `GOAWAY` met het eerste geweigerde stroomnummer, weigert nieuwe stromen en wacht tot de geaccepteerde stromen zijn voltooid; de verbinding wordt gesloten nadat de stroomtabel is geleegd of de uitspoeltijd is verstreken.

## HTTP/3

Door de `h3`-feature in te schakelen wordt de QUIC-transport en HTTP/3-protocolstack aangesloten; bij niet ingeschakeld bevat de build geen enkele HTTP/3- of QUIC-code.

`Server::serve_h3` bindt een UDP-socket aan hetzelfde adres als de TCP-luisteraar en stuurt beide transports tegelijk aan. HTTP/1.1- en HTTP/2-verbindingen verlopen via TCP, QUIC-verbindingen via UDP en worden omgezet in HTTP/3-verzoekstromen. Beide transports delen dezelfde `Router`, dezelfde afsluitschakelaar en dezelfde `Ctx`, `Response`, `StreamBody` en `ChunkTx`: de verwerkingsfunctie leest `Version::Http3` en het overige gedrag is volledig identiek aan HTTP/1.1 en HTTP/2. Vertraagde responsheaders en gestreamde responslichamen gebruiken dezelfde schrijfbarrière en annuleringssemantiek.

Aan het einde van elke lus stopt `serve_h3` de overige transports en geeft de fout terug die het einde heeft veroorzaakt. Een normale afsluiting en het voltooien van het uitspoven van QUIC geven `Ok` terug.

De TLS-configuratie voor QUIC moet `hio_h3::ALPN_H3` opsommen. De client vernimt het eindpunt via `Alt-Svc` en maakt daarna via UDP verbinding met dezelfde poort.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` en `Response::with_alt_svc` voegen voor HTTP/1.1-, HTTP/2- en HTTP/3-responsen `Alt-Svc: h3=":PORT"; ma=86400` toe. Als de respons al een `alt-svc`-veld bevat, blijft de oorspronkelijke waarde behouden; een poortwaarde van 0 wordt genegeerd. Als een reverse proxy QUIC beëindigt, kan men gewoon de eigen poort van de proxy doorgeven.

Als de client `STOP_SENDING` naar een responsstroom stuurt, wordt de HTTP/3-schrijfcoroutine onmiddellijk gewekt. De schrijfcoroutine verwerpt de ontvanger van het responslichaam, en de volgende `ChunkTx::send` aan de applicatielzijde geeft onmiddellijk `StreamClosed` terug, zodat de gestreamde RPC-generator niet hoeft te wachten op een verzoek dat nooit zal worden voltooid.

Tijdens een hot-restart bevat de door de server uitgegeven DCID van het QUIC-eindpunt het generatie- en kernalnummer. Het eBPF `SK_REUSEPORT`-programma stuurt pakketten met korte headers van een oudere generatie terug naar de socket die de bijbehorende sleutel bezit, terwijl nieuwe Initial-pakketten de huidige generatie volgen. Nadat de afsluitschakelaar is geactiveerd, zendt het oude eindpunt een `GOAWAY` met het eerste geweigerde stroomnummer, weigert nieuwe verzoeken en blijft alle geaccepteerde stromen bedienen totdat het eindpunt is geleegd en afsluit.
