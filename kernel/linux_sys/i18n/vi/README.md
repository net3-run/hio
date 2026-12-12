# hio_linux_sys

Nền tảng nguyên thủ hệ thống riêng Linux của runtime hio, được dùng chung bởi backend hoàn thành `io_uring` và backend sẵn sàng `epoll`: phát hiện topology, đồng hồ đơn điệu, TLS nhân, quét thư mục hàng loạt, phái sinh tiến trình, bộ nhớ chia sẻ ẩn danh, động cơ tín hiệu, cũng như giám sát tệp và tiến trình dựa trên `inotify` và `pidfd`.

Hai backend Linux có cơ chế hoàn thành khác nhau, nhưng các lệnh gọi hệ thống bên dưới gần như giống hệt. Tập trung các nguyên thủ này vào một chỗ, backend chỉ giữ lại vòng lặp sự kiện và ràng buộc hợp đồng, sự khác biệt giữa các nhân được biểu diễn bằng `cfg` và cổng kiểm soát tính năng.

## Đặc điểm cốt lõi

- Đọc topology một lần duy nhất: `probe_cpu_li` chỉ đọc mask độ ưu tiên mà nhân báo cáo và thuộc tính sysfs, giới hạn cpuset của container và `taskset` tự động có hiệu lực; phân tích đồng thời nhân lớn/nhỏ, nút NUMA và nhóm SMT cùng nhân, `LinuxTopo` và `LinuxClock` trực tiếp triển khai `Topology` và `Clock`.
- Tách biệt gắn nhân và đồng hồ: `pin_current` đặt mask độ ưu tiên và chính sách bộ nhớ, `confine_current` giới hạn thread trên một nhóm CPU và giữ linh hoạt lập lịch, `pin_verify` kiểm tra lại thread hiện tại có chỉ gắn với CPU đích không, `mono_now_ns` đọc nanô-giây của `CLOCK_MONOTONIC`.
- TLS nhân ánh xạ nguyên bản ABI nhân: `TlsCryptoInfo` và ba cấu trúc khóa bản ghi được bố trí theo `linux/tls.h` từng byte, kích thước, căn chỉnh và offset được kiểm tra bởi lệnh xác nhận thời điểm biên dịch, byte khóa được xóa bằng ghi volatile khi hủy đối tượng. `probe_kernel_tls` lưu kết quả phát hiện một lần trong tiến trình; sau khi cài đặt khóa thành công, cố gắng bật `TLS_TX_ZEROCOPY_RO` (5.19+) và `TLS_RX_EXPECT_NO_PAD` (6.0+), nhân cũ từ chối không ảnh hưởng đến cài đặt.
- Động cơ tín hiệu cấp tiến trình: trình xử lý `sigaction` chỉ tăng bộ đếm thế hệ không khóa và viết vào mô tả đánh thức đã đăng ký; `LinuxSignalState` chốt giao hàng theo thế hệ vào bit chờ xử lý, cài đặt `0 -> 1` và khôi phục `1 -> 0` chia sẻ một thao tác xử lý tiến trình.
- Quét thư mục một lượt: `read_dir_bulk` lặp `getdents64` trên một mô tả thư mục, mỗi mục dùng `statx` trên cùng mô tả để bổ sung siêu dữ liệu, nhân cũ lùi về `fstatat`; `volume_info` dùng `statfs` và `FS_IOC_GETFLAGS` để xác định dung lượng và gập hoa văn.
- Phái sinh tiến trình không xung đột: tìm kiếm đường dẫn, hợp nhất môi trường, mã hóa tham số, kiểm tra mô tả kế thừa và đấu nối luồng chuẩn đều hoàn tất trước `fork`; tiến trình con chỉ dùng lệnh gọi hệ thống an toàn tín hiệu bất đồng bộ, thất bại `execve` được trả về qua ống dẫn lỗi close-on-exec và thu hồi tiến trình con.
- Bộ nhớ chia sẻ ẩn danh được niêm phong: `shm_create` cấp phát bằng `memfd_create` và niêm phong bằng `F_SEAL_SHRINK`, tránh xung đột đặt tên `/dev/shm` và rác để lại khi sập; `shm_from_raw` kiểm tra tính hợp lệ của mô tả trước khi tiếp quản quyền sở hữu.
- Giám sát đơn mô tả: `LinuxDirWatch` chỉ giữ một mô tả `inotify` không chặn và một định danh watch nhân, tên sự kiện được phân tích theo byte gốc; `open_pidfd` và `reap_pidfd` dùng `pidfd` để chờ tiến trình con thoát, nhân cũ lùi về `waitpid`.

## Cổng kiểm soát tính năng

| Tên tính năng | Kích hoạt kèm theo | Năng lực mới                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Tính năng trống mặc định | Không | `LinuxSysError`, module `topo` (topology, gắn nhân, đồng hồ đơn điệu)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Không            | Tính năng trống; hằng số `SOL_TLS`, `TCP_ULP`, `TLS_*`, cấu trúc khóa bản ghi và `install_ktls_key` luôn được biên dịch trên Linux |
| `proc`    | Không            | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Không            | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` và `POSIX_SUPPORTED` được xuất lại                                |
| `watch`   | Không            | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Mục tiêu không Linux chỉ biên dịch module lỗi và `LinuxSysError`, tất cả module khác đều bị loại bởi `cfg`, crate vẫn biên dịch bình thường, thuận tiện kiểm tra lát cắt toàn bộ vùng làm việc.

## Bố cục tệp

- `src/lib.rs`: Tổ chức module và cổng kiểm soát tính năng.
- `src/error.rs`: `LinuxSysError` và chuyển đổi sang `IoError`.
- `src/topo.rs`: Mask độ ưu tiên, phân tích nhân lớn/nhỏ sysfs và NUMA, gắn nhân, `parse_cpu_list`, CPU hiện tại, `LinuxTopo`, `LinuxClock` và `mono_now_ns`.
- `src/eventfd.rs`: Tạo và xả bộ đếm đánh thức dùng chung giữa hai backend Linux.
- `src/volume.rs`: Hình học khối volume và phát hiện gập hoa văn, dùng chung cho quét thư mục hàng loạt và ảnh chụp lắp đặt.
- `src/ktls.rs`: Hằng số TLS nhân, cấu trúc khóa bản ghi, `probe_kernel_tls` và `install_ktls_key` (luôn biên dịch trên Linux, tính năng `ktls` giữ trống để duy trì đồ thị phụ thuộc trực giao).
- `src/signal.rs`: Trình xử lý `sigaction`, slot mô tả đánh thức, sổ đăng ký cấp tiến trình và tay nắm tín hiệu (tính năng `signal`).
- `src/fs_bulk.rs`: Quét hàng loạt `getdents64` và siêu dữ liệu `statx` (tính năng `fs`).
- `src/proc.rs`: Phái sinh `fork`/`execve` không xung đột, danh sách trắng mô tả và giao tín hiệu (tính năng `proc`).
- `src/shm.rs`: Cấp phát, nhập và ánh xạ bộ nhớ chia sẻ niêm phong `memfd` (tính năng `shm`).
- `src/watch.rs`: giám sát thư mục bằng `inotify`, chờ tiến trình thoát bằng `pidfd` và mặt nạ thăm dò bộ mô tả thô (tính năng `watch`); `drive_dir_watch`, `wait_proc_exit` và `wait_raw_fd` thu gom những khác biệt còn sót lại trong quy trình chờ giữa hai backend Linux。
- `src/mount.rs`: Ảnh chụp `/proc/self/mountinfo`, chênh lệch sắp xếp và giám sát lắp đặt (tính năng `watch`).

## Sử dụng và giao diện

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Chỉ trả về nhân logic mà mask độ ưu tiên nhân cho phép, cpuset container và taskset tự động có hiệu lực.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Gắn thread hiện tại và đọc lại để kiểm tra.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Đồng hồ nanô-giây đơn điệu, điểm gốc tùy ý, chỉ so được với đọc của cùng đồng hồ.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology và đồng hồ

`probe_cpu_li` trả về các nhân logic được phép; `LinuxTopo` và `LinuxClock` lần lượt triển khai `Topology` và `Clock`. `pin_current` gắn thread, `confine_current` giới hạn thread trên một nhóm nhân và giữ linh hoạt lập lịch, `pin_verify` đọc lại kiểm tra.

### TLS nhân

`TlsCryptoInfo` và khóa bản ghi gửi/nhận được bố trí theo `linux/tls.h`, `probe_kernel_tls` lưu kết quả phát hiện một lần, `install_ktls_key` cài khóa trên socket.

### Giám sát thư mục và tiến trình

`LinuxDirWatch::open` tạo giám sát `inotify`, `drain_event_li` phân tích sự kiện theo byte gốc; `open_pidfd` và `reap_pidfd` chờ tiến trình con thoát, nhân cũ lùi về `waitpid`.

### Bộ nhớ chia sẻ

`shm_create` cấp phát bằng `memfd_create` và niêm phong bằng `F_SEAL_SHRINK`, `shm_from_raw` kiểm tra tính hợp lệ trước khi tiếp quản mô tả.
