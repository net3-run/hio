[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-слой hio. Ён непасрэдна кіруе безбуферным станавым аўтаматам [rustls](https://docs.rs/rustls), працуе на любым патоку `AsyncReadRent + AsyncWriteRent` і больш не трымае рэзідэнтныя 16 KB буферы прыёму-адпраўкі для кожнага злучэння.

Шыфраваныя даныя, прачытаных у блок пула буфераў, адразу на месцы перадаюцца rustls для апрацоўкі; расшыфраваны звычайны тэкст напрамую запісваецца ў буфер выклікальніка. Блок, як толькі вычарпаецца, імгненна вяртаецца ў пул. Ідучы злучэнне з keep-alive не займае ніводнага блока буфера, станавы аўтамат карыстальніцкага ўзроўню каля 1.2 KB.

У Linux пры ўключэнні функцыянальнасці `ktls` ключы прыёму-адпраўкі адразу пасля завяршэння рукавітаня перадаюцца ядру: ахова запісаў пераносіцца ў сокэт, TLS-памылка карыстальніцкага ўзроўню скарачаецца да 0, нуль-капіравальныя адпраўнікі тыпу `send_file` могуць працаваць непасрэдна з зашыфраваным злучэннем.

## Асноўныя асаблівасці

- Безбуферны станавы аўтамат: злучэнне захоўвае толькі стан і табліцу ключоў rustls, без расціўшых двайных буфераў запісаў.
- Нулявое занясенне ў спакоі: шифраваное акно (`rx_buf`) і часовы звычайны тэкст (`PlainBuf`) — два незалежныя блоки, якія запытваюцца па патрабаванні; кожны з іх, як толькі апражніцца або перайдзе ў спакой, неадкладна вяртаецца ў `BufPool`, `live_block_cnt` вяртаецца да 0; шифраваное акно расце з 4 KB па патрэбе.
- Патыкавыя чытанне-запіс узроўнем запісаў: адно дзеянне чытання-запісу апрацоўвае адзін запіс, вялікія буферы разбіваюцца аўтаматычна, рэшткі звычайнага тэксту з малых буфераў захоўваюцца да наступнага чытання.
- Чыстае паўзакрыццё: `shutdown` на карыстальніцкім шляху спачатку адпраўляе `close_notify`, а потым закрывае ніжні пішучы кірунак; пасля закрыцця процібаку чытанне вяртае 0, абрэванне ж паведамляе `UnexpectedEof`.
- Перадача ў ядро: пры функцыянальнасці `ktls` аўтаматычна выяўляецца ядзерны модуль `tls`, пасля завяршэння рукавітаня і адсутнасці рэшткавых даных пераключаецца на ядро; калі ядро не падтрымлівае — безперашкодна застаецца на карыстальніцкім узроўні.
- Прасачвальны прываднік: `TlsStream` перадае `AsDriverSock`, `hio_fs::send_file` можа пісаць непасрэдна ў TLS-патоку.
- Пагадненне ALPN: `alpn_protocol` вяртае даведзены пры рукавітанні дапаможны пратакол; `h2` і `http/1.1` захоўваюцца ў аднабайтовым маркеры і чытаюцца нават пасля перадачы ў ядро.
- Паўнаправеннае раздзяленне: `into_split_with` па замыканні, дастаўленым выклікальнікам, дзеліць злучэнне на дзве паловы — чытанне і запіс; абедзве паловы раздзяляюць той жа TLS-стан, кожны кірунак мае адзін аднаядзерны затвор, чытанне і запіс могуць ісці адначасова.

## Семantyка пасля перадачы ў ядро

Пасля перадачы аховы запісаў у ядро карыстальніцкі ўзровень больш не разбірае ніводны TLS-запіс, што дае тры адрозненні:

- Калі перадача не падтрымлівае кантрольнае паведамленне `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), кантрольныя запісы пасля рукавітаня (напрыклад, TLS 1.3 `NewSessionTicket`, `close_notify`) змусяць ядзернае чытанне паграшыць `EIO`, замест таго каб вярнуць іх як звычайны тэкст. На серверы пасля перадачы ў ядро, калі процібака выкарыстоўвае звычайнае `recv`/`read`, неабходна задаць `send_tls13_tickets = 0`.
- Ядро не можа актыўна адправіць `close_notify`, `shutdown` пасля перадачы ў ядро робіць толькі TCP-паўзакрыццё.
- Кашы KeyUpdate і касцеляў сесійных білетаў вызваляецца разам са станавым аўтаматам карыстальніцкага ўзроўню, пасля перадачы ў ядро не падтрымліваецца.

## Структура модуляў

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` і прываднік станавога аўтамату.
- `src/ktls.rs`: чыстае Rust-пераўтварэнне ключоў патока ў `KtlsKey`, а таксама выяўленне верхняга пратакола `tls` ядра Linux.
- `src/error.rs`: `TlsError` і мапаванне ў `io::Error`.
- `examples/tls_echo.rs`: поўная дэманстрацыя рукавітаня, эха і закрыцця.

## Выкарыстанне

Кліент выкарыстоўвае `TlsConnector::connect`, сервер — `TlsAcceptor::accept`. Абодва прымаюць любы паток, які рэалізуе `TlsIo`, і могуць раздзяляць адно і тое ж `BufPool`.

Каб уключыць перадачу ў ядро, спачатку ўключыце выцягванне ключоў, потым ужыце функцыянальнасць `ktls` у зборцы для Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Пасля задавання `alpn_protocols` у канфігурацыі rustls па завяршэнні рукавітаня можна даведацца вынік пагаднення:

```rust
let proto = tls.alpn_protocol();
```

## Раздзяленне чытання і запісу

Пасля завяршэння рукавітаня можна раздзяліць `TlsStream` на дзве паловы, каб чытанне і запіс ішлі асобна:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` прымае толькі адно `FnOnce(S) -> (R, W)`, таму TLS-слой не залежыць ад канкрэтнага тыпу сокета — пасуе любое замыканне, якое ўмее раздзяліць перадачу.

Дзве паловы раздзяляюць TLS-стан і аднаядзерныя затворы для абодвух кірункаў: чытанне шифраваных даных займае толькі чытаючы затвор, адпраўка запісаў — толькі пішучы затвор, пакуль адна палова чакае сетку, другая можа працягваць адпраўляць. Кожная палова прадастаўляе `is_ktls_offloaded`, `user_tls_size` і `alpn_protocol`. ALPN пасля раздзялення адказваецца з аднабайтовага кэшу; пратаколы, адрозныя ад `h2` і `http/1.1`, паведамляюцца толькі `TlsStream` да раздзялення.

Наступны поўны запускаемы прыклад адпавядае `examples/tls_echo.rs`:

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
