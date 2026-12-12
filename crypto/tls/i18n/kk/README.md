[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ның TLS қабаты. Ол [rustls](https://docs.rs/rustls) кітапханасының буферсіз күй автоматын тікелей басқарады және кез келген `AsyncReadRent + AsyncWriteRent` ағынының үстінде жұмыс істейді; енді әрбір қосылым үшін тұрақты 16 КБ қабылдау/жіберу буфері ұсталмайды.

Шифрланған мәтін буфер пулының бір блогына оқылғаннан кейін сол буфердің ішінде rustls-ке өңдеуге беріледі, дешифрленген ашық мәтін тікелей шақырушының буферіне жазылады; блок толық пайдаланылған сәтте дереу пулға қайтарылады. Бос тұрған keep-alive қосылымдары ешқандай буфер блогын ұстамайды, ал пайдаланушы кеңістігіндегі күй автоматы шамамен 1,2 КБ жад алады.

Linux-та `ktls` мүмкіндігін қосқаннан кейін қол алысу аяқталған сәтте қабылдау мен жіберу кілттері ядроға беріледі: жазбаларды қорғау сокетке көшіріледі, пайдаланушы кеңістігіндегі TLS жады 0-ге дейін азаяды, ал `send_file` сияқты нөлдік көшіру жібергіштері шифрланған қосылымға тікелей қолданыла алады.

## Негізгі ерекшеліктер

- Буферсіз күй автоматы: қосылым тек rustls күйі мен кілт кестесін сақтайды, жазбаларға арналған ұлғая алатын қосарлы буфер болмайды.
- Бос күйде нөлдік жад ұстау: шифрланған мәтін терезесі (`rx_buf`) мен уақытша сақталатын ашық мәтін (`PlainBuf`) — қажет кезінде жеке бөлінетін екі тәуелсіз блок; әрқайсысы босағанда немесе пайдаланылмай қалғанда дереу `BufPool`-ға қайтарылады, `live_block_cnt` қайтадан 0-ге түседі; шифрланған мәтін терезесі 4 КБ-тан бастап қажетіне қарай ұлғаяды.
- Жазба деңгейіндегі ағынды оқу-жазу: бір оқу немесе жазу операциясы бір жазбаны өңдейді, үлкен буферлер автоматты түрде бөлінеді, ал кіші буферге сыймаған ашық мәтіннің қалдығы келесі оқуға дейін уақытша сақталады.
- Дұрыс жартылай жабу: пайдаланушы кеңістігіндегі жолдағы `shutdown` алдымен `close_notify` жібереді, содан кейін төменгі деңгейдегі жазу бағытын жабады; қарсы жақ жабылғаннан кейін оқу операциясы 0 қайтарады, ал деректер кесіліп қалса `UnexpectedEof` қатесі хабарланады.
- Ядроға өткізу: `ktls` мүмкіндігі ядроның `tls` модулін автоматты түрде анықтайды; қол алысу аяқталып, қалдық деректер қалмаған кезде ядроға ауысады; ядро қолдамаса, еш өзгеріссіз пайдаланушы кеңістігінде жұмыс істей береді.
- Драйверді тікелей беру: `TlsStream` `AsDriverSock` интерфейсін әрі қарай береді, сондықтан `hio_fs::send_file` TLS ағынына тікелей жаза алады.
- ALPN келіссөзі: `alpn_protocol` қол алысу барысында таңдалған қолданба протоколын қайтарады; `h2` және `http/1.1` бір байттық белгі ретінде сақталады, сондықтан ядроға өткізгеннен кейін де оларды оқуға болады.
- Толық дуплексті бөлу: `into_split_with` шақырушы ұсынған closure арқылы қосылымды оқу және жазу жартыларына бөледі, екі жарты да бір TLS күйін бөліседі, әр бағытта бір ядролық қақпа болады, сондықтан оқу мен жазу қатар орындала алады.

## Ядроға өткізгеннен кейінгі семантика

Жазбаларды қорғау ядроға берілгеннен кейін пайдаланушы кеңістігі ешқандай TLS жазбасын талдамайды, нәтижесінде үш айырмашылық пайда болады:

- Егер тасымал `TLS_GET_RECORD_TYPE` басқару хабарламасын (`recvmsg` cmsg) қолдамаса, қол алысудан кейінгі басқару жазбалары (мысалы, TLS 1.3 `NewSessionTicket`, `close_notify`) ядродағы оқу операциясының оларды ашық мәтін ретінде қайтарудың орнына `EIO` қатесімен аяқталуына әкеледі. Ядроға өткізілген серверде қарсы жақ деректерді қарапайым `recv`/`read` арқылы оқитын болса, `send_tls13_tickets = 0` мәнін орнату керек.
- Ядро `close_notify` хабарламасын өздігінен жібере алмайды, сондықтан ядроға өткізгеннен кейінгі `shutdown` тек TCP жартылай жабуын орындайды.
- KeyUpdate пен сеанс билеттерінің кэші пайдаланушы кеңістігіндегі күй автоматымен бірге босатылады, ядроға өткізгеннен кейін олар енді ұсталмайды.

## Модуль құрылымы

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` және күй автоматының драйвері.
- `src/ktls.rs`: трафик кілттерін `KtlsKey` түріне таза Rust арқылы түрлендіру және Linux ядросындағы `tls` жоғарғы деңгейлі протоколын анықтау.
- `src/error.rs`: `TlsError` және оны `io::Error` түріне сәйкестендіру.
- `examples/tls_echo.rs`: қол алысуды, эхо мен жабуды толық көрсететін мысал.

## Пайдалану

Клиент `TlsConnector::connect`, ал сервер `TlsAcceptor::accept` әдісін пайдаланады. Екеуі де `TlsIo` интерфейсін іске асыратын кез келген ағынды қабылдайды және бір `BufPool` нысанын ортақ пайдалана алады.

Ядроға өткізуді қосу үшін алдымен кілттерді шығарып алу мүмкіндігін қосыңыз, содан кейін Linux-қа арналған құрастыруда `ktls` мүмкіндігін іске қосыңыз:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls конфигурациясында `alpn_protocols` параметрін орнатқаннан кейін қол алысу аяқталған сәтте келісім нәтижесін сұрауға болады:

```rust
let proto = tls.alpn_protocol();
```

## Оқу мен жазуды бөлу

Қол алысу аяқталғаннан кейін `TlsStream` ағынын екі жартыға бөліп, оқу мен жазу жұмыстарын жеке-жеке жүргізуге болады:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` тек бір `FnOnce(S) -> (R, W)` қабылдайды, сондықтан TLS қабаты нақты сокет түріне тәуелді емес; тасымалды бөле алатын кез келген closure де қолданыла алады.

Екі жарты да TLS күйін және екі бағыттың бір ядролық қақпаларын бөліседі: шифрланған мәтінді оқу тек оқу қақпасын иеленеді, жазбаларды жіберу тек жазу қақпасын иеленеді; бір жақ желіні күтіп тұрғанда екінші жақ жіберуді жалғастыра алады. Әр жарты `is_ktls_offloaded`, `user_tls_size` және `alpn_protocol` әдістерін ұсынады. Бөлінгеннен кейінгі ALPN сұрауына бір байттық кэштегі мән арқылы жауап беріледі; `h2`, `http/1.1` протоколдарынан басқалары туралы бөлуге дейін тек `TlsStream` хабарлайды.

Төмендегі толық әрі орындалатын мысал `examples/tls_echo.rs` файлына сәйкес келеді:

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
