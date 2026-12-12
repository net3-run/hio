# hio_api

hio-ren hari-bereko exekuzio asinkronoan eta [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) kodeatze-deskodeatze binario zutabekarian oinarritutako HTTP (HTTP/1.1, HTTP/2, HTTP/3), ziurtagiri-kutxa dinamikoaren eta fluxu-bidezko tratamendu multzokoaren egitura bateratua.

RPC eskaerek PUT metodoa erabiltzen dute bateratuta; sarrerak, irteerak eta negozio-erroreak icode bidez kodeatzen dira; eskaera bakar batek deialdi aldi bereoan hainbat bideetan egitea eta zerbitzariaren fluxu-bidezko bultzadak onartzen ditu; gainera, hitzarmen hutseko, makrorik gabeko eskaneamendu baten bidez, enumerazio inkrementalak eta arakatzaileko deialdi-moduluak automatikoki sortzen dira.

## Diseinu-helburuak

- Protokolo anitzeko zerbitzari bateratua: lehenespenaz HTTP/1.1 eskaintzen du; ezaugarrien bidez, beharrezkoa denaren arabera TLS, HTTP/2 eta guztiz propioa den QUIC eta HTTP/3 aktiba daitezke; kanpotik bideratze- eta fluxu-bidezko erantzunen abstrakzio koherentea eskaintzen du.
- Hari-bereko, blokeorik gabeko arkitektura: hio-ren nukleo bakoitzeko gertaera-begizta esklusiboaren eredua mantentzen du; bide beroetan ez dira nukleoarteko blokeoak, eragiketa atomikoak edo banaketa dinamikoko koxeak sartzen; bitartekarien katea konpilazioan estatu bakarrekoa bihurtzen da.
- Taldekako tratamendu multzokoa eta fluxu anitzekoa: bideratzean bitartekari independenteak muntzatu ahal izatea onartzen du; bideratze bereko deialdi aldi bereanak PUT bakar batean bildu eta bidaltzen dira; zerbitzariak aldi berean exekutatzen ditu, amaitzearen ordenan markak argi bereizita fluxu bidez itzultzen ditu, eta deialdi bakar batean zerbitzariak etengabe bultzatzea ere onartzen du.
- Buru-idazketen blokeo-mekanismoa: kode-sortzaileak konpilazioan eskaneatzen du interfazearen sinadurak SetCookie edo SetHeader barne hartzen dituen, eta RpcHandler::writes_head sortzen du; zerbitzariak erantzun-buruak bidaltzea atzeratzen du buru-idazketa guztiak amaitu arte; guztiak prest daudenekoan, buruak batera bidaltzen ditu eta fluxu-bidezko irteera berreskuratzen du.
- Nukleo bakarreko, blokeorik gabeko ziurtagiri-kutxa dinamikoak: SNIaren arabera behar diren ziurtagiriak kargatu eta deialdi aldi bereanak bateratzen ditu; maskota-izenen partekaketa eta iraungitzearen ondorengo deialdiak onartzen ditu; kutxa-eremu berak ALPNaren arabera TCPko eta QUICko zerbitzari-konfigurazioak ematen ditu.
- Hitzarmen hutseko, makrorik gabeko kode-sortzea: Rusten sintaxia erabiliz, hitzarmen-direktorioak eta funtzio asinkrono publikoak eskaneatzen ditu; zenbakidun eta berriz erabil ezin diren funtzio-enumerazioak eta banatzaileak inkrementalki mantentzen ditu; [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) prototipoari jarraitzita, beharrezkoa den kodea mantentzen duten JS moduluak eta mota-deklarazio osoak sortzen ditu.
- Tratamendu multzokoaren bateraketa automatiko sentigabea eta berrsaio-berrikuspena: arakatzaileko exekuzioan, bideratzearen arabera mikro-zereginak exekutatzen dira eta deialdiak automatikoki bateratzen dira; zerbitzariaren fluxu-bidezko deialdiak bereizita bidaltzen dira eta bertan behera uzteko aukera dute; berrsaioaren kode-egoera aktibatzen denean, pop-upak ez dira bateratzen; deialdi bakoitza bereizita berrabiarazten da, eta acreditazioak eskaera-buruetan itzultzen dira.
- Etengabearik gabeko berrabiaraztea eta itxitura dotorea: ShutdownFlag seinalea integratuta zerbitzaria hustu eta itzaltzen du; Linuxerako, systemd-rekin batera erabil daitekeen, paketerik galdu gabeko berrabiarazte beroaren prozesua eskaintzen du, TCPko migrazioa eta DCID kodeatzean oinarritutako QUICko nukleo-bideratzea barne.

## Modulu-banaketa

api direktorioak goi-mailako RPC multzoak baino ez ditu gordetzen:

- api/core (hio_api_core): icode-n oinarritutako fluxu-bidezko tratamendu multzokako nukleoa; erantzun-marken argi bereiztea, State egoera-kodeak, Ctx eskaera-testuingurua eta propietateen irakurketa, multzo bereko ateratzaileen kutxa, RpcHandler::writes_head buru-idazketen blokeoa eta StreamTx definitzen ditu.
- api/cookie (hio_api_cookie): gailuaren Cookie bitartekaria eta DeviceId ateratzailea; i Cookie bakar batek luzera finkoko identifikatzaile bat eta jaulkipen-data daramatza.
- api/captcha (hio_api_captcha): berrsaio-berrikuspenerako acreditazio-ateratzailea; c buruko base64url betegabea deskodeatzen du.
- api/gen (hio_api_gen / hio-api-gen): Rusten sintaxia eskaneatzeko eta kodea sortzeko komando-lineako tresna; clap_args oinarrituta parametroak analizatzen ditu, eta inkrementalki egonkorak diren Func enumerazioak, zerbitzari-banatzaileak, aurrealdeko kodeatze-deskodeatze moduluak eta mota-deklarazioak sortzen ditu.
- api/js: arakatzaileko exekuzio-ordena, _.js; mikro-zereginen bidezko tratamendu multzoko ilara, fluxu-bidezko marken deskonposizioa, berrsaio-berrikuspen independentea eta egoera-kodeetarako atxikitako funtzioak eskaintzen ditu.

## Atzeko aldeko ergonomika

### Hitzarmen hutseko, makrorik gabeko interfaze-definizioa

[hpc](https://github.com/i18n-site/hpc) tresnaren direktorio-hitzarmenari jarraituz, erro-direktorioko azpimodulu publikoak eskaneatzean bideratze-taldeak sortzen dira; azpimoduluetako funtzio asinkrono publikoak interfaze gisa zuzenean eskaintzen dira, eta ez da beharrezkoa negozio-funtzioetan makro prozesuak markatzea.

Adibidez, direktorioen mapaketa honako hau da:

- api/mod.rs-eko pub mod pub_api gen::pub_api bideratze-modulu gisa eskaintzen da.
- api/auth.rs-eko pub async fn signin talde horretako interfaze gisa eskaintzen da.

Parametroak motaren arabera automatikoki bereizten dira sintaxi-analisiaren fasean:

- Markoaren primitiboak eta heldulekuak —&Ctx, SetCookie, SetHeader eta StreamTx— ez dira aurrealdeko parametro-zerrendan sartzen.
- Ateratzaileak guztiak Ext bidez adierazten dira; adibidez, Ext(user): Ext<AuthUser>; negozio-motak bide osoarekin idazten dira, hala nola Ext<hio_srv_mw::Ip> eta Ext<hio_api_cookie::DeviceId>, eta zerbitzariaren testuinguruak automatikoki ateratzen ditu.
- Gainerako parametro guztiak deklarazio-ordenaren arabera mapatzen dira aurrealdeko deialdiko sarrera-parametroetara, eta denak icode bidez transmititzen dira.

Negozio-funtzio bat idazteko adibidea:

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

// Deialdi unarioa: errorea mota pertsonalizaturik ez denean, bigarren parametro generikoa eska daiteke
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Ateratzaile pertsonalizatua eta negozio-errore mota sendoa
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

// Erantzun-buruak idazteko interfazea: sinadurak SetCookie edo SetHeader barne hartzen dituenean, sortutako kodean writes_head egia gisa markatzen da
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Berrsaioaren kode-egoera itzultzea, challenge balio aukeragarriarekin batera
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Negozio-erroreak ? bidez automatikoki bihurtzen dira errorea-mota sendoko fotogramak
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Zerbitzariaren fluxu-bidezko bultzada: StreamTx bidez elementuak etengabe bidaltzea
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Bezeroa deskonektatzen denean, send-ek errorea itzultzen du; berehala amaitzen da eta goiko zereginaren baliabideak askatzen dira
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ateratzaileak eta multzo bereko kutxa

Multzo bereko deialdi aldi bereenek eskaera-testuinguru berbera, Ctx, partekatzen dute. Ateratzaile pertsonalizatu batek Extract implementatzen duenean, multzo berean TypeIdaren arabera hari-bereko testuinguruan biltegiratzen da; horrela, aldi bereko azpideialdi askok ez dute saio-egoera edo datu-basea behin eta berriz kontsultatzen.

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
      // Markoaren egoera-kodearekin azpideialdi hau zuzenean amaitzea
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Buru-idazketen blokeoa eta exekuzio aldi berekoa

HTTPko erantzun-buruak erantzunaren lehen blokearen aurretik bidali behar dira; bestela, zerbitzariak ezin ditu Set-Cookie mezuak bidali.

Kode-sortzaileak RpcHandler::writes_head(&self, func_id: u32) -> bool sortzen du, negozio-funtzioaren sinaduraren arabera. Zerbitzariak irteera-modua aldatzen du, multzoan buru-idazketetarako deialdirik dagoen ala ez arabera:

- Multzo arruntek buru-idazketetarako interfazerik ez badute, kanpoko bitartekariak buruak idatzi bezain laster HTTPko erantzun-buruak bidaltzen ditu, eta azpideialdiak aldi berean exekutatzen dira, amaitzearen ordenan markak itzultzeko.
- Batch batek idazketa-buru interfazeak baditu, azpiedeitzeko deietan guztiek aldi berean hasten dute, baina HTTP erantzun-buruak idazketa-buru interfaze guztiak amaitu arte atzeratzen dira; lehenetsi amaitzen diren deietako markoak memoria-buferran gordetzen dira, eta azken idazketa-buru interfazeak amaitzen duenean edo aurretik irten daenean erantzun-buruak konbinatu eta berehalako bidaltzen dira, ondoren bufera hustu eta pasabide zuzeneko fluxu-irteera berrezartzeko.

### Bideraketa, middlewarea eta abiapuntua

Bideraketak kate formatuko muntaketa generikoa erabiltzen du, HTTP ohiko bideraketa eta talde-tarte uneko prozesamenduko bideraketa elkarrekin bizi daitezen; bideraketa eta middleware guztiak konpilazioan konbinatzen dira modu monotipuan, banaketa dinamikoaren kosturik gabe. Geruzak erregistro-ordenan barrutik kanpora inguratzen dira, eta geratuagoenak kanpoaldean daude, lehenetsi jasotzen dituztelako eskaerak.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Talde publikoa: gailu-identifikatzailearen Cookie middlewarea jartzen da
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Autentifikazio-taldea: beharrezkoa bada, middleware independentea jartu ondoren bideraketa nagusian sartu daiteke
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // HTTP ohiko bideraketa
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Kanpoko middleware publikoa
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Gailuaren Cookiearen hedadura-eremua zehazki gaitutako kredentzialak behar ditu
        .with_credential(true)
        // Berrikuspen-kodearen berrsaio-burua zehazki onartu behar da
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

Beheko hio_srv::Serverrek bultzadarako sarrera esplizituak eskaintzen ditu: Server::on(core, addr) eta Server::with_listener(listener); h3 ezaugarria gaituz gero, with_alt_svc eta serve_h3(app, h3_cfg) bidez ataka berean aldi berean HTTP/1.1, HTTP/2 eta HTTP/3 zerbitzatu daitezke, bideraketa, middleware eta itxera-seinale berak partekatuz.

### Middlewarea eta eskaera-tresnak

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) eta [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) erreferentzia gisa, hari-bereko middleware gisa eta ateratzaile gisa lortu dira. Gailuaren Cookiea `hio_api_cookie` moduluak eskaintzen du, HTTP orokorreko middlewarea `hio_srv_mw` moduluak, eta berrikuspen-kodearen kredentzialak `hio_api_captcha` moduluak:

- CookieI: i Cookie bakarra erabiltzen du; balioa hamasei byteko gailu-identifikatzailea eta lau karaktereko luzera finkoko jaulki-data da; falta edo baliogabea denean, ausazko byteak sortu eta base64url bidez kodetu eta bidaltzen dira, atributuak HttpOnly, Secure, Path=/ eta Partitioned izanik, baliozko epea 400 eguneko gehienerako muga izanik.
- Berrautoketa automatikoa: jaulki-eguna lehenetsitako berrautoketa-tartea (gutxi gorabehera 12 egun) gainditzen bada, edo etorkizunean badago, i bera berridatzi eta jaulki-eguna eguneratzen da; tartean dauden eskaerek ez dute erantzun-bururik idazten. Ertze-protokoldunak lehen 22 karaktereak hartzen ditu bideraketa-giltza egonkor gisa.
- Domina-politika: lehenetsiz, CookieDomain::AUTO_TLD erabiltzen da eskaerako Hostetik azken domeinu nagusiaren etiketa ateratzeko (etiketa-kopurua with_tld_level bidez doitu daiteke); halaber, CookieDomain::fixed domeinu finko bat zehazteko eta CookieDomain::HOST_ONLY gailuaren Host berean soilik jarduteko aukerak eskaintzen dira.
- RealIp: lehenetsiz, ez dira proxiaren eskaera-buruak fidatzen; .trusted() deituta, bezeroaren benetako helbidea honako ordena prioritate honetan aztertzen da: CF-Connecting-IP, X-Real-IP, X-Forwarded-For; bat ere ez bada, edo fidagarritasuna gaituta ez bada, konexioaren muturreko helbidera itzultzen da.
- CaptchaToken: c berrsaio-eskaera-buruko base64url bidez kodetutako berrikuspen-kodearen kredentziala irakurtzen du eta testuinguruan txertatzen du, interfazeak egiaztatzeko.
- Cors: CorsOrigin::Any, CorsOrigin::Echo eta CorsOrigin::Fixed aukerak onartzen ditu; OPTIONS aurrekontsultak automatikoki blokeatzen ditu 204 itzultzeko; lehenetsiz content-type soilik onartzen da, berrikuspen-kodearen burua allow_header(hio_api_captcha::CAPTCHA_HEADER) bidez gehitzen delarik.
- BodyLimit: middleware-fasean egiaztatzen du eskaera-gorputzaren byte-kopuruaren gehienerako muga; gaindituz gero, 413 Payload Too Large itzultzen du.
- TraceLog: dagokion Info log-helburua gaituta, eskaera bakoitzaren metodoa, bidea, egoera-kodea, muturreko helbidea eta mikrosegundotan neurtutako iraupena erregistratzen ditu.

## Lerroko protokoloa eta egoera-kodeak

### Eskaera eta erantzun markatze banaketa

Eskaera-metodoa PUT finkoa da, eta gorputza icode bidez kodetutako CallLi bakarra da:

- id_li: deietako sekuentzia-zenbaki zerrenda; batch berean sekuentzia-zenbakiak ez dira bikoizten
- func_li: funtzioen enumerazio-zenbaki zerrenda
- arg_li: sarrera-parametroei dagozkien icode bidez kodetutako byte zerrenda

Erantzunak HTTP 200 itzultzen du; HTTP/1.1 Transfer-Encoding: chunked edo HTTP/2, HTTP/3 DATA fluxuaren barruan luzera esplizituarekin markatutako banaketa erabiltzen da, deskonposizioa garraio-geruzaren pakete-mugak independenteak direlari:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Batch bereko call_id desberdinak benetako osaketa-ordenan idazten dira; zerbitzariaren interfaze fluxuak call_id berarentzat StreamItem marko bat edo gehiago bidaltzen ditu jarraian, eta ondoren StreamEnd edo marko erroneoa. call_id 0 denean, batch mailako marko-errorea adierazten du —deskodeatze hutsa, kopuru edo bolumenaren muga gainditzea—.

### Egoera-kodeen definizioa

Beheko geruzak u8 erabiltzen du deita bakoitzaren egoera adierazteko; markoak honako esanahia mantentzen du:

- Ok: deita bakarra arrakastaz amaitu da; karga itzulitako balioaren icode byteak dira
- StreamItem: fluxu bidezko datu-errenka bat; karga elementu-motaren icode byteak dira
- StreamEnd: fluxu bidezko bultzada arrazoiak amaitu da; karga hutsa da
- Err: aplikazio-geruzak errorea itzuli du; karga interfazearen errorea den icode motaren byteak dira
- Captcha: erabiltzailearen egiaztapena behar da; karga aukerako berrikuspen-kodearen erronka-datuak dira
- NeedSignin: saioa hasi gabe dago edo saioaren egoera baliozkotzat ez da
- NoPermission: baimenak nahikorik ez
- RateLimit: abiadura-mugaketa aktibatu da
- MissFunc: funtzio-zenbakia ez dago edo desaktibatuta dago
- ArgsInvalid: eskaera-gorputza, sarrera-parametroak edo berrikuspen-kodearen eskaera-burua deskodetu ezin izan dira
- BatchLimit: batch bateko deita-kopurua edo kargaren bolumena gehienerako muga gainditu du
- Internal: zerbitzariaren barne-erroera espero gabea
- MiddlewareErr: middlewareak eskaera baztertu edo exekuzioan huts egin du

### Berrikuspen-kodearen berrsaio-mekanismoa

Azpiedietakoen deita aldi berean Captcha aktibatzen dutenean, aurrealdeenak ez du berrikuspen-kodearen leihoa konbinatzen; horren ordez, call_id bakoitzarentzat erabiltzaileak erregistratutako berrikuspen-kodearen funtzio asinkronoa aktibatzen du bereizita. Kredentziala lortu ondoren, PUT eskaera bakarra berridatzen da, eta HTTP c eskaera-buruaren bidez base64url bidez kodetutako kredentziala zuzenean bidaltzen zaio zerbitzariari.

## Kode-sorkuntza eta bilakaera handikada bakoitzean

### Eskaneatzea eta komando-parametroak

Komando-lerroko tresnak clap_args bidez analizatzen ditu parametroak, eta adierazitako iturri-direktorioaren barruko modul publikoak eta funtzioak eskaneatzen ditu:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Posizio-parametroa: Rust APIren iturri-direktorioaren bidea (mod.rs edo lib.rs duena)
- --rs: sortutako Rust enumerazioen, bideraketa-betetzeen eta banatzaileen irteera-direktorioa
- --js: sortutako aurrekoda kodekatze-dekodifikazioa, interfaze funtzioak eta mota-deklarazioen irteera-kataldea
- --runtime: sortutako kodetan aurreko exekuzio-gararia inportatzeko bidea, lehenetsia ./_.js
- --icode-pkg: sortutako kodetik icode oinarrizko runtime pakete-izena inportatzeko, lehenetsia @i18n.site/icode
- --bigint-type: zehaztutako mota-aliasak BigInt kodekatze-dekodifikatzeara (u64n edo i64n) mapatzen ditu, komaz banatuta edo errepikatu ahal izateko

### Zerrenda inkremental egonkorrak eta sarrera-argumentu egiturak sortzea

Eskaneatze bakoitzean lehenengo sortutako fitxategi existenteak irakurtzen dira, funtzio izen-osoa erabiliz jatorrizko zenbakiak lerrokatuz; funtzio berriei jarraian zenbakiak esleitzen zaizkiete, ezabatutako funtzioek komentario batez zenbaki-tokia gordetzen dute (inola ere ez dira bererabiltzen), eta izen bera berreskuratzen bada zenbaki jatorria mantentzen da, kanari banaketetan eta bero-berabiarazteetan aurreko eta berriko bertsioen arteko protokolo-kompatibiltasuna bermatuz:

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

Negozio funtzioen marko-argumentuetarako sarrera-argumentuak, hurrengo arauen arabera automatikoki kudeatzen dira:

- Negozio-argumenturik ez dagoenean, zuzenean karga hutsa bidaltzen da, ez da struktura gehigarrrik sortzen.
- Negozio-argumentu bakarra dagoenean eta berez struktura eztabaidatua bada, struktura hori zuzenean erabiltzen da.
- Eskalar, kontainer edo zenbakitzaile sarrera-argumentu bakarrak, zein hainbat argumentu dituzten funtzioek, automatikoki sarrera-eztabaida struktura ezkutuko bat osatzen dute sortutako fitxategian, icode metadatu-ama oharrak eraman ditzatelako, geroago amaieran aukerako argumentuak gehitzeko moduan, bezero zaharren konpatibiltasuna hausten ez den bitartean.
- Negozio funtzioek &str edo &[u8] bidez argumentuak jaso badituzte, sortutako sarrera-strukturak automatikoki bizitza-denbora parametroak eramaten ditu eta eskaera-buferrako zero-kopia mailegatu-ehortzea egiten du; amaieran jarraian dauden Option parametroei icode balio lehenetsi-markak gehitzen zaizkie automatikoki.

### Mota-iragashkortasunaren jarraipena eta egiaztapena

Eskaneatzaileak bide bakoitzak erakusten dituen interfaq mota erroetatik abiatuta, sarrera-argumentuen, itzulpen-balioen, StreamTx sarraien eta negozio-akatsen bidez beherantz jarraikitzen ditu modulu arteko eta lan-guneetako erreferentziei lotutako struktura eztabaidatuak, zenbakitzaileak eta mota-izenak:

- Interfaqek benetan iragashi ditzaketen motak bakarrik sortzen dira; barneko datu-struktura pribatuak ez dira aurrekoa erakusten.
- Struktura jenerikoak interfaq argumentu errealei erreparatuz monomorphizatzen eta hedatzen dira; type izenak automatikoki modu gardenean mapatzen dira.
- Sarbideetako skip eta konstante default atributuak sinkronizatzen dira; balio lehenetsiak statikoki balia ezin den adierazpen konplexurik badu, akatsa ematen da eskaneatzean.
- Sei berrogeita bit-ko zehaztasun osoa behar duten osoko motentzat, --bigint-type bidez adierazitako izena BigInt kodetza/dekodetza mapatzea egin daiteke, nabigatzaileko biko zehaztasun flotagarriko zehaztasuna galtzea saihesteko.
- Iragashi dezakeen mota eztabaidatuak icode-en Encode edo Decode eratorpenik gabe badago, eskaneatze-fasean zuzenean fitxategi-bidea kokatzen da eta akatsa ematen da.

### JS produktuaren egitura eta oharren pasabidea

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) konpilazio estatikoko estiloa jarraituz, aurreko kode-sortzea puru Rustean egiten da, egoitza Node edo Bun exekuzio-garairik ez behar:

- Struktura eta metak posizio-zerrenda konpaktuak mantentzen dituzte adierazpen gisa; konpilazio-unean, berriz erabilitako konbinatore natiboak partekatutako _e.js eta _d.js fitxategietara atera dira, lerro bereko sinadura-motak automatikoki berrondu dira erabilera iragankorrako, paketatzailearekin bat eginez tre-shaking egiteko eskariaz.
- Struturei sarbide-erreferentzia konstante-objektuak sortzen zaizkie sinkronikoki, zereen desera bidez zein erreferentzia konstante bidez izenaren arabera sarrerak sar daitezkeela, objektu-lasterrari zer gastu mantenduz.
- Kargarik gabeko zenbakitzaileek izendutako osoko konstante-objektuak sortzen dituzte, kargadun zenbakitzaileek bereizgarriko metak elkartuak sortzen dituzte, eta negozio-akats zenbakitzaileak eta strukturaek deialdi dagokion akats-ehurgailuari lotzen zaizkie automatikoki.
- Interfaq fitxategi bakoitzak ./_.js-tik oinarrizko deialdi-primatuak inportatzen ditu, funtzio-zenbakiak, sarrera-kodeatzaileak, irteera-ehurgailuak eta akats-ehurgailuak automatikoki lotuz.
- .d.ts deklarazio fitxategi osakorra sortzen da sinkronikoki, TypeScript izendutako metak erabiliz sarrera izen guztiak, sarrera-erreferentzia konstante motak eta zenbakitzaile-barianza definizioak mantenduz.
- Rust iturburu-kodeko dokumentazio-oharrak ateratzen dira, eta automatikoki sortutako .js eta .d.ts-ko funtzioetara, parametroetara, struturetara, sarrerara eta zenbakitzaile-barianzaetara pasatzen dira.

## Aurreko ergonomika

### Exekuzio-garaiaren konfigurazioa

Aurreko exekuzio-garaiak ./_.js-tik State, StatusError eta hurrengo ingurune-konfigurazio haizeak esportatzen ditu:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Interfaze oinarrizko helbidea edo bide aurretikoa ezarri
setBase('/api')

// Aukera: talde-igorpen muga doitu (lehenetsia: gehienez berrogeita laukoto sarrera taldeka, berrogeita sei berrogeita sei KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Egiaztapen-kode asinhronoko logika erregistratu, berriz gertatzen denean bereiz deia egiten da, elkarrekin ez dira batzen
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Globalko egoera-akats haizea erregistratu, itzulpen-balioa harpidetza utzitzeko erabil daiteke
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### // Negozio deialdiak eta talde-igorpen automatikoa

Sortutako aurreko funtzioak ohiko funtzio asinhronoekin bat datoz; exekuzio-garainean, bide bakoitzeko zaindako ilara mantentzen da, eta azken parametro aukerakoaren bidez signal eta headers igar daitezke:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Ekintza-ziklo berean bide berean bidalitako deiak mikro-lan bidez automatikoki PUT bakarrera batzen dira
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Sarrerak deskonposapen bidez edo struktura erreferentzia konstante bidez sar daitezke, objektu-lasterrari gehigarririk gabe
const [uid, name] = user
console.log(uid, name, user[User.name])

// Motaz indartsuak diren negozio-akatsak automatikoki ehortzen dira eta gero bota egiten dira
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Pasahitz akatsa')
  }
}

// Zerbitzariko igorpen flotalean AsyncIterable itzultzen da, AbortSignal bidezki eteteko
const ac = new AbortController()
for await (const chunk of complete('Kaixo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Talde-igorpena eta zuzen-igorpenaren arauak:

- Bide bereko deialdi unarioak ilaran sartzen dira eta lehen sarrera gehitzen denean mikro-lan bat programatzen da ia guztiak isurtzeko; ilarako sarrera-kopurua edo kodetu byte kopurua muga lortzen duenean, aurretik bidaltzen da berehala.
- Egiaztapen-kode c goiburua daramatzeten deialdi erratzen, taldeko byte-muga gainditzen duten kargak handiak eta zerbitzariko deialdi flotalek automatikoki talde-ilara bukratzen dute, PUT eskaera independenteak abiaraziz, aurreko deialdi flotalea utzita bateko deialdi laburrak akatsen eteten diren saihesteko.

## Zertifikatu dinamikoen cachea

Zenbait domeniako TLS eta QUIC eszenatokiaz, zertifikatu kargatutako kontratua eta nukleo berriko blokerik gabeko cachea ematen dira:

- Biltegiratze desberdina: hio_cert_trait::CertLoader-k ez du Send mugarrik behar, oinarrizko geruzak zuzenean heldu ditzake tresna-zerbitzarri konexio-pila; load-ek SNI aukerakoa jaso dezake (SNI gabean CertScope::Default itzul daiteke), eta Exact eta Wildcard muga sostengatzen ditu.
- Ganbidurak batzea eta irautera: hio_cert::CertStore nukleo bakarrako Rc bidez partekatuta dago, bide bereko dargotako karga hotzak jatorriko deialdi bakarrera batzen dira timeout kontrolarekin; S3-FIFO eta LRU irautera estrategia, huts-emaitzak eta akats negatibo cachea eta atzeko garbiketa denbora-tartekoak sostengatzen dira.
- Itzulpena seguru ezabatzea: zertifikatuaren iraupena detektatzen denean, CertLoader::remove-i dagozkion ExpiredCert bat igortzen da, zer zertifikatuaren SHA-256 hornekin, gainjartutako berriztatze eszenatoketan berri zertifikatuak akatsen ezabatzea saihesteko.
- Protokolo arteko erabilera: CertStore berdinak resolve_tcp eta resolve_quic bidez ALPN zerrenda konfiguratuaren arabera zerbitzari TCP eta QUIC konfigurazioak sortu eta cachetan ditu, eta SniResolve interfaqa TLS aurkikuntzari zuzenean lotzeko.

## Etenda ederra eta zer etendako berrabiaraztea

### Etenda seinalea eta konexioen isurketa

Zerbitzariak hio_signal::ShutdownFlag bidez (Server::with_shutdown_flag edo Server::with_ctrl_c interfazearen bidez) zaintzen ditu eten- eta amaiera-seinaleak:

- Seinalea jasotzean, berehala geldiarazten ditu konexio berrien sarrera, esnatzen ditu inaktibo dauden konexio luzeak eta itxi egiten ditu; aldi berean, GOAWAY markak bidaltzen dizkie aktibo dauden HTTP/2 eta HTTP/3 konexioei, bezeroak migraziora bideratzeko.
- Zain dauden eskaerak eta fluxu aktiboak drain_timeout leihoan bere kabuz amaitzea itxaroten da; denbora mugatua igaro ondoren, geratzen diren konexioak ordenan berrerosi eta prozesua amaitzen du.

### Linux-eko berrabiarazte beroa systemd-ekin batera

Linux-eko nukleo bakoitzerako zirkuitu itxi independenteetarako arkitektura da, eta hio_restart eta hio_quic_dcid elementuekin batera gauzatzen du paketerik galdetu gabe berrabiarazte beroa:

- Kernelaren trafiko-banaketa eta TCP migrazioa: nukleo lanbide bakoitzak SO_REUSEPORT bidez entzuten du ataka; Linux-en, KernelRouter-ek partekatutako mapaketa-taula bat sortzen du eta BpfProg bat muntatzen du (BPF_PROG_TYPE_SK_REUSEPORT). Instalazio berria prest dagoenean, active_gen bertsioa aldatzen da, konexio berriak prozesu berrian sartu daitezen; horrekin batera, net.ipv4.tcp_migrate_req aukerak onartu gabeko esku-higikorrak migrazioa egiten laguntzen du.
- DCID-an oinarritutako QUIC erutea: QUIC zerbitzariak bertsioaren zenbaki magikoa, bertsio-zenbakia eta nukleo lanbidearen zenbakia DcidRoute konexio-identifikatzailean kodetzen ditu. Eguneratze-leihoan, eBPF programak buru luzeeko esku-higikorrak bertsio berriari bidaltzen dizkio, eta buru laburreko datu-pakete zaharrak prozesu zaharreko nukleo dagokionera itzultzen ditu; prozesu zaharrak, halaber, HTTP/3 GOAWAY mezuak bidaltzen ditu bezeroak migrazioa egitera bideratzeko.
- systemd-ekin baterako prozesua: zerbitzu-unitateak Type=notify modua erabiltzen du; SdNotify bidez Ready, Reloading eta Stopping egoerak jakinarazten dizkio systemd-i, eta Unix domeinuko soket bidez BPF mapaketa-taularen deskribatzaileak transferitu ondoren, prozesu zaharrari hura husteko jakinarazten dio.
- Garapen-makinetarako eta ingurune mugatuetarako atzeraegitea: macOS-n edo CAP_BPF / CAP_NET_ADMIN baimenik gabeko inguruneetan, automatikoki atzera egiten da Unix domeinuko soket bidezko SCM_RIGHTS (handoff_listener) mekanismora, entzuteko deskribatzaileak transferitzeko, eta GOAWAY mezuarekin batera konexioak husten ditu.
