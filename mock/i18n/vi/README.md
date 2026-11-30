[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Hậu trường hỗn độn xác định của hio, cung cấp cho vòng lặp sự kiện đơn nhân khả năng tiêm lỗi tái lập được, hệ thống tệp và mạng thuần bộ nhớ, cùng đồng hồ đẩy tay. Nó đưa các thao tác dạng hoàn thành—gửi, hoàn thành, hủy và thu hồi—vào cùng một vòng lặp thử nghiệm, cho phép các đường dẫn như không sao chép, thuê buffer và thu hồi trang được xác minh lặp lại mà không cần kernel thực.

## Tính năng lõi

- Tiêm lỗi đơn nhân: tất cả thao tác được xếp hàng trên driver cùng một thread, tiêm theo seed: hoàn thành lộn xộn, truyền ngắn, cạn buffer quản lý và hoàn thành muộn.
- Bảng slot phân trang: `PagedSlab` dùng trang 4KB chứa 64 slot đang xử lý; trang trống hoàn toàn được giải phóng theo mức trung bình di chuyển mũ khi thu hồi định kỳ hoặc thủ công; thu hồi nâng `gen_floor`, hoàn thành muộn sẽ không chạm slot tái sử dụng.
- Không sao chép hai giai đoạn: `tcp_send_zc` trước tiên nhận hoàn thành mang `MORE`, buffer vẫn do kernel giữ; sau đó `NOTIF` mới đánh thức task và trả lại cùng khối đó; khi task bị hủy, token `ManuallyDrop` giữ quyền sở hữu trong slot, chỉ giải phóng khi thông báo đến.
- Hậu trường thuần bộ nhớ: `MockFs` lưu cây thư mục và nội dung tệp, `MockNet` nối các endpoint stream bằng vòng byte, datagram hỗ trợ gửi/nhận hàng loạt, offload phân đoạn và bit thông báo tắc nghẽn tường minh.
- Chèn tín hiệu ở trạng thái bộ nhớ: `SignalState` dùng danh sách tự do slot để duy trì theo dõi `MockSignal`, `inject_signal` và `inject_signal_err` cố định gửi và sự cố theo bitmap tín hiệu, không mất sự kiện giữa các lệnh `await` liên tiếp, không cần gọi hệ thống và lệnh nguyên tử.
- Đồng hồ thủ công: `MockClock` không đọc thời gian hệ điều hành, được vòng lặp thử nghiệm đẩy theo bước, driver cố định tiến một mili-giây mỗi bước.
- Seed tái lập: cùng một seed `ChaosCfg` tạo cùng một chuỗi lỗi, bộ đếm và thay đổi trang slot có thể so khớp từng lần.

## Bố cục tệp

| Tệp                      | Nội dung                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Xuất module, toàn bộ API công khai đều import từ gốc package.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` và luồng ngẫu nhiên.          |
| `src/clock.rs`           | `MockClock` và hằng nano-giây cho mỗi mili-giây.                                        |
| `src/wake.rs`            | `MockWake`, đăng ký đánh thức thread-local và số driver.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` và danh sách tự do slot tín hiệu.                                |
| `src/topo.rs`            | `MockTopo` và bố cục 12 bộ xử lý cố định.                                               |
| `src/fs.rs`              | `MockFs` cây thư mục thuần bộ nhớ và handle `MockFile`.                                 |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` và `MockUnboundSock`.            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, hàng đợi thao tác và các task bất đồng bộ.                |
| `examples/mock_chaos.rs` | Demo đầy đủ: topology, không sao chép, hủy, tệp, thuê buffer, thu hồi trang và đồng hồ. |

## Sử dụng và API

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Demo chạy được đầy đủ xem tại [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## API

### Driver và Platform

`MockPlatform` implement `Platform`: `probe_topo` trả về `MockTopo`, `new_driver` trả về driver và handle đánh thức; các kiểu liên kết `Topo`, `Wake` và `Driver` lần lượt là `MockTopo`, `MockWake` và `MockDriver`.

`MockDriver` giữ trạng thái toàn bộ vòng lặp thử nghiệm, chỉ dùng được trên thread tạo ra nó.

- `new` / `with_chaos`: tạo driver êm ru theo `DriverCfg`, hoặc kèm cấu hình hỗn độn tường minh; cả hai đều trả về `Rc<Self>` và `MockWake`.
- `tick`: chuyển hàng đợi tạm vào danh sách đang xử lý và đẩy một bước, trả về số thao tác hoàn thành trong bước này.
- `advance_clock` / `now_ns`: đẩy hoặc đọc thời gian mô phỏng thủ công.
- `chaos_stat`: lấy snapshot bộ đếm.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: số slot đang xử lý, số trang 4KB, mốc hệ số thế hệ và tổng số trang đã thu hồi.
- `tcp_pair` / `uds_pair`: tạo một cặp endpoint stream đã kết nối.
- `set_direct_supported`: chọn có chấp nhận mở không buffer hay không.
- `take_wake_cnt` / `take_wake_record`: đọc và đặt về không bản ghi đánh thức cục bộ; phương thức sau đồng thời trả về lõi nguồn gần nhất được đăng ký trên thread sở hữu qua `wake_from_core`.
- Implement `Clock`: `now_ns` chuyển tiếp tới đồng hồ mô phỏng.
- Implement `IoDriver`: `flush_submit` di chuyển hàng đợi tạm, `submit_wait` đẩy một bước, `reclaim_idle` thu hồi trang nhàn ngay lập tức, `local_wake` trả về handle đánh thức trỏ tới vòng lặp hiện tại.
- Cùng lúc implement `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` và `FsDriver`, đưa yêu cầu tệp và socket vào cùng một danh sách đang xử lý.

### Cấu hình hỗn độn và bộ đếm

`ChaosCfg` mô tả tỷ lệ lỗi, các trường phần trăm được cắt ở 100 khi đặt qua phương thức `with_*`.

- `seed`: hạt giống cho luồng ngẫu nhiên tái lập được.
- `reorder_pct`: phần trăm hoàn thành lộn xộn.
- `short_io_pct`: phần trăm truyền bị cắt ngắn.
- `short_max_len`: số byte tối đa của truyền ngắn.
- `enobufs_pct`: phần trăm phân bổ buffer quản lý thất bại.
- `zc_notif_delay_max`: số beat trễ tối đa trước thông báo không sao chép.
- `stale_cqe_pct`: phần trăm để lại hoàn thành muộn.
- `reclaim_every_tick`: thu hồi trang nhàn mỗi bao nhiêu beat, không có nghĩa là tắt.
- `new`: cấu hình êm ru, không tiêm lỗi; `Default` tương đương `new(0)`.
- `stress`: cấu hình cường độ cao, lộn xộn 40%, truyền ngắn 35%, giới hạn truyền ngắn 64 byte, cạn 15%, trễ thông báo 3 beat, muộn 30%, thu hồi mỗi 16 beat.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ghi đè từng trường tương ứng.

`ChaosStat` giữ bộ đếm: `submit_cnt` số gửi, `complete_cnt` số hoàn thành, `reorder_cnt` số lộn xộn, `short_io_cnt` số truyền ngắn, `enobufs_cnt` số cạn (cả cạn pool lẫn tiêm cạn đều tính), `zc_more_cnt` số hoàn thành đầu tiên mang `MORE`, `zc_notif_cnt` số hoàn thành thông báo, `cancel_cnt` số task đang xử lý bị hủy, `orphan_drop_cnt` số slot mồ côi được giải phóng (cả slot mồ côi giải phóng khi hoàn thành lẫn endpoint chưa nhận nuôi giải phóng khi hủy đều tính), `stale_cqe_injected_cnt` số hoàn thành muộn đã tiêm, `stale_cqe_ignored_cnt` số hoàn thành muộn bị bỏ, `reclaim_page_cnt` số trang đã thu hồi.

`MOCK_ENOBUFS_MSG` là thông báo lỗi đi kèm khi tiêm cạn; `is_enobufs` kiểm tra lỗi có phải do tiêm này hay không, điều kiện là `OutOfMemory` và thông báo chứa `ENOBUFS`.

### Topology

`MockTopo` mô phỏng 2 node truy cập bộ nhớ không nhất quán, mỗi node có 2 lõi hiệu năng và 2 lõi hiệu quả năng lượng, mỗi lõi hiệu năng kèm 2 anh em siêu luồng, tổng cộng 12 bộ xử lý logic.

- `new` / `with_cpu_li` / `Default`: xây bố cục mặc định, hoặc theo danh sách bộ xử lý do người gọi cung cấp.
- `reset_pin`: xóa bản ghi ghim lõi của thread hiện tại.
- `Topology`: `probe` trả về bố cục cố định, `allowed_cpu_li` cho danh sách bộ xử lý, `pin_current` ghi lại bộ xử lý hiện tại, `pin_verify` đối chiếu bản ghi.

### Đánh thức

`MockWake` là handle đánh thức liên thread, implement `RemoteWake`.

- `wake` / `wake_from_core`: trên thread sở hữu thì cộng dồn bộ đếm, `wake_from_core` còn ghi nhận lõi nguồn; trên thread khác cả hai chỉ gọi `Thread::unpark`, không sửa bảng đăng ký.
- Yêu cầu đánh thức đến sau khi driver bị hủy sẽ không tạo lại mục đăng ký, bảng đăng ký thread-local không bị giữ lại.
- `MockDriver::take_wake_record` đọc và đặt về không bộ đếm cùng lõi nguồn gần nhất; `take_wake_cnt` chỉ trả về bộ đếm, cũng sẽ đặt về không bản ghi này.

### Đồng hồ

`MockClock` là đồng hồ đơn điệu không đọc thời gian hệ điều hành.

- `new`: dừng tại thời điểm không.
- `now_ns` / `tick_cnt`: số nano-giây hiện tại và số bước đã thực hiện.
- `advance` / `advance_ns`: đẩy theo khoảng thời gian hoặc số nano-giây, cộng bão hòa.
- `step_tick`: đẩy số nano-giây cho trước và cộng một vào số bước.
- `Clock::now_ns`: cùng tên phương thức inherent, chuyển tiếp tới cùng một giá trị đọc.

### Hệ thống tệp

`MockFs` là implement thuần bộ nhớ phía sau `FsDriver`: thư mục gốc là `/`, đường dẫn tách theo `/` và `\` và giải quyết `.` với `..`, mỗi tệp mở ứng với một handle, danh sách thư mục sắp theo tên. `MockFile` là handle có số, implement `Debug`.

- Khi mở kiểm tra `direct`, `create`, `create_new` và `truncate`; đường dẫn cha phải là thư mục, tạo trùng trả về `AlreadyExists`.
- Đọc/ghi kiểm tra quyền theo chế độ khi mở; ghi thêm đặt ở cuối tệp; ghi sẽ mở rộng tệp bằng không; `file_alloc` chỉ dành trước dung lượng; `file_set_len` điều chỉnh chiều dài.
- Thao tác thư mục bao gồm tạo, tạo đệ quy, xóa tệp, xóa thư mục rỗng, đổi tên, đồng bộ thư mục và liệt kê; thư mục gốc không thể xóa hay đổi tên, đổi tên không được di chuyển thư mục vào chính cây con của nó.
- Đường dẫn không phải UTF-8 hợp lệ, khoảng vượt không gian địa chỉ, thư mục không rỗng v.v. được ánh xạ sang `io::ErrorKind` tương ứng.

Kiểu liên kết `File` của `FsDriver` là `MockFile`, các phương thức gồm `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` của `SendFileDriver` đọc khoảng chỉ định từ tệp mô phỏng và ghi vào endpoint stream, trả về số byte thực tế.

### Pool buffer và socket

`MockBufPool` do `NetDriver::buf_pool_new` tạo ra, giữ một số lượng cố định các khối khởi tạo bằng không.

- `total_cap` / `buf_len` / `free_cnt`: tổng số khối, số byte mỗi khối và số khối trống hiện tại.
- Lấy khối thất bại báo `ENOBUFS`, tiêm cạn cũng đi tới cùng lỗi đó.
- `MockManagedBuf` là khối đã cho thuê: `as_slice` cho phần đầu đã khởi tạo, `cap` cho dung lượng toàn khối, implement `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` và `SetLen`; khi hủy trả khối về pool.

`MockSock` là handle socket đã đăng ký trên driver. `MockUnboundSock` là handle driver mở nhưng chưa giao cho vòng lặp sự kiện; `sock_adopt` đối chiếu driver và thread sở hữu, handle lạ báo `Unsupported`; handle đã accept nhưng chưa nhận nuôi được đăng ký khi thread sở hữu bị hủy, bước tiếp theo driver giải phóng endpoint.

Các phương thức của `NetDriver` gồm `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` và `sock_close`, hai phương thức tiếp quản từ socket chuẩn thư viện trả về `Unsupported`.

`TcpDriver` bao phủ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`; `tcp_connect_with` kết nối trước rồi gửi buffer.

`UdpDriver` bao phủ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` và `udp_send_gso`, cùng `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` và `try_send_gso` không block. Tải phân đoạn mặc định 1472 byte, cổng tạm datagram phân phát từ 50000.

`UdsDriver` bao phủ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`; bảng listen đường bảo đảm cùng đường chỉ bind một lần, địa chỉ cục bộ dùng địa chỉ chưa chỉ định.

### Mô phỏng hỗn loạn mở rộng

- `ExtChaosCfg` và `ExtChaosStat`: lần lượt chèn tràn theo dõi thư mục (`watch_overflow_pct`), xáo trộn thứ tự (`watch_reorder_pct`), xung đột khóa byte (`lock_conflict_pct`), giới hạn định mức handle UDS (`handle_quota_cap`) và cắt ngắn tin nhắn điều khiển (`cmsg_trunc_pct`).
- Hợp đồng che phủ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, liên kết cứng, liên kết mềm, khóa phạm vi, dấu thời gian và đọc/ghi vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` và `TtyDriver`, tất cả duy trì đơn nhân không gọi hệ thống và thích ứng kiểm tra nghiêm ngặt Miri.
