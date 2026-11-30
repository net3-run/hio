[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio 런타임의 Linux 백엔드, `io_uring` 원시 커널 인터페이스를 기반으로 직접 구현하며 단일 코어 실행 루프에 토폴로지 탐지, 혼합 웨이크업, 고정 파일 슬롯, TCP, 커널 TLS, UDP 배치 처리 및 분할 집계, Unix 도메인 소켓 및 파일 비동기 원시를 제공합니다.

완료형 커널 요청은 반환 전까지 버퍼와 설명 상태를 계속 유지하고, 일반 시스템 스레드는 어떤 링에도 소속되지 않습니다. `hio_linux`는 링 인스턴스, 인-플라이트 슬롯 및 버퍼 풀을 단일 워커 코어에 고정하고, 스레드 간에 공유하는 것은 웨이크업 핸들 `LinuxWake`뿐입니다. 웨이크업은 공유 원자 웨이크 플래그를 우선하며, 동일 프로세스 워커 코어는 메시지 링을 통해 직접 완료 이벤트를 전달할 수 있습니다.

## 핵심 특징

- 제로 랩핑 커널 인터페이스: 제출 큐 항목, 완료 큐 항목 및 공유 링 헤더를 커널 ABI 기준으로 바이트 단위로 매핑하고 컴파일 시 크기 및 오프셋 어설션으로 검증하며, 서드파티 랩핑 라이브러리를 경유하지 않습니다.
- 점진적 기능 협상: 링 초기화는 커널 버전 지원 수준에 따라 `EINVAL` 플래그로 폴백하고, opcode 탐지와 링 디스크립터 등록은 모두 최대한 활성화하며 부재 시 일반 경로로 후퇴합니다.
- 혼합 크로스-코어 웨이크업: `LinuxWake`는 웨이크 플래그, `eventfd` 및 대상 링 디스크립터를 보유하며, 대상 코어가 휴면 상태가 아니면 시스템 콜을 트리거하지 않고, 크로스-워커-코어에서는 `IORING_OP_MSG_RING` 제로 핸들 전달을 우선하고, 일반 스레드는 `eventfd`로 후퇴합니다.
- 비동기 취소 및 고아 수거: `OpFuture`가 인-플라이트 상태에서 폐기되면 버퍼 소유권을 슬롯 컨텍스트에 양도하고 비동기 취소를 큐에 추가하며, 커널 지연 반환 후 버퍼, 버퍼 링 대여 블록 또는 새 수신 디스크립터를 해제합니다.
- 단일 제출 대기: 웨이크 폴링과 스테이징 제출이 동일한 `submit_and_wait(1, ...)`를 통해 커널에 진입하므로, 대기 라운드가 제출을 위해 추가 시스템 호출을 수행하지 않는다.
- 임시 버퍼 재사용: 짧은 경로 오픈과 소형 scatter-gather는 드라이버 내 `ScratchPool`을 공유하며, 경로 버퍼와 `iovec` 테이블은 라운드마다 재사용되고 유휴 시점에 보존 상한에 따라 절제된 회수가 이루어진다.
- 단일 슬롯 탐색: 완료 이벤트가 `get_checked_mut`를 한 번 호출하여 세대 검증과 슬롯 취동을 동시에 수행하며, 방출되거나 만료된 완료는 직접 폐기되어 반복 테이블 조회가 발생하지 않는다.
- 동기 파기: `LinuxFile`과 `LinuxSock`가 단일코어 `Rc<OwnedFd>`를 공유하고, 인플라이트 연산이 각각 클론을 보유한다. `Drop`은 기본 `file_drop` / `sock_drop`을 경유하여 호출 스레드에서 취소 안전하게 릴리스하며, 태스를 큐에 넣지 않는다.
- 조건부 유휴 회수: `has_dirty_reclaim`는 slab에 회수 가능 페이지가 존재하거나, 회수 후크가 등록되어 있거나, 스테이징 버퍼가 보존 상한을 초과할 때만 true로 설정되어, 유휴 루프가 무한 대기하되 빈 돌림 없이 멈출 수 있다.
- 직교적 기능 슬라이스: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`는 각각 독립적으로 게이트된 컴파일을 수행하며, 비-Linux 타겟도 정상적으로 컴파일될 수 있고 `LinuxError`만 내보냅니다.

## 기능 게이트

| 기능명       | 연동 활성화                  | 신규 기능                                                                                      |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| 기본 빈 기능 | 없음                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`           |
| `net`        | 없음                         | 희소 고정 파일 슬롯 테이블, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`      |
| `tcp`        | `net`                        | `TcpDriver` 구현, 버퍼 링 관리 수신(`ENOBUFS` 리플리 포함) 및 `SEND_ZC` 제로 카피 쓰기 폴백    |
| `ktls`       | 없음(`tcp` 동시 활성화 필요) | `SOL_TLS` / `TCP_ULP` 키 설치 및 `AsKtlsFd`                                                    |
| `udp`        | `net`                        | `UdpDriver` 구현, 64 패킷 배치 송수신, GSO/GRO 분할 집계 및 비차단 버스트 패스트 패스          |
| `uds`        | `net`                        | `UdsDriver` 구현, `AF_UNIX` 경로 및 추상 소켓 비동기 연결/송수신                               |
| `fs`         | 없음                         | `LinuxFile`, `FsDriver` 고정 읽기/쓰기, `O_DIRECT`, `fsync`/`fdatasync`, 예약 및 디렉터리 관리 |

`fs`와 `tcp`를 동시에 활성화하면, `LinuxDriver`가 `SendFileDriver`를 추가로 구현하며 파이프 풀을 통해 `splice`로 파일에서 소켓으로의 제로 카피 전송을 수행합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직, 기능 게이트 및 crate 루트 공개 내보내기.
- `src/error.rs`: `LinuxError` 및 `io::Error`로의 변환.
- `src/topo.rs`: `LinuxTopo` 토폴로지 분석(cgroup/cpuset 할당 준수) 및 `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` 커널 구조체, 상수, `op_code` 및 시스템 콜 랩핑.
- `src/uring/ring.rs`: 링 메모리 매핑, 제출 및 완료 커서 전진.
- `src/uring/mod.rs`: `LinuxPlatform` 및 `LinuxDriver` 이벤트 루프 구현.
- `src/wake.rs`: 원자 웨이크 플래그, `eventfd` 및 메시지 링 웨이크업 구현 `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` 취소 수거 상태 머신 및 타임아웃 원시.
- `src/net.rs`: 희소 고정 파일 슬롯, `LinuxSock`, `UnboundSock`, `LinuxBufPool` 및 `NetDriver`.
- `src/bufring.rs`: 커널 등록 버퍼 링 `PbufRing` 및 슬롯 수거.
- `src/tcp.rs`: `TcpDriver`, 벡터 송수신 및 `MSG_FASTOPEN` 연결.
- `src/tcp_zc.rs`: 관리 수신, 버퍼 링 `ENOBUFS` 자가 치유 및 `SEND_ZC` 제로 카피 전송.
- `src/ktls.rs`: `SOL_TLS` 키 구조체 및 `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO 제어 메시지 직렬화/역직렬화 및 미지원 커널 자동 폴백.
- `src/uds.rs`: `UdsDriver` 및 고아 연결 수신 디스크립터 수거.
- `src/fs.rs`: `LinuxFile` 및 `FsDriver` 전체 비동기 파일, 디렉터리 및 동기화 원시.
- `src/splice.rs`: 파이프 풀 관리 및 `SendFileDriver`.
- `examples/wake_cancel.rs`: 크로스-스레드 웨이크업, 비동기 nop 및 타임아웃 버퍼 반환 데모.

## 사용 및 인터페이스

다음 완전 실행 가능한 예제는 `examples/wake_cancel.rs`에 해당합니다:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 기본 드라이버 및 크로스-코어 웨이크업

- `LinuxPlatform`은 `Platform`을 구현하며, `new_driver`를 통해 현재 스레드에 바인딩된 `Rc<LinuxDriver>`와 스레드 간 전달 가능한 `LinuxWake`를 생성합니다.
- `LinuxDriver`가 `IoDriver`를 구현(`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`)하며, `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` 및 상태 관측 메서드(`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)를 제공한다.
- `LinuxWake`은 `RemoteWake`를 구현하며, `wake`는 일반 스레드용이고, `wake_from_core`는 호출 스레드가 드라이버를 보유할 때 메시지 링 직접 전달을 우선합니다.
- `op_code`는 내부 프로브에서 사용된 `io_uring` opcode 상수를 노출합니다.

### 토폴로지 탐지 및 클록

- `LinuxTopo`은 `Topology`를 구현하며, 시스템 CPU, NUMA 노드, 하이퍼스레드 그룹 및 cpuset/cgroup 제한을 읽고 코어 어피니티 바인딩을 제공합니다.
- `LinuxClock`은 `Clock`을 구현하며, `mono_now_ns`는 단조 나노초 타임스탬프를 반환합니다.
- `platform::IS_NATIVE`는 현재 빌드가 Linux 플랫폼을 타겟으로 하는지 표시합니다.

### 일반 소켓 및 고정 파일 테이블

`net` 기능 활성화 필요.

- `UnboundSock`은 특정 `io_uring` 링에 바인딩되지 않은 기본 소켓 디스크립터를 래핑합니다(`AsRawFd` 및 `AsFd` 구현, `domain` / `sock_type`으로 프로토콜 패밀리와 타입 확인), `sock_adopt`를 통해 대상 코어로 마이그레이션할 수 있습니다.
- `LinuxSock`은 선택적 고정 파일 슬롯 인덱스(`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`)를 마운트하며, 소유권 파괴 시 슬롯을 자동으로 등록 해제하고 디스크립터를 닫습니다.
- `LinuxBufPool` 및 `LinuxManagedBuf`은 페이지 아레나 기반 수신 버퍼 관리를 제공하며, 커널 버퍼 링 등록(`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)을 지원합니다.
- `LinuxDriver`가 `NetDriver`를 구현(`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, 기본 `sock_drop`)하며, 고정 파일 테이블 관측 및 폴링 인터페이스(`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`)를 제공한다.

### TCP 전송 및 커널 암호화

- `tcp` 기능 활성화 시, `LinuxDriver`은 `TcpDriver`를 구현하며 `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`(TFO 연결 지원), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` 및 `tcp_shutdown`를 포함합니다.
- `tcp`와 `ktls`를 동시에 활성화하면, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` 상수 및 `TlsCryptoInfo` 시리즈 구조를 내보내고, `LinuxSock`은 사용 가능한 `AsKtlsFd` 구현으로 커널에 송수신 키를 주입할 수 있습니다.

### UDP 배치 처리 및 분할 집계

`udp` 기능 활성화 필요.

- `LinuxDriver`은 `UdpDriver`를 구현하며, 동기 구성(`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), 비동기 단일 패킷 및 배치 송수신(`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), 비차단 패스트 패스(`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)를 포함합니다.
- 단일 배치 상한은 64개 데이터그램이며, GSO 단일 패킷 페이로드 상한은 프로토콜 패밀리별 IPv4 65507 바이트 / 네이티브 IPv6 65487 바이트로 수렴(`gso_max_seg` 프로브 실패 또는 다운그레이드 후 1 반환); 커널이 `UDP_SEGMENT`를 지원하지 않거나 초과 오류 시 자동으로 분할하거나 `sendmmsg` 경로로 전환하여 전송합니다.

### Unix 도메인 소켓

`uds` 기능 활성화 필요.

- `LinuxDriver`은 `UdsDriver`를 구현하며, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` 및 `uds_shutdown`을 제공하고 경로 및 추상 네임스페이스 소켓을 지원합니다.

### 파일 연산 및 제로 카피 전송

- `fs` 기능을 활성화하면 `LinuxFile`(`raw_fd`와 `AsRawFd`)이 노출되며, `LinuxDriver`가 `FsDriver`를 구현하여 `direct_supported` 탐색, `file_open`, `file_read_at`, `file_write_at`, `file_sync`(`SyncMode::Data`와 `SyncMode::Barrier`는 `IORING_FSYNC_DATASYNC` 경유), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, 기본 `file_drop`, 그리고 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`를 제공한다.
- `fs`와 `tcp`를 동시에 활성화하면, `LinuxDriver`은 `SendFileDriver::send_file_raw`를 구현하고 코어 내 페어 파이프를 캐싱하여 `splice`로 파일 구간을 스트리밍 소켓으로 비동기 운반합니다.

### 비-Linux 크로스 빌드

비-Linux 타겟에서는 드라이버, 네트워크 및 파일 타입을 내보내지 않고 `LinuxError` 및 `From<LinuxError> for io::Error`만 유지하여, 상위 워크스페이스가 macOS, Windows 등 환경에서 크로스 플랫폼 컴파일 및 검사를 완료할 수 있도록 보장합니다.
