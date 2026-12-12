# hio_api

Een geïntegreerd HTTP-framework (HTTP/1.1, HTTP/2, HTTP/3) met dynamische certificaatcaching en gestreamde batchverwerking, gebaseerd op de threadlokale asynchrone runtime van hio en de kolomgebaseerde binaire codering/decodering van [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

RPC-verzoeken gebruiken uniform PUT; input, output en bedrijfsfouten worden allemaal met icode gecodeerd. Een enkel verzoek ondersteunt meerdere gelijktijdige aanroepen en gestreamde server-side push. Via puur op conventies gebaseerde scanning zonder macro's worden automatisch incrementele enumeraties en client-side aanroepmodules gegenereerd.

## Ontwerpdoelen

- Uniforme multi-protocollserver: standaard wordt HTTP/1.1 aangeboden. Via features kunnen TLS, HTTP/2 en de volledig zelfontwikkelde QUIC en HTTP/3 naar behoefte worden ingeschakeld, waarbij een consistente abstractie voor routing en gestreamde responsen wordt geboden.
- Threadlokale lock-free architectuur: het model van hio, waarbij elke core zijn eigen event loop heeft, wordt gehandhaafd. Het hot path bevat geen cross-core locks, atomische operaties of dynamische dispatch-boxing; de middlewareketen wordt tijdens de compilatie gemonostabiliseerd.
- Groepsbatchverwerking en multi-streaming: het is mogelijk om op routes onafhankelijke middleware te koppelen. Gelijktijdige aanroepen op dezelfde route worden gebundeld in één PUT-zending. De server voert ze gelijktijdig uit en schrijft de resultaten in volgorde van voltooiing terug via expliciet geframede streams. Ook wordt continue server-side push voor een enkele aanroep ondersteund.
- Mechanisme voor schrijfhead-barrière: de codegenerator scant tijdens de compilatie of de interfacesignaturen SetCookie of SetHeader bevatten en genereert RpcHandler::writes_head. De server stelt het verzenden van de response headers uit totdat alle schrijfhead-aanroepen zijn voltooid. Daarna worden de headers gezamenlijk verzonden en wordt de gestreamde output hervat.
- Lock-free dynamische certificaatcaching per core: certificaten worden op basis van SNI naar behoefte geladen en samengevoegd voor gelijktijdige verzoeken. Wildcards en callbacks bij verloop worden ondersteund. Eén en dezelfde cache-instantie levert afzonderlijke TCP- en QUIC-serverconfiguraties op basis van ALPN.
- Puur op conventies gebaseerde codegeneratie zonder macro's: met behulp van Rust-syntax wordt de conventionele map gescand en worden openbare asynchrone functies geanalyseerd. Er wordt een incrementele, stabiele enumeratie van functies met nooit hergebruikte nummers en een dispatcher bijgehouden. Daarnaast worden, in lijn met [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), JS-modules met tree-shaking op aanvraag en volledige typeverklaringen gegenereerd.
- Naadloze automatische bundeling en herpoging met captcha: de client-runtime voert micro-taken per route uit en bundelt ze automatisch. Server-side gestreamde aanroepen worden afzonderlijk verzonden en kunnen worden geannuleerd. Wanneer een captcha-statuscode wordt getriggerd, wordt geen pop-up gebundeld; elke aanroep wordt afzonderlijk opnieuw verzonden en de inloggegevens worden via de request headers teruggestuurd.
- Onderbrekingsvrije herstart en elegante shutdown: geïntegreerde ShutdownFlag-signalen zorgen voor het legen van wachtrijen bij shutdown. Voor Linux wordt een verliesvrije hot-restartprocedure geleverd in combinatie met systemd, die TCP-migratie en QUIC-kernelrouting op basis van DCID-codering omvat.

## Module-indeling

De api-map bevat alleen de RPC-suite op hoger niveau:

- api/core (hio_api_core): de kernel voor gestreamde batchverwerking op basis van icode. Definieert expliciete responsframing, State-statuscodes, Ctx-verzoekcontext en eigenschappenlezing, een cache voor extractors binnen dezelfde batch, de RpcHandler::writes_head-schrijfhead-barrière en StreamTx.
- api/cookie (hio_api_cookie): middleware voor device-cookies en een DeviceId-extractor. Een enkele iCookie bevat een vaste-identificator en de uitgiftedatum.
- api/captcha (hio_api_captcha): extractor voor herpogingsbewijs bij captcha, die de zonder padding gecodeerde base64url in de c-header decodeert.
- api/gen (hio_api_gen / hio-api-gen): command-line tool voor Rust-syntaxscanning en codegeneratie. Met clap_args worden parameters geanalyseerd en worden incrementele, stabiele Func-enumeraties, server-side dispatchers, client-side coderings- en decoderingsmodules en typeverklaringen gegenereerd.
- api/js: de client-runtime _.js, die een wachtrij voor automatische bundeling via micro-taken, parsing van gestreamde framing, onafhankelijke herpoging bij captcha en hooks voor statuscodes biedt.

## Ergonomie van de backend

### Puur op conventies gebaseerde interface-definitie zonder macro's

Volg de mapconventies van [hpc](https://github.com/i18n-site/hpc). Openbare submodules in de rootmap worden gescand en komen overeen met routegroepen. Openbare asynchrone functies binnen submodules worden direct als interfaces blootgesteld, zonder dat er procedure-macro's op bedrijfsfuncties hoeven te worden aangebracht.

De mapmapping ziet er bijvoorbeeld als volgt uit:

- pub mod pub_api in api/mod.rs wordt blootgesteld als routemodule gen::pub_api
- pub async fn signin in api/auth.rs wordt blootgesteld als interface binnen die groep

Parameters worden tijdens de syntaxisanalyse automatisch op basis van type onderscheiden:

- Framework-primitieven en handles, waaronder &Ctx, SetCookie, SetHeader en StreamTx, komen niet in de client-side parameterlijst terecht.
- Extractors worden uniform via Ext gedeclareerd, bijvoorbeeld Ext(user): Ext<AuthUser>. Bedrijfstypen worden volledig gekwalificeerd geschreven, zoals Ext<hio_srv_mw::Ip> en Ext<hio_api_cookie::DeviceId>, en worden automatisch door de servercontext geëxtraheerd.
- Alle overige parameters worden in de volgorde van declaratie gemapt naar de inputparameters van de clientaanroep en als geheel met icode verzonden.

Voorbeeld van een bedrijfsfunctie:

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

// Unaire aanroep: het tweede generieke parameter kan worden weggelaten als geen aangepast fouttype nodig is
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Aangepaste extractor en sterk getypeerde bedrijfsfouten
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

// Interface voor het schrijven van response headers: als de signatuur SetCookie of SetHeader bevat, wordt writes_head in de gegenereerde code op true gezet
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Geeft een captcha-statuscode terug met optionele challenge-payload
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Bedrijfsfouten worden via ? automatisch omgezet naar sterk getypeerde foutframes
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Gestreamde server-side push: stuur continu items via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Als de client de verbinding verbreekt, geeft send een fout terug; de functie stopt onmiddellijk en maakt de upstream-taken vrij
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractors en batch-caching

Gelijktijdige aanroepen binnen dezelfde batch delen dezelfde requestcontext Ctx. Nadat een aangepaste extractor Extract heeft geïmplementeerd, wordt deze binnen dezelfde batch op basis van TypeId gecached in de threadlokale context, zodat meerdere gelijktijdige subaanroepen de inlogstatus of de database niet herhaaldelijk hoeven op te vragen.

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
      // Beëindig de huidige subaanroep direct met een framework-statuscode
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Schrijfhead-barrière en gelijktijdige uitvoering

HTTP-response headers moeten worden verzonden vóór het eerste response-bodyfragment, anders kan de server geen Set-Cookie meer versturen.

De codegenerator genereert op basis van de signatuur van de bedrijfsfunctie RpcHandler::writes_head(&self, func_id: u32) -> bool. De server schakelt op basis van of de batch schrijfhead-aanroepen bevat tussen verschillende outputmodi:

- Als een normale batch geen schrijfhead-interfaces bevat, spoelt de outer middleware de HTTP-response headers onmiddellijk na het schrijven van de headers door, waarna de subaanroepen gelijktijdig worden uitgevoerd en de frames in volgorde van voltooiing worden teruggeschreven.
- Wanneer een batch schrijfkopinterfaces bevat, worden alle subaanroepen nog steeds tegelijkertijd concurrent gestart, maar wordt het afgeven van de HTTP-responsheaders uitgesteld totdat alle schrijfkopinterfaces zijn voltooid; eerder voltooide gewone aanroepframes worden tijdelijk in een geheugenbuffer opgeslagen, en wanneer de laatste schrijfkopinterface is voltooid of voortijdig wordt afgebroken, worden de responsheaders samengevoegd en onmiddellijk verzonden, waarna de buffer wordt geleegd en de doorstreaming wordt hervat.

### Routing, middleware en opstarten

De routing maakt gebruik van een keten van generieke assemblage en ondersteunt het samenspel van gewone HTTP-routes en groepsbatchroutes; alle routes en middleware worden tijdens de compilatie in een enkele instantie gecombineerd, zonder overhead van dynamische dispatch. Lagen worden in registratievolgorde van binnen naar buiten omhuld, en later geregistreerde lagen bevinden zich aan de buitenkant en ontvangen verzoeken als eerste.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Openbare groep: middleware voor apparaatidentificatiecookies gemount
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autorisatiegroep: kan naar wens onafhankelijke middleware koppelen voordat deze aan de hoofdroute wordt toegevoegd
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Gewone HTTP-route
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Algemene externe middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin voor apparaatcookies vereist expliciet inschakelen van credentials
        .with_credential(true)
        // Captcha-retry-header vereist expliciete toelating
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

De onderliggende hio_srv::Server biedt expliciete instappunten voor de driver: Server::on(core, addr) en Server::with_listener(listener); wanneer de h3-feature is ingeschakeld, kunnen met with_alt_svc en serve_h3(app, h3_cfg) op dezelfde poort tegelijkertijd HTTP/1.1, HTTP/2 en HTTP/3 worden bediend, waarbij dezelfde routing, middleware en stopvlag worden gedeeld.

### Middleware en verzoekhulpmiddelen

Zie [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) en [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) voor de extractie tot thread-lokale middleware en extractoren. Apparaatcookies worden geleverd door `hio_api_cookie`, algemene HTTP-middleware door `hio_srv_mw` en captcha-credentiaals door `hio_api_captcha`:

- CookieI: gebruikt slechts één i-cookie, met als waarde een zestien-byte apparaatidentificatie plus een vaste vier tekens tellende uitgegifte-datum; bij ontbreken of ongeldige waarden worden willekeurige bytes gegenereerd, gecodeerd als base64url en verzonden, met eigenschappen HttpOnly, Secure, Path=/, Partitioned en een maximale geldigheidsduur van vierhonderd dagen.
- Automatische verlenging: wanneer de uitgegifte-datum de standaardverlengingsperiode van ongeveer twaalf dagen overschrijdt of in de toekomst ligt, wordt dezelfde i opnieuw verzonden en de uitgegifte-datum bijgewerkt; verzoeken binnen de verlengingsperiode schrijven geen responsheaders. Edge-proxies gebruiken de eerste 22 tekens als een stabiele routingsleutel.
- Domeinbeleid: standaard wordt CookieDomain::AUTO_TLD gebruikt om op basis van de Host in het verzoek de achterste domeintag te extraheren (het aantal tags kan met with_tld_level worden aangepast); ook wordt CookieDomain::fixed ondersteund voor een vast domein of CookieDomain::HOST_ONLY dat alleen van toepassing is op de huidige Host.
- RealIp: vertrouwt standaard geen proxy-verzoekheaders; na aanroep van .trusted() wordt het echte clientadres geanalyseerd in de volgorde CF-Connecting-IP, X-Real-IP, X-Forwarded-For; bij geen match of niet-ingeschakelde betrouwbaarheid wordt teruggevallen op het adres van de verbindingspartner.
- CaptchaToken: leest de base64url-captcha-credentiaals uit de retry-verzoekheader c en injecteert deze in de context ter verificatie door de interface.
- Cors: ondersteunt CorsOrigin::Any, CorsOrigin::Echo en CorsOrigin::Fixed, onderschept automatisch OPTIONS-preflight-verzoeken en retourneert 204; standaard wordt alleen content-type toegestaan, de captcha-header wordt toegevoegd via allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: controleert tijdens de middlewarefase de maximale requestbodylengte in bytes; bij overschrijding wordt 413 Payload Too Large geretourneerd.
- TraceLog: registreert bij een ingeschakeld overeenkomstig Info-logdoel de methode, het pad, de statuscode, het adres van de tegenpartij en de verwerkingstijd in microseconden voor elk verzoek.

## Draadprotocol en statuscodes

### Verzoeks- en responsframing

De verzoekmethode is vastgelegd als PUT, de requestbody bevat een enkele, met icode gecodeerde CallLi:

- id_li: lijst met aanroepvolgnummers; binnen dezelfde batch zijn de volgnummers onderling uniek
- func_li: lijst met enumeratienummers van functies
- arg_li: lijst met met icode gecodeerde bytes van de bijbehorende invoerparameters

De respons retourneert HTTP 200 en maakt gebruik van expliciete lengteframing binnen de HTTP/1.1 Transfer-Encoding: chunked- of HTTP/2- en HTTP/3-DATA-streams; de parsing is onafhankelijk van de pakketgrenzen van de transportlaag:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Binnen dezelfde batch worden verschillende call_id's in de daadwerkelijke voltooijing volgorde teruggeschreven; streaminginterfaces aan de serverkant sturen meerdere StreamItem-frames op rij voor dezelfde call_id, gevolgd door een StreamEnd- of foutframe. Een call_id van 0 duidt op een batchniveau-frameworkfout, zoals decoding van de gehele batch, overschrijding van het aantal of de grootte.

### Definitie van statuscodes

De onderliggende laag gebruikt u8 om de status van een enkele aanroep weer te geven; het framework behoudt de volgende semantiek:

- Ok: een-argumentaanroep geslaagd; de payload bevat de icode-bytes van de retourwaarde
- StreamItem: streamt een enkel datapunt; de payload bevat de icode-bytes van het itemtype
- StreamEnd: normale beëindiging van de stream; de payload is leeg
- Err: fout geretourneerd door de businesslaag; de payload bevat de icode-bytes van het interfacedefouttype
- Captcha: mens-machineverificatie vereist; de payload bevat optionele captcha-uitdaginggegevens
- NeedSignin: niet ingelogd of de ingelogde status is verlopen
- NoPermission: onvoldoende rechten
- RateLimit: rate limiting is geactiveerd
- MissFunc: het functienummer bestaat niet of is uitgefaseerd
- ArgsInvalid: decoding van de requestbody, invoerparameters of captcha-verzoekheader is mislukt
- BatchLimit: het aantal aanroepen of de payloadgrootte van een enkele batch overschrijdt de limiet
- Internal: onverwachte interne fout aan de serverkant
- MiddlewareErr: middleware heeft geweigerd of de uitvoering is mislukt

### Captcha-retrimechanisme

Wanneer meerdere gelijktijdige subaanroepen tegelijkertijd een Captcha triggeren, voegt de frontend de captcha-pop-ups niet samen, maar wordt voor elke call_id onafhankelijk de door de gebruiker geregistreerde asynchrone captcha-functie geactiveerd; na verkrijging van de credentiaals wordt een afzonderlijk PUT-verzoek opnieuw verzonden, waarbij de base64url-credentiaals via de HTTP-verzoekheader c rechtstreeks naar de server worden doorgegeven.

## Codegeneratie en incrementele evolutie

### Scannen en command-lineparameters

De command-line tool analyseert parameters met clap_args en scant de openbare modules en functies in de opgegeven broncodedirectory:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positionele parameter: pad naar de Rust API-broncodedirectory (bevat mod.rs of lib.rs)
- --rs: uitvoerdirectory voor de gegenereerde Rust-enumeraties, routingbindings en dispatcher
- --js: output directory for de gegenereerde frontend-codec, interfacefuncties en type-declaraties
- --runtime: pad waarmee de frontend-runtime wordt geïmporteerd in de gegenereerde code, standaard ./_.js
- --icode-pkg: pakketnaam waarmee de icode-basisruntime wordt geïmporteerd in de gegenereerde code, standaard @i18n.site/icode
- --bigint-type: kiest opgegeven typealiases af naar BigInt-codec (u64n of i64n), ondersteunt komma-gescheiden of herhaalde waarden

### Incrementeel stabiele enumeratie en invoerstructuurgeneratie

Elke scan leest eerst de bestaande gegenereerde bestanden en aligneert de oorspronkelijke nummers op de volledige functienaam; nieuwe functies krijgen volgorde-gevraagde nummers, verwijderde functies bewaren hun nummer als commentaarplaceholder en worden nooit hergebruikt; wordt een functie met dezelfde naam later hersteld, dan blijft het oorspronkelijke nummer in gebruik, wat protocolcompatibiliteit tussen versies garandeert tijdens grotereleases en hot-restarts:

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

Voor de ingangen van businessfuncties (naar uitzondering van frameworkparameters) wordt automatisch de volgende regelgeving toegepast:

- Bij nul businessparameters wordt een lege payload verzonden zonder een extra structuur te genereren.
- Als de enige businessparameter zelf al een aangepaste structuur is, wordt die structuur direct hergebruikt.
- Enkele scalairen, containers of enum-ingangen, evenals functies met meerdere parameters, genereren automatisch een verborgen invoerstructuur in het gegenereerde bestand, waarmee icode-metadatavoetnoten worden meegegeven, zodat later optionele parameters kunnen worden toegevoegd aan het einde zonder de compatibiliteit van oudere clients te verstoren.
- Als businessfuncties parameters ontvangen via &str of &[u8], draagt de gegenereerde invoerstructuur automatisch een levensduurparameter mee en deelt ze zero-copy uit de verzoekbuffer; opeenvolgende Option-parameters aan het einde krijgen automatisch een icode-standaardwaarde-marker.

### Type-bereikbaarheidstracing en -validatie

De scanner start vanuit de worteltypes van de door elke route blootgelegde interfaces en traceert naar beneden, via ingangen, retourwaarden, StreamTx-items en businessfouten, de aangepaste structuren, enumeraties en typealiases die tussen modules en workspaces worden verwezen:

- Alleen types die daadwerkelijk via de interface bereikbaar worden gegenereerd; interne privé datastructuren worden niet aan de frontend blootgesteld.
- Generieke structuren worden gemonistiseerd op basis van de daadwerkelijke interface-argumenten; typealiases worden automatisch transparant doorgekaart.
- Velden met skip en constante default-attributes worden gesynchroniseerd; als de standaardwaarde complexe expressies bevat die niet statisch kunnen worden geëvalueerd, wordt er tijdens de scan een fout gemeld.
- Voor heelgetallen die volledige zestig-bit-precisie vereisen kan via --bigint-type een opgegeven alias worden gekaart naar BigInt-codec, om het verlies van dubbele-precisie-precisie in de browser te voorkomen.
- Als een bereikbaar aangepast type de icode Encode- of Decode-deriving mist, wordt tijdens de scanfase direct het bestandspad gelokaliseerd en een fout gemeld.

### JS-productstructuur en commentaardoorgeef

In de stijl van de statische compilatie van [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) wordt de frontend-codegeneratie volledig in Rust gerealiseerd, zonder afhankelijkheid van een Node- of Bun-runtime:

- Structuren en tuples gebruiken de compacte positie-arraynotatie; bij compilatie worden herhaalde native combinators uitgekozen naar de gedeelde _e.js en _d.js, types met dezelfde lijn-signatuur worden automatisch hergeëxporteerd voor hergebruik, in combinatie met tree-shaking door de bundler.
- Per structuur wordt een veld-index-constanten-object tegelijk gegenereerd, waarmee zowel arraydestructurering als veldtoegang via index-constanten naar naam mogelijk is, zonder extra object-wrapping overhead.
- Payloadloze enums genereren een genummerd integer-constanten-object, enums met payload genereren discriminated tuple unions; businessfout-enums en structuren worden automatisch gekoppeld aan de foutdecoder van de bijbehorende aanroep.
- Elk interfacebestand importeert de basisaanroepprimitieven uit ./_.js en koppelt automatisch het functienummer, de invoer-encoder, de output-decoder en de foutdecoder.
- Tegelijkertijd wordt een compleet .d.ts-declaratiebestand geproduceerd, waarbij TypeScript named tuples alle veldnamen, veld-index-constantentypes en enumeratievariantdefinities behouden.
- Documentatiecommentaar uit de Rust-broncode wordt geëxtraheerd en automatisch doorggeven naar functies, parameters, structuren, velden en enumeratievarianten in de gegenereerde .js- en .d.ts-bestanden.

## Frontend-ergonomie

### Runtime-configuratie

De frontend-runtime ./_.js exporteert State, StatusError en de volgende omgevingsconfiguratiehaken:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Stel het basisadres van de interface of de route-voorvoegsel in
setBase('/api')

// Optioneel: pas de batchgrootte aan (standaard maximaal vierenzestig per batch, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registreer de asynchrone verificatie-popuplogica; elke trigger is een afzonderlijke aanroep, ze worden nooit samengevoegd
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registreer de globale statuscode-hook; de retourwaarde kan worden gebruikt voor het opzeggen van de inschrijving
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Businessaanroepen en automatische batching

De gegenereerde frontendfuncties gedragen zich als gewone asynchrone functies; de runtime onderhoudt per route een verzendwachtrij en ondersteunt het doorgeven van signal en headers via de laatste optionele parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Aanroepen naar dezelfde route binnen hetzelfde eventloop worden via microtaak automatisch samengevoegd tot één PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Velden zijn toegankelijk via destructurering of structuur-index-constanten, zonder extra verpakkingsobject
const [uid, name] = user
console.log(uid, name, user[User.name])

// Sterk getype businessfouten worden automatisch gedecodeerd en gegooid
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Wachtwoord onjuist')
  }
}

// Server-side streaming-push retourneert een AsyncIterable, met ondersteuning voor actieve onderbreking via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hallo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batching- en directe-verzendregels:

- Een-parameteraanroepen naar dezelfde route worden in de wachtrij geplaatst en via een microtaak bij het toevoegen van het eerste item uniform afgevaagd; wanneer het aantal wachtrijitems of het aantal gecodeerde bytes de limiet bereikt, wordt direct vóórhand verzonden.
- Opnieuw verzochten met de verificatiecode-header c, overschrijding van de bytesdrempel per batch en server-side streaming-aanroepen omzeilen automatisch de batchwachtrij en stellen onafhankelijke PUT-verzochten op, zodat het annuleren van streaming-aanroepen door de frontend korte aanroepen in dezelfde batch niet per ongeluk onderbreekt.

## Dynamische certificaatcache

Voor meerdere domeinnamen in TLS- en QUIC-scenario's worden een certificaatlaadcontract en een lockfree single-core cache geboden:

- Gescheiden opslagadaptering: hio_cert_trait::CertLoader vereist geen Send-beperking; de onderliggende implementatie kan rechtstreeks een threadlokaal verbindingspool vasthouden; load accepteert optionele SNI (bij afwezigheid van SNI kan CertScope::Default worden geretourneerd) en ondersteunt Exact- en Wildcard-bereiken.
- Concurrente samenvoeging en evictie: hio_cert::CertStore wordt gedeeld via een single-core Rc; gelijktijdig binnengekomen cold-loads voor dezelfde domeinnaam worden samengevoegd tot één bronverzoek met timeout-bewaking; ondersteunt S3-FIFO- en LRU-evictiestrategieën, negatieve cache voor lege resultaten en fouten, en achtergrond-gescheduled opruiming.
- Veilige verwijdering bij verloop: bij detectie van een verlopen certificaat wordt aan CertLoader::remove een ExpiredCert met de SHA-256-vingerafdruk van het bladsertif overhandigd, om per ongeluk een nieuw certificaat te wissen in concurrente vernieuwingsscenario's te voorkomen.
- Cross-protocol hergebruik: dezelfde CertStore genereert en cacheert via resolve_tcp en resolve_quic respectievelijk TCP- en QUIC-serverconfiguraties op basis van de geconfigureerde ALPN-lijst en implementeert de SniResolve-interface om rechtstreeks aan te sluiten op de TLS-handshake.

## Graceful shutdown en herstart zonder onderbreking

### Stop-signalen en afstromen van verbindingen

De server luistert via hio_signal::ShutdownFlag (Server::with_shutdown_flag of de façade Server::with_ctrl_c) naar interrupt- en terminate-signalen:

- Bij ontvangst van een signaal stopt de server onmiddellijk met het accepteren van nieuwe verbindingen, wekt inactieve langlopende verbindingen en sluit deze; tegelijkertijd worden GOAWAY-frames naar actieve HTTP/2- en HTTP/3-verbindingen verstuurd om clients te informeren over de migratie.
- Wacht tot lopende verzoeken en actieve streams binnen de drain_timeout-tijdspanne op natuurlijke wijze worden afgerond; na het verstrijken van de tijd worden de resterende verbindingen geordend vrijgegeven en wordt het proces beëindigd.

### Linux-hot-restart in combinatie met systemd

Voor de Linux-architectuur met een onafhankelijke event loop per core wordt via de samenwerking tussen hio_restart en hio_quic_dcid een hot-restart zonder pakketverlies gerealiseerd:

- Kernel-afbuizing en TCP-migratie: elke werk-core luistert via SO_REUSEPORT naar de poort; onder Linux creëert KernelRouter een gedeelde mappentabel en koppelt deze aan BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); nadat de nieuwe instantie gereed is, wordt de active_gen-generatie gewijzigd zodat nieuwe verbindingen naar het nieuwe proces worden geleid, in combinatie met net.ipv4.tcp_migrate_req om handshake-verbindingen die nog niet zijn geaccepteerd te migreren.
- QUIC-routing op basis van DCID: de QUIC-server codeert het magische versienummer, het generatienummer en het werk-corenummer in de doelverbinding-identificator DcidRoute; binnen de upgrade-tijdspanne levert het eBPF-programma handshakepakketten met een lange header aan de nieuwe generatie, terwijl datapakketten met een korte header en de oude generatie worden teruggestuurd naar de corresponderende core in het oude proces, dat vervolgens een HTTP/3 GOAWAY uitvaardigt om de client te begeleiden bij de migratie.
- systemd-samenwerkingsproces: de service-eenheid gebruikt de modus Type=notify; via SdNotify worden de statussen Ready, Reloading en Stopping aan systemd gemeld, en worden de bestanddescriptors van de BPF-mappentabel via een Unix-domeinsocket overgedragen, waarna de oude instantie wordt geïnformeerd om de verbindingen leeg te maken.
- Terugval voor ontwikkelmachines en beperkte omgevingen: in omgevingen zoals macOS of wanneer CAP_BPF / CAP_NET_ADMIN-rechten ontbreken, wordt automatisch overgeschakeld op het overdragen van de luisterbestanddescriptors via Unix-domeinsocket SCM_RIGHTS (handoff_listener), in combinatie met GOAWAY om de verbindingen leeg te maken.
