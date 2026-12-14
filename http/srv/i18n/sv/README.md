# hio_srv

hios HTTP-server, som standard levererar HTTP/1.1 och via features kan aktivera HTTP/2 och HTTP/3.

Requestheaders parsas in-plats inom läsfönstret, routing och middleware kombineras till generiska typer vid kompileringsfas, svar stöder både engångsbuffring och strömskjut. Varje anslutning förblir på den kärna som mottog den, i requestsökvägen förekommer ingen `Arc`, lås, `dyn`-objekt eller inkapslad future.

## Huvuddrag

- Nollkopiering av requestheaders: både fältnamn och värden är bytespann inom läsfönstret, kopieras inte till `String`. SIMD-skanning, RFC 9110 token-tabell och chunked-dekodning hämtas från `hio_http1` och delar samma säkerhetkärna med klienten.
- Strikt skydd mot requestsmyg: nekar samtidig förekomst av `Content-Length` och `Transfer-Encoding`, duplicerade längdvärden, obs-fold, kontrolltecken samt begränsar storlek och antal fält i requestheaders.
- Stödjer tomma request bodies samt request bodies med `Content-Length` eller `Transfer-Encoding: chunked`, alla avkodas enhetligt till `LocalBuf`.
- `H1Conn` kan antingen läsa in en request body till en `LocalBuf` eller producera den block för block. `Router`-sökvägen samlar in hela request bodyn innan distribution, så behandlingsfunktionen alltid får ett komplett innehåll.
- Svar stöder engångsbuffring och chunkad strömskjut, strömsändningshanteren är `ChunkTx`.
- `StreamBody::deferred` och `ChunkTx::write_head` möjliggör fördröjd utförning av responsheaders. Den synkrona `ChunkTx::release_head` avsedd för `Drop`-vakter, och de två kan tillsammans implementera en header-skreibarr i det överliggande lagret.
- Vid fel vid skrivning på anslutningen stängs kanalen omedelbart, `ChunkTx`-sändningen rapporterar direkt ett fel och arbetskorutinen kan avbrytas på en gång.
- Den generiska `Router` stöder `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` och `layer`.
- Valfri `tls`-feature, utför serverhandskakning baserad på `hio_tls`.
- Valfri `h2`-feature, tillhandahåller HTTP/2-server: HPACK, multiplexerade strömmar, flödeskontroll, `PRIORITY`-parsing, `PING`, `RST_STREAM` och `GOAWAY`.
- Valfri `h3`-feature, tillhandahåller HTTP/3-server baserad på `hio_quic`: RFC 9114-ramer, RFC 9204 QPACK, dubbel TCP- och UDP-stack på samma port samt `Alt-Svc`-upptäckt. När featuren inaktiveras kompileras ingen HTTP/3- eller QUIC-kod.
- TLS-anslutningar distribueras enligt ALPN. Klartextanslutningar utforskar först h2c-anslutningsprefixet, HTTP/1.1-förfrågningar kan skickas direkt till HTTP/1.1-parsern utan att vänta på prefixet.
- HTTP/2-strömsvar återanvänder `ChunkTx` och fördröjd headerbarr, med flödeskontrollbaserad backpressure. När motparten återställer en ström avbryts arbetslogiken omedelbart.
- Graceful nedstängning via Ctrl+C/SIGTERM-lås som tillhandahålls av `hio_signal::ShutdownFlag` och `watch_ctrl_c`, väntar på att pågående anslutningar avslutas inom ett tömningsfönster.

## Användning

Följande exempel motsvarar `examples/hello.rs`.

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

Denna crate tillhandahåller endast de explicita, mottagarstyrda `Server::on` och `Server::with_listener`. De implicita, körtidsbaserade `bind` och `with_ctrl_c` tillhandahålls av fasaden [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), för att undvika att protokollpaketet får ett omvänt beroende till fasaden.

## Gränssnitt

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`. `serve_h3` QUIC-endpoint och QPACK-tabellparametrar, anslutningsgränser och timeouts hämtas enhetligt från `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` och `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`. Innan fördröjd headersändning kan `header`, `set_cookie` och `set_status` fortfarande anropas.
- `Layer` och `Service`: middleware-avtal, omsluter den inre tjänsten per värde.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: övre gränser för requestheaders och request bodies, persistenta anslutningar, timeout för enskilda läsningar, total budget för alla headers, tömningsfönster och `with_max_stream_limit`. `with_head_timeout` ställer in `head_timeout`, den totala headerbudgeten, som begränsar TLS-handskakning, upptäckt av klartext-HTTP/2, preface efter handskakning samt tiden från första headerbyte till komplett request header. En enda request header i HTTP/3 omfattas av samma budget. Keep-alive-väntan på etablerade anslutningar begränsas fortfarande endast av `read_timeout`.
## Filstruktur

- `src/server.rs`: `Server`-bindning, lyssnande, graceful nedstängning och protokollfördelning.
- `src/router.rs`, `src/layer.rs`: generisk routing, metodmatchning och middleware-lager.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: gemensamma typer för begärandekontext, begärandenbody och HTTP-versioner m.fl.
- `src/response.rs`, `src/write.rs`: buffrade respons, `StreamBody`, `ChunkTx` och skrivbarriärer för huvuden.
- `src/h1/`: HTTP/1.1-anslutningar och huvudvyer; ramgrammatik, fältuppdelning och chunkad avkodning kommer från `hio_http1`, medan `scan.rs` endast behåller server-specifika specialiseringar.
- `src/h2/`: HTTP/2-anslutningar och strömtabeller; `conn/` är uppdelat i distribution, ramar, livscykel, pumpning och tillstånd.
- `src/h3/`: HTTP/3-huvudvyer och skrivkorutiner.

## TLS

När funktionen `tls` är aktiverad skickas `hio_tls::TlsAcceptor` till `Server::with_tls`. Om den inte är aktiverad inkluderas inga TLS-beroenden.

## HTTP/2

Aktivera funktionen `h2`. Standardbyggningen innehåller fortfarande endast HTTP/1.1, och inga ytterligare beroenden läggs till om funktionen inte är aktiverad.

TLS-anslutningar distribueras enligt ALPN: om `h2` förhandlas fram används en HTTP/2-anslutning, om `http/1.1` förhandlas fram eller ingen protokollförhandling sker används HTTP/1.1, och andra protokoll stängs direkt. Servern deklarerar listan över stödda protokoll med en inbyggd konstant:

```rust
// Rustls-serverkonfigurationen listar de ALPN-protokoll som denna tjänst stöder.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Klartextanslutningar detekterar HTTP/2:ans anslutningsprefix genom att jämföra byte för byte och stoppar vid första oenigheten. Därför behöver korta HTTP/1.1-begäranden inte vänta på efterföljande bytes utan skickas direkt till HTTP/1.1-parsern. De bytes som lästs under detekteringen spelas upp oförändrade till parsern.

När en hanteringsfunktion i en HTTP/2-begäran läser `Version::Http2` fortsätter den att använda samma uppsättning `Ctx`, `Router`, `Response`, `StreamBody` och `ChunkTx`. En buffrad respons kodas som en `HEADERS`-ram och `DATA`-ramar som begränsas av flödeskontroll. En strömmad respons följer dröjsättsbarriären för huvuden innan huvuden skickas och därefter delas varje datablock upp enligt mottagarens ramstorlek samt sändningsfönstren på både kopplings- och strömnivå. När mottagaren skickar `RST_STREAM` avbryts strömmen omedelbart och nästa anrop till `ChunkTx::send` på affärs sidan returnerar `StreamClosed`. `SrvCfg::with_max_stream_limit` anger den publicerade övre gränsen för parallella strömmar.

Vid avstängning skickar anslutningen en `GOAWAY` med det första avvisade strömningsnumret, avvisar nya strömmar och väntar till accepterade strömmar är slutförda; anslutningen stängs när strömtabellen är tömd eller när tömningsfönstret har löpt ut.

## HTTP/3

Aktivering av `h3`-egenskapen gör det möjligt att ansluta QUIC-överföring och HTTP/3-protokollstack; när den inte är aktiverad innehåller bygget ingen HTTP/3- eller QUIC-kod.

`Server::serve_h3` binder en UDP-sockel på samma adress som TCP-lyssnaren och driver båda överföringslagarna samtidigt. HTTP/1.1- och HTTP/2-anslutningar går via TCP, QUIC-anslutningar via UDP och konverteras till HTTP/3-begärringsströmmar. Båda överföringslagen delar samma `Router`, samma avstängningsomkopplare samt samma uppsättning `Ctx`, `Response`, `StreamBody` och `ChunkTx`: hanteringsfunktionen läser `Version::Http3` och övrigt beteende är helt identiskt med HTTP/1.1 och HTTP/2. Dröjsatta respunshuvuden och strömmade responskroppar följer samma skrivebarriär för huvuden och semsantik för avbrytning.

När någon av slingorna slutar stoppar `serve_h3` de övriga överföringarna och returnerar felet som orsakade avslutningen. Normal avstängning och slutförd QUIC-tömning returnerar `Ok`.

TLS-konfigurationen för QUIC måste ange `hio_h3::ALPN_H3`. När klienten får kännedom om ändpunkten via `Alt-Svc` ansluter den via UDP till samma port.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` och `Response::with_alt_svc` lägger till `Alt-Svc: h3=":PORT"; ma=86400` till HTTP/1.1-, HTTP/2- och HTTP/3-responser. Om responsen redan innehåller ett `alt-svc`-fält behålls det ursprungliga värdet, och om porten är 0 ignoreras det. Om en reverse proxy terminerar QUIC, räcker det att ange proxyns egen port.

När klienten skickar `STOP_SENDING` till en responsström vaknas HTTP/3-skrivercoroutinen omedelbart. Skrivercoroutinen kastas mottagarsidan av responskroppen, nästa anrop till `ChunkTx::send` på affärs sidan returnerar omedelbart `StreamClosed`, och strömmade RPC-generatorer behöver inte vänta på en begäran som aldrig kommer att slutföras.

Vid varm omstart bär QUIC-ändpunkten generation och kärnnummer i den serverutdelade DCID:en. eBPF-programmet för `SK_REUSEPORT` skickar korta huvudpaket från äldre generationer tillbaka till den sockel som håller deras nyckel, medan nya Initial-paket följer den aktuella generationen. När avstängningsomkopplaren utlöses skickar den gamla ändpunkten en `GOAWAY` med det första avvisade strömningsnumret, avvisar nya begäranden, fortsätter att servera alla accepterade strömmar och slutar när ändpunkten är tömd.
