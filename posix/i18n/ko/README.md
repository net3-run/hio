# hio_posix

hio 런타임의 POSIX 공용 기반. Linux와 macOS 백엔드가 공유하는 범용 Unix 기능을 포함한다: 시스템 콜 재시도, 소켓 주소 및 옵션, Unix 도메인 소켓, 파일 시스템 호출, 시그널 매핑. Linux 전용 토폴로지 탐지, 시그널 엔진, 배치 디렉터리 스캔, 프로세스 파생 및 파일 감시는 [hio_linux_sys](https://docs.rs/hio_linux_sys)에서 제공하며, 공유 메모리 매핑과 자식 프로세스 환경 인코딩의 이식 가능한 부분은 이 모듈에 두고, 블로킹 파일 풀과 범용 파일 계약은 [hio_fsblock](https://docs.rs/hio_fsblock)에서 제공한다.

두 시스템 백엔드의 리디 루프는 다르지만, 저레벨 시스템 콜은 거의 동일하다. 이 코드들을 한 곳에 모아 백엔드는 각자의 완료 메커니즘만 유지하고, 커널 적응의 차이는 `cfg` 분기로 집중 표현한다.

## 핵심 특징

- 소켓 주소를 한 번에 인코딩: `SockAddrBuf`는 Linux의 고정 길이 주소와 Darwin의 `sin_len` 접두사를 동시에 지원하여, bind, connect, accept 및 이름 조회에 공용으로 사용한다.
- Unix 도메인 소켓의 3개 사본을 제거: `SockAddrUn`, `bind_fd`, `reclaim_stale`이 파일 경로, Linux 추상 네임스페이스 및 잔류 소켓 탐지를 통합 처리한다.
- 통합 시그널 매핑: POSIX 시그널 번호와 `SignalKind` 간 변환은 한 곳만 유지한다. Linux의 `sigaction` 핸들러, 웨이크업 디스크립터 슬롯 및 프로세스 레벨 레지스트리는 hio_linux_sys가 담당하며, macOS `kqueue`는 자체 설치 및 전달 메커니즘을 유지한다.
- 이식 가능한 공유 메모리: `PosixShm`이 `MAP_SHARED` 매핑, 백업 객체 길이 검증, 디스크립터 인수 및 방출을 통합하고, 생성 방식은 각 백엔드가 제공한다.
- 자식 프로세스 기반: `encode_env_pair` / `build_envp`가 fork 또는 `posix_spawn` 전에 환경 인코딩을 완료하고, `proc_kill`이 표준 시그널 전달을 통합한다.
- 약한 훅 레지스트리: `AuxList`는 [hio_slab](https://docs.rs/hio_slab)의 `WeakHookList`를 활용하여 드레인 훅을 저장하고, 매 라운드에서 생존한 훅을 `Rc`로 승격하여 호출자에게 전달한다. 콜백은 빌로우 종료 후 실행되고 재입력 가능한 루프에서 동작하며, 사신 훅은 동일한 드레인 과정과 함께 제거된다.

## 피처 게이트

| 피처 이름       | 동시 활성화 | 추가 기능                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| 기본 빈 피처   | 없음       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | 없음       | `SockAddrBuf`, `sock_name`, 정수 소켓 옵션, 비차단 구성, 리스닝 유틸리티 및 명시적 `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` 및 `class_for_hint`                                              |
| `udp`        | `net`    | 데이터그램 트래픽 클래스 수신 옵션                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | 없음       | POSIX 열기/동기화/사전 할당/권장/범위 잠금/링크 유틸리티                                |
| `signal`     | 없음       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | 없음       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | 없음       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

비 Unix 타깃은 어떤 모듈도 컴파일하지 않으며, crate는 정상적으로 빌드되어 워크스페이스 전체 슬라이스 검사가 용이하다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직 및 피처 게이트.
- `src/err.rs`: 오류 캡처, 시그널 인터러프트 재시도 및 무효 파라미터 구성.
- `src/aux.rs`: 보조 완료 훅 레지스트리 `AuxList`(내부에 `hio_slab::WeakHookList` 사용) 및 웨이크업 리스트 수거.
- `src/guard.rs`: 원시 디스크립터 유틸리티 `check_raw_fd` 및 `set_cloexec`.
- `src/net.rs`: 소켓 주소, 이름 조회, 정수 옵션 및 송수신 크기 등급.
- `src/uds.rs`: Unix 도메인 소켓 주소, 열기, 바인딩 및 잔여 파일 수거.
- `src/fs.rs`: POSIX 파일 및 디렉터리 시스템 콜 유틸리티.
- `src/signal.rs`: POSIX 시그널 번호와 시그널 종류 매핑. 각 백엔드와 hio_linux_sys에서 공유 사용.
- `src/shm.rs`: `MAP_SHARED` 매핑 및 공유 메모리 디스크립터 인수.
- `src/proc.rs`: 자식 프로세스 환경 인코딩 및 시그널 전달.

## 사용 및 인터페이스

다음 예제는 `net` 피처를 활성화해야 한다:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4와 IPv6 주소를 한 번에 인코딩하여, bind, connect, accept가 동일한 버퍼를 공유.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 시스템 콜이 시그널로 인터럽트되면 재시도하고, 기타 오류는 그대로 반환.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 폐쇄된 디스크립터를 거부하여 -1을 커널에 넘기는 것을 방지.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 소켓 주소

`SockAddrBuf`는 Linux의 고정 길이 주소와 Darwin의 `sin_len` 접두사를 동시에 수용하며, `from_addr`, `as_ptr`, `addr_len`, `to_addr`이 bind, connect, accept 및 이름 조회를 커버한다.

### 시스템 콜 재시도

`retry_eintr`은 `EINTR` 반환 시 클로저를 재실행하고, `retry_eintr_size`는 `isize`를 반환하는 시스템 콜을 처리한다. 기타 오류는 즉시 `IoError`로 반환되며, `interrupted`와 `would_block`은 재시도와 리디 상태를 구별하는 데 사용된다.

### 디스크립터 유틸리티

`check_raw_fd`는 커널에 전달 전에 폐쇄된 디스크립터를 거부하고, `set_cloexec`는 디스크립터를 close-on-exec으로 마킹한다.

### 약한 훅 레지스트리

`AuxList`는 `Weak<dyn AuxDrain>`으로 드레인 훅을 등록하며, `register`로 추가하고, `reclaim_idle`는 용량 기준으로 사신 항목을 제거하며, `has_idle_capacity`는 이벤트 루프가 드레인이 필요한지 판단하는 데 사용된다.
