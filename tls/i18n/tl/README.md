[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Ang TLS layer ng hio. Direktang pinapatakbo nito ang state machine na walang buffer ng [rustls](https://docs.rs/rustls), tumatakbo sa ibabaw ng anumang stream na `AsyncReadRent + AsyncWriteRent`, at hindi na may permanenteng 16 KB na buffer para sa pagtanggap at pagpapadala sa bawat koneksyon.

Pagkatapos basahin ang ciphertext sa isang block ng buffer pool, ipinapasa ito nang in-place sa rustls para iproseso; direktang isinusulat ang na-decrypt na plaintext sa buffer ng caller, at kapag nagamit na nang lubusan ang block, agad itong isinasauli sa pool. Walang ginagamit na buffer block ang mga idle keep-alive na koneksyon, at humigit-kumulang 1.2 KB ang user-space state machine.

Kapag pinagana ang `ktls` feature sa Linux, agad na ibinibigay sa kernel ang mga key para sa pagpapadala at pagtanggap pagkatapos ng handshake: inililipat sa socket ang record protection, bumababa sa 0 ang memorya ng TLS sa user space, at maaaring direktang gumana sa mga naka-encrypt na koneksyon ang mga zero-copy sender gaya ng `send_file`.

## Mga Pangunahing Tampok

- State machine na walang buffer: nagpapanatili lamang ang koneksyon ng state at key table ng rustls, at walang lumalaking double buffer para sa mga record.
- Walang ginagamit na buffer kapag idle: ang ciphertext window (`rx_buf`) at pansamantalang plaintext (`PlainBuf`) ay dalawang hiwalay na block na hinihingi ayon sa pangangailangan; kapag naubos ang laman ng bawat isa o naging idle ito, agad itong isinasauli sa `BufPool`, at bumabalik sa 0 ang `live_block_cnt`; nagsisimula sa 4 KB ang ciphertext window at lumalaki ayon sa pangangailangan.
- Streaming na pagbasa at pagsulat sa antas ng record: isang record ang pinoproseso sa bawat pagbasa o pagsulat, awtomatikong hinahati ang malalaking buffer, at pansamantalang iniimbak ang natitirang plaintext mula sa maliliit na buffer hanggang sa susunod na pagbasa.
- Malinis na half-close: sa user-space path, unang ipinapadala ng `shutdown` ang `close_notify` bago isara ang write direction ng pinagbabatayan; pagkatapos isara ng kabilang dulo, nagbabalik ng 0 ang pagbasa, samantalang kapag na-truncate ang koneksyon, nag-uulat ito ng `UnexpectedEof`.
- Offload sa kernel: kapag pinagana ang `ktls` feature, awtomatikong sinusuri kung may `tls` module ang kernel, at lumilipat sa kernel kapag tapos na ang handshake at walang natitirang data; kung hindi ito sinusuportahan ng kernel, walang putol na nananatili sa user space.
- Driver na pass-through: ifina-forward ng `TlsStream` ang `AsDriverSock`, kaya maaaring direktang gumana ang `hio_fs::send_file` sa TLS stream.
- Negosasyon ng ALPN: ibinabalik ng `alpn_protocol` ang application protocol na napili sa handshake; iniimbak ang `h2` at `http/1.1` bilang isang byte na marker, at mababasa pa rin ito pagkatapos ng kernel offload.
- Paghahati ng full-duplex: hinahati ng `into_split_with` ang koneksyon sa read at write halves ayon sa closure na ibinigay ng caller, magkabahagi ang magkabilang panig ng iisang TLS state, may isang single-core gate sa bawat direksiyon, at maaaring sabay na magpatuloy ang pagbasa at pagsulat.

## Semantika Pagkatapos ng Kernel Offload

Pagkatapos ipasa sa kernel ang record protection, hindi na nagpa-parse ang user space ng anumang TLS record, kaya may tatlong pagkakaiba:

- Kung hindi sinusuportahan ng transport ang `TLS_GET_RECORD_TYPE` control message (`recvmsg` cmsg), ang mga control record pagkatapos ng handshake (gaya ng TLS 1.3 `NewSessionTicket` at `close_notify`) ay magiging sanhi ng pagkabigo ng pagbasa ng kernel na may `EIO`, sa halip na maibalik bilang plaintext. Sa isang offloaded na server, kung ordinaryong `recv`/`read` ang ginagamit ng peer para bumasa, dapat itakda ang `send_tls13_tickets = 0`.
- Hindi kayang kusang magpadala ng kernel ng `close_notify`, kaya TCP half-close lamang ang ginagawa ng `shutdown` pagkatapos ng offload.
- Pinapalaya ang KeyUpdate at ang session ticket cache kasabay ng user-space state machine, at hindi na ang mga ito pinapanatili pagkatapos ng offload.

## Estruktura ng Module

- `src/stream.rs`: ang `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, at ang driver ng state machine.
- `src/ktls.rs`: purong Rust na conversion ng traffic key sa `KtlsKey`, at pagtukoy ng `tls` upper-layer protocol ng Linux kernel.
- `src/error.rs`: ang `TlsError` at ang pagmamapa nito sa `io::Error`.
- `examples/tls_echo.rs`: kumpletong demonstrasyon ng handshake, echo, at pagsasara.

## Paggamit

Gumagamit ang client ng `TlsConnector::connect`, at ang server naman ng `TlsAcceptor::accept`. Parehong tumatanggap ng anumang stream na nagpapatupad ng `TlsIo`, at maaaring magbahagi ng iisang `BufPool`.

Para paganahin ang kernel offload, buksan muna ang key extraction, at pagkatapos ay paganahin ang `ktls` feature sa build ng Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Pagkatapos itakda ang `alpn_protocols` sa configuration ng rustls, maaari nang i-query ang resulta ng negosasyon pagkatapos ng handshake:

```rust
let proto = tls.alpn_protocol();
```

## Paghahati ng Pagbasa at Pagsulat

Pagkatapos ng handshake, maaaring hatiin ang `TlsStream` sa dalawang bahagi upang magpatuloy nang hiwalay ang pagbasa at pagsulat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Tumatanggap lamang ang `into_split_with` ng isang `FnOnce(S) -> (R, W)`, kaya hindi umaasa ang TLS layer sa partikular na uri ng socket, at magagamit ang anumang closure na kayang hatiin ang transport.

Magkabahagi ang dalawang bahagi ng TLS state at ng mga single-core gate para sa dalawang direksiyon: ang pagbasa ng ciphertext ay gumagamit lamang ng read gate, ang pagpapadala ng mga record ay gumagamit lamang ng write gate, at habang naghihintay sa network ang isang panig, maaari pa ring magpadala ang kabilang panig. Nagbibigay ang bawat bahagi ng `is_ktls_offloaded`, `user_tls_size`, at `alpn_protocol`. Pagkatapos hatiin, sinasagot ang ALPN mula sa cache na isang byte; ang mga protocol maliban sa `h2` at `http/1.1` ay iniulat lamang ng `TlsStream` bago ang paghahati.

Ang sumusunod na kumpleto at mapapatakbong halimbawa ay tumutugma sa `examples/tls_echo.rs`:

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
