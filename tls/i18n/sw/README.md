[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Sehemu ya TLS ya hio. Inaendesha moja kwa moja mashine ya hali ya [rustls](https://docs.rs/rustls) isio na kiti cha kumbukumbu, inayoshuka juu ya mtiririko wowote wa `AsyncReadRent + AsyncWriteRent`, na isiyo tena kudhibitisha kiti cha kumbukumbu cha kutuma na kupokea cha KB 16 kwa kila muunganisho.

Data ya lishe inasomwa ndani ya kiti cha kumbukumbu cha kituo kisha inahabishwa mara moja kwa rustls ili ifanye kazi; data tulivu iliyofunguliwa inandikwa moja kwa moja kwenye kiti cha kumbukumbu cha mteja; kiti cha kumbukumbu kilichotumika kinarejeshwa mara moja kwenye kituo. Muunganisho uliosimama haujiwezi kutumia kiti cha kumbukumbu chochote; mashine ya hali ya mstari wa mtewa ni takribani KB 1.2.

Kwenye Linux, baada ya kufungua sifa ya `ktls`, mshtirika ukiisha sasa hivi mfululuo wa msaliti wa kutuma na kupokea unahabishwa kwa kiini: ulinzi wa rekodi husimuliwa kwenye soketi, kumbukumbu ya TLS ya mstari wa mtewa hupungua hadhi 0, na senda za `send_file` na vitoa vya kukata kwa sifuri vinaweza kufanya kazi moja kwa moja kwenye muunganisho uliofungwa.

## Sifa za Msingi

- Mashine ya hali isio na kiti cha kumbukumbu: muunganisho hubaki na hali na meja ya mfululuo ya rustls pekee, hakuna kiti cha kumbukumbu cha rekodi mbili ambacho kinaweza kuongezeka.
- Kutumia sifuri wakati wa simamo: dirisho la data ya lishe (`rx_buf`) na data tulivu ya muda (`PlainBuf`) ni vitu viwili tofauti vinavyohitaji kiti cha kumbukumbu kwa mahitaji; kila moja inarejeshwa mara moja kwenye `BufPool` ikiwa imelemesha au imesimama; `live_block_cnt` inarudi kwenye 0; dirisho la data ya lishe huongezeka kwa mahitaji kuanzia KB 4.
- Kusoma na kuandika kwa rekodi kwa mtiririko: kila mara ya kusoma au kuandika inatafuta rekodi moja, kiti cha kumbukumbu kikubwa hushikwa kiotomatiki, na mabaki ya data tulivu ya kiti cha kumbukumbu kidogo hayaifungwa mpaka kusoma linalofuata.
- Nifini safi nusu-imeweka: `shutdown` ya njia ya mstari wa mtewa hutumia `close_notify` kwanza kabla ya kufunga mwelekeo wa kuandika wa chini; baada ya mshirika kufunga, kusoma linarudisha 0, na kupunguzwa linarejesha `UnexpectedEof`.
- Kutoa shughuli kwa kiini: chini ya sifa ya `ktls`, moduli ya `tls` ya kiini huundwa kiotomatiki; baada ya mshtirika kukamilika na hakuna data zilizobaki, husimuliwa kwenye kiini; ikiwa kiini haiwezi kumtumia, hushikiliza kwa usalama kwenye mstari wa mtewa.
- Kufanya kazi kwa mwanga: `TlsStream` inafunganya `AsDriverSock`, `hio_fs::send_file` inaweza kuandika moja kwa moja kwenye mtiririko wa TLS.
- Mswada wa ALPN: `alpn_protocol` inarudisha protokoli ya matumizi iliyochaguliwa wakati wa mshtirika; `h2` na `http/1.1` huhifadhiwa kwenye alama ya baite moja, na inaweza kusomwa hata baada ya kutoa shughuli kwa kiini.
- Kugawanya kwa pande mbili: `into_split_with` hugawanya muunganisho kwa nusu za kusoma na kuandika kwa kutumia ufunuo uliotoa mteja, pande mbili zikiwagana hali moja ya TLS, lala moja ya kiini kwa kila mwelekeo, kusoma na kuandika vinaweza kusonga kwa wakati.

## Mfumo baada ya Kutoa Shughuli kwa Kiini

Baada ya ulinzi wa rekodi kushikwa kwa kiini, mstari wa mtewa haifanyi upakaji wa rekodi za TLS tena, na kwa hiyo tofauti tatu zinazotokea:

- Ikiwa usafirishaji hauwezi `TLS_GET_RECORD_TYPE` uwasilishaji wa udhibiti (cmsg ya `recvmsg`), rekodi za udhibiti baada ya mshtirika (kama vile `NewSessionTicket` ya TLS 1.3, `close_notify`) zitashindwa kwa kiini kutumia `EIO`, badala ya kurudishwa kama data tulivu. Kihifadhi ambacho kimeanza kutoa shughuli ambacho mteja anatumia `recv`/`read` kawaida, ni lazima wazi `send_tls13_tickets = 0`.
- Kiini haiwezi kutuma `close_notify` kwa kushauri, kwa hivyo `shutdown` baada ya kutoa shughuli hufanya nusu-kufunga ya TCP tu.
- Uwasilishaji wa `KeyUpdate` na hifadhi ya tikiti za mjadala hurekodiwa na mashine ya hali ya mstari wa mtewa; baada ya kutoa shughuli, haziendeshwi tena.

## Muundo wa Moduli

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` na kushusha mashine ya hali.
- `src/ktls.rs`: kubadilisha kwa Rust safi kutoka mfululuo wa msaliti hadi `KtlsKey`, pamoja na kugundua protokoli ya juu ya kiini la `tls` la Linux.
- `src/error.rs`: `TlsError` na mpangilio hadi `io::Error`.
- `examples/tls_echo.rs`: mwanachunguzi kamili wa mshtirika, kurudisha na kufunga.

## Matumizi

Mteja hutumia `TlsConnector::connect`, mtoa huduma hutumia `TlsAcceptor::accept`. Zote mbili zinakubali mtiririko wowote unaokidhi `TlsIo`, na zinaweza kugawanya `BufPool` ile ile.

Ili kuwasha kutoa shughuli kwa kiini, fungua kwanza kutolewa kwa msaliti, kisha wazi sifa ya `ktls` kwenye usakaji wa Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Baada ya kuweka `alpn_protocols` kwenye usanifu wa rustls, baada ya mshtirika kunishia unaweza kuuliza matokeo ya mswada:

```rust
let proto = tls.alpn_protocol();
```

## Kugawanya Kusoma na Kuandika

Baada ya mshtirika kukamilika, unaweza kugawanya `TlsStream` kwa nusu mbili, na kufanya kusoma na kuandika kusonga kwa upande wake:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hukubali `FnOnce(S) -> (R, W)` tu, kwa hivyo sehemu ya TLS haihitaji aina ya soketi maalum; ufunuo wowote unaoweza kugawanya usafirishaji unakubaliwa.

Nusu mbili zinawagana hali ya TLS na lala moja ya kiini kwa pande mbili: kusoma data ya lishe hutumia lala la kusoma tu, kutuma rekodi hutumia lala la kuandika tu; ukitazama mtandao upande mmoja, upande mwingine bado unaweza kutuma. Kila nusu inatoa `is_ktls_offloaded`, `user_tls_size` na `alpn_protocol`. ALPN baada ya kugawanya jibuwa na hifadhi ya baite moja; protokoli nje ya `h2` na `http/1.1` inajibiwa na `TlsStream` tu kabla ya kugawanya.

Mfano kamili unaofanya kazi zifuatao unalingana na `examples/tls_echo.rs`:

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
