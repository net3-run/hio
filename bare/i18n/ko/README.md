# hio_bare

hio의 bare-metal 및 unikernel 백엔드입니다. 보드 레벨 코드에서 제공하는 `BarePlatHook`으로 OS 시스템 콜을 대체합니다: 단일 증가 클록, `sevl`/`wfe` 단기 대기, `wfi` 장기 수면 및 코어 간 인터럽트, 그리고 두 개의 블록 디바이스와 NIC 완료 링입니다. 볼륨 열거, 마운트 감시, 공유 메모리, 태스크 격리, 콘솔 및 신호와 같은 도메인 기능은 플러가블한 도메인 훅을 통해 연결되며, 모든 디바이스를 동일한 인터페이스에 억지로 포함시킬 필요가 없습니다.

드라이버는 `core`와 `alloc`만 의존하며, `target_os = "none"`에서 직접 컴파일할 수 있습니다. 제출은 여전히 루프 스레드가 담당합니다: 런타임이 제출 큐에서 디스크립터를 가져와 디바이스를 프로그래밍하고, 디바이스 완료 후 훅의 완료 링에 `BareDoneItem`을回填합니다. 훅은 할당 없이 블로킹 잠금 없는 인터럽트 측 작업만 수행합니다. 도메인 훅은 소유 코어에서 동기적으로 실행되며, 보드 레벨 잠금을 잠시 보유할 수 있지만 블로킹이나 슬립은 불가합니다.

## 핵심 특징

- 제출 링 두 개와 완료 링 두 개: 블록 디바이스와 네트워크 요청을 각각 큐에 넣고, 보드 레벨 코드가 큐별 디스크립터를 가져오며, 인터럽트 측이 슬롯 키별 완료를回填합니다.
- 필요 기반 슬롯 테이블 확장: 드라이버 시작 시 슬롯을 예약하지 않고, 최초 작성 시 페이지 단위로 `sq_cap` 한도까지 용량을 늘립니다. 슬롯 주소는 디스크립터 전체 생명주기 동안 안정적으로 유지됩니다.
- 세대 번호 재사용 방지: 슬롯 해제 시 세대 번호를 증분하고, 태스크 취소 후 지연된 완료는 세대 번호 불일치로 스탈 완료로 집계되어 재사용 슬롯에 오인되지 않습니다.
- 로스 제로 웨이크업: 슬립 전에 동일한 임계 구역에서 웨이크업 세대 번호와 완료 카운트를 검증하고, 짧은 대기에는 `sevl`/`wfe`를, 긴 대기에는 `wfi`와 코어 간 인터럽트를 사용합니다.
- 직교 기능: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal`이 각각 독립적이며, 기본값은 모두 비활성이고 `aarch64-unknown-none`과 `x86_64-unknown-none`으로 자유 조합 컴파일이 가능합니다.
- 플러거블 도메인 훅: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook`은 `BareDriver::set_*_hook`을 통해 마운트됩니다. 훅이 없으면 해당 기능은 `Unsupported`를 반환하며, `cap()`도 그에 따라 해당 기능을 비활성화합니다.
- 핸들 소유자 검증: 마운트 모니터링 및 시그널 모니터링 핸들은 소유자 식별자를 포함하며, 다른 드라이버에 전달하면 `InvalidInput`을 반환하여 관련 없는 슬롯을 오작동하지 않습니다.
- 표준 라이브러리 의존성 없음: 드라이버 내부 오류는 수작업으로 `Display`를 구현하여 `hio_trait::IoError`로 변환하고, 디바이스의 원시 상태 코드를 보존합니다. 도메인 훅은 `IoResult`를 직접 반환하며, 공개 인터페이스에서는 내부 오류 enum을 노출하지 않습니다.

## 파일 구성

| 파일                     | 내용                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | 모듈 내보내기 및 공개 인터페이스.                                    |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` 및 포터러블 `BareNullHook`.          |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` 및 슬롯 테이블. |
| `src/future.rs`          | 완료 대기 운영 태스크: 상태, 고정 길이 결과, 읽기 버퍼 및 쓰기 버퍼.  |
| `src/error.rs`           | 내부 오류 분류 및 완료 상태 디코딩.                                  |
| `src/event_queue.rs`     | 마운트, 디렉터리, 콘솔 공유 이벤트 큐.                               |
| `src/op.rs`              | 디스크립터 오퍼코드, 옵션 비트 및 완료 플래그 비트.                  |
| `src/fs.rs`              | `FsDriver` 구현 및 `BareFile`.                                      |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` 구현: 배치 디렉터리 및 볼륨 정보.                  |
| `src/net.rs`             | `NetDriver` 구현, `BareSock`, `BareUnboundSock` 및 `BareBufPool`.   |
| `src/watch.rs`           | `WatchDriver` 구현, `BareDirWatch` 및 디렉터리 이벤트 큐.           |
| `src/mount.rs`           | `MountWatchDriver` 구현, `BareMountWatch` 및 핫플러그 이벤트 큐.    |
| `src/shm.rs`             | `ShmDriver` 구현 및 `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` 구현 및 종료 상태 조회.                            |
| `src/tty.rs`             | `TtyDriver` 구현, `BareRawGuard` 및 콘솔 이벤트 큐.                 |
| `src/signal.rs`          | `SignalDriver` 구현, `BareSignal` 및 인터럽트 비트맵 전달.          |
| `tests/bare_sim.rs`      | 결정적 시뮬레이션: 완료 인젝션, 코어 간 인터럽트, 타임아웃 및 취소.  |
| `tests/bare_ext_sim.rs`  | 도메인 훅 시뮬레이션: 볼륨 열거, 마운트, 공유 페이지, 태스크, 콘솔 및 시그널. |

## 사용 및 인터페이스

보드 레벨 코드가 먼저 훅을 구현한 후, 드라이버를 루프 스레드에 전달합니다:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// 보드 레벨 훅 스캐폴드: 각 메서드가 해당 하드웨어를 읽거나 구동합니다.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // 보드 레벨 타이머 읽기
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev 트리거
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // 웨이크업 세대 번호 재검증 후 wfi 또는 hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // 코어 간 인터럽트 트리거
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 대기 블록 완료를 out_li로 이동
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 대기 네트워크 완료를 out_li로 이동
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // 루프 스레드가 먼저 스테이징 디스크립터를 플러시하고, 그것으로 디바이스를 프로그래밍한 후, 완료 또는 크로스 코어 웨이크업을 기다립니다.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n]으로 블록 디바이스를 프로그래밍합니다.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook`은 `Arc<dyn BarePlatHook>`을 수락하며, 보드 레벨 코드가 인터럽트 인젝션에 동일한 훅 핸들을 보존할 수 있고, 루프 스레드는 `Rc<BareDriver>`를 계속 보유합니다.

### 드라이버

- `new` / `new_on`: `DriverCfg`로 드라이버와 웨이크업 핸들을 생성하며, 로직 프로세서는 기본값이 0입니다.
- `with_shared_hook`: 공유 훅으로 드라이버를 생성하여 보드 측에서 인터럽트 진입점을 보존하기 용이합니다.
- `now_ns`: 보드 레벨 단조 시계를 읽으며, 동시에 `Clock`을 충족합니다.
- `flush_submit`: 스테이징 디스크립터를 가용한 제출 큐로 이동; `submit_all`이 거짓이면 매 회 최대 32개만 이동합니다.
- `drain_blk_submit_li` / `drain_net_submit_li`: 디바이스 카테고리별 디스크립터를 추출하여, 쓰인 개수를 반환합니다.
- `submit_wait`: 먼저 제출한 후 완료 링 두 개를 드레인; 완료 없으면 타임아웃에 따라 짧은 대기 또는 `wfi`로 전환, 코어 간 인터럽트로 웨이크업되면 0을 반환합니다.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: 인-플라이트 슬롯, 스탈 완료, 회수 완료, 스테이징 디스크립터 및 제출 대기 디스크립터 카운트.
- `local_wake`: 현재 루프를 가리키는 `BareWake`를 반환합니다.

### 플랫폼 및 토폴로지

- `BarePlatform<H>`은 `Platform`을 구현합니다: `probe_topo`는 단일 코어 `BareTopo`를 반환하고, `new_driver`은 `H::default()`로 훅을 구성합니다; 런타임 매개변수가 필요한 보드는 `BareDriver::new_on`을 직접 사용합니다.
- `BareTopo::with_core_cnt`은 동일 성능 코어를 구성하고, `with_cpu_li`은 보드가 자체 제공한 프로세서 테이블을 수락합니다; `pin_current`은 현재 코어를 기록하고, `pin_verify`은 기록을 대조합니다.
- `BareWake`은 `RemoteWake`를 구현합니다: `wake`는 웨이크업 세대 번호를 증분하고 코어 간 인터럽트를 트리거하며, `wake_from_core`은 소스 코어가 소유 코어일 경우 `sev`로 대체합니다.

### 파일 시스템

`fs`를 활성화하면 `FsDriver`를 구현하며, 핸들 타입은 `BareFile`이고 `Cap::direct_io`가 참입니다.

- 열기, 읽기, 쓰기, 동기화, 길이 조정, 사전할당, 접근 제안 및 닫기는 모두 블록 제출 큐를 거치며, 버퍼와 경로는 완료 전까지 태스크가 보유합니다.
- `file_stat`과 `fs_stat`은 디바이스가 반환한 `FileStat`를 슬롯 결과 버퍼에서 복사합니다; 결과 버퍼는 고정 128바이트입니다.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` 및 `fs_sync_dir`은 상태만回填합니다.
- `fs_read_dir`은 `Unsupported`를 반환합니다: 디렉터리 레코드에는 가변 길이 파일명이 포함되어 고정 길이 디스크립터 ABI로 표현할 수 없으며, 보드는 자체 레코드 포맷이 필요합니다.

### 네트워크

`net`을 활성화하면 `NetDriver`를 구현합니다.

- `sock_open`은 소켓 번호를 분배하고 네트워크 제출 큐에 제어 디스크립터를 제출하며, 옵션 비트는 `op` 모듈 참조; `sock_adopt`은 미바인드 핸들을 루프 소유 `BareSock`으로 변환합니다.
- `buf_pool_new`은 `BareBufPool`을 반환하여 청크 수와 청크당 바이트 수를 기록합니다; 청크 수 또는 청크당 바이트 수가 0이면 거부합니다. `ManagedBuf`은 `Vec<u8>`입니다.
- `sock_close`은 네트워크 완료 링을 거치며, 완료 후 핸들을 반환합니다.

### 모니터링

`watch`를 활성화하면 `WatchDriver`를 구현합니다.

- `dir_watch_open`은 경로와 필터 비트를 저장하고, 빈 필터를 거부합니다; 보드가 루프 스레드에서 디렉터리 변경을 가져온 후 `inject_dir_event`를 호출하면, 드라이버가 이벤트를 래치하고 해당 태스크를 웨이크업합니다.
- 모니터링 핸들 소멸 시 자체 이벤트와 웨이터를 제거하며, 명시적 `dir_watch_close` 없이도 잔존하지 않습니다.
- `dir_watch_next`은 해당 모니터링의 모든 이벤트를 한 번에 가져옵니다; 태스크 취소 시 웨이터만 제거하고 이벤트는 잔존하지 않습니다.
- `dir_watch_close`은 멱등하며, 닫힌 후의 이벤트는 폐기되고 후속 대기는 `Closed`를 반환합니다.
- `proc_wait_exit`과 `raw_fd_wait`은 네트워크 완료 링을 거치며, 각각 종료 상태와 레디 플래그를 디코딩합니다; `proc`이 동시에 활성화되고 훅이 마운트되어 있으면, `proc_wait_exit`이 먼저 `BareProcHook::wait_exit`을 물으며, 훅이 `Unsupported`를 반환하면 완료 링으로 폴백합니다.

### 도메인 훅

도메인 훅은 모두 `&'static dyn` 형태로 드라이버 내에 저장되며, `set_*_hook`으로 마운트됩니다. 마운트되지 않은 훅은 해당 호출이 `Unsupported`를 반환하게 하며, `IoDriver::cap()`은 해당 비트를 지웁니다. `CAP` 상수는 여전히 컴파일 타임 특성을 반영합니다.

- `BareBlkVolumeHook`(`fs`/`watch`): `read_dir_bulk`와 `volume_info`가 `FsBulkDirDriver`를 지원합니다; `mount_list`는 마운트 모니터링에 초기 스냅샷을 제공합니다. 디렉터리 레코드는 보드 레벨 읽기 전용 볼륨 레이어에서 직접 생성되며, 블록 디스크립터를 거치지 않습니다.
- `MountWatchDriver`(`watch`): `mount_watch_open` 최초 개방 시 훅으로 스냅샷 시딩; 보드가 `inject_mount_event`로 핫플러그를 보고하면, 드라이버가 스냅샷을 갱신하고 대기 태스크를 웨이크업합니다. 단일 모니터링 적체가 8건을 초과하면 하나의 `Overflow`로 폴드되며, 호출자는 `mount_list`를 재읽어야 합니다. 핸들은 소유자 식별자를 포함하며, 다른 드라이버에 전달하면 `InvalidInput`을 반환합니다.
- `BareShmHook`(`shm`): `shm_alloc`은 예약 물리적 페이지 풀에서 직접 매핑 베이스 주소와 물리적 핸들을 반환합니다; 드라이버는 정렬과 길이를 검증하고, `BareShmRegion` 소멸 시 `shm_free`로 할당량을 반환합니다. 기본 정렬 4 KiB, `shm_create_aligned`은 16 KiB까지 지원합니다; `shm_from_raw`은 `shm_adopt`로 이전된 영역을 인수하며, 기본값은 `Unsupported`를 반환합니다.
- `BareProcHook`(`proc`): `spawn`은 pid와 표준 스트림 파이프 핸들을 반환하고, `signal`은 `ProcSignal`을 전달하며, `wait_exit`은 `ProcExitStatus`를 보고합니다; `proc_wait_status`은 종료 상태 조회를 노출합니다.
- `BareConsoleHook`(`tty`): `info`은 `TtyInfo`를 반환하고, `set_raw`은 전환 전 원시 상태를 반환합니다; `BareRawGuard` 소멸 시 해당 상태를 정확히 복원하며, 네스팅이 안전합니다. 보드가 `inject_tty_event`로 키 입력, 어버트 키 또는 윈도우 크기 변경을 보고하고, `tty_next_event`가 대기 태스크를 웨이크업합니다.
- `BareSignalHook`(`signal`): 인터럽트 핸들러는 원자 비트맵 플래그만 설정하고, `take_pending`이 루프 코어에서 드레인합니다; 드라이버는 각 시그널을 요청한 모니터링에 래치하고 태스크를 웨이크업하며, 중복 시그널은 병합됩니다. `inject_signal`/`inject_signal_set`은 루프 스레드가 직접 전달하도록 제공합니다. 모니터링 핸들은 마찬가지로 소유자를 검증하며, 외부 핸들은 `InvalidInput`을 반환합니다.

## 디스크립터 ABI

`BareSubmitItem`은 `#[repr(C)]`의 12개 필드 디스크립터(명시적 `_pad` 패딩 필드 포함)이며, `slot_key`가 0이면 제어만 수행하고 완료 회수를 하지 않습니다. `op` 모듈이 안정 오퍼코드를 정의합니다:

- 파일 오퍼레이션 1~16, 네트워크 오퍼레이션 32 및 33, 모니터링 오퍼레이션 48 및 49.
- `flag`는 열기 옵션, 동기화 레벨, 접근 제안 또는 레디 방향을 담고; `handle`은 파일, 소켓, 모니터링 또는 프로세스 핸들이며; `off`와 `arg0`, `arg1`은 오프셋 및 부가 스칼라를, `addr`과 `len`은 입력을, `out_addr`과 `out_len`은 고정 길이 출력을 서술합니다.

`BareDoneItem`은 `#[repr(C)]`의 16바이트 레코드입니다: `slot_key`가 슬롯을 가리키고, `res`는 바이트 수, 핸들 또는 음수 상태이며, `flag`는 레디 또는 종료 플래그입니다. 음수 상태는 `IoError`로 매핑되고, 원시 코드는 보존됩니다.

