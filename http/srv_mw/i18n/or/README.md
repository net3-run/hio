[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ଇଂରାଜୀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![ସରଳୀକୃତ ଚୀନା](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) ର ସାଧାରଣ HTTP ମିଡଲୱେୟାର: ବିଶ୍ୱସନୀୟ କ୍ଲାଏଣ୍ଟ IP, CORS, ଅନୁରୋଧ-ବଡି ଆକାର ସୀମା ଏବଂ ଅନୁରୋଧ ସମୟ-ଖର୍ଚ୍ଚ ଲଗ୍।

ମିଡଲୱେୟାର କେବଳ ଅନୁରୋଧ ହେଡର, ସଂଯୋଗ ପାର୍ଶ୍ୱ ଏବଂ ଅନୁରୋଧ ଗୁଣଧର୍ମ ପଢ଼େ; RPC ଫ୍ରେମ୍‌ବିଭାଜନ, ଡିଭାଇସ୍ Cookie ଏବଂ ଯାଞ୍ଚକୋଡ୍ ଚିହ୍ନେ ନାହିଁ, ତେଣୁ ସାଧାରଣ ସର୍ଭର୍ ଆପ୍ଲିକେସନ୍ ଓ RPC କର୍ଣ୍ଣେଲ୍ ଏକା ସ୍ତର-ସେଟ୍ ସେୟାର୍ କରିପାରିବେ।

## ବୈଶିଷ୍ଟ୍ୟ

- `RealIp` କ୍ରମେ `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For` ର ଶେଷ ମୂଲ୍ୟରୁ କ୍ଲାଏଣ୍ଟ ଠିକଣା ବିଶ୍ଳେଷଣ କରେ, `ip:port` ଓ `[ipv6]:port` ସମର୍ଥିତ। ସ୍ପଷ୍ଟ ଭାବେ ବିଶ୍ୱସନୀୟତା ସକ୍ରିୟ କରାଯାଇଥିଲେ ହିଁ ପ୍ରକ୍ସି ହେଡର ପଢ଼ାଯାଏ; ଏକକ-ମୂଲ୍ୟ ହେଡର ଠିକ୍ ଥରେ ଦେଖାଯିବାକୁ ପଡ଼ିବ ଏବଂ ସମ୍ପୂର୍ଣ୍ଣ ମୂଲ୍ୟ ଭାବେ ବିଶ୍ଳେଷଣ ହେବାକୁ ପଡ଼ିବ—ପୁନରାବୃତ୍ତି କିମ୍ବା ଅଳ୍ପବିରାମ ଥିଲେ ପ୍ରତ୍ୟାଖ୍ୟାନ ହେବ। ଉପରୋକ୍ତ କ୍ରମରେ ପ୍ରଥମେ ଉପଲବ୍ଧ ହେଉଥିବା ହେଡରଟି ଏକକ ଭାବେ ବିଶ୍ଳେଷଣ କରେ; କୌଣସି ପ୍ରାର୍ଥୀ ହେଡର ନଥିଲେ କିମ୍ବା ସେହି ହେଡର ବିଶ୍ଳେଷଣଯୋଗ୍ୟ ନଥିଲେ ସଂଯୋଗ ପାର୍ଶ୍ୱକୁ ଫେରାଯାଏ। ହେଡରକୁ ପୃଥକ ଭାବେ ବିଶ୍ଳେଷଣ କରିବାକୁ ହେଲେ `RealIp::parse_head` କଲ୍ କରନ୍ତୁ।
- `set_real_ip` ବିଶ୍ଳେଷିତ `IpAddr` କୁ ଅନୁରୋଧ ଗୁଣଧର୍ମରେ ଲେଖେ; `real_ip_of` / `real_ip_of_attr` ଏହାକୁ ପଢ଼େ ଏବଂ ଡିଫଲ୍ଟରେ ପାର୍ଶ୍ୱକୁ ଫେରାଏ। `Ip` ଠିକଣାକୁ ଅନୁରୋଧ ମୂଲ୍ୟ ଭାବେ ପ୍ୟାକ୍‌ଏଜ୍ କରେ।
- `Cors` `Access-Control-Request-Method` ଥିବା ପ୍ରି-ଫ୍ଲାଇଟ୍ `OPTIONS` କୁ `204` ସହ ଉତ୍ତର ଦେଇ ଅନୁମୋଦିତ ପଦ୍ଧତି ଓ ଅନୁରୋଧ ହେଡର ଘୋଷଣା କରେ; ସାଧାରଣ `OPTIONS` ସ୍ୱାଭାବିକ ଭାବେ ରାଉଟିଂକୁ ଯାଏ। `Cors::new` ଡିଫଲ୍ଟରେ ଯେକୌଣସି ଉତ୍ସକୁ ଅନୁମତି ଦେଏ ଏବଂ କ୍ରେଡେନ୍ସିଆଲ୍ ସହ ପଠାଏ ନାହିଁ; ତେଣୁ ପ୍ରତିକ୍ରିୟାରେ `*` ଥାଏ ଏବଂ କ୍ରେଡେନ୍ସିଆଲ୍ ଫିଲ୍ଡ ନାହିଁ। `with_credential(true)` ଦ୍ୱାରା କ୍ରେଡେନ୍ସିଆଲ୍ ସ୍ପଷ୍ଟ ଭାବେ ସକ୍ରିୟ କରାଯାଏ; ଏହା ପରେ ୱାଇଲ୍ଡକାର୍ଡ ନୀତି `*` ପରିବର୍ତ୍ତେ ଅନୁରୋଧ ଉତ୍ସକୁ ପ୍ରତିଫଳିତ କରେ। ଅନୁରୋଧ ଉତ୍ସ ଉପରେ ନିର୍ଭରଶୀଳ ନୀତି, ଅନୁରୋଧରେ ଉତ୍ସ ନଥିଲେ ମଧ୍ୟ ସବୁବେଳେ `Vary: Origin` ପଠାଏ। ପୁନରାବୃତ୍ତ `Origin` ପ୍ରତ୍ୟାଖ୍ୟାନ ହୁଏ: କିନ୍ତୁ ନହୋଇ ପ୍ରି-ଫ୍ଲାଇଟ୍‌ରେ ଅଂଶ ନେବ ନାହିଁ, କିମ୍ବା ପ୍ରତିଫଳିତ ହେବ ନାହିଁ। `CorsOrigin` ଯେକୌଣସି ଉତ୍ସ, ଉତ୍ସ-ପ୍ରତିଫଳନ ଓ ସ୍ଥିର ତାଲିକା ସମର୍ଥନ କରେ। ଡିଫଲ୍ଟ ଅନୁରୋଧ ହେଡରରେ କେବଳ `content-type` ଅନୁମୋଦିତ; ଅନ୍ୟ ହେଡରଗୁଡ଼ିକୁ `allow_header` ମାଧ୍ୟମରେ ସ୍ପଷ୍ଟ ଭାବେ ଯୋଡ଼ାଯାଏ।
- `BodyLimit` ଘୋଷିତ ଦୈର୍ଘ୍ୟ କିମ୍ବା ଗ୍ରହଣ ହୋଇଥିବା ଅନୁରୋଧ-ବଡି ସୀମା ଅତିକ୍ରମ କଲେ `413` ସହ ଅନୁରୋଧକୁ ପ୍ରତ୍ୟାଖ୍ୟାନ କରେ।
- `TraceLog` `log` ମାଧ୍ୟମରେ `hio_srv_mw::trace` ଲକ୍ଷ୍ୟରେ ପଦ୍ଧତି, ପଥ, ସ୍ଥିତି, ପାର୍ଶ୍ୱ ଏବଂ ସମୟ-ଖର୍ଚ୍ଚ ରେକର୍ଡ କରେ। ଲକ୍ଷ୍ୟରେ `Info` ସକ୍ରିୟ ନଥିଲେ କୌଣସି ମାପନ କରାଯାଏ ନାହିଁ।

## ବ୍ୟବହାର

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
      // କ୍ରେଡେନ୍ସିଆଲ୍‌ଯୁକ୍ତ ଉତ୍ସ ଏବଂ ଯାଞ୍ଚକୋଡ୍ ହେଡରକୁ ସ୍ପଷ୍ଟ ଭାବେ ଅନୁମତି ଦେବାକୁ ପଡ଼ିବ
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

ଏହି ସ୍ତରଗୁଡ଼ିକୁ ସିଧାସଳଖ `hio_srv` ର ରାଉଟର୍‌ରେ ମଧ୍ୟ ଲଗାଯାଇପାରେ।

`Ip` ଏକ୍ସଟ୍ରାକ୍ଟର୍ ମାଧ୍ୟମରେ RPC କର୍ଣ୍ଣେଲ୍‌ରେ ସଂଯୋଗ କରେ:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ଇଣ୍ଟରଫେସ୍

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` କାର୍ଯ୍ୟାନ୍ୱୟନ କରେ।
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: ଟାଇପ୍-ନିର୍ଦ୍ଦିଷ୍ଟ ଲେଖନ ଓ ପଠନ ଫଙ୍କସନ୍; ଗୁଣଧର୍ମ କୀ ଆଭ୍ୟନ୍ତରୀଣ ସ୍ଥିରାଙ୍କ ଏବଂ କେବଳ `IpAddr` ସଂରକ୍ଷଣ କରିପାରେ।
- `Ip`: `get` ଏବଂ ସାର୍ବଜନୀନ ଠିକଣା ଫିଲ୍ଡ; `hio_api_core::Extract` କାର୍ଯ୍ୟାନ୍ୱୟନ କରେ, ବ୍ୟବସାୟିକ ଫଙ୍କସନ୍ `Ext<Ip>` ମାଧ୍ୟମରେ ଏହାକୁ ଗ୍ରହଣ କରେ।
- `Cors` ଏବଂ `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`।
- `BodyLimit`: `new`।
- `TraceLog`: `new`।
