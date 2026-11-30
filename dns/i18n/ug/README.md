[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio نىڭ DNS ھەل قىلىش قاتلىمى. ئۇ بىر يادرولىق ئاسسنكرون ھەرىكەت قىلغۇچتا دەللىك نام سوراۋىنى تاماملايدۇ، `getaddrinfo` قاتارلىق ھەمزامەن بېسىپ تۇرىدىغان چاقىرىشلارنى ئېسىل يەككە ئىشلەتكۈچكە تاشلاپ بەرمەيدۇ. سوكېتلار [hio_net](https://docs.rs/hio_net) دىن، كىر-چىقىش ھەرىكەت قىلغۇچ كىلىمىمى [hio_trait](https://docs.rs/hio_trait) دىن كېلىدۇ.

سوراۋ ئۇچۇرى مۇقىم stack بۇففېرىغا يېزىلىدۇ، جاۋاب ئەسلى ئۇچۇرنىڭ ئۈستىدە ھەل قىلىنىدۇ؛ ھەل قىلىش نەتىجىسى TTL بويىچە يادروسىدا باھىيلەنمەن ساقلىنىدۇ، ئوخشاش ئاتى بار قاتارلىق سوراقلار بىر قېتىملا تور ئۇچۇرى يەتكۈزىدۇ. قوش stack ئات يېرى RFC 8305 بويىچە `A` بىلەن `AAAA` نى پاراللېل ھەل قىلىدۇ، ئاندىن ئالماشتۇرۇلغان ئادرېس تىزىملىكى بىلەن يارىشما ھالدا ئۇلىنىش قۇرۇدۇ.

## ئاساسىي ئالاھىدىلىكلەر

- ھېپ بىلەن بىرلەشتۈرۈشسىز كودېر/دېكودېر: `encode_query` سوراۋنى 512 بېيتلىق stack تەرتىپلىك تىزىمىغا يېزىدۇ، `decode_reply` جاۋاپنى ئەسلى ئورنىدا ئوقۇيدۇ. قىسىلغان كۆرسىتكۈچ پەقەت قاتتىق ئارقاغا سېكىنىشىگىلا رىخسەت قىلىنىدۇ، سېكىنىش قېتىم سانى، نىشان چېكى ۋە ئات ئۇزۇنلۇقىنىڭ ھەممىسىگە يۇقىرىلۇق لىمىت بار؛ يامان ئاۋات كۆرسىتكۈچكە `PointerLoop` ياكى `MalformedPkt` قايتىدۇ.
- مۇنەققەس TTL باھىيىلىمى: مۇقىم چەكلىك قوش زەنجىرلىك LRU، ئورۇنلار بوشار تىزىملىكتىن قايتا ئىشلىتىلىدۇ، باھىيىلىم چەككە يەتكەندىن كېيىن ئۆسۈۋەرمەيدۇ. ھەر بىر خاتىرە مۇتلەق ۋاقتى ئۆتۈش ۋاقتىنى يازىدۇ، 1 Hz سىلىم ئۇقۇمى ۋاقتى ئۆتكەن خاتىرىلەرنى تازىلايدۇ.
- يولدا سوراۋ بىرلەشتۈرۈش: ئوخشاش `(ئادرېس, تۈر)` نىڭ قاتارلىق سوراقلرى بىر `Notify` نى ئورتاق ئىشلىتىدۇ، پەقەت بىرىنچى چاقۇرغۇچ تورغا ئۇلىنىدۇ، قالغان چاقۇرغۇچلار ئويغىتىلغاندىن كېيىن ئوخشاش نەتىجىنى ئوقۇيدۇ. باشقۇرغۇچ بىكار قىلىنسا ۋاقىت ئۆتۈش نەتىجىسىمۇ يەتكۈزۈلىدۇ، كېيىنكى چاقۇرغۇچلار ھەمىشە ئۈزۈلمەيدۇ.
- قوش stack يارىشمىسى: ئالدى بىلەن `AAAA` بىلەن `A` نى بىر ۋاقىتتا سورايدۇ، مۇۋەپپەق نەتىجە ئېلگە كەلگەن تۈر دەل ئىشلىتىلىدۇ؛ `A` ئالدىن مۇۋەپپەق بولسا يەنە بىر تۈرگە 50 مىللىسېكۇنت قاغۇل ۋاقتى بېرىلىدۇ، بىر تۈر مەغلۇب ياكى بوش بولسا يەنە بىر تۈر ئۆزىنىڭ سوراۋ ۋاقىت ئۆتۈشىگە دەرىجە قىلىپ تۇرىدۇ، بىر تۈر مەغلۇبىيىتى سەۋەبىدىن ئالدىن تاشلىمايدۇ. ئۇلىنىش قۇرۇشتا IPv6، IPv4 ئالماشتۇرۇپ تەرتىپلەندۈرۈلىدۇ، 250 مىللىسېكۇنت ئارىلىقىدا سىناق باشلىنىدۇ؛ يالغۇز يولدە سىناق مەغلۇب بولسا كېيىنكى ئادرېس دەل باشلىنىدۇ، بىرىنچى مۇۋەپپەق ئۇلىنىش بارلىق مەغلۇپ ۋەزىپىلىرىنى بىكار قىلىپ سوكېتلىرىنى قايتا يىغىدۇ.
- UDP بىلەن TCP ئىككى يول: ئاددىي جاۋابلار UDP دىن ئۆتىدۇ؛ `tcp` ئالاھىدىلىكى ئاچىلغان ۋە ھەرىكەت قىلغۇچ `TcpDriver` نى ئىجرا قىلغان بولسا، كەسىك ئالامى بار جاۋابلار ئۆزلۈكىدىن ئىككى بېيتلۇق ئۇزۇنلۇق ئالدىنقى قىسىمى بار TCP سوراۋغا ئايلاندۇرۇلىدۇ.
- سىستېما قۇرۇلمىسى: `load_system_cfg` `/etc/resolv.conf` بىلەن `/etc/hosts` نى ئوقۇيدۇ. ھۆججەت بولمىسا `127.0.0.1:53` بىلەن بوش ئات يېرى تىزىملىكىگە قايتىلىدۇ، sandbox بىلەن Miri مۇھىتىدا ھەرىكەت ئۇنىۋەن ساقلىنىدۇ.

## مۆدۇل قۇرۇلمىسى

- `src/codec.rs`: `QType`، `encode_query`، `decode_reply`، `DnsReply` ۋە قىسىلغان كۆرسىتكۈچ قوغداش.
- `src/conf.rs`: `DnsCfg`، `parse_resolv_conf`، `parse_host_file` ۋە `load_system_cfg`.
- `src/cache.rs`: `DnsCache`، `QueryKey`، LRU ئورۇن جەدىۋىلى ۋە يولدا سوراۋ بىرلەشتۈرۈش.
- `src/resolver.rs`: `Resolver`، ئات يېرى تىزىملىكى، باھىيىلىم، UDP سوراۋ ۋە TCP قايتىش سۈرۈشكە مەسئۇل.
- `src/eyeball.rs`: ئادرېس ئالماشتۇرۇش، قوش stack ھەل قىلىش يارىشمىسى ۋە ئۇلىنىش يارىشمىسى.
- `examples/dns_resolve.rs`: ھەل قىلىش، ئادرېس ئالماشتۇرۇش ۋە يارىشمىنىڭ تولۇق كۆرسىتىلىشى.

## ئىشلىتىش مىساللىرى

تۆۋەندىكى تولۇق ئىجرا قىلىنالايدىغان مىسال `examples/dns_resolve.rs` غا ماس كېلىدۇ:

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

## ھەل قىلىش ئارائۈزىسى

`Resolver::resolve` ئات يېرى تىزىملىكى، TTL باھىيىلىمى، يولدا بىرلەشتۈرۈش، UDP سوراۋ تەرتىپى بويىچە قىممەت ئالىدۇ، تەلەپ قىلىنغان تۈرنىڭ ئادرېس تىزىملىكىنى قايتۇرىدۇ. ئات يېرى ئومۇمىي كىچىك ھەرپلەرگە ئايلاندۇرۇلۇپ ئاخىرقى نۇقتا ئېلىۋېتىلىدۇ؛ IP قىممىتلەرى بىۋاسىتە ئۆزىنى قايتۇرىدۇ.

`Resolver::resolve_auto` `tcp` ئالاھىدىلىكى ئاچىلغاندا ئىشلىتىلىدۇ. ئۇ ئالدى بىلەن ئوخشاش UDP يولىنى سۈرىدۇ، كەسىك ئالامى ئېلگە كەلگەندە ئۆزلۈكىدىن TCP سوراۋغا ئالماشتۇرىدۇ، تولۇق نەتىجىنى ئوخشاش باھىيىلىمگە يېزىدۇ.

`connect_happy` مۇشۇنداقلا `Resolver::resolve_auto` ئارقىلىق قوش stack ئادرېس ھەل قىلىدۇ، شۇڭا كەسىككەن UDP جاۋاب ئالدى بىلەن TCP نى تاماملايدۇ، ئاندىن ئۇلىنىش يارىشمىسىغا كىرىدۇ.

`Resolver::new` سىستېما ۋاقىت رەۋكى ۋە ئاددىي باھىيىلىمىنى ئىشلىتىدۇ؛ `Resolver::with_cache` مۇنەۋۋەر باھىيىلىمىنى قوبۇل قىلىدۇ، سىناق ياكى مەۋجۇت نەتىجىلەرنى ئورتاق ئىشلىتىش ئۈچۈن قولايلىق.

## كودېر/دېكودېر ئارائۈزىسى

`QType` `A` ياكى `AAAA` نى ئىپادىلەيدۇ. `encode_query` چاقۇرغۇچنىڭ 512 بېيتلىق تەرتىپلىك تىزىمىغا بىر قېتىملىق سوراۋ يېزىپ ئۇزۇنلۇقىنى قايتۇرىدۇ؛ `decode_reply` ئىشلەمچە نومۇرى، جاۋاب بىتلىرى ۋە قىسىلغان كۆرسىتكۈچلەرنى تەكشۈرىدۇ، كەسىك ئالامىسى، ئەڭ كىچىك TTL ۋە ئادرېس خاتىرىلىرىنى ئاجرىتىدۇ.

## قۇرۇلما ئارائۈزىسى

`DnsCfg` نام يېرى مۇلازىمېتىرى تىزىملىكى، ئات يېرى تىزىملىكى، يالغۇز ۋاقىت ئۆتۈش ۋە قايتا سىناق قېتىمىنى ساقلايدۇ. ئاددىي ۋاقىت ئۆتۈش 250 مىللىسېكۇنت، قايتا سىناق ئىككى قېتىم.

`parse_resolv_conf` بىلەن `parse_host_file` سۈپىي ۋاراق ھەل قىلىش فۇنكسىيىلىرى، ھۆججەت سىستېمىسىغا كىرمەيدۇ. `load_system_cfg` پلاتفورما ھۆججەتلىرىنى ئوقۇپ قۇرۇلمىنى تولدۇرىدۇ؛ ھۆججەت بولمىسا لۈپباك مۇلازىمېتىرى ۋە بوش ئات يېرى تىزىملىكى ساقلىنىدۇ.

## باھىيىلىم ئارائۈزىسى

`DnsCache` `QueryKey` نى ئاچقۇچ قىلىپ ئادرېس تىزىملىكىنى ساقلايدۇ. `insert` سېكۇنت دەرىجەسىدە TTL بويىچە يېزىدۇ، `get` ئوقۇپ LRU تەرتىپىنى يېڭىلايدۇ، `evict_expired` ۋاقتى ئۆتكەن خاتىرىلەرنى دەل تازىلايدۇ. باھىيىلىم يادرولىق مۇھىتتا قۇرۇلغان بولسا، ئۆزلۈكىدىن 1 Hz سىلىم ئۇقۇمىنى تىزىمدىن ئۆتكۈزىدۇ.

## يارىشما ئارائۈزىسى

`interleave_addr_li` IPv6، IPv4 ئالماشتۇرۇپ نىشان ئادرېس تىزىملىكىنى ھاسىل قىلىدۇ.

`race_resolve` ئىككى تۈردىكى ئادرېسلارنى پاراللېل ھەل قىلىدۇ، بىرىنچى يەتكەن تۈر دەل ئىشلىتىلىدۇ، يەنە بىرىگە 50 مىللىسېكۇنت قاغۇل ۋاقتى بېرىلىدۇ.

`race_connect` بېرىلگەن ئارىلىقتا بىر-بىرلىن ئۇلىنىش سىناقلىرىنى باشلايدۇ، بىرىنچى مۇۋەپپەق نەتىجە قايتقاندىن كېيىن قالغان ۋەزىپىلىرىنى بىكار قىلىدۇ.

`connect_happy` `tcp` ئالاھىدىلىكى ئاچىلغاندا ئىشلىتىلىدۇ، ھەل قىلىش، ئادرېس ئالماشتۇرۇش ۋە ئۇلىنىش يارىشمىسىنى بىر چاقىرىشقا بىرلەشتۈرىدۇ، يېڭىلغۇچى ئاقار ۋە قارشى تەرەپ ئادرېسىنى قايتۇرىدۇ.
