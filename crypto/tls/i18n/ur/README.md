[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio کی TLS لیئر۔ یہ [rustls](https://docs.rs/rustls) کے غیر بافرڈ اسٹیٹ مشین کو براہ راست چلاتی ہے، جو کسی بھی `AsyncReadRent + AsyncWriteRent` اسٹریم پر چلتی ہے، اور اب ہر کنکشن کے لیے مستقل 16 KB رسائی/لیپت بفر برقرار نہیں رکھتی۔

انکرپٹڈ ڈیٹا کو بفر پول کے ایک بلاک میں پڑھنے کے بعد اسے rustls کو وہیں پروسیس کرنے کے لیے دیا جاتا ہے، ڈیکرپٹڈ پلین ٹیکسٹ کالر کے بفر میں براہ راست لکھا جاتا ہے؛ بلاک جیسے ہی ختم ہو جائے پول میں فوراً واپس کر دیا جاتا ہے۔ خالی کیو-آلو کنکشنز کوئی بفر بلاک نہیں رکھتے، یوزر اسٹیٹ اسٹیٹ مشین تقریباً 1.2 KB ہے۔

Linux پر `ktls` فیچر آن کرنے کے بعد، ہینڈشیک مکمل ہوتے ہی رسائی/لیپت کیز کورنلے کو منتقل کر دیے جاتے ہیں: ریکارڈ پروٹیکشن سوکیٹ میں منتقل ہو جاتی ہے، یوزر اسٹیٹ TLS میموری 0 ہو جاتی ہے، `send_file` جیسے زیرو-کاپی سینڈرز اب براہ راست انکرپٹڈ کنکشن پر کام کر سکتے ہیں۔

## مرکزی خصوصیات

- غیر بافرڈ اسٹیٹ مشین: کنکشن صرف rustls کی حالت اور کیز ٹیبل رکھتا ہے، توسیعی ریکارڈ ڈبل بفر نہیں۔
- خالی ہوتے پر صفر احرازی: انکرپٹڈ ڈیٹا ونڈو (`rx_buf`) اور عارضی پلین ٹیکسٹ (`PlainBuf`) دو آزادانہ منڈمبل بلاک ہیں، ہر ایک خالی یا صفر حالت میں ہوتے ہی فوراً `BufPool` میں واپس کر دیا جاتا ہے، `live_block_cnt` 0 پر واپس آ جاتا ہے؛ انکرپٹڈ ڈیٹا ونڈو 4 KB سے شروع ہو کر منڈمبل بڑھتی ہے۔
- ریکارڈ درجے کی اسٹریمنگ ریڈ/لائت: ایک ریڈ/لائت آپریشن ایک ریکارڈ پروسیس کرتا ہے، بڑے بفر خودکار طور پر حصوں میں کٹ جاتے ہیں، چھوٹے بفر کا باقی پلین ٹیکسٹ اگلے ریڈ تک عارضی طور پر رکھا جاتا ہے۔
- صاف ستھرا ہاف-کلوز: یوزر اسٹیٹ راستے میں `shutdown` پہلے `close_notify` بھیجتا ہے پھر بنیادی رائٹ سمت بند کر دیتا ہے؛ دوسری طرف بند ہونے کے بعد ریڈ 0 واپس کرتا ہے، ٹرنکیشن پر `UnexpectedEof` رپورٹ ہوتی ہے۔
- کورنلے آف لوڈنگ: `ktls` فیچر کے تحت کورنلے `tls` ماڈیول کا خودکار انکشاف ہوتا ہے، ہینڈشیک مکمل اور کوئی باقی ڈیٹا نہ ہو تو کورنلے پر سوئچ کیا جاتا ہے؛ اگر کورنلے سپورٹ نہ کرے تو بغیر کسی خلل کے یوزر اسٹیٹ میں رہا جاتا ہے۔
- پرسٹیوس ڈرائیو: `TlsStream` `AsDriverSock` کو فوروارڈ کرتا ہے، `hio_fs::send_file` براہ راست TLS اسٹریم پر لکھ سکتا ہے۔
- ALPN نیگوشیشن: `alpn_protocol` ہینڈشیک میں منتخب ایپلیکیشن پروٹیکول واپس کرتا ہے؛ `h2` اور `http/1.1` ایک بائٹ مارکر میں محفوظ ہوتے ہیں، کورنلے آف لوڈنگ کے بعد بھی پڑھے جا سکتے ہیں۔
- فُل ڈپلکس اسپلیٹ: `into_split_with` کالر کے فراہم کردہ کلائوس کے مطابق کنکشن کو ریڈ اور رائٹ کے دو حصوں میں تقسیم کرتا ہے، دونوں طرف ایک ہی TLS حالت شیئر ہوتی ہے، ہر سمت کا ایک سنگل-کور لوک ہوتا ہے، ریڈ اور رائٹ دونوں ایک ساتھ آگے بڑھ سکتے ہیں۔

## کورنلے آف لوڈنگ کے بعد کی معنویت

ریکارڈ پروٹیکشن کورنلے کو دے دی جانے کے بعد، یوزر اسٹیٹ کسی TLS ریکارڈ کی تحلیل نہیں کرتا، جس سے تین فرق پیدا ہوتے ہیں:

- اگر ٹرانسمیشن `TLS_GET_RECORD_TYPE` کنٹرول میسجز (`recvmsg` cmsg) کو سپورٹ نہ کرے، تو ہینڈشیک کے بعد کے کنٹرول ریکارڈز (جیسے TLS 1.3 `NewSessionTicket`، `close_notify`) کورنلے ریڈ کو `EIO` سے ناکام کر دیں گے، پلین ٹیکسٹ کے طور پر واپس نہیں کریں گے۔ آف لوڈ شدہ سروائیڈر کے لیے، اگر دوسری طرف عام `recv`/`read` سے پڑھ رہی ہے، تو `send_tls13_tickets = 0` سیٹ کرنا چاہیے۔
- کورنلے `close_notify` خودکار طور پر نہیں بھیج سکتا، آف لوڈنگ کے بعد `shutdown` صرف TCP ہاف-کلوز کرتا ہے۔
- `KeyUpdate` اور سیشن ٹکٹ کیش یوزر اسٹیٹ اسٹیٹ مشین کے ساتھ آزاد کر دیے جاتے ہیں، آف لوڈنگ کے بعد ان کی مرمت نہیں ہوتی۔

## ماڈیول ساخت

- `src/stream.rs`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` اور اسٹیٹ مشین ڈرائیور۔
- `src/ktls.rs`: ٹریفک کیز سے `KtlsKey` کی خالص Rust تبدیلی، اور Linux کورنلے `tls` اپر لیول پروٹیکول کا انکشاف۔
- `src/error.rs`: `TlsError` اور `io::Error` تک کی نمائش۔
- `examples/tls_echo.rs`: ہینڈشیک، ایکو اور کلوز کے مکمل مظاہرے۔

## استعمال

کلاینٹ `TlsConnector::connect` استعمال کرتا ہے، سروائیڈر `TlsAcceptor::accept`۔ دونوں کسی بھی `TlsIo` ایمپلیمنٹنگ اسٹریم کو قبول کرتے ہیں اور ایک ہی `BufPool` شیئر کر سکتے ہیں۔

کورنلے آف لوڈنگ فعال کرنے کے لیے، پہلے کیز ایکسٹرکشن آن کریں، پھر Linux بلڈ میں `ktls` فیچر فعال کریں:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls کنفیگ میں `alpn_protocols` سیٹ کرنے کے بعد، ہینڈشیک مکمل ہوتے ہی نیگوشیشن کا نتیجہ دیکھا جا سکتا ہے:

```rust
let proto = tls.alpn_protocol();
```

## ریڈ/رائٹ اسپلیٹ

ہینڈشیک مکمل ہونے کے بعد `TlsStream` کو دو حصوں میں تقسیم کیا جا سکتا ہے، تاکہ ریڈ اور رائٹ آزادانہ آگے بڑھ سکیں:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` صرف ایک `FnOnce(S) -> (R, W)` قبول کرتا ہے، اس لیے TLS لیئر کسی مخصوص سوکیٹ قسم پر انحصار نہیں کرتا، کوئی بھی کلائوس جو ٹرانسمیشن کو تقسیم کر سکتا ہے وہ قابلِ استعمال ہے۔

دونوں طرف TLS حالت اور دونوں سمتوں کے سنگل-کور لوکز شیئر ہوتے ہیں: انکرپٹڈ ڈیٹا ریڈ صرف ریڈ لوک استعمال کرتا ہے، ریکارڈ بھیجنے صرف رائٹ لوک استعمال کرتے ہیں، ایک طرف نیٹ ورک کی منتظر ہو تو دوسری طرف ابھی بھی بھیج سکتا ہے۔ ہر طرف `is_ktls_offloaded`، `user_tls_size` اور `alpn_protocol` فراہم کرتا ہے۔ اسپلیٹ کے بعد ALPN ایک بائٹ کیش سے جواب دیتا ہے، `h2` اور `http/1.1` کے علاوہ کے پروٹیکولز صرف اسپلیٹ سے پہلے `TlsStream` رپورٹ کرتا ہے۔

درج ذیل مکمل قابلِ عمل نمونہ `examples/tls_echo.rs` سے مطابقت رکھتا ہے:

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
