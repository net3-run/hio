[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Capa de resolución DNS de hio. Realiza consultas de dominio en un runtime asíncrono de núcleo único, sin delegar llamadas bloqueantes síncronas como `getaddrinfo` a un pool de hilos. Los sockets provienen de [hio_net](https://docs.rs/hio_net) y el contrato de drivers de E/S de [hio_trait](https://docs.rs/hio_trait).

Los paquetes de consulta se escriben en un buffer fijo de pila y las respuestas se analizan in situ sobre el paquete original; los resultados se cachean por TTL dentro del núcleo, de modo que las consultas concurrentes del mismo nombre solo emiten un paquete de red. Los dominos dual-stack se resuelven en paralelo `A` y `AAAA` según RFC 8305, y luego se intercalan listas de direcciones para competir en el establecimiento de la conexión.

## Características principales

- Codificación y descodificación sin concatenación en montón: `encode_query` escribe la pregunta en un array de pila de 512 bytes y `decode_reply` lee la respuesta in situ. Los punteros comprimidos solo permiten saltos estrictamente hacia atrás, con límites en número de saltos, fronteras de destino y longitud del nombre; un bucle de punteros malicioso produce `PointerLoop` o `MalformedPkt`.
- Caché TTL compacta: LRU doblemente enlazada con capacidad fija; los slots se reutilizan desde una lista de libres y la caché deja de crecer al alcanzar el límite. Cada entrada registra un momento absoluto de expiración y un gancho de limpieza a 1 Hz elimina las caducadas.
- Fusión de consultas en vuelo: las consultas concurrentes de un mismo `(dominio, tipo)` comparten un `Notify`; solo el primer llamante accede a la red y los demás leen el mismo resultado al ser despertados. Si el líder se cancela, se publica un resultado de tiempo agotado para que los llegados tarde no queden colgados de forma permanente.
- Carrera dual-stack: se consultan `AAAA` y `A` simultáneamente; la familia que triunfa primero se usa de inmediato. Si `A` triunfa primero, la otra familia dispone de 50 ms de tiempo de recuperación. Si una familia falla o está vacía, la otra sigue esperando hasta su propio tiempo agotado; no se abandona prematuramente por un fallo de una sola familia. Al conectar, las direcciones se ordenan intercalando IPv6 e IPv4, con intentos arrancados a intervalos de 250 ms; si el único intento en vuelo falla, se arranca de inmediato la siguiente dirección, y la primera conexión exitosa cancela todas las tareas perdedoras y recupera sus sockets.
- Dos rutas, UDP y TCP: las respuestas normales van por UDP; cuando el rasgo `tcp` está activado y el driver implementa `TcpDriver`, las respuestas con bandera de truncado se convierten automáticamente en una consulta TCP con prefijo de longitud de dos bytes.
- Configuración del sistema: `load_system_cfg` lee `/etc/resolv.conf` y `/etc/hosts`. Si los archivos no existen, se recurre a `127.0.0.1:53` y una tabla de hosts vacía; el comportamiento es consistente en entornos de sandbox y Miri.

## Estructura de módulos

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` y la protección contra punteros comprimidos.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` y `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, la tabla de slots LRU y la fusión de consultas en vuelo.
- `src/resolver.rs`: `Resolver`, responsable de la tabla de hosts, la caché, las consultas UDP y el reintento por TCP.
- `src/eyeball.rs`: intercalado de direcciones, carrera de resolución dual-stack y carrera de conexión.
- `examples/dns_resolve.rs`: demostración completa de resolución, intercalado de direcciones y carrera.

## Ejemplo de uso

El siguiente ejemplo completo y ejecutable corresponde a `examples/dns_resolve.rs`:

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

## Interfaz de resolución

`Resolver::resolve` obtiene el valor en el orden tabla de hosts → caché TTL → fusión en vuelo → consulta UDP, y devuelve la lista de direcciones del tipo solicitado. Los dominos se normalizan a minúsculas y se elimina el punto final; los literales de IP se devuelven tal cual.

`Resolver::resolve_auto` está disponible cuando el rasgo `tcp` está activado. Primero recorre la misma ruta UDP; al recibir una bandera de truncado cambia automáticamente a una consulta TCP y escribe el resultado completo en la misma caché.

`connect_happy` también resuelve direcciones dual-stack a través de `Resolver::resolve_auto`, por lo que una respuesta UDP truncada se completa primero por TCP antes de entrar en la carrera de conexión.

`Resolver::new` usa el reloj del sistema y la caché predeterminada; `Resolver::with_cache` acepta una caché personalizada, útil para pruebas o para compartir resultados existentes.

## Interfaz de codificación y descodificación

`QType` representa `A` o `AAAA`. `encode_query` escribe una consulta recursiva en el array de 512 bytes del llamante y devuelve la longitud; `decode_reply` valida el número de transacción, el bit de respuesta y los punteros comprimidos, y extrae la bandera de truncado, el TTL mínimo y los registros de dirección.

## Interfaz de configuración

`DnsCfg` guarda la lista de servidores de nombres, la tabla de hosts, el tiempo agotado por consulta y el número de rondas de reintento. El tiempo agotado predeterminado es de 250 ms con dos rondas de reintento.

`parse_resolv_conf` y `parse_host_file` son funciones de análisis de texto plano que no acceden al sistema de archivos. `load_system_cfg` lee los archivos de la plataforma y los volca en la configuración; si no existen, se conservan el servidor de bucle y la tabla de hosts vacía.

## Interfaz de caché

`DnsCache` almacena listas de direcciones con `QueryKey` como clave. `insert` escribe con TTL a nivel de segundos, `get` lee y actualiza el orden LRU, y `evict_expired` limpia de inmediato las entradas caducadas. Si la caché se crea cuando ya se está en un contexto de núcleo, se registra automáticamente un gancho de limpieza a 1 Hz.

## Interfaz de carrera

`interleave_addr_li` genera una lista de direcciones objetivo intercalando IPv6 e IPv4.

`race_resolve` resuelve en paralelo las dos familias de direcciones; la familia que llega primero se usa de inmediato y la otra dispone de 50 ms de tiempo de recuperación.

`race_connect` arranca intentos de conexión uno a uno con el intervalo indicado; cuando se devuelve el primer resultado exitoso, se cancelan las demás tareas.

`connect_happy` está disponible cuando el rasgo `tcp` está activado; compone resolución, intercalado de direcciones y carrera de conexión en una sola llamada y devuelve el flujo ganador junto con la dirección del extremo remoto.
