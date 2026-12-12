# hio_api

Jedinstveni HTTP (HTTP/1.1, HTTP/2, HTTP/3) okvir za dinamičko predmemoriranje certifikata i strujnu grupnu obradu, temeljen na hio-ovu asinkronom runtimeu s lokalnim stanjem po vlaknu i stupčastom binarnom enkodiranju/dekodiranju [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Svi RPC zahtijevi koriste PUT; ulaz, izlaz i poslovne pogreške enkodirani su pomoću icodea. Jedan zahtijev podržava višestruke konkurentne pozive i strujno slanje s poslužitelja, a putem skeniranja na temelju čiste konvencije bez makronaredbi automatski se generiraju inkrementalne enumeracije i moduli za pozive na strani preglednika.

## Ciljevi dizajna

- Jedinstveni višeprotilni poslužitelj: zadano nudi HTTP/1.1, a značajke se po potrebi uključuju za TLS, HTTP/2 te potpuno vlastiti QUIC i HTTP/3; izvana se izlaže dosljedna apstrakcija rutiranja i strujnih odgovora.
- Arhitektura bez zaključavanja s lokalnim stanjem po vlaknu: nastavlja hio-ov model u kojem svako jezgro ima isključivo svoju petlju događaja; na kritičnim putanjama ne uvode se zaključavanja između jezgara, atomarne operacije ni dinamičko distribuiranje s pakiranjem, a lanac posredničkih modula unaprijed se pojednostavljuje tijekom kompajliranja.
- Grupna obrada i višestruko strujanje: omogućuje pridruživanje zasebnih posredničkih modula na rute. Konkurentni pozivi na istoj ruti spajaju se u jedan PUT zahtijev, poslužitelj ih izvršava konkurentno, a odgovore vraća strujno, po redoslijedu dovršetka, uz eksplicitno razdvajanje na okvire. Podržano je i kontinuirano slanje s poslužitelja za pojedinačni poziv.
- Mehanizam barijere za zaglavlja: generator koda tijekom kompajliranja provjerava sadržava li potpis sučelja SetCookie ili SetHeader te generira RpcHandler::writes_head. Poslužitelj odgađa slanje zaglavlja odgovora sve dok se ne dovrše svi pozivi koji postavljaju zaglavlja, a zatim ih šalje u jednom komadu i nastavlja strujni izlaz.
- Dinamičko predmemoriranje certifikata bez zaključavanja na jednom jezgru: certifikati se po potrebi učitavaju prema SNI-ju, a konkurentni zahtijevi objedinjuju. Podržani su zajednička upotreba wildcardsa i povratni pozivi po isteku valjanosti. Ista instanca predmemorija izdvojeno izbacuje TCP i QUIC konfiguracije poslužitelja prema ALPN-u.
- Generiranje koda putem čiste konvencije bez makronaredbi: Rustovim sintaktičkim analizatorom skeniraju se konvencijski direktoriji i javne asinkrone funkcije te se inkrementalno održavaju enumeracije funkcija i distributeri s brojevima koji se nikad ne ponavljaju. U skladu s [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generiraju se JS moduli s uklonjivanjem neupotrijebljenog koda po potrebi i potpune deklaracije tipova.
- Neprimjetno automatsko grupiranje i ponovni pokušaji s CAPTCHA-om: preglednički runtime automatski grupira mikrozadatke prema ruti, dok se strujni pozivi na poslužitelju šalju zasebno i mogu otkazati. Pri statusnom kodu CAPTCHA-e prozori se ne spajaju; svaki se poziv zasebno ponavlja, a vjerodajnice se vraćaju u zaglavlju zahtijeva.
- Ponovno pokretanje bez prekida i uredno gašenje: integrirano ShutdownFlag signalno gašenje koje isprazni čekajući rad. Za Linux nudi se postupak vrućeg ponovnog pokretanja bez gubitka paketa u suradnji sa systemd-om, koji obuhvaća migraciju TCP-a i QUIC-ovo rutiranje u jezgri na temelju DCID enkodiranja.

## Podjela modula

Direktorij api sadrži samo RPC sklopove višeg razine:

- api/core (hio_api_core): jezgra za strujnu grupnu obradu na temelju icodea, koja definira eksplicitno razdvajanje odgovora na okvire, statusne kodove State, kontekst zahtijeva Ctx i čitanje atributa, predmemoriranje izvlačenja unutar iste grupe, barijeru za zaglavlja RpcHandler::writes_head te StreamTx.
- api/cookie (hio_api_cookie): posrednički modul za uređajske kolačiće i izvlačitelj DeviceIda. Jedan i Cookie nosi oznaku stalne duljine i datum izdavanja.
- api/captcha (hio_api_captcha): izvlačitelj vjerodajnica za ponovne pokušaje CAPTCHA-e, dekodira base64url bez dopune iz zaglavlja c.
- api/gen (hio_api_gen / hio-api-gen): naredbeni alat za skeniranje Rustove sintakse i generiranje koda, parsira parametre na temelju clap_args i proizvodi inkrementalnu stabilnu enumeraciju Func, distributer za poslužitelj, module za enkodiranje/dekodiranje na klijentu te deklaracije tipova.
- api/js: preglednički runtime _.js koji pruža red za automatsko grupiranje mikrozadataka, razdvajanje strujnih odgovora na okvire, zasebne ponovne pokušaje CAPTCHA-e i čučnjeve za statusne kodove.

## Ergonomija pozadinskog dijela

### Definicija sučelja putem čiste konvencije bez makronaredbi

U skladu s konvencijom direktorija iz [hpc](https://github.com/i18n-site/hpc), javni podmoduli u korijenskom direktoriju odgovaraju grupama ruta, a javne asinkrone funkcije unutar njih izravno se izlažu kao sučelja, bez potrebe za označavanjem poslovnih funkcija proceduralnim makronaredbama.

Primjerice, preslikavanje direktorija izgleda ovako:

- pub mod pub_api iz api/mod.rs izlaže se kao modul rute gen::pub_api
- pub async fn signin iz api/auth.rs izlaže se kao sučelje u toj grupi

Parametri se tijekom sintaktičkog parsiranja automatski razvrstavaju prema tipu:

- Osnovni elementi i rukovatelji okvira, uključujući &Ctx, SetCookie, SetHeader i StreamTx, ne ulaze u popis parametara na klijentu.
- Izvlačitelji se dosljedno deklariraju putem Ext, primjerice Ext(user): Ext<AuthUser>; poslovni tipovi navode se s potpunim putanjama, kao što su Ext<hio_srv_mw::Ip> i Ext<hio_api_cookie::DeviceId>, a poslužiteljski kontekst automatski ih izvlači.
- Svi ostali parametri preslikavaju se u ulazne parametre poziva na klijentu redoslijedom deklaracije, a cjelokupan se skup prenosi enkodiran pomoću icodea.

Primjer pisanja poslovne funkcije:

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

// Jednoparametarski poziv: drugi generički parametar izostavlja se kada nije potreban prilagođeni tip pogreške
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Prilagođeni izvlačitelj i tipizirana poslovna pogreška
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

// Sučelje za postavljanje odgovornih zaglavlja: ako potpis sadržava SetCookie ili SetHeader, u generiranom kodu writes_head označava se kao true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Vraća statusni kod CAPTCHA-e uz opcionalni payload challengea
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Poslovne pogreške automatski se pretvaraju u tipizirane okvire pogreške pomoću ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Strujno slanje s poslužitelja: kontinuirano šalje stavke putem StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Kada klijent prekine vezu, send vraća pogrešku; izvršavanje se odmah prekida, a nadređeni zadatak oslobađa
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Izvlačitelji i predmemoriranje unutar iste grupe

Konkurentni pozivi unutar iste grupe dijele isti kontekst zahtijeva Ctx. Nakon što prilagođeni izvlačitelj implementira Extract, pohranjuje se u lokalni kontekst vlakna prema TypeIdu unutar iste grupe, čime se sprječava da višestruki konkurentni podpozivi iznova provjeravaju status prijave ili upisuju bazu podataka.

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
      // Neposredno prekida trenutačni podpoziv pomoću statusnog koda okvira
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barijera za zaglavlja i konkurentno izvršavanje

Zaglavlja HTTP odgovora moraju se poslati prije prvog okvira tijela odgovora, inače poslužitelj više ne može poslati Set-Cookie.

Generator koda na temelju potpisa poslovne funkcije generira RpcHandler::writes_head(&self, func_id: u32) -> bool. Poslužitelj ovisno o tome sadržava li grupa pozive koji postavljaju zaglavlja mijenja način izlaza:

- Kada obična grupa ne sadržava sučelja za postavljanje zaglavlja, vanjski posrednički modul nakon postavljanja zaglavlja odmah šalje HTTP zaglavlja odgovora, a podpozivi se izvršavaju konkurentno i okvire se vraćaju po redoslijedu dovršetka.
- Kada paket sadrži sučelja za pisanje zaglavlja, svi podpozivi se i dalje pokreću istodobno i konkurentno, ali ispis HTTP zaglavlja odgovora odgađa se sve dok sva sučelja za pisanje zaglavlja ne završe. Okviri običnih poziva koji se ranije završe privremeno se čuvaju u međuspremniku u memoriji; kada se posljednje sučelje za pisanje zaglavlja završi ili prije vremena prekine, zaglavlja odgovora spajaju se i odmah šalju, nakon čega se međuspremnik ispražni i nastavlja se izravna strujna isporuka.

### Rutiranje, posrednici i pokretanje

Rutiranje koristi lančanu generičku kompoziciju te podržava istodobno postojanje običnih HTTP ruta i grupiranih paketskih ruta; sve rute i posrednici kombiniraju se u jednostruku kombinaciju tijekom kompilacije, bez troška dinamičke distribucije. Slojevi se prema redoslijedu registracije obavijaju od unutra prema vani, a kasnije registrirani slojevi nalaze se izvanjski i prvi primaju zahtjeve.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Javna grupa: montira posrednik Cookie s identifikatorom uređaja
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupa za provjdu ovlaštenja: po potrebi se mogu montirati nezavisni posrednici prije uključivanja u glavnu rutu
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Obične HTTP rute
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Javni vanjski posrednik
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Za CORS Cookie uređaja potrebno je izričito omogućiti povjerenja
        .with_credential(true)
        // Zaglavlje za ponovni pokušaj s CAPTCHA-om potrebno je izričito dopustiti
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

Osnovni hio_srv::Server pruža eksplicitne ulazne točke pokretanja Server::on(core, addr) i Server::with_listener(listener); kada je omogućena značajka h3, putem with_alt_svc i serve_h3(app, h3_cfg) mogu se na istoj porti istodobno posluživati HTTP/1.1, HTTP/2 i HTTP/3, dijeleći isti skup ruta, posrednika i oznake zaustavljanja.

### Posrednici i alati za zahtjeve

Na temelju [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) i [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) izdvojeni su posrednici i ekstraktori lokalni niti. Cookie uređaja pruža `hio_api_cookie`, opći HTTP posrednik pruža `hio_srv_mw`, a povjerenje za CAPTCHA pruža `hio_api_captcha`:

- CookieI: koristi se samo jedan i Cookie, čija je vrijednost šesnaest bajtova identifikatora uređaja uz fiksni četveroznakovni datum izdavanja; ako nedostaje ili je nevaljan, generiraju se nasumični bajtovi, kodiraju se u base64url i šalju, uz atribute HttpOnly, Secure, Path=/ i Partitioned, te rok valjanosti postavljen na gornju granicu od četiristo dana.
- Automatsko produljenje: ako datum izdavanja premašuje zadani interval produljenja od približno dvanaest dana ili je u budućnosti, ponovno se šalje isti i i ažurira se datum izdavanja; zahtjevi unutar intervala ne zapisuju zaglavlje odgovora. Rubni proxy uzima prvih 22 znaka kao stabilni ključ za rutiranje.
- Politika domene: zadano se koristi CookieDomain::AUTO_TLD za izdvajanje zadnje oznake glavne domene iz zahtjevnog Hosta (broj oznaka može se prilagoditi s with_tld_level), a podržani su i CookieDomain::fixed za fiksni domen te CookieDomain::HOST_ONLY koji vrijedi samo za trenutačni Host.
- RealIp: zadano se ne vjeruje zaglavljima proxyja; nakon poziva .trusted() stvarna adresa klijenta analizira se po redoslijedu prioriteta CF-Connecting-IP, X-Real-IP, X-Forwarded-For; ako nijedno ne odgovara ili povjerenje nije omogućeno, vraća se adresa suprotnog kraja veze.
- CaptchaToken: čita base64url povjerenje za CAPTCHA iz zaglavlja c zahtjeva za ponovni pokušaj i ubrizgava ga u kontekst radi provjere na sučelju.
- Cors: podržava CorsOrigin::Any, CorsOrigin::Echo i CorsOrigin::Fixed te automatski presreće OPTIONS predfakultativne zahtjeve i vraća 204; zadano dopušta samo content-type, a zaglavlje za CAPTCHA dodaje se s allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: u fazi posrednika provjerava gornju granicu duljine tijela zahtjeva u bajtovima; ako je prekoračena, vraća 413 Payload Too Large.
- TraceLog: kada je omogućen odgovarajući Info ciljevi za logiranje, bilježi metodu, putanju, kod statusa, adresu suprotnog kraja i trajanje u mikrosekundama za svaki zahtjev.

## Linearni protokol i kodovi statusa

### Dijeljenje zahtjeva i odgovora na okvire

Metoda zahtjeva fiksno je PUT, a tijelo zahtjeva sadrži jedan CallLi kodiran u icode:

- id_li: popis rednih brojeva poziva; unutar istog paketa redni brojevi nisu ponovljeni
- func_li: popis brojeva funkcija iz enumeracije
- arg_li: popis bajtova ulaznih parametara kodiranih u icode

Odgovor vraća HTTP 200, a unutar struje DATA u HTTP/1.1 Transfer-Encoding: chunked ili HTTP/2 i HTTP/3 koristi eksplicitno duljinski podijeljene okvire, čija se analiza vrši neovisno o granicama dijeljenja paketa na transportnom sloju:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Unutar istog paketa različiti call_id-ovi vraćaju se prema stvarnom redoslijedu dovršetka; strujno sučelje na poslužitelju za isti call_id uzastopno šalje više okvira StreamItem, a na kraju šalje StreamEnd ili okvir s pogreškom. Kada je call_id 0, to označava pogrešku na razini paketa, poput neuspjeha dekodiranja cijelog paketa ili prekoračenja dopuštene količine ili veličine.

### Definicije kodova statusa

Na nižem se sloju za status pojedinačnog poziva koristi u8, a okvir zadržava sljedeća značenja:

- Ok: jednostavni poziv je uspješan, a korisni podatak sadrži bajtove povratne vrijednosti kodirane u icode
- StreamItem: strujno se šalje jedna stavka podataka, a korisni podatak sadrži bajtove tipa stavke kodirane u icode
- StreamEnd: strujno slanje je normalno završeno, a korisni podatak je prazan
- Err: poslovni sloj vraća pogrešku, a korisni podatak sadrži bajtove tipa pogreške sučelja kodirane u icode
- Captcha: potrebna je provjera da je korisnik čovjek, a korisni podatak sadrži opcionalne podatke izazova za CAPTCHA
- NeedSignin: korisnik nije prijavljen ili je status prijave istekao
- NoPermission: nedovoljna ovlaštenja
- RateLimit: aktivirano je ograničavanje brzine
- MissFunc: broj funkcije ne postoji ili je povučena iz upotrebe
- ArgsInvalid: tijelo zahtjeva, ulazni parametri ili zaglavlje zahtjeva s CAPTCHA-om nisu se mogli dekodirati
- BatchLimit: broj poziva ili veličina korisnog podatka u jednom paketu prekoračila je gornju granicu
- Internal: nepredviđena interna pogreška na poslužitelju
- MiddlewareErr: posrednik je odbio zahtjev ili izvršavanje nije uspjelo

### Mehanizam ponovnog pokušaja s CAPTCHA-om

Kada više konkurentnih podpoziva istodobno pokrene Captchu, sučelje ne spaja prozore za CAPTCHA, nego za svaki call_id zasebno pokreće asinkronu funkciju CAPTCHA koju je registrirao korisnik. Nakon dobivanja povjerenja zasebno se ponovno šalje PUT zahtjev, a base64url povjerenje prenosi se izravno do poslužitelja putem HTTP zaglavlja c.

## Generiranje koda i inkrementalni razvoj

### Skeniranje i parametri naredbenog retka

Naredbeni alat na temelju clap_args analizira parametre te skenira javne module i funkcije u navedenom direktoriju izvornog koda:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicijski parametar: putanja do direktorija izvornog koda Rust API-ja (koji sadrži mod.rs ili lib.rs)
- --rs: izlazni direktorij za generirane Rust enumeracije, veze ruta i distributere
- --js: izlazni direktorij za generirane frontend kodove za enkodiranje/dekodiranje, funkcije sučelja i deklaracije tipova
- --runtime: putanja za uvoz frontend runtimea u generirani kod; zadano je ./_.js
- --icode-pkg: naziv osnovnog icode runtime paketa koji se uvozi u generirani kod; zadano je @i18n.site/icode
- --bigint-type: preslikava navedene tipne aliasove na BigInt enkodiranje/dekodiranje (u64n ili i64n); dopuštene su zarezom odvojene vrijednosti ili višestruki unosi

### Generiranje inkrementalno stabilnih enumeracija i struktura ulaznih parametara

Prilikom svakog skeniranja najprije se čitaju postojeće generirane datoteke, a postojeći brojevi poravnavaju se prema punom nazivu funkcije. Novim funkcijama dodjeljuju se sljedeći brojevi, dok se izbrisane funkcije zadržavaju u komentarima kao mjestozadrživači svojih brojeva koji se nikada ne ponovno koriste. Ako se ista funkcija ponovno uvede, nastavlja se s prvotnim brojem, čime se osigurava kompatibilnost protokola između prethodnih i novih verzija tijekom postupnog puštanja u rad i vrućeg ponovnog pokretanja:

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

Za ulazne parametre poslovnih funkcija, osim parametara okvira, primjenjuju se sljedeća pravila automatske obrade:

- Ako nema poslovnih parametara, izravno se šalje prazan payload i ne generira se dodatna struktura.
- Ako je jedini poslovni parametar već prilagođena struktura, ta se struktura izravno ponovno koristi.
- Za jedan skalarni, kontejnerski ili enumeracijski ulazni parametar, kao i za funkcije s više parametara, u generiranoj datoteci automatski se stvara skrivena struktura ulaznih parametara koja nosi završne icode metapodatke. Time se olakšava kasnije dodavanje opcionalnih parametara na kraj bez narušavanja kompatibilnosti sa starim klijentima.
- Ako poslovna funkcija prima parametre kao &str ili &[u8], generirana struktura ulaznih parametara automatski nosi parametre životnog vijeka te ih dekodira posuđivanjem iz zahtjevnog međuspremnika bez kopiranja. Uzastopni Option parametri na kraju automatski dobivaju oznake zadanih icode vrijednosti.

### Praćenje i provjera dostupnosti tipova

Skener kreće od korijenskih tipova sučelja izloženih na svakom rutu te kroz ulazne parametre, povratne vrijednosti, stavke StreamTx i poslovne pogreške dalje prati prilagođene strukture, enumeracije i tipne aliasove koji se referenciraju između modula i radnih prostora:

- Generiraju se samo tipovi koji su stvarno dostupni putem sučelja; interne privatne strukture podataka neće biti izložene frontendu.
- Generičke strukture proširuju se instanciranjem prema stvarnim argumentima sučelja; tipni aliasi automatski se preslikavaju kroz slojeve.
- Sinhroniziraju se atribute skip i konstantni default na poljima. Ako zadanu vrijednost čine složeni izrazi koje nije moguće izračunati u statičkom okruženju, tijekom skeniranja prijavljuje se pogreška.
- Za cjelobrojne tipove kojima je potrebna puna preciznost od šezdeset četiri bita, opcijom --bigint-type dopušteno je preslikati navedene aliasove na BigInt enkodiranje/dekodiranje kako bi se izbjegao gubitak preciznosti zbog dvostruko preciznih pomičnih brojeva u preglednicima.
- Ako nekom dostupnom prilagođenom tipu nedostaje izvedeni icode Encode ili Decode, skener tijekom skeniranja izravno pronalazi putanju do datoteke i prijavljuje pogrešku.

### Struktura JS izlaznih datoteka i prosljeđivanje komentara

U skladu sa stilom statičke kompilacije iz [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), generiranje frontend koda provodi se isključivo u Rustu, bez ovisnosti o runtimeima Node ili Bun:

- Strukture i tuplei i dalje se izražavaju kao kompaktni nizovi pozicija, dok se ponovno korišteni izvorni kombinatori tijekom kompilacije izdvajaju u zajedničke datoteke _e.js i _d.js. Tipovi s istim potpisom automatski se ponovno izvoze i ponovno koriste, a alat za pakiranje uklanja nepotrebne dijelove prema potrebi.
- Za svaku strukturu istodobno se generira objekt konstanti indeksa polja, koji omogućuje dekonstrukciju niza, ali i pristup poljima po nazivu putem indeksnih konstanti, bez dodatnog troška obuhvata objekta.
- Enumeracije bez payloada generiraju objekte imenovanih cjelobrojnih konstanti, dok enumeracije s payloadom generiraju razlučive unije tuplea. Enumeracije i strukture poslovnih pogrešaka automatski se vežu na odgovarajuće dekodere pogrešaka za pozive.
- Svaka datoteka sučelja uvozi osnovne primitive za pozive iz ./_.js te automatski veže broj funkcije, enkoder ulaznih parametara, dekodera izlaznih parametara i dekodera pogrešaka.
- Istodobno se proizvode potpune datoteke deklaracija .d.ts koje putem imenovanih tuplea u TypeScriptu zadržavaju sva imena polja, tipove konstanti indeksa polja i definicije varijanti enumeracija.
- Dokumentacijski komentari iz izvornog koda Rusta automatski se prosljeđuju generiranim funkcijama, parametrima, strukturama, poljima i varijantama enumeracija u datotekama .js i .d.ts.

## Ergonomija frontenda

### Konfiguracija runtimea

Frontend runtime ./_.js izvozi State, StatusError i sljedeće kuke za konfiguraciju okruženja:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Postavlja osnovnu adresu sučelja ili prefiks rute
setBase('/api')

// Opcionalno: podešava gornju granicu grupiranja (zadano je najviše šezdeset četiri stavke i 256 KiB po grupi)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registrira logiku za iskačući prozor s dinamičkom potvrdom; svaki pokretanje poziva se zasebno i ne spaja s ostalima
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registrira globalni kuka za kodove statusa; povratna vrijednost može se koristiti za otkazivanje pretplate
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Poslovni pozivi i automatsko grupiranje

Generirane frontend funkcije ponašaju se kao obične asinkrone funkcije. Runtime održava čekalni red za svaku rutu, a kao posljednji opcionalni parametar dopušta prijenos signala i zaglavlja:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Pozivi upućeni istoj ruti tijekom iste petlje događaja automatski se spajaju u jedan PUT putem mikrozadataka
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Polja se mogu pristupiti dekonstrukcijom ili indeksnim konstantama strukture, bez dodatnih obuhvatnih objekata
const [uid, name] = user
console.log(uid, name, user[User.name])

// Jake tipne poslovne pogreške automatski se dekodiraju i zatim bacaju
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Lozinka je pogrešna')
  }
}

// Strujne isporuke s poslužitelja vraćaju AsyncIterable i podržavaju aktivno prekidanje putem AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Zdravo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Pravila grupiranja i izravnog slanja:

- Unarni pozivi upućeni istoj ruti dodaju se u red, a mikrozadatak za njihovo zajedničko pražnjenje pokreće se čim se doda prva stavka. Ako broj stavki u redu ili broj kodiranih bajtova dosegne gornju granicu, zahtjev se odmah šalje prije isteka roka.
- Ponovljeni pozivi koji nose zaglavlje c s potvrdom, preveliki payloadi koji prekoračuju bajtovni prag grupe te strujni pozivi s poslužitelja zaobilaze red za grupiranje i pokreću zasebne PUT zahtjeve. Time se sprječava slučajno prekidanje kratkih poziva iz iste grupe kada se frontend otkazuje strujni zahtjev.

## Dinamičko predmemoriranje certifikata

Za scenarije s TLS-om i QUIC-om na više domena pruža se ugovor za učitavanje certifikata te jednodijelni predmemorator bez zaključavanja:

- Odvojena prilagodba pohrane: hio_cert_trait::CertLoader ne zahtijeva ograničenje Send, pa donja razina može izravno držati lokalni bazen veza za svaku nit. load prima opcionalni SNI (ako SNI nije naveden, može se vratiti CertScope::Default) i podržava raspone Exact i Wildcard.
- Usporedno spajanje i izbacivanje: hio_cert::CertStore dijeli Rc na jednoj jezgri. Istodobni hladni učitavanja za isti domen spajaju se u jedan poziv izvornom sustavu i podliježu vremenskom ograničenju. Podržane su strategije izbacivanja S3-FIFO i LRU, kao i negativno predmemoriranje praznih rezultata i pogrešaka te periodično čišćenje u pozadini.
- Sigurno brisanje isteklih certifikata: kada se utvrdi da je certifikat istekao, u CertLoader::remove proslijeđuje se ExpiredCert koji sadržava SHA-256 otisak lišnog certifikata. Time se sprječava slučajno brisanje novog certifikata tijekom istodobnog obnavljanja.
- Ponovna uporaba između protokola: isti CertStore putem resolve_tcp i resolve_quic zasebno generira i predmemorira konfiguracije poslužitelja za TCP i QUIC prema zadanim popisima ALPN, a implementira i sučelje SniResolve za izravan spoj s rukovanjem TLS-om.

## Uređeno gašenje i ponovno pokretanje bez prekida

### Signali gašenja i pražnjenje veza

Poslužitelj putem hio_signal::ShutdownFlag（Server::with_shutdown_flag ili fasada Server::with_ctrl_c）prati signale prekida i završetka:

- Nakon primitka signala odmah se prestaje prihvaćanje novih veza, neaktivne dugotrajne veze se bude i zatvaraju; istodobno se aktivnim HTTP/2 i HTTP/3 vezama šalje okvir GOAWAY kao obavijest klijentima o preseljenju.
- Čeka se da se zahtjevi u tijeku i aktivni tokovi prirodno završe unutar prozora drain_timeout; nakon isteka roka preostale veze se uređeno oslobađaju, a proces se zatvara.

### Vruće ponovno pokretanje Linuxa u suradnji sa sustavom systemd

Za arhitekturu s neovisnim ciklusima događaja po jezgri na Linuxu, hio_restart i hio_quic_dcid zajedno omogućuju vruće ponovno pokretanje bez gubitka paketa:

- Podjela prometa u jezgri i migracija TCP-veza: svaka radna jezgra sluša port putem SO_REUSEPORT; na Linuxu KernelRouter stvara zajedničku tablicu preslikavanja i montira BpfProg（BPF_PROG_TYPE_SK_REUSEPORT）; nakon spremnosti nove instance mijenja se generacija active_gen tako da nove veze uđu u novi proces, a uz pomoć net.ipv4.tcp_migrate_req migriraju se veze uspostavljanja koje poziv accept još nije preuzeo.
- QUIC usmjeravanje na temelju DCID-a: QUIC poslužitelj u identifikator ciljne veze DcidRoute kodira magičnu brojku verzije, broj generacije i broj radne jezgre; tijekom prozora nadogradnje eBPF program predaje pakete uspostavljanja s dugim zaglavljem novoj generaciji, dok pakete s kratkim zaglavljem koji nose staru generaciju vraća odgovarajućoj jezgri starog procesa; stari proces zatim emitira HTTP/3 GOAWAY kao usmjeravanje klijenata na preseljenje.
- Postupak suradnje sa sustavom systemd: servisna jedinica koristi način Type=notify; SdNotify izvještava systemd o stanjima Ready, Reloading i Stopping, te putem Unixovog domenskog soketa preda deskriptore datoteka tablice preslikavanja BPF, nakon čega se stara instanca obavijesti o pražnjenju.
- Povratno rješenje za razvojne strojeve i okruženja s ograničenjima: na macOS-u ili u okruženjima bez ovlasti CAP_BPF / CAP_NET_ADMIN automatski se prelazi na predaju deskriptora soketa za praćenje putem Unixovog domenskog soketa SCM_RIGHTS（handoff_listener）, uz dovršavanje pražnjenja veza pomoću GOAWAY.
