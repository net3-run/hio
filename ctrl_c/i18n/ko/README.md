# hio_ctrl_c

터미널 UI, 게임 루프 또는 렌더링 프로그램은 일반적으로 프레임 중간에 `.await`를 사용할 수 없으며, 프로세스가 `Ctrl+C`를 수신하면 출력 도중 바로 종료되어 터미널 상태를 제 시간에 복원하지 못합니다.

`hio_ctrl_c`는 [hio](https://crates.io/crates/hio) 런타임에 일회성 시그널 리스너를 설치하여 `Ctrl+C`(및 Unix의 `SIGTERM`)를 코어 간 공유 가능한 무로크 래치에 기록하고, 비즈니스 코드는 각 프레임 종료 후 능동적으로 폴링하면 됩니다.

시그널 인터셉트는 종료 시점만 지연시킬 뿐 종료 요청을 무시하지 않습니다. 시그널 감지 후 호출측에서 터미널 복원, 진행 상태 저장 또는 직접 종료를 결정합니다.

## 사용

데모 코드는 [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)를 참조하세요.

실행 명령: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C 대기 및 결과 보고
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()`는 hio 런타임 내에서 실행되어야 하며, `false` 반환 시 현재 런타임이 없음을 의미합니다. 이 경우 운영체제의 기본 동작은 변경되지 않습니다.

### 프레임 루프에서 폴링

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // 한 프레임 렌더링 후 인터럽트 수신 여부 확인
    if sig.hit() {
      break;
    }
  }
}
```

`hit()`은 acquire 읽기를 한 번만 수행하며 할당이나 락을 사용하지 않아 핫패스에서 매 프레임 호출 가능합니다.

### 코어 간 알림

`flag()`는 기본 `hio::signal::ShutdownFlag`를 반환하며, 복제 비용은 참조 카운트 1개입니다. 다른 실행 코어나 블로킹 스레드에 넘겨 폴링할 수 있습니다.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // 종료 감지가 필요한 다른 코어에 flag 전달
  while !flag.hit() {
    // ...
  }
}
```

### 종료 전 일회성 정리 실행

`watch_with`는 최초 시그널 수신 시 클로저를 호출하며, 터미널 복원, 디스크 플러시 또는 통계 출력에 적합합니다. 반복 시그널은 다시 트리거하지 않습니다.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // 터미널 복원, 진행 상태 저장
  }));
  // 메인 루프
}
```

Unix `SIGTERM`도 동시에 모니터링하려면 `watch_shutdown` 또는 `watch_shutdown_with`를 사용하세요.

## API

### CtrlC

복제 가능한 래치 및 리스너 엔트리포인트.

- `CtrlC::new()`: 유휴 상태의 래치를 생성하며 시그널 핸들러를 설치하지 않습니다.
- `watch()`: 현재 hio 런타임에 `Ctrl+C` 리스너를 설치하고, 설치 성공 여부를 반환합니다.
- `watch_shutdown()`: Unix `SIGTERM`도 추가 모니터링하며, Windows에서는 `Ctrl+C`만 모니터링합니다.
- `hit()`: 래치가 시그널 또는 수동 요청으로 설정되었는지 여부.
- `set()`: 수동 설정. 테스트, 사용자 정의 키 바인딩 또는 다른 종료 소스 전달에 사용할 수 있습니다.
- `flag()`: 기본 `ShutdownFlag`를 복제하여 다른 코어가 폴링할 수 있도록 제공합니다.

`watch` / `watch_shutdown` 호출마다 독립적인 리스너 태스크를 설치하며, 해당 태스크는 현재 런타임에 소속되고 런타임 수명 동안 유지됩니다.

### watch_with와 watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

현재 런타임에 리스너를 설치하고, 최초 시그널 수신 시 `on_signal`을 한 번 실행합니다. 클로저는 시그널 태스크 내에서 실행되며 블로킹할 수 없습니다. 비동기 정리가 필요하면 채널을 통해 비즈니스 태스크를 깨워야 합니다.

`false` 반환은 현재 hio 런타임이 없음을 의미하며 리스너가 설치되지 않았습니다.

## hio::signal과의 관계

래치는 `hio::signal::ShutdownFlag`를 직접 재사용하며, 두 번째 채널이나 락이 없습니다:

- `CtrlC`는 `ShutdownFlag`의 얇은 래퍼일 뿐이며, `watch` 시 현재 런타임 드라이버를 찾는 역할을 담당합니다.
- 시그널 백엔드, 중복 제거 및 코어 간 웨이크업은 `hio::signal`에서 제공하며, 이 크레이트는 전역 상태를 등록하지 않습니다.
- Unix 및 Windows를 지원하며, 다른 대상은 컴파일 타임 오류를 발생시킵니다.
