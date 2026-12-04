# hio

코어당 단일 스레드로 동작하는 비동기 런타임 파사드. 애플리케이션은 이 crate 하나에만 의존하며, 플랫폼 백엔드는 컴파일 시점에 정적으로 선택됩니다: Linux는 io_uring 또는 epoll, macOS는 kqueue, Windows는 IOCP, 베어메탈은 보드가 제공하는 완료 링을 사용합니다.

패키지명과 라이브러리명은 모두 `hio`입니다. 스케줄링 그룹, 채널 종류 태그, kTLS 변환 등 배선 심볼은 `#[doc(hidden)]`으로 표시됩니다; `DriverCfg`, `PollMode` 등 백엔드 계약은 `hio::r#trait`를 통해 노출되도록 변경되었으며, 공개 표면은 아래 모듈을 기준으로 합니다.

각 계층은 필요에 따라 활성화합니다: 네트워크(TCP/UDP/UDS), 파일, DNS, TLS, HTTP 클라이언트, 시그널, 타이머, 코어 간 스케줄링 및 채널. 글로벌 워크 스틸링도, 코어 간 공유 상태도 없으며, 각 코어는 자체 드라이버, 버퍼 풀, 태스크 큐를 소유하고 코어 간 협업은 메시지 및 웨이크업으로만 이루어집니다.

## 핵심 특징

- 단일 의존성: 앱은 `use hio::...`만 작성하면 되고, 백엔드와 도메인 패키지는 feature에 의해 정적으로 조립되며, 플랫폼 선택은 매 호출에 의존하지 않습니다.
- 코어당 독점: 하나의 `Runtime`이 하나의 코어를 구동하며, 태스크에 `Send`가 요구되지 않고, 드라이버·버퍼 풀·큐 모두 스레드를 넘지 않는다.
- 정적 플랫폼 별칭: `PlatPlatform`, `PlatDriver` 및 `PlatTopo`는 컴파일 시점에 대상 시스템에 바인딩되며, 비즈니스 코드는 이를 기준으로 단형화됩니다; `PlatWake`는 `local_wake`가 반환하는 웨이크 핸들입니다.
- 하드웨어 등급: `RuntimeBuilder`가 프리셋과 하드웨어 탐지를 기반으로 링 깊이, 대기 방식, 블로킹 풀 상한을 추론하며, `Runtime::profile`이 실제로 적용된 값을 보고한다.
- 듀얼 모드 엔트리: `Runtime::block_on`은 수동 구동이며, `#[hio::main]`과 `#[hio::test]`는 컴파일 타임에 단일 코어 또는 대칭 멀티코어(SMP) 엔트리를 조립합니다.
- 직교적 기능: 네트워킹, 파일, DNS, TLS, HTTP, 시그널, 채널, 크로스코어 메시가 각자 게이트되며, 활성화되지 않은 레이어는 의존성 그래프에 포함되지 않는다.
- 베어메탈 페사드: `target_os = "none"`에서 `#![no_std]` + `alloc`으로 컴파일되며, 도메인 타입은 유지하고 호스트 전용 `Runtime`은 제거한다.

## 사용 및 인터페이스

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // 싱글코어 런타임을 구성하고, 이벤트 루프를 현재 스레드에 바인딩한다.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // 태스크에 Send가 불필요하며, Rc, RefCell 등 단일 스레드 상태를 캡처할 수 있다.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### 싱글코어 런타임

`Runtime::new`는 기본 구성으로 빌드하며; 백엔드, 등급 또는 코어 바인딩을 지정해야 할 때는 `RuntimeBuilder`를 사용한다.

- `RuntimeBuilder::new`: 기본값 `Backend::Auto`, `ProfilePreset::Balanced`, 코어 미바인딩.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, `Iocp`; 현재 플랫폼이 지원하지 않는 루프를 지정하면 `build`가 `Unsupported`를 반환한다.
- `preset` / `profile`: 등급 선택 또는 추론된 `HardwareProfile` 직접 설치.
- `pin_cpu` / `pin_li` / `numa_local`: 단일 논리 코어, 코어 그룹 또는 가장 가까운 NUMA 노드에 바인딩.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: 타임휠 틱과 링 기하.
- `build`: `Runtime` 생성; 커널이 거부한 폴링 또는 등록은 폴백되며, `profile`이 실제 값을 보고한다.

`Runtime`이 제공하는 것:

- `block_on`: 현재 스레드에서 future를 구동하며, 진입 동안 활성 드라이버 컨텍스트를 설치한다.
- `spawn` / `spawn_in`: `!Send` 태스크를 로컬 코어의 스케줄링 그룹에 넣고, 대기 가능한 `JoinHandle`을 반환합니다; 스케줄링 그룹과 몫 튜닝 요소는 `hio::rt::tuning`에서 가져와 사용합니다.
- `spawn_blocking`: 블로킹 클로저를 현재 코어의 지연 시작 워커 스레드 풀에 위임한다.
- `set_group_share` / `group_share`: 스케줄링 그룹의 공정 배분을 조정한다.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: 현재 코어의 드라이버, 기능, 등급, 웨이크 핸들을 읽는다.
- `current_driver` / `try_current_driver`: 런타임 내부에서 현재 코어 드라이버를 가져온다.

### 고정 버퍼

`hio::fs`는 백엔드에서 이미 구현된 등록 버퍼 읽기/쓰기를 노출하며, 호출자는 `io_uring` 타입을 명시할 필요가 없습니다:

- `fixed_buf`: 현재 드라이버가 등록 버퍼를 고정하는지 여부; `epoll`, `kqueue`, IOCP는 `false`를 반환하며, 베어메탈은 이 파사드 집합을 제공하지 않습니다.
- `register_buf_li` / `unregister_buf_li`: 연속된 메모리 영역을 고정 버퍼로 등록하며, 등록 기간 동안 이 메모리 영역을 해제하거나 재할당해서는 안 됩니다.

등록 후에는 일반 `read_at` / `write_at`이 버퍼 전체가 특정 등록 슬롯 안에 들어올 때 자동으로 `READ_FIXED` / `WRITE_FIXED`로 전환되며, 슬롯 밖에 있는 버퍼는 계속 일반 경로를 사용합니다. 고정 전송은 여전히 버퍼 소유권을 동반하므로, future가 취소되면 드라이버는 완료될 때까지 버퍼를 보유하고, 따라서 별도의 원시 포인터 인터페이스가 필요하지 않습니다. 등록 실패의 흔한 원인은 커널의 locked-memory 한도이며, 이때 `fixed_buf`는 여전히 `true`이므로 호출자는 `register_buf_li`의 반환값에 따라 계속 등록할지 여부를 결정해야 합니다. `unregister_buf_li`는 `unsafe`입니다: 모든 고정 전송이 완료된 후에만 등록을 해제해야 합니다.

### 멀티코어 및 매크로 엔트리

`run_each`는 각 코어에 바인딩된 `Runtime`을 생성하고, 동일한 클로저를 대칭적으로 실행한 뒤 코어 순서대로 결과를 수집한다.

```rust
use hio_trait::Placement;

// 4개 코어가 각자 자신의 인덱스를 반환한다.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]`과 `#[hio::test]`는 [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md)에서 `macro` feature 아래 재수출됩니다. 기본값은 `mode = "master"`이며; `mode = "each"`인 경우 각 코어가 각각 한 부를 실행하고 0번 코어의 값을 반환합니다.

```rust
use std::io;

// 컴파일 타임에 싱글코어 엔트리를 조립한다.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### 하드웨어 등급

`ProfilePreset`에는 `Balanced`, `Latency`, `Throughput`, `LowMemory`가 있습니다. `Runtime::profile`은 드라이버가 실제로 받아들인 링 깊이, `poll_mode`, `napi`, `page_byte` 등을 반환합니다. 커널에 거부된 요청은 폴백 값으로 표시되며, 요청 값을 사실처럼 기술하지 않습니다.

### 모듈 재수출

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` 및 `hio::tty`는 기능별로 해당 크레이트의 유형을 노출합니다. `hio::rt`는 `Runtime`, `CoreCtx`, `run_each` 및 정적 플랫폼 별명을 제공하며, 그 `tuning` 서브모듈은 스케줄링 그룹, 선점 및 코어 상태 튜닝을 노출합니다. `hio::r#trait`는 `DriverCfg`, `PollMode`, `SetupTier` 등 백엔드 계약을 제공합니다. `hio::time`은 `sleep`, `timeout`, `interval`을 제공합니다. `hio::topo`는 토폴로지 탐색, 사용 가능한 코어 목록 및 코어 바인딩을 제공합니다. `hio::tcp`는 추가로 `listen`, `listen_reused`, `connect`, `connect_host`를 제공합니다. `hio::idle`는 `idle-poll` 기능에서 `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with`, `idle_set_on`을 제공합니다. `hio::dns`는 `tcp` 기능에서 `connect_happy` 및 `connect_happy_with`를 재내보냅니다. `hio::tls`는 `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf`, `ktls_compiled`를 재내보냅니다.

## 기능 게이트

| 기능       | 함께 활성화                      | 추가 기능                                            |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| 기본       | `macro`                         | `Runtime`, 플랫폼 별칭 및 매크로 엔트리              |
| `macro`    | 없음                            | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`   |
| `sync`     | 없음                            | `hio::sync` 단일 코어 동기화 원시                     |
| `mesh`     | 없음                            | `hio::mesh` 크로스 코어 스케줄링                      |
| `chan`     | `hio_chan/rt`                   | `hio::chan` 블로킹 및 비동기 채널                      |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                                |
| `net`      | 백엔드 `net`                    | `hio::net` 소켓 기반                                   |
| `tcp`      | `net`                           | `hio::tcp` TCP 스트림 및 리스닝                        |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` 고밀도 유휴 TCP 배치 리스닝(정상 핫패스 오버헤드 제로) |
| `udp`      | `net`                           | `hio::udp` 데이터그램 및 배치 송수신                   |
| `uds`      | `net`                           | `hio::uds` Unix 도메인 소켓                           |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` 리졸버                                     |
| `fs`       | 백엔드 `fs`                    | `hio::fs` 비동기 파일                                 |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS 스트림                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP 클라이언트                             |
| `req-json` | `req`                           | JSON 요청 본문                                        |
| `signal`   | `hio_signal`, 백엔드 `signal`     | `hio::signal` 시그널 스트림                           |
| `shm`      | `chan`                          | `hio::shm` 공유 메모리                                |
| `watch`    | 백엔드 `watch`                 | `hio::watch` 디렉터리 및 마운트 모니터링             |
| `proc`     | 백엔드 `proc`                  | `hio::proc` 서브프로세스                              |
| `tty`      | 백엔드 `tty`                   | `hio::tty` 터미널 정보                                |
| `ext`      | `fs`, `net` 확장                | 확장 파일 및 소켓 옵션                               |
| `pass`     | `uds`                           | Unix 도메인 디스크립터 전달                          |
| `bare`     | `hio_bare`                      | bare-metal 백엔드                                     |
| `full`     | 전체                            | 전체 조립                                            |

`target_os = "none"`에서는 `bare`, `net`, `fs`, `watch` 슬라이스만 허용한다: 호스트 전용 `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock`은 베어메탈에서 사용 불가하며, 활성화 시 `compile_error!`로 명확한 진단을 제공한다.
