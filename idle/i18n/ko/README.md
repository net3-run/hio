# hio_idle

hio의 고밀도 유휴 TCP 연결 배치 리스닝 레이어로, 대량 장시간 연결의 유휴 대기를 "연결당 1개 비동기 태스크"에서 단일 페이징 테이블과 OS 배치 멀티플렉싱으로 수렴시킵니다.

정상 활성 연결의 `TcpStream` 핫패스에 어떠한 기능 게이트나 추가 바이트도 전혀 도입되지 않으며, 비활성 연결을 `IdleTcpSet<D, T>`로 이동한 후에야 페이지 단위로 네이티브 소켓과 선택 인라인 메타데이터 `T`를 패키징 저장하고, 언파킹 없이 제로 태스크 할당을 지원하는 `try_recv` / `try_send` / `rearm` 초단 프레임 패스트패스를 제공합니다.

## 메모리 실측 비교

독립 격리 프로세스 스위트 [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)를 사용(`CountingAlloc` 전역 힙 통계 및 OS RSS 샘플링 포함, 전체 런타임에서 동일한 양방향 에코 XOR 다이제스트 검증):

Linux x86_64(`sea` Ubuntu, 20,000개 유휴 연결, 8개 리스닝 포트):

| 런타임 모델 | 유휴 힙 증가량 (KiB) | 피크 힙 증가량 (KiB) | 연결당 힙 점유 (B) | 유휴 RSS 증가량 (KiB) | 전체 종료 힙 회수 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf`(연결당 태스크 + 4 KiB 버퍼) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable`(연결당 버퍼 없는 `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable`(연결당 버퍼 없는 태스크) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle`(`IdleTcpSet`, 연결당 태스크 없음)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64(로컬, 2,000개 유휴 연결, 8개 리스닝 포트):

| 런타임 모델 | 유휴 힙 증가량 (KiB) | 피크 힙 증가량 (KiB) | 연결당 힙 점유 (B) | 유휴 RSS 증가량 (KiB) | 전체 종료 힙 회수 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 연결 규모에서 `hio-idle`의 사용자 모드 유휴 힙은 `tokio-buf`의 1/305, `tokio-readable`의 1/48에 불과하며, 피크가 정적 유휴로 회귀한 후 98% 이상의 일시적 힙 메모리를 방출합니다.

## 핵심 설계

- 컴팩트 슬롯 저장: `ParkedUnix<()>` 고정 8바이트, `ParkedWin<()>` 40바이트 이내; `PagedGenSlab<T>`의 판별자 없는 `[MaybeUninit<T>; 64]` 및 `hole_li` $O(1)$ 홀 재사용을 기반으로, 연결 배치 파킹 후에는 태스크 프레임이나 수신 버퍼를 보존하지 않습니다.
- Linux(`epoll_ctl_mod`): 내장 `epoll` 디스크립터를 `EPOLLONESHOT`과 함께 사용하며, `clear_read_ready`는 실제로 캐시된 리디 바이트 비트를 클리어한 경우에만 2차 드레인을 트리거합니다; 정상 연결의 `io_uring` 및 `epoll` 메인 패스에 변경·판단 모두 없습니다.
- macOS(`EV_ONESHOT` 사이드캐리 리아머): 내장 `kqueue`를 1회 트리거로 등록하여 이벤트 발생 시 커널에서 자동 제거되고, `rearm` 변경 사항은 배치에 큐잉되어 다음 `kevent64` 폴링 시 일괄 사이드캐리 커밋되며, `close` 시 fd를 직접 닫아 `EV_DELETE` 시스템 콜을 생략합니다.
- Windows(512바이트 어라인 `WakePage` + 제로바이트 프로브): IOCP의 버퍼 없는 제로바이트 `WSARecv`(`ZeroRecvArm` / `ZeroRecvOwner`)를 활용하여 비페이징 메모리 풀을 잠금하지 않습니다; 슬롯 64개마다 512바이트 어라인 `WakePage` 1개를 공유하며, `RawWaker`는 엄격한 포인터 트래싱으로 저 9비트를 마스킹하여 페이지 베이스에 직접 접근하고 제너리를 검증함으로써 `Waker` dangling 참조와 ABA 문제를 원천 차단합니다.
- 인라인 패스트패스: `try_recv`, `try_send`, `rearm`는 파킹된 슬롯에서 직접 논블로킹 수신·전송과 인-place 리아밍을 수행하며, 초단 요청 응답은 언파킹, 리샘플링, 재등록을 트리거하지 않습니다.
- 페이지 레벨 회수: `close` 또는 `unpark`로 전체 페이지를 비우면 `reclaim_idle()`을 호출하여 빈 `Slab` 페이지와 Windows `WakePageHandle`을 할당기에 동기적으로 반환합니다.

## 기능 게이트

- 기본 빌드: 현재 호스트 플랫폼과 `PagedGenSlab` 서포트만 컴파일합니다.
- `mock`: 결정론적 메모리 백엔드 `MockIdleSet`를 활성화하여, 크로스플랫폼 커널 없이 테스트 및 예제에 사용합니다.

## 파일 레이아웃

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` 계약 및 통합 엔트리포인트 `IdleTcpSet<D, T>`.
- `src/unix.rs`: Linux 및 macOS가 공유하는 8바이트 `ParkedUnix<T>`, 상태 비트, `UnixPoller` 메인 루프.
- `src/linux.rs`: 네스티드 `epoll` 기반 `LinuxIdleSet<T>`.
- `src/macos.rs`: `EV_ONESHOT` 및 배치 사이드캐리 큐 기반 `MacIdleSet<T>`.
- `src/windows.rs`: 512B 어라인 `WakePage`, `ZeroRecvOwner` 캔슬 가드 및 `WinIdleSet<T>`.
- `src/mock.rs`: `mock` 기능(feature) 하의 `MockIdleSet<T>`.
- `examples/basic.rs`: 파킹, 리디 대기, 언파킹 읽기 및 페이지 회수를 다루는 완전 실행 가능한 예제.

## 사용 및 인터페이스

아래 완전 실행 가능한 예제는 `examples/basic.rs`에 해당합니다:

```rust
//! 유휴 TCP 연결을 `IdleTcpSet`에 파킹하는 최소 예제.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
