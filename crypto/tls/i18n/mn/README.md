[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ийн TLS давхарга. Энэ нь [rustls](https://docs.rs/rustls) буфергүй төлөвийн автоматыг шууд удирдах бөгөөд ямар ч `AsyncReadRent + AsyncWriteRent` урсгалын дээр ажиллахаар зориулагдсан тул холболт бүрт 16 KB илгээж/унах буфер тогтмол хадгалахгүй болсон.

Нууцлалт хувилбарыг буферын пулын хэсэгт уншихад буфер дээр шууд rustls-д хөглүүлнэ, шифэрлэлтээс гарах хуудас шууд дуудагчийн буферт бичигдэнэ; хэсэг дуусахад шууд пулд буцаагдана. Хаягдах холболт ямар ч буферын хэсэг эзлэхгүй, хэрэглэгчийн төлөвийн автоматын хэмжээ ойролцоогоор 1.2 KB.

Linux дээр `ktls` шинж чанрыг идэвхжүүлснээр гарын харилцаа дуусахад илгээж/унах түлхүүрийг цөмд өгнө: бичлэгийг хамгаалахыг сокет руу шилжүүлнэ, хэрэглэгчийн төлөгийн TLS санах ой 0 болж буурна, `send_file` гэх мэт нууль хуулалттай илгээгчид шууд нууцлалт хийсэн холболтонд үйлдлэгдэнэ.

## Үндсэн онцлог

- Буфергүй төлөвийн автомат: Холболт нь зөвхөн rustls-ийн төлөв болон түлхүүрийн хүсэг хадгалах бөгөөд өсөх боломжтой бичлэгийн хоёр талт буфергүй.
- Хаягдах үед татваргүй: Нууцлалт хувилбарын цонх (`rx_buf`) болон түр хадгалах хуудас (`PlainBuf`) нь хоёр бүрэн тусдаа шаардлага дагуу хуваагдах хэсэг бөгөөд тус бүр хоослох эсвэл хаягдах үед шууд `BufPool`-д буцаагдана, `live_block_cnt` 0 руу буцна; нууцлалт хувилбарын цонх 4 KB-ээс эхлэн шаардлага дагуу өснө.
- Бичлэгийн түвшний урсгалтай унших/бичих: Нэг уншлага/бичлэгт нэг бичлэг боловсруулна, их буферыг автоматаар хуваана, жижиг буферын үлдэгдэл хуудсыг дараагийн уншлагад түр хадгална.
- Цэвэрхэн хацар хиллэх: Хэрэглэгчийн төлөгийн замын `shutdown` нь эхлээд `close_notify` илгээж дараа нь доод түвшний бичлэгийн чиглэлийг хаана; эсрэг тал хаахад уншлага 0 буцаана, огтлолцвол `UnexpectedEof` мэдэгдэнэ.
- Цөмөөр ачаалал: `ktls` шинж чанарт цөмийн `tls` модулийг автоматаар илрүүлэх, гарын харилцаа дуусч үлдэгдэл өгөгдөлгүй үед цөм рүү шилжих; цөм дэмжихгүй бол хэрэглэгчийн төлөгт шууд үлдэнэ.
- Шилжүүлэх удирдагч: `TlsStream` нь `AsDriverSock`-ийг шилжүүлнэ, `hio_fs::send_file` нь шууд TLS урсгалд бичих боломжтой.
- ALPN тохиролцоо: `alpn_protocol` нь гарын харилцаанд сонгосон аппликейшны протоколыг буцаана; `h2` болон `http/1.1`-ийг нэг битийн тэмдэглэгээнд хадгалах бөгөөд цөмөөр ачаалсны дараа ч унших боломжтой.
- Бүрэн давхар хаах: `into_split_with` нь дуудагчид өгсөн хаалттай функцээр холболтыг унших/бичих хоёр хэсэгт хуваана, хоёр тал нь ижил TLS төлөвийг хуваалцана, чиглэл бүрд нэг нуклээр хаалга, уншлага болон бичлэг зэрэгцээд явна.

## Цөмөөр ачаалсны дараах утга

Бичлэгийг хамгаалахыг цөмд өгснөөр хэрэглэгчийн төлөгт TLS бичлэгийг ямар ч шинжилгээ хийхгүй, ингэснээр гурван зөрүү үүснэ:

- Хэрэв дамжуулалт `TLS_GET_RECORD_TYPE` удирдлагын мэдээ (`recvmsg` cmsg) дэмжихгүй бол гарын харилцааны дараах удирдлагын бичлэгүүд (TLS 1.3 `NewSessionTicket`, `close_notify` гэх мэт) цөмийн уншлагад `EIO`-аар алдаа гаргах бөгөөд хуудас болж буцаахгүй. Ачаалсаны дараах сервер эсрэг тал энгийн `recv`/`read`-ээр уншихад `send_tls13_tickets = 0` тохируулах ёстой.
- Цөм идэвхтэй `close_notify` илгээх боломжгүй, ачаалсаны дараах `shutdown` нь зөвхөн TCP хацар хиллэхийг хийнэ.
- KeyUpdate болон сессийн тасалбарын кэш нь хэрэглэгчийн төлөгийн автоматтай нэгэн зэрэг чөлөөлөгдөх бөгөөд ачаалсны дараа хадгалагдахгүй.

## Модулийн бүтэц

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` болон төлөвийн автоматын удирдлага.
- `src/ktls.rs`: Урсгалын түлхүүр `KtlsKey` руу цэвэр Rust-аар хөрвүүлэх, мөн Linux цөмийн `tls` дээд түвшний протоколыг илрүүлэх.
- `src/error.rs`: `TlsError` болон `io::Error` руу хэрхэн тохирох.
- `examples/tls_echo.rs`: Гарын харилцаа, эхо болон хаах бүрэн жишээ.

## Хэрэглэх

Клиент нь `TlsConnector::connect` ашиглах ба сервер нь `TlsAcceptor::accept` ашиглах. Хоёулаа `TlsIo`-г хэрэгжүүлсэн ямар ч урсгалыг хүлээн авч, ижил `BufPool`-ийг хуваалцах боломжтой.

Цөмөөр ачааллыг идэвхжүүлэхэд эхлээд түлхүүр татахыг нээх, дараа нь Linux бүрдүүлэгт `ktls` шинж чанрыг идэвхжүүлэх:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls тохиргоогод `alpn_protocols`-ийг тохируулсны дараа гарын харилцаа дуусахад тохиролцооны үр дүнг асуух боломжтой:

```rust
let proto = tls.alpn_protocol();
```

## Унших/бичихийг хуваах

Гарын харилцаа дуусахад `TlsStream`-ийг хоёр хэсэгт хувааж уншлага болон бичлэгийг тусад нь явуулах боломжтой:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` нь зөвхөн `FnOnce(S) -> (R, W)` хүлээн авдаг тул TLS давхарга тодорхой сокетийн төрлөөс хамаарахгүй, дамжуулалтыг хуваах ямар ч хаалттай функц боломжтой.

Хоёр хэсэг нь TLS төлөв болон хоёр чиглэлийн нуклээр хаалгыг хуваалцана: нууцлалт хувилбар уншихад зөвхөн унших хаалгыг эзлэх, бичлэг илгээхэд зөвхөн бичлэх хаалгыг эзлэх, нэг тал нь сүлжээ хүлээхэд нөгөө тал нь илгээхээр байсаар байна. Хэсэг бүрд `is_ktls_offloaded`, `user_tls_size` болон `alpn_protocol` саналаа өгнө. Хуваасны дараах ALPN нь нэг битийн кэшийн хариугаар илгээгдэх ба `h2`, `http/1.1`-ийн бус протокол зөвхөн хуваахын өмнө `TlsStream`-ээр мэдэгдэнэ.

Дараах бүрэн ажилладаг жишээ нь `examples/tls_echo.rs`-тэй тохирох:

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
