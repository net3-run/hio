# hio_api

’n Geïntegreerde HTTP- (HTTP/1.1, HTTP/2 en HTTP/3), dinamiese sertifikaatkas- en gestroomde batchverwerkingsraamwerk, gebaseer op die hio-draadlokale asynchrone uitvoeringstyd en die [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) kolomgebaseerde binêre kodeer-/dekodeermetode.

RPC-versoeke gebruik almal PUT; invoer, uitvoer en sakefoute word almal met icode gekodeer. ’n Enkele versoek ondersteun veelvoudige gelyktydige oproepe en gestroomde stoot vanaf die bediener, en inkrementele enumerasies en kliëntekant-oproeppakkette word outomaties gegenereer deur suiwer konvensie-gebaseerde skandering sonder makros.

## Ontwerpdoelwitte

- Geïntegreerde multi-protokolbediener: HTTP/1.1 word standaard beskikbaar gestel; TLS, HTTP/2 en die volledig selfontwikkelde QUIC en HTTP/3 word na gelang van behoeftes ingeskakel; ’n konsekwente abstraksie vir roetes en gestroomde antwoorde word na buite blootgestel.
- Draadlokale nulslotargitektuur: Die hio-model met ’n afsonderlike gebeurtenislus per kern word voortgesit; die warm pad gebruik geen kers-oorskrydende slotte, atomaire operasies of dinamiese distribusie-inpakking nie, en die middelwareketting word tydens kompilering monomorfiseer.
- Groepsbatchverwerking en veelvoudige strome: Afsonderlike middelware kan aan roetes gekoppel word. Gelyktydige oproepe op dieselfde roete word in een PUT-versoek saamgevoeg; die bediener voer hulle gelyktydig uit en skryf hulle volgens voltooiingsvolgorde terug deur middel van eksplisiete raamgestroomde uitset, terwyl dit ook deurlopende stoot vanaf die bediener vir ’n enkele oproep ondersteun.
- Skryfkopbarrièremeganisme: Die kodegenerator skandeer tydens kompilering of die koppelvlakhandtekening SetCookie of SetHeader bevat en genereer RpcHandler::writes_head. Die bediener stel die uitskryf van antwoordkoppe uit totdat alle skryfkopaanroepe voltooi is; daarna word die koppe saamgestuur en gestroomde uitvoer hervat.
- Eenkern-nulslot dinamiese sertifikaatkas: Sertifikaate word na SNI op versoek gelaai en gelyktydige versoeke word saamgevoeg; wildkaartdeling en vervalterugroepe word ondersteun. Dieselfde kasinstansie lewer onderskeidelik TCP- en QUIC-bedienerkonfigurasies volgens ALPN.
- Suiwer konvensie-gebaseerde kodegenerering sonder makros: Rust-sintaksis word gebruik om die konvensie-gemerkte gids en openbare asynchrone funksies te ontleed. ’n Inkrementele funksie-enumerasie en distributeur, waarvan die nommers nooit hergebruik word nie, word onderhou; volgens [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) word JS-pakkette met boom-afkap na gelang van behoeftes en volledige tipeverklarings gegenereer.
- Naatlose outomatiese batchversameling en kaptcha-herproef: Die kliënt se uitvoeringstyd voer mikro-take volgens roete uit en versamel hulle outomaties in pakkette; gestroomde bedieneraanroepe word afsonderlik gestuur en kan gekanselleer word. Wanneer ’n kaptcha-statuskode geaktiveer word, word die opspringkassies nie saamgevoeg nie; elke oproep word afsonderlik herproef en die bewysstukke word deur die versoekkop terugbesorg.
- Onderbrekingsvrye herbegin en elegante afsluiting: Die ShutdownFlag word ingebou om die afsluiting te sinchroniseer en alle buffers leeg te maak. Vir Linux word ’n nul-pakketverliesende warmherbeginproses saam met systemd beskikbaar gestel, wat TCP-migrasie en QUIC-kernroete op grond van DCID-kodering dek.

## Modulêre indeling

Die api-gids bevat slegs die hoërvlak-RPC-pakket:

- api/core (hio_api_core): Die gestroomde batchverwerkingskern gebaseer op icode; dit definieer eksplisiete antwoordraamverdeling, State-statuskodes, Ctx-versoekkontekste en eienskapproep, ’n kas vir die onttrekking binne dieselfde batch, RpcHandler::writes_head-skryfkopbarrières en StreamTx.
- api/cookie (hio_api_cookie): Middelware vir toestelkoekies en ’n DeviceId-onttrekker; ’n enkele i Cookie dra ’n vaste-lengte-identifiseerder en die uitreikingsdatum.
- api/captcha (hio_api_captcha): ’n Onttrekker vir kaptcha-herproefbewyse wat die opvulvrye base64url in die c-kop ontleed.
- api/gen (hio_api_gen / hio-api-gen): ’n Opdraglynhulpmiddel vir Rust-sintaksisskandering en kodegenerering. Dit ontleed parameters met clap_args en lewer inkrementele, stabiele Func-enumerasies, ’n bedienerdistributeur, kliëntekant-kodeer-/dekodeerpakkette en tipeverklarings.
- api/js: Die kliëntekant-uitvoeringstyd _.js, wat ’n mikro-takque vir outomatiese batchversameling, gestroomde raamontleding, onafhanklike kaptcha-herproef en statuskode-haakies verskaf.

## Agterkant-ergonomie

### Suiwer konvensie-gebaseerde koppelvlakdefinisie sonder makros

Volg die gidskonvensie van [hpc](https://github.com/i18n-site/hpc): openbare submodules in die rooikatalogus word gescande en stem ooreen met roetegroepe; openbare asynchrone funksies binne die submodules word direk as koppelvlakke blootgestel, sonder dat prosedurele makros op die sakefunksies aangebring hoef te word.

Die gidsmappings is byvoorbeeld soos volg:

- pub mod pub_api in api/mod.rs word as die roetepakkie gen::pub_api blootgestel.
- pub async fn signin in api/auth.rs word as ’n koppelvlak binne daardie groep blootgestel.

Parameters word tydens sintaktiese ontleding outomaties volgens tipe onderskei:

- Raamwerkprimitiewe en handvatsels, insluitend &Ctx, SetCookie, SetHeader en StreamTx, verskyn nie in die kliëntekant-parameterlys nie.
- Onttrekkers word almal met Ext verklaar, byvoorbeeld Ext(user): Ext<AuthUser>; sake-tipes word met hul volledige paadjie geskryf, soos Ext<hio_srv_mw::Ip> en Ext<hio_api_cookie::DeviceId>, en word outomaties uit die bedienerkonteks onttrek.
- Alle ander parameters word volgens hul verklaarde volgorde na kliëntekant-oproepinvoerparameters gemap en altesaam met icode oorgedra.

Voorbeeld van die skryf van ’n sakefunksie:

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

// Eenaargument-oproep: die tweede generiese parameter kan weggelaat word wanneer geen pasgemaakte fouttipe nodig is nie
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Pasgemaakte onttrekker en sterkgetipeerde sakefoute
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

// Antwoordkopkoppelvlak: indien die handtekening SetCookie of SetHeader bevat, word writes_head in die gegenereerde kode as true gemerk
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Gee ’n kaptcha-statuskode terug, met ’n opsionele challenge-lading
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Sakefoute word outomaties met ? na sterkgetipeerde foutrame omgeskakel
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Gestroomde stoot vanaf die bediener: stuur items deurlopend met StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Wanneer die kliënt die verbinding verbreek, gee send ’n fout terug; verlaat onmiddellik en vry die opstroomtaak
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Onttrekkers en batch-kas

Gelyktydige oproepe binne dieselfde batch deel dieselfde versoekkonteks Ctx. Nadat ’n pasgemaakte onttrekker Extract geïmplementeer het, word dit volgens TypeId in die draadlokale konteks binne dieselfde batch gekas, sodat verskeie gelyktydige subaanroepe nie die aanmeldingstoestand of databasis herhaaldelik hoef na te slaan nie.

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
      // Beëindig die huidige subaanroep direk met ’n raamwerkstatuskode
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Skryfkopbarrières en gelyktydige uitvoering

HTTP-antwoordkoppe moet vóór die eerste antwoordliggaamraam uitgestuur word; anders kan die bediener nie meer Set-Cookie stuur nie.

Die kodegenerator genereer RpcHandler::writes_head(&self, func_id: u32) -> bool volgens die sakefunksie se handtekening. Die bediener skakel uitvoermodusse na gelang daarvan of die batch skryfkopaanroepe bevat:

- Wanneer ’n gewone batch geen skryfkopkoppelvlakke bevat nie, skryf die buitenste middelware die HTTP-antwoordkoppe onmiddellik uit nadat dit klaar is, waarna subaanroepe gelyktydig uitgevoer en hul rame volgens voltooiingsvolgorde teruggeskryf word.
- Wanneer 'n batch skryfkop-interfaces bevat, word alle subaanroepe steeds gelyktydig en koncurrent gestart, maar die HTTP-antwoordkoppe word opgehou totdat al die skryfkop-interfaces voltooi is; gewone aanroeprame wat vroeër voltooi word, word tydelik in 'n geheuebuffer gestoor. Wanneer die laaste skryfkop-interface voltooi word of voortydig afbreek, word die antwoordkoppe saamgevoeg en onmiddellik gestuur, waarna die buffer uitgevee en regstreekse stroomuitvoer hervat word.

### Roetes, middelware en opstart

Die roetes word met 'n ketting van generiese komponente saamgestel en ondersteun die gelyktydige bestaan van gewone HTTP-roetes en gegroepeerde batch-roetes; alle roetes en middelware word tydens kompilasie as enkelpatronieë gekombineer, sonder die oorhead van dinamiese verspreiding. Lae word volgens registrasievolgorde van binne na buite omhul; lae wat later geregistreer word, lê buitentoe en ontvang versoeke eerste.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Openbare groep: koppel die toestelidentifiseerder se koekiemiddelware
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Ouerkenningsgroep: kan na behoefte onafhanklike middelware koppel voordat dit by die hoofroete ingesluit word
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Gewone HTTP-roete
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Algemene buitenste middelware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Toestelkoekies oor domeine heen vereis dat geloofwaardigheidsinligting uitdruklik aangeskakel word
        .with_credential(true)
        // Die herprobeerkop vir die verificasiekode moet uitdruklik toegelaat word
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

Die onderliggende hio_srv::Server bied eksplisiete drywerinstappunte Server::on(core, addr) en Server::with_listener(listener); wanneer die h3-funksie ingeskakel word, kan with_alt_svc en serve_h3(app, h3_cfg) HTTP/1.1, HTTP/2 en HTTP/3 gelyktydig op dieselfde poort bedien, terwyl dieselfde roetes, middelware en afsluitingsvlag gedeel word.

### Middelware en versoekhulpmiddels

Verwys na [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) en [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), wat tot draadlokale middelware en onttrekkers verfyn is. Toestelkoekies word deur `hio_api_cookie` verskaf, algemene HTTP-middelware deur `hio_srv_mw`, en verificasiekode-geloofwaardigheidsinligting deur `hio_api_captcha`:

- CookieI: gebruik slegs een i-koekie, waarvan die waarde uit 'n sestien-byte-toestelidentifiseerder en 'n vaste vierkarakter-uitreikingsdatum bestaan; indien dit ontbreek of ongeldig is, word ewekansige bytes gegenereer, as base64url gekodeer en gestuur. Die eienskappe is HttpOnly, Secure, Path=/ en Partitioned, met 'n geldigheidsduur van die maksimum vierhonderd dae.
- Outomatiese verlenging: indien die uitreikingsdatum die verstekverlengingsinterval van ongeveer twaalf dae oorskry, of in die toekoms val, word dieselfde i weer gestuur en die uitreikingsdatum bygewerk; versoeke binne die interval skryf geen antwoordkoppe nie. Randproksies gebruik die eerste 22 karakters as 'n stabiele roetesleutel.
- Domeinbeleid: gebruik verstek CookieDomain::AUTO_TLD om die laaste hoofdomeinetiket uit die versoek se Host te onttrek (die aantal etikette kan met with_tld_level aangepas word). Dit ondersteun ook CookieDomain::fixed vir 'n vaste domein, of CookieDomain::HOST_ONLY om slegs op die huidige Host toe te pas.
- RealIp: vertrou verstek nie versoekkoppe van proksies nie. Nadat .trusted() aangeroep is, word die kliënt se werklike adres in die volgorde CF-Connecting-IP, X-Real-IP en X-Forwarded-For ontleed. Indien geen ooreenstemming gemaak word nie of vertroue nie ingeskakel is nie, word die teenpuntadres van die verbinding as terugval gebruik.
- CaptchaToken: lees die base64url-verifikasiekode-geloofwaardigheidsinligting in die herprobeerversoekkop c en spuit dit in die konteks, sodat die interface dit kan verifieer.
- Cors: ondersteun CorsOrigin::Any, CorsOrigin::Echo en CorsOrigin::Fixed, en onderskep outomaties OPTIONS-voorafgaande versoeke met 'n 204-antwoord; standaard word slegs content-type toegelaat, en die verificasiekodekop word met allow_header(hio_api_captcha::CAPTCHA_HEADER) bygevoeg.
- BodyLimit: verifieer tydens die middelwarefase die maksimum aantal grepe in die versoekliggaam; indien dit oorskry word, word 413 Payload Too Large teruggegee.
- TraceLog: wanneer die ooreenstemmende Info-logdoel ingeskakel is, word elke versoek se metode, pad, statuskode, teenpuntadres en verwerkingstyd in mikrosekondes aangeteken.

## Lynprotokol en statuskodes

### Versoek- en antwoordrame

Die versoekmetode is vasgestel op PUT, en die versoekliggaam bevat 'n enkele icode-gekodeerde CallLi:

- id_li: 'n lys van aanroepevolgordes; binne dieselfde batch is geen volgordes dubbels nie
- func_li: 'n lys van funksie-enumerasienommers
- arg_li: 'n lys van icode-gekodeerde bytes vir die ooreenstemmende invoerparameters

Die antwoord gee HTTP 200 terug. Binne HTTP/1.1 se Transfer-Encoding: chunked of die DATA-strome van HTTP/2 en HTTP/3 word eksplisiete lengte-gebaseerde rame gebruik; die ontleding is onafhanklik van die transporlaag se pakketgrense:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Binne dieselfde batch word verskillende call_id's volgens hul werklike voltooiingsvolgorde teruggestuur; 'n gestroomde serverinterface sal verskeie StreamItem-rame agtereenvolgens vir dieselfde call_id stuur, gevolg deur StreamEnd of 'n foutraam. Wanneer call_id 0 is, dui dit op 'n batchvlak-raamfout, soos dat die hele batch misluk het of dat die aantal of grootte die limiet oorskry het.

### Definisie van statuskodes

Die onderliggende laag gebruik u8 om die status van 'n enkele aanroep voor te stel. Die raamwerk behou die volgende betekenisse:

- Ok: die eenwaardige aanroep het suksesvol voltooi; die lading bevat die icode-bytes van die terugwaarde
- StreamItem: stoot 'n enkele data-item; die lading bevat die icode-bytes van die itemtipe
- StreamEnd: die gestroomde stoot het normaal afgehandel; die lading is leeg
- Err: die besigheidslaag het 'n fout teruggegee; die lading bevat die icode-bytes van die interfacefouttipe
- Captcha: mensmasjien-verifikasie is nodig; die lading bevat opsionele verificasiekode-uitdagingsdata
- NeedSignin: die gebruiker het nie aangemeld nie, of die aanmeldingstydperk het verval
- NoPermission: onvoldoende permissies
- RateLimit: snelheidsbeperking is geaktiveer
- MissFunc: die funksienummer bestaan nie of is uit diens gestel
- ArgsInvalid: die versoekliggaam, invoerparameters of verificasiekodeversoekkop kon nie ontleed word nie
- BatchLimit: die aantal aanroepe of die ladinggrootte van 'n enkele batch oorskry die limiet
- Internal: 'n onverwagte interne fout op die server
- MiddlewareErr: die middelware het die versoek geweier of die uitvoering het misluk

### Mekanisme vir herprobeer van verificasiekodes

Wanneer verskeie koncurrente subaanroepe gelyktydig Captcha aktiveer, voeg die voorkant nie die verificasiekode-popups saam nie. In plaas daarvan word die gebruiker se aangegewe asynchrone verificasiekodefunksie onafhanklik vir elke call_id geaktiveer. Nadat die geloofwaardigheidsinligting verkry is, word 'n aparte PUT-versoek gestuur, met die base64url-geloofwaardigheidsinligting in die HTTP-versoekkop c direk na die server.

## Kodegenerering en inkrementele ontwikkeling

### Skandering en opdragparameter

Die opdragreëlhulpmiddel ontleed parameters met clap_args en skandeer die openbare modules en funksies in die gespesifiseerde bronkodegids:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Posisiesparameter: die pad na die Rust-API-bronkodegids (wat mod.rs of lib.rs bevat)
- --rs: die uitvoergids vir die gegenereerde Rust-enumerasies, roetebindings en verspreider
- --js：Die uitvoerkatalogus vir die gegenereerde front-end-kodering/decodering, interfeisfunksies en tipeverklarings
- --runtime：Die pad waarmee die front-end-tydloper in die gegenereerde kode ingevoer word; die verstek is ./_.js
- --icode-pkg：Die naam van die icode-grondtydloperpakket wat in die gegenereerde kode ingevoer word; die verstek is @i18n.site/icode
- --bigint-type：Matriese die aangeduide tipe-aliasse na BigInt-kodering/decodering (u64n of i64n); komma-geskeide of herhaalde oordragte word ondersteun

### Generering van inkrementeel stabiele enumerasies en invoerparameterstrukture

Elke skandering lees eers die reeds bestaande gegenereerde lêers en belyn die oorspronklike nommers volgens die volle funksienaam; nuwe funksies kry voortgaande nommers, terwyl verwyderde funksies se nommers deur kommentaar behou word en nooit weer gebruik word nie. Indien dieselfde funksienaam later herstel word, word die oorspronklike nommer voortgesit om protokolversoenbaarheid tussen voorafgaande en opvolgende weergawes tydens grysvrystellings en warmherstarts te verseker:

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

Vir invoerparameters van sakefunksies, met uitsondering van raamwerkparameters, word die volgende reëls outomaties toegepas:

- Wanneer daar geen sakeparameters is nie, word ’n leë lading direk gestuur sonder om ’n bykomende struktuur te genereer.
- Wanneer die enigste sakeparameter reeds ’n pasgemaakte struktuur is, word daardie struktuur direk hergebruik.
- Individuele skalêre invoerparameters, houers of enumerasies, asook funksies met verskeie parameters, veroorsaak almal dat ’n verborge invoerparameterstruktuur outomaties in die gegenereerde lêer saamgestel word. Hierdie struktuur dra icode-meta-data-aantekeninge, wat dit later moontlik maak om opsionele parameters aan die einde toe te voeg sonder om versoenbaarheid met ou kliënte te versteur.
- Indien ’n sakefunksie parameters as &str of &[u8] ontvang, dra die gegenereerde invoerparameterstruktuur outomaties lewensiklusparameters en ontleed dit deur die versoekbuffer se nul-kopieerlening te gebruik; aaneenlopende Option-parameters aan die einde word outomaties van icode-se verstekwaardemarke voorsien.

### Opsporing en validering van tipe-erbaarheid

Die skanner begin by die worteltipes van die interfeise wat deur elke roete bekendgestel word, en volg invoerparameters, terugwaardes, StreamTx-inskrywings en sakefoute af om pasgemaakte strukture, enumerasies en tipe-aliasse op te spoor wat oor modules en werkruimtes heen verwys word:

- Slegs tipes wat werklik deur die interfeis bereikbaar is, word gegenereer; interne private datastrukture word nie aan die front-end blootgestel nie.
- Generiese strukture word volgens die werklike interfeisargumente gestatiseer en uitgebrei; type-aliasse word outomaties deur die matriese heen onthul.
- Die skip- en konstante-default-eienskappe op velds word gesinkroniseer; indien ’n verstekwaarde komplekse uitdrukkings bevat wat nie staties bereken kan word nie, word ’n fout tydens die skanderingsfase gegenereer.
- Vir heelgetaltipes wat volle 64-bis-naukeurigheid vereis, kan --bigint-type gebruik word om aangeduide aliasse na BigInt-kodering/decodering te matrieseer, sodat presisieverlies weens dubbelakkuraat-vlootpunte in blaaie vermy word.
- Indien ’n bereikbare pasgemaakte tipe nie icode se Encode- of Decode-afgeleides het nie, word die lêerpad tydens die skanderingsfase direk geïdentifiseer en ’n fout gegenereer.

### JS-uitvoerstruktuur en kommentaar-oorplanting

Volgens die statiese kompilasiestyl van [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) word front-end-kode deur suiwer Rust gegenereer, sonder afhanklikhede van die gasheer se Node- of Bun-tydloper:

- Strukture en tuple word steeds as kompakte posisiegebaseerde arrays voorgestel; hergebruikte inheemse kombineerders word tydens kompilering na die gedeelde _e.js en _d.js onttrek, terwyl tipes met dieselfde handtekening outomaties heruitgevoer en hergebruik word, saam met die pakkemaker se behoeftige boom-afkap.
- Vir strukture word konstante-veldindeksobjekte gelyktydig gegenereer; dit ondersteun sowel array-ontkonstruksie as toegang tot velds volgens naam deur indekskonstantes, sonder enige bykomende objekverpakkingskoste.
- Enumerasies sonder lading word as benoemde heelgetalkonstante-objekte gegenereer; enumerasies met lading word as herkenbare tuple-unies gegenereer, terwyl sakefoutenumerasies en -strukture outomaties aan die ooreenstemmende foutdecoderaar van die oproep gekoppel word.
- Elke interfeislêer voer die grondliggende oproeprimitiewe vanaf ./_.js in en koppel outomaties die funksienommer, invoerparameterkodeerder, uitvoerparameterdecoderaar en foutdecoderaar.
- Volledige .d.ts-verklaringslêers word gelyktydig gegenereer, met behulp van TypeScript se benoemde tuple-tipes om alle veldname, veldindekskonstantetipes en enumerasievariantverklarings te behou.
- Dokumentasiëkommentaar uit die Rust-bronkode word onttrek en outomaties na die teenwoordige funksies, parameters, strukture, velds en enumerasievariantes in die gegenereerde .js- en .d.ts-lêers oorgeplant.

## Ergonomie vir die front-end

### Tydloperkonfigurasie

Die front-end-tydloper ./_.js voer State, StatusError en die volgende omgewingskonfigurasie-hake uit:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Stel die basisadres van die interfeis of roeteprefiks in
setBase('/api')

// Opsioneel: Pas die maksimumgrootte van bundels aan (verstek: hoogstens 64 inskrywings en 256 KiB per bundel)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registreer die logika vir asynchrone kaptiema-pop-ups; elke ontsteeking veroorsaak ’n afsonderlike oproep sonder om dit met ander te kombineer
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registreer ’n globale statuskodehaak; die terugwaarde kan gebruik word om intekeninge te kanselleer
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Sake-oproepe en outomatiese bundeling

Die gegenereerde front-end-funksies stem ooreen met gewone asynchrone funksies; die tydloper handhaaf ’n wagry vir uitgestuurde versoeke volgens roete en ondersteun die oordrag van signal en headers deur die laaste opsionele parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Oroepe wat binne dieselfde gebeurtenislus na dieselfde roete gestuur word, word outomaties deur mikro-take tot een PUT-versoek gekombineer
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Velds kan deur ontkonstruksie of met behulp van konstante struktuurindekse toegespreek word, sonder enige bykomende objekverpakking
const [uid, name] = user
console.log(uid, name, user[User.name])

// Sterkgetipeerde sakefoute word outomaties ontleed en daarna gegenereer
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Wagwoord fout')
  }
}

// Stroomafstootings vanaf die bediener lewer ’n AsyncIterable en ondersteun die aktiewe onderbryking deur AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hallo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Reëls vir bundeling en regstreekse versendings:

- Eenparige oproepe na dieselfde roete word in die wagry geplaas en, wanneer die eerste inskrywing bygevoeg word, word ’n mikro-take ingeskeduleer om hulle saam uit te stuur; wanneer die aantal inskrywings in die wagry of die gekodeerde byte-aantal die maksimum bereik, word die inhoud onmiddellik vroeër gestuur.
- Herprobeer-oproepe wat die kaptiema-versoekkop c dra, buitensporig groot ladings wat die byte-drempel van ’n bundel oorskry, en stroomoproepe vanaf die bediener omseil outomaties die bundelingswagry en stuur afsonderlike PUT-versoeke, om te voorkom dat die kansellering van ’n stroomversoek by die front-end per ongeluk kort oproepe in dieselfde bundel onderbreek.

## Dinamiese sertifikaatkas

Vir TLS- en QUIC-senario’s met verskeie domeine word ’n sertifikaatlaaikontrak en ’n enkelspoor-sleutellose kas beskikbaar gestel:

- Ontkoppelde bergingsaanpassing: hio_cert_trait::CertLoader vereis nie Send nie en kan onderlangs direk draadlokale verbindingspoole besit; load aanvaar ’n opsionele SNI (sonder SNI kan dit CertScope::Default teruggee) en ondersteun Exact- en Wildcard-omvange.
- Gelyktydige kombineer en uitskakeling: hio_cert::CertStore word deur ’n enkelspoor-Rc gedeel; gelyktydig inkomende koue laaie van dieselfde domein word tot een bronopvrag gekombineer en onderhewig aan tydperkbeperking; S3-FIFO- en LRU-uitskakelingsstrategieë, negatiewe kas vir leë resultate en foute, asook tydsgebaseerde agtergrondskoonmaak word ondersteun.
- Veilige verwydering van vervalde sertifikaate: Wanneer ’n sertifikaat verval word, word ’n ExpiredCert wat die SHA-256-vingerafdruk van die bladsertifikaat bevat aan CertLoader::remove oorgedra, om te voorkom dat nuwe sertifikaate per ongeluk tydens gelyktydige hernuwing verwyder word.
- Oorskrydende protokolverwending: Dieselfde CertStore genereer en kas onderskeidelik TCP- en QUIC-bedienerkonfigurasies volgens die gekonfigureerde ALPN-lyste deur resolve_tcp en resolve_quic, en implementeer die SniResolve-koppelvlak vir direkte koppeling aan TLS-onderhandeling.

## Elegante afsluiting en herstart sonder onderbrekings

### Afsluitingsignaal en leegmaak van verbindings

Die bediener luister met behulp van hio_signal::ShutdownFlag (Server::with_shutdown_flag of die fasade Server::with_ctrl_c) na onderbrekings- en beëindigingseine:

- Na ontvangs van ’n sein stop die bediener onmiddellik die aanvaarding van nuwe verbindings, wek hy ledige langdurige verbindings en sluit hulle; terselfdertyd stuur hy GOAWAY-rame na aktiewe HTTP/2- en HTTP/3-verbindings om kliënte in kennis te stel dat hulle moet migreer.
- Die bediener wag vir versoeke wat aan die gang is en aktiewe strome om binne die drain_timeout-venster natuurlik te voltooi; ná die tydperk word die oorblywende verbindings ordelik opgeruim en die proses beëindig.

### Linux-warmherlaai en samewerking met systemd

Vir Linux se argitektuur met ’n afsonderlike gebeurtenislus per kern werk hio_restart en hio_quic_dcid saam om ’n warm herlaai sonder pakketverlies te bewerkstellig:

- Kernelverkeersverdeling en TCP-migrasie: elke werkkern luister met SO_REUSEPORT na die poort; in Linux skep KernelRouter ’n gedeelde toewysingstabel en heg BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) daaraan; sodra die nuwe instansie gereed is, word die active_gen-generasie omgeskakel sodat nuwe verbindings na die nuwe proses gaan, terwyl net.ipv4.tcp_migrate_req gebruik word om handdrukverbindings wat nog nie deur accept opgeneem is nie, te migreer.
- DCID-gebaseerde QUIC-roetering: die QUIC-bediener enkodeer die magiese-nommerweergawe, generasienommer en werkkernnommer in die bestemmingsverbindingsidentifiseerder DcidRoute; tydens die opgraderingsvenster lewer die eBPF-program handdrukpakkette met lang koppe aan die nuwe generasie en stuur datapakkette met kort koppe wat die ou generasie dra, terug na die ooreenstemmende kern van die ou proses, terwyl die ou proses HTTP/3 GOAWAY uitreik om kliënte te lei om te migreer.
- systemd-samewerkingsvloei: die dienseenheid gebruik die Type=notify-modus, en SdNotify rapporteer die Ready-, Reloading- en Stopping-statusse aan systemd; die lêerbeskrywer van die BPF-toewysingstabel word dan oor ’n Unix-domeinsokkel oorgedra voordat die ou instansie in kennis gestel word om te dreineer.
- Terugval vir ontwikkelingsmasjiene en beperkte omgewings: op macOS of in omgewings sonder CAP_BPF / CAP_NET_ADMIN-regte word daar outomaties teruggeval op die oordrag van die luisteraar-lêerbeskrywer via SCM_RIGHTS (handoff_listener) op ’n Unix-domeinsokkel, tesame met GOAWAY om verbindingdreinering te voltooi.
