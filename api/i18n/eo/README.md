# hio_api

Unuigita HTTP-(HTTP/1.1, HTTP/2, HTTP/3), dinamika atestila buferado kaj fluiga amasprilabora kadro, bazita sur la hio-fadena loka asinkrona funkciado kaj la [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) kolumna binara kodado-malkodado.

RPC-rogoj unuforme uzas PUT; enigoj, eligoj kaj komercaj eraroj ĉiuj estas koditaj per icode. Unu rogo subtenas plurajn samtempajn alvokojn kaj fluigan puŝadon de la servilo, kaj per pura konvencio sen makroj ĝi aŭtomate generas kreskajn enumeraciojn kaj alvokajn modulojn por la retumilo.

## Dezajnaj celoj

- Unuigita plurprotokola servilo: defaŭlte provizas HTTP/1.1; per funkcioj laŭbezone aktivigas TLS, HTTP/2 kaj la tute memevolvitajn QUIC kaj HTTP/3, kaj ekstere elmontras konsekventan abstraktaĵon de rutado kaj fluigaj respondoj.
- Fadena loka senŝlosila arkitekturo: plu uzas la modelon de hio, en kiu ĉiu kerno havas ekskluzivan eventociklon; la varma vojo ne enkondukas transkernajn ŝlosilojn, atomajn operaciojn nek dinamikan enpakadon por distribuo; la meztavola ĉeno estas monomorfizigita jam dum kompilado.
- Grupigita amasprilaborado kaj plurflua fluigo: subtenas montadon de sendependaj meztavoloj sur rutoj; samtempaj alvokoj sur la sama ruto estas pakitaj en unu PUT-sendon; la servilo plenumas ilin samtempe kaj, laŭ la ordo de kompletiĝo, reskribas ilin per eksplicita dividado en kadrojn; samtempe subtenas daŭran puŝadon de la servilo por unu alvoko.
- Barilo por skribo de kapoj: la kodgenerilo dum kompilado skanas, ĉu la interfaca subskribo enhavas SetCookie aŭ SetHeader, kaj generas RpcHandler::writes_head. La servilo prokrastas elsendon de la respondaj kapoj ĝis ĉiuj kapoj-skriboj finiĝas; kiam ĉio estas preta, ĝi kunigas la kapojn kaj rekomencas la fluigan elsendon.
- Senŝlosila dinamika atestila buferado por unu kerno: laŭ SNI ĝi laŭbezone ŝargas kaj kunigas samtempajn rogojn, subtenas komunan uzadon de ĝeneraligitaj atestiloj kaj eksvalidiĝajn revokojn; la sama buferada ekzemplero aparte eldonas TCP- kaj QUIC-servilajn agordojn laŭ ALPN.
- Kodgenerado per pura konvencio sen makroj: per Rusta sintaksa analizo ĝi skanas konvenciajn direktoriojn kaj publikajn asinkronajn funkciojn, kreske prizorgas funkcian enumeracion kaj distribuilon, kies numeroj neniam reuziĝas, kaj laŭ [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generas JS-modulojn kun laŭbezona arboretranĉado kaj kompletajn tipdeklarojn.
- Neŝata aŭtomata kunigo en amasoj kaj riprovoj pri kontrolkodoj: dum funkciado en la retumilo, mikrotaskoj laŭ ruto aŭtomate kunigas rogojn en amasojn; fluigaj alvokoj ĉe la servilo estas sendataj sendepende kaj subtenas nuligon. Kiam aperas statokodo pri kontrolkodo, la pop-upo ne estas kunigata; ĉiu alvoko estas sendata denove sendepende, kaj la identigiloj estas resendataj per la rogo-kapoj.
- Seninterrupta restartigo kaj eleganta haltigo: integras ShutdownFlag por signalita haltigo kaj malplenigo; por Linux ĝi provizas varman restartigan proceduron sen perdo de paketoj kun systemd, kovrante TCP-migradon kaj QUIC-kernan rutadon bazitan sur DCID-kodado.

## Divido de moduloj

La direktorio api konservas nur la supran RPC-kompleton:

- api/core (hio_api_core): la kerno por fluiga amasprilaborado bazita sur icode; difinas eksplicitan dividadon de respondoj en kadrojn, la statokodojn State, la petkontekston Ctx kaj legadon de atributoj, buferadon por eltiroj en la sama amaso, la barilon por skribo de kapoj RpcHandler::writes_head kaj StreamTx.
- api/cookie (hio_api_cookie): meztavolo por aparatojaj kuketoj kaj eltirilo por DeviceId; unu i Cookie portas fikslongan identigilon kaj daton de eldonado.
- api/captcha (hio_api_captcha): eltirilo por identigiloj de riprovoj pri kontrolkodoj; malkodas la senplenigan base64url en la c-kapo.
- api/gen (hio_api_gen / hio-api-gen): komandlinia ilo por Rusta sintaksa skanado kaj kodgenerado; per clap_args ĝi parsas parametrojn kaj produktas kreskajn stabilajn Func-enumeraciojn, servilan distribuilon, frontajn kodadajn-malkodadajn modulojn kaj tipdeklarojn.
- api/js: la retumila funkciado _.js, kiu provizas mikrotaskan vicon por aŭtomata kunigo en amasoj, analizadon de fluigaj kadroj, sendependajn riprovojn pri kontrolkodoj kaj hokojn por statokodoj.

## Ergonomio de la malantaŭa parto

### Interfaca difino per pura konvencio sen makroj

Laŭ la direktoria konvencio de [hpc](https://github.com/i18n-site/hpc), publikaj submoduloj en la radika direktorio estas skanataj kaj respondas al grupaj rutoj; publikaj asinkronaj funkcioj en submoduloj estas rekte elmontrataj kiel interfacoj, sen bezono marki procedurajn makrojn sur komercaj funkcioj.

Ekzemple, la direktoriaj mapoj estas jenaj:

- pub mod pub_api en api/mod.rs estas elmontrata kiel la rutmodulo gen::pub_api
- pub async fn signin en api/auth.rs estas elmontrata kiel interfaco en tiu grupo

Parametroj estas aŭtomate distingataj laŭ tipo dum la fazo de sintaksa analizo:

- Kadraj primitivoj kaj teniloj, inkluzive de &Ctx, SetCookie, SetHeader kaj StreamTx, ne eniras la liston de frontaj parametroj.
- Eltiriloj estas unuforme deklarataj per Ext, ekzemple Ext(user): Ext<AuthUser>; komercaj tipoj estas skribataj per sia plena vojo, ekzemple Ext<hio_srv_mw::Ip> aŭ Ext<hio_api_cookie::DeviceId>, kaj estas aŭtomate eltiritaj de la servila konteksto.
- Ĉiuj aliaj parametroj estas mapataj al eniraj parametroj de fronta alvoko laŭ la deklara ordo; la tutaĵo estas transsendata per icode-kodado.

Ekzemplo de skribo de komerca funkcio:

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

// Unuopa alvoko: kiam ne necesas propra erartipo, omitu la duan ĝeneralan parametron
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Propriaj eltiriloj kaj forte tipigitaj komercaj eraroj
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

// Interfaco por skribo de respondaj kapoj: se la subskribo enhavas SetCookie aŭ SetHeader, marku writes_head kiel true en la generita kodo
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnu statokodon pri kontrolkodo kun opca ŝarĝo challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Komercaj eraroj estas aŭtomate konvertataj per ? en forte tipigitajn erarkadrojn
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Fluiga puŝado de la servilo: daŭre sendu elementojn per StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kiam la kliento interrompas la konekton, send returnas eraron; tuj foriru kaj liberigu la suprajn taskojn
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Eltiriloj kaj buferado en la sama amaso

Samtempaj alvokoj en la sama amaso dividas la petkontekston Ctx. Post kiam propria eltirilo efektivigas Extract, ĝi estas buferata laŭ TypeId en la fadena loka konteksto dum la sama amaso, por eviti, ke pluraj samtempaj subalvokoj plurfoje serĉu la ensalutan staton aŭ la datumbazon.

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
      // Rekte interrompu la nunan subalvokon per kadra statokodo
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barilo por skribo de kapoj kaj samtempa plenumado

Respondaj kapoj de HTTP devas esti elsenditaj antaŭ la unua kadro de la responda korpo; alie la servilo ne plu povas elsendi Set-Cookie.

La kodgenerilo generas RpcHandler::writes_head(&self, func_id: u32) -> bool laŭ la subskribo de la komerca funkcio. La servilo ŝanĝas la elsendan reĝimon laŭ tio, ĉu la amaso enhavas alvokon por skribo de kapo:

- Se ordinara amaso ne enhavas interfacon por skribo de kapo, la ekstera meztavolo tuj post skribo de la kapoj elsendas la HTTP-respondajn kapojn; la subalvokoj estas plenumataj samtempe kaj reskribas kadrojn laŭ la ordo de kompletiĝo.
- Kiam la lotejo enhavas skribkapajn interfacon, ĉiuj subvokoj estas samtempe konkerencitaj, sed la elsendo de la HTTP-respondkapon estas prokrastita ĝis ĉiuj skribkapaj interfacon finiĝos; la frue finiĝintaj ordinaraj vokaj kadroj estas provizore konservitaj en memoria bufero. Kiam la lasta skribkap-interfaco finiĝas aŭ antaŭtempe haltas, la respondkapon estas kunigitaj kaj tuj senditaj; poste la bufero estas malplenigita kaj la rekta fluiga eligo estas reakivigita.

### Rutado, meztavoloj kaj startigo

La rutado uzas ĉenitan ĝeneralan kunmetadon kaj subtenas la kunekziston de ordinaraj HTTP-rutadoj kaj grupaj loteaj rutadoj; ĉiuj rutadoj kaj meztavoloj estas unufoje kunmetitaj dum kompilado, sen kosto de dinamika distribuado. La tavoloj estas envolvitaj de interne al ekstere laŭ la registradoordo; pli poste registritaj tavoloj troviĝas ekstere kaj ricevas petojn unue.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Publika grupo: montu la meztavolon por aparatoidentiga Kuketo
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Aŭtentiga grupo: oni povas laŭbezone monti sendependan meztavolon antaŭ ol kunigi ĝin kun la ĉefa rutado
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Ordinara HTTP-rutado
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Publika ekstera meztavolo
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Por aparatoj transdomajne necesas eksplicite aktivigi kredencojn
        .with_credential(true)
        // Por la kaptaĉa repeta kapo necesas eksplicite permesi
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

La suba hio_srv::Server provizas eksplicitajn enirejojn por funkciigo: Server::on(core, addr) kaj Server::with_listener(listener); kiam la h3-funkcio estas aktivigita, per with_alt_svc kaj serve_h3(app, h3_cfg) oni povas samtempe servi HTTP/1.1, HTTP/2 kaj HTTP/3 sur la sama haveno, kunigante la saman rutadon, meztavolojn kaj haltigan flagon.

### Meztavoloj kaj petiloj

Referencante [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) kaj [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), oni eltiris fadenlokalajn meztavolojn kaj eltirilojn. La aparato-Kuketo estas provizata de `hio_api_cookie`, la ĝeneralaj HTTP-meztavoloj de `hio_srv_mw`, kaj la kaptaĉaj kredencoj de `hio_api_captcha`:

- CookieI: uzas nur unu i-Kuketon, kies valoro estas dek ses baitoj da aparatoidentigilo plus kvarbajta fikslonga eldonodato; se ĝi mankas aŭ estas nevalida, estas generataj hazardaj baitoj, koditaj per base64url kaj senditaj; la atributoj estas HttpOnly, Secure, Path=/ kaj Partitioned, kun maksimuma valideco de kvarcent tagoj.
- Aŭtomata renovigo: se la eldonodato superas la defaŭltan renovigan intervalon de proksimume dek du tagoj, aŭ situas en la estonteco, la sama i estas resendita kaj la eldonodato estas ĝisdatigita; petoj ene de la intervalo ne ricevas respondkapon. Randa prokurilo prenas la unuajn 22 signojn kiel stabilan rutadŝlosilon.
- Politiko pri domajnoj: defaŭlte uzas CookieDomain::AUTO_TLD por eltiri la finan domajnan etikedon laŭ la Host de la peto (la nombron de etikedoj oni povas ĝustigi per with_tld_level); ĝi ankaŭ subtenas CookieDomain::fixed por fiksa domajno aŭ CookieDomain::HOST_ONLY por agi nur sur la nuna Host.
- RealIp: defaŭlte ne fidas la prokurilajn petkapon; post kiam oni alvokas .trusted(), ĝi analizas la veran adreson de la kliento laŭ la prioritato CF-Connecting-IP, X-Real-IP kaj X-Forwarded-For; se neniu trafas aŭ la fidado ne estas aktivigita, ĝi revenas al la adreso de la kontraŭa fino de la konekto.
- CaptchaToken: legas la base64url-kaptaĉan kredencon en la repeta petkapo c kaj injektas ĝin en la kuntekston por ke la interfaco povu ĝin kontroli.
- Cors: subtenas CorsOrigin::Any, CorsOrigin::Echo kaj CorsOrigin::Fixed, kaj aŭtomate kaptas OPTIONS-antagajn petojn per 204; defaŭlte ĝi permesas nur content-type, kaj la kaptaĉan kapon oni aldonas per allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: kontrolas la maksimuman bajtolongon de la petkorpo en la meztavola etapo; se ĝi estas superata, ĝi resendas 413 Payload Too Large.
- TraceLog: kiam la koncerna celo de Informaj tagoj estas aktivigita, ĝi registras la metodon, vojon, statuskodon, kontraŭan adreson kaj mikrosekundan daŭron de ĉiu peto.

## Liniprotokolo kaj statuskodoj

### Divido de petoj kaj respondoj en kadrojn

La petmetodo estas fiksita al PUT, kaj la petkorpo estas unu sola CallLi kodita per icode:

- id_li: listo de voksekvencoj; en la sama lotejo la sekvencoj ne ripetiĝas
- func_li: listo de funkcienumaj numeroj
- arg_li: listo de baitoj koditaj per icode por la respondaj eniraj parametroj

La respondo resendas HTTP 200; en la DATA-fluo de HTTP/1.1 Transfer-Encoding: chunked aŭ HTTP/2 kaj HTTP/3, ĝi uzas eksplicitajn longokadrojn, kies analizo estas sendependa de la divido de paketoj en la transporta tavolo:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

En la sama lotejo, malsamaj call_id estas reskribitaj laŭ sia reala finoordo; por fluaj interfaĉoj de la servilo, pluraj StreamItem-kadroj estas senditaj sinsekve por la sama call_id, kaj fine estas sendita StreamEnd aŭ erarkadro. Kiam call_id estas 0, tio indikas lotejan kadran eraron, ekzemple malsukceso de la tuta loteja malkodado aŭ superado de la kvanto- aŭ volumena limo.

### Difinoj de statuskodoj

La suba tavolo uzas u8 por reprezenti la staton de unuopa voko; la kadro rezervas la jenajn semantiko:

- Ok: unuvalora voko sukcesis; la ŝarĝo estas la icode-baitoj de la revena valoro
- StreamItem: fluiga puŝo de unu datumero; la ŝarĝo estas la icode-baitoj de la ero-tipo
- StreamEnd: normala fino de fluiga puŝo; la ŝarĝo estas malplena
- Err: la komerca tavolo resendis eraron; la ŝarĝo estas la icode-baitoj de la interfaĉa erartipo
- Captcha: necesas homa-komputila kontrolo; la ŝarĝo estas opciaj kaptaĉaj defidodatumoj
- NeedSignin: la uzanto ne ensalutis aŭ la ensalutstato malvalidiĝis
- NoPermission: nesufiĉaj rajtoj
- RateLimit: limigo de rapideco estis aktivigita
- MissFunc: la funkcio-numero ne ekzistas aŭ estis malaktivigita
- ArgsInvalid: malsukceso de malkodado de la petkorpo, eniraj parametroj aŭ kaptaĉa petkapo
- BatchLimit: la kvanto de vokoj aŭ la volumeno de la ŝarĝo en unu lotejo superas la limon
- Internal: neatendita interna eraro de la servilo
- MiddlewareErr: meztavolo rifuzis aŭ malsukcesis plenumiĝi

### Mekanism de kaptaĉa ripetado

Kiam pluraj samtempaj subvokoj samtempe aktivigas Captcha, la antaŭa flanko ne kunigas la kaptaĉajn fenestrojn, sed laŭ ĉiu call_id sendepende aktivigas la asinkronan kaptaĉan funkcion registritan de la uzanto. Post akiro de la kredenco, ĝi resendas unu PUT-peton kaj per la HTTP-petkapo c portas la base64url-kredencon rekte al la servilo.

## Generado de kodo kaj iama evoluo

### Skanado kaj komandliniaj parametroj

La komandlinia ilo analizas parametrojn per clap_args kaj skanas la publikajn modulojn kaj funkciojn en la specifita fontkoda direktorio:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicia parametro: vojo al la direktorio de la Rusta API-fontkodo (enhavanta mod.rs aŭ lib.rs)
- --rs: eliga direktorio por la generitaj Rustaj enumoj, rutadaj ligiloj kaj distribuiloj
- --js：La eliga dosierujo por la generitaj front-endaj kodado/malkodado funkcioj, interfacaĵaj funkcioj kaj tipo-deklaroj
- --runtime：La vojo por importi la front-endan rultempon en la generita kodo; defaŭlte ./_.js
- --icode-pkg：La nomo de la baza rultempa paketo icode importata en la generita kodo; defaŭlte @i18n.site/icode
- --bigint-type：Mapu la specifitajn tipajn aliaĵojn al BigInt-kodado/malkodado (u64n aŭ i64n); oni povas apartigi ilin per komoj aŭ plurfoje transdoni la opcion

### Generado de stabile kreskaj enumeracioj kaj enirparametraj strukturoj

Ĉiu skanado unue legas la jam ekzistantajn generitajn dosierojn kaj alĝustigas la originalajn numerojn laŭ la plenaj funkcio-nomoj; al novaj funkcioj sinsekve asigniĝas numeroj, dum forigitaj funkcioj restas kiel komentoj kun rezervitaj numeroj, kiuj neniam estos reakuzitaj. Se samnoma funkcio estu reakivigita poste, ĝi plu uzos sian originalan numeron, tiel garantiantan interkonsentecon inter antaŭaj kaj postaj versioj dum grada lanĉo kaj varma restartigo:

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

Por enirparametroj de komercaj funkcioj krom la kadraj parametroj, oni aŭtomate traktas ilin laŭ la jenaj reguloj:

- Kiam estas nulo komercaj parametroj, oni rekte sendas malplenan ŝarĝon sen krei plian strukturon.
- Kiam la sola komerca parametro jam estas memstare difinita strukturo, oni rekte reakuzas tiun strukturon.
- Por unuopa skalaro, ujo aŭ enumeracia enirparametro, kaj ankaŭ por funkcioj kun pluraj parametroj, oni aŭtomate kunmetas kaŝitan enirparametran strukturon en la generita dosiero, tiel ke ĝi portu la postmetaĵan indikon de icode. Tio faciligos aldoni opcionajn parametrojn ĉe la fino sen rompi la kongruecon kun malnovaj klientoj.
- Se komerca funkcio ricevas parametrojn per &str aŭ &[u8], la generita enirparametra strukturo aŭtomate portas vivociklajn parametrojn kaj malkodas per senkopia prunto el la petbufero; sinsekvaj Option-parametroj ĉe la fino aŭtomate ricevas la defaŭltajn valor-markojn de icode.

### Sekvado kaj kontrolado de la atingebleco de tipoj

La skanilo ekiras de la radaj tipoj de la interfacaĵoj elmontritaj de ĉiu vojo kaj sekvas la enirparametrojn, revenvalorojn, enirojn de StreamTx kaj komercajn erarojn por sube spuri memstare difinitajn strukturojn, enumeraciojn kaj tipajn aliaĵojn referencitajn trans moduloj kaj laborspacoj:

- Oni generas nur la tipojn efektive atingeblajn per la interfacaĵoj; internaj privataj datumstrukturoj ne estos elmontritaj al la frontendo.
- Generikaj strukturoj estas disvolvotaj al unuopaj specoj laŭ la realaj parametroj de la interfacaĵo; tipaj aliaĵoj estas aŭtomate malkaŝitaj per mapado.
- Oni sinkronigas la atributojn skip kaj default por konstantaj valoroj sur kampoj; se defaŭlta valoro enhavas kompleksan esprimon neeblan taksi statike, oni raportas eraron dum la skanado.
- Por entjeraj tipoj bezonantaj kompletan sesdek-ciferan precizecon, oni povas per --bigint-type mapi specifitajn aliaĵojn al BigInt-kodado/malkodado, tiel evitante precizezperdon pro duoble precizaj floskomaj valoroj en retumiloj.
- Se atingebla memstare difinita tipo ne havas la derivitajn metodojn Encode aŭ Decode de icode, la skanilo rekte lokalizas la dosieran vojon kaj raportas eraron.

### Strukturo de la JS-produktoj kaj transdono de komentoj

La frontenda kodgenerado estas plenumita per pura Rust, laŭ la stilo de statika kompilado de [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), sen dependeco de la gastiganta Node- aŭ Bun-rultempo:

- Strukturoj kaj tupletoj restas esprimataj per kompaktaj poziciaj vektoroj; dum kompilado, ripetataj originaj kombinatoroj estas eltiritaj al la kundividitaj _e.js kaj _d.js, dum tipoj kun la sama subskribo estas aŭtomate reexportitaj por reakuzo, kun la pakilo arboŝokante laŭbezone.
- Por strukturoj oni samtempe generas konstantajn objektojn de kampaj indeksoj, kiuj subtenas kaj vektoran malkonstruadon kaj aliron al kampoj per nomo per indeksoj, sen kroma objekta envolvo.
- Enumeracioj sen ŝarĝo generas nomitajn entjerajn konstantajn objektojn; enumeracioj kun ŝarĝo generas distingebajn tupletojn. Enumeracioj kaj strukturoj de komercaj eraroj estas aŭtomate ligitaj al la respondaj erarmalkodiloj de la koncernaj alvokoj.
- Ĉiu interfacaĵa dosiero importas la bazajn alvokajn primitivojn el ./_.js kaj aŭtomate ligas la funkcian numeron, enirparametran kodilon, elirparametran malkodilon kaj erarmalkodilon.
- Oni samtempe produktas kompletan deklar-dosieron .d.ts, uzante nomitajn tupletojn de TypeScript por konservi ĉiujn kampnomojn, konstantajn tipojn de kampaj indeksoj kaj difinojn de enumeraciaj variantoj.
- La dokumentaj komentoj el la Rust-fontkodo estas eltiritaj kaj aŭtomate transdonitaj al la generitaj funkcioj, parametroj, strukturoj, kampoj kaj enumeraciaj variantoj en .js kaj .d.ts.

## Frontenda ergonomieco

### Rultempaj agordoj

La frontenda rultempo ./_.js eksportas State, StatusError kaj la jenajn agordajn hokojn:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Agordu la bazan adreson de la interfacaĵo aŭ la vojan antaŭprefikson
setBase('/api')

// Opcie: ĝustigu la supran limon de grupigo (defaŭlte maksimume sesdek kvar eniroj kaj ducent kvindek ses KiB por unu grupo)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registru la logikon por asinkrona pop-up de kontrolkodo; ĉiu aktivigo estas aparte alvokata kaj ne kunigas aliajn.
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registru la globalan hokon por statokodoj; la revenvaloro povas esti uzata por nuligi abonon.
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Komercaj alvokoj kaj aŭtomata grupigo

La generitaj frontendaj funkcioj estas identaj al ordinaraj asinkronaj funkcioj. La rultempo tenas atendovicojn por elsendo laŭ vojo kaj permesas transdoni signal kaj headers per la lasta opcia parametro:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Alvokoj al la sama vojo en la sama event-ciklo estas aŭtomate kunigitaj en unu PUT per mikrotaskoj.
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Kampojn oni povas aliri per malkonstruado aŭ per konstantaj indeksoj de strukturoj, sen kroma objekta envolvo.
const [uid, name] = user
console.log(uid, name, user[User.name])

// Fort tipe kontrolitaj komercaj eraroj estas aŭtomate malkoditaj kaj poste ĵetitaj.
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Malĝusta pasvorto')
  }
}

// La fluiga puŝado de la servilo revenas kiel AsyncIterable kaj subtenas aktivajn interrompojn per AbortSignal.
const ac = new AbortController()
for await (const chunk of complete('Saluton', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Reguloj pri grupigo kaj rekta sendado:

- Unu-parametraj alvokoj al la sama vojo estas enmetataj en la atendovicon, kaj mikrotasko estas planata tuj kiam la unua eniro aldoniĝas por unueca malplenigo; kiam la nombro de eniroj aŭ la koditaj baitoj atingas la limon, la grupo estas tuj sendata antaŭtempe.
- Retprovaj alvokoj portantaj la petkapon c por kontrolkodo, tro grandaj ŝarĝoj superantaj la baitan limon de unu grupo, kaj servilaj fluaj alvokoj aŭtomate preteriras la grupigan atendovicon kaj sendepende lanĉas PUT-petojn, por eviti, ke la frontenda nuligo de flua peto erare interrompu mallongajn alvokojn en la sama grupo.

## Dinamika atŝablono de atestiloj

Por scenaroj kun pluraj domajnoj, TLS kaj QUIC, oni disponigas kontrakton por ŝargado de atestiloj kaj unukeran senŝlosilan atŝablonon:

- Sendependa adaptiĝo de konservado: hio_cert_trait::CertLoader ne postulas la limigon Send; la suba tavolo povas rekte teni tempon-lokalan konektpilon. load ricevas opcionan SNI (kiam SNI mankas, ĝi povas returni CertScope::Default) kaj subtenas la gamojn Exact kaj Wildcard.
- Kuntempa kunigo kaj forigo: hio_cert::CertStore estas kundividata per unukera Rc. Kuntempaj malvarmaj ŝargoj por la sama domajno estas kunigitaj en unu fontalvokon kaj regataj de tempolimo; oni subtenas la forigajn strategiojn S3-FIFO kaj LRU, negativan atŝablonon por malplenaj rezultoj kaj eraroj, kaj periodan malpurigon en la fono.
- Sekura forigo post eksvalidiĝo: kiam oni detektas eksvalidiĝintan atestilon, oni transdonas al CertLoader::remove objekton ExpiredCert enhavantan la fingrospuron SHA-256 de la folia atestilo, por eviti eraran forigon de nova atestilo dum kuntempa renovigo.
- Reakuzo trans protokoloj: la sama CertStore generas kaj atŝablonas TCP- kaj QUIC-serverajn agordojn per resolve_tcp kaj resolve_quic laŭ la konfigureblaj ALPN-listoj, kaj efektivigas la interfacon SniResolve por rekta konekto al TLS-manosako.

## Eleganta fermado kaj restartigo sen interrompoj

### Haltosignalo kaj malplenigo de konektoj

La servilo per hio_signal::ShutdownFlag (Server::with_shutdown_flag aŭ la fasado Server::with_ctrl_c) aŭskultas interrompajn kaj ĉesigajn signalojn:

- Post signalo-ricevo, tuj ĉesi akcepti novajn konektojn, weki kaj fermi inaktivajn longdaŭrajn konektojn; samtempe sendi GOAWAY-kadrojn al aktivaj HTTP/2- kaj HTTP/3-konektoj por sciigi la klientojn pri migrado.
- Atendi, ke envojaj petoj kaj aktivaj fluoj nature finiĝu ene de la drain_timeout-fenestro; post la tempolimo, ordigite revoki la restantajn konektojn kaj eliri el la procezo.

### Varma restartigo sub Linux kun systemd

Por la arkitekturo de Linux kun sendependa eventa buĉo por ĉiu kerno, hio_restart kaj hio_quic_dcid kune realigas varman restartigon sen paketo-perdo:

- Kerna disdono kaj TCP-migrado: ĉiu labora kerno aŭskultas la haven per SO_REUSEPORT; sub Linux, KernelRouter kreas komunan mapotabelon kaj alŝutas BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); post kiam la nova instanco pretas, ŝanĝi la active_gen-generacion por ke novaj konektoj eniru la novan procezon, kaj kunhelpi per net.ipv4.tcp_migrate_req por migradi manĝokonektojn, kiuj ankoraŭ ne estis prenitaj per accept.
- QUIC-rutado bazita sur DCID: la QUIC-servilo enkodas la magic-numeran version, la generacian numeron kaj la kornumeron en la celan konektidentigilon DcidRoute; dum la ĝisdatiga fenestro, la eBPF-programo liveras longkapajn manĝopaketojn al la nova generacio, kaj liveras mallongkapajn datumpaketojn portantajn la malnovan generacion reen al la koncerna kerno de la malnova procezo; la malnova procezo kunhelpas per elsendo de HTTP/3 GOAWAY por gvidi la klienton al migrado.
- Kunlabora proceduro kun systemd: la servounuo uzas la reĝimon Type=notify, kaj per SdNotify raportas al systemd la statojn Ready, Reloading kaj Stopping; ĝi ankaŭ transdonas la dosierajn deskriptorojn de la BPF-mapotabelo per Unix-domajna soketo, kaj poste informas la malnovan instancon malplenigi ĝin.
- Retropenco por disvolviloj kaj limigitaj medioj: sub macOS aŭ en medioj sen la rajtoj CAP_BPF / CAP_NET_ADMIN, aŭtomate retropeni al transdono de la aŭskultaj dosieraj deskriptoroj per Unix-domajna soketo kaj SCM_RIGHTS (handoff_listener), kaj kun GOAWAY kompletigi la malplenigon de konektoj.
