# hio_mesh

hio 런타임의 코어 간 통신 레이어로, 공유 메모리 멀티코어 및 스레드 바인딩 런타임을 대상으로 한다. 각 코어 쌍에 대해 방향성이 있는 단일 프로듀서 단일 컨슈머(SPSC) 채널을 유지하고, 각 코어에 대해 외부 프로듀서가 병렬로 쓸 수 있는 수신함을 유지하며, 슬립 엣지로 코어 간 웨이크업을 조정한다.

채널과 수신함 위에 세 가지 서브시스템을 제공한다: `SockDispatcher`는 리스닝 측에서 받은 바인딩되지 않은 소켓을 부하 분산 방식으로 각 코어로 라우팅하고, `SpawnHub`는 코어당 수신함을 생성하여 worker와 client로 분할하며, `SpawnClient::spawn_on`은 `!Send` future를 지정된 코어로 전달하여 실행한다. `Sharded<T>`는 각 코어가 전용 스레드에서 `!Send` 서비스 인스턴스를 하나씩 유지하며, 코어 간 호출 엔트리를 제공한다. 이 모든 경로는 소유권만 전달하고 작업 상태를 공유하지 않는다.

## 핵심 특징

- 지연 할당 방향성 SPSC 매트릭스: `MeshSpscMatrix::new(core_cnt, ring_cap)`은 `core_cnt²`개의 `CachePad<LazySpscRing<T>>` 헤더만 할당하고, 슬롯 어레이는 최초 쓰기 시점에 비로소 할당됩니다. 통신되지 않은 방향성 쌍과 사용되지 않은 대각선은 슬롯 메모리를 차지하지 않습니다. `CachePad`는 x86_64와 aarch64에서 128바이트 정렬되며, 인접 방향성 쌍 간에 캐시 라인 경쟁이 발생하지 않습니다. 매트릭스는 `!Sync`이며, `split`은 코어별로 유일한 `CoreEndpoint`를 분리합니다. 엔드포인트는 `Send`이지만 `!Sync`이므로, 각 링에는 프로듀서 스레드와 컨슈머 스레드가 각각 하나씩만 존재합니다.
- 분할형 박스 없는 MPSC 수신함: `MpscInbox<T>`는 `hio_queue::MpscSeg<T>`로 값을 직접 저장하며, 첫 엔큐 전에는 할당하지 않고, 안정적인 트래픽은 64슬롯 블록으로 재사용하며 두 개의 스페어 블록을 유지한다. 더 이상 메시지마다 박싱하지 않는다. 엔큐는 먼저 `pending_cnt.fetch_add(1, Release)`를 실행한 후 값을 쓰며, 슬립 엣지의 재조회는 발행 중인 요소를 놓치지 않는다. `try_pop`는 꺼낸 후 `fetch_sub(1, AcqRel)`를 실행하고, 자리 표시되어 있지만 아직 발행되지 않은 요소를 만나면 스핀 대신 백오프하며, `trim_spare`로 스페어 블록을 반환할 수 있다. 프로듀서는 `MpscPush<'_, T>`로 쓰며, 수신함 자체는 `!Sync`를 유지하고 단일 컨슈머 제약이 성립한다.
- 슬립 엣지 웨이크업: `CoreWakeGate<R>`는 `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` 네 가지 상태로 양측을 조정하며, 상태 머신은 `hio_queue::SleepGate`를 재사용하고, 실행기 및 기타 hio 컴포넌트와 동일한 Dekker 엣지를 폐회한다. 프로듀서는 먼저 메시지를 발행하고 `light_barrier`를 실행한 후 상태를 읽는다. `CORE_SLEEPING -> CORE_PENDING`이라는 좁은 엣지만이 `RemoteWake`를 호출하여 커널에 진입하며, 백엔드가 수락한 후 `CORE_NOTIFIED`로 설정한다. `CORE_PENDING`에 부딪힌 프로듀서는 이번 클레임이 확정될 때까지 대기하며, 전달되지 않은 클레임을 알림 완료로 처리하지 않는다. 웨이크업 실패 시 엣지를 `CORE_SLEEPING`으로 회고하고, 다음 프로듀서(또는 호출자 재시도)가 웨이크업을 다시发起한다. 컨슈머 `prepare_sleep`은 먼저 슬립 상태로 진입(이 작업은 자체 전 프로세스 쓰기 버퍼 플러시를 포함)한 후 큐를 재조회하고, 실제로 작업이 없을 때만 일시정지를 허용하며, 일시정지에서 반환된 후 `finish_sleep`을 호출한다. `WakeMatrix<R>`는 각 코어에 독립적인 캐시 라인 정렬 게이트를 하나 저장하며, `new`로 독립 상태로 생성하거나 `new_with_state`로 실행기의 `CoreState`를 공유할 수 있다.
- 원격 `!Send` future 실행: `SpawnClient::spawn_on`의 제약 조건은 `F: AsyncFnOnce() -> T + Send + 'static` 및 `T: Send + 'static`이며, 클로저 환경과 출력이 스레드 간에 전달되어야 한다. 클로저가 대상 코어 내에서 생성하는 future는 `!Send`일 수 있으며, `Rc`, `Cell`, `RefCell`를 보유할 수 있다. 대상 코어는 스레드가 `CoreContext`에 진입한 후 클로저를 실행하고, `try_spawn_local`로 future를 스케줄링한다. panic은 포착되어 `MeshError::TaskPanicked`로 변환된다. 결과는 `RemoteJoinHandle<T>`를 통해 반환되며, 이 핸들은 `hio_queue::Oneshot` 무ロック 단일 값 채널 기반이고, 대상 코어가 결과를 발행할 때 잠금 없이 원 코어, 제3 코어 또는 외부 실행기에서 대기할 수 있다. 핸들을 폐기하면 대기만 해제되고 작업은 취소되지 않는다.
- 대칭 분할 컨테이너: `Sharded<T>`는 각 코어가 전용 스레드에서 `!Send` 서비스 인스턴스를 하나 생성하며, `invoke_on` / `invoke_on_all` / `map_reduce`로 코어 간 호출을 수행하고 결과를 집계하며, `stop`은 먼저 작업을 비운 후 하나씩 회수한다. `invoke_on`는 웨이크업을 한 번만 발송한다: 작업이 엔큐된 후 분할 자체의 루트 웨이커가 대상 Future를 마킹하고 루프를 웨이크업한다. 분할 루프와 스톱 신호는 동일한 무ロック 웨이크업 슬롯을 공유하며, 기존 웨이커를 교체할 때 기존 박스를 은퇴 연결 리스트에 걸고 슬롯 해체 시점에 방출한다. `start_with_arg`는 코어별 인자를 받고, `start_with_enter`는 드라이버 설정 후 워크 스레드가 종료될 때까지 유지되는 진입 가드를 설치하여 `init`와 전체 호출을 커버한다. `start_with_enter_tick`는 분할 실행기가 호출자 런타임의 타이머 틱을 상속하게 한다.
- 소켓 디스패치: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`로 코어 수, 링 용량, 웨이크업 매트릭스, 선택 정책을 고정하고, `split`으로 코어당 `SockCorePort` 하나, 공유 `Arc<CoreLoadTable>`, `Arc<WakeMatrix<R>>`를 반환한다. `CoreLoadTable`은 코어당 캐시 라인 정렬 `AtomicU32` 하나를 가진다. `SelectPolicy::PowerOfTwo`는 릴렉스드 읽기 두 번만 수행하여 상수 시간에 타겟을 선택하고, `RoundRobin`은 포트별 프라이빗 커서를 사용하며, `LeastLoaded`는 선형 스캔을 수행한다. 랜덤 소스는 `fastrand::Rng`이며, 시드는 호출자가 제공한다. 각 디스패치 시 `OwnedConnGuard::acquire`가 먼저 대상 로드 슬롯을 점유하며, 링 만조, 취소 또는 클로즈 시 인벨로프 해체 시 자동 롤백된다. 대상 코어는 `try_recv_from` 또는 `drain_inbox`로 `AdoptedSock<S>`를 획득하며, 소켓 생존 기간 동안 로드 카운트를 유지하고, 가드 해제 시 해당 코어 카운트를 하나 감소시켜 다른 연결이 없으면 제로로 복귀한다.

## 파일 구성

- `src/lib.rs`: 모듈 선언, crate 루트 재수출, crate 레벨 문서 및 전역 lint 제약.
- `src/error.rs`: `MeshError`의 각 실패 분기 및 `Result<T>` 별칭.
- `src/spsc.rs`: `MeshSpscMatrix` 및 코어별 엔드포인트 `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` 및 프로듀서 핸들 `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` 4상태 엣지 및 `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` 및 `hio_queue::Oneshot` 기반 `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` 대칭 분할 컨테이너, 2단계 시작 및 진입 가드 수명 주기.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` 및 `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future 원격 실행 및 코어별 소켓 디스패치의 완전한 데모.

## 사용 및 인터페이스

아래 완전한 실행 가능 예제는 `examples/spawn_dispatch.rs`에 해당합니다:

```rust
//! 워크 코어에서 `!Send` future를 실행하고, 메시의 각 코어에 소켓을 분배한다.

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

/// 원격 생성된 워크 코어를 수신한다.
const SPAWN_CORE: usize = 0;

/// 디스패처에 전달할 소켓 수.
const CONN_CNT: usize = 16;

/// 디스패처가 커버하는 코어 수.
const CORE_CNT: usize = 3;

/// 링 용량: 각 분배 소켓을 수용할 수 있어 큐 만조로 롤백되지 않는다.
const RING_CAP: usize = CONN_CNT;

/// 워크 스레드가 라운드당 처리할 작업 및 태스크 예산.
const BUDGET: usize = 32;

/// 선형 소켓 시뮬레이션: `Copy`가 아니므로 분배 시 실제 디스크립터처럼 이동한다.
struct MockUnboundSock {
  /// 파일 디스크립터를 대신하는 고유 식별자.
  fd_id: usize,
}

/// 소켓 ID에서 유도된 결정적 피어 주소.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 무한 채널로 뒷받침되는 웨이크업 핸들.
///
/// 슬립 재조회와 일시정지 사이에서 발행된 웨이크업은 큐에 남으므로,
/// 워크 스레드가 이미 발생한 알림에서 차단되지 않는다.
#[derive(Clone)]
struct ParkWake {
  /// 일시정지된 워크 스레드를 웨이크업한다.
  tx: Sender<()>,
}

impl ParkWake {
  /// 워크 스레드가 보유한 수신 엔드 및 대응 핸들을 생성한다.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 절대 일시정지하지 않는 코어용 핸들을 생성한다.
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

/// 대기 스레드에서 일시정지된 로컬 태스크 웨이커를 해제한다.
struct ThreadWake {
  /// `block_on`에서 차단된 스레드.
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

/// 호출 스레드에서 `fut`을 완료할 때까지 드라이빙한다.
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

/// 단일 코어에 대해 스폰된 작업과 로컬 태스크를 `stop` 플래그가 설정될 때까지 비운다.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step`은 먼저 대기 중인 작업을 실행한 후, 슬립 게이트의 전체 배리어 아래
    // 수신함과 로컬 큐를 재조회하고, 그때서야 일시정지를 허용한다.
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

/// `SPAWN_CORE`에서 `!Send` future를 실행하고 결과를 대기한다.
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
    // 두 개의 `Rc<Cell>` 로컬 변수가 이 future를 `!Send`로 만들며, 둘 다
    // 워크 코어에서만 생성 및 사용되고, 절대 호출 스레드에서 사용하지 않는다.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  /// 일시정지된 워크 스레드를 해제하여 루프가 스톱 플래그를 감지하게 한다.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 2차 무작위 선택으로 시뮬레이션 소켓을 분배하고 로드 릴리스를 확인한다.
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

  // 코어 0이 수신자 역할을 수행: 각 소켓은 2차 무작위
  // 정책으로 선택되고, 대상 코어의 방향성 링을 통해 이동한다.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 각 포트는 자기 코어로 향하는 소켓을 비운다.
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

  // 채택된 소켓을 폐기하면 모든 가드가 해제되고 로드 테이블이 제로로 복귀한다.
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

코어 간 통신에는 두 가지 일반적인 접근법이 있다: 하나의 전역 큐를 공유하거나, 각 코어 쌍에 독립 채널을 만들거나. 전역 큐는 전역 동기가 필요하고, 코어가 많을수록 경합이 심해진다. 독립 채널은 경합을 한 쌍의 코어 사이에 제한하지만, `core_cnt²`개 링의 슬롯 메모리가 실제 통신량보다 훨씬 클 수 있다. `hio_mesh`는 독립 채널의 무ロック 특성을 유지하면서도 슬롯 할당을 첫 번째 쓰기 시점으로 지연시킨다: 고정 비용은 `core_cnt²`개 링 헤더와 `core_cnt`개 웨이크업 게이트뿐이며, 실제 비용은 활성 방향성 쌍에 따라 증가한다. 유휴 코어 쌍은 슬롯을 할당하지도, 캐시 라인 경합을 유발하지도 않는다.

슬립 엣지 설계는 양측 비용 비대칭에 최적화되어 있다. 프로듀서는 메시지마다 `light_barrier`와 상태 읽기 각 한 번만 실행하며, `CORE_RUNNING` 또는 `CORE_NOTIFIED`인 대상은 시스템 콜을 트리거하지 않는다. 컨슈머는 각 일시정지 시 `heavy_barrier`를 한 번만 실행하고, 슬립 상태로 진입 후 큐 재조회로 로스트 웨이크업 윈도우를 봉쇄한다. `CORE_SLEEPING`에서 `CORE_PENDING`으로의 클레임만 백엔드 웨이크업을 호출하며, 백엔드가 수락한 후 `CORE_NOTIFIED`를 발행한다. 실패 시 `CORE_SLEEPING`으로 회고하고, 후속 프로듀서의 알림이 이 웨이크업을 재发起한다. `CORE_PENDING`의 진행 중 클레임에 부딪힌 프로듀서는 확정이 될 때까지 대기하므로, 「클레임은 되었지만 절대 전달되지 않았음」을 알림 완료로 오인하는 엣지가 발생하지 않는다. 게이트는 코어별로 독립적인 캐시 라인을 점유하여, 한 프로듀서의 알림이 인접 코어의 슬립 상태를 무효화하지 않는다.

소켓 배치에 2차 무작위 선택을 사용합니다. 매번 두 코어의 릴랙스 카운트만 읽고 더 가벼운 쪽을 선택하며, 전역 잠금도, 모든 코어의 원자 스냅샷도 필요하지 않습니다. `CoreLoadTable`의 카운터는 각자 독립적이고, 선택 결과는 배치 힌트일 뿐 동기화 지점이 아닙니다. 실제 정확성은 `OwnedConnGuard`가 보장하며, 링 만료·취소·클로즈 시 엔벨로프 파기 시점마다 점유가 정확히 한 번 롤백됩니다. 선택기 상태는 포트와 함께 해당 코어에 머물며, `PowerOfTwo`와 `RoundRobin`은 상수 시간, `LeastLoaded`는 선형 스캔입니다.
