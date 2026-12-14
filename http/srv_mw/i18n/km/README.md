[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![អង់គ្លេស](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![ភាសាចិនសាមញ្ញ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) ជាមីដឺលវែរ HTTP សម្រាប់ប្រើរួម៖ IP អតិថិជនដែលអាចទុកចិត្តបាន, CORS, ការកំណត់ទំហំប្រអប់សារណ៍ និងកំណត់ហេតុរយៈពេលដំណើរការសំណើ។

មីដឺលវែរអានតែស្លាប់ក្បាលសំណើ ចុងបញ្ចប់នៃការតភ្ជាប់ និងលក្ខណៈសំណើ ហើយមិនស្គាល់ការបំបែកគ្រោង RPC ឧបករណ៍ Cookie និងកូដបញ្ជាក់ទេ ដូច្នេះកម្មវិធីម៉ាស៊ីនមេធម្មតា និងស្នូល RPC អាចចែករំលែកស្រទាប់តែមួយបាន។

## លក្ខណៈពិសេស

- `RealIp` វិភាគអាសយដ្ឋានអតិថិជនតាមលំដាប់ពី `CF-Connecting-IP` បន្តទៅ `X-Real-IP` បន្តទៅធាតុងចុងក្រោយនៃ `X-Forwarded-For` ដោយគាំទ្រទម្រង់ `ip:port` និង `[ipv6]:port`។ ត្រូវបានអានស្លាប់ក្បាលភ្នាក់ងារតំណាងតែនៅពេលបានបើកការទុកចិត្តយ៉ាងច្បាស់។ ស្លាប់ក្បាលតម្លៃតែមួយត្រូវតែលេចឡើងម្តងឈ្មោះ និងត្រូវវិភាគតម្លៃពេញលេញ។ បើមានច្រើនដង ឬមានក្បៀស វានឹងត្រូវបានបដិសេធ។ ស្លាប់ក្បាលដែលមានវត្តមានដំបូងតាមលំដាប់ខាងលើនឹងត្រូវបានវិភាគតែមួយគត់។ បើគ្មានស្លាប់ក្បាលសមត្ថភាព ឬវាមិនអាចវិភាគបាន វានឹងត្រឡប់ទៅចុងបញ្ចប់នៃការតភ្ជាប់។ បើត្រូវវិភាគស្លាប់ក្បាលដោយឡែក ត្រូវហៅ `RealIp::parse_head`។
- `set_real_ip` សរសេរ `IpAddr` ដែលបានវិភាគរួចទៅក្នុងលក្ខណៈសំណើ ខណៈ `real_ip_of` / `real_ip_of_attr` អានវា និងត្រឡប់ទៅចុងបញ្ចប់បើមិនរកឃើញទេ។ `Ip` វេចខ្ចប់អាសយដ្ឋានទៅជាតម្លៃសំណើ។
- `Cors` ឆ្លើយតបដោយ `204` ចំពោះសំណើ `OPTIONS` ប្រកួបដែលមាន `Access-Control-Request-Method` ហើយប្រកាសវិធីសាស្ត្រ និងស្លាប់ក្បាលសំណើដែលអនុញ្ញាត។ សំណើ `OPTIONS` ធម្មតាបន្តទៅផ្លូវបញ្ជូនដូចដើម។ `Cors::new` ដោយលំនាំដើមអនុញ្ញាតប្រភពណាមួយ និងមិនរួមព័ត៌មានអត្តសញ្ញាណទេ។ ការឆ្លើយតបដូច្នេះមាន `*` និងគ្មានវាលព័ត៌មានអត្តសញ្ញាណ។ ព័ត៌មានអត្តសញ្ញាណត្រូវបើកយ៉ាងច្បាស់ដោយ `with_credential(true)`។ បន្ទាប់មក យុទ្ធសាស្ត្រវាយតម្លៃនឹងបង្ហាញប្រភពដែលបានស្នើមកវិញជំនួសឱ្យ `*`។ យុទ្ធសាស្ត្រដែលពឹងផ្អែកលើប្រភពសំណើនឹងតែងតែផ្ញើ `Vary: Origin` ទោះបីសំណើមិនមានប្រភពក៏ដោយ។ `Origin` ដែលមានច្រើនដងនឹងត្រូវបានបដិសេធ៖ មិនចូលរួមក្នុងប្រកួប និងមិនបង្ហាញមកវិញទេ។ `CorsOrigin` គាំទ្រប្រភពណាមួយ ការបង្ហាញប្រភពមកវិញ និងបញ្ជីថេរ។ ដោយលំនាំដើម ស្លាប់ក្បាលសំណើដែលអនុញ្ញាតមានតែ `content-type` ប៉ុណ្ណោះ។ ស្លាប់ក្បាលផ្សេងទៀតត្រូវបន្ថែមយ៉ាងច្បាស់តាមរយៈ `allow_header`។
- `BodyLimit` បដិសេធដោយ `413` នៅពេលទំហំដែលបានប្រកាស ឬប្រអប់សារណ៍ដែលបានទទួលរួចហើយលើសដែនកំណត់។
- `TraceLog` កត់ត្រាវិធីសាស្ត្រ ផ្លូវ ស្ថានភាព ចុងបញ្ចប់ និងរយៈពេលដំណើរការនៅលើគោលដៅ `hio_srv_mw::trace` តាមរយៈ `log`។ បើគោលដៅមិនបានបើក `Info` ទេ វានឹងមិនវាស់វែងអ្វីទាំងអស់។

## ការប្រើប្រាស់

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
      // ប្រភពដែលត្រូវការព័ត៌មានអត្តសញ្ញាណ និងស្លាប់ក្បាលកូដបញ្ជាក់ត្រូវបានអនុញ្ញាតយ៉ាងច្បាស់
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

ស្រទាប់ទាំងនេះក៏អាចតភ្ជាប់ផ្ទាល់ទៅនឹងរ៉ោតទ័ររបស់ `hio_srv` បានដែរ។

`Ip` តភ្ជាប់ទៅនឹងស្នូល RPC តាមរយៈឧបករណ៍ស្រង់ទិន្នន័យ៖

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ចំណុចប្រទាក់

- `RealIp`៖ `new`, `trusted`, `with_trusted`, `parse_head` ហើយអនុវត្ត `Layer`។
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`៖ អនុគមន៍សរសេរ និងអានដែលមានប្រភេទកំណត់។ គន្លឹះលក្ខណៈគឺជាថេរផ្ទៃក្នុង ហើយអាចផ្ទុកតែ `IpAddr` ប៉ុណ្ណោះ។
- `Ip`៖ `get` ព្រមទាំងវាលអាសយដ្ឋានដែលបើកចំហសាធារណៈ។ វាអនុវត្ត `hio_api_core::Extract` ហើយអនុគមន៍អាជីវកម្មទទួលវាជា `Ext<Ip>`។
- `Cors` និង `CorsOrigin`៖ `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`។
- `BodyLimit`៖ `new`។
- `TraceLog`៖ `new`។
