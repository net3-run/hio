# hio_api

Samræmt HTTP-rammaverk (HTTP/1.1, HTTP/2 og HTTP/3) fyrir streymandi hópskipun og skvart vottorðaskipan, byggt á hio-þráðbundnu ósamstillta keyrsluumhverfi og [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) dálkóðuðu tvíundarkóðun og -afkóðun.

RPC-fyrirspurnir nota allar PUT; inntak, úttak og viðskiptavillur eru kóðaðar með icode. Ein fyrirspurn styður fjölmargra samhliða kalla og streymandi sendingar frá þjóni, og hreint samkomulagsgrundað, makróafrítt skannunarkerfi býr sjálfkrafa til aukningartalningu og kallsmodul fyrir vafrann.

## Hönnunarmarkmið

- Samræmdur fjölaprótókolþjóni: HTTP/1.1 er fáanlegt sem sjálfgefið; TLS, HTTP/2 og alveg sjálfsmótað QUIC og HTTP/3 eru virkjuð að þörfum, og samræmd leiðslu- og streymissvörunarúthugsun er bein upp út.
- Þráðbundin lóslaus uppbygging: hio-líkanið með sérstökum atburðarhring fyrir hverja kjarna er haldið áfram; á heitu leiðinni eru engar lósur milli kjarna, atómlegar aðgerðir eða kvík dreifing og umbúðun notuð, og milligagnakeðjan er gerð eintæk á þýðitíma.
- Hópskipun og fjölmörg streymi: unnt er að festa sjálfstæð milligagn á leiðir; samhliða köll á sömu leið eru pakkuð í eitt PUT-erindi, þjónurinn keyrir þau samhliða og skrifar niðurstöðurnar aftur í röð með skýrum rammaskiptingum. Einnig er stuð við að þjónurinn sendi stöðugt gögn við eitt kall.
- Varnarvirkni fyrir höfuðskrift: kóðagerðarbúnaðurinn skannar á þýðitíma hvort viðmót innihaldi SetCookie eða SetHeader og býr til RpcHandler::writes_head. Þjónurinn biður eftir að öll höfuðskrif hafi verið lokið áður en hann sendir svörunarhausana, og sendir þá saman og heldur áfram streyminu.
- Lóslaus kvík vottorðaskipan á einum kjarna: vottorð eru hlaðin að þörfum eftir SNI og samhliða fyrirspurnir eru sameinaðar. Studd er sameiginleg notkun villumerkja og afturkall við útrun; sama skipanartilvik gefur út TCP- og QUIC-þjónastillingar eftir ALPN.
- Hreint samkomulagsgrundað, makróafrítt kóðagerð: Rust-sögnargreining skannar samkomulagsmappa og opinber ósamstillt föll og viðheldur í aukningu talningu fölla og dreifitækni sem fá aldrei sama númer. Að auki er búið til JS-modul með trjársniði að þörfum og fullar tegundayfirlýsingar í samræmi við [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Ótilfinnanleg sjálfvirk hópskipun og endurtilraunir með staðfestingarkóða: vafrakeyrslan keyrir örverkefni eftir leið og sameinar þau sjálfkrafa; streymandi kall á þjóni er sent sjálfstætt og hægt er að afbera það. Þegar staðfestingarkóðastöðukóði kemur fram er sprettigluggi ekki sameinaður; hvert kall er sent aftur sjálfstætt og vottunargögn eru send aftur í fyrirspurnarhausunum.
- Endurræsing án truflana og fagleg lokun: ShutdownFlag-tákn er samþætt til að tæma biðröðir við lokun. Fyrir Linux er boðið upp á heita endurræsingu án pakktaps í samræmi við systemd, þar á meðal TCP-flutning og QUIC-kjarnaleiðslu byggða á DCID-kóðun.

## Einingaskipting

api-mappan inniheldur aðeins RPC-tæknibúnaðarhæðina:

- api/core (hio_api_core): streymandi hópskipunarkjarni byggður á icode, sem skilgreinir skýra rammaskiptingu svarenda, State-stöðukóða, Ctx-fyrirspurnarsamhengi og eiginleikalesingu, söfnunaraðgrip fyrir sömu hópskipun, writes_head-varnarvirkni fyrir höfuðskrift og StreamTx.
- api/cookie (hio_api_cookie): milligagn fyrir tæki-Cookie og dregari fyrir DeviceId; eitt i Cookie ber fasta lengd kennitölu og útgáfudag.
- api/captcha (hio_api_captcha): dregari fyrir vottunargögn við endurtilraunir með staðfestingarkóða, sem afkóðar base64url án fyllingar úr c-hausinum.
- api/gen (hio_api_gen / hio-api-gen): skipanalínutilverk fyrir Rust-sögnargreiningu og kóðagerð. Greinir stika með clap_args og framleiðir stöðuga aukningartalningu Func, dreifitæki fyrir þjón, afkóðunar- og kóðunarmodul fyrir framendan og tegundayfirlýsingar.
- api/js: vafrakeyrsla í _.js sem býður upp á biðröð fyrir sjálfvirka örverkefnahópskipun, greiningu streymdrar rammaskiptingar, sjálfstæðar endurtilraunir með staðfestingarkóða og hnökka fyrir stöðukóða.

## Vinnuaðstaða fyrir bakendan

### Viðmótsskilgreining án makróa og eingöngu samkomulags

Fylgdu möppusamkomulaginu í [hpc](https://github.com/i18n-site/hpc): opinberar undireiningar í rótarmöppunni samsvara leiðahópum, og opinber ósamstillt föll innan undireininga eru beint birt sem viðmót án þess að merkja viðskiptaföll með ferðamakróm.

Til dæmis er möppusamsvaran svona:

- pub mod pub_api í api/mod.rs er birt sem leiðarhluti gen::pub_api
- pub async fn signin í api/auth.rs er birt sem viðmót í þeim hóp

Stikur eru greindar sjálfkrafa eftir tegund á sögnargreiningartíma:

- Grunneiningar og handföng rammans, þar á meðal &Ctx, SetCookie, SetHeader og StreamTx, koma ekki í lista yfir stikur fyrir framendan.
- Dregarar eru allir lýstir með Ext, til dæmis Ext(user): Ext<AuthUser>; viðskiptategundir eru skrifaðar með fullri slóð, svo sem Ext<hio_srv_mw::Ip> og Ext<hio_api_cookie::DeviceId>, og eru dregnar sjálfkrafa úr samhengi þjónsins.
- Allar aðrar stikur eru myndaðar sem inntak fyrir framenda kall í þeirri röð sem þær eru lýstar, og allt er sent sem icode-kóðað gögn.

Dæmi um hvernig viðskiptafall er skrifað:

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

// Eitt kall: ef sérstök villutegund er ekki þörf má sleppa öðru almenntstikanum
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Sérstakur dregari og sterklega tegundað viðskiptavilla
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

// Viðmót fyrir skrift svörunarhaus: ef undirskriftin inniheldur SetCookie eða SetHeader er writes_head í kóðanum merkt sem true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Skilar staðfestingarkóðastöðukóða með valfrjálsu challenge-gagnaflutningi
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Viðskiptavillur eru sjálfkrafa breyttar í sterklega tegundaðar villuramma með ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Streymandi sending frá þjóni: senda gögn stöðugt með StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Þegar viðskiptavinurinn klofnar skilar sendi villu; þá er unnið strax úr og undirverkefnið að framan leyst
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Dregarar og söfnunaraðgrip fyrir sömu hópskipun

Samhliða köll í sömu hópskipun deila Ctx-fyrirspurnarsamhengi. Þegar sérstakur dregari útfærir Extract er hann vistaður í þráðbundnu samhengi eftir TypeId innan sömu hópskipunar, svo fjölmörg samhliða undirköll þurfi ekki að athuga innskráningarástand eða gagnagrunn aftur.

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
      // Hætti núverandi undirkalli beint með stöðukóða rammans
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Varnarvirkni fyrir höfuðskrift og samhliða keyrsla

HTTP-svörunarhausar verða að sendast áður en fyrsti rammahluti svarenda kemur; annars getur þjónurinn ekki lengur sent Set-Cookie.

Kóðagerðarbúnaðurinn býr til RpcHandler::writes_head(&self, func_id: u32) -> bool út frá undirskrift viðskiptafallsins. Þjónurinn skiptir um úttakshátt eftir því hvort hópskipunin innihaldi köll sem skrifa höfuð:

- Í venjulegri hópskipun án viðmóta fyrir höfuðskrift skrifar ytri milligagninn HTTP-svörunarhausana strax og heldur áfram að skrifa ramma frá samhliða undirköllum eftir að þau ljúka.
- Þegar hópur inniheldur skrifhöfuðaviðmót eru allar undirkallanir samtímis ræstar, en útsending HTTP-svöruhöfuða er frestað þar til öll skrifhöfuðaviðmót hafa lokið. Rammar venjulegra kalla sem ljúka fyrst eru geymdir í minnisbúri; þegar síðasta skrifhöfuðaviðmót lýkur eða hættir fyrir fram eru svöruhöfuðin sameinuð og send samstundis, en búrið er síðan tæmt og beint streymisúttak endurtekið.

### Leiðing, millihugbúnaður og ræsing

Leiðingin er samþýtt í keðju með almennum gerðum og styður samveru venjulegrar HTTP-leiðingar og hópfjöldaferðaleiðingar. Allar leiðingar og allur millihugbúnaður eru sameinaðir í eintöku á þýðitíma, án kostnaðar við kvikdreifingu. Lög eru yfir hvert annað eftir skráningarröð frá innri ytri lög; lög sem skráð eru síðar verða ytri og taka fyrst við beiðnum.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Opinber hópur: festir tækiauðkenningarmillihugbúnað fyrir Cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Auðkenningarbúið: hægt að festa sjálfstæðan millihugbúnað að þörfum áður en samþætt aðalleiðingunni
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Venjuleg HTTP-leiðing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Almennt ytra millihugbúnaðarlög
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Tækja-Cookie yfir dómeneið krófur skýra virkjun trúnaðarupplýsinga
        .with_credential(true)
        // Staðfestingarkóðahöfuð fyrir endurtilraun þarf skýra leyfingu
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

Undirliggjandi hio_srv::Server býður upp á skýra ræsingarpunkta fyrir drif: Server::on(core, addr) og Server::with_listener(listener). Þegar h3-eiginleikinn er virkjaður má nota with_alt_svc og serve_h3(app, h3_cfg) til að þjóna HTTP/1.1, HTTP/2 og HTTP/3 samtímis á sama hlið, með sömu leiðingu, sama millihugbúnaði og sama slökkvimerki.

### Millihugbúnaður og beiðniverkfæri

Frá [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) og [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) er leittur fram þráðabundinn millihugbúnaður og útdráttartæki. Tækja-Cookie er veitt af `hio_api_cookie`, almennur HTTP-millihugbúnaður af `hio_srv_mw` og staðfestingarkóðaupplýsingar af `hio_api_captcha`:

- CookieI: aðeins eitt i-Cookie er notað, gildið er sextán baita tækiauðkenning plús fjögurra stafa fastlengd útgáfudagur; ef það vantar eða er ógilt eru handahófsbaitar myndaðir, kóðaðir sem base64url og sendir, eiginleikarnir HttpOnly, Secure, Path=/, Partitioned, gildistími hámark fjögur hundruð daga.
- Sjálfvirk endurnýjun: ef útgáfudagur er eldri en sjálfgefinn endurnýjunartími, um það bil tólf daga, eða er í framtíðinni, er sama i sent aftur og útgáfudagur uppfærður; beiðnir innan tímabilsins skrifa ekki svöruhöfuð. Jaðarþjóna notar fyrstu 22 stafina sem stöðugt leiðingarlykil.
- Dómenafnsstefna: sjálfgefið er notað CookieDomain::AUTO_TLD til að sækja síðasta aðaldómsmerki úr Host beiðnarinnar (fjöldi merkja má stilla með with_tld_level), einnig er stuðningur við CookieDomain::fixed fyrir fastan dómennafn eða CookieDomain::HOST_ONLY sem á aðeins við núverandi Host.
- RealIp: sjálfgefið er ekki treystað fyrirframhöfðum frá milligönguþjóni. Eftir .trusted() er raunverulegt viðskiptaheimili greint í forgangsröð: CF-Connecting-IP, X-Real-IP, X-Forwarded-For; ef ekkert hittist eða traust er ekki virkjað er aftur farið til viðskiptaheimilis tengingarinnar.
- CaptchaToken: les base64url-staðfestingarkóðagildi úr endurtilraunbeiðnahöfðinu c og setur það í samhengið til að viðmót geti sannreynt það.
- Cors: styður CorsOrigin::Any, CorsOrigin::Echo og CorsOrigin::Fixed, hindrar sjálfkrafa OPTIONS-forskoðunbeiðnir og skilar 204; sjálfgefið er aðeins content-type heimilað, staðfestingarkóðahöfuðið er bætt við með allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: sannreynir hámarkstærð beiðnalykils í baitum á millihugbúnaðarstigi og skilar 413 Payload Too Large ef farið er yfir.
- TraceLog: skráir aðferð, slóð, stöðukóða, viðskiptaheimili og tíma í míkrósekúndum fyrir hverja beiðni þegar viðeigandi Info-skírskotun er virkjuð.

## Línuprotokol og stöðukóðar

### Ramming beiðna og svara

Beiðniaðferðin er fastsett sem PUT og beiðnalykillinn er einn CallLi kóðaður með icode:

- id_li: listi yfir röðunarnúmer kalla; númerin eru óendurtekin innan sömu hóps
- func_li: listi yfir númer fallategunda
- arg_li: listi yfir icode-kóðuðir baitar inntaksfara

Svarið skilar HTTP 200 og notar skýra lengdar-ramma innan HTTP/1.1 Transfer-Encoding: chunked eða DATA-streymis HTTP/2 og HTTP/3; greining er óháð skiptingu pakka á flutningslögnum:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Mismunandi call_id innan sömu hóps eru skráð aftur í raunverulegri lokunaröð; streymisviðmót þjónsins sendir fleiri StreamItem-ramma samfleytt fyrir sama call_id og sendir að lokum StreamEnd eða villuramma. Þegar call_id er 0 vísar það til hópsstigs rammapróblema, svo sem mistök við afkóðun allrar hóps eða yfirgengis magns eða stærðar.

### Skilgreining stöðukóða

Undirliggjandi kerfið notar u8 til að tákna stöðu einstaks kalls og rammakerfið áskilur eftirfarandi merkingar:

- Ok: einröð kall tókst, gagnabærsla er icode-baitar afkastsins
- StreamItem: streymt sending einstakrar einingar, gagnabærsla er icode-baitar af tegund eintaksins
- StreamEnd: streymt sending lauk eðlilega, gagnabærsla er tóm
- Err: viðskiptalagið sendi villu, gagnabærsla er icode-baitar af tegund viðmótssvillu
- Captcha: mann-tölvu-staðfesting nauðsynleg, gagnabærsla er valfrjáls staðfestingarkóðatilkynning
- NeedSignin: ekki skráður inn eða innskráning úrelt
- NoPermission: ónóg heimild
- RateLimit: hraðatakmarkun virkjaðist
- MissFunc: falltalan er ekki til eða hefur verið tekin úr notkun
- ArgsInvalid: beiðnalykill, inntaksfær eða staðfestingarkóðahöfuð tókst ekki að afkóða
- BatchLimit: fjöldi kalla eða stærð gagnabærslu í einum hóp fór yfir hámark
- Internal: óvænt innri villa á þjóni
- MiddlewareErr: millihugbúnaður hafnaði beiðninni eða mistókst í úrvinnslu

### Endurtilraunakerfi staðfestingarkóða

Þegar margar samtímis undirkallanir virkja Captcha samtímis sameinar forritið ekki sprettiglugga staðfestingarkóða, heldur kallar sjálfstætt ósamhæft staðfestingarkóðafall sem notandi skráði fyrir hvert call_id. Eftir að gildi hefur fengist er ein PUT-beiðni send aftur sérstaklega, með base64url-gildinu í HTTP-beiðnahöfðinu c, beint til þjónsins.

## Kóðagerð og stigvaxandi þróun

### Skönnun og skipanalínustillingar

Skipanalínutækið notar clap_args til að greina stillingar og skoðar opinberar einingar og föll í tiltekinni kóðamöppu:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Staðgildisstilling: slóð að Rust-API-kóðamöppu (inniheldur mod.rs eða lib.rs)
- --rs: úttaksmappa fyrir myndaðar Rust-tölur, leiðingartengingar og dreifingaraðila
- --js: Úttakamæl fyrir framhliðar kóðun og aflagun, gagnvirðuskrafall og gerðarskilgreiningar
- --runtime: Stíll fyrir innleiðslu framhliðarrunartíma í uppgeneraðan kóða, sjálfgefið ./_.js
- --icode-pkg: Heiti á icode-grundrunartímapakka sem innleiddur er í uppgeneraðan kóða, sjálfgefið @i18n.site/icode
- --bigint-type: Mappar tiltekna gerðasteflur í BigInt kóðun og aflagun (u64n eða i64n), styður kommuhlutskiptingu eða endurtekna innsending

### Þróandi stöðug skrá og inngangsgerð

Hver skref les fyrst til staðar gerðar skrár, stillir upprunalega númerun eftir fullu föllsheimti; ný föll fá næstu raðnúmer, eydd föll halda númeri sem merkingu í athugasemd og eru aldrei endurnútuð, ef fall með sömu heiti er endurheimt síðar er upprunalega númerið notað áfram, til að tryggja samhæfingu milli útgáfna við skærunarsendingu og heitaaflögun:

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

Fyrir inngangsefni rekstefnaefna að frí frá rammaefnum er þeim handtækt skili eftir eftirfarandi reglur:

- Við núll rekstefnaefnum er sent tóm sendiefni beint, án þess að gera aukastruct.
- Þegar eina rekstefnaefnið er sjálfstætt custom struct er það notað beint aftur.
- Eitt skalar-, eininga- eða skráartefni, jafnt sem fjöl-efna föll, mynda sjálfkrafa falinn inngangsstruct í gerðri skrá, sem bærir icode upplýsinga-áfallmerkingu, til að auðvelda síðari viðbót frivilla efna aftur á bak án þess að brota saman virkileika gamalda forrita.
- Ef rekstefnaefn fall tekur við &str eða &[u8] er gerður inngangsstruct sem sjálfkrafa bærir lífstímaefni og aflögnir úr biðminnum án upplíkunar; samfelld Option efni aftur á bak fá sjálfkrafa icode sjálfgefn gildi merking.

### Gerðanærdumfylgni og skilvott

Skanni byrjar frá rótgerð gagnvirðuskra sem sýniklónar opna og fylgir eftir inngangaefnum, skilafærslunum, StreamTx mögum og rekstefnum villum yfir modúl og vinnusvæði til custom structa, skráa og gerðastefluna:

- Aðeins er gerð gerðir sem gagnvirðuskra raunverulega nær; innri eigin gagnastructur er ekki sýn framhlið.
- Hlutfallleg struct eru einuð og þreytt í samræmi við raunefni gagnvirðuskra; type steflur eru sjálfkrafa sýn og mappaðar í gegn.
- Samlaga skip og stöðug sjálfgefn gildi eiginleikar á reitum; ef sjálfgefið gildi inniheldur flókna formúlu sem ekki má skýra á stilltu endanum, villir skanni villu.
- Fyrir heiltölugerðir sem þurfa fulla 64-bita nákvæmni, er stutt í gegnum --bigint-type að mappa tiltekna steflu í BigInt kóðun og aflagun, til að kvarða nákvæmni tap í tvítölunum í vafra.
- Ef nærandi custom gerð vantar Encode eða Decode afleiðingu í icode, finnur skanni skráarstíll beint og villir villu.

### JS gerðar bygging og athugasemda gegnsæi

Eftir stöðugri samsetningarstíl [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), er framhliðarkóðagerð gerð í hreinu Rust, án þess að þurfa á Node eða Bun runartíma að halda:

- Struct og töfn halda töfnþverskráða raðarframsetningu; við samsetningu eru endurtekin uppruna sameiningar fjarlægð í samloka _e.js og _d.js, sömu línu undirskriftar gerðir eru sjálfkrafa endurfrumfluttar til endurnýtingar, í samræmi við pakka til að rjúka tré eftir þörf.
- Gera samhliða reitauppruna stöðuga hluta fyrir struct, styður bæði raðauppblöndun og aðgang að reitum með nafni í gegnum uppruna stöðuga án eiginleikapakka kostnaðar.
- Skrár án gagna myna nefndar heiltölu stöðuga hluta, skurð með gögnum myna greinanlegar tufnabindingar, rekstefna villuskurð og struct eru sjálfkrafa bundin við villa aflagara samsvarandi köllunar.
- Hver gagnvirðuskra skrá innleiðir grunnköllunarfrumefni úr ./_.js, sjálfkrafa bindur föllsrað, innganga kóðara, úttaks aflagara og villa aflagara.
- Mýnt samhliða fullkomin .d.ts skilgreiningarskrá, notar TypeScript nefndar tufnur til að geyma alla reitanöfn, reitauppruna gerðir og skurðbreytingar skilgreiningar.
- Tökum úr Rust frumkóða skrunarskrunir, sjálfkrafa fram gegnum gerðum .js og .d.ts föll, efni, struct, reiti og skurðbreytingum.

## Framhliðarbragðfræði

### Runartíma stilling

Framhliðarrunartími ./_.js sendur út State, StatusError og eftirfarandi umhverfisstillingarhorn:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Setja gagnvirðuskra grundvörf eða sýniklóna framborg
setBase('/api')

// Valfrjált: Stilla skiptingarmörk (sjálfgefið hámarks sex tíu íhlutir, tveir og fimm tíu KiB í einum skiptingu)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Skráa samfærðan auðkenniskiljunar logika, hver kipp er einstök köllun, samþætt ekki
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Skráa heildarástöðu kóða horn, skilagildi má nota til að hætta áskrift
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Rekstefna kall og sjálfkirkj skipting

Gerð framhliðar fúll eru samræmi við venjulega samfærð fúll, runartími halda sendibidiröð eftir sýniklónum, og styður að senda signal og höfuð í gegnum síðsta frivilla efni:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Í sömu atburðaslyni senda sömu sýniklónum kalla sjálfkrafa sameigin í eina PUT í gegnum minihlið
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Er hægt að ganga í reiti í gegnum uppblöndun eða struct uppruna stöðuga, án viðbótar eiginleikar
const [uid, name] = user
console.log(uid, name, user[User.name])

// Sterk gerð rekstefna villur eru sjálfkrafa aflögðuð og skotin
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Lykill rangt')
  }
}

// Þjónustuaðgerð straumsending skilar AsyncIterable, styður AbortSignal virkja herming
const ac = new AbortController()
for await (const chunk of complete('Halló', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Skiptingar- og beinskjar reglur:

- Einarfærðir kalla sömu sýniklónum eru lagðir í rað og minihlið er pantað þegar fyrsta liður kemur inn; þegar raðliðaköfnu eða kóðaðum bytum nær mörkum, senda strax framundan.
- Endurprófun kalla með auðkennishöfuð c, ofstórar sendiefni sem fara yfir ein skipting byta mörk, og þjónustuaðgerð straumkalla fara sjálfkrafa í kringum skiptingaráð, bjóða sjálfstæð PUT bið, til að kveðna á villandi eyðingu skammkalla sama skiptingu þegar framhlið hentar straumbið.

## Sjálfbær vottorðskortun

Fyrir fjölheita TLS og QUIC aðstæður, bjóða vottorðslesna sáttmála og ein kjarna án loka kortun:

- Lakað geymslun samhæfing: hio_cert_trait::CertLoader krefur ekki um Send takmörkun, neðri hluti getur beint haldið þræðaloka tengiþursl; load tekur valfrjálstan SNI (án SNI getur skilað CertScope::Default), og styður Exact og Wildcard skref.
- Samhliða sameining og fráfærslu: hio_cert::CertStore er deilt í einn kjarna Rc, samhliða sömu heita köldlögur sameinuðar í eina upprunabirtingu með tíma stjórnun; styður S3-FIFO og LRU fráfærsluaðgerðir, tóm niðurstaða og villa neikvæð kortun og bakgrunnstíma hreinsun.
- Líftíma örugg eyðing: þegar vottorðslíftíma er staðfest, senda ExpiredCert með blöðuvottorðs SHA-256 merki til CertLoader::remove, til að kveðna á villandi eyðingu nýrra vottorða í samhliða endurnýting aðstæður.
- Milli-samkomulags endurnýtingur: sami CertStore framleiðir og kortar TCP og QUIC þjónustuhöfuð stillingum í gegnum resolve_tcp og resolve_quic aðeins að stilltu ALPN lista, og uppræðir SniResolve gagnvirðuskra til beinnar tengingar við TLS handstafa.

## Hægkveðið slökun og núll afbrot endurhlæs

### Stöðunargagn og tengiðauðning

Þjónninn fylgist með truflunar- og lokunarskeytum með hio_signal::ShutdownFlag (Server::with_shutdown_flag eða fasáðin Server::with_ctrl_c):

- Um leið og skeyti berst hættir þjónninn við að taka við nýjum tengingum, vekur óvirkar langtengingar og loka þeim; jafnframt sendir hann GOAWAY-ramma til virkra HTTP/2- og HTTP/3-tenginga til að tilkynna viðskiptavinum um flutning.
- Bíður þar til óafgreiddar fyrirspurnir og virkir streymar ljúki sér að eðlisfari innan drain_timeout-tímabilsins; eftir tímamarkið losar hann eftirstandandi tengingar í skipulegri röð og hættir keyrslu ferlisins.

### Heit endurræsing á Linux í samvinnu við systemd

Fyrir Linux-arkitektúru með sjálfstæðum atburðarhring fyrir hvert kjarna er hio_restart og hio_quic_dcid notað saman til að framkvæma heita endurræsingu án pakktaps:

- Skipting í kjarna og TCP-flutningur: Hvert vinnukjarni hlustar á höfnina með SO_REUSEPORT. Á Linux býr KernelRouter til sameiginlega vörsluskiptitöflu og festir BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); þegar nýja útgáfan er tilbúin er active_gen-aldinan skipt um svo nýjar tengingar beinist til nýja ferlisins, ásamt net.ipv4.tcp_migrate_req sem flytur handshak-tengingar sem hafa ekki enn verið tekar með accept.
- QUIC-afgreiðsla byggð á DCID: QUIC-þjónninn kóðar töframynsturútgáfu, aldanúmer og vinnukjarnanúmer í marktengingarauðkennið DcidRoute. Innan uppfærslubilsins sendir eBPF-forritið handshak-pakka með löngum haus til nýju aldarinnar en skilar gömlu aldarmerktum gagnapakka með stuttum haus aftur til samsvarandi kjarna í gamla ferlinu; gamla ferlið sendir síðan HTTP/3 GOAWAY til að leiða viðskiptavininn yfir.
- Samhæft ferli með systemd: Þjónueiningin notar Type=notify-stillingu og SdNotify til að tilkynna systemd um ástandið Ready, Reloading og Stopping. Eftir að hafa fært lýsingarstikur BPF-vörsluskiptitöflunnar um Unix-sviðstengi tilkynnir hún gömlu útgáfunni að tæma tengingarnar.
- Endurkall fyrir þróunartæki og takmarkað umhverfi: Á macOS eða í umhverfum þar sem CAP_BPF eða CAP_NET_ADMIN vantar er sjálfkrafa farið yfir á að færa hlustunarlýsingarstikur um Unix-sviðstengi með SCM_RIGHTS (handoff_listener) og tæma tengingarnar með GOAWAY.
