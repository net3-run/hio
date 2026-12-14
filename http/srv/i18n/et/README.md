# hio_srv

hio HTTP-server pakub vaikimisi tuge HTTP/1.1-le ning võimaldab funktsionaalsuse abil aktiveerida ka HTTP/2 ja HTTP/3.

Päringupealkirjad analüüsitakse otse lugemisaknas ning marsruudid ja vahetarkvara koostatakse kompilatsiooni ajal üldistatud tüübiks. Vastused toetavad nii ühekordset puhverdamist kui ka voogedastamist. Iga ühendus jääb selle vastuvõtnu tuuma juurde ning päringuteel puudub `Arc`, lukud, `dyn`-objektid ja pakitud future.

## Põhifunktsioonid

- Nullkopeerimisega päringupealkirjade analüüs: nii väljanimed kui väärtused on lugemisaknas asuvad baitide lõigud, mida ei kopeerita `String`-iks; SIMD-skaneerimine, RFC 9110 tokenite tabel ja chunked-dekodeerimine pärinevad `hio_http1`-st ning jagavad kliendiga sama turvalise tuuma.
- Rangelt päringute salakaubaveo vältimine: keelatakse `Content-Length` ja `Transfer-Encoding` samaaegne esinemine, korduvad pikkused, obs-fold, kontrolltähed ning piiratakse päringupealkirjade suurust ja väljade arvu.
- Toetab tühje päringukehi, `Content-Length`-iga kehi ning `Transfer-Encoding: chunked` kehi, dekodeerides need ühtselt `LocalBuf`-iks.
- `H1Conn` võib lugeda päringukeha ühte `LocalBuf`-i või toota selle tükiti; `Router` marsruut kogub enne edastamist täieliku päringukeha ning töötlusfunktsioon saab alati täieliku sisu.
- Vastused toetavad nii ühekordset puhverdamist kui ka tükeldatud voogedastamist; voogedastamise käepide on `ChunkTx`.
- `StreamBody::deferred` ja `ChunkTx::write_head` võimaldavad vastusepealkirjade edastamist edasi lükata; sünkroonne `ChunkTx::release_head` on mõeldud `Drop`-kaitsme jaoks ning mõlemad võimaldavad ülemisel tasemel rakendada pealkirjade kirjutamistõket.
- Ühenduse kirjutamise ebaõnnestumise korral suletakse kanal kohe, `ChunkTx` edastamine annab vea ning ärikooroutine saab selle viivitamata tühistada.
- Üldistatud `Router` toetab `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` ja `layer`.
- Valikuline `tls` funktsionaalsus täidab serveri käepilgu `hio_tls` põhjal.
- Valikuline `h2` funktsionaalsus pakub HTTP/2-serverit: HPACK, mitmevooguline multiplekseerimine, voolukontroll, `PRIORITY` analüüs, `PING`, `RST_STREAM` ja `GOAWAY`.
- Valikuline `h3` funktsionaalsus pakub `hio_quic` põhjal HTTP/3-serverit: RFC 9114 raamid, RFC 9204 QPACK, TCP ja UDP topeltstaki kuulamine samal sadamas ning `Alt-Svc` avastamine. Selle funktsionaalsuse keelamisel ei kompileerita ühtegi HTTP/3 ega QUIC koodi.
- TLS-ühendused suunatakse ALPN-i järgi; tekstühendused kontrollivad esmalt h2c-ühenduse preface'i ning HTTP/1.1 päringud saab ilma preface'i ootamata edasi anda HTTP/1.1 analüsaatorile.
- HTTP/2 voogedastatavad vastused kasutavad endiselt `ChunkTx`-i ja edasilükatud pealkirjatõket ning toetavad voolukontrolli tagasisurvet; vastaspoole poolt voo lähtestamisel katkestatakse äripoolne töötlus kohe.
- `hio_signal::ShutdownFlag` ja `watch_ctrl_c` pakuvad Ctrl+C/SIGTERM-lukku elegantseks väljalülitamiseks, oodates käigusolevate ühenduste lõppu tühjendusaknas.

## Kasutamine

Järgmine näide vastab failile `examples/hello.rs`.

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

See crate pakub ainult selgesõnalisi, vastuvõtuvajundatud `Server::on` ja `Server::with_listener`. Vaikimisi käivituskeskkonnast kavatsevad `bind` ja `with_ctrl_c` pakub fassaad [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), et vältida protokolli paketi tagasisõltuvust fassaadist.

## Liidesed

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; `serve_h3` QUIC-lõpppunkti ja QPACK-tabeli parameetrid, ühenduste ülempiir ja ajapiirang pärinevad ühtselt `SrvCfg`-st.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` ja `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; enne pealkirjade edasilükatud saatmist saab endiselt kasutada `header`, `set_cookie` ja `set_status`.
- `Layer` ja `Service`: vahetarkvara leping, mis pakendab sisemise teenuse väärtuse põhjal.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: päringupealkirjade ja -kehade ülempiirid, pikaajalised ühendused, ühe lugemise ajapiirang, kogu pealkirja eelarve, tühjendusaken ning `with_max_stream_limit`; `with_head_timeout` seadistab `head_timeout` kogu pealkirja eelarve, piirates eraldi TLS käepilgu, teksti HTTP/2 avastamist, käepilu järgnevat preface'i ning esimesest pealkirjabaidist kuni täieliku päringupealkirjani; HTTP/3 ühe päringupealkirja eelarvet piirab samuti; juba loodud ühenduste keep-alive tühjaintervalli piirab endiselt ainult `read_timeout`.
## Failide struktuur

- `src/server.rs`: `Server` sidumine, kuulamine, elegantne väljalülitamine ja protokolli suunamine.
- `src/router.rs`, `src/layer.rs`: üldistatud marsruutimine, meetodite sobitamine ja vahetarkvara kihid.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: ühised tüübid, nagu taotluskontekst, taotluskeha ja HTTP-versioon.
- `src/response.rs`, `src/write.rs`: puhurdatud vastus, `StreamBody`, `ChunkTx` ja päise kirjutamiskünnis.
- `src/h1/`: HTTP/1.1 ühendused ja päiste vaade; raamistuse grammatika, väljade jagamine ja chunked dekodeerimine pärinevad `hio_http1`-st, `scan.rs` sisaldab ainult serveri spetsiifika.
- `src/h2/`: HTTP/2 ühendused ja voogude tabel, `conn/` on jagatud dispantsiooni, raamide, elutsükli, pumpide ja olekute kaupa.
- `src/h3/`: HTTP/3 päiste vaade ja kirjutamiskoroutiin.

## TLS

Kui `tls`-omadus on lubatud, edastatakse `hio_tls::TlsAcceptor` `Server::with_tls`-ile. Kui see pole lubatud, ei tooda TLS-sõltuvusi.

## HTTP/2

Lubage `h2`-omadus. Vaikimisi koostamine sisaldab siiski ainult HTTP/1.1-i; kui see pole lubatud, ei lisata ühtegi sõltuvust.

TLS-ühendused suunatakse ALPN-i põhjal: `h2`-kokkuleppel suunatakse HTTP/2 ühendusele, `http/1.1`-i või ühtegi kokkulepitud protokollit puududes suunatakse HTTP/1.1-ile, muud protokolld suletakse kohe. Server teavitab sisseehitatud konstantidega toetatud protokollide nimekirja:

```rust
// rustls-i serverikonfiguratsioon loetleb selle teenuse toetatud ALPN-protokolli.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Lihttekst-ühendus tuvastab HTTP/2 ühenduse esmakirjelduse, võrreldes baidi kaupa ja peatudes esimesel sobimatus kohal, nii et lühike HTTP/1.1 taotlus saadetakse HTTP/1.1 parserile, ilma et oleks vaja oodata järgmisi baidi; tuvastamise ajal loetud baidid esitlevad tagasi sellele parserile muutumatuna.

Käsitleja lugedes HTTP/2 taotluses `Version::Http2` jätkab sama `Ctx`, `Router`, `Response`, `StreamBody` ja `ChunkTx` kasutamist. Puhurdatud vastus kodeeritakse üheks `HEADERS` raamiks ja voogukontrolli piirangute all olevaks `DATA` raamiks; voolav vastus järgib peade saatmise enne lükatud päise kirjutamiskünnist, seejäli jagatakse iga andmeblook vastevahe raamide suuruse järgi ning ühenduse ja voogu kahe tasandi saatmiskiiruse aknate järgi, kui vastevähe saadab `RST_STREAM`-i, lõpetatakse see voog kohe, ärispoolt järgmine `ChunkTx::send` tagastab `StreamClosed`. `SrvCfg::with_max_stream_limit` määrab väljakuulutatud samaaegsete voogude piiri.

Toimepaneku käigus saadab ühendus `GOAWAY`-i, mis kandab esimese tagasilükatud voogu numbrit, lükkab tagasi uued voogud ja ootab juba aktsepteeritud voogude lõpetamist; kui voogude tabel on tühjendatud või tühjendamise aken on tähtaeg mööda, sulgetakse ühendus.

## HTTP/3

Kui `h3`-omadus on lubatud, saab kasutada QUIC transporti ja HTTP/3 protokollit; kui see pole lubatud, ei sisalda koostamine ühtegi HTTP/3 ega QUIC koodi.

`Server::serve_h3` sidus UDP soketi TCP kuulaadressiga samal aadressil ja juhib mõlemat transporti korraga. HTTP/1.1 ja HTTP/2 ühendused käituvad TCP-l, QUIC ühendused UDP-l ja muundatakse HTTP/3 taotlusvoogudeks. Mõlemad transportid jagavad sama `Router`-it, sama toimepaneku lüliti ja sama `Ctx`, `Response`, `StreamBody` ja `ChunkTx`: käsitleja lugedes `Version::Http3`, muu käitumine on täpselt sama kui HTTP/1.1 ja HTTP/2. Hilinevastuse päis ja voolav vastuse keha kasutavad sama päise kirjutamiskünnist ja tühistamise semantikat.

Mis tahes silmuse lõppemisel peatab `serve_h3` ülejäänud transpordi ja tagastab vea, mis põhjustas lõpetamise. Normaalne toimepanek ja QUIC-i tühjendamine tagastavad `Ok`.

QUIC-i TLS-konfiguratsioon peab loetlema `hio_h3::ALPN_H3`-i. Klient, kellel on `Alt-Svc` kaudu punktil ligipääs, kasutab UDP ühendust sama portaale.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` ja `Response::with_alt_svc` lisavad HTTP/1.1, HTTP/2 ja HTTP/3 vastustele `Alt-Svc: h3=":PORT"; ma=86400`. Kui vastusel on juba `alt-svc` väli, jääb see väärtus muutumatuks; port 0-i juhtumil ignoreeritakse. Kui QUIC-i lõpetab pöördproksi, edastage lihtsalt proksi enda port.

Kui klient saadab vastusvoogule `STOP_SENDING`-i, ärkatab HTTP/3 kirjutamiskoroutiin kohe. Kirjutamiskoroutiin viskab ära vastuse keha vastuvõtja, ärispoolt järgmine `ChunkTx::send` tagastab kohe `StreamClosed`, voolav RPC genereerija ei pea ootama taotlust, mis kunagi ei lõpeta.

Kuumal toimepanekul kandis QUIC-i lõpp-punkt serveri määranud DCID-s põlvkonda ja tuumanumbrit. eBPF `SK_REUSEPORT` programm saadab vana põlvkonna lühike peaga pakid tagasi soketi, mis hoiab selle võtit, ning uued Initial pakid järgnevad praegusele põlvkonnale. Kui toimepaneku lüliti aktiveeritakse, saadab vana lõpp-punkt esimese tagasilükatud voogu numbri `GOAWAY`-ga, lükkab tagasi uued taotlused, jätkab kõigi juba aktsepteeritud voogude teenindust ja lõpetab, kui lõpp-punkt on tühjendatud.
