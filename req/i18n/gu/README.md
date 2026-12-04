[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio નું થ્રેડ-લોકલ HTTP ક્લાયન્ટ.

તે URL અને કનેક્શન પૂલ, HTTP/1.1 મેસેજ, HTTP/2 મલ્ટિપ્લેક્સિંગ, HPACK, DNS, TLS અને JSON એક જ સ્તરે રાખે છે, પરંતુ દરેક ઘટક સ્વતંત્ર છે: દરેક કનેક્શન ફક્ત એક કોરને અનુભૂંધિત છે, સ્થિતિ `Rc`, `RefCell`, `Cell` દ્વારા પ્રબંધિત છે, હોટ પાથમાં કોઈ લોક અથવા એટોમિક ઓપરેશન નથી.

ઉપરના સ્તરો સામાન્ય ક્લાયન્ટની સમાન `get`, `post` અને `.await` લખી શકે છે, નીચેનું સ્તર હજી પણ સિંગલ-કોર કનેક્શન પૂલ અને મલ્ટિપ્લેક્સિંગ કનેક્શન પુનઃવન્ય કરે છે; મિડલવેર Rust 2024 ના `AsyncFn` સંયોજન વાપરે છે, સંપૂર્ણ શૃંખળા કંપાઈલ ટાઈમ પર મોનોમોર્ફાઈઝ થાય છે, `Box<dyn ...>` ઉત્પન્ન થતું નથી.

## મુખ્ય મુદ્દા

- સિંગલ-કોર લોક-ફ્રી: કનેક્શન પૂલ, ફ્લો ટેબલ, ટ્રાફિક વિન્ડો બધા થ્રેડ ઓનરશિપ પ્રમાણે મોડેલ કરવામાં આવે છે, કોર વચ્ચે શેર કરવામાં આવતા નથી.
- કનેક્શન પુનઃવન્ય: HTTP/1.1 ઇડલ કનેક્શન સાઇટ પ્રમાણે રિક્લેમ થાય છે, `keep-alive` રિસ્પોન્સ ખાલી થયા પછી આપોઆપ પૂલમાં પાછું ફેરતું; HTTP/2 કનેક્શન સાઇટ પ્રમાણે રેઝિડેન્ટ રહે છે અને પુનઃવન્ય થાય છે.
- પ્રોટોકોલ ઓટો-નિગોશિયેશન: TLS `AlpnPolicy` પ્રમાણે `h2` અને `http/1.1` પ્રદાન કરે છે, હેન્ડશેક પછી `alpn_protocol` મુજબ મલ્ટિપ્લેક્સિંગ અથવા મેસેજ કનેક્શન પસંદ કરે છે; પ્લેન્ટેક્સ્ટ સીધું HTTP/2 પ્રિયર કનોલેજ વાપરી શકે છે.
- શૂન્ય-કોપી અપલોડ: `.body_file(file, offset, len)` પ્લેન્ટેક્સ્ટ અથવા કર્નલ-ઓફલોડેડ કનેક્શન પર `send_file` વાપરે છે; યૂઝર-સ્પેસ TLS પર આપોઆપ એન્ક્રિપ્ટેડ રીડ/રાઇટ પર પાછું ફેરે છે, રેકોર્ડ પ્રોટેક્શન કદી બાયપાસ કરતું નથી.
- શૂન્ય-કોપી રિસિવ: HTTP/2 નું `chunk_managed` સીધું પૂલેડ ફ્રેમ ચક પરત કરે છે; HTTP/1.1 કનેક્શન રીડ વિન્ડોમાંથી એક કોપી કરે છે અને તરત વિન્ડો પાછી અપાવે છે.
- મોનોમોર્ફાઈઝ્ડ મિડલવેર: `AsyncFn`, `Next`, `pipe` અને `Middleware` શૂન્ય-બોક્સિંગ પાઈપલાઇન બનાવે છે, રિટ્રાય, ટાઈમઆઉટ અને ઓથન્ટિકેશન હેડર બધા કંપાઈલ ટાઈમ પર ઇનલાઈન થાય છે.
- સખત મેસેજ પ્રોટેક્શન: વિરોધાભાસી `Content-Length`, `Transfer-Encoding` અને `Content-Length` પરસ્પર હાજરી, obs-fold અને અન્ય રિક્વેસ્ટ સ્મગલિંગ જોખમ બધા અસ્વીકૃત કરવામાં આવે છે.
- વૈકલ્પિક JSON: `sonic-rs` ફક્ત `json` ફીચર સક્રિય હોય ત્યારે જ રજૂ થાય છે, ડિફોલ્ટ બિલ્ડમાં JSON આધાર નથી.

## ઝડપી પ્રારંભ

નીચેનું ઉદાહરણ `examples/req_basic.rs` સાથે અનુરૂપ છે, નિશ્ચિત મોક બેકએન્ડ પર કીપ-એલિવ સર્વર શરૂ કરે છે, ક્રમે રિટ્રાય મિડલવેર, ઓથન્ટિકેશન હેડર મિડલવેર, થ્રેડ-લોકલ `get`/`post` અને `into_buf` ની પ્રદર્શિત કરે છે.

```rust
//! નિશ્ચિત મોક બેકએન્ડ પર ચાલતું HTTP/1.1 ડેમો.
//!
//! પ્રોગ્રામ પહેલા પ્રોસેસમાં કીપ-એલિવ સર્વર શરૂ કરે છે, પ્રથમ રિસ્પોન્સ નિદાર્જથી કપી દે છે જેથી રિટ્રાય મિડલવેરને કામ મળે,
//! પછી ટાઈપેડ ક્લાયન્ટ અને થ્રેડ-લોકલ કન્વિનિયન્ટ ફંક્શન દ્વારા અનુક્રમે રિક્વેસ્ટ મોકલે છે.
//! સંપૂર્ણ પ્રક્રિયામાં કોઈ વાસ્તવિક સોકેટનો સંપર્ક થતો નથી, તેથી કોઈપણ પ્લેટફોર્મ પર તરત ચલાવી શકાય છે.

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

/// ડેમો સર્વરનું એક જ વારે વંચાયેલી મહત્તમ બાઈટ સંખ્યા.
const READ_CHUNK: usize = 4096;

/// કનેક્શન સામાન્ય હોયા પછી સર્વર દ્વારા પરત કરવામાં આવતું રિસ્પોન્સ બોડી.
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

    // પ્રથમ રિક્વેસ્ટ કપાયેલા રિસ્પોન્સનો સામનો કરે છે, રિટ્રાય મિડલવેર નવી કનેક્શન ખોલીને સફળ થાય છે.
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

    // હેડર મિડલવેર સામાન્ય રિક્વેસ્ટમાં એક ફીલ્ડ ઇન્જેક્ટ કરે છે.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // કન્વિનિયન્ટ પાથ થ્રેડ-લોકલ ડિફોલ્ટ ક્લાયન્ટ વાપરે છે.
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

    // મિડલવેર કન્સ્ટ્રક્ટર ફક્ત સામાન્ય મૂલ્ય છે; આ લાઈન ફક્ત તે પ્રદર્શિત કરે છે કે ક્લાયન્ટ રાખ્યા વગર પણ હેડર હેલ્પર મૂલ્ય બનાવી શકાય.
    let _mid = header_mid("x-example", "value");
  });
}

/// વધુ બાઈટ વંચીને `buf` માં લખવાનું ચાલુ રાખો, ઇનપુટ પૂરું થાય ત્યારે `false` પરત કરો.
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

/// એક રિક્વેસ્ટ હેડર વંચો અને તેની લંબાઈ પરત કરો.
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

/// કીપ-એલિવ રિક્વેસ્ટનું સેવા આપો; પ્રથમ રિસ્પોન્સ નિદાર્જથી કપાયેલો છે.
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

## ફીચર ફ્લેગ

ડિફોલ્ટમાં કોઈ વૈકલ્પિક આધાર સક્રિય નથી.

- `json`: `sonic-rs` કોડેક સક્રિય કરે છે, `.json_body()`, `Response::json()` અને `DefaultResponse::json()` ઉમેરે છે.
- `tls`: `hio_tls` અને `rustls` સક્રિય કરે છે, HTTPS, ALPN નિગોશિયેશન અને `ClientBuilder::with_tls_cfg` ઉમેરે છે.
- `ktls`: `tls` ની ઉપર TLS રેકોર્ડ સ્તર Linux કર્નલને સોંપે છે, હેન્ડશેક પછી કનેક્શન યૂઝર-સ્પેસ TLS સ્થિતિ રાખતું નથી; કર્નલે `tls` મોડ્યુલ લોડ કર્યું ન હોય ત્યારે આપોઆપ યૂઝર-સ્પેસ પર પાછું ફેરે છે.

`Cargo.toml` ના આધારોમાં જરૂર મુજબ ખોલો, ઉદાહરણ તરીકે JSON અને TLS બંને સક્રિય કરવા: `features = ["json", "tls"]`.

## ક્લાયન્ટ

`ClientBuilder::new(driver)` એ ડ્રાઈવર સ્વીકારે છે, બિલ્ડ પછી ક્લોન-યોગ્ય `Client` મળે છે. ક્લોન ફક્ત એક વાર રેફરન્સ કાઉન્ટ વધારે છે, બધા હેન્ડલ કનેક્શન પૂલ, પાર્સર અને TLS કન્ફિગ્યુરેશન શેર કરે છે.

સામાન્ય કન્ફિગ્યુરેશન:

- `with_timeout(Duration)`: સંપૂર્ણ રિક્વેસ્ટ માટે ડિફોલ્ટ ડેડલાઈન, `.timeout()` રિક્વેસ્ટ પ્રમાણે ઓવરરાઈડ કરી શકે છે.
- `with_pool_cfg(PoolCfg)`: સાઇટ અને ગ્લોબલ પ્રમાણે ઇડલ કનેક્શન મર્યાદા, ઇડલ સર્વાઈવલ સમય.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` અથવા `H2PriorKnowledge`.
- `with_default_header(name, value)`: રિક્વેસ્ટમાં તે ફીલ્ડ ગાયબ હોય ત્યારે ઇન્જેક્ટ કરે છે.
- `with_max_redirect(u32)`: ડિફોલ્ટ 5; 0 નિધારીને રિડાયરેક્ટ અનુસરતું નથી.
- `with_resolver(Resolver)`: ડિફોલ્ટ DNS રિઝોલ્વરને બદલે છે.
- `with_clock(Rc<dyn Clock>)`: ઇડલ ટાઈમસ્ટેમ્પ માટે વપરાતી ક્લોકને બદલે છે, નિશ્ચિત ટેસ્ટમાં મોક ડ્રાઈવર વાપરે છે.
- `with_tls_cfg(ClientConfig)`: કૉલર-બિલ્ટ rustls કન્ફિગ્યુરેશન વાપરે છે; બિલ્ડ દરમિયાન `alpn_protocols` ઓવરરાઈડ કરે છે અને ટ્રાફિક કી એક્સ્ટ્રેક્શન સક્રિય કરે છે.
- `with_root_cert(der)`: ડિફોલ્ટ કન્ફિગ્યુરેશનમાં એક DER ટ્રસ્ટ એન્કર ઉમેરે છે.

ડિફોલ્ટ TLS કન્ફિગ્યુરેશનનું રૂટ સર્ટિફિકેટ સેટ ખાલી છે, HTTPS માટે સ્પષ્ટપણે ટ્રસ્ટ એન્કર અથવા સંપૂર્ણ કન્ફિગ્યુરેશન પ્રદાન કરવું પડશે, નહીંતર સર્વર સર્ટિફિકેટ નિષ્ણેત કરી ન શકવાને કારણે હેન્ડશેક નિષ્ફળ થશે.

```rust
// system_root_li() પ્લેટફોર્મ સર્ટિફિકેટ સ્ટોર વંચે છે, CertificateDer લિસ્ટ પરત કરે છે.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// એકમિત્તે ફક્ત .with_root_cert(der) કોલ કરીને એક ટ્રસ્ટ એન્કર ઉમેરી શકાય.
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

`Client` `get`, `post`, `put`, `delete`, `head` અને `request(method, url)` પ્રદાન કરે છે. `RequestBuilder` ની પદ્ધતિઓ બધી ચેઈન-યોગ્ય છે:

- `header(name, value)`: ફીલ્ડ ઉમેરે છે, નામ એકમિત્તે લોવરકેસમાં રૂપાંતરિત થાય છે.
- `body_buf(impl IoBuf)`: દૃશ્યમાન પૂર્વવર્તીને મેમરી બોડીમાં કોપી કરે છે.
- `body_local(LocalBuf)`: સીધું મેમરી બોડી સોંપે છે, વધુ કોપી થતું નથી.
- `body_file(file, offset, len)`: ફાઈલ રેન્જને રિક્વેસ્ટ બોડી તરીકે વાપરે છે.
- `timeout(Duration)`: આ રિક્વેસ્ટ માટે ડેડલાઈન ઓવરરાઈડ કરે છે.
- `json_body(&T)`: JSON બોડીમાં સિરિયલાઈઝ કરે છે અને કન્ટેન્ટ ટાઈપ સેટ કરે છે.
- `send()`: ડિફોલ્ટ પાઈપલાઈન દ્વારા મોકલે છે.
- `send_with(mid)`: `Client::execute` ની બહાર એક વધુ મિડલવેર સ્તર લપેટી દે છે.
- `into_request()`: ફક્ત URL પાર્સ કરે છે અને `Request` પરત કરે છે, કસ્ટમ સર્વિસ સંયોજન માટે સુવિધાજનક છે.

`Response` નીચેના પ્રદાન કરે છે:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` અને `is_informational()` સાથે.
- `header(name)`: નામ પ્રમાણે પ્રથમ ફીલ્ડ શોધે છે, કેસ-અસંવેદનશીલ.
- `header_li()`: વાયર ક્રમમાં બધી ફીલ્ડ વ્યૂ પરત કરે છે.
- `chunk_managed()`: આગળનું `LocalBuf` ચક પરત કરે છે, પૂરું થાય ત્યારે `None` પરત કરે છે.
- `into_buf()`: બાકી રહેલું રિસ્પોન્સ બોડી એક `LocalBuf` માં એકત્રિત કરે છે.
- `json::<T>()`: બાકી રહેલા રિસ્પોન્સ બોડીને JSON માં ડિકોડ કરે છે.

રિક્વેસ્ટ બોડી અને સ્ટેટસ કોડ ટાઈપો અનુક્રમે `Body`, `Method`, `StatusCode` અને `HeaderPair` છે; `Method::custom` RFC 9110 ના ટોકન વ્યાકરણ પ્રમાણે કસ્ટમ મેથડ્સ સત્તાવાર કરે છે.

## મિડલવેર

મિડલવેર `AsyncFn` પર આધારિત છે: સર્વિસ કોઈ પણ `AsyncFn(Request) -> Result<Response>` છે, મિડલવેર `AsyncFn(Request, Next<&S>) -> Result<Response>` છે. `pipe` બંનેનું સંયોજન કરે છે, `Middleware` સંયોજન પરિણામને વધુ લપેટી રાખે છે, સંપૂર્ણ શૃંખળામાં કોઈ ડાયનેમિક ડિસ્પેચ નથી.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

સેટિંગ જાળવવા માટે મિડલવેર `Mid` અમલ ઉપયોગ કરે છે: તેનું `run` પદ્ધતી આંતરિક સર્વિસને જેનરિક પરામિત્ત તરીકે લે છે, તેથી હેલ્પર ફંક્શનને ચોક્કસ સર્વિસ ટાઈપનું નામ આપવું પડતું નથી, હજી પણ સંપૂર્ણ મોનોમોર્ફાઈઝ્ડ.

- `retry_mid(RetryCfg)`: ફક્ત ઇડેમ્પોન્ટ મેથડ્સ રિટ્રાય કરે છે; ડિફોલ્ટ બે વાર રિટ્રાય કરે છે. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` અને `with_retry_if` સપોર્ટ કરે છે, ઇન-બિલ્ટ નિર્ણય `UnexpectedEof`, કનેક્શન રિસેટ, બ્રોકન પાઈપ અને ટાઈમઆઉટ કવર કરે છે. રિસ્પોન્સ બોડી રિપ્લે કરી ન શકાય તેવા રિક્વેસ્ટ (ખુલ્લી ફાઈલ જેવી) રિટ્રાય કરવામાં આવતા નથી.
- `timeout_mid(Duration)`: એક જ પ્રયાસ માટે ડેડલાઈન, ટાઈમઆઉટ પર `ReqError::Timeout` પરત કરે છે.
- `header_mid(name, value)`: ફીલ્ડ ગાયબ હોય ત્યારે ઇન્જેક્ટ કરે છે.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ઇન્જેક્ટ કરે છે.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` રો `AsyncFn` મિડલવેર સ્વીકારે છે, `Middleware::with_mid` `Mid` કન્સ્ટ્રક્ટર સ્વીકારે છે, બંને વ્યત્યસ્ત ચેઈન-યોગ્ય છે.

## થ્રેડ-લોકલ ડિફોલ્ટ ક્લાયન્ટ

`install_default_client(client)` ચોક્કસ ક્લાયન્ટને વર્તમાન થ્રેડમાં ઇન્સ્ટોલ કરે છે, `clear_default_client()` તેને સાફ કરે છે. તે પછી, ફ્રી ફંક્શન સ્પષ્ટપણે ક્લાયન્ટ રાખ્યા વગર સીધા કોલ કરી શકાય:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ફ્રી ફંક્શનમાં `get`, `post`, `put`, `delete`, `head` અને `request(method, url)` સમાવિષ્ટ છે, `DefaultRequestBuilder` પરત કરે છે, મોકલ્યા પછી `DefaultResponse` મળે છે. ડિફોલ્ટ સ્લોટ `thread_local! { LazyCell<RefCell<Option<...>>> }` માં સચવાય છે, વપરાતું ન હોય ત્યારે ફાળવવામાં આવતું નથી.

આ કન્વિનિયન્ટ પાથ ચોક્કસ ડ્રાઈવર ટાઈપ ઇસારા કરવાની જરૂર છે, તેથી દરેક કોલ એક લોકલ ફ્યુચર બોક્સ કરે છે; ટાઈપેડ `Client` અને સંપૂર્ણ મિડલવેર પાઈપલાઈન શૂન્ય-બોક્સિંગ રહે છે. ક્લાયન્ટ ઇન્સ્ટોલ ન હોય ત્યારે મોકલવા પર `ReqError::NoDefaultClient` પરત કરે છે.

## કનેક્શન પુનઃવન્ય અને પ્રોટોકોલ નિગોશિયેશન

HTTP/1.1 કનેક્શન સાઇટ પ્રમાણે `ConnPool` માં મૂકાય છે. રિસ્પોન્સ બોડી સંપૂર્ણ રીતે ખાલી અને `keep-alive` માન્ય હોય ત્યારે, લીઝ `mark_reusable` વડે પૂલમાં પાછું ફેરે છે; આગરથી નાંખેલા, પ્રોટોકોલ ભૂલ અથવા ટાઈમઆઉટ થયેલા કનેક્શન સીધા બંધ કરવામાં આવે છે. એક્સિક્યુટર પર 1 Hz રિક્લેમ હૂક એક્સપાયરેડ ઇડલ કનેક્શન સાફ કરે છે, `Client::idle_conn_cnt()`, `idle_site_cnt()` પૂલ સ્થિતિ નિરીક્ષણ કરી શકે છે.

HTTP/2 કનેક્શન સાઇટ પ્રમાણે સિંગલ-કોર મેપમાં સચોવવાય છે, તે જ કનેક્શન પરના ઘણા રિક્વેસ્ટ દરેક સ્વતંત્ર `H2Stream` રાખે છે. કનેક્શન `GOAWAY`, ટ્રાન્સફર ફેઇલ અથવા બંધ થયા પછી, આગલો લૂકઅપ તેને દૂર કરે છે અને જરૂર મુજબ નવું બનાવે છે; મેપમાં સાઇટ મર્યાદા છે, વધી જાય ત્યારે પહેલા અનુપલબ્ધ કનેક્શન ઇવિક્ટ કરે છે.

પ્રોટોકોલ પસંદ કરતી વખતે:

- પ્લેન્ટેક્સ્ટ સાથે `H2PriorKnowledge`: સીધું `TcpStream` વિભાજિત કરો, HTTP/2 પ્રિયર કનોલેજ મોકલો.
- પ્લેન્ટેક્સ્ટ સાથે અન્ય નિતીઓ: HTTP/1.1 વાપરો.
- TLS: હેન્ડશેક પછી ALPN વંચો; `h2` નિગોશિયેટ થયું હોય તો TLS સ્ટ્રીમને HTTP/2 માં વિભાજિત કરો, નહીંતર HTTP/1.1 વાપરો.

URL હોસ્ટ IPv4 અથવા IPv6 લિટરલ હોય ત્યારે સીધું કનેક્શન કરો, DNS કવૈરી શરૂ ન કરો; અન્ય હોસ્ટ RFC 8305 ના Happy Eyeballs v2 પ્રમાણે છે: AAAA અને A ની સમાંતર કવૈરી, ફેમિલી પ્રમાણે ઇન્ટરલીવ, દર 250 મિલિસેકન્ડે આગલું કનેક્શન શરૂ કરો, પ્રથમ સફળતા જીતે છે અને બાકીના પ્રયાસ રદ કરે છે. એક ફેમિલી કવૈરી નિષ્ફળ અથવા ખાલી હોવાથી બીજી ફેમિલી રોકાતી નથી.

રિડાયરેક્ટ ડિફોલ્ટમાં વધુમાં વધુ 5 હોપ, 301, 302, 303, 307, 308 સપોર્ટ. 303 અને 301/302 ની નોન-ઇડેમ્પોન્ટ રિક્વેસ્ટ `GET` માં રૂપાંતરિત થાય છે અને રિક્વેસ્ટ બોડી નાંખી દેવાય છે, સાથેમાં તે રિક્વેસ્ટ બોડીનું વર્ણન કરતી ફીલ્ડ દૂર કરવામાં આવે છે; 307/308 મેથડ અને રિપ્લે-યોગ્ય રિક્વેસ્ટ બોડી સાચવે છે, રિપ્લે ન થાય તો રિસ્પોન્સ એકમિત્તે પરત કરે છે. રિલેટિવ `Location` RFC 3986 પ્રમાણે મર્જ થાય છે, `#fragment`-ફક્ત રિફરન્સ વર્તમાન પાથ અને કવૈરી સ્ટ્રિંગ સાચવે છે, ક્રોસ-ઓરિજિન રિડાયરેક્ટ `authorization`, `cookie`, `proxy-authorization` અને જૂના `host` ફીલ્ડ દૂર કરે છે. હોપ મર્યાદા પૂરી થાય ત્યારે `ReqError::TooManyRedirect` પરત કરે છે; `with_max_redirect` 0 નિધારીને અનુસરતું નથી, સીધું `3xx` રિસ્પોન્સ પરત કરાય છે.

## મોડ્યુલ રચના

- `src/client.rs`: ક્લાયન્ટ, બિલ્ડર, રિક્વેસ્ટ અને રિસ્પોન્સ, ડિફોલ્ટ ક્લાયન્ટ અને પ્રોટોકોલ ડિસ્પેચ.
- `src/mid.rs`: `AsyncFn` મિડલવેર, `Next`, `pipe`, `Middleware` અને રિટ્રાય, ટાઈમઆઉટ, હેડર ઇન્જેક્શન.
- `src/auth.rs`: URL પાર્સિંગ અને 24-બાઈટ ઇનલાઈન ઓથોરિટી.
- `src/pool.rs`: સાઈટ અને કુલ દ્વારા નિયંત્રિત ઇડલ કનેક્શન પૂલ અને રિક્લેમ હૂક.
- `src/h1.rs`: HTTP/1.1 મેસેજ સ્કેનિંગ, હેડર પાર્સિંગ, ચક ડિકોડિંગ અને રિક્વેસ્ટ એન્કોડિંગ.
- `src/hpack.rs`: RFC 7541 સ્ટેટિક ટેબલ, કાનૌનિકલ Huffman એન્કોડિંગ/ડિકોડિંગ અને 4 KB ડાયનેમિક ટેબલ.
- `src/h2.rs`: RFC 9113 ફ્રેમ એન્કોડિંગ/ડિકોડિંગ, દ્વિદિશીય ફ્લો કંટ્રોલ, સ્ટ્રીમ સ્ટેટ મશીન અને કનેક્શન એન્ટ્રી.
- `src/error.rs`: એકસ્ટ્રિત `ReqError`, આધાર ભૂલો સ્પષ્ટતાથી આગળ મોકલવામાં આવે છે.
- `tests/client.rs`: HTTP/1.1, HTTP/2, ફાઈલ અપલોડ, રિડાયરેક્ટ, JSON, મિડલવેર, ડિફોલ્ટ ક્લાયન્ટ અને TLS એન્ડ-ટુ-એન્ડ ટેસ્ટ કિસ્સા.
- `tests/h2.rs`: HPACK એન્કોડિંગ/ડિકોડિંગ, ફ્રેમ સ્ટેટ મશીન, ફ્લો કંટ્રોલ, કેન્સલ અને વેક રિગ્રેશન ટેસ્ટ કિસ્સા.
- `tests/miri_mem.rs`: કેન્સલ, અર્ધ-પેકેટ રિટ્રાય, સદી-સ્ટ્રીમ કેન્સલ, રિક્લેમ-ટુ-ઝીરો અને હજાર-કનેક્શન ઘનતા ઓડિટ.

## ટેસ્ટિંગ

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` નું મોક ભાગ Miri ના Tree Borrows અને સખત પ્રોવેનન્સ ચેકિંગ હેઠળ ચાલે છે; વાસ્તવિક લૂપબેક ભાગ Linux અને macOS પર હજાર કીપ-એલિવ કનેક્શન સ્થાપિત કરે છે, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` અને `kb_per_conn` પ્રિન્ટ કરે છે, અને ડિસ્ક્રિપ્ટર સંખ્યા શરૂઆતના બિંદુ પર પાછી છે તે ચકાસે છે. Linux પર `ktls` સક્રિય અને કર્નલે `tls` મોડ્યુલ લોડ કર્યું હોય ત્યારે, `ktls_cnt` 1000 હોવું જોઈએ, `user_tls_size` 0 હોવું જોઈએ; નહીંતર યૂઝર-સ્પેસ TLS પર પાછું ફેરે છે, પ્રતિ-કનેક્શન વપરાશ 2 KB નીચે હોય છે.
