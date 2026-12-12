# hio_api

Një kuadër i unifikuar HTTP (HTTP/1.1, HTTP/2, HTTP/3) me keshim dinamik certifikatesh dhe përpunim rrjedhës në grupe, i bazuar në runtime-in asinkron lokal për secilin thread të hio-së dhe kodimin/dekodimin binar kolonar me [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Kërkesat RPC përdorin të gjitha PUT; inputi, outputi dhe gabimet e biznesit kodohen me icode. Një kërkesë e vetme mbështet thirrje paralele të shumëfishta dhe shtysa rrjedhëse nga serveri, ndërsa skanimi zero-makro, i bazuar vetëm në konventa, gjeneron automatikisht enumerime shtesë dhe module thirrjeje për anën e shfletuesit.

## Objektivat e dizajnit

- Server i unifikuar për protokolle të shumta: në mënyrë të parazgjedhur ofron HTTP/1.1 dhe, sipas nevojës, aktivizon TLS, HTTP/2, si dhe QUIC dhe HTTP/3 të zhvilluara plotësisht brenda; ekspozon një abstraksion të njëjtë për rrugëtimin dhe përgjigjet rrjedhëse.
- Arkitekturë zero-bllokime, lokale për secilin thread: vazhdon modelin e hio-së me një loop eventesh ekskluziv për çdo bërthamë; rrugët e nxehta nuk përfshijnë bllokime ndërbërthamore, operacione atomike apo paketim dinamik shpërndarjeje, ndërsa zinxhiri i middleware-ve stabilizohet në një gjendje gjatë kompilimit.
- Përpunim në grupe dhe rrjedha të shumta: lejon bashkimin e middleware-ve të pavarura me rrugët; thirrjet paralele në të njëjtën rrugë paketohen në një PUT të vetëm, serveri i ekzekuton paralelisht dhe i kthen rrjedhshëm sipas rendit të përfundimit, duke përdorur kuadra të shpjegueshëm; mbështet gjithashtu shtysa të vazhdueshme nga serveri për një thirrje të vetme.
- Mekanizmi i barrierës së kokave të shkruara: gjatë kompilimit, gjeneratori i kodit skanon nëse nënshkrimi i ndërfaqes përmban SetCookie ose SetHeader dhe gjeneron RpcHandler::writes_head. Serveri i vonon kokat e përgjigjes derisa të përfundojnë të gjitha thirrjet që shkruajnë koka; pastaj i dërgon bashkë dhe vazhdon daljen rrjedhëse.
- Ruajtje dinamike e certifikatave në keshë, pa bllokime në një bërthamë: ngarkon dhe bashkon certifikatat sipas SNI-së për thirrjet paralele, mbështet ndarjen e certifikatave me shenja dalluese dhe kthimin me skadencë; e njëjta instancë keshë prodhon konfigurime serveri TCP dhe QUIC sipas ALPN-it.
- Gjenerim kodit zero-makro, bazuar vetëm në konventa: përdor analizimin sintaksor të Rust-it për të skanuar direktorët e konventuar dhe funksionet asinkrone të publikuara, mirëmban në mënyrë shtesë një enumerim funksionesh me numra që nuk ripërdoren kurrë dhe një shpërndarës; sipas [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), gjeneron module JS me heqje kodit sipas nevojës, si dhe deklarime të plota të tipave.
- Bashkim automatik pa ndërhyrje dhe ripërpjekje për kodin e verifikimit: në kohën e ekzekutimit në shfletues, microtask-et ekzekutohen sipas rrugës dhe i bashkojnë automatikisht thirrjet; thirrjet rrjedhëse në server dërgohen veçmas dhe mund të anulohen. Kur aktivizohet një kod statusi për kodin e verifikimit, dritarja pop-up nuk bashkohet; thirrjet ripërpjeken veçmas dhe kredencialet kthehen nëpërmjet kokave të kërkesës.
- Rindërtim pa ndërprerje dhe mbyllje e butë: integron ShutdownFlag për zbrazjen e radhës gjatë mbylljes; për Linux ofron një proces rindërtimi të nxehtë pa humbje paketash, në bashkëpunim me systemd, që mbulon migrimin TCP dhe rrugëtimin e bërthamës QUIC të bazuar në kodimin DCID.

## Ndarja e moduleve

Direktoria api mban vetëm paketën RPC të nivelit të lartë:

- api/core (hio_api_core): bërthama e përpunimit rrjedhës në grupe e bazuar në icode; përcakton kuadratimin e shpjegueshëm të përgjigjeve, kodet e gjendjes State, kontekstin e kërkesës Ctx dhe leximin e atributëve, keshën e nxjerrësve të të njëjtit grup, barrierën e kokave të shkruara RpcHandler::writes_head dhe StreamTx.
- api/cookie (hio_api_cookie): middleware për Cookie-t e pajisjes dhe nxjerrësi i DeviceId; një i Cookie mbart një identifikues me gjatësi të fiksuar dhe datën e lëshimit.
- api/captcha (hio_api_captcha): nxjerrësi i kredencialeve për ripërpjekjen e kodit të verifikimit; dekon kodin base64url pa mbushje nga koka c.
- api/gen (hio_api_gen / hio-api-gen): mjet rreshtor për skanimin sintaksor të Rust-it dhe gjenerimin e kodit; përdor clap_args për të analizuar parametrat dhe prodhon enumerimin Func të qëndrueshëm dhe shtesë, shpërndarësin e serverit, modulet e kodimit/dekodimit për frontend dhe deklarimet e tipave.
- api/js: runtime-i për shfletuesin, _.js, që ofron një radhë microtask-esh për bashkimin automatik, analizimin e kuadrove rrjedhëse, ripërpjekje të pavarura për kodin e verifikimit dhe kllapa për kodet e statusit.

## Ergonomia e backend-it

### Përkufizimi i ndërfaqeve zero-makro, bazuar vetëm në konventa

Referohuni konventës së direktorëve të [hpc](https://github.com/i18n-site/hpc): skanimi i nënmoduleve të publikuara në direktorinë rrënjë përcakton grupet përkatëse të rrugëve; funksionet asinkrone të publikuara brenda nënmoduleve ekspozohen drejtpërdrejt si ndërfaqe, pa nevojë të etiketohen funksionet e biznesit me makro procedurale.

Për shembull, pasqyrimi i direktorëve është si vijon:

- pub mod pub_api në api/mod.rs ekspozohet si moduli i rrugës gen::pub_api
- pub async fn signin në api/auth.rs ekspozohet si ndërfaqe e këtij grupi

Parametrat dallohen automatikisht sipas tipit gjatë analizimit sintaksor:

- Primitivet dhe dorezuesit e kuadrit, përfshirë &Ctx, SetCookie, SetHeader dhe StreamTx, nuk përfshihen në listën e parametrave të frontend-it.
- Nxjerrësit deklarohen të gjithë përmes Ext, për shembull Ext(user): Ext<AuthUser>; llojet e biznesit shkruhen me rrugë të plotë, si Ext<hio_srv_mw::Ip> ose Ext<hio_api_cookie::DeviceId>, dhe nxirren automatikisht nga konteksti i serverit.
- Të gjithë parametrat e tjerë pasqyrohen si inpute të thirrjes së frontend-it sipas rendit të deklarimit; i gjithë transmetimi bëhet me kodimin icode.

Shembull i shkrimit të një funksioni të biznesit:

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

// Thirrje unare: kur nuk nevojitet një lloj i personalizuar gabimi, lironi parametrin e dytë të përgjithshëm
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Nxjerrës i personalizuar dhe gabim i biznesit me tip të fortë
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

// Ndërfaqe për shkruar kokat e përgjigjes: nëse nënshkrimi përmban SetCookie ose SetHeader, shenjojeni si true në writes_head të kodit të gjeneruar
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Kthej kodin e statusit për kodin e verifikimit, me një ngarkesë opsionale challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Gabimet e biznesit shndërrohen automatikisht në kuadra gabimi me tip të fortë përmes ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Shtysa rrjedhëse nga serveri: dërgo vazhdimisht elemente përmes StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kur klienti ndërpret lidhjen, send kthen një gabim; dal menjëherë dhe çliro detyrën e sipërme
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Nxjerrësit dhe keshja e të njëjtit grup

Thirrjet paralele të të njëjtit grup ndajnë kontekstin e kërkesës Ctx. Pasi një nxjerrës i personalizuar implementon Extract, ai ruhet në keshën lokale të kontekstit sipas TypeId, duke shmangur kështu kontrollimin e përsëritur të gjendjes së hyrjes ose të databazës nga thirrjet nëntare paralele.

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
      // Ndërprit menjëherë thirrjen nëntare aktuale me një kod statusi të kuadrit
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barriera e kokave të shkruara dhe ekzekutimi paralel

Kokat e përgjigjes HTTP duhet të dërgohen përpara bllokut të parë të trupit të përgjigjes; përndryshe, serveri nuk mund të dërgojë më Set-Cookie.

Gjatë gjenerimit të kodit, bazuar në nënshkrimin e funksionit të biznesit, krijohet RpcHandler::writes_head(&self, func_id: u32) -> bool. Serveri ndryshon mënyrën e daljes sipas asaj nëse grupi përmban ose jo thirrje që shkruajnë koka:

- Kur një grup i zakonshëm nuk përmban ndërfaqe që shkruajnë koka, middleware-i i jashtëm i dërgon menjëherë kokat e përgjigjes HTTP pasi i shkruan ato; thirrjet nëntare ekzekutohen paralelisht dhe kuadratet kthehen sipas rendit të përfundimit.
- Kur partia përfshin ndërfaqe shkrimi kokash, të gjitha thirrjet nën-fillon njëkohësisht konkurente, por rrjedhja e kokave të përgjigjes HTTP mbahet në pritje derisa të gjitha ndërfaqet shkrimi kokash të përfundojnë; koadet e thirrjeve të zakonshme që përfundojnë më herët ruhen në bufer memorie, dhe kur ndërfaqja e fundme e shkrimit kokash përfundon ose tërhiqet parakohësisht, kokat e përgjigjes përbashkohen dhe dërgohen menjëherë, pastaj buferi zbrazet dhe dalja drejtpërdrejtë me rrjedhje rikthehet.

### Rrugëzimi, middleware-ja dhe ngritja

Rrugëzimi përdor montim gjenerik zinxhiror, duke mbështetur koekzistencën e rrugëve HTTP të zakonshme dhe rrugëve grupe me përpunim partesh; të gjitha rrugët dhe middleware-ja kombinohen monomorfisht në kohën e kompilimit, pa koste shpërndarjeje dinamike. Shtresat mbështillen nga brenda te jashtë sipas rendit të regjistrimit, dhe shtresa e regjistruar më vonë ndodhet më jashtë dhe merr kërkesat së pari.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grup publik: montimi i middleware-it të Cookie-s së identifikimit të pajisjes
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupi i autentifikimit: mund të montojë middleware të pavarur sipas nevojës para bashkimit me rrugën kryesore
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Rrugëzimi i zakonshëm HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware e jashtme e përbashkët
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie-ja e pajisjes për domenë të ndryshëm kërkon aktivizim të eksplicit të kredencialeve
        .with_credential(true)
        // Koka e ripërsëritjes së verifikimit kërkon lëvizje të eksplicit nëpër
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

Shtresa poshtë hio_srv::Server ofron hyrje të eksplicit me drejtues Server::on(core, addr) dhe Server::with_listener(listener); kur veçoria h3 është e aktivizuar, përmes with_alt_svc dhe serve_h3(app, h3_cfg) mund të shërbejë njëkohësisht HTTP/1.1, HTTP/2 dhe HTTP/3 në të njëjtën port, duke përdorur të njëjtat rrugë, middleware dhe sinjalet e ndalimit.

### Middleware dhe mjete kërkesash

Njehsorja nga [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) dhe [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) është përshtatur në middleware dhe ekstraktorë fizar-lokale. Cookie-ja e pajisjes ofrohet nga `hio_api_cookie`, middleware HTTP e përgjithshme ofrohet nga `hio_srv_mw`, kredencialet e verifikimit ofrohen nga `hio_api_captcha`:

- CookieI: Përdoret vetëm një Cookie i, vlera është identifikues pajisje 16 byte plus datë emetimi me gjatësi fikse 4 karaktere; kur mungon ose është e paligjshme, gjenerohen byte të rastuar dhe kodohen si base64url për dërgim, me veti HttpOnly, Secure, Path=/, Partitioned, vlefshmëri deri në katërshqind ditë.
- Rivendosje automatike: kur data e emetimit tejkalon intervalin e rivendosjes së parazgjedhur prej rreth dymbëdhjetë ditësh, ose ndodhet në të ardhmen, i njëjti i dërgohet përsëri me përditësim të datës së emetimit; kërkesat brenda intervalit nuk shkruajnë koka përgjigjeje. Agjenti kufitar merr 22 karakteret e para si çelës stabil rrugëzimi.
- Strategjia e domain-it: Parazgjedhur përdoret CookieDomain::AUTO_TLD që ekstragon etiketën kryesore të fundit të domain-it nga Host-i i kërkesës (numri i etiketave mund të rregullohet me with_tld_level), si edhe mbështetet CookieDomain::fixed për domain të fiksuar ose CookieDomain::HOST_ONLY që vepron vetëm për Host-in aktual.
- RealIp: Parazgjedhur nuk besohen kokat e kërkesave proxy, pas thirrjes së .trusted() adresa e vërtetë e klientit zgjidhet sipas rendit të parashkencës CF-Connecting-IP, X-Real-IP, X-Forwarded-For, kur nuk përshtatet ose besimi nuk është aktivizuar, rikthehet adresa e palës tjetër të lidhjes.
- CaptchaToken: Lexon kredencialet base64url të verifikimit nga koka e ripërsëritjes c dhe i injekton në kontekst, që ndërfaqja t'i përdorë për verifikim.
- Cors: Mbështet CorsOrigin::Any, CorsOrigin::Echo dhe CorsOrigin::Fixed, ndalon automatikisht parakalo OPTIONS dhe kthen 204; parazgjedhur lejohet vetëm content-type, koka e verifikimit shtohet me allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: Verifikon kufirin e gjatësisë në byte të trupit të kërkesës në fazën e middleware, kur tejkalojë kthen 413 Payload Too Large.
- TraceLog: Kur objektivi i logjes Info korrespondues është aktivizuar, regjistron metodën, shtezën, kodin e gjendjes, adresën e palës tjetër dhe kohën në mikrosekonda për secilën kërkesë.

## Protokolli i linjisë dhe kodet e gjendjes

### Koadimi i kërkesave dhe përgjigjeve

Metoda e kërkesës është e fiksuar si PUT, trupi i kërkesës është një CallLi i koduar me icode:

- id_li: Lista e numrave sekuencialë të thirrjeve, numrat në të njëjtën parti nuk përsëriten
- func_li: Lista e numrave të enumerimit të funksioneve
- arg_li: Lista e byte-ve të koduara me icode që korrespondojnë me argumentet hyrëse

Përgjigja kthen HTTP 200, brenda rrjedhës DATA të Transfer-Encoding: chunked të HTTP/1.1 ose të HTTP/2, HTTP/3 përdoret koadim me gjatësi të eksplicitë, analizimi është i pavarur nga kufijtë e ndarjes në paketa të shtresës së transferimit:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Në të njëjtën parti, call_id të ndryshme shkruhen mbrapsht sipas rendit të përfundimit të vërtetë; ndërfaqet me rrjedhje në server dërgojnë vazhdimisht koad të shumta StreamItem për të njëjtin call_id, pastaj dërgojnë StreamEnd ose koad gabimi. Kur call_id është 0, nënkupton gabim kornizor në nivel partesh si dështim i dekodimit të tërë partise, tejkaloje numri ose madhësia.

### Përkufizimet e kodeve të gjendjes

Shtresa poshtë përdor u8 për të përfaqësuar gjendjen e një thirjeje, korniza mbajet semantikën e mëposhtme:

- Ok: Thirrja unare u krye me sukses, ngarkesa është byte icode e vlerës kthyer
- StreamItem: Shtypje me rrjedhje e një të dhëneje, ngarkesa është byte icode e tipit të artikullit
- StreamEnd: Përfundim i zakonshëm i shtypjes me rrjedhje, ngarkesa bosh
- Err: Gabim kthyer nga shtresa e biznesit, ngarkesa është byte icode e tipit të gabimit të ndërfaqes
- Captcha: Kërkon verifikim njeri-makinë, ngarkesa është dhëna opsionale e sfidës së verifikimit
- NeedSignin: Në hapje ose sesija e hapjes së shflyer
- NoPermission: Të drejta të mospërshtatshme
- RateLimit: Aktivizuar kufizim shpejtësie
- MissFunc: Numri i funksionit nuk ekziston ose është hequr
- ArgsInvalid: Dekodimi i dështoi për trupin e kërkesës, argumentet hyrëse ose koken e kërkesës së verifikimit
- BatchLimit: Numri i thirrjeve ose madhësia e ngarkesës për një parti tejkalon kufirin
- Internal: Gabim i papritur i brendshëm i serverit
- MiddlewareErr: Middleware e refuzoi ose ekzekutimi dështoi

### Mekanizmi i ripërsëritjes së verifikimit

Kur shumë thirrje nën konkurente aktivizojnë Captcha njëkohësisht, ana e përparme nuk bashkon dritaren e verifikimit, por aktivizon veçmas funksionin asinkron të verifikimit të regjistruar nga përdoruesi për secilin call_id, pas marrjes së kredenciale ripërsërit një kërkesë PUT veçmas dhe i dërgon kredencialet base64url përmes kokës së kërkesës HTTP c direkt te serveri.

## Gjenerimi i kodit dhe evolucioni inkremental

### Skanimi dhe parametrat e komandës

Mjeti i komandës merr bazë në clap_args për analizimin e parametrave, skanon modulet dhe funksionet e hapura në direktorinë burimore të caktuar:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parametr vendndodhje: Shtezë e direktorisë burimore të API Rust (përfshin mod.rs ose lib.rs)
- --rs: Direktoria dalëse për enumerimet Rust të gjeneruara, lidhjet rrugëzimi dhe shpërndarësin
- --js: Direktori daljes për kodimin/dekodimin e frontend-it, funksionet e interfa sit dhe deklaratat e tipeve
- --runtime: Rruga e importimit të runtime-it të frontend-it në kodin e gjeneruar; vlera parazgjedhuse është ./_.js
- --icode-pkg: Emri i paketës bazë të runtime-it icode që importohet në kodin e gjeneruar; vlera parazgjedhuse është @i18n.site/icode
- --bigint-type: Mapon aliaset e tipeve të përcaktuara me kodimin/dekodimin BigInt (u64n ose i64n); lejohen vlera të ndara me presje ose kalime të përsëritura

### Gjenerimi i qëndrueshëm incremental i enumerimeve dhe strukturave të parametrave hyrës

Çdo skanim fillimisht lexon skedarët ekzistues të gjeneruar dhe i rreshton numrat origjinalë sipas emrit të plotë të funksionit; funksionet e reja marrin numra me rreshtim të vazhdueshëm, ndërsa funksionet e fshira mbahen me numra nëpërmjet komenteve dhe nuk ripërdoren kurrë; nëse një funksion me të njëjtin emër rikthehet më vonë, vazhdon të përdorë numrin e mëparshëm, duke garantuar përputhshmërinë e protokollit midis versioneve gjatë publikimit gradual dhe rindërrimeve të nxehta:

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

Për parametrat hyrës të funksioneve të biznesit, përveç atyre të framework-ut, zbatohen automatikisht rregullat e mëposhtme:

- Nëse nuk ka asnjë parametr biznesi, dërgohet drejtpërdrejt një ngarkesë bosh, pa gjeneruar strukturë shtesë.
- Nëse parametri i vetëm i biznesit është tashmë një strukturë e personalizuar, ajo strukturë ripërdoret drejtpërdrejt.
- Një parametr hyrës skalar, kontejner ose enumerim, si edhe funksionet me shumë parametra, sjellin automatikisht krijimin e një strukture të fshehur hyrëse në skedarin e gjeneruar, për të mbajtur shënimet e metadatave icode; kjo lejon shtimin e parametrave opsionalë në fund pa prishur përputhshmërinë me klientët e vjetër.
- Nëse një funksion biznesi pranon parametrat si &str ose &[u8], struktura hyrëse e gjeneruar merr automatikisht parametrat e jetëgjatësisë dhe i dekonbon duke i huazuar pa kopjim nga tamponi i kërkesës; parametrat Option në fund të listës marrin automatikisht shenjat e vlerave parazgjedhuse icode.

### Ndjekja dhe verifikimi i arritshmërisë së tipeve

Skeneri nis nga tipet rrënjë të interfa sit të ekspozuara nga çdo rrugë dhe ndjek poshtë strukturat e personalizuar, enumerimet dhe aliaset e tipeve të referuara ndërmjet moduleve dhe hapësirave të punës, përmes parametrave hyrës, vlerave të kthyera, hyrjeve të StreamTx dhe gabimeve të biznesit:

- Gjenerohen vetëm tipat që arrihen realisht nga interfa si; strukturat e brendshme private nuk ekspozohen ndaj frontend-it.
- Strukturat e përgjithshme zgjerohen duke i instancuar sipas argumenteve konkrete të interfa sit; aliaset e tipit type mapohen automatikisht në mënyrë të thellë.
- Sinkronizohen atributet skip dhe default konstante në fusha; nëse vlera parazgjedhuse përmban shprehje të ndërlikuara që nuk mund të vlerësohen statikisht, gjatë skanimit raportohet gabim.
- Për tipet e numrave të plotë që kërkojnë saktësi të plotë gjashtëdhjetë e katër bitëshe, mundësohet përmes --bigint-type mapimi i aliaseve të përcaktuara me kodimin/dekodimin BigInt, për të shmangur humbjen e saktësisë nga numrat me presje lundruese me saktësi të dyfishtë në shfletues.
- Nëse një tip i personalizuar i arritshëm nuk ka derivimin Encode ose Decode të icode, gjatë skanimit lokalizohet drejtpërdrejt rruga e skedarit dhe raportohet gabim.

### Struktura e prodhimeve JS dhe transmetimi i komenteve

Sipas stilit të kompilimit statik të [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), gjenerimi i kodit të frontend-it realizohet plotësisht me Rust, pa pasur nevojë për runtime të pritësit Node ose Bun:

- Strukturat dhe tuple-t vazhdojnë të shprehen me vektorë kompaktë pozicionalë; gjatë kompilimit, kombinatorët bazë që përdoren përsëriturisht nxirren në skedarët e përbashkët _e.js dhe _d.js, ndërsa tipet me nënshkrim të njëjtë ri-eksportohen automatikisht për ripërdorim, duke bashkëpunuar me paketuesin për heqjen e kodit të panevojshëm sipas nevojës.
- Për strukturat gjenerohen edhe objekte konstante me indeksin e fushave, të cilat mbështetin si shpërbërjen me vektorë, ashtu edhe qasjen me emër përmes konstanteve të indekseve, pa shtuar kosto të paketimit të objekteve.
- Enumerimet pa ngarkesë gjenerojnë objekte konstante me emër dhe vlera të plota; enumerimet me ngarkesë gjenerojnë bashkime tuple-t të dallueshme, ndërsa enumerimet e gabimeve të biznesit dhe strukturat lidhen automatikisht me dekoduesit përkatës të gabimeve të thirrjes.
- Çdo skedar interfa si importon nga ./_.js primitet bazë të thirrjes dhe lidh automatikisht numrin e funksionit, koduesin e parametrave hyrës, dekoduesin e parametrave dalës dhe dekoduesin e gabimeve.
- Gjenerohen gjithashtu skedarë të plotë deklarimi .d.ts, duke përdorur tuple-t e emërtuar të TypeScript-it për të ruajtur të gjitha emrat e fushave, tipet e konstanteve të indekseve të fushave dhe përkufizimet e varianteve të enumerimeve.
- Komentet dokumentuese nga kodi burimor Rust nxirren dhe transmetohen automatikisht në funksionet, parametrat, strukturat, fushat dhe variantet e enumerimeve të gjeneruara në .js dhe .d.ts.

## Ergonomia e frontend-it

### Konfigurimi i runtime-it

Runtime-i i frontend-it ./_.js eksporton State, StatusError dhe krahët e mëposhtëm të konfigurimit të mjedisit:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Cakton adresën bazë të interfa sit ose parashtesën e rrugës
setBase('/api')

// Opsionale: rregullon kufirin e paketimit (parazgjedhur, deri në 64 thirrje dhe 256 KiB për paketë)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Regjistron logjikën e dritares së pop-up për kodin e verifikimit; thirret veçmas për çdo nxitje, pa u bashkuar me të tjerat
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Regjistron krahun global për kodet e statusit; vlera e kthyer mund të përdoret për të anuluar abonimin
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Thirrjet e biznesit dhe paketimi automatik

Funksionet e gjeneruara të frontend-it janë të njëjta me funksionet e zakonshme asinkrone; runtime-i mban një radhë dërgimesh sipas rrugës dhe lejon kalimin e signal dhe headers përmes parametrave opsionalë në fund:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Thirrjet drejt të njëjtës rrugë brenda të njëjtit cikël nxitjeje bashkohen automatikisht në një PUT të vetëm përmes mikro-detyrave
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fushat mund të qasen përmes shpërbërjes ose konstanteve të indekseve të strukturës, pa objekte shtesë paketimi
const [uid, name] = user
console.log(uid, name, user[User.name])

// Gabimet e biznesit me tip të fortë dekodohen automatikisht dhe pastaj hidhen
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Fjalëkalimi është i gabuar')
  }
}

// Shtysjet rrjedhëse nga serveri kthejnë një AsyncIterable dhe mbështetin ndërprerjen aktive me AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Përshëndetje', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Rregullat e paketimit dhe dërgimit të drejtpërdrejtë:

- Thirrjet e vetme drejt të njëjtës rrugë futën në radhë dhe mikro-detyra ndizet kur hyn hyrja e parë, për t'i shkarkuar të gjitha njëherësh; kur numri i hyrjeve në radhë ose madhësia në byte e të dhënave të koduara arrin kufirin, dërgimi bëhet menjëherë.
- Thirrjet e ripërpjekjes që mbartin kokën e kërkesës c për kodin e verifikimit, ngarkesat e mëdha që e kalojnë pragun e byte-ve të paketës dhe thirrjet rrjedhëse nga serveri anashkalojnë automatikisht radhën e paketimit dhe nisin kërkesa PUT të pavarura, për të shmangur ndërprerjen e rastësishme të thirrjeve të shkurtra të së njëjtës paketë kur klienti anullon një rrjedhë.

## Keshë dinamike e certifikatave

Për skenarët me TLS dhe QUIC me shumë emra domeni, ofrohet një kontratë për ngarkimin e certifikatave dhe një keshë pa kyçje me një bërthamë:

- Adaptimi i pavarur i ruajtjes: hio_cert_trait::CertLoader nuk kërkon kufizimin Send dhe në nivelin e poshtëm mund të mbajë drejtpërdrejt një grup lidhjesh lokal për secilin thread; load pranon një SNI opsional (në mungesë të SNI-së mund të kthejë CertScope::Default) dhe mbështet fushat Exact dhe Wildcard.
- Bashkimi dhe eliminimi konkurrent: hio_cert::CertStore ndahet përmes Rc-së së një bërthame të vetme; ngarkimet e ftohta me të njëjtin emër domeni që mbërrijnë konkurrentisht bashkohen në një kërkesë të vetme nga burimi dhe kontrollohen nga afati i pritjes; mbështet strategjitë e eliminimit S3-FIFO dhe LRU, keshën negative për rezultate boshe dhe gabime, si edhe pastrimin e planifikuar në sfond.
- Fshirja e sigurt pas skadimit: kur zbulohet se një certifikatë ka skaduar, CertLoader::remove merr një ExpiredCert që përmban gjurmën SHA-256 të certifikatës gjethe, për të shmangur fshirjen e gabimtë të certifikatës së re gjatë rinovimeve konkurrente.
- Ripërdorimi ndërmjet protokolleve: i njëjti CertStore gjeneron dhe keshëson konfigurimet e serverit TCP dhe QUIC përmes resolve_tcp dhe resolve_quic, sipas listave ALPN të konfiguruar, dhe implementon ndërfaqen SniResolve për t'u lidhur drejtpërdrejt me dorëzimin TLS.

## Mbyllje elegante dhe rindërrim pa ndërprerje

### Sinjali i ndalimit dhe zbrazja e lidhjeve

Shërbyesi monitoron sinjalet e ndërprerjes dhe të përfundimit përmes hio_signal::ShutdownFlag (Server::with_shutdown_flag ose ndërfaqes Server::with_ctrl_c):

- Sapo të marrë sinjalin, ndalon menjëherë pranimin e lidhjeve të reja, zgjon lidhjet e gjata në pritur dhe i mbyll; njëkohësisht u dërgon lidhjeve aktive HTTP/2 dhe HTTP/3 kuadrot GOAWAY për t'i njoftuar klientët për migrim.
- Pret që kërkesat në proces dhe rrjedhat aktive të përfundojnë natyrshëm brenda dritares drain_timeout; pas skadimit të afatit, i çmonton renditur lidhjet e mbetura dhe e mbyll procesin.

### Rindërrimi i nxehtë në Linux në bashkëpunim me systemd

Për arkitekturën e Linux-it me qarkullim të pavarur eventesh për çdo bërthamë, hio_restart dhe hio_quic_dcid bashkëpunojnë për të realizuar rindërrim të nxehtë pa humbje paketash:

- Ndarja në nivel të kernelit dhe migrimi TCP: çdo bërthamë pune monitoron portin përmes SO_REUSEPORT; në Linux, KernelRouter krijon një tabelë të përbashkët hartëzimi dhe ngarkon BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); pasi instanca e re të jetë gati, ndërrohet brezi active_gen, në mënyrë që lidhjet e reja të hyjnë në procesin e ri, duke bashkëpunuar me net.ipv4.tcp_migrate_req për të migruar lidhjet e dorëzimit që ende nuk janë nxjerrë me accept.
- Rrugëtimi QUIC bazuar në DCID: shërbyesi QUIC kodon numrin magjik të versions, numrin e brezit dhe numrin e bërthamës së punës brenda identifikuesit të lidhjes së synuar DcidRoute; gjatë dritares së përditësimit, programi eBPF ua dorëzon paketat e dorëzimit me kokë të gjatë brezit të ri, ndërsa paketat me kokë të shkurtër që mbartin brezin e vjetër i kthen bërthamës përkatëse të procesit të vjetër; procesi i vjetër bashkëpunon duke dërguar GOAWAY të HTTP/3 për të orientuar klientin drejt migrimit.
- Procesi i bashkëpunimit me systemd: njësi e shërbimit përdor modalitetin Type=notify; SdNotify raporton gjendjet Ready, Reloading dhe Stopping te systemd dhe, përmes soketeve të domenit Unix, ia dorëzon instancës së vjetër përshkruesit e skedarëve të tabelës së hartëzimit BPF, pastaj e njofton atë të zbrazë lidhjet.
- Zgjidhja rezervë për makinat e zhvillimit dhe mjediset e kufizuara: në macOS ose në mjedise ku mungojnë lejet CAP_BPF / CAP_NET_ADMIN, kalohet automatikisht te dorëzimi i përshkruesve të skedarëve të monitorimit përmes SCM_RIGHTS të soketeve të domenit Unix (handoff_listener), duke përdorur njëkohësisht GOAWAY për të përfunduar zbrazjen e lidhjeve.
