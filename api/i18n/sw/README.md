# hio_api

Mfumo wa HTTP uliyounganishwa (HTTP/1.1, HTTP/2, HTTP/3), akakari ya dinamik ya cheti na uchakataji wa mikondo kwa makundi, umeundwa kulingana na hio ya mtandao wa ndani wa asinkroni na [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) ya uwekaji na utenganishaji wa data ya binary ya safu.

Maombi ya RPC yote hutumia PUT; ingizo, tokeo na makosa ya biashara yote hutumia uwekaji wa icode. Ombi moja linaruhusu miito mingi ya wakati mmoja na mtiririko kutoka kwenye seva, huku orodha ya ongezeko na moduli za miito za kivinjari zikizalishwa kiotomatiki kupitia ukaguzi wa kanuni tu na makondo sifuri.

## Malengo ya Usanifu

- Seva iliyounganishwa ya mikataba mingi: kwa sifa chache hutolea HTTP/1.1 kwa chaguo-msingi, ikiruhusu kuwasha TLS, HTTP/2 na QUIC iliyotengenezwa kabisa pamoja na HTTP/3 kulingana na hitaji, huku ikitoa muundo uliowiana wa njia na majibu ya mikondo kwa nje.
- Muundo wa ndani ya utando usiotumia kufuli: unafuata modeli ya hio ya kila kiini kuwa na mzunguko wake mwenyewe wa matukio; njia za haraka hazitumii kufuli kati ya viini, shughuli za atomiki wala kugawanya na kufungashia kwa dinamikia, na mnyororo wa middleware huwekwa katika hali moja wakati wa uundaji.
- Uchakataji wa mikondo kwa makundi na njia nyingi: unaruhusu kuunganisha middleware tofauti kwenye njia; miito ya wakati mmoja kwenye njia hiyo hupangwa na kutumwa kama PUT moja, seva inayatekeleza kwa wakati mmoja na kuyarudisha kwa mpangilio wa kukamilika kupitia mikondo iliyogawanywa waziwazi, pamoja na kuruhusu mtiririko endelevu kutoka kwenye seva kwa ombi moja.
- Utaratibu wa kizuizi cha vichwa: wakati wa uundaji, kizalishaji cha msimbo huchungulia ikiwa saini ya kiolesura ina SetCookie au SetHeader na kuzalisha RpcHandler::writes_head. Seva huzuia kutolewa kwa vichwa vya majibu hadi miito yote ya kuandika vichwa ikamilike; baadaye huunganisha vichwa na kuendeleza toleo la mikondo.
- Akakari ya dinamik ya cheti isiyo na kufuli kwenye kiini kimoja: hupakia na kuunganisha cheti kulingana na SNI na maombi ya wakati mmoja, inaruhusu kushiriki cheti cha wild card na kuita kazi ya kurejesha baada ya kukoma, na hutoa mipangilio tofauti ya seva ya TCP na QUIC kwa mfumo mmoja wa akakari kulingana na ALPN.
- Uzalishaji wa msimbo wa kanuni tu na makondo sifuri: hutumia uchanganuzi wa muundo wa Rust kuchunguia folda zilizowekwa na kazi za asinkroni zilizotangazwa, kuhifadhi kwa ongezeko orodha ya kazi zenye nambari zisizorudiwa na kigawaji, na kuzalisha moduli za JS zenye uchaguzi wa kina na maelezo kamili ya aina kulingana na [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Uunganishaji wa mikondo kiotomatiki bila kuingilia na kujaribu tena kwa uthibitishaji: wakati wa kutekeleza kwenye kivinjari, mikakati midogo hutekelezwa kulingana na njia na kuunganishwa kiotomatiki; miito ya mikondo ya seva hutumwa kiotomatiki na inaweza kughairiwa. Ikiwa msimbo wa hali ya uthibitishaji unatokea, dirisha halitungizwa pamoja na jibu, bali kila ombi hujaribiwa tena kivyake huku uthibitishaji ukirudishwa kupitia vichwa vya ombi.
- Uanzishaji upya bila kukatika na kuzimika kwa ustadi: huunganisha ShutdownFlag ili kumaliza shughuli na kutumia akakari; kwa Linux, hutoa mchakato wa uanzishaji upya wa joto usiopoteza pakiti unaofanya kazi pamoja na systemd, ukijumuisha uhamishaji wa TCP na urekebishaji wa kiini cha QUIC unaotegemea uwekaji wa DCID.

## Ugawaji wa Moduli

Folda ya api huhifadhi tu vifaa vya RPC vya tabaka la juu:

- api/core (hio_api_core): kiini cha uchakataji wa mikondo kwa makundi kinachotegemea icode; hufafanua ugawanyaji wazi wa majibu, msimbo wa hali wa State, muktadha wa ombi wa Ctx na usomaji wa sifa, akakari ya vichujio vya mkondo mmoja, kizuizi cha vichwa cha RpcHandler::writes_head na StreamTx.
- api/cookie (hio_api_cookie): middleware ya Cookie ya kifaa na kichujio cha DeviceId; Cookie moja ya i hubeba utambulisho wa urefu thabiti na tarehe ya utoaji.
- api/captcha (hio_api_captcha): kichujio cha uthibitishaji kwa kujaribu tena uthibitishaji; hutenganisha base64url isiyo na ujazo wa kujaza kutoka kwenye kichwa cha c.
- api/gen (hio_api_gen / hio-api-gen): zana ya mstari wa amri ya uchanganuzi wa muundo wa Rust na uzalishaji wa msimbo; hutumia clap_args kutafsiri vigezo na kutoa orodha thabiti ya ongezeko ya Func, kigawaji cha seva, moduli za uwekaji na utenganishaji za mbele na maelezo ya aina.
- api/js: _.js ya wakati wa kutekeleza kwenye kivinjari; hutoa foleni ya mikakati midogo ya kuunganisha kiotomatiki, utenganishaji wa mikondo iliyogawanywa, kujaribu tena uthibitishaji kivyake na vinyunyizi vya msimbo wa hali.

## Uhandisi wa Kibinadamu wa Upande wa Nyuma

### Ufafanuzi wa Kiolesura wa Kanuni Tu na Makondo Sifuri

Kwa kurejelea utaratibu wa folda wa [hpc](https://github.com/i18n-site/hpc), moduli ndogo zilizotangazwa katika folda kuu huchunguliwa na kulingana na makundi ya njia; kazi za asinkroni zilizotangazwa ndani ya moduli ndogo hufunguliwa moja kwa moja kama kiolesura, bila kuhitaji kuweka makondo ya mchakato juu ya kazi za biashara.

Kwa mfano, uhusiano wa folda ni huu:

- pub mod pub_api katika api/mod.rs hufunguliwa kama moduli ya njia gen::pub_api
- pub async fn signin katika api/auth.rs hufunguliwa kama kiolesura ndani ya kundi hilo

Vigezo hutofautiwa kiotomatiki kulingana na aina wakati wa uchanganuzi wa muundo:

- Vifaa vya msingi na vishikio vya mfumo, vikiwemo &Ctx, SetCookie, SetHeader na StreamTx, havijaingizwa katika orodha ya vigezo vya mbele.
- Vichujio vyote hutangazwa kupitia Ext, kwa mfano Ext(user): Ext<AuthUser>; aina za biashara huandikwa kwa njia kamili, kama Ext<hio_srv_mw::Ip> na Ext<hio_api_cookie::DeviceId>, na hutolewa kiotomatiki kutoka katika muktadha wa seva.
- Vigezo vingine vyote hupangwa kama vigezo vya ingizo vya miito ya mbele kwa mpangilio wa utangazaji, na hutumwa kwa ujumla kwa uwekaji wa icode.

Mfano wa uandishi wa kazi ya biashara:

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

// Miito ya kimoja: ukipuuza aina ya pili ya kijalizo, hakuna aina maalum ya makosa inayohitajika
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Kichujio cha kipekee na makosa ya biashara yenye aina thabiti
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

// Kiolesura cha kuandika vichwa vya majibu: ikiwa saini ina SetCookie au SetHeader, writes_head ya msimbo uliozalishwa huwekwa kuwa true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Kurudisha msimbo wa hali ya uthibitishaji pamoja na payload ya challenge iliyo hiari
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Makosa ya biashara hubadilishwa kiotomatiki kuwa fremu za makosa zenye aina thabiti kwa kutumia ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Mtiririko kutoka kwenye seva: kutumia StreamTx kutuma vipande kwa mfululizo
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Ikiwa mteja anatengana, send hurudisha hitilafu; programu hutoka mara moja na kutoa kazi ya juu
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Vichujio na Akakari ya Mkondo Mmoja

Miito mingi ya wakati mmoja katika mkondo mmoja hushiriki muktadha wa ombi wa Ctx. Baada ya kichujio cha kipekee kutekeleza Extract, hihifadhiwa katika muktadha wa ndani ya utando kwa kutumia TypeId ndani ya mkondo huo huo, ili kuepuka miito mingi ya ndani ya wakati mmoja kukuangalia tena hali ya kuingia au hifadhidata.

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
      // Kukomesha moja kwa moja miito ya ndani ya sasa kwa kutumia msimbo wa hali wa mfumo
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Kizuizi cha Vichwa na Utekelezaji wa Wakati Mmoja

Vichwa vya majibu ya HTTP lazima vitolewe kabla ya kipande cha kwanza cha mwili wa majibu; vinginevyo, seva haitaweza tena kutuma Set-Cookie.

Kizalishaji cha msimbo huzalisha RpcHandler::writes_head(&self, func_id: u32) -> bool kulingana na saini ya kazi ya biashara. Seva hubadilisha hali ya toleo kulingana na ikiwa mkondo una kiolesura cha kuandika vichwa:

- Ikiwa mkondo wa kawaida hauna kiolesura cha kuandika vichwa, middleware ya nje hutolea vichwa vya majibu ya HTTP mara tu baada ya kuandika vichwa, huku miito ya ndani ikiendeshwa kwa wakati mmoja na fremu zikarudishwa kwa mpangilio wa kukamilika.
- Wakati kipande kina vizio vya kuandika vichwa, vitozo vyote vya ndani bado huanzishwa kwa wakati mmoja kwa ushindani, lakini utoaji wa vichwa vya majibu ya HTTP huchekewa hadi vizio vyote vya kuandika vichwa vimekamilika; fremu za vitozo vya kawaida zinazokamilika mapema huhifadhiwa kwa wakati kwenye kumbukumbu ya kati, na vizio vya mwisho vya kuandika vichwa vinapokamilika au kuvunjwa mapema, vichwa vya majibu huvunjikwa pamoja na kutumwa mara moja, kisha kumbukumbu hutolewa na mtiririko wa moja kwa moja unaendelea.

### Uelegezaji, middleware na uanzishaji

Uelegezaji hutumia usanifu wa kijeni wenye mnyororo, na unaweza kuendesha pamoja uelegezaji wa kawaida wa HTTP na uelegezaji wa kundi la mchakato wa kikundi; uelegezaji na middleware yote hupangwa na kuunganishwa katika hali moja wakati wa kutungwa, bila gharama ya usambazaji wa kidinamiki. Tabaka huzungushwa kutoka ndani kwenda nje kwa mpangilio wa usajili; tabaka lisilojisajiliwa baadaye huwa nje na hupokea ombi kwanza.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Kundi la wazi: kuunganisha middleware ya alama ya kifaa
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Kundi la uthibitishaji: middleware huru inaweza kuunganishwa kulingana na mahitaji kisha kuunganishwa kwenye uelegezaji mkuu
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Uelegezaji wa kawaida wa HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware ya pamoja ya tabaka la nje
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie ya alama ya kifaa inahitaji kuwezesha uthibitishaji wazi kwa mzunguko wa kikoa tofauti
        .with_credential(true)
        // Kichwa cha kujaribu tena cha captcha kinahitaji kuruhusiwa wazi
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

Tabaka la chini hio_srv::Server hutoa viingilio vya wazi vya kuendesha: Server::on(core, addr) na Server::with_listener(listener); hakiwezo la h3 linapowashwa, with_alt_svc na serve_h3(app, h3_cfg) zinaweza kuhudumia HTTP/1.1, HTTP/2 na HTTP/3 kwa wakati mmoja kwenye port moja, zikishiriki seti moja ya uelegezaji, middleware na alama ya kuzima.

### Middleware na zana za maombi

Tazama [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) na [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) zilizobuniwa kuwa middleware za kati na vichujio vya kati. Cookie ya alama ya kifaa hutolewa na `hio_api_cookie`, middleware ya kawaida ya HTTP hutolewa na `hio_srv_mw`, na uthibitishaji wa captcha hutolewa na `hio_api_captcha`:

- CookieI: hutumia i Cookie moja tu, yenye thamani ya alama ya kifaa ya baiti kumi na sita pamoja na tarehe ya utoaji ya wahala wanne wenye urefu thabiti; ikiwa haipo au si halali, baiti nasibu huzalishwa na kuzibwa kwa base64url na kutumwa, sifa zikiwa HttpOnly, Secure, Path=/ na Partitioned, na muda wa uhalali ukiwekwa kwenye kikomo cha siku mia nne.
- Uaishaji wa kiotomatiki: ikiwa tarehe ya utoaji imepitia kipindi cha kawaida cha takribani siku kumi na mbili cha kuaisha upya, au iko siku za baadaye, i ileile hutumwa tena huku tarehe ya utoaji ikisasishwa; maombi yaliyomo ndani ya kipindi hicho hayaandiki vichwa vya majibu. Proksi ya ukingo huchukua wahala 22 wa kwanza kuwa ufunguo thabiti wa uelegezaji.
- Sera ya jina la kikoa: kwa kawaida hutumia CookieDomain::AUTO_TLD kuchukua lebo ya kikoa cha juu kutoka kwenye Host ya ombi (idadi ya lebo inaweza kurekebishwa kwa with_tld_level), na pia inasaidia CookieDomain::fixed kwa ajili ya jina la kikoa lililowekwa au CookieDomain::HOST_ONLY ili kufanya kazi tu kwenye Host ya sasa.
- RealIp: kwa kawaida haiamini vichwa vya ombi vya proksi; baada ya kuita .trusted(), huchanganua anwani halisi ya mteja kwa mpangilio wa kipaumbele wa CF-Connecting-IP, X-Real-IP na X-Forwarded-For. Ikiwa haipatikani au uthibitishaji haujawashwa, hurudi kwenye anwani ya mwisho wa muunganisho.
- CaptchaToken: huingizia uthibitishaji wa captcha wa base64url kutoka kwenye kichwa cha ombi la kujaribu tena c na kuupe kwenye muktadha, ili vizio vichunguze.
- Cors: inasaidia CorsOrigin::Any, CorsOrigin::Echo na CorsOrigin::Fixed, na kuzuia moja kwa moja maombi ya awali ya OPTIONS na kurudisha 204; kwa kawaida inaruhusu tu content-type, huku kichwa cha captcha kikiongezwa kwa allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: huchunguza kikomo cha urefu wa baiti za mwili wa ombi katika hatua ya middleware, na ikiwa kinapitwa hurudisha 413 Payload Too Large.
- TraceLog: ikiwa lengo husika la kumbukumbu ya Info limeowashwa, hurekodi mbinu, njia, msimbo wa hali, anwani ya mwisho na muda wa utendaji wa mikrosekunde kwa kila ombi.

## Protokoli ya nyuzi na misimbo ya hali

### Ugawaji wa maombi na majibu katika fremu

Mbinu ya ombi imewekwa kuwa PUT, na mwili wa ombi ni CallLi moja iliyozibwa kwa icode:

- id_li: orodha ya nambari za utaratibu wa vitozo; ndani ya kipande kilekile, nambari hazirudiwi
- func_li: orodha ya nambari za enum za vitendaji
- arg_li: orodha ya baiti zilizozibwa kwa icode za vigezo vinavyolingana

Majibu hurudisha HTTP 200, na ndani ya mtiririko wa DATA wa HTTP/1.1 Transfer-Encoding: chunked au HTTP/2 na HTTP/3, hutumia fremu zenye urefu ulioeleweka; uchanganuzi hautegemei mipaka ya kugawanya pakiti ya tabaka la usafirishaji:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Ndiani ya kipande kilekile, call_id tofauti huandikwa tena kwa mpangilio halisi wa ukamilishaji; vizio vya mtiririko vya upande wa seva hutuma StreamItem nyingi mfululizo kwa call_id ileile, kisha hatimaye hutuma StreamEnd au fremu ya hitilafu. Ikiwa call_id ni 0, inamaanisha hitilafu ya kiwango cha kipande kama vile kushindwa kusoma kipande kizima, au kuzidi idadi au ukubwa.

### Ufafanuzi wa misimbo ya hali

Tabaka la chini hutumia u8 kuwakilisha hali ya kitozo kimoja; mfumo huhifadhi maana zifuatazo:

- Ok: kitozo cha kitu kimoja kimefanikiwa, na mizigo ni baiti za icode za thamani iliyorudishwa
- StreamItem: kusambaza kipande kimoja cha data kwa mtiririko, na mizigo ni baiti za icode za aina ya kipande
- StreamEnd: kumaliza kwa kawaida kusambaza kwa mtiririko, na mizigo ni tupu
- Err: hitilafu iliyorudishwa na tabaka la biashara, na mizigo ni baiti za icode za aina ya hitilafu ya kiolezo
- Captcha: uthibitishaji wa binadamu unahitajika, na mizigo ni data hiari ya changamoto ya captcha
- NeedSignin: mtumiaji hajisajili au hali ya ukaribishaji imeisha
- NoPermission: ruhusa hazitoshi
- RateLimit: ukomo wa kasi umefikiwa
- MissFunc: nambari ya kitendaji haipo au imeondolewa
- ArgsInvalid: mwili wa ombi, vigezo au kichwa cha ombi cha captcha kimeshindwa kusomwa
- BatchLimit: idadi ya vitozo au ukubwa wa mizigo katika kipande kimoja imepitia kikomo
- Internal: hitilafu ya ndani isiyotarajiwa kwenye seva
- MiddlewareErr: middleware ilikataa au kushindwa kutekeleza

### Utaratibu wa kujaribu tena captcha

Wakati vitozo kadhaa vya ndani vinavyoendelea kwa wakati mmoja vinakera Captcha, sehemu ya mbele haunganishi dirisha la pop-up la captcha; badala yake, kila call_id huanzisha kazi ya captcha isiyo ya wakati halisi iliyosajiliwa na mtumiaji. Baada ya kupata uthibitishaji, ombi moja la PUT hutumwa tena kwa kipekee, huku uthibitishaji wa base64url ukihamishwa kupitia kichwa cha ombi cha HTTP c moja kwa moja hadi kwenye seva.

## Uzalishaji wa msimbo na maendeleo ya hatua kwa hatua

### Uchunguzi na vigezo vya amri

Zana ya mstari wa amri hutumia clap_args kusoma vigezo na kuchunguza moduli na vitendaji vilivyo wazi katika direktori iliyowekwa ya msimbo wa chanzo:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Kigezo cha nafasi: njia ya direktori ya msimbo wa chanzo wa API ya Rust (inayojumuisha mod.rs au lib.rs)
- --rs: direktori ya toleo ya enum, viungio vya uelegezaji na mgawaji vya Rust vilivyozalishwa
- --js: directory ya output ya uandishi na ufafanuzi wa frontend, function za interface na utangazaji wa aina unaozalishwa
- --runtime: njia ya kuingiza runtime ya frontend katika msimbo unaozalishwa; thamani ya chaguo-msingi ni ./_.js
- --icode-pkg: jina la kifurushi cha runtime ya msingi cha icode kinachoingizwa katika msimbo unaozalishwa; thamani ya chaguo-msingi ni @i18n.site/icode
- --bigint-type: kuunganisha alias ya aina iliyowekwa na mtumiaji na uandishi na ufafanuzi wa BigInt (u64n au i64n); inaruhusisha kutenganisha kwa koma au kuwasilisha mara kadhaa

### Uzalishaji thabiti wa enumeration zilizongezwa na miundo ya vigezo vya kuingia

Kila wakati wa kuskeni, faili zilizozalishwa hapo awali huingizwa kwanza, na nambari zao zinaolinganishwa kwa jina kamili la function; function mpya hupewa nambari kwa mfuatano, huku function zilizofutwa zikihifadhiwa kama maoni ili kudumisha nafasi ya nambari zao ambazo hazitarudiwi kamwe. Ikiwa function yenye jina hilo litarejeshwa baadaye, itaendelea kutumia nambari ya awali, hivyo kuhakikisha kuwa toleo la awali na la baadaye vinapatana kwa mkataba wakati wa utoaji wa gradwali na kuanzisha upya kwa joto:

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

Kwa vigezo vya kuingia vya function za biashara, isipokuwa vigezo vya fremu, mifumo ifuatayo hutumika kuzishughulikia kiotomatiki:

- Ikiwa hakuna vigezo vya biashara, payload tupu hutumwa moja kwa moja bila kuzalisha muundo wa ziada.
- Ikiwa kigezo kimoja cha biashara tayari ni muundo unaofafanuliwa na mtumiaji, muundo huo hutumiwa tena moja kwa moja.
- Kigezo kimoja cha scalar, container au enumeration, pamoja na function zenye vigezo vingi, huzalisha kiotomatiki muundo fiche wa vigezo vya kuingia katika faili inayozalishwa ili kubeba maelezo ya ziada ya icode; hili hurahisisha kuongeza vigezo vya hiari mwishoni bila kuvuruga utangamano na wateja wa zamani.
- Ikiwa function ya biashara inapokea vigezo kama &str au &[u8], muundo wa vigezo vya kuingia unaozalishwa huchukua kiotomatiki vigezo vya muda wa maisha na kufuata kutoka kwenye buffer ya ombi bila kuiga data; vigezo vya Option vinavyofuatana mwishoni hupachikwa kiotomatiki alama za thamani ya chaguo-msingi za icode.

### Ufuatiliaji na uthibitishaji wa uwezekano wa kufikiwa kwa aina

Kwa kuanzia kutoka kwenye aina za mizizi za interface zinazofichuliwa na kila routing, skeneri hufuatilia chini kupitia vigezo vya kuingia, thamani zinazorudishwa, vipande vya StreamTx na makosa ya biashara, aina za muundo unaofafanuliwa na mtumiaji, enumeration na alias za aina zinazorejelewa kati ya moduli na maeneo ya kazi:

- Aina zinazofikiwa kweli na interface pekee ndizo zinazozalishwa; miundo ya ndani ya data isiyo ya faragha haifichuliwi kwa frontend.
- Miundo ya jeneriki hupanuliwa na kufanywa single-instance kwa mujibu wa argumenti halisi za interface; alias za type hupenyezwa na kufanishiwa kiotomatiki.
- Sifa za skip na default ya konstanti zinazolingana na fields hulinganishwa; ikiwa thamani ya chaguo-msingi ina usemi tata usioweza kukokotolewa kwenye upande wa static, hitilafu hutokea wakati wa kuskeni.
- Kwa aina za integer zinazohitaji usahihi kamili wa bit 64, --bigint-type inaruhusu kuunganisha alias zilizowekwa na mtumiaji na uandishi na ufafanuzi wa BigInt, ili kuepuka kupoteza usahihi kutokana na float ya usahihi maradufu ya kivinjari.
- Ikiwa aina ya kipekee inayofikiwa haikuwa na Encode au Decode ya icode iliyotolewa, awamu ya kuskeni haitambua moja kwa moja njia ya faili na kuripoti hitilafu.

### Muundo wa bidhaa za JS na uwasilishaji wa maoni

Kwa kurejelea mtindo wa ukokotoaji static wa [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), uzalishaji wa msimbo wa frontend hufanywa kwa Rust tupu, bila kutegemea runtime ya Node au Bun ya mwenyeji:

- Miundo na tuples bado hutumia uwasilishaji wa array yenye nafasi za kifupi; wakati wa ukokotoaji, vikundi vya asili vinavyotumiwa mara nyingi huvutwa na kuhifadhiwa katika _e.js na _d.js za pamoja, huku aina zenye saini sawa zikirejelezwa kiotomatiki na kutumiwa tena, kwa kushirikiana na kifaa cha kupakia ili kuchuja miti kulingana na mahitaji.
- Kwa kila muundo, kitu cha konstanti cha fahirisi ya fields huzalishwa pia; hiki hurahisisha deconstruction ya array na pia kufikia fields kwa jina kupitia konstanti za fahirisi bila gharama ya kuunda object ya ziada.
- Enumeration zisizo na payload huzalisha vitu vya konstanti vya nambari vyenye majina; enumeration zenye payload huzalisha muungano wa tuples unaoonekana, huku enumeration na miundo ya makosa ya biashara zikihusishwa kiotomatiki na dekodari ya makosa ya call inayolingana.
- Kila faili ya interface huingiza primitive za msingi za call kutoka ./_.js, na kuinganisha kiotomatiki nambari ya function, encoder ya vigezo vya kuingia, decoder ya vigezo vya kutoka na decoder ya makosa.
- Faili kamili za utangazaji za .d.ts huzalishwa pia, zikihifadhi majina yote ya fields, aina za konstanti za fahirisi ya fields na ufafanuzi wa variants za enumeration kwa kutumia tuples zenye majina za TypeScript.
- Maoni ya hadithi kutoka kwenye msimbo chanzo wa Rust huchukuliwa na kuwasilishwa kiotomatiki kwenye function, vigezo, miundo, fields na variants za enumeration zilizozalishwa katika .js na .d.ts.

## Uzoefu wa kibinadamu wa frontend

### Mipangilio ya runtime

Runtime ya frontend ya ./_.js hutoa State, StatusError na hook zifuatazo za mipangilio ya mazingira:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Weka URL ya msingi ya interface au prefix ya routing
setBase('/api')

// Hiari: rekebisha kikomo cha kuunganisha (kwa chaguo-msingi, batch moja huweza kuwa na hadi vitu 64 na KiB 256)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Regista mantiki ya dirisha la pop-up la msimbo wa uthibitishaji wa asynchronous; kila ukishikizaji hupewa call tofauti na haunganishwi na nyingine
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Regista hook ya global ya codes ya hali; thamani inayorudishwa inaweza kutumiwa kughairi subscription
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Call za biashara na kuunganisha kiotomatiki

Function zilizozalishwa za frontend zinafanana na function za kawaida za asynchronous; runtime hudumisha queue ya call zinazotarajia kutumwa kwa kila routing, na inaruhusu kutuma signal na headers kupitia kigezo cha hiari cha mwisho:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Call zinazoelekea kwenye routing moja ndani ya event loop hiyo hiyo huunganishwa kiotomatiki na kuwa PUT moja kupitia microtasks
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fields zinaweza kufikiwa kwa deconstruction au kwa konstanti za fahirisi za muundo, bila object ya ziada ya kufunga
const [uid, name] = user
console.log(uid, name, user[User.name])

// Makosa ya biashara yenye aina thabiti hudekodwa na kutozwa kiotomatiki
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Fungu la siri si sahihi')
  }
}

// Uwasilishaji wa stream kutoka server hurejesha AsyncIterable, na inaruhusu kukatika kwa kutumia AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Habari', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Kanuni za kuunganisha na kutuma moja kwa moja:

- Call za kipekee zinazoelekea kwenye routing moja huingizwa kwenye queue, na microtask huanzishwa mara tu kipande cha kwanza kinapoingia ili kuzitumia zote pamoja; ikiwa idadi ya items kwenye queue au idadi ya bytes zilizotengenezwa inafikia kikomo, call hutumwa mapema.
- Call za kujaribu tena zenye kichwa cha ombi cha msimbo wa uthibitishaji c, payloads kubwa zaidi ya kikomo cha bytes cha batch moja, na call za stream kutoka server huzikwepa queue ya kuunganisha na kuanzisha request za PUT tofauti, ili kuepuka kukatika kwa makosa kwa call fupi zilizo katika batch hiyo hiyo wakati frontend inapokatika request ya stream.

## Hifadhi ya cheti za dinamikali

Kwa mazingira ya TLS na QUIC yenye maeneo mengi ya wavuti, inatoa mkataba wa kupakia cheti pamoja na hifadhi isiyo na lock yenye kiini kimoja:

- Uwandikishaji wa uhifadhi usiowekewa masharti: hio_cert_trait::CertLoader haistahili Send; tabaka la chini linaweza kubeba moja kwa moja pool ya viungo ya kila thread; load hupokea SNI hiari (ikiwa hakuna SNI, inaweza kurudisha CertScope::Default), na inaruhusu masafa ya Exact na Wildcard.
- Kuunganisha na kuondoa kwa wakati mmoja: hio_cert::CertStore hushiriki Rc ya kiini kimoja; load za baridi za jina moja la wavuti zinazofika kwa wakati mmoja huunganishwa na kuwa safari moja ya kurejea kwenye chanzo na hudhibitiwa na timeout; inaruhusu mikakati ya kuondoa ya S3-FIFO na LRU, hifadhi hasi ya matokeo matupu na makosa, pamoja na usafishaji wa muda uliopangwa.
- Kufuta salama baada ya kumalizika kwa muda: ikiwa cheti kimepitia muda wake, ExpiredCert yenye fingerprint ya SHA-256 ya cheti cha jani hupelekwa kwenye CertLoader::remove, ili kuepuka kufuta kwa makosa cheti kipya wakati wa renewal zinazotokea kwa wakati mmoja.
- Kutumia tena kati ya protokoli: CertStore moja huzalisha na kuhifadhi mipangilio ya server ya TCP na QUIC kwa kutumia resolve_tcp na resolve_quic kulingana na orodha za ALPN zilizowekwa, na pia hutekeleza kiolesura cha SniResolve ili kuunganishwa moja kwa moja na handshake ya TLS.

## Kufunga kwa ustadi na kuanzisha upya bila kukatika

### Signal za kuzima na kutosha viungo

Kikoa cha seva kinafuatilia ishara za kukatika na kuzimwa kupitia hio_signal::ShutdownFlag (Server::with_shutdown_flag au kiwambo Server::with_ctrl_c):

- Mara tu ishara inapopokelewa, huacha mara moja kukubali viungo vipya, huamsha viungo vya muda mrefu vilivyotulia na kuvifunga; wakati huo huo, hutuma fremu ya GOAWAY kwa viungo vya HTTP/2 na HTTP/3 vinavyofanya kazi ili kuaarifu wateja kuhamia.
- Inasubiri maombi yaliyonenda na mitiririko inayofanya kazi ikamilike kwa asili ndani ya kipindi cha drain_timeout; baada ya muda kumalizika, huvunja kwa mpangilio viungo vilivyosalia na kutoa mchakato.

### Uanzishaji upya wa joto wa Linux na ushirikiano wa systemd

Kwa usanifu wa mizunguko ya matukio inayotenganishwa kwa kila kiini cha Linux, hio_restart na hio_quic_dcid hushirikiana kutekeleza uanzishaji upya wa joto bila kupoteza pakiti:

- Ugawaji wa kiumbu na uhamishaji wa TCP: Kila kiini cha kazi kinatilia sana bandari kupitia SO_REUSEPORT; kwenye Linux, KernelRouter huunda jedwali la pamoja la uchanganuzi na kuunganisha BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); baada ya tanzu mpya kuwa tayari, inabadilisha ukurasa wa active_gen ili viungo vipya vyaingie katika mchakato mpya, ikishirikiana na net.ipv4.tcp_migrate_req kuhamisha viungo vya msalaba ambavyo havijachukuliwa na accept.
- Uelekezi wa QUIC kwa kutumia DCID: Kikoa cha QUIC kinaingiza toleo la namba ya siri, namba ya ukurasa na namba ya kiini cha kazi katika utambulisho wa kiungo cha lengo DcidRoute; ndani ya kipindi cha boresho, programu ya eBPF hupeleka paketi za msalaba zenye kichwa kirefu kwa ukurasa mpya, na kupanga paketi za data zenye kichwa kifupi zilizobeba ukurasa wa zamani kwenye kiini husika cha mchakato wa zamani; mchakato wa zamani hushirikiana kwa kutoa HTTP/3 GOAWAY ili kueleza wateja kuhamia.
- Mchakato wa ushirikiano wa systemd: Kitengo cha huduma hutumia muundo wa Type=notify, huku SdNotify ikiripoti hali za Ready, Reloading na Stopping kwa systemd, na kupitia Unix domain socket kuhamisha vitambulisho vya faili vya jedwali la BPF kabla ya kuaarifu tanzu ya zamani kufuta.
- Kurudi nyuma kwa mashine za maendeleo na mazingira yenye vizuizi: Kwenye macOS au mazingira yasiyo na idhini za CAP_BPF / CAP_NET_ADMIN, inajishusha kiotomatiki hadi kumhamisha vitambulisho vya faili vya kufuatilia kupitia Unix domain socket SCM_RIGHTS (handoff_listener), na kushirikiana na GOAWAY kukamilisha kufuta viungo.
