# hio_mac

Backend macOS của runtime hio, triển khai trực tiếp dựa trên giao diện `kevent64` của `kqueue`, cung cấp cho vòng lặp thực thi đơn nhân: quản lý topology và chất lượng dịch vụ, đánh thức liên luồng, cache sẵn sàng socket, TCP, UDP, socket Unix domain và pool tệp khởi động theo yêu cầu.

macOS không có `eventfd`, cũng không thể gửi yêu cầu bất đồng bộ lên socket. `hio_mac` dùng một descriptor `kqueue` để mang vòng lặp; gửi, thu hoạch và đánh thức đều hội tụ về cùng một đường dẫn; tệp thường không thể do `kqueue` vận hành, giao cho thread của pool tệp khởi động theo yêu cầu.

## Đặc điểm cốt lõi

- Vòng lặp sự kiện đơn mô tả: gửi, thu hoạch và đánh thức dùng chung một `kqueue`; thay đổi được chia lô 128 để giao cho kernel và đọc phản hồi `EV_ERROR`, giới hạn lô sự kiện cũng là 128.
- Sẵn sàng theo mép: lần đầu thu nhận, tạm lưu `EVFILT_READ` và `EVFILT_WRITE` (`EV_CLEAR`), theo vòng `submit_wait` kế tiếp gửi đăng ký hàng loạt, trạng thái ổn định gửi/nhận không còn đăng ký thay đổi; handle bao bọc chia sẻ `hio_reactor::Sock` của engine, kết trực tiếp cache đơn nhân `Rc<SockReady>`, đường nóng không khóa. Gửi thành công thì ghi trực tiếp `set_registered(true)` theo tiền tố đã tiêu thụ, không còn giải mã `udata` hay tra bảng, chi phí đánh dấu bộ lọc ghép cặp không phụ thuộc độ dài thay đổi; tiền tố đã tiêu thụ do con trỏ `change_head` tiến, không còn di chuyển đuôi. Tiền tố bị cắt giữa ghép cặp thì cặp đó giữ ở trạng thái treo và chỉ trừ số đã tiêu thụ; giải phóng socket chỉ đánh tombstone thay đổi của nó và xóa mục treo tương ứng, đuôi nén một lần khi vòng gửi kế tiếp, không còn sắp xếp lại các chỉ mục còn lại cho từng socket.
- Giải phóng trễ theo vùng: khi vòng lặp đang giữ descriptor mượn bị đóng, mục giải phóng được nhóm theo vòng lặp sở hữu và xếp hàng; mỗi vòng chỉ lấy nhóm của chính vòng lặp, mục giải phóng treo của vòng khác không tham gia quét, nhóm của vòng lặp đã biến mất do thread hiện tại giải phóng thống nhất trước khi kernel hoàn tất.
- Trang cơ và canh tự thích ứng: buffer hàng loạt của `getattrlistbulk` làm tròn lên theo `hio_buf::page_byte()`, thông tin volume khi `statfs` không báo kích thước khối thì lùi về trang cơ; khoảng `F_PREALLOCATE` làm tròn ra ngoài theo `hio_buf::io_align()` (trang cơ không nhỏ hơn 4 KiB), không còn coi 4 KiB là kích thước trang của Apple Silicon.
- Đánh thức xuyên luồng: `MacWake` giữ cờ tỉnh thức chia sẻ và `EVFILT_USER` đã đăng ký; khi vòng lặp đích đang chạy chỉ đặt cờ, chỉ khi đích đang ngủ hoặc sắp ngủ mới dùng `NOTE_TRIGGER` để vào kernel.
- Đặt chất lượng dịch vụ: `MacTopo` phân tích nhân hiệu năng và nhân hiệu quả từ `hw.perflevel*`, khi đặt thì thiết lập lớp chất lượng dịch vụ `pthread` và gắn thêm gợi ý gắn kết cache Mach; vòng lặp sự kiện lấy `QOS_CLASS_USER_INTERACTIVE`, thread worker chặn có thể lấy `QOS_CLASS_UTILITY` qua `background_worker_init`, khi kernel từ chối thì chỉ giữ lớp kế thừa; lớp worker của pool đĩa do `hio_fsblock` tự dò.
- Pool đĩa tùy chọn: `hio_fsblock::FsPool` khởi động khi thao tác tệp đầu tiên, thread worker ở `QOS_CLASS_USER_INITIATED` trên nhân hiệu năng, tránh chi phí trễ đánh thức liên cluster do burst đồng bộ; core và thread worker liên lạc qua hai vòng SPSC canh 128 byte, ô vòng giới hạn trong một dòng cache (`FsOp` ≤ 48 byte, `SubJob` và `DoneJob` ≤ 64 byte), hộp `OpenPath` và `IovSet` nhàn rỗi trả về pool tái sử dụng.
- Phá hủy đồng bộ: `Drop` của `MacFile` và `MacSock` trực tiếp thông qua `file_drop` / `sock_drop` mặc định để giải phóng descriptor và đăng ký sẵn sàng trên thread gọi, không phân bổ tác vụ, cũng không phụ thuộc vòng lặp đang chạy.
- Mảnh tính năng trực giao: `net`, `tcp`, `udp`, `uds`, `fs` mỗi cái có cổng riêng, đưa nguyên ngữ tương ứng theo yêu cầu.

## Cổng tính năng

| Tên tính năng | Kích hoạt kèm theo | Khả năng mới |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Đặc tính rỗng mặc định | Không       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Không       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, bảng sẵn sàng chia sẻ của `hio_reactor`                    |
| `tcp` | `net` | Thực hiện `TcpDriver`, kết nối bằng `connectx`, gửi/nhận vector, nhận gói được quản lý theo gợi ý `kevent64_s::data` |
| `udp` | `net` | Thực hiện `UdpDriver`, gửi/nhận hàng loạt 64 gói, gửi/nhận ECN, xác minh đích socket đã kết nối |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (truyền nguyên tử nhiều handle qua `SCM_RIGHTS`) |
| `fs`       | Không       | `MacFile`, `FsOp`/`FsPool` của `hio_fsblock`, bộ driver tệp bất đồng bộ đầy đủ và `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Không | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) và `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Không | `ShmDriver` và `MacShm` (`shm_open` + `mmap`) |
| `proc` | Không | `ProcSpawnDriver` (kế thừa danh sách trắng `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Không | `TtyDriver` và `MacRawGuard` |
| `signal` | Không | `SignalDriver` và `MacSignal` (`EVFILT_SIGNAL`) |

Khi bật đồng thời `fs` và `tcp`, `MacDriver` thêm triển khai `SendFileDriver`, dùng `sendfile` của Darwin để đưa vùng file vào socket.

## Bố cục file

- `src/lib.rs`: tổ chức module, cổng tính năng và xuất công khai từ gốc crate.
- `src/tune.rs`: suy luận thuần không phụ thuộc nền tảng: ánh xạ lớp chất lượng dịch vụ, làm tròn thời gian chờ theo tick, làm tròn khoảng `io_align` và lùi dò, có thể test đơn trên host không phải Darwin.
- `src/topo.rs`: phân tích topology và đặt chất lượng dịch vụ của `MacTopo`, dò trang cơ và tiết kiệm pin, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: cờ tỉnh thức chia sẻ và triển khai đánh thức `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` và vòng lặp sự kiện `kevent64`, trạng thái sẵn sàng chia sẻ `ReactorInner`; danh sách tạm lưu dùng con trỏ `change_head` và đánh dấu tombstone để loại bỏ di chuyển từng socket, đăng ký xả phụ trợ tái sử dụng `hio_posix::aux`.
- `src/watch.rs`: thực hiện `WatchDriver` cho theo dõi thư mục, thoát tiến trình và descriptor trần; bảng slot tái sử dụng `hio_slab::GenSlab`, token theo dõi giữ đánh dấu watch ở bit cao.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, thực hiện `ReactorHost`, cùng chuyển tiếp từ `NetDriver` / `NetStdDriver` đến engine chia sẻ.
- `src/tcp.rs`: chuyển tiếp `TcpDriver`, thiết lập kết nối `connectx`, `sendfile` và `writev` phân tán của `StreamVecHost`.
- `src/udp.rs`: chuyển tiếp `UdpDriver` và xử lý hàng loạt `recvmsg_x`/`sendmsg_x` của `UdpBatchHost` cùng lùi từng gói.
- `src/uds.rs`: chuyển tiếp `UdsDriver`; địa chỉ Unix domain, bind và thu hồi đường dẫn cũ do engine chia sẻ và `hio_posix::uds` cung cấp.
- `src/fs.rs`: handle `MacFile` không trong suốt, bind `FsBlockHost`, chuyển tiếp `FsDriver` và `SendFileDriver`; `file_alloc` làm tròn khoảng theo `io_align` trước khi giao cho pool đĩa, pool đĩa và thao tác tệp chung đến từ `hio_fsblock`, phụ trợ tệp POSIX đến từ `hio_posix`.
- `src/fs_bulk.rs`: quét hàng loạt `getattrlistbulk` và đọc thông tin volume của `FsBulkDirDriver`; buffer hàng loạt làm tròn lên theo trang cơ.
- `src/mount.rs`: snapshot bảng mount `EVFILT_FS` + `getfsstat` và gộp khác biệt (tái sử dụng `hio_trait::diff_mount_li`, thay đổi dung lượng còn lại và tổng đều không tính là mount lại); slot handle tái sử dụng `hio_slab::GenSlab`, khi thiếu kích thước khối volume thì lùi về `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: minh họa đánh thức xuyên luồng, xả phụ, gửi tạm thời và thu hồi nhàn rỗi.

## Sử dụng và giao diện

Dưới đây là ví dụ hoàn chỉnh có thể chạy, tương ứng với `examples/wake_cancel.rs`:

```rust
//! Đánh thức liên luồng, xả phụ trợ và gửi tạm lưu trên một vòng lặp sự kiện macOS đơn.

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

  /// Thời gian demo cho phép bên gửi chạy.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Khoảng giữa hai lần đánh thức của bên gửi.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Giới hạn chờ ngắn để kết thúc demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Số mục producer đẩy vào mỗi lần đánh thức.
  const ITEM_CNT: usize = 3;

  /// Nguồn phụ trợ được vòng lặp xả trống trước và sau mỗi lần chờ.
  struct DrainHook {
    /// Số mục producer đã đẩy vào nhưng vòng lặp chưa giải phóng.
    pending: Arc<AtomicUsize>,
    /// Số mục hook này giải phóng trong vòng đời của vòng lặp.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Chạy demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS không thể cố định thread id, khi đặt thì đổi thành yêu cầu lớp chất lượng dịch vụ của core được chọn,
    // và gắn kèm gợi ý gắn kết cache Mach bên cạnh.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Vòng lặp chỉ giữ tham chiếu yếu, nguồn tự quản vòng đời của mình.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Thread hệ điều hành thường không giữ vòng lặp, do đó chỉ tăng đếm đánh thức,
    // và đẩy công việc vào xả phụ trợ.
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
    // Đánh thức đến trước khi vòng lặp đặt lại về nhàn rỗi sẽ chỉ làm vòng sau thành
    // quét không chặn không có sự kiện kernel, do đó bên gửi liên tục đánh thức cho đến khi thực sự thu được một sự kiện đánh thức.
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

    // Build cơ bản không tạm lưu thay đổi kernel nào, do đó flush không giao gì.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Chờ có giới hạn dù chưa hoàn tất cũng sẽ trả về khi timer hết.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Thu hồi nhàn rỗi giải phóng buffer để lại từ đợt burst đã xả.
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

- `MacPlatform` thực hiện `Platform`, `probe_topo` trả về `MacTopo`, `new_driver` tạo `Rc<MacDriver>` bind thread hiện tại và `MacWake` có thể truyền liên thread, và cố đặt thread hiện tại thành `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` tương đương có thể dùng; `new_with_tick` nhận trực tiếp tick chờ.
- `MacDriver` thực hiện `IoDriver`, cung cấp `flush_submit`, `submit_wait`, `reclaim_idle` và `local_wake`. `submit_wait(None)` chờ đến khi hoàn tất, đánh thức hoặc tín hiệu, `Some(d)` giới hạn thời gian chờ; sau khi cài tick, chờ khác không làm tròn lên theo tick đó, chưa cài tick hoặc chờ bằng giữ nguyên thời gian, timeout vượt `i32::MAX` giây sẽ bị cắt.
- `MacDriver` còn có `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` và `register_aux_drain`. Bật `net` thì cung cấp `ready_live_cnt`, `ready_seg_cnt`; bật `fs` thì cung cấp `fs_pool_started` và `fs_pool`.
- `AuxDrain::drain` trả về số mục đã xử lý trong vòng này. `submit_wait` xả một lần nguồn đã đăng ký trước khi ngủ và sau khi trả về, nên mục do luồng lõi đẩy không cần đợi bộ định thời, mục do luồng khác đẩy sẽ đến cùng với đánh thức.
- `MacWake` triển khai `RemoteWake`, `wake` gọi được ở bất kỳ luồng nào. Sau khi đóng handle, gọi trở thành thao tác rỗng; khi vòng lặp đích đang chạy chỉ đặt cờ chia sẻ, chỉ khi đích ở chế độ nhàn rỗi mới kích hoạt `EVFILT_USER`.

### Phát hiện topo và đồng hồ

- `MacTopo` triển khai `Topology`, đọc `hw.nperflevels` cùng `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, đánh dấu mức không là lõi hiệu năng, các mức còn lại là lõi hiệu suất; thiếu cây này thì lùi về `hw.logicalcpu`, `hw.ncpu` và `hw.physicalcpu`.
- `pin_current` đặt `QOS_CLASS_USER_INTERACTIVE` hoặc `QOS_CLASS_UTILITY` theo loại lõi, và viết nhãn affinity cache bằng `thread_affinity_policy`; `pin_verify` đọc lại chính sách affinity, khi kernel không hỗ trợ truy vấn thì dùng gợi ý QoS của luồng hiện tại.
- `probe_page_byte` ưu tiên đọc `hw.pagesize`, thất bại lùi về `hio_buf::page_byte()`, tiếp lùi 4 KiB; `probe_low_power` chỉ đọc `HIO_LOW_POWER`, thiếu hoặc là `0` thì `false`, không do dò thất bại mà nhầm bật busy-polling.
- `profile_env` gộp trang cơ, tiết kiệm pin và preset thành `ProfileEnv`; macOS không có NUMA và cgroup, hai mục giữ tắt.
- `background_worker_init` có thể truyền trực tiếp cho `hio_exec::BlockingCfg::with_worker_init`; khi tạo `MacDriver` dùng cùng nguyên thủy đặt thread hiện tại thành lớp tương tác. Cả hai đều dùng `pthread_set_qos_class_np` đặt thread hiện tại, thất bại chỉ giữ lớp kế thừa.
- `MacClock` triển khai `Clock`, cả `now_ns` và `mono_now_ns` đều đọc `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Đồng hồ này do commpage cung cấp, lấy mẫu không đi vào hệ thống gọi, và giữ đơn điệu trong vòng đời tiến trình.
- Module `platform` chỉ tồn tại trong bản build macOS, `IS_NATIVE` luôn đúng.

### Hạng tự thích ứng phần cứng

- Kích thước trang lấy theo `hw.pagesize`, `io_align` lấy `max(4 KiB, page_byte)`; trang 16 KiB của Apple Silicon do đó đồng thời ràng buộc buffer I/O trực tiếp và khoảng pre-alloc.
- Vòng lặp sự kiện mặc định giữ thời gian chờ chính xác của bên gọi; khi `new_with_tick` truyền tick khác không, timeout có giới hạn làm tròn lên theo tick đó, timeout bằng vẫn chỉ quét không chặn một lần.
- Core P/E do `hw.perflevel*` xác định, thiếu thì tất cả lùi về core hiệu năng; vòng lặp sự kiện lấy lớp tương tác, thread chặn có thể cài lớp tiện ích, thiết lập có thể thất bại an toàn khi chạy, thread đã bind core giữ lại lớp của nó.
- Pin thấp do bên khởi động tuyên bố qua `HIO_LOW_POWER` (khác rỗng và không phải `0` thì bật); khi đặt, runtime bắt buộc `Interrupt` và tắt NAPI, backend macOS không tự đoán trạng thái pin.

### Socket và bộ đệm chung

Cần bật tính năng `net`.

- `UnboundSock` bao bọc mô tả chưa thuộc về vòng lặp nào, triển khai `AsRawFd` và `AsFd`, có thể dùng `domain`, `sock_type` để xem họ giao thức và kiểu, và di chuyển theo giá trị giữa các lõi.
- `MacSock` là socket đã được vòng lặp nhận, cung cấp `raw_fd`, `domain`, `sock_type` và `AsRawFd`. Kiểu này không thể xuyên luồng, khi hủy thì trả lại ô sẵn sàng.
- `MacBufPool` và `MacManagedBuf` lần lượt là alias kiểu của `hio_buf::ManagedBufPool` và `ManagedBuf`, dùng chung cùng implement với các backend khác. Pool cung cấp `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` và `mapped_byte_cnt`; buffer cung cấp `len`, `cap`, `is_empty`, `class`, `as_slice`, và thực hiện `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` và `SetLen`.
- `MacDriver` triển khai `NetDriver`, cung cấp `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` và `sock_drop` mặc định. Descriptor mới được thiết lập thống nhất là non-blocking, `FD_CLOEXEC` và `SO_NOSIGPIPE`, đồng thời áp dụng theo `SockCfg`: tái sử dụng địa chỉ, `TCP_NODELAY`, bộ đệm gửi/nhận và `IPV6_V6ONLY`.
- Mã hóa địa chỉ viết vào `sin_len` hoặc `sin6_len`; giải mã trước tiên kiểm tra độ dài đủ bao phủ họ địa chỉ và biến thể tương ứng, rồi mới đọc trường.

### Truyền TCP và gửi file

- Sau khi bật tính năng `tcp`, `MacDriver` triển khai `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- `tcp_connect_with` ưu tiên gọi `connectx` và gửi gói đầu cùng SYN; khi kernel từ chối gọi này thì lùi về `connect` thường kèm gửi. Sau khi kết nối bất đồng bộ hoàn tất, dùng `SO_ERROR` để phân biệt thành công và từ chối.
- Nhận/gửi vector dùng `readv` và `writev`; tối đa 16 `iovec` đặt trên stack, vượt quá thì chuyển lên heap và bị giới hạn bởi `IOV_MAX`. `tcp_send_zc` trên Darwin không có đường sao chép không, giống `tcp_send`.
- `tcp_recv_managed` đọc gợi ý byte đi kèm sự kiện sẵn sàng, khi cần dùng `FIONREAD` và một lần `MSG_PEEK` để xác nhận lại, rồi mượn khối pool kích thước tối thiểu theo gợi ý; khi gợi ý lệch thì trả lại khối pool và ngủ lại.
- Khi bật cả `fs` và `tcp`, `MacDriver::send_file_fd` và `SendFileDriver::send_file_raw` dùng `sendfile` để vận chuyển khoảng tệp. Kernel khi `EAGAIN` hoặc tín hiệu gián đoạn cũng viết số byte đã tiến, vòng lặp dựa vào đó tiến offset; yêu cầu độ dài bằng trả về trực tiếp trước khi gọi, socket không stream báo `InvalidInput`.

### Xử lý lô UDP và ECN

Cần bật tính năng `udp`.

- `MacDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), nhận/gửi đơn gói và lô bất đồng bộ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) và đường nhanh không chặn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn hàng đơn là 64 datagram. `recvmsg_x` và `sendmsg_x` được phân giải qua `dlsym(RTLD_DEFAULT, ...)` khi dùng lần đầu và cache theo tiến trình; khi thiếu symbol hoặc trả về `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` thì lùi từng gói `recvmsg` và `sendmsg`. Build debug đặt `HIO_MAC_UDP_NO_MSG_X` có thể buộc đi đường lùi, biến đọc một lần theo tiến trình.
- `udp_send_connected` và `try_send_connected` bỏ qua địa chỉ đích trên socket đã kết nối, tránh XNU từ chối địa chỉ explicit bằng `EISCONN`.
- `MsghdrX` khai báo theo `struct msghdr_x` của XNU, assertion thời điểm biên dịch ghim mỗi offset trường của `msghdr` công khai cùng kích thước và căn chỉnh tổng thể lên cấu trúc đó.
- Phía nhận đọc loại lưu lượng từng gói qua `IP_RECVTOS` hoặc `IPV6_RECVTCLASS`, lấy hai bit thấp làm mã ECN; `set_tos_ecn` ghi lần lượt vào `IP_TOS` và `IPV6_TCLASS`.
- Gửi lô trên socket đã kết nối trước tiên dùng `getpeername` đọc ra đối phương và so từng gói, không khớp thì báo `EISCONN`, tránh `sendmsg_x` lặng lẽ bỏ qua địa chỉ đích trên đường nhanh kết nối.
- `set_gro` chấp nhận yêu cầu nhưng không thực hiện gộp, `gso_max_seg` trả về 1; `udp_send_gso` gửi mỗi đoạn như datagram độc lập vào gọi lô.

### Socket miền Unix

Cần bật tính năng `uds`.

- `MacDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`.
- Đường dẫn phải là đường dẫn hệ thống file không rỗng: tên trừu tượng byte đầu là NUL bị từ chối, NUL nội bộ và đường dẫn kèm NUL cuối không vừa độ dài `sun_path` cũng báo lỗi; khi mã hóa ghi vào `sun_len`, độ dài bao phủ họ địa chỉ, đường dẫn và NUL cuối.
- `uds_bind` gặp `EADDRINUSE` trước tiên dùng gói thăm datagram để kết nối đường dẫn đó: chỉ các mục cũ vẫn là file socket và trả về `ECONNREFUSED` sẽ bị xóa rồi thử lại, người listen hoạt động, file thường, thư mục và liên kết biểu tượng giữ nguyên.

### Giải phóng trễ handle theo dõi

- Handle theo dõi thư mục và theo dõi mount được hủy khi trạng thái vòng lặp bị mượn, giao slot và descriptor cho hàng trễ thread-local, vòng `submit_wait` kế tiếp đóng; descriptor giữ mở đến khi `EV_DELETE` hoàn tất, tránh xóa làm mới theo dõi mới dùng cùng ký hiệu descriptor.
- Khi hàng giải phóng socket rỗng, bỏ qua hạ cấp tham chiếu yếu và so khớp chủ sở hữu, vòng nhàn rỗi không còn chịu chi phí phần này.

### Thao tác file và hồ đĩa

Cần bật tính năng `fs`.

- `MacFile` cung cấp `raw_fd`, `AsRawFd` và `Debug`. Mô tả được giữ bằng `Rc<OwnedFd>`, thao tác đang chạy giữ bản clone riêng, sau khi hủy future và bỏ handle thì người giữ cuối cùng đóng.
- `hio_fsblock::FsPool` được `MacDriver::fs_pool` khởi động theo yêu cầu. `submit` trả về `FsFuture`, `submit_batch` trả về `Vec<FsFuture<R>>` sắp theo thứ tự đầu vào, đầu ra đều là `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` và `worker_qos` dùng để quan sát.
- `FsOp` cung cấp `nop`, `callback`, cùng bộ dựng không an toàn `read_at`, `write_at` yêu cầu người gọi đảm bảo mô tả và bộ đệm vẫn sống. Khi future bị bỏ sớm thì ngắt theo cờ hủy của ô vòng lặp, tải bị bỏ neo cạnh ô, do luồng lõi giải phóng khi xả sự kiện hoàn tất.
- Giữa lõi và luồng làm việc là hai vòng lặp 256 ô một nhà sản xuất một người tiêu dùng, hai chỉ số mỗi cái chiếm một dòng cache 128 byte; trước khi luồng làm việc vào ngủ và trước khi lõi gõ chuông đều thực hiện hàng rào `SeqCst`, tránh trên ARM64 việc sắp xếp lại lưu và nạp làm mất đánh thức. Luồng làm việc bắt panic của thao tác và phát hành hoàn tất lỗi, tránh ô vòng lặp bị mất vĩnh viễn.
- `MacDriver` thực hiện `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin không có `O_DIRECT`, `Cap::direct_io` đúng, khi mở thì dùng `F_NOCACHE` tắt cache bộ đệm thống nhất của descriptor đó, từ chối hint này sẽ làm mở thất bại; `no_cache` chỉ cố tắt cache. Đọc/viết thường giao cho thread worker qua `pread` và `pwrite`, độ dài đơn không vượt `i32::MAX`; handle có `O_APPEND` chuyển dùng `write`, vì XNU sẽ bỏ ngữ nghĩa append trên `pwrite`.
- `file_sync` với `SyncMode::Data` và `SyncMode::Barrier` đi `F_BARRIERFSYNC`, `SyncMode::Full` đi `F_FULLFSYNC`; khi volume không hỗ trợ lệnh tương ứng thì lùi về `fsync`. `fs_sync_dir` mở thư mục bằng `O_DIRECTORY` rồi thực thi `F_FULLFSYNC`.
- `file_alloc` trước tiên làm tròn ra ngoài `[off, off + len)` theo `io_align`, rồi dùng `F_PREALLOCATE` và `F_PEOFPOSMODE` dự trữ đến cuối đích, trước yêu cầu liên tục, thất bại thì bỏ liên tục thử lại; làm tròn vượt `i64::MAX` thì giữ khoảng gốc giao cho kiểm tra phạm vi phán quyết, yêu cầu vốn vượt giới hạn trả về input không hợp lệ, không wrap-around.
- Descriptor mở qua `F_NOCACHE` không qua cache thống nhất, buffer đọc/viết và khoảng tệp nên nằm trên ranh giới `io_align`; phía buffer do `hio_buf::AlignedBuf` đảm bảo, `file_advise` thì dùng `F_RDAHEAD` bật/tắt pre-read tuần tự, `Advise::DontNeed` trả về trực tiếp.

### Build chéo không macOS

Trên target không phải macOS, không biên dịch module driver, mạng và tệp, module `platform` cũng không tồn tại, crate chỉ giữ module gốc rỗng. Workspace phía trên do đó có thể hoàn tất biên dịch và kiểm tra đa nền tảng trên Linux, Windows và môi trường khác.
