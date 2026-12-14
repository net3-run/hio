# hio_srv

HTTP-servo de hio, kiu defaŭlte provizas HTTP/1.1 kaj kiu per trajtoj ebligas HTTP/2 kaj HTTP/3.

Petkapoj estas parsataj surloke ene de la legadfenestro; rutado kaj mezprogramoj estas en kompiltampo kunmetitaj al ĝenerala tipo; respondoj subtenas unufojan buferadon kaj fluigan sendadon. Ĉiu konekto restas sur la kerno, kiu ĝin akceptis; en la petvojo ne troviĝas `Arc`, ŝlosiloj, `dyn`-objektoj nek enmetitaj future-oj.

## Ĉefaj trajtoj

- Nulkopieca petkapa parsado: kampnomoj kaj valoroj estas bajtaj intervaloj ene de la legadfenestro, ne kopiataj al `String`; SIMD-skanado, RFC 9110 token-tabelo kaj chunked-malkodigo venas de `hio_http1` kaj estas komunalaj al la kliento per la sama sekureca kerno.
- Strega malpermeso de petkontrabando: oni rifuzas samtempan aperon de `Content-Length` kaj `Transfer-Encoding`, duoblan longon, obs-fold kaj kontrolsignojn, kaj limigas la grandecon kaj kamponombron de la petkapo.
- Subteno de malplena petkorpao, petkorpo per `Content-Length` kaj petkorpo per `Transfer-Encoding: chunked`; ĉiuj estas unuece malkoditaj al `LocalBuf`.
- `H1Conn` povas legi la petkorpaeon en unu `LocalBuf` aŭ produkti ĝin bloko post bloko; la `Router`-vojo kolektas la tutan petkorpaeon antaŭ distribuo, do la traktadafunkcio ĉiam ricevas kompletan enhavon.
- Respondoj subtenas unufojan buferadon kaj fragmentan fluigan sendadon; la fluiga senda poigo estas `ChunkTx`.
- `StreamBody::deferred` kaj `ChunkTx::write_head` subtenas prokrastitan sendadon de respondkapoj; la sinkrona `ChunkTx::release_head` estas uzata de `Drop`-gardisto; ambaŭ permesas realigi skrib-baron por kapoj en la supera tavolo.
- Kiam skribo al la konekto malsukcesas, la kanalo estas tuj fermita; sendado per `ChunkTx` tuj raportas eraron, do la komerca korutino povas tuj esti nuligita.
- La ĝenerala `Router` subtenas `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` kaj `layer`.
- Opcia trajto `tls`, kiu per `hio_tls` plenumas la servan manŝakadon.
- Opcia trajto `h2`, kiu provizas HTTP/2-serveron: HPACK, multŝarĝaj fluoj, trafikkontrolo, `PRIORITY`-parsado, `PING`, `RST_STREAM` kaj `GOAWAY`.
- Opcia trajto `h3`, kiu per `hio_quic` provizas HTTP/3-serveron: RFC 9114 kadraroj, RFC 9204 QPACK, duobla TCP- kaj UDP-staka aŭskultado sur la sama haveno, kaj `Alt-Svc`-malkovro. Se tiu trajto estas malŝaltita, neniu kodo pri HTTP/3 aŭ QUIC estas kompilita.
- TLS-konektoj estas distribuitaj laŭ ALPN; senkriptitaj konektoj unue detektas la h2c-konektan antaŭparolon, kaj HTTP/1.1-petoj povas esti transdonitaj al la HTTP/1.1-parsilo sen atendi la antaŭparolon.
- HTTP/2-fluigaj respondoj plu uzas `ChunkTx` kaj la prokrastitan kapbaron, kun kontraŭpremo pro trafikkontrolo; kiam la alia flanko nuligas fluon, la komerca flanko estas tuj interrompita.
- Per la Ctrl+C/SIGTERM-Ŝlosiloj provizitaj de `hio_signal::ShutdownFlag` kaj `watch_ctrl_c`, oni povas elegante haltigi la servon, atendante ke la daŭrantaj konektoj finiĝu ene de la malpleniga fenestro.

## Uzado

La jena ekzemplo respondas al `examples/hello.rs`.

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

Ĉi tiu crateo provizas nur la eksplicite ricev-drajvitajn `Server::on` kaj `Server::with_listener`. La implicitaj `bind` kaj `with_ctrl_c`, kiuj prenas la nunan rultempon, estas provizitaj de la fasado [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), por eviti inversan dependon de la protokola pakaĵo al la fasado.

## Interfacoj

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; la QUIC-finaĵo kaj la QPACK-tabelo por `serve_h3` havas proprajn parametrojn, dum la konekta supro kaj tempolimoj estas unuece prenitaj el `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` kaj `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; antaŭ prokrastita kapposendo oni ankoraŭ povas voki `header`, `set_cookie` kaj `set_status`.
- `Layer` kaj `Service`: kontrakto de mezprogramoj, kiuj laŭvalore envuŝas la internan servon.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: suproj por petkapoj kaj petkorpaoj, longdaŭraj konektoj, tempolimo por unu legado, totala buĝeto por la tuta kapo, malpleniga fenestro kaj `with_max_stream_limit`; `with_head_timeout` starigas la totalan kapobuĝeton `head_timeout`, kiu aparte limigas TLS-manŝakadon, senkriptitan HTTP/2-detekton, la antaŭparolon post manŝakado kaj la tempon de la unua kapbajto ĝis la plena petkapo; ankaŭ unu HTTP/3-petkapo estas submetita al la sama buĝeto. La senmova atendado de keep-alive sur jam establita konekto restas limigita nur de `read_timeout`.
## Dosieraranĝo

- `src/server.rs`: ligado de `Server`, aŭskultado, eleganta haltigo kaj protokola distribuo.
- `src/router.rs`, `src/layer.rs`: ĝenerala rutado, metoda kongruo kaj mezprogramaj tavoloj.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: komunaj tipoj kiel la petkonteksto, la petkorpo kaj la HTTP-versio.
- `src/response.rs`, `src/write.rs`: buferitaj respondoj, `StreamBody`, `ChunkTx` kaj la barilo por skribado de kaponoj.
- `src/h1/`: HTTP/1.1-konektoj kaj kaponvidoj; la gramatiko de kadrigado, la disdivido de kampoj kaj la chunked-malkodigo devenas de `hio_http1`, dum `scan.rs` konservas nur la servilajn specialaĵojn.
- `src/h2/`: HTTP/2-konektoj kaj fluotabloj; `conn/` estas dividita laŭ asignado, kadroj, vivociklo, pumpado kaj stato.
- `src/h3/`: HTTP/3-kaponvidoj kaj skribaj korutinoj.

## TLS

Kiam la trajto `tls` estas aktivigita, pasigu `hio_tls::TlsAcceptor` al `Server::with_tls`. Se ne aktivigita, neniuj TLS-dependaĵoj estas aldonitaj.

## HTTP/2

Aktivigu la trajton `h2`. La defaŭlta konstruo enhavas nur HTTP/1.1; se ne aktivigita, neniu dependaĵo estas aldonita.

TLS-konektoj estas distribuataj laŭ ALPN: interkonsento pri `h2` kondukas al HTTP/2-konekto, interkonsento pri `http/1.1` aŭ foresto de interkonsentita protokolo kondukas al HTTP/1.1, kaj aliaj protokoloj estas tuj fermitaj. La servilo deklaras la liston de subtenataj protokoloj per enkonstruitaj konstantoj:

```rust
// La servila agordo de rustls listigas la ALPN-protokolojn subtenatajn de ĉi tiu servilo.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Klartekstaj konektoj detektas la HTTP/2-konektan antaŭparolon, komparante ĝin bajteto post bajteto kaj haltante ĉe la unua nekoinkida punkto. Tial mallongaj HTTP/1.1-petoj povas esti tuj transdonitaj al la HTTP/1.1-analizilo sen atendado de pliaj bajtoj; la bajtoj legitaj dum la detektado estas senŝanĝe resendataj al tiu analizilo.

Kiam traktanto legas `Version::Http2` en HTTP/2-peto, ĝi plu uzas la samajn `Ctx`, `Router`, `Response`, `StreamBody` kaj `ChunkTx`. Buferita respondo estas kodita kiel unu `HEADERS`-kadro kaj `DATA`-kadroj submetitaj al fluokontrolo; ĉe fluanta respondo, antaŭ la sendado de la kaponoj estas observata la barilo por prokrastitaj kaponoj, kaj poste ĉiu datumbloko estas dividita laŭ la kadrogrando de la kontraŭflanka parto kaj la sendfenestroj de la konekto kaj la fluo. Kiam la kontraŭflanka parto sendas `RST_STREAM`, la fluo estas tuj interrompita, kaj la sekva `ChunkTx::send` de la aplikflanko returnas `StreamClosed`. `SrvCfg::with_max_stream_limit` difinas la publikigitan supran limon de samtempaj fluoj.

Dum malŝalto, la konekto sendas `GOAWAY` kun la unua rifuzata fluonumero, rifuzas novajn fluojn kaj atendas, ke la jam akceptitaj fluoj finiĝu. Post kiam la fluotablo estas malplenigita aŭ la malpleniga fenestro eksvalidiĝas, la konekto estas fermita.

## HTTP/3

Aktivigante la trajton `h3`, oni povas konektiĝi al la QUIC-transporto kaj la HTTP/3-protokola stako; sen aktivigo, la konstruaĵo ne enhavas ian ajn kodon pri HTTP/3 aŭ QUIC.

`Server::serve_h3` ligas UDP-socketon al la sama adreso kiel la TCP-aŭskultilo kaj samtempe funkciigas ambaŭ transportojn. HTTP/1.1- kaj HTTP/2-konektoj uzas TCP, dum QUIC-konektoj uzas UDP kaj estas konvertataj en HTTP/3-petfluojn. La du transportoj dividas la saman `Router`, la saman malŝaltŝaltilon kaj la samajn `Ctx`, `Response`, `StreamBody` kaj `ChunkTx`: kiam traktanto legas `Version::Http3`, la cetera agado estas tute identa al tiu de HTTP/1.1 kaj HTTP/2. La prokrastita responda kapo kaj la fluanta responda korpo plu uzas la saman barilon por skribado de kaponoj kaj la saman semantikon de nuligo.

Kiam iu ajn ciklo finiĝas, `serve_h3` haltigas la ceterajn transportojn kaj returnas la eraron, kiu kaŭzis la finon. Normala malŝalto kaj plena malplenigo de QUIC returnas `Ok`.

La TLS-agordo de QUIC devas listigi `hio_h3::ALPN_H3`. Post kiam kliento ekscias la finpunkton per `Alt-Svc`, ĝi konektiĝas al la sama haveno per UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` kaj `Response::with_alt_svc` aldonas `Alt-Svc: h3=":PORT"; ma=86400` al respondoj de HTTP/1.1, HTTP/2 kaj HTTP/3. Se respondo jam havas kampon `alt-svc`, ĝia origina valoro estas konservata; se la haveno estas 0, la parametro estas ignorata. Se inversa prokurilo finas QUIC, sufiĉas transdoni la havenon de la prokurilo mem.

Kiam kliento sendas `STOP_SENDING` al responda fluo, la HTTP/3-skriba korutino estas tuj vektita. La skriba korutino forĵetas la ricevanton de la responda korpo, kaj la sekva `ChunkTx::send` de la aplikflanko tuj returnas `StreamClosed`, tiel ke la generilo de fluaj RPC-oj ne devas atendi peton, kiu neniam finiĝos.

Dum varma restartigo, la QUIC-finpunkto inkluzivas generacion kaj kernonumeron en la DCID sendita de la servilo. La eBPF-programo `SK_REUSEPORT` resendas datumpaketojn kun mallongaj kaponoj de la malnova generacio al la socketo posedanta ilian ŝlosilon, dum novaj Initial-paketoj sekvas la nunan generacion. Post aktivigo de la malŝaltŝaltilo, la malnova finpunkto sendas `GOAWAY` kun la unua rifuzata fluonumero, rifuzas novajn petojn kaj plu servas ĉiujn jam akceptitajn fluojn; post kiam la finpunkto malpleniĝas, ĝi eliras.
