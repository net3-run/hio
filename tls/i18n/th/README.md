[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

ชั้น TLS ของ hio ขับเคลื่อน state machine แบบไม่มีบัฟเฟอร์ของ [rustls](https://docs.rs/rustls) โดยตรง ทำงานบนสตรีม `AsyncReadRent + AsyncWriteRent` ใดก็ได้ ไม่ต้องกันพื้นที่บัฟเฟอร์รับส่ง 16 KB ต่อการเชื่อมต่ออีกต่อไป。

เมื่ออ่านข้อมูลเข้ารหัสเข้าบล็อกของบัฟเฟอร์พูลแล้ว ส่งต่อให้ rustls ประมวลผลที่ตำแหน่งเดิมทันที ส่วนข้อความชัดเจนที่ถอดรหัสแล้วเขียนตรงเข้าบัฟเฟอร์ของผู้เรียกใช้; เมื่อใช้บล็อกหมดแล้วส่งคืนสู่พูลทันที การเชื่อมต่อ keep-alive ที่ว่างเปล่าไม่ใช้บล็อกบัฟเฟอร์ใด ๆ state machine ใน user-space มีขนาดประมาณ 1.2 KB。

เมื่อเปิดฟีเจอร์ `ktls` บน Linux ทันทีที่ handshake เสร็จสิ้น คีย์รับส่งจะถูกส่งต่อไปยังเคอร์เนล: การป้องกัน record ย้ายเข้า socket, หน่วยความจำ TLS ใน user-space ลดเหลือ 0, `send_file` และ zero-copy sender อื่น ๆ สามารถทำงานบนการเชื่อมต่อที่เข้ารหัสแล้วได้โดยตรง。

## ลักษณะหลัก

- State machine แบบไม่มีบัฟเฟอร์: การเชื่อมต่อเก็บเพียงสถานะและตารางคีย์ของ rustls เท่านั้น ไม่มี record double-buffer ที่ขยายได้。
- ไม่ใช้ทรัพยากรเมื่อว่าง: จินตนาเข้ารหัส (`rx_buf`) และข้อความชัดเจนที่เก็บชั่วคราว (`PlainBuf`) เป็นบล็อกอิสระสองบล็อกที่ขอใช้ตามความต้องการ เมื่อแต่ละบล็อกว่างเปล่าหรือใช้งานเสร็จจะส่งคืน `BufPool` ทันที `live_block_cnt` กลับเป็น 0; จินตนาเข้ารหัสเริ่มจาก 4 KB แล้วขยายตามความต้องการ。
- อ่าน/เขียนแบบสตรีมระดับ record: อ่านหรือเขียนครั้งละหนึ่ง record, บัฟเฟอร์ใหญ่จะแบ่งอัตโนมัติ, ส่วนที่เหลือของข้อความชัดเจนในบัฟเฟอร์เล็กจะเก็บไว้สำหรับการอ่านครั้งถัดไป。
- การ half-close ที่สะอาด: `shutdown` ในเส้นทาง user-space จะส่ง `close_notify` ก่อน แล้วจึงปิดด้านเขียนระดับล่าง; เมื่ออีกฝ่ายปิดแล้ว การอ่านจะคืนค่า 0 หากถูกตัดจะรายงาน `UnexpectedEof`。
- Offload ไปเคอร์เนล: ในฟีเจอร์ `ktls` จะตรวจจับโมดูล `tls` ของเคอร์เนลโดยอัตโนมัติ เมื่อ handshake เสร็จสิ้นและไม่มีข้อมูลเหลือค้างจะสลับไปใช้เคอร์เนล; หากเคอร์เนลไม่รองรับจะอยู่ใน user-space อย่างราบรื่น。
- Pass-through driver: `TlsStream` ส่งต่อ `AsDriverSock` ทำให้ `hio_fs::send_file` สามารถเขียนลงบนสตรีม TLS ได้โดยตรง。
- การเจรจา ALPN: `alpn_protocol` คืนค่าโปรโตคอลแอปพลิเคชันที่เลือกใน handshake; `h2` และ `http/1.1` ถูกเก็บในมาร์คเกอร์หนึ่งไบต์ อ่านได้แม้หลัง offload ไปเคอร์เนลแล้ว。
- Split แบบ full-duplex: `into_split_with` แยกการเชื่อมต่อออกเป็นสองครึ่ง (อ่าน/เขียน) ตาม closure ที่ผู้ใช้ให้มา ทั้งสองด้านแบ่งปันสถานะ TLS ตัวเดียวกัน แต่ละทิศทางมี single-core gate หนึ่งตัว การอ่านและเขียนสามารถดำเนินไปพร้อมกันได้。

## ความหมายหลัง offload ไปเคอร์เนล

หลังส่งการป้องกัน record ไปยังเคอร์เนลแล้ว user-space ไม่ได้ parse TLS record ใด ๆ อีก ทำให้เกิดความแตกต่างสามจุด:

- หากการรับส่งไม่รองรับ control message `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg) control record หลัง handshake (เช่น TLS 1.3 `NewSessionTicket`, `close_notify`) ทำให้การอ่านของเคอร์เนลล้มเหลวด้วย `EIO` แทนที่จะคืนค่าเป็นข้อความชัดเจน เซิร์ฟเวอร์หลัง offload หากอีกฝ่ายอ่านด้วย `recv`/`read` ธรรมดา ควรตั้ง `send_tls13_tickets = 0`。
- เคอร์เนลไม่สามารถส่ง `close_notify` ออกมาเองได้ `shutdown` หลัง offload ทำเพียง TCP half-close。
- คีย์ KeyUpdate และ cache บัตรเซสชันถูกปล่อยพร้อม state machine ใน user-space ไม่มีการดูแลหลัง offload แล้ว。

## โครงสร้างโมดูล

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` และ state machine driver。
- `src/ktls.rs`: การแปลง traffic key เป็น `KtlsKey` แบบ pure Rust และการตรวจจับ upper-layer protocol ของโมดูล `tls` ในเคอร์เนล Linux。
- `src/error.rs`: `TlsError` และการ map ไปเป็น `io::Error`。
- `examples/tls_echo.rs`: ตัวอย่างครบถ้วนของ handshake, echo และปิดการเชื่อมต่อ。

## การใช้งาน

ฝั่งไคลเอนต์ใช้ `TlsConnector::connect` ฝั่งเซิร์ฟเวอร์ใช้ `TlsAcceptor::accept` ทั้งสองรับสตรีมใดก็ได้ที่ implement `TlsIo` และสามารถแชร์ `BufPool` ตัวเดียวกันได้。

若要เปิดใช้ offload ไปเคอร์เนล ให้เปิด key extraction ก่อน แล้วเปิดฟีเจอร์ `ktls` ในการ build บน Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

ตั้งค่า `alpn_protocols` ในการตั้งค่า rustls แล้ว หลัง handshake เสร็จสิ้นสามารถตรวจสอบผลการเจรจาได้:

```rust
let proto = tls.alpn_protocol();
```

## การแยกการอ่าน/เขียน

หลัง handshake เสร็จสิ้น สามารถแยก `TlsStream` ออกเป็นสองส่วน ให้การอ่านและเขียนดำเนินไปแต่ละทาง:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` รับเฉพาะ `FnOnce(S) -> (R, W)` ตัวเดียว ดังนั้นชั้น TLS ไม่พึ่งพาชนิด socket เฉพาะ closure ใดที่แยกการรับส่งได้ก็ใช้ได้。

ทั้งสองส่วนแบ่งปันสถานะ TLS และ single-core gate ทั้งสองทิศทาง: การอ่านข้อมูลเข้ารหัสใช้เพียง read gate, การส่ง record ใช้เพียง write gate ฝั่งหนึ่งรอเน็ตเวิร์กอีกฝั่งยังสามารถส่งได้ แต่ละส่วนมี `is_ktls_offloaded`, `user_tls_size` และ `alpn_protocol` ALPN หลังแยกจะตอบจากแคชหนึ่งไบต์ โปรโตคอลนอกเหนือจาก `h2` และ `http/1.1` จะรายงานโดย `TlsStream` ก่อนแยกเท่านั้น。

ตัวอย่างรันได้ครบถ้วนด้านล่างตรงกับ `examples/tls_echo.rs`:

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
