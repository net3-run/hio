[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-слојот на hio. Тој директно ја погонува небуферираната состојбена машина на [rustls](https://docs.rs/rustls), работи врз произволен `AsyncReadRent + AsyncWriteRent` тек и повеќе не задржува постојани приемни и преносни бафери од 16 KB за секоја врска.

Шифрираниот текст, откако ќе се прочита во блок од базенот на бафери, му се предава на rustls за обработка на истото место, а дешифрираниот обичен текст се запишува директно во баферот на повикувачот; штом блокот ќе се потроши, веднаш се враќа во базенот. Врските во мирување што се одржуваат активни не зафаќаат ниту еден блок од баферите, а состојбената машина во корисничкиот простор зафаќа околу 1,2 KB.

На Linux, по овозможувањето на карактеристиката `ktls`, веднаш по завршувањето на ракувањето клучевите за прием и пренос му се предаваат на јадрото: заштитата на записите се преселува во сокетот, меморијата за TLS во корисничкиот простор паѓа на 0, а праќачите со нулто копирање, како `send_file`, можат директно да дејствуваат врз шифрираната врска.

## Основни карактеристики

- Небуферирана состојбена машина: врската ги задржува само состојбата и табелата со клучеви на rustls, без двојно баферирање на записи што може да расте.
- Нулта зафатнина во мирување: прозорецот за шифриран текст (`rx_buf`) и привремено складираниот обичен текст (`PlainBuf`) се два независни блока што се издвојуваат по потреба; секој веднаш се враќа во `BufPool` кога ќе се испразни или стане неактивен, а `live_block_cnt` повторно станува 0; прозорецот за шифриран текст започнува од 4 KB и расте според потребите.
- Тековно читање и запишување на ниво на запис: секое читање или запишување обработува еден запис, големите бафери автоматски се делат, а преостанатиот обичен текст од малите бафери се чува привремено до следното читање.
- Чисто полузатворање: `shutdown` во патеката во корисничкиот простор прво испраќа `close_notify`, а потоа ја затвора насоката за запишување на основниот слој; по затворањето од спротивната страна, читањето враќа 0, а отсечувањето се пријавува како `UnexpectedEof`.
- Префрлање во јадрото: со карактеристиката `ktls` автоматски се открива модулот `tls` на јадрото и се преминува во јадрото кога ќе заврши ракувањето и нема преостанати податоци; ако јадрото не ја поддржува таа можност, работата неприметно продолжува во корисничкиот простор.
- Транспарентен драјвер: `TlsStream` го препраќа `AsDriverSock`, па `hio_fs::send_file` може директно да запишува врз TLS-текот.
- Нагодување на ALPN: `alpn_protocol` го враќа апликацискиот протокол избран при ракувањето; `h2` и `http/1.1` се чуваат како ознака од еден бајт, што може да се прочита и по префрлањето во јадрото.
- Поделба на полн дуплекс: `into_split_with` ја дели врската на половини за читање и запишување со затворањето што го дава повикувачот; двете страни ја споделуваат истата TLS-состојба, секоја насока има по една еднојадрена порта, а читањето и запишувањето можат да напредуваат истовремено.

## Семантика по префрлањето во јадрото

Откако заштитата на записите ќе му биде предадена на јадрото, корисничкиот простор повеќе не анализира ниту еден TLS-запис, од што произлегуваат три разлики:

- Ако преносот не ја поддржува контролната порака `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), контролните записи по ракувањето (како `NewSessionTicket` и `close_notify` кај TLS 1.3) ќе предизвикаат читањето од јадрото да заврши неуспешно со `EIO`, наместо да се вратат како обичен текст. Ако на серверот по префрлањето спротивната страна чита со обичен `recv`/`read`, треба да се постави `send_tls13_tickets = 0`.
- Јадрото не може самоиницијативно да испрати `close_notify`, па `shutdown` по префрлањето извршува само TCP-полузатворање.
- Заедно со состојбената машина во корисничкиот простор се ослободуваат и KeyUpdate и кешот на сесиски билети, а по префрлањето повеќе не се одржуваат.

## Структура на модулите

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и драјверот на состојбената машина.
- `src/ktls.rs`: преобразување на клучевите за сообраќај во `KtlsKey`, имплементирано во чист Rust, како и откривање на протоколот од повисок слој `tls` на јадрото на Linux.
- `src/error.rs`: `TlsError` и пресликувањето кон `io::Error`.
- `examples/tls_echo.rs`: целосна демонстрација на ракувањето, ехо-враќањето и затворањето.

## Употреба

Клиентот користи `TlsConnector::connect`, а серверот `TlsAcceptor::accept`. И двете примаат произволен тек што имплементира `TlsIo` и можат да го споделуваат истиот `BufPool`.

За да овозможите префрлање во јадрото, прво вклучете го извлекувањето клучеви, а потоа овозможете ја карактеристиката `ktls` при компајлирањето за Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Откако ќе ги поставите `alpn_protocols` во конфигурацијата на rustls, по завршувањето на ракувањето веднаш можете да го добиете резултатот од нагодувањето:

```rust
let proto = tls.alpn_protocol();
```

## Поделба на читањето и запишувањето

По завршувањето на ракувањето, `TlsStream` може да се подели на две половини, за читањето и запишувањето да напредуваат независно:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` прима само едно `FnOnce(S) -> (R, W)`, затоа TLS-слојот не зависи од конкретниот тип на сокет, а може да се користи секое затворање што може да го подели преносот.

Двете половини ја споделуваат TLS-состојбата и еднојадрените порти за двете насоки: читањето шифриран текст ја зафаќа само портата за читање, испраќањето записи ја зафаќа само портата за запишување, а додека едната страна ја чека мрежата, другата сè уште може да испраќа. Секоја половина нуди `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. По поделбата, одговорот за ALPN се дава од кеш од еден бајт, а протоколите освен `h2` и `http/1.1` ги пријавува само `TlsStream` пред поделбата.

Следниот целосен пример што може да се изврши соодветствува на `examples/tls_echo.rs`:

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
