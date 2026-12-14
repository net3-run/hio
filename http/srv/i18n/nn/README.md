# hio_srv

HTTP-tjenarsida i hio, som standard HTTP/1.1, og kan aktivere HTTP/2 og HTTP/3 via funksjonar.

Førespurnadshovudet blir analysert på staden innanfor lesevindauget, medan ruting og mellomvare blir kombinerte til ein generisk type under kompilering. Svar støttar både buffring i eitt steg og strøyming. Kvar tilkopling blir verande på kjernen som tok imot henne, og førespurnadsstien inneheld verken `Arc`, lås, `dyn`-objekt eller innpakka futures.

## Hovudtrekk

- Kopieringsfri analyse av førespurnadshovud: Både feltname og verdiar er byteintervall innanfor lesevindauget og blir ikkje kopierte til `String`. SIMD-skanning, token-tabellen frå RFC 9110 og chunka dekoding kjem frå `hio_http1` og deler same tryggleiksmodul med klienten.
- Strengt vern mot førespurnadssmuggling: Avviser samverknad mellom `Content-Length` og `Transfer-Encoding`, dupliserte lengder, obs-fold og kontrollteikn, og avgrensar storleiken på førespurnadshovudet og talet på felt.
- Støttar tomme førespurnadsbodyar, bodyar med `Content-Length` og bodyar med `Transfer-Encoding: chunked`, som alle blir dekoda til `LocalBuf`.
- `H1Conn` kan anten lese heile førespurnadsbodyen inn i ein `LocalBuf` eller levere han blokk for blokk. `Router`-stien samlar inn heile bodyen før distribusjon, slik at handteringsfunksjonen alltid får eit komplett innhald.
- Svar støttar både buffring i eitt steg og chunka strøyming. Handtaket for strøyming er `ChunkTx`.
- `StreamBody::deferred` og `ChunkTx::write_head` støttar forsinka sending av svarhovudet. Den synkrone `ChunkTx::release_head` er meint for bruk med `Drop`-vernarar, og dei to kan saman implementere ein sperre for sending av hovudet på eit høgare nivå.
- Når skrivinga til tilkoplinga mislykkast, blir kanalen stengd med ein gong. Sendinga via `ChunkTx` feilar då straks, slik at forretningskorutinen kan avbrytast med det same.
- Den generiske `Router`-en støttar `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` og `layer`.
- Den valfrie `tls`-funksjonen utfører handskakinga på tjenarsida med `hio_tls`.
- Den valfrie `h2`-funksjonen tilbyr ein HTTP/2-tjenar med HPACK, fleirbrukarstrøymar, flytkontroll, analyse av `PRIORITY`, `PING`, `RST_STREAM` og `GOAWAY`.
- Den valfrie `h3`-funksjonen tilbyr ein HTTP/3-tjenar basert på `hio_quic`: rammar frå RFC 9114, QPACK frå RFC 9204, dobbelstavslytting på same port for TCP og UDP, og oppdaging via `Alt-Svc`. Dersom denne funksjonen er slått av, blir ingen HTTP/3- eller QUIC-kode kompilert.
- TLS-tilkoplingar blir distribuerte etter ALPN. Klarteksttilkoplingar undersøker først etter h2c-tilkoplingsprefikset, og HTTP/1.1-førespurnader kan sendast til HTTP/1.1-analyseraren utan å vente på prefikset.
- Strøymingssvar i HTTP/2 nyttar framleis `ChunkTx` og den forsinka hovudsperra, med mottrykk basert på flytkontroll. Når motparten avbryt ein strøym, blir handteringa på forretningsida stansa med ein gong.
- Den grasiøse nedstenginga blir handsama via sperra for Ctrl+C/SIGTERM som blir levert gjennom `hio_signal::ShutdownFlag` og `watch_ctrl_c`, medan pågåande tilkoplingar får avslutte innanfor tømmevindauget.

## Bruk

Dømet nedanfor svarar til `examples/hello.rs`.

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

Dette crate-et tilbyr berre dei eksplisitte, mottaksdrivne metodane `Server::on` og `Server::with_listener`. Dei implisitte metodane `bind` og `with_ctrl_c`, som hentar den noverande køyretida, blir tilbydde av grensesnittet [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), slik at protokollpakken ikkje får ein omvendt avhengnad til grensesnittet.

## Grensesnitt

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; QUIC-endepunktet og QPACK-tabellen for `serve_h3` tek grensene for tilkoplingar og timeoutar frå `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` og `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; før hovudet blir sendt forsinka, kan ein framleis kalle `header`, `set_cookie` og `set_status`.
- `Layer` og `Service`: mellomvarekontrakt som pakkar inn det indre tenestet med ein verdi.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: grenser for førespurnadshovud og -body, vedvarande tilkoplingar, timeout for kvar lesing, samla budsjett for heile hovudet, tømmevindauge og `with_max_stream_limit`. `with_head_timeout` set `head_timeout`, det samla budsjettet for heile hovudet, og avgrensar TLS-handskakinga, h2c-undersøkinga for klartekst, prefiksen etter handskakinga og perioden frå første byte i hovudet til heile førespurnadshovudet. Eit enkelt førespurnadshovud i HTTP/3 er òg underlagt same budsjett. For inaktive, oppretthalde tilkoplingar er det framleis berre `read_timeout` som avgrensar ventetida.
## Filoppbygging

- `src/server.rs`: binding av `Server`, lytting, grasiøs nedstenging og distribusjon mellom protokollar.
- `src/router.rs` og `src/layer.rs`: generisk ruting, metodeavstemming og mellomvarelager.
- `src/ctx.rs`, `src/body.rs` og `src/http.rs`: offentlege typar for førespurnadskontekst, førespurnadsinnhald og HTTP-versjon.
- `src/response.rs` og `src/write.rs`: buffera svar, `StreamBody`, `ChunkTx` og sperre for skriving av hovud.
- `src/h1/`: HTTP/1.1-tilkoplingar og oversyn over hovud; rammegrammatikk, feltoppdeling og chunked-dekoding kjem frå `hio_http1`, medan `scan.rs` berre inneheld serverespesifikk logikk.
- `src/h2/`: HTTP/2-tilkoplingar og straumtabellar; `conn/` er delt inn i distribusjon, rammehandsaming, livssyklus, pumpe og tilstand.
- `src/h3/`: HTTP/3-oversyn over hovud og skrivekorutinar.

## TLS

Når funksjonalitetsflagget `tls` er aktivert, sendest `hio_tls::TlsAcceptor` til `Server::with_tls`. Dersom det ikkje er aktivert, blir ikkje TLS-avhengnaden teken med.

## HTTP/2

Aktivér funksjonalitetsflagget `h2`. Standardbyggjing omfattar framleis berre HTTP/1.1, og når flagget ikkje er aktivert, blir ingen nye avhengnader lagde til.

TLS-tilkoplingar blir distribuerte etter ALPN: Dersom `h2` blir forhandla, går tilkoplinga over til HTTP/2; dersom `http/1.1` blir forhandla eller ingen protokoll blir forhandla, går ho over til HTTP/1.1. Andre protokollar blir lukka direkte. Tenaren bruker innebygde konstantar til å deklarere lista over støtta protokollar:

```rust
// Serverkonfigurasjonen for rustls listar ALPN-protokollane som denne tenaren støttar.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Klarteksttilkoplingar sonderar HTTP/2-tilkoplingsprefikset ved å samanlikne byte for byte og stansar ved det første byteet som ikkje samsvarar. Difor treng korte HTTP/1.1-førespurnader ikkje vente på seinare byte før dei blir sende til HTTP/1.1-parseren. Bytea som blir lese under sonderinga, blir spelte tilbake uendra til parseren.

Når handteringsfunksjonen les `Version::Http2` i ei HTTP/2-førespurnad, blir den same `Ctx`, `Router`, `Response`, `StreamBody` og `ChunkTx` vidarebrukte. Buffera svar blir kodet som éin `HEADERS`-ramme og `DATA`-rammer som er underlagde straumkontroll. For straumvisa svar blir sperra for forseinka hovud respektert før hovudet blir sendt; deretter blir kvar datablokk delt etter rammestorleiken til motparten og utsendingvindauge på både tilkoplings- og straumnivå. Dersom motparten sender `RST_STREAM`, blir straumen avbroten med ein gong, og neste `ChunkTx::send` frå forretningslogikken returnerer `StreamClosed`. `SrvCfg::with_max_stream_limit` fastset den maksimale samtidige straumgrensa som blir kunngjord utad.

Ved nedstenging sender tilkoplinga ein `GOAWAY` som inneheld nummeret til den første avviste straumen, nektar nye straumar og ventar på at dei allereie godtekne straumane blir ferdige. Tilkoplinga blir lukka når straumtabellen er tømd, eller når tømningsvindauge har gått ut.

## HTTP/3

Aktivér funksjonalitetsflagget `h3` for å kople til QUIC-overføring og HTTP/3-protokollstabelen. Når det ikkje er aktivert, omfattar byggjinga ikkje noko HTTP/3- eller QUIC-kode.

`Server::serve_h3` binder ein UDP-socket til same adresse som TCP-lytteren og driv begge overføringstypane samstundes. HTTP/1.1- og HTTP/2-tilkoplingar går over TCP, medan QUIC-tilkoplingar går over UDP og blir omforma til HTTP/3-førespurnadsstraumar. Dei to overføringstypane deler den same `Router`, den same nedstengingsbrytaren og den same `Ctx`, `Response`, `StreamBody` og `ChunkTx`: Når handteringsfunksjonen les `Version::Http3`, er resten av åtferda heilt identisk med HTTP/1.1 og HTTP/2. Forsinka svarhovud og straumvisa svarinnhald nyttar framleis den same sperra for skriving av hovud og den same semantikken for avbrot.

Når ein av løkkene blir avslutta, stansar `serve_h3` dei andre overføringane og returnerer feilen som førte til avslutninga. Normal nedstenging og fullført tøming av QUIC returnerer `Ok`.

TLS-konfigurasjonen for QUIC må innehalde `hio_h3::ALPN_H3`. Når klienten har fått vite om endepunktet via `Alt-Svc`, opnar han ein UDP-tilkopling til same port.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` og `Response::with_alt_svc` legg `Alt-Svc: h3=":PORT"; ma=86400` til HTTP/1.1-, HTTP/2- og HTTP/3-svar. Dersom svaret allereie har eit `alt-svc`-felt, blir den opphavlege verdien halden fast. Dersom porten er 0, blir feltet ignorert. Dersom ein omvendt proxy avsluttar QUIC, kan ein berre sende inn porten til proxyen.

Når klienten sender `STOP_SENDING` til ein svarstraum, blir HTTP/3-skrivekorutinen vekt med ein gong. Skrivekorutinen kastar mottakaren av svarinnhaldet, og neste `ChunkTx::send` frå forretningslogikken returnerer straks `StreamClosed`. Dermed treng ikkje generatoren for straumvisa RPC-ar vente på ei førespurnad som aldri blir ferdig.

Under ein varm omstart inneheld DCID-en som tenaren sender, generasjonsnummer og kjerne-ID. eBPF-programmet `SK_REUSEPORT` sender datapakkar med korte hovud frå den gamle generasjonen tilbake til den socketen som eig nøkkelen deira, medan nye Initial-pakkar følgjer den gjeldande generasjonen. Når nedstengingsbrytaren blir utløyst, sender det gamle endepunktet ein `GOAWAY` med nummeret til den første avviste straumen, nektar nye førespurnader og held fram med å betjene alle allereie godtekne straumar. Når endepunktet er tømt, avsluttar det.
