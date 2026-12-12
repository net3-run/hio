# hio_api

hio yadro mahalliy asinxron runtime va [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) ustunli ikkilik kodlash-dekodlash asosida yagona HTTP (HTTP/1.1, HTTP/2, HTTP/3), dinamik sertifikat keshi hamda oqimli to'plamli ishlov berish tizimi.

RPC so'rovlarida yagona ravishda PUT usuli qo'llanadi; kirish, chiqish va biznes xatolari icode orqali kodlanadi. Bitta so'rov ko'plab parallel chaqiruvlar hamda server tomonidan oqimli yuborishni qo'llab-quvvatlaydi; shuningdek, faqat kelishuvlarga asoslangan nol makroli skanerlash orqali inkremental enumeratsiya va brauzer tomonidagi chaqiruv modullari avtomatik yaratiladi.

## Loyiha maqsadlari

- Ko'p protokollarga ega yagona server: standart tarzda HTTP/1.1 taqdim etiladi; xususiyatlar asosida TLS, HTTP/2 hamda to'liq mustaqil ishlab chiqilgan QUIC, HTTP/3 kerak bo'lganda yoqiladi; tashqi tomon uchun yagona yo'llash va oqimli javob abstraksiyalari taqdim etiladi.
- Yadro mahalliy, qulfisiz arxitektura: hio ning har bir yadroga xos voqealar sikli modeli saqlanib qoladi; issiq yo'laklarda yadroaro qulflar, atomik operatsiyalar va dinamik taqsimotni qadoqlash joriy etilmaydi, vositachilar zanjiri kompilyatsiya paytida yagona holatga keltiriladi.
- Guruhlarga ajratilgan to'plamli ishlov berish va ko'p yo'nalishli oqimlar: yo'llash nuqtasiga mustaqil vositachilarni ulash mumkin; bir yo'llashdagi parallel chaqiruvlar bitta PUT so'rovi sifatida yuboriladi, server ularni parallel bajaradi va tugallanish tartibiga ko'ra aniq ramkalanish orqali oqimli tarzda qaytaradi; shu bilan birga, bitta chaqiruvda serverning uzluksiz yuborishi ham qo'llab-quvvatlanadi.
- Boshliq yozish to'sg'ich mexanizmi: kod generatori kompilyatsiya paytida interfeys imzosida SetCookie yoki SetHeader mavjudligini skanerlaydi va RpcHandler::writes_head ni yaratadi. Server barcha boshliq yozish chaqiruvlari tugashidan oldin javob boshliqlarini yuborishni kechiktiradi, barchasi tayyor bo'lgach esa boshliqlarni birlashtirib, oqimli chiqishni davom ettiradi.
- Yadro mahalliy, qulfisiz dinamik sertifikat keshi: SNI asosida kerak bo'lganda yuklab olinadi va parallel so'rovlar birlashtiriladi; wild-card sertifikatlarni baham ko'rish va muddati tugashiga oid qayta chaqiruvni qo'llab-quvvatlaydi. Bir kesh instansidan ALPN bo'yicha TCP va QUIC server konfiguratsiyalari alohida chiqariladi.
- Faqat kelishuvlarga asoslangan nol makroli kod yaratish: Rust sintaksisi yordamida belgilangan kataloglar va oshkora asinxron funksiyalar skanerlanadi; raqamlari qayta ishlatilmaydigan funksiyalar enumeratsiyasi va taqsimlagich inkremental ravishda saqlanib boriladi. Shuningdek, [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ga muvofiq, kerakli qismlari qayta ishlab chiqiladigan JS modullari va to'liq tur e'lonlari yaratiladi.
- Sezdirmaydigan avtomatik birlashtirish va tasdiqlash kodi bilan qayta urinish: brauzer ish vaqtida yo'llash bo'yicha mikro-vazifalar bajarilib, chaqiruvlar avtomatik birlashtiriladi; serverdagi oqimli chaqiruvlar mustaqil yuboriladi va bekor qilinishi mumkin. Tasdiqlash kodi holat kodi qaytarilganda pop-up birlashtirilmaydi, chaqiruvlar birma-bir mustaqil qayta yuboriladi va autentifikatsiya ma'lumotlari so'rov boshlig'i orqali qaytariladi.
- Uzilishsiz qayta ishga tushirish va tartibli o'chirish: ShutdownFlag signali orqali o'chirish paytida navbatlarni bo'shatish integratsiya qilingan. Linux uchun systemd bilan ishlaydigan, paket yo'qotmaydigan issiq qayta ishga tushirish jarayoni taqdim etiladi; u TCP ko'chirishni va DCID kodlashiga asoslangan QUIC yadro yo'llashini qamrab oladi.

## Modullarga bo'linish

api katalogida faqat yuqori darajadagi RPC to'plamlari saqlanadi:

- api/core (hio_api_core): icode asosidagi oqimli to'plamli ishlov berish yadrosi; aniq javob ramkalanishini, State holat kodlarini, Ctx so'rov kontekstini va atributlarni o'qishni, bir to'plam ichidagi ekstraktor keshini, RpcHandler::writes_head boshliq yozish to'sg'ichini hamda StreamTx ni belgilaydi.
- api/cookie (hio_api_cookie): qurilma Cookie vositachisi va DeviceId ekstraktori; bitta i Cookie doimiy uzunlikdagi identifikator hamda berilish sanasini o'z ichiga oladi.
- api/captcha (hio_api_captcha): tasdiqlash kodi bilan qayta urinish autentifikatsiya ma'lumotlarini ekstraktori; c boshlig'idagi qo'shimchasiz base64url ni dekodlaydi.
- api/gen (hio_api_gen / hio-api-gen): Rust sintaksisini skanerlaydigan va kod yaratadigan komanda qatori vositasi; clap_args orqali parametrlarni tahlil qiladi hamda inkremental, barqaror Func enumeratsiyasini, server taqsimlagichini, front-end kodlash-dekodlash modullarini va tur e'lonlarini chiqaradi.
- api/js: brauzer tomonidagi ish vaqti _.js; mikro-vazifalar avtomatik birlashtirish navbati, oqimli ramkalanishni tahlil qilish, tasdiqlash kodi bilan mustaqil qayta urinish va holat kodlari uchun hooklarni taqdim etadi.

## Orqa tomon ergonomikasi

### Faqat kelishuvlarga asoslangan nol makroli interfeys ta'riflari

[hpc](https://github.com/i18n-site/hpc) ning katalog kelishuvlariga asosan: ildiz katalogdagi oshkora qismiy modullar tegishli yo'llash guruhlariga mos keladi, qismiy modullardagi oshkora asinxron funksiyalar esa biznes funksiyalariga jarayon makrolarini qo'shish talab etilmaydigan interfeyslar sifatida bevosita ochiladi.

Masalan, kataloglar quyidagicha moslashtiriladi:

- api/mod.rs ichidagi pub mod pub_api gen::pub_api yo'llash moduli sifatida ochiladi.
- api/auth.rs ichidagi pub async fn signin ushbu guruhdagi interfeys sifatida ochiladi.

Parametrlar turiga ko'ra sintaksisni tahlil qilish bosqichida avtomatik ajratiladi:

- Ramka primitivlari va handlerlari, jumladan &Ctx, SetCookie, SetHeader hamda StreamTx, front-end parametrlar ro'yxatiga kiritilmaydi.
- Ekstraktorlar yagona tarzda Ext orqali e'lon qilinadi, masalan, Ext(user): Ext<AuthUser>; biznes turlari to'liq yo'l bilan yoziladi, masalan, Ext<hio_srv_mw::Ip> yoki Ext<hio_api_cookie::DeviceId>, ular server konteksti tomonidan avtomatik ekstraktlanadi.
- Qolgan barcha parametrlar e'lon qilinish tartibiga ko'ra front-end chaqiruvining kirish parametrlariga aks ettiriladi va umumiy holda icode orqali uzatiladi.

Biznes funksiyasini yozish namunasi:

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

// Bir argumentli chaqiruv: maxsus xato turi kerak bo'lmasa, ikkinchi umumiy parametr tashlab yuboriladi.
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Maxsus ekstraktor va kuchli tiplangan biznes xatosi.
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

// Javob boshlig'ini yozadigan interfeys: imzoda SetCookie yoki SetHeader mavjud bo'lsa, yaratilgan koddagi writes_head uchun true belgilanadi.
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Tasdiqlash kodi holat kodini va ixtiyoriy challenge yukini qaytaradi.
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Biznes xatolari ? orqali avtomatik ravishda kuchli tiplangan xato ramkasiga aylantiriladi.
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server tomonidan oqimli yuborish: StreamTx orqali elementlar uzluksiz yuboriladi.
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Mijoz ulanishni uzsa, send xato qaytaradi; dastur darhol to'xtaydi va yuqori oqimdagi vazifani ozod qiladi.
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktorlar va bir to'plam ichidagi kesh

Bir to'plamdagi parallel chaqiruvlar Ctx so'rov kontekstini baham ko'radi. Maxsus ekstraktor Extract ni amalga oshirgach, u bir to'plam ichida TypeId bo'yicha yadro mahalliy kontekstda keshlanadi; bu esa parallel qismiy chaqiruvlarning avtorizatsiya holati yoki ma'lumotlar bazasini takroran so'rashiga yo'l qo'ymaydi.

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
      // Ramka holat kodi yordamida joriy qismiy chaqiruvni bevosita to'xtatish.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Boshliq yozish to'sg'ichi va parallel bajarish

HTTP javob boshlig'i javob tanasining birinchi ramkasi yuborilishidan oldin yuborilishi shart, aks holda server keyin Set-Cookie yubora olmaydi.

Kod generatori biznes funksiyasi imzosiga qarab RpcHandler::writes_head(&self, func_id: u32) -> bool ni yaratadi. Server to'plam ichida boshliq yozish chaqiruvi mavjud yoki yo'qligiga qarab chiqish rejimini almashtiradi:

- Oddiy to'plamda boshliq yozadigan interfeys bo'lmasa, tashqi vositachilar boshliqni yozgach, HTTP javob boshlig'ini darhol yuboradi, qismiy chaqiruvlar esa parallel bajarilib, tugallanish tartibiga ko'ra ramkalar qaytariladi.
- Пакет бошқа ёзувчи интерфейсларни ўз ичига олганда, барча қўшимча чақириқлар бир вақтда параллел ишга туширилади, аммо барча бошқа ёзувчи интерфейслар тугагунича HTTP жавоб бошқаларини чиқариш кечиктирилади; аввал тугаган оддий чақириқ кадрлари вақтинча хотира буферига сақланади, сўнгги бошқа ёзувчи интерфейс тугаганда ёки олдин тўхтаганда жавоб бошқалари бирлаштириб дарҳол юборилади, сўнгра буфер бўшатилиб тўғридан-тўғри оқимли чиқариш тикланади.

### Йўналишлар, ўрта воситалар ва ишга тушириш

Йўналишлар занжирсимон умумий типли жойлаштириш усулидан фойдаланади ва оддий HTTP йўналишлари билан гуруҳли пакетли йўналишларнинг бирга мавжуд бўлишини қўллаб-қувватлайди; барча йўналишлар ва ўрта воситалар компиляция пайтида ягона ҳолатли тарзда бирлаштирилади, динамик тақсимлаш харажатлари йўқ. Қатламлар рўйхатга олиш тартибига кўра ичкаридан ташқарига қатламлаб ўралган бўлиб, кейинроқ рўйхатга олинган қатлам ташқи томонда жойлашади ва сўровни биринчи бўлиб қабул қилади.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Очиқ гуруҳ: қурилма идентификатори Cookie ўрта воситасини жойлаштириш
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Авторизация гуруҳи: заруратга қараб мустақил ўрта воситаларни улаш ва сўнг асосий йўналишга қўшиш мумкин
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Оддий HTTP йўналишлари
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Оммавий ташқи ўрта воситалар
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Қурилма Cookie-си учун доменлараро ишончли маълумотларни аниқ фаоллаштириш керак
        .with_credential(true)
        // Капча қайта юбориш бошқасини аниқ рухсат этиш керак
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

Пастки hio_srv::Server драйвер учун аниқ кириш нуқталари — Server::on(core, addr) ва Server::with_listener(listener) — ни тақдим этади; h3 функцияси фаоллаштирилганда, with_alt_svc ва serve_h3(app, h3_cfg) орқали бир портда HTTP/1.1, HTTP/2 ва HTTP/3 хизматларини бир вақтда тақдим этиш мумкин, бунда бир хил йўналишлар, ўрта воситалар ва тўхтатиш белгиси умумий қилинади.

### Ўрта воситалар ва сўров воситалари

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ва [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) асосида ишчи ўзгармас ўрта воситалар ва маълумотларни ажратиб олувчилар яратилган. Қурилма Cookie-сини `hio_api_cookie`, умумий HTTP ўрта воситаларини `hio_srv_mw`, капча маълумотларини эса `hio_api_captcha` тақдим этади:

- CookieI: фақат битта i Cookie ишлатилади, қиймати ўн олти байтли қурилма идентификатори ва доимий узунликдаги тўрт белgili чиқариш санасидан ташкил топади; мавжуд бўлмаса ёки ноқулай бўлса, тасодифий байтлар яратилиб base64url орқали кодланиб юборилади, хусусиятлари HttpOnly, Secure, Path=/, Partitioned бўлиб, амал қилиш муддати максимал тўрт юз кунга белгиланади.
- Автоматик янгилаш: чиқариш санаси тахминан ўн икки кунлик стандарт янгилаш оралиғидан ўтган ёки келажакка тўғри келганда, айнан шу i қайта юборилиб чиқариш санаси янгиланади; оралиқ ичидаги сўровларда жавоб бошқаси ёзилмайди. Чегара проксиси барқарор йўналиш калити сифатида дастлабки 22 белгини олади.
- Домен стратегияси: стандарт равишда CookieDomain::AUTO_TLD ишлатилиб, сўров Host қийматидан сўнгги асосий домен белгиси ажратиб олинади (белгилар сонини with_tld_level орқали ўзгартириш мумкин); шунингдек, CookieDomain::fixed орқали доимий доменни белгилаш ёки CookieDomain::HOST_ONLY орқали фақат жорий Host учун ишлатиш ҳам мумкин.
- RealIp: стандарт равишда прокси сўров бошқаларига ишонилмайди; .trusted() чақирилгандан кейин мижознинг ҳақиқий манзили CF-Connecting-IP, X-Real-IP, X-Forwarded-For устуворлиги бўйича таҳлил қилинади; аниқланмаса ёки ишонч фаоллаштирилмаган бўлса, уланишнинг қарши томони манзилига ўтилади.
- CaptchaToken: қайта юбориш сўрови бошқаси c даги base64url капча маълумотларини ўқиб контекстга киритади, интерфейс томонидан текшириш учун.
- Cors: CorsOrigin::Any, CorsOrigin::Echo ва CorsOrigin::Fixed вариантларини қўллаб-қувватлайди, OPTIONS олдиндан текширув сўровларини автоматик тўсиб 204 қайтаради; стандарт равишда фақат content-type рухсат этилади, капча бошқаси allow_header(hio_api_captcha::CAPTCHA_HEADER) орқали қўшилади.
- BodyLimit: ўрта восита босқичида сўров танасининг байт узунлиги юқори чегарасини текширади, ошганда 413 Payload Too Large қайтаради.
- TraceLog: тегишли Info журнал мақсади фаоллаштирилганда ҳар бир сўровнинг усули, йўли, ҳолат коди, қарши томон манзили ва микросониялардаги бажарилиш вақтини қайд этади.

## Ўтказиш протоколи ва ҳолат кодлари

### Сўров ва жавоб кадрларга бўлиниши

Сўров усули доимий равишда PUT бўлиб, сўров танаси битта icode билан кодланган CallLi дан иборат:

- id_li: чақириқ рақамлари рўйхати; бир пакет ичида рақамлар такрорланмайди
- func_li: функция enum рақамлари рўйхати
- arg_li: тегишли кириш параметрларининг icode кодланган байтлари рўйхати

Жавобда HTTP 200 қайтарилади; HTTP/1.1 Transfer-Encoding: chunked ёки HTTP/2, HTTP/3 даги DATA оқими ичида аниқ узунликли кадрлаш ишлатилади, таҳлил транспорт қатлами пакет чегараларидан мустақил:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Бир пакет ичидаги турли call_id лар амалдаги тугаш тартибида қайтарилади; сервер оқимли интерфейси бир хил call_id учун узлуксиз бир нечта StreamItem кадрини юборади ва охирида StreamEnd ёки хато кадрын юборади. call_id 0 бўлса, бутун пакетни таҳлил қилиш муваффақиятсиз бўлгани, сон ёки ҳажм чегараси ошгани каби пакет даражасидаги рамкавий хатони ангратади.

### Ҳолат кодлари таърифи

Пастки қатламда битта чақириқ ҳолати u8 орқали ифодаланади, рамка қуйидаги маъноларни захира қилади:

- Ok: битта чақириқ муваффақиятли бажарилди, юклама қайтарилган қийматнинг icode байтларидан иборат
- StreamItem: оқимли тарзда битта маълумот юборилди, юклама элемент турининг icode байтларидан иборат
- StreamEnd: оқимли юбориш муваффақиятли якунланди, юклама бўш
- Err: бизнес қатлами хато қайтарди, юклама интерфейс хато турининг icode байтларидан иборат
- Captcha: инсон-машина текшируви талаб этилади, юклама ихтиёрий капча савол маълумотларидан иборат
- NeedSignin: тизимга кирилмаган ёки кириш ҳолати амал қилмайди
- NoPermission: рухсатлар етарли эмас
- RateLimit: тезлик чеклови ишга тушди
- MissFunc: функция рақами мавжуд эмас ёки ишдан чиқарилган
- ArgsInvalid: сўров танаси, кириш параметрлари ёки капча сўров бошқасини таҳлил қилиш муваффақиятсиз бўлди
- BatchLimit: бир пакетдаги чақириқлар сони ёки юклама ҳажми юқори чегарадан ошди
- Internal: серверда кутилмаган ички хато юз берди
- MiddlewareErr: ўрта восита сўровни рад этди ёки ижро этиш муваффақиятсиз бўлди

### Капчани қайта юбориш механизми

Бир нечта параллел қўшимча чақириқ бир вақтда Captcha ҳолатини келтириб чиқарса, фронтенд капча ойналарини бирлаштирмайди; бунинг ўрнига ҳар бир call_id учун фойдаланувчи рўйхатга олган асинхрон капча функциясини мустақил равишда ишга туширади, маълумотлар олингандан кейин битта PUT сўровини алоҳида қайта юбориб, base64url маълумотларини HTTP сўров бошқаси c орқали тўғридан-тўғри серверга етказади.

## Кодни генерация қилиш ва илгарилатиш

### Сканировка ва буйруқ параметрлари

Команда қатори воситаси параметрларни clap_args асосида таҳлил қилади ва белгиланган манба коди каталогидagi очиқ модуллар ва функцияларни сканерлайди:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Позициявий параметр: Rust API манба коди каталогининг йўли (mod.rs ёки lib.rs файли мавжуд)
- --rs: генерация қилинадиган Rust enum, йўналиш боғламалари ва тақсимлагичнинг чиқариш каталоги
- generatsiya qilingan frontend kodlash/dekodlash, interfeys funksiyalari va tur deklaratsiyalari uchun chiqish katalogi
- generatsiya qilingan kodda frontend runtime modulini import qilish yo'li; standart qiymat — ./_.js
- generatsiya qilingan kodda icode asosiy runtime paket nomini import qilish; standart qiymat — @i18n.site/icode
- кўрсатилган тип псевдонимларини BigInt кодлаш/коддан чиқаришга (u64n ёки i64n) хариталайди; вергул билан ажратиш ёки такроран ўтказиш қўллаб-қувватланади

### Инкрементал равишда барқарор перечислениелар ва киритиш параметрлари структураларини яратиш

Ҳар бир сканерлашда аввал мавжуд генерацияланган файллар ўқилади ва функцияларнинг тўлиқ номлари бўйича аввалги рақамлар мослаштирилади; янги функцияларга рақамлар кетма-кет ажратилади, ўчирилган функцияларнинг рақамлари изоҳ сифатида сақланиб, бошқа қайта ишлатилмайди. Кейинроқ худди шу номдаги функция тикланса, аввалги рақам давом эттирилади; бу кулрангли чиқариш ва иссиқ қайта ишга тушириш пайтида аввалги ҳамда кейинги версиялар протоколи мослигини таъминлайди:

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

Бизнес-функцияларнинг фреймворк параметрларидан ташқари киритиш параметрлари қуйидаги қоидалар асосида автоматик ишловга олинади:

- Бизнес-параметрлар йўқ бўлса, тўғридан-тўғри бўш юк юборилади ва қўшимча структура яратилмайди.
- Ягона бизнес-параметрнинг ўзи аллақачон фойдаланувчи белгиланган структура бўлса, у тўғридан-тўғри қайта ишлатилади.
- Битта скаляр, коллекция ёки перечислениели киритиш параметри, шунингдек, кўп параметрли функциялар учун генерацияланган файлда яширин киритиш параметрлари структраси автоматик яратилади; у icode метадата қўшимчасини ўз ичига олади. Бу кейинчалик эски клиентлар мослигини бузмай, охирига ихтиёрий параметрлар қўшишни осонлаштиради.
- Бизнес-функция параметрларни &str ёки &[u8] орқали қабул қилса, яратилган киритиш параметрлари структраси автоматик равишда умр давомийлиги параметрини ўз ичига олади ва сўров буферидан нол кўчириш усулида маълумотларни ўқиб коддан чиқаради; охирида кетма-кет келадиган Option параметрларига icode стандарт қиймати белгиси автоматик қўшилади.

### Типларнинг етиб бориш имкониятини кузатиш ва текшириш

Сканер ҳар бир роутинг орқали очилган интерфейсларнинг илдиз типларидан бошлаб, киритиш параметрлари, қайтариш қийматлари, StreamTx элементлари ва бизнес хатолари бўйлаб модульлар ҳамда иш маконлари ўртасидаги фойдаланувчи белгиланган структуралар, перечислениелар ва тип псевдонимларини кузатиб боради:

- Фақат интерфейс орқали амалда етиб бориш мумкин бўлган типлар генерацияланади; ички хусусий маълумотлар структуралари фронтендга очилмайди.
- Генерик структуралар интерфейсга ўтказилган аниқ аргументлар асосида мономорфлаштирилади; type псевдонимлари автоматик равишда ичкарисидаги типларга қадар тарқатилади.
- Майдонлардаги skip ва доимий default атрибутлари синхронлаштирилади; стандарт қиймат статик томонда ҳисоблаб чиқиб бўлмайдиган мураккаб ифодани ўз ичига олса, сканерлаш босқичида хато чиқарилади.
- Тўлиқ олтмиш тўрт битли аниқликка эга бутун сон типлари учун --bigint-type орқали кўрсатилган псевдонимларни BigInt кодлаш/коддан чиқаришга хариталаш қўллаб-қувватланади; бу браузердаги икки каррали аниқликдаги сузувчи нуқта сонларининг аниқлик йўқотилишининг олдини олади.
- Етиб бориш мумкин бўлган фойдаланувчи белгиланган типда icodeнинг Encode ёки Decode деривацияси мавжуд бўлмаса, сканерлаш босқичида файл йўли аниқланиб, хато чиқарилади.

### JS маҳсулотлари структраси ва изоҳларни ўтказиш

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) файлидаги статик компиляция услубига таяниб, фронтенд код генерацияси соф Rust орқали амалга оширилади; меҳмон Node ёки Bun иш вақтига эҳтиёж йўқ:

- Структуралар ва кортежлар ихчам позицияли массивлар орқали ифодаланади; такроран ишлатиладиган асл комбинаторлар компиляция вақтида умумий _e.js ва _d.js файлларига ажратилади. Бир хил имзоли типлар автоматик қайта экспорт қилиниб қайта ишлатилади ва пакетлаштиргич билан биргаликда эҳтиёжга қараб танлаб чиқилади.
- Структуралар учун майдон индексларини сақловчи доимий объектлар ҳам синхрон яратилади; бу массивларни деструктив ажратишни ҳам, индекслар доимийлари орқали майдонларга ном билан киришни ҳам қўллаб-қувватлайди ва объект ўраш харажатларини йўққа чиқаради.
- Юксиз перечислениелар учун номланган бутун сонли доимийлар объекти яратилади; юкли перечислениелар учун фарқланадиган кортежлар унитармаси яратилади; бизнес хатолари перечислениелари ва структуралари мос чақиришларнинг хато декодерларига автоматик боғланади.
- Ҳар бир интерфейс файли ./_.js дан асосий чақириш примитивларини импорт қилади ҳамда функция рақами, киритиш параметрлари кодлагичи, чиқиш параметрлари декодери ва хато декодерини автоматик боғлайди.
- Тўлиқ .d.ts декларация файллари ҳам синхрон яратилади; TypeScriptнинг номланган кортежларидан фойдаланиб, барча майдон номлари, майдон индексларининг доимий типлари ва перечислениелар вариантлари сақланади.
- Rust манба кодидаги ҳужжатлаш изоҳлари ажратиб олиниб, генерацияланган .js ва .d.ts файлларидаги функцияларга, параметрларга, структураларга, майдонларга ва перечислениелар вариантларига автоматик ўтказилади.

## Фронтенд эргономикаси

### Иш вақти конфигурацияси

Фронтенд иш вақти ./_.js файли State, StatusError ва қуйидаги муҳит конфигурацияси ғилдиракларини экспорт қилади:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Интерфейснинг асосий манзили ёки роутинг префиксини белгилаш
setBase('/api')

// Ихтиёрий: гуруҳлаш юқори чегарасини ўзгартириш (стандарт равишда бир гуруҳда кўпи билан 64 та сўров ва 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Асинхрон текшириш коди ойналаси логикасини рўйхатдан ўтказиш; ҳар бир ишга тушириш алоҳида чақирилади ва бошқалари билан бирлаштирилмайди
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Умумий ҳолат кодлари ғилдирагини рўйхатдан ўтказиш; қайтарилган қиймат обунадан воз кечиш учун ишлатилиши мумкин
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Бизнес-чақиришлар ва автоматик гуруҳлаш

Генерацияланган фронтенд функциялари одатдаги асинхрон функциялар билан бир хил; иш вақтида роутинг бўйича юбориш учун навбат сақланади ва охиридаги ихтиёрий параметр орқали signal ҳамда headers ўтказиш қўллаб-қувватланади:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Бир хил воқеалар циклида бир хил роутингга юборилган чақиришлар микровазифа орқали автоматик равишда битта PUT сўровига бирлаштирилади
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Майдонларга деструктив ажратиш ёки структура индекси доимийлари орқали кириш мумкин; қўшимча ўраш объекти йўқ
const [uid, name] = user
console.log(uid, name, user[User.name])

// Қаттиқ типланган бизнес хатолари автоматик декодлангандан кейин ташланади
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Пароль хато')
  }
}

// Сервер томонидан оқимли юбориш AsyncIterable қайтаради ва AbortSignal орқали фаол тўхтатишни қўллаб-қувватлайди
const ac = new AbortController()
for await (const chunk of complete('Салом', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Гуруҳлаш ва тўғридан-тўғри юбориш қоидалари:

- Бир хил роутингга юборилган битта чақиришлар навбатга қўшилади ва биринчи элемент қўшилганда микровазифа ишга туширилиб, улар биргаликда юборилади; навбатдаги элементлар сони ёки кодланган байтлар миқдори юқори чегарага етса, дарҳол олдинроқ юборилади.
- Текшириш коди сўров бошидаги c билан қайта чақиришлар, бир гуруҳ байт чегарасидан ошадиган жуда катта юклар ва сервер томонидан оқимли юборишлар гуруҳлаш навбатини айланиб ўтиб, мустақил PUT сўровларини бошлайди; бу фронтенд оқимли сўровни бекор қилганда бир хил гуруҳдаги қисқа чақиришларнинг нотўғри узилишининг олдини олади.

## Динамик сертификат кэши

Кўп доменли TLS ва QUIC сценарийлари учун сертификат юклаш шартномаси ҳамда ядроли битта ядрога асосланган қулфсиз кэш тақдим этилади:

- Сақлаш воситасини ажратиш: hio_cert_trait::CertLoader Send чекловини талаб қилмайди; ички қатлам тўғридан-тўғри тредга хос уланишлар тўпламини сақлаши мумкин; load ихтиёрий SNIни қабул қилади (SNI бўлмаса, CertScope::Default қайтарилиши мумкин) ва Exact ҳамда Wildcard диапазонларини қўллаб-қувватлайди.
- Конкурент бирлаштириш ва чиқариб ташлаш: hio_cert::CertStore битта ядрога тегишли Rc орқали умумлаштирилади; бир хил доменга бир вақтда келадиган совуқ юкламалар бир марта манбага мурожаат қилишга бирлаштирилади ва таймер назорати остида бўлади; S3-FIFO ва LRU чиқариб ташлаш стратегиялари, бўш натижалар ҳамда хатоларнинг манфий кэши ва фон режимдаги муддатли тозалаш қўллаб-қувватланади.
- Муддати ўтган сертификатларни хавфсиз ўчириш: сертификат муддати ўтгани аниқланганда, CertLoader::removeга ядро сертификати SHA-256 изи сақланган ExpiredCert ўтказилади; бу бир вақтда сертификатни янгилаш сценарийларида янги сертификатнинг нотўғри ўчирилишининг олдини олади.
- Протоколлараро қайта ишлатиш: бир хил CertStore resolve_tcp ва resolve_quic орқали мос равишда конфигурацияланган ALPN рўйхатлари асосида TCP ва QUIC сервер конфигурацияларини яратиб кэшлайди, шунингдек, SniResolve интерфейсини амалга ошириб, TLS қўл сиқиши билан тўғридан-тўғри ишлайди.

## Нафис ёпиш ва тўхташсиз қайта ишга тушириш

### Тўхтатиш сигнали ва уланишларни бўшатиш

Server tomon hio_signal::ShutdownFlag (Server::with_shutdown_flag yoki Server::with_ctrl_c orqali) vositasida uzilish va to'xtatish signalini kuzatadi:

- Signal kelishi bilan yangi ulanishlarni qabul qilishni darhol to'xtatadi, bo's turib turgan uzoq ulanishlarni uyg'otib yopadi; bir vaqtda faol HTTP/2 va HTTP/3 ulanishlariga GOAWAY kadrlarini yuborib, mijozlarni ko'chirish haqida xabardor qiladi.
- Yo'ldagi so'rovlar va faol oqimlar drain_timeout oreligida tabiiy tarzda yakunlanishini kutyadi, muddat o'tgach qolgan ulanishlarni tartib bilan qaytarib, jarayonni to'xtatadi.

### Linux'da issiq qayta ishga tushirish va systemd bilan hamkorlik

Linux'da har bir yadro uchun mustaqil voqealar sikli arxitekturasiga mo'ljallangan usul hio_restart va hio_quic_dcid hamkorligi orqali paket yo'qotmasdan issiq qayta ishga tushirishni amalga oshiradi:

- Yadro trafigini taqsimlash va TCP ko'chirish: har bir ishchi yadro SO_REUSEPORT orqali portni kuzatadi; Linux'da KernelRouter umumiy kartin jadvagini yaratib, BpfProg'ni (BPF_PROG_TYPE_SK_REUSEPORT) o'rnatadi; yangi nusha tayyor bo'lgach, active_gen avlodi almashtirilib, yangi ulanishlar yangi jarayonga yo'naltiriladi, net.ipv4.tcp_migrate_req yordamida esa hali accept orqali olinmagan qo'l siqish ulanishlari ko'chiriladi.
- DCID asosidagi QUIC yo'naltirish: QUIC serveri maxsus raqam, avlod raqami va ishchi yadro raqamini maqsadli ulanish identifikatori DcidRoute'ga kodlaydi; yangilash oreligida eBPF dasturi uzun boshli qo'l siqish paketlarini yangi avlodga yetkazadi, eski avloдни ko'rsatuvchi qisqa boshli ma'lumot paketlarini esa eski jarayondagi tegishli yadroga qaytaradi; eski jarayon HTTP/3 GOAWAY signalini yuborib, mijozlarni ko'chirishni yo'naltiradi.
- systemd bilan hamkorlik jarayoni: xizmat birligi Type=notify rejimidan foydalanadi; SdNotify orqali systemd'ga Ready, Reloading va Stopping holatlari haqida xabar beradi, shuningdek, Unix domenli soket orqali BPF kartin jadvali fayl deskriptorlarini topshirilgach eski nushani bo'shatishga undaydi.
- Ishlab chiqish mashinalari va cheklangan muhitlar uchun zaxira usul: macOS'da yoki CAP_BPF / CAP_NET_ADMIN imtiyozlari yetishmaydigan muhitlarda kuzatuv fayl deskriptorlari Unix domenli soket orqali SCM_RIGHTS (handoff_listener) vositasida avtomatik ravishda topshiriladi va GOAWAY bilan birgalikda ulanishlar bo'shatiladi.
