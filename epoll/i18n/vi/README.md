# hio_epoll

Backend dạng sẵn sàng (readiness) cho Linux của thời gian chạy hio. Nó dùng một mô tả `epoll` duy nhất để vận hành vòng lặp sự kiện đơn nhân, cung cấp đánh thức xuyên luồng, tô-pô và đồng hồ, quản lý trạng thái sẵn sàng socket, TCP, UDP, socket miền Unix, thao tác tệp, theo dõi tín hiệu và gửi `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) có thể sử dụng trực tiếp crate này, hoặc trong chế độ tự động khi nhân không hỗ trợ `io_uring` (ví dụ dưới 5.1) hoặc hạn chế quyền container, hệ thống sẽ fallback sang crate này. Cả hai chia sẻ cùng một bộ kiểu công khai và hợp đồng driver [hio_trait](https://docs.rs/hio_trait), giao thức tầng trên không cần biết driver thực tế.

`epoll` không thể điều khiển tệp thông thường; các cuộc gọi liên quan đến đĩa được giao cho thread pool đĩa dùng chung khởi động theo yêu cầu, sự kiện hoàn tất được đánh thức trở lại vòng lặp sự kiện.

## Đặc điểm cốt lõi

- Vòng lặp sự kiện đơn mô tả: `epoll_create1` tạo vòng lặp, `epoll_pwait2` thu hoạch sự kiện sẵn sàng với timeout nano-giây (nhân cũ fallback sang `epoll_wait` làm tròn lên thành mili-giây), tối đa 128 sự kiện mỗi vòng, sau khi thu hồi khi nhàn rỗi giữ lại 32 ngăn.
- Kích hoạt theo cạnh: khi nhận nuôi socket, đăng ký một lần quan tâm đọc `EPOLLIN | EPOLLET | EPOLLRDHUP`; cạnh đọc chỉ báo cáo sự chuyển trạng thái thực; `HIO_EPOLL_ET=0` cho phép fallback sang kích hoạt theo mức khi tạo vòng lặp. `EPOLLOUT` giữ kích hoạt theo mức và chỉ được trang bị khi người ghi dừng chờ, tránh trạng thái có thể ghi gần như luôn đúng khiến vòng lặp không thể ngủ. Mỗi socket ghi lại mẫu quan tâm đã đăng ký trong nhân, chỉ phát `EPOLL_CTL_MOD` khi mẫu thay đổi; sửa đổi thất bại sẽ xóa bit sẵn sàng đã cache và chuyển lỗi sang lần chờ tiếp theo, tuyệt đối không coi là sẵn sàng.
- Cổng cache sẵn sàng phía đọc: khi một lượt đọc ngắn hơn dung lượng buffer chứng tỏ socket đã được xả hết, lập tức xóa `RD_READY` / `RD_ASSUMED`, lần nhận tiếp theo sẽ dừng ở `epoll_pwait2`; khi đọc đầy cả cửa sổ thì giữ bit cache, nhân kích hoạt theo cạnh sẽ không báo lại cùng trạng thái có thể đọc, bit cache giúp lần nhận tiếp theo đi thẳng vào nhân mà không dừng chờ vĩnh viễn. Kết quả zero byte (đối tác đóng nửa phía đọc) cũng giữ bit cache, các lần đọc tiếp theo vẫn trả 0 trực tiếp. Tài liệu module ghi rõ bất biến "xả đến `EAGAIN` hoặc giữ cửa sổ đầy" này.
- Cache sẵn sàng và kiểm tra thế hệ: handle bọc `Sock` của engine dùng chung [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), giữ trực tiếp `Rc<SockReady>`, đường nóng đọc bit cache, không mượn driver cũng không tra bảng; `SockReadyTable` kiểm tra `ReadyKey` thế hệ cho mỗi ngăn, sự kiện nhân đến muộn sẽ không khớp với ngăn đã giải phóng hoặc tái sử dụng.
- Cách ly đóng nửa và lỗi hết hạn: `EPOLLRDHUP` ghi nhận là `RD_EOF`, chỉ có nghĩa đối tác đóng phía ghi, không đánh thức người chờ phía ghi; gặp `WouldBlock` thì xóa bit cache và `RD_ERR` hết hạn, lỗi vẫn tồn tại sẽ được báo ở lần `EPOLLERR` tiếp theo.
- Không phát tín hiệu: đường `send` thống nhất kèm `MSG_NOSIGNAL`, đối tác reset sẽ trả về dạng lỗi, không sinh `SIGPIPE`.
- Duyệt busy socket: khi `DriverCfg.net_busy_poll_us` khác zero, socket nhận nuôi (kể cả `sock_from_std_tcp` / `sock_from_std_udp`) được thiết lập `SO_BUSY_POLL` một lần, và đặt `SO_INCOMING_CPU` theo nhân hiện tại của thread gọi, giúp stack mạng giữ soft interrupt nhận gói của socket đó ở cùng một nhân. Khi nhân không hỗ trợ hoặc từ chối bất kỳ tùy chọn nào thì chỉ giữ đường ngắt mặc định, nhận nuôi vẫn thành công.
- Đánh thức xuyên luồng: `EpollWake` được cấu thành từ `eventfd` và `AwakeFlag` chia sẻ. Khi vòng lặp đích đang chạy chỉ đặt cờ, chỉ ghi bộ đếm khi vòng lặp sắp ngủ; đánh thức sau khi vòng lặp đóng là thao tác không có tác dụng.
- Vòng sạch zero mượn: trạng thái thiết lập tín hiệu được cache trên `EpollDriver`, khi không có người theo dõi thì bỏ qua mượn trạng thái tín hiệu cho cả vòng; bốn hàng đợi trì hoãn giải phóng thread-local trước tiên kiểm tra rỗng, vòng rỗng không hạ cấp tham chiếu yếu cũng không lấy mượn hàng đợi.
- Tái sử dụng bảng ngăn theo thế hệ: ngăn cho theo dõi thư mục / tiến trình / mô tả thô và theo dõi gắn được quản lý bởi `GenSlab` của [hio_slab](https://docs.rs/hio_slab), định vị O(1) theo chỉ mục và thế hệ, sự kiện nhân đến muộn sẽ không khớp với ngăn đã giải phóng hoặc tái sử dụng.
- Tái sử dụng nền tảng dùng chung: [hio_posix](https://docs.rs/hio_posix) cung cấp thread pool tệp và hỗ trợ socket, [hio_linux_sys](https://docs.rs/hio_linux_sys) cung cấp tô-pô, đồng hồ, engine tín hiệu, quét thư mục hàng loạt, sinh tiến trình, bộ nhớ dùng chung, theo dõi tệp và polling mô tả thô, hai backend Linux dùng chung cùng một thực thi.
- Zero-copy trong nhân: khi bật đồng thời `fs` và `tcp`, thực thi `SendFileDriver`, dùng `libc::sendfile` đưa khoảng tệp vào socket stream, tối đa 1 MiB mỗi lần, khi buffer gửi đầy sẽ dừng ở sẵn sàng có thể ghi để tiếp tục gửi.
- Phá hủy đồng bộ: `Drop` của `EpollSock` hủy đăng ký quan tâm an toàn theo thread gọi, trả ngăn, đóng mô tả và đánh thức tác vụ đang dừng; `EpollFile` chia sẻ mô tả qua `Rc<OwnedFd>`, các thao tác đang thực hiện mỗi cái giữ một clone, người giữ cuối cùng đóng. Tầng trên qua `sock_drop` / `file_drop` mặc định trực tiếp vứt handle, giải phóng không phân phát tác vụ.
- Các lát tính năng trực giao: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` mỗi lát được gating riêng, chỉ nạp nguyên ngữ tương ứng theo nhu cầu; mục tiêu phi Linux vẫn biên dịch được.

## Cổng đặc tính

| Tên đặc tính | Kích hoạt kèm theo | Khả năng mới                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Đặc tính mặc định rỗng | Không | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`, trạng thái sẵn sàng của socket và `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | Triển khai `TcpDriver`, nhận/gửi vector, nhận gói tin có quản lý theo phân loại kích thước thích ứng để thuê khối                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | Triển khai `UdpDriver`, nhận/gửi lô 64 gói, nhận/gửi ECN và gửi phân đoạn                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | Triển khai `UdsDriver`, socket không gian đặt tên theo đường dẫn và trừu tượng                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`, động cơ dùng chung [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Khi bật đồng thời `tcp`, `EpollSock` triển khai `AsKtlsFd`: `ktls_supported` báo cáo kết quả thăm dò, `install_ktls` cài đặt khóa nhận/gửi qua `install_ktls_stream` |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`, tay cầm tín hiệu là `LinuxSignal` của hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` và `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` và `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` và `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, theo dõi thư mục, chờ kết thúc tiến trình, chờ mô tả tử nguyên thủy và theo dõi bảng gắn `EpollMountWatch`            |

Khi bật đồng thời `fs` và `tcp`, `EpollDriver` thực thi thêm `SendFileDriver`.

## Bố cục tệp

- `src/lib.rs`: tổ chức module, cổng đặc tính và xuất công khai gốc crate.
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、vòng lặp sự kiện `epoll`、trạng thái sẵn sàng dùng chung `ReactorInner`、thoát rỗng phụ trợ và hàng đợi trì hoãn `hio_slab::DeferQueue` (thay đổi quan tâm ghi, giải phóng socket/listen).
- `src/wake.rs`: `EpollWake` được cấu thành từ `eventfd` và `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, thực thi `ReactorHost`, chuyển tiếp `NetDriver` / `NetStdDriver` sang engine dùng chung, và cổng cache sẵn sàng phía đọc (`note_stream_read`).
- `src/tcp.rs`: chuyển tiếp `TcpDriver` và gửi phân tán `MSG_NOSIGNAL` của `StreamVecHost`.
- `src/udp.rs`: chuyển tiếp `UdpDriver` và fallback từng gói của `UdpBatchHost`.
- `src/uds.rs`: chuyển tiếp `UdsDriver`; đường dẫn và không gian tên trừu tượng được mã hóa bởi engine dùng chung.
- `src/fs.rs`: handle `EpollFile` bất trong suốt, ràng buộc `FsBlockHost` và chuyển tiếp `FsDriver`; thao tác chung do `hio_fsblock::op` cung cấp.
- `src/fs_ext.rs`: `FsExtDriver`, đọc/ghi phân tán/tụ, khóa khoảng, liên kết và dấu thời gian.
- `src/fs_bulk.rs`: giao việc quét thư mục hàng loạt và tra cứu thông tin ổ đĩa của hio_linux_sys cho pool đĩa thực thi.
- `src/signal.rs`: `SignalDriver`, kết nối sổ đăng ký tín hiệu cấp tiến trình của hio_linux_sys.
- `src/watch.rs`: `WatchDriver` và bảng ngăn token dựa trên `GenSlab`; theo dõi thư mục, chờ tiến trình kết thúc và chờ mô tả thô.
- `src/mount.rs`: theo dõi bảng gắn `EpollMountWatch` và bảng ngăn chờ dựa trên `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, ràng buộc thực thi sinh tiến trình của hio_linux_sys.
- `src/shm.rs`: `ShmDriver` và `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, dùng `libc::sendfile` chuyển khoảng tệp.
- `src/net_ext.rs`: điều chỉnh socket và xuất handle native của `NetExtDriver`.
- `src/uds_pass.rs`: truyền nhiều mô tả, `MAX_PASS_FD` và hỗ trợ gửi/nhận lấy từ engine dùng chung.
- `src/tty.rs`: chế độ thô terminal và đọc/ghi kích thước.
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` và `epoll.rs` bao phủ kiểm soát sẵn sàng、bảng slot và hàng đợi trì hoãn; kiểm thử tích hợp nằm ở thư mục gốc `tests/`.
- Tô-pô và đồng hồ do hio_linux_sys cung cấp, crate này không xuất lại.

## Sử dụng và giao diện

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Thread khác có thể clone EpollWake rồi gọi wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver cơ bản và đánh thức xuyên luồng

- `EpollPlatform` thực thi `Platform`: `probe_topo` trả về `LinuxTopo` của hio_linux_sys, `new_driver` tạo `Rc<EpollDriver>` ràng buộc thread hiện tại và `EpollWake` có thể clone xuyên thread. `EpollDriver::new` là private, xây dựng thống nhất qua lối vào này.
- `EpollDriver` thực thi `IoDriver`: `flush_submit` (mô hình sẵn sàng không có hàng đợi gửi, trả về số tín hiệu đã khóa của vòng này), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (trả về mô tả `epoll`) và `local_wake`.
- `EpollDriver::cfg()` trả về `DriverCfg` lúc xây dựng; `register_aux_drain` đăng ký hook hỗ trợ xả tham chiếu yếu; khi bật `fs`, `fs_pool_started` và `fs_pool` lần lượt báo cáo và khởi động pool đĩa của vòng lặp này.
- `EpollWake` thực thi `RemoteWake`, `wake` có thể gọi ở bất kỳ thread nào. Handle được tạo bởi `new_driver`, clone chia sẻ cùng `eventfd`; gọi sau khi vòng lặp đóng là thao tác không có tác dụng.
- `hio_posix::aux::AuxDrain::drain` trả về số mục đã xử lý trong vòng này. `submit_wait` xả lần lượt một lần trước khi ngủ và sau khi trở về từ các nguồn đã đăng ký, mục được thread lõi đẩy vào không cần chờ bộ đếm.

### Tô-pô và đồng hồ

- `LinuxTopo` của hio_linux_sys thực thi `Topology`, đọc CPU logic được phép dùng và cung cấp `pin_current`, `pin_verify` ghim nhân.
- `LinuxClock` của hio_linux_sys thực thi `Clock`, `now_ns` đọc đồng hồ đơn điệu; `mono_now_ns` trả về timestamp nano-giây của cùng đồng hồ đó.
- `platform::IS_NATIVE` chỉ rõ build hiện tại có hướng đến nền tảng Linux hay không.

### Socket và vùng đệm

Cần bật đặc tính `net`.

- `UnboundSock` bao bọc mô tả chưa thuộc về vòng lặp nào, thực thi `AsRawFd` và `AsFd`, có thể dùng `domain`, `sock_type` xem giao thức và kiểu, và di chuyển theo giá trị sang nhân đích.
- `EpollSock` là socket đã được vòng lặp nhận nuôi, cung cấp `raw_fd`, `domain`, `sock_type` và `AsRawFd`. Kiểu này không thể dùng xuyên thread; sau khi đóng, `raw_fd` trả về `-1`.
- `EpollBufPool` và `EpollManagedBuf` lần lượt là alias kiểu của `ManagedBufPool` và `ManagedBuf` trong [hio_buf](https://docs.rs/hio_buf), dùng chung cùng thực thi với các backend khác.
- `EpollDriver` thực thi `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` và `sock_drop` mặc định; ngoài ra thực thi `NetStdDriver`, cung cấp `sock_from_std_tcp` và `sock_from_std_udp`.
- Mô tả mới tạo thống nhất đặt không chặn và `FD_CLOEXEC`, và áp dụng tùy chọn tái sử dụng địa chỉ, buffer gửi/nhận và `IPV6_V6ONLY` theo `SockCfg`.

### TCP và gửi tệp

Cần bật đặc tính `tcp`.

- `EpollDriver` thực thi `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- `tcp_connect_with` hoàn tất kết nối thường trước rồi gửi gói đầu; kết nối bất đồng bộ dùng sẵn sàng có thể ghi làm tín hiệu, và dùng `SO_ERROR` phân biệt thành công với từ chối.
- `tcp_recv_managed` chỉ chấp nhận sẵn sàng đọc do nhân chuyển, thuê khối pool theo lớp kích thước tự thích ứng 3 bit cho mỗi socket (K1/K2/K4/K16/K64, ban đầu K4): khi đọc đầy dung lượng khối thì tăng một cấp, sau đọc ngắn liên tiếp thì giảm một cấp, `EAGAIN` giữ cấp hiện tại. Đường nóng không còn gọi `FIONREAD`, cũng không cần `MSG_PEEK` kiểm tra lại cạnh cũ; `FIONREAD` chỉ giữ lại làm giao diện truy vấn khả năng công khai của `NetExtDriver::sock_fionread`.
- Nhận vector dùng `readv`, gửi vector dùng `sendmsg` kèm `MSG_NOSIGNAL`, tối đa 16 `iovec` đặt trên stack, vượt quá thì di chuyển sang heap và bị giới hạn bởi `UIO_MAXIOV`. `tcp_send_zc` trên `epoll` không có đường zero-copy, giống với `tcp_send`.
- Khi bật đồng thời `fs` và `tcp`, `SendFileDriver::send_file_raw` dùng `sendfile` chuyển khoảng tệp; khi offset vượt phạm vi biểu diễn được của `i64` thì báo lỗi, chiều dài bị cắt theo khoảng còn lại biểu diễn được, yêu cầu chiều dài zero trả về trực tiếp.
- Khi bật `ktls`, triển khai `AsKtlsFd` của `EpollSock` dùng `ktls_supported` báo cáo kết quả cache của `probe_kernel_tls`, `install_ktls` từ chối tay cầm không dạng luồng qua `install_ktls_stream` rồi cài đặt khóa nhận/gửi; khi chưa bật tính năng này, `AsKtlsFd` là triển khai rỗng, bit năng lực là giả.

### Truyền tải UDP

Cần bật đặc tính `udp`.

- `EpollDriver` triển khai `UdpDriver`: cấu hình đồng bộ `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`; nhận/gửi bất đồng bộ `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`; đường nhanh không chặn `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`.
- Giới hạn mỗi lot là 64 datagram. Gửi/nhận lot ưu tiên dùng một lần `recvmmsg`, `sendmmsg` để hoàn thành cả lot, khi nhân chưa thực thi thì fallback sang `recvmsg`, `sendmsg` từng gói.
- `set_gro` đặt `UDP_GRO`; `gso_max_seg` dùng một lần thử đặt để dò hỗ trợ `UDP_SEGMENT`, trả về giới hạn tải theo gia đình địa chỉ (IPv4 65507, IPv6 65487), khi dò thất bại hoặc đặt lại thất bại thì trả 1; `udp_send_gso` gộp tối đa 64 phân đoạn vào một lần `sendmsg` kèm `UDP_SEGMENT`.
- Địa chỉ đích của socket đã kết nối được kiểm tra bởi đối tác được cache khi nhận nuôi và `udp_connect`, gửi hàng loạt không gọi `getpeername` từng lot; khi địa chỉ đích không khớp vẫn từ chối bằng `EISCONN`.

### Socket miền Unix

Cần bật đặc tính `uds`.

- `EpollDriver` thực thi `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`, hỗ trợ đường dẫn hệ thống tệp và tên trừu tượng có byte đầu là NUL.
- `uds_bind` gặp `EADDRINUSE` thì dò đường dẫn trước; chỉ mục cũ vẫn là tệp socket và từ chối kết nối sẽ bị xóa rồi thử lại, người nghe hoạt động và tệp thông thường giữ nguyên.

### Thao tác tệp

Cần bật đặc tính `fs`.

- `EpollFile` cung cấp `raw_fd`, `AsRawFd` và `Debug`. Sau khi đóng, `raw_fd` trả về `-1`.
- `EpollDriver` thực thi `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` hỗ trợ `O_DIRECT` và gợi ý tắt cache; đọc/ghi định vị dùng `pread` và `pwrite`, không di chuyển con trỏ tệp dùng chung; `SyncMode::Data` và `Barrier` của `file_sync` đi `fdatasync`, `Full` đi `fsync`.
- `EpollDriver` thực thi `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` và `fs_set_time`.

### Tín hiệu

Cần bật đặc tính `signal`.

- `EpollDriver` thực thi `SignalDriver`, `Cap::signal` là `POSIX_SUPPORTED`, và cung cấp `signal_open`, `signal_next` và `signal_close`; handle tín hiệu chính là `hio_linux_sys::signal::LinuxSignal`, dùng chung cùng bộ đăng ký và xử lý tín hiệu cấp tiến trình với backend `io_uring`.
- Trạng thái thiết lập được cache trên driver, `signal_open` đặt true, `signal_close` và khi đóng vòng lặp thì làm mới theo trạng thái thực; vòng không có người theo dõi không mượn trạng thái tín hiệu.

### Biên dịch đa nền tảng

Ở mục tiêu phi Linux, thân crate là rỗng, các kiểu driver, mạng, tệp và tín hiệu đều không tồn tại. Không gian làm việc tầng trên nhờ đó có thể hoàn tất biên dịch và kiểm tra đa nền tảng trên macOS, Windows và các môi trường khác.
