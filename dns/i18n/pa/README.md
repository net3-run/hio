[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio ਦੀ DNS ਰਿਜ਼ੋਲਿਊਸ਼ਨ ਪਰਤ। ਇਹ ਸਿੰਗਲ-ਕੋਰ ਐਸਿੰਕ੍ਰੋਨਸ ਰਨਟਾਈਮ ਵਿੱਚ ਡੋਮੇਨ ਨਾਮ ਪੁੱਛਗਿੱਛਾਂ ਪੂਰੀਆਂ ਕਰਦਾ ਹੈ, `getaddrinfo` ਵਰਗੇ ਸਿੰਕ੍ਰੋਨਸ ਬਲਾਕਿੰਗ ਕਾਲਾਂ ਨੂੰ ਥ੍ਰੈਡ ਪੂਲ ਵਿੱਚ ਪਾਉਣਾ ਬੰਦ। ਸਾਕੇਟ [hio_net](https://docs.rs/hio_net) ਤੋਂ ਆਉਂਦੇ ਹਨ, ਆਨ-ਆਫ ਡ੍ਰਾਈਵਰ ਸੰਕੈਤ [hio_trait](https://docs.rs/hio_trait) ਤੋਂ ਆਉਂਦਾ ਹੈ।

ਪੁੱਛਗਿੱਛ ਮੇਸੇਜ਼ ਨੂੰ ਨਿਰਧਾਰਿਤ ਸਟੈਕ ਬਫ਼ਰ ਵਿੱਚ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ, ਜਵਾਬ ਉਸੇ ਮੇਸੇਜ਼ ਉੱਤੇ ਡੀਕੋਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਡੀਕੋਡਿੰਗ ਨਤੀਜੇ TTL ਅਨੁਸਾਰ ਕੋਰ-ਅੰਦਰ ਕੈਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਇਸੇ ਨਾਮ ਦੀਆਂ ਸਮਾਂਤਰ ਪੁੱਛਗਿੱਛਾਂ ਵਿੱਚ ਸਿਰਫ਼ ਇੱਕ ਨੈੱਟਵਰਕ ਮੇਸੇਜ਼ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ। ਡੁਆਲ-ਸਟੈਕ ਡੋਮੇਨ RFC 8305 ਅਨੁਸਾਰ `A` ਅਤੇ `AAAA` ਦੀਆਂ ਪੁੱਛਗਿੱਛਾਂ ਸਮਾਂਤਰ ਢੰਗ ਨਾਲ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਫਿਰ ਬਦਲ-ਬਦਲ ਆਡਰੈਸ ਲਿਸਟ ਨਾਲ ਕਨੈਕਸ਼ਨ ਦੀ ਦੌੜ ਚਲਾਈ ਜਾਂਦੀ ਹੈ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਹੈਪ-ਸੰਯੋਜਨ-ਰਹਿਤ ਐਨਕੋਡਿੰਗ-ਡੀਕੋਡਿੰਗ: `encode_query` ਪੁੱਛਗਿੱਛ ਨੂੰ 512 ਬਾਈਟ ਸਟੈਕ ਐਰੇ ਵਿੱਚ ਲਿਖਦਾ ਹੈ, `decode_reply` ਜਵਾਬ ਨੂੰ ਉਸੇ ਥਾਂ ਪੜ੍ਹਦਾ ਹੈ। ਕੰਪ੍ਰੈਸ਼ਡ ਪਾਇੰਟਰ ਸਿਰਫ਼ ਸਖ਼ਤੀ ਨਾਲ ਪਿੱਛੇ ਵੱਲ ਜਿੱਪ ਦੀ ਇਜਾਜ਼ਤ ਦਿੰਦੇ ਹਨ; ਜਿੱਪਾਂ ਦੀ ਗਿਣਤੀ, ਟਾਰਗਟ ਬਾਊਂਡਰੀ ਅਤੇ ਨਾਮ ਦੀ ਲੰਬਾਈ - ਸਾਰਿਆਂ ਉੱਤੇ ਸੀਮਾਵਾਂ ਹਨ। ਮਾਲਿਸ਼ੀਅਸ ਲੂਪ ਪਾਇੰਟਰ ਨੂੰ `PointerLoop` ਜਾਂ `MalformedPkt` ਮਿਲਦਾ ਹੈ।
- ਕੰਪੈਕਟ TTL ਕੈਸ਼: ਨਿਰਧਾਰਿਤ ਸੀਮਾ ਵਾਲੀ ਡੁਐਲ-ਲਿੰਕ LRU, ਸਲਾਟ ਫ੍ਰੀ ਲਿਸਟ ਤੋਂ ਦੁਬਾਰਾ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਕੈਸ਼ ਸੀਮਾ ਤੱਕ ਪਹੁੰਚਣ ਤੋਂ ਬਾਅਦ ਵਾਧਾ ਨਹੀਂ ਹੁੰਦਾ। ਹਰ ਐਂਟਰੀ ਮੁੱਲ-ਵਿਆਜਾ ਅਵਸਾਦ ਸਮਾਂ ਰਿਕਾਰਡ ਕਰਦੀ ਹੈ, 1 Hz ਰੀਕਲੈਮ ਹੁੱਕ ਪੁਰਾਣੇ ਐਂਟਰੀਆਂ ਸਾਫ਼ ਕਰਦਾ ਹੈ।
- ਚੱਲਦੀਆਂ ਪੁੱਛਗਿੱਛਾਂ ਦਾ ਮਿਲਾਨ: ਇੱਕੋ `(ਡੋਮੇਨ, ਕਿਸਮ)` ਦੀਆਂ ਸਮਾਂਤਰ ਪੁੱਛਗਿੱਛਾਂ ਇੱਕ `Notify` ਸਾਂਝਾ ਕਰਦੀਆਂ ਹਨ, ਸਿਰਫ਼ ਪਹਿਲਾ ਕਾਲਰ ਨੈੱਟਵਰਕ ਦੀ ਸੇਵਾ ਕਰਦਾ ਹੈ, ਬਾਕੀ ਕਾਲਰ ਜਾਗਣ ਉੱਤੇ ਉਸੇ ਨਤੀਜੇ ਨੂੰ ਪੜ੍ਹਦੇ ਹਨ। ਲੀਡਰ ਰੱਦ ਕੀਤਾ ਜਾਣ ਉੱਤੇ ਵੀ ਟਾਈਮਆਊਟ ਨਤੀਜਾ ਪ੍ਰਕਾਸ਼ਿਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਬਾਅਦ ਵਿੱਚ ਆਉਣ ਵਾਲੇ ਹਮੇਸ਼ਾ ਲਈ ਟੰਗੇ ਨਹੀਂ ਰਹਿੰਦੇ।
- ਡੁਆਲ-ਸਟੈਕ ਰੇਸਿੰਗ: ਪਹਿਲਾਂ ਇੱਕੋ ਸਮੇਂ `AAAA` ਅਤੇ `A` ਦੀਆਂ ਪੁੱਛਗਿੱਛਾਂ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਕਾਮਯਾਬ ਪਰਿਵਾਰ ਤੁਰੰਤ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ; ਜੇ `A` ਪਹਿਲਾਂ ਕਾਮਯਾਬ ਹੋਵੇ ਤਾਂ ਦੂਜੇ ਪਰਿਵਾਰ ਨੂੰ 50 ਮਿਲੀਸਕਿੰਟ ਦਾ ਕੈਚ-ਅੱਪ ਸਮਾਂ ਮਿਲਦਾ ਹੈ, ਇੱਕ ਪਰਿਵਾਰ ਦੀ ਫ਼ੇਲਿਅਰ ਜਾਂ ਖਾਲੀ ਹੋਣ ਉੱਤੇ ਦੂਜਾ ਆਪਣੀ ਪੁੱਛਗਿੱਛ ਦੇ ਟਾਈਮਆਊਟ ਤੱਕ ਉਡੀਕਦਾ ਹੈ, ਇੱਕਲੇ ਪਰਿਵਾਰ ਦੀ ਫ਼ੇਲਿਅਰ ਕਾਰਨ ਅੱਗੋਂ ਛੱਡ ਨਹੀਂ ਦਿੱਤਾ ਜਾਂਦਾ। ਕਨੈਕਸ਼ਨ ਸਮੇਂ IPv6, IPv4 ਬਦਲ-ਬਦਲ ਕ੍ਰਮ ਵਿੱਚ, 250 ਮਿਲੀਸਕਿੰਟ ਦੇ ਅੰਤਰਾਲ ਨਾਲ ਪ੍ਰਯੋਗ ਚਲਾਏ ਜਾਂਦੇ ਹਨ; ਇੱਕੋਲਾ ਚੱਲਦਾ ਪ੍ਰਯੋਗ ਫ਼ੇਲ ਹੋਣ ਉੱਤੇ ਤੁਰੰਤ ਅਗਲਾ ਆਡਰੈਸ ਚਲਾਇਆ ਜਾਂਦਾ ਹੈ, ਪਹਿਲਾ ਕਾਮਯਾਬ ਕਨੈਕਸ਼ਨ ਬਾਕੀ ਸਾਰੇ ਹਾਰੇ ਟਾਸਕ ਰੱਦ ਕਰਦਾ ਹੈ ਅਤੇ ਉਨ੍ਹਾਂ ਦੇ ਸਾਕੇਟ ਪਾਸੇ ਕਰ ਲੈਂਦਾ ਹੈ।
- UDP ਅਤੇ TCP - ਦੋ ਰਾਹ: ਸਾਧਾਰਨ ਜਵਾਬ UDP ਰਾਹੀਂ ਜਾਂਦੇ ਹਨ; `tcp` ਫੀਚਰ ਚਾਲੂ ਹੋਣ ਅਤੇ ਡ੍ਰਾਈਵਰ `TcpDriver` ਲਾਗੂ ਕਰਨ ਉੱਤੇ, ਟ੍ਰੰਕੇਟੇਡ ਫਲੈਗ ਵਾਲੇ ਜਵਾਬ ਆਪਣੇ-ਆਪ ਦੋ-ਬਾਈਟ ਲੰਬਾਈ-ਪ੍ਰੀਫਿਕਸ ਵਾਲੇ TCP ਪੁੱਛਗਿੱਛ ਵਿੱਚ ਬਦਲ ਜਾਂਦੇ ਹਨ।
- ਸਿਸਟਮ ਕੰਫਿਗ: `load_system_cfg` `/etc/resolv.conf` ਅਤੇ `/etc/hosts` ਪੜ੍ਹਦਾ ਹੈ। ਫ਼ਾਈਲ ਦੀ ਘਾਟ ਸਮੇਂ `127.0.0.1:53` ਅਤੇ ਖਾਲੀ ਹੋਸਟ ਟੇਬਲ ਉੱਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, ਸੈਂਡਬਕਸ ਅਤੇ Miri ਮਾਹੌਲ ਵਿੱਚ ਵਿਵਹਾਰ ਇੱਕੋ ਜਿਹਾ ਰਹਿੰਦਾ ਹੈ।

## ਮੌਡਿਊਲ ਢਾਂਚਾ

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ਅਤੇ ਕੰਪ੍ਰੈਸ਼ਡ ਪਾਇੰਟਰ ਸੁਰੱਖਿਆ।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ਅਤੇ `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU ਸਲਾਟ ਟੇਬਲ ਅਤੇ ਚੱਲਦੀਆਂ ਪੁੱਛਗਿੱਛਾਂ ਦਾ ਮਿਲਾਨ।
- `src/resolver.rs`: `Resolver`, ਜੋ ਹੋਸਟ ਟੇਬਲ, ਕੈਸ਼, UDP ਪੁੱਛਗਿੱਛ ਅਤੇ TCP ਫਾਲਬੈਕ ਦੀ ਜ਼ਿੰਮੇਵਾਰੀ ਲੈਂਦਾ ਹੈ।
- `src/eyeball.rs`: ਆਡਰੈਸ ਇੰਟਰਲੀਵਿੰਗ, ਡੁਆਲ-ਸਟੈਕ ਰਿਜ਼ੋਲਿਊਸ਼ਨ ਰੇਸਿੰਗ ਅਤੇ ਕਨੈਕਸ਼ਨ ਰੇਸਿੰਗ।
- `examples/dns_resolve.rs`: ਪੂਰਾ ਪ੍ਰਦਰਸ਼ਨ - ਰਿਜ਼ੋਲਿਊਸ਼ਨ, ਆਡਰੈਸ ਇੰਟਰਲੀਵਿੰਗ ਅਤੇ ਰੇਸਿੰਗ।

## ਵਰਤੋਂ ਦਾ ਉਦਾਹਰਣ

ਹੇਠ ਲਿਖਿਆ ਪੂਰਾ ਚੱਲਾਉਣ ਯੋਗ ਉਦਾਹਰਣ `examples/dns_resolve.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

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

## ਰਿਜ਼ੋਲਿਊਸ਼ਨ ਇੰਟਰਫੇਸ

`Resolver::resolve` ਹੋਸਟ ਟੇਬਲ, TTL ਕੈਸ਼, ਚੱਲਦੀ ਮਿਲਾਨ, UDP ਪੁੱਛਗਿੱਛ ਦੇ ਕ੍ਰਮ ਵਿੱਚ ਮੁੱਲ ਲੈਂਦਾ ਹੈ, ਅਤੇ ਮੰਗ ਕੀਤੀ ਕਿਸਮ ਦਾ ਆਡਰੈਸ ਲਿਸਟ ਮੋੜਦਾ ਹੈ। ਡੋਮੇਨ ਨਾਮ ਇਕਸਾਰ ਛੋਟੇ ਅੱਖਰਾਂ ਵਿੱਚ ਬਦਲੇ ਜਾਂਦੇ ਹਨ ਅਤੇ ਆਖਰੀ ਡਾਟ ਹਟਾਇਆ ਜਾਂਦਾ ਹੈ; IP ਲਿਟਰਲ ਆਪਣੇ-ਆਪ ਨੂੰ ਮੋੜਦੇ ਹਨ।

`Resolver::resolve_auto` `tcp` ਫੀਚਰ ਚਾਲੂ ਹੋਣ ਉੱਤੇ ਉਪਲਬਧ ਹੈ। ਇਹ ਪਹਿਲਾਂ ਉਸੇ UDP ਰਾਹ ਤੋਂ ਜਾਂਦਾ ਹੈ, ਟ੍ਰੰਕੇਟੇਡ ਫਲੈਗ ਮਿਲਣ ਉੱਤੇ ਆਪਣੇ-ਆਪ TCP ਪੁੱਛਗਿੱਛ ਵੱਲ ਮੋੜਦਾ ਹੈ, ਅਤੇ ਪੂਰਾ ਨਤੀਜਾ ਉਸੇ ਕੈਸ਼ ਵਿੱਚ ਲਿਖਦਾ ਹੈ।

`connect_happy` ਵੀ `Resolver::resolve_auto` ਰਾਹੀਂ ਡੁਆਲ-ਸਟੈਕ ਆਡਰੈਸ ਰਿਜ਼ੋਲਵ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ ਟ੍ਰੰਕੇਟੇਡ UDP ਜਵਾਬ ਪਹਿਲਾਂ TCP ਰਾਹੀਂ ਪੂਰੇ ਹੁੰਦੇ ਹਨ, ਫਿਰ ਕਨੈਕਸ਼ਨ ਰੇਸਿੰਗ ਵਿੱਚ ਪ੍ਰਵੇਸ਼ ਕਰਦੇ ਹਨ।

`Resolver::new` ਸਿਸਟਮ ਕਲਾਕ ਅਤੇ ਡਿਫ਼ਾਲਟ ਕੈਸ਼ ਵਰਤਦਾ ਹੈ; `Resolver::with_cache` ਕਸਟਮ ਕੈਸ਼ ਘੇਤਦਾ ਹੈ, ਜੋ ਟੈਸਟਿੰਗ ਜਾਂ ਮੌਜੂਦਾ ਨਤੀਜੇ ਸਾਂਝੇ ਕਰਨ ਲਈ ਆਸਾਨ ਹੈ।

## ਐਨਕੋਡਿੰਗ-ਡੀਕੋਡਿੰਗ ਇੰਟਰਫੇਸ

`QType` `A` ਜਾਂ `AAAA` ਦਾ ਨਿਰੂਪਣ ਕਰਦਾ ਹੈ। `encode_query` ਕਾਲਰ ਦੇ 512 ਬਾਈਟ ਐਰੇ ਵਿੱਚ ਇੱਕ ਰੈਕਰਸਿਵ ਪੁੱਛਗਿੱਛ ਲਿਖਦਾ ਹੈ ਅਤੇ ਲੰਬਾਈ ਮੋੜਦਾ ਹੈ; `decode_reply` ਟ੍ਰਾਂਜ਼ੈਕਸ਼ਨ ਨੰਬਰ, ਰਿਸਪੋਂਸ ਬਿੱਟ ਅਤੇ ਕੰਪ੍ਰੈਸ਼ਡ ਪਾਇੰਟਰਾਂ ਦੀ ਪੁਸ਼ਟੀ ਕਰਦਾ ਹੈ, ਟ੍ਰੰਕੇਟੇਡ ਫਲੈਗ, ਘੱਟੋ-ਘੱਟ TTL ਅਤੇ ਆਡਰੈਸ ਰਿਕਾਰਡ ਬਾਹਰ ਕੱਢਦਾ ਹੈ।

## ਕੰਫਿਗ ਇੰਟਰਫੇਸ

`DnsCfg` ਨੇਮਸਰਵਰ ਲਿਸਟ, ਹੋਸਟ ਟੇਬਲ, ਇੱਕ ਵਾਰ ਟਾਈਮਆਊਟ ਅਤੇ ਰੀਟ੍ਰਾਈ ਚੱਕਰ ਸੰਭਾਲਦਾ ਹੈ। ਡਿਫ਼ਾਲਟ ਟਾਈਮਆਊਟ 250 ਮਿਲੀਸਕਿੰਟ, ਦੋ ਰੀਟ੍ਰਾਈ ਚੱਕਰ।

`parse_resolv_conf` ਅਤੇ `parse_host_file` ਸ਼ੁੱਧ ਟੈਕਸਟ ਪਾਰਸਿੰਗ ਫੰਕਸ਼ਨ ਹਨ, ਫ਼ਾਈਲ ਸਿਸਟਮ ਨੂੰ ਸਪਰਸ਼ ਨਹੀਂ ਕਰਦੇ। `load_system_cfg` ਪਲੈਟਫਾਰਮ ਫ਼ਾਈਲਾਂ ਪੜ੍ਹਕੇ ਕੰਫਿਗ ਭਰਦਾ ਹੈ; ਫ਼ਾਈਲ ਦੀ ਘਾਟ ਸਮੇਂ ਲੂਪਬੈਕ ਸਰਵਰ ਅਤੇ ਖਾਲੀ ਹੋਸਟ ਟੇਬਲ ਰਹਿੰਦਾ ਹੈ।

## ਕੈਸ਼ ਇੰਟਰਫੇਸ

`DnsCache` `QueryKey` ਨੂੰ ਭਾਸ਼ਕ ਵਜੋਂ ਆਡਰੈਸ ਲਿਸਟ ਸੰਭਾਲਦਾ ਹੈ। `insert` ਸਕਿੰਟ-ਸਥਾਈ TTL ਨਾਲ ਲਿਖਦਾ ਹੈ, `get` ਪੜ੍ਹਦਾ ਅਤੇ LRU ਕ੍ਰਮ ਟਾਜ਼ਾ ਕਰਦਾ ਹੈ, `evict_expired` ਤੁਰੰਤ ਪੁਰਾਣੇ ਐਂਟਰੀਆਂ ਸਾਫ਼ ਕਰਦਾ ਹੈ। ਕੈਸ਼ ਦੀ ਸ਼ੁਰੂਆਤ ਕੋਰ ਕਨਟੈਕਸਟ ਵਿੱਚ ਹੋਵੇ, ਤਾਂ ਆਪਣੇ-ਆਪ 1 Hz ਰੀਕਲੈਮ ਹੁੱਕ ਦਰਜ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

## ਰੇਸਿੰਗ ਇੰਟਰਫੇਸ

`interleave_addr_li` IPv6, IPv4 ਬਦਲ-ਬਦਲ ਕ੍ਰਮ ਵਿੱਚ ਟਾਰਗਟ ਆਡਰੈਸ ਲਿਸਟ ਬਣਾਉਂਦਾ ਹੈ।

`race_resolve` ਦੋ ਪਰਿਵਾਰਾਂ ਦੇ ਆਡਰੈਸ ਸਮਾਂਤਰ ਰਿਜ਼ੋਲਵ ਕਰਦਾ ਹੈ, ਪਹਿਲਾਂ ਆਉਣ ਵਾਲਾ ਪਰਿਵਾਰ ਤੁਰੰਤ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ, ਦੂਜੇ ਪਰਿਵਾਰ ਨੂੰ 50 ਮਿਲੀਸਕਿੰਟ ਦਾ ਕੈਚ-ਅੱਪ ਸਮਾਂ ਮਿਲਦਾ ਹੈ।

`race_connect` ਦਿੱਤੇ ਅੰਤਰਾਲ ਉੱਤੇ ਇੱਕ-ਇੱਕ ਕਰਕੇ ਕਨੈਕਸ਼ਨ ਪ੍ਰਯੋਗ ਚਲਾਉਂਦਾ ਹੈ, ਪਹਿਲੀ ਕਾਮਯਾਬੀ ਮੋੜੀ ਜਾਣ ਉੱਤੇ ਬਾਕੀ ਟਾਸਕ ਰੱਦ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

`connect_happy` `tcp` ਫੀਚਰ ਚਾਲੂ ਹੋਣ ਉੱਤੇ ਉਪਲਬਧ ਹੈ, ਰਿਜ਼ੋਲਿਊਸ਼ਨ, ਆਡਰੈਸ ਇੰਟਰਲੀਵਿੰਗ ਅਤੇ ਕਨੈਕਸ਼ਨ ਰੇਸਿੰਗ ਨੂੰ ਇੱਕ ਕਾਲ ਵਿੱਚ ਜੋੜਦਾ ਹੈ, ਜਿੱਤੀ ਹੋਈ ਸਟ੍ਰੀਮ ਅਤੇ ਸਾਹਮਣੇ ਵਾਲੇ ਆਡਰੈਸ ਨੂੰ ਮੋੜਦਾ ਹੈ।
