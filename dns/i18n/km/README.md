[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

កម្រិតដោះស្រាយ DNS នៃ hio។ វាអនុវត្តការស្វែងរកឈ្មោះ domain ក្នុង runtime អស៊ីនគ្វីនកណ្តុរតែមួយ ដោយមិនបោះបង់ការកាក់សំឡាញ់បង្គាំងដូច `getaddrinfo` ទៅក្នុង thread pool ទៀតទេ។ Socket មកពី [hio_net](https://docs.rs/hio_net) ហើយព្រឹត្ធសម្រាប់ driver ផ្ញើ/ទទួលមកពី [hio_trait](https://docs.rs/hio_trait)។

កំណត់សារស្វែងរកត្រូវបានសរសេរទៅក្នុង buffer stack ថេរ ហើយការឆ្លើយតបត្រូវបានវិភាគលើសារដើម។ លទ្ធផលវិភាគត្រូវបានរក្សាទុកក្នុង cache តាម TTL នៅក្នុង core ហើយស្វែងរកបន្តជាមួយគ្នាដែលមានឈ្មោះដូចគ្នានឹងផ្ញើសារបណ្តាញតែម្តងប៉ុណ្ណោះ។ ឈ្មោះ domain dual-stack ត្រូវបានវិភាគ `A` និង `AAAA` បន្តជាមួយគ្នាតាម RFC 8305 បន្ទាប់មកប្រើបញ្ជី address ដែលវិលវាគ្នាដើម្បីប្រកួតការភ្ជាប់។

## លក្ខណៈសំខាន់

- ការ encode/decode ដោយមិនប្រើ heap ពង្រុំ៖ `encode_query` សរសេរសំណួរទៅក្នុង array stack 512 បាយត ហើយ `decode_reply` អានការឆ្លើយតបនៅទីកន្លែងដើម។ Compression pointer ទទួលស្គាល់តែការលោតទៅខាងក្រោយស្អាត ដោយចំនួនការលោត ព្រំដែនគោលដៅ និងប្រវែងឈ្មោះទាំងអស់មានដែនកំណត់ ហើយ pointer រង្វិលមិនល្អនឹងទទួលបាន `PointerLoop` ឬ `MalformedPkt`។
- Cache TTL រឹងមាំ៖ LRU ចង្អុកទ្វេដែលមានដែនកំណត់ថេរ ដោយ slot ត្រូវបានប្រើវិញពី chain ទទេ ហើយ cache មិនកើនឡើងបន្ទាប់ពីឈានដល់ដែន។ ចំណុចមួយៗកត់ត្រង់ពេលវេលាផុតកម្លាំងដាច់ដោយឡែក ហើយ hook ស្តុបត្រឡប់ 1 Hz នឹងបំបែកចំណុចផុតកម្លាំង។
- ការផ្សំស្វែងរកក្នុងការដំណើរការ៖ ស្វែងរកបន្តជាមួយគ្នាដូចគ្នានៅ `(domain, type)` ចែករំលែក `Notify` មួយ មានតែអ្នកហៅដំបូងបង្អស់ទើបប្រើបណ្តាញ អ្នកហៅផ្ទុកនៅបន្ទាប់ពីដឹង អានលទ្ធផលដូចគ្នា។ ពេលដែល leader ត្រូវបានលុបចោល លទ្ធផល timeout ក៏ត្រូវបានប្រកាសផងដែរ អ្នកមកក្រោយមិនត្រូវបាន stop ជាពេលវែងទេ។
- ប្រកួត dual-stack៖ ដំបូងស្វែងរក `AAAA` និង `A` បន្តជាមួយគ្នា ក្រុមដែលជោគជ័យត្រូវបានប្រើភ្លាមៗ។ ពេល `A` ជោគជ័យមុន ក្រុមផ្សេងទទួលបានពេលវេលា 50 មីលីវិនាទ្យដើម្បីឆាន់។ ពេលដែលក្រុមមួយបរាជ័យ ឬទទេ ក្រុមផ្សេងបន្តរង់ចាំរហូតដល់ស្វែងរករបស់ខ្លួន timeout មិនបោះបង់មុនពេលឈានដល់បរាជ័យក្រុមតែមួយទេ។ ពេលភ្ជាប់ តម្រៀបតាម IPv6, IPv4 ក្នុងរបៀបវិលវាគ្នា ដំណើរការព្យាយាមជាមួយគ្នាដោយចន្លោះពេល 250 មីលីវិនាទ្យ។ ពេលព្យាយាមតែមួយដែលកំពុងដំណើរការបរាជ័យ ភ្លាមៗដំណើរការ address បន្ទាប់ ការភ្ជាប់ជោគជ័យដំបូងបង្អស់នឹងលុបចោលការងារបរាជ័យទាំងអស់ និងស្តារ socket របស់វាវិញ។
- ផ្លូវ UDP និង TCP ពីរ៖ ការឆ្លើយតបធម្មតាប្រើ UDP។ ពេលដែលលក្ខណៈ `tcp` ត្រូវបានបើក និង driver អនុវត្ត `TcpDriver` ការឆ្លើយតបដែលមានទម្រន់ truncation នឹងត្រូវបានផ្លាស់ប្តូរជាស្វែងរក TCP ជាមួយ prefix ប្រវែង 2 បាយត្ខាត់ស្វ័យប្រវត្តិ។
- ការកំណត់ប្រព័ន្ធ៖ `load_system_cfg` អាន `/etc/resolv.conf` និង `/etc/hosts`។ ពេលដែលឯកសារបាត់ ត្រឡប់ទៅ `127.0.0.1:53` និងបញ្ជី host ទទេ ឥរិយាបថនៅក្នុងបរិបទ sandbox និង Miri នឹងរក្សាស្ថេរភាព។

## រចនាសម្ព័ន្ធម៉ូឌុល

- `src/codec.rs`៖ `QType`, `encode_query`, `decode_reply`, `DnsReply` និងការការពារ compression pointer។
- `src/conf.rs`៖ `DnsCfg`, `parse_resolv_conf`, `parse_host_file` និង `load_system_cfg`។
- `src/cache.rs`៖ `DnsCache`, `QueryKey`, បញ្ជី slot LRU និងការផ្សំស្វែងរកក្នុងការដំណើរការ។
- `src/resolver.rs`៖ `Resolver` ខ្លឹមសម្រាប់បញ្ជី host, cache, ស្វែងរក UDP និងការត្រឡប់ទៅ TCP។
- `src/eyeball.rs`៖ ការវិលវាគ្នា address, ប្រកួតវិភាគ dual-stack និងប្រកួតការភ្ជាប់។
- `examples/dns_resolve.rs`៖ បង្ហាញពេញលេញអំពីវិភាគ, ការវិលវាគ្នា address និងការប្រកួត។

## ឧទាហរណ៍នៃការប្រើប្រាស់

ឧទាហរណ៍ពេញលេញអាចដំណើរការខាងក្រោមត្រូវគ្នានឹង `examples/dns_resolve.rs`៖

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

## ច្បាសវិភាគ

`Resolver::resolve` ទទួលតម្លៃតាមលំដាប់បញ្ជី host, cache TTL, ការផ្សំក្នុងការដំណើរការ, ស្វែងរក UDP ហើយត្រឡប់បញ្ជី address នៃ type ដែលបានសុំ។ ឈ្មោះ domain នឹងត្រូវបានប្តូរទៅជាអក្សរតូចដោយស្តង់ដារ និងដកចំណុចចុងក្រោយចោល ឯ IP literal នឹងត្រឡប់ខ្លួនឯងផ្ទាល់។

`Resolver::resolve_auto` អាចប្រើបានពេលដែលលក្ខណៈ `tcp` ត្រូវបានបើក។ វាដំបូងប្រើផ្លូវ UDP ដូចគ្នា បន្ទាប់ពីទទួលបានទម្រន់ truncation នឹងផ្លាស់ប្តូរជាស្វែងរក TCP ដោយស្វ័យប្រវត្តិ ហើយសរសេរលទ្ធផលពេញលេញទៅក្នុង cache ដដែល។

`connect_happy` ដូចគ្នាប្រើ `Resolver::resolve_auto` ដើម្បីវិភាគ address dual-stack ដូច្នេះការឆ្លើយតប UDP ដែលត្រូវបាន truncation នឹងដំណើរការ TCP មុន ទើបបន្តទៅប្រកួតការភ្ជាប់។

`Resolver::new` ប្រើកន្ត្រាក់ប្រព័ន្ធ និង cache លំនាំដើម។ `Resolver::with_cache` ទទួល cache កំណត់ផ្ទាល់ខ្លួន ងាយស្រួលសម្រាប់ការធ្វើតេស្ត ឬចែករំលែកលទ្ធផលដែលមានរួចជាស្រេច។

## ច្បាស encode/decode

`QType` តំណាងឱ្យ `A` ឬ `AAAA`។ `encode_query` សរសេរស្វែងរក recursive មួយទៅក្នុង array 512 បាយតរបស់អ្នកហៅ ហើយត្រឡប់ប្រវែង។ `decode_reply` ពិនិត្យ transaction number, ទីតាំង response និង compression pointer ដើម្បីទាញយកទម្រន់ truncation, TTL តូចបំផុត និងកំណត់ address។

## ច្បាសកំណត់

`DnsCfg` រក្សាទុកបញ្ជី name server, បញ្ជី host, timeout ម្តង និងចំនួនវេន retry។ Timeout លំនាំដើម 250 មីលីវិនាទ្យ retry ពីរវេន។

`parse_resolv_conf` និង `parse_host_file` ជាអនុគមន៍វិភាគអត្ថបទសាមញ្ញ មិនមានការប្រើប្រាស់ file system ទេ។ `load_system_cfg` អានឯកសាររបស់ platform ហើយបំពេញកំណត់។ ពេលដែលឯកសារមិនមាន រក្សា server loopback និងបញ្ជី host ទទេ។

## ច្បាស cache

`DnsCache` រក្សាទុកបញ្ជី address ដោយប្រើ `QueryKey` ជា key។ `insert` សរសេរតាម TTL កម្រិតវិនាទ្យ `get` អាន និងបរិបង្ហាញលំដាប់ LRU `evict_expired` បំបែកចំណុចផុតកម្លាំងភ្លាមៗ។ ពេលដែល cache ត្រូវបានបង្កើត បើបានចូលក្នុង context core រួចហើយ ដឹងការចុះឈ្មោះ hook ស្តុបត្រឡប់ 1 Hz ដោយស្វ័យប្រវត្តិ។

## ច្បាសប្រកួត

`interleave_addr_li` បង្កើតបញ្ជីអាស៊ីច្បាប់គោលដៅតាមរបៀបវិលវាគ្នារវាង IPv6 និង IPv4។

`race_resolve` វិភាគ address ទាំងពីរក្រុមបន្តជាមួយគ្នា ក្រុមដែលមកដល់មុនត្រូវបានប្រើភ្លាមៗ ក្រុមផ្សេងទទួលបានពេលវេលា 50 មីលីវិនាទ្យដើម្បីឆាន់។

`race_connect` ដំណើរការព្យាយាមការភ្ជាប់ម្តងមួយៗតាមចន្លោះពេលដែលបានកំណត់ បន្ទាប់ពីលទ្ធផលជោគជ័យដំបូងត្រឡប់មកវិញ លុបចោលការងារផ្សេងទាំងអស់។

`connect_happy` អាចប្រើបានពេលដែលលក្ខណៈ `tcp` ត្រូវបានបើក ផ្សំវិភាគ ការវិលវាគ្នាអាស៊ីច្បាប់ និងប្រកួតការភ្ជាប់ជាការហៅតែមួយ ហើយត្រឡប់ stream ដែលឈ្នះ និងអាស៊ីច្បាប់ភាគីចម្ងាយ។
