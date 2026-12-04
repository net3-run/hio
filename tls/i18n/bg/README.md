[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS слойът на hio. Той директно задвижва небуферната машина на състояния на [rustls](https://docs.rs/rustls), действаща върху произволни потоци `AsyncReadRent + AsyncWriteRent`, без постоянно заделяни 16 KB приемно-изпращащи буфери за всяка връзка.

Шифртекстът се прочита в блок от буферния пул и се предава на rustls на място за обработка; декодираният открит текст се записва директно в буфера на извикващия; блокът се връща веднага в пула щом бъде изчерпан. Бездейни keep-alive връзки не заемат нито един буферен блок; потребителската машина на състояния е ~1.2 KB.

След активиране на функцията `ktls` в Linux, веднага щом ръкостискането завърши, изпращащите и приемащи ключове се предават на ядрото: защитата на записи се премества в сокета, потребителската TLS памет спада на 0, а нулево-копийни изпращачи като `send_file` могат да действат директно върху криптираната връзка.

## Основни характеристики

- Небуферна машина на състояния: връзката задържа само състоянието и таблицата с ключове на rustls, без разширяема двойна записна буфер.
- Нулево заемане при бездействие: прозорецът за шифртекст (`rx_buf`) и междинният открит текст (`PlainBuf`) са два независими блока, заделени по изискване; при изпразване или бездействие на всеки от тях се връща веднага в `BufPool`, `live_block_cnt` се връща към 0; прозорецът за шифртекст расте по изискване от 4 KB нагоре.
- Потоково четене и писане на ниво запис: всяка операция обработва един запис; големите буфери се разделят автоматично, а остатъчният открит текст в малки буфери се запазва за следващото четене.
- Чисто половинчато затваряне: `shutdown` в потребителския път първо изпраща `close_notify`, после затваря долната изпращаща посока; след като контрагентът затвори, четенето връща 0, а отрязване докладва `UnexpectedEof`.
- Преход в ядрото: при функцията `ktls` автоматично се открива ядреният модул `tls`; при завършено ръкостискане и липса на остатъчни данни се преминава към ядрото; при неподдръжка от ядрото се остава безпроблемно в потребителско пространство.
- Прозрачен драйвър: `TlsStream` препраща `AsDriverSock`, `hio_fs::send_file` може да пише директно върху TLS потока.
- ALPN преговори: `alpn_protocol` връща приложения протокол, избран по време на ръкостискането; `h2` и `http/1.1` се съхраняват в еднобайтов маркер, четим и след преход в ядрото.
- Пълнодуплексно разделение: `into_split_with` разделя връзката на читаща и пишеща половина според затварянето, предоставено от извикващия; двете страни споделят едно и също TLS състояние, всяка посока има едноядрова врата, четене и писане могат да напредват едновременно.

## Семантика след преход в ядрото

След като защитата на записи се предаде на ядрото, потребителското пространство вече не декодира нито една TLS записка, което води до три разлики:

- Ако предаването не поддържа управляващо съобщение `TLS_GET_RECORD_TYPE` (cmsg на `recvmsg`), контролни записи след ръкостискането (като TLS 1.3 `NewSessionTicket`, `close_notify`) ще накарат ядреното четене да се провали с `EIO`, а не да се върнат като открит текст. При преход в ядрото, ако контрагентът чете с обикновени `recv`/`read`, трябва да се зададе `send_tls13_tickets = 0`.
- Ядрото не може активно да изпрати `close_notify`; `shutdown` след преход извършва само TCP половинчато затваряне.
- Кашето за KeyUpdate и сесийни тикети се освобождава заедно с потребителската машина на състояния и вече не се поддържа след прехода.

## Модулна структура

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и задвижване на машината на състояния.
- `src/ktls.rs`: чисто Rust конвертиране на ключовете за трафик към `KtlsKey`, както и откриване на горния протокол на ядрения `tls` в Linux.
- `src/error.rs`: `TlsError` и картографирането към `io::Error`.
- `examples/tls_echo.rs`: пълна демонстрация на ръкостискане, echo и затваряне.

## Използване

Клиентът използва `TlsConnector::connect`, сървърът – `TlsAcceptor::accept`. И двата приемат произволен поток, имплементиращ `TlsIo`, и могат да споделят един и същ `BufPool`.

За да се активира преход в ядрото, първо се включва извличане на ключове, после се активира функцията `ktls` в Linux изграждането:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

След задаване на `alpn_protocols` в конфигурацията на rustls, при завършване на ръкостискането може да се запита резултатът от преговорите:

```rust
let proto = tls.alpn_protocol();
```

## Разделяне на четене и писане

След завършено ръкостискане `TlsStream` може да се раздели на две половини, за да напредват четене и писане независимо:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` приема само едно `FnOnce(S) -> (R, W)`, така че TLS слойът не зависи от конкретния тип сокет – всяко затваряне, способно да раздели предаването, е подходящо.

Двете половини споделят TLS състоянието и едноядровите врати за двете посоки: четенето на шифртекст заема само четящата врата, изпращането на записи – само пишещата врата; когато едната страна чака мрежата, другата може да изпраща. Всяка половина предоставя `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. ALPN след разделянето се отговаря от еднобайтов кеш; протоколи извън `h2` и `http/1.1` се докладват само преди разделянето от `TlsStream`.

Полният изпълним пример по-долу съответства на `examples/tls_echo.rs`:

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
