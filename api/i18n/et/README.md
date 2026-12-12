# hio_api

Ühtlustatud HTTP (HTTP/1.1, HTTP/2, HTTP/3), dünaamilise sertifikaadivahemälu ja voogedastusega partii töötlemise raamistik, mis põhineb hio tööjoonepõhisel asünkroonsele käituskeskkonnale ja [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) veergulisel binaarkodeerimisel.

RPC-päringud kasutavad ühtselt PUT-meetodit; sisend, väljund ja ärivigad kodeeritakse icode'iga. Üksik päring toetab mitut paralleelset kutset ja serveri voogedastust ning genereerib puhtalt kokkulepetel põhineva null-makro skaneerimise abil automaatselt inkrementaalseid enumereerimisi ja brauseripoolseid kutsemoduule.

## Disainieesmärgid

- Mitmeprotokollilise serveri ühtlustamine: vaikimisi pakutakse HTTP/1.1-d, omaduste põhjal aktiveeritakse vajadusel TLS, HTTP/2 ning täielikult isearendatud QUIC ja HTTP/3; väljapoole eksponeeritakse ühtlane marsruudi- ja voogedastusvastuse abstraktsioon.
- Tööjoonepõhine null-lukustusega arhitektuur: jätkatakse hio mudelit, kus igal tuumal on oma sündmustetsükkel; soojal teel ei kasutata tuumadevahelisi lukke, aatomoperatsioone ega dünaamilist jaotamist ja pakendamist; vahetarkvaraahel monomorfiseeritakse kompilatsiooni ajal.
- Rühmitatud partii töötlemine ja mitmevooguline edastus: marsruudile saab kinnitada iseseisvat vahetarkvara; sama marsruudi paralleelsed kutsed pakitakse üheks PUT-päringuks, server täidab need paralleelselt ja kirjutab vastused valmimisjärjekorras tagasi selgesõnaliste jaotusraamide kaudu; toetatakse samuti ühe kutse korral serveri pidevat voogedastust.
- Pealkirjade kirjutamise tõkemehanism: koodigeneraator skaneerib kompilatsiooni ajal liidese allkirja, et kontrollida, kas selles esineb SetCookie või SetHeader, ning genereerib RpcHandler::writes_head. Server viivitab vastuse pealkirjade saatmisega kuni kõigi pealkirju kirjutavate kutsete lõpuleviimiseni, seejärel saadab kõik pealkirjad korraga ja jätkab voogedastust.
- Ühetuumaline lukustamata dünaamiline sertifikaadivahemälu: laadib SNI põhjal vajalikud sertifikaadid ning ühendab paralleelsed päringud; toetab mähkmärgi jagamist ja aegumise järelkäivitust; sama vahemäluinstants väljastab ALPN-i järgi eraldi TCP- ja QUIC-serveri konfiguratsioone.
- Puhtalt kokkulepetel põhinev null-makro koodigeneratsioon: skaneerib Rusti süntaksianalüüsi abil kokkulepitud katalooge ja avalikke asünkroonseid funktsioone, hoiab järjepidevalt uuendatavat numbritega funktsioonide enumereerimist ja jaoturit (numbrid ei korrata kunagi) ning genereerib [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) standardi kohaselt vajaduspõhise puukärpimisega JS-moduule ja täielikud tüüpideklaratsioone.
- Tundmatu automaatne partiiühendamine ja kontrollkoodi taaskatse: brauseri käituskeskkond täitab marsruudi järgi mikroülesandeid ning ühendab need automaatselt; serveri voogedastuskutsed saadetakse eraldi ja neid saab tühistada. Kontrollkoodi olekukoodi korral akne ei ühendata, vaid kutsed saadetakse igaüks eraldi uuesti ning autentimisandmed edastatakse tagasi päringupealkirjaga.
- Katkestusteta taaskäivitus ja elegantne väljalülitamine: integreeritakse ShutdownFlag signaal, mis tühjendab ootel ülesanded; Linuxi jaoks pakutakse systemd-ga koos kasutatavat null-pakettidekaotusega sooja taaskäivituse protsessi, mis hõlmab TCP-migreerimist ja DCID-kodeeringul põhinevat QUIC-tuumamarsruutimist.

## Moodulite jaotus

api kataloog säilitab ainult ülemise taseme RPC-vahendid:

- api/core (hio_api_core): icode-põhine voogedastusega partii töötlemise tuum, mis määratleb selgesõnalised vastuse jaotusraamid, State olekukoodid, Ctx päringukonteksti ja atribuutide lugemise, sama partii tuletajate vahemälu, RpcHandler::writes_head pealkirjade kirjutamise tõkke ning StreamTx.
- api/cookie (hio_api_cookie): seadme Cookie vahetarkvara ja DeviceId tuletaja; üks i Cookie kannab fikseeritud pikkusega identifikaatorit ja väljastamiskuupäeva.
- api/captcha (hio_api_captcha): kontrollkoodi taaskatse autentimisandmete tuletaja, mis dekodeerib c-pealkirjas oleva täitmata base64url-i.
- api/gen (hio_api_gen / hio-api-gen): Rusti süntaksi skaneerimise ja koodigeneratsiooni käsureatööriist, mis parseerib parameetreid clap_args abil ning toodab inkrementaalselt stabiilse Func enumereerimise, serverijaoturi, esipoolse kodeerimis-dekodeerimise moduuli ja tüüpideklaratsioone.
- api/js: brauseripoolne käituskeskkonna _.js, mis pakub mikroülesannete automaatse partiiühendamise järjekorda, voogedastusega jaotusraamide dekodeerimist, kontrollkoodi iseseisvat taaskatset ja olekukoodi haakepunkte.

## Tagapoolne ergonoomika

### Puhtalt kokkulepetel põhinev null-makro liidese määratlus

Võrreldes [hpc](https://github.com/i18n-site/hpc) kataloogikokkulepet: skaneeritakse root-kataloogi avalikke alammoduule, mis vastavad marsruudirühmadele; alammodulites olevad avalikud asünkroonsed funktsioonid eksponeeritakse otse liidestena, ilma et ärifunktsioonidele oleks vaja protseduurimakrosid märgistada.

Näiteks on kataloogide kaardistamine järgmine:

- api/mod.rs failis olev pub mod pub_api eksponeeritakse marsruudimoodulina gen::pub_api
- api/auth.rs failis olev pub async fn signin eksponeeritakse selle rühma liidesena

Parameetrid eristatakse süntaksianalüüsi etapis automaatselt tüübi järgi:

- Raamistiku primitiivid ja käepidemed, sealhulgas &Ctx, SetCookie, SetHeader ja StreamTx, ei sisaldu esipoolse kutse parameetrite loendis.
- Tuletajad deklareeritakse ühtselt Ext-ga, näiteks Ext(user): Ext<AuthUser>; äritüübid kirjutatakse täieliku teekonnaga, näiteks Ext<hio_srv_mw::Ip> või Ext<hio_api_cookie::DeviceId>, ning serveri kontekst tuletab need automaatselt.
- Ülejäänud parameetrid kaardistatakse deklareerimisjärjekorras esipoolse kutse sisendparameetriteks; tervikuna edastatakse need icode kodeerimise abil.

Ärifunktsiooni kirjutamise näide:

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

// Üheargumendiline kutse: kui kohandatud veatüüpi ei vaja, jätke teine generiiline parameeter välja
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Kohandatud tuletaja ja tugevalt tüüpitud äriviga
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

// Vastuse pealkirja kirjutamise liides: kui allkirjas esineb SetCookie või SetHeader, märgistatakse genereeritud koodis writes_head väärtusega true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Kontrollkoodi olekukoodi tagastamine koos valikulise challenge koormusega
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Ärivigad teisendatakse ? abil automaatselt tugevalt tüüpitud vearaamiks
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Serveri voogedastus: saadetakse StreamTx kaudu järjepidevalt üksusi
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kliendi ühenduse katkemisel tagastab send vea; ülesanne lõpetatakse kohe ja vabastatakse ülemine ülesanne
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Tuletajad ja sama partii vahemälu

Sama partii paralleelsed kutsed jagavad päringukonteksti Ctx. Kui kohandatud tuletaja implementeerib Extract-i, salvestatakse see sama partii jooksul TypeId järgi tööjoonepõhisesse konteksti, et vältida mitme paralleelse alamkutse korral sisselogimise oleku või andmebaasi korduvat pärimist.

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
      // Katkesta käesolev alamkutse otse raamistiku olekukoodiga
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Pealkirjade kirjutamise tõke ja paralleelne täitmine

HTTP vastuse pealkirjad peavad saatma enne esimest vastuse keha fragmenti, vastasel juhul ei saa server enam saata Set-Cookie.

Koodigeneraator loob ärifunktsiooni allkirja põhjal RpcHandler::writes_head(&self, func_id: u32) -> bool; server vahetab väljundrežiimi sõltuvalt sellest, kas partii sisaldab pealkirja kirjutavaid kutseid:

- Kui tavaline partii ei sisalda pealkirja kirjutavaid liideseid, kirjutab väline vahetarkvara pealkirjad kohe valmimisel ning saadab HTTP vastuse pealkirjad välja; alamkutsed täidetakse paralleelselt ja raamid kirjutatakse tagasi valmimisjärjekorras.
- Kui partii sisaldab kirjutamispäise liideseid, käivitatakse kõik alamkutsed endiselt paralleelselt, kuid HTTP vastuse päiste edastasemist lükatakse edasi, kuni kõik kirjutamispäise liidesed on lõpetanud. Varakult lõpetatud tavaliste kutsede kaadrid salvestatakse ajutiselt mälupuhvrisse; viimase kirjutamispäise liidese lõpetamisel või ennetähtaegsel väljumisel ühendatakse vastuse päised, saadetakse need kohe ning seejärel tühjendatakse puhver ja taastatakse otsevoog edastus.

### Marsruudid, vahetarkvara ja käivitamine

Marsruudid kasutavad ahelal põhinevat üldist koostamist, mis toetab nii tavaliste HTTP-marsruutide kui ka rühmitatud partii-marsruutide koosolekut. Kõik marsruudid ja vahetarkvara koostatakse kompilatsiooni ajal ühekordseks instantsiks, ilma dünaamilise jaotuse lisakuluta. Kihid pakitakse registreerimisjärjekorras seestpoolt väljapoole; hiljem registreeritud kihid asuvad välisemal tasemel ja saavad päringu esimesena.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Avalik rühm: seadme identiteedi küpsise vahetarkvara kinnitamine
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autentimisrühm: vajaduse korral saab kinnitada eraldi vahetarkvara ja seejärel ühendada selle põhimarsruudiga
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Tavaline HTTP-marsruut
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Avalik väliskihi vahetarkvara
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Seadme küpsise CORS-i jaoks tuleb volitused selgesõnaliselt lubada
        .with_credential(true)
        // Kontrollkoodi taaskatse päist tuleb selgesõnaliselt lubada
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

Alamtasandi hio_srv::Server pakub selgesõnalisi käivitamispunkte Server::on(core, addr) ja Server::with_listener(listener). Kui h3 funktsionaalsus on lubatud, saab with_alt_svc ja serve_h3(app, h3_cfg) abil teenindada samal pordil korraga HTTP/1.1, HTTP/2 ja HTTP/3, kasutades samu marsruute, vahetarkvara ja lõpetamismärki.

### Vahetarkvara ja päringutööriistad

Vt [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ja [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), mis on tuletatud lõimeliseks vahetarkvaraks ja tuletajaks. Seadme küpsise pakub `hio_api_cookie`, üldine HTTP vahetarkvara `hio_srv_mw` ja kontrollkoodi volitused `hio_api_captcha`:

- CookieI: kasutatakse ainult üht i-küpsist, mille väärtuseks on kuusteist baiti seadme identiteeti ja kindla pikkusega neli märgi pikkune väljastamiskuupäev. Kui see puudub või on ebaõige, genereeritakse juhuslikud baidid, kodeeritakse need base64url vormingusse ja saadetakse välja. Omadused on HttpOnly, Secure, Path=/ ja Partitioned ning kehtivusajaks seatakse maksimaalselt neli sada päeva.
- Automaatne uuendamine: kui väljastamiskuupäev ületab vaikimisi umbes kaksteist päeva pikkust uuendusintervalli või asub tulevikus, saadetakse sama i uuesti ja uuendatakse väljastamiskuupäeva. Intervalli jooksul tehtud päringutele vastusepäiseid ei kirjutata. Servaproksi võtab stabiilseks marsruudi võtmeks esimesed 22 märki.
- Domeenipoliitika: vaikimisi kasutatakse CookieDomain::AUTO_TLD-i, mis eraldab päringu Host-päisest viimase peamise domeenimärgi (märgiste arvu saab muuta with_tld_level abil). Samuti toetatakse CookieDomain::fixed-i kindla domeeni määramiseks ja CookieDomain::HOST_ONLY-i, mis kehtib ainult praeguse Host-i puhul.
- RealIp: vaikimisi ei usaldata proksi päringupäiseid. Pärast .trusted() kutsumist analüüsitakse kliendi tegelikku aadressi järjekorras CF-Connecting-IP, X-Real-IP ja X-Forwarded-For. Kui vastav päis puudub või usaldus pole lubatud, kasutatakse ühenduse vastaspoole aadressi.
- CaptchaToken: loeb taaskatse päringupäisest c base64url vormingus kontrollkoodi volituse ja süstitud selle konteksti, et liides saaks seda kontrollida.
- Cors: toetab CorsOrigin::Any, CorsOrigin::Echo ja CorsOrigin::Fixed ning blokeerib automaatselt OPTIONS-i eelkontrolli, tagastades 204. Vaikevalikul lubatakse ainult content-type; kontrollkoodi päis lisatakse allow_header(hio_api_captcha::CAPTCHA_HEADER) abil.
- BodyLimit: kontrollib vahetarkvara etapis päringukeha baitide maksimaalset pikkust. Ületamise korral tagastatakse 413 Payload Too Large.
- TraceLog: registreerib vastava Info-logi sihtmärgi lubamisel iga päringu meetodi, tee, olekukoodi, vastaspoole aadressi ja mikrosekundites mõõdetud kulu.

## Jooneprotokoll ja olekukoodid

### Päringu- ja vastusekaadrite jaotus

Päringumeetod on fikseeritud väärtusele PUT ja päringukeha sisaldab üht icode-kodeeritud CallLi:

- id_li: kutsede järjestusnumbrite loend; sama partii sees ei kordu järjestusnumbrid
- func_li: funktsioonide enumeraatorikoodide loend
- arg_li: vastavate sisendparameetrite icode-kodeeritud baitide loend

Vastus tagastab HTTP 200 ning kasutab HTTP/1.1 Transfer-Encoding: chunked või HTTP/2 ja HTTP/3 DATA-voo sees selgesõnalisi pikkusega kaadreid. Dekodeerimine ei sõltu transpordikihi pakettide jaotusest:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Sama partii erinevad call_id-d kirjutatakse tagasi tegeliku lõpetamise järjekorras. Serveri voogliidesed saadavad sama call_id jaoks järjest mitu StreamItem-kaadrit ning lõpetuseks StreamEnd-i või veakaadri. Kui call_id on 0, tähendab see partii tasandi raamistikvea, näiteks kogu partii dekodeerimise ebaõnnestumist või arvude või mahu ületamist.

### Olekukoodide määratlused

Alamtasandil kasutatakse ühe kutseseisundi esitamiseks u8-t ning raamistik järgib järgmisi tähendusi:

- Ok: üheargumendiline kutse õnnestus; kasuteguriks on tagastatud väärtuse icode-baidid
- StreamItem: voogedastatakse üks andmeüksus; kasuteguriks on üksuse tüübi icode-baidid
- StreamEnd: voogedastus lõppes normaalselt; kasutegur on tühi
- Err: rakenduskiht tagastas vea; kasuteguriks on liidese veatüübi icode-baidid
- Captcha: vajalik on inimese ja masina vahelise kontrolli kinnitamine; kasuteguriks on valikuline kontrollkoodi väljakutseandmed
- NeedSignin: kasutaja pole sisse logitud või sisselogimise olek on aegunud
- NoPermission: puuduvad piisavad õigused
- RateLimit: aktiveerus kiirusepiirang
- MissFunc: funktsioonikoodi ei eksisteeri või on see eemaldatud
- ArgsInvalid: päringukeha, sisendparameetrite või kontrollkoodi päise dekodeerimine ebaõnnestus
- BatchLimit: ühe partii kutsede arv või kasuteguri maht ületas piirangu
- Internal: serveri ootamatu sisemine viga
- MiddlewareErr: vahetarkvara keeldus või ebaõnnestus täitmise ajal

### Kontrollkoodi taaskatse mehhanism

Kui mitu paralleelset alamkutsed käivitavad korraga Captcha, ei ühenda esiruum kontrollkoodi hüpikaknaid, vaid käivitab iga call_id jaoks eraldi kasutaja registreeritud asünkroonse kontrollkoodi funktsiooni. Pärast volituse saamist saadetakse üks PUT-päring uuesti ning base64url vormingus volitus edastatakse HTTP-päise c kaudu otse serverile.

## Koodi genereerimine ja järkjärguline arendus

### Skaneerimine ja käsklusparameetrid

Käsklusriist töötleb parameetreid clap_args abil ja skaneerib määratud lähtekoodi kataloogi avalikke mooduleid ning funktsioone:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Asetusparameeter: Rust API lähtekoodi kataloogi tee (sisaldab mod.rs või lib.rs)
- --rs: genereeritud Rust-i enumeraatorite, marsruudisidemete ja jaoturite väljundkataloog
- --js: genereeritud frontendi kodeerimis-deseenkodeerimise, liidesefunktsioonide ja tüüpideklaratsioonide väljundkataloog
- --runtime: genereeritud koodis kasutatava frontendi käituskeskkonna importimise tee, vaikimisi ./_.js
- --icode-pkg: genereeritud koodis kasutatava icode põhikäituskeskkonna paketi nimi, vaikimisi @i18n.site/icode
- --bigint-type: kaardistab määratud tüübi aliasid BigInti kodeerimiseks-deseenkodeerimiseks (u64n või i64n); toetab komaga eraldamist või korduvat ülemist

### Inkrementaalse stabiilse enum'i ja sisendargumendi struktuuri genereerimine

Iga skaneerimise käigus loetakse esmalt olemasolevad generaatorifailid ja numbrid joondatakse funktsiooni täisnime järgi; uutele funktsioonidele määratakse järjekindlalt järgmised numbrid, kustutatud funktsioonide numbrid jäetakse kommentaaridena alles ja ei kasutata kunagi uuesti, kui samanimeline funktsioon hiljem taastatakse, jätkatakse algse numbri kasutamist, tagades halli käivituse ja kuumkäivituse ajal eelmiste ja järgmiste versioonide vahelise protokolli ühilduvuse:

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

Ärifunktsioonide sisendargumendid (raamistikuparameetrid välja arvatud) töödeldakse automaatselt järgmiste reeglite järgi:

- Kui äriparameetreid puudub, saadetakse otse tühi kasutaskoormus struktuuri genereerimata.
- Kui ainus äriparameeter on juba kohandatud struktuur, kasutatakse seda struktuuri otse uuesti.
- Üksikud skalaar-, konteiner- või enum-sisendargumendid ning mitme parameetriga funktsioonid põhjustavad automaatselt generaatorifailis varjatud sisendargumendi struktuuri sünteesi, et kaasata icode metaandmete lõppmärkused, võimaldades hiljem valikulisi parameetreid lõppu lisada ilma vanade klientide ühilduvust kahjustamata.
- Kui ärifunktsioon võtab parameetritena &str või &[u8], kaasab genereeritud sisendargumendi struktuur automaatselt elutsükliparameetrid ja dekodeerib nõudluspufferist nullkopeerimise teel; lõpus järjestikused Option-parameetrid varustatakse automaatselt icode vaikimissäärmärgistega.

### Tüüpide jõukohatuse jälgimine ja kontrollimine

Skanner lähtub igast marsruudist eksponeeritud liidese algtüübist ja jälgib sisendargumentide, tagastusväärtuste, StreamTx-kirjete ja ärivigade kaudu üle moodulite ja tööruumide viiteid kohandatud struktuuridele, enum'idele ja tüübi aliasidele:

- Genereeritakse ainult liidese jaoks tegelikult jõukohatavad tüübid; siseelulised privaatsed andmestruktuurid ei ole frontendile nähtavad.
- Generiilsed struktuurid lahtipakitatakse liidese tegelike argumenditüüpide järgi monoteisena; type-aliasid kaardistatakse automaatselt läbi.
- Väljade skip- ja konstantse default-attribuudid sünkroonitakse; kui vaikimissääre sisaldab keerukaid avaldisi, mida staatilisel poolel ei saa arvutada, teatab skaneerimine veast.
- Täieliku 64-bitise täpsusega täisarvutüüpide puhul toetab --bigint-type määratud aliaside kaardistamist BigInti kodeerimiseks-deseenkodeerimiseks, vältides brauseri topelttäpsusega ujukomaarvude täpsusekaotust.
- Kui jõukohasel kohandatud tüübil puudub icode Encode või Decode derive'itud implementatsioon, määrab skaneerimisfaas otse faili asukoha ja teatab veast.

### JS-tulemiste struktuur ja kommentaaride läbipaistev edastamine

Viidates [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) staatilise kompilatsiooni stiilile, realiseeritakse frontendi koodi genereerimine puhtalt Rustis, ilma et oleks vaja peremees-Node'i või Bun'i käituskeskkonna sõltuvusi:

- Struktuurid ja tuupid väljendatakse endiselt kompaktsete positsiooniliste massiividena; korduvalt kasutatavad algupäritolu kombinaatorid eraldatakse kompilatsiooni ajal jagatud _e.js ja _d.js failidesse, samade allkirjadega tüübid eksportitakse automaatselt uuesti, koostööd pakendajaga vajadusel puudutud koodi eemaldamiseks.
- Struktuuride jaoks genereeritakse sünkroonselt väljade indekseid sisaldavate konstantide objektid, mis toetavad nii massiivi dekonstruktsiooni kui ka väljade nime järgi juurdepääsu indeksi konstantide kaudu, ilma täiendava objektikapseldamise kuluta.
- Koormuseta enum'idest genereeritakse nimetatud täisarvukonstantide objektid, koormusega enum'idest aga eristatavate tuupide liidud; ärivigade enum'id ja struktuurid seotakse automaatselt vastavate kõnede veade deseenkodeerijatega.
- Iga liidesefail impordib ./_.js failist põhikõnede primitiivid ning seob automaatselt funktsiooni numbri, sisendargumendi kodeerija, väljundi dekodeerija ja vea dekodeerija.
- Samal ajal luuakse täielik .d.ts deklaratsioonifail, mis kasutab TypeScripti nimetatud tuupe, et säilitada kõik väljanimed, väljade indeksi konstantide tüübid ja enum'i variantide definitsioonid.
- Rusti lähtekoodist eraldatakse dokumendikommentaarid ja edastatakse automaatselt genereeritud .js- ja .d.ts-failides olevatele funktsioonidele, parameetritele, struktuuridele, väljadele ja enum'i variantidele.

## Frontendi ergonoomika

### Käituskeskkonna konfiguratsioon

Frontendi käituskeskkond ./_.js eksportib State, StatusError ja järgmised keskkonnakonfiguratsiooni haagfunktsioonid:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Määra liidese baas-aadress või marsruudi eesliide
setBase('/api')

// Valikuline: reguleeri partii maksimaalset suurust (vaikimisi kuni 64 kirjet ja 256 KiB ühe partii kohta)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registreeri asünkroonse kontrollkoodi hüpikakna loogika; iga käivitamine kutsub funktsiooni eraldi, ilma ühendamata
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registreeri ülemaailmne staatusekoodi haagfunktsioon; tagastatud väärtust saab kasutada tellimuse tühistamiseks
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Ärikõned ja automaatne partiiühendamine

Genereeritud frontendifunktsioonid käituvad nagu tavalised asünkroonsed funktsioonid; käituskeskkond haldab marsruudi järgi saatmisjärjekorda ja toetab signal'i ning headers'i edastamist viimase valikulise parameetrina:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Sama sündmuse tsüklis sama marsruudi suunatud kõned ühendatakse mikroulesannete abil automaatselt üheks PUT-ks
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Väljadele saab juurde pääseda dekonstruktsiooni või struktuuri indeksi konstantide kaudu, ilma täiendava kapseldamisobjektita
const [uid, name] = user
console.log(uid, name, user[User.name])

// Tugevalt tüüpitud ärivigad dekodeeritakse automaatselt ja visatakse välja
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Vigane parool')
  }
}

// Serveri voogedastatav vastus tagastab AsyncIterable'i, mis toetab AbortSignali kaudu aktiivset katkestamist
const ac = new AbortController()
for await (const chunk of complete('Tere', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Partiiühendamise ja otse saatmise reeglid:

- Sama marsruudi üheargumendilised kõned lisatakse järjekorda ja esimese kirje lisamisel käivitatakse mikroulesanne ühtseks tühjendamiseks; kui kirjete arv või kodeeritud baitide maht ulatub piirmäära, saadetakse partii kohe varem.
- Kontrollkoodi päistega c uuesti proovitud kõned, ühe partii baitipiirmäära ületavad suured koormused ning serveri voogedastuskõned mööduvad automaatselt partiiühendamise järjekorrast ja algatavad eraldi PUT-päringu, et vältida frontendi poolt voogedastuspäringu tühistamisel sama partii lühikeste kõnede juhuslikku katkestamist.

## Dünaamiline sertifikaatide vahemälu

Mitme domeeni TLS- ja QUIC-stsenaariumide jaoks pakutakse sertifikaatide laadimise lepingut ning ühetuumalist lukustamata vahemälu:

- Salvestuslahenduse eraldamine: hio_cert_trait::CertLoader ei nõua Send-piirangut, aluskiht võib hoida otse voogude kohalikku ühenduspuuri; load võtab valikulise SNI (SNI puudumisel võib tagastada CertScope::Default) ning toetab Exact ja Wildcard ulatusi.
- Paralleelne ühendamine ja kõrvaldamine: hio_cert::CertStore jagatakse ühetuumalise Rc kaudu; paralleelselt saabuvad sama domeeni külmad laadimised ühendatakse üheks allikast pärit laadimiseks ja neid kontrollib ajapiirang; toetatakse S3-FIFO ja LRU kõrvaldamisstrateegiaid, tühjade tulemuste ning vigade negatiivset vahemälu ning taustal toimuvat ajastatud puhastamist.
- Turvaline aegumisel eemaldamine: sertifikaadi aegumise avastamisel edastatakse CertLoader::remove funktsioonile ExpiredCert, mis sisaldab lehesertifikaadi SHA-256 sõrmejälge, et vältida uue sertifikaadi juhuslikku eemaldamist paralleelse uuendamise stsenaariumides.
- Protokollideülene taaskasutus: sama CertStore loob resolve_tcp ja resolve_quic kaudu vastavalt konfigureeritud ALPN-nimekirja põhjal ning vahemäluhaldab TCP- ja QUIC-serverikonfiguratsioone ning rakendab SniResolve liidest, et ühenduda otse TLS-i käsivõitlusega.

## Hõlpsa väljalülitamine ja katkestusteta taaskäivitus

### Seisaku signaal ja ühenduste tühjendamine

Server jälgib katkestus- ja lõpetamissignaale hio_signal::ShutdownFlag kaudu (Server::with_shutdown_flag või faaad Server::with_ctrl_c):

- Signaali saamisel lõpetatakse kohe uute ühenduste vastuvõtt, äratakse puhkeoleku pikad ühendused ja suletakse need; samal ajal saadetakse aktiivsetele HTTP/2- ja HTTP/3-ühendustele GOAWAY-kaadrit, teavitades klienti üleminekust.
- Oodatakse, kuni pooleliolevad päringud ja aktiivsed vood loomulikult lõpevad drain_timeout ajavahemiku jooksul; ajapiiri ületamisel vabastatakse ülejäänud ühendused järjekindlalt ja protsess lõpetatakse.

### Linuxi soe taaskäivitamine koos systemd-ga

Arhitektuur, milles Linuxis iga tuumal on sõltumatu sündmustsükkel; hio_restart ja hio_quic_dcid teostavad koos nullandekaotusega sooja taaskäivitamist:

- Tuumaliikmesus ja TCP ümberpaigutamine: iga tuum kuulab saramat SO_REUSEPORT kaudu; Linuxis loob KernelRouter jagatud kaardistustabeli ja paigaldab BpfProg-i (BPF_PROG_TYPE_SK_REUSEPORT); uue instantsi valmisolekul vahetatakse active_gen generatsioon, et uued ühendused läheksid uude protsessi, ning net.ipv4.tcp_migrate_req abil paigutatakse ümber veel accept-iga võtmata handshake-ühendused.
- DCID-põhine QUIC-i ruuterimine: QUIC-i server kodeerib maagilise versiooninumbri, generatsiooninumbri ja töötuuma numbri sihtühenduse identifikatorisse DcidRoute; uuendusakna jooksul suunab eBPF-programm pikapealse handshake-paki uuele generatsioonile ning vanat generatsiooni kandvad lühipealsed andmepakid tagastab vanasse protsessi vastavale tuumale; vana protsess saadab sellega HTTP/3 GOAWAY, et suunata kliente üleminekule.
- systemd koostööprotsess: teenuseüksus kasutab režiimi Type=notify, SdNotify teatab systemd-le olekuid Ready, Reloading ja Stopping ning vahetab Unixi domeeni sokli kaudu BPF-i kaardistustabeli failideskirjeldajad, enne kui teavitab vana instantsi tühjendamist.
- Arendusmasinate ja piiratud keskkondade tagasivaatus: macOS-is või keskkondades, kus puuduvad CAP_BPF / CAP_NET_ADMIN õigused, laskutakse automaatselt tagasi Unixi domeeni sokli SCM_RIGHTS-i (handoff_listener) kaudu kuulamisfailideskirjeldajate vahetamisele ning ühendused tühjendatakse koos GOAWAY-ga.
