[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio의 크로스 플랫폼 프로세스 시그널 감시, 핫리로드 및 그레이스풀 종료 라이브러리.

저층의 서로 다른 운영체제는 `hio_trait::SignalDriver`를 통해 통일된 시그널 계약을 외부에 제공한다. 이 위에 `hio_signal`은 플랫폼 차이를 추상화하여 영속 다중 시그널 스트림, 일회성 비동기 대기, 통일 서비스 제어 흐름 `Control`, 스레드 간 lock-free 리로드 및 종료 플래그, 그리고 동기 암무 콜백 리스너를 제공한다.

리로드와 종료는 계약층에서 두 개의 상호 배타적 시그널 집합이다: Unix는 `SIGHUP`으로 리로드를, Windows는 콘솔 종료 이벤트로 종료를 처리한다. 데몬은 창 닫기를 핫리로드로 오인하지 않으며, 한그업(hangup)을 종료로 오인하지도 않는다.

`watch_with`, `ShutdownFlag::watch` 또는 `ReloadFlag::watch`를 호출하면 반환 전에 동기적으로 OS 시그널 핸들러 등록이 완료된다. 시그널이 반환 직후 도착하더라도 백엔드가 핸들 큐에 넣어 처리하므로, 비동기 태스크의 첫 스케줄링 전 윈도우 기간에 유실되지 않는다.

## 설계 요점

- 플랫폼 조건 컴파일 제로: 패키지 안에 `#[cfg]`를 포함하지 않고, `SignalDriver`와 `SignalSet`을 기준으로 통일하여 작성한다.
- 연속 대기 시 시그널 유실 없음: `Signal`은 수명 주기 동안 구독한 시그널을 지속적으로 래칭하며, 두 `recv` 사이에서 도착한 이벤트는 다음 대기에서 즉시 반환된다.
- 통일 제어 흐름: `Control`은 `recv` 한 번으로 리로드와 종료 시그널을 동시에 수신하고, 시그널 범주에 따라 `ControlEvent`로 파싱한다; 동일한 시그널이 두 집합에 동시에 포함되면 리로드로 처리한다.
- 스레드 간 lock-free 폴링: `ShutdownFlag`는 1바이트 원자 상태로 종료 여부 및 구체적 `SignalKind`를 기록하고, `ReloadFlag`는 단조 증가 에포크를 사용하여 여러 스레드가 각자 커서를 유지하여 리로드를 확인한다.
- 동기 암무로 경쟁 상태 방지: 백엔드 리스너 열기가 태스크 스폰보다 먼저 실행된다; 현재 스레드가 `hio_exec` 실행기를 실행하지 않으면 즉시 핸들을 해제하고 `SignalError::NoRuntime`을 반환한다.

## 파일 구조

| 파일                | 내용                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | 패키지 레벨 개요 및 공개 심볼 내보내기.                                             |
| `src/error.rs`      | `SignalError` 오류 정의 및 `io::Error` 변환.                                        |
| `src/signal.rs`     | 영속 시그널 스트림 `Signal`, 일회성 비동기 대기 및 통일 제어 흐름 `Control`.        |
| `src/flag.rs`       | 종료 플래그 `ShutdownFlag`, 리로드 에포크 `ReloadFlag`, 태스크 가드 `SignalWatch` 및 콜백 리스너. |
| `examples/watch.rs` | 시뮬레이션 백엔드에서 통일 제어 흐름, 리로드 에포크 폴링 및 종료 플래그 데모.       |

## 사용 및 인터페이스

```rust
//! 결정적 시뮬레이션 백엔드에서 통일 서비스 제어 흐름 실행: 단일 [`Control`] 핸들로 리로드 및 종료 이벤트를 분배,
//! [`ReloadFlag`]로 스레드 간 리로드 에포크를 추적하고, [`ShutdownFlag`]로 종료 시그널을 기록한다.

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

/// 폴링 스레드가 리로드 시그널을 대기하는 타임아웃 상한.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // 두 플래그 모두 공유 원자 상태이며, 워커 스레드는 독립 커서로 리로드 에포크를 폴링하고, 실행기는
  // 리스너 핸들을 계속 보유한다; 스레드 시작 전에 초기 에포크를 읽어 늦게 시작한 스레드가 첫 리로드를 놓치지 않도록 한다.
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

  // 단일 컨트롤 핸들이 두 가지 시그널을 동시에 처리: 리로드 수신 시 계속 실행, 종료 수신 시 탈출.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // 시그널 등록은 첫 await 전에 동기적으로 완료되며, 반환 직후 도착한 시그널은 백엔드가 큐에 넣어 유실되지 않는다.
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

  // 시그널을 하나씩 주입하고 두 주입 사이에서 실행기를 구동하여 각 전송이 개별적으로 관찰되도록 보장.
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

데모는 결정적 시뮬레이션 백엔드에서 실행되며, 출력 형식은 `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`과 같다. `polled`은 폴링 스레드가 관찰한 에포크로, 더 오래 대기해야 두 번째 리로드를 확인할 수 있으므로 `Some(1)` 또는 `Some(2)`일 수 있다.

## 인터페이스

### 영속 시그널 스트림

`Signal<D>`는 `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, `close`를 제공한다.

- `open`은 집합이 비어 있지 않고 모든 시그널이 현재 백엔드에서 지원되는지 엄격하게 검증하며, 그렇지 않으면 각각 `SignalError::EmptySet` 또는 `SignalError::Unsupported`를 반환한다.
- `open_supported`는 요청 집합과 백엔드 기능을 교집합으로 계산하며, 교집합이 비어 있으면 `SignalError::Unsupported`를 반환한다; `shutdown`은 `SignalSet::TERM`에, `shutdown_all`은 `SignalSet::SHUTDOWN`에, `reload`은 `SignalSet::RELOAD`에 대응한다.

### 일회성 비동기 대기

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, `reload`은 단일 `await` 기간 동안 핸들을 암무하고 반환 또는 취소 시 해제한다. `wait_any`는 입력 집합을 엄격하게 검증하고, 나머지 편의 함수는 현재 플랫폼에서 지원되는 부분집합으로 자동 필터링한다.

### 통일 서비스 제어 흐름

`Control<D>`는 리로드 집합 하나와 종료 집합 하나를 동일한 리스너 핸들에 결합한다.

- `open`은 기본 조합을 사용한다: `SignalSet::SHUTDOWN` 종료, `SignalSet::RELOAD` 리로드.
- `with_set`은 사용자 정의 두 집합을 받는다; 합집합이 비어 있으면 `SignalError::EmptySet`, 백엔드가 하나도 지원하지 않으면 `SignalError::Unsupported`를 반환한다.
- `set`은 실제로 암무된 시그널 집합을 반환한다.
- `recv`는 다음 이벤트를 대기하고 `ControlEvent::Reload` 또는 `ControlEvent::Shutdown(SignalKind)`를 반환한다. 집합 사이에 교집합이 있으면 해당 시그널은 `Reload`로 처리되므로, 사용자 정의 집합은 서로 교차하지 않도록 유지해야 하며, 그렇지 않으면 종료 시그널이 리로드로 격하된다.
- 동일한 핸들은 동시에 `recv` 하나만 진행 중이어야 하며, 드라이버 계약은 각 핸들에 워커(워케업) 하나만 등록한다.
- `close`는 리스너 핸들을 해제한다.

### 스레드 간 종료 및 리로드 플래그

`ShutdownFlag`는 `new`, `hit`, `kind`, `set`, `set_kind`, `reset` 및 현재 실행기에 바인딩된 `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`을 제공한다.

`ReloadFlag`는 단조 에포크 카운터로, `new`, `epoch`, `trigger`, `changed`, `watch`, `watch_set`을 제공한다. `changed(&mut seen)`은 에포크가 전진할 때 커서를 업데이트하고 `true`를 반환한다; 여러 스레드가 각자 커서를 보유하면 동일한 리로드를 독립적으로 관찰할 수 있으며, 두 폴링 사이에 도착한 다중 리로드는 한 번의 관찰로 병합되지만 에포크 값은 유실되지 않는다.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, `watch_control_with`는 `SignalWatch`를 반환한다. `watch_control_with`는 `ControlEvent`에 따라 콜백하며, 동기적으로 `Control`을 열어 이벤트를 하나씩 전파하는 것과 동등하다. `SignalWatch`는 소멸 시 태스크를 분리하고 리스너를 유지하며, `cancel`, `abort`, `is_finished`를 호출하여 능동적으로 해제하고 상태를 조회할 수 있다.

### 오류

`SignalError`는 네 가지 상태를 구분한다: `Io`는 저층 시스템 오류를 투명하게 전달하고, `EmptySet`은 빈 시그널 집합을 나타내며, `Unsupported`는 백엔드가 요청 시그널을 지원하지 않음을 나타내고, `NoRuntime`은 현재 스레드가 `hio_exec` 실행 컨텍스트에 진입하지 않았음을 나타내며, `From<SignalError> for io::Error`를 구현한다.
