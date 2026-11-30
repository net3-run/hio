[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio 런타임의 코어 간 통신 레이어로, 공유 메모리 다중 코어 및 스레드 바인딩 런타임을 대상으로 합니다. 코어 쌍마다 방향성 있는 단일 프로듀서 단일 컨슈머 채널을 하나씩 유지하고, 각 코어에 대해 외부 프로듀서가 병렬로 쓸 수 있는 인박스를 하나씩 유지하며, 3상태 수면 엣지를 통해 코어 간 웨이크업을 조율합니다.

채널과 인박스 위에 두 가지 서브시스템을 제공합니다. `SockDispatcher`는 리스닝 측에서 수신한 미바인딩 소켓을 부하에 따라 각 코어로 분산하고, `SpawnHub`는 코어별로 인박스를 설정한 뒤 worker와 client로 분할하며, `SpawnClient::spawn_on`은 `!Send` future를 지정된 코어로 전달해 실행합니다. 두 경로 모두 소유권만 전달하고, 태스크 상태를 공유하지 않습니다.

## 핵심 특징

- 지연 할당 방향성 SPSC 매트릭스: `MeshSpscMatrix::new(core_cnt, ring_cap)`은 `core_cnt²`개의 `CachePad<LazySpscRing<T>>` 헤더만 할당하고, 슬롯 어레이는 최초 쓰기 시점에 비로소 할당됩니다. 통신되지 않은 방향성 쌍과 사용되지 않은 대각선은 슬롯 메모리를 차지하지 않습니다. `CachePad`는 x86_64와 aarch64에서 128바이트 정렬되며, 인접 방향성 쌍 간에 캐시 라인 경쟁이 발생하지 않습니다. 매트릭스는 `!Sync`이며, `split`은 코어별로 유일한 `CoreEndpoint`를 분리합니다. 엔드포인트는 `Send`이지만 `!Sync`이므로, 각 링에는 프로듀서 스레드와 컨슈머 스레드가 각각 하나씩만 존재합니다.
- 침입형 MPSC 인박스: `MpscInbox<T>`는 각 값에 대해 `#[repr(C)]` 엔벨로프를 하나 할당하고, 링크 노드가 필드 제로에 위치하므로 엔큐 시 박싱 할당과 대기 없는 `swap`이 각각 한 번씩만 발생합니다. 엔큐는 먼저 대기 카운트를 증가시킨 후 링크를 발행하며, 수면 엣지의 재조회가 링크 중인 요소를 놓치지 않습니다. 컨슈머 측의 `try_pop`이 `PopRes::Busy`를 만나면 백오프를 사용하고 스피닝하지 않습니다. 프로듀서는 `MpscPush<'_, T>`로 쓰며, 인박스 자체는 `!Sync`를 유지하여 단일 컨슈머 제약이 성립합니다.
- 3상태 수면 엣지 웨이크업: `CoreWakeGate<R>`는 `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` 세 가지 상태로 양측을 조율합니다. 프로듀서는 먼저 메시지를 발행한 뒤 `light_barrier`를 실행하고 상태를 읽으며, `CORE_SLEEPING -> CORE_NOTIFIED` 이 좁은 엣지만 `RemoteWake`를 호출해 커널로 진입합니다. 컨슈머의 `prepare_sleep`은 먼저 수면 상태로 진입하고 `heavy_barrier`를 실행한 후 큐를 재조회하며, 실제로 일감이 없을 때만 대기(park)를 허용합니다. 대기에서 반환되면 `finish_sleep`을 호출합니다. `WakeMatrix<R>`는 각 코어에 독립적인 캐시 라인 정렬 게이트를 하나씩 유지하며, `new`로 독립 상태 생성도, `new_with_state`로 실행자의 `CoreState`를 공유하는 것도 가능합니다.
- `!Send` future 원격 실행: `SpawnClient::spawn_on`의 제약은 `F: AsyncFnOnce() -> T + Send + 'static` 및 `T: Send + 'static`으로, 클로저 환경과 출력은 스레드 간 전달이 필요하지만, 목표 코어 내에서 구성되는 future는 `!Send`일 수 있으며 `Rc`, `Cell`, `RefCell`을 보유할 수 있습니다. 목표 코어는 스레드가 `CoreContext`로 진입한 뒤 클로저를 실행하고 `try_spawn_local`로 future를 스케줄링합니다. panic은 포착되어 `MeshError::TaskPanicked`으로 변환됩니다. 결과는 `RemoteJoinHandle<T>`를 통해 반환되며, 이 핸들은 단일 값 원자 슬롯 기반이라 원래 코어, 제3의 코어, 또는 외부 실행자에서 대기할 수 있습니다. 핸들 드롭은 대기 해제만 수행하고 태스크는 취소되지 않습니다.
- 소켓 디스패치: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`는 코어 수, 링 용량, 웨이크 매트릭스, 선택 정책을 고정하고, `split`은 코어당 하나의 `SockCorePort`, 공유 `Arc<CoreLoadTable>` 및 `Arc<WakeMatrix<R>>`를 제공합니다. `CoreLoadTable`은 코어당 캐시 라인 정렬 `AtomicU32` 하나씩이며, `SelectPolicy::PowerOfTwo`는 두 번의 릴랙스 리드만 수행하여 상수 시간에 목표 코어를 선별하고, `RoundRobin`은 포트 전용 커서를 사용하고, `LeastLoaded`는 선형 스캔을 수행합니다. 각 디스패치 시 먼저 `OwnedConnGuard::acquire`가 목표 부하 슬롯을 점유하고, 링 만료·취소·클로즈 시 엔벨로프 파기 시점에 자동으로 롤백됩니다. 목표 코어는 `try_recv_from` 또는 `drain_inbox`를 통해 `AdoptedSock<S>`를 가져오며, 소켓 생존 기간 동안 부하 카운트가 유지되고, 가드 해제 시 해당 코어 카운트가 1 감소하며, 다른 연결이 없으면 0으로 복귀합니다.

## 모듈 구조

- `src/lib.rs`: 모듈 선언, crate 루트 재수출, crate 레벨 문서 및 전역 lint 제약.
- `src/error.rs`: `MeshError`의 각 실패 분기 및 `Result<T>` 별칭.
- `src/spsc.rs`: `MeshSpscMatrix` 및 코어별 엔드포인트 `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` 및 프로듀서 핸들 `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` 3상태 엣지 및 `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` 및 단일 값 반환 슬롯.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` 및 `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future 원격 실행 및 코어별 소켓 디스패치의 완전한 데모.

## 사용 예제

아래 완전한 실행 가능 예제는 `examples/spawn_dispatch.rs`에 해당합니다:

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

## 설계 배경

코어 간 통신에는 두 가지 일반적 방식이 있습니다. 전역 큐를 공유하거나, 코어 쌍별로 독립 채널을 구축하는 것입니다. 공유 큐는 전역 동기화가 필요하고 코어가 많을수록 경쟁이 심해집니다. 독립 채널은 경쟁을 한 쌍의 코어 사이로 제한하지만, `core_cnt²`개의 링 슬롯 메모리가 실제 통신량을 크게 초과할 수 있습니다. `hio_mesh`는 독립 채널의 무잠금 특성을 유지하면서도 슬롯 할당을 최초 쓰기로 지연합니다. 고정 비용은 `core_cnt²`개의 링 헤더와 `core_cnt`개의 웨이크 게이트이며, 실제 비용은 활성 방향성 쌍에 따라 증가합니다. 유휴 코어 쌍은 슬롯을 할당하지도, 캐시 라인 경쟁도 일으키지 않습니다.

수면 엣지 설계는 양측 비용 비대칭을 다루기 위한 것입니다. 프로듀서는 각 메시지에 대해 `light_barrier`와 상태 리드를 각각 한 번만 수행하고, 실행 중이거나 이미 통보된 목표 코어에서는 시스템 콜이 발생하지 않습니다. 컨슈머는 각 대기(park) 시 `heavy_barrier`를 한 번만 실행하고, 수면 상태로 진입한 후의 큐 재조회를 통해 웨이크업 유실 윈도우를 봉쇄합니다. 실제로 `CORE_SLEEPING -> CORE_NOTIFIED`를 넘는 메시지만 백엔드 웨이크업을 호출하므로, 고처리량 경로는 사용자 모드에서 유지되고 유휴 경로에서만 커널 비용이 발생합니다. 게이트는 코어별로 독립적으로 캐시 라인을 차지하며, 한 프로듀서의 통보가 인접 코어의 수면 상태를 무효화하지 않습니다.

소켓 배치에 2차 무작위 선택을 사용합니다. 매번 두 코어의 릴랙스 카운트만 읽고 더 가벼운 쪽을 선택하며, 전역 잠금도, 모든 코어의 원자 스냅샷도 필요하지 않습니다. `CoreLoadTable`의 카운터는 각자 독립적이고, 선택 결과는 배치 힌트일 뿐 동기화 지점이 아닙니다. 실제 정확성은 `OwnedConnGuard`가 보장하며, 링 만료·취소·클로즈 시 엔벨로프 파기 시점마다 점유가 정확히 한 번 롤백됩니다. 선택기 상태는 포트와 함께 해당 코어에 머물며, `PowerOfTwo`와 `RoundRobin`은 상수 시간, `LeastLoaded`는 선형 스캔입니다.
