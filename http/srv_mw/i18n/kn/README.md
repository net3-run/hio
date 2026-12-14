[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![ಚೀನೀ ಸರಳೀಕೃತ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) ನ ಸಾಮಾನ್ಯ HTTP ಮಧ್ಯವರ್ತಿ: ವಿಶ್ವಾಸಾರ್ಹ ಕ್ಲೈಂಟ್ IP, CORS, ಅನುರೋಧದ ದೇಹದ ಗಾತ್ರದ ಮಿತಿ ಮತ್ತು ಅನುರೋಧದ ಅವಧಿಯ ಲಾಗ್.

ಮಧ್ಯವರ್ತಿಯು ಅನುರೋಧದ ಹೆಡರ್‌ಗಳನ್ನು, ಸಂಪರ್ಕದ ಎದುರಿನ ತುದಿಯನ್ನೂ ಮತ್ತು ಅನುರೋಧದ ಗುಣಲಕ್ಷಣಗಳನ್ನೂ ಮಾತ್ರ ಓದುತ್ತದೆ; ಅದು RPC ಫ್ರೇಮ್‌ಗಳು, ಡಿವೈಸ್ ಕುಕೀಗಳು ಮತ್ತು ಪರಿಶೀಲನಾ ಕೋಡ್‌ಗಳನ್ನು ಗುರುತಿಸುವುದಿಲ್ಲ. ಆದ್ದರಿಂದ ಸಾಮಾನ್ಯ ಸರ್ವರ್ ಅಪ್ಲಿಕೇಶನ್‌ಗಳು ಮತ್ತು RPC ಕರ್ನೆಲ್‌ಗಳು ಒಂದೇ ಪದರಗಳ ಸಮೂಹವನ್ನು ಹಂಚಿಕೊಳ್ಳಬಹುದು.

## ವೈಶಿಷ್ಟ್ಯಗಳು

- `RealIp` ಅನುಕ್ರಮವಾಗಿ `CF-Connecting-IP`, `X-Real-IP` ಮತ್ತು `X-Forwarded-For` ನ ಕೊನೆಯ ಮೌಲ್ಯದಿಂದ ಕ್ಲೈಂಟ್ ವಿಳಾಸವನ್ನು ವಿಶ್ಲೇಷಿಸುತ್ತದೆ; `ip:port` ಮತ್ತು `[ipv6]:port` ಅನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ. ಸ್ಪಷ್ಟವಾಗಿ ವಿಶ್ವಾಸಾರ್ಹವೆಂದು ಸಕ್ರಿಯಗೊಳಿಸಿದಾಗ ಮಾತ್ರ ಪ್ರಾಕ್ಸಿ ಹೆಡರ್‌ಗಳನ್ನು ಓದುತ್ತದೆ; ಏಕಮೌಲ್ಯದ ಹೆಡರ್ ನಿಖರವಾಗಿ ಒಮ್ಮೆ ಮಾತ್ರ ಕಾಣಿಸಿಕೊಳ್ಳಬೇಕು ಮತ್ತು ಸಂಪೂರ್ಣ ಮೌಲ್ಯವಾಗಿ ವಿಶ್ಲೇಷಿಸಲ್ಪಡಬೇಕು; ಪುನರಾವರ್ತನೆ ಅಥವಾ ಅಲ್ಲಿ ಕಾಮಾ ಇದ್ದರೆ ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ. ಮೇಲಿನ ಕ್ರಮದಲ್ಲಿ ಮೊದಲು ಇರುವ ಹೆಡರ್ ಮಾತ್ರ ವಿಶ್ಲೇಷಣೆಗೆ ಬಳಸಲ್ಪಡುತ್ತದೆ; ಯಾವುದೇ ಅಭ್ಯರ್ಥಿ ಹೆಡರ್ ಇಲ್ಲದಿದ್ದರೆ ಅಥವಾ ಅದನ್ನು ವಿಶ್ಲೇಷಿಸಲು ಸಾಧ್ಯವಾಗದಿದ್ದರೆ, ಸಂಪರ್ಕದ ಎದುರಿನ ತುದಿಗೆ ಹಿಂದಿರುಗುತ್ತದೆ. ಹೆಡರ್ ಅನ್ನು ಪ್ರತ್ಯೇಕವಾಗಿ ವಿಶ್ಲೇಷಿಸಬೇಕಾದಾಗ `RealIp::parse_head` ಅನ್ನು ಕರೆಯಿರಿ.
- `set_real_ip` ವಿಶ್ಲೇಷಿಸಲಾದ `IpAddr` ಅನ್ನು ಅನುರೋಧದ ಗುಣಲಕ್ಷಣಕ್ಕೆ ಬರೆಯುತ್ತದೆ; `real_ip_of` / `real_ip_of_attr` ಅದನ್ನು ಓದಿ, ಎದುರಿನ ತುದಿಗೆ ಹಿಂದಿರುಗುತ್ತದೆ. `Ip` ವಿಳಾಸವನ್ನು ಅನುರೋಧದ ಮೌಲ್ಯವಾಗಿ ಸುತ್ತುತ್ತದೆ.
- `Cors` ನಿರೀಕ್ಷಿತ `OPTIONS` ಅನುರೋಧಗಳಲ್ಲಿ `Access-Control-Request-Method` ಇದ್ದಾಗ `204` ಪ್ರತಿಕ್ರಿಯೆಯನ್ನು ನೀಡಿ ಅನುಮತಿಸಲಾದ ವಿಧಾನಗಳು ಹಾಗೂ ಅನುರೋಧದ ಹೆಡರ್‌ಗಳನ್ನು ಪ್ರಕಟಿಸುತ್ತದೆ; ಸಾಮಾನ್ಯ `OPTIONS` ಅನುರೋಧಗಳು ಸಾಮಾನ್ಯವಾಗಿ ರೂಟಿಂಗ್‌ಗೆ ಸಾಗುತ್ತವೆ. `Cors::new` ಡೀಫಾಲ್ಟ್‌ನಲ್ಲಿ ಯಾವುದೇ ಮೂಲವನ್ನು ಅನುಮತಿಸುತ್ತದೆ ಮತ್ತು ಪ್ರಮಾಣೀಕರಣ ಮಾಹಿತಿಯನ್ನು ಒಳಗೊಂಡಿರುವುದಿಲ್ಲ; ಆದ್ದರಿಂದ ಪ್ರತಿಕ್ರಿಯೆಯು `*` ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ ಮತ್ತು ಪ್ರಮಾಣೀಕರಣ ಕ್ಷೇತ್ರಗಳಿರುವುದಿಲ್ಲ. `with_credential(true)` ಮೂಲಕ ಪ್ರಮಾಣೀಕರಣವನ್ನು ಸ್ಪಷ್ಟವಾಗಿ ಸಕ್ರಿಯಗೊಳಿಸಿದರೆ, ಆ ನಂತರ ವೈಲ್ಡ್‌ಕಾರ್ಡ್ ನೀತಿಯು `*` ಬದಲಿಗೆ ಅನುರೋಧದ ಮೂಲವನ್ನು ಪ್ರತಿಫಲಿಸುತ್ತದೆ. ಅನುರೋಧದ ಮೂಲವನ್ನು ಅವಲಂಬಿಸುವ ನೀತಿಗಳು, ಅನುರೋಧದಲ್ಲಿ ಮೂಲ ಇಲ್ಲದಿದ್ದರೂ, ಯಾವಾಗಲೂ `Vary: Origin` ಅನ್ನು ಕಳುಹಿಸುತ್ತವೆ. ಪುನರಾವರ್ತಿತ `Origin` ಅನ್ನು ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ: ಅದು ನಿರೀಕ್ಷಿತ ಪರಿಶೀಲನೆಯಲ್ಲಿ ಭಾಗವಹಿಸುವುದಿಲ್ಲ ಮತ್ತು ಪ್ರತಿಫಲಿಸಲೂ ಆಗುವುದಿಲ್ಲ. `CorsOrigin` ಯಾವುದೇ ಮೂಲ, ಮೂಲವನ್ನು ಪ್ರತಿಫಲಿಸುವಿಕೆ ಮತ್ತು ನಿರ್ದಿಷ್ಟ ಪಟ್ಟಿಗಳನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ. ಡೀಫಾಲ್ಟ್ ಅನುರೋಧದ ಹೆಡರ್‌ಗಳಲ್ಲಿ `content-type` ಮಾತ್ರ ಅನುಮತಿಸಲಾಗುತ್ತದೆ; ಇತರ ಹೆಡರ್‌ಗಳನ್ನು `allow_header` ಮೂಲಕ ಸ್ಪಷ್ಟವಾಗಿ ಸೇರಿಸಬೇಕು.
- `BodyLimit` ನಿರ್ದಿಷ್ಟ ಪ್ರಮಾಣವು ಅಥವಾ ಈಗಾಗಲೇ ಸ್ವೀಕರಿಸಲಾದ ಅನುರೋಧದ ದೇಹವು ಮಿತಿಯನ್ನು ದಾಟಿದಾಗ `413` ಪ್ರತಿಕ್ರಿಯೆಯೊಂದಿಗೆ ನಿರಾಕರಿಸುತ್ತದೆ.
- `TraceLog` ಅನುರೋಧದ ವಿಧಾನ, ಪಥ, ಸ್ಥಿತಿ, ಎದುರಿನ ತುದಿ ಮತ್ತು ಅವಧಿಯನ್ನು `log` ಮೂಲಕ `hio_srv_mw::trace` ಗುರಿಯಲ್ಲಿ ದಾಖಲಿಸುತ್ತದೆ. ಗುರಿಯು `Info` ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸದಿದ್ದರೆ ಯಾವುದನ್ನೂ ಅಳೆಯುವುದಿಲ್ಲ.

## ಬಳಕೆ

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
      // ಪ್ರಮಾಣೀಕರಣ ಮಾಹಿತಿಯಿರುವ ಮೂಲಗಳು ಮತ್ತು ಪರಿಶೀಲನಾ ಕೋಡ್ ಹೆಡರ್‌ಗಳನ್ನು ಸ್ಪಷ್ಟವಾಗಿ ಅನುಮತಿಸಬೇಕು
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

ಈ ಪದರಗಳನ್ನು ನೇರವಾಗಿ `hio_srv` ರೂಟರ್‌ಗೆ ಸಂಯೋಜಿಸಬಹುದು.

`Ip` ಎಕ್ಸ್‌ಟ್ರ್ಯಾಕ್ಟರ್ ಮೂಲಕ RPC ಕರ್ನೆಲ್‌ಗೆ ಸಂಯೋಜಿಸಲ್ಪಡುತ್ತದೆ:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ಇಂಟರ್‌ಫೇಸ್‌ಗಳು

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` ಅನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸುತ್ತದೆ.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: ಪ್ರಕಾರೀಕೃತ ಬರವಣಿಗೆ ಮತ್ತು ಓದುವ ಕಾರ್ಯಗಳು; ಗುಣಲಕ್ಷಣದ ಕೀಲಿಗಳು ಆಂತರಿಕ ಸ್ಥಿರಾಂಕಗಳಾಗಿದ್ದು, `IpAddr` ಅನ್ನು ಮಾತ್ರ ಸಂಗ್ರಹಿಸಬಹುದು.
- `Ip`: `get` ಮತ್ತು ಸಾರ್ವಜನಿಕ ವಿಳಾಸ ಕ್ಷೇತ್ರಗಳು; `hio_api_core::Extract` ಅನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸುತ್ತದೆ, ವ್ಯವಹಾರ ಕಾರ್ಯಗಳು `Ext<Ip>` ಮೂಲಕ ಸ್ವೀಕರಿಸುತ್ತವೆ.
- `Cors` ಮತ್ತು `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
