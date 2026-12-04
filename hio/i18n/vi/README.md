# hio

Facade runtime bất đồng bộ đơn luồng trên mỗi nhân. Ứng dụng chỉ phụ thuộc vào một crate duy nhất này; backend nền tảng được chọn tĩnh tại thời điểm biên dịch: Linux dùng io_uring hoặc epoll, macOS dùng kqueue, Windows dùng IOCP, bare metal dùng vòng hoàn tất do bo mạch cung cấp.

Tên gói và tên thư viện đều là `hio`. Các ký hiệu kết nối như nhóm lập lịch, nhãn loại kênh và chuyển đổi kTLS được đánh dấu `#[doc(hidden)]`; các hợp đồng backend như `DriverCfg`, `PollMode` nay được bộc lộ qua `hio::r#trait`, bề mặt công khai được xác định theo các mô-đun sau đây.

Các tầng được kích hoạt theo nhu cầu: mạng (TCP/UDP/UDS), tệp tin, DNS, TLS, client HTTP, tín hiệu, hẹn giờ, điều phối liên lõi và kênh truyền. Không có đánh cắp tác vụ toàn cục, cũng không có trạng thái chia sẻ liên lõi; mỗi lõi sở hữu bộ điều khiển, pool đệm và hàng đợi tác vụ riêng, liên lõi chỉ phối hợp qua tin nhắn và đánh thức.

## Đặc điểm cốt lõi

- Phụ thuộc đơn: ứng dụng chỉ viết `use hio::...`, backend và gói domain được lắp ráp tĩnh bằng feature, việc chọn nền tảng không gắn với mỗi lần gọi.
- Độc quyền mỗi lõi: một `Runtime` điều khiển một lõi, tác vụ không yêu cầu `Send`, bộ điều khiển, pool đệm và hàng đợi đều không vượt tuyến trình.
- Các bí danh nền tảng tĩnh: `PlatPlatform`, `PlatDriver` và `PlatTopo` được ràng buộc với hệ thống đích tại thời điểm biên dịch, mã nghiệp vụ dựa vào đó để đơn hình hóa; `PlatWake` là handle đánh thức do `local_wake` trả về.
- Hồ sơ phần cứng: `RuntimeBuilder` suy luận độ sâu vòng, chế độ chờ và giới hạn pool chặn theo cấu hình sẵn có và khám phá phần cứng, `Runtime::profile` báo cáo giá trị hiệu lực thực tế.
- Lệnh nhập kép: `Runtime::block_on` vận hành thủ công, `#[hio::main]` và `#[hio::test]` lắp ráp lệnh nhập đơn lõi hoặc đa lõi đối xứng ở thời điểm biên dịch.
- Đặc tính trực giao: mạng, tệp tin, DNS, TLS, HTTP, tín hiệu, kênh truyền, lưới liên lõi được điều khiển cổng riêng biệt, tầng chưa kích hoạt không đi vào đồ thị phụ thuộc.
- Giao diện bare-metal: dưới `target_os = "none"` biên dịch bằng `#![no_std]` + `alloc`, giữ nguyên kiểu miền, loại bỏ `Runtime` chuyên dụng cho host.

## Sử dụng và giao diện

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Xây dựng runtime đơn lõi, vòng lặp sự kiện gắn với tuyến trình hiện tại.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tác vụ không cần Send, có thể bắt giữ trạng thái đơn tuyến trình như Rc và RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime đơn lõi

`Runtime::new` xây dựng theo cấu hình mặc định; khi cần chỉ định backend, hồ sơ hoặc gắn lõi thì dùng `RuntimeBuilder`.

- `RuntimeBuilder::new`: mặc định `Backend::Auto`, `ProfilePreset::Balanced`, không gắn lõi.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` và `Iocp`; khi chỉ định vòng lặp không được nền tảng hiện tại hỗ trợ, `build` trả về `Unsupported`.
- `preset` / `profile`: chọn hồ sơ, hoặc trực tiếp cài đặt `HardwareProfile` đã suy luận.
- `pin_cpu` / `pin_li` / `numa_local`: gắn với một lõi logic, một nhóm lõi hoặc nút NUMA gần nhất.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: thang đo bánh xe thời gian và hình học vòng.
- `build`: tạo `Runtime`; các thao tác truy vấn hoặc đăng ký bị kernel từ chối sẽ rơi lại, và được `profile` báo cáo trung thực.

`Runtime` cung cấp:

- `block_on`: điều khiển một future trên tuyến trình hiện tại, trong thời gian thực thi cài đặt ngữ cảnh bộ điều khiển hoạt động.
- `spawn` / `spawn_in`: đưa các tác vụ `!Send` vào nhóm lập lịch của nhân hiện tại, trả về `JoinHandle` có thể chờ được; nhóm lập lịch và các núm tinh chỉnh hạn mức được lấy từ `hio::rt::tuning`.
- `spawn_blocking`: giao closure chặn cho pool tuyến trình làm việc khởi tạo trễ của lõi hiện tại.
- `set_group_share` / `group_share`: điều chỉnh phần công bằng của nhóm điều phối.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: đọc bộ điều khiển, năng lực, hồ sơ và tay nắm đánh thức của lõi hiện tại.
- `current_driver` / `try_current_driver`: lấy lại bộ điều khiển của lõi hiện tại bên trong runtime.

### Bộ đệm cố định

`hio::fs` bộc lộ đọc/ghi bộ đệm đã đăng ký mà backend đã triển khai, bên gọi không cần đặt tên kiểu `io_uring`:

- `fixed_buf`: liệu driver hiện tại có bộ đệm đã đăng ký cố định hay không; `epoll`, `kqueue` và IOCP trả về `false`, bare metal không cung cấp nhóm facade này.
- `register_buf_li` / `unregister_buf_li`: đăng ký một vùng bộ nhớ liên tục làm bộ đệm cố định; trong thời gian đăng ký, vùng bộ nhớ này không được giải phóng hoặc cấp phát lại.

Sau khi đăng ký, các lệnh `read_at` / `write_at` thông thường sẽ tự động chuyển sang `READ_FIXED` / `WRITE_FIXED` khi toàn bộ bộ đệm nằm trong một slot đăng ký nào đó; bộ đệm nằm ngoài vẫn tiếp tục đi theo đường thông thường. Truyền cố định vẫn mang quyền sở hữu bộ đệm, khi future bị hủy driver giữ bộ đệm lại cho đến khi hoàn tất, do đó không cần giao diện con trỏ thô bổ sung. Nguyên nhân phổ biến khiến đăng ký thất bại là giới hạn locked-memory của kernel; lúc này `fixed_buf` vẫn là `true`, bên gọi nên dựa vào giá trị trả về của `register_buf_li` để quyết định có tiếp tục đăng ký hay không. `unregister_buf_li` là `unsafe`: phải đợi tất cả truyền cố định hoàn tất mới có thể hủy đăng ký.

### Đa lõi và lối vào macro

`run_each` tạo `Runtime` gắn kết cho mỗi lõi, chạy đối xứng trên cùng một closure, cuối cùng thu thập kết quả theo thứ tự lõi.

```rust
use hio_trait::Placement;

// 4 lõi mỗi cái trả về chỉ số của chính mình.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` và `#[hio::test]` được [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) xuất lại dưới feature `macro`. Mặc định `mode = "master"`; khi `mode = "each"`, mỗi lõi chạy một phiên, trả về giá trị của lõi số 0.

```rust
use std::io;

// Lắp ráp lối vào đơn lõi ở thời điểm biên dịch.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hồ sơ phần cứng

`ProfilePreset` gồm `Balanced`, `Latency`, `Throughput` và `LowMemory`. `Runtime::profile` trả về độ sâu vòng, `poll_mode`, `napi`, `page_byte` mà bộ điều khiển thực sự chấp nhận; các yêu cầu bị kernel từ chối xuất hiện dưới dạng giá trị rơi lại, không ghi giá trị yêu cầu thành sự thật.

### Xuất lại module

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` và `hio::tty` tiết lộ các kiểu tương ứng của crate theo từng tính năng. `hio::rt` cung cấp `Runtime`、`CoreCtx`、`run_each` và alias nền tảng tĩnh; module con `tuning` của nó tiết lộ điều chỉnh nhóm lập lịch、tiền chiếm và trạng thái nhân; `hio::r#trait` cung cấp các hợp đồng phía backend như `DriverCfg`、`PollMode` và `SetupTier`. `hio::time` cung cấp `sleep`、`timeout` và `interval`; `hio::topo` cung cấp phát hiện topology、danh sách nhân khả dụng và gắn nhân. `hio::tcp` ngoài ra còn cung cấp `listen`、`listen_reused`、`connect` và `connect_host`; `hio::idle` dưới tính năng `idle-poll` cung cấp `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` và `idle_set_on`; `hio::dns` dưới tính năng `tcp` xuất lại `connect_happy` và `connect_happy_with`; `hio::tls` xuất lại `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` và `ktls_compiled`.

## Điều khiển cổng đặc tính

| Đặc tính   | Kích hoạt kèm theo             | Năng lực mới                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Mặc định   | `macro`                         | `Runtime`, biệt danh nền tảng và lối vào macro       |
| `macro`    | Không                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Không                           | nguyên thủy đồng bộ đơn lõi `hio::sync`               |
| `mesh`     | Không                           | điều phối đa lõi `hio::mesh`                          |
| `chan`     | `hio_chan/rt`                   | kênh đồng bộ và bất đồng bộ `hio::chan`               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | nền tảng socket `hio::net`                            |
| `tcp`      | `net`                           | dòng TCP và lắng nghe `hio::tcp`                      |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` lắng nghe hàng loạt TCP rảnh mật độ cao (không chi phí đường nóng thông thường) |
| `udp`      | `net`                           | datagram và gửi/nhận hàng loạt `hio::udp`             |
| `uds`      | `net`                           | socket Unix domain `hio::uds`                         |
| `dns`      | `net`, `udp`, `sync`           | trình phân giải `hio::dns`                            |
| `fs`       | backend `fs`                   | tệp bất đồng bộ `hio::fs`                             |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` luồng TLS                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`     | client HTTP `hio::req`                                |
| `req-json` | `req`                           | Thân yêu cầu JSON                                    |
| `signal`   | `hio_signal`、phía backend `signal`     | `hio::signal` luồng tín hiệu                                 |
| `shm`      | `chan`                          | bộ nhớ chia sẻ `hio::shm`                             |
| `watch`    | backend `watch`                 | lắng nghe thư mục và mount `hio::watch`               |
| `proc`     | backend `proc`                  | quá trình con `hio::proc`                             |
| `tty`      | backend `tty`                   | thông tin terminal `hio::tty`                         |
| `ext`      | Mở rộng `fs`, `net`            | Tùy chọn mở rộng tệp tin và socket                   |
| `pass`     | `uds`                           | Truyền mô tả miền Unix                               |
| `bare`     | `hio_bare`                      | backend bare-metal                                    |
| `full`     | Tất cả                          | Lắp ráp đầy đủ                                       |

`target_os = "none"` chỉ cho phép các lát cắt `bare`, `net`, `fs` và `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` và `mock` chuyên dụng cho host không khả dụng trên bare-metal, khi kích hoạt sẽ đưa ra chẩn đoán rõ ràng bằng `compile_error!`.
