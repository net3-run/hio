[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio의 DNS 해석 계층. 단일 코어 비동기 런타임에서 도메인 쿼리를 완료하며, `getaddrinfo`와 같은 동기 블로킹 호출을 더 이상 스레드 풀에 대행을 하지 않는다. 소켓은 [hio_net](https://docs.rs/hio_net)에서 제공되고, 송수신 드라이버 계약은 [hio_trait](https://docs.rs/hio_trait)에서 정의된다.

쿼리 패킷은 고정 스택 버퍼에 기록되고, 응답은 원본 패킷 위에서 인플레이스로 파싱된다. 파싱 결과는 TTL 기준으로 코어 내 캐시에 저장되며, 동일한 도메인의 동시 쿼리는 네트워크 패킷을 한 번만 전송한다. 듀얼 스택 도메인은 RFC 8305에 따라 `A`와 `AAAA`를 병렬로 해석한 뒤, 교차 주소 목록으로 연결 경합을 수행한다.

## 핵심 기능

- 힙 할당 없는 인코딩/디코딩: `encode_query`가 문제를 512바이트 스택 배열에 기록하고, `decode_reply`가 응답을 인플레이스로 읽는다. 압축 포인터는 엄격한 뒤쪽 점프만 허용하며, 점프 횟수, 대상 경계, 이름 길이 모두 상한이 있어 악의적인 순환 포인터는 `PointerLoop` 또는 `MalformedPkt`를 반환한다.
- 컴팩트 TTL 캐시: 고정 상한의 이중 연결 LRU로, 슬롯은 빈 대기열에서 재사용되며 캐시가 상한에 도달하면 더 이상 확장되지 않는다. 각 항목은 절대 만료 시각을 기록하고, 1 Hz 회수 훅이 만료 항목을 제거한다.
- 인플라이트 쿼리 병합: 동일한 `(도메인, 유형)`에 대한 동시 쿼리는 하나의 `Notify`를 공유하며, 최초 호출자만 네트워크에 접근하고 나머지 호출자는 웨이크업 후 동일한 결과를 읽는다. 리더가 취소되더라도 타임아웃 결과가 게시되어 후속 호출자가 영구 대기하는 일이 없다.
- 듀얼 스택 경합: 먼저 `AAAA`와 `A`를 동시에 쿼리하고, 성공한 패밀리를 즉시 사용한다. `A`가 먼저 성공하면 다른 패밀리는 50ms 추격 시간을 얻고, 한 패밀리가 실패하거나 비어 있으면 다른 패밀리는 자체 쿼리 타임아웃까지 대기하며 단일 패밀리 실패로 조기에 중단하지 않는다. 연결 시 IPv6, IPv4를 번갈아 정렬하고 250ms 간격으로 시도를 시작하며, 유일한 인플라이트 시도가 실패하면 즉시 다음 주소를 시작하고, 최초 성공 연결은 패배한 모든 태스크를 취소하여 해당 소켓을 회수한다.
- UDP와 TCP 두 경로: 일반 응답은 UDP로 처리되며, `tcp` 기능이 활성화되고 드라이버가 `TcpDriver`를 구현한 경우 절단 플래그가 있는 응답은 자동으로 2바이트 길이 접두사의 TCP 쿼리로 전환된다.
- 시스템 설정: `load_system_cfg`가 `/etc/resolv.conf`와 `/etc/hosts`를 읽는다. 파일이 없으면 `127.0.0.1:53`과 빈 호스트 테이블로 폴백하며, 샌드박스 및 Miri 환경에서도 동작이 동일하다.

## 모듈 구조

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` 및 압축 포인터 방어.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` 및 `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU 슬롯 테이블 및 인플라이트 쿼리 병합.
- `src/resolver.rs`: `Resolver`로, 호스트 테이블, 캐시, UDP 쿼리 및 TCP 폴백을 담당한다.
- `src/eyeball.rs`: 주소 교차, 듀얼 스택 해석 경합 및 연결 경합.
- `examples/dns_resolve.rs`: 해석, 주소 교차 및 경합의 완전한 데모.

## 사용 예시

다음 완전히 실행 가능한 예시는 `examples/dns_resolve.rs`에 해당한다:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## 해석 인터페이스

`Resolver::resolve`는 호스트 테이블, TTL 캐시, 인플라이트 병합, UDP 쿼리의 순서로 값을 조회하여 요청된 유형의 주소 목록을 반환한다. 도메인 이름은 소문자로 통일되고 끝의 마침표가 제거되며, IP 리터럴은 자기 자신을 직접 반환한다.

`Resolver::resolve_auto`는 `tcp` 기능이 활성화된 경우 사용 가능하다. 먼저 동일한 UDP 경로를 거쳐, 절단 플래그를 수신하면 자동으로 TCP 쿼리로 전환하고, 완전한 결과를 동일한 캐시에 기록한다.

`connect_happy`도 `Resolver::resolve_auto`를 통해 듀얼 스택 주소를 해석하므로, 절단된 UDP 응답은 먼저 TCP를 완료한 뒤 연결 경합에 진입한다.

`Resolver::new`는 시스템 클록과 기본 캐시를 사용하며, `Resolver::with_cache`는 사용자 지정 캐시를 받아 테스트나 기존 결과 공유에 유용하다.

## 코덱 인터페이스

`QType`은 `A` 또는 `AAAA`를 나타낸다. `encode_query`는 호출자의 512바이트 배열에 재귀 쿼리 하나를 기록하고 길이를 반환하며, `decode_reply`는 트랜잭션 번호, 응답 비트 및 압축 포인터를 검증하고 절단 플래그, 최소 TTL, 주소 레코드를 추출한다.

## 설정 인터페이스

`DnsCfg`는 네임서버 목록, 호스트 테이블, 단일 타임아웃, 재시도 회수를 저장한다. 기본 타임아웃은 250ms, 재시도는 2회다.

`parse_resolv_conf`와 `parse_host_file`은 순수 텍스트 파싱 함수로, 파일시스템에 접근하지 않는다. `load_system_cfg`는 플랫폼 파일을 읽어 설정에 채우며, 파일이 존재하지 않으면 루프백 서버와 빈 호스트 테이블을 유지한다.

## 캐시 인터페이스

`DnsCache`는 `QueryKey`를 키로 주소 목록을 저장한다. `insert`는 초 단위 TTL로 기록하고, `get`은 읽고 LRU 순서를 갱신하며, `evict_expired`는 만료 항목을 즉시 정리한다. 캐시 생성 시 이미 코어 컨텍스트에 있으면 1 Hz 회수 훅이 자동 등록된다.

## 경합 인터페이스

`interleave_addr_li`는 IPv6, IPv4를 번갈아 목표 주소 목록을 생성한다.

`race_resolve`는 두 패밀리의 주소를 병렬로 해석하며, 먼저 도달한 패밀리는 즉시 사용되고 다른 패밀리는 50ms 추격 시간을 얻는다.

`race_connect`는 주어진 간격으로 하나씩 연결 시도를 시작하며, 최초 성공 결과가 반환되면 나머지 태스크를 취소한다.

`connect_happy`는 `tcp` 기능이 활성화된 경우 사용 가능하며, 해석, 주소 교차, 연결 경합을 하나의 호출로 통합하여 승리한 스트림과 상대 주소를 반환한다.
