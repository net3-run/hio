# hio_srv

Ang HTTP server ng hio ay nagbibigay ng HTTP/1.1 bilang default, at maaaring i-enable ang HTTP/2 at HTTP/3 sa pamamagitan ng mga feature.

Ang mga request header ay ini-parse on-site sa loob ng read window; ang routing at middleware ay pinagsasama bilang isang generic type sa compile time; sinusuportahan ng response ang one-time buffering at streaming push. Ang bawat koneksyon ay nananatili sa core na tumanggap dito, at walang `Arc`, lock, `dyn` object, o boxed future sa request path.

## Mga pangunahing feature

- Zero-copy na pag-parse ng request header: ang mga field name at value ay mga byte span sa loob ng read window, at hindi kinokopya bilang `String`; ang SIMD scanning, RFC 9110 token table, at chunked decoding ay mula sa `hio_http1`, at kapwa ginagamit ang parehong security kernel ng client.
- Mahigpit na pag-iwas sa request smuggling: tinatanggihan ang sabay na pagkakaroon ng `Content-Length` at `Transfer-Encoding`, paulit-ulit na haba, obs-fold, at mga control character; nililimitahan din ang laki ng request header at bilang ng mga field.
- Sinusuportahan ang empty request body, `Content-Length`, at `Transfer-Encoding: chunked` na mga request body; lahat ay iisang-decode bilang `LocalBuf`.
- Ang `H1Conn` ay maaaring magbasa ng request body sa isang `LocalBuf`, o maglabas nito nang pa-batch; kinokolekta ng `Router` path ang buong request body bago i-distribute, kaya ang handler ay laging nakakatanggap ng kumpletong nilalaman.
- Sinusuportahan ng response ang one-time buffering at chunked streaming push; ang handle para sa streaming send ay `ChunkTx`.
- Sinusuportahan ng `StreamBody::deferred` at `ChunkTx::write_head` ang delayed flushing ng response header; ang synchronous na `ChunkTx::release_head` ay para gamitin ng `Drop` guard, at parehong maaaring magpatupad ng write-header barrier sa upper layer.
- Kapag nabigo ang pagsulat sa koneksyon, agad na isinasara ang channel; agad ding magkakaroon ng error ang send ng `ChunkTx`, kaya maaaring kanselahin agad ng business coroutine ang operasyon.
- Sinusuportahan ng generic na `Router` ang `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, at `layer`.
- Opsyonal na `tls` feature, na kumukumpleto ng server-side handshake gamit ang `hio_tls`.
- Opsyonal na `h2` feature, na nagbibigay ng HTTP/2 server: HPACK, multiplexed streams, flow control, `PRIORITY` parsing, `PING`, `RST_STREAM`, at `GOAWAY`.
- Opsyonal na `h3` feature, na nagbibigay ng HTTP/3 server gamit ang `hio_quic`: RFC 9114 frames, RFC 9204 QPACK, dual-stack TCP at UDP listening sa iisang port, at `Alt-Svc` discovery. Kapag naka-off ang feature na ito, walang anumang HTTP/3 o QUIC code ang iko-compile.
- Ang mga TLS connection ay idinidistribute ayon sa ALPN; para sa mga plaintext connection, sinusuri muna ang h2c connection preamble, at ang mga HTTP/1.1 request ay hindi na kailangang maghintay sa preamble bago ipasa sa HTTP/1.1 parser.
- Ang streaming response ng HTTP/2 ay gumagamit pa rin ng `ChunkTx` at delayed-header barrier, kasama ang flow-control backpressure; kapag ni-reset ng peer ang stream, agad na itinitigil ang business-side processing.
- Ang eleganteng pag-shutdown ay isinasagawa sa pamamagitan ng Ctrl+C/SIGTERM latch na ibinibigay ng `hio_signal::ShutdownFlag` at `watch_ctrl_c`, habang hinihintay na matapos ang mga kasalukuyang koneksyon sa loob ng drain window.

## Paggamit

Ang sumusunod na halimbawa ay tumutugma sa `examples/hello.rs`.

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

Ang crate na ito ay nagbibigay lamang ng explicit receive-driven na `Server::on` at `Server::with_listener`. Ang implicit na `bind` at `with_ctrl_c` na kumukuha ng kasalukuyang runtime ay ibinibigay ng facade na [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), upang maiwasan ang reverse dependency ng protocol package sa facade.

## Mga interface

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; ang QUIC endpoint at QPACK table parameters ng `serve_h3` ay kinukuha ang connection limit at timeout mula sa `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` at `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; bago i-delay ang pag-send ng header, maaari pa ring tawagin ang `header`, `set_cookie`, at `set_status`.
- `Layer` at `Service`: middleware contract na nagwa-wrap ng inner service ayon sa value.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: mga limitasyon sa request header at request body, persistent connections, read timeout para sa isang beses, kabuuang budget para sa buong header, drain window, at `with_max_stream_limit`; itinakda ng `with_head_timeout` ang `head_timeout` na kabuuang budget para sa header, na kumokontrol sa TLS handshake, plaintext HTTP/2 detection, preface pagkatapos ng handshake, at mula sa unang header byte hanggang sa kumpletong request header; ang isang request header ng HTTP/3 ay sumasailalim din sa parehong budget; ang keep-alive idle wait sa mga naitatag nang koneksyon ay kontrolado pa rin lamang ng `read_timeout`.
## Layout ng file

- `src/server.rs`: binding, listening, eleganteng pag-shutdown, at protocol distribution ng `Server`.
- `src/router.rs`, `src/layer.rs`: generic routing, method matching, at middleware layers.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: mga karaniwang type para sa request context, request body, at bersyon ng HTTP.
- `src/response.rs`, `src/write.rs`: buffered response, `StreamBody`, `ChunkTx`, at write-header barrier.
- `src/h1/`: koneksyon at header view para sa HTTP/1.1; ang frame grammar, field splitting, at chunked decoding ay galing sa `hio_http1`, habang ang `scan.rs` ay nagpapanatili lamang ng mga espesyalisasyon para sa server.
- `src/h2/`: koneksyon at stream table para sa HTTP/2; ang `conn/` ay hinati ayon sa dispatch, frame, lifecycle, pump, at state.
- `src/h3/`: header view at write coroutine para sa HTTP/3.

## TLS

Kapag naka-enable ang `tls` feature, ipasa ang `hio_tls::TlsAcceptor` sa `Server::with_tls`. Kapag hindi naka-enable, hindi idadagdag ang TLS dependency.

## HTTP/2

I-enable ang `h2` feature. Ang default build ay naglalaman pa rin lamang ng HTTP/1.1, at walang idadagdag na dependency kapag hindi naka-enable.

I-distribute ang mga TLS connection batay sa ALPN: kung `h2` ang na-negotiate, pumasok sa HTTP/2 connection; kung `http/1.1` ang na-negotiate o walang protocol na na-negotiate, pumasok sa HTTP/1.1; kung ibang protocol, isara agad. Idinideklara ng server ang listahan ng mga sinusuportahang protocol gamit ang built-in na constant:

```rust
// Inililista ng server configuration ng rustls ang mga ALPN protocol na sinusuportahan ng serbisyong ito.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Ang mga plaintext connection ay magde-detect ng HTTP/2 connection preamble, ikukumpara ito byte by byte, at hihinto sa unang hindi pagkakatugma. Dahil dito, hindi na kailangang maghintay ng maikling HTTP/1.1 request sa mga susunod na byte bago ito ipasa sa HTTP/1.1 parser; ang mga byte na nabasa habang nagde-detect ay direktang i-replay sa parser na iyon.

Kapag nabasa ng handler function ang `Version::Http2` sa isang HTTP/2 request, ipagpapatuloy nito ang paggamit ng parehong `Ctx`, `Router`, `Response`, `StreamBody`, at `ChunkTx`. Iko-encode ang buffered response bilang isang `HEADERS` frame at mga `DATA` frame na limitado ng flow control; sa streamed response, susunod ang delayed header barrier bago maipadala ang mga header, at pagkatapos ay hahatiin ang bawat data block ayon sa laki ng frame ng peer at sa send window sa antas ng koneksyon at stream. Kapag nagpadala ang peer ng `RST_STREAM`, agad na ititigil ang stream na iyon; sa susunod na `ChunkTx::send` sa business side, magbabalik ito ng `StreamClosed`. Itinatakda ng `SrvCfg::with_max_stream_limit` ang publicly exposed na hangganan ng concurrent streams.

Sa pag-shutdown, magpapadala ang koneksyon ng `GOAWAY` na naglalaman ng unang refused stream number, tatanggihan ang mga bagong stream, at maghihintay na makumpleto ang mga natanggap na stream; pagkatapos malinis ang stream table o mag-expire ang drain window, isasara ang koneksyon.

## HTTP/3

Sa pag-enable ng `h3` feature, maaaring ipag-ugnay ang QUIC transport at HTTP/3 protocol stack; kapag hindi naka-enable, walang HTTP/3 o QUIC code sa build.

Ibinibigkis ng `Server::serve_h3` ang isang UDP socket sa parehong address na pinapansin ng TCP listener, at sabay na pinapatakbo ang dalawang transport. Ang mga koneksyong HTTP/1.1 at HTTP/2 ay dumadaan sa TCP, habang ang mga koneksyong QUIC ay dumadaan sa UDP at kino-convert sa mga HTTP/3 request stream. Parehong ginagamit ng dalawang transport ang iisang `Router`, iisang shutdown switch, at iisang set ng `Ctx`, `Response`, `StreamBody`, at `ChunkTx`: kapag nabasa ng handler function ang `Version::Http3`, ang natitirang gawi ay eksaktong kapareho ng sa HTTP/1.1 at HTTP/2. Ang delayed response header at streamed response body ay gumagamit pa rin ng parehong write-header barrier at cancellation semantics.

Sa pagtatapos ng anumang loop, ititigil ng `serve_h3` ang mga natitirang transport at ibabalik ang error na naging sanhi ng pagtatapos. Ang normal na shutdown at pagkumpleto ng QUIC drain ay magbabalik ng `Ok`.

Dapat isama sa TLS configuration ng QUIC ang `hio_h3::ALPN_H3`. Matapos malaman ng client ang endpoint sa pamamagitan ng `Alt-Svc`, kokonekta ito sa parehong port gamit ang UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

Idadagdag ng `Server::with_alt_svc` at `Response::with_alt_svc` ang `Alt-Svc: h3=":PORT"; ma=86400` sa mga response ng HTTP/1.1, HTTP/2, at HTTP/3. Kung mayroon nang `alt-svc` field ang response, pananatilihin ang orihinal na value; kung 0 ang port, babalewalain ito. Kung ang reverse proxy ang nagte-terminate ng QUIC, ipasa lang ang sariling port ng proxy.

Kapag nagpadala ang client ng `STOP_SENDING` sa response stream, agad na magigising ang HTTP/3 write coroutine. Itatapon ng write coroutine ang receiver ng response body, at sa susunod na `ChunkTx::send` sa business side, agad itong magbabalik ng `StreamClosed`; hindi na kailangang maghintay ang streamed RPC generator sa isang request na hindi na talaga makakumpleto.

Sa panahon ng hot restart, dala ng QUIC endpoint ang generation at core number sa DCID na inilabas ng server. Ibinabalik ng eBPF `SK_REUSEPORT` program ang mga short-header packet mula sa lumang generation sa socket na may hawak ng key nito, habang ang mga bagong Initial packet ay
