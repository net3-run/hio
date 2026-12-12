# hio_api

Ett enhetligt HTTP-ramverk (HTTP/1.1, HTTP/2, HTTP/3) med dynamisk certifikatcache och strömbaserad batchbearbetning, byggt på hio:s trådlokala asynkrona körtid och [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) kolumnbaserad binär kodning/avkodning.

RPC-anrop använder enhetligt PUT; indata, utdata och affärsfel kodas alla med icode. Ett enskilt anrop stöder flera samtidiga anrop samt strömsändning från servern, och inkrementella enumereringar samt anropsmoduler för webbläsaren genereras automatiskt genom ren konventionsbaserad skanning utan makron.

## Designmål

- Enhetlig flerspråksprotokollserver: HTTP/1.1 tillhandahålls som standard; TLS, HTTP/2 samt helt egenutvecklade QUIC och HTTP/3 aktiveras vid behov via funktioner. En konsekvent abstraktion för routing och strömsvar exponeras externt.
- Trådlokal låsfri arkitektur: hio:s modell med en dedikerad event loop per kärna bibehålls. Hetvägen introducerar inga kärnövergripande lås, atomära operationer eller dynamisk dispatch med boxing; middlewarekedjan statifieras vid kompilering.
- Gruppbaserad batchbearbetning och flerkanalsströmmar: Stöd för att fästa oberoende middleware på en route. Samtidiga anrop på samma route paketeras till ett enda PUT-anrop; servern exekverar dem parallellt och skriver tillbaka i färdigställandeordning via explicit ramindelad strömning. Kontinuerlig strömsändning från servern för enskilda anrop stöds även.
- Skrivbarriär för headers: Kodgeneratorn skannar vid kompilering om gränssnittsignaturer innehåller SetCookie eller SetHeader och genererar RpcHandler::writes_head. Servern skjuter upp utskick av svarshuvudet tills alla huvudskrivningar är klara, samlar därefter huvudena och återupptar strömsändningen.
- Låsfri dynamisk certifikatcache per kärna: Laddar och slår samman certifikat vid behov baserat på SNI, stöder delning av wildcard-certifikat och återkallning vid utgång. Samma cacheinstans levererar separata serverkonfigurationer för TCP respektive QUIC enligt ALPN.
- Kodgenerering enbart baserad på konventioner utan makron: Använder Rusts syntaxanalys för att skanna konventionsmappar och publika asynkrona funktioner. Underhåller inkrementellt en funktionsenumerering och en dispatcher där ID:n aldrig återanvänds. Genererar dessutom JS-moduler med trädskärning vid behov samt fullständiga typdeklarationer i enlighet med [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Oanmärkt automatisk batchning och omförsök med CAPTCHA: Webbläsarkörtiden exekverar mikrouppgifter per route och batchar dem automatiskt. Strömanrop från servern skickas oberoende och kan avbrytas. När en CAPTCHA-statuskod utlöses slås popup-fönster inte samman; varje anrop omförsöks separat och autentiseringsuppgifterna återges i anropshuvudet.
- Noll avbrottsstart om och elegant nedstängning: Integrerar ShutdownFlag-signalen för att töja resurser vid nedstängning. För Linux tillhandahålls en nollpaketförlust-process för hetstart om i samverkan med systemd, som täcker TCP-migrering samt QUIC-kärn-routing baserad på DCID-kodning.

## Modulindelning

Mappen api innehåller endast RPC-paket på övre nivå:

- api/core (hio_api_core): Kärnan för strömbaserad batchbearbetning baserad på icode. Definierar explicit ramindelning för svar, State-statuskoder, Ctx-anropskontext och attributläsning, cache för extraktion inom samma batch, skrivbarriären RpcHandler::writes_head samt StreamTx.
- api/cookie (hio_api_cookie): Middleware för enhetscookies samt en DeviceId-extraherare. En enskild i-cookie bär en identifierare med fast längd och utfärdandedatum.
- api/captcha (hio_api_captcha): Extraherare för autentiseringsuppgifter vid omförsök med CAPTCHA. Avkodar den fyllnadsfria base64url-strängen i c-huvudet.
- api/gen (hio_api_gen / hio-api-gen): Kommandoradsverktyg för Rust-syntaxskanning och kodgenerering. Parsar parametrar med clap_args och producerar inkrementella stabila Func-enumereringar, serverdispatcher, frontendmoduler för kodning/avkodning samt typdeklarationer.
- api/js: Webbläsarkörtidens _.js. Tillhandahåller en mikrouppgiftskö för automatisk batchning, parser för ramindelad strömning, oberoende omförsök vid CAPTCHA samt hooks för statuskoder.

## Backend-ergonomi

### Gränssnittsdefinition enbart baserad på konventioner utan makron

Följ mappkonventionen i [hpc](https://github.com/i18n-site/hpc). Publika undermoduler i rotkatalogen skannas och motsvarar respektive routegrupp. Publika asynkrona funktioner i undermodulerna exponeras direkt som gränssnitt, utan att processmakron behöver annotera affärsfunktionerna.

Mappningen ser till exempel ut så här:

- pub mod pub_api i api/mod.rs exponeras som routemodulen gen::pub_api
- pub async fn signin i api/auth.rs exponeras som ett gränssnitt i den gruppen

Parametrar skiljs automatiskt åt under syntaxanalysen baserat på typ:

- Ramverkets primitiver och handtag, inklusive &Ctx, SetCookie, SetHeader och StreamTx, inkluderas inte i frontendens parameterlista.
- Extraherare deklareras enhetligt med Ext, till exempel Ext(user): Ext<AuthUser>. Affärstyper skrivs med fullständig sökväg, såsom Ext<hio_srv_mw::Ip> och Ext<hio_api_cookie::DeviceId>, och extraheras automatiskt från serverns kontext.
- Alla övriga parametrar mappas i deklarationsordning till indata för frontend-anropet och överförs i sin helhet med icode-kodning.

Exempel på hur en affärsfunktion kan skrivas:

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

// Enärtsanrop: utelämna den andra generiska parametern om ingen anpassad feltyp behövs
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Anpassad extraherare och starkt typade affärsfel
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

// Gränssnitt för att skriva svarshuvud: om signaturen innehåller SetCookie eller SetHeader markeras writes_head i den genererade koden som true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnera en CAPTCHA-statuskod med en valfri challenge-payload
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Affärsfel konverteras automatiskt till starkt typade felramar med ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Strömsändning från servern: skicka poster kontinuerligt via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Om klienten kopplar bort returnerar send ett fel; avsluta omedelbart och frigör uppströmsuppgiften
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extraherare och batchvis cache

Samtidiga anrop inom samma batch delar anropskontexten Ctx. När en anpassad extraherare implementerar Extract cachas den i trådlokal kontext baserad på TypeId inom samma batch, vilket förhindrar att flera samtidiga underanrop upprepade gånger frågar efter inloggningsstatus eller databas.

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
      // Avbryt omedelbart det aktuella underanropet med en ramverksstatuskod
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Skrivbarriär för headers och parallell exekvering

HTTP-svarshuvudet måste skickas innan den första responsbodyramen, annars kan servern inte längre skicka Set-Cookie.

Kodgeneratorn genererar RpcHandler::writes_head(&self, func_id: u32) -> bool baserat på affärsfunktionens signatur. Servern växlar utskickningsläge beroende på om batchen innehåller anrop som skriver headers:

- Om en vanlig batch inte innehåller några gränssnitt som skriver headers, skriver den yttre middleware-modulen ut HTTP-svarshuvudet direkt och de samtidiga underanropen skriver sedan tillbaka sina ramar i färdigställandeordning.
- När en batch innehåller skrivhuvudsgränssnitt startar alla delanrop fortfarande samtidigt och parallellt, men HTTP-responsens huvuden skickas inte ut förrän alla skrivhuvudsgränssnitt har avslutats. Vanliga anropsramar som slutförs först lagras tillfälligt i en minnesbuffert. När det sista skrivhuvudsgränssnittet slutförs eller avslutas i förtid slås responsens huvuden samman och skickas omedelbart, varefter bufferten töms och den direkta strömutmatningen återupptas.

### Routing, middleware och start

Routingen använder kedjad generisk sammansättning och stöder att vanlig HTTP-routing och gruppvis batch-routing samexisterar. All routing och all middleware kombineras monomorft vid kompilering, utan overhead för dynamisk distribution. Lagren omsluter varandra inifrån och ut i registreringsordningen; senare registrerade lager ligger ytterst och tar emot anrop först.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Offentlig grupp: monterar middleware för enhetsidentifierande Cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autentiseringsgrupp: kan vid behov koppla in separat middleware innan den slås samman med huvudroutingen
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Vanlig HTTP-routing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Gemensam yttre middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin för enhets-Cookie kräver att credentials aktiveras explicit
        .with_credential(true)
        // Captcha-retry-huvudet måste explicit tillåtas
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

Den underliggande hio_srv::Server tillhandahåller de explicita startpunkterna Server::on(core, addr) och Server::with_listener(listener); när h3-funktionen är aktiverad kan with_alt_svc och serve_h3(app, h3_cfg) samtidigt betjäna HTTP/1.1, HTTP/2 och HTTP/3 på samma port, med delad routing, middleware och avstängningsflagga.

### Middleware och anropsverktyg

Se [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) och [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) för utdrag av trådlokalt middleware och extraherare. Enhets-Cookie tillhandahålls av `hio_api_cookie`, allmän HTTP-middleware av `hio_srv_mw` och captcha-anspråk av `hio_api_captcha`:

- CookieI: Använder endast en i-Cookie, vars värde är en sexton bytes enhetsidentifierare plus ett fast fyra tecken långt utfärdandedatum; om den saknas eller är ogiltig genereras slumpmässiga bytes som kodas till base64url och skickas, med attributen HttpOnly, Secure, Path=/ och Partitioned, och giltighetstiden sätts till den övre gränsen på fyrahundra dagar.
- Automatisk förnyelse: Om utfärdandedatumet överskrider standardförnyelseintervallet på cirka tolv dagar, eller ligger i framtiden, skickas samma i på nytt och utfärdandedatumet uppdateras; anrop inom intervallet skriver inga responshuvuden. Kantproxier tar de första 22 tecknen som en stabil routingnyckel.
- Domänpolicy: Som standard används CookieDomain::AUTO_TLD för att extrahera den sista huvuddomenetiketten från anropets Host (antalet etiketter kan justeras med with_tld_level); det går också att ange en fast domän med CookieDomain::fixed eller att endast gälla aktuell Host med CookieDomain::HOST_ONLY.
- RealIp: Som standard litas inte på proxyansvarshuvuden; efter anrop av .trusted() tolkas klientens verkliga adress i prioritetsordningen CF-Connecting-IP, X-Real-IP, X-Forwarded-For. Vid ingen träff eller när tillit inte är aktiverad faller den tillbaka till anslutningens motpartadress.
- CaptchaToken: Läser base64url-kodade captcha-anspråk från retry-ansvarshuvudet c och injicerar dem i kontexten för gränssnittets verifiering.
- Cors: Stöder CorsOrigin::Any, CorsOrigin::Echo och CorsOrigin::Fixed och fångar automatiskt upp OPTIONS-förhandskontroller med 204; som standard tillåts endast content-type, och captcha-huvudet läggs till med allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: Validerar den övre gränsen för anropskroppens bytlängd i middleware-steget och returnerar 413 Payload Too Large när den överskrids.
- TraceLog: När motsvarande Info-loggmål är aktiverat loggas varje anrops metod, sökväg, statuskod, motpartadress och exekveringstid i mikrosekunder.

## Linjeprotokoll och statuskoder

### Indelning av anrop och responser i ramar

Anropsmetoden är fastställd till PUT, och anropskroppen är en enda icode-kodad CallLi:

- id_li: En lista över anropssekvensnummer, där numren är unika inom samma batch
- func_li: En lista över funktionsuppräkningsnummer
- arg_li: En lista över icode-kodade bytes för motsvarande indata

Responsen returnerar HTTP 200 och använder explicit längdindelning i ramar inom HTTP/1.1 Transfer-Encoding: chunked eller i DATA-strömmar för HTTP/2 och HTTP/3; parsningen är oberoende av transportlagrets paketgränser:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Inom samma batch skrivs olika call_id tillbaka i den ordning de faktiskt slutförs; ett strömmande servergränssnitt skickar flera StreamItem-ramar i följd för samma call_id och därefter StreamEnd eller en felram. När call_id är 0 indikerar det ett ramverksfel på batchnivå, såsom misslyckad avkodning av hela batchen eller överskriden mängd eller storlek.

### Definition av statuskoder

Den underliggande nivån använder u8 för att representera status för ett enskilt anrop, och ramverket reserverar följande betydelser:

- Ok: Enkelanrop lyckades; nyttolasten är icode-byte för returvärdet
- StreamItem: Strömmande skickning av en enskild datapost; nyttolasten är icode-byte för postens typ
- StreamEnd: Strömmande skickning avslutas normalt; nyttolasten är tom
- Err: Fel returnerat från affärslagret; nyttolasten är icode-byte för gränssnittets feltyp
- Captcha: Mänsklig verifiering krävs; nyttolasten är valfria captcha-utmaningsdata
- NeedSignin: Inte inloggad eller inloggningsstatusen har löpt ut
- NoPermission: Otillräckliga behörigheter
- RateLimit: Hastighetsbegränsning har utlösts
- MissFunc: Funktionsnumret finns inte eller har tagits ur drift
- ArgsInvalid: Avkodning av anropskropp, indata eller captcha-ansvarshuvud misslyckades
- BatchLimit: Antalet anrop eller nyttolastens storlek i en batch överskrider den övre gränsen
- Internal: Oväntat internt fel på servern
- MiddlewareErr: Middleware avvisade eller misslyckades med exekveringen

### Mekanism för captcha-återförsök

När flera samtidiga delanrop utlöser Captcha samtidigt slår frontend inte samman captcha-popuparna, utan utlöser i stället den användarregistrerade asynkrona captcha-funktionen separat för varje call_id; efter att anspråket har erhållits skickas en separat PUT-förfrågan på nytt, och base64url-anspråket skickas via HTTP-ansvarshuvudet c direkt till servern.

## Kodgenerering och inkrementell utveckling

### Skanning och kommandoradsparametrar

Kommandoradsverktyget tolkar parametrar baserat på clap_args och skannar offentliga moduler och funktioner i den angivna källkodskatalogen:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positionsparameter: Sökväg till Rust API:s källkodskatalog (innehåller mod.rs eller lib.rs)
- --rs: Utdatakatalog för genererade Rust-uppräkningar, routingbindningar och distributörer
- --js: Outputkatalog för genererade frontend-codecs, gränssnittsfunktioner och typdeklarationer
- --runtime: Sökväg för import av frontend-runtime i genererad kod, standard är ./_.js
- --icode-pkg: Paketnamn för icode-basruntime som importeras i genererad kod, standard är @i18n.site/icode
- --bigint-type: Mappar angivna typaliasar till BigInt-codec (u64n eller i64n), stöder kommadelning eller upprepad överföring

### Inkrementell stabil enum och indatastrukturgenerering

Vid varje skanning läses först befintliga genererade filer, och numreringar anpassas efter fullständigt funktionsnamn; nya funktioner tilldelas numrering i förlängning, raderade funktioner behålls som kommentarer med numreringstilldelning som aldrig återanvänds, och om en funktion med samma namn återställs senare fortsätter den använda sitt ursprungliga nummer, för att säkerställa protokollkompatibilitet mellan versioner under gradvis utgivning och varm återstart:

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

Indata för affärsfunktioner (utöver ramarparametrar) hanteras automatiskt enligt följande regler:

- Vid noll affärsparametrar skickas ett tomt last direkt utan att ytterligare strukturer genereras.
- Om den enda affärsparametern redan är en anpassad struktur återanvänds strukturen direkt.
- Enskilda skalär-, container- eller enum-indata samt flerparametriska funktioner genererar automatiskt en dold indatastruktur i den genererade filen, vilken bär en icode-metadataanmärkning, vilket underlättar att senare lägga till valfria parametrar i slutet utan att bryta kompatibilitet med äldre klienter.
- Om en affärsfunktion tar emot parametrar som &str eller &[u8] genereras en indatastruktur som automatiskt bär livstidsparametrar och avkodar genom nulkopieringslån från begärningsbufferten; efterläggen Option-parametrar i slutet får automatiskt icode-standardvärdemarkering.

### Typnåbarhetsspårning och validering

Skannern utgår från gränssnittets rottyp som exponeras per rut och följer indata, returvärden, StreamTx-poster och affärsfel nedåt för att spåra anpassade strukturer, enums och typaliasar som refereras över moduler och arbetsområden:

- Endast typar som är faktiskt nåbara via gränssnittet genereras; interna privata datastrukturer exponeras inte för frontend.
- Generiska strukturer utvidgas genom monomorfisering enligt gränssnittets faktiska argument; type-aliasar mappas automatiskt genom.
- Synkroniseras fältets skip- och konstanta default-attribut; om standardvärdet innehåller ett komplext uttryck som inte kan utvärderas statiskt rapporteras ett fel under skanningen.
- För heltalstyper som kräver full 64-bitsprecision stöds mappning av angivna aliasar till BigInt-codec via --bigint-type, vilket förhindrar förlust av precision i webbläsarens dubbelprecisionerande flyttal.
- Om en nåbar anpassad typ saknar icode:s Encode- eller Decode-derivation lokaliserar skanningen direkt filvägen och rapporterar ett fel.

### JS-produktstruktur och kommentarpassering

I enlighet med den statiska kompileringsstilen i [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) implementeras frontendkodsproduktion med ren Rust, utan beroende av Node- eller Bun-runtime på värdat:

- Strukturer och tupler behåller kompakt positionell array-uttryck; under kompileringen extraheras återanvända inbyggda kombinatorer till delade _e.js och _d.js, signaturtypar på samma nivå reexporteras automatiskt för återanvändning, i kombination med bundlers tree-shaking efter behov.
- Fältindexkonstanter genereras i synkron för strukturer, vilket stöder både arraydestruktering och namnbaserad fältåtkomst via indexkonstanter utan objektinpackningskostnad.
- Enums utan last genererar namngivna heltalskonstantobjekt, enums med last genererar diskriminerade tuple-unioner, affärsfel-enums och strukturer bindas automatiskt till motsvarande anropets felavkodare.
- Varje gränssnittsfil importerar grundläggande anropsprimitiver från ./_.js och binder automatiskt funktionsnummer, indataencoder, returvärdesavkodare och felavkodare.
- Kompletta .d.ts-deklarationsfiler produceras i synkron, där TypeScript-namngivna tuple behåller alla fältnamn, fältindexkonstanttyper och enumvariantdefinitioner.
- Dokumentationskommentarer i Rust-källkoden extraheras och passeras automatiskt till funktioner, parametrar, strukturer, fält och enumvarianter i de genererade .js- och .d.ts-filerna.

## Frontendergonomi

### Runtimekonfiguration

Frontend-runtime ./_.js exporterar State, StatusError samt följande miljökonfigurationshooks:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Ställ in gränssnittets basadress eller rutförfix
setBase('/api')

// Valfri: Justera batchgräns (standard: max 64 poster och 256 KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrera asynkron captcha-popuplogik, varje utlösning anropas separat utan att blandas
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrera global statuscode-hook, returvärdet kan användas för att avbryta prenumerationen
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Affärsanrop och automatisk batchning

Genererade frontendfunktioner beter sig som vanliga asynkrona funktioner; runtime underhåller en väntekö per rut och stöder överföring av signal och headers via den sista valfria parametern:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Anrop till samma rut inom samma evenemanscykel batchas automatiskt till en enda PUT via microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fält kan åtkommas via destruktering eller strukturindexkonstanter utan extra inpackningsobjekt
const [uid, name] = user
console.log(uid, name, user[User.name])

// Starktypade affärsfel avkods automatiskt innan de kastas
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Fel lösenord')
  }
}

// Serversideströmning returnerar AsyncIterable med stöd för aktiv avbrytning via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hej', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batch- och direktinsändningsregler:

- Enkelanrop till samma rut köas och en microtask schemaläggas vid första postens tillägg för att skicka allt på en gång; när antalet poster eller kodade bytes når gränsen skickas direkt föregående.
- Anrop med captcha-reqhead c, jättepayload som överskrider batchbytesgränsen samt serversideströmande anrop kringgår automatiskt batchkön och initierar oberoende PUT-begäranden, för att undvika att korta anrop i samma batch avbryts felaktigt när frontend avbryter strömning.

## Dynamisk certifikatcache

För multi-domän TLS- och QUIC-scenarier tillhandahålls ett certifikatlastningskontrakt och en kärnlokal låsfri cache:

- Kopplad lagringsanpassning: hio_cert_trait::CertLoader kräver ingen Send-begränsning, underlaget kan direkt hålla en trådlokal anslutningspool; load tar emot valfri SNI (kan returnera CertScope::Default utan SNI) och stöder Exact- och Wildcard-områden.
- Kopplad sammanslagning och utmattning: hio_cert::CertStore delas via en kärnlokal Rc, samtidiga kalla lastningar för samma domän slås samman till en enda ursprågsbegäran med timeoutkontroll; stöder S3-FIFO- och LRU-utmattningsstrategier, tomma resultat och fel negativ cache samt schemalagd rensning i bakgrunden.
- Säker utmattningsborttagning: vid upptäckt av utgånget certifikat skickas en ExpiredCert med bladc-certifikatets SHA-256-fingeravtryck till CertLoader::remove, för att undvika felaktig borttagning av nya certifikat vid samtidiga förnyelser.
- Protokollövergripande återanvändning: samma CertStore genererar och cachar respektive TCP- och QUIC serverskonfiguration via resolve_tcp och resolve_quic enligt konfigurerad ALPN-lista, och implementerar SniResolve-gränssnittet för direkt koppling till TLS-handskaktning.

## Elegant avstängning och omstart utan avbrott

### Stoppssignal och anslutningsdränering

Servern övervakar avbrotts- och avslutningssignaler via hio_signal::ShutdownFlag (Server::with_shutdown_flag eller fasaden Server::with_ctrl_c):

- Vid mottagen signal upphör omedelbart mottagandet av nya anslutningar, inaktiva långlivade anslutningar vaknas och stängs; samtidigt skickas en GOAWAY-ram till aktiva HTTP/2- och HTTP/3-anslutningar för att meddela klienterna att migrera.
- Vänta på att pågående anrop och aktiva flöden slutförs naturligt inom drain_timeout-fönstret; efter tidsöverskridningen återtas återstående anslutningar på ett ordnat sätt och processen avslutas.

### Varmstart på Linux i samarbete med systemd

För Linux-arkitektur med oberoende eventloopar per kärna, implementeras varmstart utan paketförlust genom samverkan mellan hio_restart och hio_quic_dcid:

- Kärnans trafikdelning och TCP-migrering: Varje arbetskärna lyssnar på porten via SO_REUSEPORT. På Linux skapar KernelRouter en delad mappningstabell och monterar BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); när den nya instansen är redo växlas active_gen-generationen så att nya anslutningar hamnar i den nya processen, i kombination med net.ipv4.tcp_migrate_req för att migrera handskakningsanslutningar som ännu inte tagits emot av accept.
- QUIC-routing baserad på DCID: QUIC-servern kodar versionsmagneten, generationsnumret och arbetskärnans nummer i målanslutningsidentifieraren DcidRoute. Under uppgraderingsfönstret levererar eBPF-programmet handskakningspaket med långt huvud till den nya generationen, medan datapaket med kort huvud som bär den gamla generationen skickas tillbaka till motsvarande kärna i den gamla processen. Den gamla processen samarbetar genom att skicka ut HTTP/3 GOAWAY för att vägleda klientens migrering.
- systemd-samarbetsflöde: Tjänsteenheten använder läget Type=notify, där SdNotify rapporterar statusen Ready, Reloading och Stopping till systemd. Därefter överförs filbeskrivarna för BPF-mappningstabellen via Unix-domänsockets, varvid den gamla instansen meddelas att draina.
- Fallback för utvecklingsmaskiner och begränsade miljöer: På macOS eller i miljöer som saknar behörigheterna CAP_BPF / CAP_NET_ADMIN nedgraderas systemet automatiskt till att överföra lyssnarfilbeskrivare via Unix-domänsockets med SCM_RIGHTS (handoff_listener), i kombination med GOAWAY för att draina anslutningarna.
