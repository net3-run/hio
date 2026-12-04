[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

A camada TLS do hio. Ela aciona diretamente a máquina de estados sem buffers do [rustls](https://docs.rs/rustls), sobre qualquer fluxo `AsyncReadRent + AsyncWriteRent`, sem manter mais buffers residentes de 16 KB para envio e recebimento em cada conexão.

O texto cifrado é lido em um bloco do pool de buffers e processado ali mesmo pelo rustls; o texto simples descriptografado é gravado diretamente no buffer do chamador. Assim que é esgotado, o bloco é devolvido imediatamente ao pool. Conexões ociosas com keep-alive não ocupam nenhum bloco de buffer, e a máquina de estados em espaço de usuário tem cerca de 1,2 KB.

No Linux, com o recurso `ktls` ativado, as chaves de envio e recebimento são entregues ao kernel assim que o handshake é concluído: a proteção dos registros passa para o soquete, o uso de memória TLS em espaço de usuário cai para 0, e mecanismos de envio sem cópia, como `send_file`, podem atuar diretamente em conexões criptografadas.

## Principais características

- Máquina de estados sem buffers: a conexão retém apenas o estado e as tabelas de chaves do rustls, sem buffers duplos de registros que possam crescer.
- Ocupação zero em inatividade: a janela de texto cifrado (`rx_buf`) e o armazenamento temporário de texto simples (`PlainBuf`) são dois blocos independentes, alocados sob demanda; cada bloco é devolvido imediatamente ao `BufPool` assim que é esvaziado ou fica ocioso, e `live_block_cnt` volta a 0; a janela de texto cifrado começa com 4 KB e cresce conforme necessário.
- Leitura e gravação em fluxo no nível de registros: cada operação de leitura ou gravação processa um registro; buffers grandes são divididos automaticamente e, quando o buffer é pequeno, o texto simples restante fica armazenado até a próxima leitura.
- Fechamento parcial limpo: no caminho de execução em espaço de usuário, `shutdown` envia primeiro `close_notify` e depois fecha a direção de gravação subjacente; após o fechamento pelo par, a leitura retorna 0 e, em caso de truncamento, é retornado `UnexpectedEof`.
- Offload para o kernel: com o recurso `ktls`, o módulo `tls` do kernel é detectado automaticamente e, quando o handshake é concluído sem dados residuais, a conexão muda para o kernel; se o kernel não oferecer suporte, ela permanece em espaço de usuário de forma transparente.
- Driver transparente: `TlsStream` encaminha `AsDriverSock`, de modo que `hio_fs::send_file` pode gravar diretamente no fluxo TLS.
- Negociação ALPN: `alpn_protocol` retorna o protocolo de aplicação selecionado no handshake; `h2` e `http/1.1` são armazenados em um marcador de um byte, que ainda pode ser lido após o offload para o kernel.
- Divisão full-duplex: `into_split_with` usa a closure fornecida pelo chamador para dividir a conexão em duas metades, uma de leitura e outra de gravação; os dois lados compartilham o mesmo estado TLS, cada direção tem um gate de núcleo único, e leitura e gravação podem avançar simultaneamente.

## Semântica após o offload para o kernel

Depois que a proteção dos registros é transferida para o kernel, o espaço de usuário deixa de analisar qualquer registro TLS, o que gera três diferenças:

- Se o transporte não oferecer suporte à mensagem de controle `TLS_GET_RECORD_TYPE` (cmsg de `recvmsg`), os registros de controle posteriores ao handshake (como `NewSessionTicket` do TLS 1.3 e `close_notify`) farão com que a leitura no kernel falhe com `EIO`, em vez de serem retornados como texto simples. Em servidores com offload, se o par usar `recv`/`read` comuns para leitura, deve-se definir `send_tls13_tickets = 0`.
- O kernel não consegue enviar `close_notify` por iniciativa própria, portanto o `shutdown` após o offload realiza apenas um fechamento parcial de TCP.
- KeyUpdate e o cache de tickets de sessão são liberados junto com a máquina de estados em espaço de usuário e deixam de ser mantidos após o offload.

## Estrutura dos módulos

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e o driver da máquina de estados.
- `src/ktls.rs`: conversão de chaves de tráfego para `KtlsKey` implementada inteiramente em Rust, além da detecção do protocolo de camada superior `tls` no kernel Linux.
- `src/error.rs`: `TlsError` e seu mapeamento para `io::Error`.
- `examples/tls_echo.rs`: demonstração completa de handshake, eco e encerramento.

## Uso

O cliente usa `TlsConnector::connect`, e o servidor usa `TlsAcceptor::accept`. Ambos aceitam qualquer fluxo que implemente `TlsIo` e podem compartilhar o mesmo `BufPool`.

Para ativar o offload para o kernel, primeiro habilite a extração de chaves e depois ative o recurso `ktls` na compilação para Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Depois de definir `alpn_protocols` na configuração do rustls, o resultado da negociação pode ser consultado assim que o handshake terminar:

```rust
let proto = tls.alpn_protocol();
```

## Divisão de leitura e gravação

Após a conclusão do handshake, o `TlsStream` pode ser dividido em duas metades, permitindo que leitura e gravação avancem de forma independente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` aceita apenas um `FnOnce(S) -> (R, W)`, de modo que a camada TLS não depende de um tipo específico de soquete; qualquer closure capaz de dividir o transporte pode ser usada.

As duas metades compartilham o estado TLS e dois gates de núcleo único, um por direção: a leitura do texto cifrado ocupa apenas o gate de leitura, e o envio de registros ocupa apenas o gate de gravação; quando uma ponta aguarda a rede, a outra ainda pode enviar. Cada metade oferece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Depois da divisão, as consultas de ALPN são respondidas por um cache de um byte; protocolos diferentes de `h2` e `http/1.1` só são relatados pelo `TlsStream` antes da divisão.

O exemplo completo e executável a seguir corresponde a `examples/tls_echo.rs`:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
