# hio_api

Et enhetlig HTTP-rammeverk (HTTP/1.1, HTTP/2, HTTP/3) med dynamisk sertifikatcaching og strømbasert batchbehandling, basert på den trådlokale asynkrone kjøretiden hio og [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) for kolonnebasert binær kodering og dekoding.

RPC-forespørsler bruker konsekvent PUT. Både inndata, utdata og forretningsfeil kodes med icode. En enkelt forespørsel støtter flere samtidige anrop og strømbasert serverpush. Ved hjelp av rene konvensjoner og null makroer genereres inkrementelle enum-er og anropsmoduler for nettleseren automatisk gjennom skanning.

## Designtarget

- Enhetlig flerprotokollserver: HTTP/1.1 tilbys som standard. TLS, HTTP/2 samt egenutviklet QUIC og HTTP/3 aktiveres etter behov via funksjonsflagg. En konsistent abstraksjon for routing og strømbaserte responser eksponeres utesiden.
- Trådlokal låsfri arkitektur: Modellen med én eksklusiv event loop per kjerne fra hio videreføres. Hot paths unngår kjerneoverskridende låser, atomære operasjoner og dynamisk distribusjon med boxing. Middleware-kjeden statifiseres under kompilering.
- Gruppebasert batchbehandling og flerkanalsstrømmer: Uavhengig middleware kan festes til en rute. Samtidige anrop på samme rute pakkes i én enkelt PUT-sending. Serveren utfører dem parallelt og skriver dem tilbake i ferdighetsrekkefølge gjennom eksplisitt rammeindelt strømming. Samtidig støttes kontinuerlig serverpush for enkeltanrop.
- Barrieremekanisme for skrivehoder: Kodegeneratoren skanner under kompilering om grensesnittsignaturer inneholder SetCookie eller SetHeader, og genererer RpcHandler::writes_head. Serveren utsetter utsendelsen av responsheadere frem til alle skrivehodeanrop er fullført. Når alt er klart, sendes hodene samlet, og strømmingen gjenopptas.
- Låsfri dynamisk sertifikatcaching per kjerne: Sertifisater lastes inn etter behov basert på SNI, og samtidige forespørsler slås sammen. Wildcards deles, og ekspireringscallbacks støttes. Samme cache-instans leverer separate serverkonfigurasjoner for henholdsvis TCP og QUIC basert på ALPN.
- Kodegenerering med rene konvensjoner og null makroer: Rusts syntaksanalysering brukes til å skanne konvensjonskataloger og offentlige asynkrone funksjoner. Enum-er for funksjoner og distributører, der numre aldri gjenbrukes, oppdateres inkrementelt. I tråd med [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) genereres JS-moduler med behovsstyrt tree-shaking og fullstendige typeerklæringer.
- Umerkelig automatisk batching og gjenforsøk ved CAPTCHA: Nettleserkjøretiden utfører mikrooppgaver per rute og slår anrop sammen automatisk. Strømbaserte anrop til serveren sendes uavhengig og kan avbrytes. Når en CAPTCHA-statuskode utløses, unngås sammenslåing av popup-vinduer; hvert anrop sendes på nytt separat, og legitimasjon overføres tilbake via forespørselshoder.
- Null-avbruddsstart og elegant nedstenging: ShutdownFlag-signalet integreres for tømme køer ved nedstenging. For Linux tilbys en null-pakketap-prosess for varmestart i samarbeid med systemd, som dekker TCP-migrering og QUIC-kernerouting basert på DCID-kodning.

## Modulindeling

api-katalogen inneholder bare RPC-komponenter på øvre nivå:

- api/core (hio_api_core): Strømbasert batchkjernemotor bygget på icode. Definerer eksplisitt rammeindeling av responser, State-statuskoder, Ctx-forespørselskontekst med attributtlesing, cache for ekstraktorer innenfor samme batch, skriverhodebarrieren RpcHandler::writes_head samt StreamTx.
- api/cookie (hio_api_cookie): Middleware for enhetscookies og ekstraktor for DeviceId. En enkelt iCookie inneholder et fastlangt identifikasjonsnummer og utstedelsesdato.
- api/captcha (hio_api_captcha): Ekstraktor for legitimasjon ved gjenforsøk med CAPTCHA. Dekoder base64url uten padding fra c-hodet.
- api/gen (hio_api_gen / hio-api-gen): Kommandolinjeverktøy for skanning av Rust-syntaks og kodegenerering. Parametrene parses med clap_args, og verktøyet produserer stabile, inkrementelle Func-enum-er, serverdistributører, frontendmoduler for kodering og dekoding samt typeerklæringer.
- api/js: Nettleserkjøretid i form av _.js. Tilbyr en kø for automatisk batching av mikrooppgaver, analyse av rammeindelt strøm, uavhengige gjenforsøk ved CAPTCHA og håndtakere for statuskoder.

## Ergonomi for backend

### Grensesnittsdefinisjon med rene konvensjoner og null makroer

Følg katalogkonvensjonen i [hpc](https://github.com/i18n-site/hpc). Offentlige undermoduler i rotkatalogen skannes og tilsvarende rutegrupper opprettes. Offentlige asynkrone funksjoner i undermodulene eksponeres direkte som grensesnitt, uten at prosessmakroer må merkes på forretningsfunksjonene.

Katalogmappingen ser for eksempel slik ut:

- pub mod pub_api i api/mod.rs eksponeres som rutemodulen gen::pub_api
- pub async fn signin i api/auth.rs eksponeres som et grensesnitt i denne gruppen

Parametere skilles automatisk under syntaksanalysering basert på type:

- Rammeverkprimitiver og håndtak, inkludert &Ctx, SetCookie, SetHeader og StreamTx, inkluderes ikke i frontendparameterlisten.
- Ekstraktorer deklareres konsekvent med Ext, for eksempel Ext(user): Ext<AuthUser>. Forretningstyper skrives med full stige, for eksempel Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, og hentes automatisk fra serverkonteksten.
- Alle øvrige parametere mappes i deklarasjonsrekkefølge til inndata for frontendanrop og overføres samlet med icode-kodning.

Eksempel på implementasjon av en forretningsfunksjon:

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

// En-args-anrop: Den andre generiske parameteren utelates når ingen egendefinert feiltype er nødvendig
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Egendefinert ekstraktor og forretningsfeil med sterk typing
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

// Grensesnitt for skriving av responsheadere: Dersom signaturer inneholder SetCookie eller SetHeader, merkes writes_head i den genererte koden som true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnerer en CAPTCHA-statuskode med en valgfri challenge-last
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Forretningsfeil konverteres automatisk til feilrammer med sterk typing via ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Strømbasert serverpush: Send poster kontinuerlig via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Når klienten bryter forbindelsen, returnerer send en feil. Avslutt umiddelbart og frigjør oppstrømsoppgaven
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktorer og cache innenfor samme batch

Samtidige anrop innenfor samme batch deler forespørselskonteksten Ctx. Når en egendefinert ekstraktor implementerer Extract, lagres den i den trådlokale konteksten etter TypeId innenfor samme batch, slik at flere samtidige underanrop unngår å undersøke innloggingsstatus eller databasen på nytt.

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
      // Avbryt umiddelbart det aktuelle underanropet med en rammeverkstatuskode
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Skrivehodebarriere og parallell kjøring

HTTP-responsheadere må sendes før første responsbodysegment, ellers kan serveren ikke lenger sende Set-Cookie.

Kodegeneratoren lager RpcHandler::writes_head(&self, func_id: u32) -> bool basert på signaturene til forretningsfunksjonene. Serveren skifter utskriftsmodus etter om batchen inneholder anrop som skriver hoder:

- I en vanlig batch uten grensesnitt for skriving av hoder skriver den ytre middleware-komponenten HTTP-responsheadere umiddelbart etter at hodene er ferdige. Deretter utføres underanropene parallelt, og resultatene skrives tilbake i ferdighetsrekkefølge.
- Når en batch inneholder skrivehodegrensesnitt, startes alle underanrop fortsatt samtidig og parallelt, men utskivingen av HTTP-responsheader utsettes inntil alle skrivehodegrensesnittene er ferdige. Vanlige anropsrammer som fullføres først, lagres midlertidig i en minnebuffer. Når det siste skrivehodegrensesnittet fullføres eller avsluttes før tid, slås responsheaderne sammen og sendes umiddelbart, deretter tømmes bufferen og den direkte strømutskriften gjenopptas.

### Ruting, mellomvare og oppstart

Rutingen bruker kjedeformet generisk oppbygning og støtter både vanlig HTTP-ruting og gruppert batchruting side om side. All ruting og mellomvare kombineres som monomorfiske enheter under kompilering, uten overhead fra dynamisk distribusjon. Lagene pakkes inn fra innsiden og utover i registreringsrekkefølgen; senere registrerte lag ligger ytterst og mottar forespørselen først.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Offentlig gruppe: monter mellomvare for enhetsidentifikasjonscookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Godkjenningsgruppe: kan etter behov utstyres med egen mellomvare før den slås sammen med hovedrutingen
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Vanlig HTTP-ruting
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Felles ytre mellomvare
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin for enhetscookies krever at legitimasjon aktiveres eksplisitt
        .with_credential(true)
        // Hodet for kaptcha-gjenforsøk må slippes igjennom eksplisitt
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

Den underliggende hio_srv::Server tilbyr eksplisitte innganger for å drive serveren: Server::on(core, addr) og Server::with_listener(listener). Når h3-funksjonaliteten er aktivert, kan with_alt_svc og serve_h3(app, h3_cfg) bruke samme port til å betjene HTTP/1.1, HTTP/2 og HTTP/3 samtidig, med deling av samme ruting, mellomvare og avslutningsflagg.

### Mellomvare og verktøy for forespørsler

Se [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) og [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) for utledning av trådlokale mellomvarer og ekstraktorer. Enhetscookies leveres av `hio_api_cookie`, generell HTTP-mellomvare av `hio_srv_mw`, og kaptcha-legitimasjon av `hio_api_captcha`:

- CookieI: Bruker bare én i-cookie, med en verdi bestående av et sekstenbytes enhetsidentifikator og en fast fireteikens utstedelsesdato. Hvis verdien mangler eller er ugyldig, genereres tilfeldige bytes, kodes som base64url og sendes tilbake. Egenskapene er HttpOnly, Secure, Path=/ og Partitioned, med gyldighetsperiode satt til en øvre grense på firehundre dager.
- Automatisk fornyelse: Hvis utstedelsesdatoen overstiger det standard fornyelsesintervallet på omtrent tolv dager, eller ligger i fremtiden, sendes samme i-cookie på nytt med oppdatert utstedelsesdato. Forespørsler innenfor intervallet skriver ingen responsheader. Edge-proksier bruker de første 22 tegnene som en stabil rutenøkkel.
- Domenestrategi: Som standard brukes CookieDomain::AUTO_TLD for å hente den siste domeneteksten fra forespørselens Host (antallet tekster kan justeres med with_tld_level). Det støttes også CookieDomain::fixed for et fast domene og CookieDomain::HOST_ONLY for å gjelde bare gjeldende Host.
- RealIp: Som standard stoles det ikke på proxyforespørselshoder. Etter at .trusted() er kalt, utledes klientens sanne adresse i prioriteringsrekkefølgen CF-Connecting-IP, X-Real-IP, X-Forwarded-For. Hvis ingen av dem treffes, eller tillit ikke er aktivert, brukes adressen til den tilkoblede parten.
- CaptchaToken: Leser base64url-kaptcha-legitimasjonen fra gjenforsøkshodet c og injiserer den i konteksten, slik at grensesnittet kan verifisere den.
- Cors: Støtter CorsOrigin::Any, CorsOrigin::Echo og CorsOrigin::Fixed, og fanger automatisk opp OPTIONS-forkjørsforespørsler og returnerer 204. Som standard tillates bare content-type; kaptcha-hodet legges til med allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: Kontrollerer den maksimale byte-lengden på forespørselsinnholdet i mellomvarefasen og returnerer 413 Payload Too Large dersom grensen overskrides.
- TraceLog: Registrerer metode, sti, statuskode, motpartsadresse og forbrukte mikrosekunder for hver forespørsel når tilsvarende Info-loggmål er aktivert.

## Linjeprotokoll og statuskoder

### Oppdeling av forespørsler og responser i rammer

Forespørselsmetoden er fastsatt til PUT, og forespørselsinnholdet er en enkelt CallLi kodet med icode:

- id_li: Liste over anropssekvensnumre; numrene er unike innenfor samme batch
- func_li: Liste med enumerasjonsnumre for funksjoner
- arg_li: Liste over icode-kodede bytes for tilhørende inndata

Responsen returnerer HTTP 200. I HTTP/1.1 med Transfer-Encoding: chunked eller i DATA-strømmer i HTTP/2 og HTTP/3 brukes rammer med eksplisitt lengde, slik at parsningen er uavhengig av transportlagets pakkegrenser:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Innenfor samme batch skrives ulike call_id-verdier tilbake i den rekkefølgen de faktisk fullføres. Et strømbasert servergrensesnitt sender flere StreamItem-rammer for samme call_id, etterfulgt av StreamEnd eller en feilramme. Når call_id er 0, indikerer det en feil på batchnivå, for eksempel at hele batchen ikke kunne avkodes, eller at antall eller størrelse overskred grensen.

### Definisjon av statuskoder

Det underliggende laget bruker u8 til å representere statusen for hvert enkelt anrop. Rammeverket reserverer følgende betydninger:

- Ok: Enkeltanropet fullførtes uten feil; nyttelasten er icode-bytene for returverdien
- StreamItem: Enkel datapost sendes som en del av en strøm; nyttelasten er icode-bytene for posttypen
- StreamEnd: Strømmen avsluttes normalt; nyttelasten er tom
- Err: Forretningslaget returnerte en feil; nyttelasten er icode-bytene for grensesnittets feiltype
- Captcha: Menneske-maskin-verifisering kreves; nyttelasten er valgfrie kaptcha-utfordringsdata
- NeedSignin: Brukeren er ikke logget inn, eller innloggingsstatusen er ugyldig
- NoPermission: Utilstrekkelige rettigheter
- RateLimit: Rategrense utløst
- MissFunc: Funksjonsnummeret finnes ikke eller er tatt ut av drift
- ArgsInvalid: Avkoding av forespørselsinnholdet, inndataene eller kaptcha-forespørselshodet mislyktes
- BatchLimit: Antall anrop eller størrelsen på nyttelasten i én batch overskred grensen
- Internal: Uventet intern feil på serversiden
- MiddlewareErr: Mellomvaren avviste forespørselen eller mislyktes under utførelse

### Mekanisme for kaptcha-gjenforsøk

Når flere parallelle underanrop utløser Captcha samtidig, slår frontenden ikke sammen kaptcha-vinduer. I stedet utløses den brukeregistrerte asynkrone kaptcha-funksjonen separat for hvert call_id. Etter at legitimasjonen er innhentet, sendes én PUT-forespørsel på nytt for hver, med base64url-legitimasjonen i HTTP-forespørselshodet c direkte til serveren.

## Kodegenerering og inkrementell utvikling

### Skanning og kommandoargumenter

Kommandolinjeverktøyet bruker clap_args til å analysere argumenter og skanner offentlige moduler og funksjoner i den angitte kildekodedirektivet:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Posisjonsargument: Sti til Rust-API-kildekodedirektivet (inneholder mod.rs eller lib.rs)
- --rs: Utdatakatalog for genererte Rust-enumerasjoner, rutingbindinger og distributører
- --js: utdatamappen for den genererte frontend-kodek, grensesnittfunksjoner og typeerklæringer
- --runtime: stien som importeres for frontend-runtime i den genererte koden, standard er ./_.js
- --icode-pkg: navnet på icode-basisruntime-pakken som importeres i den genererte koden, standard er @i18n.site/icode
- --bigint-type: mapp den angitte typealiasen til BigInt-kodek (u64n eller i64n), støtter kommaadskilte verdier eller gjentatte innstillinger

### Generering av inkrementelt stabile enumerasjoner og inndatastrukturer

Ved hver skanning leses først de eksisterende genererte filene, og de opprinnelige numrene justeres etter funksjonens fulle navn; nye funksjoner tildeles nummer i fortløpende rekkefølge, mens slettede funksjoner beholdes som kommentarer med nummerplassholdere som aldri gjenbrukes. Dersom en funksjon med samme navn gjenopprettes senere, brukes det opprinnelige nummeret videre, slik at protokollen forblir kompatibel mellom versjoner under gråutrulling og varmstart:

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

For inndata til forretningsfunksjoner, med unntak av rammeverkparametere, gjelder følgende automatiske regler:

- Ved null forretningsparametere sendes en tom nyttelast direkte, uten at det genereres en egen struktur.
- Hvis den eneste forretningsparameteren allerede er en brukerdefinert struktur, gjenbrukes denne strukturen direkte.
- Enkelte skalare verdier, containere eller enumerasjoner som inndata, samt funksjoner med flere parametere, får automatisk en skjult inndatastruktur i den genererte filen. Denne bærer icode-metadata som en etterfølgende merknad, slik at valgfrie parametere senere kan legges til uten å bryte kompatibiliteten med eldre klienter.
- Hvis en forretningsfunksjon tar imot parametere som &str eller &[u8], får den genererte inndatastrukturen automatisk livsløpsparametere og dekoderer dataene ved å låne dem direkte fra forespørselsbufferen uten kopiering. Påfølgende Option-parametere i slutten får automatisk icode-merker for standardverdier.

### Sporing og validering av typeerreichbarhet

Skanneren tar utgangspunkt i rottypene til grensesnittene som eksponeres av hver rute, og sporer videre brukerdefinerte strukturer, enumerasjoner og typealiaser som refereres på tvers av moduler og arbeidsområder, via inndata, returverdier, StreamTx-poster og forretningsfeil:

- Bare typer som faktisk er nåbare via grensesnittet, genereres. Interne private datastrukturer eksponeres ikke for frontend.
- Generiske strukturer utvides ved å spesifisere enkeltinstanser basert på grensesnittets faktiske argumenter; typealiaser mappes automatisk gjennom.
- Egenskapene skip og default med konstant verdi synkroniseres for felt. Dersom standardverdien inneholder komplekse uttrykk som ikke kan evalueres statisk, rapporteres en feil under skanningen.
- For heltallstyper som krever full 64-biters nøyaktighet støttes det å bruke --bigint-type til å mappe angitte aliaser til BigInt-kodek, slik at tap av presisjon ved bruk av flyttall med dobbel presisjon i nettleseren unngås.
- Hvis en nåbar brukerdefinert type mangler den deriverte Encode- eller Decode-implementasjonen fra icode, lokaliseres filstien direkte, og en feil rapporteres under skanningen.

### Struktur og kommentarformidling for JS-produkter

Med utgangspunkt i den statiske kompileringsstilen i [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) implementeres frontend-kodegenereringen rent i Rust, uten avhengighet av vertstidsløpet Node eller Bun:

- Strukturer og tupler uttrykkes fortsatt som kompakte posisjonsbaserte tabeller. Gjentatte brukte opprinnelige kombinatorer trekkes ut under kompilering til de delte filene _e.js og _d.js; typer med samme signatur reeksporteres automatisk for gjenbruk, og pakkeleggeren fjerner ubrukt kode etter behov.
- For hver struktur genereres det samtidig et konstantobjekt med feltindekser. Dette støtter både dekonstruksjon av tabeller og tilgang til felt via navn med indekskonstanter, uten ekstra overhead fra objektpakking.
- Enumerasjoner uten nyttelast genereres som navngitte konstantobjekter med heltall, mens enumerasjoner med nyttelast genereres som gjenkjennelige unioner av tupler. Forretningsfeil-enumerasjoner og -strukturer knyttes automatisk til feilkoderen som hører til den aktuelle anropet.
- Hver grensesnittfil importerer grunnleggende anropsprimitiver fra ./_.js og knytter automatisk til funksjonsnummer, inndatakoder, utdatadekoder og feilkoder.
- Det produseres samtidig en fullstendig .d.ts-erklæringsfil som bruker TypeScript-navngitte tupler til å bevare alle feltnavn, feltindekskonstanttyper og definisjoner av enumerasjonsvarianter.
- Dokumentasjonskommentarer fra Rust-kildekoden hentes ut og formidles automatisk videre til funksjoner, parametere, strukturer, felt og enumerasjonsvarianter i de genererte .js- og .d.ts-filene.

## Ergonomi for frontend

### Konfigurasjon av runtime

Frontend-runtime i ./_.js eksporterer State, StatusError og følgende miljøkonfigurasjonshooker:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Angi basisadresse for grensesnittet eller ruteprefiks
setBase('/api')

// Valgfritt: juster øvre grense for batching (standard er opptil 64 elementer og 256 KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrer logikk for asynkron visning av verifikasjonskode; hvert utløsende tilfelle anropes separat uten sammenføyning
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrer global hook for statuskoder; returverdien kan brukes til å avregistrere abonnementet
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Forretningsanrop og automatisk batching

De genererte frontend-funksjonene fungerer som vanlige asynkrone funksjoner. Runtimeen opprettholder en kø for utestående anrop per rute, og det er mulig å sende med signal og headers via en valgfri parameter helt til slutt:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Anrop til samme rute innenfor samme event loop slås automatisk sammen til én enkelt PUT via mikrooppgaver
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Felt kan nås ved hjelp av dekonstruksjon eller indekskonstanter for strukturer, uten ekstra pakking i objekter
const [uid, name] = user
console.log(uid, name, user[User.name])

// Sterkt typede forretningsfeil dekodes automatisk og kastes
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Feil passord')
  }
}

// Serverstrømmer returneres som AsyncIterable og støtter aktiv avbrytelse med AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hallo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regler for batching og direkte sending:

- Enkeltanrop til samme rute legges i køen, og mikrooppgaven som tømmer køen, planlegges når den første posten legges til. Når antallet poster i køen eller antallet kodede bytes når øvre grense, sendes batchen umiddelbart.
- Retrianropsforsøk som inneholder verifikasjonskoden i hodet c, svært store nyttelaster som overskrider bytegrensen for én batch, samt serverstrømningsanrop, går automatisk forbi batchkøen og sender hver sin separate PUT-forespørsel. Dette hindrer at kortere anrop i samme batch avbrytes utilsiktet når en strømningsforespørsel kanselleres i frontend.

## Dynamisk lagring av sertifikater

For scenarier med flere domener, TLS og QUIC tilbys en kontrakt for lasting av sertifikater og en kjernefri, låsfri hurtigbuffer:

- Ukoblet lagringstilpasning: hio_cert_trait::CertLoader krever ikke Send-grensen, og underlaget kan direkte holde på trådlokale tilkoblingspooler. load tar imot en valgfri SNI (uten SNI kan den returnere CertScope::Default) og støtter både Exact- og Wildcard-områder.
- Samtidig sammenføyning og utskifting: hio_cert::CertStore deles via en Rc per kjerne. Samtidig inntreffende kaldlastinger for samme domene slås sammen til én enkelt henting fra kilden og styres av tidsavbrudd. Støtte for S3-FIFO- og LRU-utskifting, negativ hurtiglagring av tomme resultater og feil samt periodisk bakgrunnsrydding.
- Sikker sletting ved utløp: Når et sertifikat oppdages som utløpt, sendes en ExpiredCert som inneholder SHA-256-fingeravtrykket til bladsertifikatet, til CertLoader::remove. Dette hindrer at et nytt sertifikat ved et uhell slettes under samtidig fornyelse.
- Gjenbruk på tvers av protokoller: Samme CertStore genererer og hurtiglager serverkonfigurasjoner for henholdsvis TCP og QUIC via resolve_tcp og resolve_quic, i samsvar med den konfigurerte ALPN-listen. Den implementerer også SniResolve-grensesnittet for direkte tilkobling til TLS-håndtrykket.

## Elegant nedstengning og avbruddsfri omstart

### Nedstengningssignal og tømming av tilkoblinger

Tjenesten lytter etter avbruds- og avslutningssignaler via hio_signal::ShutdownFlag (Server::with_shutdown_flag eller fasaden Server::with_ctrl_c):

- Ved mottak av signalet stoppes opptak av nye tilkoblinger umiddelbart, inaktive langvarige tilkoblinger vekkes og lukkes; samtidig sendes GOAWAY-rammer til aktive HTTP/2- og HTTP/3-tilkoblinger for å varsle klientene om å migrere.
- Vent på at pågående forespørsler og aktive strømmer avsluttes naturlig innenfor drain_timeout-vinduet; ved utløp gjenvinnes de resterende tilkoblingene på en ordnet måte, og prosessen avsluttes.

### Varmstart på Linux i samvirke med systemd

For arkitekturen med uavhengige hendelsesløyper per kjerne på Linux, implementeres varmstart uten pakketap ved samvirke mellom hio_restart og hio_quic_dcid:

- Kjernebasert trafikkfordeling og TCP-migrering: Hver arbeidskjerne lytter på porten via SO_REUSEPORT. På Linux oppretter KernelRouter en delt kartleggingstabell og kobler til BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Når den nye instansen er klar, skiftes active_gen-generasjonen slik at nye tilkoblinger rettes til den nye prosessen, mens net.ipv4.tcp_migrate_req brukes til å migrere håndskakingstilkoblinger som ennå ikke er hentet ut ved accept.
- QUIC-routing basert på DCID: QUIC-tjenesten koder versjonsmagien, generasjonsnummer og arbeidskjernenummer inn i måltilkoblingsidentifikatoren DcidRoute. Under oppgraderingsvinduet leverer eBPF-programmet håndskakingpakker med langt hode til den nye generasjonen, mens datapakker med kort hode som bærer den gamle generasjonen sendes tilbake til den tilsvarende kjernen i den gamle prosessen. Den gamle prosessen sender samtidig ut HTTP/3 GOAWAY for å lede klientene gjennom migreringen.
- Samarbeidsflyt med systemd: Tjenesteenheten bruker Type=notify-modus. SdNotify melder statusene Ready, Reloading og Stopping til systemd, og overfører filbeskrivelsene for BPF-kartleggingstabellen via en Unix-domene sokkel før den gamle instansen varsles om å tømme.
- Nedtrapping for utviklingsmaskiner og begrensede miljøer: På macOS eller i miljøer der CAP_BPF / CAP_NET_ADMIN mangler, nedgraderes løsningen automatisk til overføring av lytterfilbeskrivelsen via Unix-domene sokkel med SCM_RIGHTS (handoff_listener), kombinert med GOAWAY for å fullføre tømming av tilkoblingene.
