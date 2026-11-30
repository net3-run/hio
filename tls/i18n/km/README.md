[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

ជាជាន់ TLS របស់ hio។ វាជំរុញម៉ាស៊ីនស្ថានភាពមិនមានប្រអប់ទំនាបរបស់ [rustls](https://docs.rs/rustls) ផ្ទាល់ ដំណើរការលើរលូតណាមួយ `AsyncReadRent + AsyncWriteRent` ហើយមិនបង់្គត់ប្រអប់ទំនាបផ្ញើ/ទទួល 16 KB ជានិច្ចសម្រាប់ច្រកភ្ជាប់នីមួយៗទៀតទេ។

អត្ថបទលាក់ស្បាស់ដែលអានចូលក្បឿងប្រអប់ទំនាបមួយនឹងត្រូវបានបញ្ជូនទៅឱ្យ rustls ដើម្បីដំណើរការនៅកន្លែងនោះ អត្ថបទជាសាមញ្ញដែលបានដោះលាក់ស្បាស់ត្រូវបានសរសេរផ្ទាល់ចូលប្រអប់ទំនាបរបស់អ្នកកំហ្វង; ប្រដាប់ក្នុងមូលប្រអប់ដែលប្រើអស់នឹងត្រូវត្រឡប់ទៅមូលភ្លាមៗ។ ច្រកភ្ជាប់រក្សាសុខភាពនៅស្ងៀមមិនប្រើប្រាស់ប្រដាប់ប្រអប់ទំនាបណាមួយទេ ម៉ាស៊ីនស្ថានភាពក្នុងដែនអ្នកប្រើប្រាស់ប្រហែល 1.2 KB។

បន្ទាប់ពីបើកលក្ខណៈពិសេស `ktls` នៅលើ Linux នៅពេលជំនួបដៃរួចរាល់ គឺបង់្គត់កូដពិន្ទុផ្ញើ/ទទួលទៅឱ្យ kernel: ការការពារកំណត់ត្រូវបានផ្លាស់ទៅក្នុង socket ម៉ាស៊ីនរ៉ាម TLS ក្នុងដែនអ្នកប្រើប្រាស់ចុះសម្រុះទៅ 0 ឧបករណ៍ផ្ញើមិនមានកុបឌី ដូចជា `send_file` អាចសម្រេចចាប់ផ្តើមផ្ទាល់លើច្រកភ្ជាប់ដែលបានលាក់ស្បាស់។

## លក្ខណៈសម្គាល់ស្នូល

- ម៉ាស៊ីនស្ថានភាពមិនមានប្រអប់ទំនាប: ច្រកភ្ជាប់រក្សាទុកតែស្ថានភាព និងតារាងកូដពិន្ទុរបស់ rustls មិនមានប្រអប់ទំនាបទ្វេសម្រាប់កំណត់ដែលអាចពង្រីកបានទេ។
- ការប្រើប្រាស់សូន្យនៅពេលស្ងៀម: បង់្គត់ប្រអប់ទំនាបអត្ថបទលាក់ស្បាស់ (`rx_buf`) និងប្រអប់ទំនាបអត្ថបទជាសាមញ្ញបណ្តោះពេល (`PlainBuf`) ជាប្រដាប់អនុវត្តក្នុងមួយដែលទាមទារតាមតម្រូវការ ម្ខាងណាដែលរំលាយចេញ ឬនៅស្ងៀម នឹងត្រូវត្រឡប់ទៅ `BufPool` ភ្លាមៗ `live_block_cnt` ត្រឡប់ទៅ 0; បង់្គត់ប្រអប់ទំនាបអត្ថបទលាក់ស្បាស់ពង្រីកតាមតម្រូវការចាប់ពី 4 KB។
- អាន/សរសេរលំហូរក្នុងកម្រិតកំណត់: ការអាន/សរសេរម្តងមួយដំណើរការកំណត់មួយ ប្រអប់ទំនាបធំត្រូវបានកាត់បំបែកដោយស្វ័យប្រវែង អត្ថបទជាសាមញ្ញនៅសល់ក្នុងប្រអប់ទំនាបតូចត្រូវបានរក្សាទុកសម្រាប់ការអានម្តងៗ។
- ការបិទពាក់កណ្តាលស្អាត: `shutdown` នៃផ្លូវដែនអ្នកប្រើប្រាស់ មុនសិនផ្ញើ `close_notify` រួចបិទទិសដៅសរសេរនៅក្រោម; បន្ទាប់ពីអ្នកឈរក្រោមបិទ ការអានត្រឡប់ទៅ 0 ការកាត់បន្ថយនឹងរាយការណ៍ `UnexpectedEof`។
- ការផ្ទេរទៅ kernel: ក្នុងលក្ខណៈពិសេស `ktls` រកឃើញ module `tls` នៅក្នុង kernel ដោយស្វ័យប្រវែង ប្តូរទៅ kernel នៅពេលជំនួបដៃរួចរាល់ និងមិនមានទិន្នន័យនៅសល់; បើ kernel មិនគាំទ្រ នឹងនៅសល់ក្នុងដែនអ្នកប្រើប្រាស់ដោយរលូន។
- ធន្លើសជួសជុលតាម: `TlsStream` បញ្ជូនបន្ត `AsDriverSock` `hio_fs::send_file` អាចសរសេរផ្ទាល់លើរលូត TLS។
- ការសម្រេចកិច្ចសន្យា ALPN: `alpn_protocol` ត្រឡប់វិញ protocol កម្មវិធីដែលជំនួបដៃជ្រើសរើស; `h2` និង `http/1.1` ត្រូវបានរក្សាទុកក្នុងសញ្ញាមួយ byte អាចអានបាននៅគ្រប់ពេលបន្ទាប់ពីផ្ទេរទៅ kernel។
- ការបំបែកពាក់កណ្តាលទ្វេ: `into_split_with` បំបែកច្រកភ្ជាប់ជាពីរពាក់កណ្តាលអាន/សរសេរ តាម closure ដែលអ្នកកំហ្វងផ្តល់ឱ្យ អង្គទាំងពីររួមប្រើស្ថានភាព TLS ដូចគ្នា ម្ខាងណាមួយមានបង់្គត់តម្រូវមួយកែរតម្រូវសម្រាប់រាល់ទិសដៅ ការអាន និងសរសេរអាចដំណើរការជាមួយគ្នាបាន។

## អត្ថន័យបន្ទាប់ពីផ្ទេរទៅ kernel

បន្ទាប់ពីផ្តល់ការការពារកំណត់ទៅ kernel ដែនអ្នកប្រើប្រាស់មិនបកស្រាយកំណត់ TLS នីមួយៗទៀតទេ ដែលបង្កើតឱ្យមានភាពខុសគ្នាចំនួនបី:

- បើការផ្ទេរមិនគាំទ្រសារបញ្ជា `TLS_GET_RECORD_TYPE` (cmsg របស់ `recvmsg`) កំណត់បញ្ជាបន្ទាប់ពីជំនួបដៃ (ដូចជា TLS 1.3 `NewSessionTicket`, `close_notify`) នឹងធ្វើឱ្យការអានរបស់ kernel បរាជ័យដោយ `EIO` ជាជំនួសវិញនឹងត្រូវបានត្រឡប់ជាអត្ថបទជាសាមញ្ញ។ សេវាកម្មដែលបានផ្ទេរ បើអ្នកឈរក្រោមប្រើ `recv`/`read` ធម្មតា គួរកំណត់ `send_tls13_tickets = 0`។
- kernel មិនអាចផ្ញើ `close_notify` ដោយដើរតាមចិត្តទេ `shutdown` បន្ទាប់ពីផ្ទេរ គឺធ្វើតែការបិទពាក់កណ្តាល TCP។
- KeyUpdate និង cache តកិតសេសិន ត្រូវបានរំលាយរួមជាមួយម៉ាស៊ីនស្ថានភាពដែនអ្នកប្រើប្រាស់ មិនត្រូវបានរក្សាទុកទៀតបន្ទាប់ពីផ្ទេរ។

## រចនាសម្ព័ន្ធ module

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` និងក្រាហ្វម៉ាស៊ីនស្ថានភាព។
- `src/ktls.rs`: ការប្តូរកូដពិន្ទុចរាចរណ៍ទៅ `KtlsKey` ដោយ Rust សុទ្ធ ព្រមទាំងការរកឃើញ protocol ស្រទាប់ខ្ពស់ `tls` នៅក្នុង kernel Linux។
- `src/error.rs`: `TlsError` និងការផ្លាស់ប្តូរទៅ `io::Error`។
- `examples/tls_echo.rs`: ការបង្ហាញពេញលេញអំពីជំនួបដៃ ការឆ្លើយតប និងការបិទ។

## ការប្រើប្រាស់

អតិថិជនប្រើ `TlsConnector::connect` សេវាកម្មប្រើ `TlsAcceptor::accept`។ អង្គទាំងពីរទទួលរលូតណាមួយដែលសម្រេចចាប់ `TlsIo` ហើយអាចរួមប្រើ `BufPool` តែមួយ។

ដើម្បីបើកការផ្ទេរទៅ kernel មុនសិនបើកការដកយកកូដពិន្ទុ រួចបើកលក្ខណៈពិសេស `ktls` ក្នុងការរំលង Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

បន្ទាប់ពីកំណត់ `alpn_protocols` នៅក្នុងការកំណត់ rustls នៅពេលជំនួបដៃបញ្ចប់ អាចស្វែងរកលទ្ធផលសម្រេចកិច្ចសន្យា:

```rust
let proto = tls.alpn_protocol();
```

## ការបំបែកអាន/សរសេរ

បន្ទាប់ពីជំនួបដៃបញ្ចប់ អាចបំបែក `TlsStream` ជាពីរពាក់កណ្តាល ឱ្យការអាន និងសរសេរដំណើរការដាច់ដោយឡែក:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ទទួលតែ `FnOnce(S) -> (R, W)` មួយ ដូច្នេះជាន់ TLS មិនពឹងផ្អែកលើប្រភេទ socket ជាក់លាក់ closure ណាមួយដែលអាចបំបែកការផ្ទេរបានគឺឆានាពេល។

ពាក់កណ្តាលទាំងពីររួមប្រើស្ថានភាព TLS និងបង់្គត់តម្រូវមួយកែរតម្រូវសម្រាប់ទិសដៅទាំងពីរ: ការអានអត្ថបទលាក់ស្បាស់ប្រើតែបង់្គត់អាន ការផ្ញើកំណត់ប្រើតែបង់្គត់សរសេរ នៅពេលម្ខាងអង្វរឈរក្រោម ម្ខាងទៀតនៅតែអាចផ្ញើបាន។ ពាក់កណ្តាលនីមួយៗផ្តល់ `is_ktls_offloaded`, `user_tls_size` និង `alpn_protocol`។ ALPN បន្ទាប់ពីបំបែកត្រូវបានឆ្លើយដោយ cache មួយ byte ប្រូតូកុលលមិនមែន `h2` ឬ `http/1.1` ត្រូវបានរាយការណ៍ដោយ `TlsStream` តែមុនពេលបំបែក។

ឧទាហរណ៍ដំណើរការពេញលេញខាងក្រោមត្រូវនឹង `examples/tls_echo.rs`:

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
