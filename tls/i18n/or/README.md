[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ର TLS ସ୍ତର। ଏହା [rustls](https://docs.rs/rustls) ର ବଫର୍‌ବିହୀନ ଷ୍ଟେଟ୍ ମେସିନକୁ ସିଧାସଳଖ ଚଳାଏ, ଯେକୌଣସି `AsyncReadRent + AsyncWriteRent` ଷ୍ଟ୍ରିମ୍ ଉପରେ କାର୍ଯ୍ୟ କରେ ଏବଂ ପ୍ରତ୍ୟେକ ସଂଯୋଗ ପାଇଁ 16 KB ପ୍ରେରଣ-ଗ୍ରହଣ ବଫର୍ ସ୍ଥାୟୀ ଭାବେ ରଖେ ନାହିଁ।

ସାଇଫରଟେକ୍ସ୍ଟକୁ ବଫର ପୁଲର ଗୋଟିଏ ବ୍ଲକରେ ପଢ଼ିବା ପରେ ଏହାକୁ ସେହି ସ୍ଥାନରେ rustlsକୁ ପ୍ରକ୍ରିୟାକରଣ ପାଇଁ ଦିଆଯାଏ; ଡିକ୍ରିପ୍ଟ ହୋଇଥିବା ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ ସିଧାସଳଖ କଲରର ବଫରରେ ଲେଖାଯାଏ। ବ୍ଲକ ସମ୍ପୂର୍ଣ୍ଣ ବ୍ୟବହୃତ ହେଲାମାତ୍ରେ ତାହାକୁ ତୁରନ୍ତ ପୁଲକୁ ଫେରାଇ ଦିଆଯାଏ। ନିଷ୍କ୍ରିୟ କିପ୍-ଆଲାଇଭ୍ ସଂଯୋଗଗୁଡ଼ିକ କୌଣସି ବଫର ବ୍ଲକ ଅଧିକାରରେ ରଖନ୍ତି ନାହିଁ ଏବଂ ୟୁଜର୍‌ସ୍ପେସ୍ ଷ୍ଟେଟ୍ ମେସିନ ପ୍ରାୟ 1.2 KB ଅଟେ।

Linux ରେ `ktls` ବିଶେଷତା ସକ୍ରିୟ କଲେ, ହ୍ୟାଣ୍ଡସେକ୍ ସମାପ୍ତ ହେବାମାତ୍ରେ ପ୍ରେରଣ ଓ ଗ୍ରହଣ କିଗୁଡ଼ିକୁ କର୍ଣ୍ଣେଲକୁ ହସ୍ତାନ୍ତର କରାଯାଏ: ରେକର୍ଡ ସୁରକ୍ଷା ସକେଟ୍ ଭିତରକୁ ସ୍ଥାନାନ୍ତରିତ ହୁଏ, ୟୁଜର୍‌ସ୍ପେସ୍ TLS ମେମୋରି 0 କୁ ଖସିଆସେ, ଏବଂ `send_file` ପରି ଜିରୋ-କପି ପ୍ରେରକମାନେ ସିଧାସଳଖ ଏନକ୍ରିପ୍ଟ ହୋଇଥିବା ସଂଯୋଗ ଉପରେ କାର୍ଯ୍ୟ କରିପାରନ୍ତି।

## ମୁଖ୍ୟ ବିଶେଷତା

- ବଫର୍‌ବିହୀନ ଷ୍ଟେଟ୍ ମେସିନ: ସଂଯୋଗ କେବଳ rustls ର ଅବସ୍ଥା ଓ କି ଟେବୁଲ୍ ରଖେ, ଆକାର ବଢ଼ାଇହେବ ରେକର୍ଡ ଡବଲ୍ ବଫରିଂ ରହେ ନାହିଁ।
- ନିଷ୍କ୍ରିୟ ଅବସ୍ଥାରେ ଶୂନ ବ୍ୟବହାର: ସାଇଫରଟେକ୍ସ୍ଟ ୱିଣ୍ଡୋ (`rx_buf`) ଓ ଅସ୍ଥାୟୀ ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ (`PlainBuf`) ଦୁଇଟି ସ୍ୱତନ୍ତ୍ର ବ୍ଲକ, ଯାହାକୁ ଆବଶ୍ୟକତା ଅନୁସାରେ ଆବଣ୍ଟନ କରାଯାଏ; ପ୍ରତ୍ୟେକ ଖାଲି ହୋଇଗଲେ କିମ୍ବା ନିଷ୍କ୍ରିୟ ଥିଲେ ତୁରନ୍ତ `BufPool`କୁ ଫେରିଯାଏ, `live_block_cnt` 0 କୁ ଫେରିଆସେ; ସାଇଫରଟେକ୍ସ୍ଟ ୱିଣ୍ଡୋ 4 KB ରୁ ଆରମ୍ଭ ହୋଇ ଆବଶ୍ୟକତା ଅନୁସାରେ ବଢ଼େ।
- ରେକର୍ଡ-ସ୍ତରୀୟ ଷ୍ଟ୍ରିମିଂ ପଠନ-ଲେଖନ: ଗୋଟିଏ ପଠନ କିମ୍ବା ଲେଖନରେ ଗୋଟିଏ ରେକର୍ଡ ପ୍ରକ୍ରିୟା କରାଯାଏ, ବଡ଼ ବଫର ସ୍ୱୟଂଚାଳିତ ଭାବେ ବିଭକ୍ତ ହୁଏ, ଛୋଟ ବଫରର ଅବଶିଷ୍ଟ ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ ପରବର୍ତ୍ତୀ ପଠନ ପର୍ୟ୍ୟନ୍ତ ଅସ୍ଥାୟୀ ଭାବେ ରଖାଯାଏ।
- ସୁନିୟନ୍ତ୍ରିତ ଅର୍ଧ-ବନ୍ଦ: ୟୁଜର୍‌ସ୍ପେସ୍ ପଥରେ `shutdown` ପ୍ରଥମେ `close_notify` ପଠାଏ ଏବଂ ତା'ପରେ ଅନ୍ତର୍ନିହିତ ଲେଖନ ଦିଗକୁ ବନ୍ଦ କରେ; ବିପରୀତ ପ୍ରାନ୍ତ ବନ୍ଦ କଲା ପରେ ପଠନ 0 ଫେରାଏ, ତଥ୍ୟ ଛିଣ୍ଡିଯାଇଥିଲେ `UnexpectedEof` ତ୍ରୁଟି ଦିଏ।
- କର୍ଣ୍ଣେଲ ଅଫଲୋଡ: `ktls` ବିଶେଷତା ଅଧୀନରେ କର୍ଣ୍ଣେଲର `tls` ମଡ୍ୟୁଲ୍ ସ୍ୱୟଂଚାଳିତ ଭାବେ ଚିହ୍ନଟ କରାଯାଏ; ହ୍ୟାଣ୍ଡସେକ୍ ସମ୍ପୂର୍ଣ୍ଣ ହେବା ପରେ ଏବଂ କୌଣସି ଅବଶିଷ୍ଟ ତଥ୍ୟ ନଥିଲେ କର୍ଣ୍ଣେଲକୁ ସ୍ଥାନାନ୍ତରିତ ହୁଏ; କର୍ଣ୍ଣେଲ ସମର୍ଥନ ନକଲେ ବିନା ବାଧାରେ ୟୁଜର୍‌ସ୍ପେସରେ ରହେ।
- ଡ୍ରାଇଭର୍ ପାସ୍‌ଥ୍ରୁ: `TlsStream`, `AsDriverSock`କୁ ଫରୱାର୍ଡ କରେ, ତେଣୁ `hio_fs::send_file` ସିଧାସଳଖ TLS ଷ୍ଟ୍ରିମ୍ ଉପରେ କାର୍ଯ୍ୟ କରିପାରିବ।
- ALPN ବୁଝାମଣା: `alpn_protocol` ହ୍ୟାଣ୍ଡସେକ୍‌ରେ ମନୋନୀତ ଆପ୍ଲିକେସନ୍ ପ୍ରୋଟୋକଲ୍ ଫେରାଏ; `h2` ଓ `http/1.1`କୁ ଗୋଟିଏ-ବାଇଟ୍ ଟ୍ୟାଗରେ ସଂରକ୍ଷଣ କରାଯାଏ, ଯାହା କର୍ଣ୍ଣେଲ ଅଫଲୋଡ ପରେ ମଧ୍ୟ ପଢ଼ିହେବ।
- ଫୁଲ୍-ଡୁପ୍ଲେକ୍ସ ବିଭାଜନ: `into_split_with` କଲର ଦେଇଥିବା କ୍ଲୋଜର ଅନୁସାରେ ସଂଯୋଗକୁ ପଠନ ଓ ଲେଖନର ଦୁଇ ଅର୍ଧରେ ବିଭକ୍ତ କରେ, ଉଭୟ ପାର୍ଶ୍ୱ ସମାନ TLS ଅବସ୍ଥା ଅଂଶୀଦାର କରନ୍ତି, ପ୍ରତ୍ୟେକ ଦିଗ ପାଇଁ ଗୋଟିଏ ଲେଖାଏଁ ସିଙ୍ଗଲ୍-କୋର ଗେଟ୍ ଥାଏ, ପଠନ ଓ ଲେଖନ ଏକାସାଙ୍ଗରେ ଅଗ୍ରଗତି କରିପାରନ୍ତି।

## କର୍ଣ୍ଣେଲ ଅଫଲୋଡ ପରର ଆଚରଣ

ରେକର୍ଡ ସୁରକ୍ଷା କର୍ଣ୍ଣେଲକୁ ହସ୍ତାନ୍ତର ହେବା ପରେ, ୟୁଜର୍‌ସ୍ପେସ ଆଉ କୌଣସି TLS ରେକର୍ଡ ବିଶ୍ଳେଷଣ କରେ ନାହିଁ, ଫଳରେ ତିନୋଟି ପାର୍ଥକ୍ୟ ସୃଷ୍ଟି ହୁଏ:

- ଯଦି ପରିବହନ `TLS_GET_RECORD_TYPE` ନିୟନ୍ତ୍ରଣ ସନ୍ଦେଶ (`recvmsg` cmsg) ସମର୍ଥନ ନକରେ, ତେବେ ହ୍ୟାଣ୍ଡସେକ୍ ପରବର୍ତ୍ତୀ ନିୟନ୍ତ୍ରଣ ରେକର୍ଡ (ଯଥା TLS 1.3 `NewSessionTicket`, `close_notify`) କର୍ଣ୍ଣେଲ ପଠନକୁ ପ୍ଲେନ୍‌ଟେକ୍ସ୍ଟ ଭାବେ ଫେରାଇବା ପରିବର୍ତ୍ତେ `EIO` ସହ ବିଫଳ କରାଏ। ଅଫଲୋଡ ହୋଇଥିବା ସର୍ଭର ପାଇଁ, ଯଦି ବିପରୀତ ପ୍ରାନ୍ତ ସାଧାରଣ `recv`/`read` ବ୍ୟବହାର କରି ପଢ଼େ, ତେବେ `send_tls13_tickets = 0` ସେଟ୍ କରିବା ଉଚିତ୍।
- କର୍ଣ୍ଣେଲ ସ୍ୱୟଂ `close_notify` ପଠାଇପାରେ ନାହିଁ, ଅଫଲୋଡ ପରର `shutdown` କେବଳ TCP ଅର୍ଧ-ବନ୍ଦ କରେ।
- KeyUpdate ଓ ସେସନ୍ ଟିକେଟ୍ କ୍ୟାଶ୍ ୟୁଜର୍‌ସ୍ପେସ୍ ଷ୍ଟେଟ୍ ମେସିନ ସହିତ ମୁକ୍ତ କରାଯାଏ, ଅଫଲୋଡ ପରେ ସେଗୁଡ଼ିକୁ ଆଉ ରକ୍ଷଣାବେକ୍ଷଣ କରାଯାଏ ନାହିଁ।

## ମଡ୍ୟୁଲ୍ ସଂରଚନା

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ଏବଂ ଷ୍ଟେଟ୍ ମେସିନ୍ ଡ୍ରାଇଭର୍।
- `src/ktls.rs`: ଟ୍ରାଫିକ୍ କିଗୁଡ଼ିକୁ `KtlsKey`କୁ ବିଶୁଦ୍ଧ Rust ରେ ରୂପାନ୍ତରିତ କରିବା, ଏବଂ Linux କର୍ଣ୍ଣେଲର `tls` ଉପର-ସ୍ତର ପ୍ରୋଟୋକଲ୍ ଚିହ୍ନଟ।
- `src/error.rs`: `TlsError` ଏବଂ `io::Error`କୁ ମ୍ୟାପିଂ।
- `examples/tls_echo.rs`: ହ୍ୟାଣ୍ଡସେକ୍, ଇକୋ ଓ ବନ୍ଦ କରିବାର ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରଦର୍ଶନ।

## ବ୍ୟବହାର

କ୍ଲାଏଣ୍ଟ `TlsConnector::connect` ବ୍ୟବହାର କରେ, ସର୍ଭର `TlsAcceptor::accept` ବ୍ୟବହାର କରେ। ଉଭୟ `TlsIo` କାର୍ଯ୍ୟକାରୀ କରୁଥିବା ଯେକୌଣସି ଷ୍ଟ୍ରିମ୍ ଗ୍ରହଣ କରନ୍ତି ଏବଂ ସମାନ `BufPool` ଅଂଶୀଦାର କରିପାରନ୍ତି।

କର୍ଣ୍ଣେଲ ଅଫଲୋଡ ସକ୍ରିୟ କରିବାକୁ, ପ୍ରଥମେ କି ଏକ୍ସଟ୍ରାକ୍ସନ୍ ସକ୍ରିୟ କରନ୍ତୁ, ତା'ପରେ Linux ବିଲ୍ଡରେ `ktls` ବିଶେଷତା ସକ୍ରିୟ କରନ୍ତୁ:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls ବିନ୍ୟାସରେ `alpn_protocols` ସେଟ୍ କରିବା ପରେ, ହ୍ୟାଣ୍ଡସେକ୍ ଶେଷ ହେବାମାତ୍ରେ ବୁଝାମଣାର ଫଳାଫଳ ପଚାରିପାରିବେ:

```rust
let proto = tls.alpn_protocol();
```

## ପଠନ ଓ ଲେଖନ ବିଭାଜନ

ହ୍ୟାଣ୍ଡସେକ୍ ସମାପ୍ତ ପରେ `TlsStream`କୁ ଦୁଇ ଅର୍ଧରେ ବିଭକ୍ତ କରି, ପଠନ ଓ ଲେଖନକୁ ପୃଥକ୍ ପୃଥକ୍ ଅଗ୍ରଗତି କରାଇପାରିବେ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` କେବଳ ଗୋଟିଏ `FnOnce(S) -> (R, W)` ଗ୍ରହଣ କରେ, ତେଣୁ TLS ସ୍ତର ନିର୍ଦ୍ଦିଷ୍ଟ ସକେଟ୍ ପ୍ରକାର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ; ପରିବହନକୁ ବିଭକ୍ତ କରିପାରିବା ଯେକୌଣସି କ୍ଲୋଜର ଚାଲିବ।

ଦୁଇ ଅର୍ଧ TLS ଅବସ୍ଥା ଓ ଦୁଇ ଦିଗର ସିଙ୍ଗଲ୍-କୋର ଗେଟ୍ ଅଂଶୀଦାର କରନ୍ତି: ସାଇଫରଟେକ୍ସ୍ଟ ପଢ଼ିବା କେବଳ ପଠନ ଗେଟ୍ ଅଧିକାରରେ ରଖେ, ରେକର୍ଡ ପଠାଇବା କେବଳ ଲେଖନ ଗେଟ୍ ଅଧିକାରରେ ରଖେ, ଗୋଟିଏ ପ୍ରାନ୍ତ ନେଟୱାର୍କ ପାଇଁ ଅପେକ୍ଷା କରୁଥିଲେ ମଧ୍ୟ ଅନ୍ୟ ପ୍ରାନ୍ତ ପଠାଇପାରେ। ପ୍ରତ୍ୟେକ ଅର୍ଧ `is_ktls_offloaded`, `user_tls_size` ଓ `alpn_protocol` ପ୍ରଦାନ କରେ। ବିଭାଜନ ପରେ ALPN ଗୋଟିଏ-ବାଇଟ୍ କ୍ୟାଶରୁ ଉତ୍ତର ଦିଏ; `h2`, `http/1.1` ବ୍ୟତୀତ ଅନ୍ୟ ପ୍ରୋଟୋକଲ୍ କେବଳ ବିଭାଜନ ପୂର୍ବରୁ `TlsStream` ରିପୋର୍ଟ କରେ।

ନିମ୍ନଲିଖିତ ସମ୍ପୂର୍ଣ୍ଣ ଚଲାଯୋଗ୍ୟ ଉଦାହରଣ `examples/tls_echo.rs` ସହ ସମ୍ପର୍କିତ:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
