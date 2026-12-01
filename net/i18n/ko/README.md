[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio 네트워크 스택의 공용 기반입니다. 각 전송 백엔드가 공유하는 부분을 동일한 계층에 배치합니다: 주소 리터럴의 인플레이스 파싱, 코어별 지연 생성 버퍼 풀, 소켓 옵션 빌더, 그리고 아직 어떤 코어에도 인계되지 않은 선형 소켓 핸들입니다.

인터페이스는 싱글코어 이벤트 루프를 중심으로 설계되었습니다. `NetCore<D>`는 드라이버 하나와 버퍼 풀 하나를 보유하며, `Unbound<D>`는 구성은 되었으나 등록되지 않은 소켓을 나타내고, `ToSockAddr`는 숫자 주소만 파싱하며 도메인 이름 조회를 수행하지 않습니다.

## 핵심 특징

- 제로 할당 주소 파싱: `ToSockAddr`의 `to_sock_addr`와 `first_sock_addr`는 텍스트를 인플레이스로 `SocketAddr`으로 파싱하며 도메인 이름을 해석하지 않습니다. `SingleAddrIter`는 결과를 스택 위의 `Option<SocketAddr>`에 저장하고, `size_hint`, `count`, `ExactSizeIterator::len` 모두 이 한 필드에서 유도됩니다. 구현된 소스: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]`, `&T`; 텍스트가 불법이면 `NetError::InvalidAddr`를 반환하고, 소스가 비어 있으면 `NetError::EmptyAddr`를 반환합니다.
- 지연 버퍼 풀: `NetBufPool<D>`는 두 개의 `OnceCell`을 사용해 각각 드라이버 관리 풀과 로컬 아레나 풀을 저장합니다. `NetBufPool::new`와 `NetCore::new`는 빈 슬롯만 생성하고 버퍼를 할당하지 않습니다; `driver_pool`는 최초 호출 시 `NetDriver::buf_pool_new`에 요청하며, 실패 시 캐시하지 않고 다음 호출 시 다시 시도합니다; `local_pool`는 최초 호출 시 `BufPool::with_cfg`로 풀을 생성합니다. `alloc(size)`는 `size`를容纳할 수 있는 최소 `SizeClass`를 선택하고, `alloc_class(class)`는 지정된 크기 클래스를 직접 가져옵니다.
- 1 Hz 회수 후크: 로컬 풀이 생성될 때 이미 `hio_exec::CoreContext`에 진입한 상태라면, `hio_exec::try_register_reclaim`을 통해 `ReclaimHook`으로 등록됩니다. 실행자의 매초 회크 tick이 이후 `on_reclaim`을 호출해 유휴 아레나를 해제합니다. `is_reclaim_registered`는 등록 결과를 보고합니다; 컨텍스트에 진입하지 않은 경우 풀은 미등록 상태를 유지하며, 실행 루프 시작 전에 풀을 먼저 생성할 수 있습니다. `trim_idle_rss(now_ns)`는 풀이 이미 존재할 때 동일한 회수 플로우를 수동으로 트리거하며, 생성되지 않은 풀은 이로 인해 생성되지 않습니다; `NetBufPool` 소멸 시 후크가 해제됩니다.
- 선형 미바인드 핸들: `Unbound<D>`는 `NetDriver::UnboundSock`을 래핑하여 `Domain`과 `SockType`을 저장하고, 값 기반 스레드 간 이동이 가능합니다. `adopt`는 핸들을 소비하고 대상 코어에서 `NetDriver::sock_adopt`를 호출하며, 동일한 디스크립터는 두 번 등록될 수 없습니다. `SockOpt`는 `SockCfg`의 복제 가능한 빌더로, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size`, `with_v6_only`를 제공합니다. `NetCore<D>`는 두 개의 `Rc`로 드라이버와 풀을 공유하고, `clone`은 참조 카운트만 증가시킵니다.
- 저결합 및 스레드 동기화 없음: 이 crate는 `thiserror`를 제외하고 `hio_trait`, `hio_buf`, `hio_exec`에만 의존하며, `hio_sync`, `hio_dns` 또는 프로토콜 crate에는 의존하지 않습니다. `NetBufPool`은 `PhantomData<*mut ()>`로 `!Send + !Sync`를 유지하고, `NetCore<D>`는 내부의 `Rc<NetBufPool<D>>`를 통해 동일한 제약사항을 상속합니다; 스레드 간에는 `Unbound<D>`의 소유권만 이동합니다. 풀 내부 상태는 `Rc`, `Cell`, `RefCell`로 조직되며, 원자 명령이나 잠금이 없습니다.

## 모듈 구조

- `src/lib.rs`: 모듈 선언, crate 레벨 문서, 전역 lint 제약사항 및 crate 루트 재수출.
- `src/error.rs`: `NetError`의 실패 변종, `Result<T>` 별칭 및 `std::io::Error`로의 변환.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` 및 모든 주소 소스 구현.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` 및 `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` 및 `NetCore<D>`.
- `examples/net_base.rs`: 주소 파싱, 지연 버퍼 풀 및 미바인드 소켓에 대한 완전한 데모.

## 사용 예제

다음 완전한 실행 가능 예제는 `examples/net_base.rs`에 해당합니다:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## 설계 배경

표준 라이브러리의 `ToSocketAddrs`는 텍스트를 도메인 이름 해석에 위임하며, 할당이 발생하고 블로킹될 수 있고, 수치 파싱과 이름 해석을 동일한 경로에 결합합니다. `hio_net`는 수치 주소만 담당합니다: 텍스트는 인플레이스로 `SocketAddr::parse`에 넘기고, 도메인 문자열은 상위 계층의 `hio_dns`에 위임합니다. `ToSockAddr`는 트레잇으로 텍스트, `SocketAddr`, 주소-포트 튜플 및 배열 등 소스를 통일하며, 프로토콜 코드는 호출자가 어떤 타입을 주는지 구분할 필요가 없습니다; `SingleAddrIter`는 단일 결과도 박싱이나 `Vec` 할당 없이 이터레이터 형태로 반환할 수 있게 합니다.

버퍼 풀의 선택은 연결이 실제로 관리형 수신 여부를 사용하느냐에 달려 있습니다. 일반 소켓만 송수신하는 프로그램은 드라이버 풀이 필요 없으며, 소량의 프로토콜 파싱만 하는 프로그램도 대규모 아레나가 필요 없습니다. 두 개의 `OnceCell`은 생성 시점을 첫 번째 빌까지 지연시키고, `NetBufPool::new` 자체는 힙 할당을 발생시키지 않으며, `NetCore::new`는 공유 핸들을 위한 `Rc` 하나만 할당합니다; `driver_pool`의 실패 결과는 슬롯에 기록되지 않아 일시적 오류 한 번으로 풀이 영구적으로 사용할 수 없게 되는 것을 방지합니다. 드라이버 풀은 백엔드가 고정 블록 수로 할당하고, 로컬 풀은 크기 클래스로 아레나를 매핑하며, 둘의 용도가 다르므로 서로를 트리거하지 않습니다.

아레나는 트래픽 서지 시 확장되며, 서지 종료 후 유휴 블록이 여전히 매핑된 페이지를 점유합니다. 각 코어에는 실행자의 회수 tick이 이미 있으므로, 풀은 `ReclaimHook`으로 등록하기만 하면 되고 자체 타이머나 백그라운드 스레드를 가질 필요가 없습니다; 1초의 해상도는 유휴 메모리 회수에 충분하면서도 회수 자체를 부하로 만들지 않습니다. 회수는 풀이 아닌 실행자에 연결됩니다: 유휴 판정에 통일된 시계 출처가 있고, 풀 자체는 타이머를 보유할 필요가 없으며, 자신이 어떤 실행 중 루프에 있다고 가정할 필요도 없습니다.

소켓 디스크립터는 한 번만 등록할 수 있으며, `Unbound`는 소비형 `adopt`로 이 제약사항을 타입 시스템에 반영합니다: 핸들은 값 기반으로 전달되며, 인수 후 원래 값은 더 이상 존재하지 않습니다. 풀 상태는 단일 코어에 속하고, `NetBufPool`의 `!Send + !Sync`는 스레드 간 공유를 컴파일 오류로 만듭니다; 코어 간에는 `Unbound`만 이동하며, 그 내장 원시 핸들은 `Send`입니다. 이렇게 하면 원자 카운터나 잠금 없이, 정확성은 동시성 원어리가 아닌 소유권으로 보장됩니다.
