# hio_exec

Lõi điều độ đơn nhân của hio. Một luồng hệ điều hành chiếm độc quyền một lõi thực thi; tác vụ, hàng đợi sẵn sàng, bánh xe thời gian và pool chặn đều thuộc về luồng đó, đường nóng điều độ không dùng khóa và cũng không phát lệnh nguyên tử.

Nó cung cấp cho tầng trên ba khả năng: tạo và đánh thức tác vụ, đánh thức tác vụ theo thời hạn, và chuyển lời gọi chặn cho luồng ngoài lõi. Sự kiện hoàn thành được trình điều khiển của phía gọi đưa vào, nên cùng một nhân có thể chạy trên trình điều khiển nền tảng thực lẫn backend kiểm thử xác định thuần bộ nhớ.

## Đánh giá hiệu năng

${ ./bench.md }

## Các đặc điểm cốt lõi

- Đếm tham chiếu thiên lệch: tiêu đề tác vụ 56 byte dùng bộ đếm thông thường trên luồng sở hữu; chỉ bộ đánh thức được nhân bản liên lõi mới dùng bộ đếm từ xa, còn đánh thức, nhân bản và giải phóng cục bộ đều là thao tác đọc/ghi thông thường.
- Lỗ tác vụ phân trang: năm cỡ từ 128 đến 2048 byte, căn chỉnh 16 byte, cắt từ trang 16 KiB; mỗi lõi cache khối trống, đường nóng sinh và hoàn thành không phát lệnh nguyên tử, địa chỉ không đổi trong thời gian tồn tại của tác vụ; khi toàn bộ khối trong trang được trả về, trang trả trực tiếp cho bộ cấp phát toàn cục; cỡ kích thước không dùng trong một nhịp 1 Hz liên tiếp cũng trút khối cache về trang, các lõi nhàn rỗi do đó không nắm giữ bộ nhớ lâu dài. Future yêu cầu căn chỉnh vượt 16 byte lùi về cấp phát đống độc lập.
- Đánh thức gốc không nguyên tử: trình đánh thức của root future trong `block_on` đặt bộ đếm tham chiếu và bit đánh thức trong các ô thường của luồng sở hữu, đánh thức cục bộ, nhân bản và giải phóng đều không phát lệnh nguyên tử; chỉ trình đánh thức được nhân bản sang luồng khác mới nâng cấp thành tham chiếu mạnh và thông báo vòng lặp qua trường nguyên tử. Đánh thức xuyên lõi phát qua một chốt hook không khóa, không còn khóa cho mỗi lần đánh thức; khi gửi tín hiệu đóng, trước tiên chờ tín hiệu xuyên lõi đang chạy thoát, sau đó chuyển các tham chiếu cục bộ còn lại thành bộ đếm tham chiếu mạnh, trình đánh thức đến muộn được luồng cuối cùng giải phóng nó thu hồi.
- Vòng lặp vào đơn: mỗi vòng executor chỉ thực hiện một lần vào ngữ cảnh, vé đánh thức, tiến thời gian và điều khiển tác vụ cùng tái sử dụng trạng thái vào đó; vòng không bộ định thời lấy mẫu đồng hồ thụ động mỗi 64 nhịp để thu hồi, vòng lặp nhàn rỗi hoặc thuần cục bộ không còn gọi đồng hồ mỗi vòng.
- Quay tua thích ứng điều khiển bởi đánh thức từ xa: chỉ khi vé thực sự chảy ngược xuyên lõi, hoặc root future quan sát được đánh thức từ xa, ngân sách đỗ mới được đặt lại thành `SHORT_SPIN_CNT`; mỗi lần quay tua không có việc đến sẽ chia đôi. Vòng lặp I/O thuần đơn nhân do đó không quay tua trước khi chờ trong kernel, và vẫn kịp nắm lần đánh thức ngay sau đợt bùng phát từ trình sản xuất từ xa.
- Tác vụ không giữ tham chiếu: tác vụ sinh ra qua ngữ cảnh lõi chỉ ghi nhận số ngữ cảnh, con trỏ hộp thư đến và thế hệ, giảm một lần đếm tham chiếu cho cả tạo và giải phóng; vé xuyên lõi trực tiếp rơi vào hộp thư đó, không còn quét danh mục toàn cục. Hộp thư tái sử dụng theo thế hệ, vé hết hạn trả về phía gửi, do đó trình đánh thức đến muộn sẽ không ghi vào ngữ cảnh mới.
- Hàng đợi sẵn sàng không cấp phát: vòng cố định 2 KB luôn nằm trong bộ nhớ đệm L1, thêm một khe cho lần đánh thức gần nhất và một danh sách liên kết tràn xâm nhập tái sử dụng các trường của tiêu đề tác vụ; khi đợt cao điểm lắng xuống, hàng đợi trở lại mức chiếm dụng bộ nhớ cố định.
- Định thời hằng số: bánh xe thời gian bốn cấp 64 ô bit map chiếm tổng cộng 4 KB, thời hạn tiếp theo được tính một lần bằng quay bit map và đếm số zero cuối, bỏ qua tất cả ô trống. `with_tick_ns` có thể đổi nhịp thành 250 µs hoặc 500 µs, bố cục bốn cấp 64 ô và dung lượng 4 KB không đổi, thời gian biểu diễn được của toàn bánh xe rút ngắn theo nhịp; thời hạn dưới nhịp đi đường nhanh nanogiang chính xác, chưa đến hạn giữ danh sách không đổi, vượt cấp liên động sẽ phân phối lại hàng loạt toàn danh sách đến hạn, cùng một ô giữ FIFO. Hủy hàng loạt chỉ tính lại một lần sau khi di chuyển giá trị nhỏ nhất hiện tại, tránh quét lại từng cái.
- Điều độ nhóm có trọng số: nhóm điều độ phụ chọn theo thời gian chạy ảo tỷ lệ thu nhỏ nhất, chuyển đổi phần dùng giá trị nghịch đảo số cố định đã tính trước, một nhân-thêm một dịch phải để tính phí, không còn chia nguyên; tính phí lấy mẫu đồng hồ đơn điệu mỗi 8 tác vụ, ghi vào từng tác vụ theo giá trị trung bình lô, vừa giữ phản hồi phần vừa giảm gọi đồng hồ; lõi chưa bao giờ dùng nhóm phụ bỏ qua hoàn toàn đặt lại nhàn rỗi.
- Thu hồi bộ nhớ nhàn rỗi: hook thu hồi 1 Hz tiến cùng vòng lặp, bảng ô, pool đệm hoặc trình điều khiển có thể dùng để trả về bộ nhớ vật lý nhàn rỗi, không cần tác vụ định thời chuyên dụng; hook lưu trong bảng ô đặc với thế hệ, đăng ký lại và kiểm tra sống đều hằng số thời gian, ảnh chụp nhịp tái sử dụng cùng bộ đệm, hoạt động ổn định không còn cấp phát; cỡ kích thước nhàn rỗi của bảng tác vụ cũng treo trên nhịp này, và chỉ khi thực sự có khối trong cache mới đưa thời điểm thu hồi tiếp theo vào giới hạn đỗ.
- Pool chặn khởi động thụ động: tác vụ chặn đầu tiên mới tạo luồng làm việc, sau thời gian nhàn rỗi ngưỡng luồng tự thoát, lõi không dùng khả năng chặn không để lại luồng; kết quả trả về qua kênh đơn giá trị không khóa, phía chờ poll không dùng khóa, hủy và đóng pool đều chuyển thành lỗi rõ ràng.
- Đóng theo trình tự: bộ thực thi trước hết đóng nguồn đánh thức gốc, sau đó hủy tác vụ đang hoạt động, xóa bánh xe thời gian, đợi các luồng làm việc kết thúc, cuối cùng mới giải phóng trình điều khiển; các lượt đánh thức đến muộn sẽ chỉ chạm vào tín hiệu đã đóng.
- Hai đường `no_std` + `alloc`: tính năng `std` mặc định cung cấp đồng hồ hệ thống, pool luồng chặn và chuyển đổi lỗi thư viện chuẩn; tắt tính năng mặc định, lõi điều độ, bánh xe thời gian và hộp thư vé biên dịch đầy đủ, trạng thái cục bộ do một giao diện ô thống nhất mang, nền tảng bare-metal dùng `register_bare_tls_hook` đăng ký callback "số lõi hiện tại + con trỏ ô mỗi lõi", chưa đăng ký thì rơi về ô tĩnh nội xây của lõi 0.

## Bố cục tệp

| Tệp                     | Nội dung                                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Tổng quan ở cấp gói và xuất các giao diện công khai.                                    |
| `src/task/`             | Đầu task, đếm tham chiếu thiên lệch, máy trạng thái và handle task thô.       |
| `src/slab.rs`           | Cache lỗ tác vụ cỡ mỗi lõi, cắt trang 16 KiB và thu hồi cấp trang.  |
| `src/tls.rs`            | Ô thống nhất trạng thái lõi cục bộ, thread-local máy chủ và callback ô bare-metal.   |
| `src/cold_mutex.rs`     | Khóa cạnh lạnh: `Mutex` máy chủ hoặc khóa spin một byte bare-metal.      |
| `src/portable.rs`       | Hội tụ panic, kết thúc tràn đếm tham chiếu và lùi yield.             |
| `src/waker.rs`          | Bảng đánh thức hai đường, bộ đánh thức mượn và hộp thư đến phiếu liên lõi.              |
| `src/queue/`            | Vòng sẵn sàng, danh sách liên kết tràn, ngân sách hợp tác và ngữ cảnh nhân.             |
| `src/timer/`            | Vòng thời gian, nguyên thủy ngủ và thời gian chờ, định thời chu kỳ và móc thu hồi.       |
| `src/blocking.rs`       | Pool luồng chặn tạo khi cần, thoát khi nhàn rỗi (chỉ `std`).       |
| `src/exec/`             | Vòng lặp bộ thực thi, đồng hồ hệ thống và trình tự đóng.                   |
| `src/join.rs`           | Handle join tác vụ và phần mở rộng kết quả.                                             |
| `src/comb.rs`           | `join`, `try_join`, `select` và `Either` không cấp phát. |
| `src/error.rs`          | Nguyên nhân thất bại của tác vụ.                                                        |
| `examples/exec_loop.rs` | Bản trình diễn đầy đủ: tạo tác vụ, nhường lượt, định thời, chặn và dọn dẹp khi đóng.    |

## Sử dụng và giao diện

```rust
//! Điều khiển một `Executor` trên backend mock xác định: sinh tác vụ,
//! yield hợp tác, chờ sleep, interval và timeout, unmount một
//! closure chặn, mount hook thu hồi 1 Hz, và minh họa khi hủy
//! executor, tác vụ nền bị hủy.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Đếm số nhịp thu hồi nhận được.
struct TickHook {
  /// Số nhịp nhận được.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Đặt cờ khi future giữ nó bị vứt.
struct DropProbe {
  /// Cờ chia sẻ với luồng chính.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Giá trị demo đã thu thập.
struct Summary {
  /// Đầu ra của tác vụ sinh ra, đọc qua `JoinResultExt`.
  joined: u32,
  /// Đầu ra của tác vụ sinh qua lối vào tự do.
  nested: u32,
  /// Đầu ra của closure chặn đã unmount.
  offloaded: u32,
  /// Số nhịp thu hồi nhận được trong khi root future ngủ.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Tác vụ sinh ra yield ba lần trước khi tạo ra giá trị.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Lối vào tự do trỏ tới ngữ cảnh mà luồng này đang vào.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Closure chặn chạy ngoài lõi và trả kết quả qua vòng lặp.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Mỗi chu kỳ một nhịp, do cùng một bánh xe thời gian 4 KB cung cấp.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // sleep bên trong vượt thời hạn, do đó race hết thời trước.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tác vụ bị hủy báo cáo hủy thay vì giá trị trả về.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Đồng hồ mô phỏng vượt một khoảng thời gian, hook 1 Hz kích hoạt.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tác vụ nền đỗ ở đây; vứt executor sẽ hủy nó.
    // Probe bị future bắt, do đó tác vụ không được poll vẫn sẽ vứt nó.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Xem bản trình diễn đầy đủ tại `examples/exec_loop.rs`, chạy trên backend kiểm thử xác định.

## Giao diện

### Bộ thực thi

`Executor<D, C = SystemClock>` là alias của `ExecutorWithClock<D, C>` trong `std`, gắn một ngữ cảnh lõi với một driver; bare-metal không có đồng hồ hệ thống, do đó `Executor<D, C>` phải chỉ định rõ kiểu đồng hồ. Một struct generic duy nhất mang cả hai cấu hình, vòng lặp và trình tự đóng chỉ viết một lần.

- `new`, `with_driver_clock`, `with_clock`: lần lượt dùng đồng hồ hệ thống, đồng hồ của driver hoặc đồng hồ bất kỳ để cấu tạo; `new` chỉ dùng được trong `std`.
- `driver`, `ctx`, `local_wake`, `enter`: lấy lại trình điều khiển, ngữ cảnh lõi, handle đánh thức vòng lặp, hoặc vào ngữ cảnh.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: sinh tác vụ, gửi closure chặn, đặt cấu hình pool trước khi tạo; hai cái sau chỉ tồn tại trong `std`.
- `set_poll_budget`, `poll_budget`: cài hoặc đọc ngân sách poll; `PollBudget` chia ngân sách tác vụ hợp tác và ngân sách busy-poll người dùng, `from_mode` map `PollMode::BusyPoll` thành cửa sổ spin không quá 50 µs, các chiến lược chờ khác giữ ngân sách ngắt.
- `register_reclaim`, `unregister_reclaim`: thêm hoặc xóa hook thu hồi 1 Hz.
- `block_on`: điều khiển root future. Mỗi vòng trước tiên xóa vé xuyên lõi, tiến bánh xe thời gian và nhịp thu hồi, thực hiện một vòng ngân sách hợp tác; đường nhanh đơn nhân vào vòng tiếp theo trực tiếp khi hàng cục bộ, vé xử lý hoặc đánh thức root còn việc, chỉ khi cả ba đều trống mới chờ. Không bộ định thời và driver `has_dirty_reclaim()` giả thì truyền `None` chặn vô hạn, khác thì chờ hữu hạn theo thời hạn gần nhất. Kiểm tra hàng trống cục bộ chỉ đọc bộ đếm chiều dài, không quét vòng sẵn sàng. Bánh xe thời gian không thời hạn, không hook thu hồi và driver không bẩn thì bỏ qua đọc đồng hồ, giá trị dừng ở vị trí tiến lần trước; thời hạn tương đối và nhịp chu kỳ mount sau đó trước tiên dùng đồng hồ làm mới giá trị, sau đó phân tích thành thời gian tuyệt đối. Reenter trong future do chính nó điều khiển sẽ báo lỗi trực tiếp.
- Hiện thực `Clock` và `LocalSpawn`; hàm hủy đóng tín hiệu, hủy tác vụ, đợi các luồng làm việc kết thúc và giải phóng trình điều khiển theo trình tự cố định.

`SystemClock` dùng `Instant` làm gốc, giá trị đọc là nanogiang đơn điệu, loại trừ thời gian ngủ hệ thống, chỉ cung cấp trong `std`. Bare-metal do người gọi truyền `Clock` riêng qua `with_clock`.

### Ngữ cảnh lõi và tác vụ

`CoreContext` giữ hàng đợi sẵn sàng, bảng tác vụ đang hoạt động, bánh xe thời gian, hộp thư đến phiếu liên lõi và nhóm luồng chặn.

- `new`, `with_now_ns`: tạo từ 0 hoặc giá trị đọc cho trước.
- `enter`: vào ngữ cảnh cho đến khi guard bị hủy; `spawn` tạo tác vụ.
- `drive_budget`, `drive_until_idle`, `drain_remote`: thực hiện một vòng ngân sách hợp tác, chạy đến khi nhàn rỗi, hoặc chỉ xử lý phiếu từ xa.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: tiến và truy vấn timeline; `next_deadline_ns` đọc cache làm mới mỗi lần mount, gỡ và tiến, bản thân truy vấn không mượn bánh xe thời gian.
- `next_slab_reclaim_ns`: nhịp 1 Hz tiếp theo cho thu hồi lỗ tác vụ nhàn rỗi, chỉ trả về khi có khối trong cache.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` chỉ tồn tại trong `std`.

`ReadyQueue` là hàng đợi sẵn sàng không cấp phát, truy cập qua `CoreContext::ready`, bên trong dùng `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` và truy vấn chiều dài; `drive_budget` trả về `DriveStat { polled, has_more }`. Hình dạng cố định do hằng số `L1_RING_CAP`, `LIFO_STREAK_MAX` và `COOP_BUDGET` mô tả.

`spawn_local` và `try_spawn_local` sinh tác vụ vào ngữ cảnh đang vào, `yield_now` yield một lần và giao sắp xếp lại cho đầu FIFO. `RawTask` cung cấp điều độ, hủy, đánh thức và kết nối cấp tác vụ; `TaskSched` là hợp đồng scheduler mà tác vụ mang, `TaskHdr` là đầu tác vụ 56 byte cố định, `current_owner_id` trả về số chủ sở hữu của luồng hiện tại.

Tác vụ join chờ `JoinHandle<T>` được hoàn thành thông báo xếp vào đầu FIFO thay vì slot đánh thức gần nhất: tác vụ cùng cấp vừa hoàn thành thường kết thúc trong cùng một vòng, chạy join trước chỉ khiến nó chặn lại. `JoinHandle<T>` implement `Future<Output = ExecResult<T>>`, trong `std` alias này là `io::Result<T>`, bare-metal là `hio_trait::IoResult<T>` không phụ thuộc cấp phát; cung cấp `is_finished`, `cancel`, `detach` và `abort`. `JoinResultExt` cung cấp trên kết quả `exec_error`, `is_cancelled`, `is_panicked` và `unwrap_or_cancel`, cho phép xử lý khác biệt giữa hủy và panic.

### Định thời

`TimerWheel` là bánh xe thời gian bit map bốn cấp, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` bao phủ mount, gỡ, tiến và truy vấn; `SLOT_CNT`, `WHEEL_SPAN` và `NS_PER_TICK` mô tả slot cố định và nhịp mặc định, `tick_ns` và `span_ns` báo nhịp chạy và thời gian biểu diễn dài nhất. `WHEEL_SPAN` luôn tính bằng nhịp (2²⁴ beat), do đó `span_ns = WHEEL_SPAN × tick_ns`: mặc định 1 ms khoảng 4,7 giờ, 250 µs khoảng 70 phút, 125 µs khoảng 35 phút.

`sleep` và `sleep_until` trả về `Sleep` nhúng `TimerNode`, không cấp phát bộ nhớ; node được khởi tạo tại chỗ khi poll lần đầu, do đó `Timeout` mà future bên trong đã sẵn sàng, không bao giờ poll chỉ ghi mô tả thời hạn, không xây node, `node` trả về `None` trước poll lần đầu. `timeout` và `timeout_at` trả về `Timeout<F>`, hết thời báo cáo `Elapsed`; `interval` trả về `Interval`, `tick` tiến theo chu kỳ và bỏ qua nhịp ứ đọng. `Deadline` nhận `Instant` (chỉ `std`) hoặc giá đọc nanogiang.

`register_reclaim`, `try_register_reclaim` và `unregister_reclaim` quản lý hook thu hồi 1 Hz vào ngữ cảnh, chu kỳ là `RECLAIM_INTERVAL_NS`, đăng ký trả về `ReclaimId` kèm thế hệ; `TimerStat { fired, reclaimed }` báo cáo số nút được kích hoạt và số hook được thực thi trong một lần đẩy tiến.

`WeakReclaim<T>` hạ `Rc<T>` xuống tham chiếu yếu rồi đăng ký, nhịp thu hồi không kéo dài tuổi thọ chủ sở hữu: mỗi nhịp chỉ thử nâng cấp một lần, khi chủ sở hữu đã giải phóng thì thành thao tác rỗng, `is_alive` và `has_reclaim` đều trả về `false`, vòng lặp nhàn rỗi dựa vào đó dừng vô hạn. `new` bọc chủ sở hữu, `is_alive` kiểm tra trực tiếp sự tồn tại.

### Nhóm luồng chặn

Pool chặn nằm toàn bộ dưới tính năng `std`. `BlockingPool` chỉ tạo luồng làm việc đầu tiên khi `spawn` đầu tiên, luồng nhàn rỗi vượt `idle_timeout` tự thoát.

- `new(cfg)`, `with_wake(cfg, wake)`: tạo pool theo cấu hình, cái sau kèm nguồn đánh thức vòng lặp.
- `spawn`: gửi closure và trả về `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: xem các giá trị đếm hoặc đóng nhóm.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ngưỡng mặc định `DEFAULT_MAX_THREAD`, nhàn rỗi mặc định `DEFAULT_IDLE_TIMEOUT`; `worker_init` là hook chạy một lần trước tác vụ đầu tiên của mỗi luồng làm việc, mặc định không làm gì, nền tảng có thể dùng để đặt binding nhân hiệu năng hoặc QoS nền.
- `BlockingHandle` hiện thực `Future<Output = io::Result<R>>`, cung cấp `is_finished`, `cancel` và `abort`; khi handle bị thả, tác vụ sẽ bị hủy.
- `spawn_blocking` và `try_spawn_blocking`: gửi closure tới ngữ cảnh hiện đang được kích hoạt.

### Đánh thức liên lõi và lỗi

`WakeDrainQueue` là hộp thư vé phía thread chủ sở hữu, `set_remote_wake` cài đặt nguồn đánh thức vòng lặp; `WakeReturn` là cái xử lý phía người sản xuất giao cho thread viễn.

Hộp thư đến của mỗi ngữ cảnh lõi được ghi vào bảng đăng ký phân mảnh theo luồng sở hữu và số hiệu ngữ cảnh; chỉ khi tác vụ chuyển phiếu quay về mới lấy handle phía sản xuất theo số hiệu. Hộp thư đến chỉ được hủy đăng ký khi đóng; phiếu đến muộn do bên gửi giải phóng ngay tại chỗ.

`ExecError` phân biệt hủy tác vụ, panic tác vụ, thiếu executor và executor đã đóng; trong `std` chuyển thành `std::io::Error`, bare-metal chuyển thành `hio_trait::IoError`, và mã hóa lý do cụ thể trong trường mã hệ thống gốc, `JoinResultExt` do đó vẫn phân biệt được hủy và panic. `TaskWakeRef` giữ handle 8 byte không nguyên tử, `TaskHdr` giữ 56 byte, cả hai được ghim bằng `assert_size!` biên dịch.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
