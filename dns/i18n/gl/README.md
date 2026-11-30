[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

A capa de resolución de DNS de hio. Realiza consultas de nomes de dominio nun entorno de execución asíncrono dun só núcleo e xa non envía chamadas síncronas e bloqueantes como `getaddrinfo` a un grupo de fíos. Os sockets proveñen de [hio_net](https://docs.rs/hio_net) e o contrato dos controladores de envío e recepción, de [hio_trait](https://docs.rs/hio_trait)。

A mensaxe de consulta escríbese nun búfer fixo na pila e a resposta analízase sobre a mensaxe orixinal; os resultados da análise gárdanse na caché do núcleo segundo o TTL e as consultas concurrentes do mesmo nome só envían unha mensaxe de rede. Nos dominios de dobre pila, resólvense `A` e `AAAA` en paralelo segundo a RFC 8305 e despois iníciase unha carreira de conexión cunha lista de enderezos intercalados。

## Características principais

- Codificación e decodificación sen concatenación na memoria dinámica: `encode_query` escribe a pregunta nunha matriz de 512 bytes na pila e `decode_reply` le a resposta no propio lugar. Os punteiros de compresión só poden saltar estritamente cara a atrás; hai límites para o número de saltos, o destino e a lonxitude do nome, e os punteiros en bucle maliciosos producen `PointerLoop` ou `MalformedPkt`。
- Caché TTL compacta: unha LRU con lista dobremente enlazada e límite fixo; as posicións reutilízanse a partir da lista enlazada de espazos libres e a caché deixa de medrar cando alcanza o límite. Cada entrada rexistra o instante absoluto de caducidade e un hook de limpeza de 1 Hz elimina as entradas caducadas。
- Fusión de consultas en curso: as consultas concurrentes para o mesmo `(dominio, tipo)` comparten un `Notify`; só o primeiro chamador accede á rede e os demais len o mesmo resultado tras seren espertados. Cando se cancela o líder, tamén publica un resultado de tempo de espera esgotado, de modo que os chamadores posteriores non quedan bloqueados indefinidamente。
- Carreira de dobre pila: primeiro consúltanse simultaneamente `AAAA` e `A`, e a familia que ten éxito úsase inmediatamente. Se `A` ten éxito primeiro, a outra familia dispón de 50 milisegundos de marxe para alcanzala; se unha familia falla ou non devolve enderezos, a outra segue agardando ata que esgote o tempo de espera da súa propia consulta, sen abandonar anticipadamente polo fallo dunha soa familia. Ao establecer a conexión, os enderezos ordénanse alternando IPv6 e IPv4 e os intentos inícianse con intervalos de 250 milisegundos; se falla o único intento en curso, iníciase inmediatamente o seguinte enderezo, e a primeira conexión que se establece con éxito cancela todas as tarefas perdedoras e recupera os seus sockets。
- Dúas vías, UDP e TCP: as respostas normais van por UDP; cando se activa a funcionalidade `tcp` e o controlador implementa `TcpDriver`, as respostas coa marca de truncamento pasan automaticamente a unha consulta TCP cun prefixo de lonxitude de dous bytes。
- Configuración do sistema: `load_system_cfg` le `/etc/resolv.conf` e `/etc/hosts`. Se faltan os ficheiros, recórrese a `127.0.0.1:53` e a unha táboa de hosts baleira, e o comportamento mantense consistente en contornas illadas e ao executar con Miri。

## Estrutura dos módulos

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` e protección contra punteiros de compresión。
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` e `load_system_cfg`。
- `src/cache.rs`: `DnsCache`, `QueryKey`, táboa de posicións LRU e fusión de consultas en curso。
- `src/resolver.rs`: `Resolver`, que se encarga da táboa de hosts, a caché, as consultas UDP e o recurso a TCP。
- `src/eyeball.rs`: intercalación de enderezos, carreira de resolución de dobre pila e carreira de establecemento de conexións。
- `examples/dns_resolve.rs`: demostración completa da resolución, da intercalación de enderezos e das carreiras。

## Exemplo de uso

O seguinte exemplo completo e executable corresponde a `examples/dns_resolve.rs`:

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

## Interface de resolución

`Resolver::resolve` obtén o valor consultando, por esta orde, a táboa de hosts, a caché TTL, a fusión de consultas en curso e, por último, UDP, e devolve a lista de enderezos do tipo solicitado. Os nomes de dominio normalízanse pasándoos a minúsculas e eliminando o punto final; os literais IP devólvense directamente sen cambios。

`Resolver::resolve_auto` está dispoñible cando se activa a funcionalidade `tcp`. Primeiro segue a mesma vía UDP; tras recibir unha resposta coa marca de truncamento, cambia automaticamente a unha consulta TCP e escribe o resultado completo na mesma caché。

`connect_happy` tamén resolve os enderezos de dobre pila mediante `Resolver::resolve_auto`, polo que as respostas UDP truncadas complétanse primeiro mediante TCP antes de iniciar a carreira de conexión。

`Resolver::new` usa o reloxo do sistema e a caché predeterminada; `Resolver::with_cache` acepta unha caché personalizada, o que facilita as probas ou permite compartir resultados existentes。

## Interface de codificación e decodificación

`QType` representa `A` ou `AAAA`. `encode_query` escribe unha consulta recursiva na matriz de 512 bytes proporcionada polo chamador e devolve a lonxitude; `decode_reply` comproba o número de transacción, o bit de resposta e os punteiros de compresión, e extrae a marca de truncamento, o TTL mínimo e os rexistros de enderezos。

## Interface de configuración

`DnsCfg` garda a lista de servidores de nomes, a táboa de hosts, o tempo de espera de cada intento e o número de roldas de reintentos. O tempo de espera predeterminado é de 250 milisegundos, con dúas roldas de reintentos。

`parse_resolv_conf` e `parse_host_file` son funcións de análise de texto simple que non acceden ao sistema de ficheiros. `load_system_cfg` le os ficheiros da plataforma e carga os datos na configuración; se os ficheiros non existen, conserva o servidor de bucle local e a táboa de hosts baleira。

## Interface da caché

`DnsCache` garda listas de enderezos con `QueryKey` como chave. `insert` escribe cun TTL expresado en segundos, `get` le e actualiza a orde LRU, e `evict_expired` elimina inmediatamente as entradas caducadas. Se ao crear a caché xa se entrou no contexto do núcleo, rexístrase automaticamente un hook de limpeza de 1 Hz。

## Interface de carreiras

`interleave_addr_li` xera a lista de enderezos de destino alternando IPv6 e IPv4。

`race_resolve` resolve en paralelo os enderezos das dúas familias; a primeira en chegar úsase inmediatamente e a outra dispón de 50 milisegundos de marxe para alcanzala。

`race_connect` inicia intentos de conexión un a un co intervalo indicado; ao devolver o primeiro resultado con éxito, cancela as demais tarefas。

`connect_happy` está dispoñible cando se activa a funcionalidade `tcp`; combina a resolución, a intercalación de enderezos e a carreira de conexión nunha soa chamada, e devolve o fluxo vencedor e o enderezo do par。
