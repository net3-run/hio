# hio_api

Vieningas HTTP (HTTP/1.1, HTTP/2, HTTP/3), dinaminės sertifikatų talpyklos ir srautinio partinio apdorojimo rėmas, pagrįstas hio srities lokalios asinchroninės vykdymo aplinkos ir [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) stulpelinio binarinio kodavimo bei dekodavimo sprendimu.

RPC užklausos vieningai naudojamos PUT metodu; įvestis, išvestis ir verslo klaidos koduojamos icode. Viena užklausa palaiko kelis lygiagrečius kvietimus ir serverio srautinį duomenų siuntimą, o remiantis vien susitarimais ir be makrokomandų automatiškai generuojami inkrementiniai enumai bei naršyklės pusės kvietimo moduliai.

## Projektavimo tikslai

- Vieningas kelių protokolų serveris: pagal numatytuosius nustatymus teikiamas HTTP/1.1, o pagal funkcijas prireikia galima įjungti TLS, HTTP/2 ir visiškai savarankiškai sukurtus QUIC bei HTTP/3; išorėje pateikiamas vienodas maršrutizavimo ir srautinių atsakymų abstrakcijų modelis.
- Srities lokalus be užraktų architektūros modelis: išlaikomas hio modelis, kuriame kiekvienam branduoliui priklauso atskiras įvykių ciklas; karštuosiuose keliuose nenaudojami tarpbranduoliniai užraktai, atominės operacijos ar dinaminis paskirstymas ir supakavimas, o tarpinių programų grandinė kompiliacijos metu monomorfizuojama.
- Grupuotas partinis apdorojimas ir kelių kanalų srautinis perdavimas: maršrutui galima prijungti atskiras tarpines programas; to paties maršruto lygiagretūs kvietimai supakuojami į vieną PUT siuntimą, serveris juos vykdo lygiagrečiai ir, atsižvelgdamas į užbaigimo tvarką, siunčia atsakymus atgal per aiškiai suskaidytus srautus; taip pat palaikomas nuolatinis serverio duomenų siuntimas atliekant vieną kvietimą.
- Galvutės rašymo barjero mechanizmas: kodų generatorius kompiliacijos metu tikrina, ar sąsajos paraše yra SetCookie arba SetHeader, ir generuoja RpcHandler::writes_head. Serveris atidėlioja atsakymo galvutės išsiuntimą, kol baigiami visi galvutės rašymo kvietimai, o kai viskas paruošta, vienu kartu išsiunčia galvutes ir atnaujina srautinį išvesties perdavimą.
- Vieno branduolio be užraktų dinaminė sertifikatų talpykla: pagal SNI prireikus įkeliami ir sujungiami lygiagretūs užklausų duomenys, palaikomi bendrieji vardai ir pranešimai apie pasibaigimą; ta pati talpyklos instancija pagal ALPN pateikia atskiras TCP ir QUIC serverio konfigūracijas.
- Kodų generavimas remiantis vien susitarimais ir be makrokomandų: naudojant Rust sintaksę skenuojami susitarimais apibrėžti katalogai ir viešos asinchroninės funkcijos, inkrementiškai prižiūrimas funkcijų enumas bei paskirstytuvas, kuriuose numeriai niekada nebeatkuriami; taip pat pagal [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generuojami pagal poreikį optimizuoti JS moduliai ir išsamūs tipų deklaravimai.
- Nematomas automatinis partavimas ir CAPTCHA bandymų iš naujo paleidimas: naršyklės vykdymo metu pagal maršrutą vykdomos mikro užduotys ir automatiškai atliekamas partavimas; serverio srautiniai kvietimai siunčiami atskirai ir juos galima nutraukti. Kai sugeneruojamas CAPTCHA būsenos kodas, iššokantis langas neparodomas – kiekvienas kvietimas atskirai paleidžiamas iš naujo, o autentifikavimo duomenys perduodami užklausos galvutėje.
- Perstartinimas be pertrūkių ir sklandus sustabdymas: integruotas ShutdownFlag signalas, užtikrinantis užbaigiamų operacijų ištuštinimą; Linux sistemoje pateikiamas nulinio paketų praradimo karšto perstartinimo procesas, veikiantis su systemd, apimantis TCP migraciją ir QUIC branduolio maršrutizavimą, pagrįstą DCID kodavimu.

## Modulių suskirstymas

api kataloge paliekami tik aukštesnio lygio RPC įrankiai:

- api/core (hio_api_core): srautinio partinio apdorojimo branduolys, pagrįstas icode; apibrėžia aiškų atsakymų suskaidymą į rėžius, State būsenos kodus, Ctx užklausos kontekstą ir savybių skaitymą, to paties parto ištraukėjų talpyklą, RpcHandler::writes_head galvutės rašymo barjerą bei StreamTx.
- api/cookie (hio_api_cookie): įrenginio slapukų tarpinė programa ir DeviceId ištraukėjas; vienas i slapukas neša fiksuoto ilgio identifikatorių ir išdavimo datą.
- api/captcha (hio_api_captcha): CAPTCHA bandymų iš naujo paleidimo autentifikavimo duomenų ištraukėjas, dekoduojantis c galvutėje esantį be papildymo koduotą base64url.
- api/gen (hio_api_gen / hio-api-gen): Rust sintaksės skenavimo ir kodų generavimo komandinės eilutės įrankis, naudojantis clap_args parametrų analizavimui; generuoja inkrementinius ir stabilius Func enumus, serverio paskirstytuvus, frontendo kodavimo bei dekodavimo modulius ir tipų deklaravimus.
- api/js: naršyklės pusės vykdymo laikas _.js, teikiantis mikro užduotų automatinio partavimo eilę, srautinių rėžių analizavimą, atskirą CAPTCHA bandymų iš naujo paleidimą ir būsenos kodų kabliukus.

## Galinės dalies ergonomika

### Sąsajos apibrėžimas remiantis vien susitarimais ir be makrokomandų

Vadovaujantis [hpc](https://github.com/i18n-site/hpc) katalogų susitarimais, pagrindiniame kataloge esantys vieši submoduliai atitinka maršrutų grupes, o juose esančios viešos asinchroninės funkcijos tiesiogiai atskleidžiamos kaip sąsajos – verslo funkcijoms nereikia pridėti procedūrinių makrokomandų.

Pavyzdžiui, katalogai susiejami taip:

- api/mod.rs esanti pub mod pub_api atskleidžiama kaip maršruto modulis gen::pub_api
- api/auth.rs esanti pub async fn signin atskleidžiama kaip tos grupės sąsaja

Parametrai sintaksės analizavimo etape automatiškai skirstomi pagal tipus:

- Sistemos primityvai ir rankenos, įskaitant &Ctx, SetCookie, SetHeader ir StreamTx, į frontendo parametrų sąrašo neįtraukiami.
- Ištraukėjai deklaruojami naudojant Ext, pavyzdžiui, Ext(user): Ext<AuthUser>; verslo tipai nurodomi visais keliais, pavyzdžiui, Ext<hio_srv_mw::Ip> arba Ext<hio_api_cookie::DeviceId>, o serverio kontekstas juos automatiškai ištraukia.
- Visi kiti parametrai frontendo kvietimo įvesties parametrams priskiriami deklaravimo tvarka, o visa informacija perduodama koduojant naudojant icode.

Verslo funkcijos rašymo pavyzdys:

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

// Vienas kvietimas: jei nereikia savitos klaidos rūšies, antrąjį generinį parametrą galima praleisti
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Savitas ištraukėjas ir stipriai tipizuota verslo klaida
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

// Atsakymo galvutės rašymo sąsaja: jei paraše yra SetCookie arba SetHeader, sugeneruotame kode writes_head pažymima kaip true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Grąžinamas CAPTCHA būsenos kodas ir neprivalomas challenge kroviniu
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Verslo klaidos, naudojant ?, automatiškai konvertuojamos į stipriai tipizuotus klaidos rėžius
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Serverio srautinis siuntimas: elementai nuolat siunčiami naudojant StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Nutraukus kliento ryšį, send grąžina klaidą; tuomet nedelsiant baigiama ir atlaisvinamos aukščiau esančios užduotys
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ištraukėjai ir to paties parto talpykla

To paties parto lygiagretūs kvietimai naudoja tą patį Ctx užklausos kontekstą. Įgyvendinus Extract savybę savitam ištraukėjui, to paties parto metu jis pagal TypeId saugomas srities lokalioje konteksto talpykloje, kad keli lygiagretūs subkvietimai nekartotų prisijungimo būsenos ar duomenų bazės užklausų.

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
      // Nedelsiant nutraukiamas dabartinis subkvietimas, naudojant sistemos būsenos kodą
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Galvutės rašymo barjeras ir lygiagretus vykdymas

HTTP atsakymo galvutės turi būti išsiųstos prieš pirmąjį atsakymo kūno rėžį, nes priešingu atveju serveris nebegali siųsti Set-Cookie.

Kodų generatorius, remdamasis verslo funkcijos parašu, generuoja RpcHandler::writes_head(&self, func_id: u32) -> bool. Serveris, atsižvelgdamas į tai, ar partas apima galvutės rašymo kvietimą, perjungia išvesties režimą:

- Jei paprastame parte nėra galvutės rašymo sąsajos, išorinė tarpinė programa, užbaigusi galvutės rašymą, iškart išsiunčia HTTP atsakymo galvutes, o subkvietimai vykdomi lygiagrečiai ir rėžiai grąžinami pagal užbaigimo tvarką.
- Kai partijoje yra rašymo galvutės sąsajos, visi subkvietimai vis tiek paleidžiami vienu metu, tačiau HTTP atsakymo antraščių išsiuntimas atidedamas, kol nebus baigtos visos rašymo galvutės sąsajos; anksčiau baigti paprastų kvietimų kadrai laikinai saugomi atminties buferyje, o paskutinei rašymo galvutės sąsajai pasibaigus arba jai baigiant anksčiau, atsakymo antraštės sujungiamos ir iškart išsiunčiamos, po to buferis ištuštinamas ir atkuriama tiesioginė srautinė išvestis.

### Maršrutizavimas, tarpinės programinės įrangos komponentai ir paleidimas

Maršrutizavimas naudojamas grandininis universalusis konfigūravimas, leidžiantis vienu metu naudoti paprastą HTTP maršrutizavimą ir grupinį partijų apdorojimo maršrutizavimą; visi maršrutai ir tarpinės programinės įrangos komponentai kompiliacijos metu sujungiami vienkartiniais egzemplioriais, todėl nėra dinaminio paskirstymo sąnaudų. Sluoksniai apgaubiami iš vidaus į išorę registracijos tvarka, todėl vėliau užregistruoti sluoksniai yra išorėje ir pirmieji gauna užklausas.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Atviroji grupė: įdiegia įrenginio identifikatoriaus slapukų tarpinę programinę įrangą
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autentifikavimo grupė: pagal poreikį galima prijungti atskirus tarpinės programinės įrangos komponentus, o tada įtraukti juos į pagrindinį maršrutą
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Paprastas HTTP maršrutas
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Bendrojo naudojimo išorinis tarpinės programinės įrangos komponentas
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Įrenginio slapukams tarp domenų reikia aiškiai įjungti kredencialus
        .with_credential(true)
        // ReCAPTCHA bandymų antraštė turi būti aiškiai leidžiama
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

Žemesnio lygio hio_srv::Server suteikia aiškius valdymo įėjimus Server::on(core, addr) ir Server::with_listener(listener); įjungus h3 funkcionalumą, su with_alt_svc ir serve_h3(app, h3_cfg) tuo pačiu uostu galima vienu metu aptarnauti HTTP/1.1, HTTP/2 ir HTTP/3, naudojant tą patį maršrutų, tarpinės programinės įrangos komponentų ir sustabdymo žymenų rinkinį.

### Tarpinės programinės įrangos komponentai ir užklausų įrankiai

Remiantis [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ir [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) išskirti srauto vietiniai tarpinės programinės įrangos komponentai ir duomenų išgavimo priemonės. Įrenginio slapukus teikia `hio_api_cookie`, bendrojo naudojimo HTTP tarpinės programinės įrangos komponentus – `hio_srv_mw`, o reCAPTCHA kredencialus – `hio_api_captcha`:

- CookieI: naudojamas tik vienas i slapukas, kurio vertė yra šešiolikos baitų įrenginio identifikatorius ir keturių simbolių fiksuotos trukmės išdavimo data; jei slapukas trūksta arba yra netinkamas, generuojami atsitiktiniai baitai, koduojami base64url ir išsiunčiami; atributai – HttpOnly, Secure, Path=/, Partitioned, o galiojimo laikas nustatomas iki keturių šimtų dienų.
- Automatinis atnaujinimas: jei išdavimo data viršija numatytą maždaug dvylikos dienų atnaujinimo intervalą arba yra ateityje, tas pats i slapukas išsiunčiamas iš naujo atnaujinant išdavimo datą; užklausos per intervalą neįrašomos į atsakymo antraštes. Briaunos proksi imamas pirmuosius 22 simbolius kaip stabilų maršruto raktą.
- Domeno politika: pagal nutylėjimą naudojamas CookieDomain::AUTO_TLD, kuris iš užklausos Host išskiria galutinę pagrindinio domeno etiketę (etiketų skaičių galima koreguoti su with_tld_level); taip pat palaikomas CookieDomain::fixed nurodytam fiksuotam domenui arba CookieDomain::HOST_ONLY, taikomas tik dabartiniam Host.
- RealIp: pagal nutylėjimą proksi užklausų antraštėmis nepasitikima; iškvietus .trusted(), kliento tikrasis adresas išskiriamas pagal prioritetinę tvarką: CF-Connecting-IP, X-Real-IP, X-Forwarded-For. Jei adresas nerandamas arba pasitikėjimas neįjungtas, grįžtama prie jungties priešingo galo adreso.
- CaptchaToken: iš bandymo užklausos antraštės c skaitomas base64url reCAPTCHA kredencialas ir įterpiamas į kontekstą, kad sąsaja galėtų jį patikrinti.
- Cors: palaiko CorsOrigin::Any, CorsOrigin::Echo ir CorsOrigin::Fixed; automatiškai perima OPTIONS išankstinio patikrinimo užklausas ir grąžina 204; pagal nutylėjimą leidžiamas tik content-type, o reCAPTCHA antraštė pridedama naudojant allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: tarpinės programinės įrangos etape tikrinama užklausos kūno baitų ilgio riba; ją viršijus grąžinama 413 Payload Too Large.
- TraceLog: įjungus atitinkamą Info žurnalo tikslą, užrašomas kiekvienos užklausos metodas, kelias, statuso kodas, priešingo galo adresas ir trukmė mikrosekundėmis.

## Eilutės protokolas ir statuso kodai

### Užklausų ir atsakymų skaidymas į kadrus

Užklausos metodas yra fiksuotas – PUT, o užklausos kūnas – vienas icode koduotas CallLi:

- id_li: kvietimų sekos numerių sąrašas; tos pačios partijos numeriai nesikartoja
- func_li: funkcijų perėjų numerių sąrašas
- arg_li: atitinkamų įvesties parametrų icode koduotų baitų sąrašas

Atsakymas grąžina HTTP 200; naudojant HTTP/1.1 Transfer-Encoding: chunked arba HTTP/2 ir HTTP/3 DATA srautą, taikomas aiškus ilgio kadruotimas, kurio analizė nepriklauso nuo transporto sluoksnio paketų skaidymo ribų:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Tos pačios partijos skirtingi call_id grąžinami pagal faktinę užbaigimo tvarką; srautiniai serverio sąsajos komponentai tam pačiam call_id nuosekliai siunčia kelis StreamItem kadrus, o galiausiai – StreamEnd arba klaidos kadrą. Kai call_id yra 0, tai reiškia partijos lygio sisteminę klaidą, pavyzdžiui, visos partijos dekodavimo nesėkmę, per didelį kvietimų skaičių arba dydį.

### Statuso kodų apibrėžimai

Žemesniame lygmenyje vieno kvietimo statusui žymėti naudojamas u8, o sistema rezervuoja šias reikšmes:

- Ok: vienkartinis kvietimas sėkmingas, naudingasis krūvis – grąžinamos vertės icode baitai
- StreamItem: srautinis vieno duomenų elemento siuntimas, naudingasis krūvis – elemento tipo icode baitai
- StreamEnd: srautinis siuntimas normaliai baigtas, naudingasis krūvis – tuščias
- Err: verslo sluoksnis grąžino klaidą, naudingasis krūvis – sąsajos klaidos tipo icode baitai
- Captcha: reikia žmogaus ir mašinos patvirtinimo, naudingasis krūvis – neprivalomi reCAPTCHA iššūkio duomenys
- NeedSignin: naudotojas neprijungtas arba prisijungimo sesijos galiojimas pasibaigęs
- NoPermission: nepakanka teisių
- RateLimit: suaktyvintas spartos apribojimas
- MissFunc: funkcijos numeris neegzistuoja arba funkcija jau pašalinta
- ArgsInvalid: nepavyko dekoduoti užklausos kūno, įvesties parametrų arba reCAPTCHA užklausos antraštės
- BatchLimit: vienos partijos kvietimų skaičius arba naudingosios apkrovos dydis viršija ribą
- Internal: netikėta serverio vidinė klaida
- MiddlewareErr: tarpinės programinės įrangos komponentas atmetė užklausą arba vykdymas nepavyko

### ReCAPTCHA bandymų mechanizmas

Kai kelis lygiagrečius subkvietimus vienu metu suaktyvina Captcha, priekinis galas nesujungia reCAPTCHA iššūkio langų, o kiekvienam call_id atskirai suaktyvina naudotojo užregistruotą asinchroninę reCAPTCHA funkciją; gavus kredencialus, atskirai iš naujo išsiunčiama viena PUT užklausa, o base64url kredencialas per HTTP užklausos antraštę c perduodamas tiesiai serveriui.

## Kodo generavimas ir nuoseklus tobulinimas

### Skenavimas ir komandų eilutės parametrai

Komandų eilutės įrankis, naudojamas clap_args, analizuoja parametrus ir skenuoja nurodyto šaltinio kodo kataloge esančius atvirus modulius bei funkcijas:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicinis parametras: Rust API šaltinio kodo katalogo kelias (apimantis mod.rs arba lib.rs)
- --rs: generuojamų Rust perėjų, maršrutų susiejimų ir paskirstytuvų išvesties katalogas
- --js: generuojamų front-end kodavimo/dekodavimo, sąsajos funkcijų ir tipų deklaracijų išvesties katalogas
- --runtime: generuojamame kode importuojamos front-end paleidimo aplinkos kelias; pagal nutylėjimą – ./_.js
- --icode-pkg: generuojamame kode importuojamas icode bazinės paleidimo aplinkos paketo pavadinimas; pagal nutylėjimą – @i18n.site/icode
- --bigint-type: nurodyti tipų aliasai susiejami su BigInt kodavimu/dekodavimu (u64n arba i64n); galima nurodyti kableliais atskirtus aliasus arba perduoti kelis kartus

### Inkrémentinio stabilumo enumeracijų ir įvesties parametrų struktūrų generavimas

Kaskart atlikus nuskaitymą pirmiausia skaitomi esami generuoti failai, o senieji numeriai priderinami pagal pilną funkcijų pavadinimą; naujoms funkcijoms numeriai skiriami eilės tvarka, ištrintų funkcijų numeriai išsaugomi komentaruose kaip užimtų vietų ženklaai ir niekada nebeatnaujinami; jei vėliau atkuriamas tas pats funkcijos pavadinimas, naudojamas ankstesnis numeris, taip užtikrinant protokolo suderinamumą tarp versijų per laipsnišką diegimą ir karštąjį paleidimą:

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

Verslo funkcijų įvesties parametrai, išskyrus frameworko parametrus, automatiškai apdorojami pagal šias taisykles:

- Jei verslo parametrų nėra, siunčiamas tuščias naudingasis krūvis ir papildoma struktūra negeneruojama.
- Jei vienintelis verslo parametras jau yra vartotojo apibrėžta struktūra, ji tiesiogiai naudojama iš naujo.
- Vienas skaliarinis, konteinerinis arba enumeracijos įvesties parametras, taip pat funkcijos su keliais parametrais, automatiškai sukuria generuojamame faile paslėptą įvesties parametrų struktūrą, nešantį icode metaduomenų priedą, kad vėliau būtų galima pridėti neprivalomų parametrų pabaigoje nepažeidžiant senų klientų suderinamumo.
- Jei verslo funkcija priima parametrus kaip &str arba &[u8], sukurtoje įvesties parametrų struktūroje automatiškai nurodomas gyvenimo ciklo parametras, o duomenys dekoduojami tiesiogiai per nulinio kopijavimo nuorodą iš užklausos buferio; gale einantys neprivalomi Option parametrai automatiškai pažymimi icode numatytosiomis reikšmėmis.

### Tipų pasiekiamumo sekimas ir patikra

Nuskaitytuvas, pradėdamas nuo kiekvieno maršruto atskleistų sąsajų pagrindinių tipų, seka vartotojo apibrėžtas struktūras, enumeracijas ir tipų aliasus, naudojamus kituose moduliuose ir darbo erdvėse, per įvesties parametrus, grąžinamas reikšmes, StreamTx įrašus ir verslo klaidas:

- Generuojami tik sąsajai faktiškai pasiekiami tipai; vidinės privačios duomenų struktūros front-endui neatskleidžiamos.
- Generiniai struktūrai išskleidžiami monomorfizuojant pagal sąsajos realiuosius argumentus; type aliasai automatiškai prasmulkina atvaizdavimą.
- Sinchronizuojami laukų skip ir konstantos default atributai; jei numatytoji reikšmė apima sudėtingą išraišką, kurios negalima įvertinti statiniu būdu, nuskaitymo metu pranešama apie klaidą.
- Skaičių tipams, kuriems būtina visa 64 bitų tikslumas, galima per --bigint-type susieti nurodytus aliasus su BigInt kodavimu/dekodavimu, kad naršyklės dvigubos tikslumo skaičiai neprarastų tikslumo.
- Jei pasiekiamam vartotojo apibrėžtam tipui trūksta icode Encode arba Decode išvesties, nuskaitymo metu nustatoma failo vieta ir pranešama apie klaidą.

### JS rezultatų struktūra ir komentarų perdavimas

Remiantis [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) statinio kompiliavimo stiliumi, front-end kodas generuojamas naudojant vien Rust, be priklausomybių nuo hosto Node arba Bun paleidimo aplinkos:

- Struktūros ir tupeliai ir toliau išreiškiami kompaktiškomis pozicinėmis masyvų išraiškomis; kompiliavimo metu pakartotinai naudojami originalūs kombinatoriai išskiriami į bendrus _e.js ir _d.js failus, o to paties signatūros tipai automatiškai eksportuojami iš naujo, kad paketavimo priemonė galėtų reikiamus modulius pašalinti pagal poreikį.
- Struktūroms sinchroniškai generuojami laukų indeksų konstantų objektai, leidžiantys tiek dekonstruoti masyvą, tiek pasiekti laukus pagal pavadinimą naudojant indekso konstantas, neįtraukiant papildomo objekto apvalkalo kaštų.
- Enumeracijos be naudingosios apkrovos generuoja vardinus sveikųjų skaičių konstantų objektus, o enumeracijos su naudingąja apkrova – atskiriamus tupelių sąjunginius tipus; verslo klaidų enumeracijos ir struktūros automatiškai susiejamos su atitinkamų iškvietimų klaidų dekodavimo priemonėmis.
- Kiekviename sąsajos faile iš ./_.js importuojamos pagrindinės iškvietimo primityvų funkcijos, automatiškai susiejamos su funkcijos numeriu, įvesties parametrų koduokliu, išvesties parametrų dekodavimo priemone ir klaidų dekodavimo priemone.
- Sinchroniškai sukuriama ir visa .d.ts deklaracijų failų rinkinys, o TypeScript vardiniai tupeliai išsaugo visus laukų pavadinimus, laukų indeksų konstantų tipus ir enumeracijos variantų apibrėžimus.
- Rust šaltinio kodo dokumentavimo komentarai automatiškai perduodami generuojamų .js ir .d.ts failų funkcijoms, parametrams, struktūroms, laukams ir enumeracijos variantams.

## Front-end ergonomika

### Paleidimo aplinkos konfigūracija

Front-end paleidimo aplinka ./_.js eksportuoja State, StatusError ir šiuos aplinkos konfigūracijos kabliukus:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Nustato sąsajos bazinį adresą arba maršruto priešdėlę
setBase('/api')

// Neprivaloma: koreguoja didžiausią grupavimo ribą (pagal nutylėjimą vienoje grupėje gali būti iki 64 įrašų ir 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registruoja asinchroninio patvirtinimo kodo dialogo logiką; kiekvienas sužadinimas sukelia atskirą iškvietimą, be sujungimo
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registruoja pasaulinį statuso kodų kabliuką; grąžinama reikšmė gali būti naudojama prenumeratai nutraukti
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Verslo iškvietimai ir automatinis grupavimas

Generuojamos front-end funkcijos veikia kaip įprastos asinchroninės funkcijos. Paleidimo aplinka pagal maršrutus prižiūri laukiančių iškvietimų eilę ir leidžia per paskutinį neprivalomą parametrą perduoti signal bei headers:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Ties to paties įvykio ciklo metu į tą patį maršrutą siunčiami iškvietimai automatiškai sujungiami į vieną PUT užklausą per mikro užduotis
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Laukus galima pasiekti dekonstruojant arba naudojant struktūros indekso konstantas, be papildomo apvalkalo objekto
const [uid, name] = user
console.log(uid, name, user[User.name])

// Stipriai tipizuotos verslo klaidos automatiškai dekoduojamos ir išmetamos
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Slaptažodis neteisingas')
  }
}

// Serverio srautinė išvestis grąžina AsyncIterable ir palaiko aktyvų nutraukimą per AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Sveiki', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Grupavimo ir tiesioginio siuntimo taisyklės:

- To paties maršruto vieno elemento iškvietimai įtraukiami į eilę, o pirmajam įrašui atsiradus suplanuojama mikro užduotis, kuri vienu kartu išsiunčia visus įrašus; kai įrašų skaičius arba užkoduotų baitų kiekis pasiekia ribą, iškvietimai išsiunčiami anksčiau.
- Pakartotiniai iškvietimai su patvirtinimo kodo antrašte c, per didelės apkrovos, viršijančios vienos grupės baitų ribą, ir serverio srautiniai iškvietimai automatiškai apeina grupavimo eilę ir inicijuoja atskiras PUT užklausas, kad front-end nutraukus srautinę užklausą netyčia nebūtų nutraukti toje pačioje grupėje esantys trumpi iškvietimai.

## Dinaminis sertifikatų talpykla

Kelioms domenų TLS ir QUIC scenarijams teikiamas sertifikatų įkėlimo sutarčių modelis bei vieno branduolio be užraktų talpykla:

- Atjungtas saugojimo pritaikymas: hio_cert_trait::CertLoader nereikalauja Send apribojimo, todėl apatinis lygis gali tiesiogiai valdyti vietinį gijų ryšio baseiną; load priima neprivalomą SNI (nesant SNI galima grąžinti CertScope::Default) ir palaiko Exact bei Wildcard apimtis.
- Konkurencinis sujungimas ir šalinimas: hio_cert::CertStore dalijamasi per vieno branduolio Rc; konkurencingai gaunami to paties domeno šaltojo įkėlimo užklausos sujungiamos į vieną šaltinio užklausą ir valdomos pagal laukimo laiką; palaikomos S3-FIFO ir LRU šalinimo strategijos, tuščių rezultatų bei klaidų neigiamojo talpyklos mechanizmai ir foninis periodinis valymas.
- Saugus pasibaigusių sertifikatų šalinimas: aptikus pasibaigusį sertifikatą, į CertLoader::remove perduodamas ExpiredCert, kuriame yra lapinio sertifikato SHA-256 pirštų atspaudis, kad konkurencinio atnaujinimo atveju netyčia nebūtų pašalintas naujas sertifikatas.
- Pakartotinis naudojimas tarp protokolų: tas pats CertStore per resolve_tcp ir resolve_quic atskirai generuoja bei talpykloje išsaugo TCP ir QUIC serverio konfigūracijas pagal nustatytą ALPN sąrašą ir įgyvendina SniResolve sąsają, kad galėtų tiesiogiai prisijungti prie TLS rankos.

## Tvarkingas išjungimas ir paleidimas be pertrūkių

### Nukreipimo signalas ir ryšių ištuštinimas

Serveris per hio_signal::ShutdownFlag (Server::with_shutdown_flag arba fasadinį Server::with_ctrl_c) stebi nutraukimo ir užbaigimo signalus:

- Gavus signalą, iš karto nutraukiamas naujų ryšių priėmimas, pažadinami ir užverčiami laukiantys ilgalaikiai ryšiai; tuo pačiu metu aktyviais HTTP/2 ir HTTP/3 ryšiais siunčiami GOAWAY kadrai, informuojant klientus apie migraciją.
- Laukiama, kol vykdomi užklausimai ir aktyvūs srautai natūraliai užbaigiami per drain_timeout laiko langą; praėjus terminui, likę ryšiai tvarkingai atlaisvinami ir procesas baigiamas.

### „Linux" šilto paleidimo ir systemd sąveika

Skirta „Linux" architektūrai su nepriklausomu įvykių ciklu kiekvienam branduoliui; hio_restart ir hio_quic_dcid kartu įgyvendina šiltąjį paleidimą be paketų praradimo:

- Branduolio srautų skirstymas ir TCP migracija: kiekvienas darbinis branduolys per SO_REUSEPORT klausosi uosto; „Linux" aplinkoje KernelRouter sukuria bendrą atvaizdavimo lentelę ir prijungia BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); pasirengus naujai instancijai, pakeičiamas active_gen generacijos numeris, kad nauji ryšiai patektų į naują procesą, o kartu su net.ipv4.tcp_migrate_req perkeliami rankos paspaudimo ryšiai, dar nepriimti per accept.
- QUIC maršrutizavimas pagal DCID: QUIC serveris į tikslo ryšio identifikatorių DcidRoute įkoduoja maginio skaičiaus versiją, generacijos numerį ir darbinio branduolio numerį; atnaujinimo laiko lango metu eBPF programa ilgų galvų rankos paspaudimo paketus perduoda naujai generacijai, o trumpų galvų duomenų paketus su sena generacija grąžina atitinkamam senojo proceso branduoliui; senasis procesas kartu išsiunčia HTTP/3 GOAWAY, nukreipdamas klientus į migraciją.
- systemd sąveikos procesas: paslaugos vienetas naudoja Type=notify režimą, o SdNotify praneša systemd apie Ready, Reloading ir Stopping būsenas; per Unix domeno soketą perduodami BPF atvaizdavimo lentelės failo deskriptoriai, o tik po to senoji instancija informuojama pradėti ryšių atlaisvinimą.
- Kūrimo mašinų ir ribotų aplinkų atsarginis sprendimas: naudojant macOS arba aplinkose, kuriose trūksta CAP_BPF / CAP_NET_ADMIN teisių, automatiškai pereinama prie klausymosi failo deskriptoriaus perdavimo per Unix domeno soketą naudojant SCM_RIGHTS (handoff_listener), o kartu su GOAWAY užbaigiamas ryšių atlaisvinimas.
