# hio_fsblock

Bộ máy tệp chặn dùng chung cho các backend loại sẵn sàng của hio, tái sử dụng từ `epoll` trên Linux và `kqueue` trên macOS: hồ đĩa với một luồng worker khởi động lười, handle tệp an toàn hủy ngang giữa các luồng, cùng cài đặt chung của `FsDriver` và `FsExtDriver`.

Vòng lặp sẵn sàng không thể trực tiếp điều khiển tệp thường, do đó mọi cuộc gọi có thể chặn đều được giao cho luồng worker của hồ đĩa. Sau khi bộ máy được tập trung về một chỗ, hai backend chỉ giữ lại vòng lặp sự kiện và bảng sẵn sàng, không còn mỗi bên duy trì một bản mã hệ thống tệp.

## Đặc điểm cốt lõi

- Hồ đĩa khởi động lười: `FsPool` chỉ tạo luồng worker duy nhất khi có thao tác tệp đầu tiên, vòng lặp mạng thuần không chiếm luồng đĩa hay bộ nhớ vòng; `start_with_hook` cho phép yêu cầu lớp thực thi hoặc gắn vào nhân khi khởi động luồng worker.
- Hook rút cạn: `FsPool` triển khai `hio_trait::AuxDrain` (được xuất lại từ `hio_posix::aux`), vòng lặp sẵn sàng sẽ rút cạn các mục hoàn thành trước khi đi ngủ.
- Slot vòng dòng cache đơn: nhân chính và luồng worker trao đổi tác vụ qua hai vòng SPSC (đơn sản xuất/đơn tiêu thụ) căn chỉnh 128 B, `FsOp`, `SubJob` và `DoneJob` đều bị giới hạn trong một dòng cache.
- Handle an toàn hủy ngang: `BlockFile` chia sẻ bộ mô tả qua `Rc<OwnedFd>`, khi handle bị hủy sau này các thao tác đang chạy vẫn giữ chặt bộ mô tả, chỉ người sở hữu cuối cùng mới thực sự đóng.
- Bộ đệm giữ ở lõi sở hữu: bộ đệm đã tháo dỡ được guard khôi phục của [hio_slab](https://docs.rs/hio_slab) xây dựng lại và giải phóng khi hoàn thành hoặc hủy; tải bị từ bỏ neo bên cạnh slot, và luôn bị hủy cấu trúc ở lõi đã tạo ra nó.
- Hợp đồng tệp thống nhất: `FsBlockHost` trừu tượng hóa vòng lặp backend và hồ đĩa, module `op` cài đặt bằng generic các thao tác open/read/write/sync/alloc/advise/stat, thao tác thư mục, đọc/ghi vectơ, khóa phạm vi byte và thao tác liên kết.
- Ngữ nghĩa ghi thêm: thao tác ghi vectơ của handle ghi thêm dùng `writev`, cờ `O_APPEND` không bị bỏ qua do `pwritev` trên XNU, tham số offset cũng không ghi đè nội dung hiện có.
- Sự khác biệt nền tảng được gắn kết: các khác biệt giữa Linux và Darwin như `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` được giữ trong nhánh `cfg` của `hio_posix`, gói này chỉ chịu trách nhiệm điều lịch và vòng đời handle.

## Cổng đặc tính

| Tên đặc tính | Kích hoạt theo | Năng lực mới                                                   |
| ---------- | -------- | -------------------------------------------------------------- |
| Đặc tính trống mặc định | Không       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Mục tiêu không Unix không biên dịch bất kỳ module nào, crate vẫn build bình thường, thuận tiện cho kiểm tra lát cắt toàn workspace.

## Bố cục tệp

- `src/lib.rs`: tổ chức module và cổng nền tảng.
- `src/pool.rs`: hồ đĩa khởi động lười, hai vòng SPSC, gửi, hủy, thu hồi và luồng worker.
- `src/file.rs`: handle `BlockFile` chia sẻ bộ mô tả an toàn hủy ngang.
- `src/op/`: thao tác generic `FsDriver`/`FsExtDriver` của `FsBlockHost`, `file.rs` / `dir.rs`, cùng `impl_fsblock_file!`, `fs_driver_impl!` và `fs_ext_driver_impl!` trong `macros.rs`。

## Sử dụng và giao diện

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Handle thức tỉnh tối thiểu: dùng để đánh thức vòng lặp sự kiện sở hữu sau khi hồ đĩa hoàn thành thao tác.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Khởi tạo là khởi động luồng worker; các thao tác tệp sau đó gửi thống nhất vào hai vòng SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Hồ đĩa

`FsPool::start` khởi động luồng worker duy nhất, `start_with_hook` cho phép thực thi lớp hoặc gắn vào nhân khi khởi động luồng worker; `submit` và `submit_batch` trả về `FsFuture`, hủy future là hủy ngang. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` và `worker_qos` lộ trạng thái chạy, `reclaim_idle` thu hồi slot nhàn rỗi.

### Handle tệp

`BlockFile::from_owned_fd` bọc bộ mô tả, `cloned_fd` mỗi thao tác đang chạy giữ một `Rc<OwnedFd>`, `detach_fd` tách bộ mô tả trước khi đóng; `belongs_to` xác định handle có thuộc driver hiện tại không.

### Thao tác driver

`FsBlockHost` trừu tượng hóa vòng lặp phía sau và pool đĩa; các hàm generic như `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` trong `hio_fsblock::op` gửi yêu cầu vào pool và trả về thực hiện hoàn chỉnh của `FsDriver`/`FsExtDriver`. `run_fd_blocking` cho phép một closure giữ `Rc<OwnedFd>` đi vào thread worker, `file_target` kiểm tra quyền sở hữu handle trước khi lấy descriptor。
