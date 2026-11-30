[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio의 단일 코어 스케줄링 커널. 하나의 OS 스레드가 하나의 실행 코어를 독점하며, 태스크·레디 큐·타임 휠·차단 풀은 모두 해당 스레드에 속한다. 스케줄링 핫패스는 잠금도 걸지 않고 원자 명령도 발행하지 않는다.

상위 레이어에 세 가지를 제공한다: 태스크 생성 및 웨이크, 마감 기한에 따른 태스크 웨이크, 차단 호출을 커널 외부 스레드에 위임하기. 완료 이벤트는 호출자의 드라이버가 전달하므로, 동일한 커널은 실제 플랫폼 드라이버와 순수 메모리 기반 결정적 테스트 백엔드 모두에서 동작할 수 있다.

## 핵심 특징

- 편향 참조 카운팅: 56바이트 태스크 헤더는 소유자 스레드에서는 일반 카운터를 사용하며, 크로스 코어 클론된 웨이커만 원격 카운터를 사용한다. 로컬 웨이크·클론·해제는 모두 일반 읽기/쓰기다.
- 태스크는 참조를 보유하지 않음: 커스 컨텍스트에서 파생된 태스크는 소속 스레드와 컨텍스트 번호만 기록하며, 생성과 해제 시 각각 참조 카운팅을 한 번씩 줄인다. 수신함은 티켓이 재귀환할 때 번호로 조회한다.
- 제로 할당 레디 큐: 2KB 고정 링은 L1 캐시에 상주하며, 최근 웨이크 슬롯 하나와 태스크 헤더 필드를 재사용하는 침습형 오버플로 링드 리스트가 있어 피크가 지나면 큐가 고정 점유로 복귀한다.
- 상수 시간 타이밍: 4단계 64슬롯 비트맵 타임 휠이 총 4KB를 차지하며, 다음 마감 기한은 비트맵 회전과 테일 제로 카운트로 한 번에 구하고 빈 슬롯은 모두 건너뜀.
- 유휴 메모리 회수: 1Hz 회수 훅이 루프와 함께 진행되며, 슬롯 테이블·버퍼 풀·드라이버가 이를 통해 유휴 물리 메모리를 반환할 수 있고 전용 타이머 태스크가 필요 없다.
- 지연 시작 차단 풀: 첫 차단 태스크에서야 워크 스레드를 생성하고, 유휴 시간 초과 후 스레드는 스스로 종료하며, 차단 기능을 사용하지 않은 코어에는 스레드가 잔류하지 않는다.
- 순서 있는 종료: 실행기는 먼저 루트 웨이크를 닫고, 활동 태스크를 취소하고, 타임 휠을 비우고, 워크 스레드를 조인한 뒤, 마지막으로 드라이버를 해제한다. 늦게 도착한 웨이크는 이미 닫힌 시그널에 도달할 뿐이다.

## 파일 레이아웃

| 파일                    | 내용                                                             |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | 패키지 수준 개요 및 공개 인터페이스 내보내기.                    |
| `src/task.rs`           | 태스크 헤더, 편향 참조 카운팅, 상태 머신 및 원시 태스크 핸들.    |
| `src/waker.rs`          | 듀얼 패스 웨이크 테이블, 참조 웨이커 및 크로스 코어 티켓 수신함. |
| `src/queue.rs`          | 레디 링, 오버플로 링드 리스트, 협력 예산 및 커스 컨텍스트.       |
| `src/timer.rs`          | 타임 휠, 수면 및 타임아웃 원시, 주기적 타이밍 및 회수 훅.        |
| `src/blocking.rs`       | 필요 시 생성, 유휴 종료 차단 스레드 풀.                          |
| `src/exec.rs`           | 실행기 루프, 시스템 시계 및 종료 순서.                           |
| `src/join.rs`           | 태스크 조인 핸들과 결과 확장.                                    |
| `src/error.rs`          | 태스크 실패 원인.                                                |
| `examples/exec_loop.rs` | 완전한 데모: 태스크 파생, 양보, 타이밍, 차단 및 종료 시 정리.    |

## 사용 및 인터페이스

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

완전한 데모는 `examples/exec_loop.rs`에서 확인 가능하며, 결정적 테스트 백엔드에서 실행된다.

## 인터페이스

### 실행기

`Executor<D, C = SystemClock>`는 하나의 커스 컨텍스트와 하나의 드라이버를 바인딩한다.

- `new`, `with_driver_clock`, `with_clock`: 각각 시스템 시계, 드라이버 자체 시계 또는 임의의 시계로 생성한다.
- `driver`, `ctx`, `local_wake`, `enter`: 드라이버, 커스 컨텍스트, 루프 웨이크 핸들을 가져오거나 컨텍스트에 진입한다.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: 태스크 파생, 차단 클로저 제출, 풀 생성 전 설정 지정.
- `register_reclaim`, `unregister_reclaim`: 1Hz 회수 훅 추가/제거.
- `block_on`: 루트 future를 구동합니다. 각 라운드에서 먼저 코어 간 티켓을 비우고, 타임 휠과 콜렉션 비트를 전진시키며, 협동 예산을 한 라운드 실행합니다; 단일 코어 빠른 경로에서는 로컬 큐, 대기 티켓 또는 루트 웨이크업에 아직 작업이 남아 있으면 바로 다음 라운드로 진행하고, 세 가지가 모두 비어 있을 때만 대기합니다. 타이머가 없고 드라이버의 `has_dirty_reclaim()`가 false인 경우 `None`을 전달하여 무한 대기하며, 그렇지 않으면 가장 가까운 만료 시점에 따라 유한 대기합니다. 로컬 빈 큐 판정은 길이 카운트만 읽으며 레디 링을 스캔하지 않습니다. 자신이 구동 중인 future 내에서 재진입하면 즉시 오류가 발생합니다.
- `Clock`과 `LocalSpawn`을 구현; 해체 시 고정 순서로 시그널 종료, 태스크 취소, 워크 스레드 조인, 드라이버 해제를 수행한다.

`SystemClock`은 `Instant`를 기원으로 삼으며, 읽기 값은 단조 나노초이고 시스템 수면 시간을 배제한다.

### 커스 컨텍스트와 태스크

`CoreContext`는 레디 큐, 활동 태스크 테이블, 타임 휠, 크로스 코어 티켓 수신함, 차단 풀을 보유한다.

- `new`, `with_now_ns`: 영 또는 주어진 읽기 값으로 생성.
- `enter`: 가드 해체까지 컨텍스트에 진입; `spawn`으로 태스크 파생.
- `drive_budget`, `drive_until_idle`, `drain_remote`: 한 라운드 협력 예산 실행, 유휴까지 구동, 또는 원격 티켓만 처리.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: 타임라인 진행 및 조회.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue`는 제로 할당 레디 큐로 `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` 및 길이 조회를 제공; `drive_budget`은 `DriveStat { polled, has_more }`를 반환. 고정 형상은 상수 `L1_RING_CAP`, `LIFO_STREAK_MAX`, `COOP_BUDGET`으로 기술된다.

`spawn_local`과 `try_spawn_local`은 현재 진입한 컨텍스트에 태스크를 파생하고, `yield_now`는 한 번 양보한 뒤 재배치를 FIFO 측에 위임한다. `RawTask`와 `LocalWakeHandle`은 태스크 수준 스케줄링, 취소, 웨이크, 조인을 제공한다. `TaskSched`는 태스크가 지니는 스케줄러 계약이고, `TaskHdr`는 고정 56바이트 태스크 헤더이며, `current_owner_id`는 현재 스레드의 소유자 번호를 반환한다.

`JoinHandle<T>`는 `Future<Output = io::Result<T>>`를 구현하며, `is_finished`, `cancel`, `detach`, `abort`를 제공한다. `JoinResultExt`는 결과에 `exec_error`, `is_cancelled`, `is_panicked`, `unwrap_or_cancel`을 제공하여 취소와 패닉을 구분 처리할 수 있게 한다.

### 타이밍

`TimerWheel`은 4단계 비트맵 타임 휠로, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns`가 마운트·해제·진행·조회를 커버; `TOTAL_SLOT`, `WHEEL_SPAN`, `NS_PER_TICK`은 고정 스킴을 기술한다.

`sleep`과 `sleep_until`은 내장 `TimerNode`를 지닌 `Sleep`을 반환하며 메모리를 할당하지 않음; `timeout`과 `timeout_at`은 `Timeout<F>`를 반환하고 타임아웃 시 `Elapsed`를 보고; `interval`은 `Interval`을 반환하고, `tick`은 주기에 따라 진행하며 체류한 비트를 건너뜀. `Deadline`은 `Instant` 또는 나노초 읽기 값을 수용한다.

`register_reclaim`, `try_register_reclaim`, `unregister_reclaim`은 컨텍스트 진입 시의 1Hz 회수 훅을 관리하며, 주기는 `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }`는 한 번의 진행에서 트리거된 노드 수와 실행된 훅 수를 보고한다.

### 차단 풀

`BlockingPool`은 첫 `spawn`에서야 첫 번째 워크 스레드를 생성하고, `idle_timeout`을 초과한 유휴 스레드는 스스로 종료한다.

- `new`, `with_wake`: 루프 웨이크 소스를 포함하거나 포함하지 않고 생성.
- `spawn`: 클로저를 제출하고 `BlockingHandle<R>`를 반환.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: 카운트 관찰 또는 풀 종료.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: 기본 상한 `DEFAULT_MAX_THREAD`, 기본 유휴 `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle`은 `Future<Output = io::Result<R>>`를 구현하며, `is_finished`, `cancel`, `abort`를 제공, 핸들 제거 시 태스크가 취소된다.
- `spawn_blocking`과 `try_spawn_blocking`: 현재 진입한 컨텍스트에 클로저를 제출.

### 크로스 코어 웨이크와 오류

`WakeDrainQueue`는 소유자 스레드 측 티켓 수신함으로, `set_remote_wake`가 루프 웨이크 소스를 설치; `WakeReturn`은 원격 스레드에 전달하는 프로듀서 핸들; `WakerRef`는 참조 카운트를 늘리지 않는 참조 웨이커.

각 커스 컨텍스트의 수신함은 소유자 스레드와 컨텍스트 번호로 샤드 등록부에 등록되며, 태스크가 티켓을 회귀할 때 번호로 프로듀서 핸들을 조회한다. 수신함이 종료될 때만 등록을 해제하고, 늦게 도착한 티켓은 송신자가 현장에서 해제한다.

`ExecError`는 태스크 취소, 태스크 패닉, 실행기 부재, 실행기 종료를 구분하며, `std::io::Error`로 변환할 수 있다.
