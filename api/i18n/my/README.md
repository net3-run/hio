# hio_api

hio thread-local async runtime နှင့် [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) column-oriented binary codec အပေါ်အခြေခံသော ပေါင်းစပ် HTTP (HTTP/1.1, HTTP/2, HTTP/3)၊ dynamic certificate cache နှင့် streaming batch processing framework။

RPC request များသည် PUT ကို unified သုံးပြီး၊ input, output နှင့် business error များလုံးကို icode encoding ဖြင့် သုံးသည်။ request တစ်ခုလျှာ multiplexed concurrent calls နှင့် server-side streaming push ကို support လုပ်ပြီး၊ pure convention zero-macro scanning ဖြင့် incremental enum နှင့် browser-side call module များကို auto-generate လုပ်သည်။

## ဒီဇိုင်းရည်မှန်းချက်များ

- Multi-protocol server ပေါင်းစပ်ခြင်း - default အဖြစ် HTTP/1.1 ကို ပေးပြီး၊ feature များမှတစ်ဆင့် TLS, HTTP/2 နှင့် full self-developed QUIC, HTTP/3 ကို လိုအပ်သည့်အခါ enable လုပ်သည်။ routing နှင့် streaming response abstraction ကို consistent ဖြင့် external ပြုလုပ်သည်။
- Thread-local zero-lock architecture - hio ၏ per-core exclusive event loop model ကို ဆက်လက်သုံးပြီး၊ hot path တွင် cross-core lock, atomic operation, dynamic dispatch boxing များကို မလွှဲခံစေဘဲ၊ middleware chain ကို compile-time monomorphization လုပ်သည်။
- Grouped batching နှင့် multiplexed streaming - routing တွင် independent middleware များကို mount လုပ်နိုင်ပြီး၊ routing တစ်ခုတည်းသို့ concurrent call များကို PUT တစ်ကြိမ်တည်းတွင် ပေါင်းစပ်ပို့သည်။ Server သည် concurrent ဖြင့် execute လုပ်ပြီး completion order အရ explicit framing streaming ဖြင့် ပြန်မောင်းပေးသည်။ Single-call server continuous push ကိုလည်း support လုပ်သည်။
- Write-head barrier mechanism - code generator သည် compile-time တွင် interface signature တွင် SetCookie သို့ SetHeader ပါဝင်ကြောင်း scan လုပ်ပြီး RpcHandler::writes_head ကို generate လုပ်သည်။ Server သည် write-head call အားလုံး ပြီးအောင် response header flush ကို ခဏလျှော့ပြီး၊ အားလုံး အသင့်ဖြစ်မှ header များကို ပေါင်းစပ်ပို့ကာ streaming output ကို ပြန်ဖြုန်းသည်။
- Single-core lock-free dynamic certificate cache - SNI အရ on-demand load လုပ်ပြီး concurrent request များကို merge လုပ်သည်။ Wildcard sharing နှင့် expiration callback ကို support လုပ်ပြီး၊ cache instance တစ်ခုတည်းက ALPN အရ TCP နှင့် QUIC server configuration များကို ရေးထုတ်သည်။
- Pure convention zero-macro code generation - Rust syntax parsing ဖြင့် convention directory များနှင့် public async function များကို scan လုပ်ပြီး၊ incrementally stable (numbered, never-reused) function enum နှင့် dispatcher များကို maintain လုပ်ကာ [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) နှင့် မိတ်ဆွဲ၍ on-demand tree-shaking JS module များနှင့် complete type declaration များကို generate လုပ်သည်။
- Seamless auto-batching နှင့် captcha retry - browser runtime သည် routing အရ microtask auto-batching ကို execute လုပ်ပြီး၊ server-side streaming call များကို independent ဖြင့် ပို့ကာ cancellation ကို support လုပ်သည်။ captcha status code ပေါ်သည့်အခါ popup တစ်ခုတည်းတွင် မပေါင်းစပ်ဘဲ call တစ်ခုချင်းစီကို independent ဖြင့် ပြန်ပို့ပြီး request header မှတစ်ဆင့် credentials ပြန်လည်ရယူသည်။
- Zero-downtime restart နှင့် graceful shutdown - ShutdownFlag signal shutdown drain ကို integrate လုပ်ပြီး၊ Linux အတွက် systemd နှင့် လိုက်ဖက်သော zero-packet-loss hot restart flow ကို ပေးသည်။ TCP migration နှင့် DCID encoding အခြေခံ QUIC kernel routing များကို လွှမ်းခြုံသည်။

## Module အပိုင်းပေါင်းများ

api directory တွင် upper-level RPC suite များသာ ကျန်ရှိသည် -

- api/core (hio_api_core) - icode အခြေခံ streaming batch processing kernel ဖြစ်ပြီး၊ explicit response framing, State status code, Ctx request context နှင့် property reading, same-batch extractor cache, RpcHandler::writes_head write-head barrier နှင့် StreamTx တို့ကို define လုပ်သည်။
- api/cookie (hio_api_cookie) - Device Cookie middleware နှင့် DeviceId extractor ဖြစ်ပြီး၊ i Cookie တစ်ခုတွင် fixed-length identifier နှင့် issue date ကို မျှသယ်သည်။
- api/captcha (hio_api_captcha) - captcha retry credential extractor ဖြစ်ပြီး၊ c header ထဲက unpadded base64url ကို decode လုပ်သည်။
- api/gen (hio_api_gen / hio-api-gen) - Rust syntax scanning နှင့် code generation command-line tool ဖြစ်ပြီး၊ clap_args အရ argument များကို parse လုပ်ကာ incrementally stable Func enum, server-side dispatcher, frontend codec module များနှင့် type declaration များကို ထုတ်ပေးသည်။
- api/js - browser-side runtime _.js ဖြစ်ပြီး၊ microtask auto-batching queue, streaming framing parsing, captcha independent retry နှင့် status code hook များကို ပေးသည်။

## Backend သုံးရလွယ်ကူမှု

### Pure convention zero-macro interface define လုပ်ပုံ

[hpc](https://github.com/i18n-site/hpc) ၏ directory convention ကို reference လုပ်၍ root directory အောက်ရှိ public submodule များကို scan လုပ်သောအခါ routing group များနှင့် တိုက်ရိုက် ကိုက်ညီကာ၊ submodule အတွင်းရှိ public async function များကို interface အဖြစ် direct expose လုပ်သည်။ business function များပေါ်တွင် procedural macro များကို မသတ်မှတ်ရပါ။

ဥပမာ directory mapping သည် အောက်ပါအတိုင်း ဖြစ်သည် -

- api/mod.rs ထဲက pub mod pub_api ကို routing module gen::pub_api အဖြစ် expose လုပ်သည်
- api/auth.rs ထဲက pub async fn signin ကို ထို group အောက်က interface အဖြစ် expose လုပ်သည်

Parameter များကို syntax parsing အဆင့်တွင် type အရ auto ခွဲခြားသည် -

- Framework primitives နှင့် handle များ (&Ctx, SetCookie, SetHeader, StreamTx) သည် frontend parameter list တွင် မပါဝင်ပါ။
- Extractor များသည် Ext မှတစ်ဆင့် unified declare လုပ်သည်။ ဥပမာ - Ext(user): Ext<AuthUser>။ Business type များက full path သုံးသည်။ ဥပမာ - Ext<hio_srv_mw::Ip>၊ Ext<hio_api_cookie::DeviceId>။ Server context က auto extract လုပ်သည်။
- ကျန် parameter အားလုံးကို declaration order အရ frontend call input အဖြစ် map လုပ်ပြီး၊ icode encoding ဖြင့် ပို့သည်။

Business function ရေးပုံ ဥပမာ -

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// Unary call - custom error type မလိုအပ်လျှင် ဒုတိယ generic parameter ကို skip လုပ်ပါ
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Custom extractor နှင့် strongly-typed business error
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// Response header ရေးသော interface - signature တွင် SetCookie သို့ SetHeader ပါဝင်လျှင် generate လုပ်သော code ၏ writes_head တွင် true ဟု mark လုပ်သည်
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // captcha status code ပြန်ပေးပြီး optional challenge payload ကို ပါသွင်းသည်
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Business error ကို ? မှတစ်ဆင့် auto convert လုပ်ကာ strongly-typed error frame အဖြစ် ပြောင်းသည်
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server-side streaming push - StreamTx မှတစ်ဆင့် item များကို continuously ပို့သည်
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Client ချပ်တက်သည့်အခါ send သည် error ပြန်ကာ၊ ပြီးတော့ exit လုပ်ပြီး upstream task ကို release လုပ်သည်
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractor များနှင့် same-batch cache

Batch တစ်ခုအတွင်းက concurrent call များသည် request context Ctx ကို shared သုံးသည်။ Extract ကို implement လုပ်ထားသော custom extractor များကို batch တစ်ခုအတွင်း TypeId အရ thread-local context တွင် cache လုပ်သည်။ ထိုအခါ concurrent sub-call များသည် login state သို့ database ကို မပြန်မေးရတော့ပါ။

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // Framework status code ကိုသုံး၍ current sub-call ကို directly abort လုပ်ပါ
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-head barrier နှင့် concurrent execution

HTTP response header များကို response body chunk ပထမတစ်ခု မတိုင်ခင် ပို့ရမည်၊ မဟုတ်ပါက server သည် Set-Cookie ပို့နိုင်တော့မည်မဟုတ်ပါ။

Code generator သည် business function signature အရ RpcHandler::writes_head(&self, func_id: u32) -> bool ကို generate လုပ်ပြီး၊ server သည် batch တွင် write-head call ပါဝင်ကြောင်းအရ output mode ကို ချိန်သည် -

- Write-head interface မပါဝင်သော batch ပုံမှန်တွင်၊ outer middleware သည် header များကို ရေးပြီး HTTP response header များကို မြန်ဆန်စွာ flush လုပ်ကာ၊ sub-call များသည် concurrent ဖြင့် execute လုပ်ပြီး completion order အရ frame များကို ပြန်မောင်းသည်။
- ဘတ်ချတွင် write-head interface များ ပါဝင်ပါက sub-call အားလုံးသည် တစ်ပြိုင်နက်စီ စတင်လွှတ်ရုံဖြစ်သော်လည်း write-head interface အားလုံး ပြီးဆုံးမီ HTTP response header များ ကြိုတင်ပို့ခြင်းကို မှီငြိမ်းအပ်ပါသည်။ ပထမဆုံးပြီးဆုံးသော ပုံမှန် call frame များကို memory buffer တွင် ချာရပ်အားဖြင့် သိမ်းဆည်းထားပြီး၊ နောက်ဆုံး write-head interface ပြီးဆုံးသောအခါ သို့မဟုတ် အဆိုးရိုးအဆုံးစွဲရသောအခါ response header များကို ပေါင်းစပ်ကာ မြန်မြန်ပို့ပြီး ထို့နောက် buffer ကို ရှင်းလင်းကာ direct pass-through streaming output သို့ ပြန်လည်ရောက်ရှိသည်။

### Routing, middleware နှင့် startup

Routing သည် chain-style generic assembly ပုံစံဖြင့် တည်ဆောက်ထားပြီး၊ ပုံမှန် HTTP routing နှင့် group batch processing routing ကို တစ်ပြိုင်နက် လက်ခံသည်။ routing နှင့် middleware အားလုံးကို compile-time တွင် monomorphization ဖြင့် ပေါင်းစပ်ထားသဖြင့် dynamic dispatch overhead များ မရှိပါ။ layer များသည် registration order ဖြင့် နှင်အတွက်ပြင်သို့ ပေါင်းရုံပါ၊ နောက်ဆုံး register မှာ layer သည် ပြင်ဘက်အခြေရှိပြီး ပထမဆုံး request လာရာကို ခံယူသည်။

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // ပြည်သူ့ group: device identifier Cookie middleware ကို တပ်ဆင်သည်
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Auth group: လိုအပ်ပါက independent middleware ကို တပ်ဆင်ပြီး main routing ထဲသို့ ပေါင်းစပ်နိုင်သည်
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // ပုံမှန် HTTP routing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // ပြည်သူ့ outer layer middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Device Cookie cross-origin အတွက် explicit credential enablement လိုအပ်သည်
        .with_credential(true)
        // Captcha retry header ကို explicit allow လုပ်ပေးရမည်
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

နိမ့်အခြေ hio_srv::Server သည် explicit driver entry points ဖြစ်သော Server::on(core, addr) နှင့် Server::with_listener(listener) ကို ဖြွတ်သားပေးသည်။ h3 feature ကို enable လုပ်ထားပါက with_alt_svc နှင့် serve_h3(app, h3_cfg) မှတစ်ဆင့် same port ပေါ်တွင် HTTP/1.1၊ HTTP/2 နှင့် HTTP/3 ကို တစ်ပြိုင်နက် ဆာဗ်နိုင်ပြီး，routing၊ middleware နှင့် shutdown flag တစ်ဆုံတည်းကို မျှဝေပါသည်။

### Middleware နှင့် request utilities

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) နှင့် [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) ကို thread-local middleware နှင့် extractor အဖြစ် ချုံ့ချထားသည်။ Device Cookie ကို `hio_api_cookie` မှ ဖြွတ်သားပေးပြီး၊ ပုံမှန် HTTP middleware ကို `hio_srv_mw` မှ ဖြွတ်သားပေးကာ၊ captcha credentials ကို `hio_api_captcha` မှ ဖြွတ်သားပါသည် -

- CookieI: i cookie တစ်ခုတည်းကို သုံးပြီး၊ တန်ဖိုးမှာ hex bytes device identifier ၁၆ bytes နှင့် fixed-length ၄ characters issuance date ဖြစ်သည်။ မရှိခြင်း သို့မဟုတ် အမှားဖြစ်နေပါက random bytes ကို generate လုပ်ပြီး base64url ဖြင့် encode လုပ်ကာ ပို့လွှတ်ပြီး，attributes များမှာ HttpOnly，Secure，Path=/，Partitioned ဖြစ်ကာ，expiry ကို ၄၀၀ ရက် အထိဖြစ်သည့် အလံအရေအတွက် သတ်မှတ်ထားသည်။
- Auto-renewal: issuance date ကို default ဖြစ်သော ~၁၂ ရက် renewal interval ကို နှိုင်းယှဉ်လျှင် ကျော်လွန်သွားခြင်း သို့မဟုတ် future တွင်ရှိနေပါက，i တစ်လျှင်ကို ပြန်ပို့ပြီး issuance date ကို update လုပ်သည်။ interval အတွင်း request များကို response header မရေးသားပါ။ Edge proxy သည် ပထမ ၂၂ characters ကို stable routing key အဖြစ် ပြုအုပ်သည်။
- Domain policy: default တွင် CookieDomain::AUTO_TLD ကို သုံးပြီး request Host မှ trailing top-level domain label ကို extract လုပ်သည် (with_tld_level မှတစ်ဆင့် label count ကို adjust လုပ်နိုင်သည်)，CookieDomain::fixed ကို fixed domain ချိတ်ဆက်ခြင်း သို့မဟုတ် CookieDomain::HOST_ONLY ကို current Host only ဖြင့် apply လုပ်နိုင်သည်။
- RealIp: default တွင် proxy request headers ကို မယုံကြည်ဘဲ，.trusted() ကို call လုပ်ပြီးနောက် CF-Connecting-IP၊ X-Real-IP၊ X-Forwarded-For priority order ဖြင့် client real address ကို resolve လုပ်သည်။ မတိုက်ခိုက်ခြင်း သို့မဟုတ် trust မသွင်ထားပါက connection peer address သို့ fallback လုပ်သည်။
- CaptchaToken: retry request header c တွင်ရှိသော base64url captcha credential ကို ဖတ်ကာ context ထဲသို့ inject လုပ်ပေးပြီး，interface verification အတွက် မျှဝေပေးသည်။
- Cors: CorsOrigin::Any၊ CorsOrigin::Echo နှင့် CorsOrigin::Fixed ကို support လုပ်ပြီး，OPTIONS preflight ကို auto intercept လုပ်ကာ 204 ကို return လုပ်သည်။ default တွင် content-type တစ်ခုတည်းကိုသာ allow လုပ်ပြီး，captcha header ကို allow_header(hio_api_captcha::CAPTCHA_HEADER) မှတစ်ဆင့် add လုပ်သည်။
- BodyLimit: middleware stage တွင် request body byte length limit ကို validate လုပ်ပြီး，ကျော်လွန်ပါက 413 Payload Too Large ကို return လုပ်သည်။
- TraceLog: သက်သက်အစပ် Info log target ကို enable လုပ်ထားပါက，request တစ်ခုစီ၏ method၊ path၊ status code၊ peer address နှင့် microsecond duration ကို record လုပ်သည်။

## Wire protocol နှင့် status codes

### Request နှင့် response framing

Request method ကို PUT အဖြစ် fixed လုပ်ထားပြီး，request body သည် icode encoded CallLi တစ်ခုတည်း ဖြစ်သည် -

- id_li: call sequence number list၊ same batch အတွင်း sequence numbers များ တစ်ခုနှင့်တစ်ခု မတူညီဘဲ ကိုယ်တိုင်ဖြစ်သည်
- func_li: ဖန်ရှင် enum ကုဒ် စာရင်းတားလွှာ
- arg_li: input parameters သက်ဆိုင်သော icode encoded byte list

Response သည် HTTP 200 ကို return လုပ်ပြီး，HTTP/1.1 Transfer-Encoding: chunked သို့မဟုတ် HTTP/2၊ HTTP/3 DATA stream အတွင်း explicit length framing ကို သုံးကာ，parsing သည် transport layer packet boundary မှ independent ဖြစ်သည် -

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Same batch အတွင်း call_id များ ကွဲပြားသောကြောင့် actual completion order ဖြင့် write back လုပ်သည်။ Server-side streaming interface များသည် call_id တစ်ခုတည်းအတွက် StreamItem frames များကို လျှောကြိုက်ဖြင့် ထပ်ခါထပ်ခါ emit လုပ်ပြီး，နောက်ဆုံးတွင် StreamEnd သို့မဟုတ် error frame ကို emit လုပ်သည်။ call_id ကို 0 ဖြစ်နေပါက，whole batch decode failure၊ count သို့မဟုတ် size limit ကျော်လွန်ခြင်း စသော batch-level framework error များကို ညွှန်းဆိုသည်။

### စတိတ်ကုဒ် သတ်မှတ်ချက်များ

နိမ့်အခြေ သည် u8 ဖြင့် single call status ကို represent လုပ်ပြီး，framework သည် ဤ semantic များကို reserve လုပ်ထားသည် -

- Ok: unary call success၊ payload သည် return value ၏ icode bytes ဖြစ်သည်
- StreamItem: streaming push single data item၊ payload သည် entry type ၏ icode bytes ဖြစ်သည်
- StreamEnd: streaming push normal end၊ payload သည် empty ဖြစ်သည်
- Err: business layer ကို error ကို return လုပ်သည်၊ payload သည် interface error type ၏ icode bytes ဖြစ်သည်
- Captcha: human verification လိုအပ်၊ payload သည် optional captcha challenge data ဖြစ်သည်
- NeedSignin: login မလုပ်ထားခြင်း သို့မဟုတ် login state ကို invalid ဖြစ်သွားခြင်း
- NoPermission: permission မစွမ်းနိုင်ခြင်း
- RateLimit: rate limit ကို trigger ဖြစ်သွားခြင်း
- MissFunc: function number မရှိပါ သို့မဟုတ် offline ဖြစ်သွားပါသည်
- ArgsInvalid: request body၊ input parameters သို့မဟုတ် captcha request header decode မအောင်ဖြစ်ခြင်း
- BatchLimit: single batch call count သို့မဟုတ် payload size ကို limit ကျော်လွန်ခြင်း
- Internal: server တစ်ဘက် မမျှော်လင့်ထားသော internal error
- MiddlewareErr: middleware ကို reject လုပ်ခြင်း သို့မဟုတ် execution မအောင်ဖြစ်ခြင်း

### captcha retry စနစ်

Multiple concurrent sub-calls တစ်ပြိုင်နက် Captcha ကို trigger ဖြစ်သွားပါက，frontend သည် captcha popup များကို မပေါင်းစပ်ဘဲ，call_id တစ်ခုတစ်လျှင်အလို သက်သက် user-registered async captcha function ကို trigger လုပ်ပြီး，credential ရပြီးနောက် PUT request တစ်ခုတည်းကို ပြန် emit လုပ်ကာ，HTTP request header c တွင် base64url credential ကို carry လုပ်ပြီး server သို့ direct ပို့သည်။

## Code generation နှင့် incremental evolution

### Scanning နှင့် command parameters

Command-line tool သည် clap_args ကို အခြေခံ၍ parameters ကို parse လုပ်ပြီး，specified source directory ထဲတွင် public modules နှင့် functions များကို scan လုပ်သည် -

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positional argument: Rust API source directory path (mod.rs သို့မဟုတ် lib.rs ပါဝင်သော)
- --rs: generated Rust enum၊ route binding နှင့် dispatcher output directory
- --js：ဖော်လုပ်ထားသော frontend encoding/decoding၊ interface function များနှင့် type declaration များ output directory
- --runtime：ဖော်လုပ်ထားသော code တွင် frontend runtime ကို import လုပ်မည့် path၊ default အနေဖြင့် ./_.js
- --icode-pkg：ဖော်လုပ်ထားသော code တွင် icode basic runtime package name ကို import လုပ်မည့်အရာ၊ default အနေဖြင့် @i18n.site/icode
- --bigint-type：သတ်မှတ်ထားသော type alias များကို BigInt encoding/decoding (u64n သို့မဟုတ် i64n) ဖြင့် mapping လုပ်သည်၊ comma ဖြင့်ခွဲခြားသို့မဟုတ် ထပ်တလဲလဲ ထည့်သွင်းခြင်းကို ထောက်ပံ့သည်

### Incremental stable enum နှင့် input parameter structure များ ဖော်လုပ်ခြင်း

Scan တစ်ကြိမ်လျှင် ရှိပြီးဖြစ်သော generated file များကို ဦးစွာဖတ်ယူပြီး function full name ဖြင့် original number များကို align လုပ်သည်။ function အသစ်များကို sequence အတိုင်း number သတ်မှတ်ပေးသည်၊ ဖျက်ထားသော function များ၏ number များကို comment ဖြင့် placeholder အနေဖြင့် ထိန်းသိမ်းပြီး ဘယ်တော့မျှ ပြန်မသုံးပါ၊ နောက်ပိုင်းတွင် အမည်တူ function ကို ပြန်လည်ထည့်သွင်းပါက မူလ number ကို ဆက်လက်အသုံးပြုမည်ဖြစ်သဖြင့် canary release နှင့် hot restart ကြားတွင် နှစ်ဘက်သော version protocol compatibility ကို နိုင်စေသည်။

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

Business function များတွင် framework parameter များအပြင် input parameter များကို အောက်ပါ rule များအတိုင်း အလိုအလျောက် ကိုင်တွယ်သည်။

- Business parameter သုညခုန်းရှိပါက empty payload ကို တိုက်ရိုက်ပို့ပြီး structure ထပ်မံမဖန်တီးပါ။
- Business parameter တစ်ခုတည်းသည် ကိုယ်ပိုင် custom structure ဖြစ်နေပါက ထို structure ကို တိုက်ရိုက်ပြန်လည်အသုံးပြုသည်။
- Scalar၊ container သို့မဟုတ် enum input parameter တစ်ခုတည်းရှိသော function များနှင့် parameter များစွာရှိသော function များအတွက် generated file တွင် hidden input parameter structure ကို အလိုအလျောက် ဖန်တီးပေးပြီး icode metadata tail annotation ကို သယ်ဆောင်စေကာ နောက်ပိုင်းတွင် tail မှ optional parameter များ ထပ်မံထည့်သွင်းနိုင်ပြီး old client compatibility မပျက်စေမည်။
- Business function တစ်ခုက &str သို့မဟုတ် &[u8] ဖြင့် parameter လက်ခံပါက ဖော်လုပ်ထားသော input parameter structure တွင် lifetime parameter ကို အလိုအလျောက်ထည့်သွင်းပြီး request buffer မှ zero-copy ဖြင့် borrow လုပ်ကာ decode လုပ်သည်။ Tail တွင် ဆက်တိုက်ရှိသော Option parameter များကို icode default value marker ကို အလိုအလျောက်ထည့်သွင်းသည်။

### Type reachability tracking နှင့် validation

Scanner သည် routing များမှ exposed interface root type မှစတင်၍ input parameter၊ return value၊ StreamTx entry နှင့် business error များတစ်လျှောက် cross-module နှင့် workspace တွင် reference လုပ်ထားသော custom structure၊ enum နှင့် type alias များကို အောက်သို့ follow လုပ်သည်။

- Interface တွင် တကယ်ရောက်ရှိနိုင်သော type များကိုသာ generate လုပ်ပြီး internal private data structure များကို frontend သို့ မဖော်ထုတ်ပါ။
- Generic structure များကို interface တွင် အသုံးပြုထားသော actual parameter အတိုင်း monomorphize လုပ်ကာ expand လုပ်သည်။ type alias များကို အလိုအလျောက် ဖောက်ထွင်း mapping လုပ်သည်။
- Field များပေါ်ရှိ skip နှင့် constant default attribute များကို sync လုပ်သည်။ Default value တွင် static side တွင် တွက်ချက်၍မရသော complex expression များ ပါဝင်ပါက scan လုပ်နေစဉ်တွင် error ပေးသည်။
- Full 64-bit precision လိုအပ်သော integer type များအတွက် --bigint-type ဖြင့် သတ်မှတ်ထားသော alias များကို BigInt encoding/decoding ဖြင့် mapping လုပ်နိုင်ပြီး browser ၏ double-precision floating-point precision loss မှ ကာကွယ်ပေးသည်။
- ရောက်ရှိနိုင်သော custom type တစ်ခုတွင် icode ၏ Encode သို့မဟုတ် Decode derive မရှိပါက scan လုပ်နေစဉ်တွင် file path ကို တိုက်ရိုက်ရှာဖွေပြီး error ပေးသည်။

### JS output structure နှင့် comment pass-through

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ၏ static compilation style ကို ကိုးကား၍ pure Rust ဖြင့် frontend code generation ကို အကောင်အထည်ဖော်ထားသဖြင့် host Node သို့မဟုတ် Bun runtime dependency မလိုအပ်ပါ။

- Structure နှင့် tuple များကို compact positional array ဖြင့် ဆက်လက်ဖော်ပြသည်။ Compile time တွင် ထပ်တလဲလဲအသုံးပြုသော native combinator များကို shared _e.js နှင့် _d.js တွင် extract လုပ်ထားပြီး same-line signature type များကို အလိုအလျောက် re-export လုပ်ကာ ပြန်လည်အသုံးပြုသည်။ ထို့နောက် bundler ဖြင့် လိုအပ်သလို tree-shake လုပ်သည်။
- Structure များအတွက် field index constant object ကိုလည်း sync လုပ်၍ generate လုပ်ထားသဖြင့် array destructuring ကို ထောက်ပံ့သကဲ့သို့ index constant ဖြင့် field အမည်အလိုက် access လုပ်နိုင်ပြီး object wrapper overhead မရှိပါ။
- Payload မရှိသော enum များအတွက် named integer constant object ကို generate လုပ်သည်။ Payload ပါသော enum များအတွက် discriminated tuple union ကို generate လုပ်သည်။ Business error enum နှင့် structure များကို သက်ဆိုင်ရာ call ၏ error decoder နှင့် အလိုအလျောက် bind လုပ်သည်။
- Interface file တစ်ခုစီသည် ./_.js မှ basic call primitive ကို import လုပ်ပြီး function number၊ input parameter encoder၊ output parameter decoder နှင့် error decoder တို့ကို အလိုအလျောက် bind လုပ်သည်။
- Complete .d.ts declaration file ကိုလည်း sync လုပ်၍ ထုတ်လုပ်ပြီး TypeScript ၏ named tuple များကို အသုံးပြုကာ field အမည်အားလုံး၊ field index constant type နှင့် enum variant definition များကို ထိန်းသိမ်းထားသည်။
- Rust source code တွင်ရှိသော doc comment များကို extract လုပ်ပြီး generate လုပ်ထားသော .js နှင့် .d.ts တွင်ရှိသည့် function၊ parameter၊ structure၊ field နှင့် enum variant များပေါ်သို့ အလိုအလျောက် pass-through လုပ်ပေးသည်။

## ဖရန့်အင်ဘက် မာန်နေထရိုမစ်

### လည်ပတ်မှု ချိန်ညှိမှု

Frontend runtime ./_.js သည် State၊ StatusError နှင့် အောက်ပါ environment configuration hook များကို export လုပ်သည်။

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Interface base address သို့မဟုတ် route prefix ကို သတ်မှတ်ခြင်း
setBase('/api')

// Optional：batching အများဆုံးအကန့်အသတ်ကို ချိန်ညှိခြင်း (default တစ် batch တွင် အများဆုံး 64 ခု၊ 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Async CAPTCHA popup logic ကို register လုပ်ခြင်း၊ trigger တစ်ကြိမ်စီတွင် သီးခြားခေါ်ဆိုပြီး အပြန်အလှန် merge မလုပ်ပါ
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Global status code hook ကို register လုပ်ခြင်း၊ return value ကို unsubscribe လုပ်ရန် အသုံးပြုနိုင်သည်
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Business call နှင့် automatic batching

Generate လုပ်ထားသော frontend function များသည် သာမန် async function များနှင့် တူညီပြီး runtime တွင် routing အလိုက် pending queue ကို ထိန်းသိမ်းထားသည်။ နောက်ဆုံးတွင်ရှိသော optional parameter ဖြင့် signal နှင့် headers ကိုလည်း ပို့ဆောင်နိုင်သည်။

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// တစ်ခုတည်းသော event loop အတွင်း တစ် route တည်းသို့ ပို့သော call များကို microtask မှတစ်ဆင့် တစ်ကြိမ်တည်းသော PUT တစ်ခုအဖြစ် အလိုအလျောက် merge လုပ်သည်
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Destructuring သို့မဟုတ် structure index constant မှတစ်ဆင့် field များကို access လုပ်နိုင်ပြီး ထပ်ဆောင်း wrapper object မရှိပါ
const [uid, name] = user
console.log(uid, name, user[User.name])

// Strongly-typed business error များကို အလိုအလျောက် decode လုပ်ပြီး throw လုပ်သည်
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('စကားဝှက် မမှန်ပါ')
  }
}

// Server-side streaming push က AsyncIterable ကို ပြန်ပေးပြီး AbortSignal မှတစ်ဆင့် လူကိုယ်တိုင် interrupt လုပ်နိုင်သည်
const ac = new AbortController()
for await (const chunk of complete('မင်္ဂလာပါ', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batching နှင့် direct send rules များ။

- တစ် route တည်းရှိ single-argument call များကို queue ထဲသို့ ထည့်ပြီး ပထမဆုံး entry ဝင်လာသည့်အခါ microtask ကို schedule လုပ်ကာ တစ်ပြိုင်နက် flush လုပ်သည်။ Queue တွင်ရှိသော entry အရေအတွက် သို့မဟုတ် encoded byte count သည် အများဆုံးအကန့်အသတ်ကို ရောက်ရှိပါက ချက်ချင်းစောစော ပို့ဆောင်သည်။
- CAPTCHA request header c ပါသော retry call၊ တစ် batch ၏ byte threshold ကို ကျော်လွန်သော oversized payload နှင့် server-side streaming call များသည် batching queue ကို bypass လုပ်ပြီး သီးခြား PUT request ကို စတင်သည်။ ထိုသို့ဖြင့် frontend က streaming request ကို cancel လုပ်သည့်အခါ တစ် batch တွင်ပါသော short call များ မမှားမယွင်း cut off မခံရစေမည်။

## ဒိုင်းနမစ် ဆာတီဖိတ် ကက်ရှ်

Multi-domain TLS နှင့် QUIC scenario များအတွက် certificate loading contract နှင့် single-core lock-free cache ကို ပံ့ပိုးပေးသည်။

- Decoupled storage adaptation：hio_cert_trait::CertLoader သည် Send constraint မလိုအပ်ဘဲ အောက်ခံတွင် thread-local connection pool ကို တိုက်ရိုက်ထိန်းသိမ်းနိုင်သည်။ load သည် optional SNI ကို လက်ခံပြီး (SNI မရှိပါက CertScope::Default ကို ပြန်ပေးနိုင်သည်)၊ Exact နှင့် Wildcard scope များကိုလည်း ထောက်ပံ့သည်။
- Concurrent merge နှင့် eviction：hio_cert::CertStore သည် single-core Rc ဖြင့် shared လုပ်ထားပြီး concurrent လာရောက်သော တစ် domain တည်းသော cold load များကို တစ်ကြိမ်တည်းသော origin fetch အဖြစ် merge လုပ်ကာ timeout ဖြင့် ထိန်းချုပ်သည်။ S3-FIFO နှင့် LRU eviction strategy၊ empty result နှင့် error negative cache၊ background scheduled cleanup တို့ကိုလည်း ထောက်ပံ့သည်။
- Expired safe deletion：Certificate သက်တမ်းကုန်ဆုံးသွားကြောင်း တွေ့ရှိပါက leaf certificate ၏ SHA-256 fingerprint ပါဝင်သော ExpiredCert ကို CertLoader::remove သို့ ပို့ဆောင်သည်။ ထိုသို့ဖြင့် concurrent renewal scenario များတွင် certificate အသစ်ကို မမှားမယွင်း delete မခံရစေမည်။
- Cross-protocol reuse：တစ်ခုတည်းသော CertStore က resolve_tcp နှင့် resolve_quic မှတစ်ဆင့် သတ်မှတ်ထားသော ALPN list အလိုက် TCP နှင့် QUIC server configuration များကို သီးခြားဖန်တီးကာ cache လုပ်သည်။ ထို့ပြင် SniResolve interface ကို implement လုပ်ကာ TLS handshake နှင့် တိုက်ရိုက်ဆက်သွယ်သည်။

## Graceful shutdown နှင့် zero-downtime restart

### Shutdown signal နှင့် connection drain

ဆာဗာဘက်က hio_signal::ShutdownFlag（Server::with_shutdown_flag သို့မဟုတ် facade Server::with_ctrl_c）မှတစ်ဆင့် interrupt နှင့် termination signal များကို စောင့်ကြည့်သည်：

- signal ရရှိသည်နှင့်တစ်ပြေးညီ connection အသစ်များကို လက်ခံခြင်းကို ချက်ချင်းရပ်ဆိုင်းပြီး idle long connection များကို နိုးထစေကာ ပိတ်သည်။ ထို့အပြင် active HTTP/2 နှင့် HTTP/3 connection များသို့ GOAWAY frame ပို့၍ client များကို ပြောင်းရွှေ့ရန် အသိပေးသည်။
- in-flight request များနှင့် active stream များ drain_timeout window အတွင်း သဘာဝအလျောက် ပြီးဆုံးသည်အထိ စောင့်ဆိုင်းပြီး၊ timeout ပြီးပါက ကျန် connection များကို စနစ်တကျ ပြန်လည်ရယူကာ process ထဲမှ ထွက်ခွာသည်။

### Linux hot restart နှင့် systemd ပူးပေါင်းမှု

Linux per-core independent event loop architecture ကို ရည်ရွယ်ထားပြီး hio_restart နှင့် hio_quic_dcid တို့ ပူးပေါင်း၍ packet မဆုံးရှုံးစေဘဲ hot restart ကို အကောင်အထည်ဖော်သည်：

- Kernel traffic splitting နှင့် TCP migration—worker core တစ်ခုစီက SO_REUSEPORT မှတစ်ဆင့် port ကို listen လုပ်သည်။ Linux ၌ KernelRouter က shared mapping table ကို ဖန်တီးပြီး BpfProg（BPF_PROG_TYPE_SK_REUSEPORT）ကို mount လုပ်သည်။ instance အသစ် ready ဖြစ်သည်နှင့် active_gen generation ကို ပြောင်းလဲကာ connection အသစ်များကို process အသစ်ထဲ ဝင်ရောက်စေပြီး net.ipv4.tcp_migrate_req နှင့် ပေါင်းစပ်၍ accept မလုပ်ရသေးသော handshake connection များကို ပြောင်းရွှေ့သည်။
- DCID အခြေပြု QUIC routing—QUIC ဆာဗာဘက်က magic number version၊ generation number နှင့် worker core number တို့ကို target connection identifier DcidRoute ထဲ encode လုပ်သည်။ upgrade window အတွင်း eBPF program က long-header handshake packet များကို generation အသစ်သို့ ပို့ပြီး generation အဟောင်းပါသော short-header data packet များကို process အဟောင်း၏ သက်ဆိုင်ရာ core ထံ ပြန်လည်ပို့သည်။ process အဟောင်းက HTTP/3 GOAWAY ကို ထုတ်ပြန်ကာ client များကို ပြောင်းရွှေ့ရန် လမ်းညွှန်ပေးသည်။
- systemd coordination process—service unit သည် Type=notify mode ကို အသုံးပြုပြီး SdNotify မှတစ်ဆင့် systemd ထံ Ready၊ Reloading နှင့် Stopping status များကို report လုပ်ကာ Unix domain socket မှတစ်ဆင့် BPF mapping table file descriptor များကို handoff လုပ်ပြီးမှ instance အဟောင်းကို drain ဖြစ်စေရန် အသိပေးသည်။
- development machine နှင့် restricted environment အတွက် fallback—macOS သို့မဟုတ် CAP_BPF / CAP_NET_ADMIN privilege မရှိသော environment များတွင် Unix domain socket SCM_RIGHTS（handoff_listener）မှတစ်ဆင့် listen file descriptor ကို handoff လုပ်ပြီး GOAWAY နှင့် ပေါင်းစပ်ကာ connection drain ကို ပြီးဆုံးစေရန် အလိုအလျောက် degrade လုပ်သည်။
