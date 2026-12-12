[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

La TLS-havo de hio. Ĝi rekte stiras la nebufratan ŝtatmaŝinon de [rustls](https://docs.rs/rustls), funkciante super ajna `AsyncReadRent + AsyncWriteRent` fluo, sen plu loĝigi 16 KB en-/elbufrerojn por ĉiu konekto.

Post la legado de cifrita teksto en blokon de la bufrera poŝo, ĝi estas proksime transdonita al rustls por pritrataĵo; la klara teksto estas ree skribita en la bufreron de la alvokanto; kiam bloko estas eluzita, ĝi tuj estas restigita en la poŝon. Inaktiva konekto kun konservo ne okupas iujn bufrerojn; la uzanta ŝtatmaŝino estas proksimume 1.2 KB.

Sur Linux, kiam la funkcio `ktls` estas aktivigita, post la kompleto de la saluta procezo la en- kaj elsenda ŝlosiloj estas transdonitaj al la kernelo: la rekorda protekto estas metita en la ŝukon, la uzanta TLS-memoro falas al 0, kaj nulkopiuj sendiloj kiel `send_file` povas reage al la cifrita konekto.

## Ecaj trajtoj

- Nebufrata ŝtatmaŝino: la konekto tenas nur la ŝtatkonon kaj ŝlosilotablon de rustls, sen iujkreskaj duobaj bufreroj por registroj.
- Inaktiva nulokupado: la cifrita fenestro (`rx_buf`) kaj la provizora klara teksto (`PlainBuf`) estas du sendependaj laŭbezonaj blokoj; kiam iu el ili estas malplenigita aŭ inaktiva, ĝi tuj estas restigita en `BufPool`, kaj `live_block_cnt` revenas al 0; la cifrita fenestro kreskas laŭbezone de 4 KB.
- Rekordnivela flua legado kaj skribo: ĉiu legado aŭ skribo tratas unu rekordon; grandaj bufreroj estas aŭtomate divitaj, kaj la restanta klara teksto de malgrandaj bufreroj estas provizore konservita por la sekva legado.
- Neta duonfermito: la `shutdown` de la uzanta vojo unue sendas `close_notify`, poste fermas la grundan skribdirekton; post la fermito de la kontraŭa flanko, legado revenas 0, trunko raportas `UnexpectedEof`。
- Kerna forpelado: sub la funkcio `ktls`, la kerna `tls` modulo estas aŭtomate detektita; kiam la saluta procezo estas kompleta kaj estas neniu resta datumo, oni ŝanĝas al la kernelo; se la kernelo ne subtenas ĝin, oni senfrikse restas en uzanta spaco.
- Travida gvidilo: `TlsStream` antaŭenpasas `AsDriverSock`; `hio_fs::send_file` povas ree skribi direktre sur la TLS-fluo.
- ALPN-negociado: `alpn_protocol` revenas la aplikan protokolon elektitan dum la saluta procezo; `h2` kaj `http/1.1` estas konservitaj en unu-bita signo, kaj povas esti legitaj eĉ post kerna forpelado.
- Kompleta duondirekta divido: `into_split_with` laŭ la fermita funkcio provizita de la alvokanto dividas la konekton en leg- kaj skribduonojn; ambaŭ flankoj komumas la saman TLS-ŝtatkonon, unu spina ŝlosilo por ĉiu direkto, kaj legado kaj skribo povas samtempe antaŭeniri.

## Semantiko post kerna forpelado

Post la transdono de la rekorda protekto al la kernelo, uzanta spaco plu ne analizas iujn TLS-rekordojn, kaj rezultas tri malsamoj:

- Se la transporto ne subtenas `TLS_GET_RECORD_TYPE` kontrolajn mesaĝojn (`recvmsg` cmsg), kontrolaj registroj post la saluta procezo (kiel TLS 1.3 `NewSessionTicket`, `close_notify`) kaŭzos ke la kerna legado fiaskas per `EIO`, anstataŭ ol esti revenigitaj kiel klara teksto. Post forpelado, se la kontraŭa flanko uzas ordinaran `recv`/`read` por legi, oni devus instali `send_tls13_tickets = 0`。
- La kernelo ne povas aktive sendi `close_notify`; post forpelado, `shutdown` nur faras TCP-duonfermiton.
- KeyUpdate kaj sesia bileta kaŝmemoro estas liberigitaj kun la uzanta ŝtatmaŝino; post forpelado ili plu ne estas retenitaj.

## Modulara strukturo

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` kaj la ŝtatmaŝina gvidilo.
- `src/ktls.rs`: pura Rusta konverso de trafika ŝlosilo al `KtlsKey`, kaj detekto de la Linux-kerna `tls` superranda protokolo.
- `src/error.rs`: `TlsError` kaj ĝia mapo al `io::Error`.
- `examples/tls_echo.rs`: kompleta demonstrado de saluta procezo, retroeco kaj fermito.

## Uzado

La kliento uzas `TlsConnector::connect`, la servilo uzas `TlsAcceptor::accept`. Ambaŭ akceptas iujn fluaĵojn kiuj implementas `TlsIo`, kaj povas komumi saman `BufPool`.

Por ebligi kernan forpeladon, unue aktivigu ŝlosilan ekstrakon, poste en la Linuxa kompilo aktivigu la funkcion `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Post la instalo de `alpn_protocols` en la rustla konfiguro, post la fino de la saluta procezo oni povas demandi la negocitan rezulton:

```rust
let proto = tls.alpn_protocol();
```

## Divido de legado kaj skribo

Post la kompleto de la saluta procezo, `TlsStream` povas esti dividita en du duonojn, por ke legado kaj skribo antaŭeniru indie:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` akceptas nur unu `FnOnce(S) -> (R, W)`, do la TLS-havo ne dependas de specifa ŝuka tipo; iu ajn fermita funkcio kiu povas dividi la transporton taŭgas.

La du duonoj komumas TLS-ŝtatkonon kaj spinalokajn ŝlosilojn por ambaŭ direktoj: legado de cifrita teksto okupas nur la leg-ŝlosilon, sendado de registro okupas nur la skrib-ŝlosilon; kiam unu flanko atendas la reton, la alia plu povas sendi. Ĉiu duono provizas `is_ktls_offloaded`, `user_tls_size` kaj `alpn_protocol`. Post divido, ALPN estas responsita de unu-bita kaŝmemoro; protokoloj krom `h2` kaj `http/1.1` estas raportitaj nur antaŭ divido de `TlsStream`.

La sekva kompleta efunciebla ekzemplo korespondas al `examples/tls_echo.rs`:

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
