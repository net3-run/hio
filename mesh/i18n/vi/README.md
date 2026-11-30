[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Tầng liên lạc liên lõi trong thời gian chạy hio, hướng đến môi trường đa lõi chia sẻ bộ nhớ và thời gian chạy ràng buộc thread. Nó duy trì một kênh có hướng đơn sản xuất đơn tiêu dùng cho mỗi cặp lõi, một hộp thư mà các nhà sản xuất bên ngoài có thể ghi song song cho mỗi lõi, và dùng ba trạng thái cạnh ngủ để điều phối đánh thức liên lõi.

Trên nền kênh và hộp thư, cung cấp hai tiểu hệ: `SockDispatcher` phân tán các socket chưa liên kết nhận được từ phía lắng nghe đến từng lõi theo tải; `SpawnHub` thiết lập hộp thư theo lõi và tách thành worker và client, `SpawnClient::spawn_on` chuyển `!Send` future đến lõi chỉ định để thực thi. Cả hai đường dẫn chỉ truyền quyền sở hữu, không chia sẻ trạng thái tác vụ.

## Đặc điểm cốt lõi

- Ma trận SPSC có hướng phân bổ lười: `MeshSpscMatrix::new(core_cnt, ring_cap)` chỉ phân bổ `core_cnt²` đầu `CachePad<LazySpscRing<T>>`, mảng ô được phân bổ khi ghi lần đầu. Các cặp định hướng chưa liên lạc và đường chéo chưa dùng không chiếm bộ nhớ ô. `CachePad` căn theo 128 byte trên x86_64 và aarch64, các cặp định hướng kề không tranh cạnh dòng cache lẫn nhau. Ma trận là `!Sync`, `split` tách ra mỗi lõi một `CoreEndpoint` duy nhất; endpoint `Send` nhưng `!Sync`, đảm bảo mỗi vòng chỉ có một thread sản xuất và một thread tiêu dùng.
- Hộp thư MPSC xâm nhập: `MpscInbox<T>` phân bổ một bì thư `#[repr(C)]` cho mỗi giá trị, nút liên kết nằm ở trường số không, do đó mỗi lần nhập hàng chỉ có một lần phân bổ đóng gói và một lần `swap` không chờ. Nhập hàng trước tiên tăng bộ đếm chờ xử lý rồi phát hành liên kết, kiểm tra lại ở cạnh ngủ không bỏ sót phần tử đang liên kết; `try_pop` ở phía tiêu dùng dùng suy lui khi gặp `PopRes::Busy`, không vòng lặp rỗng. Nhà sản xuất ghi qua `MpscPush<'_, T>`, hộp thư giữ nguyên `!Sync`, ràng buộc đơn tiêu dùng được đảm bảo.
- Đánh thức cạnh ngủ ba trạng thái: `CoreWakeGate<R>` điều phối hai phía bằng ba trạng thái `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Nhà sản xuất trước tiên phát hành tin nhắn, thực thi `light_barrier` rồi đọc trạng thái; chỉ cạnh hẹp `CORE_SLEEPING -> CORE_NOTIFIED` mới gọi `RemoteWake` vào kernel. Người tiêu dùng `prepare_sleep` trước tiên vào trạng thái ngủ, thực thi `heavy_barrier`, rồi kiểm tra lại hàng đợi, chỉ cho phép treo khi thực sự không có việc; sau khi treo trở về gọi `finish_sleep`. `WakeMatrix<R>` giữ một cửa độc lập căn theo dòng cache cho mỗi lõi, có thể dùng `new` để thiết lập trạng thái độc lập, hoặc dùng `new_with_state` để chia sẻ `CoreState` của trình thực thi.
- Thực thi từ xa `!Send` future: ràng buộc của `SpawnClient::spawn_on` là `F: AsyncFnOnce() -> T + Send + 'static` và `T: Send + 'static`, môi trường closure và giá trị đầu ra cần vượt thread, future được closure xây dựng trong lõi đích có thể là `!Send`, có thể giữ `Rc`, `Cell`, `RefCell`. Lõi đích thực thi closure sau khi thread bước vào `CoreContext`, và dùng `try_spawn_local` để lịch trình future; panic được bắt và chuyển thành `MeshError::TaskPanicked`. Kết quả trả về qua `RemoteJoinHandle<T>`, câu xử lý dựa trên ô atomic đơn giá, có thể chờ ở lõi gốc, lõi thứ ba hoặc trình thực thi bên ngoài; thả câu xử lý chỉ hủy chờ, không hủy tác vụ.
- Phân phát socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` cố định số lõi, dung lượng vòng, ma trận đánh thức và chiến lược chọn, `split` trả về mỗi lõi một `SockCorePort`, `Arc<CoreLoadTable>` và `Arc<WakeMatrix<R>>` chia sẻ. `CoreLoadTable` giữ một `AtomicU32` căn dòng cache cho mỗi lõi; `SelectPolicy::PowerOfTwo` chỉ thực hiện hai lần đọc lỏng và chọn đích trong thời gian hằng, `RoundRobin` dùng con trỏ riêng của cổng, `LeastLoaded` quét tuyến tính. Mỗi lần phân phát trước tiên `OwnedConnGuard::acquire` chiếm ô tải đích, khi vòng đầy, hủy hoặc đóng thì tự động hoàn tác khi bì thư hủy cấu. Lõi đích nhận `AdoptedSock<S>` qua `try_recv_from` hoặc `drain_inbox`, bộ đếm tải duy trì trong suốt thời gian socket sống, khi bảo vệ giải phóng thì giảm đếm lõi đó đi một, về không khi không còn kết nối nào khác.

## Cấu trúc mô-đun

- `src/lib.rs`: khai báo mô-đun, xuất lại từ gốc crate, tài liệu cấp crate và ràng buộc lint toàn cục.
- `src/error.rs`: các nhánh lỗi của `MeshError` và bí danh `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` và endpoint mỗi lõi `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` và câu xử lý nhà sản xuất `MpscPush`.
- `src/wake.rs`: cạnh ba trạng thái của `CoreWakeGate` và `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` và ô truyền trả đơn giá.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` và `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demo đầy đủ về thực thi từ xa `!Send` future và phân phát socket theo lõi.

## Ví dụ sử dụng

Ví dụ chạy được đầy đủ dưới đây tương ứng với `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Drives `fut` on the calling thread until it completes.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Dropping the adopted sockets releases every guard and zeroes the table.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Bối cảnh thiết kế

Liên lạc liên lõi có hai cách tiếp cận phổ biến: chia sẻ một hàng đợi toàn cục, hoặc xây dựng kênh độc lập cho mỗi cặp lõi. Hàng đợi toàn cục cần đồng bộ toàn cục, càng nhiều lõi thì tranh cạnh càng nặng; kênh độc lập giới hạn tranh cạnh giữa một cặp lõi, nhưng bộ nhớ ô của `core_cnt²` vòng có thể vượt xa lưu lượng liên lạc thực tế. `hio_mesh` giữ tính không khóa của kênh độc lập, đồng thời trì hoãn phân bổ ô đến lần ghi đầu tiên: chi phí cố định chỉ gồm `core_cnt²` đầu vòng và `core_cnt` cửa đánh thức, chi phí thực tế tăng theo các cặp định hướng đang hoạt động. Cặp lõi rảnh cả không phân bổ ô lẫn không gây tranh cạnh dòng cache.

Thiết kế cạnh ngủ nhắm vào sự bất đối xứng chi phí hai phía. Nhà sản xuất trên mỗi tin nhắn chỉ thực thi một lần `light_barrier` và một lần đọc trạng thái, đích đang chạy hoặc đã được thông báo không kích hoạt gọi hệ thống; người tiêu dùng mỗi lần treo chỉ thực thi một lần `heavy_barrier`, và dùng kiểm tra lại hàng đợi sau khi vào trạng thái ngủ để bịt kín cửa sổ mất đánh thức. Chỉ tin nhắn thực sự vượt qua `CORE_SLEEPING -> CORE_NOTIFIED` mới gọi đánh thức phía sau, do đó đường dẫn thông lượng cao giữ ở người dùng, chỉ đường dẫn rảnh mới chịu chi phí kernel. Cửa điền độc lập dòng cache theo lõi, thông báo từ một nhà sản xuất không làm vô hiệu hóa trạng thái ngủ của lõi kề.

Đặt socket dùng chọn ngẫu nhiên bậc hai: mỗi lần chỉ đọc bộ đếm lỏng của hai lõi và chọn cái nhẹ hơn, không cần khóa toàn cục, cũng không cần ảnh atomics của tất cả lõi. Bộ đếm của `CoreLoadTable` độc lập từng lõi, kết quả chọn chỉ là gợi ý đặt chứ không phải điểm đồng bộ; tính đúng đắn thực sự do `OwnedConnGuard` đảm bảo, vòng đầy, hủy và đóng đều hoàn tác chính xác một lần chiếm khi bì thư hủy cấu. Trạng thái bộ chọn theo cổng ở lại lõi hiện tại, `PowerOfTwo` và `RoundRobin` thời gian hằng, `LeastLoaded` quét tuyến tính.
