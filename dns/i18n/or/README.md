[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio ର DNS ନିର୍ଦ୍ଧାରଣ ସ୍ତର। ଏହା ଏକ-କୋୟ ଅସିଂକ୍ରୋନସ୍ ରନ୍‌ଟାଇମ୍‌ରେ ଡୋମେନ୍ ନାମ ପ୍ରଶ୍ନାବଳୀ ସମ୍ପୂର୍ଣ୍ଣ କରେ, ଆଉ `getaddrinfo` ପରି ସିଂକ୍ରୋନସ୍ ଅବରୋଧକାରି ସମ୍ପେଶନକୁ ଥ୍ରେଡ୍ ପୁଲ୍‌ରେ ପକାଏ ନାହିଁ। ସକେଟ୍ [hio_net](https://docs.rs/hio_net) ରୁ ଆସେ, I/O ଡ୍ରାଇଭର ଚୁକ୍ତି [hio_trait](https://docs.rs/hio_trait) ରୁ ଆସେ।

ପ୍ରଶ୍ନାବଳୀ ପ୍ୟାକେଟ୍ ନିର୍ଦ୍ଧିଷ୍ଟ ଷ୍ଟାକ୍ ବଫରରେ ଲେଖାଯାଏ, ପ୍ରତିକ୍ରିୟା ମୂଳ ପ୍ୟାକେଟ୍ ଉପରେ ବିଶ୍ଳେଷଣ କରାଯାଏ; ବିଶ୍ଳେଷଣ ଫଳାଫଳ TTL ଅନୁଯାୟୀ କୋୟ ଭିତରେ କ୍ୟାଶ୍ ହୁଏ, ସମାନ ନାମର ସମଦୃଷ୍ଟ ପ୍ରଶ୍ନାବଳୀ କେବଳ ଗୋଟିଏ ନେଟ୍ୱର୍କ ପ୍ୟାକେଟ୍ ପଠାଏ। ଦ୍ୱି-ଷ୍ଟାକ୍ ଡୋମେନ୍ RFC 8305 ଅନୁଯାୟୀ `A` ଓ `AAAA` କୁ ସମାନ୍ତରାଳ ନିର୍ଦ୍ଧାରଣ କରେ, ତା'ପରେ ମିଶ୍ରଣ ଅଞ୍ଚଳ ତାଲିକା ଦ୍ୱାରା ରେସ୍ ଦ୍ୱାରା ସଂଯୋଗ ଗଠନ କରେ।

## ମୂଳ ବୈଶିଷ୍ଟ୍ୟ

- ହିପ୍-ମୁକ୍ତ ଇନକୋଡିଂ-ଡିକୋଡିଂ: `encode_query` ପ୍ରଶ୍ନକୁ 512 ବାଇଟ୍ ଷ୍ଟାକ୍ ଆରେରେ ଲେଖେ, `decode_reply` ସ୍ଥାନୀୟ ଭାବରେ ପ୍ରତିକ୍ରିୟା ପଢ଼େ। ସଂକ୍ଷିପ୍ତ ପଏଣ୍ଟର କେବଳ କଡାକଡ଼ି ପୂର୍ବପଛ ଜମ୍ପ୍ ଅନୁମତି ଦେଏ, ଜମ୍ପ୍ ସଂଖ୍ୟା, ଲକ୍ଷ୍ୟ ସୀମା ଓ ନାମ ଦୈର୍ଘ୍ୟ ସମସ୍ତରୁ ଅଧିକ ଅଛି, ଅଭିମନ୍ତୃତ ଚକ୍ରୀୟ ପଏଣ୍ଟର ପାଇଁ `PointerLoop` କିମ୍ବା `MalformedPkt` ମିଳିବ।
- ସଂକ୍ଷିପ୍ତ TTL କ୍ୟାଶ୍: ନିର୍ଦ୍ଧିଷ୍ଟ ଉଚ୍ଚସୀମା ସହ ଦ୍ୱି-ଜୈଡା LRU, ସ୍ଲଟ୍ ମୁକ୍ତ ଲିଙ୍କ୍ଡ ତାଲିକାରୁ ପୁନଃବ୍ୟବହୃତ ହୁଏ, କ୍ୟାଶ୍ ସୀମା ପ୍ରାପ୍ତ ପରେ ଆଉ ବୃଦ୍ଧି ନହୁଏ। ପ୍ରତ୍ୟେକ ପ୍ରବେଶ ଅପସାରଣ ସମୟ ଲେଖାଯାଏ, 1 Hz ପୁନରୁଦ୍ଧାର ହୁକ୍ ସିଦ୍ଧ ପ୍ରବେଶ ମୋଚ କରେ।
- ସଂଚାଳିତ ପ୍ରଶ୍ନାବଳୀ ସଂଯୋଗ: ସମାନ `(ଡୋମେନ୍, ପ୍ରକାର)` ର ସମଦୃଷ୍ଟ ପ୍ରଶ୍ନାବଳୀ ଗୋଟିଏ `Notify` ଅଂଶୀଦାର କରେ, କେବଳ ପ୍ରଥମ କଲର ନେଟ୍ୱର୍କ ପ୍ରବେଶ କରେ, ଅନ୍ୟ କଲର ଡେକ୍-ଅପ୍ ପରେ ସମାନ ଫଳାଫଳ ପଢ଼ନ୍ତି। ନେତା ବତିଲ୍ ହେଲେ ମଧ୍ୟ ସମୟସୀମା ଫଳାଫଳ ପ୍ରକାଶ ପାଏ, ପଚାଳା କଲର ସମ୍ପୂର୍ଣ୍ଣ ଆବଦ୍ଧ ହୁଏ ନାହିଁ।
- ଦ୍ୱି-ଷ୍ଟାକ୍ ରେସ୍: ପ୍ରଥମେ ସମସମୟରେ `AAAA` ଓ `A` ପ୍ରଶ୍ନ କରେ, ସଫଳ ପକ୍ଷୀ ତତ୍କ୍ଷଣରେ ବ୍ୟବହୃତ ହୁଏ; `A` ପ୍ରଥମେ ସଫଳ ହେଲେ ଅନ୍ୟ ପକ୍ଷୀକୁ 50 ମିଲିସେକେଣ୍ଡ ଅଭିଲେଷ୍ଣ ସମୟ ମିଳେ, ଗୋଟିଏ ପକ୍ଷୀ ବିଫଳ କିମ୍ବା ଖାଲି ହେଲେ ଅନ୍ୟ ପକ୍ଷୀ ନିଜ ପ୍ରଶ୍ନାବଳୀ ସମୟସୀମା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ, ଗୋଟିଏ ପକ୍ଷୀ ବିଫଳତା ପାଇଁ ଆଗେରେ ଅପସାରିତ ହୁଏ ନାହିଁ। ସଂଯୋଗ ସମୟରେ IPv6, IPv4 ପରସ୍ପର ବିକଳପ ଭାବରେ କ୍ରମାନ୍ୱୟନ କରାଯାଏ, 250 ମିଲିସେକେଣ୍ଡ ଅନ୍ତରରେ ପ୍ରୟାସ ଆରମ୍ଭ; ଏକମାତ୍ର ସଂଚାଳିତ ପ୍ରୟାସ ବିଫଳ ହେଲେ ତତ୍କ୍ଷଣରେ ପରବର୍ତ୍ତୀ ଅଞ୍ଚଳ ଆରମ୍ଭ କରାଯାଏ, ପ୍ରଥମ ସଫଳ ସଂଯୋଗ ସମସ୍ତ ହାରାତା ଟାସ୍କ୍ ବତିଲ୍ କରି ସେମାନଙ୍କ ସକେଟ୍ ପୁନରୁଦ୍ଧାର କରେ।
- UDP ଓ TCP ଦୁଇଟି ପଥ: ସାଧାରଣ ପ୍ରତିକ୍ରିୟା UDP ମାଧ୍ୟମରେ ଯାଏ; `tcp` ଗୁଣ ଚାଲୁଥିବା ଅବସ୍ଥାରେ ଓ ଡ୍ରାଇଭର `TcpDriver` କରାଯାଉଥିଲେ, ଛିଣ୍ଡିଆ ଚିହ୍ନ ସହ ପ୍ରତିକ୍ରିୟା ସ୍ୱତଃ ଦ୍ୱି-ବାଇଟ୍ ଦୈର୍ଘ୍ୟ ପ୍ରାଧକ୍ୟ ବିଶିଷ୍ଟ TCP ପ୍ରଶ୍ନାବଳୀରେ ରୂପାନ୍ତରିତ ହୁଏ।
- ପ୍ରଣାଳୀ ସମ୍ବେଦନ: `load_system_cfg` `/etc/resolv.conf` ଓ `/etc/hosts` ପଢ଼େ। ଫାଇଲ୍ ଅଭାବରେ `127.0.0.1:53` ଓ ଖାଲି ହୋଷ୍ଟ୍ ତାଲିକାରେ ପଶୁଆନ ହୁଏ, ସାଣ୍ଡବକ୍ସ ଓ Miri ପରିବେଶରେ ଗତି ଏକମିତ ଅଟେ।

## ମୋଡ୍ୟୁଲ୍ ଗଠନ

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ଓ ସଂକ୍ଷିପ୍ତ ପଏଣ୍ଟର ରକ୍ଷା।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ଓ `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU ସ୍ଲଟ୍ ତାଲିକା ଓ ସଂଚାଳିତ ପ୍ରଶ୍ନାବଳୀ ସଂଯୋଗ।
- `src/resolver.rs`: `Resolver`, ହୋଷ୍ଟ୍ ତାଲିକା, କ୍ୟାଶ୍, UDP ପ୍ରଶ୍ନାବଳୀ ଓ TCP ପଶୁଆନ ପାଇଁ ଦାୟୀ।
- `src/eyeball.rs`: ଅଞ୍ଚଳ ମିଶ୍ରଣ, ଦ୍ୱି-ଷ୍ଟାକ୍ ନିର୍ଦ୍ଧାରଣ ରେସ୍ ଓ ସଂଯୋଗ ରେସ୍।
- `examples/dns_resolve.rs`: ନିର୍ଦ୍ଧାରଣ, ଅଞ୍ଚଳ ମିଶ୍ରଣ ଓ ରେସ୍ ର ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରଦର୍ଶନ।

## ବ୍ୟବହାର ଉଦାହରଣ

ନିମ୍ନରେ ସମ୍ପୂର୍ଣ୍ଣ ଚାଲିପାରନ୍ତୁ ଉଦାହରଣ `examples/dns_resolve.rs` ସହ ମେଳ ଖାଏ:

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

## ନିର୍ଦ୍ଧାରଣ ମୋହର

`Resolver::resolve` ହୋଷ୍ଟ୍ ତାଲିକା, TTL କ୍ୟାଶ୍, ସଂଚାଳିତ ସଂଯୋଗ, UDP ପ୍ରଶ୍ନାବଳୀ କ୍ରମରେ ମୂଲ୍ୟ ନେଏ, ଅନୁରୋଧିତ ପ୍ରକାରର ଅଞ୍ଚଳ ତାଲିକା ପ୍ରଦାନ କରେ। ଡୋମେନ୍ ନାମ ସମସ୍ତେ ଛୋଟ ଅକ୍ଷରକୁ ରୂପାନ୍ତରିତ ହୁଏ ଓ ଶେଷ ବିଂଗୁଣୀ ହଟାଯାଏ; IP ଅବତାରଣ ନିଜେ ଫେରାଏ।

`Resolver::resolve_auto` `tcp` ଗୁଣ ଚାଲୁଥିଲେ ଉପଲବ୍ଧ। ଏହା ପ୍ରଥମେ ସେହି UDP ପଥରେ ଯାଏ, ଛିଣ୍ଡିଆ ଚିହ୍ନ ପାଇବା ପରେ ସ୍ୱତଃ TCP ପ୍ରଶ୍ନାବଳୀକୁ ବଦଳାଏ, ଓ ସମ୍ପୂର୍ଣ୍ଣ ଫଳାଫଳ ସେହି କ୍ୟାଶ୍‌ରେ ଲେଖେ।

`connect_happy` ମଧ୍ୟ `Resolver::resolve_auto` ଦ୍ୱାରା ଦ୍ୱି-ଷ୍ଟାକ୍ ଅଞ୍ଚଳ ନିର୍ଦ୍ଧାରଣ କରେ, ତେଣୁ ଛିଣ୍ଡିଆ UDP ପ୍ରତିକ୍ରିୟା ପ୍ରଥମେ TCP ରେ ପୂରଣ ହୁଏ, ପରେ ସଂଯୋଗ ରେସ୍‌ରେ ପ୍ରବେଶ କରେ।

`Resolver::new` ପ୍ରଣାଳୀ ଘଡ଼ି ଓ ମୂଳ କ୍ୟାଶ୍ ବ୍ୟବହାର କରେ; `Resolver::with_cache` ଅନୁକୂଳୀ କ୍ୟାଶ୍ ସ୍ୱୀକାର କରେ, ପରୀକ୍ଷା କିମ୍ବା ଅସ୍ତିତ୍ୱରେ ଥିବା ଫଳାଫଳ ଅଂଶୀଦାର କରିବାକୁ ସୁବିଧାଜନକ।

## ଇନକୋଡିଂ-ଡିକୋଡିଂ ମୋହର

`QType` `A` କିମ୍ବା `AAAA` ଦର୍ଶାଏ। `encode_query` ବୋଲାକରର 512 ବାଇଟ୍ ଆରେରେ ଗୋଟିଏ ପୁନରବୃତ୍ତି ପ୍ରଶ୍ନାବଳୀ ଲେଖେ ଓ ଦୈର୍ଘ୍ୟ ଫେରାଏ; `decode_reply` ଟ୍ରାଞ୍ଜାକ୍ସନ୍ ନମ୍ବର, ପ୍ରତିକ୍ରିୟା ବିଟ୍ ଓ ସଂକ୍ଷିପ୍ତ ପଏଣ୍ଟର ପ୍ରମାଣୀକରଣ କରେ, ଛିଣ୍ଡିଆ ଚିହ୍ନ, ନିମ୍ନତମ TTL ଓ ଅଞ୍ଚଳ ରେକର୍ଡ ଉଦ୍ଗାର କରେ।

## ସମ୍ବେଦନ ମୋହର

`DnsCfg` ନାମ ସର୍ଭର ତାଲିକା, ହୋଷ୍ଟ୍ ତାଲିକା, ଏକକ ସମୟସୀମା ଓ ପୁନଃଚେଷ୍ଟା ଚକ୍ର ସଂରକ୍ଷଣ କରେ। ମୂଳ ସମୟସୀମା 250 ମିଲିସେକେଣ୍ଡ, ପୁନଃଚେଷ୍ଟା ଦୁଇ ଚକ୍ର।

`parse_resolv_conf` ଓ `parse_host_file` ଶୁଦ୍ଧ ପାଠ୍ୟ ବିଶ୍ଳେଷଣ କ୍ରିୟା, ଫାଇଲ୍ ପ୍ରଣାଳୀ ପ୍ରବେଶ କରେ ନାହିଁ। `load_system_cfg` ପ୍ଲଟଫର୍ମ ଫାଇଲ୍ ପଢ଼ି ସମ୍ବେଦନ ଭରଣ କରେ; ଫାଇଲ୍ ଅଭାବରେ ଲୁପବ୍ୟାକ୍ ସର୍ଭର ଓ ଖାଲି ହୋଷ୍ଟ୍ ତାଲିକା ରହେ।

## କ୍ୟାଶ୍ ମୋହର

`DnsCache` `QueryKey` କୁ କି ଭାବେ ଅଞ୍ଚଳ ତାଲିକା ସଂରକ୍ଷଣ କରେ। `insert` ସେକେଣ୍ଡ-ସ୍ତରୀୟ TTL ରେ ଲେଖେ, `get` ପଢ଼ି LRU କ୍ରମ ଅଦ୍ୟୁଦିତ କରେ, `evict_expired` ତତ୍କ୍ଷଣରେ ସିଦ୍ଧ ପ୍ରବେଶ ମୋଚ କରେ। କ୍ୟାଶ୍ ସୃଷ୍ଟି ସମୟରେ ଯଦି କୋୟ ପ୍ରସଙ୍ଗ ଭିତରେ ଥାଏ, ସ୍ୱତଃ 1 Hz ପୁନରୁଦ୍ଧାର ହୁକ୍ ପଞ୍ଜୀକୃତ ହୁଏ।

## ରେସ୍ ମୋହର

`interleave_addr_li` IPv6, IPv4 ବିକଳପରେ ଲକ୍ଷ୍ୟ ଅଞ୍ଚଳ ତାଲିକା ଉତ୍ପାଦନ କରେ।

`race_resolve` ଦୁଇଟି ପକ୍ଷୀର ଅଞ୍ଚଳ ସମାନ୍ତରାଳ ନିର୍ଦ୍ଧାରଣ କରେ, ପ୍ରଥମେ ଆସିଥିବା ପକ୍ଷୀ ତତ୍କ୍ଷଣରେ ବ୍ୟବହୃତ ହୁଏ, ଅନ୍ୟ ପକ୍ଷୀକୁ 50 ମିଲିସେକେଣ୍ଡ ଅଭିଲେଷ୍ଣ ସମୟ ମିଳେ।

`race_connect` ନିର୍ଦ୍ଦିଷ୍ଟ ଅନ୍ତରରେ ଗୋଟିଏ ପରେ ଗୋଟିଏ ସଂଯୋଗ ପ୍ରୟାସ ଆରମ୍ଭ କରେ, ପ୍ରଥମ ସଫଳ ଫଳାଫଳ ଫେରିବା ପରେ ଅବଶିଷ୍ଟ ଟାସ୍କ୍ ବତିଲ୍ ହୁଏ।

`connect_happy` `tcp` ଗୁଣ ଚାଲୁଥିଲେ ଉପଲବ୍ଧ, ନିର୍ଦ୍ଧାରଣ, ଅଞ୍ଚଳ ମିଶ୍ରଣ ଓ ସଂଯୋଗ ରେସ୍ କୁ ଗୋଟିଏ କଲ୍‌ରେ ମିଶାଇଥାଏ, ଜୟୀ ଷ୍ଟ୍ରୀମ୍ ଓ ପାର୍ଟୀ ଅଞ୍ଚଳ ଫେରାଏ।
