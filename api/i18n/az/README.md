# hio_api

hio treddə yerli asinxron iş mühiti və [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) sütunlu ikili kodlaşdırma/çözülmə əsasında vahid HTTP (HTTP/1.1, HTTP/2, HTTP/3), dinamik sertifikat keşləməsi və axınla toplu emal çərçivəsi.

RPC sorğularında vahid şəkildə PUT istifadə olunur; giriş, çıxış və biznes səhvləri icode ilə kodlaşdırılır. Tək sorğu çoxkanallı paralel çağırışları və server tərəfli axınla göndərişləri dəstəkləyir; sırf müqavilə əsaslı sıfır makro skanlama vasitəsilə artımlı enumlar və brauzer tərəfli çağırış modulları avtomatik yaradılır.

## Dizayn hədəfləri

- Çoxprotokollu serverin vahidləşdirilməsi: standart olaraq HTTP/1.1 təqdim olunur; xüsusiyyətlərə əsasən TLS, HTTP/2 və tamamilə öz tərtibatı QUIC, HTTP/3 ehtiyac üzrə aktivləşdirilir və xaricə vahid marşrutlaşdırma ilə axınla cavab abstraksiyaları təqdim edilir.
- Treddə yerli sıfır kilidli arxitektura: hio-nun hər nüvəyə xas hadisə dövrü modeli davam etdirilir; isti yollarda nüvələrarası kilidlər, atomik əməliyyatlar və dinamik paylama qutulaşdırması tətbiq edilmir, vasitəçi zənciri kompilyasiya zamanı monostata çevrilir.
- Qruplu toplu emal və çoxkanallı axın: marşrutlara müstəqil vasitəçilər əlavə etmək mümkündür; eyni marşrut üzrə paralel çağırışlar bir PUT sorğusunda birləşdirilərək göndərilir, server onları paralel icra edir və tamamlanma sırasına uyğun olaraq aydın çərçivələmə vasitəsilə axınla geri yazır. Həmçinin tək çağırış zamanı serverin davamlı göndərişləri dəstəklənir.
- Başlıq yazma maneə mexanizmi: kod generatoru kompilyasiya zamanı interfeys imzalarında SetCookie və ya SetHeader olub-olmadığını skan edir və RpcHandler::writes_head yaradır. Server bütün başlıq yazma çağırışları başa çatana qədər cavab başlıqlarını göndərməyi təxirə salır, hamısı hazır olduqdan sonra başlıqları birləşdirib axınla çıxışı bərpa edir.
- Tək nüvə, kilidsiz dinamik sertifikat keşi: SNI əsasında ehtiyac üzrə yüklənir və paralel sorğular birləşdirilir; wildcard paylaşımı və müddəti bitmiş sertifikatlar üçün geri çağırma dəstəklənir. Eyni keş nümunəsi ALPN-ə uyğun olaraq TCP və QUIC server konfiqurasiyalarını ayrıca çıxarır.
- Sırf müqavilə əsaslı sıfır makro kod yaradılması: Rust sintaksisi vasitəsilə müqavilə qovluqları və açıq asinxron funksiyalar skan edilir; nömrələri heç vaxt təkrarlanmayan funksiya enumları və paylayıcılar artımlı şəkildə saxlanılır. [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ilə uyğunlaşdırılaraq tələb üzrə ağac budaması edilmiş JS modulları və tam tip bildirişləri yaradılır.
- Qeyd-şərtsiz avtomatik birləşdirmə və doğrulama kodu ilə təkrar cəhd: brauzer iş mühiti marşruta görə mikrotapşırıqları icra edərək avtomatik birləşdirmə aparır; server tərəfli axın çağırışları müstəqil göndərilir və ləğv edilə bilər. Doğrulama kodu status kodu yarandıqda pop-up birləşdirilmir, çağırışlar ayrı-ayrılıqda təkrar göndərilir və etimadnamələr sorğu başlıqları vasitəsilə geri ötürülür.
- İnterruptsiz yenidən başladılma və səlis söndürmə: ShutdownFlag siqnalı ilə söndürmə zamanı növbələrin boşaldılması inteqrasiya olunur; Linux üçün systemd ilə uyğun, paket itkisiz isti yenidən başladılma prosesi təqdim edilir və bu proses TCP köçürülməsini, eləcə də DCID kodlaşdırmasına əsaslanan QUIC nüvə marşrutlaşdırmasını əhatə edir.

## Modulların bölünməsi

api qovluğunda yalnız yuxarı səviyyəli RPC dəsti saxlanılır:

- api/core (hio_api_core): icode əsaslı axınla toplu emal nüvəsi; aydın cavab çərçivələməsini, State status kodlarını, Ctx sorğu kontekstini və atributların oxunmasını, eyni partiyada çıxarıcı keşini, RpcHandler::writes_head başlıq yazma maneəsini və StreamTx-i müəyyən edir.
- api/cookie (hio_api_cookie): cihaz Cookie vasitəçisi və DeviceId çıxarıcısı; hər bir i Cookie sabit uzunluqlu identifikator və buraxılış tarixini daşıyır.
- api/captcha (hio_api_captcha): doğrulama kodu ilə təkrar cəhd üçün etimadnamə çıxarıcısı; c başlığında yerləşən doldurulmasız base64url-u dekod edir.
- api/gen (hio_api_gen / hio-api-gen): Rust sintaksisi skanlama və kod yaradma komanda aləti; parametrləri clap_args əsasında təhlil edir, artımlı və sabit Func enumları, server paylayıcısı, frontend kodlaşdırma/çözmə modulları və tip bildirişləri yaradır.
- api/js: brauzer tərəfli iş mühiti _.js; mikrotapşırıqlar üçün avtomatik birləşdirmə növbəsi, axınla çərçivələməni təhlil etmə, doğrulama kodu üzrə müstəqil təkrar cəhd və status kodu qarmaqları təqdim edir.

## Arxa plan ergonomiyası

### Sırf müqavilə əsaslı sıfır makro interfeys tərifləri

[hpc](https://github.com/i18n-site/hpc) qovluq müqaviləsinə uyğun olaraq, kök qovluqdakı açıq alt modullar müvafiq marşrut qrupları kimi skan edilir; alt modullardakı açıq asinxron funksiyalar birbaşa interfeys kimi açıqlanır və biznes funksiyaları üzərində prosedural makrolar işarələmək tələb olunmur.

Məsələn, qovluq uyğunlaşdırması aşağıdakı kimidir:

- api/mod.rs daxilindəki pub mod pub_api, gen::pub_api marşrut modulu kimi açıqlanır.
- api/auth.rs daxilindəki pub async fn signin həmin qrup daxilində interfeys kimi açıqlanır.

Parametrlər tipinə görə sintaksis təhlili mərhələsində avtomatik fərqləndirilir:

- Çərçivə primitivləri və tutacaqları, o cümlədən &Ctx, SetCookie, SetHeader və StreamTx, frontend parametrlər siyahısına daxil edilmir.
- Çıxarıcılar vahid şəkildə Ext vasitəsilə elan edilir; məsələn, Ext(user): Ext<AuthUser>. Biznes tipləri tam yolla yazılır, məsələn, Ext<hio_srv_mw::Ip> və Ext<hio_api_cookie::DeviceId>; onlar server konteksti tərəfindən avtomatik çıxarılır.
- Qalan bütün parametrlər elan olunma sırasına uyğun olaraq frontend çağırışının giriş parametrlərinə xəritələnir və bütövlükdə icode ilə kodlaşdırılaraq ötürülür.

Biznes funksiyasının yazılış nümunəsi:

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

// Birməntiqəli çağırış: xüsusi səhv növü tələb olunmadıqda ikinci generik parametr atlanır
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Xüsusi çıxarıcı və güclü tipli biznes səhvləri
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

// Cavab başlıqlarını yazan interfeys: imzada SetCookie və ya SetHeader olduqda, yaradılan kodun writes_head metodunda true kimi işarələnir
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Doğrulama kodu status kodu qaytarır və isteğe bağlı challenge yükü daşıyır
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Biznes səhvləri ? operatoru vasitəsilə avtomatik olaraq güclü tipli səhv çərçivələrinə çevrilir
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server tərəfli axınla göndəriş: StreamTx vasitəsilə elementlər davamlı göndərilir
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Müştəri bağlantını kəsəndə send səhv qaytarır, dərhal çıxış edilir və yuxarı axındakı tapşırıq sərbəst buraxılır
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Çıxarıcılar və eyni partiyada keşləmə

Eyni partiyadakı paralel çağırışlar eyni sorğu konteksti Ctx-i paylaşır. Xüsusi çıxarıcı Extract-i həyata keçirdikdən sonra eyni partiyada TypeId əsasında treddə yerli kontekstdə keşlənir; bununla da bir neçə paralel alt çağırışın giriş vəziyyətini və ya verilənlər bazasını təkrar sorğulamasının qarşısı alınır.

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
      // Cari alt çağırışı birbaşa çərçivə status kodu ilə dayandırır
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Başlıq yazma maneəsi və paralel icra

HTTP cavab başlıqları ilk cavab gövdəsi bloku göndərilməzdən əvvəl mütləq ötürülməlidir; əks halda server daha sonra Set-Cookie göndərə bilməz.

Kod generatoru biznes funksiyasının imzasına əsasən RpcHandler::writes_head(&self, func_id: u32) -> bool yaradır. Server partiyada başlıq yazma çağırışlarının olub-olmadığına görə çıxış rejimini dəyişir:

- Adi partiyada başlıq yazan interfeys olmadıqda, xarici vasitəçi başlıqları yazdıqdan dərhal sonra HTTP cavab başlıqlarını göndərir, alt çağırışlar isə paralel icra olunur və çərçivələr tamamlanma sırasına uyğun olaraq geri yazılır.
- Partiya yazma başlığı interfeysləri ehtiva etdikdə bütün alt çağırışlar yenə də eyni anda konkurrent şəkildə başladılır, lakin bütün yazma başlığı interfeysləri tamamlanana qədər HTTP cavab başlıqlarının göndərilməsi gecikdirilir; əvvəl tamamlanan adi çağırış çərçivələri müvəqqəti olaraq yaddaş buferində saxlanılır. Sonuncu yazma başlığı interfeysi tamamlandıqda və ya vaxtından əvvəl başa çatdıqda cavab başlıqları birləşdirilərək dərhal göndərilir, ardından bufer boşaldılır və birbaşa axın çıxışı bərpa olunur.

### Marşrutlaşdırma, vasitəçi proqramlar və işə salma

Marşrutlar zəncirvari ümumi tipli quraşdırmadan istifadə edir və adi HTTP marşrutları ilə qruplu yığım marşrutlarının yanaşı mövcud olmasına imkan verir; bütün marşrutlar və vasitəçi proqramlar kompilyasiya zamanı tək instanslı şəkildə birləşdirilir, dinamik paylama xərci yoxdur. Qatlar qeydiyyat ardıcıllığına görə daxiləndən xaricə doğru bürünür; sonradan qeydə alınan qatlar xarici tərəfdə yerləşir və sorğuları ilk olaraq onlar qəbul edir.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Açıq qrup: qurğu identifikasiyası Cookie vasitəçi proqramını qoşma
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Avtorizasiya qrupu: ehtiyaca görə müstəqil vasitəçi proqramlar qoşulduqdan sonra əsas marşruta daxil edilə bilər
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Adi HTTP marşrutu
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Ümumi xarici vasitəçi proqram
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Qurğu Cookie-si üçün domenlərarası sorğularda etimadnamənin aktivləşdirilməsi açıq şəkildə tələb olunur
        .with_credential(true)
        // Doğrulama kodu yenidən cəhd başlığının açıq şəkildə icazə verilməsi tələb olunur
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

Aşağı səviyyəli hio_srv::Server sürücünün açıq giriş nöqtələri kimi Server::on(core, addr) və Server::with_listener(listener) funksiyalarını təqdim edir; h3 xüsusiyyəti aktivləşdirildikdə, with_alt_svc və serve_h3(app, h3_cfg) vasitəsilə eyni portda HTTP/1.1, HTTP/2 və HTTP/3 protokolları ilə eyni vaxtda xidmət göstərmək, eyni marşrut, vasitəçi proqramlar və dayandırma əlamətlərindən istifadə etmək mümkündür.

### Vasitəçi proqramlar və sorğu alətləri

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) və [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) nümunələri əsasında iplik-lokal vasitəçi proqramlar və çıxarıcılar hazırlanmışdır. Qurğu Cookie-si `hio_api_cookie` tərəfindən, ümumi HTTP vasitəçi proqramları `hio_srv_mw` tərəfindən, doğrulama kodu etimadnamələri isə `hio_api_captcha` tərəfindən təmin olunur:

- CookieI: yalnız bir i Cookie-dən istifadə olunur; dəyəri on altı bayt qurğu identifikasiyası və sabit uzunluqlu dörd simvoldan ibarət buraxılış tarixindən ibarətdir. O, mövcud deyilsə və ya qeyri-qanunidirsə, təsadüfi baytlar yaradılıb base64url ilə kodlaşdırılaraq göndərilir. Xüsusiyyətləri HttpOnly, Secure, Path=/ və Partitioned-dir; etibarlılıq müddəti maksimum dörd yüz gün olaraq təyin edilir.
- Avtomatik yeniləmə: buraxılış tarixi təxminən on iki günlük standart yeniləmə intervalını keçdikdə və ya gələcək tarixə düşdükdə eyni i yenidən göndərilir və buraxılış tarixi yenilənir; bu interval daxilindəki sorğular cavab başlığı yazmır. Kənar proksi sabit marşrut açarı kimi ilk 22 simvolu götürür.
- Domen siyasəti: standart olaraq CookieDomain::AUTO_TLD istifadə olunur və sorğunun Host başlığı əsasında son əsas domen etiketi çıxarılır (etiket sayı with_tld_level ilə tənzimlənə bilər). Bundan əlavə, CookieDomain::fixed ilə sabit domen və ya CookieDomain::HOST_ONLY ilə yalnız cari Host üzrə tətbiq dəstəklənir.
- RealIp: standart olaraq proksi sorğu başlıqlarına etibar edilmir. .trusted() çağırıldıqdan sonra müştərinin real ünvanı CF-Connecting-IP, X-Real-IP və X-Forwarded-For prioriteti ilə təhlil olunur. Uyğun nəticə tapılmadıqda və ya etibarlılıq aktivləşdirilmədikdə, bağlantının qarşı tərəf ünvanına keçilir.
- CaptchaToken: yenidən cəhd sorğu başlığı c-dəki base64url doğrulama kodu etimadnaməsini oxuyub kontekstə daxil edir ki, interfeys onu yoxlaya bilsin.
- Cors: CorsOrigin::Any, CorsOrigin::Echo və CorsOrigin::Fixed variantlarını dəstəkləyir, OPTIONS ön yoxlama sorğularını avtomatik bloklayaraq 204 cavabı qaytarır; standart olaraq yalnız content-type icazə verilir, doğrulama kodu başlığı isə allow_header(hio_api_captcha::CAPTCHA_HEADER) vasitəsilə əlavə olunur.
- BodyLimit: vasitəçi proqram mərhələsində sorğu gövdəsinin bayt uzunluğu üzrə yuxarı həddi yoxlayır; hədd aşdıqda 413 Payload Too Large cavabı qaytarır.
- TraceLog: müvafiq Info loq məqsədi aktivləşdirildikdə hər sorğunun metodunu, yolunu, status kodunu, qarşı tərəf ünvanını və mikrosaniyələrlə icra müddətini qeydə alır.

## Xətt protokolu və status kodları

### Sorğu və cavab çərçivələrinə bölünmə

Sorğu metodu sabit şəkildə PUT-dur, sorğu gövdəsi isə icode ilə kodlanmış tək CallLi-dən ibarətdir:

- id_li: çağırış nömrələri siyahısı; eyni partiyada nömrələr bir-biri ilə təkrarlanmır
- func_li: funksiya enum nömrələri siyahısı
- arg_li: müvafiq giriş parametrlərinin icode ilə kodlanmış bayt siyahısı

Cavab HTTP 200 qaytarır; HTTP/1.1 Transfer-Encoding: chunked və ya HTTP/2 və HTTP/3-ün DATA axını daxilində açıq uzunluqlu çərçivələrdən istifadə olunur. Təhlil, ötürmə qatının paket bölmə sərhədlərindən asılı deyil:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Eyni partiyadakı müxtəlif call_id-lər faktiki tamamlanma ardıcıllığı ilə geri yazılır; server tərəfli axın interfeysləri eyni call_id üçün ardıcıl olaraq bir neçə StreamItem çərçivəsi göndərir və sonda StreamEnd və ya xəta çərçivəsi göndərir. call_id 0 olduqda bu, bütün partiyanın dekodlanmasının uğursuz olduğunu, say və ya həcm həddinin aşındığını və ya partiya səviyyəli digər çərçivə xətasını bildirir.

### Status kodlarının tərifləri

Aşağı səviyyədə tək çağırış statusu u8 ilə ifadə olunur; çərçivə aşağıdakı mənaları ehtiyatda saxlayır:

- Ok: birlikdə çağırış uğurla başa çatıb; faydalı yük qaytarılan dəyərin icode baytlarından ibarətdir
- StreamItem: axınla tək məlumat elementinin göndərilməsi; faydalı yük element növünün icode baytlarından ibarətdir
- StreamEnd: axınla göndərmənin normal başa çatması; faydalı yük boşdur
- Err: biznes səviyyəsində xəta qaytarılıb; faydalı yük interfeys xəta növünün icode baytlarından ibarətdir
- Captcha: insan-maşın yoxlaması tələb olunur; faydalı yük seçmə doğrulama kodu meydançası məlumatlarından ibarətdir
- NeedSignin: istifadəçi daxil olmayıb və ya giriş vəziyyəti etibarsızlaşıb
- NoPermission: icazə çatmır
- RateLimit: sürət məhdudiyyəti aktivləşib
- MissFunc: funksiya nömrəsi mövcud deyil və ya istifadədən çıxarılıb
- ArgsInvalid: sorğu gövdəsi, giriş parametrləri və ya doğrulama kodu sorğu başlığı dekodlanmayıb
- BatchLimit: tək partiyadakı çağırış sayı və ya faydalı yük həcmi yuxarı həddi aşıb
- Internal: server tərəfində gözlənilməz daxili xəta baş verib
- MiddlewareErr: vasitəçi proqram sorğunu rədd edib və ya icrası uğursuz olub

### Doğrulama kodu yenidən cəhd mexanizmi

Bir neçə konkurrent alt çağırış eyni vaxtda Captcha durumunu doğurduqda, frontend doğrulama kodu pəncərələrini birləşdirmir; bunun əvəzinə hər call_id üçün istifadəçi tərəfindən qeydə alınmış asinxron doğrulama kodu funksiyasını ayrıca işə salır. Etimadnamə əldə edildikdən sonra ayrıca bir PUT sorğusu yenidən göndərilir və base64url etimadnaməsi HTTP sorğu başlığı c vasitəsilə birbaşa serverə ötürülür.

## Kodun yaradılması və tədricən təkmilləşdirilmə

### Skanetmə və əmr parametrləri

Əmr xətti aləti parametrləri clap_args əsasında təhlil edir və göstərilən mənbə kodu kataloqundakı açıq modulları və funksiyaları skan edir:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Mövqe parametri: Rust API mənbə kodu kataloqunun yolu (mod.rs və ya lib.rs ehtiva edir)
- --rs: yaradılan Rust enum-larının, marşrut bağlamalarının və paylayıcının çıxış kataloqu
- --js: generated output directory for frontend encoding/decoding, interface functions, and type declarations
- --runtime: path to import the frontend runtime in generated code; default is ./_.js
- --icode-pkg: name of the icode base runtime package to import in generated code; default is @i18n.site/icode
- --bigint-type: maps specified type aliases to BigInt encoding/decoding (u64n or i64n); comma-separated or repeated entries are supported

### Incremental stable enumeration and input-parameter structure generation

Each scan first reads existing generated files and aligns original numbers by full function name; new functions are assigned sequential numbers, while deleted functions retain their numbers as comments for permanent placeholder purposes. If a function with the same name is restored later, its original number continues to be used, ensuring protocol compatibility between versions during canary releases and hot restarts:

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

For input parameters of business functions other than framework parameters, automatic processing follows these rules:

- When there are zero business parameters, an empty payload is sent directly without generating an additional structure.
- When the sole business parameter is already a custom structure, that structure is reused directly.
- Single scalar, container, or enum input parameters, as well as functions with multiple parameters, automatically result in a hidden input-parameter structure being synthesized in the generated file. This structure carries icode metadata footnotes, making it easy to add optional parameters later without breaking compatibility with older clients.
- If a business function accepts parameters as &str or &[u8], the generated input-parameter structure automatically includes lifetime parameters and decodes by borrowing from the request buffer via zero-copy; consecutive Option parameters at the end are automatically tagged with icode default-value markers.

### Type reachability tracking and validation

The scanner starts from the root interface types exposed by each route and traces custom structures, enums, and type aliases referenced across modules and workspaces through input parameters, return values, StreamTx entries, and business errors:

- Only types actually reachable through the interfaces are generated; internal private data structures are not exposed to the frontend.
- Generic structures are expanded by monomorphizing them according to the interface’s actual arguments; type aliases are automatically mapped through.
- Skip and constant default attributes on fields are synchronized; if a default value contains complex expressions that cannot be evaluated statically, an error is reported during scanning.
- For integer types requiring full 64-bit precision, --bigint-type can map specified aliases to BigInt encoding/decoding, preventing precision loss caused by browser double-precision floating-point numbers.
- If a reachable custom type lacks icode’s Encode or Decode derivation, the scanner directly locates the file path and reports an error during the scanning phase.

### JS output structure and comment passthrough

Following the static-compilation style of [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), frontend code generation is implemented in pure Rust, without requiring a host Node or Bun runtime:

- Structures and tuples continue to be represented as compact positional arrays. Reused native combinators are extracted at compile time into shared _e.js and _d.js files, while identically signed types are automatically re-exported for reuse, enabling tree-shaking on demand with the bundler.
- Constant objects for field indices are also generated for structures, supporting both array destructuring and name-based field access via index constants, with zero object-overhead packaging.
- Payloadless enums are generated as named integer-constant objects, while enums with payloads are generated as discriminable tuple unions. Business-error enums and structures are automatically bound to the corresponding call’s error decoders.
- Each interface file imports the basic call primitives from ./_.js and automatically binds function numbers, input-parameter encoders, output-parameter decoders, and error decoders.
- Complete .d.ts declaration files are also produced, using TypeScript’s named tuples to preserve all field names, field-index constant types, and enum-variant definitions.
- Documentation comments from the Rust source code are extracted and automatically passed through to the corresponding functions, parameters, structures, fields, and enum variants in the generated .js and .d.ts files.

## Frontend ergonomics

### Runtime configuration

The frontend runtime ./_.js exports State, StatusError, and the following environment-configuration hooks:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Set the base address of the interface or the route prefix
setBase('/api')

// Optional: adjust the batch size limit (default: up to 64 entries and 256 KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Register asynchronous verification-code popup logic; each trigger is invoked separately and never merged
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Register a global status-code hook; the return value can be used to unsubscribe
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Business calls and automatic batching

Generated frontend functions behave like ordinary asynchronous functions. At runtime, they maintain a pending queue per route and support passing signal and headers via an optional trailing parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Calls sent to the same route within the same event loop are automatically merged into a single PUT via microtasks
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fields can be accessed via destructuring or structure-index constants, with no additional object wrapping
const [uid, name] = user
console.log(uid, name, user[User.name])

// Strongly typed business errors are automatically decoded and then thrown
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Password error')
  }
}

// Server-side streaming pushes return an AsyncIterable and support active interruption via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hello', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batching and direct-send rules:

- Single calls to the same route are queued, and a microtask is scheduled to flush them all when the first entry is added. When the number of queue entries or the encoded byte count reaches the limit, they are sent immediately ahead of schedule.
- Retries carrying the verification-header c, oversized payloads exceeding the per-batch byte threshold, and server-side streaming calls automatically bypass the batching queue and initiate separate PUT requests, preventing short calls in the same batch from being inadvertently terminated when the frontend cancels a streaming request.

## Dynamic certificate caching

For multi-domain TLS and QUIC scenarios, this provides a certificate-loading contract and a single-core lock-free cache:

- Decoupled storage adaptation: hio_cert_trait::CertLoader does not require the Send constraint, allowing its underlying layer to directly hold a thread-local connection pool. load accepts an optional SNI (and may return CertScope::Default when no SNI is provided), while supporting Exact and Wildcard scopes.
- Concurrent merging and eviction: hio_cert::CertStore is shared via a single-core Rc. Concurrent cold loads for the same domain are merged into a single origin fetch and subject to timeout control. It supports S3-FIFO and LRU eviction policies, negative caching of empty results and errors, and scheduled background cleanup.
- Safe deletion upon expiration: when an expired certificate is detected, an ExpiredCert containing the leaf certificate’s SHA-256 fingerprint is passed to CertLoader::remove, preventing accidental deletion of a newly renewed certificate in concurrent renewal scenarios.
- Cross-protocol reuse: the same CertStore generates and caches TCP and QUIC server configurations via resolve_tcp and resolve_quic, respectively, according to the configured ALPN lists, and implements the SniResolve interface to connect directly to TLS handshakes.

## Graceful shutdown and zero-interruption restarts

### Shutdown signals and connection draining

Server hio_signal::ShutdownFlag (Server::with_shutdown_flag və ya Server::with_ctrl_c fasadı) vasitəsilə fasilə və dayandırma siqnallarını izləyir:

- Siqnal alındıqda dərhal yeni bağlantıların qəbulu dayandırılır, boşda qalan uzunmüddətli bağlantılar oyadılıb bağlanır; eyni zamanda aktiv HTTP/2 və HTTP/3 bağlantılarına müştəri köçürməsini bildirmək üçün GOAWAY çərçivələri göndərilir.
- Yolda olan sorğuların və aktiv axınların drain_timeout pəncərəsi daxilində təbii şəkildə tamamlanması gözlənilir; vaxt bitdikdən sonra qalan bağlantılar ardıcıllıqla geri götürülür və proses dayandırılır.

### Linux-da isti yenidən başladılma və systemd ilə əməkdaşlıq

Linux üçün hər nüvəyə xas müstəqil hadisə dövrü arxitekturası nəzərə alınaraq hio_restart və hio_quic_dcid vasitəsilə sıfır paket itkili isti yenidən başladılma həyata keçirilir:

- Kernel səviyyəsində paylama və TCP köçürülməsi: hər bir iş nüvəsi SO_REUSEPORT vasitəsilə portu dinləyir; Linux-da KernelRouter ortaq xəritələmə cədvəli yaradır və BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) quraşdırır; yeni nümunə hazır olduqdan sonra active_gen versiyası dəyişdirilərək yeni bağlantıların yeni prosese yönləndirilməsi təmin edilir, net.ipv4.tcp_migrate_req vasitəsilə hələ accept ilə alınmamış əl sıxışma bağlantıları köçürülür.
- DCID əsaslı QUIC marşrutlaşdırması: QUIC serveri sihirli nömrəli versiyanı, versiya nömrəsini və iş nüvəsinin nömrəsini hədəf bağlantı identifikatoru DcidRoute daxilində kodlaşdırır; yeniləmə pəncərəsi ərzində eBPF proqramı uzun başlıqlı əl sıxışma paketlərini yeni versiyaya, köhnə versiya nömrəsini daşıyan qısa başlıqlı paketləri isə köhnə prosesin müvafiq nüvəsinə yönləndirir; köhnə proses HTTP/3 GOAWAY göndərərək müştəri köçürməsinə kömək edir.
- systemd ilə əməkdaşlıq prosesi: xidmət bloku Type=notify rejimini istifadə edir; SdNotify vasitəsilə systemd-yə Ready, Reloading və Stopping vəziyyətlərini bildirir, Unix domen soketi vasitəsilə BPF xəritələmə cədvəlinin fayl təsvirçilərini təhvil verdikdən sonra köhnə nümunəyə boşaltma bildirişi göndərir.
- Tərtibat maşınları və məhdud mühitlər üçün ehtiyat variant: macOS-da və ya CAP_BPF / CAP_NET_ADMIN icazələri olmayan mühitlərdə dinləmə fayl təsvirçilərinin Unix domen soketi vasitəsilə SCM_RIGHTS (handoff_listener) ilə təhvil verilməsinə avtomatik keçid edilir və bağlantıların boşaldılması GOAWAY ilə tamamlanır.
