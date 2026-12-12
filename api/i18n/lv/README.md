# hio_api

Vienots HTTP (HTTP/1.1, HTTP/2 un HTTP/3), dinamisko sertifikātu kešatmiņa un straumju partiju apstrādes ietvars, kas balstīts uz hio pavediena lokālo asinhrono izpildlaiku un [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) kolonnu bināro kodēšanu un dekodēšanu.

Visi RPC pieprasījumi vienoti izmanto PUT; ievadi, izvadi un lietojumprogrammas kļūdas tiek kodētas ar icode. Viens pieprasījums atbalsta vairāku ceļu paralēlus izsaukumus un servera straumju izspūdes, un, izmantojot tikai konvenciju un nulles makro skenēšanu, automātiski tiek ģenerēti inkrementālie enumerātori un pārlūkprogrammas izsaukuma moduļi.

## Projektēšanas mērķi

- Vienots vairāku protokolu serveris: pēc noklusējuma tiek nodrošināts HTTP/1.1, bet ar funkcionalitāšu palīdzību pēc vajadzības iespējoti TLS, HTTP/2 un pilnīgi pašu izstrādātais QUIC un HTTP/3, ārēji atklājot vienotu maršrutēšanas un straumju atbilžu abstrakciju.
- Pavediena lokālā arhitektūra bez slēdžiem: tiek izmantots hio modelis, kurā katram kodolam pieder ekskluzīva notikumu cilpa; karstajos ceļos netiek ieviesti starpkodolu slēdži, atomārās operācijas vai dinamiskās izplatīšanas iepakojumi, bet starpvielu ķēde tiek pārvērsta par statisku formu kompilācijas laikā.
- Grupēta partiju apstrāde un daudzu ceļu straumēšana: maršrutā var pievienot neatkarīgas starpvielas, un paralēlos izsaukumus tajā pašā maršrutā iepakojot vienā PUT nosūtījumā. Serveris tos izpilda paralēli un pabeigšanas secībā raksta atpakaļ, izmantojot eksplicītu kadrēšanu straumē; vienlaikus atbalstīta arī nepārtraukta servera izspūde vienam izsaukumam.
- Galvenes rakstīšanas barjeras mehānisms: koda ģenerators kompilācijas laikā skenē, vai saskarnes parakstā ir SetCookie vai SetHeader, un ģenerē RpcHandler::writes_head. Serveris atliek atbildes galvenes nosūtīšanu, līdz ir pabeigti visi galvenes rakstīšanas izsaukumi; kad viss ir gatavs, galvenes tiek nosūtītas vienā blokā un straumju izvade tiek atjaunota.
- Viengkodola dinamiskā sertifikātu kešatmiņa bez slēdžiem: pēc SNI pēc vajadzības tiek ielādēti un apvienoti paralēli pieprasījumi; atbalstīti aizstājējsimbolu koplietojums un derīguma termiņa beigu atgādinājumi, bet viena kešatmiņas instance atbilstoši ALPN nodrošina gan TCP, gan QUIC servera konfigurāciju.
- Koda ģenerēšana, balstīta tikai uz konvencijām un bez makro: ar Rust sintakses analizētāju tiek skenētas konvenciju direktorijas un publiskie asinhronie funkcionāļi, inkrementāli uzturēts funkciju enumerators un izplatītājs, kuru numuri nekad netiek atkārtoti, un, atsaucoties uz [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), tiek ģenerēti pēc vajadzības optimizēti JS moduļi un pilnīgas tipu deklarācijas.
- Nemanāma automātiska partiju apvienošana un pārbaudes koda atkārtots izmēģinājums: pārlūkprogrammas izpildlaiks pēc maršruta izpilda mikro uzdevumus un automātiski apvieno tos partijās; servera straumju izsaukumi tiek nosūtīti neatkarīgi un atbalsta atcelšanu. Kad tiek aktivizēts pārbaudes koda statusa kods, uznirstošā loga apvienošana netiek veikta; katrs izsaukums tiek atkārtoti nosūtīts neatkarīgi, un pieteikuma galvenē tiek pārsūtītas akreditācijas dati.
- Atkārtota palaišana bez pārtraukumiem un gluda izslēgšana: integrēts ShutdownFlag signāls, kas izslēgšanas laikā iztukšo rindas; Linux tiek nodrošināta ar systemd saderīga karstās atkārtotas palaišanas procedūra bez pakotņu zudumiem, aptverot TCP migrāciju un uz DCID kodējumu balstītu QUIC kodola maršrutēšanu.

## Moduļu sadalījums

api direktorijā tiek saglabāts tikai augstāka līmeņa RPC komplekts:

- api/core (hio_api_core): uz icode balstīts straumju partiju apstrādes kodols, kas definē eksplicītu atbildes kadrēšanu, State statusa kodus, Ctx pieprasījuma kontekstu un atribūtu nolasīšanu, vienas partijas ekstraktoru kešatmiņu, RpcHandler::writes_head galvenes rakstīšanas barjeru un StreamTx.
- api/cookie (hio_api_cookie): ierīces Cookie starpviela un DeviceId ekstraktors; viens i Cookie nes fiksēta garuma identifikatoru un izdošanas datumu.
- api/captcha (hio_api_captcha): pārbaudes koda atkārtota izmēģinājuma akreditācijas datu ekstraktors, kas dekodē c galvenē esošo base64url bez papildinājuma.
- api/gen (hio_api_gen / hio-api-gen): Rust sintakses skenera un koda ģenerēšanas komandrindas rīks, kas ar clap_args palīdzību analizē parametrus un rada inkrementālu, stabilu Func enumeraturu, servera izplatītāju, priekšgala kodēšanas un dekodēšanas moduļus un tipu deklarācijas.
- api/js: pārlūkprogrammas izpildlaika _.js, kas nodrošina mikro uzdevumu automātiskās partiju apvienošanas rindu, straumju kadrēšanas parsēšanu, neatkarīgu pārbaudes koda atkārtotu izmēģināšanu un statusa kodu āķus.

## Aizmugures daļas ergonomika

### Saskarnes definēšana tikai ar konvencijām un bez makro

Atsaucoties uz [hpc](https://github.com/i18n-site/hpc) direktoriju konvencijām, publiskie apakšmoduļi saknes direktorijā tiek skenēti kā atbilstoši maršrutu grupējumi, bet publiskie asinhronie funkcionāļi apakšmoduļos tiek tieši atklāti kā saskarnes, tāpēc lietojumprogrammas funkcionāļos nav jānorāda procesa makro.

Piemēram, direktoriju atbilstība ir šāda:

- api/mod.rs failā esošais pub mod pub_api tiek atklāts kā maršrutu modulis gen::pub_api
- api/auth.rs failā esošais pub async fn signin tiek atklāts kā saskarne šajā grupējumā

Parametri sintakses analīzes posmā tiek automātiski nošķirti pēc tipa:

- Ietvara primitīvie tipi un rokturi, tostarp &Ctx, SetCookie, SetHeader un StreamTx, netiek iekļauti priekšgala parametru sarakstā.
- Ekstraktori tiek deklarēti vienoti ar Ext, piemēram, Ext(user): Ext<AuthUser>; lietojumprogrammas tipi tiek rakstīti ar pilnu ceļu, piemēram, Ext<hio_srv_mw::Ip> vai Ext<hio_api_cookie::DeviceId>, un servera konteksts tos automātiski izvelk.
- Visi pārējie parametri tiek kartēti uz priekšgala izsaukuma ieejas parametriem deklarācijas secībā, un kopumā tiek pārraidīti ar icode kodējumu.

Lietojumprogrammas funkcionāļa rakstīšanas piemērs:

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

// Vienkāršs izsaukums: ja nav nepieciešams pielāgots kļūdu tips, otro ģenerisko parametru var izlaist
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Pielāgots ekstraktors un stingri tipēta lietojumprogrammas kļūda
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

// Atbildes galvenes rakstīšanas saskarne: ja parakstā ir SetCookie vai SetHeader, ģenerētajā kodā writes_head tiek atzīmēts kā true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Atgriež pārbaudes koda statusa kodu ar nepieciešamības gadījumā pievienotu challenge datu lādiņu
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Lietojumprogrammas kļūdas ar ? tiek automātiski pārveidotas par stingri tipētām kļūdu kadriem
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Servera straumju izspūde: ar StreamTx tiek nepārtraukti nosūtīti elementi
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Ja klients pārtrauc savienojumu, send atgriež kļūdu; izsaukums nekavējoties iziet un atbrīvo augšupējos uzdevumus
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktori un vienas partijas kešatmiņa

Visi paralēlie izsaukumi vienā partijā koplieto pieprasījuma kontekstu Ctx. Pēc tam, kad pielāgots ekstraktors īsteno Extract, tas tiek kešatmināts pavediena lokālajā kontekstā pēc TypeId, tādējādi novēršot vairāku paralēlu apakšizsaukumu atkārtotu pieteikšanās statusa vai datubāzes datu meklēšanu.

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
      // Nekavējoties pārtrauc pašreizējo apakšizsaukumu, izmantojot ietvara statusa kodu
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Galvenes rakstīšanas barjera un paralēla izpilde

HTTP atbildes galvenes ir jānosūta pirms pirmā atbildes ķermeņa bloka, pretējā gadījumā serveris vairs nevar nosūtīt Set-Cookie.

Koda ģenerators, pamatojoties uz lietojumprogrammas funkcionāļa parakstu, ģenerē RpcHandler::writes_head(&self, func_id: u32) -> bool. Serveris atbilstoši tam, vai partijā ir galvenes rakstīšanas izsaukumi, pārslēdz izvades režīmu:

- Ja parastajā partijā nav galvenes rakstīšanas saskarņu, ārējā starpviela pēc galvenes uzrakstīšanas nekavējoties nosūta HTTP atbildes galvenes, bet apakšizsaukumi tiek izpildīti paralēli un kadri rakstīti atpakaļ pabeigšanas secībā.
- Ja partijā ir iekļautas galvnes rakstošās saskarnes, visi apakšizsaukumi joprojām tiek sākti vienlaikus, taču HTTP atbildes galvenes netiek izsūtītas, līdz visas galvnes rakstošās saskarnes ir pabeigtas; parasto izsaukumu rāmji, kas pabeigti agrāk, tiek pagaidām saglabāti atmiņas buferī, bet, kad pēdējā galvnes rakstošā saskarne ir pabeigta vai priekšlaicīgi pārtraukta, atbildes galvenes tiek apvienotas un nekavējoties izsūtītas, pēc tam buferis tiek iztukšots un atsākta tieša straumes izvade.

### Maršrutēšana, starpprogrammatūra un palaišana

Maršrutēšanā tiek izmantota ķēdes veida ģenerisko konfigurācija, kas atbalsta gan parasto HTTP maršrutu, gan grupu partiju apstrādes maršrutu līdzāspastāvēšanu; visi maršruti un starpprogrammatūras tiek kompilācijas laikā kombinēti monomorfizētā veidā, bez dinamiskas izplatīšanas izmaksām. Slāņi reģistrācijas secībā tiek ietverti no iekšpuses uz āru, un vēlāk reģistrētie slāņi atrodas ārpusē un saņem pieprasījumus pirmie.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Publiskā grupa: ierīces identifikatora sīkdatnes starpprogrammatūras pievienošana
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autentifikācijas grupa: pēc vajadzības var pievienot neatkarīgu starpprogrammatūru un pēc tam iekļaut to galvenajā maršrutā
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Parasts HTTP maršruts
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Publiskā ārējā starpprogrammatūra
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Ierīces sīkdatnes starpdomēnu pieprasījumiem ir skaidri jāiespējo pieteikšanās informācijas nodošana
        .with_credential(true)
        // Captcha atkārtota mēģinājuma galvene ir skaidri jāatļauj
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

Zemākā līmeņa hio_srv::Server nodrošina skaidrus vadītāja ieejas punktus Server::on(core, addr) un Server::with_listener(listener); iespējojot h3 funkcionalitāti, ar with_alt_svc un serve_h3(app, h3_cfg) vienā un tajā pašā ostā var vienlaikus apkalpot HTTP/1.1, HTTP/2 un HTTP/3, izmantojot vienu un to pašu maršrutu, starpprogrammatūru un izslēgšanas atzīmi.

### Starpprogrammatūra un pieprasījumu rīki

Atsaucoties uz [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) un [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), ir izstrādātas pavedienam lokālas starpprogrammatūras un ekstraktori. Ierīces sīkdatni nodrošina `hio_api_cookie`, vispārīgo HTTP starpprogrammatūru — `hio_srv_mw`, bet captcha pieteikšanās informāciju — `hio_api_captcha`:

- CookieI: tiek izmantota tikai viena i sīkdatne, kuras vērtība ir 16 baitu ierīces identifikators pie fiksēta garuma 4 rakstzīmju izdošanas datuma; ja tā trūkst vai ir nederīga, tiek ģenerēti nejauši baiti, kodēti base64url un nosūtīti lietotājam. Atribūti ir HttpOnly, Secure, Path=/ un Partitioned, bet derīguma termiņš ir ierobežots ar 400 dienām.
- Automātiska atjaunošana: ja izdošanas datums pārsniedz noklusējuma aptuveni divpadsmit dienu atjaunošanas intervālu vai atrodas nākotnē, tiek atkārtoti nosūtīta tā pati i sīkdatne un atjaunināts izdošanas datums; pieprasījumi intervāla laikā nenosaka atbildes galvenes. Malas starpniekserveris izmanto pirmos 22 rakstzīmes kā stabilu maršrutēšanas atslēgu.
- Domena politika: pēc noklusējuma tiek izmantots CookieDomain::AUTO_TLD, lai no pieprasījuma Host izdalītu pēdējo domēna līmeņa atzīmi (atzīmju skaitu var pielāgot ar with_tld_level); tiek atbalstīti arī CookieDomain::fixed fiksēta domēna norādīšanai un CookieDomain::HOST_ONLY darbībai tikai ar pašreizējo Host.
- RealIp: pēc noklusējuma starpniekservera pieprasījuma galvenes netiek uzticētas; izsaucot .trusted(), klienta reālā adrese tiek noteikta prioritārā secībā: CF-Connecting-IP, X-Real-IP, X-Forwarded-For. Ja atbilstoša galvene nav atrasta vai uzticība nav iespējota, tiek izmantota savienojuma pretējās puses adrese.
- CaptchaToken: nolasīt atkārtota mēģinājuma pieprasījuma galvenē c ietverto base64url captcha pieteikšanās informāciju un ievietot to kontekstā, lai saskarne varētu to pārbaudīt.
- Cors: atbalsta CorsOrigin::Any, CorsOrigin::Echo un CorsOrigin::Fixed; automātiski bloķē OPTIONS priekšpārbaudes pieprasījumus un atgriež 204; pēc noklusējuma tiek atļauta tikai content-type, bet captcha galvene tiek pievienota ar allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: starpprogrammatūras posmā pārbauda pieprasījuma ķermeņa baitu garuma robežu; pārsniedzot to, tiek atgriezta kļūda 413 Payload Too Large.
- TraceLog: ja ir iespējots attiecīgais Info žurnāla mērķis, reģistrē katra pieprasījuma metodi, ceļu, statusa kodu, pretējās puses adresi un izpildes ilgumu mikrosekundēs.

## Līnijas protokols un statusa kodi

### Pieprasījumu un atbilžu rāmju sadalīšana

Pieprasījuma metode ir fiksēta kā PUT, bet pieprasījuma ķermenis ir viens ar icode kodēts CallLi:

- id_li: izsaukumu secības numuru saraksts; tajā pašā partijā numuri neatkārtojas
- func_li: funkciju enumerācijas numuru saraksts
- arg_li: attiecīgo ieejas parametru ar icode kodēto baitu saraksts

Atbildē tiek atgriezta HTTP 200, un HTTP/1.1 Transfer-Encoding: chunked vai HTTP/2 un HTTP/3 DATA straumes iekšienē tiek izmantota skaidra garuma rāmju sadalīšana, kuras parsēšana nav atkarīga no transporta slāņa pakotņu robežām:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dažādi call_id tajā pašā partijā tiek pierakstīti atpakaļ pēc faktiskās pabeigšanas secības; servera straumju saskarne vienam un tam pašam call_id secīgi nosūta vairākus StreamItem rāmjus, bet beigās nosūta StreamEnd vai kļūdas rāmi. Ja call_id ir 0, tas norāda uz partijas līmeņa ierāmējuma kļūdu, piemēram, visas partijas dekodēšanas neveiksmi, pārāk lielu skaitu vai apjomu.

### Statusa kodu definīcijas

Zemākajā līmenī viena izsaukuma statusu izsaka ar u8, un ierāmējums rezervē šādu semantiku:

- Ok: viena parametra izsaukums ir izdevies; slodze ir atgrieztās vērtības icode baiti
- StreamItem: straumēta viena datu ieraksta nosūtīšana; slodze ir ieraksta tipa icode baiti
- StreamEnd: straumētas nosūtīšanas normāla pabeigšana; slodze ir tukša
- Err: lietojumprogrammas līmeņa kļūda; slodze ir saskarnes kļūdas tipa icode baiti
- Captcha: nepieciešama cilvēka un mašīnas atšķirības pārbaude; slodze ir opcionāli captcha izaicinājuma dati
- NeedSignin: lietotājs nav pieteicies vai pieteikšanās sesija ir beigusies
- NoPermission: nepietiekamas tiesības
- RateLimit: aktivizēts ātruma ierobežojums
- MissFunc: funkcijas numurs neeksistē vai ir izņemts no lietošanas
- ArgsInvalid: pieprasījuma ķermeņa, ieejas parametru vai captcha pieprasījuma galvenes dekodēšana ir neizdevusies
- BatchLimit: vienas partijas izsaukumu skaits vai slodzes apjoms pārsniedz robežu
- Internal: servera negaidīta iekšēja kļūda
- MiddlewareErr: starpprogrammatūra atteica vai izpilde neizdevās

### Captcha atkārtota mēģinājuma mehānisms

Ja vairāki vienlaicīgi apakšizsaukumi vienlaikus izraisa Captcha, priekšpuse neveido apvienotu captcha uznirstošo logu, bet katram call_id neatkarīgi izraisa lietotāja reģistrēto asinhrono captcha funkciju; pēc pieteikšanās informācijas iegūšanas tiek atsevišķi nosūtīts atkārtots PUT pieprasījums, un base64url pieteikšanās informācija tiek piegādāta serverim ar HTTP pieprasījuma galveni c.

## Koda ģenerēšana un pakāpeniska attīstība

### Skenēšana un komandrindas parametri

Komandrindas rīks, izmantojot clap_args, parsē parametrus un skenē norādītajā avotkoda direktorijā esošos publiskos moduļus un funkcijas:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicionālais parametrs: Rust API avotkoda direktorijas ceļš (kas satur mod.rs vai lib.rs)
- --rs: ģenerēto Rust enumerāciju, maršrutu saistījumu un izplatītāju izvades direktorija
- --js：ģenerētā frontenda kodējuma/dekodēšanas, saskarnes funkciju un tipu deklarāciju izvades direktorija
- --runtime：ģenerētajā kodā importētā frontenda laika izpildes ceļš; noklusējuma vērtība ir ./_.js
- --icode-pkg：ģenerētajā kodā importētā icode pamata laika izpildes pakotnes nosaukums; noklusējuma vērtība ir @i18n.site/icode
- --bigint-type：norādītos tipa aliasus attēlot kā BigInt kodējumu/dekodējumu (u64n vai i64n); atbalstīta atdalīšana ar komatiem vai atkārtota norādīšana

### Pieauguma stabila enumerāciju un ieejas parametru struktūru ģenerēšana

Ikreiz skenēšanas laikā vispirms tiek lasītas jau esošās ģenerētās failu versijas, un esošie numuri tiek izlīdzināti pēc funkciju pilnajiem nosaukumiem; jaunām funkcijām numuri tiek piešķirti secīgi, bet izdzēstas funkcijas numuri tiek saglabāti komentāros un vairs nekad netiek atkārtoti izmantoti. Ja vēlāk tiek atjaunota funkcija ar tādu pašu nosaukumu, tiek turpināta tās sākotnējā numura izmantošana, tādējādi nodrošinot iepriekšējo un nākamo versiju protokolu saderību pelēkās izvietošanas un karstās pārstartēšanas laikā:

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

Darbības funkciju ieejas parametriem, izņemot ietvara parametrus, tiek automātiski piemēroti šādi noteikumi:

- Ja nav neviena darbības parametra, tiek tieši nosūtīts tukšs lietderīgais slodzes bloks, un papildu struktūra netiek ģenerēta.
- Ja vienīgais darbības parametrs pats par sevi ir lietotāja definēta struktūra, šī struktūra tiek izmantota tieši.
- Vienam skalāram, konteinera vai enumerācijas ieejas parametram, kā arī funkcijām ar vairākiem parametriem ģenerētajā failā automātiski tiek izveidota slēpta ieejas parametru struktūra, kas satur icode metadatu pēdējo piezīmi. Tas nākotnē ļauj pievienot izvēles parametrus beigās, neizjaucot saderību ar vecajiem klientiem.
- Ja darbības funkcija pieņem parametrus kā &str vai &[u8], ģenerētā ieejas parametru struktūra automātiski satur dzīvescikla parametrus un dekodē, bez kopēšanas aizņemot datus no pieprasījuma bufera; beigu daļā esošie secīgie Option parametri automātiski tiek papildināti ar icode noklusējuma vērtības marķieriem.

### Tipu sasniedzamības izsekošana un validācija

Skenētājs, sākot no katras maršruta saskarnes atklātās saknes tipa, seko ieejas parametriem, atgriešanas vērtībām, StreamTx ierakstiem un darbības kļūdām, lai izsekotu starpmoduļu un darba telpu atsauces uz lietotāja definētām struktūrām, enumerācijām un tipa aliasiem:

- Ģenerē tikai tos tipus, kas faktiski sasniedzami caur saskarni; iekšējās privātās datu struktūras netiek atklātas frontendam.
- Ģeneriskās struktūras tiek izvērstas, izmantojot saskarnes faktiskos parametrus; type aliasi tiek automātiski caurspīdīgi attēloti.
- Sinhronizēt laukos norādītās skip un konstantās default īpašības; ja noklusējuma vērtība satur sarežģītu izteiksmi, ko nevar novērtēt statiskajā pusē, skenēšanas laikā tiek ģenerēta kļūda.
- Integru tipiem, kuriem nepieciešama pilna sešdesmit četru bitu precizitāte, ar --bigint-type var norādītos aliasus attēlot kā BigInt kodējumu/dekodējumu, tādējādi izvairoties no pārlūkprogrammas dubultās precizitātes ar peldošu komatu precizitātes zuduma.
- Ja sasniedzamiem lietotāja definētajiem tipiem trūkst icode Encode vai Decode izveduma, skenēšanas laikā tiek tieši noteikts faila ceļš un ģenerēta kļūda.

### JS izstrādājuma struktūra un komentāru pārraide

Atsaucoties uz [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) statiskās kompilācijas stilu, frontenda koda ģenerēšana tiek realizēta ar tīru Rust, neizmantojot saimniekprogrammas Node vai Bun laika izpildes atkarības:

- Struktūras un tuple tiek izteikti kā kompakta pozīciju masīva; kompilācijas laikā atkārtoti izmantotie natīvie kombinatori tiek izdalīti kopīgajos _e.js un _d.js failos, bet vienas līnijas signatūras tipi tiek automātiski atkārtoti eksportēti un atkārtoti izmantoti, sadarbojoties ar pakotētāju pēc vajadzības veicot koka apgriešanu.
- Struktūrām tiek sinhroni ģenerēti lauku indeksu konstantu objekti, kas atbalsta gan masīvu dekonstrukciju, gan lauku piekļuvi pēc nosaukuma, izmantojot indeksa konstantes, un saglabā nulles objekta ietīšanas izmaksas.
- Enumerācijas bez lietderīgās slodzes tiek pārvērstas par nosauktiem veselu skaitļu konstantu objektiem; enumerācijas ar lietderīgo slodzi tiek pārvērstas par atpazīstamiem tipleu apvienojumiem, bet darbības kļūdu enumerācijas un struktūras tiek automātiski piesaistītas attiecīgajam izsaukuma kļūdu dekodētājam.
- Katrs saskarnes fails importē pamata izsaukuma primitīvus no ./_.js un automātiski piesaista funkcijas numuru, ieejas parametru kodētāju, izejas parametru dekodētāju un kļūdu dekodētāju.
- Sinhroni tiek izveidoti arī pilni .d.ts deklarāciju faili, izmantojot TypeScript nosauktos tipleus, lai saglabātu visus lauku nosaukumus, lauku indeksu konstantu tipus un enumerācijas variantu definīcijas.
- No Rust sākotnējā koda tiek izcelti dokumentācijas komentāri un automātiski pārraidīti uz ģenerētajiem .js un .d.ts failiem, pievienojot tos funkcijām, parametriem, struktūrām, laukiem un enumerācijas variantiem.

## Frontenda ergonomika

### Laika izpildes konfigurācija

Frontenda laika izpildes failā ./_.js tiek eksportēti State, StatusError un šādi vides konfigurācijas āķi:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Iestatīt saskarnes bāzes adresi vai maršruta prefiksu
setBase('/api')

// Pēc izvēles: pielāgot grupēšanas augšējo robežu (noklusējuma vērtība — ne vairāk kā 64 ieraksti un 256 KiB vienā grupā)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Reģistrēt asinhronās verifikācijas koda uznirstošās logikas loģiku; ikreizēja aktivizēšana izraisa atsevišķu izsaukumu, kas netiek apvienots ar citiem
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Reģistrēt globālo statusa kodu āķi; atgrieztā vērtība var tikt izmantota abonēšanas pārtraukšanai
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Darbības izsaukumi un automātiskā grupēšana

Ģenerētās frontenda funkcijas darbojas tāpat kā parastās asinhronās funkcijas; laika izpildes laikā tiek uzturēta pēc maršruta organizēta gaidošo pieprasījumu rinda, un pēdējā izvēles parametrā var norādīt signal un headers:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Vienā notikumu ciklā uz to pašu maršrutu nosūtītie izsaukumi ar mikro uzdevumiem tiek automātiski apvienoti vienā PUT pieprasījumā
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Laukus var piekļūt, izmantojot dekonstrukciju vai struktūras indeksa konstantes, bez papildu ietveroša objekta
const [uid, name] = user
console.log(uid, name, user[User.name])

// Stipri tipēti darbības kļūdas tiek automātiski dekodēti un pēc tam izraukti
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Parole ir nepareiza')
  }
}

// Servera straumētas izspūdes atgriež AsyncIterable un atbalsta AbortSignal aktīvu pārtraukšanu
const ac = new AbortController()
for await (const chunk of complete('Sveiki', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Grupēšanas un tiešās nosūtīšanas noteikumi:

- Viena izsaukuma pieprasījumi uz to pašu maršrutu tiek pievienoti rindai, un, tiklīdz parādās pirmais ieraksts, tiek izpildīts mikro uzdevums, lai vienoti nosūtītu visus; kad rindas ierakstu skaits vai kodēto baitu apjoms sasniedz ierobežojumu, pieprasījums tiek nekavējoties nosūtīts agrāk.
- Atkārtoti izsaukumi ar verifikācijas koda pieprasījuma galveni c, pārāk lieli lietderīgās slodzes bloki, kuru apjoms pārsniedz grupējuma baitu slieksni, un servera straumēšanas izsaukumi automātiski apiet grupēšanas rindu un neatkarīgi izraisa PUT pieprasījumus, lai frontenda atcelta straumēšanas pieprasījuma dēļ netiktu nejauši pārtraukti tajā pašā grupā esošie īsie izsaukumi.

## Dinamiska sertifikātu kešatmiņa

Daudzu domēnu TLS un QUIC scenārijiem tiek nodrošināta sertifikātu ielādes saskaņa un viena kodas nebloķējoša kešatmiņa:

- Atsaistīta glabāšanas adaptācija: hio_cert_trait::CertLoader neprasa Send ierobežojumu, un apakšējā slānī var tieši izmantot pavedienam lokālu savienojumu puli; load pieņem izvēles SNI (ja SNI nav, var atgriezt CertScope::Default) un atbalsta Exact un Wildcard diapazonus.
- Vienlaicīga apvienošana un izmešana: hio_cert::CertStore tiek koplietota, izmantojot viena kodas Rc; vienlaikus saņemti tā paša domēna aukstās ielādes pieprasījumi tiek apvienoti vienā atgriezeniskajā pieprasījumā un pakļauti laika limitam; tiek atbalstītas S3-FIFO un LRU izmešanas stratēģijas, tukšu rezultātu un kļūdu negatīvā kešatmiņa, kā arī fona periodiska tīrīšana.
- Droša novecojušu sertifikātu dzēšana: konstatējot novecojušu sertifikātu, CertLoader::remove tiek pārsūtīts ExpiredCert, kas satur lapas sertifikāta SHA-256 īsumu, tādējādi izvairoties no jauna sertifikāta nejaušas dzēšanas vienlaicīgas atjaunināšanas scenārijos.
- Protokolu starpdaļēja atkārtota izmantošana: tas pats CertStore ar resolve_tcp un resolve_quic atbilstoši konfigurētajiem ALPN sarakstiem ģenerē un kešatmiņā saglabā TCP un QUIC servera konfigurācijas, kā arī īsteno SniResolve saskarni, lai tieši pieslēgtos TLS rokasspiedienam.

## Eleganta izslēgšana un pārstartēšana bez pārtraukumiem

### Izslēgšanas signāls un savienojumu iztukšošana

Serveris, izmantojot hio_signal::ShutdownFlag (Server::with_shutdown_flag vai fasādes Server::with_ctrl_c), seko pārtraukšanas un izbeigšanas signāliem:

- Saņēmis signālu, nekavējoties pārtrauc pieņemt jaunus savienojumus, modina neaktivizētus ilgos savienojumus un tos aizver; vienlaikus aktīvajiem HTTP/2 un HTTP/3 savienojumiem tiek nosūtīti GOAWAY rāmji, informējot klientus par migrāciju。
- Gaida, līdz nebeigtie pieprasījumi un aktīvās straumes dabiski pabeidzas drain_timeout intervālā; pēc laika apmaksas atlikušie savienojumi tiek secīgi atbrīvoti un process tiek izbeigts。

### Linux karstā restartēšana sadarbībā ar systemd

Linux arhitektūrai ar neatkarīgu notikumu cilpu katram kodolam, hio_restart un hio_quic_dcid kopīgi nodrošina karsto restartēšanu bez pakotņu zudumiem:

- Kodola slodzes sadale un TCP migrācija: katrs darba kodols klausās portā, izmantojot SO_REUSEPORT; Linux sistēmā KernelRouter izveido kopīgu kartēšanas tabulu un piesaista BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); kad jaunā instance ir gatava, tiek pārslēgta active_gen paaudze, lai jaunie savienojumi nonāktu jaunajā procesā, un, izmantojot net.ipv4.tcp_migrate_req, tiek migrēti rokasgrābas savienojumi, kas vēl nav izņemti ar accept。
- QUIC maršrutēšana, balstīta uz DCID: QUIC serveris magiskā skaitļa versiju, paaudzes numuru un darba kodola numuru iekodē mērķa savienojuma identifikatorā DcidRoute; pārejas intervālā eBPF programma nosūta ilgās galvas rokasgrābas pakotnes jaunajai paaudzei, bet īsās galvas datu pakotnes ar veco paaudzi nosūta atpakaļ uz atbilstošo kodolu vecajā procesā, kas, izsniedzot HTTP/3 GOAWAY, vada klientus uz migrāciju。
- systemd sadarbības process: servisa vienība izmanto Type=notify režīmu, un SdNotify paziņo systemd par Ready, Reloading un Stopping stāvokļiem; pēc tam, izmantojot Unix domēna ligzdu, tiek nodoti BPF kartēšanas tabulas faila desriptori un tikai tad vecajai instancei tiek paziņots par iztukšošanu。
- Rezerves risinājums izstrādes mašīnās un ierobežotās vidēs: macOS sistēmās vai vidēs, kurām trūkst CAP_BPF vai CAP_NET_ADMIN atļauju, tiek automātiski pārslēgts uz Unix domēna ligzdas SCM_RIGHTS (handoff_listener) izmantošanu, nododot klausīšanās faila desriptorus, un savienojumi tiek iztukšoti, izmantojot GOAWAY。
