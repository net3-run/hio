[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-এর DNS নিরীক্ষণ স্তর। এটি সিঙ্গেল-কোর অ্যাসিঙ্ক্রোনাস রানটাইমে ডোমেইন ন্যাম কোয়েরি সম্পন্ন করে, আর `getaddrinfo`-এর মতো সিঙ্ক্রোনাস ব্লকিং কলকে থ্রেড পুলে ফেলে দেয় না। সকেট [hio_net](https://docs.rs/hio_net)-এর থেকে আসে, এবং ড্রাইভার চুক্তি [hio_trait](https://docs.rs/hio_trait)-এর থেকে আসে।

কোয়েরি মেসেজ একটি ফিক্সড স্ট্যাক বফারে লেখা হয়, এবং রেসপন্স সেই একই মেসেজের উপর প্যার্স করা হয়; নিরীক্ষণ ফলাফল TTL অনুযায়ী কোর-ইন্টারনালভাবে ক্যাশ করা হয়, একই নামের সমান্তরাল কোয়েরি মাত্র একবার নেটওয়ার্ক মেসেজ পাঠায়। ডুয়াল-স্ট্যাক ডোমেইন RFC 8305 অনুযায়ী সমান্তরালভাবে `A` ও `AAAA` নিরীক্ষণ করে, তারপর ইন্টারলিউভড ঠিকানা তালিকার মাধ্যমে রেস-ভিত্তিক সংযোগ স্থাপন করে।

## মূল বৈশিষ্ট্য

- হিউপ-কনক্যাটেনেশন ছাড়া এনকোডিং-ডিকোডিং: `encode_query` প্রশ্নকে 512 বাইটের স্ট্যাক অ্যারেতে লেখে, `decode_reply` মূল জায়গায় রেসপন্স পড়ে। কমপ্রেসড পয়েন্টার শুধু কঠোরভাবে পিছনে জাম্প করতে দেয়, জাম্প সংখ্যা, টার্গেট বাউন্ডারি ও নামের দৈর্ঘ্যের সীমা রয়েছে, বিপজ্জনক চক্র পয়েন্টার `PointerLoop` বা `MalformedPkt` ফেরত দেবে।
- সংকলন TTL ক্যাশ: নির্ধারিত সীমার ডুয়াল-লিঙ্কড LRU, স্লট ফ্রি লিস্ট থেকে পুনর্ব্যবহার করা হয়, ক্যাশ সীমায় পৌঁছালে আর বৃদ্ধি পায় না। প্রতিটি এন্ট্রি পরম মেয়াদোত্তীর্ণ সময় লেখে, 1 Hz রিকোভারি হুক মেয়াদোত্তীর্ণ এন্ট্রি মুছে ফেলে।
- চলমান কোয়েরি মার্জ: একই `(ডোমেইন, টাইপ)`-এর সমান্তরাল কোয়েরি একটি `Notify` ভাগ করে, শুধু প্রথম কলার নেটওয়ার্ক অ্যাক্সেস করে, বাকি কলাররা জাগানো হওয়ার পর একই ফলাফল পড়ে। লিডার বাতিল হলেও টাইমআউট ফলাফল প্রকাশ করা হয়, পরবর্তী কলাররা স্থায়ীভাবে ঝুলে থাকবে না।
- ডুয়াল-স্ট্যাক রেস: প্রথমে সমান্তরালভাবে `AAAA` ও `A` কোয়েরি করা হয়, সফল পরিবারটি সাথে সাথে ব্যবহৃত হয়; `A` আগে সফল হলে অন্য পরিবারটি 50 মিলিসেকেন্ড পিছন পড়া সময় পায়, একটি পরিবার ব্যর্থ বা খালি হলে অন্য পরিবারটি নিজের কোয়েরি টাইমআউট পর্যন্ত অপেক্ষা করে, একটি পরিবারের ব্যর্থতায় আগেই ত্যাগ করা হয় না। সংযোগ স্থাপনে IPv6, IPv4 ধারাবাহিকভাবে সাজানো হয়, 250 মিলিসেকেন্ড ব্যবধানে চেষ্টা শুরু করা হয়; একমাত্র চলমান চেষ্টা ব্যর্থ হলে সঙ্গে পরের ঠিকানা শুরু করা হয়, প্রথম সফল সংযোগ সমস্ত হারানো টাস্ক বাতিল করে এবং তাদের সকেট পুনরুদ্ধার করে।
- UDP ও TCP — দুটি পথ: সাধারণ রেসপন্স UDP দিয়ে যায়; `tcp` ফিচার চালু এবং ড্রাইভার `TcpDriver` বাস্তবায়ন করলে, ট্রাঙ্কেটেড ফ্ল্যাগ থাকা রেসপন্স স্বয়ংক্রিয়ভাবে দুই-বাইট লেন্থ প্রিফিক্সসহ TCP কোয়েরিতে পরিণত হয়।
- সিস্টেম কনফিগারেশন: `load_system_cfg` `/etc/resolv.conf` ও `/etc/hosts` পড়ে। ফাইল অনুপস্থিত থাকলে ফলব্যাক `127.0.0.1:53` এবং খালি হোস্ট টেবিলে যায়, স্যান্ডবক্স ও Miri পরিবেশে আচরণ সর্বদা অভিন্ন থাকে।

## মডিউল গঠন

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` এবং কমপ্রেসড পয়েন্টার সুরক্ষা।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` এবং `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU স্লট টেবিল এবং চলমান কোয়েরি মার্জ।
- `src/resolver.rs`: `Resolver`, যা হোস্ট টেবিল, ক্যাশ, UDP কোয়েরি ও TCP ফলব্যাকের দায়িত্বে থাকে।
- `src/eyeball.rs`: ঠিকানা ইন্টারলিভিং, ডুয়াল-স্ট্যাক রিজল্যুশন রেস এবং সংযোগ রেস।
- `examples/dns_resolve.rs`: রিজল্যুশন, ঠিকানা ইন্টারলিভিং ও রেসের সম্পূর্ণ প্রদর্শন।

## ব্যবহারের উদাহরণ

নিচের সম্পূর্ণ রানযোগ্য উদাহরণটি `examples/dns_resolve.rs`-এর সাথে মিলে যায়:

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

## রিজল্যুশন ইন্টারফেস

`Resolver::resolve` হোস্ট টেবিল, TTL ক্যাশ, চলমান মার্জ, UDP কোয়েরি — এই ক্রম অনুসরণ করে মান সংগ্রহ করে এবং অনুরোধকৃত টাইপের ঠিকানা তালিকা ফেরত দেয়। ডোমেইন নাম এককভাবে ছোট আকারে রূপান্তরিত এবং শেষের ডট বাদ দেওয়া হয়; IP লিটার্যাল নিজেকেই সরাসরি ফেরত দেয়।

`Resolver::resolve_auto` `tcp` ফিচার চালু থাকলে ব্যবহারযোগ্য। এটি প্রথমে একই UDP পথে চলে, ট্রাঙ্কেটেড ফ্ল্যাগ পেয়ে স্বয়ংক্রিয়ভাবে TCP কোয়েরিতে পরিবর্তন করে, এবং সম্পূর্ণ ফলাফল একই ক্যাশে লেখে।

`connect_happy` একইভাবে `Resolver::resolve_auto`-এর মাধ্যমে ডুয়াল-স্ট্যাক ঠিকানা নিরীক্ষণ করে, তাই ট্রাঙ্কেটেড UDP রেসপন্স প্রথমে TCP-এ পূরণ হয়, তারপর সংযোগ রেসে প্রবেশ করে।

`Resolver::new` সিস্টেম ঘড়ি ও ডিফল্ট ক্যাশ ব্যবহার করে; `Resolver::with_cache` কাস্টম ক্যাশ গ্রহণ করে, যা পরীক্ষা বা বিদ্যমান ফলাফল শেয়ার করার জন্য সুবিধাজনক।

## এনকোড-ডিকোড ইন্টারফেস

`QType` `A` বা `AAAA` নির্দেশ করে। `encode_query` কলারের 512 বাইটের অ্যারেতে একটি রিকার্সিভ কোয়েরি লেখে এবং দৈর্ঘ্য ফেরত দেয়; `decode_reply` ট্রানজ্যাকশন নম্বর, রেসপন্স বিট এবং কমপ্রেসড পয়েন্টার যাচাই করে, ট্রাঙ্কেটেড ফ্ল্যাগ, ন্যূনতম TTL এবং ঠিকানা রেকর্ড নিষ্কার করে।

## কনফিগারেশন ইন্টারফেস

`DnsCfg` নেম সার্ভার তালিকা, হোস্ট টেবিল, একক টাইমআউট ও রিট্রাই রাউন্ড সংখ্যা সংরক্ষণ করে। ডিফল্ট টাইমআউট 250 মিলিসেকেন্ড, রিট্রাই দুটি রাউন্ড।

`parse_resolv_conf` এবং `parse_host_file` বিশুদ্ধ টেক্সট পার্সিং ফাংশন, ফাইল সিস্টেম অ্যাক্সেস করে না। `load_system_cfg` প্ল্যাটফর্ম ফাইল পড়ে এবং কনফিগারেশনে পূরণ করে; ফাইল না থাকলে লুপব্যাক সার্ভার ও খালি হোস্ট টেবিল অপরিবর্তিত থাকে।

## ক্যাশ ইন্টারফেস

`DnsCache` `QueryKey`-কে কী হিসেবে ঠিকানা তালিকা সংরক্ষণ করে। `insert` সেকেন্ড-স্তরের TTL অনুযায়ী লেখে, `get` পড়ে এবং LRU ক্রম হালনাগাদ করে, `evict_expired` সঙ্গে মেয়াদোত্তীর্ণ এন্ট্রি পরিষ্কার করে। ক্যাশ তৈরি করার সময় যদি ইতিমধ্যে কোর কনটেক্সটে প্রবেশ করা হয়, তবে স্বয়ংক্রিয়ভাবে 1 Hz রিকোভারি হুক নিবন্ধিত হয়।

## রেস ইন্টারফেস

`interleave_addr_li` IPv6, IPv4 ধারাবাহিকভাবে টার্গেট ঠিকানা তালিকা তৈরি করে।

`race_resolve` দুটি পরিবারের ঠিকানা সমান্তরালভাবে নিরীক্ষণ করে, আগে পৌঁছানো পরিবারটি সাথে সাথে ব্যবহৃত হয়, অন্য পরিবারটি 50 মিলিসেকেন্ড পিছন পড়া সময় পায়।

`race_connect` নির্ধারিত ব্যবধানে একে একে সংযোগ চেষ্টা শুরু করে, প্রথম সফল ফলাফল ফেরত এলে বাকি সব টাস্ক বাতিল হয়।

`connect_happy` `tcp` ফিচার চালু থাকলে ব্যবহারযোগ্য, রিজল্যুশন, ঠিকানা ইন্টারলিভিং ও সংযোগ রেসকে একটি কলে একত্র করে, এবং বিজयी স্ট্রিম ও পিয়ার ঠিকানা ফেরত দেয়।
