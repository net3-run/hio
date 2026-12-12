[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Thư viện giám sát tín hiệu tiến trình, nạp lại nóng và tắt máy êm mượt đa nền tảng của hio.

Các hệ điều hành khác nhau ở tầng dưới cung cấp hợp đồng tín hiệu thống nhất thông qua `hio_trait::SignalDriver`. Trên nền đó, `hio_signal` che giấu sự khác biệt giữa các nền tảng, cung cấp luồng tín hiệu đa kênh lâu dài, chờ bất đồng bộ một lần, luồng điều khiển dịch vụ thống nhất `Control`, cờ nạp lại và tắt máy không khóa xuyên luồng, cùng lắng nghe callback được kích hoạt đồng bộ.

Nạp lại và tắt máy ở tầng hợp đồng chính là hai tập hợp tín hiệu loại trừ nhau: Unix dùng `SIGHUP` để nạp lại, Windows dùng sự kiện đóng cửa sổ console để tắt máy. Do đó, tiến trình giám sát sẽ không nhầm đóng cửa sổ thành nạp lại nóng, cũng không nhầm treo kết nối thành tắt máy.

Gọi `watch_with`, `ShutdownFlag::watch` hoặc `ReloadFlag::watch` sẽ hoàn thành đăng ký bộ xử lý tín hiệu hệ điều hành một cách đồng bộ trước khi trả về. Nếu tín hiệu đến ngay sau khi trả về, nó vẫn được phía sau xếp vào hàng đợi handle, không bị mất trong khoảng thời gian trước lần lập lịch đầu tiên của tác vụ bất đồng bộ.

## Thiết kế trọng điểm

- Không có biên dịch điều kiện nền tảng: không chứa `#[cfg]` trong gói, viết thống nhất hướng đến `SignalDriver` và `SignalSet`.
- Chờ liên tục không mất tín hiệu: `Signal` liên tục giữ (latch) các tín hiệu đã đăng ký trong vòng đời, sự kiện đến giữa hai lần `recv` sẽ được trả về ngay trong lần chờ tiếp theo.
- Luồng điều khiển thống nhất: `Control` dùng một lần `recv` để đồng thời nhận tín hiệu nạp lại và tắt máy, phân tích theo loại tín hiệu thành `ControlEvent`; khi cùng một tín hiệu thuộc cả hai tập hợp thì xử lý như nạp lại.
- Phát hiện không khóa xuyên luồng: `ShutdownFlag` dùng trạng thái nguyên tử một byte để ghi nhận có tắt máy hay không cùng `SignalKind` cụ thể, `ReloadFlag` dùng thế hệ tăng đơn điệu để nhiều luồng tự duy trì con trỏ kiểm tra nạp lại.
- Kích hoạt đồng bộ chống đua: mở lắng nghe phía sau trước khi sinh tác vụ; nếu luồng hiện tại chưa chạy bộ thực thi `hio_exec`, sẽ ngay lập tức giải phóng handle và trả về `SignalError::NoRuntime`.

## Bố cục tệp

| Tệp                 | Nội dung                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Tổng quan cấp gói và xuất ký hiệu công khai.                                      |
| `src/error.rs`      | Định nghĩa lỗi `SignalError` và chuyển đổi sang `io::Error`.                     |
| `src/signal.rs`     | Luồng tín hiệu lâu dài `Signal`, chờ bất đồng bộ một lần và luồng điều khiển thống nhất `Control`.  |
| `src/flag.rs`       | Cờ tắt máy `ShutdownFlag`, thế hệ nạp lại `ReloadFlag`, vệ tinh tác vụ `SignalWatch` và lắng nghe callback. |
| `examples/watch.rs` | Demo chạy luồng điều khiển thống nhất, phát hiện thế hệ nạp lại và cờ tắt máy trên nền tảng mô phỏng. |

## Sử dụng và giao diện

```rust
//! Chạy luồng điều khiển dịch vụ thống nhất trên nền tảng mô phỏng tất định: dùng một handle [`Control`] duy nhất để phân phát sự kiện nạp lại và tắt máy,
//! dùng [`ReloadFlag`] theo dõi thế hệ nạp lại xuyên luồng, dùng [`ShutdownFlag`] ghi nhận tín hiệu tắt máy.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Giới hạn thời gian chờ tối đa cho luồng phát hiện tín hiệu nạp lại.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Hai cờ đều là trạng thái nguyên tử chia sẻ, luồng làm việc có thể dùng con trỏ độc lập để phát hiện thế hệ nạp lại, bộ thực thi tiếp tục giữ
  // handle lắng nghe; đọc thế hệ ban đầu trước khi khởi động luồng, tránh bỏ lỡ lần nạp lại đầu tiên khi luồng khởi động muộn.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Một handle điều khiển xử lý đồng thời hai loại tín hiệu: nhận nạp lại thì tiếp tục chạy, nhận tắt máy thì thoát.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Đăng ký tín hiệu hoàn thành đồng bộ trước lần await đầu tiên, tín hiệu đến ngay sau khi trả về sẽ được phía sau xếp hàng và không bị mất.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Tiêm tín hiệu từng cái và vận hành bộ thực thi giữa hai lần tiêm, đảm bảo mỗi lần giao đều được quan sát riêng.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demo chạy trên nền tảng mô phỏng tất định, đầu ra dạng `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` là thế hệ mà luồng phát hiện quan sát được, phải chờ lâu hơn mới thấy lần nạp lại thứ hai, vì vậy có thể là `Some(1)` hoặc `Some(2)`.

## Giao diện

### Luồng tín hiệu lâu dài

`Signal<D>` cung cấp `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` và `close`.

- `open` kiểm tra nghiêm ngặt tập hợp không rỗng và toàn bộ tín hiệu được phía sau hiện tại hỗ trợ, nếu không lần lượt trả về `SignalError::EmptySet` hoặc `SignalError::Unsupported`.
- `open_supported` lấy giao giữa tập hợp yêu cầu và khả năng phía sau, giao rỗng thì trả về `SignalError::Unsupported`; `shutdown` tương ứng `SignalSet::TERM`, `shutdown_all` tương ứng `SignalSet::SHUTDOWN`, `reload` tương ứng `SignalSet::RELOAD`.

### Chờ bất đồng bộ một lần

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` và `reload` kích hoạt handle trong một lần `await` và giải phóng khi trả về hoặc hủy. `wait_any` kiểm tra nghiêm ngặt tập hợp đầu vào, các hàm tiện ích còn lại tự động lọc thành tập con được nền tảng hiện tại hỗ trợ.

### Luồng điều khiển dịch vụ thống nhất

`Control<D>` hợp nhất một tập hợp nạp lại và một tập hợp tắt máy vào cùng một handle lắng nghe.

- `open` dùng tổ hợp mặc định: `SignalSet::SHUTDOWN` để tắt máy, `SignalSet::RELOAD` để nạp lại.
- `with_set` nhận hai tập hợp tùy chỉnh; hợp nhất rỗng trả về `SignalError::EmptySet`, phía sau không hỗ trợ bất kỳ tín hiệu nào trả về `SignalError::Unsupported`.
- `set` trả về tập hợp tín hiệu thực sự được kích hoạt.
- `recv` chờ sự kiện tiếp theo, trả về `ControlEvent::Reload` hoặc `ControlEvent::Shutdown(SignalKind)`. Khi các tập hợp có giao, tín hiệu đó được xử lý như `Reload`, do đó tập hợp tùy chỉnh nên giữ bất giao, nếu không tín hiệu tắt máy sẽ bị hạ xuống thành nạp lại.
- Cùng một handle chỉ nên có một `recv` đang thực hiện tại một thời điểm, hợp đồng phía sau chỉ đăng ký một bộ đánh thức cho mỗi handle.
- `close` giải phóng handle lắng nghe.

### Cờ tắt máy và nạp lại xuyên luồng

`ShutdownFlag` cung cấp `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, cùng `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` gắn với bộ thực thi hiện tại.

`ReloadFlag` là bộ đếm thế hệ đơn điệu, cung cấp `new`, `epoch`, `trigger`, `changed`, `watch` và `watch_set`. `changed(&mut seen)` cập nhật con trỏ và trả về `true` khi thế hệ tiến lên; nhiều luồng mỗi luồng giữ con trỏ riêng có thể quan sát độc lập cùng một lần nạp lại, nhiều lần nạp đến giữa hai lần phát hiện sẽ được gộp thành một lần quan sát, nhưng giá trị thế hệ không bị mất.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` và `watch_control_with` trả về `SignalWatch`. `watch_control_with` callback theo `ControlEvent`, tương đương mở đồng bộ `Control` rồi chuyển tiếp từng sự kiện. `SignalWatch` khi hủy cấu sẽ tách tác vụ và giữ lắng nghe còn hiệu lực, cũng có thể gọi `cancel`, `abort` hoặc `is_finished` để chủ động rút và truy vấn trạng thái.

### Lỗi

`SignalError` phân biệt bốn loại trạng thái: `Io` chuyển tiếp trong suốt lỗi hệ thống tầng dưới, `EmptySet` biểu thị tập hợp tín hiệu rỗng, `Unsupported` biểu thị phía sau không hỗ trợ tín hiệu yêu cầu, `NoRuntime` biểu thị luồng hiện tại chưa vào ngữ cảnh thực thi `hio_exec`, và thực hiện `From<SignalError> for io::Error`.
