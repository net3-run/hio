[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio യുടെ ത്രെഡ്-ലോക്കൽ HTTP ക്ലയന്റ്.

ഇത് URL, കോൺലക്ഷൻ പൂൾ, HTTP/1.1 മെസ്സേജുകൾ, HTTP/2 മൾട്ടിപ്ലക്സിംഗ്, HPACK, DNS, TLS, JSON എന്നിവ ഒരേ തലത്തിൽ ഒരുക്കുന്നു, പക്ഷേ ഓരോ ഘടകവും പരസ്പരം സ്വതന്ത്രമാണ്: ഓരോ കോൺലക്ഷനും ഒരു കോറിലേക്കാണ് ഉപയോഗിക്കുന്നത്, സ്ഥിതി `Rc`, `RefCell`, `Cell` മൂലമേ നിയന്ത്രിക്കുന്നു, ഹോട്ട് പാത്ത്‌ൽ ലോക്ക്‌ുകളോ ആറ്റോമിക് പ്രവർത്തനങ്ങളോ ഇല്ല.

ഉപരിതലത്തിൽ സാധാരണ ക്ലയന്റുകൾ പോലെ `get`, `post`, `.await` എഴുതാം; താഴെയുള്ള പ്രതലം ഇനിയും സിംഗിൾ-കോർ കോൺലക്ഷൻ പൂളും മൾട്ടിപ്ലക്സഡ് കോൺലക്ഷനുകളും പരസ്പരം ആവർത്തിക്കുന്നു; മിഡിൽവെയർ Rust 2024-ലെ `AsyncFn` മൂലമേ കോമ്പൈൻ ചെയ്യുന്നു, മുഴുവൻ ചെയ്നും കോംപൈൽ-ടൈമിൽ മോണോമോർഫൈസ് ചെയ്യുന്നു, `Box<dyn ...>` ഉണ്ടാക്കുന്നില്ല.

## പ്രധാന സവിശേഷതകൾ

- സിംഗിൾ-കോർ ലോക്ക്‌ഫ്രീ: കോൺലക്ഷൻ പൂൾ, സ്ട്രീം ടേബിൾ, ഫ്ലോ പേഴ്‌വന്റ് എന്നിവയെല്ലാം ത്രെഡ്-ഓണർഷിപ്പിനനുസരിച്ച് മോഡൽ ചെയ്യുന്നു, കോറുകൾക്കിടയിൽ പങ്കിടുന്നില്ല.
- കോൺലക്ഷൻ റീയൂസിൽ: HTTP/1.1 ഐഡിൾ കോൺലക്ഷനുകൾ സൈറ്റ്-പ്രതി റിസൈക്കിൾ ചെയ്യുന്നു; `keep-alive` റെസ്പോൺസ് പൂർണ്ണമായി ഡ്രെയിൻ ചെയ്ത ശേഷം അട്ടോമാട്ടിക്‌ലി പൂളിലേക്ക് തിരിച്ചടിക്കുന്നു; HTTP/2 കോൺലക്ഷനുകൾ സൈറ്റ്-പ്രതി സ്ഥിരം സൂക്ഷിച്ച് പരസ്പരം ആവർത്തിക്കുന്നു.
- പ്രോട്ടോകോൾ ഓട്ടോ-നെഗോഷ്യേഷൻ: TLS `AlpnPolicy` അനുസരിച്ച് `h2` കൂടാതെ `http/1.1` നൽകുന്നു; ഹാൻഡ്ഷെക്കിന് ശേഷം `alpn_protocol` പ്രകാരം മൾട്ടിപ്ലക്സിംഗ് അല്ലെങ്കിൽ മെസ്സേജ്-ബേസ്ഡ് കോൺലക്ഷൻ തിരഞ്ഞെടുക്കുന്നു; പ്ലെയിൻ‌ടെക്സ്റ്റ്‌ൽ നേരിട്ടെ HTTP/2 പ്ലെയർ-കനോളഡ്ജ് ഉപയോഗിക്കാം.
- സീറോ-കോപ്പി ഊപ്പ്‌ലോഡ്: `.body_file(file, offset, len)` പ്ലെയിൻ‌ടെക്സ്റ്റ് അല്ലെങ്കിൽ കൺസേൽ-ഓഫ്ലോഡ് ചെയ്ത കോൺലക്ഷനുകളിൽ `send_file` പാത്ത്‌ വഴി പോകുന്നു; യൂസർ-സ്പേസ് TLS-ൽ അട്ടോമാട്ടിക്‌ലി എൻക്രിപ്റ്റഡ് റീഡ്-റൈട്ടിലേക്ക് ഫാൾബാക്ക് ചെയ്യുന്നു, റെക്കോർഡ് പ്രോട്ടക്ഷൻ ഒരിക്കലും ചുരുറ്റുവിട്ട് പോകുന്നില്ല.
- സീറോ-കോപ്പി റിസീവ്: HTTP/2-ന്റെ `chunk_managed` നേരിട്ട് പൂൾഡ് ഫ്രേം ബ്ലോക്കുകൾ തിരിച്ചുതരുന്നു; HTTP/1.1 കോൺലക്ഷൻ റീഡ് വിൻഡോയിൽ നിന്ന് ഒരു കോപ്പി ഉടൻ വിൻഡോ തിരിച്ചുകൊടുക്കുന്നു.
- മോണോമോർഫൈസ്ഡ് മിഡിൽവെയർ: `AsyncFn`, `Next`, `pipe`, `Middleware` എന്നിവ ചേർന്ന് സീറോ-ബോക്സിംഗ് പൈപ്പ്‌ലൈൻ രൂപപ്പെടുത്തുന്നു; റെട്രൈ, ടൈംഔട്ട്, ഓത്ത്-ഹെഡ് എന്നിവ കോംപൈൽ-ടൈമിൽ ഇനലൈൻ ചെയ്യുന്നു.
- കർശനമായ മെസ്സേജ് പ്രോട്ടക്ഷൻ: `Content-Length` സംഘട്ടനങ്ങൾ, `Transfer-Encoding` ഉം `Content-Length` ഉം ഒരുമിച്ച് ഉള്ള സാഹചര്യം, obs-fold തുടങ്ങിയ റിക്യെസ്റ്റ് സ്‌മഗ്ലിംഗ് അപകടങ്ങൾ എല്ലാം റിജെക്റ്റ് ചെയ്യുന്നു.
- ഓപ്ഷണൽ JSON: `json` ഫീച്ചർ എൻബിൾ ചെയ്യുമ്പോൾ മാത്രം `sonic-rs` ഉൾപ്പെടുത്തുന്നു; ഡിഫോൾട്ട് ബിൽഡിൽ JSON ഡിപെൻഡൻസിയൊന്നുമില്ല.

## ക്വിക്ക് സ്റ്റാർട്ട്

താഴെ പറയുന്ന ഉദാഹരണം `examples/req_basic.rs`-നെ അനുസരിക്കുന്നു; ഡെറ്റർമിനിസ്റ്റിക് സിമുലേറ്റഡ് ബാക്കെൻഡിൽ കീപ്പാലൈവ് സർവർ സ്റ്റാർട്ട് ചെയ്ത്, റെട്രൈ മിഡിൽവെയർ, ഓത്ത്-ഹെഡ് മിഡിൽവെയർ, ത്രെഡ്-ലോക്കൽ `get`/`post`, `into_buf` എന്നിവ ക്രമേണ ഡെമോ ചെയ്യുന്നു.

```rust
//! ഡെറ്റർമിനിസ്റ്റിക് സിമുലേറ്റഡ് ബാക്കെൻഡിൽ റൺ ചെയ്യുന്ന HTTP/1.1 ഡെമോ.
//!
//! പ്രോഗ്രാം ആദ്യം പ്രോസസ്-വൈസ് കീപ്പാലൈവ് സർവർ സ്റ്റാർട്ട് ചെയ്യുന്നു, ആദ്യത്തെ റെസ്പോൺസ് തലേക്കോളെ കുറച്ച് ട്രങ്കേറ്റ് ചെയ്യുന്നു അങ്ങനെ റെട്രൈ മിഡിൽവെയറിന് ജോലി ലഭിക്കുന്നു,
//! അതിന് ശേഷം ടൈപ്പ്ഡ് ക്ലയന്റും ത്രെഡ്-ലോക്കൽ കൺവീനിയൻസ് ഫംക്ഷനുകളും വഴി റിക്യെസ്റ്റുകൾ അയക്കുന്നു.
//! മുഴുവൻ പ്രക്രിയയിൽ യഥാർത്ഥ സോക്കറ്റുകളോ അതിരേറ്റില്ല, അതിനാൽ ഏത് പ്ലാറ്റ്ഫോമിലും ഉടൻ റൺ ചെയ്യാം.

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

/// ഡെമോ സർവർ ഒരു തവണയിൽ റീഡ് ചെയ്യുന്ന പരമാവധി ബൈറ്റുകൾ.
const READ_CHUNK: usize = 4096;

/// കോൺലക്ഷൻ സാധാരണയിലായാൽ സർവർ തിരിക്കുന്ന റെസ്പോൺസ് ബോഡി.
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

    // ആദ്യത്തെ റിക്യെസ്റ്റ് ട്രങ്കേറ്റഡ് റെസ്പോൺസുമായി ടാക്കിംഗ് ചെയ്യുന്നു; റെട്രൈ മിഡിൽവെയർ പുതിയ കോൺലക്ഷൻ തുറന്നു ശേഷം വിജയിക്കുന്നു.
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

    // ഹെഡർ മിഡിൽവെയർ സാധാരണ റിക്യെസ്റ്റിൽ ഒരു ഫീൽഡ് ഇൻജെക്റ്റ് ചെയ്യുന്നു.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // കൺവീനിയൻസ് പാത്ത് ത്രെഡ്-ലോക്കൽ ഡിഫോൾട്ട് ക്ലയന്റ് ഉപയോഗിക്കുന്നു.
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

    // മിഡിൽവെയർ കൺസ്ട്രക്ടർ സാധാരണ വാല്യൂ മാത്രം; ഈ ലൈൻ ക്ലയന്റ് ഹോൾഡ് ചെയ്തുകൊണ്ടില്ലെങ്കിലും ഹെഡർ ഹെൽപ്പർ വാല്യൂ കോൺസ്ട്രക്റ്റ് ചെയ്യാൻ കഴിയും എന്ന് ഡെമോ ചെയ്യുന്നു.
    let _mid = header_mid("x-example", "value");
  });
}

/// കൂടുതൽ ബൈറ്റുകൾ `buf`-ലേക്ക് റീഡ് ചെയ്യുന്നു, ഇൻപുട്ട് അവസാനിക്കുമ്പോൾ `false` തിരിക്കുന്നു.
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

/// ഒരു റിക്യെസ്റ്റ് ഹെഡർ റീഡ് ചെയ്ത് അതിന്റെ നീളം തിരിക്കുന്നു.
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

/// കീപ്പാലൈവ് റിക്യെസ്റ്റുകൾ സർവ് ചെയ്യുന്നു; ആദ്യത്തെ റെസ്പോൺസ് തലേക്കോളെ ട്രങ്കേറ്റ് ചെയ്യുന്നു.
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

## ഫീച്ചർ സ്വിച്ചുകൾ

ഡിഫോൾട്ട്‌ൽ ഏതെങ്കിലും ഓപ്ഷണൽ ഡിപെൻഡൻസിയും എൻബിൾ ചെയ്തിട്ടില്ല.

- `json`: `sonic-rs` കോഡിംഗ്/ഡീകോഡിംഗ് എൻബിൾ ചെയ്യുന്നു; `.json_body()`, `Response::json()`, `DefaultResponse::json()` എന്നിവ ചേർക്കുന്നു.
- `tls`: `hio_tls` ഉം `rustls` ഉം എൻബിൾ ചെയ്യുന്നു; HTTPS, ALPN നെഗോഷ്യേഷൻ, `ClientBuilder::with_tls_cfg` എന്നിവ ചേർക്കുന്നു.
- `ktls`: `tls`-ന് മുകളിൽ TLS റെക്കോർഡ് ലേയ്‌നെ ലിനക്സ് കൺസേലിനോട് ഓഫ്ലോഡ് ചെയ്യുന്നു; ഹാൻഡ്ഷെക്കിന് ശേഷം കോൺലക്ഷൻ യൂസർ-സ്പേസ് TLS സ്ഥിതി ഇല്ല; കൺസേൽ `tls` മോഡ്യൂൾ ലോഡ് ചെയ്തിട്ടില്ലെങ്കിൽ അട്ടോമാട്ടിക്‌ലി യൂസർ-സ്പേസിലേക്ക് ഫാൾബാക്ക്.

`Cargo.toml`-ലെ ഡിപെൻഡൻസികളിൽ ആവശ്യം അനുസരിച്ച് തുറക്കുന്നു; ഉദാഹരണത്തിന് JSON ഉം TLS ഉം ഒരേസമയം എൻബിൾ ചെയ്യുന്നത്: `features = ["json", "tls"]`.

## ക്ലയന്റ്

`ClientBuilder::new(driver)` ഒരു ഡ്രൈവർ സ്വീകരിക്കുന്നു; ബിൽഡ് ചെയ്ത ശേഷം ക്ലോൺ ചെയ്യാവുന്ന `Client` ലഭിക്കുന്നു. ക്ലോൺ ഒരു തവണ റിഫറൻസ് കൗണ്ട് വർദ്ധിപ്പിക്കുന്നു; എല്ലാ ഹാൻഡിലുകളും കോൺലക്ഷൻ പൂൾ, പാഴർ, TLS കോൺഫിഗ് തുല്യമായി പങ്കിടുന്നു.

സാധാരണ കോൺഫിഗ്:

- `with_timeout(Duration)`: മുഴുവൻ റിക്യെസ്റ്റിന്റെ ഡിഫോൾട്ട് ഡഡ്ലൈൻ; `.timeout()` റിക്യെസ്റ്റ്-പ്രതി ഓവർ‌റൈഡ് ചെയ്യാം.
- `with_pool_cfg(PoolCfg)`: സൈറ്റ്-പ്രതിയും ഗ്ലോബലുമായ ഐഡിൾ കോൺലക്ഷൻ മേൽക്കൂഹങ്ങളും ഐഡിൾ ലൈഫ് ടൈമും.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` അല്ലെങ്കിൽ `H2PriorKnowledge`.
- `with_default_header(name, value)`: റിക്യെസ്റ്റിൽ ഈ ഫീൽഡ് ഇല്ലെങ്കിൽ ഇൻജെക്റ്റ് ചെയ്യുന്നു.
- `with_max_redirect(u32)`: ഡിഫോൾട്ട് 5; 0 ആക്കിയാൽ റിഡൈറക്റ്റ് ഫോളോ ചെയ്യുന്നില്ല.
- `with_resolver(Resolver)`: ഡിഫോൾട്ട് DNS റിസോൾവർ മാറ്റുന്നു.
- `with_clock(Rc<dyn Clock>)`: ഐഡിൾ ടൈംസ്റ്റാമ്പിന് ഉപയോഗിക്കുന്ന ക്ലോക്ക് മാറ്റുന്നു; ഡിറ്റർമിനിസ്റ്റിക് ടെസ്റ്റുകളിൽ സിമുലേറ്റഡ് ഡ്രൈവർ പാസ്സാക്കുന്നു.
- `with_tls_cfg(ClientConfig)`: കോളർ ഘടന ചെയ്ത rustls കോൺഫിഗ് ഉപയോഗിക്കുന്നു; ബിൽഡ് സമയത്ത് ഇനിയും `alpn_protocols` ഓവർ‌റൈഡ് ചെയ്യും, അതേ സമയം ഫ്ലോ കീ എക്സ്ട്രാക്ഷൻ എൻബിൾ ചെയ്യും.
- `with_root_cert(der)`: ഡിഫോൾട്ട് കോൺഫിഗിലേക്ക് ഒരു DER ട്രസ്റ്റ് ഏങ്കർ ചേർക്കുന്നു.

ഡിഫോൾട്ട് TLS കോൺഫിഗിലെ റൂട്ട് സർട്ടിഫിക്കേറ്റ് സെറ്റ് ശൂന്യമാണ്; HTTPS-ന് ട്രസ്റ്റ് ഏങ്കർ അല്ലെങ്കിൽ പൂർണ്ണ കോൺഫിഗ് എക്സ്പ്ലിസിറ്റ്‌ലി നൽകണം, അല്ലെങ്കിൽ സർവർ സർട്ടിഫിക്കേറ്റ് വെരിഫൈ ചെയ്യാൻ കഴിയാത്തതിനാൽ ഹാൻഡ്ഷെക്ക് ഫെയിൽ ചെയ്യും.

```rust
// system_root_li() പ്ലാറ്റ്ഫോം സർട്ടിഫിക്കേറ്റ് സ്റ്റോറേജിൽ നിന്ന് വായിച്ച് CertificateDer ലിസ്റ്റ് തിരിക്കുന്നു.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) മാത്രം വിളച്ച് ഏകകൽ ട്രസ്റ്റ് ഏങ്കർ ചേർക്കാവും.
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

`Client` നൽകുന്നത് `get`, `post`, `put`, `delete`, `head`, `request(method, url)` എന്നിവയാണ്. `RequestBuilder`-ന്റെ മെത്ത്ഡുകളെല്ലാം ചെയിൻഡ് ആണ്:

- `header(name, value)`: ഫീൽഡ് ചേർക്കുന്നു; പേരുകൾ ഒരേസമയം ലോ-കേസിലേക്ക് മാറ്റുന്നു.
- `body_buf(impl IoBuf)`: വെസിബിൾ പ്രെഫിക്സ് മെമറി ബോഡി ആയി കോപ്പി ചെയ്യുന്നു.
- `body_local(LocalBuf)`: മെമറി ബോഡി നേരിട്ട് ട്രാൻസ്ഫർ ചെയ്യുന്നു, കോപ്പി ചെയ്യുന്നില്ല.
- `body_file(file, offset, len)`: ഫയൽ റേഞ്ച് ആയി റിക്യെസ്റ്റ് ബോഡി ഉപയോഗിക്കുന്നു.
- `timeout(Duration)`: ഈ റിക്യെസ്റ്റിന്റെ ഡഡ്ലൈൻ ഓവർ‌റൈഡ് ചെയ്യുന്നു.
- `json_body(&T)`: JSON ബോഡിയായി സീരിയലൈസ് ചെയ്ത് കണ്ടന്റ് ടൈപ്പ് സെറ്റ് ചെയ്യുന്നു.
- `send()`: ഡിഫോൾട്ട് പൈപ്പ്‌ലൈൻ വഴി അയക്കുന്നു.
- `send_with(mid)`: `Client::execute`-ന് പുറത്ത് മറ്റൊരു മിഡിൽവെയർ ലേയ് ചേർക്കുന്നു.
- `into_request()`: URL മാത്രം പാഴ്സ് ചെയ്ത് `Request` തിരിക്കുന്നു; കസ്റ്റം സർവിസ് കോമ്പിനേഷനുകൾക്ക് ഫാസിലിറ്റേറ്റ് ചെയ്യുന്നു.

`Response` എക്സ്പോസ് ചെയ്യുന്നത്:

- `status()`: `StatusCode`; `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()`, `is_informational()` എന്നിവയോടുകൂടിയത്.
- `header(name)`: പേർ അനുസരിച്ച് ആദ്യത്തെ ഫീൽഡ് കണ്ടെത്തുന്നു; കേസ്-ഇൻസെൻസിറ്റീവ്.
- `header_li()`: ലൈൻ-ഓർഡറിൽ എല്ലാ ഫീൽഡ് വിവുകളും തിരിക്കുന്നു.
- `chunk_managed()`: അടുത്ത `LocalBuf` ചങ്ക് തിരിക്കുന്നു; അവസാനത്തിൽ `None` തിരിക്കുന്നു.
- `into_buf()`: ബാക്കി റെസ്പോൺസ് ബോഡി ഒരു `LocalBuf`-ലേക്ക് അഗ്രിഗേറ്റ് ചെയ്യുന്നു.
- `json::<T>()`: ബാക്കി റെസ്പോൺസ് ബോഡി JSON ആയി ഡീകോഡ് ചെയ്യുന്നു.

റിക്യെസ്റ്റ് ബോഡിയും സ്റ്റാറ്റസ് കോഡും തുടച്ചാൽ `Body`, `Method`, `StatusCode`, `HeaderPair` എന്നിവയാണ്; `Method::custom` RFC 9110-ലെ ടോക്കൺ സിന്റാക്സ് അനുസരിച്ച് കസ്റ്റം മെത്തഡുകൾ വാലിഡേറ്റ് ചെയ്യുന്നു.

## മിഡിൽവെയർ

മിഡിൽവെയർ `AsyncFn`-നെ അടിസ്ഥാനമാക്കിയതാണ്: സർവിസ് ഏതെങ്കിലും `AsyncFn(Request) -> Result<Response>`; മിഡിൽവെയർ `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ഇവ രണ്ടും കോമ്പൈൻ ചെയ്യുന്നു, `Middleware` കോമ്പൈൻഡ് റിസൾട്ട് ഇനിയും വ്യാപിക്കുന്നു; മുഴുവൻ ചെയ്നിലും ഡൈനാമിക് ഡിസ്പാച്ച് ഇല്ല.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

കോൺഫിഗ് സേവ് ചെയ്യാൻ ആവശ്യമുള്ള മിഡിൽവെയറുകൾ `Mid` മൂലമാണ് ഉൾപ്പെടുത്തുന്നത്: അതിന്റെ `run` മെത്ത്ഡ് ഇൻറേണൽ സർവിസിനെ ജെനെറിക് പാറമേറ്ററായി സ്വീകരിക്കുന്നു, അതിനാൽ ഹെൽപ്പർ ഫംക്ഷനുകൾക്ക് സ്പെസിഫിക് സർവിസ് ടൈപ്പ് നാമകരണം ചെയ്യാനല്ല, ഇനിയും പൂർണ്ണമായി മോണോമോർഫൈസ് ചെയ്തിരിക്കുന്നു.

- `retry_mid(RetryCfg)`: ഐഡിഡെംപണ്ടന്റ് മെത്തഡുകൾക്ക് മാത്രം റെട്രൈ; ഡിഫോൾട്ട് രണ്ട് തവണ റെട്രൈ. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff`, `with_retry_if` എന്നിവ പിന്തുണയ്ക്കുന്നു; ബിൽറ്റ്-ഇൻ പ്ലൈറ്റ് `UnexpectedEof`, കോൺലക്ഷൻ റീസെറ്റ്, ബ്രോക്ക്ൻ പൈപ്പ്, ടൈംഔട്ട് എന്നിവ കാവ്മ ചെയ്യുന്നു. റെസ്പോൺസ് ബോഡി റീപ്ലേ ചെയ്യാൻ കഴിയില്ലെങ്കിൽ (തുറന്ന ഫയലുകൾ പോലെ) റെട്രൈ ചെയ്യുന്നില്ല.
- `timeout_mid(Duration)`: ഏകപ്രയത്നത്തിന്റെ ഡഡ്ലൈൻ; ടൈംഔട്ട് ആണെങ്കിൽ `ReqError::Timeout` തിരിക്കുന്നു.
- `header_mid(name, value)`: ഫീൽഡ് ഇല്ലെങ്കിൽ ഇൻജെക്റ്റ് ചെയ്യുന്നു.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ഇൻജെക്റ്റ് ചെയ്യുന്നു.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` റേവ് `AsyncFn` മിഡിൽവെയർ ഐംപോസ് ചെയ്യുന്നു; `Middleware::with_mid` `Mid` കൺസ്ട്രക്ടർ ഐംപോസ് ചെയ്യുന്നു; രണ്ടും വ്യാപകമായി ചെയിൻഡ് കോമ്പൈൻ ചെയ്യാം.

## ത്രെഡ്-ലോക്കൽ ഡിഫോൾട്ട് ക്ലയന്റ്

`install_default_client(client)` ഒരു സ്പെസിഫിക് ക്ലയന്റ് കറൻ്റ് ത്രെഡിൽ ഇൻസ്റ്റാൾ ചെയ്യുന്നു; `clear_default_client()` റിമൂവ് ചെയ്യുന്നു. അതിന് ശേഷം ഫ്രീ ഫംക്ഷനുകൾ നേരിട്ട് വിളിക്കാം, ക്ലയന്റ് എക്സ്പ്ലിസിറ്റ്‌ലി ഹോൾഡ് ചെയ്യാൻ ആവശ്യമില്ല:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ഫ്രീ ഫംക്ഷനുകൾ `get`, `post`, `put`, `delete`, `head`, `request(method, url)` എന്നിവ; `DefaultRequestBuilder` തിരിച്ചുതരുന്നു, സെൻഡ് ചെയ്ത ശേഷം `DefaultResponse` ലഭിക്കുന്നു. ഡിഫോൾട്ട് സ്ലോട്ട് `thread_local! { LazyCell<RefCell<Option<...>>> }` കൊണ്ട് സൂക്ഷിക്കുന്നു; ഉപയോഗിക്കാത്തപ്പോൾ അലോകേറ്റ് ചെയ്തില്ല.

ഈ കൺവീനിയൻസ് പാത്ത് സ്പെസിഫിക് ഡ്രൈവർ ടൈപ്പ് എരാസ് ചെയ്യാൻ ആവശ്യമാണ്, അതിനാൽ ഓരോ കോളിലും ഒരു ലോക്കൽ ഫ്യൂച്ചർ ബോക്സ് ചെയ്യുന്നു; ടൈപ്പ്ഡ് `Client` മുഴുവൻ മിഡിൽവെയർ പൈപ്പ്‌ലൈൻ സീറോ-ബോക്സിംഗ് നിലനിർത്തുന്നു. ക്ലയന്റ് ഇൻസ്റ്റാൾ ചെയ്തില്ലെങ്കിൽ സെൻഡ് `ReqError::NoDefaultClient` തിരിക്കുന്നു.

## കോൺലക്ഷൻ റീയൂസും പ്രോട്ടോകോൾ നെഗോഷ്യേഷനും

HTTP/1.1 കോൺലക്ഷനുകൾ സൈറ്റ്-പ്രതി `ConnPool`-ലേക്ക് സ്ഥാപിക്കുന്നു. റെസ്പോൺസ് ബോഡി പൂർണ്ണമായി ഡ്രെയിൻ ചെയ്തു `keep-alive` വാലിഡ് ആണെങ്കിൽ, ലീസ് `mark_reusable` ഉപയോഗിച്ച് പൂളിലേക്ക് തിരിച്ചടിക്കുന്നു; അഗ്രസിലേക്ക് ഡിസ്കാർഡ് ചെയ്യുക, പ്രോട്ടോകോൾ ഏറർ അല്ലെങ്കിൽ ടൈംഔട്ട് ആയ കോൺലക്ഷനുകൾ നേരിട്ട് ക്ലോസ് ചെയ്യുന്നു. എക്സിക്യൂട്ടർ-ലേക്കുള്ള 1 Hz റിസൈക്കിൾ ഹൂക്കിന് എക്സ്പൈർഡ് ഐഡിൾ കോൺലക്ഷനുകൾ ക്ലീൻ ചെയ്യുന്നു; `Client::idle_conn_cnt()`, `idle_site_cnt()` വഴി പൂൾ സ്ഥിതി നിരീക്ഷിക്കാം.

HTTP/2 കോൺലക്ഷനുകൾ സൈറ്റ്-പ്രതി സിംഗിൾ-കോർ മേപ്പിംഗിൽ സൂക്ഷിക്കുന്നു; ഒരേ കോൺലക്ഷനിലെ മൾട്ടിപ്പിൾ റിക്യെസ്റ്റുകൾ ഓരോന്നും സ്വതന്ത്ര `H2Stream` ഹോൾഡ് ചെയ്യുന്നു. കോൺലക്ഷൻ `GOAWAY` ലഭിച്ചാൽ, ട്രാൻസ്‌ഫർ ഫെയിലെഡ് ആയാൽ അല്ലെങ്കിൽ ക്ലോസ് ചെയ്താൽ, അടുത്ത ലുക്ക്‌അപ്പ് അത് റിമൂവ് ചെയ്ത് ആവശ്യം അനുസരിച്ച് പുതിയത് നൽകുന്നു; മേപ്പിംഗിന് സൈറ്റ്-ലിമിറ്റ് ഉണ്ട്, അതിലേക്ക് കടക്കുമ്പോൾ അയ്ക്കപ്പാക്കിൾ കോൺലക്ഷനുകൾ ആദ്യം ഇലിമിനേറ്റ് ചെയ്യുന്നു.

പ്രോട്ടോകോൾ തിരഞ്ഞെടുക്കുമ്പോൾ:

- പ്ലെയിൻ‌ടെക്സ്റ്റ് + `H2PriorKnowledge`: നേരിട്ട് `TcpStream` സ്പ്ലിറ്റ് ചെയ്ത് HTTP/2 പ്ലെയർ-കനോളഡ്ജ് അയക്കുന്നു.
- പ്ലെയിൻ‌ടെക്സ്റ്റ് + മറ്റ് പോളിസി: HTTP/1.1 ഉപയോഗിക്കുന്നു.
- TLS: ഹാൻഡ്ഷെക്കിന് ശേഷം ALPN റീഡ് ചെയ്യുന്നു; `h2` നെഗോഷ്യേറ്റ് ചെയ്താൽ TLS സ്ട്രീം സ്പ്ലിറ്റ് ചെയ്ത് HTTP/2-ലേക്ക് പ്രവേശിക്കുന്നു, അല്ലെങ്കിൽ HTTP/1.1 ഉപയോഗിക്കുന്നു.

URL ഹോസ്റ്റ് IPv4 അല്ലെങ്കിൽ IPv6 ലിറ്ററൽ ആണെങ്കിൽ നേരിട്ട് കണക്ട് ചെയ്യുന്നു, DNS ക്വെറീ നടത്തുന്നില്ല; മറ്റ് ഹോസ്റ്റുകൾ RFC 8305-ലെ ഹാപ്പി ഏബാൾസ് v2 പ്രകാരം ചെറിയപ്പോൾ: AAAA ഉം A ഉം പാരൽ റീഡ് ചെയ്യുന്നു, ഫാമിലി-ഇൻടർലീവ്ഡ് ഓർഡറിൽ തരംതിരിച്ച്, ഓരോ 250 മില്ലിസെക്കൻഡിൽ അടുത്ത കണക്ഷൻ ആരംഭിക്കുന്നു, ആദ്യ വിജയിപ്പിക്കുന്നവൻ ബാക്കിയെല്ലാം കാൻസൽ ചെയ്യുന്നു. ഏതെങ്കിലും ഫാമിലിയുടെ ക്വെറീ ഫെയിൽ ചെയ്തോ ശൂന്യമാണോ എന്നാൽ മറുപടി ഫാമിലിയെ തടയുന്നില്ല.

റിഡൈറക്റ്റ് ഡിഫോൾട്ട് പരമാവധി 5 ഹോപ്പ്; 301, 302, 303, 307, 308 പിന്തുണയ്ക്കുന്നു. 303 ഉം 301/302-ന്റെ നോൺ-ഐഡിഡെംപണ്ടന്റ് റിക്യെസ്റ്റുകളും `GET`-ലേക്ക് കൺവേർട്ട് ചെയ്ത് റിക്യെസ്റ്റ് ബോഡി ഡിസ്കാർഡ് ചെയ്യുന്നു, അതോടൊപ്പം ആ ബോഡി വിവരിക്കുന്ന ഫീൽഡുകളും റിമൂവ് ചെയ്യുന്നു; 307/308 മെത്തഡും റീപ്ലേ ചെയ്യാവുന്ന ബോഡിയും നിലനിർത്തുന്നു, റീപ്ലേ ചെയ്യാൻ കഴിയാത്തപ്പോൾ റെസ്പോൺസ് ആകൃതിയിൽ തിരിക്കുന്നു. റിലേറ്റീവ് `Location` RFC 3986 പ്രകാരം മേർജ് ചെയ്യുന്നു; `#fragment` പോലുള്ള ഫ്രാഗ്മെന്റ്-ഓൺലി റഫറൻസുകൾ കറൻ്റ് പാത്ത്, ക്വെറീ സ്ട്രിംഗ് നിലനിർത്തുന്നു; ക്രോസ്-ഓറിജിൻ ഹോപ്പുകൾ `authorization`, `cookie`, `proxy-authorization`, പഴയ `host` ഫീൽഡുകൾ റിമൂവ് ചെയ്യുന്നു. ഹോപ്പ് നൽകിയ ശേഷം `ReqError::TooManyRedirect` തിരിക്കുന്നു; `with_max_redirect` 0 ആക്കിയാൽ ഫോളോ ചെയ്തില്ല, നേരിട്ട് `3xx` റെസ്പോൺസ് തിരിക്കുന്നു.

## മോഡ്യൂൾ ഘടന

- `src/client.rs`: ക്ലയന്റ്, ബിൽഡർ, റിക്യെസ്റ്റ്, റെസ്പോൺസ്, ഡിഫോൾട്ട് ക്ലയന്റ്, പ്രോട്ടോകോൾ ഡിസ്പാച്ച്.
- `src/mid.rs`: `AsyncFn` മിഡിൽവെയർ, `Next`, `pipe`, `Middleware` ഉം റെട്രൈ, ടൈംഔട്ട്, ഹെഡർ ഇൻജെക്ഷൻ.
- `src/auth.rs`: URL പാഴ്സ്റ്റിംഗ് ഉം 24-ബൈറ്റ് ഇംഗ്ലേവ്ഡ് ഓത്ത്‌റിറ്റി.
- `src/pool.rs`: സൈറ്റ്-പ്രതിയും ടോട്ടൽ കൗണ്ടറുമായ ഐഡിൾ കോൺലക്ഷൻ പൂളും റിസൈക്കിൾ ഹൂക്കും.
- `src/h1.rs`: HTTP/1.1 മെസ്സേജ് സ്‌ക്കാനിംഗ്, ഹെഡർ പാഴ്സ്റ്റിംഗ്, ചങ്ക്ഡ് ഡീകോഡിംഗ്, റിക്യെസ്റ്റ് എൻകോഡിംഗ്.
- `src/hpack.rs`: RFC 7541 സ്റ്റാറ്റിക് ടേബിൾ, കാനോണിക്കൽ ഹഫ്ഫ്മാൻ കോഡിംഗ്/ഡീകോഡിംഗ്, 4 KB ഡൈനാമിക് ടേബിൾ.
- `src/h2.rs`: RFC 9113 ഫ്രേം കോഡിംഗ്/ഡീകോഡിംഗ്, ദ്വിദിശ ഫ്ലോ കൺട്രോൾ, സ്ട്രീം സ്റ്റേറ്റ് മഷീൻ, കണക്ഷൻ എൻട്രിപോയിണ്ട്.
- `src/error.rs`: യൂണിഫൈഡ് `ReqError`, ഡിപെൻഡൻസി ഏററുകൾ ട്രാൻസ്പറൻറ് ഫോർവേർഡ് ചെയ്യുന്നു.
- `tests/client.rs`: HTTP/1.1, HTTP/2, ഫയൽ ഊപ്പ്‌ലോഡ്, റിഡൈറക്റ്റ്, JSON, മിഡിൽവെയർ, ഡിഫോൾട്ട് ക്ലയന്റ്, TLS എൻഡ്-ടു-എൻഡ് കേസുകൾ.
- `tests/h2.rs`: HPACK കോഡിംഗ്/ഡീകോഡിംഗ്, ഫ്രേം സ്റ്റേറ്റ് മഷീൻ, ഫ്ലോ കൺട്രോൾ, കാൻസലേഷൻ, വേക്കപ്പ് റിഗ്രഷൻ കേസുകൾ.
- `tests/miri_mem.rs`: കാൻസലേഷൻ, ഹാഫ്-പാക്കറ്റ് റെട്രൈ, ശതസംഖ്യ സ്ട്രീം കാൻസലേഷൻ, റിസൈക്കിൾ ടു-സീറോ, ഏകവംശം കണക്ഷൻ ഡെൻസിറ്റി ഓഡിറ്റ്.

## ടെസ്റ്റ്

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ലെ സിമുലേഷൻ ഭാഗം Miri-ലെ ട്രീ ബോറോസും ഷ്ട്രിക്ട് പ്രോവൻൻസ് ചെക്കിംഗും താഴെ റൺ ചെയ്യുന്നു; യഥാർത്ഥ ലൂപ്ബാക്ക് ഭാഗം ലിനക്സ്, macOS-ൽ ഏകവംശം കീപ്പാലൈവ് കണക്ഷനുകൾ സ്ഥാപിച്ച് `ktls_cnt`, `user_tls_size`, `rss_delta_kb`, `kb_per_conn` പ്രിൻ്റ് ചെയ്യുകയും ഡെസ്ക്രിപ്റ്റർ കൗണ്ട് ആദ്യ സ്ഥാനത്തേക്ക് തിരിച്ചു പോകുന്നു എന്ന് വെരിഫൈ ചെയ്യുകയും ചെയ്യുന്നു. ലിനക്സിൽ `ktls` എൻബിളും കൺസേൽ `tls` മോഡ്യൂൾ ലോഡ് ചെയ്തിട്ടുളളുമ്പോൾ `ktls_cnt` 1000, `user_tls_size` 0 ആയിരിക്കണം; അല്ലെങ്കിൽ യൂസർ-സ്പേസ് TLS-ലേക്ക് ഫാൾബാക്ക്, കോൺലക്ഷൻ-പ്രതി 2 KB-ൽ താഴെയുള്ള മെമറി ഉപയോഗം.
