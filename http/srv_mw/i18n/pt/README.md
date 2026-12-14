[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglês](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Chinês Simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Middleware HTTP genérico do [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP de cliente confiável, CORS, limite de tamanho do corpo da requisição e log do tempo de processamento.

O middleware lê apenas os cabeçalhos da requisição, o peer da conexão e os atributos da requisição; ele não reconhece fragmentação de RPC, cookies de dispositivo nem códigos de verificação, permitindo que aplicações de servidor comuns e o kernel de RPC compartilhem a mesma camada.

## Recursos

- `RealIp` analisa o endereço do cliente, nessa ordem, a partir de `CF-Connecting-IP`, `X-Real-IP` e do último valor de `X-Forwarded-For`, suportando `ip:port` e `[ipv6]:port`. Os cabeçalhos de proxy só são lidos quando a confiança é explicitamente ativada; um cabeçalho de valor único deve aparecer exatamente uma vez e ser analisado como um valor inteiro — repetições ou vírgulas resultam em rejeição. O primeiro cabeçalho existente na ordem acima é o único analisado; na ausência de cabeçalho candidato ou em caso de falha de análise, o fallback é o peer da conexão. Para analisar um cabeçalho isoladamente, chame `RealIp::parse_head`.
- `set_real_ip` armazena o `IpAddr` já analisado nos atributos da requisição; `real_ip_of` / `real_ip_of_attr` o leem e, na ausência, fazem o fallback para o peer. `Ip` encapsula o endereço como um valor da requisição.
- `Cors` responde com `204` às requisições pré-via `OPTIONS` que contêm `Access-Control-Request-Method`, divulgando os métodos e cabeçalhos de requisição permitidos; as requisições `OPTIONS` normais prosseguem para o roteamento. `Cors::new` permite, por padrão, qualquer origem e não inclui credenciais, de modo que a resposta traz `*` e nenhum campo de credencial; as credenciais são ativadas explicitamente com `with_credential(true)`, e a partir daí a política de curinga reflete a origem da requisição em vez de `*`. Políticas que dependem da origem da requisição sempre enviam `Vary: Origin`, mesmo que a requisição não contenha origem. Valores duplicados de `Origin` são rejeitados: não participam da pré-via nem são refletidos. `CorsOrigin` suporta qualquer origem, reflexão da origem e listas fixas. Por padrão, apenas `content-type` é permitido como cabeçalho de requisição; outros cabeçalhos devem ser adicionados explicitamente com `allow_header`.
- `BodyLimit` rejeita com `413` quando o comprimento declarado ou o corpo da requisição já recebido ultrapassa o limite.
- `TraceLog` registra, por meio de `log`, o método, o caminho, o status, o peer e o tempo de processamento no alvo `hio_srv_mw::trace`. Se o alvo não tiver o nível `Info` ativado, nada é medido.

## Uso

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
      // Origens com credenciais e cabeçalhos de código de verificação precisam ser explicitamente liberados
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

Essas camadas também podem ser anexadas diretamente ao roteador do `hio_srv`.

`Ip` se integra ao kernel de RPC por meio de um extrator:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfaces

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implementa `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: funções tipadas para escrita e leitura; a chave do atributo é uma constante interna e só pode armazenar `IpAddr`.
- `Ip`: `get` e o campo público do endereço; implementa `hio_api_core::Extract`, e as funções de negócio o recebem como `Ext<Ip>`.
- `Cors` e `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
