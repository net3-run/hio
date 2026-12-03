# hio_posix

Nền tảng POSIX chung của hio runtime, chứa các khả năng Unix thông thường dùng chung giữa backend Linux và macOS: thử lại lệnh hệ thống, địa chỉ và tùy chọn socket, socket miền Unix, gọi tệp và ánh xạ tín hiệu. Dò tìm topology riêng Linux, bộ máy tín hiệu, quét thư mục hàng loạt, tạo tiến trình và giám sát tệp do [hio_linux_sys](https://docs.rs/hio_linux_sys) cung cấp, phần có thể di chuyển của ánh xạ bộ nhớ chia sẻ và mã hóa môi trường tiến trình con nằm ở đây; pool tệp chặn và hợp đồng tệp tổng quát do [hio_fsblock](https://docs.rs/hio_fsblock) cung cấp.

Hai backend hệ thống có vòng lặp sẵn sàng khác nhau, nhưng các lệnh hệ thống ở tầng dưới hầu như đồng nhất. Đặt mã này ở một nơi, backend chỉ giữ cơ chế hoàn thành riêng, khác biệt thích ứng kernel được thể hiện tập trung qua nhánh `cfg`.

## Đặc điểm cốt lõi

- Mã hóa địa chỉ socket một lần: `SockAddrBuf` hỗ trợ cả địa chỉ định dạng cố định của Linux lẫn tiền tố `sin_len` của Darwin, dùng chung cho bind, connect, accept và tra cứu tên.
- Loại bỏ ba bản sao socket miền Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` xử lý thống nhất đường dẫn tệp, không gian tên trừu tượng Linux và dò tìm socket còn sót.
- Ánh xạ tín hiệu thống nhất: Chuyển đổi giữa mã tín hiệu POSIX và `SignalKind` chỉ duy trì một bản. Trình xử lý `sigaction` của Linux, slot mô tả đánh thức và sổ đăng ký cấp tiến trình do hio_linux_sys đảm nhận; `kqueue` của macOS giữ cơ chế cài đặt và truyền đạt riêng.
- Bộ nhớ chia sẻ có thể di chuyển: `PosixShm` thống nhất ánh xạ `MAP_SHARED`, xác thực độ dài đối tượng hậu thuẫn, nhận và giải phóng mô tả; cách tạo vẫn do từng backend cung cấp.
- Nền tảng tiến trình con: `encode_env_pair` / `build_envp` hoàn tất mã hóa môi trường trước fork hoặc `posix_spawn`, `proc_kill` phân phối thống nhất các tín hiệu chuẩn.
- Sổ đăng ký hook yếu: `AuxList` dùng `WeakHookList` từ [hio_slab](https://docs.rs/hio_slab) để lưu hook thoát, mỗi vòng nâng hook còn sống lên `Rc` đưa cho bên gọi; callback chạy sau khi kết thúc mượn, vòng lặp tái nhập, hook đã chết bị cắt bỏ trong cùng một lần thoát.

## Cổng tính năng

| Tên tính năng | Kích hoạt kèm | Khả năng mới |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Tính năng rỗng mặc định | Không | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec` |
| `net` | Không | `SockAddrBuf`、`sock_name`、tùy chọn socket nguyên、cấu hình không chặn、trình phụ trợ listen và `sock_fionread` tường minh |
| `tcp` | `net` | `iov_dst` và `class_for_hint` |
| `udp` | `net` | Tùy chọn nhận lớp lưu lượng datagram |
| `uds` | `net` | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale` |
| `fs` | Không | Trình phụ trợ mở/đồng bộ/dự phân bổ/gợi ý/khóa vùng/liên kết POSIX |
| `signal` | Không | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind` |
| `shm` | Không | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd` |
| `proc` | Không | `encode_env_pair`、`build_envp`、`proc_kill` |

Các target không Unix không biên dịch module nào, crate vẫn xây dựng bình thường, thuận tiện cho kiểm tra lát cắt trên toàn workspace.

## Bố cục tệp

- `src/lib.rs`: Tổ chức module và cổng tính năng.
- `src/err.rs`: Bắt lỗi, thử lại khi tín hiệu ngắt và xây dựng tham số không hợp lệ.
- `src/aux.rs`: Sổ đăng ký hook hoàn thành phụ `AuxList` (nền là `hio_slab::WeakHookList`) và thu hồi danh sách đánh thức.
- `src/guard.rs`: Trình phụ trợ mô tả thô `check_raw_fd` và `set_cloexec`.
- `src/net.rs`: Địa chỉ socket, tra cứu tên, tùy chọn nguyên và phân cấp kích thước nhận-gửi.
- `src/uds.rs`: Địa chỉ socket miền Unix, mở, liên kết và thu hồi tệp còn sót.
- `src/fs.rs`: Trình phụ trợ lệnh hệ thống tệp và thư mục POSIX.
- `src/signal.rs`: Ánh xạ mã tín hiệu POSIX và loại tín hiệu, dùng chung bởi các backend và hio_linux_sys.
- `src/shm.rs`: Ánh xạ `MAP_SHARED` và nhận mô tả bộ nhớ chia sẻ.
- `src/proc.rs`: Mã hóa môi trường tiến trình con và phân phối tín hiệu.

## Sử dụng và giao diện

Các ví dụ sau yêu cầu bật tính năng `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Mã hóa địa chỉ IPv4 và IPv6 một lần, bind、connect、accept dùng chung cùng một đệm.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Thử lại khi lệnh hệ thống bị tín hiệu ngắt, lỗi khác trả về nguyên trạng.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Từ chối mô tả đã đóng, tránh đưa -1 vào kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Địa chỉ socket

`SockAddrBuf` chứa cả địa chỉ định dạng cố định của Linux lẫn tiền tố `sin_len` của Darwin, `from_addr`、`as_ptr`、`addr_len` và `to_addr` bao phủ bind、connect、accept và tra cứu tên.

### Thử lại lệnh hệ thống

`retry_eintr` chạy lại closure khi trả về `EINTR`, `retry_eintr_size` xử lý lệnh hệ thống trả về `isize`; lỗi khác trả về ngay dạng `IoError`, `interrupted` và `would_block` dùng để phân biệt thử lại và sẵn sàng.

### Phụ trợ mô tả

`check_raw_fd` từ chối mô tả đã đóng trước khi đưa vào kernel, `set_cloexec` đánh dấu mô tả là đóng khi thực thi.

### Sổ đăng ký hook yếu

`AuxList` đăng ký hook thoát bằng `Weak<dyn AuxDrain>`, `register` thêm vào, `reclaim_idle` cắt các mục đã chết theo dung lượng, `has_idle_capacity` cho vòng lặp sự kiện quyết định có cần thoát hay không.
