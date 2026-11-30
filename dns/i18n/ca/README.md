[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Capa de resolució DNS de hio. Realitza les consultes de domini dins d'un runtime asincrònic mononucleat, de manera que ja no s'abocen a un pool de fils crides de bloqueig síncron com `getaddrinfo`. Els sockets provenen de [hio_net](https://docs.rs/hio_net), i el contracte del conductor de transmissió prové de [hio_trait](https://docs.rs/hio_trait).

Els missatges de consulta s'escriuen en un tampó de pila fix, i les respostes es desxifren sobre el missatge original; els resultats es guarden en memòria cau dins del nucli segons el TTL, i les consultes simultànies amb el mateix nom només generen un missatge de xarxa. Els dominis de doble pila es resolten en paral·lel per a `A` i `AAAA` segons el RFC 8305, i després es fa una cursa de connexió amb una llista d'adreces entrellaçada.

## Característiques principals

- Codificació i decodificació sense concatenació en memòria dinàmica: `encode_query` escriu la pregunta en un tauler de pila de 512 bytes, i `decode_reply` llegeix la resposta in situ. Els punters comprimits només permeten salts estrictament cap enrere; el nombre de salts, els límits de la destinació i la longitud del nom tenen un màxim, i els punters circulars maliciosos donaran `PointerLoop` o `MalformedPkt`.
- Memòria cau TTL compacta: LRU de doble llista amb límit fix; les esquitxes es reutilitzen d'una llista de lliures, i la memòria cau no creix un cop arriba al límit. Cada entrada registra el moment absolut de caducitat, i un ganxó de recollida a 1 Hz neteja les entrades caduques.
- Fusion de consultes en curs: les consultes simultànies amb el mateix `(domini, tipus)` comparteixen un `Notify`; només el primer cridador accedeix a la xarxa, i els altres cridadors, un cop desperts, llegeixen el mateix resultat. Quan el líder s'interromp, també es publica un resultat de temps d'espera excedit, de manera que els arribats posteriorment no queden suspesos indefinidament.
- Cursa de doble pila: primer es consulta simultàniament `AAAA` i `A`; la família que triomfa s'usa immediatament; quan `A` triomfa primer, l'altra família rep 50 mil·lisegons per recuperar-se; quan una família falla o és buida, l'altra continua esperant fins al seu propi temps d'espera de consulta i no abandona prematurament per una fallada d'una sola família. A l'establir la connexió, les adreces s'ordenen alternant IPv6 i IPv4, i s'initien les proves a intervals de 250 mil·lisegons; quan l'única prova en curs falla, s'initia immediatament la següent adreça; la primera connexió exitosa cancel·la totes les tasques perdedores i recupera els seus sockets.
- Dos camins, UDP i TCP: les respostes ordinàries van per UDP; quan s'activa la característica `tcp` i el conductor implementa `TcpDriver`, les respostes amb el senyal de truncament es canvien automàticament a consultes TCP amb prefix de longitud de dos bytes.
- Configuració del sistema: `load_system_cfg` llegeix `/etc/resolv.conf` i `/etc/hosts`. Quan els fitxers no existeixen, es recorre a `127.0.0.1:53` i una taula de hosts buida; el comportament es manté coherent en entorns de sandera i Miri.

## Estructura de mòduls

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` i protecció davant punters comprimits.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` i `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, taula d'esquitxes LRU i fusion de consultes en curs.
- `src/resolver.rs`: `Resolver`, encarregat de la taula de hosts, la memòria cau, les consultes UDP i el repliegament a TCP.
- `src/eyeball.rs`: entrellaçament d'adreces, cursa de resolució de doble pila i cursa de connexió.
- `examples/dns_resolve.rs`: demostració completa de resolució, entrellaçament d'adreces i cursa.

## Exemples d'ús

L'exemple complet i executable que segueix correspon a `examples/dns_resolve.rs`:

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

## Interfície de resolució

`Resolver::resolve` obté el valor seguint l'ordre: taula de hosts, memòria cau TTL, fusion de consultes en curs, consulta UDP, i retorna la llista d'adreces del tipus sol·licitat. Els dominis es converteixen uniformament a minúscules i se'n elimina el punt final; els literals IP es retornen tal qual.

`Resolver::resolve_auto` està disponible quan s'activa la característica `tcp`. Primer segueix el mateix camí UDP, i un cop rep el senyal de truncament, canvia automàticament a una consulta TCP i escriu el resultat complet a la mateixa memòria cau.

`connect_happy` també resol adreces de doble pila mitjançant `Resolver::resolve_auto`, de manera que les respostes UDP truncades primer es complementen per TCP abans d'entrar a la cursa de connexió.

`Resolver::new` utilitza l'rellotge del sistema i la memòria cau per defecte; `Resolver::with_cache` accepta una memòria cau personalitzada, cosa que facilita les proves o compartir resultats existents.

## Interfície de codificació i decodificació

`QType` representa `A` o `AAAA`. `encode_query` escriu una consulta recursiva en un tauler de 512 bytes del cridador i retorna la longitud; `decode_reply` valida el número de transacció, els bits de resposta i els punters comprimits, i extreu el senyal de truncament, el TTL mínim i els registres d'adreces.

## Interfície de configuració

`DnsCfg` desa la llista de servidors de noms, la taula de hosts, el temps d'espera d'una sola vegada i el nombre de rondes de reintent. El temps d'espera per defecte és de 250 mil·lisegons, amb dues rondes de reintent.

`parse_resolv_conf` i `parse_host_file` són funcions de desxifratge de text pur que no accedeixen al sistema de fitxers. `load_system_cfg` llegeix els fitxers de la plataforma i omple la configuració; quan els fitxers no existeixen, es manté el servidor de bucle i una taula de hosts buida.

## Interfície de memòria cau

`DnsCache` desa llistes d'adreces amb `QueryKey` com a clau. `insert` escriu segons un TTL en segons, `get` llegeix i actualitza l'ordre LRU, i `evict_expired` neteja de seguida les entrades caduques. Si en crear la memòria cau ja s'ha entrat en el context del nucli, es registra automàticament un ganxó de recollida a 1 Hz.

## Interfície de cursa

`interleave_addr_li` genera la llista d'adreces de destí alternant IPv6 i IPv4.

`race_resolve` resol en paral·lel les dues famílies d'adreces; la família que arriba primer s'usa immediatament, i l'altra rep 50 mil·lisegons de marge per recuperar-se.

`race_connect` inicia les proves de connexió una a una amb l'interval donat; un cop es retorna el primer resultat exitos, es cancel·len les tasques restants.

`connect_happy` està disponible quan s'activa la característica `tcp`; combina resolució, entrellaçament d'adreces i cursa de connexió en una sola crida, i retorna el flux guanyador i l'adreça del extrem remot.
