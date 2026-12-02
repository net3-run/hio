[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio የTLS ሥርጭት። በቀጥታ [rustls](https://docs.rs/rustls)ን ያለ-አሠማሪ የሁሌ-ሁኔታ መጋገሪያ ይመራል፣ በማንኛውም `AsyncReadRent + AsyncWriteRent` ፍሰት ላይ ይሠራል፣ ለእያንዳንዱ ግጭት ገደለኛ 16 KB የመልቀቅ/የቃጠያ አሠማሪያን ደግሞ አይጠቀምም።

የተጠገበ ማጠጋጋታ በአንድ የአሠማሪያ-ፖክ ቁስ ውስጥ ሲገባ በቦታው ለrustls ይሰጣል፣ የተገለጸው ውጤት በቀጥታ ጠቃሚው የገቢ አሠማሪያ ውስጥ ይጻፋል፤ ቁሱ ከጠቀመ በፍጠን ለፖኩ ይመለሳል። ወረዳ የመረጃ ግጭት ምንም የአሠማሪያ ቁስ አይይዝም፣ የተጠቃሚ አቅጣ የሁሌ-ሁኔታ መጋገሪያ ግድግዳ 1.2 KB ነው።

በLinux ላይ `ktls` ባህሪ ሲከፈት፣ ግጭት ሲጨርስ የመልቀቅ/የቃጠያ ቁልፎች ለኒል ይሰጣሉ፦ የመዝገብ ጥበቃ ወደ ሶኬት ይገባል፣ የተጠቃሚ አቅጣ TLS ኤጣ ወደ 0 ይቀንሳል፣ `send_file` እና የጭላ ላቀሪዎች በቀጥታ በተጠገበገበ ግጭት ላይ ሊሠሩ ይችላሉ።

## ዋና ዋና ባህሪያት

- ያለ-አሠማሪ የሁሌ-ሁኔታ መጋገሪያ፦ ግጭቱ የrustlsን ሁኔታ እና የቁልፍ ሰንጠረዥ ብቻ ይቆጣል፣ ሊበዙ የሚችሉ የመዝገብ ድርብስ አሠማሪያ የለም።
- ወረዳ ዜሮ መክፈፈጥ፦ የማጠጋጋታ መስክ (`rx_buf`) እና የጊዜ-ጊዜ የተገለጸ (`PlainBuf`) ሁለት ንጽጽር የሚያጠብቁ በፍላጎት የሚመጡ ቁሶች ናቸው፣ እያንዳንዱ ከጠረፈ ወይም ከወረዳ ሲሆን ወዲያውኑ ወደ `BufPool` ይመለሳል፣ `live_block_cnt` ወደ 0 ይመለሳል፤ የማጠጋጋታ መስክ ከ4 KB ጀምሮ በፍላጎት ይሳጥ።
- የመዝገብ-ደረጃ የፍሰት መጣ/መጻ፦ ለእያንዳንዱ መጣ/መጻ አንድ መዝገብ ይቆጥራል፣ ትላልቅ አሠማሪያዎች በራስ-ሰር ይከፈላሉ፣ ትንንሽ አሠማሪያዎች የቀሩት የተገለጸ በቀጣዩ መጣ ወቅት ይቆጠራል።
- ንጹፍ ግማሽ-ዝግ፦ የተጠቃሚ አቅጣ መንገድ `shutdown` በቅድሚያ `close_notify` ይላል ወዲያ ሳጹን የጻሪ አቅጣ ይጭዛል፤ ሌላው ጫፍ ሲጭዝ መጣ 0 ይመልሳል፣ ካጠቆ ግን `UnexpectedEof` ይወጣል።
- ኒል ልቀት፦ በ `ktls` ባህሪ ሥር በራስ-ሰር የኒል `tls` ሞዲዩል ይፈትሻል፣ ግጭት ጨርሶ ያልተቀረ ንጽራጅ ባለቻ ሲሆን ወደ ኒል ይቀያየራል፤ ኒሉ ካልተደገፈ ደግሞ በተጠቃሚ አቅጣ ያልተቆረጠ ይቆያል።
- ቀጥተኛ አስተሳሰር፦ `TlsStream` ለ `AsDriverSock` ይተላልፋል፣ `hio_fs::send_file` በቀጥታ በTLS ፍሰት ላይ ሊጻፍ ይችላል።
- ALPN ግጭት፦ `alpn_protocol` ግጭቱ የፈጸመውን የአፕሊኬሽን ፕሮቶኮል ይመልሳል፤ `h2` እና `http/1.1` በአንድ ባይት ምልክት ይቆጠራሉ፣ ኒል ከተለቀቀ በኋላ ገብሽ ይቻላል።
- ሙሉ-ገባዝ ማጣመር፦ `into_split_with` በጠቃሚው ያቀረበው ክርስ ግጭቱን ለመጣ/መጻ ሁለት ግማሾች ይከፍላል፣ ሁለቱም በጭራት አንድ ዓይነት TLS ሁኔታ ይጋራሉ፣ ለእያንዳንዱ አቅጣ አንድ የራስ-ሰር ግርጌር፣ መጣ እና መጻ በተገላቢጦሽ ይፈጸማሉ።

## ኒል ልቀት ከተፈጸመ በኋላ ስሜታ

የመዝገብ ጥበቃ ለኒል ከተሰጠ በኋላ፣ የተጠቃሚ አቅጣ ምንም TLS መዝገብ አይቀንስም፣ ከዚህ ሶስት ልዩነቶች ይወጣሉ፦

- ፍሰቱ `TLS_GET_RECORD_TYPE` ማቆሚያ መልክት (`recvmsg` cmsg) ካልተደገፈ፣ ግጭት ከጨረሰ በኋላ የማቆሚያ መዝገቦች (እንደ TLS 1.3 `NewSessionTicket`፣ `close_notify`) የኒል መጣን በ `EIO` ይሸዋሉ፣ ይልቁም እንደ ግለጻ አይመለሱም። ኒል ከተለቀቀ በኋላ አገልጋዮች ሌላው ጫፍ በመደበኛ `recv`/`read` ሲያነብ፣ `send_tls13_tickets = 0` ይገባል።
- ኒሉ በራሱ `close_notify` ላይልል፤ ኒል ከተለቀቀ በኋላ `shutdown` ት.ሲ.ፒ ግማሽ-ዝግ ብቻ ያከናውናል።
- KeyUpdate እና የተሰጥ-ግዢ ቲኬት አሠማሪያ ከተጠቃሚ አቅጣ የሁሌ-ሁኔታ መጋገሪያ ጋር በአንድ ጊዜ ይለቀቃሉ፤ ኒል ከተለቀቀ በኋላ ሳይቆይ ይቀራሉ።

## የሞዲዩል አቀራረብ

- `src/stream.rs`፦ `TlsConnector`፣ `TlsAcceptor`፣ `TlsStream`፣ `TlsReadHalf`፣ `TlsWriteHalf`፣ `TlsIo`፣ `SecretExtract` እና የሁሌ-ሁኔታ መጋገሪያ።
- `src/ktls.rs`፦ ከመፍለጫ ቁልፎች ወደ `KtlsKey` የሩስት ሁሉ ውጤት፣ እና የሊኒክስ ኒል `tls` ላይኒቨል ፕሮቶኮል ፈተና።
- `src/error.rs`፦ `TlsError` እና ወደ `io::Error` ልዋወጣ።
- `examples/tls_echo.rs`፦ ሙሉ የግጭት፣ የመልስ እና የዝግ አሳሳይ።

## መጠቀም

ክሊንተ `TlsConnector::connect` ይጠቀማል፣ ሰርቨር `TlsAcceptor::accept`። ሁለቱም ማንኛውንም `TlsIo` የሚሥጩ ፍሰቶችን ይቀበላሉ፣ እና አንድ ዓይነት `BufPool`ን ሊጋሩ ይችላሉ።

የኒል ልቀት ለመጠቀም፣ በፍጥነት ቁልፍ ልቀት ይከፈቱ፣ ከዚያ በሊኒክስ ሥነ-ሥርጭት `ktls` ባህሪ ይቆጣ፦

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

በrustls ግዛት `alpn_protocols` ሲገዘብ፣ ግጭት ከጨረሰ በኋላ ውጤቱ ሊፈተሽ ይቻላል፦

```rust
let proto = tls.alpn_protocol();
```

## የመጣ/መጻ ማጣመር

ግጭት ከጨረሰ በኋላ `TlsStream`ን ወደ ሁለት ግማሾች ማጣመር ይቻላል፣ መጣ እና መጻ ገባዝ ይፈጸማሉ፦

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` አንድ `FnOnce(S) -> (R, W)` ገዢ ብቻ ይቀበላል፣ ስለዚህ TLS ሥርጭት ለወሳኝ ሶኬት ዓይነት አይጠይቅም፣ ማንኛውም የፍሰት ማጣመሪያ ክርስ ሊሠራ ይችላል።

ሁለቱ ግማሾች TLS ሁኔታ እና ሁለት አቅጣዎች የራስ-ሰር ግርጌር ይጋራሉ፦ የማጠጋጋታ መጣ የመጣን ግርጌር ብቻ ይይዝ፣ የመዝገብ መጻ የመጻን ግርጌር ብቻ ይይዝ፣ አንዱ ንጥጎ ከጠበቀ በኋላ ሌላው ገባዝ ሊል ይችላል። እያንዳንዱ ግማሽ `is_ktls_offloaded`፣ `user_tls_size` እና `alpn_protocol` ይሰጣል። ማጣመር ከተፈጸመ በኋላ ALPN በአንድ ባይት አሠማሪያ ይመለሳል፣ `h2`፣ `http/1.1` ከሆነ የማይመለስ፣ ብቻ ማጣመር ከፈጸመ በኋላ `TlsStream` ብቻ ይገልጸዋል።

የክብ ተግባራዊ ምሳሌ `examples/tls_echo.rs` ይገባል፦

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
