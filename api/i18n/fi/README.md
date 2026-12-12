# hio_api

Yhdistetty HTTP- (HTTP/1.1, HTTP/2 ja HTTP/3), dynaamisen sertifikaattivälimuistin ja suoratoistopakkausten kehys, joka perustuu hio-säiekohtaiseen asynkroniseen ajonaikaympäristöön ja [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) -sarjalliseen binäärikoodaukseen ja -purkaukseen.

Kaikki RPC-pyyntö käyttävät yhtenäisesti PUT-menetelmää, ja syöte, lähtö sekä liiketoimintavirheet koodataan icode-koodauksella. Yksi pyyntö tukee useita rinnakkaisia kutsuja ja palvelimen suoratoistolähetyksiä, ja puhtaasti konventioihin perustuva nollamakrojen skannaus generoi automaattisesti inkrementaaliset enumeraatiot sekä selainpuolen kutsumoduulit.

## Suunnittelutavoitteet

- Moniprotokollisen palvelimen yhtenäistäminen: oletuksena tarjotaan HTTP/1.1, ja ominaisuuksien perusteella voidaan tarvittaessa ottaa käyttöön TLS, HTTP/2 sekä täysin itse kehitetyt QUIC ja HTTP/3. Ulkoisesti tarjotaan yhtenäinen reititys- ja suoratoistovasteen abstraktio.
- Säiekohtainen nollalukkoarkkitehtuuri: hyödynnetään hio-mallia, jossa jokaisella ytimellä on oma erillinen tapahtumalohko. Kuumilla reiteillä ei käytetä ydinten välistä lukkoa, atomisia operaatioita eikä dynaamista jakelupakkaamista, ja välitysohjelmistoketju normalisoidaan käännösaikana yksimuotoiseksi.
- Ryhmittäinen erittely ja monikanavainen suoratoisto: reititykseen voidaan liittää itsenäisiä välitysohjelmistoja. Saman reitityksen rinnakkaiset kutsut pakataan yhdeksi PUT-lähetykseksi, ja palvelin suorittaa ne rinnakkain sekä kirjoittaa tulokset takaisin suoratoistona valmiusjärjestyksessä eksplisiittisten kehyksenjakojen avulla. Samalla tuetaan yksittäisen kutsun jatkuvaa palvelinlähetystä.
- Pään kirjoitusbarrierimekanismi: koodigeneraattori skannaa käännösaikana, sisältääkö rajapinnan allekirjoitus SetCookie- tai SetHeader-kutsun, ja generoi RpcHandler::writes_head -funktion. Palvelin viivästyttää vastausten pääntietojen lähettämisen kaikkien pääntietokutsujen päätyttyä, ja lähettää valmiit pääntiedot yhdessä ennen suoratoiston jatkamista.
- Ydintä kohti toimiva lukoton dynaaminen sertifikaattivälimuisti: SNI:n perusteella tarvittavat sertifikaatit ladataan ja yhdistetään rinnakkaisia pyyntöjä varten. Tuetaan jokerimerkkien jakamista ja vanhentumiskutsuja, ja sama välimuistiinstanssi tuottaa ALPN:n perusteella erilliset TCP- ja QUIC-palvelinmääritykset.
- Puhtaasti konventioihin perustuva nollamakrojen koodigenerointi: Rustin syntaksianalyysillä skannataan konventiomukaiset hakemistot ja julkiset asynkroniset funktiot. Niiden perusteella ylläpidetään inkrementaalisesti funktioenumeraatiota ja jakelijaa, joiden tunnisteita ei koskaan käytetä uudelleen. Lisäksi [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) -mukaisesti luodaan tarvittaessa puunleikkausta tukevia JS-moduuleja ja täydellisiä tyylilausumia.
- Huomaamaton automaattinen erittely ja CAPTCHA-uudelleenkäyttö: selainajonaika suorittaa reitityksen perusteella mikrotehtäviä ja yhdistää ne automaattisesti eriksi. Palvelimen suoratoistokutsut lähetetään erikseen ja niitä voidaan keskeyttää. Kun CAPTCHA-tilakoodi triggeröityy, ponnahdusikkunaa ei yhdistetä muihin, vaan yksittäiset kutsut lähetetään uudelleen erikseen ja todennustiedot välitetään takaisin pyynnön otsikoiden kautta.
- Keskeytymätön uudelleenkäynnistys ja siisti sammutus: ShutdownFlag-signaali integroidaan palvelimen tyhjentämiseen. Linuxille tarjotaan systemd:n kanssa toimiva nollatapauksia menettämätön kuumakäynnistysprosessi, joka kattaa TCP-migraation sekä DCID-koodaukseen perustuvan QUIC-ydinten reitityksen.

## Moduulien jako

api-hakemistossa säilytetään ainoastaan ylemmän tason RPC-komponentit:

- api/core (hio_api_core): icode-pohjainen suoratoisto- ja erittelyydin, joka määrittelee eksplisiittiset vasteen kehyksenjaot, State-tilakoodit, Ctx-pyyntökontekstit ja niiden ominaisuuksien lukemisen, samassa erässä käytettävän poimintotietovälimuistin, RpcHandler::writes_head -pään kirjoitusbarrierin sekä StreamTx:n.
- api/cookie (hio_api_cookie): laitteen cookie-välitysohjelmisto ja DeviceId-poimija. Yksi i-cookie sisältää kiinteänmittaisen tunnisteen ja myöntämispäivän.
- api/captcha (hio_api_captcha): CAPTCHA-uudelleenkäytön todennustietojen poimija, joka purkaa c-otsikossa olevan täytteettömän base64url-koodauksen.
- api/gen (hio_api_gen / hio-api-gen): Rustin syntaksiskannausta ja koodigenerointia toteuttava komentorivityökalu, joka analysoi parametreja clap_args:n avulla ja tuottaa inkrementaalisesti vakaita Func-enumeraatioita, palvelimen jakelijoita, etupuolen koodaus- ja purkamismoduuleja sekä tyylilausumia.
- api/js: selainpuolen ajonaikainen _.js, joka tarjoaa mikrotehtävien automaattista erittelyä toteuttavan jonon, suoratoistokehyksen purkamisen, CAPTCHA-kutsujen itsenäisen uudelleenkäytön sekä tilakoodien koukut.

## Takapuolen ergonomiat

### Puhtaasti konventioihin perustuvat nollamakrojen rajapintamäärittelyt

Noudatetaan [hpc](https://github.com/i18n-site/hpc) -hakemistokonventiota: juurihakemiston julkisia alimoduuleja skannataan ja niitä vastaavat reititysryhmät luodaan. Alimoduulien julkiset asynkroniset funktiot altistetaan suoraan rajapintoina, eikä liiketoimintafunktioihin tarvitse merkitä prosessimakroja.

Esimerkiksi hakemistomappaus on seuraava:

- api/mod.rs -tiedoston pub mod pub_api altistetaan reititysmoduulina gen::pub_api
- api/auth.rs -tiedoston pub async fn signin altistetaan kyseisen ryhmän rajapintana

Parametrit erotellaan automaattisesti syntaksianalyysin vaiheessa tyyppien perusteella:

- Kehyksen primitiivit ja käsittelijät, kuten &Ctx, SetCookie, SetHeader ja StreamTx, eivät sisälly etupuolen paramettilistaan.
- Poimijat ilmoitetaan yhtenäisesti Ext:llä, esimerkiksi Ext(user): Ext<AuthUser>; liiketoimintatyypit kirjoitetaan täydellisellä polulla, kuten Ext<hio_srv_mw::Ip> tai Ext<hio_api_cookie::DeviceId>, ja palvelimen konteksti poimii ne automaattisesti.
- Kaikki muut parametrit mappautuvat julkilausuman mukaisessa järjestyksessä etupuolen kutsun syötteiksi, ja ne lähetetään kokonaisuutena icode-koodattuna.

Esimerkki liiketoimintafunktion kirjoittamisesta:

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

// Yksittäinen kutsu: kun mukautettua virhetyyppiä ei tarvita, toinen generaattoriparametri jätetään pois
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Mukautettu poimija ja vahvasti tyypitetty liiketoimintavirhe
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

// Vasteen pääntietoja kirjoittava rajapinta: jos allekirjoitus sisältää SetCookie- tai SetHeader-kutsun, generoituun koodiin merkitään writes_head arvoksi true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Palauttaa CAPTCHA-tilakoodin, johon voidaan liittää valinnainen haastepayload
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Liiketoimintavirheet käännetään ?-operaattorin avulla automaattisesti vahvasti tyypitettyyn virherungoon
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Palvelimen suoratoistolähetys: StreamTx:n avulla kohteet lähetetään jatkuvasti
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kun asiakas katkaisee yhteyden, send palauttaa virheen, jolloin toiminto lopetetaan välittömästi ja ylävirran tehtävät vapautetaan
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Poimijat ja samassa erässä käytettävä välimuisti

Saman erän rinnakkaiset kutsut jakavat Ctx-pyyntökontekstin. Kun mukautettu poimija toteuttaa Extract-rajapinnan, sen tulokset tallennetaan samassa erässä säiekohtaiseen kontekstiin TypeId:n perusteella, jolloin useat rinnakkaiset alikutsut eivät joudu tarkistamaan kirjautumistilaa tai tietokantaa uudelleen.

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
      // Keskeyttää nykyisen alikutsun suoraan käyttämällä kehyksen tilakoodia
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Pään kirjoitusbarrieri ja rinnakkainen suoritus

HTTP-vasteen pääntiedot on lähetettävä ennen ensimmäistä vasteen runko-osaa, sillä muussa tapauksessa palvelin ei enää pysty lähettämään Set-Cookie-pääntietoa.

Koodigeneraattori luo liiketoimintafunktion allekirjoituksen perusteella RpcHandler::writes_head(&self, func_id: u32) -> bool -funktion. Palvelin vaihtaa lähetystilaa sen perusteella, sisältääkö erä pääntietoja kirjoittavia kutsuja:

- Jos tavallinen erä ei sisällä pääntietoja kirjoittavia rajapintoja, ulompi välitysohjelmisto lähettää HTTP-vasteen pääntiedot välittömästi kirjoitettuaan ne, ja alikutsut suoritetaan rinnakkain sekä kirjoittavat kehykset takaisin valmiusjärjestyksessä.
- Kun erä sisältää otsikkoväylän, kaikki alikutsut käynnistetään silti yhtäaikaisesti samanaikaisesti, mutta HTTP-vastausotsikoiden lähetys pidetään tauossa, kunnes kaikki otsikkoväylät ovat päättäneet; ensin valmiiksi tulleet tavallisten kutsujen kehysit talletetaan muistipuskuriin. Viimeisen otsikkoväylän päättyessä tai ennenaikaisessa lopetuksessa vastausotsikot yhdistetään ja lähetetään välittömästi, minkä jälkeen puskuri tyhjennetään ja suoravirtauksen striimaus palautetaan.

### Reititys, middleware ja käynnistys

Reititys käyttää ketjumaisen yleiskorkean rakennelman, joka tukee tavallisten HTTP-reittien ja ryhmitettyjen eräkäsittelyreittien yhtäikäistä olemassaoloa; kaikki reitit ja middleware yhdistyvät käännösaikana monomorfismilla ilman dynaamisen ohjauksen kustannusta. Kerrokset kääritetään sisäästä ulospäin rekisteröintijärjestyksessä, ja myöhemmin rekisteröidyt kerrokset sijaitsevat ulompana ja saavat pyynnön ensimmäisenä.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Julkinen ryhmä: liittää laitetunnisteen cookie-middlewareen
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Todennusryhmä: voi liittää itsenäisen middlewareen tarvittaessa ja yhdistää sen pääreittiksi
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Tavallinen HTTP-reitti
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Yhteinen ulkoinen middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Laitteen cookie:n aluerajaa ylittävä käyttö vaatii credentials-ominaisuuden eksplisiittisen sallimisen
        .with_credential(true)
        // Vahvistuskoodin uudelleenyritysotsikko on sallittava eksplisiittisesti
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

Alatasolla hio_srv::Server tarjoaa driverin eksplisiittiset syöttöliittymät Server::on(core, addr) ja Server::with_listener(listener); kun h3-ominaisuus on käytössä, with_alt_svc:n ja serve_h3(app, h3_cfg):n avulla voidaan samassa portissa palvella samanaikaisesti HTTP/1.1:lle, HTTP/2:lle ja HTTP/3:lle käyttäen samaa reititystä, middlewarea ja sammutuslipukasta.

### Middleware ja pyyntötyökalut

Viitteistä [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ja [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) on tiivistetty säiepaikallinen middleware ja poimintalaitteisto. Laitteen cookie tarjoaa `hio_api_cookie`, yleinen HTTP-middleware tarjoaa `hio_srv_mw` ja vahvistuskoodin todennusaineisto tarjoaa `hio_api_captcha`:

- CookieI: käyttää ainoastaan yhtä i-cookiea, jonka arvo on 16 tavun laitetunniste kiinteän nelimerkkisen myöntämispäivän liitettynä; puuttuessa tai virheellisessä tapauksessa luodaan satunnaiset tavut ja koodataan base64url-muotoon, jolloin ominaisuuksiksi asetetaan HttpOnly, Secure, Path=/ ja Partitioned; voimassaoloaika rajataan 400 päivään.
- Automaattinen uudistaminen: jos myöntämispäivä ylittää oletusarvoisesti noin 12 päivän uudistamisvälin tai sijaitsee tulevaisuudessa, sama i-cookie uudelleenlähettetään päivitettyä myöntämispäivää vastaan; välillä ei kirjoiteta vastausotsikkoa. Reunapalvelin käyttää 22 ensimmäistä merkkiä vakaana reititysavainana.
- Verkkotunnuksen strategia: oletuksena CookieDomain::AUTO_TLD poimii pyynnön Host-otsikon loppuun jäävän pääaluetunnisteen (merkkitaso säädetään with_tld_level:llä); tuetaan myös CookieDomain::fixed kiinteän verkkotunnuksen määrittämiseksi tai CookieDomain::HOST_ONLY, joka vaikuttaa ainoastaan nykyiseen Hostiin.
- RealIp: oletuksena välitysotsikoita ei luoteta; .trusted()-kutsun jälkeen asiakkaan todellinen osoite ratkaistaan CF-Connecting-IP, X-Real-IP ja X-Forwarded-For prioriteettijärjestyksessä, ja osuman puuttuessa tai luottamuksen ollessa käytössä palautetaan yhteyden kumppanin osoite.
- CaptchaToken: lukee uudelleenyritysotsikon c:n base64url-vahvistuskoodin todennusaineiston ja ruiskuttaa sen kontekstiin rajapintatodennusta varten.
- Cors: tukee CorsOrigin::Anyta, CorsOrigin::Echoa ja CorsOrigin::Fixedia; estää automaattisesti OPTIONS-esitarkistukset ja palauttaa 204; oletuksena vain content-type sallitaan, ja vahvistuskoodin otsikko lisätään allow_header(hio_api_captcha::CAPTCHA_HEADER):llä.
- BodyLimit: tarkistaa pyyntörungon tavupituuden ylärajan middleware-vaiheessa; ylittäessä palauttaa 413 Payload Too Large.
- TraceLog: kun vastaava Info-lokikohtaus on käytössä, tallentaa jokaiselle pyynnölle metodin, polun, tilakoodin, kumppanosoitteen ja mikrosunnin keston.

## Viitoprotokolla ja tilakoodit

### Pyyntöjen ja vastausten kehysitys

Pyyntömetodi on kiinteästi PUT, ja pyyntörunko on yksittäinen icode-koodattu CallLi:

- id_li: kutsutunnusten luettelo, jolloin saman erän sisällä tunnukset eivät toistu
- func_li: funktioiden luetelmatunnusten luettelo
- arg_li: vastaavien syöttöargumenttien icode-koodattujen tavujen luettelo

Vastaus palauttaa HTTP 200:n; HTTP/1.1:n Transfer-Encoding: chunked -merkinnässä tai HTTP/2:n ja HTTP/3:n DATA-virran sisällä käytetään eksplisiittistä pituuden kehysitystä, ja jäsennys on itsenäinen siirrossa-rajapinnan rajoista:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Saman erän eri call_id-tunnukset kirjoitetaan takaisin todellisen valmiiksi tulon mukaan; palvelimen striimaava rajapinta lähettää samalle call_id:lle peräkkäisiä StreamItem-kehyksiä ja viimeisenä StreamEnd- tai virhekehyksen. Kun call_id on 0, se viittaa erätason kehyysvirheeseen, kuten koko erän purkuvirheeseen, määrärajojen ylitykseen tai tilavuosylijärjestelyyn.

### Tilakoodien määritelmät

Alatasolla yksittäisen kutsun tila esitetään u8-muodossa; kehys varaa seuraavat merkitykset:

- Ok: yksittäinen kutsu onnistui, kuorma on palautusarvon icode-tavut
- StreamItem: striimaava työnnös yksittäinen tieto, kuorma on kohteentyyppin icode-tavut
- StreamEnd: striimaava työnnös päättyi normaalisti, kuorma on tyhjä
- Err: liiketoimintataso palautti virheen, kuorma on rajapintavirheenteypin icode-tavut
- Captcha: vaatii ihmismäisyystarkistuksen, kuorma on valinnainen vahvistuskoodin haastetieto
- NeedSignin: ei kirjaututtu tai istunto voimattomana
- NoPermission: oikeudet riittämättömät
- RateLimit: virtauksen rajaaminen käynnistynyt
- MissFunc: funktiotunnusta ei ole olemassa tai se on poistettu käytöstä
- ArgsInvalid: pyyntörunnon, syöttöargumenttien tai vahvistuskoodin otsikon purkuvirhe
- BatchLimit: yksittäisen erän kutsut tai kuormat ylittivät ylärajan
- Internal: palvelimen odottamaton sisäinen virhe
- MiddlewareErr: middleware hylkäsi tai suoritus epäonnistui

### Vahvistuskoodin uudelleenyritysmechanismi

Kun useat yhtäaikaiset alikutsut käynnistävät samanaikaisesti Captchan, etupää ei yhdistä vahvistuskoodin ilmoitusikkunaa, vaan aktivoi jokaiselle call_id:lle erillisen käyttäjän rekisteröimän asynkronisen vahvistuskoodifunktion, hankkii todennusaineiston ja lähettää yhden PUT-pyynnön uudelleen suoraan palvelimelle kuljettaen base64url-todennusaineiston HTTP-otsikon c kautta.

## Koodigenerointi ja inkrementaalinen kehitys

### Skannaus ja komentoparametrit

Komentorivityökalu analysoi parametrit clap_args-perusteella ja skannaa määrätyn lähdekoodikansion julkiset moduulit ja funktiot:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Paikkaparametri: Rust API -lähdekoodikansion polku (sisältää mod.rs:n tai lib.rs:n)
- --rs: tuotettujen Rust-luettelmamuotojen, reittisidosten ja ohjaimen tulostuskansion polku
- --js: generoidun frontend-koodin koodausten, dekoderausten, rajapintafunktioiden ja tyyppi-ilmoitusten ulostulohakemisto
- --runtime: generoidussa kodissa frontend-runtimen vievä polku, oletusarvo ./_.js
- --icode-pkg: generoidussa kodissa icode-pohjaruntimen pakettinimi, oletusarvo @i18n.site/icode
- --bigint-type: kartoittaa määritellyt tyyppinimet BigInt-koodaukseen ja -dekoodaukseen (u64n tai i64n); pilkku-erotin ja toistuvat syötöt tuettuja

### Lisäyksellisesti stabiilien enumien ja syöteparametrien rakenteiden generointi

Jokaisella skannauksella luetaan ensin olemassa olevat generoidut tiedostot ja sovitaan numerointi funktioiden täyden nimen perusteella. Uusille funktioille myönnetään seuraava vapaa numero, ja poistetuista funktioista jätetään numeropaikat kommenteihin, joita ei koskaan käytetä uudelleen. Jos samanniminen funktio palautetaan myöhemmin, se jatkaa alkuperäisen numeron käyttöä, mikä varmistaa eri versioiden protokollayhteensopivuuden asteittaisissa julkaisuissa ja kuumissa uudelleenkäynnistyksissä:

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

Liiketoimintafunktioiden syöteparametreja, framework-parametreja lukuun ottamatta, käsitellään automaattisesti seuraavien sääntöjen mukaisesti:

- Jos liiketoimintaparametreja ei ole, lähetetään tyhjä hyötykuorma eikä erillistä rakennetta generoida.
- Jos ainoa liiketoimintaparametri on jo käyttäjämääritelty rakenne, sitä käytetään suoraan uudelleen.
- Yksi skalaari-, kontainer- tai enum-syöteparametri sekä moniparametrinen funktio synnyttävät automaattisesti generoidussa tiedostossa piilotetun syöteparametrien rakenteen, joka sisältää icode-metadatan loppuliitteen, jotta valinnaisia parametreja voidaan myöhemmin lisätä loppuun rikkomatta vanhojen asiakkaiden yhteensopivuutta.
- Jos liiketoimintafunktio ottaa vastaan parametreja tyypeillä &str tai &[u8], generoitu syöteparametrien rakenne sisältää automaattisesti elinaikaparametrit ja dekodaa tiedot nolla-kopiointina pyyntöbufferista. Loppuosan peräkkäiset Option-parametrit varustetaan automaattisesti icode-oletusarvomerkinnöillä.

### Tyyppien saavutettavuuden seuranta ja tarkistus

Skanneri lähtee liikkeelle eri reittien julkaisemien rajapintojen perustyyypeistä ja seuraa alaspäin käyttäjämääriteltyjä rakenteita, enum-tyyppejä ja tyyppinimiä, joita viitataan syöteparametreissa, paluuarvoissa, StreamTx-kohdissa ja liiketoimintavirheissä eri moduulien ja työalueiden välillä:

- Generoidaan vain rajapintojen kautta saavutettavissa olevat tyypit; sisäiset yksityiset datastruktuurit eivät päädy frontendiin.
- Generiikkirakenteet laajennetaan rajapinnan konkreettisten argumenttien mukaisesti; tyyppinimet kartoitetaan automaattisesti läpi.
- Kenttien skip- ja vakiooletusattribuutit synkronoidaan. Jos oletusarvo sisältää monimutkaisen lauseen, jota ei voida arvioida staattisesti, skannauksen aikana ilmoitetaan virhe.
- Täyttä 64-bittistä tarkkuutta vaativille kokonaislukutyypeille voidaan --bigint-type-valinnalla kartoittaa määritellyt tyyppinimet BigInt-koodaukseen ja -dekoodaukseen, jolloin vältetään selainten kaksitarkkuusfloattien tarkkuuden menetys.
- Jos saavutettavissa olevasta käyttäjämääritellystä tyypistä puuttuu icode:n Encode- tai Decode-derivaatio, skannauksen aikana paikannetaan suoraan tiedoston polku ja ilmoitetaan virhe.

### JS-tuotosten rakenne ja kommenttien läpivienti

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js):n staattisen käännöstyylinsä mukaisesti frontend-koodin generointi toteutetaan puhtaasti Rustilla ilman isäntäympäristön Node- tai Bun-runtime-riippuvuuksia:

- Rakenteet ja tuplet esitetään edelleen kompakteina paikka-alueina. Käännösaikana toistuvia alkuperäisiä kombinaattoreita siirretään jaettuihin _e.js- ja _d.js-tiedostoihin, ja saman allekirjoituksen tyypit re-exporteerataan automaattisesti uudelleenkäyttöä varten, yhteistyössä pakkaajan tarpeenmukaisen puun ravistelun kanssa.
- Rakenteille generoidaan synkronisesti kenttäindeksien vakio-objektit, jotka tukevat sekä taulukko-dekonstruointia että kenttien nimenomaista hakua indeksivakioilla ilman ylimääräistä objektikääreen kustannusta.
- Hyötykuormattomille enum-tyypeille generoidaan nimettyjä kokonaislukuvakio-objekteja, hyötykuormallisille enum-tyypeille eroteltavia tuplienyhdistelmiä, ja liiketoimintavirhe-enumit sekä -rakenteet linkitetään automaattisesti vastaavien kutsujen virhe-dekoodereihin.
- Jokainen rajapintatiedosto tuo ./_.js-tiedostosta peruskutsuprimitiivit ja linkittää automaattisesti funktionumeron, syöteparametrien koodaajan, paluuarvojen dekoodaajan ja virhe-dekoodaajan.
- Samalla tuotetaan täydellinen .d.ts-ilmoitustiedosto, jossa TypeScriptin nimetyt tuplet säilyttävät kaikki kenttänimet, kenttäindeksien vakiotyypit ja enum-varianttien määritelmät.
- Rust-lähdekoodin asiakirjakommentit poimitaan ja viedään automaattisesti generoitujen .js- ja .d.ts-tiedostojen funktioille, parametreille, rakenteille, kentille ja enum-varianteille.

## Frontendin ergonomia

### Runtime-konfiguraatio

Frontend-runtime ./_.js exportaa State- ja StatusError-tyypit sekä seuraavat ympäristökonfiguraation koukut:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Aseta rajapinnan perusosoite tai reittiprefiksi
setBase('/api')

// Valinnainen: säädä ryhmittelyn ylärajaa (oletuksena enintään 64 kutsua ja 256 KiB per ryhmä)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Rekisteröi async-verifikaation pop-up-logiikka; jokainen laukaisu kutsutaan erikseen ilman yhdistelyä
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Rekisteröi globaali tilakoodikoukku; paluuarvo voidaan käyttää tilauksen peruuttamiseen
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Liiketoimintakutsut ja automaattinen ryhmittely

Generoidut frontend-funktiot käyttäytyvät kuten tavalliset async-funktiot. Runtime ylläpitää reittikohtaista lähetettävien kutsujen jonoa ja tukee signal- ja headers-parametrien välittämistä viimeisenä valinnaisena parametrina:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Saman tapahtumalohkon aikana samalle reitille lähetetyt kutsut yhdistyvät mikrotehtävien avulla automaattisesti yhdeksi PUT-kutsuksi
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Kenttiin voi päästä dekonstruoinnilla tai rakenteen indeksivakioilla ilman ylimääräistä kääreen objektia
const [uid, name] = user
console.log(uid, name, user[User.name])

// Tyypitetty liiketoimintavirhe dekoodataan automaattisesti ja heitetään
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Salasana on väärä')
  }
}

// Palvelimen suoratoistolähetyksestä palautuva AsyncIterable tukee AbortSignal-merkin avulla aktiivista keskeytystä
const ac = new AbortController()
for await (const chunk of complete('Hei', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Ryhmittelyn ja suoran lähetyksen säännöt:

- Samalle reitille lähetettyjen yksiparametristen kutsujen syötteet lisätään jonoon, ja mikrotehtävä käynnistetään ensimmäisen kohdan lisäämisen yhteydessä tyhjentämään jono kerralla. Jos jonon kohtien määrä tai koodatut tavut ylittävät enimmäisrajan, lähetys käynnistetään välittömästi.
- Verifikaation headerin c sisältävät uudelleenyrityskutsut, yhden ryhmän tavurajan ylittävät suuret hyötykuormat sekä palvelimen suoratoistokutsut ohittavat automaattisesti ryhmittelyjonon ja käynnistävät erillisen PUT-pyynnön, jotta frontendin suoratoistopyynnön peruuttaminen ei katkaise vahingossa samassa ryhmässä olevia lyhyitä kutsuja.

## Dynaaminen varmennekäyttömuisti

Useita verkkotunnuksia koskeviin TLS- ja QUIC-ympäristöihin tarjotaan varmenteiden lataussovitin sekä yhden ytimen lukitukseton käyttömuisti:

- Erillinen tallennussovitin: hio_cert_trait::CertLoader ei edellytä Send-rajoitusta, joten alustalla voidaan suoraan pitää säiekohtaista yhteyspoolia. load-viite ottaa vastaan valinnaisen SNI:n (ilman SNI:tä voidaan palauttaa CertScope::Default) ja tukee sekä Exact- että Wildcard-alueita.
- Samanaikainen yhdistely ja poistaminen: hio_cert::CertStore jaetaan yhden ytimen Rc:n kautta. Saman verkkotunnuksen samanaikaiset kylmälataukset yhdistetään yhdeksi lähteeltä haetuksi lataukseksi, jota ohjaa aikakatkaisu. Tukea on S3-FIFO- ja LRU-poistamistrategioille, tyhjän tuloksen sekä virheen negatiiviselle välimuistille ja taustalla toimivalle ajastetulle puhdistukselle.
- Turvallinen poistaminen vanhentumisen yhteydessä: kun varmenteen vanhentuminen havaitaan, CertLoader::remove-viitteelle lähetetään ExpiredCert-olio, joka sisältää lehtivarmenteen SHA-256-hiutaleen, estämään uuden varmenteen vahingossa poistaminen rinnakkaisen uusimisen yhteydessä.
- Protokollat ylittävä uudelleenkäyttö: sama CertStore generoi ja välimuistiin tallentaa TCP- ja QUIC-palvelinkonfiguraatiot määritellyn ALPN-listan mukaisesti resolve_tcp- ja resolve_quic-toiminnoilla sekä toteuttaa SniResolve-rajapinnan suoraan TLS-kättelyyn.

## Sileä sammutus ja keskeytymätön uudelleenkäynnistys

### Sammutusmerkki ja yhteyksien tyhjentäminen

Palvelin kuuntelee keskeytys- ja päättymissignaaleja hio_signal::ShutdownFlagin kautta (Server::with_shutdown_flag tai rajapinta Server::with_ctrl_c):

- Signaalin vastaanottamisen jälkeen palvelin lopettaa välittömästi uusien yhteyksien vastaanottamisen, herättää ja sulkee tyhjillään olevat pitkät yhteydet; samalla se lähettää aktiivisille HTTP/2- ja HTTP/3-yhteyksille GOAWAY-kehyksen, joka kehottaa asiakasta siirtymään.
- Odotetaan, että kesken olevat pyynnöt ja aktiiviset virrat valmiutuvat luonnollisesti drain_timeout-ikkunassa; aikarajan ylittyessä jäljelle jääneet yhteydet suljetaan järjestelmällisesti ja prosessi lopetetaan.

### Kuumakäynnistys Linuxissa systemd:n kanssa

Linuxin per ydin erilliseen tapahtumakiertoon perustuvan arkkitehtuurin kannalta nollatapollinen kuumakäynnistys toteutetaan hio_restartin ja hio_quic_dcid:n yhteistoiminnalla:

- Ytimen kuormanjako ja TCP-siirto: Jokainen työydin kuuntelee porttia SO_REUSEPORTin avulla. Linuxissa KernelRouter luo jaetun mappitaulukon ja asentaa BpfProg:n (BPF_PROG_TYPE_SK_REUSEPORT); kun uusi instanssi on valmis, active_gen-generaatio vaihdetaan, jolloin uudet yhteydet ohjataan uuteen prosessiin, ja net.ipv4.tcp_migrate_req:llä siirretään vielä accept:in kautta ottamatta jääneet käsittelyyhteydet.
- DCID-pohjainen QUIC-reititys: QUIC-palvelin koodaa tunnusversion, generaationumeron ja työydinnumeron kohteen yhteyden tunnisteen DcidRouteen; päivitysikkunan aikana eBPF-ohjelma toimittaa pitkän otsikon käsittelypaketit uudelle generaatiolle ja palauttaa vanhaa generaatiota sisältävät lyhyen otsikon datapaketit takaisin vanhan prosessin vastaavalle ytimelle. Vanha prosessi ohjaa asiakkaan siirtymistä lähettämällä HTTP/3 GOAWAY:n.
- systemd:n kanssa toimiva prosessi: Palveluyksikkö käyttää Type=notify-tilaa, ja SdNotify ilmoittaa systemd:lle Ready-, Reloading- ja Stopping-tilat. Sen jälkeen BPF-mappitaulukon tiedostodeskriptorit luovutetaan Unix-aluepistoketta pitkin, ja vanha instanssi ilmoitetaan tyhjentämään yhteytensä.
- Kehityskoneiden ja rajoitettujen ympäristöjen vararatkaisu: macOS:ssa tai ympäristöissä, joissa puuttuvat CAP_BPF- tai CAP_NET_ADMIN-oikeudet, järjestelmä siirtyy automaattisesti käyttämään Unix-aluepistokkeiden SCM_RIGHTS:ää (handoff_listener) kuuntelutiedostodeskriptorien luovuttamiseen, ja yhteydet tyhjennetään GOAWAY:n avulla.
