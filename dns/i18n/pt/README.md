[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

A camada de resolução DNS do hio. Realiza consultas de nomes de domínio em um runtime assíncrono single-core, sem enviar chamadas síncronas e bloqueantes como `getaddrinfo` para uma thread pool. Os sockets vêm de [hio_net](https://docs.rs/hio_net) e o contrato de drivers de I/O de [hio_trait](https://docs.rs/hio_trait).

Os pacotes de consulta são escritos em um buffer de pilha fixo e as respostas são analisadas no próprio pacote; os resultados de resolução são armazenados em cache por TTL dentro do núcleo, e consultas concorrentes com o mesmo nome enviam apenas um pacote de rede. Domínios dual-stack resolvem `A` e `AAAA` em paralelo conforme a RFC 8305 e depois usam uma lista de endereços intercalados para a corrida de conexão.

## Características principais

- Codificação sem concatenação em heap: `encode_query` grava a pergunta em uma array de pilha de 512 bytes e `decode_reply` lê a resposta no local. Ponteiros compressos apenas permitem saltos estritamente para trás; o número de saltos, os limites do alvo e o comprimento do nome têm teto, e ponteiros circulares maliciosos resultam em `PointerLoop` ou `MalformedPkt`.
- Cache TTL compacto: LRU duplamente encadeado com limite fixo; slots são reutilizados de uma lista de livres e o cache não cresce mais após atingir o limite. Cada entrada registra um momento absoluto de expiração, e um gancho de reciclagem a 1 Hz remove as entradas expiradas.
- Mesclagem de consultas em andamento: consultas concorrentes com a mesma `(domínio, tipo)` compartilham um `Notify`; apenas o primeiro chamador acessa a rede e os demais leem o mesmo resultado após o despertar. Se o líder for cancelado, um resultado de tempo limite é publicado, evitando que os subsequentes fiquem suspensos indefinidamente.
- Corrida dual-stack: primeiro consulta `AAAA` e `A` simultaneamente; a família que tiver sucesso é usada imediatamente. Se `A` tiver sucesso primeiro, a outra família ganha 50 ms para se recuperar; se uma família falhar ou retornar vazia, a outra continua esperando até o próprio tempo limite, sem desistir prematuramente por falha de uma família. Na conexão, os endereços são alternados entre IPv6 e IPv4, com tentativas a intervalos de 250 ms; se a única tentativa em andamento falhar, o próximo endereço é iniciado imediatamente, e a primeira conexão bem-sucedida cancela todas as tarefas perdedoras e recicla seus sockets.
- Dois caminhos (UDP e TCP): respostas normais usam UDP; com o recurso `tcp` habilitado e o driver implementando `TcpDriver`, respostas com a flag de truncamento são automaticamente convertidas para uma consulta TCP com prefixo de comprimento de dois bytes.
- Configuração do sistema: `load_system_cfg` lê `/etc/resolv.conf` e `/etc/hosts`. Na ausência de arquivos, recua para `127.0.0.1:53` e uma tabela de hosts vazia; o comportamento é consistente em ambientes de sandbox e Miri.

## Estrutura de módulos

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` e proteção contra ponteiros compressos.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` e `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabela de slots LRU e mesclagem de consultas em andamento.
- `src/resolver.rs`: `Resolver`, responsável pela tabela de hosts, cache, consultas UDP e fallback TCP.
- `src/eyeball.rs`: intercalamento de endereços, corrida de resolução dual-stack e corrida de conexão.
- `examples/dns_resolve.rs`: demonstração completa de resolução, intercalamento de endereços e corrida.

## Exemplo de uso

O exemplo completo e executável a seguir corresponde a `examples/dns_resolve.rs`:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Interface de resolução

`Resolver::resolve` busca valores na ordem: tabela de hosts, cache TTL, mesclagem em andamento e consulta UDP, retornando a lista de endereços do tipo solicitado. Domínios são normalizados para minúsculas e o ponto final é removido; literais IP retornam a si mesmos.

`Resolver::resolve_auto` está disponível com o recurso `tcp` habilitado. Ele primeiro segue o mesmo caminho UDP; ao receber a flag de truncamento, passa automaticamente para uma consulta TCP e grava o resultado completo no mesmo cache.

`connect_happy` também resolve endereços dual-stack via `Resolver::resolve_auto`, portanto respostas UDP truncadas primeiro passam por TCP antes de entrar na corrida de conexão.

`Resolver::new` usa o relógio do sistema e o cache padrão; `Resolver::with_cache` aceita um cache personalizado, facilitando testes ou o compartilhamento de resultados existentes.

## Interface de codificação

`QType` representa `A` ou `AAAA`. `encode_query` grava uma consulta recursiva na array de 512 bytes do chamador e retorna o comprimento; `decode_reply` valida o número de transação, o bit de resposta e os ponteiros compressos, extraindo a flag de truncamento, o TTL mínimo e os registros de endereço.

## Interface de configuração

`DnsCfg` armazena a lista de servidores de nomes, a tabela de hosts, o tempo limite por tentativa e o número de rodadas de retry. O tempo limite padrão é 250 ms, com duas rodadas de retry.

`parse_resolv_conf` e `parse_host_file` são funções de análise de texto puro, sem acesso ao sistema de arquivos. `load_system_cfg` lê os arquivos da plataforma e preenche a configuração; na ausência de arquivos, mantém o servidor de loopback e a tabela de hosts vazia.

## Interface de cache

`DnsCache` usa `QueryKey` como chave para armazenar listas de endereços. `insert` grava com TTL em segundos, `get` lê e atualiza a ordem LRU, e `evict_expired` remove imediatamente entradas expiradas. Se o cache for criado já dentro do contexto do núcleo, um gancho de reciclagem a 1 Hz é registrado automaticamente.

## Interface de corrida

`interleave_addr_li` gera a lista de endereços-alvo alternando IPv6 e IPv4.

`race_resolve` resolve em paralelo as duas famílias de endereços; a família que chegar primeiro é usada imediatamente e a outra ganha 50 ms para se recuperar.

`race_connect` inicia tentativas de conexão uma a um com o intervalo dado; após o primeiro resultado bem-sucedido, as demais tarefas são canceladas.

`connect_happy` está disponível com o recurso `tcp` habilitado; combina resolução, intercalamento de endereços e corrida de conexão em uma única chamada, retornando o stream vencedor e o endereço da contraparte.
