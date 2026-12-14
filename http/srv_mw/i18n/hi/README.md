[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![सरल चीनी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) का सामान्य HTTP मिडलवेयर: विश्वसनीय क्लाइंट IP, CORS, अनुरोध-निकाय आकार सीमा और अनुरोध अवधि लॉगिंग।

मिडलवेयर केवल अनुरोध हेडर, कनेक्शन पीयर और अनुरोध गुणों को पढ़ता है; यह RPC फ्रेमिंग, डिवाइस कुकीज़ और सत्यापन कोड को नहीं पहचानता, इसलिए सामान्य सर्वर एप्लिकेशन और RPC कर्नेल एक ही लेयर सेट साझा कर सकते हैं।

## विशेषताएँ

- `RealIp` क्रमशः `CF-Connecting-IP`, `X-Real-IP` और `X-Forwarded-For` के अंतिम मान से क्लाइंट पता पार्स करता है; यह `ip:port` और `[ipv6]:port` का समर्थन करता है। प्रॉक्सी हेडर केवल तभी पढ़े जाते हैं जब विश्वसनीयता स्पष्ट रूप से सक्षम हो; एकल-मान हेडर को ठीक एक बार मौजूद होना चाहिए और पूरे मान के रूप में पार्स किया जाना चाहिए, दोहराव या अल्पविराम होने पर इसे अस्वीकार कर दिया जाता है। उपरोक्त क्रम में पहला मौजूद हेडर पूर्ण रूप से पार्स किया जाता है; यदि कोई उम्मीदवार हेडर नहीं है या उसे पार्स नहीं किया जा सकता, तो यह कनेक्शन पीयर पर वापस चला जाता है। जब हेडर को अलग से पार्स करने की आवश्यकता हो, तो `RealIp::parse_head` को कॉल करें।
- `set_real_ip` पार्स किए गए `IpAddr` को अनुरोध गुणों में लिखता है; `real_ip_of` / `real_ip_of_attr` इसे पढ़ते हैं और कनेक्शन पीयर पर वापस चले जाते हैं। `Ip` पते को अनुरोध मान के रूप में लपेटता है।
- `Cors` `Access-Control-Request-Method` वाले प्रीफ़ाइट `OPTIONS` को `204` प्रतिक्रिया के साथ उत्तर देता है और अनुमत विधियों तथा अनुरोध हेडरों की घोषणा करता है; सामान्य `OPTIONS` सामान्य रूप से रूटिंग में प्रवेश करते हैं। `Cors::new` डिफ़ॉल्ट रूप से किसी भी स्रोत की अनुमति देता है और क्रेडेंशियल शामिल नहीं करता, इसलिए प्रतिक्रिया में `*` होता है और कोई क्रेडेंशियल फ़ील्ड नहीं होती। क्रेडेंशियल को `with_credential(true)` द्वारा स्पष्ट रूप से सक्षम किया जाता है; इसके बाद वाइल्डकार्ड नीति `*` के बजाय अनुरोध स्रोत को प्रतिध्वनित करेगी। अनुरोध स्रोत पर निर्भर नीतियाँ, भले ही अनुरोध में स्रोत न हो, हमेशा `Vary: Origin` भेजती हैं। दोहराए गए `Origin` को अस्वीकार कर दिया जाता है: वे न तो प्रीफ़ाइट में भाग लेते हैं और न ही प्रतिध्वनित होते हैं। `CorsOrigin` किसी भी स्रोत, स्रोत प्रतिध्वनि और निश्चित सूची का समर्थन करता है। डिफ़ॉल्ट रूप से अनुरोध हेडरों में केवल `content-type` की अनुमति होती है; अन्य हेडरों को `allow_header` के माध्यम से स्पष्ट रूप से जोड़ा जाता है।
- `BodyLimit` घोषित लंबाई या प्राप्त अनुरोध-निकाय के सीमा से अधिक होने पर `413` के साथ अस्वीकार कर देता है।
- `TraceLog` `log` के माध्यम से `hio_srv_mw::trace` लक्ष्य पर विधि, पथ, स्थिति, पीयर और अवधि को लॉग करता है। यदि लक्ष्य पर `Info` सक्षम नहीं है, तो कुछ भी मापा नहीं जाता है।

## उपयोग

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
      // क्रेडेंशियल वाले स्रोतों और सत्यापन कोड हेडरों को स्पष्ट रूप से अनुमति देने की आवश्यकता है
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

इन लेयर्स को सीधे `hio_srv` के रूटर पर भी जोड़ा जा सकता है।

`Ip` एक्सट्रैक्टर के माध्यम से RPC कर्नेल से जुड़ता है:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## इंटरफ़ेस

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, और `Layer` को लागू करता है।
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: टाइप-सेफ़ लिखने और पढ़ने वाले फ़ंक्शन; गुण कुंजी एक आंतरिक स्थिरांक है और केवल `IpAddr` संग्रहीत कर सकती है।
- `Ip`: `get` और सार्वजनिक पता फ़ील्ड; `hio_api_core::Extract` को लागू करता है, और व्यावसायिक फ़ंक्शन इसे `Ext<Ip>` के रूप में प्राप्त करते हैं।
- `Cors` और `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`।
- `BodyLimit`: `new`।
- `TraceLog`: `new`।
