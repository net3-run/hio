[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Qata TLS ya hio. Ew rasterî otomata bê-buffer a [rustls](https://docs.rs/rustls) dikişîne, li ser her herikek `AsyncReadRent + AsyncWriteRent`-ê karkirinê, û ne dîcar ji bo her girêdanekê buffer girtin/şandina 16 KB ya domdar hene.

Cîfret li blokê buffer poolê tê girtin û li cihê xwe ji rustls re tê berdan; nûvekirî rasterî li buffera bixwînerê tê nivîsîn; gava blok bi qerax be rasterî vedigere poolê. Girêdanên saxlemandina bêkar ti blokê buffer nagirin, otomata aliyê user nêzîkî 1.2 KB ye.

Li ser Linux dema taybetmendiya `ktls` were vekirin, gava destpêketinê qediya, kiltên girtin/şandin rasterî ji bo kernalê tên berdan: parastina tomaran di socketê de tê veguhastin, bîra TLS ya aliyê user dibe 0, û şandina bê-kopî wekî `send_file` rasterî li ser girêdaneke şifre-kirî dikare bixebite.

## Taybetmendiyên sereke

- Otomata bê-buffer: girêdan tenê rewşa rustls û tabloya kiltan diparêze, buffer du-alî ya tomaran a mezin-dibe tune.
- Bikaranîna sifir dema bêkar: pincika cîfretê (`rx_buf`) û nûvekirî ya biqetandî (`PlainBuf`) du blokan in yên serbixwe yên li gorî daxwazê, gava her yek vala bibe an bêkar be rasterî vedigere `BufPool`ê, `live_block_cnt` dibe 0; pincika cîfretê ji 4 KB ve li gorî daxwazê mezin dibe.
- Girtin/vekirina herêmî ya asteya tomaran: her girtin/vekirin li ser tomarêkê karkirinê, bufferên mezin bi xwe dikanin, bermayî nûvekirî ya bufferên biçûk heta girtina pêşî dereng dibe.
- Nîv-girtina paş: `shutdown` ya riya aliyê user pêşî `close_notify` dişîne paşî aliyê nivîsandina binê digire; piştî ku aliya din bigire, girtin 0 vedigere, gava qut bike `UnexpectedEof` nîşan dide.
- Valakirina kernalê: di taybetmendiya `ktls` de bi xwe modula `tls` ya kernalê digerin, gava destpêketinê qediya û daneyên bermayî tunebûnê dora kernalê vedigere; heke kernal piştgirî nade, rasterî li aliyê user dimîne.
- Rêvebera derbas-kirinê: `TlsStream` `AsDriverSock`-ê derbas dike, `hio_fs::send_file` rasterî li ser herika TLS dikare binivîse.
- Kêmkirina ALPN: `alpn_protocol` protokola application a ku di destpêketinê de hatiye hilbijartin vedigere; `h2` û `http/1.1` wekî nîşana ye-heyetê tên parastin, piştî valakirina kernalê jî dikarin bên xwendin.
- Parvekirina du-alî ya temam: `into_split_with` li gorî closure a ku bixwîner dide, girêdanê dibe nîv-girtin û nîv-vekirin, her du aliyan heman rewşa TLS parve dikin, ji bo her aliyekî kilideke yek-kernekî ye, girtin û nivîsandin dikarin wekî hev pêşve biçin.

## Wateya piştî valakirina kernalê

Piştî ku parastina tomaran ji bo kernalê hate berdan, aliyê user tu tomarka TLS-ê nadin şirovekirin, ji vir sê cuda bûn derdikevin:

- Heke derbasbûn piştgiriya peyamên kontrolê yên `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg) nade, tomarên kontrolê piştî destpêketinê (wek TLS 1.3 `NewSessionTicket`, `close_notify`) girtina kernalê bi `EIO` serkeftinê nagihîjin, ne wekî nûvekirî vedigerin. Heke server piştî valakirinê aliya din bi `recv`/`read` ya normal bixwîne, divê `send_tls13_tickets = 0` were danîn.
- Kernal nikare bi xwe `close_notify` bide şandin, `shutdown` piştî valakirinê tenê nîv-girtina TCP dike.
- KeyUpdate û cachea biletên seansê bi otomata aliyê user re hevpar tên berdan, piştî valakirinê nayên parêzîn.

## Pêkhateya modulê

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` û rêvebera otomat.
- `src/ktls.rs`: Veguherîna paqî a Rust ji kiltên herikînê bo `KtlsKey`, û dîtina protokola aliyê jor a `tls` ya kernala Linux.
- `src/error.rs`: `TlsError` û veguherîna wê bo `io::Error`.
- `examples/tls_echo.rs`: Demostrasyona temam a destpêketinê, paşvedanê û girtinê.

## Bikaranîn

Klîyent `TlsConnector::connect`-ê bikar tîne, server `TlsAcceptor::accept`-ê bikar tîne. Her du jî her herikek a ku `TlsIo` pêk tîne qebûl dikin, û dikarin heman `BufPool` parve bikin.

Ji bo valakirina kernalê, pêşî derxistina kiltan veke, paşî di çêkirina Linux de taybetmendiya `ktls` bike:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Piştî ku `alpn_protocols` di ayarên rustls de hatin danîn, gava destpêketinê qediya, encamên kirinê dikarin bên pirsîn:

```rust
let proto = tls.alpn_protocol();
```

## Parvekirina girtin/vekirinê

Piştî destpêketinê dikare `TlsStream` bide parvekirin du nîv, girtin û nivîsandin bi xwe pêşve biçin:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tenê yek `FnOnce(S) -> (R, W)` qebûl dike, ji ber vê yekê qata TLS ji cureyê socketê diyar bi nav neteng e, her closure ku derbasbûnê parçe dike dikare were bikaranîn.

Her du nîv rewşa TLS û kilidên yek-kernekî ji bo her du aliyan parve dikin: girtina cîfretê tenê kilida girtinê digire, şandina tomarê tenê kilida nivîsandinê digire, gava yek alî li torê çavekiriye aliya din dîsa dikare bide şandin. Her nîv `is_ktls_offloaded`, `user_tls_size` û `alpn_protocol` dide. ALPN ya parçeyê bi cachea ye-heyetê bersiv dide, protokolên ji derveyî `h2` û `http/1.1` tenê berî parvekirinê ji hûra `TlsStream` tên ragihandin.

Nerînawên temam ên ku dikarin bixebitin li jêr li gorî `examples/tls_echo.rs` ne:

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
