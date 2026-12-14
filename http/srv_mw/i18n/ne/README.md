[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![अङ्ग्रेजी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![सरलीकृत चिनियाँ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) को सामान्य HTTP मिडलवेयर: विश्वसनीय क्लाइन्ट IP, CORS, अनुरोध-शरीरको आकार सीमा र अनुरोध अवधि लग।

मिडलवेयरले अनुरोध हेडर, कनेक्सनको परम्पार्क पक्ष र अनुरोधका गुणहरू मात्र पढ्छ; यसले RPC फ्रेमिङ, डिभाइस कुकी र प्रमाणीकरण कोड चिन्दैन। त्यसैले सामान्य सर्भर एप्लिकेसन र RPC कर्नेलले एउटै तह साझा गर्न सक्छन्।

## विशेषताहरू

- `RealIp` ले क्रमशः `CF-Connecting-IP`, `X-Real-IP` र `X-Forwarded-For` को अन्तिम मानबाट क्लाइन्ट ठेगाना विश्लेषण गर्छ, `ip:port` र `[ipv6]:port` समर्थन गर्छ। स्पष्ट रूपमा विश्वास सक्रिय गरेको अवस्थामा मात्र प्रक्सी हेडर पढिन्छ; एकल-मान हेडर ठ्याक्कै एकपटक देखिनुपर्छ र पूरा मानका रूपमा विश्लेषण हुनुपर्छ, दोहोरिएका वा अल्पविरामयुक्त हेडर अस्वीकार गरिन्छन्। माथिको क्रममा पहिलो उपलब्ध हेडरले विश्लेषणको एकल अधिकार पाउँछ; उम्मेदवार हेडर नभए वा त्यो विश्लेषण गर्न नसकिएमा कनेक्सनको परम्पार्क पक्षमा फर्किन्छ। हेडर छुट्टाएर विश्लेषण गर्नुपर्दा `RealIp::parse_head` कल गर्नुहोस्।
- `set_real_ip` ले विश्लेषण गरिएको `IpAddr` अनुरोधका गुणमा लेख्छ, `real_ip_of` / `real_ip_of_attr` ले पढ्छ र परम्पार्क पक्षमा फर्किन्छ। `Ip` ले ठेगानालाई अनुरोध-मानमा प्याकेज गर्छ।
- `Cors` ले `Access-Control-Request-Method` भएका प्रीफ्लाइट `OPTIONS` लाई `204` प्रतिक्रिया दिन्छ र अनुमति प्राप्त विधि तथा अनुरोध हेडरहरू सार्वजनिक गर्छ; सामान्य `OPTIONS` ले सामान्यतया राउटिङमा प्रवेश गर्छ। `Cors::new` ले डिफल्ट रूपमा जुनसुकै स्रोत अनुमति दिन्छ र क्रेडेन्सियल रहँदैन, त्यसैले प्रतिक्रियामा `*` रहन्छ र क्रेडेन्सियल क्षेत्र हुँदैन; क्रेडेन्सियल `with_credential(true)` द्वारा स्पष्ट रूपमा सक्रिय गरिन्छ, त्यसपछि वाइल्डकार्ड नीतिले `*` को सट्टा अनुरोध स्रोत प्रतिध्वनित गर्छ। अनुरोध स्रोतमा निर्भर नीतिले अनुरोधमा स्रोत नभए पनि सधैँ `Vary: Origin` पठाउँछ। दोहोरिएका `Origin` अस्वीकार गरिन्छन्: न त प्रीफ्लाइटमा सहभागी, न त प्रतिध्वनित। `CorsOrigin` ले जुनसुकै स्रोत, स्रोत-प्रतिध्वनि र निश्चित सूची समर्थन गर्छ। डिफल्ट अनुरोध हेडरमा `content-type` मात्र अनुमति छ; अन्य हेडर `allow_header` मार्फत स्पष्ट रूपमा थपिन्छ।
- `BodyLimit` ले घोषित लम्बाइ वा प्राप्त अनुरोध-शरीर सीमा नाघेमा `413` सहित अस्वीकार गर्छ।
- `TraceLog` ले `log` मार्फत `hio_srv_mw::trace` लक्ष्यमा विधि, पथ, अवस्था, परम्पार्क पक्ष र अवधि दर्ज गर्छ। लक्ष्यले `Info` सक्रिय नगरेमा कुनै पनि मापन गरिँदैन।

## प्रयोग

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
      // क्रेडेन्सियलयुक्त स्रोत र प्रमाणीकरण कोड हेडर स्पष्ट रूपमा अनुमति दिनुपर्छ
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

यी तहहरूलाई सिधै `hio_srv` को राउटरमा पनि जोड्न सकिन्छ।

`Ip` ले एक्सट्र्याक्टर मार्फत RPC कर्नेलसँग जोडिन्छ:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## इन्टरफेस

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` लागू गर्छ।
- `set_real_ip`、`real_ip_of`、`real_ip_of_attr`：टाइपेड लेखन र पढाइ फंक्सनहरू; गुणको कुञ्जी आन्तरिक स्थिरांक हो, जसमा केवल `IpAddr` मात्र भण्डारण गर्न सकिन्छ।
- `Ip`：`get`, तथा सार्वजनिक ठेगाना क्षेत्रहरू; `hio_api_core::Extract` कार्यान्वयन गर्छ, व्यावसायिक फंक्सनले `Ext<Ip>` मा ग्रहण गर्छन्।
- `Cors` र `CorsOrigin`：`new`、`with_origin`、`allow_method`、`allow_header`、`with_credential`、`with_max_age`।
- `BodyLimit`：`new`।
- `TraceLog`：`new`।
