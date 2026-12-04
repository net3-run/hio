[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-வின் நிகர்பேடிக்குரிய HTTP கிளின்ட்.

இது URL, இணைப்புக் குவிப்பு, HTTP/1.1 செய்திகள், HTTP/2 மல்டிபிளக்ஸிங், HPACK, DNS, TLS, JSON ஆகியவற்றை ஒரே அடுக்குக்குள் வைக்கிறது, ஆனால் ஒவ்வொரு பாகமும் தனிநடையாக உள்ளது: ஒவ்வொரு இணைப்பும் ஒரு மையத்தைச் சேர்ந்தது, நிலை `Rc`, `RefCell`, `Cell` மூலம் மேலேக்கப்பட்டது, மூடப் பாதையில் பூட்டுகள் அல்லது அணு செயல்கள் இல்லை.

மேல் அடுக்கு பொதுவான கிளின்ட்கள் போல `get`, `post`, `.await` எழுதலாம்; கீழ் அடுக்கு இன்னும் ஒரு-மைய இணைப்புக் குவிப்பு மற்றும் மல்டிபிளக்ஸ்ட் இணைப்புகளை மீண்டும் பயன்படுத்துகிறது; இடைநிலைகள் Rust 2024-இன் `AsyncFn` மூலம் இணைக்கப்படுகின்றன, முழு சங்கிலியும் கன்பைல் நேரத்தில் மினமோபயிஸ் செய்யப்படுகிறது, `Box<dyn ...>` உருவாவதில்லை.

## முக்கிய சிறப்புகள்

- ஒரு-மைய பூட்டற்ற: இணைப்புக் குவிப்பு, ஸ்ட்ரீம் அட்டவணை, ஸ்ரூத் விண்டோ ஆகியவை நிகர்பேடி உரிமைக்கு ஏற்ப மாதிரிப்படுத்தப்படுகின்றன, மையங்களுக்கிடையே பகிரப்படுவதில்லை.
- இணைப்பு மீள்பயன்பாடு: HTTP/1.1 ஓய்வு இணைப்புகள் இணை-தளம் அடிப்படையில் மீட்டெடுக்கப்படுகின்றன, `keep-alive` பதில் முழுமையாக வெளியேற்றப்பட்டவுடன் குவிப்புக்குத் தானாகத் திரும்புகிறது; HTTP/2 இணைப்புகள் இணை-தளம் அடிப்படையில் நிரந்தரமாக வைக்கப்பட்டு மீண்டும் பயன்படுத்தப்படுகின்றன.
- முறை ஒட்டோமேட்டிக் ஒப்பந்தம்: TLS `AlpnPolicy` மூலம் `h2` மற்றும் `http/1.1` வழங்குகிறது, கைப்பிடிப்பிற்குப் பிறகு `alpn_protocol` மூலம் மல்டிபிளக்ஸிங் அல்லது செய்தி இணைப்பைத் தேர்ந்தெடுக்கிறது; சுத்தமான உரையாடல் நேரடியாக HTTP/2 முன்அறிவைப் பயன்படுத்தலாம்.
- நூல்-காப்பி பதிவேற்றம்: `.body_file(file, offset, len)` சுத்தமான அல்லது கெர்னல்-விலகல் இணைப்புகளில் `send_file` வழியாகச் செல்கிறது; பயனர்-நிலை TLS-இல் தானாகவே குறியாக்கப்பட்ட கலவரடிப்புகளுக்குத் திரும்புகிறது, ரெகார்ட் பாதுகாப்பை எப்போதும் தவிர்க்காது.
- நூல்-காப்பி பெறுதல்: HTTP/2-இன் `chunk_managed` குவிப்புப்புரமிமுகை ஹூக்கை நேரடியாகத் திருப்பித் தருகிறது; HTTP/1.1 இணைப்பிலிருந்து விண்டோ ஓரடிப்பை நகர்த்தி உடனடியாக விண்டோவை மீள்கிறது.
- மினமோபயிஸ்ட் இடைநிலைகள்: `AsyncFn`, `Next`, `pipe`, `Middleware` கூட்டுப்போலிபாயம் பூட்டற்ற குழாயை உருவாக்குகின்றன, மீள்செயல், காலக்கெடு, அங்கீகார தலைகள் அனைத்தும் கன்பைல் நேரத்தில் இன்லைன் செய்யப்படுகின்றன.
- கண்டிப்பான செய்தி பாதுகாப்பு: சமமான `Content-Length`, `Transfer-Encoding` மற்றும் `Content-Length` ஒரே நேரத்தில் இருப்பது, obs-fold போன்ற கோரிக்கை கடத்தல் ஆபத்துகள் இரண்டாலும் நிராகரிக்கப்படுகின்றன.
- விருப்பம் JSON: `json` சிறப்பு இயக்கப்படும்போது மட்டுமே `sonic-rs` அறிமுகப்படுத்தப்படுகிறது, முன்னிருப்பு உருவாக்கத்தில் JSON சார்பு இல்லை.

## விரைவு தொடக்கம்

கீழ்க்கண்ட உதாரணம் `examples/req_basic.rs`-க்கு ஒத்தது; நிர்ணயமான மெய்நிகர் பின்னணியில் கீப்-அலைவ் சர்வர் நிறுவப்பட்டு, மீள்செயல் இடைநிலை, அங்கீகார தலை இடைநிலை, நிகர்பேடிக்குரிய `get`/`post` மற்றும் `into_buf` வரிசைப்படுத்தி விளக்கப்படுகின்றன.

```rust
//! நிர்ணயமான மெய்நிகர் பின்னணியில் இயங்கும் HTTP/1.1 விளக்க நிகழ்வு.
//!
//! நிகழ்ச்சி முதலில் செயல்முறையினுள் கீப்-அலைவ் சர்வரைத் தொடங்கி, முதல் பதிலை நோக்கமாக வெட்டுகிறது, மீள்செயல் இடைநிலைக்கு வேலை கிடைக்க,
//! பிறகு, வகை-உள்ள கிளின்ட் மற்றும் நிகர்பேடிக்குரிய உபயோகிக் சார்புகள் மூலம் கோரிக்கைகளை அனுப்புகிறது.
//! முழு நேரமும் உண்மையான சாக்கெட்டுகளைத் தொடாது, எனவே எந்தப் பேட்டிφόமிலும் உடனடியாக முடிவடையும்.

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

/// விளக்க சர்வர் ஒருமுறை படிக்கும் அதிகபட்ச உண்மையின் எண்.
const READ_CHUNK: usize = 4096;

/// இணைப்பு சீரானதிற்குப் பிறகு சர்வர் திருப்பித் தரும் பதில் உடல்.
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

    // முதல் கோரிக்கை வெட்டப்பட்ட பதிலை எதிர்கொள்கிறது; மீள்செயல் இடைநிலை வேறொரு இணைப்பைத் திறந்த பிறகு வெற்றி.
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

    // தலை இடைநிலை பொதுவான கோரிக்கையில் ஒரு புலத்தைச் செலுத்துகிறது.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // உபயோகி பாதை நிகர்பேடிக்குரிய முன்னிருப்பு கிளின்டைப் பயன்படுத்துகிறது.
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

    // இடைநிலை உருவாக்கச் சார்பு ஒரு சாதாரண மதிப்பு மட்டுமே; இந்த வரி, கிளின்டை வைத்திருக்காமலும் தலை உதவி மதிப்பை உருவாக்கலாம் என்பதை மட்டும் விளக்குகிறது.
    let _mid = header_mid("x-example", "value");
  });
}

/// மேலும் உண்மைகளைப் படித்து `buf`-இல் எழுதுகிறது; உள்ளீடு முடிந்ததில் `false` திருப்பித் தருகிறது.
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

/// ஒரு கோரிக்கைத் தலையைப் படித்து அதன் நீளத்தைத் திருப்பித் தருகிறது.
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

/// கீப்-அலைவ் கோரிக்கைகளைச் சேவையளிக்கிறது; முதல் பதில் நோக்கமாக வெட்டப்பட்டது.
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

## சிறப்பு விசிகள்

முன்னிருப்பில் எந்த விருப்ப சார்பும் இயக்கப்படாது.

- `json`: `sonic-rs` குறியாக்க-புனர்பிரிவினை இயக்கப்படுகிறது, `.json_body()`, `Response::json()`, `DefaultResponse::json()` சேர்க்கப்படுகின்றன.
- `tls`: `hio_tls` மற்றும் `rustls` இயக்கப்படுகின்றன, HTTPS, ALPN ஒப்பந்தம் மற்றும் `ClientBuilder::with_tls_cfg` சேர்க்கப்படுகின்றன.
- `ktls`: `tls`-க்கு மேல் TLS ரெகார்ட் அடுக்கை Linux கெர்னலுக்கு ஒப்படைக்கிறது; கைப்பிடிப்பிற்குப் பிறகு இணைப்பு பயனர்-நிலை TLS நிலையைப் பயன்படுத்தாது; கெர்னல் `tls` தொகுதியை ஏற்றாத நிலையில் தானாகவே பயனர்-நிலைக்குத் திரும்புகிறது.

`Cargo.toml`-இல் சார்புகளில் தேவைக்கு ஏற்ப திறக்கவும்; உதாரணமாக JSON மற்றும் TLS-ஐ ஒரே நேரத்தில் இயக்குவதற்கு: `features = ["json", "tls"]`.

## கிளின்ட்

`ClientBuilder::new(driver)` ஒரு டிரைவரை ஏற்கிறது; உருவாக்கத்திற்குப் பிறகு காப்பி-செய்யக்கூடிய `Client` கிடைக்கிறது. காப்பி மட்டுமே ஒரு குறிப்பு எண்ணிக்கையை உயர்த்துகிறது; அனைத்துக் கையாள்களும் இணைப்புக் குவிப்பு, விளக்கி, TLS உள்ளமைப்பைப் பகிர்ந்து கொள்கின்றன.

பொதுவான உள்ளமைவுகள்:

- `with_timeout(Duration)`: முழு கோரிக்கைக்கு முன்னிருப்பு காலக்கெடு; `.timeout()` கோரிக்கை-அடிப்படையில் மேலேகிரப்படுத்த முடியும்.
- `with_pool_cfg(PoolCfg)`: ஒவ்வொரு இணை-தளத்திற்கும் மற்றும் உலகளாவிய ஓய்வு இணைப்புகளின் மேல்நீட்டிப்பு, ஓய்வு சேவை நேரம்.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` அல்லது `H2PriorKnowledge`.
- `with_default_header(name, value)`: கோரிக்கையில் அந்தப் புலம் இல்லையெனில் செலுத்துகிறது.
- `with_max_redirect(u32)`: முன்னிருப்பு 5; 0 என அமைத்தால் ரீடிரெக்ட் இழைவதில்லை.
- `with_resolver(Resolver)`: முன்னிருப்பு DNS விளக்கியை மாற்றுகிறது.
- `with_clock(Rc<dyn Clock>)`: ஓய்வு நேரமுத்திரைக்குப் பயன்படுத்தும் கடிகாரத்தை மாற்றுகிறது; நிர்ணயமான சோதனைகளில் மெய்நிகர் டிரைவர் கடத்தப்படுகிறது.
- `with_tls_cfg(ClientConfig)`: அழைப்பாளர் உருவாக்கிய rustls உள்ளமைவைப் பயன்படுத்துகிறது; உருவாக்கத்தின் போது இன்னும் `alpn_protocols` மேலேகிரப்பட்டு ஸ்ரூத் விசை எடுப்பு இயக்கப்படுகிறது.
- `with_root_cert(der)`: முன்னிருப்பு உள்ளமைப்பில் ஒரு DER நம்பிக்கைச் சங்கிலியைச் சேர்க்கிறது.

முன்னிருப்பு TLS உள்ளமைப்பின் மூலச் சான்று திரள் காலியாக உள்ளது; HTTPS-க்கு நம்பிக்கைச் சங்கிலி அல்லது முழு உள்ளமைவை வெளிப்படையாக வழங்க வேண்டும், இல்லையெனில் சர்வர் சான்றிதழைச் சரிபார்ப்பதில் தோல்வி கண்ட கைப்பிடிப்புத் தோல்வி அடையும்.

```rust
// system_root_li() பேட்டிபோம் சான்று சங்கிலியைப் படித்து, CertificateDer தவிரையினைத் திருப்பித் தருகிறது.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der)-ஐ மட்டுமே அழைத்து ஒரு நம்பிக்கைச் சங்கிலியைச் சேர்ப்பதும் முடியும்.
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

`Client`-ல் `get`, `post`, `put`, `delete`, `head` மற்றும் `request(method, url)` பயன்பாடாகும். `RequestBuilder` சார்புகள் அனைத்தும் சங்கிலி-அடுக்கு:

- `header(name, value)`: புலத்தைச் சேர்க்கிறது; பெயர் சேரமெழுத்துக்களாக மாற்றப்படுகிறது.
- `body_buf(impl IoBuf)`: காணக்கூடிய முன்னொட்டியை நினைவக உடலாக நகர்த்துகிறது.
- `body_local(LocalBuf)`: நினைவக உடலை நேரடியாக மாற்றிவிடுகிறது; மீண்டும் நகர்த்தப்படுவதில்லை.
- `body_file(file, offset, len)`: கோப்பு இடைவெளியைக் கோரிக்கை உடலாகப் பயன்படுத்துகிறது.
- `timeout(Duration)`: இந்தக் கோரிக்கையின் காலக்கெடுவை மேலேகிரப்படுத்துகிறது.
- `json_body(&T)`: JSON உடலாகத் தொடர்முறைப்படுத்தி உள்ளடக்க வகையை அமைக்கிறது.
- `send()`: முன்னிருப்பு குழாய் மூலம் அனுப்புகிறது.
- `send_with(mid)`: `Client::execute`-க்கு வெளியே ஒரு கூடுதல் இடைநிலை அடுக்கைச் சேர்க்கிறது.
- `into_request()`: URL மட்டுமே விளக்கிப்படுத்தி `Request`-ஐத் திருப்பித் தருகிறது; தனிப்பயன் சேவை இணைப்புகளுக்கு வசதியாக உள்ளது.

`Response` வெளிப்படுத்துகிறது:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()`, `is_informational()` உடன்.
- `header(name)`: பெயரால் முதல் புலத்தைத் தேடுகிறது; மேலெழுத்து-சேரமெழுத்து உணர்திறன் இல்லை.
- `header_li()`: இணை-வரிசையில் அனைத்துப் புலக் காட்சிகளையும் திருப்பித் தருகிறது.
- `chunk_managed()`: அடுத்த `LocalBuf` துண்டைத் திருப்பித் தருகிறது; முடிவில் `None` திருப்பித் தருகிறது.
- `into_buf()`: மீதமுள்ள பதில் உடலை ஒரு `LocalBuf`-இல் இணைக்கிறது.
- `json::<T>()`: மீதமுள்ள பதில் உடலை JSON ஆகப் புனர்பிரிவினை செய்கிறது.

கோரிக்கை உடல் மற்றும் நிலைக்குறியீட்டு வகைகள் `Body`, `Method`, `StatusCode`, `HeaderPair` ஆகும்; `Method::custom` RFC 9110-இன் டோக்கன் மொழியியல் படித் தனிப்பயன் முறைகளைச் சரிபார்க்கிறது.

## இடைநிலைகள்

இடைநிலைகள் `AsyncFn`-அடிப்படையிலானவை: சேவை எந்தவொரு `AsyncFn(Request) -> Result<Response>`-மும், இடைநிலை `AsyncFn(Request, Next<&S>) -> Result<Response>`-மும். `pipe` இரண்டையும் இணைக்கிறது, `Middleware` இணைந்த முடிவை மேலும் மூடிக் கொள்கிறது; முழு சங்கிலியிலும் நகர்மப் பிரதிநிதிப்பாடு இல்லை.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

உள்ளமைவைச் சேமிக்க வேண்டிய இடைநிலைகள் `Mid` மூலம் செயல்படுத்தப்படுகின்றன: அதன் `run` சார்பு உள் சேவையைப் பொதுமைப்படுத்திய வகை விளக்கமாக்கமாகப் பெறுகிறது; எனவே உதவிச் சார்புகள் குறிப்பிட்ட சேவை வகையைப் பெயரிட வேண்டாம், இன்னும் முழுமையாக மினமோபயிஸ் செய்யப்படுகிறது.

- `retry_mid(RetryCfg)`: சக்தி-இல் உள்ள முறைகளை மட்டுமே மீள்செயல் செய்கிறது; முன்னிருப்பில் இரண்டு முறை மீள்செயல். `RetryCfg`-இல் `with_max_retry`, `with_delay`, `with_backoff`, `with_retry_if` ஆகியவை ஆதரிக்கப்படுகின்றன; உள்வாங்கப்பட்ட தீர்மானம் `UnexpectedEof`, இணைப்பு மீட்டமைப்பு, குழாய் தோல்வி, காலக்கெடு ஆகியவற்றை உள்ளடக்கியது. பதில் உடல் மீள்பயன்பாடு செய்ய முடியாத கோரிக்கைகள் (திறந்த கோப்பு போன்றவை) மீள்செயல் செய்யப்படுவதில்லை.
- `timeout_mid(Duration)`: ஒருமுறை முயற்சிக்குக் காலக்கெடு; காலக்கெடு கடந்தால் `ReqError::Timeout` திருப்பித் தருகிறது.
- `header_mid(name, value)`: அந்தப் புலம் இல்லையெனில் செலுத்துகிறது.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` செலுத்துகிறது.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` மூலம் அசல் `AsyncFn` இடைநிலையை இணைக்கலாம், `Middleware::with_mid` மூலம் `Mid` உருவாக்கச் சார்பை இணைக்கலாம்; இரண்டும் மாறி மாறிச் சங்கிலி இணைப்பை அனுமதிக்கின்றன.

## நிகர்பேடிக்குரிய முன்னிருப்பு கிளின்ட்

`install_default_client(client)` ஒரு குறிப்பிட்ட கிளின்டைத் தற்போதைய நிகர்பேடியில் நிறுவுகிறது; `clear_default_client()` அழிக்கிறது. பிறகு, கிளின்டை வெளிப்படையாக வைத்திருக்காமல் இலவசச் சார்புகளை நேரடியாக அழைக்கலாம்:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

இலவசச் சார்புகள் `get`, `post`, `put`, `delete`, `head`, `request(method, url)` ஆகியவற்றை உள்ளடக்கியவை; `DefaultRequestBuilder`-ஐத் திருப்பித் தருகின்றன, அனுப்பிய பிறகு `DefaultResponse` கிடைக்கிறது. முன்னிருப்பு இடம் `thread_local! { LazyCell<RefCell<Option<...>>> }` மூலம் சேமிக்கப்படுகிறது; பயன்படுத்தப்படாதபோது ஒதுக்கப்படாது.

இந்த உபயோகி பாதை குறிப்பிட்ட டிரைவர் வகையை நீக்குவதால், ஒவ்வொரு அழைப்பிலும் ஒரு உள்ளூர் future பாக்ஸ்களாகிறது; வகை-உள்ள `Client` மற்றும் முழு இடைநிலை குழாயும் பூட்டற்ற நிலையில் உள்ளன. கிளின்ட் நிறுவப்படாதபோது அனுப்பினால் `ReqError::NoDefaultClient` திருப்பித் தருகிறது.

## இணைப்பு மீள்பயன்பாடு மற்றும் முறை ஒப்பந்தம்

HTTP/1.1 இணைப்புகள் இணை-தளம் அடிப்படையில் `ConnPool`-இல் வைக்கப்படுகின்றன. பதில் உடல் முழுமையாக வெளியேற்றப்பட்டு `keep-alive` செல்லுபடியாகும்போது, வாடகை `mark_reusable` மூலம் குவிப்புக்குத் திரும்புகிறது; முன்கூட்டியே தள்ளுவது, முறை பிழை அல்லது காலக்கெடு கொண்ட இணைப்புகள் நேரடியாக மூடப்படுகின்றன. இயக்குநரின் 1 Hz மீட்டெடுத்தல் ஹூக் காலாவதியான ஓய்வு இணைப்புகளைச் சுத்தம் செய்கிறது; `Client::idle_conn_cnt()`, `idle_site_cnt()` மூலம் குவிப்பு நிலையைக் காணலாம்.

HTTP/2 இணைப்புகள் இணை-தளம் அடிப்படையில் ஒரு-மைய நேரடி அட்டவணையில் சேமிக்கப்படுகின்றன; ஒரே இணைப்பில் பல கோரிக்கைகள் தனித்தனி `H2Stream`-களை வைத்திருக்கின்றன. இணைப்பு `GOAWAY` பெறும்போது, பரவரவு தோல்வி அல்லது மூடப்பட்ட பிறகு, அடுத்தத் தேடல் அதை நீக்கித் தேவைக்கு ஏற்ப புதியதை உருவாக்குகிறது; நேரடி அட்டவணையில் இணை-தள மேல்நீட்டிப்பு உள்ளது, தாண்டினால் மீண்டும் பயன்படுத்த முடியாத இணைப்புகள் முதலில் அகற்றப்படுகின்றன.

முறையைத் தேர்ந்தெடுக்கும்போது:

- சுத்தமான உரையாடல் + `H2PriorKnowledge`: `TcpStream`-ஐ நேரடியாகப் பிரித்து, HTTP/2 முன்அறிவை அனுப்புகிறது.
- சுத்தமான உரையாடல் + மற்ற கொள்கைகள்: HTTP/1.1 பயன்படுத்துகிறது.
- TLS: கைப்பிடிப்பிற்குப் பிறகு ALPN-ஐப் படிக்கிறது; `h2` ஒப்பந்தமானால் TLS ஸ்ட்ரீமைப் பிரித்து HTTP/2-க்குச் செல்கிறது, இல்லையெனில் HTTP/1.1 பயன்படுத்துகிறது.

URL தளம் IPv4 அல்லது IPv6 எண்ணியல் மதிப்பு எனில் நேரடியாக இணைக்கிறது, DNS வினவலைத் தொடங்குவதில்லை; மற்ற தளங்கள் RFC 8305-இன் ஹேபி ஆய்பால்ஸ் v2 படி செயலாக்கப்படுகின்றன: AAAA மற்றும் A-ஐப் பக்கவார்த்தை வினவுதல், குடும்பம் அடிப்படையில் மாறி மாறி வரிசைப்படுத்தல், 250 மில்லிநொடிகள் ஒவ்வொரு முறையும் அடுத்த இணைப்பைத் தொடங்குவது, முதல் வெற்றி முடியுமானால் மற்ற முயற்சிகள் ரத்து செய்யப்படுகின்றன. ஒரு குடும்பத்தின் வினவல் தோல்வி அல்லது காலியாக இருப்பது மற்ற குடும்பத்தைத் தாமதிக்காது.

ரீடிரெக்ட் முன்னிருப்பில் அதிகபட்சம் 5 தோடுகள்; 301, 302, 303, 307, 308 ஆதரிக்கப்படுகின்றன. 303 மற்றும் 301/302-இன் சக்தி-இல் கோரிக்கைகள் `GET`-ஆக மாற்றப்பட்டுக் கோரிக்கை உடல் தள்ளப்படுகிறது, அதேநேரம் அந்த உடலை விவரிக்கும் புலங்கள் நீக்கப்படுகின்றன; 307/308 முறை மற்றும் மீள்பயன்பாடக்கூடிய கோரிக்கை உடலைப் பாதுகாக்கிறது, மீள்பயன்பாடு முடியாதபோது பதில் அப்படியே திருப்பித் தரப்படுகிறது. உறவுப்பாட்டு `Location` RFC 3986 படி இணைக்கப்படுகிறது; `#fragment` போன்ற பகுதி-மட்ட குறிப்புகள் தற்போதைய பாதை மற்றும் வினவல் சங்கிலியைப் பாதுகாக்கின்றன; முனை-கடந்த தோடுகள் `authorization`, `cookie`, `proxy-authorization` மற்றும் பழைய `host` புலங்களை நீக்குகின்றன. தோடு எண்ணிக்கை கிடைத்த போது `ReqError::TooManyRedirect` திருப்பித் தருகிறது; `with_max_redirect`-ஐ 0 என அமைத்தால் ரீடிரெக்ட் இழைவதில்லை, `3xx` பதிலை நேரடியாகத் திருப்பித் தரும்.

## தொகுதி கட்டமைப்பு

- `src/client.rs`: கிளின்ட், உருவாக்குநர், கோரிக்கைகள் மற்றும் பதில்கள், முன்னிருப்பு கிளின்ட் மற்றும் முறை பிரதிநிதிப்பாடு.
- `src/mid.rs`: `AsyncFn` இடைநிலைகள், `Next`, `pipe`, `Middleware` மற்றும் மீள்செயல், காலக்கெடு, தலைச் செலுத்தல்.
- `src/auth.rs`: URL விளக்கிப்பொருள் மற்றும் 24 உண்மையள் உள்ளிணை authority.
- `src/pool.rs`: இணை-தளம் மற்றும் மொத்த அளவுக் கட்டுப்பாட்டுடன் ஓய்வு இணைப்புக் குவிப்பு மற்றும் மீட்டெடுத்தல் ஹூக்.
- `src/h1.rs`: HTTP/1.1 செய்தி நேசம், தலை விளக்கி, துண்டறிப்பு மற்றும் கோரிக்கை குறியாக்கம்.
- `src/hpack.rs`: RFC 7541 நிலையான அட்டவணை, தரமான Huffman குறியாக்க-புனர்பிரிவினை மற்றும் 4 KB நகர்ம அட்டவணை.
- `src/h2.rs`: RFC 9113 ஹூக் குறியாக்க-புனர்பிரிவினை, இரு-இருப்பு ஸ்ரூத் கட்டுப்பாடு, ஸ்ட்ரீம் நிலை இயந்திரம் மற்றும் இணைப்பு நுழைவு.
- `src/error.rs`: ஒற்றை `ReqError`, சார்பு பிழைகள் வெளிப்படையாக முன்னோக்கம்.
- `tests/client.rs`: HTTP/1.1, HTTP/2, கோப்பு பதிவேற்றம், ரீடிரெக்ட், JSON, இடைநிலைகள், முன்னிருப்பு கிளின்ட் மற்றும் TLS முனை-முனைச் சோதனை நிகழ்வுகள்.
- `tests/h2.rs`: HPACK குறியாக்க-புனர்பிரிவினை, ஹூக் நிலை இயந்திரம், ஸ்ரூத் கட்டுப்பாடு, ரத்து மற்றும் எழுப்பல் பின்திரிப்புச் சோதனை நிகழ்வுகள்.
- `tests/miri_mem.rs`: ரத்து, பாதை-பாக்கெட் மீள்செயல், நூறு-ஸ்ட்ரீம் ரத்து, மீட்டெடுத்தல் தோல்வி மற்றும் ஆயிரம்-இணைப்பு அடர்த்திக் கணக்காக்கம்.

## சோதனைகள்

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-இன் மெய்நிகர் பகுதி Miri-இன் டீர்ப் போரோஸ் மற்றும் கண்டிப்பான ஆதாரச் சரிபார்ப்பின் கீழ் இயங்குகிறது; உண்மையான லூப்-பேக் பகுதி Linux மற்றும் macOS-இல் ஆயிரம் கீப்-அலைவ் இணைப்புகளை உருவாக்கி, `ktls_cnt`, `user_tls_size`, `rss_delta_kb`, `kb_per_conn` ஆகியவற்றை அச்சிட்டு, விவரக்குறி எண்ணிக்கை ஆரம்பப் புள்ளியுக்குத் திரும்புகிறது என்பதைச் சரிபார்க்கிறது. Linux-இல் `ktls` இயக்கப்பட்டுக் கெர்னல் `tls` தொகுதியை ஏற்றியிருந்தால், `ktls_cnt` 1000, `user_tls_size` 0 ஆக இருக்க வேண்டும்; இல்லையெனில் பயனர்-நிலை TLS-க்குத் திரும்பி, ஒவ்வொரு இணைப்பும் 2 KB-க்குக் கீழ் பயன்படுத்துகிறது.
