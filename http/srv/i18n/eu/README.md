# hio_srv

hio-ren HTTP zerbitzariak, berez, HTTP/1.1 eskaintzen du, eta ezaugarrien bidez HTTP/2 eta HTTP/3 gaitu daitezke.

Eskaera-cabecera-ak irakurketa-leihoaren barruan bertan deskonposatzen dira; bideratzaileak eta middleware-ak konpilazioan mota generiko gisa konbinatzen dira; erantzunek behin-behineko buferizazioa eta fluxu bidezko bidalketa onartzen dituzte. Konexio bakoitza hura onartzen duen nukleoan geratzen da, eta eskaeraren bidean ez dago `Arc`, giltzarik, `dyn` objekturik edo ontzitatutako futurerik.

## Ezaugarri nagusiak

- Kopiarik gabeko eskaera-cabecera deskonposaketa: eremen izenak eta balioak irakurketa-leihoaren barruko byte-tarteak dira, eta ez dira `String` gisa kopiatzen; SIMD bidezko bilaketa, RFC 9110 token-taula eta chunked deskodetzea `hio_http1`-etik datoz, eta bezeroarekin segurtasun-nukleo bera partekatzen dute.
- Eskaera-kontrabandoaren aurkako babes zorrotza: `Content-Length` eta `Transfer-Encoding` batera agertzea, luzera bikoiztuak, obs-fold eta kontrol-karaktereak ukatzen dira; gainera, eskaera-cabecera-aren tamaina eta eremuen kopurua mugatzen dira.
- Eskaera-gorputz hutsa, `Content-Length`-koa eta `Transfer-Encoding: chunked`-koa onartzen ditu, eta denak `LocalBuf` batera deskodetzen ditu.
- `H1Conn`-ek eskaera-gorputza `LocalBuf` batera irakur dezake, edo blokeka eman; `Router`-ren bideak eskaera-gorputza osorik biltzen du banatu aurretik, eta prozesatzeko funtzioak beti edukiera osoa jasotzen du.
- Erantzunek behin-behineko buferizazioa eta blokeka fluxu bidezko bidalketa onartzen dituzte; fluxu bidezko bidalketaren heldulekua `ChunkTx` da.
- `StreamBody::deferred` eta `ChunkTx::write_head` erantzun-cabecera-ak atzeratuta bidaltzeko aukera ematen dute; `ChunkTx::release_head` sinkronoa `Drop` zaintzaileek erabiltzeko da, eta biak goiko geruzan cabecera-ak bidaltzeko hesia inplementatzeko erabil daitezke.
- Konexioan idazteak huts egiten duenean, kanala berehala ixten da; `ChunkTx`-ren bidalketak akatsa ematen du, eta negozio-korutinak berehala bertan behera utz daitezke.
- `Router` generikoak `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` eta `layer` onartzen ditu.
- `tls` ezaugarria aukeran dago, eta zerbitzariaren eskuko esku-hartzea `hio_tls`-ren bidez egiten du.
- `h2` ezaugarria aukeran dago, eta HTTP/2 zerbitzaria eskaintzen du: HPACK, fluxu anitzeko multiplexazioa, trafiko-kontrola, `PRIORITY` deskonposaketa, `PING`, `RST_STREAM` eta `GOAWAY`.
- `h3` ezaugarria aukeran dago, eta `hio_quic`-n oinarritutako HTTP/3 zerbitzaria eskaintzen du: RFC 9114 frame-ak, RFC 9204 QPACK, ataka bereko TCP eta UDP stack bikoitzaren entzuketza, eta `Alt-Svc` aurkikuntza. Ezaugarri hau desgaituta dagoenean, ez da HTTP/3 edo QUIC kodearen ezer konpilatzen.
- TLS konexioak ALPN arabera banatzen dira; testu argiko konexioek lehenik h2c konexioaren preface-a detektatzen dute, eta HTTP/1.1 eskaerek ez dute preface-aren zain egon behar HTTP/1.1 deskonposatzaileari emateko.
- HTTP/2 fluxu bidezko erantzunek `ChunkTx` eta cabecera-ak atzeratzeko hesia bera erabiltzen dituzte, trafiko-kontrolaren kontrako presioarekin; kontrako aldeak fluxua berrabiarazten duenean, negozio-aldeko prozesamendua berehala eten egiten da.
- `hio_signal::ShutdownFlag` eta `watch_ctrl_c` bidez eskaintzen diren Ctrl+C/SIGTERM blokeoen bidez itzalpen dotorea egiten da, eta zain dauden konexioek hustutze-leihoan amaitzea espero da.

## Erabilera

Hurrengo adibidea `examples/hello.rs`-ri dagokio.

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

Crate honek soilik onarpen bidezko `Server::on` eta `Server::with_listener` eskaintzen ditu. Uneko exekuzio-ingurunea isilka hartzen duten `bind` eta `with_ctrl_c` interfaze nagusiak [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md) eskaintzen ditu, protokolo-paketeek interfaze nagusiarekiko mendekotasun alderantzikatua izatea saihesteko.

## Interfazeak

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; `serve_h3`-ren QUIC muturra eta QPACK taularen parametroak; konexioen gehieneko kopurua eta denbora-muga `SrvCfg`-tik jasotzen dira.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` eta `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; cabecera-ak atzeratuta bidali aurretik, `header`, `set_cookie` eta `set_status` deitu daitezke oraindik.
- `Layer` eta `Service`: middleware-aren kontratuak; barruko zerbitzua balio bidez biltzen dute.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: eskaera-cabecera-aren eta eskaera-gorputzaren gehieneko mugei, konexio iraunkorrei, irakurketa behin-behineko denboraldiari, cabecera osoaren aurrekontuari, hustutze-leihoari eta `with_max_stream_limit`-ri buruzko konfigurazioa; `with_head_timeout`-ek `head_timeout` cabecera osoaren aurrekontua ezartzen du, eta hark TLS eskuko esku-hartzea, testu argiko HTTP/2 detekzioa, eskuko esku-hartzearen ondorengo preface-a eta cabecera lehenaren byte-tik eskaera-cabecera osoa osatzeko denbora mugatzen ditu; HTTP/3 eskaera-cabecera bakar bat ere aurrekontu berearen mende dago; dagoeneko ezarritako konexioetako keep-alive hutsik egoteko itxaronaldia, berriz, `read_timeout`-ek soilik mugatzen du.
## Fitxategien antolamendua

- `src/server.rs`: `Server`-ren lotura, entzuketza, itzalpen dotorea eta protokoloen banaketa.
- `src/router.rs` eta `src/layer.rs`: bideratze generikoa, metodoen parekatzea eta middleware-geruzak.
- `src/ctx.rs`、`src/body.rs` eta `src/http.rs`: eskaeren testuingurua, gorputza eta HTTP bertsioa barneko mota partekatuak.
- `src/response.rs` eta `src/write.rs`: erantzunak buferizatzea, `StreamBody`, `ChunkTx` eta idazteko blokeo-erreserba.
- `src/h1/`: HTTP/1.1 konexioak eta cabecera-ikuspegiak; markatze-gramatika, atalen banaketa eta chunked deskodetzea `hio_http1`-etik datoz, eta `scan.rs`-ek zerbitzari-espezializazioa baino ez du gordetzen.
- `src/h2/`: HTTP/2 konexioak eta fluxu-taulak; `conn/` banaketa, markak, bizitza-zikloa, ponpatzea eta egoeraren arabera banatuta dago.
- `src/h3/`: HTTP/3 cabecera-ikuspegiak eta idazteko korutinak.

## TLS

`tls` ezaugarria aktibatuz gero, pasa `hio_tls::TlsAcceptor` `Server::with_tls`-ra. Aktibatuta ez badago, ez da TLS mendekotasunik sartuko.

## HTTP/2

Aktibatu `h2` ezaugarria. Berezko konpilazioak HTTP/1.1 bakarrik barne hartzen du; aktibatuta ez badago, ez da mendekotasunik gehituko.

TLS konexioak ALPNaren arabera banatzen dira: `h2` negoziatuz gero, HTTP/2 konexio batera sartzen dira; `http/1.1` negoziatuz gero, edo protokolorik negoziatu ez bada, HTTP/1.1 batera sartzen dira; gainerako protokoloak zuzenean ixten dira. Zerbitzariak bere kabuzko konstante baten bidez adierazten ditu onartutako protokoloen zerrenda:

```rust
// rustls zerbitzariko konfigurazioak zerbitzu honek onartutako ALPN protokoloak zerrendatzen ditu.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Testu argiko konexioek HTTP/2 konexioaren hasierako marka detektatzen dute, bytez byte konparatuz eta lehen desadostasunean geldituz; hortaz, HTTP/1.1 eskaera laburrek ez dute hurrengo byteak itxaron behar HTTP/1.1 analisatzaileari igarotzeko. Detekzioaren bitartean irakurritako byteak aldatu gabe analisatzaileari berriz bidaltzen dira.

HTTP/2 eskaera batean `Version::Http2` irakurtzen duenean, tratamendu-funtzioak `Ctx`, `Router`, `Response`, `StreamBody` eta `ChunkTx` mota bera erabiltzen jarraitzen du. Erantzun buferizatua `HEADERS` markan eta fluxu-kontrolpeko `DATA` marketan kodetzen da; erantzun estrimatuak, cabecera-erreserba bete arte itxaron ondoren, datu-bloke bakoitza muturrekoaren markaren tamainaren eta konexio- nahiz fluxu-mailako bidalketa-leihoen arabera zatitzen du. Muturrekoak `RST_STREAM` bidaltzen duenean, fluxua berehala eten egiten da, eta negozio-aldeko hurrengo `ChunkTx::send` deiak `StreamClosed` itzultzen du. `SrvCfg::with_max_stream_limit`-ek kanpotik iragartzen diren aldi bereko fluxuen gehieneko kopurua ezartzen du.

Itxierako prozesuan, konexioak lehen ukatutako fluxu-zenbakia daraman `GOAWAY` bat bidaltzen du, fluxu berriak ukatzeko, eta onartutako fluxuak amaitu arte itxaroten du. Fluxu-taula hustu edo bidalketa-leihoak denbora-muga gainditu ondoren, konexioa ixten da.

## HTTP/3

`h3` ezaugarria aktibatuz gero, QUIC garraioa eta HTTP/3 protokolo-stacka erabil daitezke; aktibatuta ez badago, konpilazioak ez du HTTP/3 edo QUIC kodeik barne hartzen.

`Server::serve_h3`-k UDP soketa bat lotzen du TCP entzulearen helbide berean, eta bi garraioak aldi berean kudeatzen ditu. HTTP/1.1 eta HTTP/2 konexioek TCP erabiltzen dute; QUIC konexioek UDP, eta HTTP/3 eskaera-fluxuetara bihurtzen dira. Bi garraioek `Router` bera, itxiera-kontrolde bera eta `Ctx`, `Response`, `StreamBody` eta `ChunkTx` mota bera partekatzen dituzte: tratamendu-funtzioak `Version::Http3` irakurtzen duenean, gainerako portaera HTTP/1.1 eta HTTP/2 kasuetakoa bera da. Erantzun-cabecera-erreserba eta erantzun-gorputz estrimatuak idazteko blokeo-erreserba eta bertan behera uzteko semantika bera erabiltzen dute.

Zikloetako edozein amaitzean, `serve_h3`-k gainerako garraioak geldiarazten ditu eta amaiera eragin duen errorea itzultzen du. Itxiera normalak eta QUIC hustutzearen amaitzeak `Ok` itzultzen dute.

QUIC-en TLS konfigurazioak `hio_h3::ALPN_H3` zerrendatu behar du. Bezeroak `Alt-Svc` bidez helmuga jakiten duenean, UDP bidez lotzen da portu berean.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` eta `Response::with_alt_svc` funtzioek `Alt-Svc: h3=":PORT"; ma=86400` gehitzen diete HTTP/1.1, HTTP/2 eta HTTP/3 erantzunei. Erantzunak `alt-svc` atala badu jada, jatorrizko balioa gordetzen da; portua 0 bada, ez da kontuan hartzen. QUIC errebote-proxiek amaitzen badu, proxiaren portua pasatu besterik ez da behar.

Bezeroak erantzun-fluxu bati `STOP_SENDING` bidaltzen dionean, HTTP/3 idazteko korutina berehala esnatzen da. Idazteko korutinak erantzun-gorputzaren hartzailea baztertzen du, eta negozio-aldeko hurrengo `ChunkTx::send` deiak `StreamClosed` itzultzen du berehala; hortaz, estrimako RPC sortzaileak ez du inoiz amaituko den eskaera baten itxaron behar.

Berrabiarazte hotsoan, QUIC helmugak zerbitzariak emandako DCID barruan belaunaldi- eta nukleo-zenbakiak eramaten ditu. eBPF `SK_REUSEPORT` programak belaunaldi zaharreko cabecera laburreko paketeak beren giltza duten soketara bidaltzen ditu; Initial pakete berriak, berriz, uneko belaunaldiari jarraitzen diote. Itxiera-kontroldea aktibatzean, helmuga zaharrak lehen ukatutako fluxu-zenbakia daraman `GOAWAY` bat bidaltzen du, eskaera berriak ukatzeko, eta onartutako fluxu guztiak zerbitzatu jarraitzen du; helmuga hustu ondoren, itxita ateratzen da.
