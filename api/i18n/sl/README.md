# hio_api

Celovito ogrodje za poenoten HTTP (HTTP/1.1, HTTP/2 in HTTP/3), dinamično predpomnjenje certifikatov ter pretočno skupinsko obdelavo, ki temelji na asinhronem runtimeu s podatki, vezanimi na vlakno, hio in stolpcu binarnega kodiranja/dekodiranja [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Vsi zahtevki RPC uporabljajo metodo PUT; vhodni podatki, izhodni podatki in poslovne napake se kodirajo z icode. En sam zahtevek podpira več hkratnih klicev in pretočno pošiljanje s strani strežnika, prek skeniranja zgolj na podlagi konvencij brez makrov pa se samodejno ustvarijo inkrementalne enumeracije in moduli za klice na strani brskalnika.

## Cilji zasnove

- Poenoten strežnik za več protokolov: privzeto zagotavlja HTTP/1.1, prek funkcionalnosti pa po potrebi omogoča TLS, HTTP/2 ter lastno razvita QUIC in HTTP/3; navzven izpostavlja dosledno abstrakcijo usmerjanja in pretočnih odzivov.
- Arhitektura brez zaklepanja, vezana na vlakno: nadaljuje model hio, v katerem ima vsako jedro lasten krog dogodkov; na kritični poti ne uvaja zaklepanja med jedri, atomskih operacij niti dinamičnega razdeljevanja in zapakiranja, veriga vmesne programske opreme pa se v času prevajanja monomorfizira.
- Skupinska obdelava in večkanalni pretočni prenos: omogoča priklop neodvisne vmesne programske opreme na posamezno pot; hkratne klice na isti poti združi v en sam zahtevek PUT, strežnik jih izvrši hkrati in v vrstnem redu dokončanja prek eksplicitno razdeljenih okvirjev zapiše nazaj v pretočnem načinu, podpira pa tudi neprekinjeno pošiljanje s strani strežnika za en sam klic.
- Mehanizem ovire za glavo: generator kode v času prevajanja preveri, ali oznaka vmesnika vsebuje SetCookie ali SetHeader, in ustvari RpcHandler::writes_head; strežnik zadrži izpustitev odzivne glave, dokler se ne končajo vsi klici, ki pišejo glavo, nato pa vse pripravljene glave pošlje naenkrat in nadaljuje pretočni izhod.
- Dinamično predpomnjenje certifikatov brez zaklepanja na enem jedru: certifikate po potrebi naloži in združi glede na SNI, podpira skupno rabo nadomestnih znakov in povratne klice ob poteku veljavnosti; ena instanca predpomnilnika ločeno zagotavlja konfiguracije strežnika TCP in QUIC glede na ALPN.
- Generiranje kode zgolj na podlagi konvencij brez makrov: s pomočjo sintaktične analize Rust preišče konvencijsko imenik in javne asinhrone funkcije, inkrementalno vzdržuje enumeracijo funkcij ter razdeljevalnik, pri čemer se identifikatorji nikoli ne ponovijo, ter glede na [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ustvari JS module z odstranjevanjem neuporabljenih delov in popolne deklaracije tipov.
- Neopazno avtomatsko združevanje v skupine in ponovni poskusi z CAPTCHA: brskalniški runtime po poteh samodejno združuje mikro opravila, strežniški pretočni klici pa se pošiljajo neodvisno in jih je mogoče prekiniti; ob kodu stanja CAPTCHA se pojavi ločeno pojavno okno, vsak klic pa se samostojno ponovi, poverilnice pa se vrnejo prek zahtevkovnih glav.
- Ponovni zagon brez prekinitev in elegantno izklop: prek signala ShutdownFlag izprazni čakalne vrste pred izklopom; za Linux zagotavlja postopek toplega ponovnega zagona brez izgube paketov v povezavi s systemd, ki zajema migracijo TCP in jedrsko usmerjanje QUIC, kodirano z DCID.

## Razdelitev modulov

Imenik api vsebuje zgolj nadrejene pakete RPC:

- api/core (hio_api_core): jedro za pretočno skupinsko obdelavo na osnovi icode, ki določa eksplicitno razdeljevanje odzivov na okvirje, kode stanja State, kontekst zahtevka Ctx in branje lastnosti, predpomnilnik izvlečnikov v istem paketu, oviro za glavo RpcHandler::writes_head ter StreamTx.
- api/cookie (hio_api_cookie): vmesna programska oprema za piškotke naprave in izvlečnik DeviceId; en sam i piškotek nosi oznako stalne dolžine in datum izdaje.
- api/captcha (hio_api_captcha): izvlečnik poverilnic za ponovne poskuse CAPTCHA, ki dekodira base64url brez dopolnila iz glave c.
- api/gen (hio_api_gen / hio-api-gen): ukazno orodje za skeniranje Rust in generiranje kode, ki s pomočjo clap_args razčleni parametre ter ustvari inkrementalno stabilno enumeracijo Func, strežniški razdeljevalnik, sprednje module za kodiranje in dekodiranje ter deklaracije tipov.
- api/js: brskalniški runtime _.js, ki zagotavlja čakalno vrsto za avtomatsko združevanje mikro opravil, razčlenjevanje pretočnih okvirjev, neodvisne ponovne poskuse CAPTCHA in vtičnike za kode stanja.

## Ergonomija zalednega dela

### Definicija vmesnikov zgolj na podlagi konvencij brez makrov

V skladu s konvencijo imenikov v [hpc](https://github.com/i18n-site/hpc) se javni podmoduli v korenskem imeniku preslikajo v ustrezne skupine poti; javne asinhrone funkcije v podmodulih se neposredno izpostavijo kot vmesniki, zato poslovnim funkcijam ni treba dodajati postopkovnih makrov.

Preslikava imenikov je na primer naslednja:

- pub mod pub_api v api/mod.rs se izpostavi kot modul poti gen::pub_api
- pub async fn signin v api/auth.rs se izpostavi kot vmesnik v tej skupini

Parametri se v fazi sintaktične analize samodejno razlikujejo glede na tip:

- Osnovni elementi ogrodja in ročaji, vključno z &Ctx, SetCookie, SetHeader in StreamTx, ne pridejo v seznam parametrov sprednjega klica.
- Izvlečniki se enotno označijo z Ext, na primer Ext(user): Ext<AuthUser>; poslovni tipi se zapišejo s celotno potjo, na primer Ext<hio_srv_mw::Ip> ali Ext<hio_api_cookie::DeviceId>, strežniški kontekst pa jih samodejno izvleče.
- Vsi preostali parametri se v vrstnem redu deklaracije preslikajo v vhodne parametre sprednjega klica, celoten sklop pa se prenese s kodiranjem icode.

Primer poslovnih funkcij:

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

// Enokrajni klic: če ni treba določiti lastnega tipa napake, drugi generični parameter izpustite
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Lastni izvlečnik in tipizirana poslovna napaka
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

// Vmesnik za pisanje odzivne glave: če oznaka vsebuje SetCookie ali SetHeader, se v generirani kodi writes_head nastavi na true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Vrne kodo stanja CAPTCHA z neobvezno obremenitvijo challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Poslovne napake se z ? samodejno pretvorijo v okvir tipizirane napake
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Pretočno pošiljanje s strani strežnika: z StreamTx neprekinjeno pošiljajte posamezne elemente
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Če se odjemalec prekine, send vrne napako; takoj prekinite in sprostite nadrejeno nalogo
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Izvlečniki in predpomnjenje v istem paketu

Vsi hkratni klici v istem paketu delijo isti kontekst zahtevka Ctx. Ko izvlečnik implementira Extract, se v okviru istega paketa predpomni v kontekstu, vezanem na vlakno, glede na TypeId, s čimer se prepreči, da bi več hkratnih podklicev večkrat preverjalo prijavo ali podatkovno zbirko.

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
      // Takoj prekinite tekoči podklic s kodo stanja ogrodja
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Ovira za glavo in hkratno izvrševanje

Odzivna glava HTTP mora biti poslana pred prvim okvirjem telesa odziva, sicer strežnik ne more več poslati Set-Cookie.

Generator kode na podlagi oznake poslovne funkcije ustvari RpcHandler::writes_head(&self, func_id: u32) -> bool; strežnik glede na to, ali paket vsebuje klice, ki pišejo glavo, preklopi način izpisa:

- Če običajen paket ne vsebuje vmesnikov za pisanje glave, zunanja vmesna programska oprema takoj izpusti odzivno glavo HTTP po njenem napisanju, podklici pa se izvršijo hkrati in okvirje zapišejo nazaj v vrstnem redu dokončanja.
- Ko paket vključuje vmesnike za zapisovanje glave, se vsi podklici še vedno sprožijo sočasno, vendar se izpustitev glave odgovora HTTP zamakne, dokler se vsi vmesniki za zapisovanje glave ne končajo; okviri običajnih klicev, ki se končajo prej, se začasno shranijo v predpomnilnik, ko pa se zadnji vmesnik za zapisovanje glave konča ali predčasno prekine, se glave odgovora združijo in nemudoma pošljejo, nato pa se predpomnilnik izprazni in se obnovi neposredno pretakanje izhodnih podatkov.

### Usmerjanje, vmesne programske opreme in zagon

Usmerjanje uporablja verižno sestavljanje s spremenljivimi tipi, pri čemer podpira soobstoj običajnega usmerjanja HTTP in usmerjanja za obdelavo paketov v skupinah; vsa usmerjanja in vmesne programske opreme se sestavijo v eno samo instanco že med prevajanjem, brez stroškov dinamične distribucije. Plast se po vrstnem redu registracije ovijajo od notranje proti zunanji strani, pozneje registrirane plasti pa so na zunanji strani in zahtevke prejmejo najprej.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Javna skupina: vmesnik za pritrditev identifikatorja naprave v piškotek
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Skupina za avtentikacijo: po potrebi je mogoče najprej priklopiti neodvisno vmesno programsko opremo, nato pa jo vključiti v glavno usmerjanje
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Običajno usmerjanje HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Splošna zunanja vmesna programska oprema
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Za piškotke naprave z drugih domén je treba izrecno omogočiti poverilnice
        .with_credential(true)
        // Za glavo ponovnega poskusa s CAPTCHA-jem je treba izrecno dovoliti dostop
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

Spodnja raven hio_srv::Server zagotavlja eksplicitni vhodni točki Server::on(core, addr) in Server::with_listener(listener); ko je značilnost h3 omogočena, je mogoče z with_alt_svc in serve_h3(app, h3_cfg) na istem vratu hkrati streči HTTP/1.1, HTTP/2 in HTTP/3, pri čemer se deli isti sklop usmerjanja, vmesnih programskih oprem in oznak za zaustavitev.

### Vmesne programske opreme in orodja za zahtevke

Glede na [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) in [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) sta oblikovani vmesni programski opremi in izvlečnik za podatke, ki delujeta v okviru določenega vlakna. Piškotek naprave zagotavlja `hio_api_cookie`, splošne vmesne programske opreme za HTTP pa `hio_srv_mw`; poverilnice za CAPTCHA zagotavlja `hio_api_captcha`:

- CookieI: uporablja se samo en piškotek i, katerega vrednost sestavljata šestnajst bajtov identifikatorja naprave in fiksni štiriznamkovni datum izdaje; če piškotek manjka ali je neveljaven, se ustvarijo naključni bajti, kodirani v base64url, in pošljejo klientu. Nastavitve so HttpOnly, Secure, Path=/ in Partitioned, rok veljavnosti pa je omejen na štiristo dni.
- Samodejno podaljševanje: če datum izdaje preseže privzeto približno dvanajstdnevno obdobje podaljšanja ali je v prihodnosti, se isti i pošlje znova in datum izdaje posodobi; zahtevkom znotraj tega obdobja se glava odgovora ne piše. Robni proksi uporabi prvih 22 znakov kot stabilno ključno besedo za usmerjanje.
- Pravilnik glede domén: privzeto se uporablja CookieDomain::AUTO_TLD, ki na podlagi Host-a zahtevka izvleče zadnjo oznako glavne domène (število oznak je mogoče prilagoditi z with_tld_level). Na voljo sta tudi CookieDomain::fixed za določitev fiksne domène in CookieDomain::HOST_ONLY, ki velja samo za trenutni Host.
- RealIp: privzeto se glavam proksi-zahtevkov ne zaupa; po klicu .trusted() se resnični naslov klienta razčleni po prednostnem vrstnem redu CF-Connecting-IP, X-Real-IP in X-Forwarded-For. Če nobena glava ne ustreza ali zaupanje ni omogočeno, se uporabi naslov nasprotne strani povezave.
- CaptchaToken: iz glave zahtevka za ponovni poskus c prebere poverilnico za CAPTCHA, kodirano v base64url, in jo vnese v kontekst, kjer jo lahko vmesnik preveri.
- Cors: podpira CorsOrigin::Any, CorsOrigin::Echo in CorsOrigin::Fixed ter samodejno zajame predhodne preverjalne zahtevke OPTIONS in vrne 204; privzeto se dovoljuje samo content-type, glava za CAPTCHA pa se doda z allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: v fazi vmesne programske opreme preveri zgornjo mejo dolžine telesa zahtevka v bajtih; če jo preseže, vrne 413 Payload Too Large.
- TraceLog: kadar je omogočen ustrezen cilj za beleženje sporočil Info, zabeleži metodo, pot, kodo stanja, naslov nasprotne strani in čas izvedbe v mikrosekundah za vsak zahtevek.

## Vrstični protokol in kode stanja

### Razdelitev zahtevkov in odgovorov na okvire

Metoda zahtevka je fiksno PUT, telo zahtevka pa vsebuje en sam CallLi, kodiran z icode:

- id_li: seznam zaporednih številk klicev; v istem paketu se nobena številka ne ponovi
- func_li: seznam številk funkcij iz množice funkcij
- arg_li: seznam bajtov, v katerih so s icode kodirani ustrezni vhodni parametri

Odgovor vrne HTTP 200; v toku DATA pri HTTP/1.1 z Transfer-Encoding: chunked ali pri HTTP/2 in HTTP/3 se uporablja razdelitev na okvire z eksplicitno dolžino, ki se razčlenjuje neodvisno od meja razdelitve paketov na prenosni ravni:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

V istem paketu se različni call_id-ji zapišejo nazaj po dejanskem vrstnem redu končanja; strežniški pretakalni vmesnik za isti call_id zaporedoma pošlje več okvirov StreamItem, na koncu pa okvir StreamEnd ali okvir z napako. Če je call_id enak 0, to pomeni napako na ravni paketa, kot so neuspešno dekodiranje celotnega paketa ali prekoračitev dovoljenega števila klicev oziroma njihove velikosti.

### Opredelitev kod stanja

Spodnja raven uporablja u8 za predstavljanje stanja posameznega klica, okvir pa rezervira naslednje pomene:

- Ok: enojni klic je uspešen, podatkovno polje pa vsebuje bajte vrnjene vrednosti, kodirane z icode
- StreamItem: pretakanje enega podatkovnega elementa; podatkovno polje vsebuje bajte vrste elementa, kodirane z icode
- StreamEnd: normalni konec pretakanja; podatkovno polje je prazno
- Err: poslovna plast je vrnila napako; podatkovno polje vsebuje bajte vrste napake vmesnika, kodirane z icode
- Captcha: potrebna je preveritev, da gre za človeka; podatkovno polje vsebuje neobvezne podatke izziva CAPTCHA
- NeedSignin: uporabnik ni prijavljen ali je njegova prijava neveljavna
- NoPermission: pomanjkanje dovoljenj
- RateLimit: dosežena je bila omejitev hitrosti
- MissFunc: številka funkcije ne obstaja ali je bila umaknjena
- ArgsInvalid: dekodiranje telesa zahtevka, vhodnih parametrov ali glave zahtevka za CAPTCHA ni uspelo
- BatchLimit: število klicev v paketu ali velikost podatkovnega polja presega zgornjo mejo
- Internal: nepričakovana notranja napaka na strežniku
- MiddlewareErr: vmesna programska oprema je zahtevek zavrnila ali se je izvedba neuspešno končala

### Mehanizem ponovnega poskusa s CAPTCHA-jem

Ko več sočasnih podklicev hkrati sproži Captcha, sprednji del ne združi pojavnih oken za CAPTCHA, temveč za vsak call_id samostojno sproži uporabniško registrirano asinhrono funkcijo za CAPTCHA. Ko se poverilnica pridobi, se enkrat ponovi zahtevek PUT, pri čemer se poverilnica, kodirana v base64url, pošlje neposredno strežniku prek glave zahtevka c.

## Generiranje kode in inkrementalni razvoj

### Skeniranje in parametri ukazov

Orodje ukazne vrstice razčlenjuje parametre z clap_args in skenira javne module ter funkcije v navedeni izvorni direktoriji:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozicijski parameter: pot do izvorne direktorije Rust API (vsebuje mod.rs ali lib.rs)
- --rs: izhodni direktorij za generirane množice Rust, povezave usmerjanja in distributerja
- --js: Izhodni imenik za generirane prednjske kodeke, funkcije vmesnika in deklaracije tipov
- --runtime: Pot za uvoz prednjega runtime v generirani kodec, privzeto ./_.js
- --icode-pkg: Ime paketa osnovnega icode prednjega runtime za uvoz v generirani kodec, privzeto @i18n.site/icode
- --bigint-type: Preslikava navedenih tipovnih aliasov v BigInt kodiranje/dekodiranje (u64n ali i64n), podpira ločevanje z vejicami ali ponovljeno posredovanje

### Generiranje inkrementalno stabilnih številk in struktur vhodnih parametrov

Vsako preskananje najprej prebere obstoječe generirane datoteke in poravnava po polnem imenu funkcije; novim funkcijam se dodelijo zaporedne številke, izbrisane funkcije se ohranijo kot komentarji z rezerviranimi številkami, ki se nikoli ne ponovno uporabijo, če pa se kasneje obnovi funkcija z istim imenom, se nadaljuje z izvirno številko, kar zagotavlja protokolsko združljivost med različnimi različicami med sivo objavo in toplotnim ponovnim zagonom:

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

Vhodni parametri poslovne funkcije, razen okvirnih parametrov, se samodejno obdelajo po naslednjih pravilih:

- Če poslovnih parametrov ni, se neposredno pošlje prazna obremenitev, ne generira pa dodatne strukture.
- Če je edini poslovni parameter že prilagojena struktura, se ta struktura neposredno ponovno uporabi.
- Samostojni skalar, kontejner ali vhodni parameter vložka, kot tudi funkcije z več parametri, v generirani datoteki samodejno sestavijo skrito strukturo vhodnih parametrov, s čimer nosijo icode končno opombo s podatki, kar omogoča kasnejše dodajanje izbirljivih parametrov na konec brez kršenja združljivosti starih odjemalcev.
- Če poslovna funkcija parameter prejme s &str ali &[u8], generirana vhodna struktura samodejno nosi parametra življenjske dobe in izposodi dekodiranje brez kopiranja iz zahtevnega buforja; zaporedni Option parametri na koncu samodejno prejmejo icode oznako privzete vrednosti.

### Sledenje in preverjanje dosegljivosti tipov

Preiskovalnik izhaja iz korenskega tipa vmesnika, ki ga izpostavi vsaka pot, in sledi navzdol po vhodnih parametrih, vračenih vrednostih, vnosih StreamTx ter poslovnih napakah do prilagojenih struktur, vložkov in tipovnih aliasov, ki se sklicujejo prek modulov in delovnih prostorov:

- Generirani so le tisti tipi, ki so dejansko dosegljivi prek vmesnika; notranje zasebne podatkovne strukture se ne izpostavijo prednjemu delu.
- Splošne strukture se razvijejo s monomorfizacijo po dejanskih argumentih vmesnika; tipovni aliasi se samodejno prozorno preslikajo.
- Sinhronizirajte lastnosti skip in konstantne privzete vrednosti na poljih; če privzeta vrednost vsebuje zapleten izraz, ki ga ni mogoče izračunati na statični strani, se med preskananjem javi napaka.
- Za celoštevilčne tipe, ki zahtevajo celotno 64-bitno natančnost, podpira --bigint-type preslikavo navedenega aliasa v BigInt kodiranje/dekodiranje, s čimer se izognemo izgubi natančnosti dvojne natančnosti v brskalniku.
- Če dosegljiv prilagojen tip nima odvoda Encode ali Decode za icode, se v fazi preskananja neposredno določi pot do datoteke in javi napaka.

### Struktura JS izdelkov in neposredno prenašanje komentarjev

V stilu statičnega kompiliranja po zgledu [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) se generiranje prednjega koda izvede s čisto Rustom, brez odvisnosti od gostiteljskega Node ali Bun runtime:

- Strukture in n-trojnke uporabljajo kompaktno predstavitev pozicijskih nizov; v obdobju kompilacije se ponovno uporabljani izvirni kombinaterji izločijo v skupne _e.js in _d.js, tipi s podanim podpisom se samodejno izvozi znova in ponovno uporabi, v kombinaciji s pakovalnikom za razkrševanje po potrebi.
- Za strukture se sinhronizirano generira objekt s konstantami poljskih indeksov, ki podpira razcep nizov in dostop do polj po imenu prek konstant indeksov brez dodatnega stroška ovija objekta.
- Vložki brez obremenitve generirajo imenovan objekt celoštevilčnih konstant, vložki z obremenitvijo generirajo prepoznaven združeni n-trojni tip, poslovni vložki napak in strukture se samodejno vežejo na dekodirnik napak ustreznega klica.
- Vsaka datoteka vmesnika uvozi osnovne klicne primitive iz ./_.js in samodejno veže številko funkcije, kodirnik vhodnih parametrov, dekodirnik izhodnih parametrov in dekodirnik napak.
- Sinhronizirano se ustvari popolna datoteka deklaracij .d.ts, ki z uporabo TypeScript imenovanih n-trojek ohrani vsa imena polj, tipe konstant indeksov polj in definicije variant vložkov.
- Dokumentacijski komentarji iz izvorne Rust kode se samodejno prenesejo na funkcije, parametre, strukture, polja in vložne variante v generiranih .js in .d.ts.

## Ergonomija prednjega dela

### Konfiguracija runtime

Prednji runtime ./_.js izvozi State, StatusError in naslednje okoljske konfiguracijske klešice:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Nastavitev osnovnega naslova vmesnika ali prefiksa poti
setBase('/api')

// Izbirno: prilagoditev zgornje meje skupinskega pošiljanja (privzeto najvišje 64 vnosov na skupino, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registracija asinhorne logike pojavnega okna za verifikačno kodo, vsak sprožilec klice ločeno, brez združevanja
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registracija globalne klešice za kodo stanja, povratna vrednost se lahko uporabi za prekinitev naročila
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Poslovni klici in samodejno skupinsko pošiljanje

Generirane prednje funkcije so skladne s običajnimi asinhronimi funkcijami; runtime vzdržuje čakalno vrsto po poteh in omogoča prenos signal in headers prek zadnjega izbirljivega parametra:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Klici na isto pot znotraj istega kroga dogodkov se prek mikronalog samodejno združijo v eno zahtevo PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Polja se dostopajo prek razcepa ali konstant indeksov strukture, brez dodatnega ovija objekta
const [uid, name] = user
console.log(uid, name, user[User.name])

// Silno tipizirane poslovne napake se samodejno dekodirajo in vržejo
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Napačno geslo')
  }
}

// Stremsko potiskanje s strežnika vrne AsyncIterable, podpira aktivno prekinitve prek AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Zdravo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Pravila za skupinsko pošiljanje in neposredno pošiljanje:

- Enosmerni klici na isto pot vstopijo v čakalno vrsto in ob dodajanju prvega vnosa se sprogramira mikronalog za enoten izplak; ko število vnosov ali število kodiranih bajtov doseže zgornjo mejo, se takoj predčasno pošlje.
- Ponovni klici s glavo zahteve c za verifikačno kodo, prevelike obremenitve, ki prekoračijo prag bajtov na skupino, ter strežniško stremski klici samodejno obidejo čakalno vrsto skupinskega pošiljanja in samostojno oddajo zahtevo PUT, da se pri prekinitvi stremskih zahtev v prednjem delu ne prekineta kratki klici v isti skupini.

## Dinamično predpomnjenje certifikatov

Za scenarije z več domenami TLS in QUIC ponuja kontrakt za nalaganje certifikatov in enojedrske predpomnjenje brez zaklepa:

- Razklopljeno prilagoditev shranjevanja: hio_cert_trait::CertLoader ne zahteva omejitve Send, osnovna plast lahko neposredno drži navlčno lokalno bazeno povezav; load sprejme izbirljivi SNI (ob odsotnosti SNI lahko vrne CertScope::Default) in podpira obseg Exact in Wildcard.
- Sočasno združevanje in izločanje: hio_cert::CertStore se deli prek enojedrke Rc, sočasno prihajajoče hladne naložitve iste domene se združijo v en povratni izvor pod nadzorom časa; podpira strategije izločanja S3-FIFO in LRU, predpomnjenje praznih rezultatov in napak ter redno ozadno čiščenje.
- Varno izbrisovanje poteklih: ob zaznavi poteka certifikata se CertLoader::remove odda z ExpiredCert, ki vsebuje SHA-256 odtis listnatega certifikata, da se v scenariju sočasnega podaljšanja izogne napačnemu brisanju novega certifikata.
- Medprotokolska ponovna uporaba: isti CertStore prek resolve_tcp in resolve_quic ločeno ustvari in predpomni strežniške konfiguracije TCP in QUIC glede na konfigurirane ALPN sezname ter implementira vmesnik SniResolve za neposredno povezavo s TLS rokovanjem.

## Ugodno zapiranje in ponovni zagon brez prekinitve

### Signal za ustavitev in izpraznitev povezav

Strežnik posluša signale za prekinitev in končanje prek hio_signal::ShutdownFlag (Server::with_shutdown_flag ali fasado Server::with_ctrl_c):

- Ob prejemu signala takoj prene sprejemati nove povezave, zbudi prazne dolgotrajne povezave in jih zapre; hkrati aktivnim HTTP/2 in HTTP/3 povezavam posreduje GOAWAY okvir, da obvesti stranke o migraciji.
- Čaka, da zahteve v teku in aktivni tokovi naravno dokončajo v okviru okna drain_timeout; po izteku časa urejeno sprosti preostale povezave in konča proces.

### Vroči ponovni zagon v Linuxu in sodelovanje s systemd

Usmerjeno na arhitekturo neodvisnih dogodkovnih zank na jedro v Linuxu, kjer hio_restart in hio_quic_dcid skupaj omogočata vroči ponovni zagon brez izgube paketov:

- Jedrsko usmerjanje in TCP migracija: Vsako delovno jedro prek SO_REUSEPORT posluša vrata; v Linuxu KernelRouter ustvari skupno tablo preslikav in pripne BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); ko je nova instanca pripravljena, se preklopi generacija active_gen, da nove povezave vstopijo v novi proces, v kombinaciji z net.ipv4.tcp_migrate_req za migracijo rokovanj, ki še niso prevzeta s accept.
- Usmerjanje QUIC na podlagi DCID: QUIC strežnik v ciljni identifikator povezave DcidRoute kodira magično različico, številko generacije in številko delovnega jedra; v oknu posodobitve eBPF program dolgotrajne pakete rokovanja usmeri v novo generacijo, kratkotrajne podatkovne pakete s staro generacijo pa vrne na ustrezno jedro starega procesa, ki s posredovanjem HTTP/3 GOAWAY usmeri stranke v migracijo.
- Sodelovalni tok s systemd: Enota storitve uporablja način Type=notify, SdNotify poroča sistemskemu postrežniku systemd o stanjih Ready, Reloading in Stopping, prek Unix domenskega soketa posreduje deskriptorje datotek BPF tabel preslikav in šele nato obvesti staro instanco o odtoču povezav.
- Povratna raven za razvojna in omejena okolja: V macOS ali okoljih brez pooblaščb CAP_BPF / CAP_NET_ADMIN se avtomatsko zaniže raven na posredovanje deskriptorja poslušalne datoteke prek Unix domenskega soketa SCM_RIGHTS (handoff_listener), v kombinaciji s GOAWAY za odtoč povezav.
