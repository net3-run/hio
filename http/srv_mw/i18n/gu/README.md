[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![સરળ ચીની](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) નું સામાન્ય HTTP મિડલવેર: વિશ્વસનીય ક્લાયન્ટ IP, CORS, અરજી-શરીર કદ મર્યાદા અને અરજી-સમય નોંધ.

મિડલવેર માત્ર અરજી-હેડર, કનેક્શનનો સામેનો અંત અને અરજી-ગુણધર્મો વાંચે છે; તે RPC ફ્રેમિંગ, ડિવાઇસ Cookie અને ચેકકોડને ઓળખતું નથી, તેથી સામાન્ય સર્વર એપ્લિકેશન અને RPC કર્નેલ એક જ સ્તરસમૂહ શેર કરી શકે છે.

## વિશેષતાઓ

- `RealIp` ક્રમવાર `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For` ના અંતિમ ઘટકમાંથી ક્લાયન્ટ એડ્રેસ પાર્સ કરે છે, `ip:port` અને `[ipv6]:port` ની ટેક છે. ફક્ત વિશ્વાસ સ્પષ્ટપણે ચાલુ કરવામાં આવે ત્યારે જ પ્રોક્સી હેડ વાંચવામાં આવે છે; એકલ-મૂલ્ય હેડ બરાબર એક વાર જ હોવું જોઈએ અને સમગ્ય મૂલ્ય પાર્સ થવું જોઈએ, પુનરાવર્તન અથવા કોમા ધરાવતું હોય તો ગેરમાફ કરવામાં આવે. ઉપરના ક્રમ પ્રમાણે પ્રથમ અસ્તિત્વ ધરાવતું હેડ એકાદ્દાર પાર્સિંગ કરે છે; કોઈ ઉમેદવાર હેડ ન હોય અથવા તે પાર્સ ન થાય તો કનેક્શનના સામેના છેડે પરત જાય. અલગ હેડ પાર્સ કરવાની જરૂર હોય ત્યારે `RealIp::parse_head` કૉલ કરો.
- `set_real_ip` પાર્સ થયેલ `IpAddr` ને રિક્વેસ્ટ ગુણાંકમાં લખે છે, `real_ip_of` / `real_ip_of_attr` તે વાંચે છે અને સામેના છેડે ડૉરબેક કરે છે. `Ip` એડ્રેસને રિક્વેસ્ટ મૂલ્ય તરીકે વ્‍rap કરે છે.
- `Cors` `Access-Control-Request-Method` ધરાવતી પ્રિ-ફ્લેશ `OPTIONS` ને `204` પ્રતિસાદનથી જવાબ આપે છે અને પરવાનગી મંજૂર મેથોડ અને રિક્વેસ્ટ હેડ જાહેર કરે છે, સામાન્ય `OPTIONS` નિયમિત રૂપે રાઉટિંગમાં પ્રવેશે છે; `Cors::new` ડિફોલ્ટમાં કોઈ પણ સ્રોત માની લે છે અને ક્રેડેન્શિયલ્સ વિના, તેથી પ્રતિસાદનમાં `*` હોય છે અને ક્રેડેન્શિયલ્સ ફીલ્ડ નથી, ક્રેડેન્શિયલ્સ `with_credential(true)` દ્વારા સ્પષ્ટપણે ચાલુ કરવામાં આવે છે, ત્યારપછી વાઈલ્ડકાર્ત પોલિસી રિક્વેસ્ટ સ્રોતનો ઈકો કરે છે `*` ને બદલે. રિક્વેસ્ટ સ્રોત પર આધારિત પોલિસી સ્રોત ન હોવા છતાં પણ હંમેશા `Vary: Origin` મોકલે છે. પુનરાવર્તિત `Origin` ગેરમાફ કરવામાં આવે છે: તે પ્રિ-ફ્લેશેમાં ભાગ લેતું નથી, નોં ઈકો નથી. `CorsOrigin` કોઈ પણ સ્રોત, સ્રોત ઈકો અને નિર્ધિષ્ટ યાદી ટેક કરે છે. ડિફોલ્ટ રિક્વેસ્ટ હેડ માત્ર `content-type` માની લે છે, અન્ય હેડ `allow_header` દ્વારા સ્પષ્ટપણે ઉમેરવામાં આવે છે.
- `BodyLimit` દર્શાવેલ લંબાઈ અથવા પ્રાપ્ત રિક્વેસ્ટ બોડી મર્યાદા આડું કારણે `413` દ્વારા ગેરમાફ કરે છે.
- `TraceLog` `log` દ્વારા `hio_srv_mw::trace` ટાર્ગેટ પર મેથોડ, પાથ, સ્ટેટસ, સામેનો છેડો અને સમય નોંધે છે. ટાર્ગેટમાં `Info` ચાલુ ન હોય તો કંઈપણ માપવામાં આવતું નથી.

## વપરાશ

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
      // ક્રેડેન્શિયલ્સ સાથેનો સ્રોત અને કેપ્ટચા હેડ સ્પષ્ટપણે પરવાનગી જોઈએ છે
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

આ લેય્સ સીધાં `hio_srv` ના રોઅ્ટર પર પણ લગાવી શકાય છે.

`Ip` એક્સ્ટ્રેક્ટર દ્વારા RPC કોરમાં જોડાય છે:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ઇન્ટરફેસ

- `RealIp`:`new`, `trusted`, `with_trusted`, `parse_head`, `Layer` ઇમ્પ્લિમેન્ટ કરે છે.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: ટાઇપેડ લેખન અને વાંચન ફંક્શન; ગુણાંક કી આંતરિક કોન્સ્ટન્ટ છે, ફક્ત `IpAddr` સંગ્રહિત કરી શકાય.
- `Ip`:`get`, અને સાર્વજનિક એડ્રેસ ફીલ્ડ; `hio_api_core::Extract` ઇમ્પ્લિમેન્ટ કરે છે, બિઝનેસ ફંક્શન `Ext<Ip>` દ્વારા પ્રાપ્ત કરે છે.
- `Cors` અને `CorsOrigin`:`new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`:`new`.
- `TraceLog`:`new`.
