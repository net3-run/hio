[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ၏ TLS layer။ ၎င်းသည် [rustls](https://docs.rs/rustls) ၏ buffer မရှိသော state machine ကို တိုက်ရိုက် drive လုပ်ပြီး၊ မည်သည့် `AsyncReadRent + AsyncWriteRent` stream ပေါ်တွင်မဆို operate လုပ်ကာ၊ connection တစ်ခုချင်းစီအတွက် 16 KB read/write buffer ကို ထာဝရ reserve ထားရန် မလိုတော့တော့ပါ။

Ciphertext ကို buffer pool block တစ်ခုတွင်း ဖတ်ပြီးနောက် နေရာဒေသအတိုင်း rustls တွင် process လုပ်သည်။ Decrypt လုပ်ပြီးသော plaintext ကို caller ၏ buffer သို့ တိုက်ရိုက် write လုပ်သည်။ Block သုံးပြီးရုံတစ်ဆည်း pool ထဲသို့ ချက်ချင်း return လုပ်သည်။ Idle keepalive connections သည် buffer block မည်သည့်ခုမျှ မသုံးပါ၊ user-space state machine သည် 1.2 KB ခန့် ဖြစ်သည်။

Linux ပေါ်တွင် `ktls` feature ကို ဖွင့်လိုက်သောအခါ၊ handshake ပြီးစီးပြီးလျှင် read/write keys များကို kernel သို့ handoff လုပ်သည်။ Record protection ကို socket သို့ move လုပ်ပြီး၊ user-space TLS memory သည် 0 သို့ ကျဆင်းကာ၊ `send_file` စသည့် zero-copy sender များသည် encrypted connection ပေါ်တွင် တိုက်ရိုက် operate လုပ်နိုင်သည်။

## အဓိက ဂုဏ်သတ္တိများ

- Buffer မရှိသော state machine: connection သည် rustls ၏ state နှင့် key table ကိုသာ retain လုပ်ပြီး၊ grow နိုင်သော record dual-buffer မရှိတော့ပါ။
- Idle မျိုးအခါ zero ဝန်ထောက်: Ciphertext window (`rx_buf`) နှင့် temporary plaintext (`PlainBuf`) သည် သီးခြား on-demand allocation blocks နှစ်ခုဖြစ်ပြီး၊ အသားမပါသည့်အခါ သို့မဟုတ် idle ဖြစ်သည့်အခါ `BufPool` သို့ ချက်ချင်း return လုပ်ကာ `live_block_cnt` သည် 0 သို့ ပြန်သွားသည်။ Ciphertext window သည် 4 KB မှ စတင်၍ on-demand grow လုပ်သည်။
- Record-level streaming read/write: ဖတ်/ရေး တစ်ကြိမ်တိုင်း record တစ်ခုတစ်ခုကို process လုပ်သည်၊ ကြီးမားသော buffer များကို အလိုအလျောက် split လုပ်ပြီး၊ သေးငယ်သော buffer များ၏ residual plaintext ကို နောက်ကြိမ်ဖတ်ရာတွင် temporarily store လုပ်သည်။
- Clean half-close: User-space path ၏ `shutdown` သည် `close_notify` ကိုပထမ ပို့ပြီးနောက် underlying write direction ကို close လုပ်သည်။ Peer close ပြီးသည့်အခါ read သည် 0 ကို return လုပ်ပြီး၊ truncated ဖြစ်ပါက `UnexpectedEof` error ကို report လုပ်သည်။
- Kernel offload: `ktls` feature အောက်တွင် kernel `tls` module ကို အလိုအလျောက် detect လုပ်ပြီး၊ handshake ပြီးစီးပြီး residual data မရှိသည့်အခါ kernel သို့ switch လုပ်သည်။ Kernel မ support ဖြစ်ပါက user-space တွင် ချောမွေ့စွာ remain လုပ်သည်။
- Passthrough driver: `TlsStream` သည် `AsDriverSock` ကို forward လုပ်ပြီး၊ `hio_fs::send_file` သည် TLS stream ပေါ်တွင် တိုက်ရိုက် write လုပ်နိုင်သည်။
- ALPN negotiation: `alpn_protocol` သည် handshake မှ තෝရခဲ့သော application protocol ကို return လုပ်သည်။ `h2` နှင့် `http/1.1` ကို one-byte marker တွင် store လုပ်ပြီး၊ kernel offload ဖြစ်ပြီးနောက်ပင် read လုပ်နိုင်သည်။
- Full-duplex split: `into_split_with` သည် caller ၏ supply လုပ်သော closure အတိုင်း connection ကို read/write နှစ်ဘက်ခွဲထုတ်သည်။ နှစ်ဘက်လုံးသည် TLS state တစ်ခုတည်းကို share လုပ်ပြီး၊ လမ်းကြောင်းတစ်ခုချင်းစီအတွက် lock တစ်ခုတစ်ခု၊ read နှင့် write သည် တစ်ချိန်တည်း progress လုပ်နိုင်သည်။

## Kernel offload ဖြစ်ပြီးနောက် ၏ semantics

Record protection ကို kernel သို့ handoff ပြီးနောက်၊ user-space သည် TLS record မည်သည့်ခုမျှ parse မလုပ်တော့သဖြင့် အချက်(၃)ခု ခွဲခြားချက် ဖြစ်ပေါ်လာသည်။

- Transfer သည် `TLS_GET_RECORD_TYPE` control message (`recvmsg` cmsg) ကို support မလုပ်ပါက၊ handshake ဖြစ်ပြီးနောက် control records (TLS 1.3 `NewSessionTicket`, `close_notify` စသည်) သည် kernel read ကို `EIO` ဖြင့် fail ဖြစ်စေမည်ဖြစ်ပြီး၊ plaintext အဖြစ် return မလုပ်တော့ပါ။ Offload ဖြစ်ပြီးသော server တွင် peer သည် conventional `recv`/`read` ဖြင့် ဖတ်ပါက `send_tls13_tickets = 0` ကို ထားရန် လိုအပ်သည်။
- Kernel သည် `close_notify` ကို proactively send မလုပ်နိုင်ပါ၊ offload ဖြစ်ပြီးနောက် `shutdown` သည် TCP half-close သာ လုပ်သည်။
- KeyUpdate နှင့် session ticket cache သည် user-space state machine နှင့်အတူ release လုပ်ပြီး၊ offload ဖြစ်ပြီးနောက် maintain မလုပ်တော့ပါ။

## Module structure

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` နှင့် state machine driver။
- `src/ktls.rs`: Traffic key များမှ `KtlsKey` သို့ pure Rust conversion၊ အခြား Linux kernel `tls` upper-layer protocol detection။
- `src/error.rs`: `TlsError` နှင့် `io::Error` သို့ mapping။
- `examples/tls_echo.rs`: Handshake, echo နှင့် close ၏ complete demonstration။

## အသုံးပြုနည်း

Client သည် `TlsConnector::connect` ကိုသုံးပြီး၊ Server သည် `TlsAcceptor::accept` ကိုသုံးသည်။ နှစ်ခုလုံးသည် `TlsIo` ကို implement လုပ်သော မည်သည့် stream မဆို ကို accept လုပ်ပြီး၊ `BufPool` တစ်ခုတည်းကို share လုပ်နိုင်သည်။

Kernel offload ကို enable လုပ်ရန်၊ ပထမ key extraction ကိုဖွင့်ပြီး၊ Linux build တွင် `ktls` feature ကို enable လုပ်ရမည်။

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls configuration တွင် `alpn_protocols` ကို set ပြီးနောက်၊ handshake ပြီးစီးသည့်အခါ negotiation result ကို query လုပ်နိုင်သည်။

```rust
let proto = tls.alpn_protocol();
```

## Read/write split

Handshake ပြီးစီးပြီးနောက် `TlsStream` ကို နှစ်ဘက်ခွဲထုတ်၍ read နှင့် write သီးခြားစီ progress လုပ်စေနိုင်သည်။

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` သည် `FnOnce(S) -> (R, W)` တစ်ခုတည်းကိုသာ accept လုပ်သဖြင့် TLS layer သည် specific socket type မှ မdepend ဖြစ်ပါ၊ transfer ကို split လုပ်နိုင်သော မည်သည့် closure မဆိုသုံးနိုင်သည်။

နှစ်ဘက်လုံးသည် TLS state နှင့် လမ်းကြောင်းတစ်ခုချင်းစီအတွက် lock တစ်ခုတစ်ခုကို share လုပ်သည်။ Ciphertext ကိုဖတ်ရာတွင် read lock သာသုံးပြီး၊ record ပို့ရာတွင် write lock သာသုံးသည်။ တစ်ဘက်က network ကို wait ဆဲဖြစ်ချိန်တွင် ဘက်ဆုံးပင် send လုပ်နိုင်သည်။ ဘက်တစ်ခုတစ်ခုစီသည် `is_ktls_offloaded`, `user_tls_size` နှင့် `alpn_protocol` ကို provide လုပ်သည်။ Split ပြီးနောက် ALPN သည် one-byte cache ဖြင့် အဖြေပေးပြီး၊ `h2`, `http/1.1` အပြင် protocol များသည် split မဖြစ်ခင် `TlsStream` မှသာ report လုပ်သည်။

အောက်ပါ complete runnable example သည် `examples/tls_echo.rs` နှင့် တူညီသည်။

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
