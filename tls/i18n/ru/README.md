[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-слой hio. Он напрямую управляет безбуферным конечным автоматом [rustls](https://docs.rs/rustls), работающим поверх любого потока `AsyncReadRent + AsyncWriteRent`, без постоянного выделения 16 КБ буферов ввода-вывода на каждое соединение.

Шифрованный текст, считанный в блок пула буферов, передаётся rustls для обработки на месте; расшифрованный открытый текст записывается непосредственно в буфер вызывающей стороны; как только блок исчерпан, он сразу возвращается в пул. Свободные keep-alive-соединения не занимают ни одного блока буферов, конечный автомат пользовательского режима занимает около 1,2 КБ.

На Linux при включении фичи `ktls` сразу после завершения рукопожатия ключи отправки и приёма передаются в ядро: защита записей переносится в сокет, TLS-память пользовательского режима снижается до 0, отправители без копирования, такие как `send_file`, могут напрямую работать с зашифрованным соединением.

## Ключевые особенности

- Безбуферный конечный автомат: соединение хранит только состояние и таблицу ключей rustls, без расширяемого двойного буфера записей.
- Нулевое占用 в режиме простоя: окно шифрованного текста (`rx_buf`) и временное хранилище открытого текста (`PlainBuf`) — два независимых блока, выделяемых по требованию; при опустошении или простоя каждом сразу возвращается в `BufPool`, `live_block_cnt` возвращается к 0; окно шифрованного текста растёт по требованию, начиная с 4 КБ.
- Поточное чтение/запись на уровне записей: одна операция чтения или записи обрабатывает одну запись, крупные буферы автоматически разбиваются, остаток открытого текста в мелких буферах временно хранится до следующего чтения.
- Чистое полузакрытие: `shutdown` в пользовательском режиме сначала отправляет `close_notify`, затем закрывает нижележащий канал записи; после закрытия стороной-соперником чтение возвращает 0, при усечении возникает `UnexpectedEof`.
- Разгрузка в ядро: при фиче `ktls` автоматически обнаруживается модуль `tls` ядра; после завершения рукопожатия при отсутствии остаточных данных происходит переключение на ядро; если ядро не поддерживает TLS — бесшовное оставление в пользовательском режиме.
- Прозрачная передача драйвера: `TlsStream` пересылает `AsDriverSock`, `hio_fs::send_file` может записывать непосредственно в TLS-поток.
- Переговоры ALPN: `alpn_protocol` возвращает протокол приложения, выбранный при рукопожатии; `h2` и `http/1.1` сохраняются в однобайтовом флаге, доступном для чтения даже после разгрузки в ядро.
- Полнодуплексное разделение: `into_split_with` с помощью замыкания, предоставленного вызывающей стороной, разделяет соединение на читающую и записывающую половины; обе стороны разделяют одно и то же TLS-состояние, каждое направление защищено одной однопоточной блокировкой, чтение и запись могут продвигаться одновременно.

## Семантика после разгрузки в ядро

После передачи защиты записей в ядро пользовательский режим больше не разбирает ни одну TLS-запись, что порождает три отличия:

- Если транспорт не поддерживает управляющие сообщения `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), управляющие записи после рукопожатия (например, `NewSessionTicket` TLS 1.3, `close_notify`) приведут к сбою чтения в ядре с `EIO`, а не к возврату как открытого текста. Для сервера после разгрузки, если противная сторона читает обычными `recv`/`read`, следует установить `send_tls13_tickets = 0`.
- Ядро не может самостоятельно отправить `close_notify`, `shutdown` после разгрузки выполняет только полузакрытие TCP.
- Кэш обновлений ключей (KeyUpdate) и билетов сессии освобождается вместе с конечным автоматом пользовательского режима и не поддерживается после разгрузки.

## Структура модулей

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и драйвер конечного автомата.
- `src/ktls.rs`: чисто-Rust-преобразование ключей трафика в `KtlsKey` и обнаружение протокола верхнего уровня `tls` ядра Linux.
- `src/error.rs`: `TlsError` и отображение в `io::Error`.
- `examples/tls_echo.rs`: полный пример рукопожатия, эха и закрытия.

## Использование

Клиент использует `TlsConnector::connect`, сервер — `TlsAcceptor::accept`. Оба принимают любой поток, реализующий `TlsIo`, и могут делить один и тот же `BufPool`.

Для включения разгрузки в ядро сначала активизируйте извлечение ключей, затем включите фичу `ktls` в Linux-сборке:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

После установки `alpn_protocols` в конфигурации rustls результат переговоров можно запросить по завершении рукопожатия:

```rust
let proto = tls.alpn_protocol();
```

## Разделение чтения и записи

После завершения рукопожатия `TlsStream` можно разделить на две половины, чтобы чтение и запись продвигались независимо:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` принимает только `FnOnce(S) -> (R, W)`, поэтому TLS-слой не зависит от конкретного типа сокета — подойдёт любое замыкание, способное разделить транспорт.

Обе половины разделяют TLS-состояние и однопоточные блокировки в двух направлениях: чтение шифрованного текста занимает только блокировку чтения, отправка записей — только блокировку записи; пока один конец ждёт сеть, другой может отправлять. Каждая половина предоставляет `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. ALPN после разделения отвечает однобайтовый кэш, протоколы, отличные от `h2` и `http/1.1`, отчитываются только через `TlsStream` до разделения.

Ниже приведён полный рабочий пример, соответствующий `examples/tls_echo.rs`:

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
