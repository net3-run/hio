[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ның TLS катламы. Ул [rustls](https://docs.rs/rustls)-ның буферлаштырылмаган халәт машинасын турыдан-туры йөртә, теләсә нинди `AsyncReadRent + AsyncWriteRent` агымы өстендә эшли һәм һәр тоташу өчен даими 16 KB кабул итү/җибәрү буферларын сакламый.

Шифрлы текст буферлар пулының блогына укылгач, ул шул ук урында эшкәртү өчен rustls-ка тапшырыла; дешифрланган ачык текст турыдан-туры чакыручының буферына языла. Блок тулысынча кулланылып беткәч, ул пулга кире кайтарыла. Бушта торган keep-alive тоташулар бер буфер блогын да биләми, ә кулланучы киңлегендәге халәт машинасы якынча 1.2 KB урын алып тора.

Linux-та `ktls` үзенчәлеген кабызгач, кул кысышу тәмамлану белән кабул итү һәм җибәрү ачкычлары ядрога тапшырыла: язмаларны яклау сокетка күчерелә, кулланучы киңлегендәге TLS хәтере 0-гә төшә, ә `send_file` кебек нуль күчермә белән эшләүче җибәрүчеләр шифрланган тоташуда турыдан-туры эшли ала.

## Төп үзенчәлекләр

- Буферлаштырылмаган халәт машинасы: тоташуда rustls-ның халәте һәм ачкычлар җадвәле генә саклана, үсә баручы язмаларның икеләтә буферы юк.
- Бушта торганда нуль тотыныш: шифрлы текст тәрәзәсе (`rx_buf`) һәм вакытлыча сакланган ачык текст (`PlainBuf`) — кирәк чакта аерым аерым бирелә торган ике бәйсез блок; һәрберсе бушатылганда яки кулланылмаганда шундуҡ `BufPool`-га кайтарыла, `live_block_cnt` кабат 0-гә төшә; шифрлы текст тәрәзәсе кирәк буенча 4 KB-тан үсә башлый.
- Язма дәрәҗәсендә агымлы уку/язу: бер уку яки язу операциясе бер язманы эшкәртә, зур буферлар автоматик рәвештә бүленә, кечкенә буфердан калган ачык текст киләсе укуга кадәр вакытлыча саклана.
- Чиста ярымябу: кулланучы киңлеге юлындагы `shutdown` башта `close_notify` җибәрә, аннары астагы язу юнәлешен яба; каршы як ябылгач, уку 0 кайтара, язма киселгән очракта исә `UnexpectedEof` хатасы бирелә.
- Ядрога күчерү: `ktls` үзенчәлеге ядрода `tls` модулен автоматик рәвештә ачыклый; кул кысышу тәмамланып, калдык мәгълүмат булмагач, ядрога күчә; ядро моны хупламаса, система сизелмичә кулланучы киңлегендә кала.
- Үтә күренмәле драйвер: `TlsStream` `AsDriverSock`-ны тапшыра, шуңа күрә `hio_fs::send_file` турыдан-туры TLS агымында эшли ала.
- ALPN килешүе: `alpn_protocol` кул кысышуда сайланган кушымта протоколын кайтара; `h2` һәм `http/1.1` бер байтлык билге рәвешендә саклана, ядрога күчерелгәннән соң да аларны укырга мөмкин.
- Тулы дуплекслы бүленү: `into_split_with` чакыручы биргән замыкание буенча тоташуны уку һәм язу өлешләренә бүлә; ике як та бер үк TLS халәтен уртак куллана, һәр юнәлешкә бер үтәкле капка туры килә, уку һәм язу параллель алга бара ала.

## Ядрога күчерелгәннән соңгы семантика

Язмаларны яклау ядрога тапшырылгач, кулланучы киңлеге бер TLS язмасын да анализламый, нәтиҗәдә өч аерма барлыкка килә:

- Тапшыру `TLS_GET_RECORD_TYPE` идарә итү хәбәрен (`recvmsg` cmsg) хупламаса, кул кысышудан соңгы идарә итү язмалары (мәсәлән, TLS 1.3 `NewSessionTicket`, `close_notify`) ядрода укуны `EIO` белән хатага төшерә, алар ачык текст итеп кайтарылмый. Ядрога күчерелгән серверның каршы ягы гади `recv`/`read` белән укый торган булса, `send_tls13_tickets = 0` куярга кирәк.
- Ядро `close_notify`-ны үз теләге белән җибәрә алмый, шуңа күрә ядрога күчерелгәннән соң `shutdown` бары тик TCP ярымябуын гына башкара.
- KeyUpdate һәм сессия билетлары кэшы кулланучы киңлегендәге халәт машинасы белән бергә азат ителә, ядрога күчерелгәннән соң алар тотылмый.

## Модульләр төзелеше

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` һәм халәт машинасы драйверы.
- `src/ktls.rs`: трафик ачкычларын саф Rust-та `KtlsKey`-га үзгәртү, шулай ук Linux ядросында `tls` югары дәрәҗәле протоколын ачыклау.
- `src/error.rs`: `TlsError` һәм аны `io::Error`-га чагыштыру.
- `examples/tls_echo.rs`: кул кысышуны, эхо җавабын һәм ябуны күрсәткән тулы өлге.

## Куллану

Клиент `TlsConnector::connect`, сервер `TlsAcceptor::accept` куллана. Икесе дә `TlsIo`-ны гамәлгә ашырган теләсә нинди агымны кабул итә һәм бер үк `BufPool`-ны уртак куллана ала.

Ядрога күчерүне кабызу өчен, башта ачкычларны чыгаруны кабызыгыз, аннары Linux җыелмасында `ktls` үзенчәлеген кабызыгыз:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls конфигурациясендә `alpn_protocols` көйләнгәч, кул кысышу тәмамлану белән килешү нәтиҗәсен сорарга мөмкин:

```rust
let proto = tls.alpn_protocol();
```

## Уку һәм язуны бүлу

Кул кысышу тәмамлангач, `TlsStream`-ны ике өлешкә бүлеп, уку һәм язуны аерым алга бардырырга мөмкин:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` бары тик бер `FnOnce(S) -> (R, W)` кабул итә, шуңа күрә TLS катламы конкрет сокет төренә бәйле булмый, транспортны бүлә алган теләсә нинди замыкание дә ярый.

Ике өлеш тә TLS халәтен һәм ике юнәлешнең бер үтәкле капкаларын уртак куллана: шифрлы текстны уку уку капкасын гына, язманы җибәрү язу капкасын гына биләй, бер як челтәрне көткәндә икенче як җибәрүне дәвам итә ала. Һәр өлештә `is_ktls_offloaded`, `user_tls_size` һәм `alpn_protocol` бар. Бүленгәннән соң ALPN сорауына бер байтлык кэш җавап бирә, ә `h2`, `http/1.1`-дән башка протоколлар турында бүленгәнче генә `TlsStream` хәбәр итә.

Түбәндәге тулысынча эшли торган өлге `examples/tls_echo.rs`-ка туры килә:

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
