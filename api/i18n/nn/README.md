# hio_api

Ein integrert HTTP-rammeverk (HTTP/1.1, HTTP/2 og HTTP/3) med dynamisk sertifikatcaching og strøymd batchhandsaming, bygd på den trådlokale asynkrone køyremiljøen til hio og den kolonneorienterte binære kodings- og dekodingsløysinga [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

RPC-forespurnader nyttar konsekvent PUT; inndata, utdata og forretningsfeil blir alle kodade med icode. Éin forespurnad støttar fleire samtidige kall og strøymd utskilling frå tenaren, og gjennom rein konvensjon og null makroar blir det automatisk generert inkrementelle enumar og klientmodular for nettlesarkall.

## Designmål

- Einheitleg fleirprotokolltenar: HTTP/1.1 blir levert som standard, medan TLS, HTTP/2 og heileigenutvikla QUIC og HTTP/3 blir aktiverte etter behov. Utad blir det eksponert ein konsistent abstraksjon for ruting og strøymde svar.
- Trådlokal låsfri arkitektur: Modellen med éin hendingssløyfe per kjerne frå hio blir vidareført. I varmpathen blir det ikkje innført låsar mellom kjernar, atomære operasjonar eller dynamisk distribusjon og innpakking; mellomvarekjeda blir monomorfisert under kompilering.
- Gruppa batchhandsaming og fleirstrøymar: Det er mogleg å knyte uavhengig mellomvare til ruter. Samtidige kall på same rute blir pakka i éin enkelt PUT-forespurnad; tenaren køyrer dei samstundes og skriv dei tilbake i ferdigstillinga rekkjefølgje gjennom eksplisitt oppdelte strøymar, med støtte for kontinuerleg utskilling per einskildt kall.
- Barriere for skriving av hovud: Kodegeneratoraren skannar grensesnittsignaturane under kompilering for å sjå om dei inneheld SetCookie eller SetHeader, og genererer RpcHandler::writes_head. Tenaren utset sendinga av svarhovudet til alle hovudskriv-kall er ferdige, deretter blir hovuda sende samla og strøyminga held fram.
- Låsfri dynamisk sertifikatcaching per kjerne: Sertifikat lastast inn etter behov basert på SNI, og samtidige forespurnader blir slått saman. Wildcard-deling og tilbakekall ved utløp blir støtta, og same cache-instans leverer separate TCP- og QUIC-tenarkonfigurasjonar basert på ALPN.
- Kodegenerering med rein konvensjon og null makroar: Rust-syntaksen blir analysert for å skanne konvensjonskatalogar og offentlege asynkrone funksjonar. Funksjonsenumar og distributørar med nummer som aldri blir ombruka, blir vedlikehaldne inkrementelt. I samsvar med [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) blir det generert JS-modular med behovsstyrt trepruning og fullstendige typeerklæringar.
- Usynleg automatisk batchsamling og CAPTCHA-gjenforsøk: Nettlesarkøyremiljøet utfører mikrooppgåver etter rute og samlar dei automatisk i batchar; strøymde tenarkall blir sende uavhengig og kan avbrytast. Når ein CAPTCHA-statuskode blir utløyst, blir popupar ikkje samla; kvar kall blir sendt på nytt separat, og legitimasjonane blir returnerte i forespurnadshovudet.
- Avbrotfri omstart og elegant nedstenging: ShutdownFlag-signalet blir integrert for å tømje køyrande oppgåver ved nedstenging. For Linux blir det levert ein varm omstartprosess utan pakketap i samarbeid med systemd, som omfattar TCP-migrering og QUIC-kjernruting basert på DCID-koding.

## Modulinndeling

api-katalogen inneheld berre RPC-komponentane på høgare nivå:

- api/core (hio_api_core): Kjernekomponenten for strøymd batchhandsaming basert på icode. Han definerer eksplisitt oppdelte svarrammar, State-statuskodar, Ctx-forespurnadskontekstar og eigenskapslesing, cache for uttrekkjarar innan same batch, writes_head-barrieren for RpcHandler og StreamTx.
- api/cookie (hio_api_cookie): Mellomvare for einingscookies og uttrekkjar for DeviceId. Éin i Cookie ber eit fastlanga identifikasjonsnummer og utferdingsdato.
- api/captcha (hio_api_captcha): Uttrekkjar for legitimasjon ved CAPTCHA-gjenforsøk; dekodar upakka base64url frå c-hovudet.
- api/gen (hio_api_gen / hio-api-gen): Kommandolinjeverktøy for skanning av Rust-syntaks og kodegenerering. Analyserar parametrar med clap_args og produserer stabile, inkrementelle Func-enumar, ein tenardistributør, frontendmodular for koding og dekoding samt typeerklæringar.
- api/js: Klientkjøretid i nettlesaren, _.js, som tilbyr ei kø for automatisk batchsamling av mikrooppgåver, analyse av oppdelte strøymar, uavhengige CAPTCHA-gjenforsøk og handtakar for statuskodar.

## Ergonomi for backend

### Grensesnittdefinering med rein konvensjon og null makroar

Referer til katalogkonvensjonen i [hpc](https://github.com/i18n-site/hpc). Offentlege undermodular i rotkatalogen blir skanna og svarar til rutegrupper; offentlege asynkrone funksjonar i undermodulane blir eksponerte direkte som grensesnitt, utan at prosessmakroar treng merkast på forretningsfunksjonane.

Katalogmappinga ser til dømes slik ut:

- pub mod pub_api i api/mod.rs blir eksponert som rutegruppa gen::pub_api
- pub async fn signin i api/auth.rs blir eksponert som eit grensesnitt i denne gruppa

Parametrar blir skilde automatisk etter type under syntaksanalysen:

- Rammeverkprimitivar og handtarar, mellom anna &Ctx, SetCookie, SetHeader og StreamTx, blir ikkje tekne med i parameterlista for frontenden.
- Uttrekkjarar blir deklarerte konsekvent med Ext, til dømes Ext(user): Ext<AuthUser>. Forretningstypar blir skrivne med fullstendig sti, som Ext<hio_srv_mw::Ip> eller Ext<hio_api_cookie::DeviceId>, og blir automatisk henta ut frå tenarkonteksten.
- Alle øvrig parametrar blir mappa til inndata for frontendkall i den deklarerte rekkjefølgja, og heile settet blir overført med icode-koding.

Døme på korleis ein forretningsfunksjon kan skrivast:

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

// Eit argument: Den andre generiske parameterten kan utelatast når ein ikkje treng ein eigen feiltype
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Eigen uttrekkjar og sterktypa forretningsfeil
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

// Grensesnitt for skriving av svarhovud: Dersom signaturen inneheld SetCookie eller SetHeader, blir writes_head i den genererte koden merkt som true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnerer ein CAPTCHA-statuskode med valfri challenge-last
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Forretningsfeil blir automatisk konverterte til sterktypa feilrammar med ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Strøymd utskilling frå tenaren: Send kontinuerleg element gjennom StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Dersom klienten koplar frå, returnerer send ein feil; avslutt straks og frigjer oppgåva oppstrøms
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Uttrekkjarar og batchcache

Samtidige kall innan same batch deler forespurnadskonteksten Ctx. Når ein eigen uttrekkjar implementerer Extract, blir han cacha i den trådlokale konteksten etter TypeId innan same batch, slik at fleire samtidige underkall ikkje treng å undersøkje innloggingsstatusen eller databasen på nytt.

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
      // Avbryt det aktuelle underkallet direkte med ein rammeverkstatuskode
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barriere for skriving av hovud og samtidig køyring

HTTP-svarhovudet må sendast før den første ramma av svarinnhaldet, elles kan tenaren ikkje lenger sende Set-Cookie.

Kodegeneratoraren lagar RpcHandler::writes_head(&self, func_id: u32) -> bool basert på signaturen til forretningsfunksjonen. Tenaren skiftar utskilingsmodus etter om batchen inneheld hovudskriv-kall:

- I ein vanleg batch utan grensesnitt som skriv hovud, skriv den ytre mellomvaren straks ut HTTP-svarhovudet; underkalla blir køyrde samstundes og skriv rammene tilbake i ferdigstillinga rekkjefølgje.
- Når ein batch inneheld skrivehodsgrunnleggjande, startar alle subkall framleis koncurrent, men utfylling av HTTP-svarhoder vert utsett opptil alle skrivehodsgrunnleggjande er fullførte; rammene frå vanlege kall som fullfører seg først vert lagra i ein minnebffer, og når det siste skrivehodsgrunnleggjande er fullført eller forlèt tidleg, vert svarhodene samskrivne og sende umiddelbart, deretter vert bfferen drenert og direkte stroomutgang gjenoppteken.

### Rute, mellomlag og oppstart

Ruten bruker kjedeforma generisk montering og støttar samspel av vanlege HTTP-ruter og gruppepartisjeringsruter; alle rutar og mellomlag vert monoteiserte kombinert ved kompileringsfasen, utan dynamisk distribusjonsoverhald. Lag vert vikle frå innsida og utover etter registreringsrekkefølge, seinare registrerte lag ligg utanfor og mottar requestene først.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Opne gruppe: monter einskildrings-Cookie-mellomlag
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autorisasjonsgruppe: kan kople til eigne mellomlag etter behov før dei vert samskrivne i hovudruten
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Vanlege HTTP-ruter
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Felles ytre mellomlag
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Einskildrings-Cookie krevd eksplisitt aktiverte kredensialar for kryssdomene
        .with_credential(true)
        // Gjenforsøkskodehode for autentiseringskode krevd eksplisitt frilaus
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

Grunnlaget hio_srv::Server gir drivar eksplisitte innløp Server::on(core, addr) og Server::with_listener(listener); når h3-funksjonaliteten er slått på, kan ein via with_alt_svc og serve_h3(app, h3_cfg) tena HTTP/1.1, HTTP/2 og HTTP/3 samstundes på same port, med same sett av rutar, mellomlag og nedleggjingsmerke.

### Mellomlag og request-verktøy

Basert på [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) og [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), utvikla som trådslokale mellomlag og ekstraktorar. Einskildrings-Cookie vert levert av `hio_api_cookie`, generiske HTTP-mellomlag av `hio_srv_mw`, og autentiseringskodekredensialar av `hio_api_captcha`:

- CookieI: berre brukar éin i-Cookie, der verdien er seksten byte einskildringsidentifierar pluss fastlengd fire teikn si utstillingsdato; ved mangel eller uvalidt genererer ein tilfelle byte og koder som base64url for utsending, med eigenskapar HttpOnly, Secure, Path=/, Partitioned, og gyldigheitsett på fire hundre dagar som øvre grense.
- Automatisk forlenging: når utstillingsdatoa er eldre enn standard forlengingsintervall på omtlag tolv dagar, eller ligg i framtida, vert same i sendt på nytt og utstillingsdatoa oppdatert; requestar innan intervallet skriv ikkje svarhode. Kantnåddtena tek dei første 22 teikna som stabil rute-nøkkel.
- Domenestrategi: standard bruker CookieDomain::AUTO_TLD for å trekke ut den siste hovuddomeneetiketten frå request Host (kan justerast via with_tld_level), og støttar òg CookieDomain::fixed for fastsett domen eller CookieDomain::HOST_ONLY som berre gjeld gjeldande Host.
- RealIp: standard legg ikkje tillit til mellommann requesthoder; etter kall til .trusted() vert klienten sin sanne adresse løyst etter prioritetsrekkefølga CF-Connecting-IP, X-Real-IP, X-Forwarded-For, og når ikkje treft eller tillit ikkje er aktivert, fell ein tilbake til motpartadressen på tilknytinga.
- CaptchaToken: les base64url autentiseringskodekredensialar frå gjenforsøksrequesthode c og injiserer dei i konteksten for grunnleggjande verifisering.
- Cors: støttar CorsOrigin::Any, CorsOrigin::Echo og CorsOrigin::Fixed, fangar opp OPTIONS-forhandsjekk automatisk og returnerer 204; standard berre tillat content-type, autentiseringskodehodet vert legd til via allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: validerer byte lengdsgrense for requestlegemet i mellomlagfasen, og returnerer 413 Payload Too Large ved overskriding.
- TraceLog: ved aktivert tilsvarende Info-loggmål, registrerer kvar sin metode, sti, statuskode, motpartadresse og mikrosekundvarigheit for kvar request.

## Linjeprotokoll og statuskoder

### Framdeling av request og svar

Requestmetoden er fastsett som PUT, requestlegemet er eina icode-kod CallLi:

- id_li: kallsekvensliste, sekvensnumra er unike innanfor same batch
- func_li: funksjonselegnumsliste
- arg_li: icode-kod bytear for tilsvarende inngangsparametrar

Svaret returnerer HTTP 200, med eksplisitt lengd-basert framdeling inne i HTTP/1.1 Transfer-Encoding: chunked eller HTTP/2 og HTTP/3 DATA-strømar, der parsing er uavhengig av transportsjiktets pakkegrenser:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Forskjonge call_id innanfor same batch vert skrivne tilbake i faktisk fullføringsrekkefølge; serverstømmande grunnleggjande sender fleire StreamItem-rammar i rekkefølge for same call_id, og til slutt StreamEnd eller feilramme. Når call_id er 0, tyder det batch-nivå rammefeil som heil batch dekodingsfeil, mengde- eller storleiksoverskriding.

### Statuskodedefinisjonar

Grunnlaget bruker u8 for status for eitt kall, og rammevernet reserverer følgjande semantikk:

- Ok: einar kall vellukka, last er icode-bytea for returnverdien
- StreamItem: stømmen sending av eitt dataelement, last er icode-bytea for elementtypen
- StreamEnd: stømmen sending avslutta normalt, last er tom
- Err: forretningslaget returnerer feil, last er icode-bytea for grunnleggjande-feiltypen
- Captcha: krevd maskin-menneske verifisering, last er valfri autentiseringskodes utfordringsdata
- NeedSignin: ikkje innlogga eller innslogdsstatus forfalt
- NoPermission: utilstrekjande løyve
- RateLimit: ratavgrensing utløyst
- MissFunc: funksjonsnummer finst ikkje eller er nedtekt
- ArgsInvalid: dekoding av requestlegeme, inngangsparametrar eller autentiseringskodes requesthode mislukka
- BatchLimit: tal på kall eller laststorleik for eitt batch overskrider øvre grense
- Internal: uventa intern feil på serveren
- MiddlewareErr: mellomlag avvist eller utføring mislukka

### Autentiseringskode gjenforsøksmekanisme

Når fleire concurrente subkall utløys Captcha samstundes, slår fronten ikkje saman autentiseringskodes popup, men utløys uavhengig for kvar call_id den brukaren registrerte asynkrone autentiseringskodefunksjonen; etter å ha henta kredensialet, send han ein enkelt PUT-request på nytt og send base64url kredensialet via HTTP-requesthode c direkte til serveren.

## Kodgenerator og inkrementell utvikling

### Skanning og kommandoparametrar

Kommandolinjeværkøyet parser parametrar basert på clap_args og skannar opne modular og funksjonar i den angitte kjeldekodekatalogen:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Plasseringsparameter: Rust API kjeldekodekatalogsti (inneheld mod.rs eller lib.rs)
- --rs: utskriftskatalog for genererte Rust-tall, rutebindingar og dispatcher
- --js: utgangsmappe for genererte frontend-kodek/avkodek, grensesnittfunksjonar og typeerklæringar
- --runtime: sti for import av frontend-køretid i generert kode, standard er ./_.js
- --icode-pkg: pakkenamn for icode-grunnkøretid som blir importert i generert kode, standard er @i18n.site/icode
- --bigint-type: knytte oppgjevne typealiasar til BigInt-kodek/avkodek (u64n eller i64n), støttar komma-separert eller gjentekne innstillingar

### Generering av inkrementelt stabile enumerasjonar og inndatastrukturar

Ved kvar skanning les systemet først dei eksisterande genererte filene og synkroniserer dei opphavlege numra etter fullstendig funksjonsnamn. Nye funksjonar får nummer i rekkjefølgje, medan sletta funksjonar verdsommar som kommentarar med reserverte nummer som aldri blir brukt på nytt. Dersom ein funksjon med same namn blir gjenoppretta seinare, blir det opphavlege nummeret teke i bruk att, for å sikre protokollkompatibilitet mellom versjonar under gråutrulling og varmstart:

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

Inndata for forretningsfunksjonar, med unntak av rammeverkparametrar, blir handsama automatisk etter desse reglane:

- Ved null forretningsparametrar blir det sendt ein tom nyttelast utan å generere noka ekstra struktur.
- Viss den einaste forretningsparametaren allereie er ein eigendefinert struktur, blir denne strukturen brukt direkte.
- Ein enkelt skalar, behaldar eller enumerasjon som inndata, og funksjonar med fleire parametrar, fører til at systemet automatisk syntetiserer ei skjult inndatastruktur i den genererte fila. Ho kan då bere icode-metadata som ettermerking, slik at valfrie parametrar kan leggjast til i enden utan å bryte kompatibiliteten med gamle klientar.
- Viss ein forretningsfunksjon tek imot parametrar som &str eller &[u8], får den genererte inndatastrukturen automatisk livslengdeparametrar og lånar data frå førespørselsbufferen for avkoding utan kopiering. Etterfølgjande Option-parametrar i enden får automatisk icode-merking for standardverdiar.

### Sporing og validering av type-rekkjebærarheit

Skannaren tek utgangspunkt i rottypane til grensesnitta som blir eksponerte av kvar rute, og sporer vidare eigendefinerte strukturar, enumerasjonar og typealiasar som blir refererte på tvers av modular og arbeidsområde gjennom inndata, returverdiar, StreamTx-postar og forretningsfeil:

- Berre typar som faktisk er rekkjebærar i grensesnittet, blir genererte. Interne, private datastrukturar blir ikkje eksponerte for frontend.
- Generiske strukturar blir instansiert med dei faktiske parametrane i grensesnittet; typealiasar blir automatisk følgde og kartlagde.
- Attributta skip og fast default på synkroniserte felt blir overførte. Dersom standardverdien inneheld komplekse uttrykk som ikkje kan evaluerast statisk, blir det rapportert ein feil under skanninga.
- For heiltalstypar som krev full 64-biters presisjon kan ein med --bigint-type kople oppgjevne aliasar til BigInt-kodek/avkodek, slik at ein unngår presisjonstap i nettlesarar som bruker flyttal med dobbel presisjon.
- Viss ein rekkjebær eigendefinert type manglar icode sin Encode- eller Decode-deriverte, blir feilen lokalisert direkte til filstaden under skanninga.

### Struktur og kommentarformidling for JS-produkt

Med utgangspunkt i den statiske kompileringstilen i [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) blir frontend-koden generert reint i Rust, utan krav til Node- eller Bun-køretid som vert:

- Strukturar og tuplar blir framleis framstilte som kompakte posisjonsbaserte arrayar. Under kompilering blir gjenbrukte opphavlege kombinatorar henta ut til dei delte filene _e.js og _d.js, medan typar med same signatur blir eksporterte på nytt for gjenbruk, i samspel med pakkaren si rista-bort-ufyr-kode-funksjon.
- For kvar struktur blir det òg generert eit konstantobjekt med feltindeksar. Det støttar både dekonstruksjon av arrayar og tilgang til felt via namn med indekskonstantar, utan noka overhead frå objektinnpakking.
- Enumerasjonar utan nyttelast blir genererte som namngjevne heiltalskonstantobjekt, medan enumerasjonar med nyttelast blir genererte som skiljande tupelforeiningar. Forretningsfeil-enumerasjonar og -strukturar blir automatisk knytte til feilavkodarane for dei tilhøyrande kalla.
- Kvar grensesnittfil importerer grunnleggjande kallprimitivar frå ./_.js og knyter automatisk til funksjonsnummer, inndatakodekar, utdataavkodekar og feilavkodekar.
- Det blir òg generert fullstendige .d.ts-deklarasjonsfilar som nyttar namngjevne tuplar i TypeScript til å bevare alle feltnamn, feltindekskonstanttypar og enumerasjonsvariantdefinisjonar.
- Dokumentasjonskommentarar frå Rust-kjeldekoden blir overførte automatisk til funksjonar, parametrar, strukturar, felt og enumerasjonsvarianter i dei genererte .js- og .d.ts-filene.

## Ergonomi for frontend

### Konfigurasjon av køretid

Frontend-køretida ./_.js eksporterer State, StatusError og desse miljøkonfigurasjonshakane:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Still inn grunnadresse for grensesnittet eller ruteprefiks
setBase('/api')

// Valfritt: juster øvre grense for gruppering (standard er høgst 64 oppføringar og 256 KiB per gruppe)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrer logikk for asynkron vising av verifikasjonskode; kvart utløysing blir kalla separat utan samling
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrer ein global krok for statuskodar; returverdien kan nyttast til å avregistrere abonnement
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Forretningskall og automatisk gruppering

Dei genererte frontend-funksjonane fungerer som vanlege asynkrone funksjonar. Køretida held køar for uteståande kall per rute og støttar overføring av signal og headers via ein valfri parameter heilt til slutt:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Kall til same rute innanfor same eventloop blir automatisk samla til éin PUT via mikrooppgåver
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Felt kan nåast ved dekonstruksjon eller med indekskonstantar for strukturar, utan ekstra innpakka objekt
const [uid, name] = user
console.log(uid, name, user[User.name])

// Sterkt typa forretningsfeil blir avkoda og kasta automatisk
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Passordet er feil')
  }
}

// Strøyming frå tenestaren returnerer ein AsyncIterable som kan avbrytast aktivt med AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hei', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Reglar for gruppering og direkte sending:

- Ein-kallsinnlegg til same rute blir lagde i køen, og mikrooppgåva for tømming blir planlagd straks den første posten blir lagd. Dersom talet på køpostar eller talet på kodeteikn når øvre grense, blir gruppa sendt straks.
- Forsøk på nytt av førespørsler med verifikasjonskoden i hovudet c, svært store nyttelastar som overskrid bytegrensa for éin gruppe, og strøymingskall frå tenestaren går automatisk runt køen for gruppering og startar kvar sin eiga PUT-førespørsel. Slik unngår ein at avbryting av ein strøymingsførespørsel i frontend ved eit uhell òg avbryter kortare kall i same gruppe.

## Dynamisk sertifikatcache

For scenario med fleire domenenamn, TLS og QUIC blir det levert ein kontrakt for sertifikatlasting og ein låsfri cache med éin kjerne:

- Uavhengig lagringstilpassing: hio_cert_trait::CertLoader krev ikkje Send-grensa, og underlaget kan halde direkte på trådlokale tilkoblingspoolar. load tek imot ein valfri SNI (ved manglande SNI kan han returnere CertScope::Default) og støttar både Exact- og Wildcard-område.
- Samtidig samling og utskifting: hio_cert::CertStore blir delt via Rc på éin kjerne. Samtidige kalde innlastingar for same domene blir samla til éin oppslag hos opphavet og styrt av tidsavbrot. Han støttar S3-FIFO og LRU for utskifting, negativ caching av tomme resultat og feil, samt periodisk rydding i bakgrunnen.
- Sikker sletting ved utløp: Når eit sertifikat blir oppdaga som utløpt, blir ein ExpiredCert med SHA-256-fingeravtrykket til bladsertifikatet sendt til CertLoader::remove. Slik unngår ein at eit nytt sertifikat blir sletta ved uhell under samtidige fornyingar.
- Gjenbruk på tvers av protokollar: Same CertStore genererer og cachar TCP- og QUIC-serverkonfigurasjonar separat via resolve_tcp og resolve_quic, etter dei konfigurerte ALPN-listene. Han implementerer òg SniResolve og kan koplast direkte til TLS-handskjaking.

## Elegant nedstenging og omstart utan avbrot

### Nedstengingssignal og tømming av tilkoblingar

Tenaren lyttar etter avbrotssignal og avslutningssignal via hio_signal::ShutdownFlag (Server::with_shutdown_flag eller fasaden Server::with_ctrl_c):

- Så snart signalet blir mottatt, stoppar han umiddelbart å ta imot nye tilkoplingar, vekkjer inaktive langvarige tilkoplingar og stengjer dei; samstundes sender han GOAWAY-rammer til aktive HTTP/2- og HTTP/3-tilkoplingar for å varsle klientane om migrering.
- Ventar på at pågåande førespurnader og aktive straumar sluttar naturleg innanfor drain_timeout-vindauget; etter tidsutløp blir dei attverande tilkoplingane rydda systematisk, og prosessen avsluttast.

### Linux-variomstart i samordning med systemd

For den Linux-arkitekturen med uavhengig eventloop per kjerne gjev hio_restart og hio_quic_dcid saman ein varmstart utan pakketap:

- Kjernebasert trafikkfordeling og TCP-migrering: Kvart arbeidskjerne lyttar på porten via SO_REUSEPORT. På Linux opprettar KernelRouter ei delt kartleggingstabell og monterer BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Når den nye instansen er klar, byttast active_gen-generasjonen slik at nye tilkoplingar går til den nye prosessen, og net.ipv4.tcp_migrate_req nyttast til å migrere handskakingstilkoplingar som enno ikkje er henta ut med accept.
- QUIC-ruting basert på DCID: QUIC-tenaren kodar versjonsnummeret med magisk tal, generasjonsnummer og arbeidskjerneidentifikatoren inn i måltilkoplingsidentifikatoren DcidRoute. I oppgraderingsvindauget sender eBPF-programmet handskakingspakkar med lang hovuddel til den nye generasjonen, medan datapakkar med kort hovuddel som ber den gamle generasjonen, blir sende tilbake til den tilhøyrande kjernen i den gamle prosessen, som deretter sender HTTP/3 GOAWAY for å leie klientane over.
- Samordning med systemd: Tenareenheita nyttar Type=notify-modus, og SdNotify melder Ready-, Reloading- og Stopping-statusar til systemd. Deretter overfører ein filskildarane for BPF-kartleggingstabellen via ein Unix-domene sokkel før den gamle instansen blir varsla om å tømme opp.
- Tilbakefall for utviklingsmaskiner og avgrensa miljø: På macOS eller i miljø der CAP_BPF / CAP_NET_ADMIN manglar, blir løysinga automatisk nedgradert til å overføre lyttarfilskildarane via SCM_RIGHTS i ein Unix-domene sokkel (handoff_listener), kombinert med GOAWAY for å tømme opp tilkoplingane.
