[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

طبقة TLS في hio. تدير مباشرةً آلة الحالة غير المُخزَّنة (بدون مُخزّن) الخاصة بـ [rustls](https://docs.rs/rustls) وتعمل فوق أي تيار من نوع `AsyncReadRent + AsyncWriteRent`، دون احتفاظ كل اتصال بمُخزَّني إرسال واستقبال حجم 16 KB بشكل دائم.

بعد قراءة النص المشفر في كتلة من حوض المُخزِّنين يُسلَّم النصّ محليًا لمعالجته بواسطة rustls، ويُكتَب النصّ السائر المفكَّك مباشرةً في مُخزّن المُستدعي؛ وعند نفاد الكتلة يُعادها إلى الحوض فورًا. اتصالات البقاء الحيّة الخاملة لا تشغل أي كتلة مُخزّن، وحجم آلة الحالة في حالة المستخدم يقارب 1.2 KB.

بعد تفعيل ميزة `ktls` على Linux، تُسلَّم مفاتيح الإرسال والاستقبال إلى النواة فور إتمام المصافحة: ينتقل حماية السجّلات إلى المقبس، وتنخفض ذاكرة TLS في حالة المستخدم إلى 0، ويمكن لأدوات الإرسال بدون نسخ مثل `send_file` أن تعمل مباشرةً على الاتصال المشفَّر.

## الميزات الأساسية

- آلة حالة بدون مُخزِّنات: الاحتفاظ بالاتصال بحالة rustls وجدول المفاتيح فقط، دون مُخزِّنين مزدوجين قابلين للتوسّع للسجّلات.
- صفر استهلاك في الخمول: نافذة النص المشفر (`rx_buf`) والنصّ السائر المؤقَّت (`PlainBuf`) كتلتان مستقلّتان تُطلَبان عند الحاجة؛ عند إفراغ أيٍّ منهما أو خموله يُعاد فورًا إلى `BufPool`، ويعود `live_block_cnt` إلى 0؛ وتبدأ نافذة النص المشفر من 4 KB وتكبر عند الحاجة.
- قراءة وكتابة تباعية على مستوى السجلّ: كل عملية قراءة أو كتابة تُعالج سجلًّا واحدًا، وتُقَسَّم المُخزِّنات الكبيرة تلقائيًا، والنصّ السائر المتبقّي من المُخزِّنات الصغيرة يُؤقَّت حتى القراءة التالية.
- إغلاق نصف نظيف: دالة `shutdown` في مسار المستخدم تُرسل `close_notify` أولًا ثم تُغلق اتجاه الكتابة على المستوى السفلي؛ بعد إغلاق الطرف الآخر تُعيد القراءة 0، وعند القطع غير المتوقَّع تُبلَّغ `UnexpectedEof`.
- إسناد إلى النواة: تحت ميزة `ktls` يُكتشف تلقائيًا وحدة `tls` في النواة، فبعد إتمام المصافحة وعدم وجود بيانات متبقية يتم التحويل إلى النواة؛ وإن لم تدعم النواة ذلك تبقى الحالة مستخدمية بسلاسة.
- تمرير شفّاف: يعيد `TlsStream` توجيه `AsDriverSock`، ويمكن لـ `hio_fs::send_file` الكتابة مباشرةً على تيار TLS.
- مفاوضة ALPN: تُعيد `alpn_protocol` بروتوكول التطبيق المُنتَخب أثناء المصافحة؛ يُخزَّن `h2` و`http/1.1` في علامة بايت واحد، ويمكن قراءتها بعد الإسناد إلى النواة.
- تقسيم ثنائي الاتجاه: يقسِّم `into_split_with` الاتصال إلى نصف للقراءة ونصف للكتابة عبر الدالة المغلقة التي يوفّرها المُستدعي، ويتشارك الجانبان نفس حالة TLS، مع بوابة حصر أحادية النواة لكل اتجاه، فيقدُم القراءة والكتابة في آنٍ واحد.

## الدلالات بعد الإسناد إلى النواة

بعد إسناد حماية السجّلات إلى النواة، لا تُحلِّل حالة المستخدم أي سجلّ TLS بعد ذلك، مما ينتج عنه ثلاث اختلافات:

- إذا لم يدعم الناقل رسالة التحكم `TLS_GET_RECORD_TYPE` (cmsg في `recvmsg`)، فإن سجّلات التحكم بعد المصافحة (مثل `NewSessionTicket` في TLS 1.3 و`close_notify`) ستُسبِّب فشل قراءة النواة برمز `EIO` بدلًا من إعادتها كنصّ سائر. وينبغي لخادم مُسنَد إلى النواة، إذا كان الطرف المقابل يقرأ بواسطة `recv`/`read` عادية، أن يُضبط `send_tls13_tickets = 0`.
- لا تستطيع النواة إرسال `close_notify` بشكل استباقي، و`shutdown` بعد الإسناد لا يُغلق إلا نصفًا من TCP.
- تُحرَّر تحديثات المفاتيح (KeyUpdate) وخزّان تذاكر الجلسة مع آلة حالة المستخدم، ولا تُدار بعد الإسناد.

## هيكل الوحدة

- `src/stream.rs`: `TlsConnector` و`TlsAcceptor` و`TlsStream` و`TlsReadHalf` و`TlsWriteHalf` و`TlsIo` و`SecretExtract` مع محرِّك آلة الحالة.
- `src/ktls.rs`: تحويل نقي بـ Rust من مفاتيح المرور إلى `KtlsKey`، واكتشاف البروتوكولات العليا لـ `tls` في نواة Linux.
- `src/error.rs`: `TlsError` وخريطة التحويل إلى `io::Error`.
- `examples/tls_echo.rs`: عرض شامل للمصافحة والتكرار والإغلاق.

## الاستخدام

يستخدم العميل `TlsConnector::connect` والخادم `TlsAcceptor::accept`. كلاهما يقبل أي تيار ينسب `TlsIo` ويمكنهما تقاسم `BufPool` واحد.

لتمكين الإسناد إلى النواة، يُفعَّل استخراج المفاتيح أولًا ثم تُمَكَّن ميزة `ktls` في بناء Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

بعد ضبط `alpn_protocols` في إعدادات rustls، يمكن استعلام نتيجة المفاوضة فور انتهاء المصافحة:

```rust
let proto = tls.alpn_protocol();
```

## تقسيم القراءة والكتابة

بعد إتمام المصافحة يمكن تقسيم `TlsStream` إلى نصفين ليتدقّما القراءة والكتابة كلٌّ على حدى:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

يقبل `into_split_with` دالة مغلقة واحدة من نوع `FnOnce(S) -> (R, W)`، لذا لا تعتمد طبقة TLS على نوع مقبس محدّد، بل أي دالة مغلقة تقسِّم الناقل تصلح.

يتشارك النصفان حالة TLS وبوابات الحصر الأحادية النواة للاتجاهين: قراءة النص المشفر تشغل بوابة القراءة فقط، وإرسال السجّلات تشغل بوابة الكتابة فقط، فبينما ينتظر أحد الطرفين الشبكة يستطيع الآخر الإرسال. كل نصف يوفّر `is_ktls_offloaded` و`user_tls_size` و`alpn_protocol`. ALPN بعد التقسيم يُجاب عنه بخزّان بايت واحد، والبروتوكولات خارج `h2` و`http/1.1` يُبلَّغ عنها `TlsStream` فقط قبل التقسيم.

المتصفّلة الكاملة القابلة للتشغيل أدناه تُقابل `examples/tls_echo.rs`:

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
