# hio_srv

hio ၏ HTTP server-side ဖြစ်ပြီး၊ ပုံမှန်အားဖြင့် HTTP/1.1 ကို ပံ့ပိုးပေးကာ၊ feature များမှတစ်ဆင့် HTTP/2 နှင့် HTTP/3 ကို ဖွင့်လှစ်နိုင်သည်။

request header များကို ဖတ်ရှုမှုဝင်းဒိုးအတွင်း နေရာတည့်တည့် ဖြတ်ဖတ်ပြီး၊ router နှင့် middleware များကို compile-time တွင် generic type အဖြစ် ပေါင်းစပ်ထားသည်။ response များသည် တစ်ကြိမ်တည်း buffer ချထားခြင်းနှင့် streaming ပို့ဆောင်ခြင်းတို့ကို ပံ့ပိုးသည်။ connection တစ်ခုစီသည် ၎င်းကို လက်ခံခဲ့သော core ပေါ်တွင် ဆက်လက်တည်ရှိပြီး၊ request လမ်းကြောင်းအတွင်း `Arc`၊ lock၊ `dyn` object သို့မဟုတ် boxed future များ မပါဝင်ပါ။

## အဓိကဂုဏ်သတ္တိများ

- zero-copy request header ဖြတ်ဖတ်ခြင်း — field နာမည်နှင့် တန်ဖိုးများသည် ဖတ်ရှုမှုဝင်းဒိုးအတွင်း ဘိုက်တ် span များသာဖြစ်ပြီး `String` အဖြစ် ကူးယူခြင်းမရှိ။ SIMD scan၊ RFC 9110 token ဇယားနှင့် chunked decoding တို့ကို `hio_http1` မှ ရယူထားပြီး၊ client နှင့် တူညီသော safety core ကို အသုံးပြုသည်။
- request smuggling ကို တင်းကျပ်စွာ ကာကွယ်ခြင်း — `Content-Length` နှင့် `Transfer-Encoding` တွဲတင်ရှိခြင်း၊ ထပ်ကွဲ length၊ obs-fold၊ control character များကို ငြင်းပယ်ပြီး၊ request header အရွယ်အစားနှင့် field အရေအတွက်ကို ကန့်သတ်သည်။
- empty request body၊ `Content-Length` နှင့် `Transfer-Encoding: chunked` request body များကို ပံ့ပိုးပြီး၊ `LocalBuf` အဖြစ် တစ်သမတ်တည်း decode လုပ်သည်။
- `H1Conn` သည် request body ကို `LocalBuf` တစ်ခုထဲ ဖတ်သိမ်းနိုင်သကဲ့သို့ chunk ဖြင့် ထုတ်ပေးနိုင်သည်။ `Router` path သည် dispatch မပြုလုပ်မီ request body အပြည့်အစုံကို စုဆောင်းသဖြင့် handler ၏ ရရှိသောအချက်မှာ အမြဲတမ်း အပြည့်အစုံဖြစ်သည်။
- response များသည် တစ်ကြိမ်တည်း buffer ချထားခြင်းနှင့် chunked streaming ပို့ဆောင်ခြင်းကို ပံ့ပိုးပြီး၊ streaming ပို့ဆောင်မှု handle မှာ `ChunkTx` ဖြစ်သည်။
- `StreamBody::deferred` နှင့် `ChunkTx::write_head` တို့သည် response header ကို နောက်ဆုတ် flush ပြုခြင်းကို ပံ့ပိုးသည်။ sync `ChunkTx::release_head` ကို `Drop` guard အတွက် အသုံးပြုပြီး၊ နှစ်ခုလုံးကို upper layer တွင် write-head barrier ကို အကောင်အထည်ဖော်နိုင်သည်။
- connection ပေါ်တွင် write မအောင်မြင်ပါက channel ကို ချက်ချင်းပိတ်ပြီး၊ `ChunkTx` ၏ send သည် အမှားထွက်ကာ၊ business coroutine များသည် ချက်ချင်း
- Generic `Router` သည် `route`၊ `get`၊ `post`၊ `put`၊ `delete`၊ `patch`၊ `head`၊ `nest`၊ `merge` နှင့် `layer` ကို ပံ့ပိုးပေးသည်။
- ရွေးချယ်နိုင်သော `tls` feature၊ `hio_tls` ပေါ်တွင် အခြေခံ server-side handshake ကို ပြီးစေသည်။
- ရွေးချယ်နိုင်သော `h2` feature၊ HTTP/2 server ကို ပေးပို့သည် - HPACK၊ multiplexed streams၊ flow control၊ `PRIORITY` parsing၊ `PING`၊ `RST_STREAM` နှင့် `GOAWAY`။
- ရွေးချယ်နိုင်သော `h3` feature၊ `hio_quic` ပေါ်တွင် အခြေခံ HTTP/3 server ကို ပေးပို့သည် - RFC 9114 frames၊ RFC 9204 QPACK၊ တစ် port တည်းတွင် TCP နှင့် UDP dual-stack listening နှင့် `Alt-Svc` discovery။ ဤ feature ကို ပိတ်ထားပါက HTTP/3 သို့မဟုတ် QUIC code မည်သို့မျှ compile မလုပ်ပါ။
- TLS connections များကို ALPN ဖြင့် dispatch လုပ်သည်။ plaintext connections များသည် h2c connection preface ကို အရင် probe လုပ်ပြီး၊ HTTP/1.1 requests များကို preface ကို စောင့်စရာ မရှိဘဲ HTTP/1.1 parser ထံ ပေးပို့သည်။
- HTTP/2 streaming responses များသည် `ChunkTx` နှင့် deferred header barrier များကို ဆက်လက် အသုံးပြုပြီး flow control backpressure ဖြင့် လုပ်ဆောင်သည်။ ခြိမိဘက်က stream ကို reset လုပ်ပါက business side ကို ချက်ချင်း ရပ်နားစေသည်။
- `hio_signal::ShutdownFlag` နှင့် `watch_ctrl_c` ပေးအပ်သော Ctrl+C/SIGTERM latches များဖြင့် graceful shutdown လုပ်ပြီး၊ in-flight connections များကို drain window အတွင်း ပြီးဆုံးစေရန် စောင့်ဆိုင်းသည်။

## အသုံးပြုနည်း

အောက်ပါ example သည် `examples/hello.rs` ကို တိုက်ဆိုင်သည်။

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

ဤ crate သည် explicit receive-driven `Server::on` နှင့် `Server::with_listener` ကိုသာ ပေးအပ်သည်။ implicit current-runtime `bind` နှင့် `with_ctrl_c` များကို facade [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md) ပေးအပ်ပြီး၊ protocol package က facade ပေါ်တွင် reverse dependency မရှိစေရန်။

## Interface

- `Router` - `new`၊ `with_state`၊ `route`၊ `get`၊ `post`၊ `put`၊ `delete`၊ `patch`၊ `head`၊ `nest`၊ `merge`၊ `layer`။
- `Server` - `on`၊ `with_listener`၊ `cfg`၊ `with_shutdown_flag`၊ `with_alt_svc`၊ `with_tls`၊ `local_addr`၊ `serve`၊ `serve_h3`။
- `H3Cfg` - `new`၊ `with_qpack`။ `serve_h3` ၏ QUIC endpoint နှင့် QPACK table parameters၊ connection limit နှင့် timeout များသည် `SrvCfg` မှ တစ်ပြတ်တည်း ရယူသည်။
- `Response` - `new`၊ `ok`၊ `text`၊ `from_vec`၊ `header`၊ `set_cookie`၊ `with_alt_svc`၊ `stream`၊ `stream_deferred`။
- `StreamBody` နှင့် `ChunkTx` - `channel`၊ `deferred`၊ `send`၊ `try_send`၊ `write_head`၊ `release_head`။ header ကို deferred send မုပ်ခင်တွင် `header`၊ `set_cookie` နှင့် `set_status` များကို ချိတ်ဆက်အသုံးပြုနိုင်ဆဲ။
- `Layer` နှင့် `Service` - middleware contract၊ inner service ကို by-value ဖြင့် wrap လုပ်သည်။
- `Ctx` - `peer`၊ `method`၊ `path`၊ `query`၊ `body`၊ `header`၊ `state`၊ `param`၊ `attr`။
- `SrvCfg` - request header နှင့် request body limits၊ keep-alive၊ single read timeout၊ total header budget၊ drain window နှင့် `with_max_stream_limit`။ `with_head_timeout` သည် `head_timeout` total header budget ကို set လုပ်ပြီး၊ TLS handshake၊ plaintext HTTP/2 probe၊ handshake ပြီးသော preface၊ ပထမ header byte မှ complete request header အထိ စီ ချက်ချင်း ကျင့်သုံးသည်။ HTTP/3 ၏ request header တစ်ခုလည်း ထို budget အတူတူ ချက်ချင်း ကျင့်သုံးခံရသည်။ established connection ပေါ်တွင် keep-alive idle wait သည် `read_timeout` ဖြင့်သာ ကျင့်သုံးခံရဆဲ။
## File layout

- `src/server.rs` - `Server` binding၊ listening၊ graceful shutdown နှင့် protocol dispatch။
- `src/router.rs`၊ `src/layer.rs` - generic routing၊ method matching နှင့် middleware layer များ။
- `src/ctx.rs`၊ `src/body.rs` နှင့် `src/http.rs` တို့တွင် request context၊ request body နှင့် HTTP ဗားရှင်း စသည့် အများသုံးမျိုးစုံများ ပါဝင်သည်။
- `src/response.rs` နှင့် `src/write.rs` တို့တွင် buffer response၊ `StreamBody`၊ `ChunkTx` နှင့် write-header barrier များ ပါဝင်သည်။
- `src/h1/` တွင် HTTP/1.1 connection နှင့် header view များ ပါဝင်သည်။ Frame ခွဲစိတ်မှု၊ field ခွဲခြမ်းမှုနှင့် chunked decoding တို့သည် `hio_http1` မှ ရယူထားပြီး၊ `scan.rs` တွင် server-side အထူးပြုချက်များသာ ထိန်းသိမ်းထားသည်။
- `src/h2/` တွင် HTTP/2 connection နှင့် stream table ပါဝင်ပြီး၊ `conn/` ကို dispatch၊ frame၊ lifecycle၊ pump နှင့် state အလိုက် ခွဲထားသည်။
- `src/h3/` တွင် HTTP/3 header view နှင့် write coroutine ပါဝင်သည်။

## TLS

`tls` feature ကို enable လုပ်ပြီးပါက `hio_tls::TlsAcceptor` ကို `Server::with_tls` ထံသို့ ပို့ပါ။ enable မလုပ်ထားလျှင် TLS dependency များကို မထည့်သွင်းပါ။

## HTTP/2

`h2` feature ကို enable လုပ်ပါ။ default build တွင် HTTP/1.1 ကိုသာ ပါဝင်ပြီး enable မလုပ်ထားလျှင် dependency များကို မတိုးပွားစေပါ။

TLS connection များကို ALPN အလိုက် ခွဲဝေပေးသည်။ `h2` ကို negotiate လုပ်ပါက HTTP/2 connection သို့ ဝင်ရောက်ပြီး၊ `http/1.1` ကို negotiate လုပ်ခြင်း သို့မဟုတ် protocol မ negotiate လုပ်ပါက HTTP/1.1 သို့ ဝင်ရောက်သည်၊ အခြား protocol များကိုတော့ တိုက်ရိုက်ပိတ်ပစ်သည်။ server side တွင် ပံ့ပိုးသော protocol စာရင်းကို built-in constant များဖြင့် ကြေညာထားသည်။

```rust
// rustls server configuration တွင် ဤ service က ပံ့ပိုးသော ALPN protocol များကို စာရင်းပြုစုထားသည်။
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

plaintext connection သည် HTTP/2 connection preamble ကို စူးစမ်းပြီး byte တစ်ခုချင်း နှိုင်းယှဉ်ကာ ပထမဆုံးမကိုက်ညီသည့်နေရာတွင် ရပ်တန့်သည်။ ထို့ကြောင့် အလွန်တိုတောင်းသော HTTP/1.1 request များသည် နောက်ထပ် byte များကို စောင့်ဆိုင်းစရာမလိုဘဲ HTTP/1.1 parser ထံ လွှဲပြောင်းနိုင်သည်။ စူးစမ်းမှုအတွင်း ဖတ်ရရှိသော byte များကိုလည်း ထို parser ထံ မူလအတိုင်း ပြန်လည်ပို့ပေးသည်။

handler function သည် HTTP/2 request တွင် `Version::Http2` ကို ဖတ်ရရှိပါက `Ctx`၊ `Router`၊ `Response`၊ `StreamBody` နှင့် `ChunkTx` တို့၏ တစ်ခုတည်းသော set ကို ဆက်လက်အသုံးပြုသည်။ buffered response ကို `HEADERS` frame တစ်ခုနှင့် flow control ၏ ကန့်သတ်ချက်အောက်ရှိ `DATA` frame များအဖြစ် encode လုပ်သည်။ streaming response သည် header မပို့မီ delayed header barrier ကို လိုက်နာပြီးနောက် remote side ၏ frame size နှင့် connection၊ stream နှစ်အဆင့် send window များအရ data block တစ်ခုစီကို ခွဲဝေပို့ဆောင်သည်။ remote side က `RST_STREAM` ပို့လာသည့်အခါ ထို stream ကို ချက်ချင်းရပ်တန့်ပြီး business side ၏ နောက်တစ်ကြိမ် `ChunkTx::send` သည် `StreamClosed` ကို ပြန်ပေးသည်။ `SrvCfg::with_max_stream_limit` သည် ပြင်ပသို့ ထုတ်ပြသထားသော concurrent stream အများဆုံးအကန့်အသတ်ကို သတ်မှတ်ပေးသည်။

shutdown လုပ်ချိန်တွင် connection သည် ပထမဆုံးငြင်းပယ်ထားသော stream ID ကို ပါဝင်သည့် `GOAWAY` ကို ပို့ဆောင်ပြီး stream အသစ်များကို ငြင်းပယ်ကာ လက်ခံထားပြီးသား stream များ ပြီးဆုံးသည်အထိ စောင့်ဆိုင်းသည်။ stream table ကို သန့်စင်ပြီးနောက် သို့မဟုတ် drain window ကာလပြည့်သည့်အခါ connection ကို ပိတ်သည်။

## HTTP/3

`h3` feature ကို enable လုပ်လိုက်ရုံဖြင့် QUIC transport နှင့် HTTP/3 protocol stack တို့ကို ချိတ်ဆက်အသုံးပြုနိုင်သည်။ enable မလုပ်ထားပါက build တွင် HTTP/3 သို့မဟုတ် QUIC code များ လုံးဝပါဝင်မည်မဟုတ်ပေ။

`Server::serve_h3` သည် TCP listener နှင့် တူညီသော address တွင် UDP socket ကို bind လုပ်ပြီး transport နှစ်မျိုးစလုံးကို တစ်ပြိုင်နက် လည်ပတ်စေသည်။ HTTP/1.1 နှင့် HTTP/2 connection များသည် TCP ကို အသုံးပြုပြီး QUIC connection များသည် UDP ကို အသုံးပြုကာ HTTP/3 request stream များအဖြစ် ပြောင်းလဲသည်။ transport နှစ်မျိုးသည် တစ်ခုတည်းသော `Router`၊ တစ်ခုတည်းသော shutdown switch နှင့် တစ်ခုတည်းသော `Ctx`၊ `Response`၊ `StreamBody` နှင့် `ChunkTx` set တို့ကို မျှဝေအသုံးပြုသည်။ handler function သည် `Version::Http3` ကို ဖတ်ရရှိပါက ကျန် behavior များသည် HTTP/1.1၊ HTTP/2 နှင့် လုံးဝတူညီသည်။ delayed response header နှင့် streaming response body တို့သည် တူညီသော write-header barrier နှင့် cancellation semantics ကို ဆက်လက်အသုံးပြုသည်။

loop တစ်ခုခု ပြီးဆုံးသည့်အခါ `serve_h3` သည် ကျန် transport များကို ရပ်တန့်ပြီး ပြီးဆုံးမှုကို ဖြစ်စေသည့် error ကို ပြန်ပေးသည်။ ပုံမှန် shutdown နှင့် QUIC drain ပြီးဆုံးမှုတို့တွင် `Ok` ကို ပြန်ပေးသည်။

QUIC ၏ TLS configuration တွင် `hio_h3::ALPN_H3` ကို မဖြစ်မနေ ထည့်သွင်းထားရမည်။ client သည် `Alt-Svc` မှတစ်ဆင့် endpoint ကို သိရှိပြီးနောက် UDP ဖြင့် တူညီသော port ကို ချိတ်ဆက်သည်။

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` နှင့် `Response::with_alt_svc` တို့သည် HTTP/1.1၊ HTTP/2 နှင့် HTTP/3 response များတွင် `Alt-Svc: h3=":PORT"; ma=86400` ကို ထပ်ဆောင်းပေးသည်။ response တွင် `alt-svc` field ရှိနေပါက မူလတန်ဖိုးကို ထိန်းသိမ်းထားပြီး port သည် 0 ဖြစ်ပါက လျစ်လျူရှုသည်။ reverse proxy က QUIC ကို terminate လုပ်ပါက proxy ၏ ကိုယ်ပိုင် port ကို ပေးသွင်းနိုင်သည်။

client က response stream တွင် `STOP_SENDING` ပို့လိုက်သည့်အခါ HTTP/3 write coroutine သည် ချက်ချင်း wake up ခံရသည်။ write coroutine သည် response body receiver ကို စွန့်ပစ်ပြီး business side ၏ နောက်တစ်ကြိမ် `ChunkTx::send` သည် `StreamClosed` ကို ချက်ချင်းပြန်ပေးသဖြင့် streaming RPC generator သည် ဘယ်တော့မှ မပြီးဆုံးမည့် request ကို စောင့်ဆိုင်းနေစရာ မလိုတော့ပေ။

hot restart လုပ်ဆောင်နေစဉ် QUIC endpoint သည် server က ထုတ်ပေးသော DCID တွင် generation နှင့် core number တို့ကို ထည့်သွင်းပေးသည်။ eBPF `SK_REUSEPORT` program သည် generation အဟောင်း၏ short-header packet များကို ၎င်း၏ key ကို ပိုင်ဆိုင်သော socket သို့ ပြန်လည်ပို့ဆောင်ပြီး Initial packet အသစ်များမှာမူ လက်ရှိ generation နှင့်အညီ လိုက်ပါသွားသည်။ shutdown switch ကို activate လုပ်ပြီးနောက် endpoint အဟောင်းသည် ပထမဆုံးငြင်းပယ်ထားသော stream ID ပါဝင်သည့် `GOAWAY` ကို ပို့ဆောင်ကာ request အသစ်များကို ငြင်းပယ်ပြီး လက်ခံထားပြီးသား stream အားလုံးကို ဆက်လက်ဝန်ဆောင်မှုပေးသည်။ endpoint ၏ queue များ drain ပြီးနောက်မှ exit လုပ်သည်။
