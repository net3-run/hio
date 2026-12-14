# hio_srv

Serveri HTTP i hio, i cili në mënyrë të parazgjedhur ofron HTTP/1.1 dhe mund të aktivizojë HTTP/2 dhe HTTP/3 përmes veçorive.

Kokat e kërkesave analizohen në vend brenda dritares së leximit, rrugëtimi dhe middleware-t bashkohen gjatë kompilimit në tipe të përgjithsuara, dhe përgjigjet mbështetin tamponimin njëherësh si dhe dërgimin rrjedhës. Çdo lidhje mbetet në bërthamën që e pranoi; në rrugën e kërkesës nuk ka `Arc`, kyçje, objekte `dyn` ose future të paketuar.

## Veçoritë kryesore

- Analizim i kokave të kërkesave pa kopjim: emrat e fushave dhe vlerat janë intervale bajtesh brenda dritares së leximit, pa u kopjuar si `String`; skanimi SIMD, tabela e token-eve RFC 9110 dhe dekodimi chunked vijnë nga `hio_http1`, duke ndarë me klientin të njëjtin bërthamë sigurie.
- Mbrojtje e rreptë kundër rrjedhjes së kërkesave: refuzohet bashkëekzistenca e `Content-Length` dhe `Transfer-Encoding`, gjatësitë e përsëritura, obs-fold, karakteret kontrolluese, si dhe vendosen kufizime për madhësinë e kokave të kërkesave dhe numrin e fushave.
- Mbështet trupa bosh të kërkesave, si edhe trupa me `Content-Length` ose `Transfer-Encoding: chunked`, të cilët dekodohen në mënyrë të unifikuar në `LocalBuf`.
- `H1Conn` mund ta lexojë trupin e kërkesës në një `LocalBuf` ose ta nxjerrë bllok pas blloku; rruga e `Router` e merr të gjithë trupin e kërkesës përpara shpërndarjes, kështu që funksioni i përpunimit merr gjithmonë përmbajtjen e plotë.
- Përgjigjet mbështetin tamponimin njëherësh si dhe dërgimin rrjedhës me blloqe; doreza për dërgimin rrjedhës është `ChunkTx`.
- `StreamBody::deferred` dhe `ChunkTx::write_head` mbështetin shtyrjen e dërgimit të kokave të përgjigjes; `ChunkTx::release_head` sinkron përdoret nga rregulluesi `Drop`, dhe të dyja mund të përdoren në nivelin e sipërm për të implementuar një barrierë shkruimi të kokave.
- Nëse shkruimi në lidhje dështon, kanali mbyllet menjëherë, dërgimi me `ChunkTx` raporton gabim menjëherë dhe korutina e biznesit mund të anulohet menjëherë.
- `Router`-i i përgjithshëm mbështet `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` dhe `layer`.
- Veçoria opsionale `tls` përdor `hio_tls` për përfundimin e dorëzimit në anën e serverit.
- Veçoria opsionale `h2` ofron serverin HTTP/2: HPACK, rrjedha të multipleksuara, kontrolli i rrjedhës, analiza e `PRIORITY`, `PING`, `RST_STREAM` dhe `GOAWAY`.
- Veçoria opsionale `h3` ofron serverin HTTP/3 bazuar në `hio_quic`: kuadrot RFC 9114, QPACK RFC 9204, dëgjimi dyfishtë TCP dhe UDP në të njëjtin port, si dhe zbulimi `Alt-Svc`. Kur kjo veçori çaktivizohet, asnjë kod HTTP/3 ose QUIC nuk kompjilohet.
- Lidhjet TLS shpërndahen sipas ALPN; lidhjet me tekst të thjeshtë kontrollojnë fillimisht parafjalën e lidhjes h2c, ndërsa kërkesat HTTP/1.1 i dorëzohen analizuesit HTTP/1.1 pa pritur parafjalën.
- Përgjigjet rrjedhëse HTTP/2 vazhdojnë të përdorin `ChunkTx` dhe barrierën e shtyrë të kokave, me mbështetje për presionin e kundërt të kontrollit të rrjedhës; kur pala tjetër e rivendos rrjedhën, procesi në anën e biznesit ndërpritet menjëherë.
- Ndalimi elegant kryhet përmes bllokadës Ctrl+C/SIGTERM të ofruar nga `hio_signal::ShutdownFlag` dhe `watch_ctrl_c`, duke pritur që lidhjet në proces të përfundojnë brenda dritares së zbrazjes.

## Përdorimi

Shembulli i mëposhtëm përkon me `examples/hello.rs`.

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

Ky crate ofron vetëm `Server::on` dhe `Server::with_listener` të drejtuara nga pritja eksplite. Funksionet `bind` dhe `with_ctrl_c` që marrin në mënyrë implikite rrethin aktual të ekzekutimit ofrohen nga ndërfaqja [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), për të shmangur varësinë e kundërt të paketës së protokollit ndaj ndërfaqes.

## Interfaçat

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parametrat e pikës përfundimtare QUIC dhe të tabelës QPACK për `serve_h3`, kufiri maksimal i lidhjeve dhe kohëzgjatjet e skadimit merren të gjitha nga `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` dhe `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; para dërgimit të shtyrë të kokave, ende mund të thirren `header`, `set_cookie` dhe `set_status`.
- `Layer` dhe `Service`: kontrata e middleware-t, e cila mbështjell shërbimin e brendshëm sipas vlerës.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: kufijtë e kokave dhe trupit të kërkesave, lidhjet e qëndrueshme, koha e skadimit për çdo lexim, buxheti i përgjithshëm i kokave, dritarja e zbrazjes dhe `with_max_stream_limit`; `with_head_timeout` vendos buxhetin e përgjithshëm `head_timeout`, duke kufizuar veçmas dorëzimin TLS, zbulimin HTTP/2 në tekst të thjeshtë, parafjalën pas dorëzimit dhe kohën nga bajti i parë i kokës deri në kokën e plotë të kërkesës; edhe një kokë e vetme kërkesë HTTP/3 i nënshtrohet të njëjtit buxhet; pritja e paaktivitetit për keep-alive në lidhjet e krijuara mbetet e kufizuar vetëm nga `read_timeout`.
## Organizimi i skedarëve

- `src/server.rs`: lidhja e `Server`, dëgjimi, ndalimi elegant dhe shpërndarja e protokolleve.
- `src/router.rs`, `src/layer.rs`: rrugëtimi i përgjithshëm, përputhja e metodave dhe shtresat e middleware-t.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: konteksti i kërkesës, trupi i kërkesës dhe llojet e përbashkëta, siç është versioni HTTP.
- `src/response.rs`, `src/write.rs`: përgjigjet e tamponuara, `StreamBody`, `ChunkTx` dhe pengesa e shkrimit të kryeve.
- `src/h1/`: lidhjet HTTP/1.1 dhe pamjet e kryeve; gramatika e kuadrove, ndarja e fushave dhe dekodimi i chunked vijnë nga `hio_http1`, ndërsa `scan.rs` ruan vetëm specializimin për serverin.
- `src/h2/`: lidhjet HTTP/2 dhe tabelat e rrjedhave; `conn/` ndahet sipas shpërndarjes, kuadrove, ciklit jetësor, pompës dhe gjendjes.
- `src/h3/`: pamjet e kryeve HTTP/3 dhe korutinat e shkrimit.

## TLS

Pas aktivizimit të veçorisë `tls`, `hio_tls::TlsAcceptor` i përcillet `Server::with_tls`. Kur nuk është aktivizuar, nuk futet asnjë varësi TLS.

## HTTP/2

Aktivizohet veçoria `h2`. Ndërtimi parazgjedhor përfshin ende vetëm HTTP/1.1; kur nuk aktivizohet, nuk shtohet asnjë varësi.

Lidhjet TLS shpërndahen sipas ALPN: nëse negociohet `h2`, hyhet në lidhjen HTTP/2; nëse negociohet `http/1.1` ose nuk negociohet asnjë protokoll, hyhet në HTTP/1.1; protokollet e tjera mbyllen menjëherë. Serveri përdor konstante të integruara për të deklaruar listën e protokolleve të mbështetura:

```rust
// Konfigurimi i serverit rustls rendit protokollet ALPN që mbështet ky shërbim.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Lidhjet në tekst të thjeshtë zbulojnë parafjalën e lidhjes HTTP/2 duke krahasuar bait pas bait dhe ndaluar te mospërputhja e parë, kështu që kërkesat e shkurtra HTTP/1.1 i kalohen parserit HTTP/1.1 pa pritur bait-et e mëvonshme; bait-et e lexuara gjatë zbulimit i rikthehen parserit të pandryshuar.

Funksionet e përpunimit lexojnë `Version::Http2` në kërkesat HTTP/2 dhe vazhdojnë të përdorin të njëjtat `Ctx`, `Router`, `Response`, `StreamBody` dhe `ChunkTx`. Përgjigjet e tamponuara kodifikohen si një kuadër `HEADERS` dhe kuadra `DATA` të kufizuara nga kontrolli i rrjedhës; përgjigjet rrjedhuese respektojnë pengesën e vonuar të kryeve përpara se të dërgohen, pastaj çdo bllok të dhënash ndahet sipas madhësisë së kuadrit të palës tjetër dhe dy niveleve të dritareve të dërgimit (lidhje dhe rrjedhë); kur pala tjetër dërgon `RST_STREAM`, rrjedha ndërpritet menjëherë dhe thirrja e radhës e `ChunkTx::send` nga ana e biznesit kthen `StreamClosed`. `SrvCfg::with_max_stream_limit` vendos kufirin e shpallur për numrin maksimal të rrjedhave njëkohësisht.

Gjatë ndalimit, lidhja dërgon një `GOAWAY` që përmban numrin e parë të rrjedhës së refuzuar, refuzon rrjedhat e reja dhe pret përfundimin e rrjedhave të pranuara; lidhja mbyllet pasi tabela e rrjedhave zbrazet ose skadon afati i zbrazjes.

## HTTP/3

Aktivizimi i veçorisë `h3` lejon lidhjen me transportin QUIC dhe grumbullin e protokollit HTTP/3; kur nuk aktivizohet, ndërtimi nuk përmban asnjë kod HTTP/3 ose QUIC.

`Server::serve_h3` lidh një soket UDP në të njëjtën adresë si dëgjuesi TCP dhe drejton njëkohësisht të dyja transportet. Lidhjet HTTP/1.1 dhe HTTP/2 shkojnë mbi TCP, ndërsa lidhjet QUIC shkojnë mbi UDP dhe shndërrohen në rrjedha kërkesash HTTP/3. Të dyja transportet ndajnë të njëjtin `Router`, të njëjtin komandë ndalimi dhe të njëjtat `Ctx`, `Response`, `StreamBody` dhe `ChunkTx`: funksioni i përpunimit lexon `Version::Http3` dhe sjellja tjetër është plotësisht e njëjtë me HTTP/1.1 dhe HTTP/2. Kryet e vonuara të përgjigjes dhe trupat rrjedhës të përgjigjeve ndjekin të njëjtat pengesa të shkrimit të kryeve dhe semantikën e anulimit.

Kur përfundon çdo cikël, `serve_h3` ndalon transportet e mbetura dhe kthen gabimin që shkaktoi përfundimin. Ndalimi normal dhe përfundimi i zbrazjes QUIC kthejnë `Ok`.

Konfigurimi TLS i QUIC duhet të përfshijë `hio_h3::ALPN_H3`. Pasi klienti mëson përfundim-pikën përmes `Alt-Svc`, lidhet me të njëjtën portë mbi UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` dhe `Response::with_alt_svc` i shtojnë përgjigjeve HTTP/1.1, HTTP/2 dhe HTTP/3 `Alt-Svc: h3=":PORT"; ma=86400`. Nëse përgjigjja ka tashmë fushën `alt-svc`, ruhet vlera origjinale; kur porta është 0, shpërfillet. Nëse një proxy i përmbysur përfundon QUIC, mjafton të përcillet porta e vetë proxy-t.

Kur klienti dërgon `STOP_SENDING` për një rrjedhë përgjigjeje, korutina e shkrimit HTTP/3 zgjohet menjëherë. Korutina e shkrimit heq dorë nga ana marrëse e trupit të përgjigjes, ndërsa thirrja e radhës e `ChunkTx::send` nga ana e biznesit kthen menjëherë `StreamClosed`, kështu që gjeneratorët e RPC-ve rrjedhëse nuk duhet të presin një kërkesë që nuk do të përfundojë kurrë.

Gjatë rilansimit të nxehtë, pika e fundit QUIC përmban numrin e brezit dhe numrin e bërthamës në DCID-in që dërgon serveri. Programi eBPF `SK_REUSEPORT` i dërgon paketat me krye të shkurtra të brezit të vjetër përsëri te soketi që i zotëron çelësat e tyre, ndërsa paketat e reja Initial ndjekin brezin aktual. Pas aktivizimit të komandës së ndalimit, pika e fundit e vjetër dërgon `GOAWAY` me numrin e parë të rrjedhës së refuzuar, refuzon kërkesat e reja, vazhdon t'iu shërbejë të gjitha rrjedhave të pranuara dhe del pasi pika e fundit zbrazet.
