[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio का थ्रेड-लोकल HTTP क्लाइंट।

यह URL और कनेक्शन पूल, HTTP/1.1 संदेश, HTTP/2 मल्टीप्लैक्सिंग, HPACK, DNS, TLS तथा JSON को एक ही स्तर पर रखता है, परंतु प्रत्येक घटक एक-दूसरे से स्वतंत्र है: प्रत्येक कनेक्शन केवल एक कोर से संबंधित है, स्थिति `Rc`, `RefCell`, `Cell` द्वारा प्रबंधित होती है, और हॉट पाथ में कोई लॉक या एटॉमिक ऑपरेशन नहीं होते।

उच्च स्तर पर सामान्य क्लाइंट की तरह `get`, `post` तथा `.await` लिखा जा सकता है, नीचे की परत में तब भी एकल-कोर कनेक्शन पूल और मल्टीप्लेक्स्ड कनेक्शन पुनर्उपयोग होते हैं; माध्यमिक Rust 2024 के `AsyncFn` से संयोजित होते हैं, और सम्पूर्ण श्रृंखला संकलनकाल में मोनोमोर्फाइज़ होती है, `Box<dyn ...>` उत्पन्न नहीं होता।

## मुख्य विशेषताएँ

- एकल-कोर, लॉक-मुक्त: कनेक्शन पूल, स्ट्रीम टेबल, और ट्रैफिक विंडो सभी थ्रेड स्वामित्व के अनुसार मॉडल किए जाते हैं, कोर-पार साझा नहीं किए जाते।
- कनेक्शन पुनर्उपयोग: HTTP/1.1 शून्य कनेक्शन साइट के अनुसार रिकल किए जाते हैं, `keep-alive` उत्तर खाली होने पर स्वतः पूल में लौटते हैं; HTTP/2 कनेक्शन साइट के अनुसार स्थायी रूप से बनाए रहते हैं और पुनर्उपयोग किए जाते हैं।
- प्रोटोकॉल स्वतः न्याय: TLS `AlpnPolicy` के अनुसार `h2` तथा `http/1.1` प्रदान करता है, हैंडशेक के बाद `alpn_protocol` के आधार पर मल्टीप्लेक्स्ड या संदेश कनेक्शन चुना जाता है; प्लेनटेक्स्ट में HTTP/2 प्राक-ज्ञान का प्रत्यक्ष उपयोग किया जा सकता है।
- शून्य-कॉपी अपलोड: `.body_file(file, offset, len)` प्लेनटेक्स्ट या कोर-ऑफलोड कनेक्शन पर `send_file` के माध्यम से चलता है; यूजर-सतह TLS पर स्वतः एन्क्रिप्टेड रीड/राइट पर लौट जाता है, रिकॉर्ड सुरक्षा कभी नहीं चला जाता।
- शून्य-कॉपी रिसीव: HTTP/2 का `chunk_managed` सीधे पूल्ड फ्रेम ब्लॉक लौटाना है; HTTP/1.1 कनेक्शन की रीड विंडो से एक कॉपी बनाकर तुरंत विंडो वापस कर देता है।
- मोनोमोर्फाइज़्ड माध्यमिक: `AsyncFn`, `Next`, `pipe` तथा `Middleware` शून्य-बॉक्सिंग पाइपाइन बनाते हैं, पुनःप्रयास, टाइमआउट तथा प्रमाणीकरण हेडर सभी संकलनकाल में इनलाइन होते हैं।
- कठोर संदेश सुरक्षा: विरोधाभासी `Content-Length`, `Transfer-Encoding` और `Content-Length` का एक साथ होना, obs-fold आदि रिक्वेस्ट स्मगलिंग जोखिम सब अस्वीकार किए जाते हैं।
- वैकल्पिक JSON: केवल `json` विशेषता सक्षम होने पर `sonic-rs` शामिल किया जाता है, डिफ़ॉल्ट बिल्ड में JSON निर्भरता नहीं होती।

## शुरुआत

निम्न उदाहरण `examples/req_basic.rs` से मेल खाता है, एक निर्धारित साइम्युलेटेड बैकएंड पर की-अलाइव सर्वर शुरू करता है, क्रमशः पुनःप्रयास माध्यमिक, प्रमाणीकरण हेडर माध्यमिक, थ्रेड-लोकल `get`/`post` तथा `into_buf` की प्रदर्शनी करता है।

```rust
//! निर्धारित साइम्युलेटेड बैकएंड पर चलने वाला HTTP/1.1 प्रदर्शन।
//!
//! प्रक्रिया पहले इन-प्रोसेस में की-अलाइव सर्वर शुरू करती है, पहला उत्तर जानबूझकर कटकर ताकि पुनःप्रयास माध्यमिक को काम करने का अवसर मिले,
//! फिर क्रमशः टाइप्ड क्लाइंट और थ्रेड-लोकल सुविधा फ़ंक्शन के माध्यम से रिक्वेस्ट भेजी जाती हैं।
//! सम्पूर्ण प्रक्रिया में कोई वास्तविक सॉकेट छुआ नहीं जाता, इसलिए किसी भी प्लेटफॉर्म पर तुरंत चलकर पूरा हो जाता है।

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// प्रदर्शन सर्वर के एकल पठन का अधिकतम बाइट संख्या।
const READ_CHUNK: usize = 4096;

/// कनेक्शन सामान्य होने के बाद सर्वर द्वारा लौटाने वाला उत्तर शरीर।
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // पहला रिक्वेस्ट कटे हुए उत्तर से मिलता है, पुनःप्रयास माध्यमिक एक नया कनेक्शन खोलकर सफल होता है।
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // हेडर माध्यमिक साधारण रिक्वेस्ट में एक फ़ील्ड इंजेक्ट करता है।
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // सुविधा पाथ थ्रेड-लोकल डिफ़ॉल्ट क्लाइंट का उपयोग करता है।
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // माध्यमिक निर्माता फ़ंक्शन केवल साधारण मान है; यह पंक्ति केवल यह प्रदर्शित करती है कि क्लाइंट न रोकने पर भी हेडर सहायक मान निर्मित किया जा सकता है।
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf` में और बाइट पढ़ना जारी रखना, इनपुट समाप्त होने पर `false` लौटाना।
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// एक रिक्वेस्ट हेडर पढ़ना और उसकी लंबाई लौटाना।
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// की-अलाइव रिक्वेस्ट का उत्तर देना; पहला उत्तर जानबूझकर कटा हुआ।
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## विशेषता स्विच

डिफ़ॉल्ट रूप से कोई वैकल्पिक निर्भरता सक्षम नहीं होती।

- `json`: `sonic-rs` कोडिंग/डीकोडिंग सक्षम करता है, `.json_body()`, `Response::json()` तथा `DefaultResponse::json()` जोड़ता है।
- `tls`: `hio_tls` तथा `rustls` सक्षम करता है, HTTPS, ALPN न्याय तथा `ClientBuilder::with_tls_cfg` जोड़ता है।
- `ktls`: `tls` के ऊपर TLS रिकॉर्ड स्तर Linux कर्नल को सौंपता है, हैंडशेक के बाद कनेक्शन यूजर-सतह TLS अवस्था का उपयोग नहीं करता; कर्नल में `tls` मॉड्यूल लोड न होने पर स्वतः यूजर-सतह पर लौट जाता है।

`Cargo.toml` की निर्भरताओं में आवश्यकता के अनुसार सक्षम करें, जैसे JSON और TLS एक साथ सक्षम करना: `features = ["json", "tls"]`।

## क्लाइंट

`ClientBuilder::new(driver)` एक ड्राइवर स्वीकार करता है, निर्माण के बाद क्लोन करने योग्य `Client` प्राप्त होता है। क्लोन केवल एक बार रेफरेंस गिनती बढ़ाता है, सभी हैंडल कनेक्शन पूल, रेज़ॉल्वर तथा TLS कॉन्फ़िग्यूरेशन साझा करते हैं।

सामान्य कॉन्फ़िगरेशन:

- `with_timeout(Duration)`: सम्पूर्ण रिक्वेस्ट के लिए डिफ़ॉल्ट समयसीमा, `.timeout()` रिक्वेस्ट-दर-रिक्वेस्ट ओवरराइड कर सकता है।
- `with_pool_cfg(PoolCfg)`: प्रत्येक साइट और वैश्विक खाली कनेक्शन सीमा, खाली टिकाऊ समय।
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` या `H2PriorKnowledge`।
- `with_default_header(name, value)`: जब रिक्वेस्ट में यह फ़ील्ड अनुपस्थित हो तो इंजेक्ट करना।
- `with_max_redirect(u32)`: डिफ़ॉल्ट 5; 0 सेट करने पर रि-डायरेक्ट का पालन नहीं किया जाता।
- `with_resolver(Resolver)`: डिफ़ॉल्ट DNS रिज़ॉल्वर को बदलना।
- `with_clock(Rc<dyn Clock>)`: खाली टाइमस्टैम्प के लिए उपयोग की जाने वाली घड़ी को बदलना, निर्धारित परीक्षणों में साइम्युलेटेड ड्राइवर पास करना।
- `with_tls_cfg(ClientConfig)`: कॉलर द्वारा निर्मित rustls कॉन्फ़िग का उपयोग; निर्माणकाल में फिर भी `alpn_protocols` ओवरराइड किए जाएंगे और ट्रैफिक की कुंजी निष्कर्षण सक्षम किया जाएगा।
- `with_root_cert(der)`: डिफ़ॉल्ट कॉन्फ़िग में एक DER विश्वास एंकर जोड़ना।

डिफ़ॉल्ट TLS कॉन्फ़िग में रूट प्रमाणपत्र समुच्चय खाली है, HTTPS के लिए स्पष्ट रूप से विश्वास एंकर या पूर्ण कॉन्फ़िग प्रदान करना अनिवार्य है, अन्यथा हैंडशेक सर्वर प्रमाणपत्र सत्यापित न कर पाने के कारण विफल हो जाएगा।

```rust
// system_root_li() प्लेटफॉर्म प्रमाणपत्र संग्रह पढ़ता है, CertificateDer सूची लौटाना है।
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// केवल .with_root_cert(der) का आहूतन कर एकल विश्वास एंकर जोड़ा जा सकता है।
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` `get`, `post`, `put`, `delete`, `head` तथा `request(method, url)` प्रदान करता है। `RequestBuilder` की विधियाँ सभी चेन-शैली की हैं:

- `header(name, value)`: फ़ील्ड जोड़ना, नाम को एकत्रित रूप से लोअरकेस में बदलना।
- `body_buf(impl IoBuf)`: दृश्य प्रीफ़िक्स की मेमोरी शरीर में प्रतिलिपि लेना।
- `body_local(LocalBuf)`: मेमोरी शरीर सीधे हस्तान्तरित करना, प्रतिलिपि नहीं लेना।
- `body_file(file, offset, len)`: फ़ाइल क्षेत्र को रिक्वेस्ट शरीर के रूप में उपयोग करना।
- `timeout(Duration)`: इस रिक्वेस्ट की समयसीमा ओवरराइड करना।
- `json_body(&T)`: JSON शरीर में सीरीलाइज़ करना और कंटेंट टाइप सेट करना।
- `send()`: डिफ़ॉल्ट पाइपाइन से भेजना।
- `send_with(mid)`: `Client::execute` के बाहर एक और स्तर का माध्यमिक लिपेटा जाना।
- `into_request()`: केवल URL पार्स कर `Request` लौटाना, स्व-परिभाषित सर्विस संयोजन के लिए सुविधाजनक।

`Response` प्रकट करता है:

- `status()`: `StatusCode`, साथ में `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` तथा `is_informational()`।
- `header(name)`: नाम के आधार पर पहली फ़ील्ड खोजना, कैस-संवेदी-रहित।
- `header_li()`: लाइन क्रम में सभी फ़ील्ड व्यू लौटाना।
- `chunk_managed()`: अगला `LocalBuf` खंड लौटाना, समाप्ति पर `None` लौटाना।
- `into_buf()`: शेष उत्तर शरीर को एक `LocalBuf` में एकीकृत करना।
- `json::<T>()`: शेष उत्तर शरीर को JSON में डिकोड करना।

रिक्वेस्ट शरीर और स्थिति-कोड प्रकार क्रमशः `Body`, `Method`, `StatusCode` तथा `HeaderPair` हैं; `Method::custom` RFC 9110 के टोकन व्याकरण के अनुसार कस्टम विधि की सत्यापना करेगा।

## माध्यमिक

माध्यमिक `AsyncFn` पर आधारित है: सेवा कोई भी `AsyncFn(Request) -> Result<Response>` है, माध्यमिक `AsyncFn(Request, Next<&S>) -> Result<Response>` है। `pipe` दोनों को संयोजित करता है, `Middleware` संयोजन परिणाम को और लिपेटा है, सम्पूर्ण श्रृंखला में कोई डायनामिक डिस्पैच नहीं।

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

कॉन्फ़िग सहेजने वाले माध्यमिक के लिए `Mid` का उपयोग करें: इसकी `run` विधि आंतरिक सेवा को जनरिक पैरामीटर के रूप में लेती है, इसलिए सहायक फ़ंक्शन को विशिष्ट सेवा प्रकार का नाम देना आवश्यक नहीं, फिर भी पूर्णतः मोनोमोर्फाइज़्ड रहता है।

- `retry_mid(RetryCfg)`: केवल शक्ति-समविभाज्य विधियों का पुनःप्रयास; डिफ़ॉल्ट रूप से दो बार पुनःप्रयास। `RetryCfg` में `with_max_retry`, `with_delay`, `with_backoff` तथा `with_retry_if` समर्थित हैं, निर्मित निर्णय `UnexpectedEof`, कनेक्शन रिसेट, ब्रेकिड पाइप और टाइमआउट को कवर करते हैं। उत्तर शरीर पुनर्निर्गमन-अयोग्य रिक्वेस्ट (जैसे खोली फ़ाइल) का पुनःप्रयास नहीं होगा।
- `timeout_mid(Duration)`: एकल प्रयास की समयसीमा, समयसीमा पार होने पर `ReqError::Timeout` लौटाना।
- `header_mid(name, value)`: जब यह फ़ील्ड अनुपस्थित हो तो इंजेक्ट करना।
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` इंजेक्ट करना।

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` मूल `AsyncFn` माध्यमिक जोड़ता है, `Middleware::with_mid` `Mid` निर्माता फ़ंक्शन जोड़ता है, दोनों को क्रमशः चेन-शैली में संयोजित किया जा सकता है।

## थ्रेड-लोकल डिफ़ॉल्ट क्लाइंट

`install_default_client(client)` वर्तमान थ्रेड में एक विशिष्ट क्लाइंट इंस्टॉल करता है, `clear_default_client()` इसे हटा देता है। इसके बाद फ्री फ़ंक्शन सीधे आहूत किए जा सकते हैं, क्लाइंट स्पष्ट रूप से रोकने की आवश्यकता नहीं:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

फ्री फ़ंक्शन में `get`, `post`, `put`, `delete`, `head` तथा `request(method, url)` शामिल हैं, जो `DefaultRequestBuilder` लौटाने हैं, भेजने पर `DefaultResponse` प्राप्त होता है। डिफ़ॉल्ट स्लॉट `thread_local! { LazyCell<RefCell<Option<...>>> }` से सहेजा जाता है, प्रयोग न होने पर आवंटन नहीं होता।

यह सुविधा पाथ विशिष्ट ड्राइवर प्रकार को मिटाने की आवश्यकता होती है, इसलिए हर आहूतन पर एक लोकल फ्यूचर बॉक्स किया जाता है; टाइप्ड `Client` और सम्पूर्ण माध्यमिक पाइपाइन शून्य-बॉक्सिंग बनाए रखते हैं। क्लाइंट इंस्टॉल न होने पर भेजने पर `ReqError::NoDefaultClient` लौटता है।

## कनेक्शन पुनर्उपयोग और प्रोटोकॉल न्याय

HTTP/1.1 कनेक्शन साइट के अनुसार `ConnPool` में रखा जाता है। उत्तर शरीर पूर्णतः खाली और `keep-alive` मान्य होने पर, लीज़ `mark_reusable` से पूल में लौटती है; आगे-छोड़ना, प्रोटोकॉल त्रुटि या टाइमआउट वाले कनेक्शन सीधे बंद कर दिए जाते हैं। निष्पादक पर 1 Hz रिकवरी हुक अनुमोचित खाली कनेक्शन साफ़ करेगा, `Client::idle_conn_cnt()`, `idle_site_cnt()` से पूल स्थिति देखी जा सकती है।

HTTP/2 कनेक्शन साइट के अनुसार एकल-कोर मैपिंग में सहेजे जाते हैं, एक ही कनेक्शन पर अनेक रिक्वेस्ट अपने-अपने स्वतंत्र `H2Stream` रखते हैं। कनेक्शन `GOAWAY` प्राप्त करने, ट्रांसमिशन विफलता या बंद होने पर, अगली खोज इसे हटाएगी और आवश्यकता अनुसार नया बनाएगी; मैपिंग में साइट सीमा है, सीमा पार होने पर पहले अप्रयुक्त कनेक्शन छँटाई करेगी।

प्रोटोकॉल चयन करते समय:

- प्लेनटेक्स्ट + `H2PriorKnowledge`: सीधे `TcpStream` विभाजित करना, HTTP/2 प्राक-ज्ञान भेजना।
- प्लेनटेक्स्ट + अन्य नीतियाँ: HTTP/1.1 उपयोग करना।
- TLS: हैंडशेक के बाद ALPN पढ़ना; `h2` पर बातचीत होने पर TLS स्ट्रीम विभाजित कर HTTP/2 में प्रवेश, वरना HTTP/1.1 उपयोग।

URL होस्ट IPv4 या IPv6 लिटरल हो तो सीधे कनेक्ट करना, DNS क्वेरी नहीं; अन्य होस्ट RFC 8305 के हैपी एयबॉल्स v2 के अनुसार प्रोसेस किए जाते हैं: समानांतर AAAA तथा A क्वेरी, फ़ैमिली के अनुसार इंटरलीव्ड क्रम, हर 250 मिल्सेकंड में अगला कनेक्शन प्रारंभ, प्रथम सफल विजयी और शेष प्रयास रद्द। किसी भी फ़ैमिली की क्वेरी विफल या खाली होने से दूसरी फ़ैमिली रुकेगी नहीं।

रि-डायरेक्ट डिफ़ॉल्ट में अधिकतम 5 जंप, 301, 302, 303, 307, 308 समर्थित। 303 तथा 301/302 के शक्ति-विपरीत रिक्वेस्ट `GET` में बदले जाएंगे और रिक्वेस्ट शरीर हटा दिया जाएगा, साथ ही उस शरीर का वर्णन करने वाली फ़ील्ड भी हटाई जाएगी; 307/308 विधि और पुनर्निर्गमन-योग्य शरीर बनाए रखते हैं, पुनर्निर्गमन संभव न होने पर उत्तर यथाव्य लौटाना। सापेक्ष `Location` RFC 3986 के अनुसार मर्ज होता है, `#fragment` जैसी केवल फ़्रेगमेंट रीफरेंस वर्तमान पाथ और क्वेरी स्ट्रिंग बनाए रखती है, क्रॉस-सोर्स जंप `authorization`, `cookie`, `proxy-authorization` तथा पुराना `host` फ़ील्ड हटा देते हैं। जंप सीमा समाप्त होने पर `ReqError::TooManyRedirect` लौटता है; `with_max_redirect` को 0 सेट करने पर पालन नहीं किया जाता, सीधे `3xx` उत्तर लौटता है।

## मॉड्यूल संरचना

- `src/client.rs`: क्लाइंट, बिल्डर, रिक्वेस्ट और उत्तर, डिफ़ॉल्ट क्लाइंट तथा प्रोटोकॉल डिस्पैच।
- `src/mid.rs`: `AsyncFn` माध्यमिक, `Next`, `pipe`, `Middleware` तथा पुनःप्रयास, टाइमआउट, हेडर इंजेक्शन।
- `src/auth.rs`: URL पार्सिंग तथा 24 बाइट इनलाइन अथोरिटी।
- `src/pool.rs`: साइट और कुल नियंत्रण वाले खाली कनेक्शन पूल तथा रिकवरी हुक।
- `src/h1.rs`: HTTP/1.1 संदेश स्कैनिंग, हेडर पार्सिंग, चंक डिकोडिंग तथा रिक्वेस्ट एन्कोडिंग।
- `src/hpack.rs`: RFC 7541 स्टैटिक टेबल, मानक हफ़्मैन एन्कोडिंग/डिकोडिंग तथा 4 KB डायनामिक टेबल।
- `src/h2.rs`: RFC 9113 फ्रेम एन्कोडिंग/डिकोडिंग, द्विदिशीय ट्रैफिक नियंत्रण, स्ट्रीम स्टेट मशीन तथा कनेक्शन एंट्री।
- `src/error.rs`: एकीकृत `ReqError`, निर्भरता त्रुटि पारदर्शी रूप से आगे भेजी जाती है।
- `tests/client.rs`: HTTP/1.1, HTTP/2, फ़ाइल अपलोड, रि-डायरेक्ट, JSON, माध्यमिक, डिफ़ॉल्ट क्लाइंट तथा TLS एंड-टू-एंड केस।
- `tests/h2.rs`: HPACK एन्कोडिंग/डिकोडिंग, फ्रेम स्टेट मशीन, ट्रैफिक नियंत्रण, रद्दीकरण और जागृति रिग्रेशन केस।
- `tests/miri_mem.rs`: रद्दीकरण, आधा-पैकेट पुनःप्रयास, सैकड़ों स्ट्रीम रद्दीकरण, रिकवरी शून्यता और हज़ार-कनेक्शन घनत्व ऑडिट।

## परीक्षण

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` का साइम्युलेटेड भाग Miri के Tree Borrows तथा कठोर स्रोत जाँच के अंतर्गत चलता है; वास्तविक लूपबैक भाग Linux और macOS पर एक हज़ार की-अलाइव कनेक्शन बनाता है, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` तथा `kb_per_conn` प्रिंट करता है, और वर्णनकर्ता संख्या मूल बिंदु पर लौटी है यह सत्यापित करता है। Linux पर `ktls` सक्षम और कर्नल में `tls` मॉड्यूल लोड होने पर, `ktls_cnt` का 1000 तथा `user_tls_size` का 0 होना चाहिए; अन्यथा यूजर-सतह TLS पर लौट जाएगा, प्रत्येक कनेक्शन पर 2 KB से कम उपयोग।
