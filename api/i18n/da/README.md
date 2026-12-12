# hio_api

Et ensartet HTTP-framework (HTTP/1.1, HTTP/2, HTTP/3) med dynamisk certifikatcache og streaming-batchbehandling baseret på hios trådlokale asynkrone runtime og [icode](https://atomgit.com/i18n-site/rs/tree/main/icode)-kolonnebaseret binær kodning og afkodning.

RPC-anmodninger bruger konsekvent PUT, og input, output samt forretningsfejl kodes alle med icode. En enkelt anmodning understøtter flere samtidige kald og server-side streaming-push, og gennem ren konvention og nul-makro-scanning genereres automatisk inkrementelle enums og browser-side kaldemoduler.

## Designmål

- Ensartet multi-protokolserver: Leverer som standard HTTP/1.1, aktiverer efter behov TLS, HTTP/2 samt den fuldt selvudviklede QUIC og HTTP/3 via features og eksponerer en konsistent abstraktion for routing og streaming-svar.
- Trådlokal nul-lås-arkitektur: Viderefører hios model med et eksklusivt event-loop pr. kerne, undgår kryds-kernelåse, atomare operationer og dynamisk dispatch-boxing i hot paths, og middleware-kæden monomorfiseres ved kompilering.
- Grupperet batchbehandling og multi-streaming: Understøtter montering af uafhængig middleware på ruter. Samtidige kald på samme rute pakkes til én enkelt PUT-afsendelse, serveren udfører dem samtidigt og skriver dem tilbage i færdiggørelsesrækkefølge via eksplicit rammeinddelt streaming, og understøtter samtidig kontinuerlig server-push for enkeltkald.
- Mekanisme for skrivehovedbarriere: Kodegeneratoren scanner ved kompilering, om interfacesignaturen indeholder SetCookie eller SetHeader, og genererer RpcHandler::writes_head. Serveren udsætter flush af svarheaders, indtil alle skrivehovedkald er afsluttet, og når alt er klar, sendes headers samlet, og streaming-output genoptages.
- Enkeltkerne låsefri dynamisk certifikatcache: Indlæser efter behov baseret på SNI og slår samtidige anmodninger sammen, understøtter wildcard-deling og udløbs-callbacks, og den samme cacheinstans udsender separate TCP- og QUIC-serverkonfigurationer baseret på ALPN.
- Kodegenerering udelukkende baseret på konventioner og nul makroer: Bruger Rust-syntaksanalyse til at scanne konventionsmapper og offentlige asynkrone funktioner, vedligeholder inkrementelt en funktionsenum og dispatcher, hvor numre aldrig genbruges, og genererer JS-moduler med on-demand tree-shaking samt komplette typeerklæringer i overensstemmelse med [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Ubesværet automatisk batchning og captcha-genforsøg: Browser-runtime'en udfører mikrotasks pr. rute og batcher automatisk, server-side streaming-kald sendes uafhængigt og kan annulleres; når en captcha-statuskode udløses, samles popup-vinduer ikke, og hvert kald genforsøges uafhængigt, mens legitimationsoplysninger sendes tilbage via requestheaders.
- Genstart uden afbrydelse og yndefuld nedlukning: Integrerer ShutdownFlag-signal til nedlukning og tømning, og tilbyder til Linux en nul-pakketab varm genstart i samarbejde med systemd, som dækker TCP-migrering og QUIC-kernerouting baseret på DCID-kodning.

## Modulopdeling

api-mappen indeholder kun RPC-pakken på øverste niveau:

- api/core (hio_api_core): Streaming-batchkernen baseret på icode, som definerer eksplicit svarrammeinddeling, State-statuskoder, Ctx-anmodningskontekst og attributlæsning, cache for ekstraktorer i samme batch, RpcHandler::writes_head-skrivehovedbarrieren og StreamTx.
- api/cookie (hio_api_cookie): Middleware for enhedscookies og DeviceId-ekstraktor; en enkelt iCookie bærer en fastlængdeidentifikator og udstedelsesdato.
- api/captcha (hio_api_captcha): Ekstraktor for legitimationsoplysninger ved captcha-genforsøg, som afkoder den udfyldningsfrie base64url i c-headeren.
- api/gen (hio_api_gen / hio-api-gen): Kommandolinjeværktøj til Rust-syntaksanalyse og kodegenerering, som fortolker parametre baseret på clap_args og producerer inkrementelt stabile Func-enums, serverdispatchere, frontend-kodnings-/afkodningsmoduler og typeerklæringer.
- api/js: Browser-runtimefilen _.js, som tilbyder en kø til automatisk batchning af mikrotasks, rammeinddelt streaming-parsing, uafhængige captcha-genforsøg og statuskodehooks.

## Backend-ergonomi

### Interfacedefinition udelukkende baseret på konventioner og nul makroer

Med henvisning til mappekonventionerne i [hpc](https://github.com/i18n-site/hpc) svarer offentlige undermoduler under rodmappen til routegrupper, og offentlige asynkrone funktioner i undermodulerne eksponeres direkte som interfaces uden behov for at annotere forretningsfunktioner med procesmakroer.

Eksempel på mappemapping er som følger:

- pub mod pub_api i api/mod.rs eksponeres som routemodulet gen::pub_api
- pub async fn signin i api/auth.rs eksponeres som interface under den gruppe

Parametre skelnes automatisk efter type i syntaksanalysefasen:

- Framework-primitiver og håndtag, herunder &Ctx, SetCookie, SetHeader og StreamTx, indgår ikke i frontend-parameterlisten.
- Ekstraktorer deklareres konsekvent via Ext, f.eks. Ext(user): Ext<AuthUser>; forretningstyper skrives med fuld sti, såsom Ext<hio_srv_mw::Ip> eller Ext<hio_api_cookie::DeviceId>, og ekstraheres automatisk fra serverkonteksten.
- Alle øvrige parametre mappes i deklarationsrækkefølgen til inputparametre for frontend-kald og overføres samlet kodet med icode.

Eksempel på skrivning af forretningsfunktion:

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

// Enkeltkald: Udelad den anden generiske parameter, når der ikke kræves en brugerdefineret fejltype
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Brugerdefineret ekstraktor og stærkt typet forretningsfejl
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

// Interface til skrivning af svarheaders: Når signaturen indeholder SetCookie eller SetHeader, markeres writes_head i den genererede kode som true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnerer captcha-statuskode med valgfrit challenge-payload
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Forretningsfejl konverteres automatisk til stærkt typede fejlrammer via ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server-side streaming-push: Send løbende poster via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Ved klientafbrydelse returnerer send en fejl; afslut straks og frigiv den overordnede opgave
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktorer og cache i samme batch

Samtidige kald i samme batch deler anmodningskonteksten Ctx. Når en brugerdefineret ekstraktor implementerer Extract, cachelagres den i den trådlokale kontekst via TypeId inden for samme batch, så flere samtidige underkald undgår gentagne forespørgsler om loginstatus eller database.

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
      // Afbryd det aktuelle underkald direkte med en framework-statuskode
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Skrivehovedbarriere og samtidig udførelse

HTTP-svarheaders skal sendes før den første svar-body-blok; ellers kan serveren ikke længere sende Set-Cookie.

Kodegeneratoren genererer RpcHandler::writes_head(&self, func_id: u32) -> bool baseret på forretningsfunktionens signatur, og serveren skifter outputtilstand efter, om batchen indeholder kald, der skriver headers:

- Når en normal batch ikke indeholder header-skrivende interfaces, flusher den ydre middleware HTTP-svarheaders straks efter at have skrevet headers, og underkaldene udføres samtidigt og skriver rammer tilbage i færdiggørelsesrækkefølge.
- Når en batch indeholder write-head-interfaces, startes alle subkald stadig samtidigt, men HTTP-responsheadere udskrivs først, når alle write-head-interfaces er afsluttet. Færdige normale kalds frames lagres midlertidigt i en hukommelsesbuffer; når det sidste write-head-interface afsluttes eller afbrydes før tid, slås responsheadere sammen og sendes straks, hvorefter bufferten tømmes, og den direkte streamingoutput genoptages.

### Routing, middleware og opstart

Routingen anvender kædeopbygning med generiske komponenter og understøtter både almindelig HTTP-routing og grupperet batch-routing side om side. Alle ruter og middleware-komponenter kombineres som en enkelt instans under kompilering, så der ikke opstår omkostninger ved dynamisk distribution. Lagene pakkes ind fra indersiden og ud i den rækkefølge, de blev registreret i; senere registrerede lag befinder sig yderst og modtager anmodningen først.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Offentlig gruppe: Mount middleware til enhedsidentifikationscookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Godkendelsesgruppe: Kan efter behov udstyres med separat middleware, før den føjes til hovedruten
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Almindelig HTTP-routing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Offentligt ydre middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin for enhedscookies kræver eksplicit aktivering af legitimationsoplysninger
        .with_credential(true)
        // Header til genforsøg med captcha skal eksplicit tillades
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

Det underliggende hio_srv::Server tilbyder de eksplicitte startpunkter Server::on(core, addr) og Server::with_listener(listener). Når h3-funktionen er aktiveret, kan with_alt_svc og serve_h3(app, h3_cfg) samtidig betjene HTTP/1.1, HTTP/2 og HTTP/3 på samme port, idet de deler den samme routing, de samme middleware-komponenter og samme afslutningsflag.

### Middleware og anmodningsværktøjer

Se [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) og [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), som er blevet udledt til trådlokal middleware og ekstraktorer. Enhedscookies leveres af `hio_api_cookie`, generisk HTTP-middleware af `hio_srv_mw` og captcha-legitimationsoplysninger af `hio_api_captcha`:

- CookieI: Anvender kun ét i-cookie, hvis værdi består af et 16-byte enhedsidentifikationsnummer plus en fast fire tegn lang udstedelsesdato. Hvis værdien mangler eller er ugyldig, genereres tilfældige bytes, som koderes som base64url og udstedes med egenskaberne HttpOnly, Secure, Path=/ og Partitioned samt en gyldighedsperiode på den maksimale grænse på 400 dage.
- Automatisk fornyelse: Hvis udstedelsesdatoen overstiger standardintervallet på cirka 12 dage for fornyelse eller ligger i fremtiden, sendes det samme i igen med en opdateret udstedelsesdato. Anmodninger inden for intervallet medfører ingen responsheader. Edge-proxier bruger de første 22 tegn som en stabil routingnøgle.
- Domenestrategi: Som standard anvendes CookieDomain::AUTO_TLD til at udlede den sidste domænelabel fra anmodningens Host-værdi (antallet af labels kan justeres med with_tld_level). Der understøttes også CookieDomain::fixed til angivelse af et fast domæne samt CookieDomain::HOST_ONLY, som kun gælder for det aktuelle Host.
- RealIp: Som standard tillidsgives proxyanmodningsheadere ikke. Efter kald af .trusted() analyseres klientens faktiske adresse i prioriteringsrækkefølgen CF-Connecting-IP, X-Real-IP og X-Forwarded-For. Hvis ingen af dem findes, eller tillid ikke er aktiveret, falder systemet tilbage på forbindelsens modpartadresse.
- CaptchaToken: Læser base64url-kodet captcha-legitimationsoplysning fra genforsøgsanmodningsheaderen c og indsprøjter den i konteksten, så interface kan verificere den.
- Cors: Understøtter CorsOrigin::Any, CorsOrigin::Echo og CorsOrigin::Fixed og blokerer automatisk OPTIONS-forkontrollen med 204. Som standard tillades kun content-type; captcha-headeren føjes til via allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: Validerer anmodningskroppens bytegrænse på middleware-niveau og returnerer 413 Payload Too Large, hvis grænsen overskrides.
- TraceLog: Registrerer ved aktiverede Info-logmål hver anmodnings metode, sti, statuskode, modpartadresse og varighed i mikrosekunder.

## Linjeprotokol og statuskoder

### Opdeling af anmodninger og responser i frames

Anmodningsmetoden er fastsat til PUT, og anmodningskroppen består af en enkelt icode-kodet CallLi:

- id_li: Liste over kaldssekvensnumre, som ikke gentages inden for samme batch
- func_li: Liste over funktionsenummereringer
- arg_li: Liste over icode-kodede byte for de tilhørende indparametre

Responsen returnerer HTTP 200. I HTTP/1.1 med Transfer-Encoding: chunked eller i DATA-strømmene i HTTP/2 og HTTP/3 anvendes frames med eksplicitte længder, så fortolkningen er uafhængig af transportlagets pakkeafgrænsning:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Inden for den samme batch skrives forskellige call_id tilbage i den rækkefølge, de faktisk afsluttes i. Server-side streaminginterfaces sender flere StreamItem-frames efter hinanden for den samme call_id og afslutter med StreamEnd eller en fejlframe. Når call_id er 0, angiver det en batchrelateret fejl på protokolniveau, såsom fejl under afkodning af hele batchen eller overskridelse af antals- eller størrelsesgrænsen.

### Definition af statuskoder

Det underliggende lag bruger u8 til at repræsentere status for et enkelt kald. Protokollen forbeholder følgende betydninger:

- Ok: Unært kald lykkedes; nyttelasten er icode-byte for returværdien
- StreamItem: Streamingafsendelse af en enkelt datapost; nyttelasten er icode-byte for postens type
- StreamEnd: Streamingafsendelse afsluttet normalt; nyttelasten er tom
- Err: Forretningsslaget returnerede en fejl; nyttelasten er icode-byte for interfacefejltypen
- Captcha: Menneske-maskine-verifikation kræves; nyttelasten er valgfri captcha-udfordringsdata
- NeedSignin: Brugeren er ikke logget ind, eller loginstatussen er udløbet
- NoPermission: Utilstrækkelige rettigheder
- RateLimit: Ratebegrænsning udløst
- MissFunc: Funktionsnummeret findes ikke eller er taget offline
- ArgsInvalid: Afkodning af anmodningskroppen, indparametrene eller captcha-anmodningsheaderen mislykkedes
- BatchLimit: Antallet af kald eller nyttelastens størrelse i en enkelt batch overskrider grænsen
- Internal: Uventet intern fejl på serveren
- MiddlewareErr: Middleware afviste eller mislykkedes under udførelse

### Mekanisme til genforsøg med captcha

Når flere samtidige subkald udløser Captcha på samme tid, slår frontend ikke captcha-popupvinduer sammen. I stedet udløses den brugerregistrerede asynkrone captcha-funktion separat for hvert call_id. Efter at legitimationsoplysningerne er indhentet, sendes der et separat PUT-genforsøg, som via HTTP-anmodningsheaderen c overfører base64url-kodet legitimation direkte til serveren.

## Kodegenerering og inkrementel udvikling

### Scanning og kommandolinjeindstillinger

Kommandolinjeværktøjet bruger clap_args til at fortolke indstillinger og scanner offentlige moduler og funktioner i den angivne kildekodekatalog:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positionel parameter: Stien til Rust API-kildekodekataloget (som indeholder mod.rs eller lib.rs)
- --rs: Udgivelseskatalog for de genererede Rust-enummereringer, routingbindings og distributører
- --js: output directory for generated frontend codecs, interface functions, and type declarations
- --runtime: path for importing the frontend runtime in generated code; default is ./_.js
- --icode-pkg: package name for importing the icode base runtime in generated code; default is @i18n.site/icode
- --bigint-type: maps specified type aliases to BigInt codec (u64n or i64n); supports comma-separated or repeated flags

### Incremental stable enumeration and input parameter struct generation

Hver scanning læser først eksisterende genererede filer og stiller numre ud efter funktionens fulde navn; nye funktioner tilsekres sekventielle numre, slettede funktioner bevares som kommentarpladsholdere med deres numre, som aldrig genbruges, og hvis en funktion med samme navn senere gendannes, fortsættes med det oprindelige nummer, så protokollen forbliver kompatibel mellem versioner under gråskalaudrulning og varm genstart:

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

Indgangsparametre for forretningsfunktioner, bortset fra frameworkparametre, behandles automatisk efter følgende regler:

- Med nul forretningsparametre sendes et tomt payload direkte, uden at der genereres en ekstra struktur.
- Når den eneste forretningsparameter allerede er en brugerdefineret struktur, genbruges denne struktur direkte.
- Enkelte skalar-, container- eller enumereringsindgangsparametre samt multifunktions med flere parametre synthesiserer automatisk en skjult indgangsparameterstruktur i den genererede fil, som bærer icode-metadata i slutningstext, så valgfrie parametre kan tilføjes i slutningen senere uden at bryde kompatibiliteten med ældre klienter.
- Hvis en forretningsfunktion modtager parametre som &str eller &[u8], bærer den genererede indgangsparameterstruktur automatisk livscyklusparametre og foretager zero-copy-låns afkodning fra forespørgselsbufferen; sammenhængende Option-parametre i slutningen får automatisk icode-standardværdimærker.

### Typeerreichbarhedssporing og validering

Scanneren tager udgangspunkt i de rodtyper for de grænseflader, som hver rute eksponerer, og sporer nedad via indgangsparametre, returværdier, StreamTx-poster og forretningsfejl for at spore brugerdefinerede strukturer, enumereringer og typealiaser, der refereres på tværs af moduler og arbejdsområder:

- Kun typer, som grænsefladen faktisk kan nå, genereres; interne private datastrukturer eksponeres ikke for frontenden.
- Generiske strukturer monomorfiseres efter grænsefladens konkrete argumenter; typealiaser gennemløses og kortlægges automatisk.
- Synkroniserer skip- og konstante default-attributter på felter; hvis en standardværdi indeholder et komplekst udtryk, der ikke kan evalueres statisk, udløses en fejl under scanningen.
- Til heltalstyper, der kræver fuld 64-bit-præcision, understøttes det via --bigint-type at kortlægge angivne aliaser til BigInt-kodning/afkodning for at undgå præcisionstab i browsers flydende tal med dobbelt præcision.
- Hvis en nåbar brugerdefineret type mangler icode-afledte Encode- eller Decode-implementeringer, lokaliseres filstien under scanningen, og der udløses en fejl.

### JS-produktstruktur og kommentargennemgang

Ifølge den statiske kompileringsstil i [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) implementeres frontendkodemodningen i ren Rust uden afhængighed af vært-Node- eller Bun-runtime:

- Strukturer og tupler beholder kompakt positionelle arrayrepræsentation; under kompilering trækkes gentagne brugte native kompositorer ud til de delte filer _e.js og _d.js, samlinesignaturtyper geneksportereres automatisk til genbrug, og pakkeren fjerner unødvendige dele efter behov.
- Feltindekskonstantobjekter genereres sideløbende med strukturerne, og understøtter både array-dekonstruktion og navnbaseret feltadgang via indekskonstanter med nul objektopakningsomkostning.
- Payloadfrie enumereringer genererer navngivne heltalskonstantobjekter; enumereringer med payload genererer diskriminerede tupleunioner; forretningsfejl- enumereringer og -strukturer bindes automatisk til fejlafkoderen for det tilhørende kald.
- Hver grænsefladefil importerer grundlæggende kaldprimitiver fra ./_.js og binder automatisk funktionsnummer, indgangskoder, udgangsafkoder og fejlafkoder.
- Komplette .d.ts-erklæringsfiler produceres sideløbende ved hjælp af TypeScript-navngivne tupler, der bevarer alle feltnavne, feltindekskonstanttyper og enumereringsvariantdefinitioner.
- Dokumentationskommentarer fra Rust-kildekoden ekstraheres og formidles automatisk videre til funktioner, parametre, strukturer, felter og enumereringsvarianter i de genererede .js- og .d.ts-filer.

## Frontend-ergonomi

### Runtime-konfiguration

Frontend-runtimefilen ./_.js eksporterer State, StatusError og følgende miljøkonfigurationshooks:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Indstil grænsefladens basisadresse eller rutenpræfiks
setBase('/api')

// Valgfrit: justér batchgrænsen (standard: højst 64 poster og 256 KiB pr. batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrér asynkron verifikationkode-popuplogik; hvert udløsende kald behandles separat uden sammenlægning
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrér global statuscodehook; returværdien kan bruges til at afmelde abonnementet
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Forretningskald og automatisk batchning

De genererede frontendfunktioner opfører sig som almindelige asynkrone funktioner; runtimeen opretholder en afventende kø pr. rute og understøtter overførsel af signal og headers via den valgfri sidste parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Kald til samme rute inden for samme event loop slås automatisk sammen til ét enkelt PUT via mikroopgaver
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Felter kan tilgås via dekonstruktion eller strukturindekskonstanter, uden ekstra opakning
const [uid, name] = user
console.log(uid, name, user[User.name])

// Stærkt typede forretningsfejl afkodes automatisk og kastes derefter
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Kodeord er forkert')
  }
}

// Serverstreamet push returnerer AsyncIterable med understøttelse af aktiv afbrydelse via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hej', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batchnings- og direkteafsendelsesregler:

- Enkeltkald til samme rute køes, og en mikroopgave planlægges ved den første posts tilføjelse for samlet udtömning; når køens antaf poster eller antallet af kodede bytes når grænsen, udløses en øjeblikkelig tidligere afsendelse.
- Genforsøgskald med verifikationkode-forespørgselshead c, oversizede payloads, der overskrider bytegrænsen for en enkelt batch, samt serverstreamede kald omgår automatisk batchkøen og udløser selvstændige PUT-anmodninger for at undgå utilsigtet afbrydelse af korte kald i samme batch, når frontenden annullerer en streamet anmodning.

## Dynamisk certifikatcaching

Til scenarier med flere domænenavne, TLS og QUIC tilbydes en certifikatindlæsningskontrakt samt en single-core, låsfri cache:

- Afkoblet lageradapter: hio_cert_trait::CertLoader kræver ikke Send-begrænsning; det underliggende lag kan direkte eje en trådspecifik forbindelsespool; load modtager et valgfrit SNI (uden SNI kan CertScope::Default returneres) og understøtter både Exact- og Wildcard-områder.
- Samtidig sammenslåing og udsortering: hio_cert::CertStore deles via single-core Rc; samtidige koldindlæsninger for samme domæne slås sammen til én enkelt opslagshændelse styret af timeout; understøtter S3-FIFO- og LRU-udsorteringsstrategier, negativ caching af tomme resultater og fejl samt automatisk baggrundsrydning.
- Sikker sletning ved udløb: når certifikatudløb detekteres, sendes et ExpiredCert med bladcertifikatets SHA-256-fingeraftryk til CertLoader::remove for at undgå utilsigtet sletning af nye certifikater i samtidige fornyelsescenarier.
- Genbrug på tværs af protokoller: samme CertStore genererer og cachelager TCP- og QUIC-serverkonfigurationer via henholdsvis resolve_tcp og resolve_quic efter de konfigurerede ALPN-lister, og implementerer SniResolve-grænsefladen til direkte kobling med TLS-håndtryk.

## Elegant nedlukning og genstart uden afbrydelse

### Nedlukningssignal og forbindelsesafrømning

Serveren lytter efter afbrydelses- og afslutningssignaler via hio_signal::ShutdownFlag (Server::with_shutdown_flag eller grænsefladen Server::with_ctrl_c):

- Når signalet modtages, stoppes optagelsen af nye forbindelser øjeblikkeligt, og inaktive langvarige forbindelser vækkes og lukkes; samtidig sendes GOAWAY-rammer til aktive HTTP/2- og HTTP/3-forbindelser for at meddele klienterne om at migrere.
- Vent, indtil igangværende anmodninger og aktive strømme afsluttes naturligt inden for drain_timeout-vinduet; efter udløb af tidsfristen genbruges de resterende forbindelser systematisk, og processen afsluttes.

### Varm genstart under Linux i samarbejde med systemd

Til arkitekturen med uafhængige eventloop-per-kern til Linux realiseres varm genstart uden pakketab gennem samspillet mellem hio_restart og hio_quic_dcid:

- Kernalastfordeling og TCP-migrering: Hver arbejdskerne lytter på porten via SO_REUSEPORT; under Linux opretter KernelRouter en delt mappingstabel og monterer BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Når den nye instans er klar, skiftes active_gen-generationen, så nye forbindelser ledes til den nye proces, og net.ipv4.tcp_migrate_req anvendes til at migrere håndtryksforbindelser, der endnu ikke er hentet via accept.
- QUIC-routing baseret på DCID: QUIC-serveren indkoder versionsmagnummer, generationsnumre og arbejdskenenumre i målforbindelsesidentifikatoren DcidRoute; under opgraderingsvinduet leverer eBPF-programmet håndtrykspakker med langt hoved til den nye generation og sender datapakker med kort hoved og det gamle generationsnummer tilbage til den tilsvarende kerne i den gamle proces. Den gamle proces medvirker ved at udsende HTTP/3 GOAWAY for at vejlede klienterne i migreringen.
- systemd-samarbejdsproces: Tjenesteenheden anvender Type=notify, og SdNotify rapporterer Ready-, Reloading- og Stopping-status til systemd; via Unix-domenesokler overdrages filbeskrivere for BPF-mappingstabellen, hvorefter den gamle instans meddeles at dræne forbindelserne.
- Tilbagefald til udviklingsmaskiner og begrænsede miljøer: På macOS eller i miljøer uden CAP_BPF- eller CAP_NET_ADMIN-rettigheder nedgraderes systemet automatisk til at overdrage lyttefilbeskrivere via Unix-domenesokler med SCM_RIGHTS (handoff_listener) og dræne forbindelserne i kombination med GOAWAY.
