[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-യുടെ TLS പാത. ഇത് [rustls](https://docs.rs/rustls)-ന്റെ ബഫർലെസ് സ്റ്റേറ്റ് മെഷീൻ നേരിട്ട് ഓടിക്കുന്നു, ഏത് `AsyncReadRent + AsyncWriteRent` ഫ്ലോമിനും മുകളിൽ പ്രവർത്തിക്കുന്നു; ഇനി ഓരോ കണക്ഷനിലും 16 KB റിസീവ്/സെൻഡ ബഫർ സ്ഥിരമായി നിലനിർത്തേണ്ട ആവശ്യമില്ല.

ക്രിപ്ടോടെക്സ്റ്റ് ഒരു ബഫർ പൂൽ ബ്ലോക്കിൽ വായന ചെയ്ത ശേഷം rustls-ന് ആ സ്ഥാനത്ത് തന്നെ കൈമാറുന്നു; ഡിക്രിപ്റ്റ് ചെയ്ത പ്ലെയിൻടെക്സ്റ്റ് വിളിച്ചവരുടെ ബഫറിലേക്ക് നേരിട്ട് എഴുതപ്പെടുന്നു; ബ്ലോക്ക് ഉപയോഗിച്ച് തീർന്നാൽ ഉടൻ പൂലിലേക്ക് തിരിച്ച് കൈമാറുന്നു. അവധി കീപ്പാലൈവ് കണക്ഷനുകൾ ഏതെങ്കിലും ബഫർ ബ്ലോക്കും കൈക്കലാക്കുന്നില്ല; യൂസർ-മോഡ് സ്റ്റേറ്റ് മെഷീൻ ഏകദേശം 1.2 KB.

ലിനക്സിൽ `ktls` ഫീച്ചർ പ്രവർത്തനക്ഷമമാക്കിയാൽ, ഹാൻഡ്ഷേക്ക് പൂർത്തിയായ ഉടൻ സെൻഡ/റിസീവ് കീകൾ കേണലിന് കൈമാറുന്നു: റെക്കോർഡ് പ്രൊട്ടക്ഷൻ സോക്കറ്റിലേക്ക് സ്ഥലമാക്കുകയും, യൂസർ-മോഡ് TLS മെമററി 0-ൽ ഇറങ്ങുകയും, `send_file` തുടങ്ങിയ സീറോ-കോപ്പി സെൻഡറുകൾ എൻക്രിപ്റ്റ് ചെയ്ത കണക്ഷനിൽ നേരിട്ട് പ്രവർത്തിക്കുകയും ചെയ്യുന്നു.

## പ്രധാന സവിശേഷതകൾ

- ബഫർലെസ് സ്റ്റേറ്റ് മെഷീൻ: കണക്ഷൻ rustls-ന്റെ അവസ്ഥയും കീ ടേബിളും മാത്രം നിലനിർത്തുന്നു; വികസിക്കാവുന്ന റെക്കോർഡ് ഡബിൾ ബഫറുകളില്ല.
- അവധി സമയത്ത് പൂർണ്ണ ഷൂങ്കം: ക്രിപ്ടോടെക്സ്റ്റ് വിൻഡോ (`rx_buf`) ആയും പരിഗണിക്കപ്പെടുന്ന പ്ലെയിൻടെക്സ്റ്റ് (`PlainBuf`) ആയും രണ്ട് സ്വതന്ത്ര ആവശ്യത്തിനു തന്നെ അനുവദിക്കുന്ന ബ്ലോക്കുകളാണ്; ഓരോന്നും ഖലിമാക്കിയോ അവധിയിലാണോ ആയി ഉടൻ `BufPool`-ലേക്ക് തിരിച്ച് കൈമാറുന്നു, `live_block_cnt` 0-ൽ തിരിച്ചു; ക്രിപ്ടോടെക്സ്റ്റ് വിൻഡോ 4 KB മുതൽ ആവശ്യത്തിനു വളരുന്നു.
- റെക്കോർഡ്-ലെവൽ റീംഗ് വായന/എഴുത്ത്: ഒരു വായന/എഴുത്ത് ഒരു റെക്കോർഡ് പ്രോസസ്സ് ചെയ്യുന്നു, വലിയ ബഫറുകൾ അഭ്യന്തരമായി വിഭജിക്കപ്പെടുന്നു, ചെറിയ ബഫറിന്റെ ബാക്കി പ്ലെയിൻടെക്സ്റ്റ് അടുത്ത വായനയിലേക്ക് താൽക്കാലികമായി സൂക്ഷിക്കുന്നു.
- ശുഭ്ര പാർഷ്യൽ ഷട്ട്ഡൗൺ: യൂസർ-മോഡ് പാത്തിന്റെ `shutdown` ആദ്യം `close_notify` ഏടുക്കി തുടർന്ന് അടിത്തറ എഴുത്ത് ദിശ അടച്ചു; എതിർവശം അടച്ചാൽ വായന 0 തിരിച്ച് നൽകുന്നു, ട്രങ്കേറ്റം ആണെങ്കിൽ `UnexpectedEof` റിപ്പോർട്ട് ചെയ്യുന്നു.
- കേണൽ ഓഫ്ലോഡ്: `ktls` ഫീച്ചർ കീഴിൽ കേണൽ `tls` മൊഡ്യൂൾ സ്വയം കണ്ടെത്തുന്നു; ഹാൻഡ്ഷേക്ക് പൂർത്തിയായും ശേഷിക്കുന്ന ഡാറ്റ ഇല്ലായെങ്കിൽ കേണലിലേക്ക് മാറുന്നു; കേണൽ പിന്തുണയ്ക്കുന്നില്ലെങ്കിൽ ഏകതാനില്ലാതെ യൂസർ-മോഡിൽ തുടരുന്നു.
- പാസ്-ത്രൂ ഡ്രൈവർ: `TlsStream` `AsDriverSock` ഫോർവാർഡ് ചെയ്യുന്നു, `hio_fs::send_file` നേരിട്ട് TLS ഫ്ലോമിൽ എഴുതാം.
- ALPN തലേലൂ: `alpn_protocol` ഹാൻഡ്ഷേക്കിൽ തിരഞ്ഞെടുത്ത ആപ്ലിക്കേഷൻ പ്രോട്ടോക്കോൾ തിരിച്ച് നൽകുന്നു; `h2` ഉം `http/1.1` ഉം ഒരു ബൈറ്റ് മാർക്കിലേക്ക് സൂക്ഷിക്കുന്നു, കേണൽ ഓഫ്ലോഡ് ശേഷവും വായന ചെയ്യാം.
- ഫുൾ-ഡ്യൂപ്ലെക്സ് വിഭജനം: `into_split_with` വിളിച്ചവർ നൽകുന്ന ക്ലോസ്വർ ക്രമംപ്രകാരം കണക്ഷൻ വായന/എഴുത്ത് രണ്ടായി വിഭജിക്കുന്നു, രണ്ട് വശങ്ങളും ഒരേ TLS അവസ്ഥ പങ്കിടുന്നു, ഓരോ ദിശയ്ക്കും ഒരു സിംഗിൾ-കോർ ലോക്ക്, വായനയും എഴുത്തും ഒരേസമയം മുന്നോട്ട് പോകാം.

## കേണൽ ഓഫ്ലോഡ് ശേഷത്തെ അർത്ഥം

റെക്കോർഡ് പ്രൊട്ടക്ഷൻ കേണലിന് കൈമാർന്ന ശേഷം, യൂസർ-മോഡ് ഏതെങ്കിലും TLS റെക്കോർഡും പാഴ്സുചെയ്യുന്നില്ല; ഇതിൽ നിന്ന് മൂന്ന് വ്യത്യാസങ്ങൾ ഉണ്ടാകുന്നു:

- `TLS_GET_RECORD_TYPE` കൺട്രോൾ മെസ്സേജ് (`recvmsg` cmsg) ട്രാൻസ്മിഷൻ പിന്തുണയ്ക്കുന്നില്ലെങ്കിൽ, ഹാൻഡ്ഷേക്ക് ശേഷമുള്ള കൺട്രോൾ റെക്കോർഡുകൾ (ഉദാ. TLS 1.3 `NewSessionTicket`, `close_notify`) കേണൽ വായന `EIO`-ൽ തോൽക്കും, പ്ലെയിൻടെക്സ്റ്റായി തിരിച്ചു നൽകില്ല. ഓഫ്ലോഡ് ചെയ്ത സർവറുകൾ എതിർവശം സാധാരണ `recv`/`read` വായിക്കുമ്പോൾ, `send_tls13_tickets = 0` സെറ്റ് ചെയ്യണം.
- കേണൽ സ്വയം `close_notify` പുറപ്പെടുവിക്കുന്നില്ല; ഓഫ്ലോഡ് ശേഷം `shutdown` TCP പാർഷ്യൽ ഷട്ട്ഡൗൺ മാത്രം ചെയ്യുന്നു.
- KeyUpdate ഉം സെഷൻ ടിക്കറ്റ് കേഷ് യും യൂസർ-മോഡ് സ്റ്റേറ്റ് മെഷീനുമൊത്ത് റിലീസ് ചെയ്യപ്പെടുന്നു; ഓഫ്ലോഡ് ശേഷം ഇവ നിലനിർത്തുന്നില്ല.

## മൊഡ്യൂൾ ഘടന

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ഉം സ്റ്റേറ്റ് മെഷീൻ ഡ്രൈവറും.
- `src/ktls.rs`: ട്രാഫിക് കീകൾ `KtlsKey`-ലേക്ക് പ്യൂർ Rust കൺവേർഷൻ, ഇടക്ക Linux കേണൽ `tls` അപ്പർ-ലെയേർ പ്രോട്ടോക്കോൾ ഡിടക്ഷനും.
- `src/error.rs`: `TlsError` ഉം `io::Error`-ലേക്കുള്ള മാപ്പിംഗും.
- `examples/tls_echo.rs`: ഹാൻഡ്ഷേക്ക്, ഏക്കോ, അടയ്ക്കൽ — പൂർണ്ണ ഡെമോ.

## ഉപയോഗം

ക്ലയന്റ് `TlsConnector::connect` ഉപയോഗിക്കുന്നു, സർവർ `TlsAcceptor::accept` ഉപയോഗിക്കുന്നു. രണ്ടും ഏത് `TlsIo` ഇംപ്ലമെന്റ് ചെയ്യുന്ന ഫ്ലോവും അനുവദിക്കുന്നു, ഒരേ `BufPool` പങ്കിടാം.

കേണൽ ഓഫ്ലോഡ് സജീവമാക്കാൻ, ആദ്യം കീ എക്സ്ട്രാക്ഷൻ ഓൺ ചെയ്യുക, തുടർന്ന് ലിനക്സ് ബിൽഡിൽ `ktls` ഫീച്ചർ സജീവമാക്കുക:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls കോൺഫിഗറേഷനിൽ `alpn_protocols` സെറ്റ് ചെയ്ത ശേഷം, ഹാൻഡ്ഷേക്ക് പൂർത്തിയായ ഉടൻ തലേലൂ ഫലം ചോദിക്കാം:

```rust
let proto = tls.alpn_protocol();
```

## വായന/എഴുത്ത് വിഭജനം

ഹാൻഡ്ഷേക്ക് പൂർത്തിയായ ശേഷം `TlsStream`-നെ രണ്ട് പകര്യായി വിഭജിക്കാം, വായനയും എഴുത്തും ഓരോന്നും സ്വതന്ത്രമായി മുന്നോട്ട് പോകുക:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ഒരു `FnOnce(S) -> (R, W)` മാത്രം സ്വീകരിക്കുന്നു, അതിനാൽ TLS പാത് ഏത് സ്പെസിഫിക് സോക്കറ്റ് ടൈപ്പിനും ആശ്രയിക്കുന്നില്ല; ഏത് ട്രാൻസ്മിഷൻ വിഭജിക്കാൻ കഴിയുന്ന ക്ലോസ്വറും ഉപയോഗിക്കാം.

രണ്ട് പകർക്കും TLS അവസ്ഥയും രണ്ട് ദിശകളിലുമുള്ള സിംഗിൾ-കോർ ലോക്കുകളും പങ്കിടുന്നു: ക്രിപ്ടോടെക്സ്റ്റ് വായന വായന ലോക്ക് മാത്രം ഉപയോഗിക്കുന്നു, റെക്കോർഡ് സെൻഡ് എഴുത്ത് ലോക്ക് മാത്രം ഉപയോഗിക്കുന്നു, ഒരു വശം നെറ്റ്‌വർക്ക് കാത്തിരിക്കുമ്പോൾ മറുവശം ഇംഗ് സെൻഡ് ചെയ്യാം. ഓരോ പകരത്തിലും `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol` ലഭ്യമാണ്. വിഭജന ശേഷമുള്ള ALPN ഒരു ബൈറ്റ് കാഷിൽ നിന്ന് ഉത്തരം നൽകുന്നു; `h2`, `http/1.1`-ന് പുറമെയുള്ള പ്രോട്ടോക്കോളുകൾ വിഭജനത്തിന് മുൻപ് മാത്രം `TlsStream` റിപ്പോർട്ട് ചെയ്യുന്നു.

താഴെ പൂർണ്ണമായ റൺ ചെയ്യാവുന്ന ഉദാഹരണം `examples/tls_echo.rs`-ന് മറുപടിയായി:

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
