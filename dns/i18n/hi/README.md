[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio का DNS रिज़ॉल्विंग लेयर। यह सिंगल-कोर एसिंक रनटाइम में डोमेन-नेम क्वेरी पूरा करता है और `getaddrinfo` जैसे सिंक ब्लॉकिंग कॉल को अब थ्रेड-पूल में नहीं डालता। सॉकेट [hio_net](https://docs.rs/hio_net) से आते हैं, ट्रांसफ़र ड्राइवर कॉन्ट्राक्ट [hio_trait](https://docs.rs/hio_trait) से आता है。

क्वेरी पैकेट फिक्स्ड स्टैक बफ़र में लिखा जाता है, रिस्पॉन्स उसी पैकेट पर पार्स होता है; पार्स रिज़ल्ट TTL के अनुसार कोर-इंटरनल में कैश किए जाते हैं, समान नाम की कनक़्यूरेंट क्वेरी सिर्फ़ एक बार नेटवर्क पैकेट भेजती है। डुअल-स्टैक डोमेन RFC 8305 के अनुसार `A` और `AAAA` का समानांतर रिज़ॉल्व होता है, फिर इंटरलीव्ड एड्रेस लिस्ट से रेसिंग कनेक्शन स्थापित किया जाता है।

## कोर विशेषताएँ

- हेप-फ्री एनकोडिंग/डिकोडिंग: `encode_query` प्रश्न को 512-बाइट स्टैक एरे में लिखता है, `decode_reply` रिस्पॉन्स को इन-प्लेस पढ़ता है। कॉम्प्रेस्ड पॉइंटर केवल कड़े रिवाइंड जंप की अनुमति देता है; जंप संख्या, टारगेट बाउंडरी और नाम लंबाई की सीमाएँ हैं—मैलिशियस लूप पॉइंटर को `PointerLoop` या `MalformedPkt` मिलेगा।
- कॉम्पैक्ट TTL कैश: फिक्स्ड कैप वाली डुअल-लिंक्ड LRU, स्लॉट फ्री लिस्ट से रियूज़ होते हैं, कैश सीमा के पार बढ़ता नहीं है। हर एंट्री में एब्सोल्यूट एक्सपायरी टाइमस्टैम्प रिकॉर्ड होता है, 1 Hz रिक्लेम हुक एक्सपायर्ड एंट्रीज़ साफ़ कर देता है।
- इन-फ्लाइट क्वेरी मर्जिंग: समान `(डोमेन, टाइप)` की कनक़्यूरेंट क्वेरी एक `Notify` शेयर करती हैं, केवल पहला कॉलर नेटवर्क एक्सेस करता है, बाकी कॉलर वेकअप के बाद उसी रिज़ल्ट को पढ़ते हैं। लीडर की कैंसलेशन पर भी टाइमआउट रिज़ल्ट पब्लिश होता है, बाद वाले कॉलर परमानेंटली हैंग नहीं होते।
- डुअल-स्टैक रेसिंग: पहले `AAAA` और `A` दोनों की क्वेरी समानांतर में भेजी जाती है, सफल फैमिली तुरंत उपयोग में ली जाती है; `A` पहले सफल होने पर दूसरी फैमिली को 50 मिलीसेकंड का कैच-अप टाइम मिलता है, एक फैमिली की विफलता या खाली होने पर दूसरी फैमिली अपनी क्वेरी टाइमआउट तक इंतज़ार करती है, सिंगल-फैमिली विफलता पर प्रीमैटोर देरी नहीं होती। कनेक्शन स्थापना पर IPv6, IPv4 के बारी-बारी क्रम में सॉर्ट किया जाता है, 250 मिलीसेकंड के अंतराल से ट्राय शुरू होते हैं; एकमात्र इन-फ्लाइट ट्राय की विफलता पर अगला एड्रेस तुरंत शुरू होता है, पहली सफल कनेक्शन सभी हारे हुए टास्क कैंसिल कर देती है और उनका सॉकेट रीसाइक्ल कर देती है।
- UDP और TCP दोनो पाथ: नॉर्मल रिस्पॉन्स UDP से जाते हैं; `tcp` फीचर ऑन और ड्राइवर `TcpDriver` इम्प्लीमेंट करता है तो, ट्रंकेट फ्लैग वाला रिस्पॉन्स अपने-आप टू-बाइट लेन्थ प्रीफिक्स वाली TCP क्वेरी में बदल जाता है।
- सिस्टम कॉन्फ़िग: `load_system_cfg` `/etc/resolv.conf` और `/etc/hosts` पढ़ता है। फाइल न मिलने पर `127.0.0.1:53` और खाली होस्ट टेबल पर फॉलबैक होता है, सैंडबॉक्स और Miri एनवायरनमेंट में व्यवहार समान रहता है।

## मॉड्यूल संरचना

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` और कॉम्प्रेस्ड पॉइंटर प्रोटेक्शन।
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` और `load_system_cfg`।
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU स्लॉट टेबल और इन-फ्लाइट क्वेरी मर्जिंग।
- `src/resolver.rs`: `Resolver`, जो होस्ट टेबल, कैश, UDP क्वेरी और TCP फॉलबैक का प्रबंधन करती है।
- `src/eyeball.rs`: एड्रेस इंटरलीविंग, डुअल-स्टैक रिज़ॉल्व रेसिंग और कनेक्ट रेसिंग।
- `examples/dns_resolve.rs`: रिज़ॉलविंग, एड्रेस इंटरलीविंग और रेसिंग का पूर्ण डेमो।

## उपयोग उदाहरण

नीचे दिया गया पूर्ण रननेबल उदाहरण `examples/dns_resolve.rs` के संगत है:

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

## रिज़ॉलविंग इंटरफ़ेस

`Resolver::resolve` होस्ट टेबल, TTL कैश, इन-फ्लाइट मर्जिंग, UDP क्वेरी के क्रम में वैल्यू लेता है और रिक्वेस्टेड टाइप की एड्रेस लिस्ट वापस करता है। डोमेन-नेम यूनिफ़ॉर्मली लोवरकेस में बदला जाता है और अंत का डॉट हटाया जाता है; IP लीटरल सेव वापस होता है।

`Resolver::resolve_auto` तब उपलब्ध है जब `tcp` फीचर ऑन हो। यह पहले उसी UDP पाथ से जाता है, ट्रंकेट फ्लैग मिलने पर अपने-आप TCP क्वेरी में बदलता है, और पूर्ण रिज़ल्ट को उसी कैश में लिखता है।

`connect_happy` भी `Resolver::resolve_auto` के माध्यम से डुअल-स्टैक एड्रेस रिज़ॉल्व करता है, इसलिए ट्रंकड UDP रिस्पॉन्स पहले TCP से पूरा होता है, फिर कनेक्ट रेसिंग में प्रवेश करता है।

`Resolver::new` सिस्टम क्लॉक और डिफ़ॉल्ट कैश उपयोग करता है; `Resolver::with_cache` कस्टम कैश स्वीकार करता है, जिससे टेस्टिंग या मौजूदा रिज़ल्ट शेयरिंग सुविधाजनक होती है।

## एनकोडिंग/डिकोडिंग इंटरफ़ेस

`QType` `A` या `AAAA` का प्रतिनिधित्व करता है। `encode_query` कॉलर की 512-बाइट एरे में एक रेकर्सिव क्वेरी लिखता है और लेन्थ वापस करता है; `decode_reply` ट्रांज़ैक्शन नंबर, रिस्पॉन्स बिट और कॉम्प्रेस्ड पॉइंटर का सत्यापन करता है, ट्रंकेट फ्लैग, मिनिमम TTL और एड्रेस रिकॉर्ड एक्सट्रैक्ट करता है।

## कॉन्फ़िग इंटरफ़ेस

`DnsCfg` नेम सर्वर लिस्ट, होस्ट टेबल, सिंगल टाइमआउट और रिट्राई राउंड संख्या संग्रहीत करती है। डिफ़ॉल्ट टाइमआउट 250 मिलीसेकंड, दो राउंड रिट्राई।

`parse_resolv_conf` और `parse_host_file` शुद्ध टेक्स्ट पार्सिंग फ़ंक्शन हैं, फाइल-सिस्टम एक्सेस नहीं करते। `load_system_cfg` प्लेटफ़ॉर्म फाइलें पढ़कर कॉन्फ़िग भरता है; फाइल न होने पर लूपबैक सर्वर और खाली होस्ट टेबल बनाए रखता है।

## कैश इंटरफ़ेस

`DnsCache` `QueryKey` को की के रूप में एड्रेस लिस्ट संग्रहीत करती है। `insert` सेकंड-लेवल TTL से लिखता है, `get` पढ़ता और LRU क्रम रीफ़्रेश करता है, `evict_expired` तुरंत एक्सपायर्ड एंट्रीज़ साफ़ करता है। कैश बनाने पर यदि कोर कॉन्टेक्स्ट में हो, 1 Hz रिक्लेम हुक अपने-आप रजिस्टर होता है।

## रेसिंग इंटरफ़ेस

`interleave_addr_li` IPv6, IPv4 के बारी-बारी क्रम में टारगेट एड्रेस लिस्ट बनाता है।

`race_resolve` दोनों फैमिलीज़ के एड्रेस समानांतर में रिज़ॉल्व करता है, जो पहले आए उसे तुरंत उपयोग में लाया जाता है, दूसरी फैमिली को 50 मिलीसेकंड का कैच-अप टाइम मिलता है।

`race_connect` दिए गए अंतराल में एक-एक करके कनेक्शन ट्राय शुरू करता है, पहला सफल रिज़ल्ट वापस होने पर बाकी टास्क कैंसिल कर देता है।

`connect_happy` `tcp` फीचर ऑन होने पर उपलब्ध है, रिज़ॉलविंग, एड्रेस इंटरलीविंग और कनेक्ट रेसिंग को एक कॉल में संयोजित करता है, और विजेता स्ट्रीम व पीयर एड्रेस वापस करता है।
