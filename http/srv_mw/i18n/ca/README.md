[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglès](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![xinès simplificat](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Middleware HTTP genèric de [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP de clients de confiança, CORS, límits de mida del cos de la sol·licitud i registre del temps d'execució.

El middleware només llegeix els encapçalaments de la sol·licitud, el punt final de la connexió i els atributs de la sol·licitud; no reconeix la fragmentació RPC, les galetes de dispositiu ni els codis de verificació, de manera que les aplicacions de servidor convencionals i el nucli RPC poden compartir la mateixa capa.

## Característiques

- `RealIp` analitza successivament l'adreça del client a partir de `CF-Connecting-IP`, `X-Real-IP` i l'últim element de `X-Forwarded-For`, i admet `ip:port` i `[ipv6]:port`. Només es llegeixen els encapçalaments de proxy quan la confiança s'activa explícitament; un encapçalament d'un únic valor ha d'aparèixer exactament una vegada i analitzar-se com a valor complet: si es repeteix o conté comes, es rebutja. L'encapçalament existent primer de la seqüència anterior obté l'anàlisi exclusiva; si no hi ha cap encapçalament candidat o no es pot analitzar, es recorre al punt final de la connexió. Quan cal analitzar un encapçalament per separat, es crida `RealIp::parse_head`.
- `set_real_ip` escriu l'`IpAddr` ja analitzada als atributs de la sol·licitud; `real_ip_of` / `real_ip_of_attr` la llegeixen i, si no es troba, recorren al punt final de la connexió. `Ip` empaqueta l'adreça com a valor de sol·licitud.
- `Cors` respon amb `204` a les sol·licituds prèvies `OPTIONS` que incloguin `Access-Control-Request-Method` i anuncia els mètodes i encapçalaments permesos; les sol·licituds `OPTIONS` normals continuen el seu curs cap al ruteig. `Cors::new` permet per defecte qualsevol origen i no inclou credencials; per tant, la resposta porta `*` i cap camp de credencials. Les credencials s'activen explícitament amb `with_credential(true)`; a partir d'aleshores, l'estratègia comodí retransmet l'origen de la sol·licitud en lloc de `*`. Les estratègies basades en l'origen de la sol·licitud sempre envien `Vary: Origin`, fins i tot si la sol·licitud no inclou cap origen. Els orígens duplicats es rebutgen: no participen en la preverificació ni es retransmeten. `CorsOrigin` admet qualsevol origen, l'origen retransmès i llistes fixes. Per defecte, només es permet l'encapçalament `content-type`; els altres s'afegeixen explícitament mitjançant `allow_header`.
- `BodyLimit` rebutja la sol·licitud amb `413` quan la longitud declarada o el cos de sol·licitud rebut superen el límit.
- `TraceLog` registra el mètode, la ruta, l'estat, el punt final i el temps d'execució mitjançant `log` a l'objectiu `hio_srv_mw::trace`. Si l'objectiu no té activat `Info`, no es mesura res.

## Ús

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
      // Els orígens amb credencials i els encapçalaments de codi de verificació cal autoritzar-los explícitament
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

Aquestes capes també es poden connectar directament al rutejador de `hio_srv`.

`Ip` s'integra al nucli RPC mitjançant un extractor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfícies

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implementa `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: funcions tipades per escriure i llegir; la clau d'atribut és una constant interna i només hi es pot emmagatzemar un `IpAddr`.
- `Ip`: `get` i el camp públic d'adreça; implementa `hio_api_core::Extract`, i les funcions de negoci el reben com a `Ext<Ip>`.
- `Cors` i `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
