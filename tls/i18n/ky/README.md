[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio TLS каткымы. Ал түз [rustls](https://docs.rs/rustls) буферсиз абал машинасын жетектеп, каалаган `AsyncReadRent + AsyncWriteRent` агымынын үстүндө иштейт, ар бир тутум үчүн 16 KB кабылдоо-жөнөтүү буферин турак жер кылып кармогон эмес.

Крипто текст буфер пулунун блогуна окулуп, ошол жерден rustls'ке берилип иштетилет, чечилиген ачык текст колдонуучунун буферине түз жазылат; блок тартып бүткөн учурда дароо пулга кайтарылат. Бош убакыттагы тутумдар эч бир буфер блогу ээлбейт, колдонуучу абалдагы абал машинасы болжол менен 1.2 KB.

Linux'tа `ktls` өзүнчөлүгү ачылгандан кийин, кол салыш-тугушулуу бүткөн учурда кабылдоо-жөнөтүү ачкычтарын ядрого өткөрөт: жазуу коргоосу сокетке жылат, колдонуучу абалдагы TLS эс тутуму 0гө түшөт, `send_file` жана башка нөлдүк көчүрүү жөнөтүүчүлөр түз шифрленген тутумга таасир эте алат.

## Негизги өзгөчөлөр

- Буферсиз абал машинасы: тутум rustls абалы жана ачкыч таблицасын гана сактайт, өсүүчү жазуу эки буфери жок.
- Боштукта нөлдүк ээлөө: крипто текст терезеси (`rx_buf`) жана өткөрүлгөн ачык текст (`PlainBuf`) — эки көз карандысыз, жетиштүүдө бөлүнгөн блок, ар бири бөшөгөн же бош убакытта дароо `BufPool`'го кайтарылат, `live_block_cnt` 0гө кайтып келет; крипто текст терезеси 4 KBдан жетиштүүдө өсөт.
- Жазуу деңгээлиндеги агымдык окуу/жазуу: бир окуу/жазуу бир жазууну иштетет, чоң буферлер автоматтык бөлүнөт, кичине буфердин калдык ачык тексти кийинки окууга өткөрүлөт.
- Таза жарым жабуу: колдонуучу жолунун `shutdown`'у адегенде `close_notify` жөнөтүп, андан соон таштанды жазуу багытын жапты; каршы жаак жапкандан кийин окуу 0 кайтарат, кыскарган болсо `UnexpectedEof` билдирет.
- Ядро жылдыруу: `ktls` өзүнчөлүгү ядродогу `tls` модулүн автоматтык аныктайт, кол салыш-тугушулуу бүткөн жана калдык маалымат жок болгондо ядрого өтөт; ядро колдогон жок болсо жөнөкөй колдонуучу абалда калат.
- Аркасынан өткөрүүчү жетектөө: `TlsStream` `AsDriverSock`'ту өткөрөт, `hio_fs::send_file` түз TLS агымына жазууга мүмкүн.
- ALPN сөзгөшүү: `alpn_protocol` кол салыш-тугушулда тандалган колдонмо протоколун кайтарат; `h2` жана `http/1.1` бир байт белгинге сакталат, ядро жылдыргандан кийин да окууга болот.
- Толук эки багытуу бөлүү: `into_split_with` колдонуучунун берген замысы аркылуу тутумду окуу/жазуу эки жарыма бөлөт, эки жагы тең бирдей TLS абалын башташат, ар бир багыт бир ядро тосмосу, окуу жана жазуу бир убакта илгерилей алат.

## Ядро жылдыргандан кийинки мааниси

Жазуу коргоосу ядрого өткөрүлгөндөн кийин, колдонуучу абал эч бир TLS жазуусун талдоого баштаган жок, мындан үч айырмачылык пайда болот:

- Эгер ташуу `TLS_GET_RECORD_TYPE` башкаруу билдирүүсүн (`recvmsg` cmsg) колдогон жок болсо, кол салыш-тугушулуудан кийинки башкаруу жазуулары (мисалы TLS 1.3 `NewSessionTicket`, `close_notify`) ядро окууларын `EIO` менен иштебей калтырат, ачык текст катары кайтарылбайт. Ядрого жылдырылган серверде каршы жаак жөнөкөй `recv`/`read` менен окуса, `send_tls13_tickets = 0` орноштурулушу керек.
- Ядро белсендүү `close_notify` жөнөтө албайт, жылдыргандан кийинки `shutdown` жөнөкөй TCP жарым жабууну гана аткарат.
- KeyUpdate жана сеанс билет кеши колдонуучу абал машинасы менен бирге бошотулат, жылдыргандан кийин сакталбайт.

## Модул түзүлүшү

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` жана абал машинасын жетектөө.
- `src/ktls.rs`: Трафик ачкычтарын `KtlsKey`'ге таза Rust конвертациясы, жана Linux ядродогу `tls` жогорку протокол аныктоо.
- `src/error.rs`: `TlsError` жана `io::Error`'го байланыштыруу.
- `examples/tls_echo.rs`: Кол салыш-тугушулуу, кайра жөнөтүү жана жабуунун толук демо.

## Колдонуу

Клиент `TlsConnector::connect` колдонот, сервер `TlsAcceptor::accept` колдонот. Экөө тең каалаган `TlsIo` иштеткен агымды кабыл алат жана бирдей `BufPool`'ду баштоого болот.

Ядро жылдырууну иштетүү үчүн, адегенде ачкыч чыгарууну ачыңыз, андан кийин Linux түшүүдө `ktls` өзүнчөлүгүн иштетиңиз:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls конфигурациясында `alpn_protocols` орноштургандан кийин, кол салыш-тугушулуу бүткөндө сөзгөшүү жыйынтыгын суроого болот:

```rust
let proto = tls.alpn_protocol();
```

## Окуу/жазууну бөлүү

Кол салыш-тугушулуу бүткөндө `TlsStream`'ду эки жарымга бөлүп, окуу жана жазуу өз алдынча илгерилей алат:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` жана бир гана `FnOnce(S) -> (R, W)` кабыл алат, ошондуктан TLS каткымы конкреттүү сокет типине көз каранды эмес, ташууну бөлүүчү каалаган замыс иштей алат.

Эки жарым TLS абалын жана эки багыттын бир ядро тосмосун башташат: крипто текст окуу жоктоку окуу тосмосун гана эейлет, жазуу жөнөтүү жоктоку жазуу тосмосун гана эейлет, бир учурда тармакты күткөндө экинчи учурда жөнөтүүгө болот. Ар бир жарым `is_ktls_offloaded`, `user_tls_size` жана `alpn_protocol` сунуштайт. Бөлгөндөн кийинки ALPN бир байт кеши менен жооп берет, `h2`, `http/1.1` башка протоколдор бөлүүдөн мурун гана `TlsStream` эсептейт.

Төмөндөгү толук иштөөчү мисал `examples/tls_echo.rs`'кө туура келет:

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
