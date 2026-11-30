[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Hậu-đầu macOS của runtime hio, triển khai trực tiếp dựa trên giao diện `kevent64` của `kqueue`, cung cấp cho vòng lặp thực thi đơn nhân: quản lý topology và chất lượng dịch vụ, đánh thức liên luồng, bộ đệm sẵn sàng socket, TCP, UDP, socket Unix domain cùng pool file khởi động theo yêu cầu.

macOS không có `eventfd`, cũng không thể gửi yêu cầu bất đồng bộ cho socket. `hio_mac` dùng một descriptor `kqueue` để mang vòng lặp; gửi, thu hoạch và đánh thức đều hội tụ về cùng một đường dẫn. File thường không thể do `kqueue` điều khiển, được giao cho thread pool file khởi động theo yêu cầu.

## Đặc điểm cốt lõi

- Vòng lặp sự kiện đơn mô tả: gửi, thu hoạch và đánh thức dùng chung một `kqueue`; thay đổi được chia lô 128 để giao cho kernel và đọc phản hồi `EV_ERROR`, giới hạn lô sự kiện cũng là 128.
- Sẵn sàng kích hoạt cạnh: khi nhận lần đầu, tạm giữ `EVFILT_READ` và `EVFILT_WRITE` (`EV_CLEAR`), gửi hàng loạt đăng ký kèm vòng `submit_wait` tiếp theo; giai đoạn ổn định gửi/nhận không còn gửi thay đổi. Mỗi socket kết nối trực tiếp với bộ đệm đơn nhân `Rc<SockReady>`, đường dẫn nóng không khóa.
- Đánh thức xuyên luồng: `MacWake` giữ cờ tỉnh thức chia sẻ và `EVFILT_USER` đã đăng ký; khi vòng lặp đích đang chạy chỉ đặt cờ, chỉ khi đích đang ngủ hoặc sắp ngủ mới dùng `NOTE_TRIGGER` để vào kernel.
- Đặt chất lượng dịch vụ: `MacTopo` phân tích lõi hiệu năng và lõi hiệu suất từ `hw.perflevel*`, khi đặt thì thiết lập lớp QoS của `pthread` và gắn thêm gợi ý affinity cache Mach.
- Pool đĩa tùy chọn: `FsPool` khởi động khi thao tác file lần đầu, thread worker cư trú trên nhân hiệu năng với `QOS_CLASS_USER_INITIATED`, tránh chi phí độ trễ đánh thức liên cụm do bùng phát đồng bộ. Nhân và thread worker giao tiếp qua hai vòng SPSC căn chỉnh 128 byte; ô vòng giới hạn trong một dòng cache (`FsOp` ≤ 48 byte, `SubJob` và `DoneJob` ≤ 64 byte), các hộp `OpenPath` và `IovSet` rỗi được trả về pool để tái sử dụng.
- Phá hủy đồng bộ: `Drop` của `MacFile` và `MacSock` trực tiếp thông qua `file_drop` / `sock_drop` mặc định để giải phóng descriptor và đăng ký sẵn sàng trên thread gọi, không phân bổ tác vụ, cũng không phụ thuộc vòng lặp đang chạy.
- Mảnh tính năng trực giao: `net`, `tcp`, `udp`, `uds`, `fs` mỗi cái có cổng riêng, đưa nguyên ngữ tương ứng theo yêu cầu.

## Cổng tính năng

| Tên tính năng | Kích hoạt kèm theo | Khả năng mới |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Tính năng trống mặc định | Không | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Không | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, bảng sẵn sàng socket |
| `tcp` | `net` | Thực hiện `TcpDriver`, kết nối bằng `connectx`, gửi/nhận vector, nhận gói được quản lý theo gợi ý `kevent64_s::data` |
| `udp` | `net` | Thực hiện `UdpDriver`, gửi/nhận hàng loạt 64 gói, gửi/nhận ECN, xác minh đích socket đã kết nối |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (truyền nguyên tử nhiều handle qua `SCM_RIGHTS`) |
| `fs` | Không | `MacFile`, `FsOp`, `FsPool`, toàn bộ thao tác file bất đồng bộ và `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Không | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) và `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Không | `ShmDriver` và `MacShm` (`shm_open` + `mmap`) |
| `proc` | Không | `ProcSpawnDriver` (kế thừa danh sách trắng `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Không | `TtyDriver` và `MacRawGuard` |
| `signal` | Không | `SignalDriver` và `MacSignal` (`EVFILT_SIGNAL`) |

Khi bật đồng thời `fs` và `tcp`, `MacDriver` thêm triển khai `SendFileDriver`, dùng `sendfile` của Darwin để đưa vùng file vào socket.

## Bố cục file

- `src/lib.rs`: tổ chức module, cổng tính năng và xuất công khai từ gốc crate.
- `src/error.rs`: `MacError` và chuyển đổi sang `io::Error`.
- `src/topo.rs`: phân tích topo và đặt chất lượng dịch vụ của `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: cờ tỉnh thức chia sẻ và triển khai đánh thức `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` và vòng lặp sự kiện `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, mã hóa địa chỉ socket và chờ sẵn sàng.
- `src/tcp.rs`: `TcpDriver`, kết nối bằng `connectx`, nhận/gửi vector, nhận gói quản lý và `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, xử lý lô `recvmsg_x`/`sendmsg_x` và lùi từng gói.
- `src/uds.rs`: `UdsDriver`, mã hóa địa chỉ miền Unix và thu hồi đường dẫn cũ.
- `src/fs_pool.rs`: `FsPool`, vòng lặp một nhà sản xuất một người tiêu dùng, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` và `SendFileDriver`.
- `examples/wake_cancel.rs`: minh họa đánh thức xuyên luồng, xả phụ, gửi tạm thời và thu hồi nhàn rỗi.

## Sử dụng và giao diện

Dưới đây là ví dụ hoàn chỉnh có thể chạy, tương ứng với `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Trình điều khiển cơ bản và đánh thức xuyên luồng

- `MacPlatform` triển khai `Platform`, `probe_topo` trả về `MacTopo`, `new_driver` tạo `Rc<MacDriver>` gắn với luồng hiện tại và `MacWake` có thể truyền xuyên luồng. `MacDriver::new` tương đương.
- `MacDriver` triển khai `IoDriver`, cung cấp `flush_submit`, `submit_wait`, `reclaim_idle` và `local_wake`. `submit_wait(None)` đợi đến khi hoàn tất, đánh thức hoặc tín hiệu; `Some(d)` giới hạn thời gian chờ; thời gian chờ vượt quá `i32::MAX` giây sẽ bị cắt.
- `MacDriver` còn có `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` và `register_aux_drain`. Bật `net` thì có `ready_live_cnt`, `ready_seg_cnt`; bật `fs` thì có `fs_pool_started` và `fs_pool`.
- `AuxDrain::drain` trả về số mục đã xử lý trong vòng này. `submit_wait` xả một lần nguồn đã đăng ký trước khi ngủ và sau khi trả về, nên mục do luồng lõi đẩy không cần đợi bộ định thời, mục do luồng khác đẩy sẽ đến cùng với đánh thức.
- `MacWake` triển khai `RemoteWake`, `wake` gọi được ở bất kỳ luồng nào. Sau khi đóng handle, gọi trở thành thao tác rỗng; khi vòng lặp đích đang chạy chỉ đặt cờ chia sẻ, chỉ khi đích ở chế độ nhàn rỗi mới kích hoạt `EVFILT_USER`.

### Phát hiện topo và đồng hồ

- `MacTopo` triển khai `Topology`, đọc `hw.nperflevels` cùng `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, đánh dấu mức không là lõi hiệu năng, các mức còn lại là lõi hiệu suất; thiếu cây này thì lùi về `hw.logicalcpu`, `hw.ncpu` và `hw.physicalcpu`.
- `pin_current` đặt `QOS_CLASS_USER_INTERACTIVE` hoặc `QOS_CLASS_UTILITY` theo loại lõi, và viết nhãn affinity cache bằng `thread_affinity_policy`; `pin_verify` đọc lại chính sách affinity, khi kernel không hỗ trợ truy vấn thì dùng gợi ý QoS của luồng hiện tại.
- `MacClock` triển khai `Clock`, cả `now_ns` và `mono_now_ns` đều đọc `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Đồng hồ này do commpage cung cấp, lấy mẫu không đi vào hệ thống gọi, và giữ đơn điệu trong vòng đời tiến trình.
- Module `platform` chỉ tồn tại trong bản build macOS, `IS_NATIVE` luôn đúng.

### Socket và bộ đệm chung

Cần bật tính năng `net`.

- `UnboundSock` bao bọc mô tả chưa thuộc về vòng lặp nào, triển khai `AsRawFd` và `AsFd`, có thể dùng `domain`, `sock_type` để xem họ giao thức và kiểu, và di chuyển theo giá trị giữa các lõi.
- `MacSock` là socket đã được vòng lặp nhận, cung cấp `raw_fd`, `domain`, `sock_type` và `AsRawFd`. Kiểu này không thể xuyên luồng, khi hủy thì trả lại ô sẵn sàng.
- `MacBufPool` cung cấp `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` và `mapped_byte_cnt`; `MacManagedBuf` cung cấp `len`, `cap`, `is_empty`, `class`, `as_slice`, và triển khai `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` và `SetLen`.
- `MacDriver` triển khai `NetDriver`, cung cấp `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` và `sock_drop` mặc định. Descriptor mới được thiết lập thống nhất là non-blocking, `FD_CLOEXEC` và `SO_NOSIGPIPE`, đồng thời áp dụng theo `SockCfg`: tái sử dụng địa chỉ, `TCP_NODELAY`, bộ đệm gửi/nhận và `IPV6_V6ONLY`.
- Mã hóa địa chỉ viết vào `sin_len` hoặc `sin6_len`; giải mã trước tiên kiểm tra độ dài đủ bao phủ họ địa chỉ và biến thể tương ứng, rồi mới đọc trường.

### Truyền TCP và gửi file

- Sau khi bật tính năng `tcp`, `MacDriver` triển khai `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- `tcp_connect_with` ưu tiên gọi `connectx` và gửi gói đầu cùng SYN; khi kernel từ chối gọi này thì lùi về `connect` thường kèm gửi. Sau khi kết nối bất đồng bộ hoàn tất, dùng `SO_ERROR` để phân biệt thành công và từ chối.
- Nhận/gửi vector dùng `readv` và `writev`; tối đa 16 `iovec` đặt trên stack, vượt quá thì chuyển lên heap và bị giới hạn bởi `IOV_MAX`. `tcp_send_zc` trên Darwin không có đường sao chép không, giống `tcp_send`.
- `tcp_recv_managed` đọc gợi ý byte đi kèm sự kiện sẵn sàng, khi cần dùng `FIONREAD` và một lần `MSG_PEEK` để xác nhận lại, rồi mượn khối pool kích thước tối thiểu theo gợi ý; khi gợi ý lệch thì trả lại khối pool và ngủ lại.
- Khi bật đồng thời `fs` và `tcp`, `MacDriver::send_file_fd` và `SendFileDriver::send_file_raw` dùng `sendfile` để chuyển vùng file. Kernel cũng ghi số byte đã tiến khi gặp `EAGAIN` hoặc tín hiệu gián đoạn, vòng lặp dựa vào đó để tiến offset; yêu cầu độ dài bằng không trả về trực tiếp trước khi gọi.

### Xử lý lô UDP và ECN

Cần bật tính năng `udp`.

- `MacDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), nhận/gửi đơn gói và lô bất đồng bộ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) và đường nhanh không chặn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn lô đơn là 64 datagram. `recvmsg_x` và `sendmsg_x` được phân giải bằng `dlsym(RTLD_DEFAULT, ...)` khi dùng lần đầu và cache theo tiến trình; khi thiếu symbol hoặc trả về `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` thì lùi từng gói về `recvmsg` và `sendmsg`. Bản build debug đặt `HIO_MAC_UDP_NO_MSG_X` để buộc đi đường lùi.
- `MsghdrX` khai báo theo `struct msghdr_x` của XNU, assertion thời điểm biên dịch ghim mỗi offset trường của `msghdr` công khai cùng kích thước và căn chỉnh tổng thể lên cấu trúc đó.
- Phía nhận đọc loại lưu lượng từng gói qua `IP_RECVTOS` hoặc `IPV6_RECVTCLASS`, lấy hai bit thấp làm mã ECN; `set_tos_ecn` ghi lần lượt vào `IP_TOS` và `IPV6_TCLASS`.
- Gửi lô trên socket đã kết nối trước tiên dùng `getpeername` đọc ra đối phương và so từng gói, không khớp thì báo `EISCONN`, tránh `sendmsg_x` lặng lẽ bỏ qua địa chỉ đích trên đường nhanh kết nối.
- `set_gro` chấp nhận yêu cầu nhưng không thực hiện gộp, `gso_max_seg` trả về 1; `udp_send_gso` gửi mỗi đoạn như datagram độc lập vào gọi lô.

### Socket miền Unix

Cần bật tính năng `uds`.

- `MacDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`.
- Đường dẫn phải là đường dẫn hệ thống file không rỗng: tên trừu tượng byte đầu là NUL bị từ chối, NUL nội bộ và đường dẫn kèm NUL cuối không vừa độ dài `sun_path` cũng báo lỗi; khi mã hóa ghi vào `sun_len`, độ dài bao phủ họ địa chỉ, đường dẫn và NUL cuối.
- `uds_bind` gặp `EADDRINUSE` trước tiên dùng gói thăm datagram để kết nối đường dẫn đó: chỉ các mục cũ vẫn là file socket và trả về `ECONNREFUSED` sẽ bị xóa rồi thử lại, người listen hoạt động, file thường, thư mục và liên kết biểu tượng giữ nguyên.

### Thao tác file và hồ đĩa

Cần bật tính năng `fs`.

- `MacFile` cung cấp `raw_fd`, `AsRawFd` và `Debug`. Mô tả được giữ bằng `Rc<OwnedFd>`, thao tác đang chạy giữ bản clone riêng, sau khi hủy future và bỏ handle thì người giữ cuối cùng đóng.
- `FsPool` do `MacDriver::fs_pool` khởi động theo yêu cầu. `submit` trả về `FsFuture`, `submit_batch` trả về `Vec<FsFuture<R>>` sắp theo thứ tự đầu vào, đầu ra đều là `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` và `worker_qos` dùng để quan sát.
- `FsOp` cung cấp `nop`, `callback`, cùng bộ dựng không an toàn `read_at`, `write_at` yêu cầu người gọi đảm bảo mô tả và bộ đệm vẫn sống. Khi future bị bỏ sớm thì ngắt theo cờ hủy của ô vòng lặp, tải bị bỏ neo cạnh ô, do luồng lõi giải phóng khi xả sự kiện hoàn tất.
- Giữa lõi và luồng làm việc là hai vòng lặp 256 ô một nhà sản xuất một người tiêu dùng, hai chỉ số mỗi cái chiếm một dòng cache 128 byte; trước khi luồng làm việc vào ngủ và trước khi lõi gõ chuông đều thực hiện hàng rào `SeqCst`, tránh trên ARM64 việc sắp xếp lại lưu và nạp làm mất đánh thức. Luồng làm việc bắt panic của thao tác và phát hành hoàn tất lỗi, tránh ô vòng lặp bị mất vĩnh viễn.
- `MacDriver` triển khai `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin không có `O_DIRECT`, `direct_supported` trả về đúng, khi mở dùng `F_NOCACHE` để tắt cache buffer nhất thể của mô tả đó, từ chối gợi ý này sẽ làm mở thất bại; `no_cache` chỉ cố hết sức tắt cache. Đọc/ghi thường lần lượt dùng `pread` và `pwrite` giao cho luồng làm việc, độ dài mỗi lần không vượt `i32::MAX`; handle có `O_APPEND` chuyển sang `write` vì XNU sẽ bỏ nghĩa ghép thêm trên `pwrite`.
- `file_sync` với `SyncMode::Data` và `SyncMode::Barrier` đi `F_BARRIERFSYNC`, `SyncMode::Full` đi `F_FULLFSYNC`; khi volume không hỗ trợ lệnh tương ứng thì lùi về `fsync`. `fs_sync_dir` mở thư mục bằng `O_DIRECTORY` rồi thực thi `F_FULLFSYNC`.
- `file_alloc` dùng `F_PREALLOCATE` cùng `F_PEOFPOSMODE` để dự trữ đến cuối đích, trước tiên yêu cầu liên tục, thất bại thì bỏ tính liên tục và thử lại; `file_advise` dùng `F_RDAHEAD` bật tắt đọc trước tuần tự, `Advise::DontNeed` trả về trực tiếp.

### Build chéo không macOS

Trên mục tiêu không macOS, không biên dịch module trình điều khiển, mạng và file, chỉ xuất `MacError` và `From<MacError> for io::Error`, module `platform` cũng không tồn tại. Workspace cấp trên nhờ đó có thể hoàn thành biên dịch và kiểm tra đa nền tảng trên Linux, Windows và các môi trường khác.
