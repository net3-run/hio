# hio_api

Çarçoveyeke yekbûyî ya HTTP (HTTP/1.1, HTTP/2, HTTP/3) li ser bingeha demjimêra asînkron a herikîna hio û kodkirina binarî ya stûnî ya [icode](https://atomgit.com/i18n-site/rs/tree/main/icode), bi depokirina dînamîk a sertîfîkayan û pêvajoya komî ya herikbar.

Hemû daxwazên RPC bi PUT tên kirin; têketin, derketin û çewtiyên karûbarê hemû bi icode tên kodkirin; her daxwazek piştgirî dide bangkirinên hevdem ên pir-kanal û şandina herikbar ji aliyê serverê ve; bi skana peymanî ya bê-makro, enumerasyonên zêdekirî û modulên bangkirinê yên aliyê gerokê bi awayê xweber tên çêkirin.

## Armancên sêwiranê

- Servera yekbûyî ya pir-protokol: bi awayê bingehîn HTTP/1.1 pêşkêş dike; bi taybetmendiyên li gorî pêdiviyê TLS, HTTP/2 û QUIC a bi tevahî xweser-çêkirî û HTTP/3 tên çalakkirin; li derve re abstraksiyoneke yekreng a rêçan û bersivên herikbar pêşkêş dike.
- Mîmariya bêqefl a herikîna herikînê: modela hio ya lûpaya bûyeran a ji bo her navendekê tê bikaranîn; di rêya germ de qeflên navnavendî, operasyonên atomî û veguhastina dînamîk a paketkirinê nayên ezînkirin; zincîra navînên di dema kompîlasyonê de yekreng tê kirin.
- Pêvajoya komî ya kom-kom û herikbarîya pir-kanal: piştgirî dide girêdana navînên serbixwe li ser rêçan; bangkirinên hevdem ên heman rêçê di yek şandina PUT de tên komkirin; serverê bi awayê hevdem pêk tîne û li gorî rêza temamkirinê bi çarçovekirina eşkere ya herikbar vedigere; herwiha piştgirî dide şandina domdar a serverê ji bo yek bangkirinê.
- Mekanîzma astengiya serê nivîsandinê: çêkerê kodê di dema kompîlasyonê de skan dike ka îmzeya interfeysê SetCookie an SetHeader dihewîne an na û RpcHandler::writes_head diafirîne; server berî ku hemû bangkirinên serê nivîsandinê biqedin, şandina serê bersivê dereng dixe; piştî ku hemû amade bûn, seran bi hev re dişîne û derxistina herikbar berdewam dike.
- Depokirina dînamîk a sertîfîkayan a bêqefl a yeknavendî: li gorî SNI bi awayê pêdivî tên barkirin û daxwazên hevdem tên hevkirin; piştgirî dide parvekirina wildcard û vegerandina dema derbasbûyî; heman nimûneya depokirinê li gorî ALPN ji bo serverên TCP û QUIC mîhengên cuda derdixe.
- Çêkirina kodê bi tenê li ser peymanên bê-makro: bi analîzkirina syntaxa Rust, peldankên peymanî û fonksiyonên asînkron ên eşkere tên skankirin; enumerasyonên fonksiyonan û belavkerên ku hejmarên wan qet nayên dubarekirin bi awayê zêdekirî tên parastin; li gorî [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), modulên JS yên tree-shaking a li gorî pêdiviyê û daxuyaniyên tam ên cureyan tên çêkirin.
- Komkirina xweber a bêhest û dubarekirina bi kodê piştrastkirinê: di dema xebitandina gerokê de, li gorî rêçê mikro-kar tên pêkanîn û bi awayê xweber tên komkirin; bangkirinên herikbar ên serverê bi serbixwe tên şandin û dikarin bên betalkirin; dema ku kodê rewşa piştrastkirinê tê çalak kirin, pêncereya pop-up nayê komkirin, her bangkirin bi serbixwe ji nû ve tê şandin û krediyal bi serê daxwazê tên vegerandin.
- Dîsa destpêkirina bêqutkirin û rawestandina nazik: bi ShutdownFlag re yek digire da ku di dema rawestandinê de hemû daxwaz bên valakirin; ji bo Linuxê pêvajoyeke dîsa destpêkirina germ a bêwindakirina pakêtan a li gel systemd pêşkêş dike; veguhastina TCP û rêçkirina navenda QUIC a li ser kodkirina DCID dihewîne.

## Dabeşkirina modulên

Peldanka api tenê pakêta RPC ya qata jorîn diparêze:

- api/core (hio_api_core): navenda pêvajoya komî ya herikbar a li ser icode; çarçovekirina eşkere ya bersivê, kodên rewşa State, konteksta daxwazê ya Ctx û xwendina taybetmendiyan, depokirina derxînerên heman komê, astengiya serê nivîsandinê ya RpcHandler::writes_head û StreamTx diyar dike.
- api/cookie (hio_api_cookie): navîna Cookie-ya amûrê û derxînerê DeviceId; her i Cookie nîşaneyeke bi dirêjahiya sabît û roja derxistinê dihewîne.
- api/captcha (hio_api_captcha): derxînerê krediyên dubarekirina kodê piştrastkirinê; base64url-a bê-pêvekê ya di serê c de vedikole.
- api/gen (hio_api_gen / hio-api-gen): amûra rêza fermanê ya skankirina syntaxa Rust û çêkirina kodê; bi clap_args parametran analîz dike û enumerasyona fonksiyonan a stabîl a zêdekirî, belavkera serverê, modulên kodkirin û vekodkirinê yên pêşîn û daxuyaniyên cureyan derdixe.
- api/js: demjimêra xebitandinê ya aliyê gerokê, _.js; rêzek mikro-karan a komkirina xweber, vekolîna çarçovekirina herikbar, dubarekirina serbixwe ya kodê piştrastkirinê û hookên kodên rewşê pêşkêş dike.

## Ergonomiya paşîn

### Pênaseya interfeysê bi tenê li ser peymanên bê-makro

Li gorî peymana peldankê ya [hpc](https://github.com/i18n-site/hpc), modulên binê yên eşkere yên di peldanka kokê de tên skankirin û bi komên rêçê re tên hevahengkirin; fonksiyonên asînkron ên eşkere yên di binmodulan de rasterast wek interfeys tên eşkerekirin, bêyî ku li ser fonksiyonên karûbarê makroyên pêvajoyî bên nîşankirin.

Mînak, hevahengkirina peldankan wiha ye:

- pub mod pub_api di api/mod.rs de wek modula rêçê gen::pub_api tê eşkerekirin.
- pub async fn signin di api/auth.rs de wek interfeysa di wê komê de tê eşkerekirin.

Parametre li gorî cureyên wan di qonaxa analîzkirina syntaxê de bi awayê xweber tên veqetandin:

- Pêkhateyên bingehîn û handle-ên çarçoveyê, di nav de &Ctx, SetCookie, SetHeader û StreamTx, di lîsteya parametran a pêşîn de nayên xistin.
- Derxîner bi awayê yekreng bi Ext tên diyarkirin, wek Ext(user): Ext<AuthUser>; cureyên karûbarê bi rêya tevahî tên nivîsandin, wek Ext<hio_srv_mw::Ip> û Ext<hio_api_cookie::DeviceId>, û konteksta serverê bi xweber wan derdixe.
- Hemû parametreyên din li gorî rêza diyarkirinê wek parametreyên têketinê yên bangkirina pêşîn tên hevahengkirin; bi tevahî bi icode tên veguhastin.

Mînakeke nivîsandina fonksiyona karûbarê:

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

// Bangkirina yek-parametre: dema ku cureya çewtiyê ya taybetî ne pêwîst e, parametreya giştî ya duyemîn tê paşguhkirin.
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Derxînerê taybetî û çewtiya karûbarê ya bi cureya xurt.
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

// Interfeysa nivîsandina serê bersivê: dema ku îmze SetCookie an SetHeader dihewîne, di koda çêkirî de writes_head wek true tê nîşankirin.
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Vegerandina kodê rewşa piştrastkirinê bi payload-a challenge-a vebijarkî.
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Çewtiyên karûbarê bi ? bi xweber tên veguherandin çarçoveyên çewtiyê yên bi cureya xurt.
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Şandina herikbar a serverê: bi StreamTx re hêmanan bi domdarî dişîne.
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Dema ku client tê qutkirin, send çewtiyê vedigere; yekser derdikeve û karên jorîn vala dike.
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Derxîner û depokirina heman komê

Hemû bangkirinên hevdem ên di heman komê de konteksta daxwazê ya Ctx parve dikin; piştî ku derxînerê taybetî Extract pêk tîne, di heman komê de li gorî TypeId di konteksta herikîna herikînê de tê depokirin; ev yek rê li ber lêgerîna dubare ya rewşa têketinê an databaneyê ji aliyê çend bangkirinên binê yên hevdem ve digire.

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
      // Bi kodê rewşa çarçoveyê rasterast bangkirina binê ya heyî rawestîne.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Astengiya serê nivîsandinê û pêkanîna hevdem

Serê bersivê ya HTTP divê berî yekemîn parçeya laşê bersivê were şandin; wekî din server êdî nikare Set-Cookie bişîne.

Çêkerê kodê li gorî îmzeya fonksiyona karûbarê RpcHandler::writes_head(&self, func_id: u32) -> bool diafirîne; server li gorî ku di komê de bangkirinên serê nivîsandinê hene an na, moda derxistinê diguherîne:

- Di komên asayî yên bê interfeysên serê nivîsandinê de, navîna derve piştî nivîsandina serê bersivê yekser serê bersivê ya HTTP derdixe; bangkirinên binê bi awayê hevdem tên pêkanîn û çarçoveyan li gorî rêza temamkirinê vedigere.
- Dema ku batch interfeysên nivîsandina serê dihewîne, hemû bangkirinên binhêj hîn jî di heman demê de bi awayê paralel tên destpêkirin, lê berî ku hemû interfeysên nivîsandina serê biqedin, derxistina sernavên bersiva HTTP tê paşxistin; çarçoveyên bangkirinên asayî yên zûtir qediyan di bîra navxweyî de tên hilanîn, û dema ku interfeysa dawî ya nivîsandina serê biqedîne an berî wê derkeve, sernavên bersivê tên yekxistin û yekser tên şandin; piştre bîra navxweyî tê valakirin û derxistina herikbar a rasterast ji nû ve tê bidomandin.

### Rêçêkirin, navberkar û destpêkirin

Rêçêkirin bi avakirina zincîreyî ya generic tê kirin û rê dike ku rêçêkirinên asayî yên HTTP û rêçêkirinên batchê yên komî bi hev re hebin; hemû rêçêkirin û navberkar di dema kompîlasyonê de bi awayê yekcarî tên kombînekirin, bêyî lêçûna belavkirina dînamîk. Qat bi rêza qeydkirinê ji hundir ber bi derve ve tên pêçandin; qatên ku paşê tên qeydkirin li qata derve ne û daxwazan pêşî werdigirin.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Koma vekirî: navberkara nîşankera nasnameya amûrê ya Cookie datîne
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Koma pejirandinê: dikare li gorî pêdiviyê navberkarên serbixwe pê ve were girêdan û paşê bi rêçêkirina sereke re were yekxistin
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Rêçêkirina asayî ya HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Navberkara giştî ya derve
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Ji bo Cookieya amûrê, derbaskirina CORS-ê divê kredî bi awayekî eşkere çalak bike
        .with_credential(true)
        // Sernavê dubarekirina kodê piştrastkirinê divê bi awayekî eşkere were destûrdayîn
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

Di asta jêrîn de, hio_srv::Server xalên destpêkirinê yên eşkere yên Server::on(core, addr) û Server::with_listener(listener) pêşkêş dike; dema taybetmendiya h3 tê çalakirin, bi with_alt_svc û serve_h3(app, h3_cfg) dikare li ser heman portê di heman demê de xizmeta HTTP/1.1, HTTP/2 û HTTP/3 bide, bi parvekirina heman rêçêkirin, navberkar û nîşana rawestandinê.

### Navberkar û amûrên daxwazê

Ji [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) û [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) wekî navberkar û derxînerên herikbar ên têkildarî herikê tên derxistin. Cookieya amûrê ji aliyê `hio_api_cookie` ve tê peyda kirin, navberkarên giştî yên HTTP ji aliyê `hio_srv_mw` ve tên peyda kirin, û krediyên kodê piştrastkirinê ji aliyê `hio_api_captcha` ve tên peyda kirin:

- CookieI: tenê yek Cookieya i tê bikaranîn; nirxa wê ji nîşankera nasnameya amûrê ya şeş-byte û roja derxistinê ya çar-herfî ya bi dirêjahiya sabît pêk tê. Heke tune be an neqanûnî be, byteên tesadufî tên hilberandin û bi base64url tên kodkirin û tên şandin; taybetmendiyên wê HttpOnly, Secure, Path=/ û Partitioned in, dema derbasbûnê jî wekî sînorê herî bilind ê çar sed rojan tê danîn.
- Nûvekirina xweber: heke roja derxistinê ji navbera nûvekirinê ya standard a nêzîkî deh û du rojan derbas bibe, an jî di pêşerojê de be, heman i ji nû ve tê şandin û roja derxistinê tê nûvekirin; daxwazên di hundirê vê navberê de sernavên bersivê nadin. Proxîya peravê 22 karakterên pêşîn wekî mifteya rêçêkirinê ya stabîl digire.
- Sîyaseta domainê: bi awayê standard CookieDomain::AUTO_TLD tê bikaranîn da ku li gorî Host-a daxwazê etîketa domaina sereke ya dawî were derxistin (hejmara etîketan dikare bi with_tld_level were guhertin); herwiha CookieDomain::fixed ji bo diyarkirina domaineke sabît an CookieDomain::HOST_ONLY ji bo tenê bandorkirina li ser Host-a heyî tê piştgirîkirin.
- RealIp: bi awayê standard sernavên daxwazê yên proxyê bawer nake; piştî ku .trusted() tê gazîkirin, rêjeya pêşîniyê ya CF-Connecting-IP, X-Real-IP û X-Forwarded-For tê bikaranîn da ku adresa rastîn a kûrê were şîfrekirin. Heke encam tune be an bawerî nehatibe çalakirin, adresa aliyê din ê girêdanê tê bikaranîn.
- CaptchaToken: krediyên kodê piştrastkirinê yên bi base64url kodkirî di sernavê daxwaza dubarekirinê c de dixwîne û wan dixe nav kontekstê da ku interfeys wan piştrast bike.
- Cors: CorsOrigin::Any, CorsOrigin::Echo û CorsOrigin::Fixed piştgirî dike û daxwazên OPTIONS ên pêşkontrolê bi awayekî xweber asteng dike û 204 vedigere; bi awayê standard tenê content-type tê destûrdayîn, û sernavê kodê piştrastkirinê bi allow_header(hio_api_captcha::CAPTCHA_HEADER) tê zêdekirin.
- BodyLimit: di qonaxa navberkarê de sînorê dirêjahiya byteyan a laşê daxwazê kontrol dike; heke derbas bibe, 413 Payload Too Large vedigere.
- TraceLog: dema ku armanca logkirina Info ya têkildar hatiye çalakirin, rêbaza her daxwazê, rê, koda rewşê, adresa aliyê din û dema xerckirina mîkroçirkeyan tomar dike.

## Protokola xêzî û kodên rewşê

### Parçekirina daxwaz û bersivan

Rêbaza daxwazê bi awayekî sabît PUT e, û laşê daxwazê CallLi-yeke tenê ya bi icode kodkirî ye:

- id_li: lîsteya hejmarên rêzkirî yên bangkirinan; di heman batchê de hejmar dubare nabin
- func_li: lîsteya hejmarên enumerasyonên fonksiyonan
- arg_li: lîsteya byteên bi icode kodkirî yên argumanên têketinê yên têkildar

Bersiv HTTP 200 vedigere; di nav herikana DATA ya HTTP/1.1 Transfer-Encoding: chunked an HTTP/2 û HTTP/3 de parçeyên bi dirêjahiya eşkere tên bikaranîn, û şîfrekirin ji sînorên parçekirina qata veguhastinê serbixwe ye:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Di heman batchê de, call_id-ên cuda li gorî rêza rastîn a qedandinê tên vegerandin; interfeysên herikbar ên aliyê serverê ji bo heman call_id gelek çarçoveyên StreamItem bi rêzê dişînin, û di dawiyê de StreamEnd an çarçoveya xeletiyê dişînin. Dema ku call_id 0 be, ev tê wê wateyê ku şîfrekirina tevahiya batchê bi ser neketiye, an jî hejmar an mezinahî ji sînorê batchê derbas bûye; ev xeletiyên çarçoveyê yên asta batchê ne.

### Pênaseyên kodên rewşê

Di asta jêrîn de u8 ji bo nîşandana rewşa her bangkirinê tê bikaranîn, û çarçove van wateyan veqetandiye:

- Ok: bangkirina yek-elementî bi ser ket; payloadê byteên icode yên nirxa vegerandî ye
- StreamItem: daneke yekane bi awayê herikbar tê şandin; payloadê byteên icode yên cureya keteyê ye
- StreamEnd: şandina herikbar bi awayekî normal biqediyaye; payload vala ye
- Err: xeletiya asta karûbarê hatiye vegerandin; payloadê byteên icode yên cureya xeletiya interfeysê ye
- Captcha: piştrastkirina mirovî pêwîst e; payloadê daneyên bijarte yên meydanê yên kodê piştrastkirinê ye
- NeedSignin: neketiye an jî rewşa ketinê neçalak bûye
- NoPermission: destûr têr nake
- RateLimit: sînorandina rêjeyê hatiye çalakirin
- MissFunc: hejmara fonksiyonê tune ye an ji kar hatiye rakirin
- ArgsInvalid: şîfrekirina laşê daxwazê, argumanên têketinê an sernavê daxwaza kodê piştrastkirinê bi ser neketiye
- BatchLimit: hejmar an mezinahiya payloadê ya bangkirinên di batchekê de ji sînorê herî bilind derbas bûye
- Internal: xeletiya navxweyî ya neçaverêkirî ya aliyê serverê
- MiddlewareErr: navberkar red kir an jî pêkanîn bi ser neket

### Mekanîzmaya dubarekirina kodê piştrastkirinê

Dema ku gelek bangkirinên binhêj ên paralel di heman demê de Captcha çalak bikin, aliyê pêşîn pencereyên pop-up ên kodê piştrastkirinê yek nake; li şûna wê, ji bo her call_id fonksiyona asînkrone ya kodê piştrastkirinê ya ku bikarhêner qeyd kiriye bi serbixwe tê çalakirin. Piştî bidestxistina krediyê, daxwazeke PUT bi awayekî serbixwe ji nû ve tê şandin, û krediyên base64url bi sernavê daxwazê HTTP c rasterast tên şandin ber bi serverê ve.

## Hilberîna kodê û pêşveçûna zêdekirî

### Skankirin û parametreyên fermanê

Amûra fermanê li ser bingeha clap_args parametreyan şîfre dike û modul û fonksiyonên vekirî di peldanka koda çavkaniyê ya diyarkirî de diceribîne:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parametreya cihê: rêya peldanka koda çavkaniyê ya Rust-ê (ku mod.rs an lib.rs dihewîne)
- --rs: peldanka derxistinê ji bo enumerasyonên Rust-ê, girêdanên rêçêkirinê û belavkerê ku tên hilberandin
- --js：Pêkhana derxistina kodekera pêşveçûnê, fonksiyonên navgîna û daxuyaniyên cureyên çêkirî
- --runtime：Rêya importkirina runtimea pêşveçûnê di koda çêkirî de; bi xweber ./_.js e
- --icode-pkg：Navê pakêta runtimea bingehîn a icode ku di koda çêkirî de tê importkirin; bi xweber @i18n.site/icode e
- --bigint-type：Aliasên cureyên diyarkirî bi kodekera BigInt (u64n an i64n) ve têkildar dike; veqetandina bi koma an nûvekirina vebijarkê piştgirî dike

### Çêkirina enumerasyonên stabîl ên zêdekirî û strukturên parametreyên têketinê

Di her skanê de pêşî dosyeyên çêkirî yên heyî tên xwendin û hejmarên berê li gorî navê tevahî yê fonksiyonê tên hevahengkirin; ji bo fonksiyonên nû hejmar bi rêzê tên veqetandin, fonksiyonên jêbirî bi şîroveyan cihê hejmaran digirin û qet ji nû ve nayên bikaranîn; heke paşê fonksiyoneke bi heman navî were vegerandin, hejmarê berê berdewam dike, da ku li dema belavkirina grî û ji nû ve destpêkirina germ lihevhatina protokolê di navbera guhertoyên berê û nû de were misoger kirin:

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

Ji bo parametreyên têketinê yên fonksiyonên bazirganî (ji bilî parametreyên çarçoveyê), li gorî rêzikên jêrîn bi xweber tên rêvebirin:

- Heke sifir parametreya bazirganî hebin, barê vala rasterast tê şandin û tu struktureke zêde nayê çêkirin.
- Heke yekane parametreya bazirganî bi xwe jixwe struktureke kesane be, ew strukture rasterast tê bikaranîn.
- Parametreyên têketinê yên skaler, konteyner an enumerasyon yên tena, wekî jî fonksiyonên bi çend parametreyan, di dosyeya çêkirî de bi xweber struktureke veşartî ya parametreyên têketinê disintez dikin da ku notên metadatan ên icode bi xwe re bibe; ev yek di pêşerojê de zêdekirina parametreyên vebijarkî li dawiya strukturê bêyî ku lihevhatina xerîdarên kevn bişkêne hêsan dike.
- Heke fonksiyoneke bazirganî parametreyan bi &str an &[u8] werbigire, struktureya parametreyên têketinê ya çêkirî bi xweber parametreyekî demjêran digire û ji tampona daxwazê bi zero-copy ve dekode dike; parametreyên Option ên li dawiya rêzê bi xweber nîşanên nirxê xweber ên icode lê tên zêdekirin.

### Şopandin û kontrolkirina gihîştina cureyan

Skanner ji cureyên kok ên navgîna ku her rêçê eşkere dike dest pê dike û li ser rêya parametreyên têketinê, nirxên vegerandî, ketên StreamTx û çewtiyên bazirganî, strukturên kesane, enumerasyon û aliasên cureyên ku di navbera modul û qadên kar de tên referanskirin berê xwarê dişopîne:

- Tenê cureyên ku ji navgîna bi rastî tên gihîştin tên çêkirin; strukturên daneyên navxweyî yên taybet ji pêşveçûnê qet nayên eşkerekirin.
- Strukturên generic li gorî argumanên rastîn ên navgînê tên monomorphîzekirin; aliasên type bi xweber bi awayekî derbasbar tên nîvekirin.
- Taybetmendiyên skip û default ên sabît li ser qadên hevahengkirî tên sinkronîzekirin; heke nirxa xweber têgihîştineke aloz hebe ku di aliyê statîk de nayê nirxandin, di qonaxa skankirinê de çewtî tê ragihandin.
- Ji bo cureyên hejmarên tam ên ku hewcedariya rastbûna tevahî ya 64-bitî heye, bi --bigint-type dikare aliasa diyarkirî bi kodekera BigInt ve were têkildarkirin da ku windabûna rastbûna xal-kevnar dualî ya gerokê were pêşîgirtin.
- Heke cureyeka kesane ya gihîştî ji derxistina Encode an Decode ya icode bêdeng be, di qonaxa skankirinê de rêya dosyeyê rasterast tê dîtin û çewtî tê ragihandin.

### Struktura berhema JS û derbasandina şîroveyan

Bi şêwaza kompîlasyona statîk a [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ve, çêkirina koda pêşveçûnê bi Rusta saf tê pêkanîn û tu girêdayîbûna runtimea hostê ya Node an Bun naxwaze:

- Struktur û tuple bi temsîlên kompakt ên rêzefîlmê berdewam dikin; di dema kompîlasyonê de kombinatorên xwemalî yên pir caran tên bikaranîn ber bi _e.js û _d.js-ên hevpar tên derxistin, cureyên bi heman îmzeyê bi xweber ji nû ve tên derxistin û tên bikaranîn, bi pakêker re li gorî hewcedariyê tên paqijkirin (tree-shake).
- Bi hevreya her strukturê objeyeke sabît a indeksên qadan tê çêkirin; hem dekonstruksiyona rêzefîlmê piştgirî dike, hem jî destûr dide ku bi indeksên sabît re li gorî navê qadan were gihîştin, bi lêçûna sifira pakêtkirina objeyan re.
- Enumerasyonên bêbar objeya sabîtên hejmarî yên navdar çêdikin; enumerasyonên bi bar yekîtiyên tuple yên cuda çêdikin; enumerasyon û strukturên çewtiyên bazirganî bi xweber bi dekodekera çewtiyê ya bangê têkildar ve tên girêdan.
- Her dosyeya navgînê prîmîtîfên bingehîn ên bangê ji ./_.js import dike û bi xweber hejmarê fonksiyonê, kodekera parametreyên têketinê, dekodekera parametreyên derketinê û dekodekera çewtiyê girêdide.
- Bi hevreyî dosyeya daxuyaniyê ya temam a .d.ts tê hilberandin; bi karanîna tuple-navdar ên TypeScript hemû navên qadan, cureyên sabîtên indeksên qadan û pênaseyên guhertoyên enumerasyonê tên parastin.
- Şîroveyên belgeyê ji koda çavkaniyê ya Rust tên derxistin û bi xweber li fonksiyon, parametre, struktur, qad û guhertoyên enumerasyonê di .js û .d.ts-ên çêkirî de tên derbas kirin.

## Ergonomiya pêşveçûnê

### Konfigurasyona runtimeê

Runtimea pêşveçûnê ya ./_.js State, StatusError û hookên konfigurasyona jîngehê yên jêrîn derdixe:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Rêya bingehîn a navgînê an pêşgirê rêçê saz bike
setBase('/api')

// Vebijarkî: sînorê jorîn ê komkirinê biguherîne (bi xweber her kom herî zêde 64 ket, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Lojîka pencereya pop-up a kodê piştrastkirinê ya asînkron qeyd bike; her car ku tê çalak kirin bi awayekî serbixwe tê bangkirin, qet bi yên din nayê yekxistin
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Hooka giştî ya kodên rewşê qeyd bike; nirxa vegerandî dikare ji bo betalkirina abonebûnê were bikaranîn
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Bangkirina bazirganî û komkirina xweber

Fonksiyonên pêşveçûnê yên çêkirî wek fonksiyonên asînkron ên asayî ne; di dema runtimeê de li gorî rêçê kûveyên çawa tên diparêzin û destûrê dide ku bi parametreyê vebijarkî yê dawî signal û headers bên derxistin:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Di hema çerxa bûyerê de, bangkirinên ber bi heman rêçê ve bi microtaskan bi xweber di yek daxwaza PUT de tên yekxistin
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Qad bi dekonstruksiyon an sabîtên indeksên strukturê tên gihîştin; tu objeya zêde ya pakêtkirinê nîne
const [uid, name] = user
console.log(uid, name, user[User.name])

// Çewtiyên bazirganî yên bi cureyên hişk bi xweber tên dekodekirin û paşê tên avêtin
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Şîfre xelet e')
  }
}

// Pusha herikbar a aliyê serverê AsyncIterable vedigere û AbortSignal ji bo qutkirina çalak piştgirî dike
const ac = new AbortController()
for await (const chunk of complete('Silav', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Rêzikên komkirin û şandina rasterast:

- Bangkirinên yek-parametreî yên heman rêçê tên danîna kûveyê û dema keta yekem tê zêdekirin, microtaska yekgirtî ji bo valakirina hemûyan tê xebitandin; dema hejmara ketên kûveyê an hejmara byteyên kodkirî bigihîje sînorê, rasterast bi pêş tê şandin.
- Bangkirinên dubarekirinê yên sernavê daxwaza kodê piştrastkirinê c, barên mezin ên ji sînorê byteyên her komê derbasbûyî û bangkirinên herikbar ên aliyê serverê bi xweber ji kûveya komkirinê derbas dibin û daxwazên PUT yên serbixwe dest pê dikin, da ku dema pêşveçûn daxwaza herikbar betal dike, bangkirinên kurt ên heman komê neyê qutkirin.

## Depoya dînamîk a sertîfîkayan

Ji bo senaryoyên TLS û QUIC ên bi çend domainan, peymanbariya barkirina sertîfîkayan û depoya bêqefl a yek-navendî tê peşkêşkirin:

- Lihevhatina depoyê ya veqetandî: hio_cert_trait::CertLoader sînora Send nexwaze; aliyê binî dikare rasterast komeke girêdanên herikbar a herikbar bigire; load SNI-yeke vebijarkî werdigire (heke SNI tune be, dikare CertScope::Default vegerîne) û herwiha qadên Exact û Wildcard piştgirî dike.
- Yekxistina hevkarî û derxistinê: hio_cert::CertStore bi Rc-ya yek-navendî tê parvekirin; barkirinên sar ên heman domainê ku bi awayekî hevkar tên hatin, bi yek çavkaniyê tên yekxistin û bi kontrolkirina dema derengmayînê tên rêvebirin; stratejiyên derxistinê yên S3-FIFO û LRU, depoya neyînî ya encamên vala û çewtiyan, herwiha paqijkirina demkî ya paşxaneyê piştgirî dike.
- Sirkirina ewle ya sertîfîkayên derbasbûyî: dema derbasbûna sertîfîkayekê tê dîtin, ExpiredCert-ek ku fingerprinta SHA-256 ya sertîfîkaya pelê dihewîne, ber bi CertLoader::remove ve tê şandin; ev yek di senaryoyên nûvekirina hevkarî de pêşî li sirkirina xelet a sertîfîkaya nû digire.
- Parvekirina di navbera protokolên cuda de: heman CertStore bi resolve_tcp û resolve_quic re, li gorî lîsteya ALPN-a sazkirî, konfigurasyonên serverê yên TCP û QUIC bi veqetandî çêdike û di depoyê de parastinê dike; herwiha Rûmeta SniResolve pêk tîne ku rasterast bi destpêka (handshake) TLS ve were girêdan.

## Girtina bi edeb û ji nû ve destpêkirina bêqutbûnê

### Sînyala rawestandinê û valakirina girêdanan

Alîkarê serverê bi hio_signal::ShutdownFlag (Server::with_shutdown_flag an jî rûyê Server::with_ctrl_c) nîşanên qutkirin û rawestandinê dişopîne:

- Piştî wergirtina nîşanê, yekser têketina girêdanên nû rawestîne, girêdanên dirêj ên vala hişyar bike û wan bigire; di heman demê de ji bo girêdanên çalak ên HTTP/2 û HTTP/3 çarçoveyên GOAWAY bişîne da ku xerîdar werin koçkirin.
- Bisekine heta ku daxwazên di rê de û herikînên çalak di pencereya drain_timeout de bi awayekî xwezayî biqedin; piştî derbasbûna demê, girêdanên mayî bi rêkûpêk vegerîne û ji pêvajoyê derkeve.

### Ji nû ve destpêkirina germ a Linuxê û hevkariya bi systemd re

Ji bo mîmariya çerxa bûyeran a serbixwe ya her navikê li Linuxê, hio_restart û hio_quic_dcid bi hev re ji nû ve destpêkirina germ a bê windakirina pakêtan pêk tînin:

- Dabeşkirina navendî û koçkirina TCP: Her navika kar bi SO_REUSEPORT portê dişopîne; di Linuxê de KernelRouter tabloyeke hevpar a nexşandinê diafirîne û BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) pê ve girêdide. Piştî ku nimûneya nû amade bû, asta active_gen tê guhertin da ku girêdanên nû biçin nav pêvajoya nû; ev yek bi net.ipv4.tcp_migrate_req re têkildar dibe da ku girêdanên destpêkirinê yên hîn nehatine bi accept standin werin koçkirin.
- Rûbirûkirina QUICê li ser bingeha DCID: Alîkarê serverê yê QUICê guhertoya sêwirandî, hejmara asta guhertoyê û hejmara navika kar di nîşanderê girêdana armancê DcidRoute de kod dike. Di pencereya nûvekirinê de, bernameya eBPF pakêtên destpêkirinê yên serê dirêj dişîne asta nû, û pakêtên daneyan ên serê kurt ku hêjmana kevn dihewînin vedigîne navika pêvajoya kevn. Pêvajoya kevn bi şandina HTTP/3 GOAWAY re xerîdar ber bi koçkirinê ve rêberî dike.
- Pêvajoya hevkariya systemd: Yekîneya xizmetê moda Type=notify bi kar tîne; bi SdNotify rewşên Ready, Reloading û Stopping ji systemd re ragihîne, û bi soketa qada Unixê desenderên pelê tabloya BPF radest dike, piştî wê jî nimûneya kevn agahdar dike da ku vala bike.
- Vegerandina paşîn ji bo makîneyên pêşxistinê û hawîrdorên bi sînordarî: Di macOSê an jî hawîrdorên ku destûrên CAP_BPF / CAP_NET_ADMIN tune ne de, bi awayekî xweber tê veguhastin ku bi soketa qada Unixê û SCM_RIGHTS (handoff_listener) desenderên pelê şopandinê radest bike; di heman demê de bi GOAWAY re valakirina girêdanan temam dike.
