[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio හි TLS තට්ටුවය. එය [rustls](https://docs.rs/rustls) හි බෆර් රහිත ස්ථිති යන්ත්‍රය සෘජුව චලනය කර, ඕනෑම `AsyncReadRent + AsyncWriteRent` ද්‍රාවයයක් මත පවතින අතර, සම්බන්ධතාවයක් සඳහා 16 KB ප්‍රේෂණ/ප්‍රාප්ති බෆර් නියතව තබා නොදේ.

ප්‍රායෝගික ලියවුමක් බෆර් ඛාවාදය කොටසකට කියවූ පසු එතැනින්ම rustls ට සඟවා දේ; විග්‍රහ කළ සාමාන්‍ය ලිපිය ක්‍රියාකරුවාගේ බෆරයට සෘජුව ලියයි; කොටසක් භාවිතයෙන් අවසන් වූ විත්තියෙන්ම ඛාවාදයට පරක්කු කරයි. නිවෙන හඳින ලිපි සම්බන්ධතාවයන් ඕනෑම බෆර් කොටසක් නොගන්නා අතර, භාවිතාකරු-ස්ථිතිය ස්ථිති යන්ත්‍රය සඟුරු 1.2 KB කි.

Linux මත `ktls` විශේෂතාවය ආරම්භ කළ පසු, අත් අමුණීම සම්පූර්ණ වූ විත්තියෙන්ම ප්‍රේෂණ/ප්‍රාප්ති යතුරු කර්නලයට සම්ප්‍රේෂණය කරයි: රේකා ආරක්ෂණය සොකට් එකට ගෙනයන, භාවිතාකරු-ස්ථිතිය TLS ස්මාරකය 0 ට පහත වැටේ, `send_file` වැනි ශූන්‍ය-පිටපත් ප්‍රේෂකයන් සුරක්ෂිත කරන ලද සම්බන්ධතාවයන් මත සෘජුව ක්‍රියාත්මක විය හැක.

## ප්‍රධාන විශේෂාංග

- බෆර් රහිත ස්ථිති යන්ත්‍රය: සම්බන්ධතාවය rustls ආන්තරික ඒකකය සහ යතුරු වගුව පමණක් තබා ගනී, වර්ධනය විය හැකි රේකා ද්වි-බෆර් නැත.
- නිවෙන ශූන්‍ය භාවිතය: ප්‍රායෝගික ලියවුම් ඉවුසම (`rx_buf`) සහ තාවකාලික සාමාන්‍ය ලිපිය (`PlainBuf`) ස්වායත්ත ඉල්ලුම්-පද්ධතියෙන් ලබන කොටස් දෙකකි, ඒවා හිස් වූ විට හෝ නිවෙන විට අපහරාරුවෙන්ම `BufPool` ට පරක්කු කරයි, `live_block_cnt` 0 ට හැරෙයි; ප්‍රායෝගික ලියවුම් ඉවුසම 4 KB ක් සිට ඉල්ලුම්-පද්ධතියෙන් වර්ධනය වේ.
- රේකා-මට්ටම් ඡායාමාරු ලියවුම්/කියවුම්: ලියවීම/කියවීම එකකින් රේකාවක් සකසයි, විශාල බෆර් ස්වයංක්‍රීයව ඉරුම් කරයි, කුඩා බෆර් හි ඉතිරි සාමාන්‍ය ලිපිය ඊළඟ කියවීමට තාවකාලිකව තබයි.
- පැහැදිලි අර්ධ-වසන: භාවිතාකරු-ස්ථිතිය මාර්ගයේ `shutdown` ට ප්‍රථමයෙන් `close_notify` ප්‍රේෂණය කර ඊළඟට පහත-ස්තර ලිවීම දිශාව වසයි; සමාලෝචක අන්තය වසා ගත් පසු කියවීම 0 ආපසු ලබා දේ, ඉරුම් කිරීමේදී `UnexpectedEof` දැනුම් දේ.
- කර්නල් වෙන් කිරීම: `ktls` විශේෂතාවය යටතේ කර්නල් `tls` මොඩියුලය ස්වයංක්‍රීයව හඳුනා ගනී, අත් අමුණීම සම්පූර්ණ වූ විට සහ ඉතිරි දත්ත නොමැති විට කර්නලයට මාරු වේ; කර්නල් ධාරිතාව නොමැති විට භාවිතාකරු-ස්ථිතියේම නිරවද්‍යව පවතී.
- පාර්ශ්ව-ප්‍රවේශක චලකය: `TlsStream` `AsDriverSock` ඉදිරිපත් කරයි, `hio_fs::send_file` සෘජුවම TLS ද්‍රාවයයක් මත ලිවිය හැක.
- ALPN ප්‍රතික්ෂේපණය: `alpn_protocol` අත් අමුණීමෙන් තෝරා ගත් යෙදුම් ප්‍රථම වේදිකාව ආපසු ලබා දේ; `h2` සහ `http/1.1` එක් බයිට ලකුණක් ලෙස ගබඩා කරයි, කර්නල් වෙන් කිරීමෙන් පසු ද කියවිය හැක.
- සම්පූර්ණ-ද්වි-දිශ ඉරුම්: `into_split_with` ක්‍රියාකරුවාගේ සංවෘත ශ්‍රිතය අනුව සම්බන්ධතාවය කියවීම/ලිවීම ඉරුම් දෙකකට බෙදයි, අන්ත දෙකම එකම TLS ආන්තරික ඒකකය බෙදාගනී, දිශාවක් සඳහා එක-කේරූ ගේටයක්, කියවීම සහ ලිවීම එකලේම ඉදිරියට යයි.

## කර්නල් වෙන් කිරීමෙන් පසු අර්ථ දැක්වීම

රේකා ආරක්ෂණය කර්නලයට සම්ප්‍රේෂණය කළ පසු, භාවිතාකරු-ස්ථිතිය ඕනෑම TLS රේකාවක් විග්‍රහ කර නොයන අතර, එමඟින් වෙනසු තුනක් ඇති වේ:

- සම්ප්‍රේෂණය `TLS_GET_RECORD_TYPE` පාලන පණිවිඩය (`recvmsg` cmsg) ධාරිතාව නොමැති විට, අත් අමුණීමෙන් පසු පාලන රේකා (TLS 1.3 `NewSessionTicket`, `close_notify` වැනි) කර්නල් කියවීම `EIO` සමඟ අසාර්ථක වේ, සාමාන්‍ය ලිපියක් ලෙස ආපසු නොලැබේ. වෙන් කිරීමෙන් පසු සේවාදායකය සමාලෝචක අන්තය සාමාන්‍ය `recv`/`read` මගින් කියවන විට, `send_tls13_tickets = 0` සැකසිය යුතුය.
- කර්නල් සක්‍රීයව `close_notify` ප්‍රේෂණය කළ නොහැක, වෙන් කිරීමෙන් පසු `shutdown` TCP අර්ධ-වසන පමණක් සිදු කරයි.
- KeyUpdate සහ සෙෂන් ටිකට් තොගගත භාවිතාකරු-ස්ථිතිය ස්ථිති යන්ත්‍රය සමඟ එකට මිදේ, වෙන් කිරීමෙන් පසු පවත්වාගෙන යන්නේ නැත.

## මොඩියුල ව්‍යුහය

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` සහ ස්ථිති යන්ත්‍ර චලකය.
- `src/ktls.rs`: ප්‍රවාහ යතුරු `KtlsKey` ට පිරිමැද්ද Rust පරිවර්තනය, සහ Linux කර්නල් `tls` ඉහළ-ස්ථර ප්‍රථම වේදිකා අනුමානය.
- `src/error.rs`: `TlsError` සහ `io::Error` ට ඡේද්‍යනය.
- `examples/tls_echo.rs`: අත් අමුණීම, ප්‍රති-ප්‍රේෂණය සහ වසන සම්පූර්ණ ඉදිරිපත් කිරීම.

## භාවිතය

ග්‍රාහකයා `TlsConnector::connect` භාවිතා කරයි, සේවාදායකයා `TlsAcceptor::accept` භාවිතා කරයි. දෙකම `TlsIo` ව්‍යාප්ත කරන ඕනෑම ද්‍රාවයයක් ලැබ ගනී, එමෙන්ම එකම `BufPool` බෙදාගත හැක.

කර්නල් වෙන් කිරීම ආරම්භ කිරීමට, ප්‍රථමයෙන් යතුරු ඉවත් කිරීම විවෘත කර, ඊළඟට Linux ගොඩවැඩීමේදී `ktls` විශේෂතාවය ආරම්භ කරන්න:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls සැකසුමේ `alpn_protocols` සැකසූ පසු, අත් අමුණීම අවසන් වූ විට ප්‍රතික්ෂේපණ ප්‍රතිචයතා විභාග කළ හැක:

```rust
let proto = tls.alpn_protocol();
```

## කියවීම/ලිවීම ඉරුම්

අත් අමුණීම සම්පූර්ණ වූ පසු `TlsStream` ඉරුම් දෙකකට බෙදිය හැක, කියවීම සහ ලිවීම වෙන වෙනම ඉදිරියට යැවීමට:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` එක් `FnOnce(S) -> (R, W)` පමණක් ලැබ ගනී, එමඟින් TLS තට්ටුව නිශ්චිත සොකට් පැයමට අවහම නොවේ, සම්ප්‍රේෂණය ඉරුම් කළ හැකි ඕනෑම සංවෘත ශ්‍රිතයක් භාවිතා කළ හැක.

ඉරුම් දෙකම TLS ආන්තරික ඒකකය සහ දිශා දෙකේ එක-කේරූ ගේට් බෙදාගනී: ප්‍රායෝගික ලියවුම් කියවීම කියවුම් ගේටය පමණක් භාවිතා කරයි, රේකා ප්‍රේෂණය ලිවුම් ගේටය පමණක් භාවිතා කරයි, එක් අන්තයක් ජාලයෙන් රැරීමේදී අනිත් අන්තය සෙන්ඩ් කළ හැක. ඉරුම් එක එකකට `is_ktls_offloaded`, `user_tls_size` සහ `alpn_protocol` ලබා දේ. ඉරුම් කිරීමෙන් පසු ALPN එක් බයිට තොගගත මගින් ප්‍රතිචාර දක්වයි, `h2`, `http/1.1` වෙනත් ප්‍රථම වේදිකා ඉරුම් කිරීමට පෙර `TlsStream` පමණක් වාර්තා කරයි.

පහත සම්පූර්ණ ක්‍රියාත්මක විය හැකි ඉදිරිපත් කිරීම `examples/tls_echo.rs` සමඟ අනුරූපයි:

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
