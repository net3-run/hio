[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![انگریزی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![سادہ چینی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) کا عمومی HTTP درمیانی طبقہ: قابلِ اعتماد کلائنٹ IP، CORS، درخواست جسم سائز کی حد اور درخواست مدد کی لاگ۔

درمیانی طبقہ صرف درخواست ہیڈرز، کنکشن کے دوسرے سرے اور درخواست کی خصوصیات پڑھتا ہے، RPC فریمنگ، ڈیوائس کوکی اور ورچیفائی کیشن کوڈ سے واقف نہیں، لہٰذا عام سرور سائیڈ ایپلی کیشنز اور RPC کورل ایک ہی سیٹ کی تہوں کو مشترکہ طور پر استعمال کر سکتے ہیں۔

## خصوصیات

- `RealIp` ترتیب سے `CF-Connecting-IP`، `X-Real-IP`، `X-Forwarded-For` کے آخری آئٹم سے کلائنٹ پتہ پارس کرتا ہے، `ip:port` اور `[ipv6]:port` سپورٹ کرتا ہے۔ پراکسی ہیڈرز صرف صریح طور پر قابلِ اعتماد ہونے پر پڑھے جاتے ہیں؛ سنگل ویلیو ہیڈرز کو بالکل ایک بار ظاہر ہونا چاہیے اور پورا ویلیو پارس ہونا چاہیے، دہراؤ یا کوما والا ہونے پر مسترد کر دیا جاتا ہے۔ اوپر دیے ترتیب میں پہلا موجود ہیڈ منفرد پارس کرتا ہے؛ کوئی امیجنگ ہیڈ نہ ہو یا وہ پارس نہ ہو سکے تو کنکشن کے دوسرے سرے پر واپس آتا ہے۔ کسی ایک ہیڈ کو الگ پارس کرنے کے لیے `RealIp::parse_head` کال کریں۔
- `set_real_ip` پہلے سے پارس شدہ `IpAddr` کو درخواست کی خصوصیت میں لکھتا ہے، `real_ip_of` / `real_ip_of_attr` پڑھتے ہیں اور دوسرے سرے پر واپس آتے ہیں۔ `Ip` پتے کو درخواست کی قدر میں پیچیدہ کر دیتا ہے۔
- `Cors` میں `Access-Control-Request-Method` والا پری فلیٹ `OPTIONS` کو `204` سے جواب دیتا ہے اور اجازت دیے گئے طریقوں اور درخواست ہیڈرز کا اعلان کرتا ہے؛ عام `OPTIONS` روٹنگ میں عادی طور پر آتے ہیں۔ `Cors::new` کوئی بھی اوریجن اجازت دیتا ہے اور وثائق کے بغیر، لہٰذا جواب `*` سمیت کوئی وثائق فیلڈ نہیں رکھتا؛ وثائق `with_credential(true)` سے صریح طور پر فعال کیے جاتے ہیں، اس کے بعد وائلڈ کارڈ پالیسی `*` کے بجائے درخواست اوریجن کو واپس دکھاتی ہے۔ درخواست اوریجن پر منحصر پالیسیاں، چاہے درخواست میں اوریجن نہ ہو، ہمیشہ `Vary: Origin` بھیجتی ہیں۔ دوبارہ `Origin` مسترد کیا جاتا ہے: نہ پری فلیٹ میں شامل ہوتا ہے، نہ واپس دکھایا جاتا ہے۔ `CorsOrigin` کوئی بھی اوریجن، اوریجن واپس دکھانا اور مقررہ فہرست سپورٹ کرتا ہے۔ ڈیفالٹ درخواست ہیڈرز صرف `content-type` کی اجازت دیتے ہیں، دیگر ہیڈرز `allow_header` سے صریح طور پر شامل کیے جاتے ہیں۔
- `BodyLimit` اعلان کردہ لمبائی یا وصول شدہ درخواست جسم حد سے تجاوز کرنے پر `413` سے مسترد کرتا ہے۔
- `TraceLog` `log` کے ذریعے `hio_srv_mw::trace` مقصد پر طریقہ، راستہ، حیثیت، دوسرا سرہ اور مدد ریکارڈ کرتا ہے۔ اگر مقصد پر `Info` فعال نہ ہو تو کچھ بھی ماپا نہیں جاتا۔

## استعمال

```rust
use hio::rt::current_net_core;
use hio_srv::{Router, Server};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

fn main() -> hio::IoResult<()> {
  let rt = hio::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { "hello" })
      .layer(RealIp::new().trusted())
      // وثائق کے ساتھ اوریجن اور ورچیفائی کیشن کوڈ ہیڈرز کو صریح طور پر اجازت دینی ہوگی
      .layer(
        Cors::new()
          .with_origin(CorsOrigin::Echo)
          .with_credential(true)
          .allow_header("c"),
      )
      .layer(BodyLimit::new(1024 * 1024))
      .layer(TraceLog::new());
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

یہ تہیں براہِ راست `hio_srv` کے راؤٹر پر بھی لگائی جا سکتی ہیں۔

`Ip` ایکسیکٹر کے ذریعے RPC کورل میں شامل ہوتا ہے:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## انٹرفیس

- `RealIp`: `new`، `trusted`، `with_trusted`، `parse_head`؛ `Layer` کی عملکاری کرتا ہے۔
- `set_real_ip`، `real_ip_of`، `real_ip_of_attr`: طرز بند لکھنے اور پڑھنے کے فنکشنز؛ خصوصیت کی کีย์ اندرونی مستقل ہے، صرف `IpAddr` محفوظ کیا جا سکتا ہے۔
- `Ip`: `get`، اور عوامی پتہ فیلڈز؛ `hio_api_core::Extract` کی عملکاری کرتا ہے، کاروباری فنکشنز `Ext<Ip>` کے ذریعے وصول کرتے ہیں۔
- `Cors` اور `CorsOrigin`: `new`، `with_origin`، `allow_method`، `allow_header`، `with_credential`، `with_max_age`۔
- `BodyLimit`: `new`۔
- `TraceLog`: `new`۔
