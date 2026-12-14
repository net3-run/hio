# hio_srv

Seirbheiseach HTTP airson hio, a' toirt seachad HTTP/1.1 mar thà, agus faodar HTTP/2 is HTTP/3 a chur an gnìomh le feartan.

Tha cinn-fiosrachaidh air an parsachd in-situ san uinneag-lèigh; tha ruis agus eadar-mheadhanan air an cur còmhla aig ìre iomraidh ann an seòrsaichean ginearaicheach; tha freagairtean a' cur taic ri buafar aon-uair is sruthadh muga air muga. Bidh gach ceangal a' fuireach air a' chrìoch a ghabh e; chan eil `Arc`, cùinnean, `dyn` no àbhaist-fhad future sa shlighe-iarrtaidh.

## Prìomh bhuaidhean

- Parsachd cinn-fiosrachaidh gun eileachadh: tha ainmnean agus luachan nan raon a' bith mar sheirbhhean de bhìotagan san uinneag-lèigh, gun a bhith air an eileachadh gu `String`; tha sguirteadh SIMD, clàr token RFC 9110 is dà-chodadh mugaichean a' tighinn bho `hio_http1`, agus a' roinn an aon chridhe tèarainteach ris a' bhuill-ceannach.
- Dìon teann an aghaidh smuargachadh iarrtasan: tha `Content-Length` is `Transfer-Encoding` co-thaobh, fadan dùblach, obs-fold, agus caractaran smachd air an diùltadh, le meud nan cinn-fiosrachaidh is àireamh nan raon air an cumail fo chrìoch.
- A' cur taic ri corp-falan iarrtais, `Content-Length` is `Transfer-Encoding: chunked`, uile air an dà-chodadh gu `LocalBuf`.
- Faodaidh `H1Conn` an corp iarrtais a lèigh a-steach do `LocalBuf` aon, no a thoirt a-mach muga air muga; bidh slighe `Router` a' cruinneachadh a' choirp gu lèir mus tèid a sgaoileadh, agus bidh an gnìomh-taice a' faighinn an t-susbaint gu lèir aon-uair 's a-rithist.
- A' cur taic ri buafar aon-uair is sruthadh muga air muga, leis an làimh-sgrìobha sruthaidh `ChunkTx`.
- A' cur taic ri cinn-fiosrachaidh gu diofar le `StreamBody::deferred` is `ChunkTx::write_head`; `ChunkTx::release_head` co-thaobh airson dìon `Drop`; faodar cèis-sgrìobh cheann a chur an gnìomh aig ìre nas àirde le an dà.
- Nuair a thilleas sgrìobhadh ceangail, bidh an raon air a chur as dùn sa bhad, bidh sgaoileadh `ChunkTx` a' cur a-mach mearachd, agus faodaidh an co-ghnìomhaiche gnìomhachais cur as aghaidh sa bhad.
- A' cur taic le `Router` ginearaicheach airson `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` is `layer`.
- Feart roghainneil `tls` stèidhichte air `hio_tls` airson aghaidh-làimh seirbheiseach a chrìochnachadh.
- Feart roghainneil `h2` a' toirt seirbheiseach HTTP/2: HPACK, sruthan ioma-multiplex, smachd-loisgid, parsachd `PRIORITY`, `PING`, `RST_STREAM` is `GOAWAY`.
- Feart roghainneil `h3` stèidhichte air `hio_quic` a' toirt seirbheiseach HTTP/3: frèaman RFC 9114, QPACK RFC 9204, faighneachd dà-sgiobaidh TCP is UDP air an aon phort, is lorg `Alt-Svc`. Nuair a tha am feart dùinte, chan eil càch cànan HTTP/3 no QUIC air a iomrach.
- Tha ceanglaichean TLS air an sgaoileadh a rèir ALPN; bidh ceanglaichean soilleir a' sgrùdadh a' phrìomh-cheann h2c an toiseach, agus faodar iarrtasan HTTP/1.1 a lìbhrigeadh don pharsachair HTTP/1.1 gun a bhith a' feitheamh ris a' phrìomh-cheann.
- Bidh freagairtean sruthaichte HTTP/2 a' leantainn `ChunkTx` is cèis-cheann gu diofar, le cùl-thomhas smachd-loisgid; nuair a dh'ath-shuidhicheas an taobh eile an t-sruth, bidh an taobh gnìomhachais air a chur as aghaidh sa bhad.
- Stad mhisgeil tro chrìoch Ctrl+C/SIGTERM a chaidh a thoirt le `hio_signal::ShutdownFlag` is `watch_ctrl_c`, a' feitheamh ri ceanglaichean air an t-ùrlar a dh'fhosgladh san uinneag fhalamhachaidh.

## Cleachdadh

Tha an sealladh a-staigh a' freagairt ri `examples/hello.rs`.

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

A' toirt seachad `Server::on` is `Server::with_listener` fa leth, le gabhail gu sònraichte. Tha `bind` is `with_ctrl_c` a' gabhail an ruintidh a tha ann an-dràsta air an toirt le an aghaidh-fasgaidh [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), a' seachnadh gabhail air ais aig a' phacaid-protocal ris an aghaidh-fasgaidh.

## Eadar-aghaidh

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; paramadairean puing-dùthais QUIC is clàr QPACK airson `serve_h3`, agus crìoch ceangail is ùine-mach a' tighinn a-mach à `SrvCfg` aon-uair.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` is `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; faodar `header`, `set_cookie` is `set_status` a ghairm fhathast mus tèid a' cheann a sgaoileadh gu diofar.
- `Layer` is `Service`: conrachadh eadar-mheadhain, a' pacadh an t-seirbheis-in aghaidh le luach.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: crìochan cinn-fiosrachaidh is coirp iarrtais, ceangal-fada, ùine-mach lèigh aon, buileachd-chomharrach cinn, uinneag fhalamhachaidh is `with_max_stream_limit`; tha `with_head_timeout` a' cur `head_timeout` mar bhuaileachd-chomharrach cinn, a' cumail a-steach aghaidh-làimh TLS, sgrùdadh HTTP/2 soilleir, preface an dèidh an aghaidh-làimh, is bho a' chiad bhìotag cheann gu ceann-fiosrachaidh gu lèir, tha ceann-fiosrachaidh HTTP/3 fo an aon bhuaileachd-chomharrach; tha feitheamh gun ghnìomh keep-alive air ceangal air a thoghal fhathast fo `read_timeout` a-mhàin.
## Cruinneachadh faidhle

- `src/server.rs`: ceangal, faighneachd, stad mhisgeil is sgaoileadh protocal airson `Server`.
- `src/router.rs`, `src/layer.rs`: ruis ginearaicheach, co-fhreagairt modh is ìrean eadar-mheadhain.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: seòrsaichean coitcheann airson co-theacsa iarrtais, corp iarrtais agus dreachan HTTP.
- `src/response.rs`, `src/write.rs`: freagairtean buafraichte, `StreamBody`, `ChunkTx` agus bac-sgrìobhaidh ceann.
- `src/h1/`: ceanglaichean HTTP/1.1 agus seallaidhean ceann; tha gramadach frèamachaidh, sgaradh raointean agus de-chòdachadh chunked bho `hio_http1`, agus chan eil `scan.rs` a' cumail ach an sònraicheadh airson an fhrithealaiche.
- `src/h2/`: ceanglaichean HTTP/2 agus clàran sruth; tha `conn/` air a sgaradh a rèir sgaoilidh, frèaman, cearcall-beatha, pumpa agus staid.
- `src/h3/`: seallaidhean ceann HTTP/3 agus co-rutain sgrìobhaidh.

## TLS

Nuair a chuirear feart `tls` an gnìomh, cuir `hio_tls::TlsAcceptor` gu `Server::with_tls`. Mura tèid a chur an gnìomh, na cuir eis

## HTTP/2

Cuir a' bhoill `h2` an comas. Tha an togail àbhaisteach fhathast a' toirt a-steach HTTP/1.1 a-mhàin, agus nuair nach eil e air a chur an comas, chan eil tuairg sam bith air a cur ris.

Thèid ceanglaichean TLS a sgaoileadh a rèir ALPN: ma thèid `h2` a cho-aontachadh, thèid a dhol a-steach do cheangal HTTP/2; ma thèid `http/1.1` a cho-aontachadh, no mura tèid pròtacal sam bith a cho-aontachadh, thèid a dhol a-steach do HTTP/1.1; thèid pròtacalan eile a dhùnadh sa bhad. Cleachdaidh an frithealaiche seasmhachdan togte gus liosta nan pròtacalan a tha e a' toirt taic dha a mhìneachadh:

```rust
// Tha rèiteachadh frithealaiche rustls a' liostadh nan pròtacalan ALPN a tha am frithealaiche seo a' toirt taic dha.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Thèid ro-ràdh ceangal HTTP/2 a lorg ann an ceangal teacsa shoilleir, le coimeas bait air bhait a' stad aig a' chiad bhait nach co-fhreagair; mar sin, chan fheum iarrtasan goirid HTTP/1.1 feitheamh ri bait sam bith eile mus tèid an cur gu neach-anailis HTTP/1.1. Thèid na bait a chaidh a leughadh rè an lorgaidh a chur air ais mar a bha iad don neach-anailis sin.

Leughaidh ghnìomhan làimhseachaidh `Version::Http2` ann an iarrtas HTTP/2, agus cumaidh iad orra a' cleachdadh an aon `Ctx`, `Router`, `Response`, `StreamBody` agus `ChunkTx`. Thèid freagairt bhùfarach a chomharrachadh mar fhrèam `HEADERS` aon agus frèamaichean `DATA` fo chuingealachadh smachd-srutha; airson freagairt sruthach, cumaidh e ri bann dàil nan ceannan mus cuir e a-mach iad, agus an uair sin roinnidh e gach bloc dàta a rèir meud frèam an taobh eile agus fhuinneagan cur-a-mach an ceangail agus an t-srutha. Ma chuireas an taobh eile `RST_STREAM` a-mach, cuiridh e stad sa bhad air an sruth sin, agus tillidh an ath ghairm air `ChunkTx::send` air taobh na gnìomhaiche `StreamClosed`. Stèidhicheas `SrvCfg::with_max_stream_limit` an uachdar-sgaoilte airson àireamh as àirde nan sruthan co-shìnte.

Aig àm dùnaidh, cuiridh an ceangal a-mach `GOAWAY` a tha a' giùlan àireamh a' chiad t-srutha a chaidh a dhiùltadh, ga dhiùltadh a bhith a' gabhail ri sruthan ùra, agus feuchaidh e ris na sruthan a chaidh a ghabhail a-steach mar-thà a bhith air an crìochnachadh. An dèidh don liosta sruthan a bhith air a glanadh no don fhuinneag fhalamhachaidh a ruighinn a crìoch, dùnaidh e an ceangal.

## HTTP/3

Le bhith a' cur a' bhoill `h3` an comas, ceanglaichear ri iompair QUIC agus stac pròtacal HTTP/3; nuair nach eil e air a chur an comas, chan eil còd HTTP/3 no QUIC sam bith anns an togail.

Bidh `Server::serve_h3` a' ceangal sòcaid UDP air an aon sheòladh ris an fhaicear TCP, agus a' ruith an dà iompair aig an aon àm. Bidh ceanglaichean HTTP/1.1 agus HTTP/2 a' dol tro TCP, bidh ceanglaichean QUIC a' dol tro UDP, agus thèid an cur thar gu sruthan iarrtasan HTTP/3. Bidh an dà iompair a' co-roinn an aon `Router`, an aon suidse-dùnaidh, agus an aon seata de `Ctx`, `Response`, `StreamBody` agus `ChunkTx`: leughaidh ghnìomhan làimhseachaidh `Version::Http3`, agus tha a h-uile càil eile dìreach co-ionann ri HTTP/1.1 agus HTTP/2. Cumaidh ceannan freagairt dàilichte agus corp freagairt sruthach ris an aon bhan sgrìobhaidh cheannan agus ris an aon t-seantachas cealaidh.

Nuair a bheir cearcall sam bith deireadh, stadaidh `serve_h3` na h-iompair eile agus tillidh e an mearachd a dh'adhbhraich an deireadh. Thillidh dùnadh àbhaisteach agus crìochnachadh fhalamhachaidh QUIC `Ok`.

Feumaidh rèiteachadh TLS airson QUIC `hio_h3::ALPN_H3` a liostadh. Às dèidh don chlàrant ionad fhaighinn a-mach tro `Alt-Svc`, ceanglaichidh e ris an aon phort tro UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

Chuireas `Server::with_alt_svc` agus `Response::with_alt_svc` `Alt-Svc: h3=":PORT"; ma=86400` ris na freagairtean HTTP/1.1, HTTP/2 agus HTTP/3. Ma tha raon `alt-svc` mar-thà sa fhreagairt, cumaidh e air a luach tùsail; ma tha am port 0, thèid a leigeil seachad. Ma chuireas procsaid cùil stad air QUIC, faodar port na procsaid fhèin a chur a-steach.

Nuair a chuireas an clàrant `STOP_SENDING` a-mach do shruth freagairt, dùisgidh an co-routine sgrìobhaidh HTTP/3 sa bhad. Leigidh an co-routine sgrìobhaidh seachad an taobh ghabhail aig corp na freagairt, agus tillidh an ath ghairm air `ChunkTx::send` air taobh na gnìomhaiche `StreamClosed` sa bhad, gun fheum air an gineadair RPC sruthach feitheamh ri iarrtas nach crìochnaich gu bràth.

Rè ath-thòiseachadh teth, gheibh ionad QUIC an ginealach agus àireamh a' chridhe san DCID a chuireas am frithealaiche a-mach. Cuiridh prògram eBPF `SK_REUSEPORT` na pacaidhean le ceann goirid bhon ginealach shean air ais chun na sòcaid aig a bheil an iuchair aice, agus leanaidh pacaidhean Initial ùra an ginealach làithreach. Nuair a thèid an suidse-dùnaidh a ghnìomhachadh, cuiridh an t-ionad sean a-mach `GOAWAY` leis an àireamh a' chiad t-srutha a chaidh a dhiùltadh, ga dhì-chuimhneachadh a bhith a' gabhail ri iarrtasan ùra, agus cumaidh e orra a' frithealadh a h-uile sruth a chaidh a ghabhail a-steach; nuair a bhios an t-ionad air a fhàradh, falbhaidh e.
