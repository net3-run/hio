[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Basitleştirilmiş Çince](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) için genel amaçlı HTTP ara katmanı: güvenilir istemci IP'leri, CORS, istek gövdesi boyutu sınırı ve istek işlem süresi günlüğü.

Ara katman yalnızca istek başlıklarını, bağlantının karşı ucunu ve istek özniteliklerini okur; RPC çerçeveleme, cihaz çerezleri ve doğrulama kodlarını tanımaz. Bu nedenle normal sunucu uygulamaları ile RPC çekirdeği aynı katman setini paylaşabilir.

## Özellikler

- `RealIp`, istemci adresini sırasıyla `CF-Connecting-IP`, `X-Real-IP` ve `X-Forwarded-For` başlıklarının son öğesinden ayrıştırır; `ip:port` ve `[ipv6]:port` biçimlerini destekler. Vekil başlıkları yalnızca güven açıkça etkinleştirildiğinde okunur; tek değerli bir başlık tam olarak bir kez görünmeli ve bütünüyle ayrıştırılmalıdır. Tekrarlanan veya virgül içeren başlıklar reddedilir. Yukarıdaki sıraya göre mevcut olan ilk başlık ayrıştırmayı tek başına yönetir; aday başlık yoksa veya ayrıştırılamıyorsa bağlantının karşı ucuna geri dönülür. Başlığın ayrı olarak ayrıştırılması gerektiğinde `RealIp::parse_head` çağrılır.
- `set_real_ip`, ayrıştırılmış `IpAddr` değerini istek özniteliklerine yazar; `real_ip_of` / `real_ip_of_attr` bu değeri okur ve bulunamadığında karşı uca geri döner. `Ip`, adresi bir istek değeri olarak kapsar.
- `Cors`, `Access-Control-Request-Method` içeren ön denetim `OPTIONS` isteklerine `204` yanıtıyla karşılık verir ve izin verilen yöntemlerle istek başlıklarını duyurur; normal `OPTIONS` istekleri alışılageldiği gibi yönlendirmeye devam eder. `Cors::new` varsayılan olarak her kaynağa izin verir ve kimlik bilgisi taşımaz; bu nedenle yanıt `*` içerir ve kimlik bilgisi alanları bulunmaz. Kimlik bilgileri `with_credential(true)` ile açıkça etkinleştirilir; bu yapıldıktan sonra joker karakterli politika `*` yerine istek kaynağını yansıtır. İstek kaynağına dayalı politikalar, istek kaynak bilgisi içermese bile her zaman `Vary: Origin` gönderir. Tekrarlanan `Origin` başlıkları reddedilir: ne ön denetime katılır ne de yansıtılır. `CorsOrigin` her kaynağa izin vermeyi, kaynağı yansıtmayı ve sabit bir liste kullanmayı destekler. Varsayılan olarak yalnızca `content-type` istek başlığına izin verilir; diğer başlıklar `allow_header` ile açıkça eklenir.
- `BodyLimit`, beyan edilen uzunluğun ya da alınan istek gövdesinin sınırı aştığında `413` ile reddeder.
- `TraceLog`, `log` aracılığıyla `hio_srv_mw::trace` hedefine yöntem, yol, durum, karşı uç ve geçen süreyi kaydeder. Hedefte `Info` etkinleştirilmediğinde hiçbir ölçüm yapılmaz.

## Kullanım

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
      // Kimlik bilgisi içeren kaynakların ve doğrulama kodu başlıklarının açıkça izin verilmesi gerekir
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

Bu katmanlar doğrudan `hio_srv` yönlendiricisine de eklenebilir.

`Ip`, bir çıkarıcı aracılığıyla RPC çekirdeğine bağlanır:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Arayüzler

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` arayüzünü uygular.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: tür tabanlı yazma ve okuma işlevleri; öznitelik anahtarı dahili bir sabittir ve yalnızca `IpAddr` depolanabilir.
- `Ip`: `get` ve halka açık adres alanları; `hio_api_core::Extract` arayüzünü uygular ve işlevler `Ext<Ip>` ile adresi alır.
- `Cors` ve `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
