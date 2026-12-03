[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

لایهٔ TLS در hio. این لایه به‌طور مستقیم دستگاه وضعیت بدونبُفر [rustls](https://docs.rs/rustls) را راه‌اندازی می‌کند، روی هر جریان `AsyncReadRent + AsyncWriteRent` اجرا می‌شود و دیگر برای هر اتصال بافر ارسال/دریافت ۱۶ کیلوبایتی همیشگی ندارد.

پس از خواندن متن رمز به یک بلوک از استخر بافر، بلافاصله در همان مکان به rustls تحویل داده می‌شود؛ متن آشکارِ رمزگشایی‌شده مستقیماً در بافر فراخواننده نوشته می‌شود و بلوک فوراً پس از مصرف به استخر بازمی‌گردد. اتصالات نگهدارنده در حالت بیکاری هیچ بلوک بافری اشغال نمی‌کنند؛ دستگاه وضعیت در حالت کاربر حدود ۱٫۲ کیلوبایت است.

پس از فعال‌سازی ویژگی `ktls` در Linux، به‌موقعِ تکمیل دست‌یابی، کلیدهای ارسال و دریافت به هسته واگذار می‌شوند: حفاظت رکورد به سوکت منتقل می‌شود، حافظهٔ TLS در حالت کاربر به صفر می‌رسد و فرستنده‌های بدون‌کپی مانند `send_file` می‌توانند مستقیماً روی اتصال رمزنگاری‌شده عمل کنند.

## ویژگی‌های اصلی

- دستگاه وضعیت بدونبُفر: اتصال فقط وضعیت و جدول کلیدهای rustls را نگه می‌دارد؛ بافر دوقلوی قابل‌افزایش رکورد وجود ندارد.
- اشغال صفر در حالت بیکاری: پنجرهٔ متن رمز (`rx_buf`) و متن آشکار موقت (`PlainBuf`) دو بلوک مستقلِ درخواستی هستند؛ هرگاه خالی یا بیکار شوند فوراً به `BufPool` بازمی‌گردند و `live_block_cnt` به صفر بازمی‌گردد؛ پنجرهٔ متن رمز از ۴ کیلوبایت به‌صورت درخواستی رشد می‌کند.
- خواندن/نویستن جریانی در سطح رکورد: هر بار خواندن/نویستن یک رکورد را پردازش می‌کند، بافرهای بزرگ به‌طور خودکار تقسیم می‌شوند و ماندهٔ متن آشکار در بافرهای کوچک تا خوانش بعدی موقتاً نگهداری می‌شود.
- بستن نیمه‌ای تمیز: در مسیر حالت کاربر، `shutdown` ابتدا `close_notify` ارسال و سپس سمت نوشتن لایهٔ پایین را می‌بندد؛ پس از بستن توسط طرف مقابل، خوانش صفر بازمی‌گرداند و در صورت قطعِ ناگهانی `UnexpectedEof` گزارش می‌شود.
- واگذاری به هسته: در حالت ویژگی `ktls`، ماژول `tls` هسته به‌طور خودکار شناسایی می‌شود؛ پس از تکمیل دست‌یابی و نبود دادهٔ باقی‌مانده به هسته سوییچ می‌کند؛ در صورت عدم پشتیبانی هسته، به‌صورت بدون‌درز در حالت کاربر باقی می‌ماند.
- عبور شفاف درایور: `TlsStream`، `AsDriverSock` را فوروارد می‌کند و `hio_fs::send_file` می‌تواند مستقیماً روی جریان TLS بنویسد.
- مذاکرهٔ ALPN: `alpn_protocol` پروتکل کاربردیِ انتخاب‌شده در دست‌یابی را بازمی‌گرداند؛ `h2` و `http/1.1` در یک بایت نشانگر ذخیره می‌شوند و پس از واگذاری به هسته همچنان قابل خواندن هستند.
- ترمim دوگانهٔ کامل: `into_split_with` بر اساس کلوژور ارائه‌شده توسط فراخواننده، اتصال را به دو نیمهٔ خواندن و نوشتن تقسیم می‌کند؛ هر دو نیمه یک وضعیت TLS مشترک را تقسیم می‌کنند، هر جهت یک قفل یک‌هسته‌ای دارد و خواندن و نوشتن می‌توانند همزمان پیش بروند.

## معانی پس از واگذاری به هسته

پس از واگذاری حفاظت رکورد به هسته، حالت کاربر دیگر هیچ رکورد TLS را تحلیل نمی‌کند؛ در نتیجه سه تفاوت پدید می‌آید:

- اگر انتقال، پیام کنترل `TLS_GET_RECORD_TYPE` (cmsg در `recvmsg`) را پشتیبانی نکند، رکوردهای کنترلی پس از دست‌یابی (مانند `NewSessionTicket` و `close_notify` در TLS 1.3) باعث می‌شوند خوانش توسط هسته با خطای `EIO` شکست بخورد، نه اینکه به‌عنوان متن آشکار برگشته شود. اگر پس از واگذاری، طرف مقابل روی سمت سرور با `recv`/`read` معمولی بخواند، باید `send_tls13_tickets = 0` تنظیم شود.
- هسته نمی‌تواند به‌طور فعال `close_notify` ارسال کند؛ `shutdown` پس از واگذاری فقط بستن نیمه‌ای TCP را انجام می‌دهد.
- KeyUpdate و کش بلیت نشست به‌همراه دستگاه وضعیت در حالت کاربر آزاد می‌شوند و پس از واگذاری دیگر نگهداری نمی‌شوند.

## ساختار ماژول

- `src/stream.rs`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` و درایوور دستگاه وضعیت.
- `src/ktls.rs`: تبدیل خالص Rust کلید ترافیک به `KtlsKey` و شناسایی پروتکل لایه‌بالای `tls` در هستهٔ Linux.
- `src/error.rs`: `TlsError` و نگاشت به `io::Error`.
- `examples/tls_echo.rs`: نمایش کامل دست‌یابی، بازتاب و بستن.

## استفاده

سمت کلاینت `TlsConnector::connect` و سمت سرور `TlsAcceptor::accept` را استفاده می‌کند. هر دو، هر جریانی را می‌پذیرند که `TlsIo` را پیاده‌سازی کرده باشد و می‌توانند یک `BufPool` مشترک داشته باشند.

برای فعال‌سازی واگذاری به هسته، ابتدا استخراج کلید را باز کنید، سپس در ساخت Linux ویژگی `ktls` را فعال کنید:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

پس از تنظیم `alpn_protocols` در پیکربندی rustls، می‌توانید نتایج مذاکره را پس از پایان دست‌یابی استعلام کنید:

```rust
let proto = tls.alpn_protocol();
```

## ترمیم خواندن و نوشتن

پس از تکمیل دست‌یابی، می‌توان `TlsStream` را به دو نیمه تقسیم کرد تا خواندن و نوشتن به‌طور مستقل پیش برود:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` فقط یک `FnOnce(S) -> (R, W)` را می‌پذیرد؛ بنابراین لایهٔ TLS به نوع خاص سوکت وابسته نیست و هر کلوژوری که بتواند انتقال را ترمیم کند قابل استفاده است.

هر دو نیمه از وضعیت TLS و قفل یک‌هسته‌ای هر دو جهت مشترک استفاده می‌کنند: خواندن متن رمز فقط قفل خواندن را اشغال می‌کند، ارسال رکورد فقط قفل نوشتن را؛ وقتی یک انتها در انتظار شبکه است، انتهای دیگر همچنان می‌تواند بفرستد. هر نیمه `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` را ارائه می‌دهد. ALPN پس از ترمیم با یک بایت کش پاسخ داده می‌شود؛ پروتکل‌هایی غیر از `h2` و `http/1.1` فقط پیش از ترمیم توسط `TlsStream` گزارش می‌شوند.

نمونهٔ کامل و قابل‌اجرای زیر معادل `examples/tls_echo.rs` است:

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
