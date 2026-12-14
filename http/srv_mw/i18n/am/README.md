[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![እንግሊዝኛ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![ቀላል ቻይንኛ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) የጋራ HTTP መካከለኛ ማሽን፦ የተማከለ የደንበኛ IP፣ CORS፣ የጥያቄ አካል መጠን ገደብ እና የጥያቄ ጊዜ መዝገብ።

መካከለኛው ማሽን የጥያቄ ራስን፣ የተያያዘውን ጎን እና የጥያቄ ባህሪያትን ብቻ ያንብባል፤ የRPC ፍሬም መከፋፈልን፣ የመሣሪያ Cookieን እና የማረጋገጫ ኮድን አይታወቅም፤ ስለዚህ የተለመዱ የአገልጋይ መተግበሪያዎች እና የRPC ከርነል ተመሳሳይ ንብርብርን መጠቀም ይችላሉ።

## ባህሪያት

- `RealIp` በቅደም ተከተል ከ`CF-Connecting-IP`፣ `X-Real-IP` እና `X-Forwarded-For` የመጨረሻ አባል የደንበኛውን አድራሻ ይተነትናል፤ `ip:port` እና `[ipv6]:port`ን ይደግፋል። የፕሮኢ ራስን የሚያንብበው ማመካኛ በግልጽ ሲነቃ ብቻ ነው፤ የአንድ እሴት ራስ በትክክል አንድ ጊዜ መከሰትና በሙሉ መተንተን አለበት፤ ተደጋጋሚ ወይም ኮማ ያለው ይገደባል። ከላይ በተጠቀሰው ቅደም ተከተል የሚገኘው የመጀመሪያው ራስ ብቻ ይተነትናል፤ የሚተነትን ራስ ከሌለ ወይም መተንተን ካልተቻለ ወደ የተያያዘው ጎን ይመለሳል። ራስን በተናጠል ለመተንተን `RealIp::parse_head`ን ይጠቀሙ።
- `set_real_ip` የተተነተነውን `IpAddr` ወደ ጥያቄ ባህሪያት ይጽፋል፤ `real_ip_of` / `real_ip_of_attr` ይነባሉ እና ወደ የተያያዘው ጎን ይመለሳሉ። `Ip` አድራሻውን እንደ ጥያቄ እሴት ይያዛል።
- `Cors` `Access-Control-Request-Method` ያለውን የቅድመ ፈተና `OPTIONS` በ`204` ምላሽ ይመለሳል፣ የሚፈቀዱትን ዘዴዎች እና የጥያቄ ራሶችንም ይገልጻል፤ የተለመደው `OPTIONS` ደግሞ እንደተለመደው ወደ ሩት ይገባል። `Cors::new` በነባሪ ማንኛውንም ምንጭ ያስፈቅዳል እና ማረጋገጫ አያካትትም፤ ስለዚህ ምላሹ `*`ን ይይዛል እና የማረጋገጫ ሜዳ አይኖረውም። ማረጋገጫ በ`with_credential(true)` በግልጽ ይነቃል፤ ከዚያ በኋላ የሁሉንም የሚይዝ ፖሊሲ `*`ን ሳይሆን የጥያቄውን ምንጭ ይመልሳል። በጥያቄ ምንጭ ላይ የሚመሰረት ፖሊሲ፣ ጥያቄው ምንጭ ባይኖረውም `Vary: Origin`ን ሁልጊዜ ይልካል። ተደጋጋሚ `Origin` ይገደባል፤ በቅድመ ፈተናም ሆነ በምላሽ አይካተትም። `CorsOrigin` ማንኛውንም ምንጭ፣ የምንጭን መመለስ እና ቋሚ ዝርዝርን ይደግፋል። በነባሪ የጥያቄ ራስ `content-type`ን ብቻ ይፈቅዳል፤ ሌሎች ራሶች በ`allow_header` በግልጽ ይጨመራሉ።
- `BodyLimit` የተገለጸው መጠን ወይም የተቀበለው የጥያቄ አካል ገደቡን ሲያልፍ በ`413` ይገደባል።
- `TraceLog` በ`log` አማካይነት በ`hio_srv_mw::trace` ዒላማ ላይ ዘዴውን፣ መንገዱን፣ ሁኔታውን፣ የተያያዘውን ጎን እና የጊዜ መጠኑን ይመዘግባል። ዒላማው `Info`ን ካልነቃ ምንም አይለካም።

## አጠቃቀም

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
      // ማረጋገጫ ያለው ምንጭ እና የማረጋገጫ ኮድ ራስ በግልጽ መፈቀድ አለባቸው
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

እነዚህ ንብርብሮች በቀጥታ በ`hio_srv` ሩተር ላይም ሊገጠሙ ይችላሉ።

`Ip` በኤክስትራክተር አማካይነት ወደ RPC ከርነል ይገናኛል፦

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## መገናኛዎች

- `RealIp`፦ `new`፣ `trusted`፣ `with_trusted`፣ `parse_head`፤ `Layer`ን ያግኛል።
- `set_real_ip`፣ `real_ip_of`፣ `real_ip_of_attr`፦ የዓይነት ያላቸው የመጻጫ እና የመነባቂ ተግባራት፤ የባህሪያት ቁልፉ የውስጥ ቋሚ ሲሆን `IpAddr`ን ብቻ ማከማቸት ይችላል።
- `Ip`፦ `get` እና የሚገኝ የአድራሻ ሜዳ፤ `hio_api_core::Extract`ን ያግኛል፣ የንግድ ተግባራት ደግሞ `Ext<Ip>`ን እንደ ምትክ ይቀበላሉ።
- `Cors` እና `CorsOrigin`፦ `new`፣ `with_origin`፣ `allow_method`፣ `allow_header`፣ `with_credential`፣ `with_max_age`።
- `BodyLimit`፦ `new`።
- `TraceLog`፦ `new`።
