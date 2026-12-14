[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![အင်္ဂလိပ်](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![တရုတ်ရိုးရာ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) ၏ ယေဘုယျ HTTP middleware: ယုံကြည်စိတ်ချရသော client IP၊ CORS၊ request body အရွယ်အစား ကန့်သတ်ချက်နှင့် request ကြာချိန် log။

middleware သည် request header၊ connection peer နှင့် request attribute များကိုသာ ဖတ်ရှုပြီး RPC framing၊ device cookie နှင့် verification code တို့ကို မသိရှိသဖြင့် သာမန် server application နှင့် RPC kernel တို့သည် တစ်ခုတည်းသော layer stack ကို အတူတကွ အသုံးပြုနိုင်သည်။

## လုပ်ဆောင်ချက်များ

- `RealIp` သည် `CF-Connecting-IP`၊ `X-Real-IP` နှင့် `X-Forwarded-For` နောက်ဆုံးတန်ဖိုးမှ client နေရာစာရင်းကို အစဉ်လိုက် parse လုပ်ပြီး `ip:port` နှင့် `[ipv6]:port` တို့ကို ထောက်ပံ့သည်။ ထောက်ပံ့သော proxy header များကို ထင်ထင်ရှားရှား enable လုပ်ထားသည့်အခါသာ ဖတ်ရှုမည်။ တစ်တန်ဖိုးတည်းသော header သည် တစ်ကြိမ်တည်းသာ ပေါ်လာပြီး တန်ဖိုးတစ်ခုလုံးကို ဖတ်ရှုနိုင်ရမည်။ ထပ်တလဲလဲပေါ်ခြင်း သို့မဟုတ် comma ပါဝင်ခြင်းရှိပါက ပယ်ချမည်။ အထက်ပါအစဉ်အတိုင်း ပထမဆုံးတည်ရှိသော header သည် တစ်ခုတည်းသာ parse လုပ်ခံရမည်။ ရွေးချယ်စရာ header မရှိသည့်အခါ သို့မဟုတ် parse မလုပ်နိုင်သည့်အခါ connection peer သို့ ပြန်လည်သုံးသပ်မည်။ header ကို သီးသန့် parse လုပ်ရန် `RealIp::parse_head` ကို ခေါ်ဆိုနိုင်သည်။
- `set_real_ip` သည် parse ပြီးသား `IpAddr` ကို request attribute ထဲသို့ ရေးသွင်းပေးပြီး `real_ip_of` / `real_ip_of_attr` တို့သည် ဖတ်ရှုကာ connection peer သို့ ပြန်လည်သုံးသပ်ပေးသည်။ `Ip` သည် နေရာစာရင်းကို request value အဖြစ် ထုပ်ပိုးပေးသည်။
- `Cors` သည် `Access-Control-Request-Method` ပါဝင်သော preflight `OPTIONS` ကို `204` ဖြင့် တုံ့ပြန်ပြီး ခွင့်ပြုထားသော method များနှင့် request header များကို ကြေညာသည်။ သာမန် `OPTIONS` ကိုမူ routing ထဲသို့ ပုံမှန်ပင် ဝင်ရောက်စေသည်။ `Cors::new` သည် default အားဖြင့် မည်သည့် origin ကိုမဆို ခွင့်ပြုပြီး credential မပါဘဲ တုံ့ပြန်သဖြင့် `*` နှင့် credential field မပါဘဲ ပြန်လာသည်။ credential ကို `with_credential(true)` ဖြင့် ထင်ထင်ရှားရှား enable လုပ်ရမည်။ ထို့နောက် wildcard policy သည် `*` အစား request origin ကို ပြန်လည်ပြသမည်။ request origin အပေါ် မူတည်သော policy များသည် request တွင် origin မပါရှိသော်လည်း `Vary: Origin` ကို အမြဲတမ်း ပို့ဆောင်သည်။ ထပ်တလဲလဲ `Origin` ကို ပယ်ချမည်။ preflight တွင် ပါဝင်ခြင်းမရှိသကဲ့သို့ ပြန်လည်ပြသခြင်းလည်း မရှိပေ။ `CorsOrigin` သည် မည်သည့် origin၊ ပြန်လည်ပြသသော origin နှင့် fixed list တို့ကို ထောက်ပံ့သည်။ default request header များတွင် `content-type` ကိုသာ ခွင့်ပြုပြီး အခြား header များကို `allow_header` ဖြင့် ထင်ထင်ရှားရှား ထည့်သွင်းရမည်။
- `BodyLimit` သည် ကြေညာထားသော အရွယ်အစား သို့မဟုတ် စုဆောင်းပြီးသား request body သည် ကန့်သတ်ချက်ကို ကျော်လွန်သည့်အခါ `413` ဖြင့် ပယ်ချသည်။
- `TraceLog` သည် `log` မှတစ်ဆင့် `hio_srv_mw::trace` target တွင် method၊ path၊ status၊ peer နှင့် ကြာချိန်တို့ကို မှတ်တမ်းတင်သည်။ target တွင် `Info` ကို enable မလုပ်ထားပါက တစ်စုံတစ်ရာကို မတိုင်းတာပေ။

## အသုံးပြုပုံ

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
      // credential ပါသော origin နှင့် verification code header များကို ထင်ထင်ရှားရှား ခွင့်ပြုရမည်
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

ဤ layer များကို `hio_srv` ၏ router တွင်လည်း တိုက်ရိုက် attach လုပ်နိုင်သည်။

`Ip` သည် extractor မှတစ်ဆင့် RPC kernel ထဲသို့ ဝင်ရောက်သည်။

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interface များ

- `RealIp`：`new`၊ `trusted`၊ `with_trusted`၊ `parse_head`၊ `Layer` ကို implement လုပ်သည်။
- `set_real_ip`၊ `real_ip_of`၊ `real_ip_of_attr`：type-aware ရေးသွင်းခြင်းနှင့် ဖတ်ရှုခြင်း function များ။ attribute key သည် internal constant ဖြစ်ပြီး `IpAddr` ကိုသာ သိမ်းဆည်းနိုင်သည်။
- `Ip`：`get` နှင့် public address field များ။ `hio_api_core::Extract` ကို implement လုပ်ပြီး business function များသည် `Ext<Ip>` ဖြင့် လက်ခံသည်။
- `Cors` နှင့် `CorsOrigin`：`new`၊ `with_origin`၊ `allow_method`၊ `allow_header`၊ `with_credential`၊ `with_max_age`။
- `BodyLimit`：`new`။
- `TraceLog`：`new`။
