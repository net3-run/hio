[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio चे DNS संकलन स्तर. ते एका एक-न्यूक्लस एसिंक्रोनस रनटाइममध्ये डोमेननेम क्वेरी पूर्ण करतो, आता `getaddrinfo` सारखे सिंक्रोनस ब्लॉकिंग कॉल थ्रेड पूलमध्ये टाकत नाही. सॉकेट [hio_net](https://docs.rs/hio_net) मधून येतात, पाठव-स्वीकार ड्रायव्हर करार [hio_trait](https://docs.rs/hio_trait) मधून येतो.

क्वेरी मेसेज एका स्थिर स्टाक बफरमध्ये लिहिला जातो, रिस्पॉन्स मूळ मेसेजवरच पार्स केला जातो; संकलित निकाल TTL प्रमाणे न्यूक्लिअसमध्ये कॅश केले जातात, समान नावाच्या एकाच वेळी असलेल्या क्वेरी फक्त एकदा नेटवर्क मेसेज पाठवतात. डुअल-स्टॅक डोमेननेम RFC 8305 नुसार `A` व `AAAA` एकाच वेळी संकलित करून, नंतर इंटरलीव्हड पत्ता यादीने कनेक्शन रेस करतात.

## मुख्य वैशिष्ट्ये

- हीप जोडणीशिवाय एनकोडिंग-डीकोडिंग: `encode_query` प्रश्न 512 बायट स्टाक अॅरेमध्ये लिहितो, `decode_reply` त्याच ठिकाणी रिस्पॉन्स वाचतो. कॉम्प्रेस्ड पॉइंटर्सकडे फक्त कडक मागील-कडील जंपस परवानगी असतात, जंप गणना, टार्गेट सीमा आणि नावाची लांबत या सर्वांवर मर्यादा आहेत; दुर्भावनापूर्ण सर्कल पॉइंटर्स कडे `PointerLoop` किंवा `MalformedPkt` मिळते.
- संघटित TTL कॅश: स्थिर मर्यादेच्या डबल-लिंक LRU, स्लॉट्स रिक्त लिस्टमधून पुन्हा वापरले जातात, कॅश मर्यादेला पोहोचल्यावर आणखी वाढत नाही. प्रत्येक प्रविष्टीत निरपेक्ष इस्पिरेशन वेळ नोंदवली जाते, 1 Hz रिक्लेशन हुक उद्गाळलेल्या प्रविष्टी कडवतो.
- चालू क्वेरी जुळवणी: सारखी `(डोमेननेम, प्रकार)` एकाच वेळी असलेल्या क्वेरीं एकाच `Notify` वापरतात, फक्त पहिला कॉलर नेटवर्ककडे जातो, उरलेले कॉलर्स जागृत झाल्यावर त्याच निकाल वाचतात. नेतृत्व रद्द झाल्यासही टाइमआउट निकाल प्रकाशित केला जातो, नंतर आलेले कायमचे अडत नाहीत.
- डुअल-स्टॅक रेस: आधीच एकत्र `AAAA` व `A` क्वेरी केली जाते, यशस्वी झालेल्या कुळाला तत्काळ वापर; `A` आधी यशस्वी झाल्यास दुसऱ्या कुळाला 50 मिलीसेकंद चास-वेळ मिळते, एका कुळाच्या अपयशाकिंवा रिकाम असल्यास दुसरे कुळ स्वतःच्या क्वेरी टाइमआउटपर्यंत थांबते, एका कुळाच्या अपयशाकडे लगेच सोडत नाही. कनेक्शन करताना IPv6, IPv4 विरोधाभासक्रमाने मांडले जातात, 250 मिलीसेकंद अंतराने प्रयत्न सुरू केले जातात; एकमेव चालू प्रयत्न अपयशस्वी झाल्यास लगेच पुढील पत्ता सुरू करतो, पहिले यशस्वी कनेक्शन सारे हारलेले टास्क रद्द करून त्यांचे सॉकेट परत आणते.
- UDP व TCP दोन पाठ्या: सामान्य रिस्पॉन्स UDP मधून जातो; `tcp` वैशिष्ट्य सुरू असून ड्रायव्हरने `TcpDriver` अमलबोधित केले असल्यास, ट्रंकेट फ्लॅग असलेला रिस्पॉन्स आपोआप दोन-बायट लांबत पूर्ववर्तनीय TCP क्वेरीमध्ये बदलतो.
- सिस्टम कॉन्फिगरेशन: `load_system_cfg` `/etc/resolv.conf` व `/etc/hosts` वाचते. फाइल्स नसल्यास `127.0.0.1:53` व रिकामी होस्ट टेबलकडे परतते, सँडबॉक्स व Miri पर्यावरणात वागणूक सारखी राहते.

## मॉड्यूल रचना

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` व कॉम्प्रेस्ड पॉइंटर सुरक्षा.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` व `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU स्लॉट टेबल व चालू क्वेरी जुळवणी.
- `src/resolver.rs`: `Resolver`, होस्ट टेबल, कॅश, UDP क्वेरी व TCP फॉलबॅकची जबाबदारी.
- `src/eyeball.rs`: पत्ते इंटरलीव्हिंग, डुअल-स्टॅक संकलन रेस व कनेक्शन रेस.
- `examples/dns_resolve.rs`: संकलन, पत्ते इंटरलीव्हिंग व रेसचा संपूर्ण डेमो.

## वापराचे उदाहरण

खालील संपूर्ण चालू केल्या जाणारे उदाहरण `examples/dns_resolve.rs` शी संबंधित आहे:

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

## संकलन इंटर्फेस

`Resolver::resolve` होस्ट टेबल, TTL कॅश, चालू जुळवणी, UDP क्वेरी या क्रमाने मूल्य घेतो, विचारलेल्या प्रकाराची पत्ता यादी परत देतो. डोमेननेम हे सारख्याने लोमॅजरीमध्ये बदलले जाते व शेवटचा बिंदू काढून टाकला जातो; IP लिटरल स्वतः परत देतो.

`Resolver::resolve_auto` `tcp` वैशिष्ट्य सुरू असताना उपलब्ध आहे. ते आधी तीच UDP पाठ वापरते, ट्रंकेट फ्लॅग मिळाल्यावर आपोआप TCP क्वेरीकडे वळते व संपूर्ण निकाल त्याच कॅशमध्ये लिहितो.

`connect_happy` सुद्धा `Resolver::resolve_auto` मधून डुअल-स्टॅक पत्ते संकलित करतो, त्यामुळे ट्रंकेट UDP रिस्पॉन्स आधी TCP पाठ नेतो, नंतर कनेक्शन रेसमध्ये प्रवेश करतो.

`Resolver::new` सिस्टम क्लॉक व डिफॉल्ट कॅश वापरतो; `Resolver::with_cache` कस्टम कॅश घेतो, जे टेस्ट किंवा मौजूद निकालांच्या सामावण्यासाठी सोयीचे आहे.

## एनकोडिंग-डीकोडिंग इंटर्फेस

`QType` `A` किंवा `AAAA` दर्शवते. `encode_query` कॉलरच्या 512 बायट अॅरेमध्ये एक रेकर्सिव क्वेरी लिहितो व लांबत परत देतो; `decode_reply` ट्रांझेक्शन नंबर, रिस्पॉन्स बिट व कॉम्प्रेस्ड पॉइंटर्स तपासतो, ट्रंकेट फ्लॅग, किमान TTL व पत्ता रेकॉर्ड काढतो.

## कॉन्फिगरेशन इंटर्फेस

`DnsCfg` नेम सर्व्हर यादी, होस्ट टेबल, एकदाची टाइमआउट व रिट्राय राऊंड्स जतन करते. डिफॉल्ट टाइमआउट 250 मिलीसेकंद, रिट्राय दोन राऊंड.

`parse_resolv_conf` व `parse_host_file` शुद्ध टेक्स्ट पार्सिंग फंक्शन्स आहेत, फाइल सिस्टमकडे जात नाहीत. `load_system_cfg` प्लॅटफॉर्म फाइल्स वाचून कॉन्फिगेशन भरतो; फाइल नसल्यास लूपबॅक सर्व्हर व रिकामी होस्ट टेबल राखून ठेवतो.

## कॅश इंटर्फेस

`DnsCache` `QueryKey` किल्ली म्हणून पत्ता यादी जतन करते. `insert` सेकंद-स्तरीय TTL ने लिहितो, `get` वाचून LRU क्रम रनूफ्रेश करतो, `evict_expired` उद्गाळलेल्या प्रविष्टी लगेच कडवतो. कॅश तयार करताना जर न्यूक्लिअस कॉन्टेक्स्टमध्ये आले असले, तर आपोआप 1 Hz रिक्लेशन हुक नोंदवला जातो.

## रेस इंटर्फेस

`interleave_addr_li` IPv6, IPv4 विरोधाभासक्रमाने टार्गेट पत्ता यादी तयार करते.

`race_resolve` दोन्ही पत्ता कुळांचे एकाच वेळी संकलन करतो, आधी आलेले कुळ तत्काळ वापरले जाते, दुसऱ्या कुळाला 50 मिलीसेकंद चास-वेळ मिळते.

`race_connect` दिलेल्या अंतराने एक-एक करून कनेक्शन प्रयत्न सुरू करतो, पहिला यशस्वी निकाल परत आल्यावर उरलेले टास्क रद्द करतो.

`connect_happy` `tcp` वैशिष्ट्य सुरू असताना उपलब्ध आहे, संकलन, पत्ते इंटरलीव्हिंग व कनेक्शन रेस एकाच कॉलमध्ये विलीन करते, जिंकलेली स्ट्रीम व विरुद्ध पत्ता परत देतो.
