[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio નું TLS સ્તર. તે સીધું [rustls](https://docs.rs/rustls) નું બફર-રહિત સ્ટેટ મશીન ડ્રાઇવ કરે છે, કોઈ પણ `AsyncReadRent + AsyncWriteRent` સ્ટ્રીમ પર ચાલે છે, અને હવે દરેક કનેક્શન માટે 16 KB સેન્ડ/રિસિવ બફર નિયમિત રાખતું નથી.

સિફરટેક્સ્ટ એક બફર પૂલ બ્લોકમાં વાંચી લેવાયા પછી જ્યાં છે ત્યાં જ rustls પર પ્રક્રિયા કરવા અપાય છે, ડિસીફર થયેલ પ્લેન્ટેક્સ્ટ કૉલરની બફરમાં સીધો લખાય છે; બ્લોક એકવાર ખતમ થાય તો તે તરત પૂલમાં પરત કરાય છે. નિષ્ક્રિય કીપ-આલવ કનેક્શન કોઈ બફર બ્લોક રોકતું નથી, યુઝર-સ્પેસ સ્ટેટ મશીન લગભગ 1.2 KB છે.

Linux પર `ktls` ફીચર ઓન કર્યા પછી, હેન્ડશેક પૂરું થાય તોજ સેન્ડ/રિસિવ કી કીર્ણેલને સોંપવામાં આવે છે: રેકોર્ડ પ્રોટેક્શન સોકેટમાં ખસે છે, યુઝર-સ્પેસ TLS મેમરી 0 પર ઘટે છે, `send_file` જેવા ઝીરો-કોપી સેન્ડર સીધા ઇનક્રિપ્ટેડ કનેક્શન પર કાર્ય કરી શકે છે.

## મૂળભૂત લાક્ષણિકતાઓ

- બફર-રહિત સ્ટેટ મશીન: કનેક્શન માત્ર rustls ની સ્થિતિ અને કી ટેબલ રાખે છે, વધારી શકાય તેવા રેકોર્ડ ડૂપલ-બફર નથી.
- નિષ્ક્રિય સમયે શૂન્ય વાપરશીલતા: સિફરટેક્સ્ટ વિન્ડો (`rx_buf`) અને ટ્રાન્સિટ પ્લેન્ટેક્સ્ટ (`PlainBuf`) બે અલગ-અલગ ઓન-ડિમાંડ અલોકેટેડ બ્લોક છે, દરેક ખાલી થાય અથવા નિષ્ક્રિય થાય તો તરત `BufPool` માં પરત કરાય છે, `live_block_cnt` ફરી 0 પર આવે છે; સિફરટેક્સ્ટ વિન્ડો 4 KB થી ઓન-ડિમાંડ વધે છે.
- રેકોર્ડ-સ્તર ડોલિંગ રીડ/રાઇટ: એક રીડ/રાઇટ એક રેકોર્ડ પ્રક્રિયા કરે છે, મોટી બફરો આપ-આપમાં કિતવાઈ જાય છે, નાની બફરનો બાકી રહેલો પ્લેન્ટેક્સ્ટ આગલા રીડ સુધી ટ્રાન્સિટ રાખાય છે.
- સાફ હાફ-કલોઝ: યુઝર-સ્પેસ પાસાની `shutdown` પહેલાં `close_notify` મોકલે છે પછી ઓપરેટિંગ રાઇટ ડિરેક્શન બંધ કરે છે; વરસીદાર બંધ કરે તો રીડ 0 return કરે છે, ટ્રંકેશન થાય તો `UnexpectedEof` મળે છે.
- કીર્ણેલ ઓફલોડ: `ktls` ફીચર હેઠળ કીર્ણેલ `tls` મૉડ્યુલનો આપ-આપ ડિટેક્શન થાય છે, હેન્ડશેક પૂરું થાય અને કોઈ બાકી ડેટા ન હોય તો કીર્ણેલ પર ટ્રાન્સફર થાય છે; કીર્ણેલ સપોર્ટ ન હોય તો સમૈસ્ય યુઝર-સ્પેસમાં રહે છે.
- પાસ-થ્રૂ ડ્રાઇવર: `TlsStream` `AsDriverSock` ફોરવર્ડ કરે છે, `hio_fs::send_file` સીધું TLS સ્ટ્રીમ પર લખી શકે છે.
- ALPN નેગોશિયેશન: `alpn_protocol` હેન્ડશેકમાં પસંદ થયેલ એપ્લિકેશન પ્રોટોકોલ return કરે છે; `h2` અને `http/1.1` એક-બાઇટ માર્કરમાં સ્ટોર થાય છે, કીર્ણેલ ઓફલોડ પછી પણ વાંચી શકાય છે.
- ફુલ-ડુપ્લેક્સ સ્પ્લિટ: `into_split_with` કૉલર દ્વારા પ્રદાન કરાયેલ કલોઝર મુજબ કનેક્શનને રીડ અને રાઇટ બે અડધામાં વહેચે છે, બંને બાજુ એક જ TLS સ્થિતિ શેર કરે છે, દરેક ડિરેક્શન માટે એક પિર-કોર લોક, રીડ અને રાઇટ એકસાથે આગળ વધી શકે છે.

## કીર્ણેલ ઓફલોડ પછીના સેમન્ટિક્સ

રેકોર્ડ પ્રોટેક્શન કીર્ણેલને સોંપ્યા પછી, યુઝર-સ્પેસ કોઈ પણ TLS રેકોર્ડનો વિશ્લેષણ કરતું નથી, તેથી ત્રણ તફાવત ઉદ્ભવે છે:

- જો ટ્રાન્સપોર્ટ `TLS_GET_RECORD_TYPE` કન્ટ્રોલ મેસેજ (`recvmsg` cmsg) ને સપોર્ટ ન કરતું હોય, તો હેન્ડશેક પછીના કન્ટ્રોલ રેકોર્ડ (જેમ કે TLS 1.3 `NewSessionTicket`, `close_notify`) કીર્ણેલ રીડને `EIO` ફેઇલ કરાવશે, પ્લેન્ટેક્સ્ટ તરીકે return ન થશે. ઓફલોડ થયેલા સર્વર માટે જો વરસીદાર સામાન્ય `recv`/`read` વાપરતો હોય, તો `send_tls13_tickets = 0` સેટ કરવું જોઈએ.
- કીર્ણેલ સક્રિય રીતે `close_notify` મોકલી શકતું નથી, ઓફલોડ પછીની `shutdown` માત્ર TCP હાફ-કલોઝ કરે છે.
- KeyUpdate અને સેશન ટિકિટ કેશ યુઝર-સ્પેસ સ્ટેટ મશીન સાથે મુકત થાય છે, ઓફલોડ પછી તેની યત્ના કરવામાં આવતું નથી.

## મૉડ્યુલ સ્ટ્રક્ચર

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` અને સ્ટેટ મશીન ડ્રાઇવર.
- `src/ktls.rs`: ટ્રાફિક કીથી `KtlsKey` સુધીનું શુદ્ધ Rust ટ્રાન્સફોર્મ, અને Linux કીર્ણેલ `tls` ઉપર-સ્તર પ્રોટોકોલ ડિટેક્શન.
- `src/error.rs`: `TlsError` અને `io::Error` તરફનું મેપિંગ.
- `examples/tls_echo.rs`: હેન્ડશેક, ઈકો અને કલોઝનું સંપૂર્ણ ડેમો.

## ઉપયોગ

ક્લાયન્ટ `TlsConnector::connect` વાપરે છે, સર્વર `TlsAcceptor::accept` વાપરે છે. બંને કોઈ પણ `TlsIo` implement કરતી સ્ટ્રીમ સ્વીકારે છે, અને એક જ `BufPool` શેર કરી શકે છે.

કીર્ણેલ ઓફલોડ ટ્રીગર કરવા માટે, પહેલાં કી એક્સ્ટ્રેક્શન ઓન કરો, પછી Linux બિલ્ડમાં `ktls` ફીચર ટ્રીગર કરો:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls કન્ફિગમાં `alpn_protocols` સેટ કર્યા પછી, હેન્ડશેક પૂરું થાય તોજ નેગોશિયેશન પરિણામ પૂછી શકાય:

```rust
let proto = tls.alpn_protocol();
```

## રીડ/રાઇટ સ્પ્લિટ

હેન્ડશેક પૂરું થયા પછી `TlsStream` ને બે અડધામાં વહેચી શકાય છે, જેથી રીડ અને રાઇટ અલગ-અલગ આગળ વધી શકે:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` માત્ર એક `FnOnce(S) -> (R, W)` સ્વીકારે છે, તેથી TLS સ્તર કોઈ ચોક્કસ સોકેટ ટાઇપ પર નિર્ભર નથી, કોઈ પણ કલોઝર જે ટ્રાન્સપોર્ટ વહેચી શકે તે ઉપયોગી છે.

બંને અડધા TLS સ્થિતિ અને બંને ડિરેક્શનના પિર-કોર લોક શેર કરે છે: સિફરટેક્સ્ટ રીડ માત્ર રીડ લોક રોકે છે, રેકોર્ડ મોકલવા માત્ર રાઇટ લોક રોકે છે, એક છેડો નેટવર્ક પર રાહ જુએ ત્યારે પણ બીજો છેડો મોકલી શકે છે. દરેક અડધું `is_ktls_offloaded`, `user_tls_size` અને `alpn_protocol` પ્રદાન કરે છે. સ્પ્લિટ પછીનું ALPN એક-બાઇટ કેશથી જવાબ આપવામાં આવે છે, `h2`, `http/1.1` સિવાયના પ્રોટોકોલ માત્ર સ્પ્લિટ પહેલાં `TlsStream` દ્વારા રિપોર્ટ થાય છે.

નીચેનું સંપૂર્ણ ચલાવી શકાય તેવું ઉદાહરણ `examples/tls_echo.rs` સાથે સંબંધિત છે:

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
