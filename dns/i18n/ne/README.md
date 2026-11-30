[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio को DNS विश्लेषण परत। यो एकल-कर्नेल असिंक्रोनस रनटाइममा डोमेन नाम प्रश्न पूरा गर्दछ, र `getaddrinfo` जस्ता सिंक ब्लकिङ कॉलहरू थ्रेड पूलमा पठाउँदैन। सकेटहरू [hio_net](https://docs.rs/hio_net) बाट आउँछन्, र भेटन-पठाउन ड्राइभर सम्बन्धी [hio_trait](https://docs.rs/hio_trait) बाट आउँछन्।

प्रश्न पैकेटहरू स्थिर स्ट्याक बफरमा लेखिन्छन्, र प्रतिक्रिया मूल पैकेटमा नै विश्लेषण गरिन्छ; विश्लेषण परिणामहरू TTL अनुसार न्युक्लियसभित्र क्यासिक गरिन्छ, र एउटै नामका समानान्तर प्रश्नहरूले एकैपटक मात्र नेटवर्क पैकेट पठाउँछन्। डुअल-स्ट्याक डोमेनहरू RFC 8305 अनुसार `A` र `AAAA` लाई समानान्तर रूपमा विश्लेषण गरिन्छ, र त्यसपछि छुट्याइएको ठेगाना सूचीद्वारा कनेक्सन रेस गरिन्छ।

## मुख्य विशेषताहरू

- हेप-रहित कन्केटनेसनको कूडेक: `encode_query` ले प्रश्न 512-बिटा स्टाक एरेमा लेख्छ, र `decode_reply` ले मौन स्थानमा प्रतिक्रिया पढ्छ। समकुचित संकेतकले केवल कठोर पछाडि कूद र्ख्छ, कूद संख्या, लक्ष्य सीमा र नाम लम्बाइ सबैमा ऊर्ध्वसमी सीमा छन्, विषालु चक्रीय संकेतकले `PointerLoop` वा `MalformedPkt` प्राप्त गर्नेछ।
- सघन TTL क्यास: स्थिर ऊर्ध्वसीमाको डुअल-लिंक LRU, स्लटहरू खाली लिंक लिस्टबाट पुन:प्रयोग गरिन्छ, क्यास सीमा पुग्दा थप बढ्दैन। प्रत्येक प्रविष्टिले निरपेक्ष समाप्पे समय चिन्ह गर्छ, र 1 Hz रिकोभरी हुकले समाप्पे प्रविष्टिहरू हटाउँछ।
- विद्यमान प्रश्न मर्ज: एउटै `(डोमेन, प्रकार)` का समानान्तर प्रश्नहरूले एउटा `Notify` साझा गर्छन्, र केवल पहिलो कलर्स नेटवर्कमा पहुँच गर्छ, बाँकी कलर्सहरू जागृत भएपछि एउटै परिणाम पढ्छन्। नेतृत्वकर्ता रद्द हुँदा पनि टाइमआउट परिणाम प्रकाशित हुन्छ, र पछिका आउनेहरूले केही अलगाउन छैन।
- डुअल-स्ट्याक रेस: पहिले नै समानान्तर `AAAA` र `A` ले प्रश्न पूछ्छ, सफल परिवारलाई तुरुन्त प्रयोग गरिन्छ; `A` पहिले सफल भएपछि अर्को परिवारलाई 50 मिलिसेकन्डको पछाडि-पछाडि समय दिइन्छ, एउटा परिवार असफल वा खाली भएपछि अर्को परिवार आफ्नो प्रश्न टाइमआउटसम्म पर्खिरहन्छ, एउटा परिवार असफल हुँदा अघि छोड्दैन। कनेक्सन गर्दा IPv6, IPv4 ले कर्नाल-बिचमा क्रमबद्ध गरिन्छ, र 250 मिलिसेकन्ड अन्तरालमा प्रयास सुरु गरिन्छ; एउटा मात्र विद्यमान प्रयास असफल भएपछि तुरुन्त अर्को ठेगाना सुरु गरिन्छ, र पहिलो सफल कनेक्सनले सबै हारेको कार्यहरू रद्द गरी उनका सकेटहरू फिर्ता लिन्छ।
- UDP र TCP दुईवटा बाटो: साधारण प्रतिक्रिया UDP बाट जान्छ; `tcp` विशेषता सक्षम छ र ड्राइभरले `TcpDriver` कार्यान्वयन गर्छ भने, कट्टो प्रतीक भएको प्रतिक्रिया स्वतः दुई-बिटा लम्बाइ प्रस्तावक भएको TCP प्रश्नमा परिणत हुन्छ।
- प्रणाली सेटिंग: `load_system_cfg` ले `/etc/resolv.conf` र `/etc/hosts` पढ्छ। फाइल नभएको अवस्थामा `127.0.0.1:53` र खाली होस्ट सारणीमा फर्किन्छ, र स्यान्डबक्स र Miri वातावरणमा व्यवहार सुसंगत रहन्छ।

## म्याड्युल संरचना

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` र समकुचित संकेतक सुरक्षा।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` र `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU स्लट सारणी र विद्यमान प्रश्न मर्ज।
- `src/resolver.rs`: `Resolver`, जो होस्ट सारणी, क्यास, UDP प्रश्न र TCP फलबर्तीको लागि जिम्मेवार छ।
- `src/eyeball.rs`: ठेगाना कर्नाल, डुअल-स्ट्याक विश्लेषण रेस र कनेक्सन रेस।
- `examples/dns_resolve.rs`: विश्लेषण, ठेगाना कर्नाल र रेसको पूर्ण प्रदर्शन।

## प्रयोग उदाहरण

तलको पूर्ण चलाउन-योग्य उदाहरण `examples/dns_resolve.rs` सँग मेल खान्छ:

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

## विश्लेषण इन्टरफेस

`Resolver::resolve` ले होस्ट सारणी, TTL क्यास, विद्यमान मर्ज, UDP प्रश्नको क्रममा मान लिन्छ, र अनुरोध गरिएको प्रकारको ठेगाना सूची फर्काउँछ। डोमेन नाम सवै क्यारि लेखा र अन्त्यको बिन्दु हटाइन्छ; IP लिटरल आफैं फर्काइन्छ।

`Resolver::resolve_auto` `tcp` विशेषता सक्षम भएको बेला उपलब्ध छ। यो पहिले नै एउटै UDP बाटो अपनाउँछ, कट्टो प्रतीक प्राप्त गरेपछि स्वतः TCP प्रश्नमा परिवर्तन गर्छ, र पूर्ण परिणाम एउटै क्यासमा लेख्छ।

`connect_happy` ले पनि `Resolver::resolve_auto` मार्फत डुअल-स्ट्याक ठेगाना विश्लेषण गर्छ, त्यसैले कट्टो UDP प्रतिक्रिया पहिले नै TCP बाट पूरा हुन्छ, र त्यसपछि कनेक्सन रेसमा प्रवेश गर्छ।

`Resolver::new` ले प्रणाली घडी र डिफोल्ट क्यास प्रयोग गर्छ; `Resolver::with_cache` ले कस्टम क्यास स्वीकार गर्छ, परीक्षण वा अघिल्लो परिणाम साझा गर्न सजिलो बनाउँछ।

## कूडेक इन्टरफेस

`QType` ले `A` वा `AAAA` जनाउँछ। `encode_query` ले कलर्सको 512-बिटा एरेमा एउटा पुनरावृत्ति प्रश्न लेख्छ र लम्बाइ फर्काउँछ; `decode_reply` ले कारोबार नम्बर, प्रतिक्रिया बिट र समकुचित संकेतक प्रमाणित गर्छ, र कट्टो प्रतीक, न्यूनतम TTL र ठेगाना रेकोर्ड निस्क्याउँछ।

## सेटिंग इन्टरफेस

`DnsCfg` ले नाम सर्भर सूची, होस्ट सारणी, एकल टाइमआउट र रिट्राइल चक्र संख्या सञ्चय गर्छ। डिफोल्ट टाइमआउट 250 मिलिसेकन्ड, रिट्राइल दुई चक्र।

`parse_resolv_conf` र `parse_host_file` शुद्ध टेक्स्ट विश्लेषण फन्क्सन हुन्, फाइल सिस्टममा पहुँच गर्दैनन्। `load_system_cfg` ले प्लेटफर्म फाइलहरू पढेर सेटिंग भर्छ; फाइल नभएको अवस्थामा लूपब्याक सर्भर र खाली होस्ट सारणी कायम रहन्छ।

## क्यास इन्टरफेस

`DnsCache` ले `QueryKey` लाई कुञ्जी रूपमा प्रयोग गरेर ठेगाना सूची सञ्चय गर्छ। `insert` ले सेकन्ड-लेभल TTL ले लेख्छ, `get` ले पढेर LRU क्रम ताजा गर्छ, र `evict_expired` ले तुरुन्त समाप्पे प्रविष्टिहरू हटाउँछ। क्यास बनाइँदा न्युक्लियस कन्टेक्सटमा पहिले नै भएर, स्वतः 1 Hz रिकोभरी हुक दर्ता हुन्छ।

## रेस इन्टरफेस

`interleave_addr_li` ले IPv6, IPv4 ले कर्नालमा लक्ष्य ठेगाना सूची बनाउँछ।

`race_resolve` ले दुई परिवारको ठेगाना समानान्तर विश्लेषण गर्छ, पहिले पुगेको परिवार तुरुन्त प्रयोग गरिन्छ, र अर्को परिवारलाई 50 मिलिसेकन्डको पछाडि-पछाडि समय दिइन्छ।

`race_connect` ले निर्दिष्ट अन्तरालमा कनेक्सन प्रयासहरू एउटामा एउटा सुरु गर्छ, र पहिलो सफल परिणाम फर्केपछि बाँकी कार्यहरू रद्द गर्छ।

`connect_happy` `tcp` विशेषता सक्षम भएको बेला उपलब्ध छ, जो विश्लेषण, ठेगाना कर्नाल र कनेक्सन रेस एउटै कलमा मर्ज गर्छ, र विजयी स्ट्रिम र विपक्षी ठेगाना फर्काउँछ।
