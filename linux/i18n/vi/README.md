[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Hậu cuối Linux của runtime hio, được triển khai trực tiếp dựa trên giao diện kernel thô của `io_uring`, cung cấp cho vòng lặp thực thi đơn nhân: phát hiện topology, đánh thức hỗn hợp, slot tệp cố định, TCP, TLS kernel, xử lý UDP theo lô và tổng hợp phân đoạn, socket domain Unix cùng các nguyên ngữ tệp bất đồng bộ.

Yêu cầu kernel dạng hoàn thành giữ vùng đệm và trạng thái mô tả cho đến khi trả về, trong khi các luồng hệ thống thông thường không thuộc về vòng nào. `hio_linux` cố định instance vòng, slot đang thực hiện và pool vùng đệm trên một nhân làm việc duy nhất, chỉ chia sẻ xử lý đánh thức `LinuxWake` giữa các luồng; cơ chế đánh thức ưu tiên dùng cờ tỉnh thức nguyên tử chia sẻ, nhân làm việc cùng tiến trình có thể gửi trực tiếp sự kiện hoàn thành qua vòng tin nhắn.

## Đặc điểm cốt lõi

- Giao diện kernel không encapsulation: các mục hàng đợi submit, mục hàng đợi hoàn thành và header vòng chia sẻ được ánh xạ theo từng byte theo ABI kernel, được xác nhận bằng assertion kích thước và offset tại thời điểm biên dịch, không đi qua thư viện encapsulation bên thứ ba.
- Thương lượng tính năng tiến trình: khởi tạo vòng sẽ fallback cờ `EINVAL` theo mức độ hỗ trợ của phiên bản kernel; dò tìm op-code và đăng ký bộ mô tả vòng đều cố gắng kích hoạt tối đa và quay lại đường dẫn phổ quát khi thiếu.
- Đánh thức liên nhân hỗn hợp: `LinuxWake` giữ cờ tỉnh thức, `eventfd` và bộ mô tả vòng đích; khi nhân đích không ngủ thì không kích hoạt system call, giữa các nhân làm việc ưu tiên dùng `IORING_OP_MSG_RING` để gửi zero-handle, luồng thông thường fallback `eventfd`.
- Hủy bất đồng bộ và thu hồi mồ côi: khi `OpFuture` ở trạng thái đang thực hiện bị từ bỏ, quyền sở hữu vùng đệm được chuyển sang ngữ cảnh slot và xếp hàng hủy bất đồng bộ, sau khi kernel trả về muộn thì giải phóng vùng đệm, khối vay của vòng vùng đệm hoặc bộ mô tả nhận mới.
- Chờ gửi đơn: poll thức tỉnh và gửi dự phòng cùng đi vào nhân qua một `submit_and_wait(1, ...)`, vòng chờ không phải trả thêm một lần gọi hệ thống cho việc gửi.
- Tái dùng bộ đệm tạm: mở đường ngắn và phân tán–tập hợp nhỏ dùng chung `ScratchPool` trong driver, bộ đệm đường dẫn và bảng `iovec` được tái dùng theo vòng, khi nhàn rỗi thu hồi có tiết lưu theo ngưỡng giữ.
- Tra slot đơn lần: sự kiện hoàn thành dùng một lần gọi `get_checked_mut` vừa xác nhận thế hệ vừa lấy slot, sự kiện hoàn thành đã giải phóng hoặc hết hạn bị loại trực tiếp, không tra bảng lại.
- Phá hủy đồng bộ: `LinuxFile` và `LinuxSock` dùng chung lõi `Rc<OwnedFd>` đơn, thao tác đang chạy mỗi bên giữ bản sao; `Drop` qua `file_drop` / `sock_drop` mặc định giải phóng an toàn trên luồng gọi, không đặt hàng.
- Thu hồi nhàn rỗi có điều kiện: `has_dirty_reclaim` chỉ đặt đúng khi slab có trang thu hồi được, đã đăng hook thu hồi hoặc bộ đệm dự phòng vượt ngưỡng giữ, vòng lặp nhàn rỗi do đó chặn được vô hạn mà không quay.
- Slice tính năng trực giao: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` được kiểm soát biên dịch độc lập; target không phải Linux vẫn biên dịch bình thường, chỉ xuất `LinuxError`.

## Kiểm soát tính năng

| Tên tính năng           | Kích hoạt kèm             | Năng lực mới                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Tính năng rỗng mặc định | Không                     | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                        |
| `net`                   | Không                     | Bảng slot tệp cố định thưa, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                   |
| `tcp`                   | `net`                     | Triển khai `TcpDriver`, nhận gói tin quản lý bởi vòng vùng đệm (kể cả bù lại `ENOBUFS`) và fallback ghi zero-copy `SEND_ZC` |
| `ktls`                  | Không (cần bật kèm `tcp`) | Cài đặt khóa `SOL_TLS` / `TCP_ULP` và `AsKtlsFd`                                                                            |
| `udp`                   | `net`                     | Triển khai `UdpDriver`, gửi/nhận lô 64 gói, tổng hợp phân đoạn GSO/GRO và đường dẫn nhanh burst không blocking              |
| `uds`                   | `net`                     | Triển khai `UdsDriver`, kết nối và gửi/nhận bất đồng bộ socket đường dẫn và trừu tượng `AF_UNIX`                            |
| `fs`                    | Không                     | `LinuxFile`, `FsDriver` đọc/ghi tại vị trí, `O_DIRECT`, `fsync`/`fdatasync`, phân bổ trước và quản lý thư mục               |

Khi bật đồng thời `fs` và `tcp`, `LinuxDriver` bổ sung triển khai `SendFileDriver`, sử dụng pool pipe để thực hiện truyền zero-copy từ tệp sang socket qua `splice`.

## Bố cục tệp

- `src/lib.rs`: tổ chức module, kiểm soát tính năng và xuất công khai ở gốc crate.
- `src/error.rs`: `LinuxError` và chuyển đổi sang `io::Error`.
- `src/topo.rs`: phân tích topology của `LinuxTopo` (tuân theo hạn mức cgroup/cpuset) và `LinuxClock`.
- `src/uring/abi.rs`: cấu trúc, hằng số, `op_code` và wrapper system call của kernel `io_uring`.
- `src/uring/ring.rs`: ánh xạ bộ nhớ vòng, tiến hành con trỏ submit và hoàn thành.
- `src/uring/mod.rs`: triển khai vòng lặp sự kiện của `LinuxPlatform` và `LinuxDriver`.
- `src/wake.rs`: triển khai đánh thức của `LinuxWake` với cờ tỉnh thức nguyên tử, `eventfd` và vòng tin nhắn.
- `src/cancel.rs`: trạng thái hủy và thu hồi của `UringOp`, `OpFuture` cùng nguyên ngữ thời gian chờ.
- `src/net.rs`: slot tệp cố định thưa, `LinuxSock`, `UnboundSock`, `LinuxBufPool` và `NetDriver`.
- `src/bufring.rs`: vòng vùng đệm đăng ký kernel `PbufRing` và thu hồi slot.
- `src/tcp.rs`: `TcpDriver`, gửi/nhận vector và kết nối `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: nhận gói tin quản lý, tự phục hồi `ENOBUFS` của vòng vùng đệm và gửi zero-copy `SEND_ZC`.
- `src/ktls.rs`: cấu trúc khóa `SOL_TLS` và `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, mã hóa/giải mã tin nhắn điều khiển GSO/GRO và tự động fallback khi kernel không hỗ trợ.
- `src/uds.rs`: `UdsDriver` và thu hồi bộ mô tả nhận kết nối mồ côi.
- `src/fs.rs`: `LinuxFile` và toàn bộ nguyên ngữ tệp, thư mục và đồng bộ bất đồng bộ của `FsDriver`.
- `src/splice.rs`: quản lý pool pipe và `SendFileDriver`.
- `examples/wake_cancel.rs`: minh họa đánh thức liên luồng, thao tác không bất đồng bộ và hoàn trả vùng đệm khi hết thời gian.

## Sử dụng và giao diện

Ví dụ đầy đủ có thể thực thi bên dưới tương ứng với `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Driver cơ bản và đánh thức liên nhân

- `LinuxPlatform` triển khai `Platform`, tạo `Rc<LinuxDriver>` gắn với luồng hiện tại và `LinuxWake` có thể truyền giữa các luồng thông qua `new_driver`.
- `LinuxDriver` triển khai `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), và cung cấp `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` cùng các phương thức quan sát trạng thái (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` triển khai `RemoteWake`, `wake` dành cho luồng thông thường, `wake_from_core` ưu tiên gửi trực tiếp qua vòng tin nhắn khi luồng gọi đang giữ driver.
- `op_code` công bố các hằng số op-code của `io_uring` dùng cho bộ dò bên trong.

### Phát hiện topology và đồng hồ

- `LinuxTopo` triển khai `Topology`, đọc CPU hệ thống, node NUMA, nhóm siêu phân đoạn và giới hạn cpuset/cgroup, đồng thời cung cấp ràng buộc ái lực nhân.
- `LinuxClock` triển khai `Clock`, `mono_now_ns` trả về mốc thời gian nano-giây đơn điệu.
- `platform::IS_NATIVE` chỉ ra bản dựng hiện tại có nhắm đến nền tảng Linux hay không.

### Socket phổ dụng và bảng tệp cố định

Cần bật tính năng `net`.

- `UnboundSock` đóng gói bộ mô tả socket cơ底层 chưa được gắn với vòng `io_uring` cụ thể (triển khai `AsRawFd` và `AsFd`, xem gia đình giao thức và loại qua `domain` / `sock_type`), có thể di chuyển sang nhân đích qua `sock_adopt`.
- `LinuxSock` gắn thêm chỉ mục slot tệp cố định tùy chọn (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), tự động đăng ký ngược slot và đóng bộ mô tả khi quyền sở hữu bị hủy.
- `LinuxBufPool` và `LinuxManagedBuf` cung cấp vùng đệm nhận được quản lý theo arena trang; hỗ trợ đăng ký vòng vùng đệm kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` triển khai `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` mặc định), và cung cấp giao diện quan sát bảng file cố định cùng poll (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Truyền TCP và mã hóa kernel

- Sau khi bật tính năng `tcp`, `LinuxDriver` triển khai `TcpDriver`, bao gồm `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (hỗ trợ kết nối TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- Khi bật đồng thời `tcp` và `ktls`, xuất `install_ktls_key`, các hằng số `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` cùng nhóm cấu trúc `TlsCryptoInfo`; `LinuxSock` cung cấp `AsKtlsFd` để tiêm khóa gửi/nhận vào kernel.

### Xử lý UDP theo lô và tổng hợp phân đoạn

Cần bật tính năng `udp`.

- `LinuxDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), gửi/nhận bất đồng bộ đơn gói và theo lô (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) cùng đường dẫn nhanh không blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn tối đa mỗi lô là 64 datagram; tải tối đa từng gói GSO hội tụ theo gia đình giao thức: IPv4 65507 byte / IPv6 native 65487 byte (`gso_max_seg` trả về 1 khi dò thất bại hoặc hạ cấp); khi kernel không hỗ trợ `UDP_SEGMENT` hoặc báo lỗi vượt ngưỡng sẽ tự động chia nhỏ hoặc chuyển sang đường dẫn `sendmmsg`.

### Socket domain Unix

Cần bật tính năng `uds`.

- `LinuxDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`, hỗ trợ socket đường dẫn và namespace trừu tượng.

### Thao tác tệp và gửi zero-copy

- Bật tính năng `fs` thì xuất `LinuxFile` (`raw_fd` và `AsRawFd`), `LinuxDriver` triển khai `FsDriver`, cung cấp dò `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` và `SyncMode::Barrier` đi `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Khi bật đồng thời `fs` và `tcp`, `LinuxDriver` triển khai `SendFileDriver::send_file_raw`, cache cặp pipe trong nhân và dùng `splice` để chuyển vùng tệp sang socket streaming bất đồng bộ.

### Biên dịch chéo phi Linux

Trên target không phải Linux, không xuất driver, loại mạng và tệp, chỉ giữ `LinuxError` và `From<LinuxError> for io::Error`, đảm bảo workspace cấp trên có thể hoàn thành biên dịch và kiểm tra đa nền tảng trên macOS, Windows v.v.
