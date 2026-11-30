[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio ಯ DNS ರಿಸಲ್ಯೂಶನ್ ಪದರ. ಇದು ಏಕ-ಕೋರ್ ಅಸಿಂಕ್ ರನ್‌ಟೈಮ್‌ನಲ್ಲಿ ಡೊಮೇನ್ ನಮೂದನ್ನು ಪೂರ್ಣಗೊಳಿಸುತ್ತದೆ, ಇನ್ನು ಮುಂದೆ `getaddrinfo` ನಂತಹ ಸಿಂಕ್ ಖಂಡಿತ ಕರಾರುಗಳನ್ನು ಧ್ರೇಡ್ ಪೂಲ್‌ಗೆ ಎಸೆಯುವುದಿಲ್ಲ. ಸಾಕೆಟ್‌ಗಳು [hio_net](https://docs.rs/hio_net) ನಿಂದ, I/O ಡ್ರೈವರ್ ಸಮರ್ಪಕ [hio_trait](https://docs.rs/hio_trait) ನಿಂದ ಲಭ್ಯವಾಗುತ್ತದೆ.

ನಮೂದ ಪ್ಯಾಕೆಟ್‌ಗಳನ್ನು ಏಕ ನಿರ್ದಿಷ್ಟ ಸ್ಟ್ಯಾಕ್ ಬಫರ್‌ಗೆ ಬರೆಯಲಾಗುತ್ತದೆ, ಪ್ರತಿಕ್ರಿಯೆಯನ್ನು ಮೂಲ ಪ್ಯಾಕೆಟ್ ಮೇಲೆ ವಿಭಜಿಸಲಾಗುತ್ತದೆ; ವಿಭಜಿಸಿದ ಫಲಿತಾಂಶಗಳನ್ನು TTL ಪ್ರಕಾರ ಕೋರ್‌ನಲ್ಲಿ ಕ್ಯಾಶ್ ಮಾಡಲಾಗುತ್ತದೆ, ಒಂದೇ ಹೆಸರಿನ ಸಮಾನಾಂತರ ನಮೂದಗಳು ನೆಟ್‌ವರ್ಕ್ ಪ್ಯಾಕೆಟ್‌ಗಳನ್ನು ಒಮ್ಮೆ ಮಾತ್ರ ಕಳುಹಿಸುತ್ತವೆ. ದ್ವಿ-ಸ್ಟ್ಯಾಕ್ ಡೊಮೇನ್‌ಗಳನ್ನು RFC 8305 ಪ್ರಕಾರ `A` ಮತ್ತು `AAAA` ಅನ್ನು ಸಮಾನಾಂತರವಾಗಿ ವಿಭಜಿಸಲಾಗುತ್ತದೆ, ನಂತರ ಸಮನ್ವಯಿಸಿದ ವಿಳಾಸ ಪಟ್ಟಿ ಮೂಲಕ ಸಂಪರ್ಕ ಸ್ಥಾಪನೆಗೆ ಪಂದ್ಯ ನಡೆಸಲಾಗುತ್ತದೆ.

## ಮುಖ್ಯ ಲಕ್ಷಣಗಳು

- ಹೀಪ್ ಸಂಯೋಜನೆ ಇಲ್ಲದ ಎಂಕೋಡಿಂಗ್/ಡೀಕೋಡಿಂಗ್: `encode_query` ಪ್ರಶ್ನೆಯನ್ನು 512 ಬೈಟ್ ಸ್ಟ್ಯಾಕ್ ಅರೇಗೆ ಬರೆಯುತ್ತದೆ, `decode_reply` ಸ್ಥಾನದಲ್ಲಿ ಪ್ರತಿಕ್ರಿಯೆಯನ್ನು ಓದುತ್ತದೆ. ಕ್ಕಂಪ್ರೆಸ್ಡ್ ಪಾಯಿಂಟರ್‌ಗಳು ಕೇವಲ ಕಠಿಣ ವಾಲಿಕ್ ಛಾರ್ಜ್ ಅನ್ನು ಅನುಮತಿರುತ್ತವೆ; ಛಾರ್ಜ್ ಸಂಖ್ಯೆ, ಲಕ್ಷ್ಯ ಮಿತಿ ಮತ್ತು ಹೆಸರು ಉದ್ದಕ್ಕೆ ಗರಿಷ್ಠ ಮಿತಿಗಳಿವೆ, ದುರುದ್ದೇಶದ ಸರ್ಕ್ಯುಲರ್ ಪಾಯಿಂಟರ್‌ಗಳಿಗೆ `PointerLoop` ಅಥವಾ `MalformedPkt` ಸಿಗುತ್ತದೆ.
- ಸಂಕುಚಿತ TTL ಕ್ಯಾಶ್: ನಿರ್ದಿಷ್ಟ ಮಿತಿಯೊಂದಿಗೆ ದ್ವಿ-ಜಡೆ LRU, ಸ್ಲಾಟ್‌ಗಳನ್ನು ಖಾಲಿ ಲಿಂಕಡ್ ಲಿಸ್ಟ್‌ನಿಂದ ಮರುಬಳಕೆ ಮಾಡಲಾಗುತ್ತದೆ, ಕ್ಯಾಶ್ ಮಿತಿ ತಲುಪಿದ ನಂತರ ಏರಿಕೆಯಾಗುವುದಿಲ್ಲ. ಪ್ರತಿ ಎಂಟ್ರಿ ಸಾಮಾನ್ಯ ಮೇಲ್ಮುಚ್ಚು ಕ್ಷಣವನ್ನು ದಾಖಲಿಸುತ್ತದೆ, 1 Hz ಮುಟ್ಟುಗೋಪುರ ಹುಕ್ ಎಂಟ್ರಿಗಳನ್ನು ತೆಗೆದುಹಾಕುತ್ತದೆ.
- ಚಲಿಸುತ್ತಿರುವ ನಮೂದ ಸಂಯೋಜನೆ: ಒಂದೇ `(ಡೊಮೇನ್, ಪ್ರಕಾರ)` ನ ಸಮಾನಾಂತರ ನಮೂದಗಳು ಒಂದೇ `Notify` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ, ಮೊದಲ ಕರಾರು ಮಾತ್ರ ನೆಟ್‌ವರ್ಕ್‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ, ಅನುರೂಪ ಕರಾರುಗಳು ಎಚ್ಚರಗೊಂಡ ನಂತರ ಒಂದೇ ಫಲಿತಾಂಶವನ್ನು ಓದುತ್ತವೆ. ಲೀಡರ್ ರದ್ದುಗೊಂಡಾಗ ಟೈಮ್‌ಔಟ್ ಫಲಿತಾಂಶವನ್ನುಲೂ ಪ್ರಕಟಿಸಲಾಗುತ್ತದೆ, ನಂತರದ ಕರಾರುಗಳು ಶಾಶ್ವತವಾಗಿ ನಿಬ್ಬರಗೊಳ್ಳುವುದಿಲ್ಲ.
- ದ್ವಿ-ಸ್ಟ್ಯಾಕ್ ರೇಸಿಂಗ್: ಮೊದಲು `AAAA` ಮತ್ತು `A` ಅನ್ನು ಒಟ್ಟಿಗೆ ನಮೂದಿಸಲಾಗುತ್ತದೆ, ಯಶಸ್ವಿ ಗುಂಪು ತಕ್ಷಣ ಬಳಕೆಯಾಗುತ್ತದೆ; `A` ಮೊದಲು ಯಶಸ್ವಿಯಾದಾಗ ಇನ್ನೊಂದು ಗುಂಪಿಗೆ 50 ಮಿಲಿಸೆಕೆಂಡ್ ಚೇಡ್-ಅಪ್ ಸಮಯ ಲಭಿಸುತ್ತದೆ, ಒಂದು ಗುಂಪು ವಿಫಲ ಅಥವಾ ಖಾಲಿ ಆದಾಗ ಇನ್ನೊಂದು ತನ್ನ ನಮೂದ ಟೈಮ್‌ಔಟ್ ವರೆಗಿನಿಂದ ಕಾಯುತ್ತದೆ, ಒಂದೇ ಗುಂಪಿನ ವಿಫಲತೆಯಿಂದ ಆರಂಭಿಕ ವರ್ಗಾವಣೆ ಮಾಡುವುದಿಲ್ಲ. ಸಂಪರ್ಕ ಸ್ಥಾಪನೆಯಲ್ಲಿ IPv6, IPv4 ಪರ್ಯಾಯವಾಗಿ ಜೋಡಿಸಲಾಗುತ್ತದೆ, 250 ಮಿಲಿಸೆಕೆಂಡ್ ಅಂತರದಲ್ಲಿ ಪ್ರಯತ್ನಗಳು ಪ್ರಾರಂಭವಾಗುತ್ತವೆ; ಏಕೈಕ ಚಲಿಸುತ್ತಿರುವ ಪ್ರಯತ್ನ ವಿಫಲವಾದಾಗ ಮುಂದಿನ ವಿಳಾಸವನ್ನು ತಕ್ಷಣ ಪ್ರಾರಂಭಿಸಲಾಗುತ್ತದೆ, ಮೊದಲ ಯಶಸ್ವಿ ಸಂಪರ್ಕ ಎಲ್ಲಾ ಸೋತಿರುವ ಟಾಸ್ಕ್‌ಗಳನ್ನು ರದ್ದುಗೊಳಿಸಿ ಅವುಗಳ ಸಾಕೆಟ್‌ಗಳನ್ನು ಮರುಪ್ರಾಪ್ತಿ ಮಾಡುತ್ತದೆ.
- UDP ಮತ್ತು TCP ಎರಡು ಮಾರ್ಗಗಳು: ಸಾಮಾನ್ಯ ಪ್ರತಿಕ್ರಿಯೆಗಳು UDP ಮೂಲಕ ಹೋಗುತ್ತವೆ; `tcp` ಫೀಚರ್ ಅನ್ ಮಾಡಿ ಡ್ರೈವರ್ `TcpDriver` ಅನ್ನು ಅಳವಡಿಸಿರುವಾಗ, ಕಟ್-ಆಫ್ ಫ್ಲ್ಯಾಗ್‌ನೊಂದಿಗೆರುವ ಪ್ರತಿಕ್ರಿಯೆಗಳು ಸ್ವಯಂಕರಿಯವಾಗಿ ಎರಡು-ಬೈಟ್ ಉದ್ದ-ಪೂರ್ವಭಾಗದ TCP ನಮೂದಕ್ಕೆ ಬದಲಾಗುತ್ತವೆ.
- ಸಿಸ್ಟಮ್ ಸೆಟಪ್: `load_system_cfg` `/etc/resolv.conf` ಮತ್ತು `/etc/hosts` ಅನ್ನು ಓದುತ್ತದೆ. ಫೈಲ್ ಇಲ್ಲದಾಗ `127.0.0.1:53` ಮತ್ತು ಖಾಲಿ ಹೋಸ್ಟ್ ಟೇಬಲ್‌ಗೆ ಹಿಂತಿರುಗಲಾಗುತ್ತದೆ, ಸ್ಯಾಂಡ್‌ಬಾಕ್ಸ್ ಮತ್ತು Miri ಪರಿಸರದಲ್ಲಿ ವರ್ತನೆ ಒಂದೇ ಆಗಿರುತ್ತದೆ.

## ಮಾಡ್ಯೂಲ್ ರಚನೆ

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ಮತ್ತು ಕ್ಕಂಪ್ರೆಷನ್ ಪಾಯಿಂಟರ್ ರಕ್ಷಣೆ.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ಮತ್ತು `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU ಸ್ಲಾಟ್ ಟೇಬಲ್ ಮತ್ತು ಚಲಿಸುತ್ತಿರುವ ನಮೂದ ಸಂಯೋಜನೆ.
- `src/resolver.rs`: `Resolver`, ಹೋಸ್ಟ್ ಟೇಬಲ್, ಕ್ಯಾಶ್, UDP ನಮೂದ ಮತ್ತು TCP ಫಾಲ್‌ಬ್ಯಾಕ್‌ನ ಜವಾಬ್ದಾರಿ.
- `src/eyeball.rs`: ವಿಳಾಸ ಸಮನ್ವಯ, ದ್ವಿ-ಸ್ಟ್ಯಾಕ್ ರಿಸಲ್ಯೂಶನ್ ರೇಸಿಂಗ್ ಮತ್ತು ಸಂಪರ್ಕ ರೇಸಿಂಗ್.
- `examples/dns_resolve.rs`: ಪೂರ್ಣ ರಿಸಲ್ಯೂಶನ್, ವಿಳಾಸ ಸಮನ್ವಯ ಮತ್ತು ರೇಸಿಂಗ್ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ ಉದಾಹರಣೆಗಳು

ನೀಚ್ಚಿನ ಪೂರ್ಣ ರನ್-ಹಿಸಬಹುದಾದ ಉದಾಹರಣೆ `examples/dns_resolve.rs` ಗೆ ಸಹಾಯಕ:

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

## ರಿಸಲ್ಯೂಶನ್ ಇಂಟರ್‌ಫೇಸ್

`Resolver::resolve` ಹೋಸ್ಟ್ ಟೇಬಲ್, TTL ಕ್ಯಾಶ್, ಚಲಿಸುತ್ತಿರುವ ಸಂಯೋಜನೆ, UDP ನಮೂದ ಕ್ರಮದಲ್ಲಿ ಮೌಲ್ಯವನ್ನು ಪಡೆಯುತ್ತದೆ, ಕೇಳಿದ ಪ್ರಕಾರದ ವಿಳಾಸ ಪಟ್ಟಿಯನ್ನು ದೊರಕಿಸುತ್ತದೆ. ಡೊಮೇನ್ ಅನ್ನು ಒಮ್ಮೆಗೆ ಕಡಿಮೆ ಅಕ್ಷರಕ್ಕೆ ಪರಿವರ್ತಿಸಿ ಕೊನೆಯ ಬಿಂದುವನ್ನು ತೆಗೆದುಹಾಕಲಾಗುತ್ತದೆ; IP ಲಿಟೆರಲ್‌ಗಳು ನೇರವಾಗಿ ತಮ್ಮನ್ನೇ ದೊರಕಿಸುತ್ತವೆ.

`Resolver::resolve_auto` `tcp` ಫೀಚರ್ ಅನ್ ಮಾಡಿದ್ದಾಗ ಲಭ್ಯ. ಇದು ಮೊದಲು ಒಂದೇ UDP ಮಾರ್ಗವನ್ನು ಕೊಂಡು ಹೋಗುತ್ತದೆ, ಕಟ್-ಆಫ್ ಫ್ಲ್ಯಾಗ್ ಪಡೆದ ನಂತರ ಸ್ವಯಂಕರಿಯವಾಗಿ TCP ನಮೂದಕ್ಕೆ ಬದಲಾಗುತ್ತದೆ, ಮತ್ತು ಪೂರ್ಣ ಫಲಿತಾಂಶವನ್ನು ಅದೇ ಕ್ಯಾಶ್‌ಗೆ ಬರೆಯುತ್ತದೆ.

`connect_happy` ತಾನೂ `Resolver::resolve_auto` ಮೂಲಕ ದ್ವಿ-ಸ್ಟ್ಯಾಕ್ ವಿಳಾಸಗಳನ್ನು ವಿಭಜಿಸುವುದರಿಂದ, ಕಟ್-ಆಫ್ UDP ಪ್ರತಿಕ್ರಿಯೆಗಳ ಮೊದಲು TCP ಮೂಲಕ ಪೂರ್ಣಗೊಳಿಸಲಾಗುತ್ತದೆ, ನಂತರ ಸಂಪರ್ಕ ರೇಸಿಂಗ್‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ.

`Resolver::new` ಸಿಸ್ಟಮ್ ಗಡಿಯಾರ ಮತ್ತು ಡೀಫಾಲ್ಟ್ ಕ್ಯಾಶ್ ಬಳಸುತ್ತದೆ; `Resolver::with_cache` ಸ್ವಂತ ಕ್ಯಾಶ್ ಅನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ, ಪರೀಕ್ಷೆ ಅಥವಾ ಅಸ್ತಿತ್ವದ ಫಲಿತಾಂಶಗಳ ಹಂಚಿಕೆಗೆ ಸುಲಭ.

## ಎಂಕೋಡ್/ಡೀಕೋಡ್ ಇಂಟರ್‌ಫೇಸ್

`QType` `A` ಅಥವಾ `AAAA` ಅನ್ನು ಸೂಚಿಸುತ್ತದೆ. `encode_query` ಕರಾರು ಪಕ್ಷದ 512 ಬೈಟ್ ಅರೇಯಲ್ಲಿ ಒಂದು ರಿಕರ್ಸಿವ್ ನಮೂದವನ್ನು ಬರೆದು ಉದ್ದವನ್ನು ದೊರಕಿಸುತ್ತದೆ; `decode_reply` ಟ್ರಾನ್ಸಾಕ್ಷನ್ ಸಂಖ್ಯೆ, ಪ್ರತಿಕ್ರಿಯಾ ಫ್ಲ್ಯಾಗ್ ಮತ್ತು ಕ್ಕಂಪ್ರೆಷನ್ ಪಾಯಿಂಟರ್‌ಗಳನ್ನು ಪರಿಶೀಲಿಸುತ್ತದೆ, ಕಟ್-ಆಫ್ ಫ್ಲ್ಯಾಗ್, ಕನಿಷ್ಠ TTL ಮತ್ತು ವಿಳಾಸ ಡಿಜಿಟ್‌ಗಳನ್ನು ಹೊರತೆಗೆಯುತ್ತದೆ.

## ಸೆಟಪ್ ಇಂಟರ್‌ಫೇಸ್

`DnsCfg` ನ್ಯಾಮ್‌ಸರ್ವರ್ ಪಟ್ಟಿ, ಹೋಸ್ಟ್ ಟೇಬಲ್, ಏಕ ಟೈಮ್‌ಔಟ್ ಮತ್ತು ಪುನಃಪ್ರಯತ್ನ ಸುತ್ತುಗಳನ್ನು ಉಳಿಸುತ್ತದೆ. ಡೀಫಾಲ್ಟ್ ಟೈಮ್‌ಔಟ್ 250 ಮಿಲಿಸೆಕೆಂಡ್, ಪುನಃಪ್ರಯತ್ನ ಎರಡು ಸುತ್ತುಗಳು.

`parse_resolv_conf` ಮತ್ತು `parse_host_file` ಶುದ್ಧ ಟೆಕ್ಸ್ಟ್ ಪಾರ್ಸಿಂಗ್ ಫಂಕ್ಷನ್‌ಗಳು, ಫೈಲ್ ಸಿಸ್ಟಮ್‌ಗೆ ಪ್ರವೇಶಿಸುವುದಿಲ್ಲ. `load_system_cfg` ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಫೈಲ್‌ಗಳನ್ನು ಓದುಕೆರಡು ಸೆಟಪ್‌ಗೆ ತುಂಬುತ್ತದೆ; ಫೈಲ್ ಇಲ್ಲದಾಗ ಲೂಪ್‌ಬ್ಯಾಕ್ ಸರ್ವರ್ ಮತ್ತು ಖಾಲಿ ಹೋಸ್ಟ್ ಟೇಬಲ್ ಉಳಿಯುತ್ತದೆ.

## ಕ್ಯಾಶ್ ಇಂಟರ್‌ಫೇಸ್

`DnsCache` `QueryKey` ಅನ್ನು ಕೀವಾಗಿ ವಿಳಾಸ ಪಟ್ಟಿಯನ್ನು ಉಳಿಸುತ್ತದೆ. `insert` ಸೆಕೆಂಡ್-ಆಧಾರಿತ TTL ನಲ್ಲಿ ಬರೆಯುತ್ತದೆ, `get` ಓದಿ LRU ಕ್ರಮವನ್ನು ಅಪ್‌ಡೇಟ್ ಮಾಡುತ್ತದೆ, `evict_expired` ತಕ್ಷಣ ಮೇಲ್ಮುಚ್ಚು ಎಂಟ್ರಿಗಳನ್ನು ತೆಗೆದುಹಾಕುತ್ತದೆ. ಕ್ಯಾಶ್ ರಚಿಸುವಾಗ ಏಕ ಕೋರ್ ಸಂದರ್ಭದಲ್ಲಿ ಹಾಗಾಗಿದ್ದರೆ, 1 Hz ಮುಟ್ಟುಗೋಪುರ ಹುಕ್‌ನು ಸ್ವಯಂಕರಿಯವಾಗಿ ನಮೂದಿಸಲಾಗುತ್ತದೆ.

## ರೇಸಿಂಗ್ ಇಂಟರ್‌ಫೇಸ್

`interleave_addr_li` IPv6, IPv4 ಪರ್ಯಾಯವಾಗಿ ಲಕ್ಷ್ಯ ವಿಳಾಸ ಪಟ್ಟಿಯನ್ನು ಉತ್ಪಾದಿಸುತ್ತದೆ.

`race_resolve` ಎರಡು ಗುಂಪುಗಳ ವಿಳಾಸಗಳನ್ನು ಸಮಾನಾಂತರವಾಗಿ ವಿಭಜಿಸುತ್ತದೆ, ಮೊದಲು ತಲುಪಿದ ಗುಂಪು ತಕ್ಷಣ ಬಳಕೆಯಾಗುತ್ತದೆ, ಇನ್ನೊಂದು ಗುಂಪಿಗೆ 50 ಮಿಲಿಸೆಕೆಂಡ್ ಚೇಡ್-ಅಪ್ ಸಮಯ ಲಭಿಸುತ್ತದೆ.

`race_connect` ನಿರ್ದಿಷ್ಟ ಅಂತರದಲ್ಲಿ ಪ್ರತಿ ಸಂಪರ್ಕ ಪ್ರಯತ್ನವನ್ನು ಕ್ರಮದಿಂದ ಪ್ರಾರಂಭಿಸುತ್ತದೆ, ಮೊದಲ ಯಶಸ್ವಿ ಫಲಿತಾಂಶದ ನಂತರ ಉಳಿದ ಟಾಸ್ಕ್‌ಗಳನ್ನು ರದ್ದುಗೊಳಿಸುತ್ತದೆ.

`connect_happy` `tcp` ಫೀಚರ್ ಅನ್ ಮಾಡಿದ್ದಾಗ ಲಭ್ಯ, ವಿಭಜನೆ, ವಿಳಾಸ ಸಮನ್ವಯ ಮತ್ತು ಸಂಪರ್ಕ ರೇಸಿಂಗ್ ಅನ್ನು ಒಂದು ಕರಾರಿನಲ್ಲಿ ಸಂಯೋಜಿಸಿ, ಜಯಿಸಿದ ಸ್ಟ್ರೀಮ್ ಮತ್ತು ಪೂರ್ವಪಕ್ಷ ವಿಳಾಸವನ್ನು ದೊರಕಿಸುತ್ತದೆ.
