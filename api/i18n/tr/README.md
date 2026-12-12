# hio_api

hio iş parçacığına özgü asenkron çalışma zamanı ile [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) sütunlu ikili kodlama/çözmele birleştirilen, HTTP (HTTP/1.1, HTTP/2, HTTP/3), dinamik sertifika önbelleği ve akışlı toplu işleme birleşik çerçevesi.

RPC istekleri standart olarak PUT kullanır; girdi, çıktı ve iş hatalarının tümü icode ile kodlanır. Tek bir istek, çok yollu eşzamanlı çağrıları ve sunucu tarafı akışlı gönderimi destekler; yalnızca sözleşmelere dayalı sıfır makro taramasıyla artımlı numaralandırmalar ve tarayıcı tarafı çağrı modülleri otomatik olarak oluşturulur.

## Tasarım hedefleri

- Çok protokollü sunucunun birleştirilmesi: Varsayılan olarak HTTP/1.1 sunulur; özelliklere göre TLS, HTTP/2 ile tamamen kendi geliştirdiğimiz QUIC ve HTTP/3 isteğe bağlı olarak etkinleştirilir. Dışarıya tutarlı bir yönlendirme ve akışlı yanıt soyutlaması açığa çıkarılır.
- İş parçacığına özgü sıfır kilitli mimari: hio'nun her çekirdeğe özel olay döngüsü modeli devam ettirilir. Isınmış yolda çekirdekler arası kilitler, atomik işlemler ve dinamik dağıtım kutulaması kullanılmaz; ara yazılım zinciri derleme zamanında monomorfize edilir.
- Gruplu toplu işleme ve çok yollu akış: Yönlendirmeye bağımsız ara yazılımlar eklenmesi desteklenir. Aynı yönlendirmeye ait eşzamanlı çağrılar tek bir PUT isteği altında toplanır. Sunucu tarafında eşzamanlı yürütme yapılır ve tamamlanma sırasına göre açık çerçeveleme ile akışlı olarak geri yazılır; aynı zamanda tek bir çağrı için sunucu tarafı sürekli gönderim de desteklenir.
- Yazma başlığı bariyeri mekanizması: Kod oluşturucu, derleme zamanında arayüz imzalarında SetCookie veya SetHeader olup olmadığını tarar ve RpcHandler::writes_head'i oluşturur. Sunucu, tüm yazma başlığı çağrıları bitene kadar yanıt başlıklarının gönderilmesini erteler; tüm başlıklar hazır olduktan sonra birleştirilerek gönderilir ve akışlı çıktıya devam edilir.
- Tek çekirdekli kilitssiz dinamik sertifika önbelleği: SNI'ye göre isteğe bağlı olarak yüklenir ve eşzamanlı istekler birleştirilir. Joker karakter paylaşımı ve süresi dolma geri çağırma desteği sunar. Aynı önbellek örneği, ALPN'ye göre TCP ve QUIC sunucu yapılandırmalarını ayrı ayrı çıktılar.
- Yalnızca sözleşmelere dayalı sıfır makro kod oluşturma: Rust sözdizimi ayrıştırılarak sözleşme dizinleri ve herkese açık asenkron fonksiyonlar taranır. Numaraları asla tekrarlanmayan fonksiyon numaralandırmaları ve dağıtıcılar artımlı olarak korunur. Ayrıca [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ile uyumlu olarak isteğe bağlı ağaç budamalı JS modülleri ve tam tip bildirimleri oluşturulur.
- Fark ettirmeden otomatik toplu işleme ve doğrulama kodu yeniden denemesi: Tarayıcı çalışma zamanı, yönlendirmeye göre mikro görevleri yürüterek otomatik olarak toplu işleme yapar. Sunucu tarafı akışlı çağrıları bağımsız olarak gönderir ve iptal edilebilir. Doğrulama kodu durum kodu tetiklendiğinde açılır pencere birleştirilmez; her çağrı bağımsız olarak yeniden gönderilir ve kimlik bilgileri istek başlıkları aracılığıyla geri aktarılır.
- Kesintisiz yeniden başlatma ve zarif durdurma: ShutdownFlag sinyaliyle entegre edilerek durdurma sırasında bekleme süresi ortadan kaldırılır. Linux için systemd ile birlikte sıfır paket kaybı sağlayan sıcak yeniden başlatma süreci sunulur; bu süreç, TCP geçişi ve DCID kodlamasına dayalı QUIC çekirdek yönlendirmesini kapsar.

## Modül ayrımı

api dizini yalnızca üst katman RPC araç setini içerir:

- api/core (hio_api_core): icode tabanlı akışlı toplu işleme çekirdeği. Açık yanıt çerçevelemesi, State durum kodları, Ctx istek bağlamı ve öznitelik okuma, aynı toplu işleme çıkarıcı önbelleği, RpcHandler::writes_head yazma başlığı bariyeri ve StreamTx'i tanımlar.
- api/cookie (hio_api_cookie): Cihaz Cookie ara yazılımı ve DeviceId çıkarıcısı. Her bir i Cookie, sabit uzunlukta bir tanımlayıcı ve düzenleme tarihi taşır.
- api/captcha (hio_api_captcha): Doğrulama kodu yeniden deneme kimlik bilgisi çıkarıcısı. c başlığındaki dolgusuz base64url'ü çözer.
- api/gen (hio_api_gen / hio-api-gen): Rust sözdizimi tarama ve kod oluşturma komut satırı aracı. Parametreleri clap_args ile ayrıştırır; artımlı ve kararlı Func numaralandırmaları, sunucu dağıtıcıları, ön uç kodlama/çözme modülleri ve tip bildirimleri üretir.
- api/js: Tarayıcı tarafı çalışma zamanı _.js dosyası. Mikro görev otomatik toplu işleme kuyruğu, akışlı çerçeveleme ayrıştırma, doğrulama kodu bağımsız yeniden denemesi ve durum kodu kancaları sağlar.

## Arka uç ergonomisi

### Yalnızca sözleşmelere dayalı sıfır makro arayüz tanımı

[hpc](https://github.com/i18n-site/hpc) dizin sözleşmesine referansla, kök dizindeki herkese açık alt modüller taranarak ilgili yönlendirme grupları oluşturulur. Alt modüllerdeki herkese açık asenkron fonksiyonlar, iş fonksiyonlarına prosedür makroları eklenmeden doğrudan arayüz olarak açığa çıkarılır.

Örneğin dizin eşlemesi aşağıdaki gibidir:

- api/mod.rs içindeki pub mod pub_api, gen::pub_api yönlendirme modülü olarak açığa çıkarılır.
- api/auth.rs içindeki pub async fn signin, bu grup altındaki bir arayüz olarak açığa çıkarılır.

Parametreler, sözdizimi ayrıştırma aşamasında türlerine göre otomatik olarak ayrılır:

- Çerçeve ilkel işlemleri ve tutamacaları (&Ctx, SetCookie, SetHeader ve StreamTx gibi) ön uç parametre listesine dahil edilmez.
- Çıkarıcılar standart olarak Ext ile beyan edilir; örneğin Ext(user): Ext<AuthUser>. İş türleri tam yol ile yazılır; örneğin Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>. Sunucu bağlamı tarafından otomatik olarak çıkarılırlar.
- Diğer tüm parametreler, beyan sırasına göre ön uç çağrısının girdi parametrelerine eşlenir ve bütünüyle icode ile kodlanarak aktarılır.

İş fonksiyonu yazım örneği:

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

// Tek argümanlı çağrı: Özel hata türü gerekmediğinde ikinci jenerik parametre atlanabilir.
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Özel çıkarıcı ve güçlü tipli iş hatası.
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

// Yanıt başlığı yazma arayüzü: İmzada SetCookie veya SetHeader bulunması durumunda oluşturulan kodun writes_head özelliği true olarak işaretlenir.
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Doğrulama kodu durum kodu döndürme ve isteğe bağlı challenge yükü ekleme.
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // İş hataları ? operatörü ile otomatik olarak güçlü tipli hata çerçevelerine dönüştürülür.
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Sunucu tarafı akışlı gönderim: StreamTx aracılığıyla öğelerin sürekli gönderilmesi.
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // İstemci bağlantıyı kestiğinde send bir hata döndürür; bu durumda hemen çıkış yapılır ve üst görevin kaynakları serbest bırakılır.
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Çıkarıcılar ve aynı toplu işleme önbelleği

Aynı toplu işleme içindeki eşzamanlı çağrılar Ctx istek bağlamını paylaşır. Özel çıkarıcılar Extract'i uyguladıktan sonra, aynı toplu işleme içinde TypeId'ye göre iş parçacığına özgü bağlamda önbelleğe alınır. Bu, birden fazla eşzamanlı alt çağrının oturum durumunu veya veritabanını tekrar tekrar sorgulamasını engeller.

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
      // Mevcut alt çağrıyı doğrudan çerçeve durum koduyla sonlandırma.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Yazma başlığı bariyeri ve eşzamanlı yürütme

HTTP yanıt başlıkları, ilk yanıt gövdesi parçasından önce gönderilmelidir; aksi takdirde sunucu artık Set-Cookie gönderemez.

Kod oluşturucu, iş fonksiyonu imzasına göre RpcHandler::writes_head(&self, func_id: u32) -> bool fonksiyonunu oluşturur. Sunucu, toplu işleme içinde yazma başlığı çağrısı olup olmadığına göre çıktı modunu değiştirir:

- Normal toplu işlemede yazma başlığı arayüzü bulunmadığında, dış ara yazılım başlıkları yazdıktan hemen sonra HTTP yanıt başlıklarını gönderir; alt çağrılar eşzamanlı olarak yürütülerek tamamlanma sırasına göre çerçeveler halinde geri yazılır.
- Bir dizi yazma başlığı arayüzü içerdiğinde, tüm alt çağrılar yine eşzamanlı olarak başlatılır; ancak tüm yazma başlığı arayüzleri tamamlanana kadar HTTP yanıt başlıklarının gönderilmesi ertelenir. Daha önce tamamlanan normal çağrı çerçeveleri bellek arabelleğinde bekletilir; son yazma başlığı arayüzü tamamlandığında veya erken çıktığında yanıt başlıkları birleştirilerek hemen gönderilir, ardından arabellek boşaltılır ve doğrudan akışlı çıktıya dönülür.

### Yönlendirme, ara katmanlar ve başlatma

Yönlendirme, zincirleme jenerik yapılandırmayı kullanır; hem normal HTTP yönlendirmesi hem de gruplu toplu işleme yönlendirmesi bir arada çalışabilir. Tüm yönlendirmeler ve ara katmanlar derleme zamanında tekil olarak birleştirilir, dinamik dağıtım ek yükü yoktur. Katmanlar, kaydedilme sırasına göre içten dışa sarılır; daha sonra kaydedilen katmanlar dış katmanda yer alır ve isteği en önce onlar alır.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Açık grup: Cihaz kimliği çerezi ara katmanını bağlama
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Kimlik doğrulama grubu: İsteğe bağlı olarak bağımsız ara katmanlar bağlanıp ana yönlendirmeye dahil edilebilir
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Normal HTTP yönlendirmesi
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Ortak dış katman ara katmanları
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cihaz çerezi için alanlar arası isteklerde kimlik bilgileri açıkça etkinleştirilmelidir
        .with_credential(true)
        // Doğrulama kodu yeniden deneme başlığı açıkça izin verilmelidir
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

Alt katmandaki hio_srv::Server, sürücüyü başlatmak için açık giriş noktaları olarak Server::on(core, addr) ve Server::with_listener(listener) sağlar; h3 özelliği etkinleştirildiğinde, with_alt_svc ve serve_h3(app, h3_cfg) aracılığıyla aynı portta HTTP/1.1, HTTP/2 ve HTTP/3'e eş zamanlı olarak hizmet verilebilir ve aynı yönlendirme, ara katmanlar ile durdurma bayrağı paylaşılır.

### Ara katmanlar ve istek araçları

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ve [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) referans alınarak iş parçacığı yerel ara katmanlar ve çıkarıcılar oluşturulmuştur. Cihaz çerezi `hio_api_cookie` tarafından, genel HTTP ara katmanları `hio_srv_mw` tarafından ve doğrulama kodu kimlik bilgileri `hio_api_captcha` tarafından sağlanır:

- CookieI: Yalnızca tek bir i çerezi kullanılır; değeri on altı baytlık cihaz kimliği ile sabit uzunluklu dört karakterlik ihraç tarihinden oluşur. Eksik veya geçersiz olması durumunda rastgele baytlar oluşturulur, base64url ile kodlanarak gönderilir; öznitelikleri HttpOnly, Secure, Path=/, Partitioned'dır ve geçerlilik süresi en fazla dört yüz gün olarak ayarlanır.
- Otomatik yenileme: İhraç tarihi varsayılan yaklaşık on iki günlük yenileme aralığını aştığında veya gelecekte bir tarihte olduğunda, aynı i tekrar gönderilir ve ihraç tarihi güncellenir; aralık içindeki isteklerde yanıt başlığı yazılmaz. Kenar proxy, kararlı yönlendirme anahtarı olarak ilk 22 karakteri alır.
- Alan adı politikası: Varsayılan olarak, isteğin Host alanından son ana alan etiketini çıkarmak için CookieDomain::AUTO_TLD kullanılır (etiket sayısı with_tld_level ile ayarlanabilir); ayrıca CookieDomain::fixed ile sabit bir alan adı veya CookieDomain::HOST_ONLY ile yalnızca mevcut Host'a yönelik kullanım da desteklenir.
- RealIp: Varsayılan olarak proxy istek başlıklarına güvenilmez; .trusted() çağrıldıktan sonra istemcinin gerçek adresi CF-Connecting-IP, X-Real-IP, X-Forwarded-For öncelik sırasına göre ayrıştırılır. Eşleşme olmadığında veya güven etkinleştirilmemişse, bağlantının karşı taraf adresine geri dönülür.
- CaptchaToken: Yeniden deneme istek başlığı c'deki base64url doğrulama kodu kimlik bilgilerini okur ve arayüzün doğrulaması için bağlama enjekte eder.
- Cors: CorsOrigin::Any, CorsOrigin::Echo ve CorsOrigin::Fixed'i destekler; OPTIONS ön denetim isteklerini otomatik olarak yakalayıp 204 döndürür. Varsayılan olarak yalnızca content-type'a izin verir; doğrulama kodu başlığı allow_header(hio_api_captcha::CAPTCHA_HEADER) ile eklenir.
- BodyLimit: Ara katman aşamasında istek gövdesinin bayt uzunluğu sınırını denetler; aşılması durumunda 413 Payload Too Large döndürür.
- TraceLog: İlgili Info log hedefi etkinleştirildiğinde her isteğin yöntemini, yolunu, durum kodunu, karşı taraf adresini ve mikrosaniye cinsinden süresini kaydeder.

## Hat protokolü ve durum kodları

### İstek ve yanıt çerçevelemesi

İstek yöntemi sabit olarak PUT'tur; istek gövdesi tek bir icode ile kodlanmış CallLi'dir:

- id_li: Çağrı sıra numarası listesi; aynı dizi içinde numaralar birbirinden farklıdır
- func_li: Fonksiyon enum numaraları listesi
- arg_li: Karşılık gelen girdi parametrelerinin icode ile kodlanmış bayt listesi

Yanıt olarak HTTP 200 döndürülür; HTTP/1.1 Transfer-Encoding: chunked veya HTTP/2, HTTP/3'ün DATA akışı içinde açık uzunluklu çerçeveleme kullanılır ve ayrıştırma, aktarım katmanının paket sınırlarından bağımsızdır:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Aynı dizi içindeki farklı call_id'ler, gerçek tamamlanma sırasına göre geri yazılır; sunucu tarafındaki akışlı arayüzler, aynı call_id için art arda birden fazla StreamItem gönderir ve sonunda StreamEnd veya hata çerçevesi gönderir. call_id 0 olduğunda, bu durum tüm dizinin ayrıştırılamadığını, sayı veya boyut sınırının aşıldığını gibi dizi düzeyinde bir çerçeve hatasını belirtir.

### Durum kodu tanımları

Alt katman, tek bir çağrı durumunu belirtmek için u8 kullanır; çerçeve aşağıdaki anlamları ayırır:

- Ok: Tek değerli çağrı başarılı; yük olarak dönüş değerinin icode baytları bulunur
- StreamItem: Akışlı olarak tek bir veri parçası gönderilir; yük olarak öğe türünün icode baytları bulunur
- StreamEnd: Akışlı gönderim normal şekilde sonlanır; yük boştur
- Err: İş katmanı bir hata döndürür; yük olarak arayüz hata türünün icode baytları bulunur
- Captcha: İnsan-makine doğrulaması gereklidir; yük olarak isteğe bağlı doğrulama kodu meydan okuma verisi bulunur
- NeedSignin: Oturum açılmamış veya oturum süresi dolmuştur
- NoPermission: Yetersiz izin
- RateLimit: Hız sınırlaması tetiklendi
- MissFunc: Fonksiyon numarası mevcut değil veya hizmet dışı bırakılmış
- ArgsInvalid: İstek gövdesi, girdi parametreleri veya doğrulama kodu istek başlığı ayrıştırılamadı
- BatchLimit: Tek bir dizideki çağrı sayısı veya yük boyutu sınırını aştı
- Internal: Sunucuda beklenmedik bir iç hata oluştu
- MiddlewareErr: Ara katman reddetti veya yürütme başarısız oldu

### Doğrulama kodu yeniden deneme mekanizması

Birden fazla eşzamanlı alt çağrı aynı anda Captcha tetiklediğinde, ön uç doğrulama kodu pencerelerini birleştirmez; bunun yerine her call_id için kullanıcı tarafından kaydedilen asenkron doğrulama kodu fonksiyonunu ayrı ayrı tetikler. Kimlik bilgileri alındıktan sonra tek bir PUT isteği daha gönderilir ve base64url kimlik bilgisi HTTP istek başlığı c aracılığıyla doğrudan sunucuya iletilir.

## Kod oluşturma ve artımlı geliştirme

### Tarama ve komut parametreleri

Komut satırı aracı, parametreleri parse etmek için clap_args kullanır ve belirtilen kaynak kodu dizinindeki açık modülleri ve fonksiyonları tarar:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Pozisyon parametresi: Rust API kaynak kodu dizini yolu (mod.rs veya lib.rs içerir)
- --rs: Oluşturulan Rust enum'ları, yönlendirme bağlamaları ve dağıtıcının çıktı dizini
- --js: Üretilen ön uç kodlama/çözme, arayüz fonksiyonları ve tür bildirimlerinin çıktı dizini
- --runtime: Üretilen kodun ön uç çalışma zamanını içe aktardığı yol; varsayılan olarak ./_.js
- --icode-pkg: Üretilen kodun icode temel çalışma zamanı paketini içe aktardığı paket adı; varsayılan olarak @i18n.site/icode
- --bigint-type: Belirtilen tür takma adlarını BigInt kodlama/çözme (u64n veya i64n) ile eşleştirir; virgülle ayrılmış veya tekrarlanan girdiler desteklenir

### Artımlı ve kararlı enum ile girdi parametresi yapısı üretimi

Her taramada önce mevcut üretim dosyaları okunur ve fonksiyon tam adlarına göre eski numaralar hizalanır; yeni eklenen fonksiyonlara sırayla yeni numaralar atanır, silinen fonksiyonların numaraları yorum olarak kalıcı olarak korunur ve asla yeniden kullanılmaz. Gelecekte aynı ada sahip bir fonksiyon geri getirilirse eski numarası devam eder; bu sayede kademeli yayınlama ve sıcak yeniden başlatma sırasında önceki ve sonraki sürümlerin protokolleri uyumlu kalır:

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

İş fonksiyonlarının çerçeve parametreleri dışındaki girdi parametreleri aşağıdaki kurallara göre otomatik olarak işlenir:

- Sıfır iş parametresi olduğunda doğrudan boş bir yük gönderilir ve ek bir yapı üretilmez.
- Tek iş parametresi zaten özel bir yapı ise bu yapı doğrudan yeniden kullanılır.
- Tek bir skaler, kapsayıcı veya enum girdisi ile çok parametreli fonksiyonlar için üretim dosyasında otomatik olarak gizli bir girdi yapısı oluşturulur. Bu yapı icode meta veri son ekini taşır ve gelecekte isteğe bağlı parametrelerin sona eklenmesini eski istemci uyumluluğunu bozmadan kolaylaştırır.
- İş fonksiyonları &str veya &[u8] ile parametre alıyorsa, üretilen girdi yapısı otomatik olarak yaşam döngüsü parametresi taşır ve istek arabelleğinden sıfır kopyalama ile borç alarak çözer; sondaki ardışık Option parametrelerine otomatik olarak icode varsayılan değer etiketleri eklenir.

### Tür ulaşılabilirlik izleme ve doğrulama

Tarayıcı, çeşitli yönlendirmelerin sunduğu arayüzlerin kök türlerinden yola çıkarak girdi parametreleri, dönüş değerleri, StreamTx girdileri ve iş hataları boyunca modüller arası ve çalışma alanı referanslı özel yapıları, enum'ları ve tür takma adlarını izler:

- Sadece arayüzün fiilen ulaşabildiği türler üretilir; dahili özel veri yapıları ön uca ifşa edilmez.
- Jenerik yapılar, arayüzdeki gerçek argümanlara göre tekilleştirilerek genişletilir; type takma adları otomatik olarak şeffaf bir şekilde eşlenir.
- Alanlardaki skip ve sabit default nitelikleri senkronize edilir; varsayılan değer, statik tarafta değerlendirilemeyen karmaşık bir ifade içeriyorsa tarama sırasında hata verilir.
- Tam altmış dört bit hassasiyet gerektiren tamsayı türleri için --bigint-type aracılığıyla belirtilen takma adların BigInt kodlama/çözme ile eşleştirilmesi desteklenir; böylece tarayıcıların çift hassasiyetli kayan nokta sayılarında yaşanan hassasiyet kaybı önlenir.
- Ulaşılabilir özel bir türün icode'un Encode veya Decode türetmelerine sahip olmaması durumunda, tarama aşamasında dosya yolu doğrudan tespit edilerek hata verilir.

### JS üretim yapısı ve yorumların aktarımı

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) dosyasının statik derleme tarzına uygun olarak, ön uç kod üretimi tamamen Rust ile gerçekleştirilir ve ana Node veya Bun çalışma zamanı bağımlılığı gerektirmez:

- Yapılar ve demetler, kompakt konum tabanlı dizi ifadesini kullanmaya devam eder; derleme zamanında tekrar kullanılan temel birleştiriciler paylaşılan _e.js ve _d.js dosyalarına çıkarılır, aynı imzalı türler otomatik olarak yeniden dışa aktarılır ve yeniden kullanılır; paketleyici ile birlikte isteğe bağlı olarak ağaç budama yapılır.
- Yapılar için alan dizin sabit nesneleri de senkronize olarak üretilir; bu, hem dizi yapı sökme hem de dizin sabitleri aracılığıyla alanlara isimle erişimi desteklerken sıfır nesne sarma maliyeti sağlar.
- Yüksüz enum'lar için adlandırılmış tamsayı sabit nesneleri, yükü olan enum'lar için ise ayırt edilebilir demet birleşimleri üretilir; iş hatası enum'ları ve yapıları ilgili çağrıların hata çözücülerine otomatik olarak bağlanır.
- Her arayüz dosyası ./_.js dosyasından temel çağrı primitiflerini içe aktarır ve fonksiyon numarası, girdi kodlayıcısı, çıktı çözücüsü ile hata çözücüsünü otomatik olarak bağlar.
- Tam bir .d.ts bildirim dosyası da üretilir; TypeScript'in adlandırılmış demetleri sayesinde tüm alan adları, alan dizin sabiti türleri ve enum varyant tanımları korunur.
- Rust kaynak kodundaki dokümantasyon yorumları çıkarılır ve üretilen .js ile .d.ts dosyalarındaki fonksiyonlara, parametrelere, yapılara, alanlara ve enum varyantlarına otomatik olarak aktarılır.

## Ön uç ergonomisi

### Çalışma zamanı yapılandırması

Ön uç çalışma zamanı ./_.js dosyası State, StatusError ve aşağıdaki ortam yapılandırma kancalarını dışa aktarır:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Arayüzün temel adresini veya yönlendirme önekini ayarlar
setBase('/api')

// İsteğe bağlı: toplu gönderim üst sınırını ayarlar (varsayılan olarak tek bir toplu gönderide en fazla altmış dört girdi ve iki yüz elli altı KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Asenkron doğrulama kodu pencere mantığını kaydeder; her tetiklenmede ayrı ayrı çağrılır ve birleştirilmez
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Global durum kodu kancasını kaydeder; dönüş değeri abonelikten çıkmak için kullanılabilir
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### İş çağrıları ve otomatik toplu gönderim

Üretilen ön uç fonksiyonları, normal asenkron fonksiyonlarla aynıdır; çalışma zamanı yönlendirmeye göre gönderilecek girdileri bir kuyrukta tutar ve son isteğe bağlı parametre aracılığıyla signal ve headers aktarımını destekler:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Aynı olay döngüsü içinde aynı yönlendirmeye yapılan çağrılar, mikro görevler aracılığıyla otomatik olarak tek bir PUT isteğinde birleştirilir
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Alanlara yapı sökme veya yapı dizin sabitleri aracılığıyla erişilebilir; ek sarma nesnesi yoktur
const [uid, name] = user
console.log(uid, name, user[User.name])

// Güçlü tipli iş hataları otomatik olarak çözüldükten sonra fırlatılır
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Şifre hatalı')
  }
}

// Sunucudan gelen akışlı veriler AsyncIterable olarak döner ve AbortSignal ile aktif olarak kesilebilir
const ac = new AbortController()
for await (const chunk of complete('Merhaba', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Toplu gönderim ve doğrudan gönderim kuralları:

- Aynı yönlendirmeye ait tekil çağrılar kuyruğa alınır ve ilk girdi eklendiğinde mikro görev tetiklenerek toplu olarak gönderilir; kuyruk girdi sayısı veya kodlanmış bayt sayısı üst sınıra ulaştığında hemen erken gönderim yapılır.
- Doğrulama kodu başlığı c'yi taşıyan yeniden deneme çağrıları, tek bir toplu gönderimin bayt eşiğini aşan devasa yükler ve sunucu akışlı çağrıları, toplu gönderim kuyruğunu atlayarak bağımsız olarak PUT isteği başlatır. Bu, ön uçta akışlı bir isteğin iptal edilmesi durumunda aynı toplu gönderideki kısa çağrıların yanlışlıkla kesilmesini önler.

## Dinamik sertifika önbelleği

Çoklu alan adı TLS ve QUIC senaryoları için sertifika yükleme sözleşmesi ve tek çekirdekli kilit içermeyen önbellek sunar:

- Ayrıştırılmış depolama uyarlaması: hio_cert_trait::CertLoader, Send kısıtlaması gerektirmez; alt katman doğrudan iş parçacığına özel bağlantı havuzunu tutabilir. load, isteğe bağlı SNI alır (SNI yoksa CertScope::Default döndürülebilir) ve Exact ile Wildcard kapsamlarını destekler.
- Eşzamanlı birleştirme ve eleme: hio_cert::CertStore, tek çekirdekli Rc aracılığıyla paylaşılır; eşzamanlı gelen aynı alan adına ait soğuk yüklemeler tek bir kaynak sorgulamasında birleştirilir ve zaman aşımı kontrolüne tabidir. S3-FIFO ve LRU eleme politikalarını, boş sonuçlar ile hata negatif önbelleklemeyi ve arka plan zamanlamalı temizlemeyi destekler.
- Süresi dolan sertifikaların güvenli silinmesi: Sertifika süresinin dolduğu tespit edildiğinde CertLoader::remove'a yaprak sertifikanın SHA-256 parmak izini içeren bir ExpiredCert aktarılır; böylece eşzamanlı sertifika yenileme senaryolarında yeni sertifikanın yanlışlıkla silinmesi önlenir.
- Protokoller arası yeniden kullanım: Aynı CertStore, yapılandırılmış ALPN listelerine göre resolve_tcp ve resolve_quic aracılığıyla TCP ve QUIC sunucu yapılandırmalarını ayrı ayrı oluşturup önbelleğe alır ve SniResolve arayüzünü doğrudan TLS el sıkışmasına bağlar.

## Zarif kapatma ve kesintisiz yeniden başlatma

### Durdurma sinyali ve bağlantı boşaltma

Sunucu, hio_signal::ShutdownFlag (Server::with_shutdown_flag veya arayüz Server::with_ctrl_c) aracılığıyla kesme ve sonlandırma sinyallerini dinler:

- Sinyal alındığında yeni bağlantı kabulü derhal durdurulur, boşta bekleyen uzun süreli bağlantılar uyandırılıp kapatılır; aynı zamanda aktif HTTP/2 ve HTTP/3 bağlantılarına GOAWAY çerçevesi gönderilerek istemcinin geçiş yapması bildirilir.
- Bekleyen isteklerin ve aktif akışların drain_timeout penceresi içinde doğal olarak tamamlanması beklenir; zaman aşımından sonra kalan bağlantılar düzenli bir şekilde serbest bırakılır ve süreçten çıkılır.

### Linux'ta sıcak yeniden başlatma ve systemd entegrasyonu

Linux'ta çekirdek başına bağımsız olay döngüsü mimarisine yönelik, hio_restart ve hio_quic_dcid'in iş birliğiyle sıfır paket kaybıyla sıcak yeniden başlatma gerçekleştirilir:

- Çekirdek trafik ayrıştırma ve TCP geçişi: Her çalışma çekirdeği SO_REUSEPORT aracılığıyla portu dinler; Linux altında KernelRouter, paylaşılan bir eşleştirme tablosu oluşturur ve BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) bağlar. Yeni örnek hazır olduğunda active_gen versiyonu değiştirilerek yeni bağlantıların yeni sürece yönlendirilmesi sağlanır; net.ipv4.tcp_migrate_req ayarıyla henüz accept ile alınmamış el sıkışma bağlantılarının geçişi desteklenir.
- DCID tabanlı QUIC yönlendirmesi: QUIC sunucusu, sihirli sayı sürümünü, versiyon numarasını ve çalışma çekirdeği numarasını hedef bağlantı tanımlayıcısı DcidRoute içine kodlar. Yükseltme penceresi sırasında eBPF programı, uzun başlıklı el sıkışma paketlerini yeni versiyona iletirken eski versiyon numarasını taşıyan kısa başlıklı veri paketlerini eski sürece ait çekirdeğe geri yönlendirir; eski süreç de HTTP/3 GOAWAY göndererek istemcinin geçişini yönlendirir.
- systemd ile entegre akış: Servis birimi Type=notify modunu kullanır; SdNotify aracılığıyla systemd'ye Ready, Reloading ve Stopping durumları bildirilir, ardından Unix alan soketi üzerinden BPF eşleştirme tablosu dosya tanımlayıcıları devredilip eski örneğin boşaltılması tetiklenir.
- Geliştirme makineleri ve kısıtlı ortamlar için geri alma: macOS'te veya CAP_BPF / CAP_NET_ADMIN izinlerinin bulunmadığı ortamlarda, dinleme dosya tanımlayıcılarının Unix alan soketi üzerinden SCM_RIGHTS (handoff_listener) ile devredilmesine otomatik olarak düşülür ve bağlantıların boşaltılması GOAWAY ile tamamlanır.
