# hio_ctrl_c

Giao diện terminal, vòng lặp game hoặc chương trình kết xuất thường không thể `.await` giữa một khung hình; khi nhận `Ctrl+C`, tiến trình sẽ bị chấm dứt ngay giữa quá trình xuất dữ liệu, khiến trạng thái terminal không kịp được khôi phục.

`hio_ctrl_c` thiết lập một lần cơ chế lắng nghe tín hiệu cho runtime [hio](https://crates.io/crates/hio), ghi `Ctrl+C` (cùng `SIGTERM` trên Unix) vào một chốt không dùng khóa có thể chia sẻ giữa các nhân; mã nghiệp vụ chỉ cần chủ động thăm dò sau khi mỗi khung hình kết thúc.

Chặn tín hiệu chỉ trì hoãn thời điểm kết thúc, không làm mất yêu cầu thoát: sau khi phát hiện tín hiệu, phía gọi sẽ quyết định khôi phục terminal, lưu tiến độ hay thoát trực tiếp.

## Sử dụng

Xem mã minh họa tại [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)。

Chạy lệnh: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Chờ Ctrl+C và báo cáo kết quả
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` phải chạy bên trong runtime hio; trả về `false` nghĩa là hiện không có runtime, khi đó hành vi mặc định của hệ điều hành vẫn giữ nguyên.

### Thăm dò trong vòng lặp khung hình

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Vẽ một khung hình, sau đó kiểm tra xem có nhận được tín hiệu ngắt hay không
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` chỉ thực hiện một thao tác đọc acquire, không cấp phát bộ nhớ, không khóa, nên có thể được gọi mỗi khung hình ngay cả trên hot path.

### Thông báo giữa các nhân

`flag()` trả về `hio::signal::ShutdownFlag` bên dưới; chi phí clone chỉ là một thao tác đếm tham chiếu, có thể giao cho các nhân thực thi khác hoặc các luồng blocking để thăm dò.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Chuyển flag cho các nhân khác cần nhận biết yêu cầu thoát
  while !flag.hit() {
    // ...
  }
}
```

### Thực hiện dọn dẹp một lần trước khi thoát

`watch_with` gọi closure khi nhận tín hiệu đầu tiên, phù hợp để khôi phục terminal, đẩy dữ liệu xuống đĩa hoặc in số liệu thống kê; các tín hiệu lặp lại sẽ không kích hoạt lại.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Khôi phục terminal, lưu tiến độ
  }));
  // Vòng lặp chính
}
```

Khi cần đồng thời lắng nghe `SIGTERM` của Unix, hãy chuyển sang dùng `watch_shutdown` hoặc `watch_shutdown_with`.

## Giao diện

### CtrlC

Chốt có thể clone và các điểm truy cập dùng để lắng nghe.

- `CtrlC::new()`: tạo một chốt ở trạng thái rảnh, không cài đặt trình xử lý tín hiệu.
- `watch()`: cài đặt cơ chế lắng nghe `Ctrl+C` trong runtime hio hiện tại, trả về kết quả cho biết cài đặt có thành công hay không.
- `watch_shutdown()`: lắng nghe thêm `SIGTERM` của Unix, trên Windows chỉ lắng nghe `Ctrl+C`.
- `hit()`: cho biết chốt đã được đặt bởi tín hiệu hoặc yêu cầu thủ công hay chưa.
- `set()`: đặt chốt thủ công, có thể dùng để kiểm thử, tùy chỉnh phím bấm hoặc chuyển tiếp các nguồn thoát khác.
- `flag()`: clone `ShutdownFlag` bên dưới để các nhân khác thăm dò.

Mỗi lần gọi `watch` / `watch_shutdown` sẽ cài đặt một tác vụ lắng nghe độc lập; tác vụ thuộc về runtime hiện tại và được duy trì trong suốt vòng đời của runtime.

### watch_with và watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Cài đặt cơ chế lắng nghe trong runtime hiện tại và thực thi `on_signal` một lần khi nhận tín hiệu đầu tiên. Closure chạy trong tác vụ tín hiệu và không được chặn; khi cần dọn dẹp bất đồng bộ, phải đánh thức tác vụ nghiệp vụ thông qua một kênh.

Trả về `false` nghĩa là hiện không có runtime hio và cơ chế lắng nghe chưa được cài đặt.

## Quan hệ với hio::signal

Chốt trực tiếp tái sử dụng `hio::signal::ShutdownFlag`, không có kênh hoặc khóa thứ hai nào:

- `CtrlC` chỉ là một lớp bao bọc mỏng quanh `ShutdownFlag`, chịu trách nhiệm tìm trình điều khiển của runtime hiện tại khi gọi `watch`.
- Backend tín hiệu, loại bỏ trùng lặp và đánh thức giữa các nhân do `hio::signal` cung cấp; crate này không đăng ký bất kỳ trạng thái toàn cục nào.
- Hỗ trợ Unix và Windows; các nền tảng đích khác sẽ báo lỗi tại thời điểm biên dịch.
