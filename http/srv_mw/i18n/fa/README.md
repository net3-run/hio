[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![انگلیسی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![چینی ساده‌شده](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

میان‌افزار عمومی HTTP برای [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): آدرس IP قابل‌اعتماد کلاینت، CORS، محدودیت اندازهٔ بدنهٔ درخواست و ثبت زمان انجام درخواست.

میان‌افزار فقط سرآیندهای درخواست، طرف مقابل اتصال و ویژگی‌های درخواست را می‌خواند و با تکه‌بندی RPC، کوکی‌های دستگاه و کد تأیید آشنایی ندارد؛ بنابراین برنامه‌های سمت سرور معمولی و هستهٔ RPC می‌توانند از یک‌جای لایهٔ مشترک استفاده کنند.

## ویژگی‌ها

- `RealIp` به‌ترتیب از `CF-Connecting-IP`، `X-Real-IP` و آخرین عنصر `X-Forwarded-For` آدرس کلاینت را تجزیه می‌کند و از قالب‌های `ip:port` و `[ipv6]:port` پشتیبانی می‌کند. سرآیندهای پروکسی فقط در صورت فعال‌کردن صریح اعتماد خوانده می‌شوند؛ یک سرآیند تک‌مقداری باید دقیقاً یک بار ظاهر شود و به‌طور کامل تجزیه شود، تکراری یا شامل ویرگول باشد رد می‌شود. از میان سرآیندهای موجود، اولین سرآیند مطابق این ترتیب به‌طور انحصاری تجزیه می‌شود؛ اگر هیچ سرآیند گزینه‌ای وجود نداشته باشد یا قابل تجزیه نباشد، به طرف مقابل اتصال بازگشت داده می‌شود. برای تجزیهٔ جداگانهٔ یک سرآیند، `RealIp::parse_head` را فراخوانی کنید.
- `set_real_ip` مقدار `IpAddr` تجزیه‌شده را در ویژگی‌های درخواست می‌نویسد؛ `real_ip_of` / `real_ip_of_attr` آن را می‌خوانند و در صورت نبود، به طرف مقابل اتصال بازگشت می‌دهند. `Ip` آدرس را در قالب یک مقدار درخواستی می‌پیچد.
- `Cors` برای درخواست‌های پیش‌بررسی `OPTIONS` دارای `Access-Control-Request-Method` با کد `204` پاسخ می‌دهد و روش‌ها و سرآیندهای مجاز را اعلام می‌کند؛ درخواست‌های `OPTIONS` معمولی نیز طبق روال وارد مسیریابی می‌شوند. `Cors::new` به‌طور پیش‌فرض هر مبدأ را مجاز می‌داند و اعتبارنامه‌ای ندارد، بنابراین پاسخ شامل `*` است و فیلد اعتبارنامه‌ای ندارد. اعتبارنامه با `with_credential(true)` به‌صراحت فعال می‌شود و پس از آن سیاست‌های جایگزین مبدأ درخواست را بازنمایی می‌کنند به‌جای `*`. سیاست‌هایی که به مبدأ درخواست وابسته‌اند، حتی اگر درخواست مبدأ نداشته باشد، همیشه `Vary: Origin` را ارسال می‌کنند. مبدأهای تکراری رد می‌شوند: نه در پیش‌بررسی شرکت داده می‌شوند و نه بازنمایی می‌گردند. `CorsOrigin` مبدأ دلخواه، مبدأ بازنمایی‌شده و فهرست ثابت را پشتیبانی می‌کند. به‌طور پیش‌فرض فقط `content-type` در سرآیندهای درخواست مجاز است و سایر سرآیندها باید با `allow_header` به‌صراحت اضافه شوند.
- `BodyLimit` در صورتی که طول اعلام‌شده یا بدنهٔ درخواست دریافت‌شده از حد مجاز بیشتر باشد، با کد `413` درخواست را رد می‌کند.
- `TraceLog` از طریق `log`، روش، مسیر، وضعیت، طرف مقابل و زمان انجام را در هدف `hio_srv_mw::trace` ثبت می‌کند. اگر هدف سطح `Info` را فعال نکرده باشد، هیچ‌چیز اندازه‌گیری نمی‌شود.

## استفاده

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
      // مبدأهای دارای اعتبارنامه و سرآیندهای کد تأیید باید به‌صراحت مجاز شوند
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

این لایه‌ها را می‌توان مستقیماً به مسیریاب `hio_srv` نیز متصل کرد.

`Ip` از طریق استخراج‌کننده به هستهٔ RPC متصل می‌شود:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## رابط‌ها

- `RealIp`: `new`، `trusted`، `with_trusted`، `parse_head`، پیاده‌سازی `Layer`.
- `set_real_ip`، `real_ip_of`، `real_ip_of_attr`: توابع نوشتن و خواندن نوع‌دار؛ کلید ویژگی یک ثابت داخلی است و فقط می‌توان `IpAddr` را در آن ذخیره کرد.
- `Ip`: `get` و فیلد عمومی آدرس؛ پیاده‌سازی `hio_api_core::Extract`، توابع کاربردی آن را به‌صورت `Ext<Ip>` دریافت می‌کنند.
- `Cors` و `CorsOrigin`: `new`، `with_origin`، `allow_method`، `allow_header`، `with_credential`، `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
