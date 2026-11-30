[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ৰ DNS প্ৰতিৰূপণ স্তৰ। ই একক-কোৰ প্ৰতি-সময় চলনত ডমেইন সোধা সম্পূৰ্ণ কৰে, `getaddrinfo`-ৰ দৰা এক-সময় ৰুদ্ধকাৰী কলক আৰু থ্ৰেড-পুলত নহে। স'কেট [hio_net](https://docs.rs/hio_net)ৰ পৰা আহে, প্ৰেৰণ-প্ৰাপ্ত ড্ৰাইভাৰ চুক্তি [hio_trait](https://docs.rs/hio_trait)ৰ পৰা আহে।

সোধা প্ৰতিলিপি স্থিৰ স্টেক বুফাৰত লিখা হয়, প্ৰতিশ্ৰুতি সেই একেই প্ৰতিলিপিৰ ওপৰত প্ৰতিৰূপণ কৰা হয়; প্ৰতিৰূপণ ফলাফল TTL অনুসৰি কৰ-অন্তৰ্গত কেছত ৰখা হয়, একেই নামৰ সমান্তৰাল সোধাই একেদুৰা নেটৱৰ্ক প্ৰতিলিপি পাঠায়। দ্বৈত-ষ্টেক ডমেইন RFC 8305 অনুসৰি সমান্তৰাৱৈ `A` আৰু `AAAA` প্ৰতিৰূপণ কৰে, তাৰ পিছত পাৰ্থক্যপূৰ্ণ ঠিকানা তালিকাই জিৰীয়া সংযোগ স্থাপন কৰে।

## মূল বৈশিষ্ট্য

- হিপ-যোগ নাই-কোৰ এনক'ড-ডিক'ড: `encode_query`-ই সোধা 512 বাইট স্টেক অৰেয়াত লিখে, `decode_reply`-ই স্থানত প্ৰতিশ্ৰুতি পঢ়ে। সংকোচন পইণ্টাৰে কেৱল কঠোৰ পিছ-লৈ সৰ্জন অনুমোদন কৰে, সৰ্জন সংখ্যা, লক্ষ্য সীমা আৰু নামৰ দৈৰ্ঘ্যৰ সকলোৰে সীমা আছে, মনুকীৰ্ণ চক্ৰ পইণ্টাৰে `PointerLoop` বা `MalformedPkt` পাব।
- সংকোচিত TTL কেছ: স্থিৰ সীমাৰ দ্বৈত-সংযুক্ত LRU, স্লটক নিঃসংকট লিন্কড লিস্টৰ পৰা পুনৰ্ব্যৱহাৰ কৰা হয়, কেছ সীমাৰ পিছত আৰু বৃদ্ধি নহয়। প্ৰতিটো প্ৰবিষ্টিত পৰম নিৰ্মাণ-পৰোপৰ কাল ৰেক'ড কৰা হয়, 1 Hz পুনৰুদ্ধাৰ হুকিয়ে নিৰ্মাণ-পৰোপৰ প্ৰবিষ্টিত মুছ যায়।
- পথত থকা সোধা সংযোজন: একেই `(ডমেইন, প্ৰকাৰ)`-ৰ সমান্তৰাল সোধাই একেটা `Notify` ভাগ কৰে, কেৱল প্ৰথম কলকাৰেই নেটৱৰ্কত প্ৰৱেশ কৰে, বাকী কলকাৰে সজাগ কৰাৰ পিছত একেই ফলাফল পঢ়ে। নেতাক বাতিল কৰিলেও টাইম-আউট ফলাফল প্ৰকাশ কৰা হয়, পিছৰ কলকাৰে স্থায়ীভাৱে ঠেক নাথাকে।
- দ্বৈত-ষ্টেক জিৰীয়া: প্ৰথমে একেৰাহে `AAAA` আৰু `A` সোধা কৰা হয়, সফল পৰিয়ালেই তৎক্ষণাত ব্যৱহাৰ কৰে; `A`-ই প্ৰথমে সফল হ'লে আনটো পৰিয়ালে 50 মিলিছেকেণ্ডৰ পিছত কৰা সুবিধা পায়, কোনো পৰিয়াল ব্যৰ্থ বা খালী হ'লে আনটো পৰিয়ালে নিজৰ সোধা টাইম-আউটলৈকে অপেক্ষা কৰে, এক পৰিয়ালৰ ব্যৰ্থতাত আগতীয়াকৈ ত্যাগ নকৰা হয়। সংযোগ স্থাপনৰ সময়ত IPv6, IPv4 পাৰ্থক্যপূৰ্ণ কৰি সজা হয়, 250 মিলিছেকেণ্ডৰ মাজলৈ প্ৰত্যাখ্যা আৰম্ভ কৰা হয়; একমাত্ৰ পথত থকা প্ৰত্যাখ্যা ব্যৰ্থ হ'লে তৎক্ষণাত পৰৱৰ্তী ঠিকানা আৰম্ভ কৰা হয়, প্ৰথম সফল সংযোগে সকলো হাৰাওঁৱা কাম বাতিল কৰি সিংহাৰ স'কেট পুনৰুদ্ধাৰ কৰে।
- UDP আৰু TCP-ৰ দুটা পথ: সাধাৰণ প্ৰতিশ্ৰুতি UDP-ৰে যায়; `tcp` বৈশিষ্ট্য সক্রিয় আৰু ড্ৰাইভাৰে `TcpDriver` অনুসৰণ কৰে তেতিয়া, কাটা চিন থকা প্ৰতিশ্ৰুতি স্বয়ংক্ৰিয়ভাৱে দু-বাইট দৈৰ্ঘ্য পূৰ্বচলনৰ TCP সোধালৈ সলনি হয়।
- প্ৰণালী ছ'ফৰেশ্বিং: `load_system_cfg`-ই `/etc/resolv.conf` আৰু `/etc/hosts` পঢ়ে। ফাইল নাথাকিলে `127.0.0.1:53` আৰু খালী হ'ষ্ট তালিকালৈ ফিৰিয়া যায়, ছেণ্ডবেক আৰু Miri পৰিৱেশত আচৰণ একেই থাকে।

## ম'ডুল গঠন

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` আৰু সংকোচন পইণ্টাৰ সুৰক্ষা।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` আৰু `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU স্লট তালিকা আৰু পথত থকা সোধা সংযোজন।
- `src/resolver.rs`: `Resolver`, হ'ষ্ট তালিকা, কেছ, UDP সোধা আৰু TCP পশ্চাৎগমনৰ প্ৰতীদ্বাৰী।
- `src/eyeball.rs`: ঠিকানা পাৰ্থক্যপূৰ্ণ, দ্বৈত-ষ্টেক প্ৰতিৰূপণ জিৰীয়া আৰু সংযোগ জিৰীয়া।
- `examples/dns_resolve.rs`: প্ৰতিৰূপণ, ঠিকানা পাৰ্থক্যপূৰ্ণ আৰু জিৰীয়াৰ সম্পূৰ্ণ প্ৰদৰ্শন।

## ব্যৱহাৰ উদাহৰণ

তলত দিয়া সম্পূৰ্ণ চলনযোগ্য উদাহৰণ `examples/dns_resolve.rs`-ৰ সৈতে মিলে:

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

## প্ৰতিৰূপণ ইণ্টাৰফেস

`Resolver::resolve`-ই হ'ষ্ট তালিকা, TTL কেছ, পথত সংযোজন, UDP সোধাৰ ক্ৰম অনুসৰি মান লৈ, বিচৰা প্ৰকাৰৰ ঠিকানা তালিকা ঘূৰাই দিয়ে। ডমেইনক একেৰাহে সৰু-আকাৰলৈ সলনি কৰি শেষৰ ড'ট আঁতৰোৱা হয়; IP লিটাৰেলক পোনপটীয়াকৈ নিজকে ঘূৰাই দিয়া হয়।

`Resolver::resolve_auto` `tcp` বৈশিষ্ট্য সক্রিয় কৰিলে ব্যৱহাৰ কৰিব পৰা যায়। ই প্ৰথমে একেই UDP পথৰে যায়, কাটা চিন পোৱাৰ পিছত স্বয়ংক্ৰিয়ভাৱে TCP সোধাত সলনি হয়, আৰু সম্পূৰ্ণ ফলাফলকে একেই কেছত লিখে।

`connect_happy` একেদৰে `Resolver::resolve_auto` ৰ মাজেৰে দ্বৈত-ষ্টেক ঠিকানা প্ৰতিৰূপণ কৰে, সেয়েহে কাটা UDP প্ৰতিশ্ৰুতিয়ে প্ৰথমে TCP-ত পূৰণ কৰে, তাৰ পিছত সংযোগ জিৰীয়াত প্ৰৱেশ কৰে।

`Resolver::new`-ই প্ৰণালী ঘড়ী আৰু ডিফ'ল্ট কেছ ব্যৱহাৰ কৰে; `Resolver::with_cache`-ই প্ৰকৃত কেছ গ্ৰহণ কৰে, পৰীক্ষা বা ইতিমধ্যে থকা ফলাফল ভাগ কৰিবলৈ সুবিধাজনক।

## এনক'ড-ডিক'ড ইণ্টাৰফেস

`QType`-ই `A` বা `AAAA` প্ৰতিনিধি কৰে। `encode_query`-ই কলকাৰৰ 512 বাইট অৰেয়াত এটা পুনৰাবৃত্তি সোধা লিখি দৈৰ্ঘ্য ঘূৰাই দিয়ে; `decode_reply`-ই চৰকাৰী নম্বৰ, প্ৰতিশ্ৰুতি বিট আৰু সংকোচন পইণ্টাৰ পৰীক্ষা কৰি কাটা চিন, ন্যূনতম TTL আৰু ঠিকানা ৰেক'ৰ্ড উলিওৱা কৰে।

## ছ'ফৰেশ্বিং ইণ্টাৰফেস

`DnsCfg`-ই নামৰ ছাৰ্ভাৰ তালিকা, হ'ষ্ট তালিকা, এক-বাৰ টাইম-আউট আৰু পুনৰ প্ৰত্যাখ্যাৰ ফুৰা সংখ্যা ৰাখি থয়। ডিফ'ল্ট টাইম-আউট 250 মিলিছেকেণ্ড, পুনৰ প্ৰত্যাখ্যা দুটা ফুৰে।

`parse_resolv_conf` আৰু `parse_host_file` পুৰো টেক্সট প্ৰতিৰূপণ ফলন, ফাইল ছ'ষ্টেমত প্ৰৱেশ নকৰে। `load_system_cfg`-ই প্ল্যাটফৰ্ম ফাইল পঢ়ি ছ'ফৰেশ্বিং ভৰোৱা কৰে; ফাইল নাথাকিলে লুপব্যাক ছাৰ্ভাৰ আৰু খালী হ'ষ্ট তালিকা ৰখা হয়।

## কেছ ইণ্টাৰফেস

`DnsCache`-ই `QueryKey`-ক কি হিচাপে ব্যৱহাৰ কৰি ঠিকানা তালিকা ৰাখি থয়। `insert`-ই ছেকেণ্ড-স্তৰীয়া TTL-ৰে লিখে, `get`-ই পঢ়ি LRU ক্ৰম চিন্তা কৰে, `evict_expired`-ই নিৰ্মাণ-পৰোপৰ প্ৰবিষ্টিত তৎক্ষণাত মুছ যায়। কেছ সৃষ্টি কৰাৰ সময়ত যদি ইতিমধ্যে কৰ-সংগত প্ৰৱেশ কৰিছে, তেন্তে স্বয়ংক্ৰিয়ভাৱে 1 Hz পুনৰুদ্ধাৰ হুক পঞ্জীয়ন কৰা হয়।

## জিৰীয়া ইণ্টাৰফেস

`interleave_addr_li`-ই IPv6, IPv4 পাৰ্থক্যপূৰ্ণ কৰি লক্ষ্য ঠিকানা তালিকা উৎপন্ন কৰে।

`race_resolve`-ই দুটা পৰিয়ালৰ ঠিকানা সমান্তৰাৱৈ প্ৰতিৰূপণ কৰে, প্ৰথমে আগীয়া পৰিয়ালেই তৎক্ষণাত ব্যৱহাৰ কৰে, আনটো পৰিয়ালে 50 মিলিছেকেণ্ডৰ পিছত কৰা সুবিধা পায়।

`race_connect`-ই নিৰ্দিষ্ট মাজলৈ এটাই এটা সংযোগ প্ৰত্যাখ্যা আৰম্ভ কৰে, প্ৰথম সফল ফলাফল ঘূৰি আহিলে বাকী কামসমূহ বাতিল কৰা হয়।

`connect_happy` `tcp` বৈশিষ্ট্য সক্রিয় কৰিলে ব্যৱহাৰ কৰিব পৰা যায়, প্ৰতিৰূপণ, ঠিকানা পাৰ্থক্যপূৰ্ণ আৰু সংযোগ জিৰীয়া এটাই এক কলত একতৰিত কৰি, বিজয়ী প্ৰবাহ আৰু বিপক্ষ ঠিকানা ঘূৰাই দিয়ে।
