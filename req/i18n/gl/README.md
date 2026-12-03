[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Cliente HTTP local de fío de hio.

Coloca URL, pools de conexións, mensaxes HTTP/1.1, multiplexación HTTP/2, HPACK, DNS, TLS e JSON na mesma capa, pero cada compoente é independente entre si: cada conexión só pertence a un núcleo, o estado xérase con `Rc`, `RefCell` e `Cell`, e nas rutas quentes non hai bloqueo nin operacións atómicas.

A capa superior permite escribir `get`, `post` e `.await` como noutros clientes; a capa inferior reutiliza pools de conexións dun só núcleo e conexións multiplexadas; os intermedios combínanse con `AsyncFn` de Rust 2024, e a cadea enteira instancíase en tempo de compilación sen xerar `Box<dyn ...>`.

## Características principais

- Un só núcleo sen bloqueo: pools de conexións, táboas de fluxos e ventás de fluxo módelanse segundo a propiedade do fío, sen compartirse entre núcleos.
- Reutilización de conexións: as conexións HTTP/1.1 inactivas recuperanse por sitio e as respostas con `keep-alive` volven automaticamente ao pool unha vez esgotadas; as conexións HTTP/2 permáñen por sitio e reutilízanse.
- Negociación automática de protocolo: TLS ofrece `h2` e `http/1.1` segundo `AlpnPolicy`; despois do poñamento en marcha escóllese entre multiplexación ou conexión de mensaxe conforme `alpn_protocol`; en texto plano pódese usar coñecemento previo de HTTP/2 directamente.
- Carga sen copia: `.body_file(file, offset, len)` usa `send_file` en conexións de texto plano ou descargadas no núcleo; en TLS en espazo de usuario rétrocede automaticamente a lectura e escritura cifradas, sen nunca eludir a protección de rexistros.
- Recepción sen copia: `chunk_managed` de HTTP/2 devolve directamente bloques de fotogramas do pool; HTTP/1.1 copia unha vez da ventá de lectura da conexión e logo restitúe a ventá inmediatamente.
- Intermedios instanciados: `AsyncFn`, `Next`, `pipe` e `Middleware` forman un canle sen empaquetado; reintento, temporizacións e cabecillas de autenticación inlínanse en tempo de compilación.
- Protección estrita de mensaxes: riscos de contrabando de peticións como `Content-Length` en conflito, `Transfer-Encoding` xunto con `Content-Length`, obs-fold etc. rexeitanse.
- JSON opcional: `sonic-rs` só se introduce cando se activa a característica `json`; a compilación por defecto non ten dependencias de JSON.

## Comezo rápido

O exemplo seguinte corresponde a `examples/req_basic.rs`; arranca un servidor con manteñemento en vida sobre un backend simulado determinista e demostra sucesivamente o intermedio de reintento, o intermedio de cabecilla de autenticación, `get`/`post` local de fío e `into_buf`.

```rust
//! Demostración HTTP/1.1 que se executa nun backend simulado determinista.
//!
//! O programa arranca primeiro un servidor con manteñemento en vida dentro do proceso, corta deliberadamente a primeira resposta para que o intermedio de reintento teña traballo,
//! e logo envía peticións tanto a través do cliente tipado coma das funcións cómodas locais de fío.
//! Non toca ningún socket real en ningún momento, polo que pode completarse inmediatamente en calquera plataforma.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// Número máximo de bytes que o servidor de demostración le nunha só vez.
const READ_CHUNK: usize = 4096;

/// Corpo da resposta que devolve o servidor unha vez establecida a conexión.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // A primeira petición atopa unha resposta cortada; o intermedio de reintento abre outra conexión e consegue o éxito.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // O intermedio de cabecilla inxecta un campo nunha petición ordinaria.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // A ruta cómoda usa o cliente local de fío por defecto.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // O construtor do intermedio é un valor ordinario; esta liña só demostra que se pode construír un valor axudante de cabecilla sen ter o cliente.
    let _mid = header_mid("x-example", "value");
  });
}

/// Continua a lectura de máis bytes e escríbeos en `buf`; devolve `false` ao rematar a entrada.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// Lẽ unha cabecilla de petición e devolve a súa lonxitude.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// Atende peticións con manteñemento en vida; a primeira resposta está deliberadamente cortada.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## Alternativas de características

Por defecto non se activa ningunha dependencia opcional.

- `json`: activa a codificación/descodificación con `sonic-rs`, engade `.json_body()`, `Response::json()` e `DefaultResponse::json()`.
- `tls`: activa `hio_tls` e `rustls`, engade HTTPS, negociación ALPN e `ClientBuilder::with_tls_cfg`.
- `ktls`: sobre `tls` delega a capa de rexistros TLS no núcleo de Linux; despois do poñamento en marcha a conexión xa non ocupa estado TLS en espazo de usuario; se o núcleo non cargou o módulo `tls` rétrocede automaticamente a espazo de usuario.

Actívanse baixo demanda nas dependencias de `Cargo.toml`, por exemplo activando JSON e TLS á vez: `features = ["json", "tls"]`.

## Cliente

`ClientBuilder::new(driver)` recibe un conductor; tras a construción obtense un `Client` clonable. O clonado só incrementa unha vez a conta de referencia; todas as asas comparten o pool de conexións, o analista e a configuración TLS.

Configuracións habituais:

- `with_timeout(Duration)`: prazo por defecto para a petición enteira; `.timeout()` pode superalo por petición.
- `with_pool_cfg(PoolCfg)`: tope de conexións inactivas por sitio e global, tempo de vida en inactividade.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ou `H2PriorKnowledge`.
- `with_default_header(name, value)`: inxecta o campo cando a petición non o ten.
- `with_max_redirect(u32)`: por defecto 5; se se pon a 0 non se seguen os rediriximentos.
- `with_resolver(Resolver)`: substitúe o analista DNS por defecto.
- `with_clock(Rc<dyn Clock>)`: substitúe o reloio usado para marcas de inactividade; en probas deterministas pásase un conductor simulado.
- `with_tls_cfg(ClientConfig)`: usa a configuración rustls construída polo chamador; na construción sobreescribe `alpn_protocols` e activa a extracción de chaves de fluxo.
- `with_root_cert(der)`: engade unha ancora de confianza DER á configuración por defecto.

O conxunto de certificados raíz da configuración TLS por defecto está baleiro; en HTTPS hai que fornecer explicitamente unha ancora de confianza ou unha configuración completa, sen non o poñamento en marcha fallará por non poder validar o certificado do servidor.

```rust
// system_root_li() le a base de certificados da plataforma e devolve unha lista de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Tamén pode chamarse só .with_root_cert(der) para engadir unha única ancora de confianza.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` ofrece `get`, `post`, `put`, `delete`, `head` e `request(method, url)`. Os métodos de `RequestBuilder` son encadeados:

- `header(name, value)`: engade un campo; o nome convértese sempre en minúsculas.
- `body_buf(impl IoBuf)`: copia o prefixo visible como corpo en memoria.
- `body_local(LocalBuf)`: entrega directamente o corpo en memoria sen copia.
- `body_file(file, offset, len)`: usa un tramo de ficheiro como corpo da petición.
- `timeout(Duration)`: sobreescribe o prazo desta petición.
- `json_body(&T)`: serializa en corpo JSON e establece o tipo de contido.
- `send()`: envía polo canle por defecto.
- `send_with(mid)`: engade outra capa de intermedio fóra de `Client::execute`.
- `into_request()`: só analiza a URL e devolve `Request`, para facer combinacións de servizo persoais.

`Response` expón:

- `status()`: `StatusCode`, con `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` e `is_informational()`.
- `header(name)`: busca o primeiro campo polo nome, sen distinción entre maiúsculas e minúsculas.
- `header_li()`: devolve a vista de todos os campos en orde de fío.
- `chunk_managed()`: devolve o seguinte fragmento de `LocalBuf`; ao rematar devolve `None`.
- `into_buf()`: agrupa o corpo restante da resposta nun `LocalBuf`.
- `json::<T>()`: descodifica o corpo restante da resposta como JSON.

Os tipos de corpo de petición e código de estado son `Body`, `Method`, `StatusCode` e `HeaderPair`; `Method::custom` valida os métodos persoais segundo a sintaxe de token do RFC 9110.

## Intermedios

Os intermedios baseanse en `AsyncFn`: o servizo é calquera `AsyncFn(Request) -> Result<Response>`, o intermedio é `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` combína ambos, `Middleware` segue engadindo unha capa ao resultado combinado, e a cadea enteira non ten despacho dinámico.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Os intermedios que deben gardar configuración implántanse con `Mid`: o seu método `run` toma o servizo interno como parámetro xenérico, polo que as funcións axudantes non necesitan nomear o tipo concreto do servizo e segue todo completamente instanciado.

- `retry_mid(RetryCfg)`: só reintenta métodos idempotentes; por defecto reintenta dúas veces. `RetryCfg` admite `with_max_retry`, `with_delay`, `with_backoff` e `with_retry_if`; os criterios internos cubren `UnexpectedEof`, reinicio de conexión, tubo roto e temporización. As peticións co corpo non reexibíbel (como un ficheiro aberto) non se reintentan.
- `timeout_mid(Duration)`: prazo para un intento; ao superalo devolve `ReqError::Timeout`.
- `header_mid(name, value)`: inxecta o campo cando falta.
- `bearer_auth_mid(token)`: inxecta `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` conecta intermedios `AsyncFn` crús, `Middleware::with_mid` conecta construtores de `Mid`; poden combinarse de xeito encadeado e intercalado.

## Cliente local de fío por defecto

`install_default_client(client)` instala un cliente concreto no fío actual; `clear_default_client()` o elimina. Despois pódense chamar directamente as funcións libres sen ter que ter o cliente explicitamente:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

As funcións libres inclúen `get`, `post`, `put`, `delete`, `head` e `request(method, url)`, devolven `DefaultRequestBuilder` e ao enviar obtense `DefaultResponse`. O slot por defecto gárdase con `thread_local! { LazyCell<RefCell<Option<...>>> }`; non se reserva se non se usa.

Esta ruta cómoda precisa borrar o tipo concreto do conductor, polo que cada chamada empaqueta un futuro local; o `Client` tipado e o canle de intermedios completo manteñen cero empaquetado. Se non se instalou ningún cliente, o envío devolve `ReqError::NoDefaultClient`.

## Reutilización de conexións e negociación de protocolo

As conexións HTTP/1.1 guárdanse en `ConnPool` por sitio. Cando o corpo da resposta se esgota por completo e `keep-alive` é válido, a concesión úsase con `mark_reusable` para volver ao pool; as conexións que se descartan adiantado, con erro de protocolo ou temporización pechanse directamente. Un gancho de recollida de 1 Hz no executor limpa as conexións inactivas caducadas; `Client::idle_conn_cnt()` e `idle_site_cnt()` permiten observar o estado do pool.

As conexións HTTP/2 gardanse nun mapa dun só núcleo por sitio; varias peticións sobre a mesma conexión manteñen cada unha un `H2Stream` independente. Cando a conexión recibe `GOAWAY`, hai fallo de transporte ou pecha, a seguinte busca elimínaa e crease unha nova se fai falta; o mapa ten un tope de sitios, ao superalo elimínanse primeiro as conexións non dispoñibles.

Ao escoller o protocolo:

- Texto plano con `H2PriorKnowledge`: divídese `TcpStream` directamente e envíase coñecemento previo de HTTP/2.
- Texto plano con outra política: úsase HTTP/1.1.
- TLS: despois do poñamento en marcha léese ALPN; se se negocia `h2` divídese o fluxo TLS e entrégase a HTTP/2, senón úsase HTTP/1.1.

Se o anfitrión da URL é un literal IPv4 ou IPv6, conéctase directamente sen consultar DNS; os demais anfitrións trátanse segundo Happy Eyeballs v2 do RFC 8305: consultas AAAA e A en paralelo, orde intercalada por familia, cada 250 milisegundos iníciase a seguinte conexión, o primeiro que logre éxito gánao e cancélase o resto de intentos. Un fallo ou baleiro nunha familia non frena á outra.

Os rediriximentos seguen por defecto un máximo de 5 saltos, admitidos 301, 302, 303, 307, 308. En 303 e 301/302 as peticións non idempotentes convértese en `GET` e o corpo descártase, eliminando tamén os campos que o describían; en 307/308 consérvase o método e o corpo reexibíbel, se non é posible reexibir devólvese a resposta sen modificación. Os `Location` relativos combínanse segundo RFC 3986; citas só de fragmento tipo `#fragment` conservan o camiño actual e a cadea de consulta; os saltos entre orixes eliminan `authorization`, `cookie`, `proxy-authorization` e o antigo `host`. Agotado o número de saltos devólvese `ReqError::TooManyRedirect`; con `with_max_redirect` a 0 non se segue e devólvese directamente a resposta `3xx`.

## Estrutura de módulos

- `src/client.rs`: cliente, construtor, petición e resposta, cliente por defecto e despacho de protocolo.
- `src/mid.rs`: intermedios `AsyncFn`, `Next`, `pipe`, `Middleware` e reintento, temporización e inxección de cabecillas.
- `src/auth.rs`: análise de URL e autoridade enliñada de 24 bytes.
- `src/pool.rs`: pool de conexións inactivas controlado por sitio e total, con gancho de recollida.
- `src/h1.rs`: exploración de mensaxes HTTP/1.1, análise de cabecillas, descodificación por bloques e codificación de peticións.
- `src/hpack.rs`: táboa estática do RFC 7541, codificación/descodificación Huffman normativa e táboa dinámica de 4 KB.
- `src/h2.rs`: codificación/descodificación de fotogramas RFC 9113, control de fluxo bidireccional, máquina de estados de fluxo e entrada de conexión.
- `src/error.rs`: `ReqError` unificado, erros de dependencias reenviados de forma transparente.
- `tests/client.rs`: casos de extremo a extremo de HTTP/1.1, HTTP/2, carga de ficheiros, rediriximentos, JSON, intermedios, cliente por defecto e TLS.
- `tests/h2.rs`: casos de regresión de codificación/descodificación HPACK, máquina de estados de fotogramas, control de fluxo, cancelamento e espertar.
- `tests/miri_mem.rs`: cancelamento, reintento de medio paquete, cancelamento de cen fluxos, recollida a cero e auditoría de densidade de mil conexións.

## Probas

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

A parte simulada de `tests/miri_mem.rs` execútase baixo Tree Borrows e verificación estrita de orixe de Miri; a parte de bucle real crea mil conexións con manteñemento en vida en Linux e macOS, imprime `ktls_cnt`, `user_tls_size`, `rss_delta_kb` e `kb_per_conn`, e valida que a cantidade de descritores volva ao punto de partida. En Linux con `ktls` activado e co módulo `tls` cargado no núcleo, `ktls_cnt` debe ser 1000 e `user_tls_size` debe ser 0; en caso contrario rétrocede a TLS en espazo de usuario, con ocupación inferior a 2 KB por conexión.
