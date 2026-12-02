[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Trình khách HTTP cục bộ luồng của hio.

Nó đặt URL cùng pool kết nối, báo văn HTTP/1.1, multiplexing HTTP/2, HPACK, DNS, TLS và JSON vào cùng một lớp, nhưng mỗi thành phần độc lập với nhau: mỗi kết nối chỉ thuộc về một nhân, trạng thái do `Rc`, `RefCell`, `Cell` quản lý, đường nóng không dùng khóa hay thao tác nguyên tử.

Tầng trên có thể viết `get`, `post` và `.await` như các trình khách thông thường, tầng dưới vẫn tái sử dụng pool kết nối đơn nhân và kết nối multiplexing; middleware dùng `AsyncFn` của Rust 2024 để tổ hợp, toàn bộ chuỗi được đơn thái hóa ở thời biên dịch, không sinh ra `Box<dyn ...>`.

## Các đặc điểm cốt lõi

- Đơn nhân không khóa: pool kết nối, bảng luồng, cửa sổ lưu lượng đều được mô hình hóa theo quyền sở hữu luồng, không chia sẻ chéo nhân.
- Tái sử dụng kết nối: kết nối HTTP/1.1 nhàn rỗi được thu hồi theo miền, sau khi thân phản hồi `keep-alive` được đọc sạch thì tự động trả về pool; kết nối HTTP/2 được giữ thường trú và tái sử dụng theo miền.
- Hòa đàm giao thức tự động: TLS cung cấp `h2` và `http/1.1` theo `AlpnPolicy`, sau bắt tay chọn kết nối multiplexing hay báo văn theo `alpn_protocol`; mã rõ có thể dùng tri thức trước HTTP/2.
- Zero-copy upload: `.body_file(file, offset, len)` trên kết nối mã rõ hoặc offload nhân dùng `send_file`; trên TLS phía người dùng tự động chuyển về đọc/ghi mã hóa, tuyệt đối không bỏ qua bảo vệ ghi.
- Zero-copy receive: `chunk_managed` của HTTP/2 trực tiếp trả về khối khung đã pool; HTTP/1.1 sao chép một bản từ cửa sổ đọc kết nối rồi trả lại cửa sổ ngay lập tức.
- Middleware đơn thái hóa: `AsyncFn`, `Next`, `pipe` và `Middleware` tạo thành ống pipeline không đóng hộp, retry, timeout và header xác thực đều được nội tuyến ở thời biên dịch.
- Bảo vệ báo văn nghiêm ngặt: `Content-Length` xung đột, `Transfer-Encoding` và `Content-Length` đồng thời tồn tại, obs-fold và các rủi ro tống tiền yêu cầu đều bị từ chối.
- JSON tùy chọn: chỉ đưa vào `sonic-rs` khi bật đặc tính `json`, build mặc định không có phụ thuộc JSON.

## Bắt đầu nhanh

Ví dụ dưới đây tương ứng với `examples/req_basic.rs`, khởi động server keep-alive trên backend mô phỏng xác định, lần lượt minh họa middleware retry, middleware header xác thực, `get`/`post` cục bộ luồng và `into_buf`.

```rust
//! Trình diễn HTTP/1.1 chạy trên backend mô phỏng xác định.
//!
//! Chương trình trước tiên khởi động server keep-alive trong tiến trình, cố tình cắt ngắn phản hồi đầu tiên để middleware retry có việc làm,
//! sau đó gửi yêu cầu lần lượt qua trình khách có kiểu và hàm tiện ích cục bộ luồng.
//! Toàn bộ quá trình không chạm socket thực, vì vậy chạy xong được ngay trên mọi nền tảng.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// Số byte tối đa server đọc mỗi lần trong trình diễn.
const READ_CHUNK: usize = 4096;

/// Thân phản hồi server trả về sau khi kết nối ổn định.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // Yêu cầu đầu tiên gặp phản hồi bị cắt, middleware retry mở kết nối mới rồi thành công.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // Middleware header chèn một trường vào yêu cầu thường.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Đường tiện ích dùng trình khách mặc định cục bộ luồng.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // Constructor middleware chỉ là giá trị thường; dòng này chỉ minh họa có thể tạo giá trị phụ trợ header mà không giữ trình khách.
    let _mid = header_mid("x-example", "value");
  });
}

/// Tiếp tục đọc thêm byte viết vào `buf`, khi đầu vào kết thúc trả về `false`.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// Đọc một header yêu cầu và trả về độ dài của nó.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// Phục vụ yêu cầu keep-alive; phản hồi đầu tiên cố tình bị cắt.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## Cờ đặc tính

Mặc định không kích hoạt bất kỳ phụ thuộc tùy chọn nào.

- `json`: kích hoạt codec `sonic-rs`, thêm `.json_body()`, `Response::json()` và `DefaultResponse::json()`.
- `tls`: kích hoạt `hio_tls` và `rustls`, thêm HTTPS, hòa đàm ALPN và `ClientBuilder::with_tls_cfg`.
- `ktls`: trên nền `tls`, giao lớp ghi TLS cho nhân Linux, sau bắt tay kết nối không còn chiếm trạng thái TLS phía người dùng; khi nhân chưa tải module `tls` thì tự động chuyển về phía người dùng.

Trong phần phụ thuộc `Cargo.toml` mở theo nhu cầu, ví dụ bật đồng thời JSON và TLS: `features = ["json", "tls"]`.

## Trình khách

`ClientBuilder::new(driver)` nhận một driver, sau khi build được `Client` có thể nhân bản. Nhân bản chỉ tăng bộ đếm tham chiếu một lần, tất cả handle chia sẻ pool kết nối, trình phân tích và cấu hình TLS.

Cấu hình thường dùng:

- `with_timeout(Duration)`: hạn mức mặc định cho toàn bộ yêu cầu, `.timeout()` có thể ghi đè theo yêu cầu.
- `with_pool_cfg(PoolCfg)`: giới hạn kết nối nhàn rỗi theo miền và toàn cục, thời gian sống nhàn rỗi.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` hoặc `H2PriorKnowledge`.
- `with_default_header(name, value)`: chèn khi yêu cầu thiếu trường này.
- `with_max_redirect(u32)`: mặc định 5; đặt 0 thì không theo redirect.
- `with_resolver(Resolver)`: thay trình phân tích DNS mặc định.
- `with_clock(Rc<dyn Clock>)`: thay đồng hồ dùng cho mốc thời gian nhàn rỗi, trong test xác định truyền driver mô phỏng.
- `with_tls_cfg(ClientConfig)`: dùng cấu hình rustls do người gọi build; khi build vẫn ghi đè `alpn_protocols` và bật trích xuất khóa lưu lượng.
- `with_root_cert(der)`: thêm một neo tin cậy DER vào cấu hình mặc định.

Bộ chứng chỉ gốc cấu hình TLS mặc định là rỗng, HTTPS phải cung cấp tường minh neo tin cậy hoặc cấu hình đầy đủ, nếu không bắt tay sẽ thất bại do không thể xác thực chứng chỉ máy chủ.

```rust
// system_root_li() đọc kho chứng chỉ nền tảng, trả về danh sách CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Cũng có thể chỉ gọi .with_root_cert(der) thêm một neo tin cậy đơn lẻ.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` cung cấp `get`, `post`, `put`, `delete`, `head` và `request(method, url)`. Các phương thức của `RequestBuilder` đều là chuỗi:

- `header(name, value)`: chèn thêm trường, tên thống nhất chuyển chữ thường.
- `body_buf(impl IoBuf)`: sao chép tiền tố nhìn thấy thành thân bộ nhớ.
- `body_local(LocalBuf)`: trực tiếp chuyển giao thân bộ nhớ, không sao chép thêm.
- `body_file(file, offset, len)`: dùng vùng file làm thân yêu cầu.
- `timeout(Duration)`: ghi đè hạn mức yêu cầu này.
- `json_body(&T)`: chuẩn hóa thành thân JSON và đặt nội dung loại.
- `send()`: gửi qua ống pipeline mặc định.
- `send_with(mid)`: vòng thêm một lớp middleware ngoài `Client::execute`.
- `into_request()`: chỉ phân tích URL và trả về `Request`, tiện cho tổ hợp dịch vụ tùy chỉnh.

`Response` phơi bày:

- `status()`: `StatusCode`, có `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` và `is_informational()`.
- `header(name)`: tìm trường đầu tiên theo tên, không phân biệt hoa thường.
- `header_li()`: trả về toàn bộ view trường theo thứ tự trên dây.
- `chunk_managed()`: trả về phân đoạn `LocalBuf` tiếp theo, khi kết thúc trả về `None`.
- `into_buf()`: gộp thân phản hồi còn lại vào một `LocalBuf`.
- `json::<T>()`: giải mã thân phản hồi còn lại thành JSON.

Loại thân yêu cầu và mã trạng thái lần lượt là `Body`, `Method`, `StatusCode` và `HeaderPair`; `Method::custom` sẽ kiểm tra cú pháp token của RFC 9110 cho phương thức tùy chỉnh.

## Middleware

Middleware dựa trên `AsyncFn`: dịch vụ là bất kỳ `AsyncFn(Request) -> Result<Response>`, middleware là `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` tổ hợp hai bên, `Middleware` tiếp tục bọc kết quả tổ hợp, toàn bộ chuỗi không có phân phát động.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware cần lưu cấu hình dùng `Mid` để thực hiện: phương thức `run` của nó dùng dịch vụ nội bộ làm tham số generic, vì vậy hàm phụ trợ không cần đặt tên kiểu dịch vụ cụ thể, vẫn hoàn toàn đơn thái hóa.

- `retry_mid(RetryCfg)`: chỉ retry phương thức idempotent; mặc định retry hai lần. `RetryCfg` hỗ trợ `with_max_retry`, `with_delay`, `with_backoff` và `with_retry_if`, bộ xác định tích hợp bao phủ `UnexpectedEof`, kết nối bị reset, ống gãy và timeout. Yêu cầu thân không tái phát (như file đang mở) sẽ không được retry.
- `timeout_mid(Duration)`: hạn mức cho một lần thử, timeout trả về `ReqError::Timeout`.
- `header_mid(name, value)`: chèn khi thiếu trường này.
- `bearer_auth_mid(token)`: chèn `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` kết nối middleware `AsyncFn` thô, `Middleware::with_mid` kết nối constructor `Mid`, cả hai có thể tổ hợp chuỗi xen kẽ.

## Trình khách mặc định cục bộ luồng

`install_default_client(client)` cài một trình khách cụ thể vào luồng hiện tại, `clear_default_client()` xóa. Sau đó có thể gọi trực tiếp hàm tự do, không cần giữ trình khách một cách tường minh:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Hàm tự do bao gồm `get`, `post`, `put`, `delete`, `head` và `request(method, url)`, trả về `DefaultRequestBuilder`, sau gửi được `DefaultResponse`. Ổ chứa mặc định dùng `thread_local! { LazyCell<RefCell<Option<...>>> }` lưu trữ, khi không dùng thì không cấp phát.

Đường tiện ích này cần xóa kiểu driver cụ thể, vì vậy mỗi lần gọi đóng hộp một future cục bộ; trình khách có kiểu `Client` và toàn bộ ống middleware giữ zero-boxing. Khi chưa cài trình khách, gửi trả về `ReqError::NoDefaultClient`.

## Tái sử dụng kết nối và hòa đàm giao thức

Kết nối HTTP/1.1 được đưa vào `ConnPool` theo miền. Khi thân phản hồi được đọc sạch và `keep-alive` còn hiệu lực, hợp đồng thuê dùng `mark_reusable` trả về pool; kết nối bị bỏ trước, lỗi giao thức hay timeout sẽ đóng ngay lập tức. Hook thu hồi 1 Hz trên trình thực thi sẽ dọn kết nối nhàn rỗi hết hạn, `Client::idle_conn_cnt()`, `idle_site_cnt()` có thể quan sát trạng thái pool.

Kết nối HTTP/2 được lưu theo miền trong bản đồ đơn nhân, nhiều yêu cầu trên cùng một kết nối mỗi cái giữ `H2Stream` độc lập. Khi kết nối nhận `GOAWAY`, lỗi truyền hoặc đóng, lần tìm kiếm tiếp theo sẽ loại bỏ và tạo mới theo nhu cầu; bản đồ có giới hạn theo miền, khi vượt sẽ loại trước kết nối không khả dụng.

Khi chọn giao thức:

- Mã rõ kèm `H2PriorKnowledge`: tách trực tiếp `TcpStream`, gửi tri thức trước HTTP/2.
- Mã rõ kèm chiến lược khác: dùng HTTP/1.1.
- TLS: sau bắt tay đọc ALPN; hòa đàm ra `h2` thì tách luồng TLS vào HTTP/2, nếu không dùng HTTP/1.1.

Khi host URL là literal IPv4 hoặc IPv6 thì kết nối trực tiếp, không phát DNS query; host khác xử lý theo Happy Eyeballs v2 của RFC 8305: truy vấn song song AAAA và A, sắp xếp xen kẽ theo gia đình, mỗi 250 mili giây phát kết nối tiếp theo, người thành công đầu tiên thắng và hủy các thử còn lại. Truy vấn một gia đình thất bại hay rỗng đều không kéo chậm gia đình kia.

Redirect mặc định tối đa 5 bước, hỗ trợ 301, 302, 303, 307, 308. Yêu cầu không idempotent của 303 và 301/302 sẽ chuyển thành `GET` và bỏ thân yêu cầu, đồng thời xóa trường mô tả thân đó; 307/308 giữ phương thức và thân có thể tái phát, khi không thể tái phát thì trả nguyên phản hồi. `Location` tương đối hợp nhất theo RFC 3986, chỉ trích dẫn fragment dạng `#fragment` giữ đường dẫn và chuỗi hỏi hiện tại, bước chéo nguồn sẽ xóa `authorization`, `cookie`, `proxy-authorization` và `host` cũ. Khi hết bước trả `ReqError::TooManyRedirect`; đặt `with_max_redirect` bằng 0 thì không theo, trả trực tiếp phản hồi `3xx`.

## Cấu trúc module

- `src/client.rs`: trình khách, builder, yêu cầu và phản hồi, trình khách mặc định và phân phát giao thức.
- `src/mid.rs`: middleware `AsyncFn`, `Next`, `pipe`, `Middleware` và retry, timeout, chèn header.
- `src/auth.rs`: phân tích URL và authority inline 24 byte.
- `src/pool.rs`: pool kết nối nhàn rỗi kiểm soát theo miền và tổng lượng cùng hook thu hồi.
- `src/h1.rs`: quét báo văn HTTP/1.1, phân tích header, giải mã phân khối và mã hóa yêu cầu.
- `src/hpack.rs`: bảng tĩnh RFC 7541, mã hóa/giải mã Huffman chuẩn và bảng động 4 KB.
- `src/h2.rs`: mã hóa/giải mã khung RFC 9113, kiểm soát lưu lượng hai chiều, máy trạng thái luồng và lối vào kết nối.
- `src/error.rs`: `ReqError` thống nhất, lỗi phụ thuộc chuyển tiếp minh bạch.
- `tests/client.rs`: use case end-to-end HTTP/1.1, HTTP/2, tải file, redirect, JSON, middleware, trình khách mặc định và TLS.
- `tests/h2.rs`: mã hóa/giải mã HPACK, máy trạng thái khung, kiểm soát lưu lượng, hủy và đánh thức — use case hồi quy.
- `tests/miri_mem.rs`: hủy, retry nửa gói, hủy trăm luồng, thu hồi về không và kiểm toán mật độ nghìn kết nối.

## Kiểm thử

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Phần mô phỏng trong `tests/miri_mem.rs` chạy dưới Tree Borrows và kiểm tra nguồn nghiêm ngặt của Miri; phần loopback thực tạo một nghìn kết nối keep-alive trên Linux và macOS, in `ktls_cnt`, `user_tls_size`, `rss_delta_kb` và `kb_per_conn`, đồng thời xác minh số mô tả trở về điểm khởi đầu. Trên Linux bật `ktls` và nhân đã tải module `tls`, `ktls_cnt` phải là 1000, `user_tls_size` phải là 0; nếu không chuyển về TLS phía người dùng, mỗi kết nối chiếm dưới 2 KB.
