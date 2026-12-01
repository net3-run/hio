[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Рівень TLS hio. Він безпосередньо керує безбуферним скінченним автоматом [rustls](https://docs.rs/rustls), працює поверх будь-якого потоку `AsyncReadRent + AsyncWriteRent` і більше не утримує для кожного з’єднання постійні буфери приймання й передавання розміром 16 КБ.

Шифротекст зчитується в блок пулу буферів і безпосередньо в ньому передається rustls для обробки, а розшифрований відкритий текст записується просто в буфер викликача; щойно блок вичерпано, його негайно повертають до пулу. З’єднання, що простоюють у режимі підтримки активності, не займають жодного блоку буфера, а автомат у просторі користувача займає близько 1,2 КБ.

У Linux після ввімкнення можливості `ktls` одразу після завершення рукостискання ключі приймання й передавання передаються ядру: захист записів переноситься в сокет, пам’ять TLS у просторі користувача зменшується до 0, а механізми надсилання з нульовим копіюванням, як-от `send_file`, можуть працювати безпосередньо із зашифрованим з’єднанням.

## Основні особливості

- Безбуферний скінченний автомат: з’єднання зберігає лише стан і таблиці ключів rustls, без подвійних буферів записів, що можуть збільшуватися.
- Нульове споживання під час простою: вікно шифротексту (`rx_buf`) і тимчасовий буфер відкритого тексту (`PlainBuf`) — два незалежні блоки, що виділяються за потреби; кожен негайно повертається до `BufPool`, щойно спорожніє або стане неактивним, а `live_block_cnt` повертається до 0; вікно шифротексту починається з 4 КБ і зростає за потреби.
- Потокове читання й запис на рівні записів: одна операція читання або запису обробляє один запис, великі буфери автоматично сегментуються, а залишок відкритого тексту, що не вмістився в малий буфер, тимчасово зберігається до наступного читання.
- Коректне напівзакриття: у шляху простору користувача `shutdown` спочатку надсилає `close_notify`, а потім закриває напрямок запису базового потоку; після закриття протилежною стороною читання повертає 0, а в разі усічення виникає помилка `UnexpectedEof`.
- Вивантаження в ядро: з можливістю `ktls` автоматично виявляється модуль ядра `tls`; перехід до ядра відбувається після завершення рукостискання та за відсутності залишкових даних; якщо ядро цього не підтримує, обробка безшовно лишається в просторі користувача.
- Прозорий доступ до драйвера: `TlsStream` делегує `AsDriverSock`, тож `hio_fs::send_file` можна безпосередньо застосовувати до потоку TLS.
- Узгодження ALPN: `alpn_protocol` повертає прикладний протокол, вибраний під час рукостискання; `h2` і `http/1.1` зберігаються в однобайтовому маркері, який залишається доступним для зчитування й після вивантаження в ядро.
- Розділення повного дуплексу: `into_split_with` за допомогою замикання, наданого викликачем, розділяє з’єднання на частини для читання й запису; обидві сторони спільно використовують один стан TLS, кожен напрямок має власне одноядерне блокування, тож читання й запис можуть виконуватися одночасно.

## Семантика після вивантаження в ядро

Після передачі захисту записів ядру простір користувача більше не розбирає жодних записів TLS, через що виникають три відмінності:

- Якщо транспорт не підтримує керівне повідомлення `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), контрольні записи після рукостискання (як-от TLS 1.3 `NewSessionTicket`, `close_notify`) спричинятимуть помилку `EIO` під час читання ядром замість повернення у вигляді відкритого тексту. На сервері після вивантаження, якщо протилежна сторона використовує для читання звичайні `recv`/`read`, слід установити `send_tls13_tickets = 0`.
- Ядро не може самостійно надіслати `close_notify`, тому після вивантаження `shutdown` лише виконує напівзакриття TCP.
- KeyUpdate і кеш сеансових квитків звільняються разом з автоматом у просторі користувача й після вивантаження більше не підтримуються.

## Структура модулів

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` і драйвер скінченного автомату.
- `src/ktls.rs`: перетворення ключів трафіку в `KtlsKey`, реалізоване виключно на Rust, а також виявлення протоколу верхнього рівня `tls` у ядрі Linux.
- `src/error.rs`: `TlsError` і його відображення в `io::Error`.
- `examples/tls_echo.rs`: повний приклад рукостискання, ехообміну та закриття.

## Використання

Клієнт використовує `TlsConnector::connect`, сервер — `TlsAcceptor::accept`. Обидва приймають будь-який потік, що реалізує `TlsIo`, і можуть спільно використовувати один `BufPool`.

Щоб увімкнути вивантаження в ядро, спершу ввімкніть вилучення ключів, а потім активуйте можливість `ktls` у збірці для Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Після налаштування `alpn_protocols` у конфігурації rustls результат узгодження можна перевірити одразу після завершення рукостискання:

```rust
let proto = tls.alpn_protocol();
```

## Розділення читання й запису

Після завершення рукостискання `TlsStream` можна розділити на дві половини, щоб читання й запис виконувалися незалежно:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` приймає лише один `FnOnce(S) -> (R, W)`, тому рівень TLS не залежить від конкретного типу сокета, і можна використовувати будь-яке замикання, здатне розділити транспорт.

Обидві половини спільно використовують стан TLS і одноядерні блокування для двох напрямків: читання шифротексту утримує лише блокування читання, надсилання записів — лише блокування запису, тож поки одна сторона чекає на мережу, інша все ще може надсилати. Кожна половина надає `is_ktls_offloaded`, `user_tls_size` та `alpn_protocol`. Після розділення відповідь про ALPN надається з однобайтового кешу; протоколи, відмінні від `h2` і `http/1.1`, повідомляє лише `TlsStream` до розділення.

Нижче наведено повний робочий приклад, що відповідає `examples/tls_echo.rs`:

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
