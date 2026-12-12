# hio_api

Cadră unificată HTTP (HTTP/1.1, HTTP/2, HTTP/3) cu stocare dinamică în cache a certificatelor și procesare în loturi în flux, bazată pe mediul de rulare asincron local pe fire hio și pe codificarea/decodarea binară columnară [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Toate cererile RPC folosesc metoda PUT; intrările, ieșirile și erorile de business sunt codificate cu icode. O singură cerere suportă apeluri concurente multiplexate și push-uri în flux de la server, iar scanarea pur bazată pe convenții, fără macrocomenzi, generează automat enumerații incrementale și module de apelare pentru browser.

## Obiective de proiectare

- Server multi-protocol unificat: oferă implicit HTTP/1.1, iar prin feature-uri activează la cerere TLS, HTTP/2 și QUIC complet dezvoltat intern, HTTP/3, expunând o abstracție consistentă pentru rutare și răspunsuri în flux.
- Arhitectură locală pe fire, fără blocări: păstrează modelul hio cu buclă de evenimente exclusivă pe fiecare nucleu; căile critice nu introduc blocări inter-nucleu, operații atomice sau ambalare dinamică pentru distribuție, iar lanțul de middleware este monomorfizat în timpul compilării.
- Procesare în loturi grupate și fluxuri multiplexate: permite atașarea de middleware independent pe rută; apelurile concurente de pe aceeași rută sunt grupate într-o singură cerere PUT, iar serverul le execută concurent și le scrie înapoi în flux prin divizare explicită în cadre, ordonate după finalizare, suportând totodată push continuu de la server pentru un singur apel.
- Mecanism de barieră pentru antetele de scriere: generatorul de cod scanează în timpul compilării dacă semnătura interfeței conține SetCookie sau SetHeader și generează RpcHandler::writes_head; serverul amână trimiterea antetelor de răspuns până la finalizarea tuturor apelurilor care scriu antete, apoi le trimite odată și reia ieșirea în flux.
- Stocare dinamică în cache a certificatelor, fără blocări pe un singur nucleu: încarcă la cerere pe baza SNI și combină cererile concurente, suportă partajare wildcard și callback-uri la expirare; aceeași instanță de cache produce configurații separate pentru serverele TCP și QUIC, în funcție de ALPN.
- Generare de cod pur bazată pe convenții, fără macrocomenzi: utilizează analizarea sintaxei Rust pentru a scana directoarele convenționale și funcțiile asincrone publice, menține incremental o enumerație de funcții cu numere care nu se reutilizează niciodată și un distribuitor, iar pe baza [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generează module JS cu eliminarea codului la cerere și declarații complete de tipuri.
- Grupare automată transparentă și reîncercare cu cod de verificare: runtime-ul din browser execută micro-task-uri pe bază de rută pentru gruparea automată a cererilor; apelurile în flux de la server sunt trimise independent și suportă anulare. La primirea unui cod de stare pentru codul de verificare, nu se grupează ferestrele pop-up; fiecare apel este reîncercat separat, iar datele de autentificare sunt transmise înapoi prin antetele cererii.
- Repornire fără întreruperi și oprire elegantă: integrează ShutdownFlag pentru golirea la oprire; pentru Linux oferă un proces de repornire la cald, fără pierderi de pachete, compatibil cu systemd, acoperind migrarea TCP și rutarea în nucleu QUIC bazată pe codificarea DCID.

## Divizarea modulelor

Directorul api păstrează doar pachetul RPC de nivel superior:

- api/core (hio_api_core): nucleul de procesare în fluxuri și loturi bazat pe icode, care definește divizarea explicită a răspunsurilor în cadre, codurile de stare State, contextul de cerere Ctx și citirea atributelor, cache-ul de extractoare pe același lot, bariera pentru antetele de scriere RpcHandler::writes_head și StreamTx.
- api/cookie (hio_api_cookie): middleware pentru cookie-urile dispozitivului și extractorul DeviceId; un singur i Cookie poartă un identificator de lungime fixă și data de emitere.
- api/captcha (hio_api_captcha): extractorul de date de autentificare pentru reîncercarea codului de verificare, care decodează base64url fără padding din antetul c.
- api/gen (hio_api_gen / hio-api-gen): instrument de linie de comandă pentru scanarea sintaxei Rust și generarea de cod, care analizează parametrii prin clap_args și produce enumerații Func stabile și incrementale, distribuitorul de server, modulele de codificare/decodare pentru front-end și declarații de tipuri.
- api/js: runtime-ul din browser _.js, care oferă o coadă de micro-task-uri pentru gruparea automată, analiză a cadrelor în flux, reîncercare independentă a codului de verificare și hook-uri pentru codurile de stare.

## Ergonomie backend

### Definirea interfețelor pur bazată pe convenții, fără macrocomenzi

Urmând convențiile de director din [hpc](https://github.com/i18n-site/hpc), submodulele publice din directorul rădăcină sunt scanate ca grupuri de rute corespunzătoare, iar funcțiile asincrone publice din submodule sunt expuse direct ca interfețe, fără a fi necesară adăugarea de macrocomenzi de proces pe funcțiile de business.

De exemplu, maparea directorului este următoarea:

- pub mod pub_api din api/mod.rs este expus ca modul de rutare gen::pub_api
- pub async fn signin din api/auth.rs este expus ca interfață în cadrul acestui grup

Parametrii sunt diferențiați automat în timpul analizei sintactice, în funcție de tip:

- Primitivele și handle-urile framework-ului, inclusiv &Ctx, SetCookie, SetHeader și StreamTx, nu intră în lista de parametri a front-end-ului.
- Extractoarele sunt declarate uniform prin Ext, de exemplu Ext(user): Ext<AuthUser>; tipurile de business se scriu cu calea completă, cum ar fi Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, iar extragerea este realizată automat de contextul serverului.
- Toți ceilalți parametri sunt mapați ca parametri de intrare pentru apelul front-end, în ordinea declarării, și sunt transmiși integral codificați cu icode.

Exemplu de scriere a unei funcții de business:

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

// Apel unar: al doilea parametru generic poate fi omis dacă nu este necesar un tip personalizat de eroare
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extractor personalizat și erori de business puternic tipizate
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

// Interfață pentru scrierea antetelor de răspuns: dacă semnătura conține SetCookie sau SetHeader, writes_head din codul generat este marcat ca true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returnează un cod de stare pentru codul de verificare, împreună cu o sarcină opțională challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Erorile de business sunt convertite automat în cadre de eroare puternic tipizate prin ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Push în flux de la server: trimiterea continuă a elementelor prin StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Când clientul se deconectează, send returnează o eroare; se iese imediat și se eliberează task-urile din amonte
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractoare și cache pe același lot

Apelurile concurente din același lot partajează contextul de cerere Ctx. După ce un extractor personalizat implementează Extract, acesta este stocat în cache în contextul local pe fire, pe baza TypeId, pentru a evita interogarea repetată a stării de autentificare sau a bazei de date de către sub-apeluri concurente.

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
      // Anulează direct sub-apelul curent folosind un cod de stare al framework-ului
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barieră pentru antetele de scriere și execuție concurentă

Antetele de răspuns HTTP trebuie emise înainte de primul cadru al corpului de răspuns; altfel, serverul nu mai poate trimite Set-Cookie.

Generatorul de cod generează RpcHandler::writes_head(&self, func_id: u32) -> bool pe baza semnăturii funcției de business. Serverul comută modul de ieșire în funcție de prezența apelurilor care scriu antete în cadrul lotului:

- Într-un lot obișnuit, fără interfețe care scriu antete, middleware-ul de nivel superior trimite imediat antetele de răspuns HTTP după ce le-a scris, iar sub-apelurile sunt executate concurent și scrise înapoi în cadre, în ordinea finalizării.
- Când un lot conține interfețe de tip write-head, toate subapelările sunt pornite concurent simultan, dar flush-ul antetelor de răspuns HTTP este amânat până când toate interfețele de tip write-head se termină; cadrele apelurilor obișnuite finalizate mai devreme sunt stocate temporar într-un buffer de memorie, iar la finalizarea sau ieșirea anticipată a ultimei interfețe de tip write-head, antetele de răspuns sunt fuzionate și trimise imediat, după care bufferul este golit și se reia ieșirea în flux direct.

### Rutare, middleware și pornire

Rutarea folosește o asamblare generică în lanț, permițând coexistența rutării HTTP obișnuite cu rutarea batch pe grupuri; toate rutele și middleware-urile sunt combinate monomorfic în timpul compilării, fără cost de distribuție dinamică. Straturile sunt încapsulate de la interior spre exterior în ordinea înregistrării; straturile înregistrate ulterior se află la exterior și primesc cererile primele.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grup public: atașează middleware-ul pentru cookie-ul de identificare a dispozitivului
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grup de autentificare: poate atașa middleware-uri independente după nevoie, apoi le integrează în ruta principală
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Rutare HTTP obișnuită
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware public de nivel exterior
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cookie-ul de dispozitiv cross-origin necesită activarea explicită a acreditărilor
        .with_credential(true)
        // Antetul de reîncercare a codului de verificare trebuie permis explicit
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

Substratul hio_srv::Server oferă puncte de intrare explicite pentru pilotare, Server::on(core, addr) și Server::with_listener(listener); când este activată funcționalitatea h3, prin with_alt_svc și serve_h3(app, h3_cfg) se pot servi simultan HTTP/1.1, HTTP/2 și HTTP/3 pe același port, partajând aceeași rutare, același middleware și același indicator de oprire.

### Middleware și instrumente pentru cereri

Consultați [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) și [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) pentru a extrage middleware-uri și extractoare locale firului de execuție. Cookie-ul de dispozitiv este furnizat de `hio_api_cookie`, middleware-urile HTTP generice de `hio_srv_mw`, iar acreditările pentru codul de verificare de `hio_api_captcha`:

- CookieI: se folosește un singur cookie i, a cărui valoare este un identificator de dispozitiv de șaisprezece octeți plus o dată de emitere cu lungime fixă de patru caractere; dacă lipsește sau este nevalid, se generează octeți aleatori, se codifică în base64url și se trimit, cu atributele HttpOnly, Secure, Path=/, Partitioned, cu valabilitate setată la limita maximă de patru sute de zile.
- Reînnoire automată: dacă data de emitere depășește intervalul implicit de reînnoire de aproximativ douăsprezece zile sau se află în viitor, se retrimite același i și se actualizează data de emitere; cererile din interiorul intervalului nu scriu antete de răspuns. Proxii de margine iau primele 22 de caractere ca cheie stabilă de rutare.
- Politica de domeniu: implicit se folosește CookieDomain::AUTO_TLD pentru a extrage eticheta de domeniu principal de la sfârșitul Host-ului din cerere (numărul de etichete poate fi ajustat prin with_tld_level); se suportă și CookieDomain::fixed pentru a specifica un domeniu fix sau CookieDomain::HOST_ONLY pentru a acționa exclusiv pe Host-ul curent.
- RealIp: implicit nu se acordă încredere antetelor de cerere ale proxy-ului; după apelarea .trusted(), adresa reală a clientului se analizează în ordinea de prioritate CF-Connecting-IP, X-Real-IP, X-Forwarded-For; dacă nu se obține nicio potrivire sau încrederea nu este activată, se revine la adresa capătului opus al conexiunii.
- CaptchaToken: citește acreditarea codului de verificare codificată în base64url din antetul de reîncercare c și o injectează în context, pentru a fi verificată de interfață.
- Cors: suportă CorsOrigin::Any, CorsOrigin::Echo și CorsOrigin::Fixed, interceptând automat cererile preflight OPTIONS și returnând 204; implicit permite doar content-type, iar antetul codului de verificare este adăugat prin allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: verifică în faza de middleware limita superioară a lungimii corpului cererii în octeți; dacă este depășită, returnează 413 Payload Too Large.
- TraceLog: când este activată ținta de jurnal Info corespunzătoare, înregistrează pentru fiecare cerere metoda, calea, codul de stare, adresa capătului opus și durata în microsecunde.

## Protocol de linie și coduri de stare

### Împărțirea cererilor și răspunsurilor în cadre

Metoda cererii este fixă, PUT, iar corpul cererii este un singur CallLi codificat în icode:

- id_li: listă de numere de secvență ale apelurilor, fără duplicate în cadrul aceluiași lot
- func_li: listă de numere de enumerare ale funcțiilor
- arg_li: listă de octeți codificați în icode pentru parametrii de intrare corespunzători

Răspunsul returnează HTTP 200 și, în interiorul fluxului DATA din HTTP/1.1 Transfer-Encoding: chunked sau HTTP/2 și HTTP/3, utilizează cadre cu lungime explicită, analiza fiind independentă de granițele de fragmentare ale stratului de transport:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

În cadrul aceluiași lot, diferitele call_id sunt scrise înapoi în ordinea reală a finalizării; interfețele de flux ale serverului trimit mai multe cadre StreamItem consecutive pentru același call_id, urmate de StreamEnd sau de un cadru de eroare. Când call_id este 0, indică o eroare de cadrul la nivel de lot, cum ar fi eșecul decodării întregului lot sau depășirea numărului sau a volumului.

### Definiții ale codurilor de stare

Substratul folosește u8 pentru a reprezenta starea unui singur apel, iar cadrul rezervă următoarele semnificații:

- Ok: apelul unar a reușit, payload-ul conține octeții icode ai valorii returnate
- StreamItem: push de flux pentru o singură înregistrare, payload-ul conține octeții icode ai tipului de înregistrare
- StreamEnd: încheiere normală a push-ului de flux, payload-ul este gol
- Err: stratul de business a returnat o eroare, payload-ul conține octeții icode ai tipului de eroare al interfeței
- Captcha: este necesară verificarea om-mașină, payload-ul conține date opționale de provocare pentru codul de verificare
- NeedSignin: utilizatorul nu este autentificat sau starea de autentificare a expirat
- NoPermission: permisiuni insuficiente
- RateLimit: a fost declanșată limitarea ratei
- MissFunc: numărul funcției nu există sau a fost retras
- ArgsInvalid: decodarea corpului cererii, a parametrilor de intrare sau a antetului codului de verificare a eșuat
- BatchLimit: numărul de apeluri sau volumul payload-ului dintr-un singur lot depășește limita
- Internal: eroare internă neașteptată pe server
- MiddlewareErr: middleware-ul a refuzat sau execuția a eșuat

### Mecanism de reîncercare a codului de verificare

Când mai multe subapelări concurente declanșează simultan Captcha, interfața frontală nu fuzionează ferestrele pop-up pentru codul de verificare, ci declanșează independent pentru fiecare call_id funcția asincronă de cod de verificare înregistrată de utilizator; după obținerea acreditărilor, se retrimite separat o cerere PUT, purtând acreditarea codificată în base64url prin antetul de cerere HTTP c direct către server.

## Generare de cod și evoluție incrementală

### Scanare și parametri de comandă

Instrumentul de linie de comandă analizează parametrii pe baza clap_args și scanează modulele și funcțiile publice din directorul de cod sursă specificat:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parametru pozițional: calea către directorul de cod sursă Rust API (care conține mod.rs sau lib.rs)
- --rs: directorul de ieșire pentru enum-urile Rust, legăturile de rutare și distribuitorul generate
- --js: directorul de ieșire pentru codul frontend generat, inclusiv decodarea/encodarea, funcțiile de interfață și declarațiile de tipuri
- --runtime: calea de import a runtime-ului frontend în codul generat, implicit ./_.js
- --icode-pkg: numele pachetului de runtime de bază icode importat în codul generat, implicit @i18n.site/icode
- --bigint-type: mapează aliasurile de tip specificate la decodare/encodare BigInt (u64n sau i64n); se acceptă valori separate prin virgulă sau transmiteri repetate

### Generarea stabilă și incrementală a enumerațiilor și a structurilor de parametri de intrare

La fiecare scanare, se citesc mai întâi fișierele generate anterior și se aliniază numerele originale pe baza numelui complet al funcției; funcțiile noi primesc numere consecutive, iar funcțiile șterse rămân rezervate prin comentarii, fără a fi reutilizate niciodată. Dacă o funcție cu același nume este reintrodusă ulterior, se va reutiliza numărul original, asigurând compatibilitatea protocolului între versiunile anterioare și cele noi în timpul lansărilor treptate și al repornirilor la cald:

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

Pentru parametrii de intrare ai funcțiilor de business, cu excepția parametrilor de cadru, se aplică automat următoarele reguli:

- Dacă nu există parametri de business, se trimite direct un payload gol, fără a genera o structură suplimentară.
- Dacă singurul parametru de business este deja o structură personalizată, se reutilizează direct acea structură.
- Pentru un singur parametru scalar, de container sau de enumerare, precum și pentru funcțiile cu mai mulți parametri, se sintetizează automat în fișierul generat o structură ascunsă de intrare, care transportă adnotările metadatelor icode, facilitând adăugarea ulterioară de parametri opționali la final, fără a afecta compatibilitatea cu clienții vechi.
- Dacă o funcție de business primește parametri ca &str sau &[u8], structura de intrare generată include automat parametri de durată de viață și decodează datele prin împrumut fără copiere din buffer-ul de cerere; parametrii Option consecutivi de la final primesc automat marcajele de valoare implicită icode.

### Urmărirea și verificarea accesibilității tipurilor

Scannerul pornește de la tipurile rădăcină ale interfețelor expuse de fiecare rută și urmărește în jos structurile personalizate, enumerațiile și aliasurile de tip referite între module și spații de lucru, prin intermediul parametrilor de intrare, al valorilor returnate, al intrărilor StreamTx și al erorilor de business:

- Se generează doar tipurile efectiv accesibile interfețelor; structurile de date interne private nu sunt expuse frontend-ului.
- Structurile generice sunt expandate prin monomorfizare pe baza argumentelor concrete ale interfeței; aliasurile de tip sunt mapate automat prin deducere.
- Atributele skip și default constant de pe câmpuri sunt sincronizate; dacă valoarea implicită conține expresii complexe care nu pot fi evaluate static, se raportează o eroare în timpul scanării.
- Pentru tipurile întregi care necesită precizie completă de șaizeci de biți, se poate utiliza --bigint-type pentru a mapa aliasurile specificate la decodare/encodare BigInt, evitând pierderea de precizie a numerelor în virgulă mobilă cu dublă precizie din browsere.
- Dacă un tip personalizat accesibil nu are implementările derivate Encode sau Decode din icode, scannerul localizează direct calea fișierului și raportează o eroare.

### Structura produsului JS și transmiterea comentariilor

Urmând stilul de compilare statică din [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), generarea codului frontend este realizată integral în Rust, fără dependențe de runtime-uri gazdă precum Node sau Bun:

- Structurile și tuplurile continuă să fie exprimate ca tablouri compacte de poziții; în timpul compilării, combinatorii nativi reutilizați sunt extrași în fișierele partajate _e.js și _d.js; tipurile cu aceeași semnătură sunt reexportate automat pentru reutilizare, permițând eliminarea codului nefolosit în funcție de necesități prin instrumentul de packaging.
- Pentru fiecare structură se generează simultan un obiect constant cu indicii câmpurilor, care permite atât deconstrucția prin tablou, cât și accesarea câmpurilor prin nume folosind indicii constanți, fără costuri suplimentare de împachetare în obiecte.
- Enumerațiile fără payload generează un obiect constant cu nume și valori întregi; enumerațiile cu payload generează o uniune de tupluri discriminabile; enumerațiile de erori de business și structurile sunt legate automat de decodorul de erori corespunzător apelului.
- Fiecare fișier de interfață importă primitivele de apel de bază din ./_.js și leagă automat numărul funcției, codificatorul de parametri de intrare, decodorul de parametri de ieșire și decodorul de erori.
- Se generează simultan fișiere complete de declarații .d.ts, utilizând tuplurile numite din TypeScript pentru a păstra toate numele câmpurilor, tipurile constante ale indicilor câmpurilor și definițiile variantelor de enumerare.
- Comentariile de documentație din codul sursă Rust sunt extrase și transmise automat către funcțiile, parametrii, structurile, câmpurile și variantele de enumerare generate în fișierele .js și .d.ts.

## Ergonomie frontend

### Configurare runtime

Runtime-ul frontend din ./_.js exportă State, StatusError și următoarele hook-uri de configurare a mediului:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Setează adresa de bază a interfeței sau prefixul rutei
setBase('/api')

// Opțional: ajustează limita de batchare (implicit, maximum șaizeci și patru de intrări și 256 KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Înregistrează logica pentru fereața pop-up de verificare a codului, apelată separat de fiecare dată când este declanșată, fără fuzionare
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Înregistrează un hook global pentru codurile de stare; valoarea returnată poate fi utilizată pentru anularea abonării
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Apeluri de business și batchare automată

Funcțiile frontend generate se comportă ca funcțiile asincrone obișnuite; runtime-ul menține o coadă de așteptare per rută și permite transmiterea unui signal și a unor headers prin ultimul parametru opțional:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Apelurile către aceeași rută efectuate în cadrul aceleiași bucle de evenimente sunt fuzionate automat într-o singură cerere PUT prin microtask-uri
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Câmpurile pot fi accesate prin deconstrucție sau prin indicii constanți ai structurii, fără obiecte intermediare
const [uid, name] = user
console.log(uid, name, user[User.name])

// Erorile de business puternic tipizate sunt decodate automat și apoi aruncate
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Parolă incorectă')
  }
}

// Push-ul în flux de la server returnează un AsyncIterable și suportă întreruperea activă prin AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Salut', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Reguli de batchare și trimitere directă:

- Cererile unare către aceeași rută sunt adăugate în coadă, iar la adăugarea primei intrări se declanșează un microtask pentru golirea uniformă a cozii; când numărul de intrări din coadă sau dimensiunea în octeți a datelor codificate atinge limita, cererea este trimisă imediat, înainte de termen.
- Cererile de reîncercare care includ antetul de verificare a codului c, payload-urile mari care depășesc pragul de octeți al unui batch și apelurile în flux de la server ocolesc automat coada de batchare și inițiază cereri PUT independente, pentru a evita întreruperea accidentală a apelurilor scurte din același batch atunci când clientul anulează un flux.

## Cache dinamic de certificate

Pentru scenarii TLS și QUIC cu mai multe domenii, se oferă un contract de încărcare a certificatelor și un cache fără blocaje, pe un singur nucleu:

- Adaptare decuplată a stocării: hio_cert_trait::CertLoader nu impune constrângerea Send, permițând ca stratul inferior să dețină direct un pool de conexiuni per-thread; load acceptă un SNI opțional (în absența SNI poate returna CertScope::Default) și suportă intervale Exact și Wildcard.
- Fuzionare concurentă și eliminare: hio_cert::CertStore este partajat prin Rc pe un singur nucleu; încărcările la rece concurente pentru același domeniu sunt fuzionate într-o singură solicitare către sursă, controlată de un timeout; se suportă politicile de eliminare S3-FIFO și LRU, cache-ul negativ pentru rezultate goale și erori, precum și curățarea programată în fundal.
- Ștergere sigură la expirare: la detectarea expirării unui certificat, se transmite către CertLoader::remove un ExpiredCert care conține amprenta SHA-256 a certificatului frunză, pentru a evita ștergerea accidentală a unui certificat nou în scenarii de reînnoire concurentă.
- Reutilizare între protocoale: același CertStore generează și stochează în cache configurații server TCP și QUIC prin resolve_tcp și, respectiv, resolve_quic, conform listelor ALPN configurate, și implementează interfața SniResolve pentru integrare directă cu negocierea TLS.

## Închidere elegantă și repornire fără întreruperi

### Semnal de oprire și golirea conexiunilor

Serverul ascultă semnalele de întrerupere și de terminare prin intermediul hio_signal::ShutdownFlag (Server::with_shutdown_flag sau interfața Server::with_ctrl_c):

- La primirea semnalului, oprește imediat acceptarea de noi conexiuni, trezește conexiunile lungi inactive și le închide; în același timp, trimite cadre GOAWAY pe conexiunile active HTTP/2 și HTTP/3 pentru a notifica clienții să migreze.
- Așteaptă ca cererile în curs și fluxurile active să se finalizeze natural în intervalul drain_timeout; la expirarea timpului, recuperează ordonat conexiunile rămase și termină procesul.

### Repornire la cald pe Linux în colaborare cu systemd

Pentru arhitectura cu bucle de evenimente independente pe nucleu pentru Linux, repornirea la cald fără pierderi de pachete este realizată prin colaborarea dintre hio_restart și hio_quic_dcid:

- Divizare la nivel de kernel și migrare TCP: fiecare nucleu de lucru ascultă portul prin SO_REUSEPORT; pe Linux, KernelRouter creează o tabelă de mapare partajată și montează BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); după ce noua instanță este pregătită, se comută la noua generație active_gen astfel încât noile conexiuni să treacă în noul proces, iar net.ipv4.tcp_migrate_req migrează conexiunile de handshake care nu au fost încă preluate prin accept.
- Rutare QUIC bazată pe DCID: serverul QUIC codifică numărul magic al versiunii, numărul generației și numărul nucleului de lucru în identificatorul de conexiune țintă DcidRoute; în fereastra de upgrade, programul eBPF livrează pachetele de handshake cu antet lung către noua generație, iar pachetele de date cu antet scurt care poartă vechea generație sunt trimise înapoi pe nucleul corespunzător al vechiului proces; vechiul proces emite HTTP/3 GOAWAY pentru a ghida migrarea clientului.
- Flux de colaborare cu systemd: unitatea de serviciu utilizează modul Type=notify, iar SdNotify raportează stările Ready, Reloading și Stopping către systemd; prin socket de domeniu Unix se transferă descriptorul de fișier al tabelei de mapare BPF, după care se notifică instanța veche să golească conexiunile.
- Revenire pentru mașinile de dezvoltare și mediile restricționate: pe macOS sau în medii fără permisiunile CAP_BPF / CAP_NET_ADMIN, se trece automat la transferul descriptorului de fișier de ascultare prin SCM_RIGHTS (handoff_listener) pe socket de domeniu Unix, combinat cu GOAWAY pentru finalizarea golirii conexiunilor.
