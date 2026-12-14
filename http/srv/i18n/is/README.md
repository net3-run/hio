# hio_srv

HTTP-þjónustuaðgangurinn í hio býður sjálfgefið upp á HTTP/1.1 og má virkja HTTP/2 og HTTP/3 með eiginleikum.

Fyrirspurnarhausar eru greindir á staðbundnum lestrarglugga; leiðir og milligagnaraðir eru samsettir í almennt gerðarform á þýðitíma, og svör styðja bæði einu sinni buðruð og streymt sendingu. Sérhver tenging helst á kjarnanum sem tók hana á móti, og í leið fyrirspurnarinnar eru hvorki `Arc`, læsingar, `dyn`-hlutir né pakkaðir future.

## Helstu eiginleikar

- Null-copy-greining fyrirspurnarhausanna: bæði nafn og gildi reita eru bætisbil innan lestrargluggans og ekkert er afritað sem `String`; SIMD-leit, orðalisti fyrir token samkvæmt RFC 9110 og afkóðun chunked-streyma koma úr `hio_http1` og nota sama öryggiskjarna og viðskiptavinurinn.
- Strangt varnarkerfi gegn fyrirspurnarstuldri: samvera `Content-Length` og `Transfer-Encoding`, endurteknar lengdargreiningar, obs-fold og stýritákn eru hafnir, auk þess sem takmarkað er við stærð og fjölda reita fyrirspurnarhausanna.
- Styður tómum líkama fyrirspurnar, líkama með `Content-Length` og líkama með `Transfer-Encoding: chunked`, sem eru allir samræmdir og afkóðaðir sem `LocalBuf`.
- `H1Conn` getur annaðhvort lesið líkama fyrirspurnarinnar í einn `LocalBuf` eða sent hann út í köflum; leiðin í `Router` safnar heildarlíkamanum áður en sendingu er skipt á milli greiðsluleiða, svo meðhöndlunarfallið fær alltaf heilt efni.
- Svar styður bæði einu sinni buðruð og kóflað streymt sendingu, en handfangið fyrir streymt sendingu er `ChunkTx`.
- `StreamBody::deferred` og `ChunkTx::write_head` styðja seinkaða sendingu svöruhausanna, en samskiptalega `ChunkTx::release_head` er ætlað notkun með `Drop`-varnaraðgerðum; saman geta þau myndað forðun fyrir sendingu hausanna á efra laginu.
- Ef skrif á tengingu mistekjast er rásinni lokað samstundis, sendingar `ChunkTx` gefa þá frá sér villu og viðskiptaþráðurinn getur hætt samstundis.
- Almennt gerðar `Router` styður `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` og `layer`.
- Valfrjálsur `tls`-eiginleiki sem útfærir handhöggvaþjónann með `hio_tls`.
- Valfrjálsur `h2`-eiginleiki sem býður upp á HTTP/2-þjón: HPACK, fjölstreyming, flæðistýring, greining `PRIORITY`, `PING`, `RST_STREAM` og `GOAWAY`.
- Valfrjálsur `h3`-eiginleiki sem býður upp á HTTP/3-þjón með `hio_quic`: rammarnir í RFC 9114, QPACK samkvæmt RFC 9204, tvílagalestun á sama höfn fyrir TCP og UDP, auk `Alt-Svc`-uppgötvunar. Ef þessi eiginleiki er slökkt á er enginn HTTP/3- eða QUIC-kóði þýddur.
- TLS-tengingar eru sendar áfram samkvæmt ALPN; ódulkóðuðum tengingum er fyrst kannað hvort h2c-sendingarupphaf sé til staðar, en HTTP/1.1-fyrirspurnir þurfa ekki að bíða eftir slíku upphafi áður en þær eru sendar til HTTP/1.1-greinara.
- Streymt svör í HTTP/2 nota enn `ChunkTx` og forðun fyrir seinkaða hausasendingu, ásamt bakþrýstingi vegna flæðistýringar; þegar mótaðili endurstillir streymið er viðskiptaþátturinn stöðvaður samstundis.
- Notað er `hio_signal::ShutdownFlag` og `watch_ctrl_c` til að tryggja faglega lokun með Ctrl+C/SIGTERM, þar sem bíðið er eftir að ólokuð tengingar ljúki innan úthleðslugluggans.

## Notkun

Dæmið hér á eftir samsvarar `examples/hello.rs`.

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

Þessi crate býður aðeins upp á skýrt mótaða, móttökustýrðu aðferðirnar `Server::on` og `Server::with_listener`. Óbeinu aðferðirnar `bind` og `with_ctrl_c`, sem taka núverandi keyrsluumhverfi, eru í boði í yfirborðinu [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), svo að samskiptakisturnar þurfi ekki að vera háðar yfirborðinu.

## Viðmót

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; QUIC-endapunkturinn og QPACK-skránna fyrir `serve_h3` fá hámarksfjölda tenginga og biðtíma beint úr `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` og `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; áður en hausasending er seinkað má enn kalla `header`, `set_cookie` og `set_status`.
- `Layer` og `Service`: samningur milligagnaraða sem umbindur innra þjónustulag með gildi.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: hámark fyrir fyrirspurnarhaus og líkama fyrirspurnar, varanlegar tengingar, biðtími fyrir einstaka lestur, heildarúrræði fyrir heilan haus, úthleðsluglugga og `with_max_stream_limit`; `with_head_timeout` setur heildarúrræðið `head_timeout` og takmarkar aðskilið TLS-handhöggva, ódulkóðaða h2c-könnun, preface eftir handhöggva og allt frá fyrsta hausbæti til heillar fyrirspurnarhausar; ein fyrirspurnarhaus í HTTP/3 er einnig bundin sama úrræði; keep-alive-bið fyrir stofnaðar tengingar er þó enn aðeins háð `read_timeout`.
## Skráruppbygging

- `src/server.rs`: tenging `Server`, lestarvirkjun, fagleg lokun og miðlun samskiptareglna.
- `src/router.rs`, `src/layer.rs`: almennt gerðar leiðing, aðferðasamsögn og milligagnaraðir.
- `src/ctx.rs`, `src/body.rs` og `src/http.rs`: almennar gerðir fyrir beiðnirambærslu, beiðnilyfju og HTTP-útgáfu.
- `src/response.rs` og `src/write.rs`: buffrað svörun, `StreamBody`, `ChunkTx` og forðun við skrifu heðlna.
- `src/h1/`: HTTP/1.1-tengingar og heðlukort; ramma-grammatík, greining reita og chunked-afkóðun koma úr `hio_http1`, en `scan.rs` varðveitir aðeins þjónarhliðarsérsýni.
- `src/h2/`: HTTP/2-tengingar og streymistafli; `conn/` er skipt upp í úthlutun, ramma, lífshring, drif og ástand.
- `src/h3/`: HTTP/3-heðlukort og skrifaþræðing.

## TLS

Ef `tls`-eiginleikinn er virkjaður er `hio_tls::TlsAcceptor` sendur til `Server::with_tls`. Ef hann er ekki virkjaður eru engir TLS-undanhættir bættir við.

## HTTP/2

Virkjaðu `h2`-eiginleikann. Sjálfgefin smíð inniheldur aðeins HTTP/1.1 og engin viðbót við undanhætti ef eiginleikinn er ekki virkjaður.

TLS-tengingar eru úthlutaðar eftir ALPN: ef `h2` er samráðað er gengið í HTTP/2-tengingu

```rust
// rustls þjónustustilling telur upp ALPN-protoköllin sem þessi þjónn styður.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Opinbir tenging greinir HTTP/2-tengingarsíman, bætir staf fyrir staf og hættir við fyrsta ósamsvörun. Því þarf stutt HTTP/1.1-fyrirspurn ekki að bíða eftir fleiri stöfum áður en hún er afhent HTTP/1.1-greynslunni; stafið sem lesast í greiningunni eru sendir óbreyttir til greynslunnar.

Meðhöndlunarfallið les `Version::Http2` í HTTP/2-fyrirspurn og heldur áfram að nota sömu `Ctx`, `Router`, `Response`, `StreamBody` og `ChunkTx`. Geymslusvörun er kóðuð sem einn `HEADERS`-rammi og `DATA`-rammar sem takmarkaðir eru af streymisstjórnun; streymssvörun fylgir seinkunarskyldu fyrir haus áður en hún er send og skiptir síðan hverju gagnablokki eftir rammastærð mótaðila og sendigluggum á tenginga- og streymisstigi. Þegar mótaðili sendir `RST_STREAM` er streymið stöðvað samstundis og næsta `ChunkTx::send` frá viðskiptahliðinni skilar `StreamClosed`. `SrvCfg::with_max_stream_limit` stillir hámarkið á samþjópnu streymum sem boðað er út.

Við lokun sendir tengingin `GOAWAY` sem ber fyrsta hafnaða streymunúmerið, hafnar nýjum streymum og bíður eftir að þau streymi sem þegar hafa verið samþykkt ljúki sér. Tengingin er lokuð þegar streymistölubókin er tómur eða frestur gluggans rennur út.

## HTTP/3

Með því að virkja `h3`-eiginleikinn tengist kerfið QUIC-umferð og HTTP/3-protokollastokkunum; ef eiginleikinn er ekki virkjaður inniheldur smíðin enginn HTTP/3- eða QUIC-kóða.

`Server::serve_h3` bindur UDP-socket á sama heimilisfangi og TCP-hlustunin og keyrir báðar umferðirnar samtímis. HTTP/1.1- og HTTP/2-tengingar ganga yfir TCP, QUIC-tengingar yfir UDP og eru umbreyttar í HTTP/3-fyrirspurnarstreymi. Báðar umferðirnar deila sama `Router`, sama lokunarrofinu og sömu `Ctx`, `Response`, `StreamBody` og `ChunkTx`: meðhöndlunarfallið les `Version::Http3` og öll önnur hegðun er alveg eins og við HTTP/1.1 og HTTP/2. Seinkun í svarhausum og streymssvörunarefni fylgja sömu skrifbarrieru og hættisákvæðum.

Þegar einhver hringrás lýkur stöðvar `serve_h3` aðrar umferðirnar og skilar villunni sem olli lokuninni. Eðlileg lokun og lokið QUIC-tæming skila `Ok`.

TLS-stilling QUIC verður að telja upp `hio_h3::ALPN_H3`. Viðskiptavinurinn nýtur `Alt-Svc` til að finna endapunktinn og tengist sama gátt með UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` og `Response::with_alt_svc` bæta við `Alt-Svc: h3=":PORT"; ma=86400` í HTTP/1.1-, HTTP/2- og HTTP/3-svörun. Ef svörunin ber þegar `alt-svc`-reit er upprunalegt gildið haldið; ef gáttin er 0 er reiturinn hunsaður. Ef öfugur milligöngubúnaður loka QUIC-tengingum nægir að skilgreina eigin gátt milligöngubúnaðarins.

Þegar viðskiptavinur sendir `STOP_SENDING` fyrir svörunarstreymi vaknar HTTP/3-skrifþráðurinn samstundis. Skrifþráðurinn sleppir móttakanda svörunarefnisins og næsta `ChunkTx::send` frá viðskiptahliðinni skilar þá `StreamClosed`, þannig að streymis-RPC-er fyrirspurnar þarf ekki að bíða eftir fyrirspurn sem lýkur aldrei.

Á meðan á heita endurræsingu stendur ber QUIC-endapunkturinn kynslóðar- og kjarnanúmer með DCID sem þjónninn gefur út. eBPF-forritið `SK_REUSEPORT` sendir skammta með stuttum hausum frá eldri kynslóð aftur til þess sockets sem ber lykil hennar, en nýir Initial-rammar fylgja núverandi kynslóð. Þegar lokunarrofið er virkjað sendir gamli endapunkturinn `GOAWAY` með fyrsta hafnaða streymunúmerinu, hafnar nýjum fyrirspurnum og heldur áfram að þjóna öllum streymum sem þegar hafa verið samþykkt. Þegar endapunkturinn hefur tæmt sig er hætt.
