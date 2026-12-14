# hio_srv

hios HTTP-server understøtter som standard HTTP/1.1 og kan aktivere HTTP/2 og HTTP/3 via features.

Anmodningshoveder parses in situ inden for læsevinduet, mens routing og middleware kombineres til generiske typer under kompilering. Svar understøtter både engangsbuffering og streaming. Hver forbindelse forbliver på den kerne, der accepterede den, og anmodningsstien indeholder ingen `Arc`, låse, `dyn`-objekter eller indpakkede futures.

## Kernegenskaber

- Nul-kopi-parsing af anmodningshoveder: Både feltnavne og værdier er byteintervaller inden for læsevinduet og kopieres ikke til `String`; SIMD-scanning, RFC 9110-token-tabeller og chunked-dekodning stammer fra `hio_http1` og deler samme sikkerhedskernel med klienten.
- Streng beskyttelse mod request smuggling: Kombinationen af `Content-Length` og `Transfer-Encoding`, duplikerede længdeangivelser, obs-fold og kontroltegn afvises, og størrelsen samt antallet af anmodningshoveder begrænses.
- Understøtter tomme anmodningslegemer samt anmodningslegemer med `Content-Length` og `Transfer-Encoding: chunked`, som alle afkodes ensartet til `LocalBuf`.
- `H1Conn` kan enten læse anmodningslegemet ind i en `LocalBuf` eller udlevere det blok for blok; `Router`-stien indsamler det fulde anmodningslegeme før distribution, så behandlingsfunktionen altid modtager det komplette indhold.
- Svar understøtter både engangsbuffering og blokvise streamingafspilninger, hvor håndtaget til streamingafspilning er `ChunkTx`.
- `StreamBody::deferred` og `ChunkTx::write_head` understøtter forsinket udskrivning af responsheaders. Den synkrone `ChunkTx::release_head` bruges af `Drop`-vagten, og begge kan implementere en skrivebarriere for headers på et højere niveau.
- Når skrivning til forbindelsen fejler, lukkes kanalen med det samme, `ChunkTx`'s afsendelse giver herefter fejl, og forretningscoroutinen kan straks afbrydes.
- Den generiske `Router` understøtter `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` og `layer`.
- Valgfri `tls`-feature, der gennemfører serverhåndtryk baseret på `hio_tls`.
- Valgfri `h2`-feature, der leverer en HTTP/2-server: HPACK, multiplekserede strømme, flowkontrol, fortolkning af `PRIORITY`, `PING`, `RST_STREAM` og `GOAWAY`.
- Valgfri `h3`-feature, der baseret på `hio_quic` leverer en HTTP/3-server: RFC 9114-rammer, RFC 9204 QPACK, dobbeltstakslustring af både TCP og UDP på samme port samt `Alt-Svc`-opdagelse. Når featuren er deaktiveret, kompileres der ingen HTTP/3- eller QUIC-kode.
- TLS-forbindelser distribueres efter ALPN; klartekstforbindelser prober for h2c-forbindelsens preface, og HTTP/1.1-anmodninger behøver ikke at vente på preface, før de overgives til HTTP/1.1-parseren.
- Strømende HTTP/2-responses fortsætter med at bruge `ChunkTx` og den forsinkede headerbarriere med flowkontrol-bæktryk; når modparten nulstiller strømmen, afbrydes forretningsdelen med det samme.
- Graceful nedlukning via Ctrl+C/SIGTERM-låsen, der leveres af `hio_signal::ShutdownFlag` og `watch_ctrl_c`, hvor der ventes på, at igangværende forbindelser afsluttes inden for udløsningsvinduet.

## Brug

Nedenstående eksempel svarer til `examples/hello.rs`.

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

Dette crate tilbyder kun de eksplicitte modtagerstyrede `Server::on` og `Server::with_listener`. De implicitte `bind` og `with_ctrl_c`, som henter den aktuelle runtime, leveres af facaden [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), så protokollibret undgår omvendt afhængighed af facaden.

## Grænseflade

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; QUIC-endepunktet og QPACK-tabellens parametre for `serve_h3` samt grænsen for antal forbindelser og timeouts tages samlet fra `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` og `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; før headers sendes forsinket, kan `header`, `set_cookie` og `set_status` stadig kaldes.
- `Layer` og `Service`: middlewarekontrakt, der pakker det indre service ind per værdi.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: grænser for requestheaders og requestbody, langvarige forbindelser, timeout for enkeltlæsning, samlet budget for hele headers, udløsningsvindue samt `with_max_stream_limit`; `with_head_timeout` indstiller `head_timeout` som samlet budget for hele headers og begrænser henholdsvis TLS-håndtryk, klartekst HTTP/2-probe, preface efter håndtryk samt fra første headerbyte til fuldstændig requestheader. En enkelt requestheader i HTTP/3 begrænses også af det samme budget; keep-alive-idleventen på etablerede forbindelser begrænses fortsat kun af `read_timeout`.
## Filstruktur

- `src/server.rs`: `Server`-binding, lytning, graceful nedlukning og protokoldistribution.
- `src/router.rs`, `src/layer.rs`: generisk routing, metodekæmping og middleware-lag.
- `src/ctx.rs`, `src/body.rs` og `src/http.rs`: Fælles typer såsom forespørgselssammenhæng, forespørgselstilkrop og HTTP-version.
- `src/response.rs` og `src/write.rs`: Buffering af svar, `StreamBody`, `ChunkTx` og spærring af skrivehoveder.
- `src/h1/`: HTTP/1.1-forbindelser og oversigter over hoveder; ramme-grammatik, feltopdeling og chunked-afkodning stammer fra `hio_http1`, mens `scan.rs` kun indeholder den serverspeciale variant.
- `src/h2/`: HTTP/2-forbindelser og strømtabeller; `conn/` er opdelt i fordeling, rammer, livscyklus, pumpning og tilstand.
- `src/h3/`: HTTP/3-oversigter over hoveder og skrivekorutiner.

## TLS

Når funktionen `tls` er aktiveret, overføres `hio_tls::TlsAcceptor` til `Server::with_tls`. Hvis funktionen ikke er aktiveret, medtages ingen TLS-afhængigheder.

## HTTP/2

Aktiver funktionen `h2`. Standardopbygningen indeholder fortsat kun HTTP/1.1, og hvis funktionen ikke er aktiveret, medtages ingen yderligere afhængigheder.

TLS-forbindelser distribueres efter ALPN: Hvis `h2` aftales, oprettes en HTTP/2-forbindelse; hvis `http/1.1` aftales eller der ikke aftales nogen protokol, oprettes en HTTP/1.1-forbindelse; andre protokoller afbrydes direkte. Serveren angiver listen over understøttede protokoller med en indbygget konstant:

```rust
// Serverkonfigurationen for rustls angiver de ALPN-protokoller, som denne tjeneste understøtter.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Klartekstforbindelser opsøger HTTP/2-forbindelsens forord ved at sammenligne byte for byte og stopper ved den første uoverensstemmelse. Derfor kan korte HTTP/1.1-forespørgsler videresendes til HTTP/1.1-parseren uden at vente på efterfølgende bytes; de bytes, der læses under opsøgningen, videresendes uændrede til parseren.

Når en behandlingsfunktion i en HTTP/2-forespørgsel læser `Version::Http2`, fortsættes der med det samme sæt af `Ctx`, `Router`, `Response`, `StreamBody` og `ChunkTx`. Bufferede svar koderes som én `HEADERS`-ramme og `DATA`-rammer, der begrænses af strømstyring; ved strømmede svar overholdes spærringen af forsinkede hoveder, før hovederne sendes, hvorefter hver datablok opdeles efter modtagerens rammestørrelse samt forbindelsens og strømmens sendvinduer. Hvis modtageren sender `RST_STREAM`, afbrydes strømmen øjeblikkeligt, og næste kald af `ChunkTx::send` fra forretningslogikken returnerer `StreamClosed`. `SrvCfg::with_max_stream_limit` angiver det maksimale antal samtidige strømme, der annonceres eksternt.

Ved nedlukning sender forbindelsen en `GOAWAY` med det første afviste strømnummer, afviser nye strømme og venter på, at de allerede accepterede strømme afsluttes. Når strømtabellen er tømt eller udløbet, afbrydes forbindelsen.

## HTTP/3

Aktivering af funktionen `h3` gør det muligt at tilslutte sig QUIC-overførslen og HTTP/3-protokolstakken; hvis den ikke aktiveres, indeholder opbygningen ingen HTTP/3- eller QUIC-kode.

`Server::serve_h3` binder en UDP-socket til den samme adresse som TCP-luisteren og driver begge overførsler samtidigt. HTTP/1.1- og HTTP/2-forbindelser anvender TCP, mens QUIC-forbindelser anvender UDP og konverteres til HTTP/3-forespørgselsstrømme. De to overførsler deler den samme `Router`, den samme nedlukningsafbryder samt det samme sæt af `Ctx`, `Response`, `StreamBody` og `ChunkTx`: Når en behandlingsfunktion læser `Version::Http3`, er resten af adfærden fuldstændig identisk med HTTP/1.1 og HTTP/2. Spærringen af forsinkede svarhoveder og annulleringssemantikken for strømmede svar tilkropper anvendes fortsat.

Når en af cyklusserne afsluttes, stopper `serve_h3` de øvrige overførsler og returnerer den fejl, der medførte afslutningen. Normal nedlukning og afslutning efter tømming af QUIC returnerer `Ok`.

TLS-konfigurationen for QUIC skal angive `hio_h3::ALPN_H3`. Når en klient via `Alt-Svc` har fået oplysninger om endepunktet, opretter den en UDP-forbindelse til den samme port.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` og `Response::with_alt_svc` tilføjer `Alt-Svc: h3=":PORT"; ma=86400` til svar fra HTTP/1.1, HTTP/2 og HTTP/3. Hvis svaret allerede indeholder et `alt-svc`-felt, bevares den oprindelige værdi; hvis porten er 0, ignoreres feltet. Hvis en reverse proxy afslutter QUIC, kan proxyens egen port overføres.

Når en klient sender `STOP_SENDING` til en svarstrøm, vækkes HTTP/3-skrivekorutinen øjeblikkeligt. Skrivekorutinen kasserer modtagerenden af svarets tilkrop, og næste kald af `ChunkTx::send` fra forretningslogikken returnerer straks `StreamClosed`, så en generator til strømmede RPC'er ikke behøver at vente på en forespørgsel, der aldrig afsluttes.

Under en varm genstart medtager QUIC-endepunktet en generation og et kernenummer i det DCID, som serveren udsteder. eBPF-programmet `SK_REUSEPORT` sender datapakker med korte hoveder fra den gamle generation tilbage til den socket, der besidder dens nøgle, mens nye Initial-pakker følger den aktuelle generation. Når nedlukningsafbryderen udløses, sender det gamle endepunkt en `GOAWAY` med det første afviste strømnummer, afviser nye forespørgsler, fortsætter med at betjene alle allerede accepterede strømme og afslutter, når endepunktet er tømt.
