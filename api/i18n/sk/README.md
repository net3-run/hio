# hio_api

Jednotný rámec pre HTTP (HTTP/1.1, HTTP/2, HTTP/3), dynamickú vyrovnávaciu pamäť certifikátov a streamové dávkovanie založený na asynchrónnom runtime s vlákno-lokálnymi kontextmi hio a kolónkovom binárnom kódovaní/dekódovaní [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Všetky požiadavky RPC používajú jednotne metódu PUT; vstup, výstup aj obchodné chyby sa kódujú pomocou icode. Jedna požiadavka podporuje viac súbežných volaní a streamové doručovanie zo strany servera. Na základe čistých dohôd a bez makier sa automaticky generuje inkrementálny výčet a modul volaní pre prehliadač.

## Ciele návrhu

- Jednotný viaceroprotokolový server: predvolne poskytuje HTTP/1.1 a podľa potreby umožňuje TLS, HTTP/2 aj vlastné QUIC a HTTP/3, pričom navonok vystavuje konzistentnú abstrakciu smerovania a streamových odpovedí.
- Vlákno-lokálna architektúra bez zámkov: pokračuje v modeli hio, v ktorom má každé jadro vlastnú slučku udalostí; na horúcej ceste sa nevyužívajú zámoky medzi jadrami, atomické operácie ani dynamické rozdeľovanie a balenie. Reťazce middleware sa počas kompilácie normalizujú na jediný stav.
- Dávkovanie po skupinách a viaceré streamy: na smerovanie možno pripojiť nezávislé middleware. Súbežné volania na rovnakom smerovaní sa zbalia do jediného odoslaného PUT; server ich vykoná súbežne a odpovede odošle späť v poradí dokončenia pomocou explicitne rozdelenej streamovej komunikácie. Zároveň podporuje nepretržité doručovanie zo strany servera pri jednom volaní.
- Mechanizmus bariéry zápisu hlavičiek: generátor kódu počas kompilácie skenuje podpisy rozhraní a zisťuje, či obsahujú SetCookie alebo SetHeader, pričom generuje RpcHandler::writes_head. Server odloží odoslanie hlavičiek odpovede až do ukončenia všetkých volaní zapisujúcich hlavičky; keď sú všetky pripravené, odošle ich hromadne a obnoví streamový výstup.
- Jednojádrová vyrovnávacia pamäť certifikátov bez zámkov: certifikáty sa načítavajú podľa potreby na základe SNI a spájajú sa pre súbežné požiadavky. Podporuje sa zdieľanie zástupných znakov a volanie po uplynutí platnosti. Rovnaká inštancia vyrovnávacej pamäte poskytuje konfigurácie servera TCP a QUIC podľa ALPN.
- Generovanie kódu na základe čistých dohôd bez makier: pomocou analyzátora syntaxe Rustu sa skenujú dohodnuté priečinky a verejné asynchrónne funkcie. Inkrementálne sa udržiava výčet funkcií a distribučný mechanizmus, v ktorých sa čísla nikdy neopakujú. Zároveň sa podľa [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generujú JS moduly s odstraňovaním nepoužívaného kódu a úplné deklarácie typov.
- Bezdotykové automatické zbalenie do dávok a opakovanie overenia: počas prevádzky v prehliadači mikroúlohy podľa smerovania automaticky zoskupujú operácie; nezávislé streamové volania na strane servera možno odoslať samostatne a zrušiť. Pri kódovom stave požiadavky na overenie sa vyskakovacie okná nezbalujú; jednotlivé volania sa odosielajú nanovo nezávisle a overovacie údaje sa prenášajú späť v hlavičkách požiadavky.
- Reštartovanie bez prerušenia a elegantné ukončenie: integrovaný mechanizmus ShutdownFlag zabezpečí vyprázdnenie čakajúcich operácií pri ukončení. Pre Linux sa poskytuje proces horúceho reštartovania bez straty paketov v spolupráci so systemd, ktorý zahŕňa migráciu TCP a smerovanie v jadre QUIC založené na kódovaní DCID.

## Rozdelenie modulov

Priečinok api obsahuje iba nadradené komponenty RPC:

- api/core (hio_api_core): jadro streamového dávkovania založené na icode; definuje explicitné rozdeľovanie odpovedí na rámce, kód stavu State, kontext požiadavky Ctx a čítanie atribútov, vyrovnávaciu pamäť extraktorov v rámci jednej dávky, bariéru zápisu hlavičiek RpcHandler::writes_head a StreamTx.
- api/cookie (hio_api_cookie): middleware pre zariadeniové súbory cookie a extraktor DeviceId. Jednotlivé súbory i Cookie nesú identifikátor pevnej dĺžky a dátum vydania.
- api/captcha (hio_api_captcha): extraktor overovacích údajov na opätovné vyskúšanie; dekóduje bezprídavný base64url z hlavičky c.
- api/gen (hio_api_gen / hio-api-gen): príkazový nástroj na skenovanie syntaxe Rustu a generovanie kódu. Pomocou clap_args analyzuje parametre a vytvára stabilný inkrementálny výčet Func, serverový distribučný mechanizmus, frontendové moduly kódovania a dekodovania a deklarácie typov.
- api/js: časť prevádzky v prehliadači v súbore _.js; poskytuje front mikroúloh s automatickým zbalením, analýzu streamových rámcov, nezávislé opakovanie overenia a závesné body pre kódy stavu.

## Ergonómia backendu

### Definície rozhraní na základe čistých dohôd bez makier

Podľa dohodnutého usporiadania priečinkov v [hpc](https://github.com/i18n-site/hpc) sa verejné podmoduly v koreňovom priečinku skenujú a priraďujú k príslušným skupinám smerovania. Verejné asynchrónne funkcie v podmoduloch sa priamo vystavujú ako rozhrania; nad obchodnými funkciami nie je potrebné uvádzať procesné makrá.

Priraďovanie priečinkov je napríklad takéto:

- pub mod pub_api v súbore api/mod.rs sa vystaví ako modul smerovania gen::pub_api
- pub async fn signin v súbore api/auth.rs sa vystaví ako rozhranie v tejto skupine

Parametre sa počas analýzy syntaxe automaticky rozlišujú podľa typu:

- Primitívy a rukoväť rámca vrátane &Ctx, SetCookie, SetHeader a StreamTx sa nezaraďujú do zoznamu parametrov frontendu.
- Extraktory sa jednotne deklarujú pomocou Ext, napríklad Ext(user): Ext<AuthUser>; obchodné typy sa uvádzajú v úplnej ceste, napríklad Ext<hio_srv_mw::Ip> alebo Ext<hio_api_cookie::DeviceId>, pričom ich automaticky extrahuje kontext servera.
- Všetky ostatné parametre sa v deklarovanom poradí mapujú na vstupné parametre frontendového volania a celé sa prenášajú v kódovaní icode.

Príklad zápisu obchodnej funkcie:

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

// Jednoargumentové volanie: ak nie je potrebný vlastný typ chyby, druhý generický parameter sa vynechá
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Vlastný extraktor a silno typizovaná obchodná chyba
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

// Rozhranie zapisujúce hlavičky odpovede: ak podpis obsahuje SetCookie alebo SetHeader, generovaný kód označí writes_head hodnotou true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Vrátanie kódu stavu požiadavky na overenie s voliteľnou náložou challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Obchodné chyby sa pomocou ? automaticky prevádzajú na silno typizované chybové rámce
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Streamové doručovanie zo strany servera: položky sa nepretržite odosielajú pomocou StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Ak klient preruší spojenie, send vráti chybu; funkcia okamžite ukončí spracovanie a uvoľní nadradenú úlohu
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extraktory a vyrovnávacia pamäť v rámci dávky

Súbežné volania v rámci rovnakej dávky zdieľajú kontext požiadavky Ctx. Po implementácii Extract pre vlastný extraktor sa tento extraktor v rámci rovnakej dávky uloží do vlákno-lokálneho kontextu podľa TypeId, čím sa zabráni opakovanému zisťovaniu prihlasovacieho stavu alebo databázy pri viacerých súbežných podvolaniach.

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
      // Priame ukončenie aktuálneho podvolania pomocou kódového stavu rámca
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Bariéra zápisu hlavičiek a súbežné vykonávanie

Hlavičky HTTP odpovede sa musia odoslať pred prvým rámcom tela odpovede; inak server už nebude môcť odoslať Set-Cookie.

Generátor kódu na základe podpisu obchodných funkcií vytvorí RpcHandler::writes_head(&self, func_id: u32) -> bool. Server podľa toho, či daná dávka obsahuje volania zapisujúce hlavičky, prepne režim výstupu:

- Ak bežná dávka neobsahuje rozhrania zapisujúce hlavičky, vonkajšie middleware po napísaní hlavičiek okamžite odošle hlavičky HTTP odpovede a podvolania sa vykonajú súbežne; rámce sa odošlú späť v poradí dokončenia.
- Ak dávka obsahuje rozhrania na zápis hlavičky, všetky podvolania sa naďalej spúšťajú súčasne a súbežne, no odoslanie hlavičiek HTTP odpovede sa odloží, kým sa všetky rozhrania na zápis hlavičky nedokončia. Rámce bežných volaní, ktoré sa dokončia skôr, sa dočasne ukladajú do pamäťového vyrovnávacieho záchytu; po dokončení alebo predčasnom ukončení posledného rozhrania na zápis hlavičky sa hlavičky odpovede zlúčia a okamžite odošlú, po čom sa záchyt vyprázdni a obnoví sa priame prúdové výstupné odosielanie.

### Smerovanie, middleware a spúšťanie

Smerovanie využíva reťazové zostavovanie pomocou generických typov a umožňuje súbežné používanie bežného smerovania HTTP aj skupinového dávkového smerovania. Všetky trasy a middleware sa kombinujú monomorfizáciou v čase kompilácie, takže nehrozia náklady na dynamické rozdeľovanie. Vrstvy sa obkladajú odvnútra navonok podľa poradia registrácie; neskôr zaregistrované vrstvy sa nachádzajú vo vonkajších vrstvách a prijímajú požiadavky ako prvé.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Verejná skupina: pripojenie middleware identifikátora zariadenia cez cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Skupina autorizácie: podľa potreby pripojenie samostatného middleware a následné začlenenie do hlavnej trasy
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Bežné trasy HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Verejné middleware vonkajšej vrstvy
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin cookie zariadenia vyžaduje explicitné povolenie poverení
        .with_credential(true)
        // Hlavička na opätovné vyskúšanie overovacieho kódu musí byť explicitne povolená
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

Podkladový hio_srv::Server poskytuje explicitné vstupné body na spustenie Server::on(core, addr) a Server::with_listener(listener); po aktivácii funkcie h3 možno pomocou with_alt_svc a serve_h3(app, h3_cfg) na tom istom porte súčasne obsluhovať HTTP/1.1, HTTP/2 a HTTP/3, pričom sa zdieľa rovnaká sada trás, middleware a príznak ukončenia.

### Middleware a nástroje pre požiadavky

Na základe [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) a [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) boli vytvorené vlákno-lokálne middleware a extraktory. Cookie zariadenia poskytuje `hio_api_cookie`, všeobecné HTTP middleware poskytuje `hio_srv_mw` a poverenia overovacieho kódu poskytuje `hio_api_captcha`:

- CookieI: používa sa iba jedno i cookie, ktorého hodnota pozostáva zo šestnásťbytového identifikátora zariadenia a štvorznakového pevného dátumu vydania; ak chýba alebo je neplatné, vygenerujú sa náhodné bajty, zakódujú sa do base64url a odošlú sa s atribútmi HttpOnly, Secure, Path=/ a Partitioned a s maximálnou platnosťou štyristo dní.
- Automatické predĺženie: ak dátum vydania prekročí predvolené približne dvanásťdňové obdobie predĺženia alebo je v budúcnosti, odošle sa rovnaké i a dátum vydania sa aktualizuje; pri požiadavkách v rámci tohto obdobia sa hlavička odpovede nezapisuje. Okrajový proxy server používa prvých 22 znakov ako stabilný smerovacie kľúč.
- Stratégia domény: predvolene sa používa CookieDomain::AUTO_TLD, ktorá z poľa Host požiadavky extrahuje poslednú doménovú značku (počet značiek možno upraviť pomocou with_tld_level); podporuje sa aj CookieDomain::fixed na určenie pevnej domény alebo CookieDomain::HOST_ONLY, ktorá platí iba pre aktuálny Host.
- RealIp: predvolene nedôveruje hlavičkám požiadaviek od proxy serverov; po zavolaní .trusted() sa skutočná adresa klienta analyzuje v prioritnom poradí CF-Connecting-IP, X-Real-IP a X-Forwarded-For. Ak sa nenájde alebo dôvera nie je povolená, použije sa adresa vzdialeného konca spojenia.
- CaptchaToken: prečíta base64url poverenie overovacieho kódu z hlavičky c požiadavky na opätovné vyskúšanie a vloží ho do kontextu, aby ho rozhranie mohlo overiť.
- Cors: podporuje CorsOrigin::Any, CorsOrigin::Echo a CorsOrigin::Fixed a automaticky zachytí predbežnú požiadavku OPTIONS a vráti 204; predvolene povoľuje iba content-type, pričom hlavička overovacieho kódu sa pridá pomocou allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: v štádiu middleware overí hornú hranicu dĺžky tela požiadavky v bajtoch; pri prekročení vráti 413 Payload Too Large.
- TraceLog: ak je povolený príslušný cieľ denníka Info, zaznamená metódu, cestu, kód stavu, adresu vzdialeného konca a trvanie v mikrosekundách pri každej požiadavke.

## Liniový protokol a kódy stavu

### Rámcovanie požiadaviek a odpovedí

Metóda požiadavky je pevne nastavená na PUT a telom požiadavky je jediný CallLi zakódovaný pomocou icode:

- id_li: zoznam poradových čísel volaní; v rámci rovnakej dávky sa žiadne poradové číslo neopakuje
- func_li: zoznam čísel enumerácií funkcií
- arg_li: zoznam bajtov zakódovaných pomocou icode, ktoré zodpovedajú vstupným argumentom

Odpoveď vráti stav HTTP 200 a v rámci toku DATA protokolov HTTP/1.1 s Transfer-Encoding: chunked alebo HTTP/2 a HTTP/3 sa používa rámcovanie s explicitnou dĺžkou; analýza je nezávislá od hraníc segmentácie na transportnej vrstve:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

V rámci rovnakej dávky sa rôzne call_id zapisujú späť podľa skutočného poradia dokončenia; prúdové rozhranie servera odošle pre rovnaké call_id viac súčasných rámcov StreamItem a nakoniec odošle StreamEnd alebo rámec chyby. Ak je call_id rovné 0, znamená to chybu na úrovni dávky, napríklad zlyhanie dekodovania celej dávky alebo prekročenie limitu počtu volaní či objemu dát.

### Definície kódov stavu

Podkladová vrstva používa u8 na označenie stavu jednotlivého volania; rámec rezervuje tieto významy:

- Ok: jednotkové volanie bolo úspešné; náplňou sú bajty návratovej hodnoty zakódované pomocou icode
- StreamItem: prúdové odoslanie jedného záznamu; náplňou sú bajty typu záznamu zakódované pomocou icode
- StreamEnd: normálne ukončenie prúdového odosielania; náplň je prázdna
- Err: aplikačná vrstva vrátila chybu; náplňou sú bajty typu chyby rozhrania zakódované pomocou icode
- Captcha: je potrebné overenie, že používateľ nie je robot; náplňou sú voliteľné údaje výzvy overovacieho kódu
- NeedSignin: používateľ nie je prihlásený alebo jeho prihlásenie neplatí
- NoPermission: nedostatočné oprávnenia
- RateLimit: bol prekročený limit rýchlosti
- MissFunc: číslo funkcie neexistuje alebo bola deaktivovaná
- ArgsInvalid: zlyhalo dekodovanie tela požiadavky, vstupných argumentov alebo hlavičky požiadavky s overovacím kódom
- BatchLimit: prekročený bol horný limit počtu volaní alebo objemu náplne v jednej dávke
- Internal: neočakávaná interná chyba servera
- MiddlewareErr: middleware požiadavku odmietlo alebo sa jej vykonanie zlyhalo

### Mechanizmus opätovného vyskúšania overovacieho kódu

Keď viaceré súbežné podvolania súčasne spustia Captcha, front-end nezlučuje okná s overovacím kódom, ale pre každé call_id samostatne spustí používateľom zaregistrovanú asynchrónnu funkciu overovacieho kódu. Po získaní poverení sa samostatne odošle ďalšia požiadavka PUT a poverenie zakódované do base64url sa prenesie do servera prostredníctvom hlavičky c požiadavky HTTP.

## Generovanie kódu a postupný vývoj

### Skenovanie a parametre príkazu

Nástroj príkazového riadka analyzuje parametre pomocou clap_args a skenuje verejné moduly a funkcie v zadanom adresári so zdrojovým kódom:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Polohový parameter: cesta do adresára so zdrojovým kódom API v Rustu (obsahuje mod.rs alebo lib.rs)
- --rs: výstupný adresár pre generované enumerácie Rustu, väzby trás a distribútor
- --js: výstupný adresár pre generované kódovače a dekódovače prednej strany, rozhranové funkcie a deklarácie typov
- --runtime: cesta pre import predného runtime v generovanom kóde, predvolene ./_.js
- --icode-pkg: názov balíka základného icode runtime importovaného v generovanom kóde, predvolene @i18n.site/icode
- --bigint-type: mapuje zadaný typový alias na BigInt kódovanie/dekódovanie (u64n alebo i64n), podporuje oddelenie čiarkou alebo opakovanie parametra

### Inkrementálne stabilné číslovanie enumerácií a generácia štruktúr vstupných parametrov

Pri každom skenovaní sa najprv načítajú existujúce generované súbory a zarovnajú sa s pôvodným číslovaním podľa plného mena funkcie; novým funkciám sa prideličí ďalšie číslo, odstránené funkcie si v komentári zachovávajú číslo ako rezerva a nikdy sa neužijú opätovne, ak sa neskôr obnoví funkcia s rovnakým menom, pokračuje sa s pôvodným číslom, čím sa zabezpečí protokolová kompatibilita medzi verziami počas šedej publikácie a horúceho reštartu:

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

Vstupné parametre obchodných funkcií okrem parametrov rámca sa automaticky spracujú podľa nasledujúcich pravidiel:

- Pri nulových obchodných parametroch sa priamo pošle prázdna záťaž, bez dodatočnej generácie štruktúry.
- Ak jediný obchodný parameter je už vlastná štruktúra, táto sa priamo opäť využije.
- Samotný skalár, kontajner alebo enumerácia vstupného parametra, ako aj funkcie s viacerými parametrami, automaticky syntetizujú skrytú vstupnú štruktúru v generovanom súbore, čím prenesú icode metadata zápatie, čo uľahčí neskore pridávanie voliteľných parametrov na konci bez narušenia kompatibilitu starších klientov.
- Ak obchodná funkcia prijíma parametre ako &str alebo &[u8], generovaná vstupná štruktúra automaticky nesie parameter životného cyklu a dekóduje z požiadavkovej bufery s nulovým kopírovaním; po sebe idúce Option parametre na konci automaticky dostanú icode značku predvolenej hodnoty.

### Sledovanie a overenie dosiahnuteľnosti typov

Skenátor začína od koreňových typov rozhraní exponovaných jednotlivými routingmi a sleduje po vstupných parametroch, návratových hodnotách, položkách StreamTx a obchodných chybách vlastné štruktúry, enumerácie a typové aliasy referované cez moduly a workspace:

- Generujú sa len typy skutočne dosiahnuteľné rozhraním, vnútorné súkromné dátové štruktúry nie sú exponované prednej strane.
- Generické štruktúry sa podľa skutočných parametrov rozhrania monomorfizujú; typové aliasy sa automaticky prezerajú a mapujú.
- Synchronizuje atribúty skip a konštantný default na poliach; ak predvolená hodnota obsahuje komplexný výraz, ktorý nemožno vyhodnotiť na statickej strane, počas skenovania sa vygeneruje chyba.
- Pre celočíselné typy vyžadujúce plnú šesťdesiatštvorbitovú presnosť sa podporuje mapovanie zadaného aliasu na BigInt kódovanie/dekódovanie prostredníctvom --bigint-type, čím sa predíde strate presnosti dvojpresnej plavúcej čiarky v prehliadači.
- Ak dosiahnuteľný vlastný typ chýba odvodenie Encode alebo Decode icode, fáza skenovania priamo identifikuje cestu súboru a vygeneruje chybu.

### Štruktúra JS artefaktov a priamy prenos komentárov

Zohľadnením statického kompilačného štýlu [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) je generovanie kódu prednej strany implementované v čistom Ruste bez potreby hostiteľského runtime Node alebo Bun:

- Štruktúry a tuples pokračujú v kompaktnom pozičnom vyjadrení poli, v kompilačnej fáze sa opakované pôvodné kompozitory extrahujú do zdieľaných _e.js a _d.js, typy s rovnakým podpisom sa automaticky opäť exportujú na opätovné použitie, v kombinácii s trešovaním podľa potreby balíkom.
- Pre štruktúry sa synchronne generuje objekt s konštantami indexov polí, čo umožňuje nielen deštrukciu poľa, ale aj prístup k polom podľa mena cez indexové konštanty bez akéhokoľvek overheadu obalenia objektom.
- Enumerácie bez záťaže generujú pomenovaný objekt s celočíselnými konštantami, enumerácie so záťažou generujú identifikovateľné zjednotenie tuples, obchodné chybové enumerácie a štruktúry sa automaticky viažu na dekódovač chýb príslušného volania.
- Každý rozhranový súbor importuje základné prímí volania z ./_.js, automaticky viaže číslo funkcie, kódovač vstupných parametrov, dekódovač výstupných parametrov a dekódovač chýb.
- Synchronne produkuje kompletný deklaračný súbor .d.ts, využívajúc pomenované tuples TypeScript na zachovanie všetkých mien polí, typov indexových konštánt a definícií variánt enumerácie.
- Extrahuje dokumentačné komentáre zo zdrojového Rust kódu a automaticky ich prenáša na funkcie, parametre, štruktúry, polia a variants enumerácií v generovaných .js a .d.ts.

## Ergonómia prednej strany

### Konfigurácia runtime

Predný runtime ./_.js exportuje State, StatusError a nasledujúce konfiguracie prostredia:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Nastavenie základnej adresy rozhrania alebo prefixu routingu
setBase('/api')

// Voliteľné: úprava horného limitu batchovania (predvolene maximálne 64 položiek a 256 KiB na jednu dávku)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrácia asynchrónnej logiky okna s overovacím kódom, každé vyvolanie je samostatné volanie, nespájajú sa
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrácia globálnej háčky stavového kódu, návratová hodnota slúži na zrušenie odoberania
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Obchodné volania a automatické batchovanie

Generované funkcie prednej strany sú identické bežným asynchrónnym funkciám, runtime udržiava čakací zoznam požiadaviek podľa routingu a podporuje prenos signal a headers cez voliteľný koncový parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Volania do rovnakého routingu v rámci toho istého udalostného cyklu sa cez mikroúlohy automaticky zlúčia do jedného PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Prístup k polom cez deštrukciu alebo indexové konštanty štruktúry, bez dodatočných obalovacích objektov
const [uid, name] = user
console.log(uid, name, user[User.name])

// Silné typované obchodné chyby sa po dekodovaní automaticky vyhodujú
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Chybné heslo')
  }
}

// Server-side stream push vráti AsyncIterable, podporuje proaktívne prerušenie cez AbortSignal
const ac = new AbortController()
for await (const chunk of complete('ahoj', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Pravidlá batchovania a priameho odoslania:

- Monádne volania do rovnakého routingu sa zaradia a pri pridaní prvej položky sa naplánuje mikroúloha na jednotné vypustenie; keď počet položiek v zozname alebo kódovaných bajtov dosiahne limit, okamžite sa odoslede predčasne.
- Retry volania s hlavičkou overovacieho kódu c, prebytočná záťaž presahujúca limit jedného batchu v bajtoch a server-side stream volania automaticky obejdú batchovací zoznam a samostatne spustia PUT požiadavku, aby sa pri zrušení streamovej požiadavky prednou stranou nepretrhli krátky volania v rovnakom batchi.

## Dynamická cache certifikátov

Pre scenáre s viacerými doménami TLS a QUIC poskytuje zmluvu načítania certifikátov a jednovjadrovú bezzámkovú cache:

- Dekopované úložné prispôsobenie: hio_cert_trait::CertLoader nevyžaduje constraint Send, na spodnej úrovni môže držať thread-localoconn pool; load prijíma voliteľné SNI (bez SNI sa môže vrátiť CertScope::Default), a podporuje rozsahy Exact a Wildcard.
- Súbežné spŕahovanie a eliminácia: hio_cert::CertStore sa zdieľa cez jednovjadrové Rc, súbežný príchod na rovnakú domain studený load sa zlúči do jedného spätného vyžiadania a podlieha časovému limitu; podporuje stratégie S3-FIFO a LRU, negatívnu cache prázdnych výsledkov a chýb a periodické pozadové čistenie.
- Bezpečné odstránenie expirovaných: pri zistení expirovaného certifikátu sa do CertLoader::remove prenesie ExpiredCert obsahujúci SHA-256 otcisk list certifikátu, aby sa v súbežnom obnovení neodstránil nový certifikát.
- Medziprotokolové opätovné použitie: rovnaký CertStore cez resolve_tcp a resolve_quic podľa nastaveného zoznamu ALPN generuje a cache TCP aj QUIC server konfigurácie a implementuje rozhranie SniResolve na priame napojenie TLS podávania.

## Hladké ukončenie a reštart bez prerušenia

### Signál zastavenia a vyprázdnenie pripojení

Server prostredníctvom hio_signal::ShutdownFlag (Server::with_shutdown_flag alebo rozhrania Server::with_ctrl_c) monitoruje signály prerušenia a ukončenia:

- Po prijatí signálu okamžite prestane prijímať nové pripojenia, prebudí nečinné dlhodobé pripojenia a uzavrie ich; zároveň aktívnym pripojeniam HTTP/2 a HTTP/3 odošle rámce GOAWAY, aby klientom signalizoval migráciu.
- Počká, kým sa rozpracované požiadavky a aktívne toky prirodzene dokončia počas okna drain_timeout; po vypršaní časového limitu postupne uvoľní zostávajúce pripojenia a ukončí proces.

### Horúce reštartovanie v Linuxe v spolupráci so systemd

Pre architektúru s nezávislými eventovými slučkami na každé jadro v systéme Linux zabezpečujú hio_restart a hio_quic_dcid spoločne horúce reštartovanie bez straty paketov:

- Rozdeľovanie prevádzky v jadre a migrácia TCP: jednotlivé pracovné jadrá počúvajú port pomocou SO_REUSEPORT; v systéme Linux komponent KernelRouter vytvorí zdieľanú mapovaciu tabuľku a namontuje BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Po pripravení novej inštancie sa prepne generácia active_gen, aby nové pripojenia smerovali do nového procesu; spolu s net.ipv4.tcp_migrate_req sa pritom migrujú aj handshakové spojenia, ktoré ešte neboli vybrané príkazom accept.
- Smerníkovanie QUIC na základe DCID: server QUIC zakóduje do identifikátora cieľového pripojenia DcidRoute magické číslo verzie, číslo generácie a číslo pracovného jadra. Počas obdobia aktualizácie eBPF program doručí handshakové pakety s dlhou hlavičkou novej generácii a krátko hlavičkové dátové pakety so starou generáciou odošle späť príslušnému jadru starého procesu; starý proces následne emituje HTTP/3 GOAWAY a usmerní klientov pri migrácii.
- Postup spolupráce so systemd: servisná jednotka používa režim Type=notify, pričom SdNotify oznamuje systemd stavy Ready, Reloading a Stopping. Po prepojení deskriptorov súborov mapovacej tabuľky BPF cez Unixové doménové sokety oznámi starej inštancii, aby vyprázdnila zostávajúce pripojenia.
- Záložný postup pre vývojové stroje a obmedzené prostredia: v systéme macOS alebo v prostrediach bez oprávnení CAP_BPF / CAP_NET_ADMIN sa automaticky prejde na prenos deskriptorov počúvacieho súboru pomocou Unixových doménových soketov a SCM_RIGHTS (handoff_listener), pričom sa spolu s GOAWAY dokončí vyprázdnenie pripojení.
