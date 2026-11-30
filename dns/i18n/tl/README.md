[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS resolution layer ng hio. Nagpe-process ito ng domain query sa single-core async runtime, na hindi na ipinagpapasa ang `getaddrinfo` na synchronous blocking call sa thread pool. Ang mga socket ay galing sa [hio_net](https://docs.rs/hio_net), ang I/O driver contract ay galing sa [hio_trait](https://docs.rs/hio_trait).

Isinulat ang query packet sa fixed na stack buffer; ang response ay naipapares sa orihinal na packet. Ang resulta ng pag-parse ay naka-cache ayon sa TTL sa loob ng core, at ang mga concurrent query na magkaparehong pangalan ay isang beses lamang ang ipinadala na network packet. Ang dual-stack domain ay parallel na ipinapares ang `A` at `AAAA` ayon sa RFC 8305, at ginagaya ang connection gamit ang interleaved na listahan ng address.

## Mga Pangunahing Katangian

- Codec na walang heap concatenation: ang `encode_query` ay isinusulat ang question sa 512-byte na stack array, ang `decode_reply` ay binabasa ang response sa orihinal na lugar. Ang compressed pointer ay strict na backward jump lamang; may limit sa bilang ng jump, target boundary, at haba ng pangalan. Ang malicious loop pointer ay `PointerLoop` o `MalformedPkt` ang result.
- Compact na TTL cache: fixed-capacity na doubly-linked LRU, ang mga slot ay muling ginagamit mula sa free list; pagkatapos umabot ng limitasyon, hindi na lumalaki ang cache. Ang bawat entry ay narekor ang absolute expiry time; ang 1 Hz reclamation hook ang naglilinis ng mga expired entry.
- Coalescing ng in-flight query: ang mga concurrent query ng parehong `(domain, type)` ay nagbabahagi ng isang `Notify`; ang unang caller lamang ang nagnenegosasyon sa network, ang mga sumunod na caller ay nababasa ang iresult pagkatapos gisingin. Kapag na-cancel ang leader, pinapalabas din ang timeout result; hindi mag-permanently hang ang mga nagsunod.
- Dual-stack racing: sabay na tinatanong ang `AAAA` at `A`; ang family na unang matagumpay ay agad na ginagamit. Kapag unang matagumpay ang `A`, ang ibang family ay 50 millisecond na catch-up time ang nakuha; kapag may failure o empty ang isang family, ang ibang family ay naghihintay hanggang sa sarili niyang query timeout—hindi na-aaabot ang single-family failure. Sa pag-coonect, alternating ang IPv6 at IPv4; 250 millisecond ang interval bawat attempt. Kapag na-fail ang in-flight attempt, agad na inilalim ang next address; ang unang successful connection ay na-cancel ang lahat ng kalahating task at inu-recycle ang kanilang socket.
- Dalawang path na UDP at TCP: ang normal na response ay via UDP; kapag naka-enable ang `tcp` feature at ang driver ay may `TcpDriver` implementation, ang response na may truncation flag ay awtomatikong nagiging TCP query na may two-byte length prefix.
- System configuration: ang `load_system_cfg` ay nababasa ang `/etc/resolv.conf` at `/etc/hosts`. Kapag walang file, fallback sa `127.0.0.1:53` at empty na host table; magkakapare-parehong behavior sa sandbox at Miri environment.

## Istruktura ng Module

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` at compressed pointer protection.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` at `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slot table at in-flight query coalescing.
- `src/resolver.rs`: `Resolver`—nangangasiwa sa host table, cache, UDP query, at TCP fallback.
- `src/eyeball.rs`: address interleaving, dual-stack resolution racing, at connection racing.
- `examples/dns_resolve.rs`: buong demo ng resolution, address interleaving, at racing.

## Mga Halimbawa ng Paggamit

Ang sumusunod na buo at maia-run na halimbawa ay korespond sa `examples/dns_resolve.rs`:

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

## Resolution Interface

Ang `Resolver::resolve` ay nakuha ang value sa susunod na sequence: host table, TTL cache, in-flight coalescing, UDP query—na nagbabalik ng address list ng hiniling na type. Ang domain name ay iipinapa-convert sa lowercase at alisin ang trailing dot; ang IP literal ay direkta ang sarili ang ibinalik.

Ang `Resolver::resolve_auto` ay available kapag naka-enable ang `tcp` feature. Unang pumasa sa iisang UDP path; pagkatapos natanggap ang truncation flag, awtomatikong nagiging TCP query, at inia-record ang complete result sa iisang cache.

Ang `connect_happy` ay parehong nagre-resolve ng dual-stack address via `Resolver::resolve_auto`, kaya ang truncated na UDP response ay unang kumumpleto sa TCP bago pumasok sa connection racing.

Ang `Resolver::new` ay gumagamit ng system clock at default cache; ang `Resolver::with_cache` ay tumatanggap ng custom cache—para sa testing o pag-share ng existing result.

## Codec Interface

Ang `QType` ay kumakatawan sa `A` o `AAAA`. Ang `encode_query` ay isinusulat ang isang recursive query sa 512-byte array ng caller at ibinalik ang length; ang `decode_reply` ay ina-verify ang transaction ID, response bits, at compressed pointer—na kumukuha ng truncation flag, minimum TTL, at address records.

## Configuration Interface

Ang `DnsCfg` ay naglilipat ng name server list, host table, single timeout, at retry rounds. Ang default timeout ay 250 millisecond; dalawang retry rounds.

Ang `parse_resolv_conf` at `parse_host_file` ay pure text parsing functions—hindi naka-access sa filesystem. Ang `load_system_cfg` ay nababasa ang platform files at nagpupuno sa configuration; kapag walang file, pinapanatili ang loopback server at empty host table.

## Cache Interface

Ang `DnsCache` ay naglilipat ng address list gamit ang `QueryKey` bilang key. Ang `insert` ay isinusulat sa second-level TTL; ang `get` ay nababasa at naa-refresh ang LRU order; ang `evict_expired` ay agad na naglilinis ng expired entries. Kapag gawa ang cache sa loob ng core context, awtomatikong naka-register ang 1 Hz reclamation hook.

## Racing Interface

Ang `interleave_addr_li` ay nag-gagawa ng target address list na alternating sa IPv6 at IPv4.

Ang `race_resolve` ay parallel na nagre-resolve ng two address families; ang unang dumating ay agad na ginagamit, ang ibang family ay 50 millisecond na catch-up time ang nakuha.

Ang `race_connect` ay isang-isang naglalakad ng connection attempts sa given interval; pagkatapos ang unang successful result na ibinalik, na-cancel ang remaining tasks.

Ang `connect_happy` ay available kapag naka-enable ang `tcp` feature—nagsasama ng resolution, address interleaving, at connection racing sa isang tawag, na ibinabalik ang winning stream at peer address.
