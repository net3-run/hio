[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Lớp TLS của hio. Nó trực tiếp điều khiển máy trạng thái không bộ đệm của [rustls](https://docs.rs/rustls), chạy trên bất kỳ luồng `AsyncReadRent + AsyncWriteRent` nào và không còn duy trì bộ đệm thu/phát 16 KB cho mỗi kết nối.

Sau khi bản mã được đọc vào một khối trong pool bộ đệm, nó được đưa nguyên tại chỗ cho rustls xử lý; bản rõ giải mã được ghi trực tiếp vào bộ đệm của phía gọi; khối được trả về pool ngay khi dùng hết. Các kết nối keep-alive nhàn rỗi không chiếm bất kỳ khối bộ đệm nào, máy trạng thái ở không gian người dùng chỉ chiếm khoảng 1,2 KB.

Trên Linux, sau khi bật tính năng `ktls`, ngay khi bắt tay hoàn tất, các khóa thu/phát sẽ được chuyển cho kernel: việc bảo vệ bản ghi chuyển vào socket, bộ nhớ TLS ở không gian người dùng giảm xuống 0, các trình gửi zero-copy như `send_file` có thể tác động trực tiếp lên kết nối đã được mã hóa.

## Tính năng cốt lõi

- Máy trạng thái không bộ đệm: kết nối chỉ giữ trạng thái và bảng khóa của rustls, không có bộ đệm kép bản ghi có thể mở rộng.
- Không chiếm bộ nhớ khi nhàn rỗi: cửa sổ bản mã (`rx_buf`) và bản rõ lưu tạm (`PlainBuf`) là hai khối được cấp phát độc lập theo nhu cầu; mỗi khối được trả ngay về `BufPool` khi đã xả hết hoặc nhàn rỗi, `live_block_cnt` trở về 0; cửa sổ bản mã bắt đầu từ 4 KB và tăng theo nhu cầu.
- Đọc/ghi dạng luồng ở cấp bản ghi: mỗi lần đọc hoặc ghi xử lý một bản ghi, bộ đệm lớn được tự động chia nhỏ, phần bản rõ còn dư do bộ đệm nhỏ sẽ được lưu tạm đến lần đọc tiếp theo.
- Đóng một chiều gọn gàng: ở đường xử lý không gian người dùng, `shutdown` gửi `close_notify` trước rồi mới đóng hướng ghi bên dưới; sau khi phía đối diện đóng, thao tác đọc trả về 0, còn nếu dữ liệu bị cắt cụt thì báo lỗi `UnexpectedEof`.
- Offload xuống kernel: với tính năng `ktls`, hệ thống tự động dò module `tls` của kernel; khi bắt tay hoàn tất và không còn dữ liệu tồn đọng thì chuyển sang kernel; nếu kernel không hỗ trợ thì tiếp tục ở không gian người dùng một cách liền mạch.
- Chuyển tiếp driver: `TlsStream` chuyển tiếp `AsDriverSock`, nên `hio_fs::send_file` có thể thao tác trực tiếp trên luồng TLS.
- Thương lượng ALPN: `alpn_protocol` trả về giao thức ứng dụng được chọn trong quá trình bắt tay; `h2` và `http/1.1` được lưu dưới dạng cờ một byte, vẫn có thể đọc sau khi offload xuống kernel.
- Tách song công toàn phần: `into_split_with` dùng closure do phía gọi cung cấp để chia kết nối thành hai nửa đọc và ghi; hai phía dùng chung cùng một trạng thái TLS, mỗi hướng có một gate đơn lõi, nên đọc và ghi có thể tiến triển đồng thời.

## Ngữ nghĩa sau khi offload xuống kernel

Sau khi việc bảo vệ bản ghi được chuyển cho kernel, không gian người dùng không còn phân tích bất kỳ bản ghi TLS nào, dẫn đến ba điểm khác biệt sau:

- Nếu lớp truyền tải không hỗ trợ thông điệp điều khiển `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), các bản ghi điều khiển sau bắt tay (chẳng hạn TLS 1.3 `NewSessionTicket`, `close_notify`) sẽ khiến thao tác đọc ở kernel thất bại với `EIO`, thay vì được trả về dưới dạng bản rõ. Với server đã offload, nếu phía đối diện dùng `recv`/`read` thông thường để đọc, cần đặt `send_tls13_tickets = 0`.
- Kernel không thể chủ động gửi `close_notify`, nên `shutdown` sau khi offload chỉ thực hiện đóng một chiều TCP.
- KeyUpdate và bộ nhớ đệm session ticket được giải phóng cùng với máy trạng thái ở không gian người dùng, và không còn được duy trì sau khi offload.

## Cấu trúc module

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` và trình điều khiển máy trạng thái.
- `src/ktls.rs`: phép chuyển đổi thuần Rust từ khóa lưu lượng sang `KtlsKey`, cùng việc dò giao thức tầng trên `tls` của kernel Linux.
- `src/error.rs`: `TlsError` và ánh xạ sang `io::Error`.
- `examples/tls_echo.rs`: minh họa đầy đủ quy trình bắt tay, echo và đóng kết nối.

## Sử dụng

Phía client dùng `TlsConnector::connect`, phía server dùng `TlsAcceptor::accept`. Cả hai đều nhận bất kỳ luồng nào triển khai `TlsIo` và có thể dùng chung một `BufPool`.

Để bật offload xuống kernel, trước tiên hãy bật tính năng trích xuất khóa, rồi bật tính năng `ktls` trong bản dựng Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Sau khi đặt `alpn_protocols` trong cấu hình rustls, bạn có thể truy vấn kết quả thương lượng ngay khi bắt tay kết thúc:

```rust
let proto = tls.alpn_protocol();
```

## Tách đọc/ghi

Sau khi bắt tay hoàn tất, có thể tách `TlsStream` thành hai nửa để việc đọc và ghi tiến triển độc lập:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` chỉ nhận một `FnOnce(S) -> (R, W)`, vì vậy lớp TLS không phụ thuộc vào kiểu socket cụ thể; bất kỳ closure nào có thể tách kênh truyền tải đều dùng được.

Hai nửa dùng chung trạng thái TLS và hai gate đơn lõi cho hai hướng: đọc bản mã chỉ chiếm gate đọc, gửi bản ghi chỉ chiếm gate ghi; khi một đầu đang chờ mạng, đầu kia vẫn có thể gửi. Mỗi nửa đều cung cấp `is_ktls_offloaded`, `user_tls_size` và `alpn_protocol`. Sau khi tách, ALPN được trả về từ bộ nhớ cache một byte; các giao thức ngoài `h2`, `http/1.1` chỉ được `TlsStream` báo cáo trước khi tách.

Ví dụ hoàn chỉnh có thể chạy dưới đây tương ứng với `examples/tls_echo.rs`:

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
