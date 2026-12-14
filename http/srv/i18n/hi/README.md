# hio_srv

hio का HTTP सर्वर, डिफ़ॉल्ट रूप से HTTP/1.1 प्रदान करता है, और फ़ीचर्स के ज़रिए HTTP/2 तथा HTTP/3 सक्षम किए जा सकते हैं।

अनुरोध हेडर को रीड विंडो में ही in-place पार्स किया जाता है, राउटिंग और मिडलवेयर को कंपाइल-टाइम पर एक जेनेरिक टाइप में जोड़ा जाता है, और प्रतिक्रियाएँ one-shot बफ़रिंग तथा स्ट्रीमिंग पुश दोनों का समर्थन करती हैं। प्रत्येक कनेक्शन उसी कोर पर रहता है जिसने उसे accept किया है; अनुरोध पथ में कोई `Arc`, लॉक, `dyn` ऑब्जेक्ट या boxed future नहीं होता।

## मुख्य विशेषताएँ

- ज़ीरो-कॉपी हेडर पार्सिंग: फ़ील्ड नाम और मान दोनों रीड विंडो के अंदर बाइट स्पैन होते हैं, उन्हें `String` में कॉपी नहीं किया जाता; SIMD स्कैन, RFC 9110 टोकन तालिका और चंक्ड डिकोडिंग `hio_http1` से आते हैं, जो क्लाइंट के साथ एक ही सुरक्षा कोर साझा करते हैं।
- कठोर अनुरोध-स्मगलिंग रोकथाम: `Content-Length` और `Transfer-Encoding` के साथ-साथ होने, duplicate length, obs-fold, control characters को reject किया जाता है, और हेडर साइज़ तथा फ़ील्ड संख्या पर सीमा लगाई जाती है।
- खाली अनुरोध बॉडी, `Content-Length` तथा `Transfer-Encoding: chunked` अनुरोध बॉडी का समर्थन है, सभी को एक साथ `LocalBuf` में decode किया जाता है।
- `H1Conn` अनुरोध बॉडी को एक `LocalBuf` में read कर सकता है या chunk-by-chunk yield कर सकता है; `Router` पाथ dispatch से पहले पूरी अनुरोध बॉडी collect करता है, इसलिए handler को हमेशा complete content मिलती है।
- प्रतिक्रियाएँ one-shot बफ़रिंग और chunked स्ट्रीमिंग पुश दोनों का समर्थन करती हैं; स्ट्रीमिंग send handle `ChunkTx` है।
- `StreamBody::deferred` और `ChunkTx::write_head` response header को defer करके flush करने का समर्थन करते हैं; sync `ChunkTx::release_head` का उपयोग `Drop` guard करता है, दोनों मिलकर upper layer पर head-write barrier implement कर सकते हैं।
- कनेक्शन पर write fail होने पर channel तुरंत close हो जाता है, `ChunkTx` का send तुरंत error देता है, और business coroutine तुरंत cancel कर सकते हैं।
- जेनेरिक `Router` में `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` और `layer` का समर्थन है।
- वैकल्पिक `tls` feature, `hio_tls` पर आधारित server-side handshake पूरा करता है।
- वैकल्पिक `h2` feature, HTTP/2 सर्वर प्रदान करता है: HPACK, मल्टीप्लेक्स्ड स्ट्रीम, flow control, `PRIORITY` parsing, `PING`, `RST_STREAM` और `GOAWAY`।
- वैकल्पिक `h3` सुविधा `hio_quic` पर आधारित HTTP/3 सर्वर प्रदान करती है: RFC 9114 फ़्रेम, RFC 9204 QPACK, समान पोर्ट पर TCP और UDP डुअल-स्टैक लिसनिंग, साथ ही `Alt-Svc` डिस्कवरी। इस सुविधा को बंद करने पर कोई भी HTTP/3 या QUIC कोड कंपाइल नहीं होता है।
- TLS कनेक्शन को ALPN के अनुसार dispatch किया जाता है; plaintext कनेक्शन पहले h2c connection preamble का probe करते हैं, HTTP/1.1 अनुरोधों को preamble की प्रतीक्षा किए बिना सीधे HTTP/1.1 parser को सौंपा जा सकता है।
- HTTP/2 स्ट्रीमिंग प्रतिक्रियाएँ `ChunkTx` और deferred head barrier का ही उपयोग करती हैं, flow-control backpressure के साथ; जब peer stream reset करता है तो business side तुरंत abort कर दी जाती है।
- `hio_signal::ShutdownFlag` और `watch_ctrl_c` द्वारा प्रदान की गई Ctrl+C/SIGTERM latch के माध्यम से graceful shutdown किया जाता है, in-flight कनेक्शनों को drain window के अंदर समाप्त होने का समय दिया जाता है।

## उपयोग

निम्न उदाहरण `examples/hello.rs` से मेल खाता है।

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

यह crate केवल explicit receiver-driven `Server::on` और `Server::with_listener` प्रदान करता है। implicit current runtime fetch करने वाले `bind` और `with_ctrl_c` facade [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md) द्वारा प्रदान किए जाते हैं, ताकि protocol crate की facade पर reverse dependency न हो।

## इंटरफ़ेस

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`।
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`।
- `H3Cfg`: `new`, `with_qpack`; `serve_h3` का QUIC endpoint और QPACK table पैरामीटर, connection limit और timeout दोनों `SrvCfg` से लिए जाते हैं।
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`।
- `StreamBody` और `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; deferred head send से पहले भी `header`, `set_cookie` और `set_status` को call किया जा सकता है।
- `Layer` और `Service`: मिडलवेयर अनुबंध, जो मान के आधार पर अंदरूनी सेवा को लपेटते हैं।
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`।
- `SrvCfg`: हेडर और बॉडी limit, keep-alive, single read timeout, whole-head budget, drain window और `with_max_stream_limit`; `with_head_timeout` `head_timeout` whole-head budget सेट करता है, जो क्रमशः TLS handshake, plaintext HTTP/2 probing, handshake के बाद की preface, और first head byte से complete request head तक को bound करता है; HTTP/3 का एक request head भी इसी budget के अधीन होता है; established कनेक्शन पर keep-alive idle wait अभी भी केवल `read_timeout` से bound रहता है।
## फ़ाइल लेआउट

- `src/server.rs`: `Server` binding, listening, graceful shutdown और protocol dispatch।
- `src/router.rs`, `src/layer.rs`: जेनेरिक राउटिंग, method matching और मिडलवेयर layer।
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: अनुरोध संदर्भ, अनुरोध निकाय और HTTP संस्करण जैसे सामान्य प्रकार।
- `src/response.rs`, `src/write.rs`: बफ़र्ड प्रतिक्रिया, `StreamBody`, `ChunkTx` और लिखने-के-हेडर बैरियर।
- `src/h1/`: HTTP/1.1 कनेक्शन और हेडर व्यू; फ़्रेमिंग व्याकरण, फ़ील्ड विभाजन और chunked डिकोडिंग `hio_http1` से ली गई हैं, जबकि `scan.rs` में केवल सर्वर-विशिष्ट अनुकूलन रखा गया है।
- `src/h2/`: HTTP/2 कनेक्शन और स्ट्रीम तालिका; `conn/` को वितरण, फ़्रेम, जीवनचक्र, पंप और स्थिति के आधार पर विभाजित किया गया है।
- `src/h3/`: HTTP/3 हेडर व्यू और लिखने वाले कोरूटीन।

## TLS

`tls` सुविधा सक्षम होने पर, `hio_tls::TlsAcceptor` को `Server::with_tls` में पास करें। सक्षम न होने पर TLS निर्भरता शामिल नहीं की जाती।

## HTTP/2

`h2` सुविधा सक्षम करें। डिफ़ॉल्ट बिल्ड में अभी भी केवल HTTP/1.1 शामिल होता है; सक्षम न होने पर कोई अतिरिक्त निर्भरता नहीं जोड़ी जाती।

TLS कनेक्शन को ALPN के अनुसार वितरित किया जाता है: `h2` पर सहमति होने पर HTTP/2 कनेक्शन में प्रवेश किया जाता है, `http/1.1` पर सहमति या किसी प्रोटोकॉल पर सहमति न होने पर HTTP/1.1 में प्रवेश किया जाता है, और अन्य प्रोटोकॉल को सीधे बंद कर दिया जाता है। सर्वर अंतर्निहित स्थिरांक से समर्थित प्रोटोकॉल सूची घोषित करता है:

```rust
// rustls सर्वर कॉन्फ़िगरेशन इस सर्वर द्वारा समर्थित ALPN प्रोटोकॉल सूचीबद्ध करता है।
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

प्लाइनटेक्स्ट कनेक्शन HTTP/2 कनेक्शन प्रीफेस की जाँच करता है, पकव-बाई-बाई तुलना करके पहले असंगत बिंदु पर रुक जाता है, इसलिए छोटे HTTP/1.1 अनुरोधों को अतिरिक्त बाइट्स का इंतज़ार किए बिना सीधे HTTP/1.1 पार्सर को सौंप दिया जाता है; प्रोबिंग के दौरान पढ़ी गई बाइट्स को उस पार्सर को मूल रूप से पुनः प्रेSENT किया जाता है।

हैंडलर फ़ंक्शन HTTP/2 अनुरोध में `Version::Http2` पढ़ता है और वही `Ctx`、`Router`、`Response`、`StreamBody` और `ChunkTx` सेट जारी रखता है। बफ़र्ड रिस्पॉन्स को एक `HEADERS` फ्रेम और फ़्लो-कंट्रोल बाधाधीन `DATA` फ्रेम के रूप में एन्कोड किया जाता है; स्ट्रीमिंग रिस्पॉन्स हेडर भेजने से पहले देरी हेडर बैरियर का पालन करता है, फिर 상대 फ्रेम आकार और कनेक्शन व स्ट्रीम—दो स्तरों की सेंड विंडो के अनुसार हर डेटा चंक को विभाजित करता है; 상대 `RST_STREAM` भेजने पर उस स्ट्रीम को तुरंत समाप्त कर दिया जाता है और बिज़नेस साइड पर अगली `ChunkTx::send` से `StreamClosed` लौटता है। `SrvCfg::with_max_stream_limit` बाहर प्रकाशित समानांतर स्ट्रीम सीमा तय करता है।

शटडाउन के समय कनेक्शन पहली अस्वीकृत स्ट्रीम संख्या के साथ `GOAWAY` भेजता है, नई स्ट्रीम अस्वीकार कर लेता है, और स्वीकृत स्ट्रीमों के पूर्ण होने का इंतज़ार करता है; स्ट्रीम टेबल खाली होने या ड्रेन विंडो समाप्त होने पर कनेक्शन बंद कर दिया जाता है।

## HTTP/3

`h3` फीचर सक्षम करने से QUIC ट्रांसपोर्ट और HTTP/3 प्रोटोकॉल स्टैक जुड़ जाता है; सक्षम न करने पर बिल्ड में कोई भी HTTP/3 या QUIC कोड शामिल नहीं होता।

`Server::serve_h3` TCP लिस्टर के समान पते पर UDP सॉकेट बाइंड करता है और दोनों ट्रांसपोर्ट एक साथ चलाता है। HTTP/1.1 और HTTP/2 कनेक्शन TCP से गुज़रते हैं, QUIC कनेक्शन UDP से गुज़रते हैं और HTTP/3 रिक्वेस्ट स्ट्रीम में परिवर्तित हो जाते हैं। दोनों ट्रांसपोर्ट एक ही `Router`、एक ही शटडाउन स्विच, और वही `Ctx`、`Response`、`StreamBody` और `ChunkTx` सेट साझा करते हैं: हैंडलर फ़ंक्शन `Version::Http3` पढ़ता है, शेष व्यवहार HTTP/1.1 और HTTP/2 से पूरी तरह एकसमान है। देरी रिस्पॉन्स हेडर और स्ट्रीमिंग रिस्पॉन्स बॉडी वही हेडर-लेखन बैरियर और रद्दीकरण प्रसंग बरक़रार रखती हैं।

किसी भी लूप समाप्त होने पर `serve_h3` शेष ट्रांसपोर्ट बंद कर देता है और अंत का कारण बनने वाला त्रुटि लौटाता है। सामान्य शटडाउन और QUIC ड्रेन पूर्ण होने पर `Ok` लौटता है।

QUIC का TLS कॉन्फ़िगरेशन `hio_h3::ALPN_H3` ज़रूर सूचीबद्ध करता है। क्लाइंट `Alt-Svc` के माध्यम से एंडपॉइंट जानने के बाद, UDP से उसी पोर्ट से कनेक्शन बनाता है।

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` और `Response::with_alt_svc` HTTP/1.1, HTTP/2 और HTTP/3 रिस्पॉन्स में `Alt-Svc: h3=":PORT"; ma=86400` जोड़ते हैं। यदि रिस्पॉन्स में पहले से `alt-svc` फ़ील्ड मौजूद है तो मूल मान बनाए रखा जाता है; पोर्ट 0 होने पर अनदेखा कर दिया जाता है। यदि रिवर्स प्रॉक्सी QUIC समाप्त कर रहा है, तो प्रॉक्सी का अपना पोर्ट पास कर दें।

जब क्लाइंट रिस्पॉन्स स्ट्रीम के लिए `STOP_SENDING` भेजता है, तो HTTP/3 राइटिंग कोरूटीन तुरंत जागृत हो जाता है। राइटिंग कोरूटीन रिस्पॉन्स बॉडी रिसीवर को फेंक देता है, बिज़नेस साइड पर अगली `ChunkTx::send` तुरंत `StreamClosed` लौटा देती है, स्ट्रीमिंग RPC जेनरेटर को किसी ऐसे अनुरोध का इंतज़ार करने की ज़रूरत नहीं पड़ती जो कभी पूरा नहीं होगा।

हॉट रीस्टार्ट के दौरान, QUIC एंडपॉइंट सर्वर द्वारा जारी किए जाने वाले DCID में जिनरेशन और कोर नंबर शामिल करता है। eBPF `SK_REUSEPORT` प्रोग्राम पुराने जिनरेशन के शॉर्ट-हेडर पैकेट्स को उनके क़ीज़ धारण करने वाले सॉकेट को वापस भेजता है, नए Initial पैकेट वर्तमान जिनरेशन का अनुसरण करते हैं। शटडाउन स्विच ट्रिगर होने के बाद, पुराना एंडपॉइंट पहली अस्वीकृत स्ट्रीम संख्या के साथ `GOAWAY` भेजता है, नए अनुरोध अस्वीकार कर लेता है, सभी स्वीकृत स्ट्रीमों की सेवा जारी रखता है, और एंडपॉइंट खाली होने पर समाप्त हो जाता है।
