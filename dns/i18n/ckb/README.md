[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

ڕەستی ڕوونکردنەوەی DNS ی hio. لە ڕەوانی ڕەوانی یەک-کۆر دا پرسیاری ناوی ڕووبەر ئەنجام دەدات، هەڵگرتنی ڕاستەوخۆی بلۆکی `getaddrinfo` نایدەخاتە پۆلی thread. سوکەتەکان لە [hio_net](https://docs.rs/hio_net) وەرگیراون، ڕێککەوتنی ڕاپەڕینی ڕادەهاویشتن و وەرگرتن لە [hio_trait](https://docs.rs/hio_trait).

پەیامی پرسیار لە بووفەرێکی ستاکی ڕێک دا نووسراو، ڕەسپۆن لەسەر هەمان پەیام ڕوون دەکرێتەوە؛ ئەنجامی ڕوونکردنەوە بەپێی TTL لەناو کۆر دا پاشەکەوت دەکرێت، پرسیارە هاوکاتەکانی ناوی یەکسان تەنیا جارێک پەیامی تۆڕ ڕادەهێنن. ناوی ڕووبەری دوو-ستەک بەپێی RFC 8305 بە ڕاستەوخۆیی `A` و `AAAA` ڕوون دەکرێتەوە، پاشان بە لیستی ناونیشانە بچووککراوەکان ڕەسەنی ڕێکخستنی سوکەت ئەنجام دەدرێت.

## تایبەتمەندیە سەرەکیەکان

- ڕوونکردنەوە و نەخشەکردن بەبێ پێکەوەدانی heap: `encode_query` پرسیارەکە لەسەر ڕیزێکی 512 بایتی ستاک دەنووسێت، `decode_reply` ڕەسپۆن لە شوێنی خۆیدا دەخوێنێتەوە. ئامارە ڕەقەڵەکان تەنیا بۆ ڕێدانی ڕووبەروو مۆحەڵ بەرن، ژمارەی ڕێدانەکان، سنووری ئامانج و درێژی ناو هەموویان سەماوی هەیە، ئاماری ڕەقەڵی ماندووبوو `PointerLoop` یان `MalformedPkt` دەگەڕێنێتەوە.
- کاشی TTL ی پڕ: LRU ی دوو-پەیوەندی بە سەماوی ڕێک، شوێنەکان لە لیستی بێخوێ بەکارهاتنەوە دەکڕێن، دوای گەیشتن بە سەما کاش گەورە ناکات. هەر ژێردەستێک کاتی ڕاستەوخۆی ڕووبوونەوە تۆمار دەکات، ڕیکۆنەری 1 Hz ژێردەستە ڕووبووێوەکان هەڵدەگرێت.
- یەکدەستکردنی پرسیارە ڕاستەوخۆکان: پرسیارە ڕاستەوخۆکانی `(ناوی ڕووبەر، جۆر)` هەمان `Notify` ی بەبەشی دەکەن، تەنیا یەکەم داواکەر تۆڕ دەچێت، باوە داواکەران دوای هێلینەوە هەمان ئەنجام دەخوێنەوە. کاتی هەڵوەشاندنەوەی ڕابەر، ئەنجامی ماوەی کەوتنیش بڵاو دەکرێتەوە، داهاتووان ڕووبڕوونەوە ناکەون.
- دوو-ستەکی ڕەسەن: سەرەتا `AAAA` و `A` یان بە ڕاستەوخۆیی پرسیار دەکرێت، خێڵی سەرکەوتوو ڕاستەوخۆ بەکاردەهێنرێت؛ ئەگەر `A` یەکەم سەرکەوت، خێڵی تر 50 ملی سەکۆ کاتی هەڵگرتنەوەی هەیە، ئەگەر خێڵێک شەکستی هێنا یان بەتاڵ بوو، خێڵی تر بۆ ماوەی کەوتنی خۆی ڕووبڕووبووەوە دەکا، بەهۆی شەکستی خێڵێکی تاک ناوەڕاست ناچێت. لە ڕێکخستنی سوکەت دا بە تەرتیبی IPv6، IPv4 بەشێوەی بچووککراو ڕیز دەکرێن، هەوڵەکان بە 250 ملی سەکۆ ماوە دەست پێدەکەن؛ کاتی شەکستی هەوڵی تاک ڕاستەوخۆ، ناونیشانی داهاتوو ڕاستەوخۆ دەست پێدەکات، یەکەم پەیوەندی سەرکەوتوو هەموو ئەرکە جیاکەوتووەکان هەڵدەوێشێنێت و سوکەتەکانی دەگەڕێنێتەوە.
- دوو ڕێڕەوی UDP و TCP: ڕەسپۆنی ئاسایی بە UDP دەڕوات؛ کاتێک تایبەتمەندی `tcp` چالاکە و ڕاپەڕین `TcpDriver` جێبەجێ دەکات، ڕەسپۆنی هەڵدانی تاق ڕاستەوخۆ دەگۆڕێت بۆ پرسیاری TCP بە پێشوازی دوو بایت درێژی.
- ڕێکخستنی سیستەم: `load_system_cfg` فایلی `/etc/resolv.conf` و `/etc/hosts` دەخوێنێتەوە. کاتی نەبوونی فایل، گەڕانەوە بۆ `127.0.0.1:53` و لیستی خاڵی ناوی ڕووبەر دەکات، لە ژینگەی سانبۆکس و Miri دا ڕەفتار یەکسانە.

## پێکهاتەی مۆدیوولەکان

- `src/codec.rs`: `QType`، `encode_query`، `decode_reply`، `DnsReply` و پاراستن لە ئامارە ڕەقەڵەکان.
- `src/conf.rs`: `DnsCfg`، `parse_resolv_conf`، `parse_host_file` و `load_system_cfg`.
- `src/cache.rs`: `DnsCache`، `QueryKey`، خشتەی شوێنی LRU و یەکدەستکردنی پرسیارە ڕاستەوخۆکان.
- `src/resolver.rs`: `Resolver`، بەرپەرچای لیستی ناوی ڕووبەر، کاش، پرسیاری UDP و گەڕانەوەی TCP.
- `src/eyeball.rs`: بچووککردنەوەی ناونیشان، ڕەسەنی ڕوونکردنەوەی دوو-ستەک و ڕەسەنی ڕێکخستنی سوکەت.
- `examples/dns_resolve.rs`: نموونەی تەواو بۆ ڕوونکردنەوە، بچووککردنەوەی ناونیشان و ڕەسەن.

## نموونەی بەکارهێنان

نموونەی تەواوی کارکردنی خوارەوە لە `examples/dns_resolve.rs` وەکی بوو:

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

## ڕوونی ڕوونکردنەوە

`Resolver::resolve` بە تەرتیبی لیستی ناوی ڕووبەر، کاشی TTL، یەکدەستکردنی ڕاستەوخۆ، پرسیاری UDP بەنرخ دەگرێت، لیستی ناونیشانەکانی جۆری داواکراو دەگەڕێنێتەوە. ناوی ڕووبەر هەموو ڕەق دەکرێت و خاڵی دواوە لابراو دەکرێت؛ ناونیشانی IP ڕاستەوخۆ خۆی دەگەڕێنێتەوە.

`Resolver::resolve_auto` کاتی چالاکبوونی تایبەتمەندی `tcp` بەکاردێت. سەرەتا ڕێڕەوی یەکسانە UDP تێدەپەڕێنێت، دوای وەرگرتنی ئاماری هەڵدان ڕاستەوخۆ بە TCP پرسیار دەکات و ئەنجامی تەواو لە کاشی هەمان شوێدا دەنووسێت.

`connect_happy` هەروەها لە ڕێگای `Resolver::resolve_auto` ناونیشانە دوو-ستەکی ڕوون دەکاتەوە، بۆیە ڕەسپۆنی UDP ی هەڵدراو سەرەتا بە TCP تەواو دەکرێت، پاشان دەچێتە ڕەسەنی ڕێکخستنەوە.

`Resolver::new` کاتێکی سیستەم و کاشی بڕوا بەکاردەهێنێت؛ `Resolver::with_cache` کاشی جیاواز قبوڵ دەکات، بۆ تاقیکردنەوە یان بەبەشی ئەنجامی ڕەسەن.

## ڕوونی ڕوونکردنەوە و نەخشەکردن

`QType` `A` یان `AAAA` ڕەندە دەکات. `encode_query` لەسەر ڕیزی 512 بایتی داواکەر پرسیارێکی ڕاستەوخۆ (recursive) دەنووسێت و درێژی دەگەڕێنێتەوە؛ `decode_reply` ژمارەی کارگێرایی، بیتی ڕەسپۆن و ئامارە ڕەقەڵەکان دڵڕێزان دەکات، ئاماری هەڵدان، کەمترین TTL و تۆمارە ناونیشانەکان دەست دەکات.

## ڕوونی ڕێکخستن

`DnsCfg` لیستی ڕوونخوازەکان، لیستی ناوی ڕووبەر، ماوەی کەوتنی تاک و ژمارەی هەوڵەوەردان ڕێک دەکات. ماوەی کەوتنی بڕوا 250 ملی سەکۆ، دوو هەڵەوەردان.

`parse_resolv_conf` و `parse_host_file` فەنکشنە ڕوونکردنەوەی ڕەقەڵن، سیستەمی فایل تێدەپەڕێنن. `load_system_cfg` فایلی پلاتفۆرم دەخوێنێتەوە و ڕێکخستن پڕ دەکات؛ کاتی نەبوونی فایل، ڕوونخوازی گەڕانەوە (loopback) و لیستی خاڵی ناوی ڕووبەر بەجێی دەمێنێت.

## ڕوونی کاش

`DnsCache` بە `QueryKey` وەک کلیل لیستی ناونیشانەکان پاشەکەوت دەکات. `insert` بە سەندی TTL دەنووسێت، `get` دەخوێنێتەوە و ڕیزبەندی LRU نوێ دەکاتەوە، `evict_expired` ڕاستەوخۆ ژێردەستە ڕووبووێوەکان هەڵدەگرێت. کاتی دروستکردنی کاش، ئەگەر پێشتر لە ژینگەی کۆر دا بووبێت، ڕیکۆنەری 1 Hz ڕاستەوخۆ تۆمار دەکرێت.

## ڕوونی ڕەسەن

`interleave_addr_li` بە تەرتیبی IPv6، IPv4 لیستی ناونیشانە ئامانجەکان بەشێوەی بچووککراو دروست دەکات.

`race_resolve` دوو خێڵ ناونیشان بە ڕاستەوخۆیی ڕوون دەکاتەوە، خێڵی یەکەم ڕاستەوخۆ بەکاردەهێنرێت، خێڵی تر 50 ملی سەکۆ کاتی هەڵگرتنەوەی هەیە.

`race_connect` بە ماوەی دابینکراو یەک بە یەک هەوڵی پەیوەندی دەست پێدەکات، یەکەم ئەنجامی سەرکەوتوو گەڕاوەوە بەر، مایەی ئەرکەکان هەڵدەوێشێنێت.

`connect_happy` کاتی چالاکبوونی تایبەتمەندی `tcp` بەکاردێت، ڕوونکردنەوە، بچووککردنەوەی ناونیشان و ڕەسەنی ڕێکخستن لە یەک داواکارییدا دەکات، خاڵی سەرکەوتوو و ناونیشانی پەیوەندیکەر دەگەڕێنێتەوە.
