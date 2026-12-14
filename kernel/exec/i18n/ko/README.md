# hio_exec

hio의 단일 코어 스케줄링 커널. 하나의 OS 스레드가 하나의 실행 코어를 독점하며, 태스크, 레디 큐, 타임 휠, 블로킹 풀 모두 해당 스레기에 속하며, 스케줄링 핫패스에는 락을 걸지 않고 원자 명령도 발행하지 않는다.

상위 레이어에 세 가지를 제공한다: 태스크 생성 및 웨이크, 마감 기한에 따른 태스크 웨이크, 차단 호출을 커널 외부 스레드에 위임하기. 완료 이벤트는 호출자의 드라이버가 전달하므로, 동일한 커널은 실제 플랫폼 드라이버와 순수 메모리 기반 결정적 테스트 백엔드 모두에서 동작할 수 있다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 편향 참조 카운팅: 56바이트 태스크 헤더는 소유자 스레드에서는 일반 카운터를 사용하며, 크로스 코어 클론된 웨이커만 원격 카운터를 사용한다. 로컬 웨이크·클론·해제는 모두 일반 읽기/쓰기다.
- 페이지드 태스크 슬롯: 128~2048 바이트 5단계 크기 클래스를 16 바이트 정렬로 16 KiB 페이지에서 절단하여 할당하고, 각 코어는 유휴 블록을 캐시한다. 파생 및 완료 핫패스에서는 원자 명령을 발행하지 않으며, 주소는 태스크 수명 동안 불변이다. 페이지 블록을 모두 반환하면 페이지를 즉시 전역 할당기에 반납하고, 연속 1 Hz 비트에서 사용되지 않은 크기 클래스의 캐시 블록도 페이지로 환원하여, 유휴 코어가 장기간 메모리를 점유하지 않도록 한다. 정렬 요구가 16 바이트를 초과하는 future는 독립 힙 할당으로 폴백한다.
- 제로 원자 루트 웨이크업: `block_on` 루트 future의 웨이커가 참조 카운터와 웨이크업 비트를 소유자 스레드의 일반 변수에 배치하며, 로컬 웨이크업, 클론, 해제 모두 원자 명령을 발행하지 않는다. 다른 스레드로 클론된 웨이커만 강한 참조로 승격되어 원자 필드를 통해 알림 루프를 전달한다. 코어 간 웨이크업은 무락 훅 슬롯 하나를 통해 발행하며, 매 웨이크업마다 락을 걸지 않는다. 종료 신호 시 먼저 진행 중인 코어 간 신호의 종료를 대기한 후, 남은 로컬 참조를 강한 참조 카운터로 환산하며, 늦게 도착한 웨이커는 마지막으로 해제한 스레기가 회수한다.
- 단일 진입 루프: 실행자는 매 라운드에서 컨텍스트 진입을 단 한 번만 수행하며, 웨이크업 티켓, 타임 어드밴스, 태스크 드라이빙이 동일한 진입 상태를 재사용한다. 타이머가 없는 라운드는 64라운드 비트로 지연 샘플링하여 클록을 회수하고, 유휴 또는 순수 로컬 루프는 매 라운드 클록을 호출하지 않는다.
- 원격 웨이크업 기반 적응형 스핀: 실제로 코어 간 티켓이 유입되거나 루트 future가 원격 웨이크업을 감지한 경우에만 체류 예산이 `SHORT_SPIN_CNT`로 초기화된다. 각 스핀마다 일이 없으면 절반으로 줄인다. 순수 단일 코어 I/O 루프는 커널 대기 전에 제로 스핀을 달성하고, 원격 프로듀서 서지 시 그 직후의 다음 웨이크업을 잡아낸다.
- 태스크 무 참조: 코어 컨텍스트를 통해 파생된 태스크는 컨텍스트 번호, 수신함 포인터, 세대만 기록하며, 생성 및 해제 시 각 한 번씩 참조 카운팅이 줄어든다. 코어 간 티켓은 해당 수신함에 직접 도달하며, 전역 레지스트리를 스캔하지 않는다. 수신함은 세대별로 재사용되며, 만료된 티켓은 송신자에게 반환되므로 늦게 도착한 웨이커는 새로운 컨텍스트에 쓰지 않는다.
- 제로 할당 레디 큐: 2KB 고정 링은 L1 캐시에 상주하며, 최근 웨이크 슬롯 하나와 태스크 헤더 필드를 재사용하는 침습형 오버플로 링드 리스트가 있어 피크가 지나면 큐가 고정 점유로 복귀한다.
- 상수 시간 타이머: 4단계 64슬롯 비트맵 타임휠은 총 4KB를 차지하며, 다음 마감 시각은 비트맵 회전과 끝자리 0 개수 계산으로 한 번에 구하고 빈 슬롯은 모두 건너뜀. 또한 제자리 재장착 및 취소가 가능한 독립적 `TimerSlot`을 제공. `with_tick_ns`로 눈금을 250 µs 또는 500 µs로 변경할 수 있으며, 4단계 64슬롯 구성과 4KB 점유량은 변하지 않고 전체 주기의 표현 가능 시간은 눈금에 따라 짧아짐. 서브눈금 마감 시각은 정밀 나노초 고속 경로를 따르며, 만료되지 않았으면 연결 리스트를 그대로 유지하고, 단계 연쇄 시 만료된 연결 리스트 전체를 일괄 재분배하며 동일 슬롯 내에서는 FIFO 순서 유지. 일괄 취소는 현재 최솟값을 제거한 후 한 번만 재계산하여 개별 재스캔을 방지.
- 지연 벽시계 및 깨어남 후 훅: `now_ns` / `now_ms`는 매 라운드 실행기가 캐시한 단조 시계를 읽고, `wall_clock_us` / `wall_clock_ms`는 지연 보정을 통해 고빈도 `clock_gettime` 시스템 호출을 피함. `register_wake_hook`를 사용하면 연결 풀이나 상태 머신이 세대별로 커널 깨어남 복귀 후의 저오버헤드 콜백을 등록할 수 있음.
- 가중 그룹 스케줄링: 보조 스케줄링 그룹은 최소 스케일링 가상 실행 시간을 기준으로 선택하고, 할당량 환산은 미리 계산한 고정 소수점 역수를 사용하여 곱-덧셈 한 번과 우측 시프트 한 번으로 과금하며 더 이상 정수 나눗셈을 수행하지 않음. 매 폴링은 벽시계 시간 차이에 따라 과금하고, 단일 과금은 협력 슬라이싱을 상한으로 함. 코어 스레드가 운영체제에 의해 선점된 시간은 선점된 그룹에 기록되지 않음. 폴링 내부의 실제 블로킹도 한 슬라이싱만 기록하는데, 이는 이미 코어 전체를 독점했으므로 블로킹 작업은 본래 블로킹 풀로 넘겨야 하기 때문임. 보조 그룹을 전혀 사용하지 않은 코어는 유휴 리셋을 완전히 건너뜀.
- 유휴 메모리 회수: 1 Hz 회수 훅이 루프와 함께 진행하며, 슬롯 테이블, 버퍼 풀 또는 드라이버가 이를 통해 유휴 물리 메모리를 반환할 수 있고, 전용 타이머 태스크가 필요하지 않다. 훅은 세대별 밀집 슬롯 테이블에 저장되며, 등록 해제와 활성 조회는 모두 상수 시간이고, 비트 스냅샷은 동일한 버퍼를 재사용하여 안정적인 실행 시 더 이상 할당하지 않는다. 태스크 슬롯 테이블의 유휴 크기 클래스도 이 비트에 걸려 있으며, 실제로 캐시 블록이 있을 때만 다음 회수 시각을 체류 상한에 포함시킨다.
- 지연 시작 블로킹 풀: 첫 블로킹 태스크에서 작업 스레드를 생성하고, 유휴 타임아웃 후 스레드가 스스로 종료하며, 블로킹 기능을 사용하지 않은 코어에 스레기가 잔존하지 않는다. 결과는 무락 단일 값 채널을 통해 반환되며, 대기 측 폴링 시 락을 거지 않고, 취소와 풀 종료가 모두 명시적인 오류로 환산된다.
- 순서 있는 종료: 실행기는 먼저 루트 웨이크를 닫고, 활동 태스크를 취소하고, 타임 휠을 비우고, 워크 스레드를 조인한 뒤, 마지막으로 드라이버를 해제한다. 늦게 도착한 웨이크는 이미 닫힌 시그널에 도달할 뿐이다.
- `no_std` + `alloc` 이중 트랙: 기본 `std` 특성이 시스템 클록, 블로킹 스레드 풀, 표준 라이브러리 오류 변환을 제공한다. 기본 특성을 해제하면 스케줄링 커널, 타임 휠, 티켓 수신함이 완전히 컴파일되며, 로컬 상태는 단일 통합 슬롯 인터페이스가 담당하고, 베어메탈 플랫폼은 `register_bare_tls_hook`으로 "현재 코어 번호 + 코어별 슬롯 포인터" 콜백을 등록할 수 있으며, 등록하지 않으면 코어 0의 내장 정적 슬롯으로 폴백한다.

## 파일 레이아웃

- `src/lib.rs`: 패키지 수준 개요 및 공개 인터페이스 내보내기.
- `src/task/`: 작업 헤더, 오프셋 참조 카운팅, 상태 머신 및 원시 작업 핸들.
- `src/slab.rs`: 코어별 크기 클래스 작업 슬롯 캐시, 16 KiB 페이지 분할 및 페이지 단위 회수.
- `src/tls.rs`：코어 로컬 상태 통합 슬롯, 호스트 스레드 로컬 및 베어메탈 슬롯 콜백.
- `src/cold_mutex.rs`：콜드 패스 뮤틴뮐: 호스트 `Mutex` 또는 베어메탈 1바이트 스피널락.
- `src/portable.rs`：패닉 수렴, 참조 카운트 오버플로 종료 및 양보 롤백.
- `src/waker.rs`：듀얼 패스 웨이크업 테이블, 빌로 된 웨이커 및 코어 간 티켓 수신함.
- `src/queue/`：리디 링, 오버플로 링크드 리스트, 협력 예산 및 코어 컨텍스트.
- `src/timer/`：타임 휠, 수면 및 타임아웃 프리미티브, 주기적 타이밍 및 리클레임 훅.
- `src/blocking.rs`：필요 시 생성, 유휴 시 종료하는 블로킹 스레드 풀(`std` 전용).
- `src/exec/`：실행기 루프, 시스템 클록 및 종료 순서.
- `src/join.rs`：태스크 조인 핸들 및 결과 확장.
- `src/comb.rs`：제로 어레이션의 `join`, `try_join`, `select` 및 `Either`.
- `src/error.rs`：태스크 실패 원인.
- `examples/exec_loop.rs`：완전한 데모: 파생 태스크, 양보, 타이밍, 블로킹 및 종료 시 정리.

## 사용 및 인터페이스

```rust
//! 결정적 mock 백엔드에서 `Executor`를 구동: 태스크 파생,
//! 협업 양도, sleep/interval/timeout 대기,
//! 블로킹 클로저 제출, 1 Hz 회수 훅 마운트, 실행자 소멸 시
//! 백그라운드 태스크가 취소되는 것을 데모.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// 수신한 회수 비트 횟수를 계수한다.
struct TickHook {
  /// 수신한 비트 수.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// 소유자 future가 폐기되면 플래그를 세팅한다.
struct DropProbe {
  /// 메인 스레드와 공유하는 플래그.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// 데모로 수집한 값.
struct Summary {
  /// 파생 태스크 출력, `JoinResultExt`로 읽음.
  joined: u32,
  /// 자유 엔트리를 통해 파생한 태스크 출력.
  nested: u32,
  /// 제출된 블로킹 클로저 출력.
  offloaded: u32,
  /// 루트 future 수면 중 수신한 회수 비트 수.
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
    // 파생 태스크가 값을 산출하기 전에 세 번 양도.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // 자유 엔트리가 본 스레드가 진입한 컨텍스트를 가리킴.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // 블로킹 클로저가 코어 밖에서 실행되고 루프를 통해 결과를 회신.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // 주기에 비트 하나씩, 동일한 4 KB 타임 휠에서 제공.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // 내부 sleep이 만료 시각을 초과하므로 레이스가 먼저 타임아웃.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // 취소된 태스크는 반환 값이 아닌 취소를 보고.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // 시뮬레이션 클록이 한 구간을 넘으면 1 Hz 훅이 트리거.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // 백그라운드 태스크가 여기서 체류; 실행자를 폐기하면 취소됨.
    // 프로브가 future에 캡처되므로 폴링하지 않은 태스크도 이를 폐기.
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

`Executor<D, C = SystemClock>`은 `std`에서 `ExecutorWithClock<D, C>`의 별칭으로, 하나의 코어 컨텍스트와 하나의 드라이버를 결합한다. 베어메탈에는 시스템 클록이 없으므로 `Executor<D, C>`에서 클록 타입을 명시적으로 지정해야 한다. 단일 범용 구조체가 두 가지 빌드를 모두 담으며, 루프와 종료 순서는 한 번만 작성한다.

- `new`, `with_driver_clock`, `with_clock`: 각각 시스템 클록, 드라이버 자체 클록 또는 임의 클록으로 생성; `new`는 `std`에서만 사용 가능.
- `driver`, `ctx`, `local_wake`, `enter`: 드라이버, 커스 컨텍스트, 루프 웨이크 핸들을 가져오거나 컨텍스트에 진입한다.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: 태스크 파생, 블로킹 클로저 제출, 풀 생성 전 설정; 후 2개는 `std`에만 존재.
- `set_poll_budget`, `poll_budget`: 폴링 예산 설치 또는 읽기; `PollBudget`은 협업 태스크 예산과 유저모드 바쁜 폴링 예산으로 나뉘며, `from_mode`은 `PollMode::BusyPoll`을 50 µs 이하 스핀 윈도우로 매핑하고, 다른 대기 전략은 인터럽트 예산을 유지한다.
- `register_reclaim`, `unregister_reclaim`: 1Hz 회수 훅 추가/제거.
- `block_on`: 루트 future를 구동. 매 라운드에서 먼저 코어 간 티켓을 비우고, 타임 휠과 회수 비트를 어드밴스하며, 한 라운드의 협업 예산을 실행; 단일 코어 패스트패스는 로컬 큐, 대기 티켓 또는 루트 웨이크업에 아직 작업이 있으면 즉시 다음 라운드로 진입하고, 셋 모두 비어 있을 때만 대기한다. 타이머가 없고 드라이버의 `has_dirty_reclaim()`이 false이면 `None`을 전달하여 무한 대기하고, 그렇지 않으면 가장 가까운 만료 시각 기준으로 유한 대기한다. 로컬 빈 큐 판정은 길이 카운터만 읽으며 레디 링을 스캔하지 않는다. 타임 휠에 만료 시각이 없고 회수 훅이 없으며 드라이버가 더티가 아닌 라운드는 클록 읽기를 건너뛰고, 읽기값은 마지막 어드밴스 위치에서 정지한다. 이후 마운트된 상대 만료 시각과 주기 비트는 먼저 클록으로 해당 읽기값을 갱신한 후 절대 시각으로 해석한다. 자체 future 내 재진입은 즉시 오류를 반환한다.
- `Clock`과 `LocalSpawn`을 구현; 해체 시 고정 순서로 시그널 종료, 태스크 취소, 워크 스레드 조인, 드라이버 해제를 수행한다.

`SystemClock`은 `Instant`를 기준으로 하며, 읽기값은 단조 나노초이고 시스템 슬리프 시간을 제외하며, `std`에서만 제공한다. 베어메탈에서는 호출자가 `with_clock`으로 자체 `Clock`을 전달한다.

### 커스 컨텍스트와 태스크

`CoreContext`는 레디 큐, 활동 태스크 테이블, 타임 휠, 크로스 코어 티켓 수신함, 차단 풀을 보유한다.

- `new`, `with_now_ns`: 영 또는 주어진 읽기 값으로 생성.
- `enter`: 가드 해체까지 컨텍스트에 진입; `spawn`으로 태스크 파생.
- `drive_budget`, `drive_until_idle`, `drain_remote`: 한 라운드 협력 예산 실행, 유휴까지 구동, 또는 원격 티켓만 처리.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: 타임라인 어드밴스와 조회; `next_deadline_ns`는 매 마운트, 해제, 어드밴스 시 갱신되는 캐시를 읽으며, 조회 자체는 타임 휠을 빌리지 않는다.
- `next_slab_reclaim_ns`: 태스크 슬롯 유휴 회수의 다음 1 Hz 비트, 캐시 블록이 있을 때만 반환.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`은 `std` 환경에서만 존재합니다.

리디 큐는 `CoreContext::drive_budget`와 `has_queued`에 의해 구동됩니다; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` 및 `clear`는 크레이트 내부 레이아웃 세부 사항입니다. `drive_budget`은 `DriveStat { polled, has_more }`를 반환합니다. `COOP_BUDGET`은 공개된 협력 예산입니다; 링 용량, LIFO 연속 가져오기 상한 및 고정된 형태는 모두 크레이트 내부 레이아웃 상수이며 외부에서 명명되지 않습니다.

`spawn_local`과 `try_spawn_local`은 현재 진입 컨텍스트에 태스크를 파생하고, `yield_now`는 한 번 양도하고 재배치를 FIFO 끝으로 위임한다. `RawTask`는 태스크 레벨 스케줄링, 취소, 웨이크업, 연결을 제공하며, `TaskSched`는 태스크가 지참하는 스케줄러 계약이고, `TaskHdr`는 고정 56바이트 태스크 헤드로, `current_owner_id`는 현재 스레드의 소유자 번호를 반환한다.

`JoinHandle<T>`의 조인 태스크는 완결 알림이 FIFO 끝으로 배치되며 최근 웨이크업 슬롯으로는 배치되지 않는다: 방금 완료한 태스크의 동급 태스크는 보통 동일한 라운드에서 끝나며, 조인 쪽을 먼저 실행하면 다시 블로킹된다. `JoinHandle<T>`는 `Future<Output = ExecResult<T>>`를 구현하고, `std`에서 이 별칭은 `io::Result<T>`이고, 베어메탈에서는 어러레이션 독립의 `hio_trait::IoResult<T>`이다; `is_finished`, `cancel`, `detach`, `abort`를 제공한다. `JoinResultExt`는 결과에 `exec_error`, `is_cancelled`, `is_panicked`, `unwrap_or_cancel`을 제공하여 취소와 패닉을 구분 처리할 수 있다.

### 타이밍

`TimerWheel`은 4단계 비트맵 타임 휠로, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns`가 장착, 취소, 진행 및 조회를 처리합니다; `SLOT_CNT`와 `WHEEL_SPAN`은 크레이트 내부 레이아웃 상수이며, `NS_PER_TICK`은 공개된 기본 틱 단위, `NS_PER_TICK_NZ`는 틱 구성자에 사용되는 `NonZeroU64` 형식입니다; `tick_ns`와 `span_ns`는 실행 중 틱 단위로 사용할 수 있는 최대 기간을 보고합니다. `WHEEL_SPAN`은 항상 틱 단위로 계산됩니다(2²⁴ 비트)므로 `span_ns = WHEEL_SPAN × tick_ns`입니다: 기본 1 ms면 약 4.7시간, 250 µs면 약 70분, 125 µs면 약 35분.

`sleep`과 `sleep_until`는 임베드 `TimerNode`를 가진 `Sleep`을 반환하며, 메모리를 할당하지 않는다. 노드는 첫 폴링 시 인플레이스 초기화되므로, 내부 future가 이미 레디이고 폴링하지 않는 `Timeout`은 만료 시각 설명만 작성하고 노드를 빌드하지 않으며, `node`는 첫 폴링 전 `None`을 반환한다. `timeout`과 `timeout_at`은 `Timeout<F>`를 반환하며, 타임아웃은 `Elapsed`를 보고한다; `interval`은 `Interval`을 반환하고, `tick`은 주기로 어드밴스하여 밀린 비트를 건너뛴다. `Deadline`은 `Instant`(`std` 전용) 또는 나노초 읽기값을 수락한다.

`register_reclaim`, `try_register_reclaim`, `unregister_reclaim`은 컨텍스트 진입 시 1 Hz 리클레임 훅을 관리하며, 주기는 `RECLAIM_INTERVAL_NS`입니다; `TimerStat { fired, reclaimed }`는 한 번의 진행에서 트리거된 노드 수와 실행된 훅 수를 보고합니다. 등록은 호출 시 진입한 컨텍스트 또는 `Executor`/`CoreContext`에 명시된 컨텍스트에 적용되며, 반환되는 `ReclaimId`는 소유 컨텍스트와 세대 정보를 포함한 슬롯 키를 기록하고 `!Send`입니다: 해제는 현재 진입한 컨텍스트와 무관하게 소유 컨텍스트만 조회하며, 소유 컨텍스트가 파괴되면 `false`를 반환합니다.

`WeakReclaim<T>`는 `Rc<T>`를 약 참조로 강등한 뒤 등록하며, 리클레임 틱은 소유자 수명을 연장하지 않는다. 매 틱마다 업그레이드를 한 번만 시도하고, 소유자가 이미 해제된 경우 no-op이 되며 `is_alive`와 `has_reclaim` 모두 `false`를 반환하여 유휴 루프가 무한 정차한다. `new`는 소유자를 래핑하고, `is_alive`는 활성 여부를 직접 확인한다.

### 차단 풀

블로킹 풀은 전체적으로 `std` 특성 아래에 있다. `BlockingPool`은 첫 `spawn` 시에만 첫 작업 스레드를 생성하고, `idle_timeout`을 초과한 스레드는 스스로 종료한다.

- `new(cfg)`、`with_wake(cfg, wake)`: 설정에 따라 풀을 생성하며, 후자는 루프 wake 소스를 포함한다.
- `spawn`: 클로저를 제출하고 `BlockingHandle<R>`를 반환.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: 카운트 관찰 또는 풀 종료.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: 기본 상한 `DEFAULT_MAX_THREAD`, 기본 유휴 `DEFAULT_IDLE_TIMEOUT`; `worker_init`은 각 작업 스레드가 첫 태스크 전에 한 번 실행하는 훅으로, 기본은 no-op이며, 플랫폼은 이를 통해 에너지 효율 코어 바인딩 또는 백그라운드 QoS를 설정할 수 있다.
- `BlockingHandle`은 `Future<Output = io::Result<R>>`를 구현하며, `is_finished`, `cancel`, `abort`를 제공, 핸들 제거 시 태스크가 취소된다.
- `spawn_blocking`과 `try_spawn_blocking`: 현재 진입한 컨텍스트에 클로저를 제출.

### 크로스 코어 웨이크와 오류

`WakeDrainQueue`는 소유자 스레드 측의 티켓 인박스이며, `set_remote_wake`가 루프 wake 소스를 설치한다. `WakeReturn`은 원격 스레드에 전달되는 프로듀서 핸들이다.

코어 간 티켓은 레지스트리나 잠금 없이 태스크 레코드에 있는 수신함 포인터로 직접 전달됩니다; 수신함은 세대별로 재사용되며, 세대가 일치하지 않는 티켓은 원본 송신자에게 그대로 반환되므로 지연된 웨이커가 새 컨텍스트에 기록되지 않습니다; 컨텍스트가 파괴되면 수신함은 해제가 아닌 프로세스 내 재사용 풀로 복귀합니다.

`ExecError`는 태스크 취소, 태스크 패닉, 실행자 부재, 실행자 종료를 구분하며; `std`에서 `std::io::Error`로 변환하고, 베어메탈에서 `hio_trait::IoError`로 변환하며, 구체적인 원인은 원시 시스템 코드 필드에 인코딩하여 `JoinResultExt`는 여전히 취소와 패닉을 구분할 수 있다. `TaskWakeRef`는 8바이트 제로 원자 핸들을 유지하고, `TaskHdr`는 56바이트를 유지하며, 둘 다 컴파일 타임 `assert_size!`로 고정한다.

## 성능 평가 상세

${ ./bench/detail.md }
