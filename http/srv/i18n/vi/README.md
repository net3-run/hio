# hio_srv

Máy chủ HTTP của hio, mặc định cung cấp HTTP/1.1, và có thể kích hoạt HTTP/2 cùng HTTP/3 thông qua tính năng tương ứng.

Header yêu cầu được phân tích tại chỗ ngay trong cửa sổ đọc; định tuyến và middleware được kết hợp thành kiểu generic tại thời điểm biên dịch; phản hồi hỗ trợ đệm một lần và đẩy luồng. Mỗi kết nối đều được giữ trên core đã chấp nhận nó; trong đường dẫn yêu cầu không có `Arc`, khóa, đối tượng `dyn` hay future đóng hộp.

## Tính năng cốt lõi

- Phân tích header không sao chép: tên trường và giá trị đều là khoảng byte trong cửa sổ đọc, không sao chép thành `String`; quét SIMD, bảng token RFC 9110 và giải mã chunked đến từ `hio_http1`, dùng chung cùng một nhân an toàn với phía client.
- Chống trộm yêu cầu nghiêm ngặt: từ chối `Content-Length` và `Transfer-Encoding` tồn tại đồng thời, độ dài trùng lặp, obs-fold, ký tự điều khiển; đồng thời giới hạn kích thước header và số lượng trường của yêu cầu.
- Hỗ trợ thân yêu cầu rỗng, thân có `Content-Length` và `Transfer-Encoding: chunked`, tất cả đều được giải mã thống nhất thành `LocalBuf`.
- `H1Conn` có thể đọc thân yêu cầu vào một `LocalBuf` hoặc xuất từng khối; đường dẫn `Router` sẽ thu thập toàn bộ thân yêu cầu trước khi phân phát, nên hàm xử lý luôn nhận được nội dung hoàn chỉnh.
- Phản hồi hỗ trợ đệm một lần và đẩy luồng theo khối; handle gửi luồng là `ChunkTx`.
- `StreamBody::deferred` và `ChunkTx::write_head` hỗ trợ trì hoãn ghi header phản hồi; `ChunkTx::release_head` đồng bộ phục vụ guard `Drop`; cả hai cho phép triển khai hàng rào ghi header ở tầng trên.
- Khi ghi vào kết nối thất bại, kênh được đóng ngay lập tức, việc gửi của `ChunkTx` sẽ báo lỗi tức thì, coroutine nghiệp vụ có thể hủy bỏ ngay.
- `Router` generic hỗ trợ `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` và `layer`.
- Tính năng `tls` tùy chọn, hoàn tất bắt tay phía máy chủ dựa trên `hio_tls`.
- Tính năng `h2` tùy chọn, cung cấp máy chủ HTTP/2: HPACK, luồng đa kênh, kiểm soát luồng, phân tích `PRIORITY`, `PING`, `RST_STREAM` và `GOAWAY`.
- Tính năng `h3` tùy chọn, cung cấp máy chủ HTTP/3 dựa trên `hio_quic`: khung RFC 9114, QPACK RFC 9204, lắng nghe song song TCP và UDP trên cùng cổng, cùng phát hiện `Alt-Svc`. Khi tắt tính năng này, không có mã HTTP/3 hay QUIC nào được biên dịch.
- Kết nối TLS được phân phát theo ALPN; kết nối văn bản thuần túy sẽ dò tìm preamble kết nối h2c trước; yêu cầu HTTP/1.1 không cần chờ preamble mà có thể được giao ngay cho trình phân tích HTTP/1.1.
- Phản hồi luồng của HTTP/2 vẫn dùng `ChunkTx` và hàng rào header trì hoãn, kèm phản hồi ngược kiểm soát luồng; khi phía đối tác reset luồng, phía nghiệp vụ sẽ bị hủy ngay lập tức.
- Ngắt máy một cách lịch sự thông qua chốt Ctrl+C/SIGTERM do `hio_signal::ShutdownFlag` và `watch_ctrl_c` cung cấp, chờ các kết nối đang chạy kết thúc trong thời gian trống.

## Sử dụng

Ví dụ sau tương ứng với `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

Crate này chỉ cung cấp `Server::on` và `Server::with_listener` do phía nhận điều khiển tường minh. Các phương thức `bind` và `with_ctrl_c` ngầm lấy runtime hiện tại được cung cấp bởi lớp cửa ngõ [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), tránh việc gói giao thức phụ thuộc ngược vào lớp cửa ngõ.

## Giao diện

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; tham số endpoint QUIC và bảng QPACK của `serve_h3`, giới hạn kết nối và thời gian chờ đều lấy thống nhất từ `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` và `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; trước khi trì hoãn ghi header vẫn có thể gọi `header`, `set_cookie` và `set_status`.
- `Layer` và `Service`: hợp đồng middleware, đóng gói service bên trong theo giá trị.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: giới hạn header và thân yêu cầu, kết nối dài, thời gian chờ đọc một lần, ngân sách tổng cho toàn bộ header, thời gian trống và `with_max_stream_limit`; `with_head_timeout` đặt ngân sách tổng `head_timeout`, lần lượt ràng buộc bắt tay TLS, dò tìm HTTP/2 văn bản thuần túy, preface sau bắt tay, cùng khoảng từ byte header đầu tiên đến header yêu cầu hoàn chỉnh; một header yêu cầu của HTTP/3 cũng chịu cùng ngân sách này; thời gian chờ rảnh keep-alive trên kết nối đã thiết lập vẫn chỉ chịu ràng buộc của `read_timeout`.
## Bố cục tệp

- `src/server.rs`: liên kết `Server`, lắng nghe, ngắt máy lịch sự và phân phát giao thức.
- `src/router.rs`, `src/layer.rs`: định tuyến generic, khớp phương thức và lớp middleware.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: các kiểu chung như ngữ cảnh yêu cầu, thân yêu cầu và phiên bản HTTP.
- `src/response.rs`, `src/write.rs`: phản hồi đệm, `StreamBody`, `ChunkTx` và rào cản ghi tiêu đề.
- `src/h1/`: kết nối và chế độ xem tiêu đề HTTP/1.1; ngữ pháp phân khung, tách trường và giải mã chunked lấy từ `hio_http1`, `scan.rs` chỉ giữ phần đặc thù phía máy chủ.
- `src/h2/`: kết nối và bảng luồng HTTP/2, `conn/` tách theo phân phối, khung, vòng đời, bơm và trạng thái.
- `src/h3/`: chế độ xem tiêu đề và coroutine ghi HTTP/3.

## TLS

Khi bật tính năng `tls`, truyền `hio_tls::TlsAcceptor` vào `Server::with_tls`. Không bật thì không đưa phụ thuộc TLS.

## HTTP/2

Bật tính năng `h2`. Bản dựng mặc định vẫn chỉ chứa HTTP/1.1, không bật thì không thêm phụ thuộc nào.

Kết nối TLS phân phối theo ALPN: đàm phán `h2` vào kết nối HTTP/2, đàm phán `http/1.1` hoặc không đàm phán vào HTTP/1.1, giao thức khác đóng luôn. Máy chủ dùng hằng số tích hợp khai báo danh sách giao thức hỗ trợ:

```rust
// Cấu hình máy chủ rustls liệt kê các giao thức ALPN dịch vụ này hỗ trợ.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Kết nối văn bản thuần dò tiền tố kết nối HTTP/2, so sánh từng byte và dừng ở byte đầu không khớp, nên yêu cầu HTTP/1.1 ngắn không cần chờ byte tiếp theo mà giao luôn cho trình phân tích HTTP/1.1; byte đọc trong quá trình dò được phát lại nguyên vẹn cho trình phân tích đó.

Hàm xử lý đọc `Version::Http2` trong yêu cầu HTTP/2, tiếp tục dùng cùng bộ `Ctx`, `Router`, `Response`, `StreamBody` và `ChunkTx`. Phản hồi đệm mã hóa thành một khung `HEADERS` và khung `DATA` bị ràng buộc bởi kiểm soát luồng; phản hồi luồng tuân rào cản trì hoãn tiêu đề trước khi gửi, sau đó chia từng khối dữ liệu theo kích thước khung phía đối tác và cửa sổ gửi hai cấp kết nối–luồng. Phía đối tác gửi `RST_STREAM` thì hủy luồng ngay, lần `ChunkTx::send` kế tiếp phía nghiệp vụ trả `StreamClosed`. `SrvCfg::with_max_stream_limit` đặt giới hạn luồng đồng thời công bố ra ngoài.

Khi dừng, kết nối gửi `GOAWAY` kèm số luồng từ chối đầu tiên, từ chối luồng mới, chờ luồng đã nhận hoàn tất; bảng luồng trống hoặc cửa sổ trống hết thì đóng kết nối.

## HTTP/3

Bật tính năng `h3` là kết nối được truyền QUIC và ngăn xếp giao thức HTTP/3; không bật thì bản dựng không chứa mã HTTP/3 hay QUIC.

`Server::serve_h3` liên kết socket UDP trên cùng địa chỉ với trình lắng nghe TCP, đồng thời điều khiển cả hai loại truyền. Kết nối HTTP/1.1 và HTTP/2 đi TCP, kết nối QUIC đi UDP rồi chuyển thành luồng yêu cầu HTTP/3. Hai loại truyền dùng chung một `Router`, một công tắc dừng và cùng bộ `Ctx`, `Response`, `StreamBody`, `ChunkTx`: hàm xử lý đọc `Version::Http3`, hành vi còn lại giống hệt HTTP/1.1, HTTP/2. Tiêu đề phản hồi trì hoãn và thân phản hồi luồng vẫn dùng rào cản ghi tiêu đề và ngữ nghĩa hủy như cũ.

Vòng lặp nào kết thúc, `serve_h3` dừng các loại truyền còn lại và trả lỗi gây kết thúc. Dừng bình thường và QUIC trống hết trả `Ok`.

Cấu hình TLS của QUIC phải liệt kê `hio_h3::ALPN_H3`. Máy khách biết điểm cuối qua `Alt-Svc` rồi kết nối UDP cùng cổng.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` và `Response::with_alt_svc` thêm `Alt-Svc: h3=":PORT"; ma=86400` vào phản hồi HTTP/1.1, HTTP/2, HTTP/3. Phản hồi đã có trường `alt-svc` thì giữ nguyên, cổng bằng 0 thì bỏ qua. Nếu proxy ngược kết thúc QUIC, truyền cổng của proxy đó vào.

Máy khách gửi `STOP_SENDING` cho luồng phản hồi, coroutine ghi HTTP/3 được đánh thức ngay. Coroutine ghi bỏ phần nhận thân phản hồi, lần `ChunkTx::send` kế tiếp phía nghiệp vụ trả `StreamClosed`, trình tạo RPC luồng không phải chờ yêu cầu không bao giờ xong.

Khi khởi động lại nóng, điểm cuối QUIC mang thế hệ và số nhân trong DCID do máy chủ phát. Chương trình eBPF `SK_REUSEPORT` gửi gói tin đầu ngắn của thế hệ cũ về socket giữ khóa, gói Initial mới theo thế hệ hiện tại. Công tắc dừng kích hoạt thì điểm cuối cũ gửi `GOAWAY` với số luồng từ chối đầu tiên, từ chối yêu cầu mới, tiếp tục phục vụ mọi luồng đã nhận, thoát khi điểm cuối trống hết.
