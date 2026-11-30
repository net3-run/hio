[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Қабати TLS-и hio. Он бевосита машинаи ҳолати бебуфферии [rustls](https://docs.rs/rustls)-ро ҳаракат медиҳад, дар болои ҳар равони `AsyncReadRent + AsyncWriteRent` кор мекунад ва дигар барои ҳар пайваст 16 KB буфферҳои доимии ифтиёр ва расиданро нигоҳ надорад.

Матни шифоршуда ба як блоки пули буфферҳо мебарояд ва дар ҷой ба rustls супорда мешавад; матни равшани декодшуда бевосита ба буффери даъномаанда навишта мешавад; блок, баъди истифодаи пурра, фавран ба пул бармегардад. Пайвастҳои ором бо нигоҳдошт ҳеҷ блоки буфферро ишғол намекунанд; ҳаҷми ҳолати машинаи фазои корбар тақрибан 1.2 KB аст.

Дар Linux, агар хусусияти `ktls` кушода шуда бошад, ҳангоми охир расидани дастдоштан калидҳои ифтиёр ва расидан ба ядро супорда мешаванд: ҳимояи сабдҳо ба сокет интиқол меёбад, хотираи TLS-и фазои корбар ба 0 кам мешавад ва фиравандаҳои бекопии монанд `send_file` мустақиман ба пайвастҳои шифоршуда таъсир мерасонанд.

## Хусусиятҳои асосӣ

- Машинаи ҳолати бебуферӣ: пайваст танҳо ҳолат ва ҷадвали калидҳои rustls-ро нигоҳ медорад ва ду буффери сабдҳои васеъшаванда надорад.
- Ишғоли сифрӣ дар ҳолати ором: растроки матни шифоршуда (`rx_buf`) ва матни равшани муваққатӣ (`PlainBuf`) ду блоки мустақили талаботӣ мебошанд; ҳар яке, ҳангози холӣ ё озод шудан, фавран ба `BufPool` бармегардад ва `live_block_cnt` ба 0 бармегардад; растроки матни шифоршуда аз 4 KB вобаста ба талабот афзуда меравад.
- Хондану навиштани ҷараёнӣ дар сатҳи сабдҳо: як амали хондану навиштан як сабдро кор мекунад, буфферҳои калон худогоҳона ба қитъаҳо ҷудо мешаванд ва қисми боқимондаи матни равшани буфферҳои хурд то қироати навбатӣ муваққатӣ нигоҳ дошта мешавад.
- Нимвастабудани тоза: `shutdown`-и роҳи фазои корбар аввал `close_notify` мефиравонад, сипас ҷонири навиштани заминаиро мебандад; баъди пӯшидани тарафи дигар қироат 0-ро бармегардонад, қатъшавӣ бо `UnexpectedEof` иттилоъ дода мешавад.
- Гузарондан ба ядро: дар хусусияти `ktls` модули `tls`-и ядро худогоҳона муайян карда мешавад; ҳангоми охир расидани дастдоштан ва набудани маълумоти боқимонда ба ядро мегузаронад; агар ядро дастгирӣ накунад, бе тағйирот дар фазои корбар мемонад.
- Гузаронии ҳайдат: `TlsStream` `AsDriverSock`-ро пеш мебарад ва `hio_fs::send_file` метавонад мустақиман ба ҷараёни TLS нависад.
- Музокирати ALPN: `alpn_protocol` протоколи иҷрорие, ки дар дастдоштан интихоб шудааст, бармегардонад; `h2` ва `http/1.1` ба як аломати байтӣ сурбонд мешаванд, пас аз гузарондан ба ядро ҳам қироат кардан мумкин аст.
- Ҷудосозии пурдухӯрӣ: `into_split_with` тибқи пӯшиш-функцияе, ки даъномаанда овардааст, пайвстро ба ду ним – хондан ва нависдан – ҷудо мекунад; ҳар ду тараф аз як ҳолати TLS баҳра мебаранд, ҳар самт як дарвозаи ядроянок дорад ва хондан бо нависдан ҳамзамон пеш мераванд.

## Маъно пас аз гузарондан ба ядро

Пас аз супоридани ҳимояи сабдҳо ба ядро, фазои корбар дигар ҳеҷ сабди TLS-ро таҳлил намекунад; аз ин се фарқ пайдо мешавад:

- Агар интиқол паёмҳои идорӣ (`recvmsg` cmsg)-и `TLS_GET_RECORD_TYPE`-ро дастгирӣ накунад, сабдҳои идорӣ-и пас аз дастдоштан (масалан `NewSessionTicket`-и TLS 1.3, `close_notify`) қироати ядро бо `EIO` бехатом мекунад, на ҳамчун матни равшон бармегардонад. Сервисе, ки ба ядро гузаштааст, агар тарафи дигар бо `recv`/`read`-и оддӣ хонад, бояд `send_tls13_tickets = 0`-ро танзим кунад.
- Ядро наметавонад `close_notify`-ро фаъол фиравонад; `shutdown` пас аз гузарондан танҳо нимвастабудани TCP-ро иҷро мекунад.
- KeyUpdate ва кашии тикетҳои сессия бо машинаи ҳолати фазои корбар якҷоя озод мешаванд ва пас аз гузарондан ба ядро дигар нигоҳ дошта намешаванд.

## Сохтори модулҳо

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ва ҳаракатдиҳии машинаи ҳолат.
- `src/ktls.rs`: табдили тозаи Rust-и калидҳои орошавӣ ба `KtlsKey` ва муайян кардани протоколи болоии `tls`-и ядрои Linux.
- `src/error.rs`: `TlsError` ва харитакунии он ба `io::Error`.
- `examples/tls_echo.rs`: намоиши пурраи дастдоштан, интиқоли аксӣ ва пӯшидан.

## Истифода

Мизоҷ `TlsConnector::connect`-ро истифода мекунад, хизматрасон `TlsAcceptor::accept`-ро. Ҳарду ҳар равоне, ки `TlsIo`-ро иҷро мекунад, қабул мекунанд ва метавонанд як `BufPool`-ро ишро кунанд.

Барои фаъол кардани гузарондан ба ядро, аввал истихроҷи калидро кушоед, сипас дар сохтори Linux хусусияти `ktls`-ро фаъол кунед:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Пас аз танзими `alpn_protocols` дар конфигуратсияи rustls, баъди охир расидани дастдоштан натиҷаи музокиратро пурсидан мумкин аст:

```rust
let proto = tls.alpn_protocol();
```

## Ҷудосозии хондан ва нависдан

Пас аз охир расидани дастдоштан `TlsStream`-ро метавон ба ду ним ҷудо кард, то хондан ва нависдан мустақилона пеш раванд:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` танҳо як `FnOnce(S) -> (R, W)` қабул мекунад, бинобар ин қабати TLS ба намуди мушаххоси сокет вобаста нест; ҳар пӯшиш-функцияе, ки интиқолро ҷудо кунад, мувофиқ аст.

Ҳар ду ним аз ҳолати TLS ва дарвозаҳои ядроянок барои ҳар ду самт баҳра мебаранд: хондани матни шифоршуда танҳо дарвозаи хонданро ишғол мекунад, фиравонидани сабд танҳо дарвозаи нависданро; ҳангоми интизории шабака аз як тараф, тарафи дигар ҳанӯз ҳам фиравонидан метавонад. Ҳар ним `is_ktls_offloaded`, `user_tls_size` ва `alpn_protocol`-ро пешниҳод мекунад. ALPN пас аз ҷудосозӣ бо як байти захира ҷавоб дода мешавад; протоколҳо ба ғайр аз `h2` ва `http/1.1` танҳо пеш аз ҷудосозӣ тавассути `TlsStream` иттилоъ дода мешаванд.

Намунаи пурра ва иҷроти зерин ба `examples/tls_echo.rs` мувофиқ аст:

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
