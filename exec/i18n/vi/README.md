[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Nhân lập lịch đơn lõi của hio. Một luồng hệ điều hành độc chiếm một lõi thực thi; tác vụ, hàng đợi sẵn sàng, bánh xe thời gian và nhóm luồng chặn đều thuộc sở hữu của luồng đó. Đường nóng lập lịch không dùng khóa cũng không phát lệnh nguyên tử.

Nó cung cấp cho tầng trên ba khả năng: tạo và đánh thức tác vụ, đánh thức tác vụ theo thời hạn, và chuyển lời gọi chặn cho luồng ngoài lõi. Sự kiện hoàn thành được trình điều khiển của phía gọi đưa vào, nên cùng một nhân có thể chạy trên trình điều khiển nền tảng thực lẫn backend kiểm thử xác định thuần bộ nhớ.

## Các đặc điểm cốt lõi

- Đếm tham chiếu thiên lệch: tiêu đề tác vụ 56 byte dùng bộ đếm thông thường trên luồng sở hữu; chỉ bộ đánh thức được nhân bản liên lõi mới dùng bộ đếm từ xa, còn đánh thức, nhân bản và giải phóng cục bộ đều là thao tác đọc/ghi thông thường.
- Tác vụ không nắm giữ tham chiếu: tác vụ được tạo qua ngữ cảnh lõi chỉ ghi luồng sở hữu và số hiệu ngữ cảnh, nhờ đó việc tạo và giải phóng đều bớt một phép đếm tham chiếu; hộp thư đến chỉ được tra theo số hiệu khi phiếu quay về.
- Hàng đợi sẵn sàng không cấp phát: vòng cố định 2 KB luôn nằm trong bộ nhớ đệm L1, thêm một khe cho lần đánh thức gần nhất và một danh sách liên kết tràn xâm nhập tái sử dụng các trường của tiêu đề tác vụ; khi đợt cao điểm lắng xuống, hàng đợi trở lại mức chiếm dụng bộ nhớ cố định.
- Định thời với độ phức tạp thời gian hằng: bánh xe thời gian bitmap bốn tầng với 64 khe mỗi tầng chiếm tổng cộng 4 KB; thời điểm hết hạn kế tiếp được xác định trong một lần bằng xoay bitmap và đếm bit 0 ở cuối, bỏ qua toàn bộ khe trống.
- Thu hồi bộ nhớ nhàn rỗi: hook thu hồi 1 Hz được tiến cùng vòng lặp; bảng khe, nhóm bộ đệm hoặc trình điều khiển có thể nhờ đó trả lại bộ nhớ vật lý nhàn rỗi mà không cần tác vụ định thời chuyên dụng.
- Nhóm luồng chặn khởi tạo lười: chỉ tạo luồng làm việc khi có tác vụ chặn đầu tiên; luồng tự thoát sau khi nhàn rỗi quá thời hạn, lõi không dùng khả năng chặn sẽ không còn sót luồng.
- Đóng theo trình tự: bộ thực thi trước hết đóng nguồn đánh thức gốc, sau đó hủy tác vụ đang hoạt động, xóa bánh xe thời gian, đợi các luồng làm việc kết thúc, cuối cùng mới giải phóng trình điều khiển; các lượt đánh thức đến muộn sẽ chỉ chạm vào tín hiệu đã đóng.

## Bố cục tệp

| Tệp                     | Nội dung                                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Tổng quan ở cấp gói và xuất các giao diện công khai.                                    |
| `src/task.rs`           | Tiêu đề tác vụ, đếm tham chiếu thiên lệch, máy trạng thái và handle tác vụ thô.         |
| `src/waker.rs`          | Bảng đánh thức hai đường, bộ đánh thức mượn và hộp thư đến phiếu liên lõi.              |
| `src/queue.rs`          | Vòng sẵn sàng, danh sách liên kết tràn, ngân sách hợp tác và ngữ cảnh lõi.              |
| `src/timer.rs`          | Bánh xe thời gian, các nguyên thủy ngủ và hết hạn, định thời tuần hoàn và hook thu hồi. |
| `src/blocking.rs`       | Nhóm luồng chặn tạo theo nhu cầu và thoát khi nhàn rỗi.                                 |
| `src/exec.rs`           | Vòng lặp bộ thực thi, đồng hồ hệ thống và trình tự đóng.                                |
| `src/join.rs`           | Handle join tác vụ và phần mở rộng kết quả.                                             |
| `src/error.rs`          | Nguyên nhân thất bại của tác vụ.                                                        |
| `examples/exec_loop.rs` | Bản trình diễn đầy đủ: tạo tác vụ, nhường lượt, định thời, chặn và dọn dẹp khi đóng.    |

## Sử dụng và giao diện

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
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
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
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

`Executor<D, C = SystemClock>` liên kết một ngữ cảnh lõi với một trình điều khiển.

- `new`, `with_driver_clock`, `with_clock`: lần lượt khởi tạo bằng đồng hồ hệ thống, đồng hồ của chính trình điều khiển hoặc đồng hồ bất kỳ.
- `driver`, `ctx`, `local_wake`, `enter`: lấy lại trình điều khiển, ngữ cảnh lõi, handle đánh thức vòng lặp, hoặc vào ngữ cảnh.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: tạo tác vụ, gửi closure chặn, thiết lập cấu hình nhóm trước khi nhóm được tạo.
- `register_reclaim`, `unregister_reclaim`: thêm hoặc xóa hook thu hồi 1 Hz.
- `block_on`: điều khiển future gốc. Mỗi vòng trước tiên dọn sạch các ticket liên lõi, đẩy tiến bánh xe thời gian và nhịp thu hồi, rồi thực hiện một vòng ngân sách hợp tác; đường dẫn nhanh đơn lõi sẽ chuyển thẳng sang vòng tiếp theo khi hàng đợi cục bộ, ticket chờ xử lý hoặc tín hiệu đánh thức gốc vẫn còn công việc, và chỉ chờ khi cả ba đều trống. Khi không có bộ hẹn giờ và `has_dirty_reclaim()` của trình điều khiển trả về false, truyền `None` để chặn vô hạn; ngược lại, chờ có giới hạn theo thời hạn gần nhất. Việc kiểm tra hàng đợi cục bộ rỗng chỉ đọc bộ đếm độ dài, không quét vòng sẵn sàng. Tái nhập bên trong future do chính nó điều khiển sẽ báo lỗi ngay.
- Hiện thực `Clock` và `LocalSpawn`; hàm hủy đóng tín hiệu, hủy tác vụ, đợi các luồng làm việc kết thúc và giải phóng trình điều khiển theo trình tự cố định.

`SystemClock` lấy `Instant` làm gốc, giá trị đọc là nano giây đơn điệu và không tính thời gian hệ thống ngủ.

### Ngữ cảnh lõi và tác vụ

`CoreContext` giữ hàng đợi sẵn sàng, bảng tác vụ đang hoạt động, bánh xe thời gian, hộp thư đến phiếu liên lõi và nhóm luồng chặn.

- `new`, `with_now_ns`: tạo từ 0 hoặc giá trị đọc cho trước.
- `enter`: vào ngữ cảnh cho đến khi guard bị hủy; `spawn` tạo tác vụ.
- `drive_budget`, `drive_until_idle`, `drain_remote`: thực hiện một vòng ngân sách hợp tác, chạy đến khi nhàn rỗi, hoặc chỉ xử lý phiếu từ xa.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: tiến và truy vấn dòng thời gian.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` là hàng đợi sẵn sàng không cấp phát, cung cấp `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` và truy vấn độ dài; `drive_budget` trả về `DriveStat { polled, has_more }`. Cấu trúc cố định được mô tả bởi các hằng `L1_RING_CAP`, `LIFO_STREAK_MAX` và `COOP_BUDGET`.

`spawn_local` và `try_spawn_local` tạo tác vụ trong ngữ cảnh hiện đang được kích hoạt, `yield_now` nhường một lần và để phía FIFO phụ trách việc xếp lại. `RawTask` và `LocalWakeHandle` cung cấp khả năng lập lịch, hủy, đánh thức và join ở cấp tác vụ; `TaskSched` là hợp đồng bộ lập lịch do tác vụ mang theo, `TaskHdr` là tiêu đề tác vụ cố định 56 byte, `current_owner_id` trả về số hiệu sở hữu của luồng hiện tại.

`JoinHandle<T>` hiện thực `Future<Output = io::Result<T>>`, cung cấp `is_finished`, `cancel`, `detach` và `abort`. `JoinResultExt` cung cấp `exec_error`, `is_cancelled`, `is_panicked` và `unwrap_or_cancel` trên kết quả, cho phép phân biệt và xử lý riêng việc hủy với panic.

### Định thời

`TimerWheel` là bánh xe thời gian bitmap bốn tầng; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` bao gồm việc gắn, gỡ, tiến và truy vấn; `TOTAL_SLOT`, `WHEEL_SPAN` và `NS_PER_TICK` mô tả độ chia cố định của nó.

`sleep` và `sleep_until` trả về `Sleep` có `TimerNode` nhúng bên trong, không cấp phát bộ nhớ; `timeout` và `timeout_at` trả về `Timeout<F>`, khi hết hạn sẽ báo `Elapsed`; `interval` trả về `Interval`, `tick` tiến theo chu kỳ và bỏ qua các nhịp bị tồn đọng. `Deadline` nhận `Instant` hoặc giá trị đọc nano giây.

`register_reclaim`, `try_register_reclaim` và `unregister_reclaim` quản lý hook thu hồi 1 Hz của ngữ cảnh hiện đang được kích hoạt, với chu kỳ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` báo cáo số nút được kích hoạt và số hook được thực thi trong một lần tiến.

### Nhóm luồng chặn

`BlockingPool` chỉ tạo luồng làm việc đầu tiên khi `spawn` lần đầu, các luồng nhàn rỗi quá `idle_timeout` sẽ tự thoát.

- `new`, `with_wake`: tạo không có hoặc có kèm nguồn đánh thức vòng lặp.
- `spawn`: gửi closure và trả về `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: xem các giá trị đếm hoặc đóng nhóm.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: giới hạn mặc định `DEFAULT_MAX_THREAD`, thời gian nhàn rỗi mặc định `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` hiện thực `Future<Output = io::Result<R>>`, cung cấp `is_finished`, `cancel` và `abort`; khi handle bị thả, tác vụ sẽ bị hủy.
- `spawn_blocking` và `try_spawn_blocking`: gửi closure tới ngữ cảnh hiện đang được kích hoạt.

### Đánh thức liên lõi và lỗi

`WakeDrainQueue` là hộp thư đến phiếu ở phía luồng sở hữu, `set_remote_wake` cài nguồn đánh thức vòng lặp; `WakeReturn` là handle phía sản xuất được giao cho luồng từ xa; `WakerRef` là bộ đánh thức được mượn và không làm tăng số đếm.

Hộp thư đến của mỗi ngữ cảnh lõi được ghi vào bảng đăng ký phân mảnh theo luồng sở hữu và số hiệu ngữ cảnh; chỉ khi tác vụ chuyển phiếu quay về mới lấy handle phía sản xuất theo số hiệu. Hộp thư đến chỉ được hủy đăng ký khi đóng; phiếu đến muộn do bên gửi giải phóng ngay tại chỗ.

`ExecError` phân biệt tác vụ bị hủy, tác vụ panic, thiếu bộ thực thi và bộ thực thi đã đóng, đồng thời có thể chuyển thành `std::io::Error`.
