[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio యొక్క థ్రెడ్-లొకల్ HTTP క్లయింట్.

ఇది URL, కనెక్షన్ పూల్, HTTP/1.1 మెసేజ్లు, HTTP/2 మల్టీప్లెక్సింగ్, HPACK, DNS, TLS మరియు JSON ను ఒకే స్థరంలో ఉంచుతుంది, కానీ ప్రతి భాగం స్వతంత్రం: ప్రతి కనెక్షన్ ఒకే కోర్‌కు చెంది ఉంటుంది, స్థితిని `Rc`, `RefCell`, `Cell` నిర్వహిస్తాయి, హాట్ పాత్‌లో లాక్లు లేదా అటోమిక్ ఆపరేషన్లు లేవు.

ఎపిలర్ వ్యవస్థలు సాధారణ క్లయింట్‌లలాగే `get`, `post` మరియు `.await` రాయగలవు, క్రింది స్థరం ఇంకా సింగిల్-కోర్ కనెక్షన్ పూల్ మరియు మల్టీప్లెక్సెడ్ కనెక్షన్లను రీయూజ్ చేస్తుంది; మిడ్లియర్లు Rust 2024 యొక్క `AsyncFn` తో కంపోజ్ అవుతాయి, మొత్తం చైన్ కంపైల్-టైమ్‌లో మోనోమొర్ఫైజ్ అవుతుంది, `Box<dyn ...>` ఉత్పత్తి అవ్వదు.

## ప్రధాన లక్షణాలు

- సింగిల్-కోర్ లాక్-ఫ్రీ: కనెక్షన్ పూల్, స్ట్రీమ్ టేబుల్, ఫ్లో వ్యూ అన్నీ థ్రెడ్ ఆవ్‌నర్‌షిప్ ప్రకారం మోడల్ చేయబడ్డాయి, క్రాస్-కోర్ షేరింగ్ లేదు.
- కనెక్షన్ రీయూజ్: HTTP/1.1 ఐడల్ కనెక్షన్లు సైట్‌ప్రకారం రీసైకిల్ అవుతాయి, `keep-alive` రెస్పాన్స్ డ్రేన్ అయిన తర్వాత ఆటోమేటిక్‌గా పూల్‌కు తిరిగి వస్తాయి; HTTP/2 కనెక్షన్లు సైట్‌ప్రకారం రెసిడెంట్‌గా ఉండి రీయూజ్ అవుతాయి.
- ప్రోటోకాల్ ఆటో-నిగోషియేషన్: TLS `AlpnPolicy` ప్రకారం `h2` మరియు `http/1.1` అందిస్తుంది, హ్యాండ్‌షేక్ తర్వాత `alpn_protocol` ప్రకారం మల్టీప్లెక్సింగ్ లేదా మెసేజ్ కనెక్షన్ ఎంచుతుంది; ప్లెయిన్‌టెక్స్ట్‌లో HTTP/2 ప్రయియర్ నాలెడ్జ్‌ను నేరుగా వాడవచ్చు.
- జీరో-కాపీ అప్‌లోడ్: `.body_file(file, offset, len)` ప్లెయిన్‌టెక్స్ట్ లేదా కేనెల్-ఆఫ్‌లోడ్ కనెక్షన్లపై `send_file` ద్వారా వెళ్తుంది; యూజర్-స్పేస్ TLS పై ఆటోమేటిక్‌గా ఎన్క్రిప్టెడ్ రీడ్/రైట్‌కు తిరిగి వెళ్తుంది, రికార్డ్ ప్రొటెక్షన్‌ను ఎప్పుడూ పాసీ చేయదు.
- జీరో-కాపీ రీసివ్: HTTP/2 యొక్క `chunk_managed` నేరుగా పూల్డ్ ఫ్రేం బ్లాక్‌లను తిరిగి ఇస్తుంది; HTTP/1.1 కనెక్షన్ రీడ్ వ్యూ నుండి ఒక కాపీ చేసి వెంటనే వ్యూను తిరిగి ఇస్తుంది.
- మోనోమొర్ఫిక్ మిడ్లియర్లు: `AsyncFn`, `Next`, `pipe` మరియు `Middleware` జీరో-బాక్సింగ్ పైప్‌లైన్‌ను రూపొందిస్తాయి, రీట్రై, టైమ్‌అవుట్ మరియు ఆథ్ హెడర్లు అన్నీ కంపైల్-టైమ్‌లో ఇన్‌లైన్ అవుతాయి.
- కఠిన మెసేజ్ ప్రొటెక్షన్: విరోధాత్మకమైన `Content-Length`, `Transfer-Encoding` మరియు `Content-Length` సమాన ఉనికి, obs-fold మొదలైన రిక్వెస్ట్ స్మూజింగ్ ప్రమాదాలన్నీ రీజెక్ట్ చేయబడతాయి.
- ఆప్షనల్ JSON: `json` ఫీచర్ ఎనేబుల్ చేసినప్పుడు మాత్రమే `sonic-rs` ఇంట్రియూస్ అవుతుంది, డిఫాల్ట్ బిల్డ్‌లో JSON డిపెండెన్సీ లేదు.

## స్పీడ్ స్టార్ట్

క్రింద ఉదాహరణ `examples/req_basic.rs` కు సంబంధించినది, డీటర్మినిస్టిక్ సుమ్యులేటెడ్ బ్యాక్‌ఎండ్‌పై కీప్-అలైవ్ సర్వర్ను స్టార్ట్ చేసి, సీక్వెన్స్‌గా రీట్రై మిడ్లియర్, ఆథ్ హెడ్ మిడ్లియర్, థ్రెడ్-లొకల్ `get`/`post` మరియు `into_buf` ను డెమో చేస్తుంది.

```rust
//! డీటర్మినిస్టిక్ సుమ్యులేటెడ్ బ్యాక్‌ఎండ్‌పై రన్ అయ్యే HTTP/1.1 డెమో.
//!
//! ప్రోగ్రామ్ ముందుగా ప్రొసెస్-ఇన్ కీప్-అలైవ్ సర్వర్ను స్టార్ట్ చేస్తుంది, మొదటి రెస్పాన్స్‌ను గౌరవనీయంగా ట్రంక్ చేసి రీట్రై మిడ్లియర్‌కు వ్యవహారం ఇస్తుంది,
//! తర్వాత టైప్డ్ క్లయింట్ మరియు థ్రెడ్-లొకల్ కంవీనియంస్ ఫంక్షన్ల ద్వారా వరుసగా రిక్వెస్టులు పంపుతుంది.
//! మొత్తం ప్రాసెస్‌లో రియల్ సాకెట్‌లను తాకదు, అందువల్ల ఏ ప్లాట్‌ఫారమ్‌లోనైనా వెంటనే పూర్తి అవుతుంది.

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

/// డెమో సర్వర్ సింగిల్ రీడ్‌లో గరిష్ట బైట్లు.
const READ_CHUNK: usize = 4096;

/// కనెక్షన్ నార్మల్ అయిన తర్వాత సర్వర్ తిరిగి ఇచ్చే రెస్పాన్స్ బాడీ.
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

    // మొదటి రిక్వెస్ట్ ట్రంక్డ్ రెస్పాన్స్‌ను కలదు, రీట్రై మిడ్లియర్ కొత్త కనెక్షన్‌ను ఓపెన్ చేసి సక్సెస్ అవుతుంది.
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

    // హెడ్ మిడ్లియర్ నార్మల్ రిక్వెస్టులలో ఒక ఫీల్డ్‌ను ఇంజెక్ట్ చేస్తుంది.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // కంవీనియంస్ పాథ్ థ్రెడ్-లొకల్ డిఫాల్ట్ క్లయింట్‌ను వాడుతుంది.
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

    // మిడ్లియర్ కన్‌స్ట్రక్టర్లు సాధారణ విలువలే; ఈ వరుస క్లయింట్‌ను హోల్డ్ చేయకుండా హెడ్ హెల్పర్ విలువను కన్‌స్ట్రక్ట్ చేయడాన్ని డెమో చేస్తుంది.
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf` లో మరిన్ని బైట్లను రీడ్ చేయడం కొనసాగించి, ఇన్‌పుట్ ఎండ్‌లో `false` తిరిగి ఇస్తుంది.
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

/// ఒక రిక్వెస్ట్ హెడ్‌ను రీడ్ చేసి దాని పొడవును తిరిగి ఇస్తుంది.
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

/// కీప్-అలైవ్ రిక్వెస్టులను సర్వ్ చేస్తుంది; మొదటి రెస్పాన్స్ గౌరవనీయంగా ట్రంక్ చేయబడింది.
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

## ఫీచర్ స్విచ్‌లు

డిఫాల్ట్‌గా ఎలాంటి ఆప్షనల్ డిపెండెన్సీ ఎనేబుల్ చేయబడదు.

- `json`: `sonic-rs` ఎన్/డికోడింగ్‌ను ఎనేబుల్ చేస్తుంది, `.json_body()`, `Response::json()` మరియు `DefaultResponse::json()` జోడిస్తుంది.
- `tls`: `hio_tls` మరియు `rustls` ను ఎనేబుల్ చేస్తుంది, HTTPS, ALPN నిగోషియేషన్ మరియు `ClientBuilder::with_tls_cfg` జోడిస్తుంది.
- `ktls`: `tls` పైన TLS రికార్డ్ లేయర్‌ను లినుక్స్ కేనెల్‌కు అప్పగిస్తుంది, హ్యాండ్‌షేక్ తర్వాత కనెక్షన్ యూజర్-స్పేస్ TLS స్థితిని వాడదు; కేనెల్‌లో `tls` మోడ్యూల్ లోడ్ అవనిపోతే ఆటోమేటిక్‌గా యూజర్-స్పేస్‌కు తిరిగి వెళ్తుంది.

`Cargo.toml` యొక్క డిపెండెన్సీలలో అవసరం అనుసరించి ఓపెన్ చేయండి, ఉదాహరణకు JSON మరియు TLS రెండూ ఎనేబుల్ చేయడానికి: `features = ["json", "tls"]`.

## క్లయింట్

`ClientBuilder::new(driver)` ఒక డ్రైవర్‌ను అక్సెప్ట్ చేసి, బిల్డ్ తర్వాత క్లాన్-బుల్ `Client` ను ఇస్తుంది. క్లాన్ ఒకసారి రెఫరెన్స్ కౌంట్‌ను పెంచుతుంది, అన్ని హ్యాండ్ల్స్ కనెక్షన్ పూల్, పార్సర్ మరియు TLS కాన్ఫిగరేషన్‌ను షేర్ చేస్తాయి.

సాధారణ కాన్ఫిగరేషన్లు:

- `with_timeout(Duration)`: మొత్తం రిక్వెస్ట్‌కు డిఫాల్ట్ డీడ్‌లైన్, `.timeout()` రిక్వెస్ట్‌ప్రకారం ఓవర్‌రైడ్ చేయవచ్చు.
- `with_pool_cfg(PoolCfg)`: ప్రతి సైట్ మరియు గ్లోబల్ ఐడల్ కనెక్షన్ల గరిష్ట సంఖ్య, ఐడల్ లైఫ్‌టైమ్.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` లేదా `H2PriorKnowledge`.
- `with_default_header(name, value)`: రిక్వెస్ట్‌లో ఆ ఫీల్డ్ లేనప్పుడు ఇంజెక్ట్ చేస్తుంది.
- `with_max_redirect(u32)`: డిఫాల్ట్ 5; 0 కు సెట్ చేస్తే రీడైరెక్ట్లను ఫాలో అవ్వదు.
- `with_resolver(Resolver)`: డిఫాల్ట్ DNS రిజలవర్‌ను ప్రతిస్థాపిస్తుంది.
- `with_clock(Rc<dyn Clock>)`: ఐడల్ టైమ్‌స్టాంప్‌లకు వాడే క్లాక్‌ను ప్రతిస్థాపిస్తుంది, డీటర్మినిస్టిక్ టెస్టులలో సుమ్యులేటెడ్ డ్రైవర్‌ను పాస్ చేస్తుంది.
- `with_tls_cfg(ClientConfig)`: కాల్‌అర్‌ బిల్డ్ చేసిన rustls కాన్ఫిగరేషన్‌ను వాడుతుంది; బిల్డ్ సమయంలో `alpn_protocols` ను ఓవర్‌రైడ్ చేసి ట్రాఫ్రిక్ కీ ఎక్స్‌ట్రాక్షన్‌ను ఎనేబుల్ చేస్తుంది.
- `with_root_cert(der)`: డిఫాల్ట్ కాన్ఫిగరేషన్‌లో ఒక DER ట్రస్ట్ యాంచర్‌ను జోడిస్తుంది.

డిఫాల్ట్ TLS కాన్ఫిగరేషన్‌లో రూట్ సర్టిఫికేట్ సెట్ ఖాళీగా ఉంటుంది, HTTPS కు స్పష్టంగా ట్రస్ట్ యాంచర్ లేదా పూర్తి కాన్ఫిగరేషన్ అందించాలి, లేకపోతే హ్యాండ్‌షేక్ సర్వర్ సర్టిఫికేట్‌ను వెరిఫై చేయలేక ఫెయిల్ అవుతుంది.

```rust
// system_root_li() ప్లాట్‌ఫారమ్ సర్టిఫికేట్ స్టోర్‌ను రీడ్ చేసి, CertificateDer లిస్ట్‌ను తిరిగి ఇస్తుంది.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// లేదా కేవలం .with_root_cert(der) పిలిచి ఒకే ట్రస్ట్ యాంచర్‌ను జోడించవచ్చు.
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

`Client` లో `get`, `post`, `put`, `delete`, `head` మరియు `request(method, url)` అందిస్తుంది. `RequestBuilder` యొక్క మెథడ్లు అన్నీ ఛైన్బుల్:

- `header(name, value)`: ఫీల్డ్‌ను అప్‌ఎండ్ చేస్తుంది, నామ్‌ను యూనిఫామ్‌గా లోయర్‌కేస్‌కు మార్చుతుంది.
- `body_buf(impl IoBuf)`: విజిబుల్ ప్రిఫిక్స్‌ను మెమరీ బాడీగా కాపీ చేస్తుంది.
- `body_local(LocalBuf)`: మెమరీ బాడీని నేరుగా హాండింగ్ ఇస్తుంది, మళ్ళీ కాపీ చేయదు.
- `body_file(file, offset, len)`: ఫైల్ ఐంటర్వల్‌ను రిక్వెస్ట్ బాడీగా వాడుతుంది.
- `timeout(Duration)`: ఈ రిక్వెస్ట్ డీడ్‌లైన్‌ను ఓవర్‌రైడ్ చేస్తుంది.
- `json_body(&T)`: JSON బాడీగా సీరయిలైజ్ చేసి కంటెంట్ టైప్‌ను సెట్ చేస్తుంది.
- `send()`: డిఫాల్ట్ పైప్‌లైన్ ద్వారా పంపుతుంది.
- `send_with(mid)`: `Client::execute` బాహ్యంలో మరో మిడ్లియర్ లేయర్‌ను ముడగిస్తుంది.
- `into_request()`: కేవలం URL పార్స్ చేసి `Request` ను తిరిగి ఇస్తుంది, కస్టమ్ సర్వీస్ కంపోజీషన్‌కు వీలుగా.

`Response` అందిస్తుంది:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` మరియు `is_informational()` తో.
- `header(name)`: నామ్ ప్రకారం మొదటి ఫీల్డ్‌ను టేర్చ్ చేస్తుంది, కేస్-ఇన్సెన్సిటివ్.
- `header_li()`: వైర్ ఓర్డర్‌లో అన్ని ఫీల్డ్ వ్యూలు తిరిగి ఇస్తుంది.
- `chunk_managed()`: తర్వాత `LocalBuf` చంక్‌ను తిరిగి ఇస్తుంది, ఎండ్‌లో `None` తిరిగి ఇస్తుంది.
- `into_buf()`: మిగిలిన రెస్పాన్స్ బాడీని ఒక `LocalBuf` లో అగ్రిగేట్ చేస్తుంది.
- `json::<T>()`: మిగిలిన రెస్పాన్స్ బాడీని JSON గా డీకోడ్ చేస్తుంది.

రిక్వెస్ట్ బాడీ మరియు స్టేటస్ కోడ్ టైపులు వరుసగా `Body`, `Method`, `StatusCode` మరియు `HeaderPair`; `Method::custom` RFC 9110 యొక్క టోకెన్ సింటాక్స్ ప్రకారం కస్టమ్ మెథడ్లను వెరిఫై చేస్తుంది.

## మిడ్లియర్లు

మిడ్లియర్లు `AsyncFn` ఆధారంగా ఉన్నాయి: సర్వీస్ ఏదైనా `AsyncFn(Request) -> Result<Response>`, మిడ్లియర్ `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` రెండింటినీ కంపోజ్ చేస్తుంది, `Middleware` కంపోజ్డ్ ఫలితాన్ని ఇంకా ముడగిస్తుంది, మొత్తం చైన్‌లో డైనమిక్ డిస్పాట్‌చింగ్ లేదు.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

కాన్ఫిగరేషన్‌ను సేవ్ చేయాల్సిన మిడ్లియర్లు `Mid` ని అప్లైమెంట్ చేస్తాయి: దాని `run` మెథడ్ ఇంటర్నల్ సర్వీస్‌ను జెనరిక్ పరామితిగా అక్సెప్ట్ చేస్తుంది, అందువల్ల హెల్పర్ ఫంక్షన్లు స్పసిఫిక్ సర్వీస్ టైప్‌ను నేమ్ చేయాల్సిన అవసరం లేదు, ఇంకా పూర్తిగా మోనోమొర్ఫిక్.

- `retry_mid(RetryCfg)`: ఇడెంపొటెంట్ మెథడ్లను మాత్రమే రీట్రై చేస్తుంది; డిఫాల్ట్ రెండుసార్లు రీట్రై. `RetryCfg` లో `with_max_retry`, `with_delay`, `with_backoff` మరియు `with_retry_if` మద్దతిస్తుంది, బుిల్ట్-ఇన్ జడ్జ్‌మెంట్ `UnexpectedEof`, కనెక్షన్ రీసెట్, బ్రోకెన్ పైప్ మరియు టైమ్‌అవుట్‌లను కవర్ చేస్తుంది. రెస్పాన్స్ బాడీ రీప్లే చేయలేని రిక్వెస్టులు (ఉదా. ఓపెన్ చేసిన ఫైల్) రీట్రై అవ్వవు.
- `timeout_mid(Duration)`: సింగిల్ ట్రై డీడ్‌లైన్, టైమ్‌అవుట్ అయితే `ReqError::Timeout` తిరిగి ఇస్తుంది.
- `header_mid(name, value)`: ఆ ఫీల్డ్ లేనప్పుడు ఇంజెక్ట్ చేస్తుంది.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ను ఇంజెక్ట్ చేస్తుంది.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` రవ్ `AsyncFn` మిడ్లియర్‌ను అటాచ్ చేస్తుంది, `Middleware::with_mid` `Mid` కన్‌స్ట్రక్టర్‌ను అటాచ్ చేస్తుంది, రెండూ ఆల్టర్నేటింగ్‌గా ఛైన్ చేయవచ్చు.

## థ్రెడ్-లొకల్ డిఫాల్ట్ క్లయింట్

`install_default_client(client)` ఒక స్పసిఫిక్ క్లయింట్‌ను ప్రస్తుత థ్రెడ్‌లో ఇన్స్టాల్ చేస్తుంది, `clear_default_client()` క్లియర్ చేస్తుంది. తర్వాత ఫ్రీ ఫంక్షన్లను నేరుగా పిలవవచ్చు, క్లయింట్‌ను ఎక్సిప్లిసిట్‌గా హోల్డ్ చేయనవసరం లేదు:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ఫ్రీ ఫంక్షన్లు `get`, `post`, `put`, `delete`, `head` మరియు `request(method, url)`, `DefaultRequestBuilder` తిరిగి ఇస్తాయి, సెండ్ తర్వాత `DefaultResponse` తిరిగి ఇస్తుంది. డిఫాల్ట్ స్లాట్ `thread_local! { LazyCell<RefCell<Option<...>>> }` తో సేవ్ అవుతుంది, వాడకము లేనప్పుడు అలొకేషన్ ఉండదు.

ఈ కంవీనియంస్ పాథ్ స్పసిఫిక్ డ్రైవర్ టైప్‌ను ఎరాజ్ చేయాల్సి ఉంటుంది, అందువల్ల ప్రతి కాల్‌లో ఒక లొకల్ ఫ్యూచర్‌ను బాక్స్ చేస్తుంది; టైప్డ్ `Client` మరియు మొత్తం మిడ్లియర్ పైప్‌లైన్ జీరో-బాక్సింగ్‌ను నిలుపుతుంది. క్లయింట్ ఇన్స్టాల్ లేకపోతే సెండ్ `ReqError::NoDefaultClient` తిరిగి ఇస్తుంది.

## కనెక్షన్ రీయూజ్ మరియు ప్రోటోకాల్ నిగోషియేషన్

HTTP/1.1 కనెక్షన్లు సైట్‌ప్రకారం `ConnPool` లో ఉంచబడతాయి. రెస్పాన్స్ బాడీ పూర్తిగా డ్రేన్ అయి `keep-alive` వాలిడ్‌గా ఉన్నప్పుడు, లీస్ `mark_reusable` తో పూల్‌కు తిరిగి వస్తుంది; ఎర్లీ డిస్పాస్, ప్రోటోకాల్ ఎర్రర్ లేదా టైమ్‌అవుట్ కనెక్షన్లను నేరుగా క్లోజ్ చేస్తుంది. ఎగ్జిక్యూటర్‌పై 1 Hz రీసైకిల్ హుక్ ఎక్స్‌పైర్డ్ ఐడల్ కనెక్షన్లను క్లియన్ అప్ చేస్తుంది, `Client::idle_conn_cnt()`, `idle_site_cnt()` పూల్ స్థితిని నిర్దీక్షించవచ్చు.

HTTP/2 కనెక్షన్లు సైట్‌ప్రకారం సింగిల్-కోర్ మ్యాపింగ్‌లో సేవ్ అవుతాయి, ఒకే కనెక్షన్‌పై అనేక రిక్వెస్టులు ప్రతి ఒక్కటి స్వతంత్ర `H2Stream` ను హోల్డ్ చేస్తుంది. కనెక్షన్ `GOAWAY`, ట్రాన్స్‌మిషన్ ఫెయిల్యూర్ లేదా క్లోజర్‌ను రీసైవ్ చేసిన తర్వాత, తర్వాతి లుప్‌లో దాన్ని రీమూవ్ చేసి అవసరం అయితే కొత్తది ఓపెన్ చేస్తుంది; మ్యాపింగ్‌కు సైట్ గరిష్టం ఉంది, అది క్రాస్ అయితే ముందుగా అవాల్లిన కనెక్షన్లను ఎలిమినేట్ చేస్తుంది.

ప్రోటోకాల్ ఎంచుకునేటప్పుడు:

- ప్లెయిన్‌టెక్స్ట్ + `H2PriorKnowledge`: నేరుగా `TcpStream` ను స్ప్లిట్ చేసి, HTTP/2 ప్రయియర్ నాలెడ్జ్ పంపుతుంది.
- ప్లెయిన్‌టెక్స్ట్ + ఇతర పాలసీలు: HTTP/1.1 వాడుతుంది.
- TLS: హ్యాండ్‌షేక్ తర్వాత ALPN రీడ్ చేస్తుంది; `h2` నిగోషియేట్ అయితే TLS స్ట్రీమ్‌ను స్ప్లిట్ చేసి HTTP/2 లోకి వెళ్తుంది, లేకపోతే HTTP/1.1 వాడుతుంది.

URL హోస్ట్ IPv4 లేదా IPv6 లిటరల్‌గా ఉన్నప్పుడు నేరుగా కనెక్ట్ అవుతుంది, DNS క్వెరీ జరపదు; ఇతర హోస్టులు RFC 8305 యొక్క హ్యాపీ ఎయ్‌బాల్స్ v2 ప్రకారం హ్యాండ్‌ల్ అవుతాయి: ప్యారలల్‌గా AAAA మరియు A క్వెరీలు, ఫ్యామిలీ వైజ్ యీల్టర్నేటింగ్, ప్రతి 250 మిల్లీసెకన్లకు తర్వాతి కనెక్షన్ ప్రయత్నం, మొదటి సక్సెస్ఫుల్‌ది వినిగ్‌గా ఉండి మిగిలిన ప్రయత్నాలను క్యాన్సిల్ చేస్తుంది. ఒక ఫ్యామిలీ క్వెరీ ఫెయిల్ లేదా ఖాళీ అయితే మరొక ఫ్యామిలీని బ్లాక్ చేయదు.

రీడైరెక్ట్లు డిఫాల్ట్‌గా గరిష్టం 5 జంపులు, 301, 302, 303, 307, 308 మద్దతిస్తుంది. 303 మరియు 301/302 యొక్క నాన్-ఇడెంపొటెంట్ రిక్వెస్టులు `GET` లోకి కన్వర్ట్ అయి రిక్వెస్ట్ బాడీని డ్రాప్ చేస్తాయి, ఆ రిక్వెస్ట్ బాడీని వర్ణించే ఫీల్డ్లను కూడా తొలగిస్తాయి; 307/308 మెథడ్ మరియు రీప్లే-బుల్ రిక్వెస్ట్ బాడీని నిలుపుతాయి, రీప్లే చేయలేకపోతే రెస్పాన్స్‌ను నేరుగా తిరిగి ఇస్తుంది. రిలేటివ్ `Location` ను RFC 3986 ప్రకారం మర్జ్ చేస్తుంది, `#fragment` లాంటి ఫ్రాగ్‌మెంట్-ఆనలీ రిఫరెన్సీలు ప్రస్తుత పాథ్ మరియు క్వెరీ స్ట్రింగ్‌ను నిలుపుతాయి, క్రాస్-ఆరిజిన్ జంపులు `authorization`, `cookie`, `proxy-authorization` మరియు పాత `host` ఫీల్డ్లను తొలగిస్తాయి. జంప్లు ఖాళీ అయినచో `ReqError::TooManyRedirect` తిరిగి ఇస్తుంది; `with_max_redirect` ను 0 కు సెట్ చేస్తే ఫాలో అవ్వకుండా నేరుగా `3xx` రెస్పాన్స్ తిరిగి ఇస్తుంది.

## మోడ్యూల్ నిర్మాణం

- `src/client.rs`: క్లయింట్, బిల్డర్, రిక్వెస్ట్ మరియు రెస్పాన్స్, డిఫాల్ట్ క్లయింట్ మరియు ప్రోటోకాల్ డిస్‌పాట్‌చింగ్.
- `src/mid.rs`: `AsyncFn` మిడ్లియర్లు, `Next`, `pipe`, `Middleware` మరియు రీట్రై, టైమ్‌అవుట్, హెడ్ ఇంజెక్షన్.
- `src/auth.rs`: URL పార్సింగ్ మరియు 24 బైట్ ఇన్‌లైన్ అథారిటీ.
- `src/pool.rs`: సైట్ మరియు టోటల్ కంట్రోల్‌తో ఐడల్ కనెక్షన్ పూల్ మరియు రీసైకిల్ హుక్.
- `src/h1.rs`: HTTP/1.1 మెసేజ్ స్కానింగ్, హెడ్ పార్సింగ్, చంక్డ్ డీకోడింగ్ మరియు రిక్వెస్ట్ ఎన్‌కోడింగ్.
- `src/hpack.rs`: RFC 7541 స్టేటిక్ టేబుల్, నార్మల్ హఫ్‌మన్ ఎన్/డికోడింగ్ మరియు 4 KB డైనమిక్ టేబుల్.
- `src/h2.rs`: RFC 9113 ఫ్రేం ఎన్/డికోడింగ్, బైడైరెక్షనల్ ఫ్లో కంట్రోల్, స్ట్రీమ్ స్టేట్ మెషీన్ మరియు కనెక్షన్ ఎంట్రీ పాయింట్.
- `src/error.rs`: యూనిఫైడ్ `ReqError`, డిపెండెన్సీ ఎర్రర్లు ట్రాన్స్‌పరెంట్‌గా ఫార్వర్డ్ అవుతాయి.
- `tests/client.rs`: HTTP/1.1, HTTP/2, ఫైల్ అప్‌లోడ్, రీడైరెక్ట్, JSON, మిడ్లియర్లు, డిఫాల్ట్ క్లయింట్ మరియు TLS ఎండ్-టు-ఎండ్ టెస్ట్ కేసులు.
- `tests/h2.rs`: HPACK ఎన్/డికోడింగ్, ఫ్రేమ్ స్టేట్ మెషీన్, ఫ్లో కంట్రోల్, క్యాన్సిలేషన్ మరియు వెయిక్-అప్ రెగ్రెషన్ టెస్ట్ కేసులు.
- `tests/miri_mem.rs`: క్యాన్సిలేషన్, హాఫ్-పేకెట్ రీట్రై, శత స్ట్రీమ్ క్యాన్సిలేషన్, రీసైకిల్ జీరో మరియు వేలు కనెక్షన్ డెన్సిటీ ఆడిట్.

## టెస్టులు

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` యొక్క సుమ్యులేటెడ్ భాగం Miri యొక్క ట్రీ బారోస్ మరియు స్ట్రిక్ట్ ఓరిజిన్ ఛెకీంగ్‌తో రన్ అవుతుంది; రియల్ లూప్‌బ్యాక్ భాగం లినుక్స్ మరియు macOS పైన సాంభరణ్ కీప్-అలైవ్ కనెక్షన్లను సెటప్ చేసి, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` మరియు `kb_per_conn` ను ప్రింట్ చేసి, డిస్క్రిప్టర్ కౌంట్ ప్రారంభ స్థితికి తిరిగి వచ్చిందని వెరిఫై చేస్తుంది. లినుక్స్‌లో `ktls` ఎనేబుల్ ఉండి కేనెల్‌లో `tls` మోడ్యూల్ లోడ్ అయితే, `ktls_cnt` 1000, `user_tls_size` 0 కావాలి; లేకపోతే యూజర్-స్పేస్ TLS కు తిరిగి వెళ్లి, ప్రతి కనెక్షన్ 2 KB కంటే తక్కువ వాడుతుంది.
