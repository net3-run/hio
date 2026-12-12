# hio_api

Isang pinag-isang HTTP (HTTP/1.1, HTTP/2, HTTP/3), dinamikong certificate cache, at streaming batch processing framework na nakabatay sa hio thread-local asynchronous runtime at sa [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) columnar binary encoding/decoding.

Ang lahat ng RPC request ay gumagamit ng PUT; ang input, output, at mga business error ay naka-encode gamit ang icode. Sinusuportahan ng isang request ang multi-path concurrent calls at server-side streaming push, at awtomatikong nabubuo ang incremental enumeration at browser-side call modules sa pamamagitan ng pure-convention zero-macro scanning.

## Mga Layunin ng Disenyo

- Pinag-isang multi-protocol server: Sa default, nagbibigay ng HTTP/1.1; ayon sa pangangailangan, maaaring i-enable ang TLS, HTTP/2, at ang ganap na sariling-develop na QUIC at HTTP/3, habang naglalantad ng pare-parehong routing at streaming response abstraction.
- Thread-local zero-lock architecture: Ipinagpapatuloy ang hio model kung saan eksklusibo sa bawat core ang event loop; hindi nagdadagdag ng cross-core locks, atomic operations, o dynamic dispatch boxing sa hot path, at ginagawang single-state sa compile time ang middleware chain.
- Grouped batch processing at multi-path streaming: Sinusuportahan ang pag-mount ng hiwalay na middleware sa bawat route; ang mga concurrent call sa iisang route ay pinagsasama sa isang PUT request. Isinasagawa ito nang concurrent sa server at isinusulat pabalik bilang streaming frames ayon sa pagkakasunod-sunod ng pagkumpleto; sinusuportahan din ang tuloy-tuloy na server-side push para sa isang call.
- Write-header barrier mechanism: Ini-scan ng code generator sa compile time kung kasama sa interface signature ang SetCookie o SetHeader at bumubuo ng RpcHandler::writes_head. Pinipigilan ng server ang pag-flush ng response header hanggang matapos ang lahat ng write-header call; kapag handa na ang lahat, pinagsasama at ipinapadala ang mga header, saka ipinagpapatuloy ang streaming output.
- Single-core zero-lock dynamic certificate cache: Naglo-load at nagsasama ng mga certificate ayon sa SNI para sa mga concurrent request; sinusuportahan ang wildcard sharing at expiration callback. Ang iisang cache instance ay naglalabas ng magkahiwalay na TCP at QUIC server configurations ayon sa ALPN.
- Pure-convention zero-macro code generation: Gumagamit ng Rust syntax parsing para i-scan ang mga tinukoy na directory at mga pampublikong asynchronous function; pinapanatili nang incremental ang function enumeration at dispatcher na hindi na muling ginagamit ang mga numero. Bumubuo rin ito ng JS modules na may tree-shaking ayon sa pangangailangan at kumpletong type declarations, alinsunod sa [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Walang-abala na awtomatikong batch merging at CAPTCHA retry: Sa browser runtime, awtomatikong pinagsasama ng mga microtask ang mga call ayon sa route; ang mga server-side streaming call ay ipinapadala nang hiwalay at sinusuportahan ang pag-cancel. Kapag lumabas ang CAPTCHA status code, hindi pinagsasama ang mga popup; bawat call ay muling ipinapadala nang hiwalay, at ang credentials ay ibinabalik sa pamamagitan ng request header.
- Zero-interrupt restart at graceful shutdown: Isinasama ang ShutdownFlag signal para sa pag-drain bago mag-shutdown. Para sa Linux, nagbibigay ng zero-packet-loss hot-restart flow kasama ang systemd, na sumasaklaw sa TCP migration at QUIC kernel routing na nakabatay sa DCID encoding.

## Pagkakahati ng mga Module

Ang api directory ay naglalaman lamang ng upper-level RPC suite:

- api/core (hio_api_core): Ang streaming batch processing kernel na nakabatay sa icode; tumutukoy sa explicit response framing, State status codes, Ctx request context at attribute reading, same-batch extractor cache, RpcHandler::writes_head write-header barrier, at StreamTx.
- api/cookie (hio_api_cookie): Middleware para sa device Cookie at extractor para sa DeviceId; ang bawat i Cookie ay naglalaman ng fixed-length identifier at petsa ng pag-isyu.
- api/captcha (hio_api_captcha): Extractor para sa CAPTCHA retry credentials; nagde-decode ng no-padding base64url mula sa c header.
- api/gen (hio_api_gen / hio-api-gen): Command-line tool para sa Rust syntax scanning at code generation; gumagamit ng clap_args para i-parse ang mga parameter at naglalabas ng incremental at stable na Func enumeration, server-side dispatcher, front-end encoding/decoding modules, at type declarations.
- api/js: Browser-side runtime na _.js; nagbibigay ng microtask queue para sa awtomatikong batch merging, streaming frame parsing, hiwalay na CAPTCHA retry, at status code hooks.

## Ergonomics ng Backend

### Pure-convention zero-macro interface definition

Batay sa directory convention ng [hpc](https://github.com/i18n-site/hpc), ini-scan ang mga pampublikong sub-module sa root directory para maging kaukulang routing group. Ang mga pampublikong asynchronous function sa loob ng sub-module ay direktang inilalantad bilang interface, nang hindi nangangailangan ng mga procedural macro sa mga business function.

Halimbawa, ganito ang directory mapping:

- Ang pub mod pub_api sa api/mod.rs ay inilalantad bilang routing module na gen::pub_api
- Ang pub async fn signin sa api/auth.rs ay inilalantad bilang interface sa ilalim ng grupong iyon

Awtomatikong kinikilala ang mga parameter ayon sa type sa yugto ng syntax parsing:

- Ang mga framework primitive at handle, kabilang ang &Ctx, SetCookie, SetHeader, at StreamTx, ay hindi isinasama sa front-end parameter list.
- Ang mga extractor ay pare-parehong idinedeklara gamit ang Ext, halimbawa, Ext(user): Ext<AuthUser>; para sa mga business type, isulat ang buong path, tulad ng Ext<hio_srv_mw::Ip> o Ext<hio_api_cookie::DeviceId>, at awtomatikong kukunin ito ng server-side context.
- Ang lahat ng iba pang parameter ay ini-map sa front-end call arguments ayon sa pagkakasunod-sunod ng deklarasyon, at ang buong payload ay ipinapadala gamit ang icode encoding.

Halimbawa ng pagsulat ng business function:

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

// Single-argument call: Puwedeng laktawan ang pangalawang generic parameter kung hindi kailangan ng custom error type
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Custom extractor at strongly-typed business error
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

// Response-header interface: Kung kasama sa signature ang SetCookie o SetHeader, mamarkahan ito bilang true sa writes_head ng generated code
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Nagbabalik ng CAPTCHA status code na may opsyonal na challenge payload
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Awtomatikong kino-convert ng ? ang mga business error sa strongly-typed error frame
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server-side streaming push: Patuloy na nagpapadala ng mga entry gamit ang StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kapag naputol ang koneksyon ng client, magbabalik ng error ang send; agad na lalabas at mag-aalis ng upstream task
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Mga Extractor at Same-Batch Cache

Ang isang batch ng concurrent calls ay nagbabahagi ng parehong request context na Ctx. Kapag naipatupad na ang isang custom extractor bilang Extract, ini-cache ito sa thread-local context ayon sa TypeId sa loob ng parehong batch, para maiwasan ang paulit-ulit na pag-query sa login state o database ng maraming concurrent sub-call.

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
      // Direktang ititigil ang kasalukuyang sub-call gamit ang framework status code
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-header Barrier at Concurrent Execution

Kailangang maipadala ang HTTP response header bago ang unang response body chunk; kung hindi, hindi na makakapagpadala ang server ng Set-Cookie.

Bumubuo ang code generator ng RpcHandler::writes_head(&self, func_id: u32) -> bool batay sa signature ng business function. Pinipili ng server ang output mode batay sa kung may write-header call sa batch:

- Kung walang write-header interface ang ordinaryong batch, agad na ifa-flush ng outer middleware ang HTTP response header pagkatapos isulat ang mga header; sabay-sabay na isasagawa ang mga sub-call at isusulat pabalik ang mga frame ayon sa pagkakasunod-sunod ng pagkumpleto.
- Kapag kasama sa isang batch ang mga write-head interface, sabay-sabay pa ring sinisimulan ang lahat ng sub-call, ngunit ipinagpapaliban ang pagpapadala ng HTTP response header hangga't hindi pa tapos ang lahat ng write-head interface; ang mga frame ng ordinaryong call na mas maagang natapos ay pansamantala iniimbak sa memory buffer, at kapag natapos o maagang lumabas ang huling write-head interface, pinagsasama ang mga response header at agad itong ipinapadala, pagkatapos inililinis ang buffer at ibinabalik ang direct streaming output.

### Routing, middleware, at pagsisimula

Ang routing ay gumagamit ng chain-style generic assembly, at sinusuportahan ang sabay na pag-iral ng ordinaryong HTTP routing at batch processing routing para sa mga grupo; ang lahat ng routing at middleware ay pinagsasama sa monomorphization sa compile time, walang overhead para sa dynamic dispatch. Ang mga layer ay naka-wrap mula loob palabas ayon sa pagkakasunod ng pagrehistro; ang mga mas bagong rehistradong layer ay nasa panlabas na antas at una nang tumanggap ng request.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Pampublikong grupo: i-mount ang device-identifier Cookie middleware
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Authentication group: maaaring magkabit ng hiwalay na middleware ayon sa pangangailangan bago isama sa pangunahing routing
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Ordinaryong HTTP routing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Pampublikong panlabas na middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Kailangang hayagang i-enable ang credentials para sa cross-origin ng device Cookie
        .with_credential(true)
        // Kailangang hayagang payagan ang CAPTCHA retry header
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

Ang hio_srv::Server sa underlying layer ay nagbibigay ng mga explicit driver entry point na Server::on(core, addr) at Server::with_listener(listener); kapag naka-enable ang h3 feature, maaaring gamitin ang with_alt_svc at serve_h3(app, h3_cfg) para sabay na maglingkod ng HTTP/1.1, HTTP/2, at HTTP/3 sa iisang port, na pinagsasama ang iisang routing, middleware, at shutdown flag.

### Middleware at mga tool para sa request

Ginawa na thread-local middleware at extractor ang [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) at [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip). Ang device Cookie ay ibinibigay ng `hio_api_cookie`, ang pangkalahatang HTTP middleware ay mula sa `hio_srv_mw`, at ang CAPTCHA credential ay mula sa `hio_api_captcha`:

- CookieI: Isang i Cookie lang ang ginagamit, na may value na labing-anim na byte na device identifier kasama ang fixed-length na apat na karakter para sa issue date; kung wala o ilegal ito, bubuo ng random bytes at i-e-encode bilang base64url bago ipadala, na may mga attribute na HttpOnly, Secure, Path=/, at Partitioned, at itatakda ang validity sa maximum na apat na raang araw.
- Awtomatikong renewal: Kapag lumampas ng issue date sa default na humigit-kumulang labindalawang araw na renewal interval, o nasa hinaharap, muling ipapadala ang parehong i at ia-update ang issue date; ang mga request sa loob ng interval ay hindi magsusulat ng response header. Kinukuha ng edge proxy ang unang 22 na karakter bilang stable na routing key.
- Domain policy: Sa default, ginagamit ang CookieDomain::AUTO_TLD para kunin ang huling main domain label mula sa Host ng request (maaaring i-adjust ang bilang ng label gamit ang with_tld_level); sinusuportahan din ang CookieDomain::fixed para sa fixed domain o CookieDomain::HOST_ONLY para gumana lang sa kasalukuyang Host.
- RealIp: Sa default, hindi pinagkakatiwalaan ang mga proxy request header; pagkatapos tawagin ang .trusted(), sinusuri ang tunay na address ng client ayon sa prayoridad na CF-Connecting-IP, X-Real-IP, at X-Forwarded-For. Kung walang tumugma o hindi naka-enable ang trust, babalik ito sa peer address ng connection.
- CaptchaToken: Binabasa ang base64url CAPTCHA credential sa retry request header c at ini-inject ito sa context para ma-verify ng interface.
- Cors: Sinusuportahan ang CorsOrigin::Any, CorsOrigin::Echo, at CorsOrigin::Fixed, at awtomatikong hinihinto ang OPTIONS preflight at nagbabalik ng 204; sa default, content-type lang ang pinapayagan, at idinadagdag ang CAPTCHA header gamit ang allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: Sinusuri sa middleware stage ang maximum na byte length ng request body; kung lumampas, nagbabalik ng 413 Payload Too Large.
- TraceLog: Kapag naka-enable ang kaukulang Info log target, itinatala ang method, path, status code, peer address, at microsecond latency ng bawat request.

## Line protocol at mga status code

### Pag-frame ng request at response

Ang request method ay palaging PUT, at ang request body ay isang solong CallLi na naka-encode sa icode:

- id_li: Listahan ng mga call sequence number; walang magkakatulad na number sa loob ng iisang batch
- func_li: Listahan ng mga function enumeration number
- arg_li: Listahan ng mga icode-encoded byte para sa kaukulang input parameter

Ang response ay nagbabalik ng HTTP 200, at sa loob ng HTTP/1.1 Transfer-Encoding: chunked o ng DATA stream ng HTTP/2 at HTTP/3, gumagamit ng explicit-length framing; ang parsing ay hiwalay sa mga packet boundary ng transport layer:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Sa loob ng iisang batch, ang iba't ibang call_id ay isinusulat pabalik ayon sa aktwal na pagkakasunod ng pagkumpleto; para sa server-side streaming interface, magpapadala ito ng sunod-sunod na StreamItem frame para sa parehong call_id, at sa huli ay magpapadala ng StreamEnd o error frame. Kapag 0 ang call_id, nangangahulugan ito ng batch-level framework error tulad ng kabiguan sa pag-decode ng buong batch, o paglampas sa limitasyon ng bilang o laki.

### Depinisyon ng mga status code

Gumagamit ang underlying layer ng u8 para katawanin ang status ng isang call, at inilaan ng framework ang mga sumusunod na kahulugan:

- Ok: Matagumpay ang unary call; ang payload ay ang icode byte ng return value
- StreamItem: Isang stream push para sa isang data entry; ang payload ay ang icode byte ng entry type
- StreamEnd: Normal na pagtatapos ng stream push; walang payload
- Err: May error na ibinalik ng business layer; ang payload ay ang icode byte ng interface error type
- Captcha: Kailangan ng human verification; ang payload ay optional na CAPTCHA challenge data
- NeedSignin: Hindi naka-log in o expired ang login state
- NoPermission: Hindi sapat ang pahintulot
- RateLimit: Na-trigger ang rate limiting
- MissFunc: Hindi umiiral o hindi na aktibo ang function number
- ArgsInvalid: Nabigo ang pag-decode ng request body, input parameter, o CAPTCHA request header
- BatchLimit: Lumampas sa limitasyon ang bilang ng mga call o laki ng payload sa isang batch
- Internal: Hindi inaasahang internal error sa server
- MiddlewareErr: Tinanggihan o nabigo ang middleware

### Mekanismo para sa muling pagsubok ng CAPTCHA

Kapag sabay-sabay na nag-trigger ng Captcha ang maraming concurrent sub-call, hindi pinagsasama ng frontend ang mga CAPTCHA popup; sa halip, para sa bawat call_id, hiwalay nitong pinapatakbo ang asynchronous CAPTCHA function na nirehistro ng user. Pagkatapos makuha ang credential, magpapadala ito ng hiwalang PUT request at dadalhin ang base64url credential sa server sa pamamagitan ng HTTP request header c.

## Pagbuo ng code at incremental na ebolusyon

### Pag-scan at mga command parameter

Ang command-line tool ay gumagamit ng clap_args para i-parse ang mga parameter at i-scan ang mga pampublikong module at function sa loob ng tinukoy na source code directory:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positional parameter: Path ng Rust API source code directory (na naglalaman ng mod.rs o lib.rs)
- --rs: Output directory para sa nabuong Rust enum, routing binding, at dispatcher
- --js：Direktoryo para sa output ng frontend encoding/decoding, mga interface function, at type declaration na nabuo
- --runtime：Path para i-import ang frontend runtime sa nabuong code; default ay ./_.js
- --icode-pkg：Pangalan ng icode base runtime package na ini-import sa nabuong code; default ay @i18n.site/icode
- --bigint-type：I-map ang tinukoy na type alias sa BigInt encoding/decoding (u64n o i64n); suportado ang paghihiwalay gamit ang kuwit o paulit-ulit na pagpasa

### Pagbuo ng incremental at stable na mga enum at input parameter structure

Sa bawat scan, babasahin muna ang mga umiiral na generated file at ipag-aayos ang mga ito ayon sa orihinal na numero batay sa buong pangalan ng function; ang mga bagong function ay bibigyan ng sunod-sunod na numero. Ang mga binurang function ay mananatili bilang comment na may hawak na numero at hindi na muling gagamitin. Kung maibabalik sa hinaharap ang function na may parehong pangalan, ipagpapatuloy ang orihinal na numero upang matiyak ang compatibility ng protocol sa pagitan ng mga nauna at kasunod na bersyon habang nasa gray release at hot restart:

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

Para sa mga input parameter ng business function maliban sa mga framework parameter, awtomatikong ipoproseso ayon sa mga sumusunod na tuntunin:

- Kapag walang business parameter, direktang magpapadala ng walang laman na payload at hindi na bubuo ng karagdagang structure.
- Kapag ang nag-iisang business parameter ay isa nang custom structure, direktang gagamitin muli ang structure na iyon.
- Para sa isang scalar, container, o enum input parameter, gayundin sa mga function na may maraming parameter, awtomatikong bubuuin sa generated file ang isang nakatagong input parameter structure upang magdala ng icode metadata footer. Madali itong makakadagdag ng mga optional parameter sa dulo sa hinaharap nang hindi nasisira ang compatibility sa mga lumang client.
- Kung tumatanggap ang business function ng parameter gamit ang &str o &[u8], awtomatikong dadalhin ng nabuong input parameter structure ang lifetime parameter at magde-decode sa pamamagitan ng zero-copy borrowing mula sa request buffer; ang magkakasunod na Option parameter sa dulo ay awtomatikong lalagyan ng icode default value marker.

### Pagsubaybay at pag-verify sa type reachability

Magsisimula ang scanner mula sa root type ng interface na inilalantad ng bawat route, at susubaybayan pababa ang mga custom structure, enum, at type alias na tinutukoy sa iba't ibang module at workspace sa pamamagitan ng mga input parameter, return value, StreamTx entry, at business error:

- Ang mga type na talagang naaabot ng interface lamang ang bubuuin; hindi ilalantad sa frontend ang mga internal na pribadong data structure.
- Ang mga generic structure ay i-e-expand sa isang monomorphic na anyo batay sa actual argument ng interface; awtomatikong dadaanin ang type alias sa mapping.
- Isabay ang skip at constant default attribute sa mga field; kung ang default value ay naglalaman ng kumplikadong expression na hindi kayang i-evaluate sa static end, mag-ulat ng error sa panahon ng scan.
- Para sa mga integer type na nangangailangan ng buong 64-bit precision, suportado ang paggamit ng --bigint-type upang i-map ang tinukoy na alias sa BigInt encoding/decoding, para maiwasan ang pagkawala ng precision dahil sa double-precision floating point sa browser.
- Kung kulang ang isang naaabot na custom type ng icode Encode o Decode derivation, direktang matutukoy ang file path at mag-uulat ng error sa yugto ng scan.

### Istraktura ng JS output at pagpapasa ng mga comment

Batay sa static compilation style ng [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), ang frontend code generation ay ipinapatupad gamit ang purong Rust, nang hindi nangangailangan ng host Node o Bun runtime dependency:

- Ang mga structure at tuple ay gumagamit pa rin ng compact na position-based array representation. Sa panahon ng compilation, ang mga paulit-ulit na ginagamit na native combinator ay inililipat sa shared na _e.js at _d.js; ang mga type na may parehong signature ay awtomatikong muling ini-export para magamit muli, kasama ng packager para sa on-demand tree-shaking.
- Para sa mga structure, sabay na bubuuin ang mga field index constant object. Sinusuportahan nito ang array destructuring, gayundin ang pag-access sa mga field ayon sa pangalan gamit ang index constant, nang walang karagdagang object wrapping overhead.
- Ang mga enum na walang payload ay bubuuin bilang mga named integer constant object; ang mga enum na may payload ay bubuuin bilang discriminable tuple union. Ang mga business error enum at structure ay awtomatikong i-ba-bind sa error decoder na tumutugma sa kaukulang call.
- Bawat interface file ay mag-i-import ng mga basic call primitive mula sa ./_.js, at awtomatikong i-ba-bind ang function number, input parameter encoder, output parameter decoder, at error decoder.
- Sabay ding maglabas ng kumpletong .d.ts declaration file, gamit ang mga named tuple ng TypeScript para mapanatili ang lahat ng field name, field index constant type, at enum variant definition.
- Kunin ang mga dokumentasyon comment mula sa Rust source code at awtomatikong ipasa ang mga ito sa mga function, parameter, structure, field, at enum variant sa nabuong .js at .d.ts.

## Human factors sa frontend

### Konfigurasyon ng runtime

Ang frontend runtime na ./_.js ay nag-e-export ng State, StatusError, at ang mga sumusunod na environment configuration hook:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Itakda ang base address ng interface o route prefix
setBase('/api')

// Opsyonal: I-adjust ang batch limit (default: hanggang 64 na entry at 256 KiB bawat batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// I-register ang asynchronous verification code popup logic; bawat trigger ay hiwalay na tatawagin at hindi pagsasamahin
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// I-register ang global status code hook; ang return value ay maaaring gamitin para kanselahin ang subscription
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Mga business call at awtomatikong batching

Ang nabuong frontend function ay katulad ng isang ordinaryong asynchronous function. Sa runtime, pinapanatili nito ang isang outbound queue ayon sa route, at sinusuportahan ang pagpasa ng signal at headers sa pamamagitan ng huling optional parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Ang mga call na ipinadala sa parehong route sa loob ng iisang event loop ay awtomatikong pagsasamahin sa isang PUT sa pamamagitan ng microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Maaaring i-access ang mga field sa pamamagitan ng destructuring o structure index constant, nang walang karagdagang object wrapping
const [uid, name] = user
console.log(uid, name, user[User.name])

// Ang strongly-typed na business error ay awtomatikong ida-decode at ipo-throw
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Maling password')
  }
}

// Ang server-side streaming push ay nagbabalik ng AsyncIterable, at sinusuportahan ang aktibong pag-interrupt gamit ang AbortSignal
const ac = new AbortController()
for await (const chunk of complete('你好', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Mga tuntunin para sa batching at direct sending:

- Ang mga single-call sa parehong route ay ilalagay sa queue, at isang microtask ang i-schedule para sa sabay-sabay na pag-flush sa pagdaragdag ng unang entry; kapag naabot na ng queue ang limitasyon sa bilang ng entry o encoded byte, agad itong ipapadala nang mas maaga.
- Ang mga retry call na may verification code request header c, mga napakalaking payload na lumampas sa byte threshold ng isang batch, at mga server-side streaming call ay awtomatikong lalampas sa batching queue at mag-iinitiate ng hiwalay na PUT request, para maiwasan ang aksidenteng pagkaputol ng mga maikling call sa parehong batch kapag kinansela ng frontend ang isang streaming request.

## Dynamic certificate cache

Para sa mga multi-domain TLS at QUIC scenario, nagbibigay ito ng certificate loading contract at single-core lock-free cache:

- Decoupled storage adaptation: Ang hio_cert_trait::CertLoader ay hindi nangangailangan ng Send constraint; maaari nitong direktang hawakan ang thread-local connection pool sa underlying layer. Tinatanggap ng load ang opsyonal na SNI (kapag walang SNI, maaari itong magbalik ng CertScope::Default), at sinusuportahan ang Exact at Wildcard scope.
- Concurrent merge at eviction: Ang hio_cert::CertStore ay ibinabahagi gamit ang single-core Rc. Ang sabay-sabay na dumarating na cold load para sa parehong domain ay pagsasamahin sa isang source fetch at kontrolado ng timeout; sinusuportahan nito ang S3-FIFO at LRU eviction policy, empty result at error negative cache, at background periodic cleanup.
- Safe deletion para sa expired na certificate: Kapag natukoy na expired na ang certificate, ipapasa sa CertLoader::remove ang isang ExpiredCert na naglalaman ng SHA-256 fingerprint ng leaf certificate, para maiwasan ang aksidenteng pagbura sa bagong certificate sa concurrent renewal scenario.
- Cross-protocol reuse: Ang parehong CertStore ay gumagamit ng resolve_tcp at resolve_quic para buuin at i-cache ang TCP at QUIC server configuration ayon sa naka-configure na ALPN list, at ipinapatupad ang SniResolve interface para direktang kumonekta sa TLS handshake.

## Maayos na shutdown at zero-interrupt restart

### Shutdown signal at connection draining

Pinapakinggan ng server ang mga interrupt at termination signal sa pamamagitan ng hio_signal::ShutdownFlag (Server::with_shutdown_flag o ang facade na Server::with_ctrl_c):

- Sa pagtanggap ng signal, agad itong ititigil ang pagtanggap ng mga bagong koneksyon, gigisingin ang mga idle na long-lived connection at isasara ang mga ito; sabay-sabay, magpapadala ito ng GOAWAY frame sa mga aktibong HTTP/2 at HTTP/3 connection upang ipaalam sa client na lumipat.
- Hintayin na natural na makumpleto ang mga in-flight request at aktibong stream sa loob ng drain_timeout window; pagkatapos ng timeout, maayos na i-recycle ang mga natitirang koneksyon at i-exit ang proseso.

### Linux hot restart na may kaugnayan sa systemd

Para sa arkitekturang may hiwalay na event loop sa bawat core sa Linux, isinasakatuparan ng hio_restart at hio_quic_dcid ang zero-packet-loss hot restart:

- Kernel steering at TCP migration: Pinapakinggan ng bawat worker core ang port gamit ang SO_REUSEPORT; sa Linux, gumagawa ang KernelRouter ng shared mapping table at nagmo-mount ng BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); kapag handa na ang bagong instance, ipapalit nito ang active_gen generation upang mapunta ang mga bagong koneksyon sa bagong proseso, at kasama ang net.ipv4.tcp_migrate_req, inililipat nito ang mga handshake connection na hindi pa naa-accept.
- QUIC routing batay sa DCID: I-e-encode ng QUIC server ang magic version, generation number, at worker core number sa target connection identifier na DcidRoute; sa loob ng upgrade window, idedeliver ng eBPF program ang mga long-header handshake packet sa bagong generation, at ibabalik ang mga short-header data packet na may lumang generation sa kaukulang core ng lumang proseso; tutulungan ng lumang proseso sa pagpapadala ng HTTP/3 GOAWAY upang gabahan ang client sa paglipat.
- Proseso ng koordinasyon sa systemd: Gumagamit ang service unit ng Type=notify mode; ipinapahiwatig ng SdNotify sa systemd ang mga status na Ready, Reloading, at Stopping, at pagkatapos ay ipinapasa ang BPF mapping table file descriptor sa pamamagitan ng Unix domain socket bago ipaalam sa lumang instance na ubusin ang mga koneksyon.
- Fallback para sa development machine at mga environment na may limitasyon: Sa macOS o sa mga environment na walang CAP_BPF / CAP_NET_ADMIN na pahintulot, awtomatikong bababa ito sa pagpapasa ng listening file descriptor sa pamamagitan ng Unix domain socket SCM_RIGHTS (handoff_listener), at sasamunan ng GOAWAY upang matapos ang pag-ubos ng mga koneksyon.
