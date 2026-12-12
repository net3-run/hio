[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

ຊັ້ນ TLS ຂອງ hio. ມັນຂັບເຄື່ອນເມື່ອຍສະຖານະແບບບໍ່ມີເບືອນຂອງ [rustls](https://docs.rs/rustls) ໂດຍກົງ, ປະຕິບັດເທິງຮູ້ສຸມ `AsyncReadRent + AsyncWriteRent` ໃດກໍໄດ້, ແລະ ບໍ່ຕ້ອງຄ້າງເບືອນສົ່ງ/ຮັບ 16 KB ຕະຫຼອດໃຫ້ແຕ່ລະການເຊື່ອມຕໍ່ອີກ.

ຂໍ້ຄຳລັບທີ່ຖືກອ່ານເຂົ້າບ້ອກໜຶ່ງໃນກ້ອງເບືອນ ຈະຖືກນຳໃຫ້ rustls ເຮັດວຽກບ່ອນເດີມ, ທີ່ແປງໂລກສູ່ຂໍ້ຄຳປະກາດຖືກຂຽນລົງເບືອນຂອງຜູ້ເອີ້ນໂດຍກົງ; ເມື່ອບ້ອກໃຊ້ໝົດ ຈະຖືກນຳກັບກ້ອງເບືອນທັນທີ. ການເຊື່ອມຕໍ່ຮັກສາພັກບໍ່ຄ້າງບ້ອກເບືອນໃດໆ, ເມື່ອຍສະຖານະຊ້າງຜູ້ໃຊ້ປະມານ 1.2 KB.

ໃນ Linux ເມື່ອເປີດຄຸນສົມບັດ `ktls`, ເມື່ອການແຊກມືສຳເລັດແລ້ວ ຈະນຳແປ້ກະແພຜ່ນ/ຮັບໃຫ້ເຄຣນທັນທີ: ການປ້ອງກັນບັນທຶກຖືກຍ້າຍເຂົ້າຊັອເຄັດ, ເນ້າຫຸ TLS ຊ້າງຜູ້ໃຊ້ຫຼຸດລົງເຫຼືອ 0, ເຄື່ອງສົ່ງແບບບໍ່ຊອບແບບ `send_file` ສາມາດປະຕິບັດໄດ້ໂດຍກົງເທິງການເຊື່ອມຕໍ່ທີ່ເຮັດໂລກແລ້ວ.

## ຄຸນສົມບັດຫຼັກ

- ເມື່ອຍສະຖານະແບບບໍ່ມີເບືອນ: ການເຊື່ອມຕໍ່ຄ້າງໄວ້ພຽງແຕ່ສະຖານະ ແລະ ຕາຕະລາງແປ້ຂອງ rustls, ບໍ່ມີເບືອນບັນທຶກຊ້ອນສອງທີ່ຂະຫຍາຍໄດ້.
- ພັກບໍ່ຄ້າງເບືອນ: ຊ່ອງຂໍ້ຄຳລັບ (`rx_buf`) ແລະ ຂໍ້ຄຳປະກາດຢູ່ລໍ (`PlainBuf`) ແມ່ນບ້ອກສອງຕົວອັນດັ່ງກັນທີ່ຖືກຮຽກໃຊ້ຕາມຄວາມຕ້ອງການ, ເມື່ອຖອດໝົດ ຫຼື ພັກ ຈະຖືກນຳກັບ `BufPool` ທັນທີ, `live_block_cnt` ກັບຄືນເຫຼືອ 0; ຊ່ອງຂໍ້ຄຳລັບເລີ່ມຈາກ 4 KB ແລະ ຂະຫຍາຍຕາມຄວາມຕ້ອງການ.
- ອ່ານ/ຂຽນແບບຖອຫຼ່ງລັດທິລະດັບບັນທຶກ: ວ່າງດັ່ງເດີມແປງບັນທຶກໜຶ່ງ, ເບືອນໃຫຍ່ຖືກແຕກອອກອັດສະໜາ, ຂໍ້ຄຳປະກາດເຫຼືອໃນເບືອນນ້ອຍຖືກກັກໄວ້ສໍາລັບຄັ້ງອ່ານຕໍ່ໄປ.
- ປິດເຕີມກາງແບບສະອາດ: ເສັ້ນທາງຊ້າງຜູ້ໃຊ້ຂອງ `shutdown` ຈະສົ່ງ `close_notify` ກ່ອນ ແລ້ວຈຶ່ງປິດທາງຂຽນພື້ນຖານ; ຫຼັງຈາກຝາກ່ອນປິດ, ການອ່ານກັບຄືນ 0, ຖືກຕັດສ່ວນ ຈະແຈ້ງ `UnexpectedEof`.
- ຖ່າຍໄປເຄຣນ: ໃນຄຸນສົມບັດ `ktls`, ອັດຕາຍຈັງໂມດູລ `tls` ຂອງເຄຣນໂດຍອັດຕະໂນມັດ, ເມື່ອການແຊກມືສຳເລັດ ແລະ ບໍ່ມີຂໍ້ມູນເຫຼືອ ຈະຖ່າຍໄປເຄຣນ; ຖ້າເຄຣນບໍ່ຮອງຮັບ ຈະຢູ່ໃນຊ້າງຜູ້ໃຊ້ຢ່າງບໍ່ຢຸດ.
- ຖ່າຍທາງຜ່ານ: `TlsStream` ຖ່າຍ `AsDriverSock`, `hio_fs::send_file` ສາມາດຂຽນໄດ້ໂດຍກົງເທິງຮູ້ສຸມ TLS.
- ຕົກລົງ ALPN: `alpn_protocol` ກັບຄືນປະຕິບັດການໃຊ້ງານທີ່ຕົກລົງໃນການແຊກມື; `h2` ແລະ `http/1.1` ຖືກກັກໄວ້ໃນເຄື່ອງໝາຍໜຶ່ງບາຍ, ຍັງອ່ານໄດ້ຫຼັງຈາກຖ່າຍໄປເຄຣນ.
- ແຕກອອກສອງທາງຄົບ: `into_split_with` ໃຊ້ເສັ້ນລໍກັບທີ່ຜູ້ເອີ້ນໃຫ້ ແຕກການເຊື່ອມຕໍ່ອອກເປັນທາງອ່ານ-ທາງຂຽນ, ສອງຝ່າຍໃຊ້ແປ້ສະຖານະ TLS ຄືກັນ, ແຕ່ລະທາງມີພະຕະໝານໜຶ່ງ, ການອ່ານ ແລະ ການຂຽນ ສາມາດເຕີມຂຶ້ນພ້ອມກັນ.

## ສັບທຳປະການຫຼັງຈາກຖ່າຍໄປເຄຣນ

ຫຼັງຈາກການປ້ອງກັນບັນທຶກຖືກຖາຍໃຫ້ເຄຣນ, ຊ້າງຜູ້ໃຊ້ບໍ່ຂີ້ແປບັນທຶກ TLS ໃດອີກ, ເຮັດໃຫ້ເກີດຄວາມແຕກຕ່າງສາມຈຸດ:

- ຖ້າການສົ່ງ-ຮັບບໍ່ຮອງຮັບຂໍ້ຄວາມຄວບຄຸມ `TLS_GET_RECORD_TYPE` (cmsg ຂອງ `recvmsg`), ບັນທຶກຄວບຄຸມຫຼັງການແຊກມື (ເຊັ່ນ TLS 1.3 `NewSessionTicket`, `close_notify`) ຈະເຮັດໃຫ້ການອ່ານຂອງເຄຣນລົ້ມເຫຼວດ້ວຍ `EIO`, ບໍ່ແມ່ນກັບຄືນເປັນຂໍ້ຄຳປະກາດ. ຫຼັງຈາກຖ່າຍໄປເຄຣນ ຖ້າຝ່າຍໃຊ້ເບື້ອງຕໍ່ໄຜ່າຍອ່ານດ້ວຍ `recv`/`read` ດັ່ງເດີມ ຕ້ອງຕັ້ງ `send_tls13_tickets = 0`.
- ເຄຣນບໍ່ສາມາດສົ່ງ `close_notify` ໂດຍກົງໄດ້, `shutdown` ຫຼັງຖ່າຍໄປເຄຣນ ຈະເຮັດພຽງ TCP ປິດເຕີມກາງ.
- KeyUpdate ແລະ ກັກສະໜາມຕໍ່ຕາຍ ຖືກປ່ອຍອອກຮ່ວມກັບເມື່ອຍສະຖານະຊ້າງຜູ້ໃຊ້, ຫຼັງຖ່າຍໄປເຄຣນ ບໍ່ຮັກສາອີກ.

## ໂຄງສ້າງໂມດູລ

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ແລະ ເຄື່ອງຂັບເມື່ອຍສະຖານະ.
- `src/ktls.rs`: ການປ່ຽນແປງແປ້ກະແພເປັນ `KtlsKey` ດ້ວຍ Rust ດຽວ, ແລະ ການສອບສວນໂປຣໂທຄອນັ້ນແທນພາກເທິງຂອງເຄຣນ Linux.
- `src/error.rs`: `TlsError` ແລະ ການແທນໄປ `io::Error`.
- `examples/tls_echo.rs`: ຕົວຢ່າງສົມບູນສະແດງການແຊກມື, ແພ້ຄືນ ແລະ ການປິດ.

## ການໃຊ້

ຜູ້ສະໜັງໃຊ້ໃຊ້ `TlsConnector::connect`, ຜູ້ບໍລິການໃຊ້ `TlsAcceptor::accept`. ສອງຝ່າຍຮັບຮູ້ສຸມທີ່ປະຕິບັດ `TlsIo` ໄດ້, ແລະ ສາມາດໃຊ້ກ້ອງເບືອນ `BufPool` ດຽວກັນ.

ຖ້າຕ້ອງການເປີດການຖ່າຍໄປເຄຣນ, ກ່ອນໆໄປເປີດການດຶງແປ້ອອກ, ແລ້ວໃນການສ້າງ Linux ໃຫ້ເປີດຄຸນສົມບັດ `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

ຫຼັງຈາກຕັ້ງ `alpn_protocols` ໃນການຕັ້ງຄ່າ rustls, ການແຊກມືສຳເລັດແລ້ວ ສາມາດສອບສວນຜົນຕົກລົງໄດ້:

```rust
let proto = tls.alpn_protocol();
```

## ແຕກອອກອ່ານ/ຂຽນ

ຫຼັງຈາກການແຊກມືສຳເລັດ ສາມາດແຕກ `TlsStream` ອອກເປັນສອງພາກ, ໃຫ້ການອ່ານ ແລະ ການຂຽນ ເຕີມຂຶ້ນແຕ່ລະຂ້າມ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ຮັບພຽງ `FnOnce(S) -> (R, W)` ໜຶ່ງຕົວ, ດັ່ງນັ້ນຊັ້ນ TLS ບໍ່ຂຶ້ນກັບປະເພດຊັອເຄັດສະເພາະ, ເສັ້ນລໍກັບໃດກໍໄດ້ທີ່ແຕກການສົ່ງ-ຮັບໄດ້.

ສອງພາກໃຊ້ແປ້ສະຖານະ TLS ແລະ ພະຕະໝານໜຶ່ງສອງທາງ: ອ່ານຂໍ້ຄຳລັບໃຊ້ພຽງພະຕະໝານອ່ານ, ສົ່ງບັນທຶກໃຊ້ພຽງພະຕະໝານຂຽນ, ຕາໜ່ວຍໜຶ່ງລໍເຄືອຂ້າມ ຕາໜ່ວຍອື່ນຍັງສົ່ງໄດ້. ແຕ່ລະພາກໃຫ້ `is_ktls_offloaded`, `user_tls_size` ແລະ `alpn_protocol`. ALPN ຫຼັງແຕກອອກ ຖືກຕອບດ້ວຍເຄື່ອງກັກໜຶ່ງບາຍ, ປະຕິບັດການນອກເນີນ `h2`, `http/1.1` ຖືກແຈ້ງໂດຍ `TlsStream` ກ່ອນແຕກພຽງ.

ຕົວຢ່າງສົມບູນທີ່ດາວໃຊ້ໄດ້ລຸ່ມນີ້ ປະສານກັບ `examples/tls_echo.rs`:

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
