[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Անգլերեն](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Պարզեցված չինարեն](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv)-ի համընդհանուր HTTP միջնորդ՝ վստահելի հաճախորդի IP, CORS, հարցման մարմնի չափի սահմանափակում և հարցման տևողության լոգավորում։

Միջնորդը կարդում է միայն հարցման գլխագրերը, կապի հակառակ կողմը և հարցման հատկանիշները. այն չի ճանաչում RPC-ի կադրավորումը, սարքի Cookie-ները կամ հաստատման կոդերը, ուստի սովորական սերվերային կիրառություններն ու RPC-ի միջուկը կարող են համատեղ օգտագործել նույն շերտերի հավաքածուն։

## Հնարավորություններ

- `RealIp`-ը հերթականությամբ վերլուծում է հաճախորդի հասցեն՝ `CF-Connecting-IP`, `X-Real-IP` և `X-Forwarded-For` գլխագրերի վերջին տարրից, աջակցելով `ip:port` և `[ipv6]:port` ձևաչափերին։ Պրոքսիի գլխագրերը կարդում է միայն վստահելիությունը հստակ ակտիվացնելու դեպքում․ մեկարժեք գլխագիրը պետք է հայտնվի ճիշտ մեկ անգամ և վերլուծվի որպես ամբողջական արժեք․ կրկնությունները կամ բացատները մերժվում են։ Վերոնշյալ հերթականությամբ առաջին գոյություն ունեցող գլխագիրը միայնակ վերլուծվում է, իսկ եթե համապատասխան գլխագիր չկա կամ այն անհնար է վերլուծել, օգտագործվում է կապի հակառակ կողմը։ Գլխագիրը առանձին վերլուծելու համար կանչեք `RealIp::parse_head`-ը։
- `set_real_ip`-ը վերլուծված `IpAddr`-ը գրում է հարցման հատկանիշներին, իսկ `real_ip_of` / `real_ip_of_attr`-ը կարդում է և անհաջողության դեպքում վերադառնում կապի հակառակ կողմին։ `Ip`-ը հասցեն փաթեթավորում է որպես հարցման արժեք։
- `Cors`-ը `204` պատասխանով արձագանքում է `Access-Control-Request-Method` պարունակող նախնական `OPTIONS` հարցումներին և հրապարակում թույլատրվող մեթոդներն ու հարցման գլխագրերը, իսկ սովորական `OPTIONS`-ները սովորական կերպով փոխանցվում են ուղղորդմանը։ `Cors::new`-ը լռելյայն թույլատրում է ցանկացած աղբյուր՝ առանց հավատարմագրերի, ուստի պատասխանը կրում է `*` և հավատարմագրի դաշտ չունի։ Հավատարմագրերը հստակ ակտիվացվում են `with_credential(true)`-ով, որից հետո ընդհանուր քաղաքականությունը կրկնօրինակում է հարցման աղբյուրը՝ `*`-ի փոխարեն։ Աղբյուրից կախված քաղաքականությունները միշտ ուղարկում են `Vary: Origin`, նույնիսկ եթե հարցումը աղբյուր չի պարունակում։ Կրկնվող `Origin`-ները մերժվում են․ դրանք ո՛չ մասնակցում են նախնական ստուգմանը, ո՛չ էլ կրկնօրինակվում։ `CorsOrigin`-ն աջակցում է ցանկացած աղբյուրի, աղբյուրի կրկնօրինակման և ֆիքսված ցանկի։ Լռելյայն հարցման գլխագրերից թույլատրվում է միայն `content-type`-ը, մյուսները հստակ ավելացվում են `allow_header`-ով։
- `BodyLimit`-ը `413` սխալով մերժում է հարցումը, եթե նշված երկարությունը կամ արդեն ստացված հարցման մարմինը գերազանցում է սահմանափակումը։
- `TraceLog`-ը `log`-ի միջոցով `hio_srv_mw::trace` թիրախում գրանցում է մեթոդը, ուղին, վիճակը, կապի հակառակ կողմը և տևողությունը։ Եթե թիրախում `Info` մակարդակը ակտիվացված չէ, ոչինչ չի չափվում։

## Օգտագործում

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
      // Հավատարմագրերով աղբյուրները և հաստատման կոդի գլխագրերը պետք է հստակ թույլատրվեն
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

Այս շերտերը կարելի է անմիջապես կապել նաև `hio_srv`-ի ուղղորդչին։

`Ip`-ը քաղողի (extractor) միջոցով միանում է RPC-ի միջուկին՝

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Հարակցություններ

- `RealIp`՝ `new`, `trusted`, `with_trusted`, `parse_head`. Իրացնում է `Layer`-ը։
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`՝ տիպավորված գրման և կարդման ֆունկցիաներ. հատկանիշի բանալին ներքին հաստատուն է և կարող է պարունակել միայն `IpAddr`։
- `Ip`՝ `get` և հասցեի հրապարակային դաշտեր. իրացնում է `hio_api_core::Extract`-ը, գործարար ֆունկցիաներն այն ստանում են որպես `Ext<Ip>`։
- `Cors` և `CorsOrigin`՝ `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`։
- `BodyLimit`՝ `new`։
- `TraceLog`՝ `new`։
