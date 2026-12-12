# hio_api

Fframwaith unedig ar gyfer HTTP (HTTP/1.1, HTTP/2, HTTP/3), cach ddynameg ddestysgrifau a phrosesu llifol ar y cyd, sy'n seiliedig ar amgylchedd rhedeg asincronol lleol i fflwiau hio ac ar [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) ar gyfer codio a dadgodio binara colofnol.

Mae pob gofyniad RPC yn defnyddio PUT yn unedig, ac mae'r mewnbwn, allbwn a chamgymeriadau busnes i gyd yn defnyddio codio icode. Gall un gofyniad gefnogi galwadau cydamserol lluosog a thrawsblannu llifol gan y gweinydd, ac mae'n cynhyrchu yn awtomatig enwogaethau cynyddol a modiwlau galwad ar y porwr drwy sganio pur ar sail confensiwn heb facrâu.

## Nodau dylunio

- Gweinydd unedig aml-brotocol: yn darparu HTTP/1.1 yn ddiofyn, ac yn galluogi TLS, HTTP/2 a QUIC llwyr wedi'i ddatblygu mewnol a HTTP/3 yn ôl anghenion, gan ddatgelu abstracsiwn unffurf o fforddiannu ac ymatebion llifol i'r tu allan.
- Architectura lleol i fflwiau heb glo: yn parhau â model cylch digwyddiadau unigryw fesul craidd o hio, heb gyflwyno cloeon rhwng cregyn, gweithrediadau atomig nac ymgorffori dosbarthu dynamig yn y llwybr poeth, ac yn unigrywiogáu'r gadwyn ganolbwyntiau yn ystod y cyfieithu.
- Prosesu grwpiau a llifau lluosog: yn galluogi rhwymo canolbwyntiau annibynnol i fforddiannau; mae galwadau cydamserol ar yr un fforddiant yn cael eu pacio'n unfodd PUT, ac mae'r gweinydd yn eu gweithredu'n gydamserol ac yn eu hysgrifennu'n ôl fel llif o fframiau amlwg yn ôl dreflennor cwblhau, tra bod hefyd yn cefnogi trawsblannu parhaus gan y gweinydd ar gyfer un galwad.
- Mechanwaith rhwystr pen ysgrifennu: mae'r cynhyrchydd cod yn sganio yn ystod y cyfieithu a yw arwyddion rhyngwyneb yn cynnwys SetCookie neu SetHeader, ac yn cynhyrchu RpcHandler::writes_head. Mae'r gweinydd yn gohirio allbynnu penau'r ymateb nes bod pob galwad pen ysgrifennu wedi'i chwblhau, ac yna'n anfon y penau ar y cyd ac yn adfer allbynnu llifol.
- Cach ddestysgrifau dynol heb glo ar un craidd: yn llwytho ac yn uno gofyniadau cydamserol yn ôl SNI ar ei phennu, yn cefnogi rhannu gwrthrych a chaelbrawf ar ôl dyddiad dod i ben; mae'r un enghraifft cach yn allbynnu gosodiadau gweinydd TCP a QUIC yn ôl ALPN yn wahanol.
- Cynhyrchu cod pur ar sail confensiwn heb facrâu: yn defnyddio dadansoddiad cystrawen Rust i sganio cyfeiriaduron confensiynol a ffwythiannau asincronol cyhoeddus, yn cynnal enwogaethau ffwythiannau a dosbarthwyr cynyddol â rhifau nad ydynt byth yn cael eu hailddefnyddio, ac yn cynhyrchu modiwlau JS â threigl angenrheidiol a datganiadau mathau cyflawn yn unol â [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Uno grwpiau yn awtomatig heb ymyrryd ac ailgeisio cod cadarnhau: mae'r amgylchedd rhedeg ar y porwr yn gweithredu micro-dasgau yn ôl fforddiant i uno grwpiau'n awtomatig; mae galwadau llifol ar y gweinydd yn cael eu hanfon yn annibynnol ac yn cefnogi canslo. Pan fydd cod cyflwr cadarnhau'n cael ei ysgogi, ni chaiff ffenestri pop-up eu hunan, ond caiff pob galwad ei hailanfon yn annibynnol gyda'r credydau yn cael eu hanfon yn ôl drwy benau'r gofyniad.
- Ailgychwyn heb darfu a diffodd yn ddelfrydol: yn integreiddio ShutdownFlag i signalu atebol a gollwng, yn darparu i Linux ddefnydd systemd un ddefnydd ailgychwyn poeth heb golli paciau, gan gynnwys symud TCP a fforddiant craidd QUIC ar sail DCID.

## Rhaniad modiwlau

Mae'r cyfeiriadur api yn cadw dim ond y pecynnau RPC haen uchel:

- api/core (hio_api_core): craidd prosesu llifol a grwpiau ar sail icode, sy'n diffinio fframiau ymateb amlwg, cyflwr State, cyd-destun gofyniad Ctx a darllen priodweddau, cach casglynnydd mewn un grŵp, rhwystr pen ysgrifennu RpcHandler::writes_head a StreamTx.
- api/cookie (hio_api_cookie): canolbwynt Cookie dyfais a chasglynnydd DeviceId; mae un i Cookie yn cario dynodwr hyd cyson a dyddiad cyhoeddi.
- api/captcha (hio_api_captcha): casglynnydd credydau ailgeisio cod cadarnhau, sy'n dadgodio base64url heb atodiad o ben c.
- api/gen (hio_api_gen / hio-api-gen): offeryn llinell orchymyn ar gyfer sganio cystrawen Rust a chynhyrchu cod; yn dadansoddi paramedrau drwy clap_args ac yn cynhyrchu enwogaethau Func cynyddol sefydlog, dosbarthwyr gweinydd, modiwlau codio a dadgodio blaenffrynt a datganiadau mathau.
- api/js: amgylchedd rhedeg ar y porwr yn defnyddio _.js, sy'n darparu ciw micro-dasgau ar gyfer uno grwpiau'n awtomatig, dadansoddi fframiau llifol, ailgeisio cod cadarnhau'n annibynnol a hwgiau cyflwr.

## Ergonomi ôl-frynt

### Diffinio rhyngwynebau pur ar sail confensiwn heb macrâu

Gweler confensiwn cyfeiriadur [hpc](https://github.com/i18n-site/hpc); mae sganio'r is-fodiwlau cyhoeddus yn y cyfeiriadur gwreiddiol yn cyfateb i grwpiau fforddiant, ac mae ffwythiannau asincronol cyhoeddus o fewn is-fodiwlau'n cael eu datgelu'n uniongyrchol fel rhyngwynebau, heb angen nodi macrâu brosesol ar ffwythiannau busnes.

Er enghraifft, dyma'r mapio cyfeiriadur:

- Mae pub mod pub_api yn api/mod.rs yn cael ei ddatgelu fel modiwl fforddiant gen::pub_api.
- Mae pub async fn signin yn api/auth.rs yn cael ei ddatgelu fel rhyngwyneb o fewn y grŵp hwnnw.

Mae'r paramedrau'n cael eu gwahanu'n awtomatig yn ystod y cam dadansoddi cystrawen yn ôl eu math:

- Rhagfynegiadau a delwyr y fframwaith, gan gynnwys &Ctx, SetCookie, SetHeader a StreamTx, nid ydynt yn ymddangos yn rhestr paramedrau'r blaenffrynt.
- Mae casglynnyddion yn cael eu datganio'n gyffredinol drwy Ext, er enghraifft Ext(user): Ext<AuthUser>; mae mathau busnes yn defnyddio'r llwyfan cyflawn, fel Ext<hio_srv_mw::Ip> neu Ext<hio_api_cookie::DeviceId>, ac maent yn cael eu casglu'n awtomatig o gyd-destun y gweinydd.
- Mae'r holl baramedrau eraill yn cael eu mapio i fewnbwn galwad y blaenffrynt yn ôl dreflennor datganiad, ac fe'u trosglwyddir i gyd mewn codio icode.

Enghraifft o sut i ysgrifennu ffwythiant busnes:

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

// Galwad unol: pan nad oes angen math camgymeriad addasol, anghofier yr ail baramedr generig
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Casglynnydd addasol a chamgymeriad busnes â math cryf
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

// Rhyngwyneb ar gyfer ysgrifennu penau ymateb: os yw'r arwydd yn cynnwys SetCookie neu SetHeader, nodir writes_head fel true yn y cod a gynhyrchir
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Dychwelyd cod cyflwr cadarnhau gyda llwyth challenge dethol
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Mae camgymeriadau busnes yn cael eu trosi'n awtomatig i fframiau camgymeriad â math cryf drwy ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Trawsblannu llifol gan y gweinydd: anfon eitemau'n barhaus drwy StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Pan fydd y cleient yn torri'r cysylltiad, mae send yn dychwelyd camgymeriad; mae'n cau ar unwaith ac yn rhyddhau'r dasg uwchben
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Casglynnyddion a chach grŵp cydweithredol

Mae galwadau cydamserol o fewn un grŵp yn rhannu'r cyd-destun gofyniad Ctx. Ar ôl i gasglynnydd addasol gyflawni Extract, mae'n cael ei gachio yn y cyd-destun lleol i fflwiau yn ôl TypeId o fewn yr un grŵp, gan osgoi i is-alwadau cydamserol ail-gwestiону'r cyflwr mewngofnodi neu'r gronfa ddata.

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
      // Torri'r is-alwad cyfredol yn uniongyrchol drwy ddefnyddio cod cyflwr y fframwaith
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Rhwystr pen ysgrifennu a gweithredu cydamserol

Mae'n rhaid anfon penau ymateb HTTP cyn y darn cyntaf o gorff yr ymateb; fel arall, ni all y gweinydd anfon Set-Cookie bellach.

Yn ôl arwyddion ffwythiannau busnes, mae'r cynhyrchydd cod yn cynhyrchu RpcHandler::writes_head(&self, func_id: u32) -> bool. Mae'r gweinydd yn newid y modd allbynnu yn ôl a yw'r grŵp yn cynnwys galwadau pen ysgrifennu:

- Pan nad oes gan grŵp arferol unrhyw rhyngwyneb pen ysgrifennu, mae'r canolbwynt allanol yn allbynnu penau ymateb HTTP ar unwaith ar ôl eu hysgrifennu, ac mae'r is-alwadau'n cael eu gweithredu'n gydamserol ac yn ysgrifennu'r fframiau'n ôl yn ôl dreflennor cwblhau.
- Pan fo lluosrif yn cynnwys rhyngwybyau ysgrifennu pennau, mae pob alw is-lewel yn dechrau'n gydamserol ar yr un pryd, ond caiff llosgi pennau HTTP yr ateb ei oedi tan iddo bob rhyngwyneb ysgrifennu pennau orffen yn llawn; caiff ffrâmiau alw arferol sy'n gorffen gyntaf eu cadw mewn bwffor cof, a phan fo'r rhyngwyneb ysgrifennu pennau olaf yn gorffen neu'n gadael yn gynnar, caiff y pennau ateb eu cryfhau a'u hanfon yn syth, yna caiff y bwffor ei waddo a chaiff llifo uniongyrchf ei adfer.

### Lwybrau, canolwarei a chychwyn

Mae lwybrau'n defnyddio cyllchain cyfuniadol cyffredinol, gan gefnogi cyfagosiad lwybrau HTTP arferol a lwybrau lluosrif grŵp; caiff pob lwybr a chanolwarei eu monomorphio a'u cyfuno yn ystod cyfansoddi, heb gost dosbarthiad dynamaidd. Caiff haenau eu parhau o fewn i allanol yn drefn cofrestru, ac mae haenau a gofrestrir yn ddiweddarach ar yr ochr allanol a'u clywed yn gyntaf.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grŵp cyhoeddus: gosod canolwarei Cookie nodiant dyfeisiau
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grŵp dilysu: gall gysylltu canolwarei annibynnol yn ôl angen cyn ymuno â'r lwybr pencair
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Lwybrau HTTP arferol
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Canolwarei allanol cyhoeddus
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Mae'n rhaid gweithredu credyd yn glir ar gyfer Cookie dyfais trwy-ddomen
        .with_credential(true)
        // Mae angen ganiatáu pen clawr ailgeisio cod dilysu yn glir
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

Nodd hio_srv::Server sydd yn darparu mewnosodion trydydd clir Server::on(core, addr) a Server::with_listener(listener); pan fo nodwedd h3 yn cael ei gychwynnau, gellir defnyddio with_alt_svc a serve_h3(app, h3_cfg) i gywasgaru HTTP/1.1, HTTP/2 a HTTP/3 ar yr un porth ar yr un pryd, gan rannu'r un set o lwybrau, canolwarei a pherchau stopio.

### Canolwarei a thoffer ceisiadau

Yn ôl [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) a [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), wedi'u gwanu'n ganolwarei a thudieithwyr lleol-linell. Darperir Cookie dyfais gan `hio_api_cookie`, canolwarei HTTP cyffredinol gan `hio_srv_mw`, a chredydion cod dilysu gan `hio_api_captcha`:

- CookieI: dim ond un Cookie `i` sy'n cael ei ddefnyddio, gyda gwerth o ddynwedd dyfais bedwardeg a deuddeg beit a dyddiad cyhoeddi pedair noder sefydlog; pan fydd hi'n absennol neu'n anilic, mae beitau arhap yn cael eu cynhyrchu a'u hamicodi mewn base64url a'u hysbrydoli, gyda nodweddion HttpOnly, Secure, Path=/, Partitioned, a pheryod dilysrwydd o bedwar cant diwrnod fel uchafswm.
- Adnewyddu awtomatig: pan fo'r dyddiad cyhoeddi'n eithin y cyfnod adnewyddu osod o tua deuddeg diwrnod, neu pan fydd m'r dyddiad yn y dyfodol, ailhanfon yr un `i` ac diweddaru'r dyddiad cyhoeddi; nid yw ceisiadau o fewn y cyfnod yn ysgrifennu pen ateb. Mae gwrthlywod ymyl yn cymryd y 22 noder cyntaf fel allwedd llwybr gyson.
- Strategaeth enw-ymaith: ar ddyleu, defnyddir `CookieDomain::AUTOTLD` i dynnu label prif-dal ymynol o Host y ceisiad (gellir addasu nifer y labeli drwy `with_tld_level`), ac mae `CookieDomain::fixed` hefyd yn cael ei gefnogi i bennu enw-ymaith sefydlog neu `CookieDomain::HOST_ONLY` i weithredu ar y Host presennol yn unig.
- RealIp: ar ddyleu, nid yw peniau ceisiad gwrthlywod yn cael eu hysgwr, ar galw `.trusted()` yna datrys cyfeiriad gwirioneddol y cleiddiant yn drefn flaenoriaeth `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For`, a gwrthdroi at gyfeiriad yr eithin cysyllt pan na chaiff eu hawg neu pan na fydd ymgeisiau wedi'u hysgwr.
- CaptchaToken: darllen credyddyn cod dilysu base64url mewn pen clawr ailgeisio `c` ac ynjectio i'r cyd-destun, er mwyn gwerthuso'r rhyngwyneb.
- Cors: ceir cefnogaeth o `CorsOrigin::Any`, `CorsOrigin::Echo` a `CorsOrigin::Fixed`, yn rhywymo a gwrthsefydli gwrth-argraff `OPTIONS` ac yn adael 204; ar ddyleu, dim ond `content-type` sy'n cael ei ganiatáu, ac mae pen clawr cod dilysu yn cael ei ychwanegu drwy `allow_header(hio_api_captcha::CAPTCHA_HEADER)`.
- BodyLimit: yn gwirio uchafswm hyd byth corff y ceisiad yn y cam canolwarei, ac yn dychwelyd 413 `Payload Too Large` pan fo'n eithin.
- TraceLog: pan fo nodwr cofnod `Info` cyfatebol yn cael ei gychwynnau, cofnodir dull, llwybr, cod sefyllfa, cyfeiriad yr eithin a amser mewn microweithredion ar gyfer pob ceisiad.

## Protocwl gwreiddiol a chodau sefyllfa

### Rhannu ffrâmiau ceisiadau ac atebion

Maeth y ceisiad wedi'i seilio fel `PUT`, a chorff y ceisiad yn un `CallLi` wedi'i amgodi mewn `icode`:

- id_li: rhestr drefn galw, heb ailadrodd drefn mewn yr un lluosrif
- func_li: rhestr rhifau enum ffwythiannau
- arg_li: rhestr beithiau icode wedi'u codio ar gyfer y paramedr mewnbwn cyfatebol

Mae'r ymateb yn dychwelyd HTTP 200, gan ddefnyddio fframio hyd penodol y tu mewn i lif DATA HTTP/1.1 Transfer-Encoding: chunked neu HTTP/2, HTTP/3; mae dadansoddi yn annibynnol ar ffiniau rhannu paciau'r haen drosglwyddo:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Y tu mewn i'r un batch, ysgrifennir call_id gwahanol yn ôl eu trefl gwblhau gwirioneddol; bydd rhyngwyneb llif y gweinydd yn anfon sawl ffram StreamItem yn olynol ar gyfer yr un call_id, ac yna anfon StreamEnd neu ffram gamgymeriad. Pan fo call_id yn 0, mae'n dynodi camgymeriadau ffram lefel batch megis methiant ddecodio'r batch cyfan, neu nifer neu faint wedi croesi'r terfyn.

### Diffiniadau codau statws

Mae'r haen isaf yn defnyddio u8 i gynrychioli statws galwad unigol, ac mae'r fframwaith yn cadw'r semantig canlynol:

- Ok: llwyddodd y galwad unigol, a'r llwyth yw beithiau icode y gwerth dychwelyd
- StreamItem: mae'n llifo un cofnod data, a'r llwyth yw beithiau icode math y cofnod
- StreamEnd: mae'r llifio wedi gorffen yn normal, ac mae'r llwyth yn wag
- Err: mae'r haen fusnes yn dychwelyd camgymeriad, a'r llwyth yw beithiau icode math y camgymeriad rhyngwyneb
- Captcha: mae angen prawf dynol, a'r llwyth yw data her cod cadarnhau dewisol
- NeedSignin: heb fewngofnodi neu mae'r sesyn fewngofnodi wedi dod i ben
- NoPermission: diffyg awdurdod
- RateLimit: mae'r cyfyngiad cyfradd wedi'i ysgogi
- MissFunc: nid yw rhif y ffwythiant yn bodoli neu mae wedi'i dynnu
- ArgsInvalid: methu ddecodio'r corff gofyniad, y paramedrau mewnbwn neu'r pen gofyniad cod cadarnhau
- BatchLimit: mae nifer y galwadau neu faint y llwyth mewn un batch wedi croesi'r terfyn uchaf
- Internal: camgymeriad mewnol heb ei ddisgwyl ar y gweinydd
- MiddlewareErr: mae'r canolwedd wedi gwrthod neu mae gweithredu wedi methu

### Mecanwaith ailgeisio cod cadarnhau

Pan fydd sawl is-alwad cydamserol yn ysgogi Captcha ar yr un pryd, nid yw'r blaen-dref yn uno'r ffenestri cod cadarnhau, ond yn ysgogi'n annibynnol ffwythiant cod cadarnhau asyncron a gofrestrwyd gan y defnyddiwr ar gyfer pob call_id; ar ôl cael y dystiolaeth, mae'n ail-anfon un cais PUT ar wahân, gan garchrau y dystiolaeth base64url yn uniongyrchol i'r gweinydd drwy'r pen cais HTTP c.

## Cynhyrchu cod a datblygiad cynyddol

### Sganio a pharamedrau gorchymyn

Mae'r offer llinell orchymyn yn dadansoddi paramedrau yn seiliedig ar clap_args, gan sganio'r modiwlau a'r ffwythiannau cyhoeddus yn y cyfeiriadur cod ffynhonnell penodol:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Paramedr safle: llwybr cyfeiriadur cod ffynhonnell API Rust (yn cynnwys mod.rs neu lib.rs)
- --rs: cyfeiriadur allbwn ar gyfer yr enefiadau Rust, y cysylltiadau llwybr a'r dosbarthwr a gynhyrchir
- --js: catalog allan ar gyfer codiad a dadgodiad blaen-orffedd, swyddogaethau rhyngwyneb a hyrwyddiadau mathau a gynhyrchir
- --runtime: llwybr i mewnforio rhedeg-amser blaen-orffedd yn y cod cynhyrchol, rhagosodiad ./_.js
- --icode-pkg: enw pecyn sylfaenol icode i'w mewnforio yn y cod cynhyrchol, rhagosodiad @i18n.site/icode
- --bigint-type: mapio enwau math a bennir at godio a dadgodi BigInt (u64n neu i64n), yn cefnogi gwahaniaethu crychau neu drosglwyddo ailadroddus

### Cynhyrchu rhestru cynyddol sefydlog a strwythurau param mewn

Bydd pob sgan yn darllen y ffeiliau cynhyrchol sydd eisoes yn bodoli yn gyntaf, yn alinio rhifau gwreiddiol yn ôl enw llawn swyddogaeth; bydd swyddogaethau newydd yn derbyn rhifau'n dilynol, bydd swyddogaethau a ddelwyd yn cadw lleoliadau rhifau mewn sylwadau byth heb eu hailddefnyddio, os yn adfer swyddogaeth yr un enw yn y dyfodoll bydd rhif gwreiddiol yn parhau i gael ei ddefnyddio, gan sicrhau cydgynhwysedd protocol rhwng gwersi yn ystod cyhoeddi llwybr ac ailgychwyn poeth:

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

Ar gyfer param mewn swyddogaethau gweithrediadol (dynghamddi param cysylltiad y ffrâm), trid eu processu'n awtomatig yn ôl y rheolau canlynol:

- Pan nad oes unrhyw barwm gweithrediadol, anfon cynhwyswr gwag yn uniongyrchol, heb gynhyrchu strwythur ychwanegol.
- Pan fo'r unig barwm gweithrediadol eisoes yn strwythur addasedig, aildefnyddio'r strwythur hwnnw yn uniongyrchol.
- Param mewn sgalar unigol, cynhwysydd neu rhestru, ac swyddogaethau aml-barwm, byddant yn awtomatig cynhyrchu strwythur param mewn cudd yn y ffeil gynhyrchol, gan gario troestrwythiad metadata icode ar y pen, gan ymgorffoni paramau dewisiadol ar y pen yn y dyfodoll heb drechu cydiwyddoldeb cleifient arhol.
- Os yw swyddogaeth weithrediadol yn derbyn param trwy &str neu &[u8], bydd y strwythur param mewn cynhyrchol yn cario param oes yn awtomatig ac yn bori dadgodiad o bwsffêr cais heb gopïo; bydd paramau Option cynullog ar y pen yn cael nodwedd rhagosodol icode yn cael ei atodi'n awtomatig.

### Olrhain a gwerthfawrogi cyrradadwyedd math

Mae'r sganwr yn dechrau o'r math gwreiddiol rhyngwyneb a ddangosir gan bob llwybr, yn olrhain i lawr trwy param mewn, gwerth dychwelyd, eitemau StreamTx ac gwallau gweithrediadol, gan olrhain strwythurau addasedig, rhestru a enwau math a gyfeirir ar draws modiwlau a gweithle:

- Dim ond mathau y gellir eu cyrraedd yn union gan y rhyngwyneb sy'n cael eu cynhyrchu; ni chyflaenir strwythurau data preifat mewnol at y blaen-orffedd.
- Strwythurau cyffredinol yn cael eu hymestyn trwy unffurfio yn ôl argymhyn rhyngwyneb; mae enwau math yn cael eu mapio trwydroi yn awtomatig.
- Cysonir nodweddion skip a gwerth rhagosodol cyson ar y meini; os yw'r gwerth rhagosodol yn cynnwys mynegiad cymhleth nad yw'n cael ei werthfawrogi ar y pen statig, bydd gwall yn cael ei godi ar y pryd sganio.
- Ar gyfer mathau cyfanrif sy'n gofyn am gywirdeb llawn 64-bit, mae --bigint-type yn cefnogi mapio enwau penodol at godio a dadgodi BigInt, gan atal colli cywirdeb llif amser ddeublyg yn y porwr.
- Os nad oes deriviad Encode neu Decode icode ar gyfer math addasedig cyrradadwy, caiff llwybr y ffeil ei nodi'n union a chodir gwall yn ystod y cam sganio.

### Strwythur cynhyrchion JS a thraddadau sylwadau trwythro

Gan ddefnyddio argraffiant statig [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), mae cod cynhyrchu blaen-orffedd yn cael ei wneud mewn Rust pur, heb ddefnydd gweithdy Node neu Bun rhedeg-amser:

- Strwythurau a thubwlau yn dal i ddefnyddio mynegiadau array safle compact, yn tynnu cyfunwyr gwreiddiol a aildefnyddir i _e.js a _d.js rhannol yn ystod cyfluniad, mae mathau argraffiant unlin yn cael eu haddasu eto a'u defnyddio'n awtomatig, gyda'r bacsio yn darparu trawi tree yn ôl anghenion.
- Cynhyrchu gwrthrych cysonion innedd mein strwythurau ynghyd, yn cefnogi dadleoliad array ac hefyd fyneddu at meini trwy enw trwy gonstant innedd heb gost gwrthrych amhriodol.
- Rhestrau heb gynhwys yn cynhyrchu gwrthrych cysonion cyfanrif enwir, rhestrau gyda chynhwys yn cynhyrchu cyfuniad tubwl canfyddadwy, mae rhestrau gwall gweithrediadol a strwythurau yn cael eu cysylltu'n awtomatig at ddatgyffwr gwall y galw cyfatebol.
- Mae pob ffeil rhyngwyneb yn mewnforio prymffwd cais sylfaenol o ./_.js, yn cysylltu rhif swyddogaeth, encoeder param mewn, datgyffwr param allan a datgyffwr gwall yn awtomatig.
- Cynhyrchu ffeil hyrwyddiad .d.ts lawn ynghyd, gan ddefnyddio tubwlau enwir TypeScript i gadw enwau meini, mathau cysonion innedd mein a diffiniant newidyn rhestru.
- Tynnu sylwadau dogfennu o gôd ffynhonnell Rust, yn troi'n awtomatig at swyddogaethau, paramau, strwythurau, meini a newidynnau rhestru yn y .js a .d.ts a gynhyrchir.

## Ergonomics blaen-orffedd

### Gosodiad rhedeg-amser

Mae rhedeg-amser blaen-orffedd ./_.js yn allforio State, StatusError a'r hwliau gosod ymddawys a ganlyn:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Gosod cyfeiriad sylfaenol rhyngwyneb neu flaen llwybr
setBase('/api')

// Dewisol: addasu terfyn batchio (rhagosodol hyd at 64 eitem a 256 KiB y batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Cofrestru gwaithgyrch pop-iad cod dilysydd asinc, pob trosglwyddiad yn unigol, heb eu cyfuno
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Cofrestru hwl ystadyn global, gallir defnyddio'r gwerth dychwelyd i ganslo'r tanysgrifiad
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Cefnogaeth gweithrediadol a chynhesu batchiau yn awtomatig

Mae swyddogaethau blaen-orffedd a gynhyrchir yn gyson â swyddogaethau asynronol arferol, mae rhedeg-amser yn cadw ciw cysylltu yn ôl llwybr, ac yn cefnogi trosglwyddo signal a chynnig drwy argymhyn dewisol terfynol:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Cefnogaethau ar yr un llwybr yn yr un gylch digwyddiadau yn cael eu cyfuno'n awtomatig i unig PUT trwy ddigwyddiad bach
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Gallir fyneddu at meini drwy ddiffoddio neu gonstant innedd strwythur, heb wrthrych amhriodol ychwanegol
const [uid, name] = user
console.log(uid, name, user[User.name])

// Gwallau gweithrediadol aml-ddeallus yn cael eu dadgodi ac eu hychwynnu'n awtomatig
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Gwall cyfrinair')
  }
}

// Rholi llif gweithredfa gweinydd yn dychwelyd AsyncIterable, yn cefnodi interuptiad gweithredol drwy AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Helô', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Rheolau batchio a chyflwyno uniongyrchol:

- Cefnogaethau unbarwm ar yr un llwybr yn mynd i'r ciw a chymeryd digwyddiad bach pan gaiff yr eitem gyntaf ei ychwanegu; pan fydd nifer eitemau'r ciw neu nifer byteiau cod wedi cyrraedd y terfyn, anfon ar unwaith.
- Cefnogaethau ailgeisio gyda phennyn cais dilysydd c, cynhwysion mawr sy'n rhoi tarian batch sengl dros, ac ymadroddion llif gweinydd yn oochir y ciw batchio'n awtomatig, gan gyflwyno cais PUT annibynnol, gan atal torri cais byr ar y batch un pan fo blaen-orffedd yn canslo cais llif.

## Cyscadur tystysgrif dinamic

Ar gyfer achosion TLS a QUIC aml-dolen, darparu contract llwytho tystysgrif a chyscadur heb glo un cwr:

- Adael storio ar wahân: hio_cert_trait::CertLoader ddim yn gofyn am ymwybod Send, gall y haen isaf dal pwl cysylltiad lleol thrên yn uniongyrchol; mae load yn derbyn SNI dewisol (pan nad oes SNI gall dychwelyd CertScope::Default), ac yn cefnogi amlededd Exact a Wildcard.
- Cyfuno cydasyn a chael: hio_cert::CertStore yn cael ei rannu drwy Rc un cwr, mae llwytho oer cydasyn yr un dolen yn cael eu cyfuno i un trosglwyddiad gwreiddiol gyda rheolaeth dros amser; yn cefnogi strategau eliw S3-FIFO a LRU, cyscadur canlyniadau gwan ac gwallau, a chlirio amgylchynol rhodol.
- Dileu diogel gwan: pan gaiff tystysgrif waned ei darganfod, pasio ExpiredCert sy'n cynnwys byseddu bys SHA-256 y tystysgrif dail i CertLoader::remove, gan atal dileu tystysgrif newydd yn anghywir mewn achos ail-adnabod cydasyn.
- Aildefnyddio cross-protocol: yr un CertStore drwy resolve_tcp a resolve_quic yn gwneud a chadw TCP a QUIC gosod gweinydd yn ôl rhestr ALPN wedi'i gosod yn wahanol, ac yn gweithredu rhyngwyneb SniResolve i gysylltu'n uniongyrchol â llais TLS.

## Cau gracyddus a ailgychwyn heb ddisgyrthiad

### Arwydd stopio a gwasgaru cysylltiadau

Mae'r gwasanaeth yn gwrando ar arwyddion torri a chau trwy hio_signal::ShutdownFlag (Server::with_shutdown_flag neu wyneb Server::with_ctrl_c):

- Ar ôl derbyn yr arwydd, atalir derbyn cysylltiadau newydd ar unwaith, ysgwydwyd cysylltiadau hir a oedd yn aros yn ddiweithred a'u cau; ar yr un pryd, anfonir ffrâm GOAWAY at gysylltiadau HTTP/2 a HTTP/3 gweithredol i hysbysu cleientiaid i symud.
- Aros i geisiadau sydd ar y ffordd a llifau gweithredol ddod i ben yn naturiol o fewn y ffenestr drain_timeout; ar ôl i'r amser orffen, adferir y cysylltiadau sy'n weddill yn drefnus a gadael y broses.

### Ailgychwyn poeth ar Linux gyda systemd

Ar gyfer pensaernïaeth cylch digwyddiadau annibynnol pob craidd ar Linux, mae hio_restart a hio_quic_dcid yn gweithio gyda'i gilydd i gyflawni ailgychwyn poeth heb golli paciau:

- Blannu traffig y gron a threigl TCP: mae pob craidd gweithio yn gwrando ar borthoedd trwy SO_REUSEPORT; ar Linux, mae KernelRouter yn creu map cydweithredol ac yn gosod BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); pan fydd yr esiampl newydd yn barod, newir y genhedlaeth active_gen i arwain cysylltiadau newydd at y broses newydd, yn cydweithio â net.ipv4.tcp_migrate_req i dreigl cysylltiadau cyd-fynd nad ydynt wedi eu derbyn eto.
- Routing QUIC ar sail DCID: mae gwasanaeth QUIC yn codio'r fersiwn rhif megic, rhif y genhedlaeth a rhif y craidd gweithio i fewn i'r nodiwr cysylltiad targed DcidRoute; yn ystod y ffenestr uwchraddio, mae'r rhaglen eBPF yn cyflwyno paciau cyd-fynd pen hir i'r genhedlaeth newydd, ac yn anfon y paciau data pen byr sy'n cynnwys yr hen genhedlaeth yn ôl i'r craidd cyfatebol yn y broses hen; mae'r broses hen yn cydweithio i anfon HTTP/3 GOAWAY i arwain cleientiaid i symud.
- Gwaith cydweithredol systemd: mae'r uned gwasanaeth yn defnyddio'r modd Type=notify, mae SdNotify yn hysbysu systemd o'r cyflyrau Ready, Reloading a Stopping, ac ar ôl trosglwyddo disgrifwyr ffeil y map BPF drwy soced parth Unix, mae'n hysbysu'r esiampl hen i gwagio.
- Yn ôlglipio ar gyfer peiriannau datblygu ac amgylcheddau cyfyngedig: ar macOS neu mewn amgylcheddau heb bŵer CAP_BPF / CAP_NET_ADMIN, mae'n disgyn yn awtomatig i drosglwyddo disgrifwyr ffeil gwrando drwy soced parth Unix SCM_RIGHTS (handoff_listener), ac yn gwblhau gwagio cysylltiadau gyda GOAWAY.
