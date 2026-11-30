# hio

Giao diện runtime không đồng bộ, mỗi lõi một luồng. Ứng dụng chỉ phụ thuộc vào crate duy nhất này, backend nền tảng được chọn tĩnh ở thời điểm biên dịch: Linux dùng io_uring hoặc epoll, macOS dùng kqueue, Windows dùng IOCP, bare-metal dùng vòng hoàn tác do bo mạch cung cấp.

Các tầng được kích hoạt theo nhu cầu: mạng (TCP/UDP/UDS), tệp tin, DNS, TLS, client HTTP, tín hiệu, hẹn giờ, điều phối liên lõi và kênh truyền. Không có đánh cắp tác vụ toàn cục, cũng không có trạng thái chia sẻ liên lõi; mỗi lõi sở hữu bộ điều khiển, pool đệm và hàng đợi tác vụ riêng, liên lõi chỉ phối hợp qua tin nhắn và đánh thức.

## Đặc điểm cốt lõi

- Phụ thuộc duy nhất: ứng dụng chỉ viết `use hio::...`, backend và gói miền được lắp ráp tĩnh bằng đặc tính, lựa chọn nền tảng không áp dụng ở mỗi lần gọi.
- Độc quyền mỗi lõi: một `Runtime` điều khiển một lõi, tác vụ không yêu cầu `Send`, bộ điều khiển, pool đệm và hàng đợi đều không vượt tuyến trình.
- Biệt danh nền tảng tĩnh: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` được gắn kết với hệ thống đích ở thời điểm biên dịch, mã nghiệp vụ được đơn hình hóa theo đó.
- Hồ sơ phần cứng: `RuntimeBuilder` suy luận độ sâu vòng, chế độ chờ và giới hạn pool chặn theo cấu hình sẵn có và khám phá phần cứng, `Runtime::profile` báo cáo giá trị hiệu lực thực tế.
- Lối vào hai chế độ: `Runtime::block_on` điều khiển thủ công, `#[hio::main]` và `#[hio::test]` lắp ráp lối vào đơn lõi hoặc đa lõi đối xứng ở thời điểm biên dịch.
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
- `spawn` / `spawn_in`: xếp tác vụ `!Send` vào nhóm điều phối của lõi hiện tại, trả về `JoinHandle` có thể chờ.
- `spawn_blocking`: giao closure chặn cho pool tuyến trình làm việc khởi tạo trễ của lõi hiện tại.
- `set_group_share` / `group_share`: điều chỉnh phần công bằng của nhóm điều phối.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: đọc bộ điều khiển, năng lực, hồ sơ và tay nắm đánh thức của lõi hiện tại.
- `current_driver` / `try_current_driver`: lấy lại bộ điều khiển của lõi hiện tại bên trong runtime.

### Đa lõi và lối vào macro

`run_each` tạo `Runtime` gắn kết cho mỗi lõi, chạy đối xứng trên cùng một closure, cuối cùng thu thập kết quả theo thứ tự lõi.

```rust
use hio_trait::Placement;

// 4 lõi mỗi cái trả về chỉ số của chính mình.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` và `#[hio::test]` được [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) xuất lại dưới đặc tính `macro`. Mặc định `mode = "master"`; khi `mode = "each"` mỗi lõi chạy một bản riêng, trả về giá trị từ lõi số 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` và `hio::tty` tiếp xúc kiểu của crate tương ứng theo đặc tính. `hio::time` cung cấp `sleep`, `timeout` và `interval`; `hio::topo` cung cấp khám phá cấu trúc, danh sách lõi khả dụng và gắn lõi.

## Điều khiển cổng đặc tính

| Đặc tính   | Kích hoạt kèm theo             | Năng lực mới                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Mặc định   | `macro`                         | `Runtime`, biệt danh nền tảng và lối vào macro       |
| `macro`    | Không                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Không                           | Nguyên thủy đồng bộ đơn lõi `hio::sync`              |
| `mesh`     | Không                           | Điều phối liên lõi `hio::mesh`                       |
| `chan`     | `hio_chan/rt`                   | Kênh chặn và không đồng bộ `hio::chan`              |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Nền tảng socket `hio::net`                           |
| `tcp`      | `net`                           | Luồng TCP và listener `hio::tcp`                     |
| `udp`      | `net`                           | Datagram và gửi/nhận lô `hio::udp`                   |
| `uds`      | `net`                           | Socket miền Unix `hio::uds`                          |
| `dns`      | `net`, `udp`, `sync`           | Trình phân giải `hio::dns`                           |
| `fs`       | Backend `fs`                    | Tệp tin không đồng bộ `hio::fs`                      |
| `tls`      | `hio_tls/ktls`                  | Luồng TLS `hio::tls`                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Client HTTP `hio::req`                               |
| `req-json` | `req`                           | Thân yêu cầu JSON                                    |
| `signal`   | `hio_signal`                    | Luồng tín hiệu `hio::signal`                         |
| `shm`      | `chan`                          | Bộ nhớ dùng chung `hio::shm`                         |
| `watch`    | Backend `watch`                 | Theo dõi thư mục và montage `hio::watch`             |
| `proc`     | Backend `proc`                  | Tiến trình con `hio::proc`                           |
| `tty`      | Backend `tty`                   | Thông tin terminal `hio::tty`                        |
| `ext`      | Mở rộng `fs`, `net`            | Tùy chọn mở rộng tệp tin và socket                   |
| `pass`     | `uds`                           | Truyền mô tả miền Unix                               |
| `bare`     | `hio_bare`                      | Backend bare-metal                                   |
| `full`     | Tất cả                          | Lắp ráp đầy đủ                                       |

`target_os = "none"` chỉ cho phép các lát cắt `bare`, `net`, `fs` và `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` và `mock` chuyên dụng cho host không khả dụng trên bare-metal, khi kích hoạt sẽ đưa ra chẩn đoán rõ ràng bằng `compile_error!`.
