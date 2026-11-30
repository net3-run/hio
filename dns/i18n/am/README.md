[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio የዲኤንኤስ ግለጫ መዋቅር። በአንድ-ኮር አሲንክሮኑስ ራንታይም ውስጥ የሞዶ ማግኛ ጥያቄዎችን ያጠናቅቃል፣ `getaddrinfo` ያለውን ተከላካዊ ጌጋ-ሚያገጥ ጥሪ ወደ ቲረድ ፖል አልጨመረም። ሶኬቶች ከ [hio_net](https://docs.rs/hio_net)፣ የማረኛ/የመልኩ ዲቫይሰር ስርጭት ከ [hio_trait](https://docs.rs/hio_trait) ይመጣሉ።

የማግኛ መልእክቶች በቋሚ ስታክ ባፍር ይጻፋሉ፣ መልሶች በመጀመሪያው መልእክት ላይ ይገለጹ፤ ግለጫ ውጤቶች በቶታል ጊዜ (TTL) በኮር ውስጥ ይቀመጣሉ፣ ልክ በተፈላጊ ጊዜ ተፈላጎት ጥያቄዎች አንድ ጊዜ ብቻ መረብ መልእክት ይልካሉ። ድብልቅ-ስታክ ሞዶዎች በRFC 8305 መሰረት `A` ከ `AAAA` ጋር በአንድ ጊዜ ይገለጹ፣ ከዚያም በተዘምተው አድራሻ ዝርዝር ተጋጣሚ ማገጣጠሚያ ይገነባል።

## ዋና ባህሪያት

- ያለ-ሂፕ ድመት ኮድ/ዲኮድ፦ `encode_query` ጥያቄውን ወደ 512 ባይት ስታክ አረፊት ይጻፋል፣ `decode_reply` መልሱን በፋሌ ሙያ ያንብባል። የጥቃዕት ግሌጭቶች ለባህሪ ተወጣ ውጤቶችን ብቻ ይፈቀዳሉ፤ ግሌጭት ቁጥር፣ ዓላማ ድንበር እና ስም ርዝመት ገደቦች አሉ፣ ጥቃዕት ዙር ግሌጭት `PointerLoop` ወይም `MalformedPkt` ይሰጣል።
- ቀጣይ ቶታል-ጊዜ ካሽ፦ ቋሚ ገደብ ያለው ሁለት-ቅርንጫፍ ሲ.አሪ.ውይ፣ ሴቶች ከተጠግቀዉ ሰንሰለት ይጠቀማሉ፣ ካሽ ወደ ወሰን ገባ በኋላ አይጨምርም። እያንዳንዱ ተከታያ ልክ ጫና ጊዜ ይመዘገባል፣ 1 Hz ቅረት ሕብሪ ያገጉ ተከታዮችን ያደንቃል።
- በጊዜ ላይ ያሉ ጥያቄዎች ማጣመር፦ ልክ `(domain, type)` ያሉ ተፈላጎት ጥያቄዎች አንድ `Notify` ይጋራሉ፣ የመጀመሪያው ጠቋዊ ብቻ መረብ ይነሣል፣ የሚቀጥሉት ጠቋዮች በተቀባሉ በኋላ ተመሳሳዩ ውጤት ያነብባሉ። ጠቅላላው ተቆርጠው ከሆነ የጊዜ ማለፊያ ውጤት ይለጥፋል፣ የተቀመጡት ተከታዮች ለሁልጊዜ አይቆዩም።
- ድብልቅ-ስታክ ምርጥ፦ መጀመሪያ `AAAA` ከ `A` ጋር በአንድ ጊዜ ይጠይቃል፣ የተሳካው ስድስት ወዲያውኑ ይጠቀማል፤ `A` መጀመሪያ ሲሳክ ሌላኛው ስድስት 50 ሚሊ ሰከንድ ትግል ጊዜ ያገኛል፣ አንድ ስድስት ሲጫነ ወይም ባዶ ሲሆን ሌላኛው ስድስት እስከ ጫና ጊዜው ድረስ ይጠብቃል፣ በአንድ ስድስት ጫና ምክንያት በጊዜ ቀድሞ አይቆምም። ማገጣጠሚያ ከተገነባ በIPv6፣ IPv4 ተከታዩ ቅደም ተከተል ይሰጣል፣ በ250 ሚሊ ሰከንድ ክፍል ፈተንታ ይጀምራል፤ አንዱ በጊዜ ላይ ያለ ፈተንታ ሲጫነ ወዲያውኑ የቀጣይውን አድራሻ ይጀምራል፣ የመጀመሪያው ትል ማገጣጠሚያ ሁሉንም ትቶ ተዋጥተ ጥቋዮችን ይፈልጣል እና ሶኬቶቻቸውን ይገዛል።
- UDP ከ TCP ሁለት መንገዶች፦ ፋሌ መልሶች በUDP ይሄዳሉ፤ `tcp` ባህሪ ሲገጥም እና ዲቫይሰሩ `TcpDriver` ሲያስፈጽም፣ ቅራ ምልክት ያላቸው መልሶች ወደ ሁለት-ባይት ርዝመት ቅድመ-ሐሰብ ያለው TCP ጥያቄ በራሱ ይቀየራሉ።
- የሲስተም ውጫ፦ `load_system_cfg` `/etc/resolv.conf` እና `/etc/hosts` ያንብባል። ፋይሎች ሲጠፋ `127.0.0.1:53` ከባዶ ማገጣጠሚያ ሰንሰለት ወደ ማወሰን ይመለሳል፣ ሳንድብክስ እና Miri አካባቢዎች ውስጥ ባህሪ ተመሳሳይ ይሆናል።

## የሞዱል መዋቅር

- `src/codec.rs`፦ `QType`፣ `encode_query`፣ `decode_reply`፣ `DnsReply` እና የጥቃዕት ግሌጭት ጥበቃ።
- `src/conf.rs`፦ `DnsCfg`፣ `parse_resolv_conf`፣ `parse_host_file` እና `load_system_cfg`።
- `src/cache.rs`፦ `DnsCache`፣ `QueryKey`፣ LRU ሴት ሰንሰለት እና በጊዜ ላይ ያሉ ጥያቄዎች ማጣመር።
- `src/resolver.rs`፦ `Resolver`፣ ለማገጣጠሚያ ሰንሰለት፣ ካሽ፣ UDP ጥያቄ እና TCP መመለሻ ኃላፍነት ባላት።
- `src/eyeball.rs`፦ አድራሻ ማዘመ፣ ድብልቅ-ስታክ ግለጫ ምርጥ እና ማገጣጠሚያ ምርጥ።
- `examples/dns_resolve.rs`፦ ሙሉ ማሳያ ግለጫ፣ አድራሻ ማዘመ እና ምርጥ።

## ጥቅም ማሳያ

የሚከተለው ሙሉ የሚሠራ ማሳያ `examples/dns_resolve.rs` ተቀርክቶል፦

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

## የግለጫ ንድፊ

`Resolver::resolve` በማገጣጠሚያ ሰንሰለት፣ ቶታል-ጊዜ ካሽ፣ በጊዜ ላይ ያለ ማጣመር፣ UDP ጥያቄ ተከታዩ ቅደም ተከተል ተከትሎ ይገኛል፣ የጠየቀውን አይነት አድራሻ ዝርዝር ይመልሳል። ሞዶ በቀሊ ጥር ይቀየራል እና የመጨረሻውን ነጥብ ያወጣል፤ IP አጻ በቀጥታ ከራሱ ይመልሳል።

`Resolver::resolve_auto` `tcp` ባህሪ ሲገጥም ይሠራል። በመጀመሪያ ተመሳሳዩን UDP መንገድ ይከተላል፣ ቅራ ምልክት ሲቀበል በራሱ ወደ TCP ጥያቄ ይቀይራል፣ ሙሉ ውጤትን በተመሳሳዩ ካሽ ውስጥ ይጻፋል።

`connect_happy` ተመሳሳይ በ `Resolver::resolve_auto` ይገጥማል ድብልቅ-ስታክ አድራሻዎችን፣ ስለዚህ ቅራ UDP መልሶች መጀመሪያ በTCP ይሞላሉ፣ ከዚያም ወደ ማገጣጠሚያ ምርጥ ይገባሉ።

`Resolver::new` የሲስተም ሰክ እና ፋሌ ካሽ ይጠቀማል፤ `Resolver::with_cache` ባዶ ካሽ ይቀበላል፣ ለሙከራ ወይም ላራ ውጤቶች ቀላል ይሆናል።

## ኮድ/ዲኮድ ንድፊ

`QType` `A` ወይም `AAAA` ይገልጻል። `encode_query` በጠቋዮቹ 512 ባይት አረፊት ውስጥ አንድ ወሰን-ጠያቂ ጥያቄ ይጻፋል እና ርዝመቱን ይመልሳል፤ `decode_reply` የጋሻ ቁጥር፣ መልስ ቅል እና የጥቃዕት ግሌጭት ይፈትሳል፣ ቅራ ምልክትን፣ ትንሽ ቶታል-ጊዜ እና አድራሻ መዝገብ ይሰላል።

## የውጫ ንድፊ

`DnsCfg` የነጠላ ማገጣጠሚያ ዝርዝርን፣ ማገጣጠሚያ ሰንሰለትን፣ አንድ ጥያቄ ጧና ጊዜ እና ሙሳ-ዙር ቁጥር ይቀምጣል። ፋሌ ጧና ጊዜ 250 ሚሊ ሰከንድ፣ ሁለት ሙሳ-ዙር።

`parse_resolv_conf` እና `parse_host_file` የሙሉ ጽሑፍ ግለጫ ጥቋዮች ናቸው፣ ለፋይል ሲስተም አይገቡም። `load_system_cfg` የመስኮት ፋይሎችን ያንብባል እና ወደ ውጫ ይገባል፤ ፋይሎች ሲጠፋ ላብ-ሎክ ማገጣጠሚያ እና ባዶ ማገጣጠሚያ ሰንሰለት ይቀራል።

## የካሽ ንድፊ

`DnsCache` `QueryKey` እንደ ቁልፍ አድራሻ ዝርዝር ይቀምጣል። `insert` በሰከንድ ቶታል-ጊዜ ይጻፋል፣ `get` ያነብባል እና የሲ.አሪ.ውይ ቅደም ተከተል ያዘምናል፣ `evict_expired` ያገጉ ተከታዮችን ወዲያውኑ ያጽዳል። ካሽ በመጀመሪያ በኮር ንጽጽሊት ውስጥ ሲፈጠር፣ 1 Hz ቅረት ሕብሪ በራሱ ይገጥማል።

## ምርጥ ንድፊ

`interleave_addr_li` በIPv6፣ IPv4 ተከታዩ ቅደም ተከተል ዓላማ አድራሻ ዝርዝር ይፈጥራል።

`race_resolve` ሁለቱን አድራሻ ስድስቶች በአንድ ጊዜ ይገልጻል፣ የመጀመሪያው ባቻ ስድስት ወዲያውኑ ይጠቀማል፣ ሌላኛው ስድስት 50 ሚሊ ሰከንድ ትግል ጊዜ ያገኛል።

`race_connect` በተዋሃደ ክፍል ለእያንዳንዱ ማገጣጠሚያ ፈተንታ ይጀምራል፣ የመጀመሪያው ትል ውጤት ከተመለሰ የቀሩትን ጥቋዮች ይፈልጣል።

`connect_happy` `tcp` ባህሪ ሲገጥም ይሠራል፣ ግለጫ፣ አድራሻ ማዘመ እና ማገጣጠሚያ ምርጥን በአንድ ጥቋይ ያጣምራል፣ ያሸነፈውን ፍሎ እና የተባባሪውን አድራሻ ይመልሳል።
