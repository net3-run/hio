[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Cliente HTTP thread-local do hio.

Ele reúne URL, pool de conexões, mensagens HTTP/1.1, multiplexação HTTP/2, HPACK, DNS, TLS e JSON na mesma camada, mas cada componente é independente: cada conexão pertence a um único core, o estado é gerenciado por `Rc`, `RefCell` e `Cell`, e o caminho crítico não usa locks nem operações atômicas.

A camada superior permite escrever `get`, `post` e `.await` como em clientes comuns, enquanto a camada inferior reutiliza o pool de conexões monúcleo e as conexões multiplexadas; o middleware é composto com `AsyncFn` do Rust 2024, e toda a cadeia é monoestatizada em tempo de compilação, sem gerar `Box<dyn ...>`.

## Características principais

- Monúcleo sem locks: pool de conexões, tabela de fluxos e janelas de controle de fluxo são modelados por posse de thread, sem compartilhamento entre cores.
- Reutilização de conexões: conexões ociosas HTTP/1.1 são recicladas por site, e respostas `keep-alive` são automaticamente devolvidas ao pool após serem totalmente consumidas; conexões HTTP/2 permanecem por site e são reutilizadas.
- Negociação automática de protocolo: o TLS oferece `h2` e `http/1.1` conforme a `AlpnPolicy`; após o handshake, `alpn_protocol` determina se usa multiplexação ou conexão por mensagem; em texto puro, é possível usar HTTP/2 prior knowledge diretamente.
- Upload sem cópia: `.body_file(file, offset, len)` usa `send_file` em conexões de texto puro ou com offload de kernel; com TLS em espaço de usuário, retorna automaticamente para leitura/escrita criptografada, nunca contornando a proteção de registros.
- Recepção sem cópia: `chunk_managed` do HTTP/2 retorna diretamente blocos de frame alocados no pool; HTTP/1.1 copia uma vez da janela de leitura da conexão e devolve a janela imediatamente.
- Middleware monoestatizado: `AsyncFn`, `Next`, `pipe` e `Middleware` formam um pipeline com zero boxing; retry, timeout e cabeçalhos de autenticação são inlinados em tempo de compilação.
- Proteção rigorosa de mensagens: riscos de request smuggling como `Content-Length` conflitante, coexistência de `Transfer-Encoding` e `Content-Length`, obs-fold etc. são todos rejeitados.
- JSON opcional: `sonic-rs` é incluído apenas quando a feature `json` está habilitada; o build padrão não tem dependência de JSON.

## Começando rápido

O exemplo a seguir corresponde a `examples/req_basic.rs`: inicia um servidor keep-alive em um backend simulado determinístico e demonstra, em ordem, middleware de retry, middleware de cabeçalho de autenticação, `get`/`post` thread-local e `into_buf`.

```rust
//! Demonstração HTTP/1.1 em um backend simulado determinístico.
//!
//! O programa primeiro inicia um servidor keep-alive in-process, truncando propositalmente a primeira resposta para dar trabalho ao middleware de retry;
//! depois envia solicitações via cliente tipado e funções de conveniência thread-local, respectivamente.
//! Nenhum soquete real é tocado durante a execução, por isso roda imediatamente em qualquer plataforma.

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

/// Número máximo de bytes lidos em uma única leitura pelo servidor de demonstração.
const READ_CHUNK: usize = 4096;

/// Corpo da resposta retornado pelo servidor após a conexão ser estabelecida.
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

    // A primeira solicitação encontra uma resposta truncada; o middleware de retry abre outra conexão e tem sucesso.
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

    // O middleware de cabeçalho injeta um campo em uma solicitação comum.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // O caminho de conveniência usa o cliente padrão thread-local.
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

    // O construtor do middleware é apenas um valor comum; esta linha demonstra que é possível construir um valor auxiliar de cabeçalho sem deter um cliente.
    let _mid = header_mid("x-example", "value");
  });
}

/// Continua lendo mais bytes e escrevendo em `buf`; retorna `false` ao fim da entrada.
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

/// Lê um cabeçalho de solicitação e retorna seu comprimento.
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

/// Atende solicitações keep-alive; a primeira resposta é propositalmente truncada.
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

## Chaves de feature

Por padrão, nenhuma dependência opcional é habilitada.

- `json`: habilita codificação e decodificação com `sonic-rs`, adicionando `.json_body()`, `Response::json()` e `DefaultResponse::json()`.
- `tls`: habilita `hio_tls` e `rustls`, adicionando HTTPS, negociação ALPN e `ClientBuilder::with_tls_cfg`.
- `ktls`: sobre o `tls`, delega a camada de registros TLS ao kernel Linux; após o handshake, a conexão não mais ocupa estado TLS em espaço de usuário; se o módulo `tls` não estiver carregado no kernel, retorna automaticamente para TLS em espaço de usuário.

Habilite sob demanda nas dependências do `Cargo.toml`, por exemplo, ativando JSON e TLS simultaneamente: `features = ["json", "tls"]`.

## Cliente

`ClientBuilder::new(driver)` recebe um driver; após o build, retorna um `Client` clonável. O clone apenas incrementa a contagem de referência; todos os handles compartilham pool de conexões, parsers e configuração TLS.

Configurações comuns:

- `with_timeout(Duration)`: prazo padrão para a solicitação completa; `.timeout()` permite sobrescrever por solicitação.
- `with_pool_cfg(PoolCfg)`: limite de conexões ociosas por site e global, além do tempo de vida ocioso.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ou `H2PriorKnowledge`.
- `with_default_header(name, value)`: injeta o campo quando a solicitação não o possui.
- `with_max_redirect(u32)`: padrão é 5; com 0, não segue redirecionamentos.
- `with_resolver(Resolver)`: substitui o resolvedor DNS padrão.
- `with_clock(Rc<dyn Clock>)`: substitui o relógio usado nos timestamps ociosos; em testes determinísticos, é passado um driver simulado.
- `with_tls_cfg(ClientConfig)`: usa a configuração rustls construída pelo chamador; no build, `alpn_protocols` ainda é sobrescrita e a extração de chaves de fluxo é ativada.
- `with_root_cert(der)`: adiciona uma âncora de confiança DER à configuração padrão.

O conjunto de certificados raiz na configuração TLS padrão é vazio; para HTTPS, é necessário fornecer explicitamente uma âncora de confiança ou configuração completa, caso contrário o handshake falhará por não conseguir validar o certificado do servidor.

```rust
// system_root_li() lê o repositório de certificados da plataforma e retorna uma lista de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Também é possível chamar apenas .with_root_cert(der) para adicionar uma única âncora de confiança.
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

`Client` fornece `get`, `post`, `put`, `delete`, `head` e `request(method, url)`. Todos os métodos de `RequestBuilder` são encadeáveis:

- `header(name, value)`: adiciona o campo; o nome é normalizado para minúsculas.
- `body_buf(impl IoBuf)`: copia o prefixo visível como corpo em memória.
- `body_local(LocalBuf)`: transfere diretamente o corpo em memória sem nova cópia.
- `body_file(file, offset, len)`: usa um intervalo de arquivo como corpo da solicitação.
- `timeout(Duration)`: sobrescreve o prazo desta solicitação.
- `json_body(&T)`: serializa como corpo JSON e define o tipo de conteúdo.
- `send()`: envia pelo pipeline padrão.
- `send_with(mid)`: envolve `Client::execute` com uma camada adicional de middleware.
- `into_request()`: apenas interpreta a URL e retorna `Request`, facilitando a composição de serviços personalizados.

`Response` expõe:

- `status()`: `StatusCode`, com `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` e `is_informational()`.
- `header(name)`: localiza o primeiro campo pelo nome, sem distinção de maiúsculas e minúsculas.
- `header_li()`: retorna a visão de todos os campos em ordem de linha.
- `chunk_managed()`: retorna o próximo fragmento `LocalBuf`; retorna `None` ao fim.
- `into_buf()`: agrega o corpo restante da resposta em um único `LocalBuf`.
- `json::<T>()`: decodifica o corpo restante da resposta como JSON.

Os tipos de corpo de solicitação, método, código de status e par de cabeçalho são `Body`, `Method`, `StatusCode` e `HeaderPair`, respectivamente; `Method::custom` valida métodos personalizados conforme a sintaxe de token da RFC 9110.

## Middleware

O middleware é baseado em `AsyncFn`: o serviço é qualquer `AsyncFn(Request) -> Result<Response>`, e o middleware é `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` compõe os dois, e `Middleware` continua a envoltura do resultado composto; toda a cadeia não usa despacho dinâmico.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middlewares que precisam guardar configuração usam `Mid`: o método `run` trata o serviço interno como parâmetro genérico, de modo que funções auxiliares não precisam nomear o tipo específico do serviço, mantendo monoestatização total.

- `retry_mid(RetryCfg)`: apenas reexecuta métodos idempotentes; o padrão é duas tentativas. `RetryCfg` suporta `with_max_retry`, `with_delay`, `with_backoff` e `with_retry_if`; a heurística interna cobre `UnexpectedEof`, reset de conexão, pipe quebrado e timeout. Solicitações com corpo não reproduzível (como arquivo aberto) não são reexecutadas.
- `timeout_mid(Duration)`: prazo por tentativa; em caso de timeout, retorna `ReqError::Timeout`.
- `header_mid(name, value)`: injeta o campo quando ele está ausente.
- `bearer_auth_mid(token)`: injeta `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` conecta middlewares `AsyncFn` puros, e `Middleware::with_mid` conecta construtores `Mid`; ambos podem ser combinados em cadeia alternadamente.

## Cliente padrão thread-local

`install_default_client(client)` instala um cliente concreto na thread atual; `clear_default_client()` o remove. Depois disso, é possível chamar as funções livres diretamente, sem deter explicitamente um cliente:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

As funções livres incluem `get`, `post`, `put`, `delete`, `head` e `request(method, url)`, que retornam `DefaultRequestBuilder` e, após o envio, produzem `DefaultResponse`. O slot padrão é guardado em `thread_local! { LazyCell<RefCell<Option<...>>> }` e não é alocado quando não está em uso.

Este caminho de conveniência precisa apagar o tipo concreto do driver, portanto cada chamada faz boxing de um future local; o `Client` tipado e todo o pipeline de middleware permanecem com zero boxing. Enviar sem cliente instalado retorna `ReqError::NoDefaultClient`.

## Reutilização de conexões e negociação de protocolo

Conexões HTTP/1.1 são alocadas no `ConnPool` por site. Quando o corpo da resposta é totalmente consumido e o `keep-alive` está válido, a aluguel usa `mark_reusable` para devolver ao pool; conexões descartadas antecipadamente, com erro de protocolo ou timeout são fechadas diretamente. Um hook de coleta a 1 Hz no executor limpa conexões ociosas expiradas; `Client::idle_conn_cnt()` e `idle_site_cnt()` permitem observar o estado do pool.

Conexões HTTP/2 são guardadas em um mapa monúcleo por site; múltiplas solicitações na mesma conexão detêm `H2Stream` independentes. Após `GOAWAY`, falha de transporte ou fechamento, a próxima busca remove a conexão e cria nova sob demanda; o mapa tem um limite de sites, e ao excedê-lo, conexões indisponíveis são eliminadas primeiro.

Ao selecionar o protocolo:

- Texto puro com `H2PriorKnowledge`: divide o `TcpStream` diretamente e envia prior knowledge HTTP/2.
- Texto puro com outras estratégias: usa HTTP/1.1.
- TLS: após o handshake, lê o ALPN; se `h2` foi negociado, divide o fluxo TLS e entra em HTTP/2; caso contrário, usa HTTP/1.1.

Quando o host da URL é um literal IPv4 ou IPv6, conecta diretamente sem consulta DNS; demais hosts seguem Happy Eyeballs v2 da RFC 8305: consultas AAAA e A em paralelo, intercaladas por família, nova conexão a cada 250 ms; a primeira a ter sucesso vence e cancela as demais tentativas. Falha ou vazio em uma família não atrasa a outra.

Redirecionamentos seguem no máximo 5 saltos por padrão, suportando 301, 302, 303, 307 e 308. Solicitações não idempotentes em 303 e 301/302 são convertidas para `GET` com o corpo descartado e os campos que o descrevem removidos; 307/308 preservam o método e o corpo reproduzível, e quando não é possível reproduzir, a resposta é devolvida como está. `Location` relativo é mesclado conforme a RFC 3986; referências somente de fragmento (`#fragment`) preservam o caminho e a consulta atuais; saltos cross-origin removem `authorization`, `cookie`, `proxy-authorization` e o campo `host` anterior. Ao esgotar os saltos, retorna `ReqError::TooManyRedirect`; com `with_max_redirect` em 0, não segue e devolve diretamente a resposta `3xx`.

## Estrutura de módulos

- `src/client.rs`: cliente, builder, solicitação e resposta, cliente padrão e despacho de protocolo.
- `src/mid.rs`: middleware `AsyncFn`, `Next`, `pipe`, `Middleware` e retry, timeout, injeção de cabeçalho.
- `src/auth.rs`: parsing de URL e authority inline de 24 bytes.
- `src/pool.rs`: pool de conexões ociosas controlado por site e total, com hooks de coleta.
- `src/h1.rs`: varredura de mensagens HTTP/1.1, parsing de cabeçalhos, decodificação chunked e codificação de solicitação.
- `src/hpack.rs`: tabela estática da RFC 7541, codificação e decodificação Huffman canônico e tabela dinâmica de 4 KB.
- `src/h2.rs`: codificação e decodificação de frames da RFC 9113, controle de fluxo bidirecional, máquina de estados de fluxo e entrada de conexão.
- `src/error.rs`: `ReqError` unificado, com encaminhamento transparente de erros de dependência.
- `tests/client.rs`: casos de ponta a ponta com HTTP/1.1, HTTP/2, upload de arquivo, redirecionamento, JSON, middleware, cliente padrão e TLS.
- `tests/h2.rs`: casos de regressão para codificação e decodificação HPACK, máquina de estados de frames, controle de fluxo, cancelamento e wake-up.
- `tests/miri_mem.rs`: cancelamento, retry de pacote parcial, cancelamento de cem fluxos, coleta a zero e auditoria de densidade com mil conexões.

## Testes

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

A parte simulada de `tests/miri_mem.rs` roda sob Tree Borrows e verificação estrita de proveniência do Miri; a parte com loopback real abre mil conexões keep-alive em Linux e macOS, imprime `ktls_cnt`, `user_tls_size`, `rss_delta_kb` e `kb_per_conn`, e verifica que a contagem de descritores retorna ao valor inicial. No Linux com `ktls` habilitado e o módulo `tls` carregado no kernel, `ktls_cnt` deve ser 1000 e `user_tls_size` deve ser 0; caso contrário, retorna para TLS em espaço de usuário, com ocupação inferior a 2 KB por conexão.
