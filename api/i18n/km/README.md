# hio_api

ប្រព័ន្ធ HTTP បង្រួបបង្រួម (HTTP/1.1, HTTP/2, HTTP/3) ដែលផ្អែកលើ runtime អសមមាត្រតាម thread hio និងការកូដ/ដេកូដប៊ីណារីបែបជួរឈរ [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) រួមមានស្តុកកាតស៊ីស៊ីនថិក និងការដំណើរការបាច់តាមស្ទ្រីម។

ការស្នើសុំ RPC ទាំងអស់ប្រើ PUT ជាស្តង់ដារ ដោយទិន្នន័យចូល ទិន្នន័យចេញ និងកំហុសអាជីវកម្មត្រូវបានកូដតាម icode ។ ការស្នើសុំមួយគាំទ្រការហៅពហុផ្លូវ និងការផ្ញើស្ទ្រីមពីមេ ហើយតាមរយៈការស្កេនដោយគ្មានម៉ាក្រូផ្អែកលើកិច្ចព្រមព្រៀងសុទ្ធ វាបង្កើត incremental អេនុម និងម៉ូឌុលហៅពីក្បាលរុក្ខជាតិដោយស្វ័យប្រវត្តិ។

## គោលដៅរចនា

- មេដែលបង្រួបបង្រួមពហុពិធីការ៖ ជាលំនាំដើមផ្តល់ HTTP/1.1 ហើយបើក TLS, HTTP/2 និង QUIC ដែលអភិវឌ្ឍដោយខ្លួនឯងទាំងស្រុង, HTTP/3 តាម feature តាមតម្រូវការ ដោយបង្ហាញអាប់ស្ត្រាក់ស្រទាប់ផ្លូវ និងឆ្លើយតបស្ទ្រីមដែលស៊ីសង្វាក់ទៅកាន់ខាងក្រៅ។
- ស្ថាបត្យកម្ម thread-local គ្មានសោ៖ បន្តប្រើគំរូ event loop ឯកជនក្នុងមួយស្នូលរបស់ hio ដោយផ្លូវក្តៅមិនបញ្ចូល cross-core lock, atomic operation ឬ dynamic dispatch boxing ទេ ហើយ chain មីដលវែរត្រូវធ្វើឱ្យ monomorphized នៅដំណាក់កាលកុំប៊ីល។
- ការដំណើរការបាច់ជាក្រុម និងស្ទ្រីមពហុផ្លូវ៖ គាំទ្រការភ្ជាប់មីដលវែរឯករាជ្យលើ route ដោយការហៅពហុផ្លូវនៅ route ដូចគ្នាត្រូវបានផ្នុំជា PUT មួយដង។ មេដំណើរការពហុផ្លូវ ហើយសរសេរត្រឡប់តាមស្ទ្រីមដោយ explicit framing តាមលំដាប់ដែលបានបញ្ចប់ ព្រមទាំងគាំទ្រការផ្ញើស្ទ្រីមបន្តពីមេសម្រាប់ការហៅមួយ។
- យន្តការរារាំងការសរសេរ header៖ ក្នុងដំណាក់កាលកុំប៊ីល ឧបករណ៍បង្កើតកូដស្កេនថាតើ signature interface មាន SetCookie ឬ SetHeader ឬអត់ ហើយបង្កើត RpcHandler::writes_head ។ មេនឹងពន្យារការ flush response header រហូតដល់ការហៅសរសេរ header ទាំងអស់បញ្ចប់ រួចផ្ញើ header ទាំងអស់ជាមួយគ្នា និងបន្តការផ្ញើស្ទ្រីម។
- ស្តុកកាតស៊ីស៊ីនថិកគ្មានសោក្នុងមួយស្នូល៖ ផ្ទុក និងរួមបញ្ចូលតាមតម្រូវការដោយផ្អែកលើ SNI សម្រាប់ការស្នើសុំពហុផ្លូវ គាំទ្រការចែករំលែក wildcard និង callback ពេលផុតកំណត់ ។ ឧទាហរណ៍ cache តែមួយអាចផ្តល់ការកំណត់មេ TCP និង QUIC ដោយផ្អែកលើ ALPN ដាច់ដោយឡែកពីគ្នា។
- ការបង្កើតកូដផ្អែកលើកិច្ចព្រមព្រៀងសុទ្ធ ដោយគ្មានម៉ាក្រូ៖ ប្រើការវិភាគស៊ីនតាក់ស៊ី Rust ស្កេនថតកិច្ចព្រមព្រៀង និងអនុគមន៍ async សាធារណៈ រក្សា Func enum incremental ដែលលេខកូដមិនដែលប្រើវិញ ព្រមទាំង dispatcher ហើយបង្កើតម៉ូឌុល JS ដែលអាច tree-shake តាមតម្រូវការ ព្រមទាំង type declaration ពេញលេញ ស្របតាម [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ។
- ការរួមបាច់ដោយស្វ័យប្រវត្តិដោយមិនរំខាន និងការសាកល្បងកូដបញ្ជាក់ឡើងវិញ៖ runtime ក្បាលរុក្ខជាតិរៀបចំបាច់ដោយស្វ័យប្រវត្តិតាម route ការហៅស្ទ្រីមពីមេត្រូវបានផ្ញើដាច់ដោយឡែក និងគាំទ្រការ cancel ។ នៅពេលដំណើរការ status code កូដបញ្ជាក់ មិនរួមបញ្ចូល dialog ទេ ប៉ុន្តែសាកល្បងផ្ញើឡើងវិញដាច់ដោយឡែក និងផ្ញើ credential ត្រឡប់តាម request header ។
- ការចាប់ផ្តើមឡើងវិញដោយគ្មានការផ្អាក និងការបិទដោយស្រស់ស្រាយ៖ បញ្ចូល ShutdownFlag ដើម្បីបិទប្រព័ន្ធតាមរយៈ signal និង drain ។ សម្រាប់ Linux ផ្តល់ដំណើរការ hot restart គ្មានការបាត់ packet ដោយផ្សំជាមួយ systemd រួមមាន TCP migration និងការកំណត់ផ្លូវ kernel QUIC ដោយផ្អែកលើ DCID encoding ។

## ការបែងចែកម៉ូឌុល

ថត api រក្សាទុកតែឈុត RPC ស្រទាប់ខាងលើ៖

- api/core (hio_api_core)៖ ស្នូលការដំណើរការបាច់តាមស្ទ្រីមផ្អែកលើ icode កំណត់ explicit response framing, State status code, Ctx request context និងការអាន attribute, ស្តុកកាត extractor ក្នុងបាច់ដូចគ្នា, RpcHandler::writes_head header រារាំង និង StreamTx ។
- api/cookie (hio_api_cookie)៖ មីដលវែរ Cookie ឧបករណ៍ និង extractor DeviceId ដែល i Cookie មួយផ្ទុក fixed-length identifier និងថ្ងៃចេញ។
- api/captcha (hio_api_captcha)៖ extractor credential សម្រាប់ការសាកល្បងកូដបញ្ជាក់ឡើងវិញ ដេកូដ base64url គ្មាន padding នៅក្នុង header c ។
- api/gen (hio_api_gen / hio-api-gen)៖ ឧបករណ៍ command-line ស្កេនស៊ីនតាក់ស៊ី Rust និងបង្កើតកូដ វិភាគ argument ដោយផ្អែកលើ clap_args ផលិត Func enum incremental ដែលមានស្ថិរភាព ឌីស្បាក្រខាង server ម៉ូឌុល encode/decode ខាង frontend ព្រមទាំង type declaration ។
- api/js៖ runtime ក្បាលរុក្ខជាតិ _.js ផ្តល់ queue រួមបាច់ microtask ដោយស្វ័យប្រវត្តិ, ការវិភាគ frame ស្ទ្រីម, ការសាកល្បងកូដបញ្ជាក់ឡើងវិញដាច់ដោយឡែក និង status code hook ។

## ភាពសមរម្យសម្រាប់ភាគីក្រោយ

### កំណត់ interface ដោយគ្មានម៉ាក្រូផ្អែកលើកិច្ចព្រមព្រៀងសុទ្ធ

យោងតាមកិច្ចព្រមព្រៀងថតរបស់ [hpc](https://github.com/i18n-site/hpc) ការស្កេន submodule សាធារណៈនៅថត root ត្រូវគ្នានឹងក្រុមផ្លូវ អនុគមន៍ async សាធារណៈក្នុង submodule ត្រូវបានបង្ហាញផ្ទាល់ជា interface ដោយមិនចាំបាច់ដាក់ procedural macro លើអនុគមន៍អាជីវកម្មទេ។

ឧទាហរណ៍ mapping ថតដូចខាងក្រោម៖

- pub mod pub_api នៅក្នុង api/mod.rs ត្រូវបានបង្ហាញជា route module gen::pub_api
- pub async fn signin នៅក្នុង api/auth.rs ត្រូវបានបង្ហាញជា interface ក្នុងក្រុមនោះ

ប៉ារ៉ាម៉ែត្រត្រូវបានបែងចែកដោយស្វ័យប្រវត្តិតាមប្រភេទក្នុងដំណាក់កាលវិភាគស៊ីនតាក្ស៖

- ពាក្យមូលដ្ឋាន និង handle របស់ framework រួមមាន &Ctx, SetCookie, SetHeader និង StreamTx មិនបញ្ចូលក្នុងបញ្ជីប៉ារ៉ាម៉ែត្រខាងមុខទេ។
- Extractor ទាំងអស់ត្រូវបានប្រកាសតាម Ext ដូចជា Ext(user): Ext<AuthUser> ។ ប្រភេទអាជីវកម្មសរសេរ full path ដូចជា Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId> ដោយ server context ដកយកដោយស្វ័យប្រវត្តិ។
- ប៉ារ៉ាម៉ែត្រផ្សេងទៀតទាំងអស់ត្រូវបាន mapping ទៅ input parameter សម្រាប់ការហៅខាងមុខតាមលំដាប់ដែលបានប្រកាស ហើយត្រូវបានផ្ទេរទាំងមូលដោយ icode encoding ។

ឧទាហរណ៍ការសរសេរអនុគមន៍អាជីវកម្ម៖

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

// ការហៅមួយ parameter៖ បើមិនចាំបាច់ error type ផ្ទាល់ខ្លួន អាចលុប generic parameter ទីពីរ
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extractor ផ្ទាល់ខ្លួន និង error អាជីវកម្ម type-rigid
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

// Interface សរសេរ response header៖ បើ signature មាន SetCookie ឬ SetHeader នឹងត្រូវបានសម្គាល់ជា true នៅក្នុង writes_head នៃ generated code
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // ត្រឡប់ status code កូដបញ្ជាក់ រួមមាន challenge payload ដែលអាចមាន
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Error អាជីវកម្មត្រូវបាន convert ដោយស្វ័យប្រវត្តិទៅ error frame type-rigid តាមរយៈ ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// ការផ្ញើស្ទ្រីមពីមេ៖ ផ្ញើ entry ជាបន្តបន្ទាប់តាមរយៈ StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // នៅពេល client disconnect send ត្រឡប់ error បញ្ចប់ភ្លាមៗ និង release upstream task
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractor និង cache ក្នុងបាច់ដូចគ្នា

ការហៅពហុផ្លូវក្នុងបាច់ដូចគ្នាចែករំលែក request context Ctx ។ បន្ទាប់ពី extractor ផ្ទាល់ខ្លួន implement Extract វាត្រូវបាន cache តាម TypeId នៅក្នុង thread-local context ក្នុងបាច់ដូចគ្នា ដើម្បីជៀសវាងការស្វែងរក login state ឬ database ដងវិញដោយ sub-call ពហុផ្លូវ។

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
      // បញ្ឈប់ sub-call បច្ចុប្បន្នដោយផ្ទាល់តាម framework status code
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Header រារាំង និងការដំណើរការពហុផ្លូវ

HTTP response header ត្រូវបានផ្ញើមុន response body chunk ទីមួយ បើមិនដូច្នោះ មេមិនអាចដាក់ Set-Cookie បន្ថែមទៀតបានទេ។

ឧបករណ៍បង្កើត code បង្កើត RpcHandler::writes_head(&self, func_id: u32) -> bool តាម signature អនុគមន៍អាជីវកម្ម មេប្តូរ output mode តាមថាតើក្នុងបាច់មានការហៅសរសេរ header ឬអត់៖

- សម្រាប់បាច់ធម្មតាដែលមិនមាន interface សរសេរ header មីដលវែរខាងក្រៅនឹង flush HTTP response header ភ្លាមៗបន្ទាប់ពីសរសេររួច sub-call ដំណើរការពហុផ្លូវ ហើយសរសេរត្រឡប់ frame តាមលំដាប់ដែលបានបញ្ចប់។
- ប្រសិនបើដំណាក់កាលមានចំណុចចូលសរសេរក្បាល ការហៅបន្តបន្ទាប់ទាំងអស់នៅតែចាប់ផ្តើមដោយស្របគ្នា ប៉ុន្តែនៅមុនពេលចំណុចចូលសរសេរក្បាលទាំងអស់បញ្ចប់ ការផ្ញើក្បាលឆ្លើយតប HTTP ត្រូវបានពន្យារ។ ក្រឡាចត្រង្គការហៅធម្មតាដែលបញ្ចប់មុននឹងត្រូវរក្សាទុកជាបណ្តោះអាសន្នក្នុងប៊ុហ្វសរ ហើយនៅពេលចំណុចចូលសរសេរក្បាលចុងក្រោយបញ្ចប់ ឬចេញមុនកំណត់ ក្បាលឆ្លើយតបនឹងត្រូវបានរួមបញ្ចូល ហើយផ្ញើចេញភ្លាមៗ បន្ទាប់មកប៊ុហ្វសរនឹងត្រូវបានលុបឱ្យទទេ ហើយការផ្ញើបែបហូរដោយផ្ទាល់នឹងត្រូវបានបន្ត។

### ការកំណត់ផ្លូវ មីដលវែរ និងការចាប់ផ្តើម

ការកំណត់ផ្លូវប្រើការផ្គុំបែបខ្សែដោយមានប្រភេទទូទៅ ដែលគាំទ្រឱ្យការកំណត់ផ្លូវ HTTP ធម្មតា និងការកំណត់ផ្លូវប្រមូលផ្តុំដំណាក់កាលរស់រួមជាមួយគ្នា។ ការកំណត់ផ្លូវ និងមីដលវែរទាំងអស់ត្រូវបានរួមបញ្ចូលជាស្ថានភាពតែមួយនៅពេលកុំប៊ីល ដោយគ្មានចំណាយលើការចែកចាយដោយស្ថានភាព។ ស្រទាប់ត្រូវបានរុំពីក្នុងទៅក្រៅតាមលំដាប់ការចុះឈ្មោះ ដោយស្រទាប់ដែលចុះឈ្មោះក្រោយស្ថិតនៅខាងក្រៅ និងទទួលសំណើមុនគេ។

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // ក្រុមសាធារណៈ៖ ដំឡើងមីដលវែរកូគីសម្គាល់ឧបករណ៍
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // ក្រុមផ្ទៀងផ្ទាត់អត្តសញ្ញាណ៖ អាចភ្ជាប់មីដលវែរឯករាជ្យតាមតម្រូវការ មុននឹងបញ្ចូលទៅផ្លូវចម្បង
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // ការកំណត់ផ្លូវ HTTP ធម្មតា
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // មីដលវែរខាងក្រៅសាធារណៈ
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // កូគីឧបករណ៍ត្រូវការបើកសិទ្ធិអត្តសញ្ញាណដោយច្បាស់លាស់សម្រាប់ការផ្លាស់ឆ្លងដែន
        .with_credential(true)
        // ក្បាលសាកល្បងម្តងទៀតនៃកូដផ្ទៀងផ្ទាត់ត្រូវបានអនុញ្ញាតដោយច្បាស់លាស់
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

កម្រិតទាប hio_srv::Server ផ្តល់ចំណុចចូលដំណើរការដោយច្បាស់លាស់ Server::on(core, addr) និង Server::with_listener(listener)។ នៅពេលបើកលក្ខណៈ h3 អាចប្រើ with_alt_svc និង serve_h3(app, h3_cfg) ដើម្បីផ្តល់សេវា HTTP/1.1, HTTP/2 និង HTTP/3 ទាំងអស់នៅលើច្រកដូចគ្នា ដោយចែករំលែកការកំណត់ផ្លូវ មីដលវែរ និងសញ្ញាបញ្ឈប់ដូចគ្នា។

### មីដលវែរ និងឧបករណ៍សំណើ

យោងទៅ [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) និង [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) ដើម្បីបំបែកទៅជាមីដលវែរ និងឧបករណ៍ដកស្រង់សម្រាប់ប្រើក្នុងថ្នេរ។ កូគីឧបករណ៍ត្រូវបានផ្តល់ដោយ `hio_api_cookie` មីដលវែរ HTTP ទូទៅត្រូវបានផ្តល់ដោយ `hio_srv_mw` ហើយព័ត៌មានអត្តសញ្ញាណកូដផ្ទៀងផ្ទាត់ត្រូវបានផ្តល់ដោយ `hio_api_captcha`៖

- CookieI៖ ប្រើតែកូគី i មួយ ដែលមានតម្លៃជាសញ្ញាសម្គាល់ឧបករណ៍ទំហំដប់ប្រាំបីបៃតូ បូកនឹងថ្ងៃចេញផ្សាយទំហំបួនតួអក្សរ។ ប្រសិនបើខ្វះ ឬមិនត្រឹមត្រូវ នឹងបង្កើតបៃតូចៃដន្យ ហើយអ៊ិនកូដជា base64url ដើម្បីផ្ញើទៅអ្នកប្រើ។ លក្ខណៈគឺ HttpOnly, Secure, Path=/, Partitioned ហើយរយៈពេលសុពលភាពកំណត់នៅកម្រិតអតិបរមាបួនរយថ្ងៃ។
- ការត្រួសត្រាយដោយស្វ័យប្រវត្តិ៖ ប្រសិនបើថ្ងៃចេញផ្សាយលើសពីរយៈពេលត្រួសត្រាយស្តង់ដារប្រហែលដប់ពីរថ្ងៃ ឬស្ថិតនៅពេលអនាគត នឹងផ្ញើកូគី i ដដែលឡើងវិញ ហើយធ្វើបច្ចុប្បន្នភាពថ្ងៃចេញផ្សាយ។ សំណើក្នុងរយៈពេលនោះមិនសរសេរក្បាលឆ្លើយតបទេ។ ព្រុយស៊ីនៅច្រកខាងក្រៅយកតួអក្សរ 22 ដំបូងជាគន្លឹះកំណត់ផ្លូវដែលមានស្ថិរភាព។
- យុទ្ធសាស្ត្រដែន៖ ដោយធម្មតាប្រើ CookieDomain::AUTO_TLD ដើម្បីដកស្រង់ស្លាកដែនកំពូលចុងក្រោយពី Host នៃសំណើ (អាចកែតម្រូវចំនួនស្លាកតាមរយៈ with_tld_level)។ វាក៏គាំទ្រ CookieDomain::fixed សម្រាប់កំណត់ដែនថេរ ឬ CookieDomain::HOST_ONLY ដើម្បីប្រើតែលើ Host បច្ចុប្បន្នប៉ុណ្ណោះ។
- RealIp៖ ដោយធម្មតាមិនទុកចិត្តក្បាលសំណើពីព្រុយស៊ីទេ។ បន្ទាប់ពីហៅ .trusted() អាសយដ្ឋានពិតរបស់អ្នកប្រើត្រូវបានវិភាគតាមលំដាប់អាទិភាព CF-Connecting-IP, X-Real-IP, X-Forwarded-For។ ប្រសិនបើមិនរកឃើញ ឬមិនបានបើកការទុកចិត្ត នឹងត្រឡប់ទៅប្រើអាសយដ្ឋានចុងបញ្ចប់នៃការតភ្ជាប់វិញ។
- CaptchaToken៖ អានព័ត៌មានអត្តសញ្ញាណកូដផ្ទៀងផ្ទាត់ base64url ក្នុងក្បាលសំណើសាកល្បងម្តងទៀត c ហើយចាក់វាចូលបរិបទ ដើម្បីឱ្យចំណុចចូលផ្ទៀងផ្ទាត់។
- Cors៖ គាំទ្រ CorsOrigin::Any, CorsOrigin::Echo និង CorsOrigin::Fixed ហើយរារាំង OPTIONS ជាមុនដោយស្វ័យប្រវត្តិ ដោយត្រឡប់ 204។ ដោយធម្មតាអនុញ្ញាតតែ content-type ប៉ុណ្ណោះ ហើយក្បាលសំណើកូដផ្ទៀងផ្ទាត់ត្រូវបានបន្ថែមតាមរយៈ allow_header(hio_api_captcha::CAPTCHA_HEADER)។
- BodyLimit៖ ផ្ទៀងផ្ទាត់កម្រិតអតិបរមានៃទំហំបៃតូនៃខ្លួនសំណើនៅដំណាក់កាលមីដលវែរ ហើយប្រសិនបើលើស នឹងត្រឡប់ 413 Payload Too Large។
- TraceLog៖ នៅពេលបើកគោលដៅកំណត់ត្រា Info ដែលពាក់ព័ន្ធ វានឹងកំណត់ត្រាវិធីសាស្ត្រ, ផ្លូវ, កូដស្ថានភាព, អាសយដ្ឋានចុងបញ្ចប់ និងរយៈពេលប្រើប្រាស់ជាមីក្រូវិនាទីសម្រាប់សំណើនីមួយៗ។

## ពិធីការខ្សែ និងកូដស្ថានភាព

### ការបំបែកសំណើ និងឆ្លើយតបជាក្រឡាចត្រង្គ

វិធីសាស្ត្រសំណើកំណត់ថាជា PUT ជានិច្ច ហើយខ្លួនសំណើគឺជា CallLi មួយតែប៉ុណ្ណោះដែលអ៊ិនកូដតាម icode៖

- id_li៖ បញ្ជីលេខលំដាប់នៃការហៅ ដែលលេខលំដាប់ក្នុងដំណាក់កាលតែមួយមិនដូចគ្នា
- func_li៖ បញ្ជីលេខប្រភេទនៃអនុគមន៍
- arg_li៖ បញ្ជីបៃតូដែលអ៊ិនកូដតាម icode នៃអាគុយម៉ង់ចូលដែលត្រូវគ្នា

ឆ្លើយតបត្រឡប់ HTTP 200 ហើយនៅក្នុងខ្សែ DATA របស់ HTTP/1.1 Transfer-Encoding: chunked ឬ HTTP/2, HTTP/3 វាប្រើការបំបែកជាក្រឡាចត្រង្គដោយមានប្រវែងច្បាស់លាស់។ ការវិភាគឯករាជ្យពីព្រំដែនការបំបែកកញ្ចប់នៅកម្រិតដឹកជញ្ជូន៖

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

ក្នុងដំណាក់កាលតែមួយ call_id ផ្សេងៗនឹងត្រូវបានសរសេរត្រឡប់តាមលំដាប់ដែលពួកវាបានបញ្ចប់ពិតប្រាកដ។ ចំពោះចំណុចចូលបែបហូរនៅខាងម៉ាស៊ីនមេ វានឹងផ្ញើ StreamItem ជាច្រើនជាបន្តបន្ទាប់សម្រាប់ call_id ដូចគ្នា ហើយបញ្ចប់ដោយ StreamEnd ឬក្រឡាចត្រង្គកំហុស។ នៅពេល call_id ជា 0 វាមានន័យថាកំហុសកម្រិតដំណាក់កាលនៃក្របខណ្ឌ ដូចជាការបកស្រាយបរាជ័យ ចំនួនឬទំហំលើសកម្រិត។

### ការកំណត់កូដស្ថានភាព

កម្រិតទាបប្រើ u8 ដើម្បីតំណាងឱ្យស្ថានភាពនៃការហៅមួយ។ ក្របខណ្ឌរក្សាអត្ថន័យដូចខាងក្រោម៖

- Ok៖ ការហៅមួយតែប៉ុណ្ណោះបានជោគជ័យ ហើយខ្លួនឆ្លើយតបគឺជាបៃតូ icode របស់តម្លៃដែលត្រឡប់មកវិញ
- StreamItem៖ ផ្ញើទិន្នន័យមួយតែប៉ុណ្ណោះតាមបែបហូរ ហើយខ្លួនឆ្លើយតបគឺជាបៃតូ icode របស់ប្រភេទទិន្នន័យនោះ
- StreamEnd៖ ការផ្ញើតាមបែបហូរបានបញ្ចប់ដោយធម្មតា ហើយខ្លួនឆ្លើយតបគឺទទេ
- Err៖ ស្រទាប់អាជីវកម្មបានត្រឡប់កំហុស ហើយខ្លួនឆ្លើយតបគឺជាបៃតូ icode របស់ប្រភេទកំហុសចំណុចចូល
- Captcha៖ ត្រូវការការផ្ទៀងផ្ទាត់ថាមិនមែនម៉ាស៊ីន ហើយខ្លួនឆ្លើយតបគឺជាទិន្នន័យបញ្ជាក់កូដផ្ទៀងផ្ទាត់ដែលអាចមាន
- NeedSignin៖ មិនទាន់ចូលប្រើប្រាស់ ឬស្ថានភាពចូលប្រើប្រាស់បានផុតកំណត់
- NoPermission៖ មិនមានសិទ្ធិគ្រប់គ្រាន់
- RateLimit៖ បានប៉ះការកំណត់អត្រា
- MissFunc៖ លេខអនុគមន៍មិនមាន ឬត្រូវបានដកចេញហើយ
- ArgsInvalid៖ ការបកស្រាយខ្លួនសំណើ, អាគុយម៉ង់ចូល ឬក្បាលសំណើកូដផ្ទៀងផ្ទាត់បានបរាជ័យ
- BatchLimit៖ ចំនួនការហៅ ឬទំហំខ្លួនក្នុងដំណាក់កាលតែមួយលើសកម្រិតអតិបរមា
- Internal៖ កំហុសខាងម៉ាស៊ីនមេដែលមិនត្រូវបានរំពឹងទុក
- MiddlewareErr៖ មីដលវែរបានបដិសេធ ឬប្រតិបត្តិបរាជ័យ

### យន្តការសាកល្បងកូដផ្ទៀងផ្ទាត់ម្តងទៀត

នៅពេលការហៅបន្តបន្ទាប់ជាច្រើនដែលដំណើរការស្របគ្នាបង្កឱ្យមាន Captcha ទាំងអស់ ផ្នែកខាងមុខមិនរួមបញ្ចូលបង្អួចកូដផ្ទៀងផ្ទាត់ទេ ប៉ុន្តែនឹងបង្កើតអនុគមន៍កូដផ្ទៀងផ្ទាត់អស៊ីនគ្រោនដែលអ្នកប្រើបានចុះឈ្មោះ ដោយឯករាជ្យសម្រាប់ call_id នីមួយៗ។ បន្ទាប់ពីទទួលបានព័ត៌មានអត្តសញ្ញាណ វានឹងផ្ញើសំណើ PUT ម្តងទៀតដោយឡែក ហើយផ្ទុកព័ត៌មានអត្តសញ្ញាណ base64url តាមក្បាលសំណើ HTTP c ដើម្បីផ្ញើផ្ទាល់ទៅម៉ាស៊ីនមេ។

## ការបង្កើតកូដ និងការវិវត្តបន្ថែម

### ការស្កេន និងប៉ារ៉ាម៉ែត្របញ្ជា

ឧបករណ៍បញ្ជាតាមបន្ទាត់ប្រើ clap_args ដើម្បីវិភាគប៉ារ៉ាម៉ែត្រ និងស្កេនម៉ូឌុល និងអនុគមន៍សាធារណៈនៅក្នុងឌីរ៉ិចទូរីកូដប្រភពដែលបានកំណត់៖

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- ប៉ារ៉ាម៉ែត្រទីតាំង៖ ផ្លូវឌីរ៉ិចទូរីកូដប្រភព Rust API (ដែលមាន mod.rs ឬ lib.rs)
- --rs៖ ឌីរ៉ិចទូរចេញផ្សាយសម្រាប់ប្រភេទ Rust, ការភ្ជាប់ផ្លូវ និងឌីស្ត្រីប៊ូទ័រដែលបង្កើតឡើង
- --js៖ ថតចេញសម្រាប់កូដផ្នែកមុខដែលបានបង្កើត រួមមាន encode/decode អនុគមន៍ API និងការប្រកាសប្រភេទ
- --runtime៖ ផ្លូវនាំចូល runtime ផ្នែកមុខក្នុងកូដដែលបានបង្កើត តម្លៃលំនាំដើមគឺ ./_.js
- --icode-pkg៖ ឈ្មោះ package runtime មូលដ្ឋាន icode ដែលត្រូវនាំចូលក្នុងកូដដែលបានបង្កើត តម្លៃលំនាំដើមគឺ @i18n.site/icode
- --bigint-type៖ ផ្គូផ្គង alias ប្រភេទដែលបានកំណត់ទៅនឹង encode/decode របស់ BigInt (u64n ឬ i64n) គាំទ្រការបំបែកដោយ comma ឬបញ្ជូនម្តងហើយម្តងទៀត

### ការបង្កើត enumeration និង structure ប៉ារ៉ាម៉ែត្រចូលឱ្យមានស្ថិរភាពតាមការបន្ថែម

រាល់ពេលស្កេន វានឹងអានឯកសារដែលបានបង្កើតរួចសិន ហើយតម្រូវលេខដើមតាមឈ្មោះពេញរបស់អនុគមន៍។ អនុគមន៍ថ្មីនឹងទទួលលេខបន្ត ចំណែកអនុគមន៍ដែលបានលុបចោលនឹងរក្សាលេខទុកជាការអធិប្បាយមិនយកមកប្រើឡើងវិញទេ។ ប្រសិនបើអនុគមន៍ដែលមានឈ្មោះដូចគ្នាត្រូវបានស្តារឡើងវិញនៅពេលក្រោយ វានឹងបន្តប្រើលេខដើម ដើម្បីធានាថាពិធីការរបស់កំណែមុននិងក្រោយនៅតែស៊ីសង្វាក់គ្នាអំឡុងការចេញកំណែជាបន្តបន្ទាប់ និងការ restart ដោយក្តៅ៖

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

សម្រាប់ប៉ារ៉ាម៉ែត្រចូលរបស់អនុគមន៍អាជីវកម្ម លើសពីប៉ារ៉ាម៉ែត្ររបស់ framework វានឹងត្រូវបានដំណើរការដោយស្វ័យប្រវត្តិតាមច្បាប់ខាងក្រោម៖

- បើគ្មានប៉ារ៉ាម៉ែត្រអាជីវកម្មទាល់តែសោះ នឹងផ្ញើ payload ទទេតែម្តង ដោយមិនបង្កើត structure បន្ថែមឡើយ។
- បើប៉ារ៉ាម៉ែត្រអាជីវកម្មតែមួយគត់ជា structure ផ្ទាល់ខ្លួនស្រាប់ នឹងយក structure នោះមកប្រើត្រង់។
- ប៉ារ៉ាម៉ែត្រចូលប្រភេទ scalar មួយ container ឬ enumeration ព្រមទាំងអនុគមន៍ដែលមានប៉ារ៉ាម៉ែត្រច្រើន នឹងត្រូវបង្កើត structure ប៉ារ៉ាម៉ែត្រចូលដែលលាក់ជាស្វ័យប្រវត្តិក្នុងឯកសារដែលបានបង្កើត ដើម្បីផ្ទុកកំណត់សម្គាល់ metadata របស់ icode ធ្វើឱ្យអាចបន្ថែមប៉ារ៉ាម៉ែត្រជម្រើសនៅផ្នែកចុងក្រោយនាពេលក្រោយ ដោយមិនបំផ្លាញភាពស៊ីសង្វាក់ជាមួយ client ចាស់។
- ប្រសិនបើអនុគមន៍អាជីវកម្មទទួលប៉ារ៉ាម៉ែត្រជា &str ឬ &[u8] structure ប៉ារ៉ាម៉ែត្រចូលដែលបានបង្កើតនឹងមាន lifetime parameter ដោយស្វ័យប្រវត្តិ ហើយ decode ដោយ borrow ពី request buffer ដោយគ្មានការចម្លងទិន្នន័យ។ ប៉ារ៉ាម៉ែត្រ Option ដែលនៅជាប់គ្នានៅផ្នែកចុងក្រោយនឹងត្រូវបន្ថែមសញ្ញាសម្គាល់តម្លៃលំនាំដើមរបស់ icode ដោយស្វ័យប្រវត្តិ។

### ការតាមដាន និងផ្ទៀងផ្ទាត់ភាពអាចទៅដល់របស់ប្រភេទ

ឧបករណ៍ស្កេនចាប់ផ្តើមពីប្រភេទឫសរបស់ API ដែលត្រូវបានបង្ហាញតាម routing ផ្សេងៗ ហើយតាមដានបន្តទៅខាងក្រោមតាមប៉ារ៉ាម៉ែត្រចូល តម្លៃត្រឡប់ ឯកសារ StreamTx និងកំហុសអាជីវកម្ម ដើម្បីរក structure ផ្ទាល់ខ្លួន enumeration និង alias ប្រភេទដែលត្រូវបានយោងឆ្លង module និង workspace៖

- មានតែប្រភេទដែល API អាចទៅដល់ជាក់ស្តែងប៉ុណ្ណោះដែលត្រូវបានបង្កើត ចំណែក data structure ផ្នែកខាងក្នុងដែលមិនមែនសាធារណៈនឹងមិនត្រូវបានបង្ហាញដល់ផ្នែកមុខឡើយ។
- Structure ប្រភេទ generic នឹងត្រូវបើកចំហជាកំណែ monomorphic តាម argument ជាក់ស្តែងរបស់ API ចំណែក alias ប្រភេទ type នឹងត្រូវបានបកស្រាយឆ្លងដោយស្វ័យប្រវត្តិ។
- ស៊ីនគ្រូនឹង attribute skip និង default ថេរលើ field ផងដែរ។ ប្រសិនបើតម្លៃលំនាំដើមមានកន្សោមស្មុគស្មាញដែលមិនអាចគណនានៅពេល compile វានឹងរាយកំហុសនៅដំណាក់កាលស្កេន។
- សម្រាប់ប្រភេទ integer ដែលត្រូវការភាពត្រឹមត្រូវពេញលេញ 64 ប៊ីត គាំទ្រការប្រើ --bigint-type ដើម្បីផ្គូផ្គង alias ដែលបានកំណត់ទៅនឹង encode/decode របស់ BigInt ដើម្បីជៀសវាងការបាត់បង់ភាពត្រឹមត្រូវដោយសារ floating-point ពីរដងរបស់ browser។
- ប្រសិនបើប្រភេទផ្ទាល់ខ្លួនដែលអាចទៅដល់ខ្វះការ derive Encode ឬ Decode របស់ icode វានឹងរកទីតាំងផ្លូវឯកសារ និងរាយកំហុសត្រង់ៗនៅដំណាក់កាលស្កេន។

### រចនាសម្ព័ន្ធផលិតផល JS និងការបញ្ជូនការអធិប្បាយតាមដង

យោងតាមរចនាបថការ compile ថេររបស់ [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ការបង្កើតកូដផ្នែកមុខត្រូវបានអនុវត្តដោយ Rust សុទ្ធ ដោយមិនត្រូវការ host Node ឬ Bun runtime ឡើយ៖

- Structure និង tuple នឹងបន្តប្រើការតំណាងជា array ដែលរៀបតាមទីតាំងយ៉ាងរួសរាយ។ នៅពេល compile ក្បួនបន្សំដើមដែលត្រូវបានប្រើម្តងហើយម្តងទៀតនឹងត្រូវបានដកចេញទៅកាន់ _e.js និង _d.js ដែលចែករំលែកគ្នា ហើយប្រភេទដែលមាន signature ដូចគ្នានឹងត្រូវបាន re-export ដោយស្វ័យប្រវត្តិដើម្បីប្រើឡើងវិញ រួមជាមួយការ tree-shaking តាមតម្រូវការដោយ packer។
- សម្រាប់ structure ក៏នឹងបង្កើត object ថេរ index របស់ field ជាស៊ីនគ្រូផងដែរ ដែលគាំទ្រទាំងការបំបែកតាម array និងការចូលដំណើរការ field តាមឈ្មោះដោយប្រើ index ថេរ ដោយមិនបន្ថែម overhead ពី object វេចខ្ចប់ឡើយ។
- Enumeration ដែលគ្មាន payload នឹងបង្កើត object ថេរចំនួនគត់ដែលមានឈ្មោះ ចំណែក enumeration ដែលមាន payload នឹងបង្កើត union ជា tuple ដែលអាចសម្គាល់បាន។ Enumeration និង structure កំហុសអាជីវកម្មនឹងត្រូវបានភ្ជាប់ដោយស្វ័យប្រវត្តិទៅនឹង error decoder ដែលត្រូវគ្នានៃការហៅប្រើ។
- ឯកសារ API មួយៗនឹងនាំចូល primitive ហៅប្រើមូលដ្ឋានពី ./_.js ហើយភ្ជាប់លេខអនុគមន៍ encoder ប៉ារ៉ាម៉ែត្រចូល decoder ប៉ារ៉ាម៉ែត្រចេញ និង error decoder ដោយស្វ័យប្រវត្តិ។
- ក៏នឹងបង្កើតឯកសារប្រកាស .d.ts ពេញលេញជាស៊ីនគ្រូផងដែរ ដោយប្រើ tuple មានឈ្មោះរបស់ TypeScript ដើម្បីរក្សាឈ្មោះ field ទាំងអស់ ប្រភេទ index ថេររបស់ field និងការកំណត់ variant របស់ enumeration។
- ការអធិប្បាយឯកសារក្នុងកូដប្រភព Rust នឹងត្រូវបានដកចេញ និងបញ្ជូនតាមដងទៅកាន់អនុគមន៍ ប៉ារ៉ាម៉ែត្រ structure field និង variant របស់ enumeration ក្នុងឯកសារ .js និង .d.ts ដែលបានបង្កើតដោយស្វ័យប្រវត្តិ។

## បទពិសោធន៍ប្រើប្រាស់ផ្នែកមុខ

### ការកំណត់ runtime

Runtime ផ្នែកមុខ ./_.js នឹង export State, StatusError និង hook កំណត់បរិយាកាសខាងក្រោម៖

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// កំណត់ base address របស់ API ឬ prefix របស់ routing
setBase('/api')

// ជម្រើស៖ កែសម្រួលដែនកំណត់ខាងលើសម្រាប់ការបញ្ចូលជាក្រុម (លំនាំដើម មួយក្រុមអាចមានបានច្រើនបំផុត 64 ឯកសារ និង 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// ចុះឈ្មោះ logic បង្ហាញ dialog កូដផ្ទៀងផ្ទាត់ដោយ asynchronous ដែលនឹងត្រូវបានហៅដាច់ដោយឡែករាល់ពេលត្រូវបាន trigger ដោយមិនបញ្ចូលគ្នា
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// ចុះឈ្មោះ hook សម្រាប់ status code សកល ដែលតម្លៃត្រឡប់អាចប្រើសម្រាប់ unsubscribe
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### ការហៅប្រើអាជីវកម្ម និងការបញ្ចូលជាក្រុមដោយស្វ័យប្រវត្តិ

អនុគមន៍ផ្នែកមុខដែលបានបង្កើតមានរូបរាងដូចគ្នានឹងអនុគមន៍ asynchronous ធម្មតា។ Runtime នឹងរក្សា queue ដែលរង់ចាំផ្ញើតាម routing ហើយគាំទ្រការបញ្ជូន signal និង headers តាមប៉ារ៉ាម៉ែត្រជម្រើសនៅចុងបញ្ចប់៖

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// ការហៅប្រើដែលផ្ញើទៅ routing ដូចគ្នាក្នុង event loop ដូចគ្នានឹងត្រូវបានបញ្ចូលជាក្រុមដោយស្វ័យប្រវត្តិទៅជា PUT មួយដោយប្រើ microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// អាចចូលដំណើរការ field តាមការបំបែកតាម array ឬ index ថេររបស់ structure ដោយគ្មាន object វេចខ្ចប់បន្ថែម
const [uid, name] = user
console.log(uid, name, user[User.name])

// កំហុសអាជីវកម្មដែលមានប្រភេទច្បាស់លាស់នឹងត្រូវបាន decode ដោយស្វ័យប្រវត្តិ រួច throw ចេញ
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('ពាក្យសម្ងាត់មិនត្រឹមត្រូវ')
  }
}

// ការផ្ញើតាម stream ពី server នឹងត្រឡប់ AsyncIterable ដែលគាំទ្រការផ្តាច់ដោយសកម្មតាម AbortSignal
const ac = new AbortController()
for await (const chunk of complete('សួស្តី', { signal: ac.signal })) {
  processChunk(chunk)
}
```

ច្បាប់បញ្ចូលជាក្រុម និងផ្ញើត្រង់៖

- ការហៅប្រើមួយគ្រាដែលផ្ញើទៅ routing ដូចគ្នានឹងត្រូវបានដាក់ចូលក្នុង queue ហើយ microtask នឹងត្រូវបាន schedule ដើម្បី flush ទាំងអស់នៅពេលឯកសារដំបូងត្រូវបានបន្ថែម។ ប្រសិនបើចំនួនឯកសារក្នុង queue ឬទំហំ byte ក្រោយការ encode ឈានដល់ដែនកំណត់ នឹងត្រូវផ្ញើទៅមុនភ្លាមៗ។
- ការហៅប្រើដែលត្រូវបានសាកល្បងឡើងវិញនិងមាន request header c សម្រាប់កូដផ្ទៀងផ្ទាត់ payload ដែលធំជាងដែនកំណត់ byte ក្នុងមួយក្រុម ព្រមទាំងការហៅប្រើ stream ពី server នឹងរុក្សចេញពី queue បញ្ចូលជាក្រុម ហើយផ្ញើសុំ PUT ដាច់ដោយឡែក ដើម្បីជៀសវាងការផ្តាច់ការហៅប្រើខ្លីៗក្នុងក្រុមដដែល ពេល client ផ្នែកមុខ cancel streaming request។

## ការរក្សាទុក certificate ដោយស្វ័យប្រវត្តិ

សម្រាប់ស្ថានភាព TLS និង QUIC ដែលមាន multiple domains វាផ្តល់ contract សម្រាប់ផ្ទុក certificate និង cache គ្មាន lock ដែលដំណើរការលើ core តែមួយ៖

- ការបំបែក និងការសម្របសម្រួលការផ្ទុក៖ hio_cert_trait::CertLoader មិនតម្រូវឱ្យមាន Send constraint ទេ ដូច្នេះផ្នែកខាងក្រោមអាចកាន់ connection pool ដែលជាកម្មសិទ្ធិរបស់ thread ផ្ទាល់បាន។ load ទទួល SNI ជាជម្រើស (ប្រសិនបើគ្មាន SNI វាអាចត្រឡប់ CertScope::Default) ហើយគាំទ្រទាំងដែន Exact និង Wildcard។
- ការបញ្ចូល និងការជំនួសពេល concurrent៖ hio_cert::CertStore ត្រូវបានចែករំលែកតាម Rc លើ core តែមួយ។ ការផ្ទុក cold ដែលមកដល់ពេល concurrent សម្រាប់ domain ដូចគ្នានឹងត្រូវបានបញ្ចូលជាការស្នើសុំត្រឡប់ទៅប្រភពតែមួយ ហើយត្រូវបានគ្រប់គ្រងដោយ timeout។ វាក៏គាំទ្រយុទ្ធសាស្ត្រជំនួស S3-FIFO និង LRU ការរក្សាទុក negative cache សម្រាប់លទ្ធផលទទេ និងកំហុស ព្រមទាំងការសម្អាតតាមកាលវិភាគនៅខាងក្រោយ។
- ការលុបដោយសុវត្ថិភាពនៅពេលផុតកំណត់៖ នៅពេលរកឃើញថា certificate បានផុតកំណត់ វានឹងបញ្ជូន ExpiredCert ដែលមាន fingerprint SHA-256 របស់ leaf certificate ទៅកាន់ CertLoader::remove ដើម្បីជៀសវាងការលុប certificate ថ្មីដោយច្រឡំក្នុងស្ថានភាពដែលមានការ renew ព្រមគ្នា។
- ការប្រើរួមឆ្លង protocol៖ CertStore តែមួយនឹងបង្កើត និងរក្សាទុកការកំណត់ server TCP និង QUIC ដោយស្វ័យប្រវត្តិតាម ALPN list ដែលបានកំណត់ តាមរយៈ resolve_tcp និង resolve_quic រួមទាំងអនុវត្ត SniResolve ដើម្បីភ្ជាប់ផ្ទាល់ទៅ TLS handshake។

## ការបិទដោយស្រស់ស្រាយ និងការ restart ដោយគ្មានការរំខាន

### សញ្ញាបិទ និងការបញ្ចេញ connection ឱ្យទទេ

ផ្នែកមេប្រើ hio_signal::ShutdownFlag（Server::with_shutdown_flag ឬផ្ទាំង Server::with_ctrl_c）ដើម្បីតាមដានសញ្ញាប្រាក់ និងសញ្ញាបិទ៖

- នៅពេលទទួលបានសញ្ញា វានឹងបញ្ឈប់ភ្លាមៗមិនឱ្យទទួលការតភ្ជាប់ថ្មី រំភើបការតភ្ជាប់វែងដែលមិនប្រើប្រាស់ឱ្យបិទ ហើយផ្ញើក្រឡា GOAWAY ទៅកាន់ការតភ្ជាប់ HTTP/2 និង HTTP/3 ដែលកំពុងសកម្ម ដើម្បីជូនដំណឹងឱ្យអតិថិជនផ្លាស់ទី។
- រង់ចាំឱ្យសំណើដែលកំពុងដំណើរការ និងស្ទ្រីមដែលកំពុងសកម្មបញ្ចប់ដោយធម្មជាតិនៅក្នុងរយៈពេល drain_timeout បន្ទាប់ពីលើសពេលកំណត់ វានឹងប្រមូលការតភ្ជាប់ដែលនៅសល់ដោយលំដាប់ ហើយបិទដំណើរការ។

### ការចាប់ផ្តើមឡើងវិញក្តៅនៅលើ Linux រួមជាមួយ systemd

សម្រាប់ស្ថាបត្យកម្មរង្វិលជុំព្រឹត្តិការណ៍ឯករាជ្យក្នុងមួយស្នូល Linux វាត្រូវបានអនុវត្តដោយ hio_restart និង hio_quic_dcid រួមគ្នា ដើម្បីសម្រេចការចាប់ផ្តើមឡើងវិញក្តៅដោយគ្មានការបាត់បង់កញ្ចប់៖

- ការបែងចែកក្នុងស្រទាប់ Kernel និងការផ្លាស់ទី TCP៖ ស្នូលការងារនីមួយៗស្តាប់តាមព័រតាមរយៈ SO_REUSEPORT នៅលើ Linux ដោយ KernelRouter បង្កើតតារាងផ្គូផ្គងរួម និងភ្ជាប់ BpfProg（BPF_PROG_TYPE_SK_REUSEPORT） បន្ទាប់ពីកំណែថ្មីត្រៀមរួច វានឹងប្តូរលេខជំនាន់ active_gen ដើម្បីឱ្យការតភ្ជាប់ថ្មីចូលទៅក្នុងដំណើរការថ្មី ហើយរួមជាមួយ net.ipv4.tcp_migrate_req ដើម្បីផ្លាស់ទីការតភ្ជាប់ handshake ដែលមិនទាន់ត្រូវបាន accept។
- ការរ៉ាវរក QUIC ផ្អែកលើ DCID៖ ផ្នែកមេ QUIC នឹងកូដ magic number លេខជំនាន់ និងលេខស្នូលការងារទៅក្នុងអត្តសញ្ញាណការតភ្ជាប់គោលដៅ DcidRoute ក្នុងអំឡុងពេលអាប់ក្រេដ កម្មវិធី eBPF នឹងបញ្ជូនកញ្ចប់ handshake ប្រភេទវែងទៅកាន់ជំនាន់ថ្មី ហើយបញ្ជូនកញ្ចប់ទិន្នន័យប្រភេទខ្លីដែលមានជំនាន់ចាស់ត្រឡប់ទៅកាន់ស្នូលដែលត្រូវគ្នានៅក្នុងដំណើរការចាស់ ដំណើរការចាស់នឹងសហការផ្ញើ HTTP/3 GOAWAY ដើម្បីណែនាំអតិថិជនឱ្យផ្លាស់ទី។
- ដំណើរការសហការជាមួយ systemd៖ ឯកតាសេវាប្រើរបៀប Type=notify ដោយ SdNotify រាយការណ៍ស្ថានភាព Ready, Reloading និង Stopping ទៅ systemd ហើយផ្ទេរ file descriptor របស់តារាង mapping BPF តាមរយៈ Unix domain socket មុនពេលជូនដំណឹងឱ្យ instance ចាស់ drain។
- ការធ្លាក់កម្រិតសម្រាប់ម៉ាស៊ីនអភិវឌ្ឍន៍ និងបរិយាកាសដែលមានការរឹតត្បិត៖ នៅលើ macOS ឬក្នុងបរិយាកាសដែលខ្វះសិទ្ធិ CAP_BPF / CAP_NET_ADMIN ពន្លត់កម្រិតដោយស្វ័យប្រវត្តិទៅផ្ទេរ file descriptor ស្តាប់តាមរយៈ Unix domain socket ដោយប្រើ SCM_RIGHTS（handoff_listener）ហើយរួមជាមួយ GOAWAY ដើម្បីបញ្ចប់ការ drain ការតភ្ជាប់។
