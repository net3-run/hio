[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio 런타임의 macOS 백엔드로, `kqueue`의 `kevent64` 인터페이스를 기반으로 직접 구현되어 단일 코어 실행 루프에 토폴로지와 서비스 품질 관리, 크로스 스레드 웨이크업, 소켓 준비 상태 캐시, TCP, UDP, Unix 도메인 소켓 및 필요 시 시동되는 파일 풀을 제공합니다.

macOS에는 `eventfd`가 없으며, 소켓에 대한 비동기 제출도 불가능합니다. `hio_mac`은 하나의 `kqueue` 디스크립터로 루프를 담고, 제출·수확·웨이크업 모두 동일한 경로로 수렴합니다. 일반 파일은 `kqueue`로 구동할 수 없으므로, 필요 시 시동되는 파일 풀 스레드에 위임합니다.

## 핵심 특징

- 단일 기술자 이벤트 루프: 제출·수확·깨우기가 하나의 `kqueue`를 공유한다. 변경 사항은 128개 단위 배치로 커널에 전달하고 `EV_ERROR` 회신을 읽으며、이벤트 배치 상한도 128으로 동일하다.
- 엣지 트리거 준비 상태: 최초 인수 시 `EVFILT_READ`와 `EVFILT_WRITE`(`EV_CLEAR`)를 일시 저장하고, 다음 `submit_wait` 라운드에서 일괄 제출 등록하며, 정상 상태의 송신·수신에는 변경 사항을 제출하지 않습니다. 각 소켓은 `Rc<SockReady>` 단일 코어 캐시에 직접 연결되며, 핫패스는 무락입니다.
- 스레드 간 깨우기: `MacWake`가 공유 깨어 플래그와 등록된 `EVFILT_USER`를 보유한다. 대상 루프가 실행 중이면 플래그만 수정하고、대상이 휴면 상태이거나 곧 휴면으로 전환될 때에만 `NOTE_TRIGGER`로 커널에 진입한다.
- 서비스 품질 배치: `MacTopo`가 `hw.perflevel*`에서 성능 코어와 효율 코어를 해석하고、배치 시 `pthread` 서비스 품질 클래스를 설정하며 Mach 캐시 아피니티 힌트를 부가한다.
- 선택적 디스크 풀: `FsPool`은 첫 파일 작업 시 시동되며, 워커 스레드는 `QOS_CLASS_USER_INITIATED`로 성능 코어에 머무르면서 동기 버스트에 따른 크로스 클러스터 웨이크업 지연을 방지합니다. 코어와 워커 스레드는 128바이트 정렬된 단일 프로듀서 단일 컨슈머 링 두 개로 통신하며, 링 슬롯은 단일 캐시 라인으로 제한됩니다(`FsOp` ≤ 48바이트, `SubJob` 및 `DoneJob` ≤ 64바이트). 유휴 상태의 `OpenPath`와 `IovSet` 박스는 풀로 회수되어 재사용됩니다.
- 동기 해체: `MacFile`과 `MacSock`의 `Drop`은 기본 `file_drop` / `sock_drop`을 통해 호출 스레드에서 디스크립터와 준비 상태 등록을 직접 해제하며, 태스크를 할당하지 않고 루프 실행에도 의존하지 않습니다.
- 직교적 기능 슬라이스: `net`、`tcp`、`udp`、`uds`、`fs`를 각각 게이트 제어하여 필요한 원시 연산만 요청 시 도입한다.

## 기능 게이트

| 기능 이름     | 연동 활성화 | 신규 기능                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| 기본 빈 기능 | 없음       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | 없음       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、소켓 준비 테이블                                |
| `tcp`      | `net`    | `TcpDriver` 구현、`connectx` 연결、벡터 전송/수신、`kevent64_s::data`에 기반한 관리형 수신 패킷                    |
| `udp`      | `net`    | `UdpDriver` 구현、64 패킷 배치 전송/수신、ECN 전송/수신、연결 소켓 대상 주소 검증                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` 다중 핸들 원자적 전달）                                    |
| `fs`       | 없음       | `MacFile`、`FsOp`、`FsPool`、전체 비동기 파일 및 `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | 없음       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/파이프） 및 `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | 없음       | `ShmDriver` 및 `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | 없음       | `ProcSpawnDriver`（`posix_spawnp` 화이트리스트 상속、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | 없음       | `TtyDriver` 및 `MacRawGuard`                                                                         |
| `signal`   | 없음       | `SignalDriver` 및 `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs`와 `tcp`를 동시에 활성화하면 `MacDriver`가 추가로 `SendFileDriver`를 구현하여 Darwin `sendfile`을 통해 파일 구간을 소켓으로 전송한다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직、기능 게이트 및 crate 루트 공개 내보내기.
- `src/error.rs`: `MacError`와 `io::Error`로의 변환.
- `src/topo.rs`: `MacTopo` 토폴로지 해석 및 서비스 품질 배치、`MacClock`、`mono_now_ns`.
- `src/wake.rs`: 공유 깨어 플래그 및 `EVFILT_USER` 깨우기 구현 `MacWake`.
- `src/kqueue.rs`: `MacPlatform`、`MacDriver`、`AuxDrain` 및 `kevent64` 이벤트 루프.
- `src/net.rs`: `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、소켓 주소 인코딩 및 리디 대기.
- `src/tcp.rs`: `TcpDriver`、`connectx` 연결 설정、벡터 송수신、매니지드 수신 및 `sendfile`.
- `src/udp.rs`: `UdpDriver`、`MsghdrX`、`recvmsg_x`/`sendmsg_x` 배치 처리 및 패킷별 폴백.
- `src/uds.rs`: `UdsDriver`、Unix 도메인 주소 인코딩 및 오래된 경로 회수.
- `src/fs_pool.rs`: `FsPool`、단일 프로듀서–싱글 컨슈머 링、`FsOp`、`FsFuture`、`FsOutcome`.
- `src/fs.rs`: `MacFile`、`FsDriver` 및 `SendFileDriver`.
- `examples/wake_cancel.rs`: 스레드 간 깨우기、보조 드레인、스테이징 제출 및 유휴 회수 데모.

## 사용 및 인터페이스

다음 완전 실행 가능 예제는 `examples/wake_cancel.rs`에 해당한다:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### 기본 드라이버와 스레드 간 깨우기

- `MacPlatform`은 `Platform`을 구현하며、`probe_topo`는 `MacTopo`를 반환하고、`new_driver`는 현재 스레드에 바인딩된 `Rc<MacDriver>`와 스레드 간 전달 가능한 `MacWake`를 생성한다. `MacDriver::new`도 동등하게 사용 가능하다.
- `MacDriver`는 `IoDriver`를 구현하여 `flush_submit`、`submit_wait`、`reclaim_idle` 및 `local_wake`를 제공한다. `submit_wait(None)`은 완료·깨우기·신호 중 하나까지 대기하고、`Some(d)`는 대기 지속 시간을 제한한다. `i32::MAX` 초를 초과하는 타임아웃은 잘라진다.
- `MacDriver`에는 `cfg`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt` 및 `register_aux_drain`도 있다. `net` 활성화 시 `ready_live_cnt`、`ready_seg_cnt`를 제공하고、`fs` 활성화 시 `fs_pool_started` 및 `fs_pool`를 제공한다.
- `AuxDrain::drain`은 현재 라운드에서 처리한 엔트리 수를 반환한다. `submit_wait`는 휴면 전과 반환 후 각각 등록된 소스를 한 번씩 드레인하므로、코어 스레드가 밀어넣은 엔트리는 타이머를 기다리지 않고、다른 스레드가 밀어넣은 엔트리는 깨우기와 함께 도착한다.
- `MacWake`는 `RemoteWake`를 구현하며、`wake`는 임의의 스레드에서 호출할 수 있다. 핸들 폐기 후 호출은 no-op이 되며、대상 루프가 실행 중이면 공유 플래그만 설정하고、대상이 유휴 상태일 때만 `EVFILT_USER`를 트리거한다.

### 토폴로지 탐색 및 클록

- `MacTopo`는 `Topology`를 구현하여 `hw.nperflevels` 및 `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu`를 읽고、레벨 0을 성능 코어로、나머지를 효율 코어로 표시한다. 해당 트리가 없으면 `hw.logicalcpu`、`hw.ncpu` 및 `hw.physicalcpu`로 폴백한다.
- `pin_current`는 코어 유형에 따라 `QOS_CLASS_USER_INTERACTIVE` 또는 `QOS_CLASS_UTILITY`를 설정하고、`thread_affinity_policy`로 캐시 아피니티 태그를 적는다. `pin_verify`는 아피니티 정책을 읽고、커널이 쿼리를 지원하지 않으면 해당 스레드의 서비스 품질 힌트로 대체한다.
- `MacClock`은 `Clock`을 구현하며、`now_ns`와 `mono_now_ns`는 모두 `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`를 읽는다. 이 클록은 commpage가 제공하며、샘플링은 시스템 콜에 진입하지 않고、프로세스 생명 주기 내내 단조성을 유지한다.
- `platform` 모듈은 macOS 빌드에서만 존재하며、`IS_NATIVE`는 항상 참이다.

### 일반 소켓 및 버퍼

`net` 특성 활성화 필요.

- `UnboundSock`는 아직 특정 루프에 귀속되지 않은 기술자를 래핑하며、`AsRawFd`와 `AsFd`를 구현하고、`domain`、`sock_type`으로 프로토콜 계열과 타입을 조회할 수 있으며、코어 간 값 전달로 이동할 수 있다.
- `MacSock`는 루프에 채택된 소켓으로、`raw_fd`、`domain`、`sock_type` 및 `AsRawFd`를 제공한다. 이 타입은 스레드 간 전달이 불가하며、해체 시 리디 슬롯을 반환한다.
- `MacBufPool`은 `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt` 및 `mapped_byte_cnt`를 제공한다. `MacManagedBuf`는 `len`、`cap`、`is_empty`、`class`、`as_slice`를 제공하며、`Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` 및 `SetLen`을 구현한다.
- `MacDriver`은 `NetDriver`를 구현하여 `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` 및 기본 `sock_drop`을 제공합니다. 새로 생성된 디스크립터는 일괄적으로 비블로킹, `FD_CLOEXEC`, `SO_NOSIGPIPE`로 설정되며, `SockCfg`에 따라 주소 재사용, `TCP_NODELAY`, 송신·수신 버퍼, `IPV6_V6ONLY`가 적용됩니다.
- 주소 인코딩은 `sin_len` 또는 `sin6_len`에 쓰며、디코딩 시 먼저 길이가 주소 계열과 해당 변체를 충분히 커버하는지 검증한 후 필드를 읽는다.

### TCP 전송 및 파일 전송

- `tcp` 특성을 활성화하면 `MacDriver`가 `TcpDriver`를 구현한다: `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 및 `tcp_shutdown`.
- `tcp_connect_with`는 `connectx`를 우선 호출하여 첫 패킷을 SYN과 함께 전송한다. 커널이 해당 호출을 거부하면 일반 `connect` + 전송으로 폴백한다. 비동기 연결 완료 후 `SO_ERROR`로 성공과 거절을 구별한다.
- 벡터 송수신은 `readv`와 `writev`를 사용한다. 16개 이하의 `iovec`는 스택에、초과 시 힙으로 옮기며 `IOV_MAX`로 제한된다. `tcp_send_zc`는 Darwin에 제로 카피 경로가 없어 `tcp_send`와 동일하다.
- `tcp_recv_managed`는 리디 이벤트가 전달하는 바이트 힌트를 읽고、필요 시 `FIONREAD`와 `MSG_PEEK` 한 번으로 재확인한 후 힌트에 따라 최소 크기 풀 블록을 차용한다. 힌트가 빗나가면 풀 블록을 반환하고 다시 휴면한다.
- `fs`와 `tcp`를 동시에 활성화하면 `MacDriver::send_file_fd`와 `SendFileDriver::send_file_raw`가 `sendfile`을 사용해 파일 구간을 전송한다. 커널은 `EAGAIN`이나 시그널 인터럽트 시에도 이미 진행한 바이트 수를 쓰며、루프는 이를 근거로 오프셋을 전진시킨다. 길이가 0인 요청은 호출 전 즉시 반환한다.

### UDP 배치 처리 및 ECN

`udp` 특성 활성화 필요.

- `MacDriver`는 `UdpDriver`를 구현하며、동기 설정(`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`)、비동기 단일 패킷 및 배치 송수신(`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`)、논블록 패스트 패스(`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`)를 포함한다.
- 단일 배치 상한은 64개 데이터그램이다. `recvmsg_x`와 `sendmsg_x`는 `dlsym(RTLD_DEFAULT, ...)`을 통해 최초 사용 시 해석하고 프로세스별로 캐시하며、심볼이 없거나 `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP`를 반환하면 패킷별 `recvmsg`와 `sendmsg`로 폴백한다. 디버그 빌드에서 `HIO_MAC_UDP_NO_MSG_X`를 설정하면 폴백 경로를 강제할 수 있다.
- `MsghdrX`는 XNU의 `struct msghdr_x`에 맞게 선언되며、컴파일 타임 어설션이 공개된 `msghdr`의 각 필드 오프셋과 전체 크기·정렬을 해당 구조체에 고정한다.
- 수신단은 `IP_RECVTOS` 또는 `IPV6_RECVTCLASS`로 패킷별 트래픽 클래스를 읽고、하위 2비트를 ECN 코드포인트로 사용한다. `set_tos_ecn`은 `IP_TOS`와 `IPV6_TCLASS`에 각각 쓴다.
- 커넥티드 소켓의 배치 전송은 `getpeername`으로 대쪽을 읽고 패킷별 비교하며、불일치 시 `EISCONN`을 보고하여 `sendmsg_x`가 커넥티드 패스트 패스에서 목적지를 묵살하는 것을 방지한다.
- `set_gro`는 요청은 수락하지만 병합은 수행하지 않고、`gso_max_seg`는 1을 반환한다. `udp_send_gso`는 각 세그먼트를 독립 데이터그램으로 배치 호출에 전달한다.

### Unix 도메인 소켓

`uds` 특성 활성화 필요.

- `MacDriver`는 `UdsDriver`를 구현하여 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 및 `uds_shutdown`을 제공한다.
- 경로는 비공백 파일 시스템 경로여야 한다: 첫 바이트가 NUL인 추상 이름은 거부되고、내부 NUL이나 경로를 끝 NUL 포함 `sun_path` 길이에 채우지 못하면 마찬가지로 오류를 낸다. 인코딩 시 `sun_len`을 쓰며、길이는 주소 계열、경로 및 끝 NUL을 커버한다.
- `uds_bind`가 `EADDRINUSE`를 만나면 먼저 데이터그램 프로브로 해당 경로에 연결한다: 소켓 파일이면서 `ECONNREFUSED`를 반환하는 오래된 항목만 삭제 후 재시도하고、활성 리스너、일반 파일、디렉터리 및 심볼릭 링크는 원 상태로 둔다.

### 파일 조작 및 디스크 풀

`fs` 특성 활성화 필요.

- `MacFile`은 `raw_fd`、`AsRawFd` 및 `Debug`를 제공한다. 기술자는 `Rc<OwnedFd>`로 보관하며、진행 중 작업은 자체 클론을 보유한다. future 취소 후 핸들 폐기해도 마지막 보유자가 폐기할 때 닫힌다.
- `FsPool`은 `MacDriver::fs_pool`이 요청 시 시작한다. `submit`은 `FsFuture`를、`submit_batch`는 입력 순서로 정렬된 `Vec<FsFuture<R>>`를 반환하며、출력은 모두 `(FsOutcome, R)`이다. `live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt` 및 `worker_qos`는 관측에 사용한다.
- `FsOp`은 `nop`、`callback` 및 기술자와 버퍼의 생존을 호출자가 보장해야 하는 unsafe 생성자 `read_at`、`write_at`를 제공한다. future가 조기 폐기되면 링 슬롯 취소 플래그로 단락하며、포기된 페이로드가 슬롯 옆에 대기하고、코어 스레드가 완료 이벤트 드레인 시 해제한다.
- 코어와 워커 스레드 사이는 256슬롯 단일 프로듀서–싱글 컨슈머 링 두 개이며、두 인덱스는 각 128바이트 캐시 라인을 차지한다. 워커 스레드가 휴면 진입 전과 코어 스레드가 벨을 울리기 전 모두 `SeqCst` 펜스를 실행하여 ARM64에서 저장–불러오기 재순서로 깨우기가 유실되는 것을 방지한다. 워커 스레드는 작업 panic을 잡아 오류 완료를 게시하여 링 슬롯의 영구 유실을 방지한다.
- `MacDriver`은 `FsDriver`를 구현합니다: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, 기본 `file_drop` 및 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin에는 `O_DIRECT`가 없으며、`direct_supported`는 참을 반환하고、열기 시 `F_NOCACHE`로 해당 기술자의 통일 버퍼 캐시를 끄는데、이 힌트를 거부하면 열기가 실패한다. `no_cache`는 best-effort로 캐시만 끈다. 일반 읽기·쓰기는 각각 `pread`와 `pwrite`로 워커 스레드에 위임하며、단일 길이는 `i32::MAX`를 초과하지 않는다. `O_APPEND` 핸들은 XNU가 `pwrite`에서 부수(append) 의미를 버리기 때문에 `write`로 대체한다.
- `file_sync`의 `SyncMode::Data`와 `SyncMode::Barrier`는 `F_BARRIERFSYNC`를、`SyncMode::Full`은 `F_FULLFSYNC`를 사용하며、볼륨이 해당 명령을 지원하지 않으면 `fsync`로 폴백한다. `fs_sync_dir`는 `O_DIRECTORY`로 디렉터리를 연 후 `F_FULLFSYNC`를 실행한다.
- `file_alloc`은 `F_PREALLOCATE`와 `F_PEOFPOSMODE`로 목표 끝까지 예약하며、먼저 연속성을 요구하다가 실패하면 연속성을 빼고 다시 시도한다. `file_advise`는 `F_RDAHEAD`로 순차 프리리드를 토글하고、`Advise::DontNeed`는 즉시 반환한다.

### 비-macOS 크로스 빌드

비-macOS 대상에서는 드라이버、네트워크 및 파일 모듈을 컴파일하지 않고、`MacError`와 `From<MacError> for io::Error`만 내보내며、`platform` 모듈도 존재하지 않는다. 상위 워크스페이스는 이로 인해 Linux、Windows 등 환경에서 크로스 플랫폼 컴파일과 체크를 완료할 수 있다.
