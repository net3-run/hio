# hio_api

Jednotný rámec pro HTTP (HTTP/1.1, HTTP/2, HTTP/3), dynamickou mezipaměť certifikátů a streamované dávkování, postavený na asynchronním běhovém prostředí hio s lokálními vlákny a sloupcovém binárním kódujícím [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Požadavky RPC jednotně používají metodu PUT; vstup, výstup i obchodní chyby se kódují pomocí icode. Jeden požadavek podporuje vícenásobné souběžné volání a streamované odesílání ze strany serveru; pomocí čistě konvenčního skenování bez maket se automaticky generují inkrementální výčty a moduly pro volání na straně prohlížeče.

## Cíle návrhu

- Jednotný server pro více protokolů: výchozí stav poskytuje HTTP/1.1, pomocí vlastností lze na požádání zapnout TLS, HTTP/2 i plně vlastní QUIC a HTTP/3; navenek nabízí konzistentní abstrakci směrování a streamovaných odpovědí.
- Architektura bez zámků s lokálními vlákny: nadále využívá model hio, v němž má každé jádro exkluzivní smyčku událostí; kritická cesta nezavádí zámky mezi jádry, atomické operace ani dynamické rozdělování s balením do krabic; řetězec prostředníků se v době kompilace monomorphizuje.
- Dávkování po skupinách a vícenásobné streamování: umožňuje připojit nezávislé prostředníky k trasám; souběžná volání na téže trase se sbalí do jediného požadavku PUT, server je provede souběžně a podle pořadí dokončení odešle zpět pomocí explicitního rozdělování do rámčků. Zároveň podporuje průběžné odesílání ze strany serveru pro jednotlivá volání.
- Mechanismus bariéry zápisu hlaviček: generátor kódu v době kompilace zjišťuje, zda podpisy rozhraní obsahují SetCookie nebo SetHeader, a vytvoří RpcHandler::writes_head. Server zadrží odeslání odpovědních hlaviček do dokončení všech volání zapisujících hlavičky, poté je sloučí a obnoví streamový výstup.
- Dynamická mezipaměť certifikátů bez zámků na jednom jádře: načítá certifikáty na požádání podle SNI a slučuje souběžné požadavky; podporuje sdílení zástupných znaků a zpětná volání po vypršení platnosti. Stejná instance mezipaměti poskytuje konfigurace serveru TCP a QUIC odděleně podle ALPN.
- Generování kódu čistě na základě konvence bez maket: pomocí analýzy syntaxe Rustu skenuje konvenční adresáře a veřejné asynchronní funkce; inkrementálně udržuje výčty funkcí s nikdy se neopakujícími identifikátory a distribuční mechanismy. V souladu s [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generuje tree-shakené JS moduly podle potřeby i úplné deklarace typů.
- Průběžné automatické slučování do dávek a opětovné odesílání ověřovacích kódů: běhové prostředí prohlížeče provádí mikroúlohy podle tras a automaticky je slučuje do dávek; streamovaná volání na straně serveru se odesílají nezávisle a lze je zrušit. Po vyvolání stavového kódu ověřovacího kódu se vyskakovací okna neslučují — jednotlivá volání se znovu odešlou nezávisle a ověřovací údaje se vrátí v hlavičkách požadavku.
- Restart bez přerušení a elegantní vypnutí: integruje ShutdownFlag pro signálové vyprázdnění při vypínání; pro Linux poskytuje proces horkého restartu bez ztráty paketů v součinnosti se systemd, pokrývající migraci TCP i směrování v jádře QUIC založené na kódování DCID.

## Rozdělení modulů

Adresář api obsahuje pouze nadřazené sady RPC:

- api/core (hio_api_core): jádro pro streamované dávkování založené na icode; definuje explicitní rozdělování odpovědí do rámčků, stavové kódy State, kontext požadavku Ctx a načítání atributů, mezipaměť extraktorů pro stejnou dávku, bariéru zápisu hlaviček RpcHandler::writes_head a StreamTx.
- api/cookie (hio_api_cookie): prostředník pro zařízeníové soubory cookie a extraktor DeviceId; jeden soubor i Cookie nese identifikátor pevné délky a datum vydání.
- api/captcha (hio_api_captcha): extraktor ověřovacích údajů pro opětovné odesílání ověřovacího kódu; dekóduje bezvýplňový base64url z hlavičky c.
- api/gen (hio_api_gen / hio-api-gen): příkazový nástroj pro skenování syntaxe Rustu a generování kódu; pomocí clap_args analyzuje parametry a vytváří stabilní inkrementální výčty Func, distribuční mechanismus pro server, moduly pro kódování a dekódování na straně klienta i deklarace typů.
- api/js: běhové prostředí pro prohlížeče v souboru _.js; poskytuje frontu mikroúloh pro automatické slučování do dávek, analýzu streamových rámčků, nezávislé opětovné odesílání ověřovacích kódů a háčky pro stavové kódy.

## Ergonomie backendu

### Definice rozhraní čistě na základě konvence bez maket

Podle konvence adresářů v [hpc](https://github.com/i18n-site/hpc) se veřejné podmoduly v kořenovém adresáři skenují jako odpovídající skupiny tras; veřejné asynchronní funkce v podmodulech se přímo vystavují jako rozhraní, takže není nutné označovat obchodní funkce procesními makety.

Například mapování adresářů vypadá takto:

- pub mod pub_api v api/mod.rs se vystaví jako směrovací modul gen::pub_api
- pub async fn signin v api/auth.rs se vystaví jako rozhraní v této skupině

Parametry se během analýzy syntaxe automaticky rozlišují podle typu:

- Primitivy a obslužné funkce frameworku, včetně &Ctx, SetCookie, SetHeader a StreamTx, se nezahrnují do seznamu parametrů na straně klienta.
- Extraktory se jednotně deklarují pomocí Ext, např. Ext(user): Ext<AuthUser>; obchodní typy se zapisují v plné cestě, např. Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, a serverový kontext je automaticky extrahuje.
- Všechny zbývající parametry se podle pořadí deklarace mapují na vstupní parametry volání na straně klienta a celkově se přenášejí v kódování icode.

Příklad zápisu obchodní funkce:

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

// Jednoargumentové volání: pokud není třeba vlastní typ chyby, druhý generický parametr se vynechá
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Vlastní extraktor a silně typizovaná obchodní chyba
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

// Rozhraní pro zápis odpovědních hlaviček: pokud podpis obsahuje SetCookie nebo SetHeader, v generovaném kódu se writes_head označí jako true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Vrácení stavového kódu ověřovacího kódu s volitelným náložením challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Obchodní chyby se pomocí ? automaticky převádějí na silně typizované chybové rámce
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Streamované odesílání ze strany serveru: pomocí StreamTx se průběžně odesílají jednotlivé položky
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Při přerušení spojení klientem vrátí send chybu; volání okamžitě ukončí a uvolní nadřazenou úlohu
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extraktory a mezipaměť pro stejnou dávku

Souběžná volání v rámci jedné dávky sdílejí kontext požadavku Ctx. Po implementaci Extract pro vlastní extraktor se ten v rámci stejné dávky uloží do místního kontextu vlákna podle TypeId, čímž se zabrání opakovanému ověřování přihlášení nebo dotazování databáze při více souběžných podvoláních.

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
      // Okamžitě ukončit aktuální podvolání pomocí stavového kódu frameworku
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Bariéra zápisu hlaviček a souběžné provádění

Odpovědní hlavičky HTTP musí být odeslány před prvním úsekkem těla odpovědi; jinak server již nemůže odesílat Set-Cookie.

Generátor kódu na základě podpisu obchodní funkce vytvoří RpcHandler::writes_head(&self, func_id: u32) -> bool. Server podle toho, zda daná dávka obsahuje volání zapisující hlavičky, přepne způsob výstupu:

- Pokud běžná dávka neobsahuje rozhraní pro zápis hlaviček, vnější prostředník po napsání hlaviček okamžitě odešle odpovědní hlavičky HTTP; podvolání se provedou souběžně a rámce se odesílají zpět podle pořadí dokončení.
- Když dávka obsahuje rozhraní pro zápis hlaviček, všechna podvolání se stále spouštějí souběžně, ale odesílání hlaviček HTTP odpovědi se odkládá, dokud všechna rozhraní pro zápis hlaviček neskončí; rámce běžných volání, která dokončí dříve, se dočasně ukládají do paměťové vyrovnávací paměti. Jakmile poslední rozhraní pro zápis hlaviček dokončí nebo předčasně ukončí, hlavičky odpovědi se sloučí a okamžitě se odešlou, poté se vyrovnávací paměť vyprázdní a obnoví se přímý streamovací výstup.

### Směrování, middleware a spuštění

Směrování používá řetězovou generickou kompozici a podporuje současnou koexistenci běžného HTTP směrování a skupinového dávkového směrování; všechna směrování a middleware se skládají monomorfizovaně již při kompilaci, bez režijních nákladů na dynamické dispatchování. Vrstvy se obalují zevnitř ven v pořadí registrace; později registrované vrstvy jsou ve vnější vrstvě a přijímají požadavky jako první.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Veřejná skupina: připojení middlewaru Cookie pro identifikaci zařízení
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Skupina ověřování: samostatný middleware lze podle potřeby připojit a poté začlenit do hlavního směrování
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Běžné HTTP směrování
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Společný vnější middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie zařízení při cross-origin vyžaduje explicitní povolení přihlašovacích údajů
        .with_credential(true)
        // Hlavička pro opakované odeslání ověřovacího kódu musí být explicitně povolena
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

Podkladový hio_srv::Server poskytuje explicitní vstupní body ovladače Server::on(core, addr) a Server::with_listener(listener); při zapnuté funkci h3 lze pomocí with_alt_svc a serve_h3(app, h3_cfg) na stejném portu současně obsluhovat HTTP/1.1, HTTP/2 a HTTP/3 se sdílením stejné sady směrování, middlewaru a příznaku ukončení.

### Middleware a nástroje pro požadavky

S odkazem na [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) a [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) byly extrahovány do middlewaru a extraktorů s vláknovou lokalitou. Cookie zařízení poskytuje `hio_api_cookie`, obecný HTTP middleware poskytuje `hio_srv_mw` a pověření ověřovacího kódu poskytuje `hio_api_captcha`:

- CookieI: používá pouze jeden i Cookie, jehož hodnotou je šestnáctibajtový identifikátor zařízení plus datum vydání s pevnou délkou čtyř znaků; pokud chybí nebo je neplatný, vygenerují se náhodné bajty, zakódují se do base64url a odešlou se; atributy jsou HttpOnly, Secure, Path=/ a Partitioned, doba platnosti je nastavena na horní hranici čtyř set dnů.
- Automatické obnovení: pokud datum vydání přesáhne výchozí interval obnovení přibližně dvanácti dnů nebo leží v budoucnosti, znovu se odešle stejný i a aktualizuje se datum vydání; požadavky v rámci intervalu nezapisují hlavičky odpovědi. Okrajový proxy používá prvních 22 znaků jako stabilní klíč směrování.
- Strategie domény: ve výchozím nastavení používá CookieDomain::AUTO_TLD a podle Host požadavku extrahuje koncové hlavní doménové etykety (počet etyket lze upravit pomocí with_tld_level); podporuje také CookieDomain::fixed pro určení pevné domény nebo CookieDomain::HOST_ONLY působící pouze na aktuální Host.
- RealIp: ve výchozím nastavení nedůvěřuje hlavičkám proxy požadavku; po volání .trusted() se skutečná adresa klienta zjišťuje v pořadí priority CF-Connecting-IP, X-Real-IP, X-Forwarded-For; pokud se nic nenajde nebo není důvěra zapnuta, použije se adresa protějšího konce spojení.
- CaptchaToken: načte pověření ověřovacího kódu base64url z hlavičky c požadavku na opakované odeslání a vloží je do kontextu, aby je rozhraní mohlo ověřit.
- Cors: podporuje CorsOrigin::Any, CorsOrigin::Echo a CorsOrigin::Fixed, automaticky zachytává předběžný OPTIONS a vrací 204; ve výchozím nastavení povoluje pouze content-type, hlavička ověřovacího kódu se přidává pomocí allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: ve fázi middlewaru ověřuje horní limit délky těla požadavku v bajtech; při překročení vrací 413 Payload Too Large.
- TraceLog: při zapnutí odpovídajícího cíle logu Info zaznamenává u každého požadavku metodu, cestu, stavový kód, adresu protějšího konce a dobu trvání v mikrosekundách.

## Linkový protokol a stavové kódy

### Rámování požadavků a odpovědí

Metoda požadavku je pevně PUT, tělo požadavku je jediný CallLi kódovaný pomocí icode:

- id_li: seznam pořadových čísel volání; v rámci stejné dávky se pořadová čísla navzájem neopakují
- func_li: seznam čísel výčtů funkcí
- arg_li: seznam bajtů kódovaných pomocí icode odpovídajících vstupním parametrům

Odpověď vrací HTTP 200; uvnitř HTTP/1.1 Transfer-Encoding: chunked nebo datového toku DATA v HTTP/2 a HTTP/3 používá rámování s explicitní délkou, přičemž parsování je nezávislé na hranicích dělení paketů na transportní vrstvě:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Různá call_id v rámci stejné dávky se zapisují zpět v pořadí skutečného dokončení; streamovací rozhraní na straně serveru pro stejné call_id postupně odešle několik rámců StreamItem a nakonec odešle StreamEnd nebo chybový rámec. Když je call_id 0, označuje chybu rámce na úrovni dávky, například selhání dekódování celé dávky nebo překročení limitu počtu či velikosti.

### Definice stavových kódů

Podkladová vrstva používá u8 k vyjádření stavu jednotlivého volání; rámec rezervuje následující významy:

- Ok: unární volání bylo úspěšné, užitečné zatížení tvoří bajty návratové hodnoty kódované pomocí icode
- StreamItem: streamovací odeslání jednoho datového záznamu, užitečné zatížení tvoří bajty typu záznamu kódované pomocí icode
- StreamEnd: normální ukončení streamovacího odesílání, užitečné zatížení je prázdné
- Err: chyba vrácená obchodní vrstvou, užitečné zatížení tvoří bajty typu chyby rozhraní kódované pomocí icode
- Captcha: vyžaduje ověření člověka, užitečné zatížení tvoří volitelná data výzvy ověřovacího kódu
- NeedSignin: uživatel není přihlášen nebo přihlášení vypršelo
- NoPermission: nedostatečná oprávnění
- RateLimit: aktivováno omezení rychlosti
- MissFunc: číslo funkce neexistuje nebo bylo vyřazeno
- ArgsInvalid: dekódování těla požadavku, vstupních parametrů nebo hlavičky požadavku s ověřovacím kódem selhalo
- BatchLimit: počet volání v jedné dávce nebo velikost užitečného zatížení překročily limit
- Internal: neočekávaná interní chyba na straně serveru
- MiddlewareErr: middleware požadavek odmítl nebo jeho provedení selhalo

### Mechanismus opakovaného odeslání ověřovacího kódu

Když několik souběžných podvolání současně vyvolá Captcha, front-end neslučuje dialog ověřovacího kódu, ale pro každé call_id samostatně spustí uživatelem registrovanou asynchronní funkci ověřovacího kódu; po získání pověření samostatně znovu odešle jeden požadavek PUT a prostřednictvím HTTP hlavičky c přenese pověření base64url přímo na server.

## Generování kódu a inkrementální vývoj

### Skenování a parametry příkazu

Nástroj příkazového řádku parsuje parametry na základě clap_args a skenuje veřejné moduly a funkce v zadaném adresáři zdrojových kódů:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicí parametr: cesta k adresáři zdrojových kódů Rust API (obsahuje mod.rs nebo lib.rs)
- --rs: výstupní adresář pro generované Rust výčty, vazby směrování a distributory
- --js：výstupní adresář pro generované frontendové kódy, funkce rozhraní a deklarace typů
- --runtime：cesta, ze které se v generovaném kódu importuje frontendový runtime; výchozí hodnota: ./_.js
- --icode-pkg：název základního runtime balíčku icode importovaného v generovaném kódu; výchozí hodnota: @i18n.site/icode
- --bigint-type：mapuje zadaná aliasová jména typů na kódování/dekódování BigInt (u64n nebo i64n); podporuje oddělování čárkami i opakované zadání

### Generování stabilních inkrementálních enumerací a struktur vstupních parametrů

Při každém skenování se nejprve načtou již existující generované soubory a původní čísla se zarovnají podle úplných názvů funkcí. Nově přidané funkce dostanou navazující čísla; odstraněné funkce zůstanou v komentářích jako zástupná místa pro svá čísla, která se již nikdy nevyužijí. Pokud bude později obnovená funkce mít stejný název, použije se původní číslo, čímž se zajistí kompatibilita protokolů mezi předchozími a následujícími verzemi během postupného nasazování a hot restartů:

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

Vstupní parametry obchodních funkcí s výjimkou parametrů frameworku se zpracovávají automaticky podle následujících pravidel:

- Při nulových obchodních parametrech se odešle prázdné tělo a žádná dodatečná struktura se nevygeneruje.
- Je-li jediný obchodní parametr již vlastní strukturou, použije se tato struktura přímo.
- Jednotlivé skalární, kontejnerové nebo enumerativní vstupní parametry i funkce s více parametry vedou k automatickému vytvoření skryté struktury vstupních parametrů v generovaném souboru. Tato struktura obsahuje závěrečné poznámky s metadaty icode, což umožňuje později přidávat volitelné parametry na konec, aniž by byla narušena kompatibilita se starými klienty.
- Pokud obchodní funkce přijímá parametry jako &str nebo &[u8], vygenerovaná struktura vstupních parametrů automaticky obsahuje parametry životního cyklu a při dekódování přebírá data z vyrovnávací paměti žádosti pomocí nulového kopírování. Souvislé Option parametry na konci se automaticky doplňují značkami výchozích hodnot icode.

### Sledování dosažitelnosti typů a jejich ověřování

Skener vychází z kořenových typů rozhraní exponovaných jednotlivými routy a postupně sleduje vlastní struktury, enumerace a aliasy typů odkazované mezi moduly a pracovními prostory prostřednictvím vstupních parametrů, návratových hodnot, položek StreamTx a obchodních chyb:

- Generují se pouze typy, které jsou z rozhraní skutečně dosažitelné; interní soukromé datové struktury se frontendu neodevzdávají.
- Generické struktury se rozbalí do konkrétních instancí podle skutečných argumentů rozhraní; aliasy typu se automaticky mapují průchodně.
- Synchronizují se atributy skip a konstantní default u polí; pokud výchozí hodnota obsahuje složité výrazy, které nelze vyhodnotit ve statické fázi, skenování vygeneruje chybu.
- Pro celočíselné typy vyžadující plnou šedesát čtyři bitovou přesnost umožňuje --bigint-type mapovat zadaná aliasová jména na kódování/dekódování BigInt, čímž se předejde ztrátě přesnosti při použití dvojitě přesných plovoucích čísel v prohlížeči.
- Jestliže některý dosažitelný vlastní typ nemá odvozené Encode nebo Decode pro icode, skenování okamžitě určí jeho cestu v souboru a vygeneruje chybu.

### Struktura výstupů JS a přenos komentářů

Generování frontendového kódu je založeno na stylu statické kompilace z [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) a realizováno čistě v Rustu, bez závislosti na hostitelském runtime Node nebo Bun:

- Struktury a tuple se nadále vyjadřují pomocí kompaktních polohových polí; opakovaně používané nativní kombinery se během kompilace přesunou do sdílených souborů _e.js a _d.js. Typy se stejným podpisem se automaticky znovu exportují a znovu používají, což umožňuje balíčkovači podle potřeby provádět dead-code elimination.
- Pro struktury se současně generují konstantní objekty indexů polí, které umožňují jak destrukci pomocí polí, tak přístup k polím podle názvu prostřednictvím konstantních indexů, aniž by vznikaly žádné obalové objekty.
- Enumerace bez těles se generují jako pojmenované objekty s celočíselnými konstantami; enumerace s tělesy jako disjunktivní typy tvořené tuple. Enumerace a struktury obchodních chyb se automaticky propojují s odpovídajícími dekódovači chyb daného volání.
- Každý soubor rozhraní importuje z ./_.js základní primitiva volání a automaticky je propojuje s číslem funkce, kodérem vstupních parametrů, dekódérem výstupních parametrů a dekódéčem chyb.
- Současně se vytvářejí kompletní deklarativní soubory .d.ts, které pomocí pojmenovaných tuple v TypeScriptu zachovávají všechny názvy polí, typy konstantních indexů polí a definice variant enumerací.
- Dokumentační komentáře z kódu Rustu se extrahují a automaticky přenášejí do příslušných funkcí, parametrů, struktur, polí a variant enumerací v generovaných souborech .js a .d.ts.

## Ergonomie frontendu

### Konfigurace runtime

Frontendový runtime ./_.js exportuje State, StatusError a následující háčky pro konfiguraci prostředí:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Nastavte základní adresu rozhraní nebo prefix routy
setBase('/api')

// Volitelně: upravte horní limit slučování (výchoze maximálně 64 položek a 256 KiB na dávku)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Zaregistrujte logiku asynchronního vyskakovacího okna s ověřovacím kódem; každé spuštění se volá samostatně a nezkombinuje se s ostatními
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Zaregistrujte háček pro globální kódy stavu; návratová hodnota může sloužit k odhlášení odběru
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Obchodní volání a automatické slučování

Generované frontendové funkce se chovají stejně jako běžné asynchronní funkce. Runtime udržuje frontu čekajících výzev podle rout a umožňuje prostřednictvím volitelného posledního parametru předat signal a headers:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Volání směřující na stejnou rutu během stejného smyčce událostí se prostřednictvím mikroúloh automaticky sloučí do jediného požadavku PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Polí lze přístupovat pomocí destrukce nebo konstantních indexů struktur, bez dodatečných obalových objektů
const [uid, name] = user
console.log(uid, name, user[User.name])

// Silně typizované obchodní chyby se automaticky dekódují a poté vyvolají
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Špatné heslo')
  }
}

// Streamované odesílání ze strany serveru vrací AsyncIterable a podporuje aktivní přerušení pomocí AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Ahoj', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Pravidla slučování a přímého odesílání:

- Jednotlivá volání směřující na stejnou rutu se přidají do fronty a při vložení první položky se spustí mikroúloha, která je hromadně odešle. Jakmile počet položek ve frontě nebo počet zakódovaných bajtů dosáhne stanoveného limitu, odešlou se okamžitě.
- Pokusy o opětovné volání s požadavkovou hlavičkou ověření c, příliš velká těla překračující limit bajtů na jednu dávku a streamovaná volání ze strany serveru automaticky obcházejí frontu slučování a samostatně odesílají požadavky PUT. Tím se zabrání nechtěnému přerušení krátkých volání v téže dávce při zrušení streamovaného požadavku na frontendu.

## Dynamická mezipaměť certifikátů

Pro scénáře TLS a QUIC s více doménami nabízí rozhraní pro načítání certifikátů a bezblokovou mezipaměť na jednom jádře:

- Oddělená adaptace úložiště: hio_cert_trait::CertLoader nevyžaduje omezení Send a může přímo spravovat vlákno-lokální pool spojení. load přijímá volitelné SNI (při absenci SNI může vrátit CertScope::Default) a podporuje rozsahy Exact i Wildcard.
- Souběžné slučování a vyhazování: hio_cert::CertStore sdílí data prostřednictvím Rc na jednom jádře. Souběžně příchozí chladná načtení stejné domény se sloučí do jediného získání z původního zdroje a řídí se časovým limitem. Podporuje strategie vyhazování S3-FIFO a LRU, negativní mezipaměť prázdných výsledků i chyb a periodické čištění na pozadí.
- Bezpečné odstranění po uplynutí platnosti: při zjištění, že certifikát vypršel, se do CertLoader::remove předá ExpiredCert obsahující otisk SHA-256 listového certifikátu, aby se v situacích souběžného obnovování zabránilo omylem odstranění nového certifikátu.
- Opakované použití napříč protokoly: stejný CertStore prostřednictvím resolve_tcp a resolve_quic generuje a ukládá do mezipaměti konfigurace serveru TCP a QUIC podle nastavených seznamů ALPN a implementuje rozhraní SniResolve pro přímé propojení s handshakem TLS.

## Slušné ukončení a restart bez přerušení

### Signál vypnutí a vyprázdnění spojení

Server prostřednictvím hio_signal::ShutdownFlag (Server::with_shutdown_flag nebo rozhraní Server::with_ctrl_c) naslouchá signálům přerušení a ukončení:

- Po přijetí signálu okamžitě přestane přijímat nová spojení, probudí nečinná dlouhodobá spojení a uzavře je; současně aktivním spojením HTTP/2 a HTTP/3 odešle rámec GOAWAY s oznámením o migraci klientů.
- Počká, až se rozpracované požadavky a aktivní proudy přirozeně dokončí během okna drain_timeout; po uplynutí limitu řádně uvolní zbývající spojení a ukončí proces.

### Plynulý restart v Linuxu ve spolupráci se systemd

Pro architekturu s nezávislými eventovými smyčkami na každé jádro v Linuxu zajišťují hio_restart a hio_quic_dcid společně plynulý restart bez ztráty paketů:

- Rozdělování v jádru a migrace TCP: jednotlivá pracovní jádra naslouchají portu prostřednictvím SO_REUSEPORT; v Linuxu KernelRouter vytvoří sdílenou mapovací tabulku a namontuje BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Po připravení nové instance se přepne generace active_gen, čímž nová spojení směřují do nového procesu; společně s net.ipv4.tcp_migrate_req se migrují handshaky, které ještě nebyly přijaty acceptem.
- Směrování QUIC na základě DCID: server QUIC zakóduje do identifikátoru cílového spojení DcidRoute magické číslo verze, číslo generace a číslo pracovního jádra. Během okna aktualizace eBPF program doručí handshaky s dlouhou hlavičkou nové generaci a datové pakety s krátkou hlavičkou nesoucí starou generaci odešle zpět do odpovídajícího jádra starého procesu; starý proces přitom odešle HTTP/3 GOAWAY a navede klienty k migraci.
- Postup ve spolupráci se systemd: servisní jednotka používá režim Type=notify, přičemž SdNotify oznamuje do systemd stavy Ready, Reloading a Stopping; prostřednictvím Unix doménového soketu předá popisovače souborů mapovací tabulky BPF a teprve poté upozorní starou instanci na prázdnění.
- Záložní postup pro vývojové stroje a omezená prostředí: v macOS nebo v prostředích bez oprávnění CAP_BPF / CAP_NET_ADMIN se automaticky přepne na předání popisovače souboru naslouchadla prostřednictvím SCM_RIGHTS v Unix doménovém soketu (handoff_listener) a na dokončení prázdnění spojení pomocí GOAWAY.
