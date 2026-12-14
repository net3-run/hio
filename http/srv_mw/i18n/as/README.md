[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ইংৰাজী](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![সৰলীকৃত চীনা](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv)-ৰ সাধাৰণ HTTP মিডলৱেয়াৰ: বিশ্বাসযোগ্য ক্লায়েণ্ট IP, CORS, অনুৰোধ-দেহৰ আকাৰ সীমা আৰু অনুৰোধ-সময় লগ।

মিডলৱেয়াৰে কেৱল অনুৰোধ-হেডাৰ, সংযোগৰ বিপৰীত প্ৰান্ত আৰু অনুৰোধৰ বৈশিষ্ট্য পঢ়ে; ই RPC ফ্ৰেম-বিভাজন, ডিভাইচ Cookie আৰু প্ৰমাণীকৰণ কোড চিনাক্ত নকৰে, সেয়েহে সাধাৰণ ছাৰ্ভাৰ এপ্লিকেচন আৰু RPC কাৰ্নেলে একেই স্তৰ-সেট ব্যৱহাৰ কৰিব পাৰে।

## বৈশিষ্ট্যসমূহ

- `RealIp`-এ ক্ৰমে `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For`-ৰ শেষ প্ৰতিদানৰ পৰা ক্লায়েণ্টৰ ঠিকনা বিশ্লেষণ কৰে, `ip:port` আৰু `[ipv6]:port` সমৰ্থিত। স্পষ্টভাৱে বিশ্বাসযোগ্যতা সক্ৰিয় কৰিলেহে প্ৰক্সি হেডাৰ পঢ়া হয়; একক-মান হেডাৰ ঠিক এবাৰহে উপস্থিত হ'ব লাগিব আৰু সম্পূৰ্ণ মান হিচাপে বিশ্লেষণ হ'ব লাগিব—পুনৰাবৃত্তি বা কোমা থাকিলে প্ৰত্যাখ্যান কৰা হয়। ওপৰৰ ক্ৰমত প্ৰথম উপস্থিত হেডাৰটোৱেই এককভাৱে বিশ্লেষণ কৰে; কোনো প্ৰাৰ্থী হেডাৰ নাথাকিলে বা সেয়া বিশ্লেষণযোগ্য নহ'লে সংযোগৰ বিপৰীত প্ৰান্তলৈ ঘূৰি যায়। হেডাৰ পৃথকভাৱে বিশ্লেষণ কৰিবলৈ `RealIp::parse_head` কল কৰক।
- `set_real_ip`-এ বিশ্লেষণ কৰা `IpAddr` অনুৰোধ-বৈশিষ্ট্যত লিখে; `real_ip_of` / `real_ip_of_attr`-এ সেয়া পঢ়ি বিপৰীত প্ৰান্তলৈ ঘূৰি যায়। `Ip`-এ ঠিকনাটো অনুৰোধ-মান হিচাপে প্যাকেজ কৰে।
- `Cors`-এ `Access-Control-Request-Method` থকা প্ৰিফ্লাইট `OPTIONS`-ক `204` সাৰ্থক্যৰে উত্তৰ দি অনুমোদিত পদ্ধতি আৰু অনুৰোধ-হেডাৰ প্ৰকাশ কৰে; সাধাৰণ `OPTIONS` স্বাভাৱিকভাৱে ৰুটিংলৈ যায়। `Cors::new`-এ ডিফল্টত যিকোনো উৎস অনুমোদন কৰে আৰু ক্ৰেডেনচিয়েল অন্তৰ্ভুক্ত নকৰে; ফলস্বৰূপে সাৰ্থক্যত `*` থাকে আৰু ক্ৰেডেনচিয়েল-ক্ষেত্ৰ নাথাকে। ক্ৰেডেনচিয়েল `with_credential(true)`-ৰ দ্বাৰা স্পষ্টভাৱে সক্ৰিয় কৰিব লাগে; তাৰ পিছত ৱাইল্ডকাৰ্ড নীতিয়ে `*`-ৰ সলনি অনুৰোধৰ উৎস প্ৰতিফলিত কৰে। অনুৰোধ-উৎসৰ ওপৰত নিৰ্ভৰশীল নীতিয়ে অনুৰোধত উৎস নাথাকিলেও সদায় `Vary: Origin` পঠিয়ায়। পুনৰাবৃত্তি `Origin` প্ৰত্যাখ্যান কৰা হয়: সেয়া প্ৰিফ্লাইটত অংশ নলয় আৰু প্ৰতিফলিতো নহয়। `CorsOrigin`-এ যিকোনো উৎস, উৎস-প্ৰতিফলন আৰু নিৰ্দিষ্ট তালিকা সমৰ্থন কৰে। ডিফল্ট অনুৰোধ-হেডাৰত কেৱল `content-type` অনুমোদিত; আন হেডাৰ `allow_header`-ৰ জৰিয়তে স্পষ্টভাৱে যোগ কৰিব লাগে।
- `BodyLimit`-এ ঘোষণা কৰা দৈৰ্ঘ্য বা ইতিমধ্যে গ্ৰহণ কৰা অনুৰোধ-দেহ সীমা অতিক্ৰম কৰিলে `413`-ৰে প্ৰত্যাখ্যান কৰে।
- `TraceLog`-এ `log`-ৰ জৰিয়তে `hio_srv_mw::trace` লক্ষ্যত পদ্ধতি, পথ, অৱস্থা, বিপৰীত প্ৰান্ত আৰু সময় লগ কৰে। লক্ষ্যত `Info` সক্ৰিয় নাথাকিলে একো পৰিমাপ নকৰা হয়।

## ব্যৱহাৰ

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
      // ক্ৰেডেনচিয়েলযুক্ত উৎস আৰু প্ৰমাণীকৰণ-কোড হেডাৰ স্পষ্টভাৱে অনুমোদন কৰিব লাগিব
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

এই স্তৰসমূহ প্ৰত্যক্ষেই `hio_srv`-ৰ ৰাউটাৰতো সংযুক্ত কৰিব পাৰি।

`Ip`-এ এক্সট্ৰেক্টাৰৰ জৰিয়তে RPC কাৰ্নেলত সংযোগ স্থাপন কৰে:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ইণ্টাৰফেচ

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` বাস্তৱায়ন কৰে।
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: টাইপযুক্ত লেখা আৰু পঢ়াৰ ফাংচন; বৈশিষ্ট্য-কী আভ্যন্তৰীণ ধ্ৰুৱক, আৰু কেৱল `IpAddr`-হে সঞ্চয় কৰিব পাৰি।
- `Ip`: `get` আৰু প্ৰকাশিত ঠিকনা-ক্ষেত্ৰ; `hio_api_core::Extract` বাস্তৱায়ন কৰে, আৰু ব্যৱসায়িক ফাংচনে `Ext<Ip>`-ৰ জৰিয়তে ইয়াক গ্ৰহণ কৰে।
- `Cors` আৰু `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`।
- `BodyLimit`: `new`।
- `TraceLog`: `new`।
