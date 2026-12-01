[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio의 스레드 로컬 HTTP 클라이언트입니다.

URL과 연결 풀, HTTP/1.1 메시지, HTTP/2 멀티플렉싱, HPACK, DNS, TLS, JSON을 같은 계층에 배치하지만 각 구성 요소는 독립적입니다: 각 연결은 하나의 코어에만 속하며, 상태는 `Rc`, `RefCell`, `Cell`로 관리되고, 핫패스에 락과 원자 연산이 없습니다.

상위 계층에서는 일반 클라이언트처럼 `get`, `post`, `.await`를 작성할 수 있고, 하위 계층은 여전히 단일 코어 연결 풀과 멀티플렉싱 연결을 재사용합니다. 미들웨어는 Rust 2024의 `AsyncFn`으로 조합되며, 전체 체인은 컴파일 타임에 단일화되어 `Box<dyn ...>`을 생성하지 않습니다.

## 핵심 특징

- 단일 코어 락 프리: 연결 풀, 스트림 테이블, 트래픽 윈도우 모두 스레드 소유권으로 모델링되어 코어 간에 공유되지 않습니다.
- 연결 재사용: HTTP/1.1 유휴 연결은 사이트별로 회수되며, `keep-alive` 응답이 완전히 배수된 후 자동으로 풀에 반환됩니다. HTTP/2 연결은 사이트별로 상주하며 재사용됩니다.
- 프로토콜 자동 협상: TLS는 `AlpnPolicy`에 따라 `h2`와 `http/1.1`을 제공하며, 핸드셰이크 후 `alpn_protocol`에 따라 멀티플렉싱 또는 메시지 기반 연결을 선택합니다. 평문에서는 HTTP/2 사전 지식을 직접 사용할 수 있습니다.
- 제로拷贝 업로드: `.body_file(file, offset, len)`는 평문 또는 커널 오프로딩 연결에서 `send_file`을 사용하고, 사용자 영역 TLS에서는 자동으로 암호화 읽기/쓰기로 회귀하여 레코드 보안을 절대 우회하지 않습니다.
- 제로拷贝 수신: HTTP/2의 `chunk_managed`는 풀링된 프레임 블락을 직접 반환하고, HTTP/1.1은 연결 읽기 윈도우에서 한 번 복사한 후 즉시 윈도우를 반환합니다.
- 단일화 미들웨어: `AsyncFn`, `Next`, `pipe`, `Middleware`가 제로 박싱 파이프라인을 구성하며, 재시도, 타임아웃, 인증 헤더 모두 컴파일 타임에 인라인됩니다.
- 엄격한 메시지 보호: 충돌하는 `Content-Length`, `Transfer-Encoding`과 `Content-Length` 동시 존재, obs-fold 등 요청 스미싱 위험은 모두 거부됩니다.
- 선택적 JSON: `json` 기능이 활성화되었을 때만 `sonic-rs`를 도입하며, 기본 빌드에는 JSON 의존성이 없습니다.

## 빠른 시작

다음 예시는 `examples/req_basic.rs`에 해당하며, 결정론적 시뮬레이션 백엔드에서 키어프리 서버를 시작하고, 재시도 미들웨어, 인증 헤더 미들웨어, 스레드 로컬 `get`/`post`, `into_buf`를 순차적으로 데모합니다.

```rust
//! 결정론적 시뮬레이션 백엔드에서 실행되는 HTTP/1.1 데모입니다.
//!
//! 프로그램은 먼저 프로세스 내에서 키어프리 서버를 시작하고, 재시도 미들웨어가 작동하도록 첫 번째 응답을 의도적으로 잘라냅니다.
//! 이후 타입화된 클라이언트와 스레드 로컬 편의 함수를 각각 통해 요청을 전송합니다.
//! 실제 소켓에 접근하지 않으므로 모든 플랫폼에서 즉시 실행됩니다.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// 데모 서버가 한 번에 읽을 수 있는 최대 바이트 수입니다.
const READ_CHUNK: usize = 4096;

/// 연결이 정상 상태일 때 서버가 반환하는 응답 본문입니다.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // 첫 번째 요청은 잘린 응답을 만나고, 재시도 미들웨어가 새 연결을 열어 성공합니다.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // 헤더 미들웨어가 일반 요청에 필드 하나를 주입합니다.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // 편의 경로에서는 스레드 로컬 기본 클라이언트를 사용합니다.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // 미들웨어 생성자는 단순한 값입니다. 이 줄은 클라이언트를 보유하지 않고도 헤더 보조 값을 구성할 수 있음을 데모합니다.
    let _mid = header_mid("x-example", "value");
  });
}

/// 더 많은 바이트를 읽어서 `buf`에 쓰며, 입력이 끝나면 `false`를 반환합니다.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// 요청 헤더를 하나 읽고 그 길이를 반환합니다.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// 키어프리 요청을 처리합니다. 첫 번째 응답은 의도적으로 잘립니다.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## 기능 스위치

기본값으로 선택적 의존성은 활성화되지 않습니다.

- `json`: `sonic-rs` 인코딩/디코딩을 활성화하고, `.json_body()`, `Response::json()`, `DefaultResponse::json()`을 추가합니다.
- `tls`: `hio_tls`와 `rustls`를 활성화하고, HTTPS, ALPN 협상, `ClientBuilder::with_tls_cfg`를 추가합니다.
- `ktls`: `tls` 위에 TLS 레코드 계층을 Linux 커널로 위임하여, 핸드셰이크 후 연결이 사용자 영역 TLS 상태를 차지하지 않습니다. 커널에 `tls` 모듈이 로드되지 않으면 자동으로 사용자 영역으로 회귀합니다.

`Cargo.toml`의 의존성에서 필요에 따라 활성화합니다. 예: JSON과 TLS를 동시에 활성화: `features = ["json", "tls"]`.

## 클라이언트

`ClientBuilder::new(driver)`는 드라이버를 인수로 받아 빌드 후 클론 가능한 `Client`를 반환합니다. 클론은 참조 계수를 한 번 증가시킬 뿐이며, 모든 핸들은 연결 풀, 파서, TLS 설정을 공유합니다.

자주 사용하는 설정:

- `with_timeout(Duration)`: 전체 요청의 기본 기한이며, `.timeout()`은 요청별로 오버라이드할 수 있습니다.
- `with_pool_cfg(PoolCfg)`: 사이트별 및 전역의 유휴 연결 상한, 유휴 수명입니다.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto`, 또는 `H2PriorKnowledge`입니다.
- `with_default_header(name, value)`: 요청에 해당 필드가 없으면 주입합니다.
- `with_max_redirect(u32)`: 기본값 5. 0으로 설정하면 리다이렉트를 따르지 않습니다.
- `with_resolver(Resolver)`: 기본 DNS 리졸버를 대체합니다.
- `with_clock(Rc<dyn Clock>)`: 유휴 타임스탬프에 사용되는 시계를 대체하며, 결정론적 테스트에서는 시뮬레이션 드라이버를 전달합니다.
- `with_tls_cfg(ClientConfig)`: 호출자가 구성한 rustls 설정을 사용합니다. 빌드 시에도 `alpn_protocols`를 오버라이드하고 트래픽 키 추출을 활성화합니다.
- `with_root_cert(der)`: 기본 설정에 DER 신뢰 앵커를 추가합니다.

기본 TLS 설정의 루트 인증서 세트는 비어 있으며, HTTPS에는 신뢰 앵커 또는 완전한 설정을 명시적으로 제공해야 합니다. 그렇지 않으면 서버 인증서를 검증할 수 없어 핸드셰이크가 실패합니다.

```rust
// system_root_li()는 플랫폼 인증서 저장소를 읽고 CertificateDer 목록을 반환합니다.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der)만 호출하여 단일 신뢰 앵커를 추가할 수도 있습니다.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client`는 `get`, `post`, `put`, `delete`, `head`, `request(method, url)`을 제공합니다. `RequestBuilder`의 메서드는 모두 체이닝 방식입니다:

- `header(name, value)`: 필드를 추가하며, 이름은 통일적으로 소문자로 변환됩니다.
- `body_buf(impl IoBuf)`: 가시적 접두사를 메모리 본문으로 복사합니다.
- `body_local(LocalBuf)`: 메모리 본문을 직접 전달하며 복사를 하지 않습니다.
- `body_file(file, offset, len)`: 파일 구역을 요청 본문으로 사용합니다.
- `timeout(Duration)`: 이번 요청의 기한을 오버라이드합니다.
- `json_body(&T)`: JSON 본문으로 직렬화하고 콘텐츠 타입을 설정합니다.
- `send()`: 기본 파이프라인으로 전송합니다.
- `send_with(mid)`: `Client::execute` 바깥에 미들웨어를 한 층 더 감쌉니다.
- `into_request()`: URL만 파싱하여 `Request`를 반환하며, 사용자 정의 서비스 구성에 유리합니다.

`Response`에서 노출되는 API:

- `status()`: `StatusCode`이며, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()`, `is_informational()`을 제공합니다.
- `header(name)`: 이름으로 첫 번째 필드를 찾으며, 대소문자 구분 없이 검색합니다.
- `header_li()`: 와이어 순서대로 모든 필드 뷰를 반환합니다.
- `chunk_managed()`: 다음 `LocalBuf` 분할을 반환하며, 종료 시 `None`을 반환합니다.
- `into_buf()`: 남은 응답 본문을 하나의 `LocalBuf`로 집계합니다.
- `json::<T>()`: 남은 응답 본문을 JSON으로 디코딩합니다.

요청 본문과 상태 코드 타입은 각각 `Body`, `Method`, `StatusCode`, `HeaderPair`입니다. `Method::custom`은 RFC 9110의 토큰 문법으로 사용자 정의 메서드를 검증합니다.

## 미들웨어

미들웨어는 `AsyncFn` 기반입니다: 서비스는 임의의 `AsyncFn(Request) -> Result<Response>`이고, 미들웨어는 `AsyncFn(Request, Next<&S>) -> Result<Response>`입니다. `pipe`가 둘을 조합하고, `Middleware`가 조합 결과를 계속 래핑하여, 전체 체인에 동적 디스패치가 없습니다.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

설정을 저장해야 하는 미들웨어는 `Mid`로 구현합니다: `run` 메서드는 내부 서비스를 제네릭 인수로 받아, 헬퍼 함수가 구체적인 서비스 타입을 명시할 필요가 없으며, 여전히 완전히 단일화됩니다.

- `retry_mid(RetryCfg)`: 멱등 메서드만 재시도하며, 기본 재시도 횟수는 2회입니다. `RetryCfg`는 `with_max_retry`, `with_delay`, `with_backoff`, `with_retry_if`를 지원하며, 내장 판정은 `UnexpectedEof`, 연결 리셋, 브로큰 파이프, 타임아웃을 포괄합니다. 응답 본문을 재전송할 수 없는 요청(열린 파일 등)은 재시도되지 않습니다.
- `timeout_mid(Duration)`: 한 번의 시도 기한이며, 초과 시 `ReqError::Timeout`을 반환합니다.
- `header_mid(name, value)`: 해당 필드가 없으면 주입합니다.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>`을 주입합니다.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with`는 원시 `AsyncFn` 미들웨어를 연결하고, `Middleware::with_mid`는 `Mid` 생성자를 연결하며, 둘은 상호 체이닝 조합할 수 있습니다.

## 스레드 로컬 기본 클라이언트

`install_default_client(client)`는 구체적인 클라이언트를 현재 스레드에 설치하고, `clear_default_client()`로 제거합니다. 이후에는 클라이언트를 명시적으로 보유하지 않고 자유 함수를 직접 호출할 수 있습니다:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

자유 함수에는 `get`, `post`, `put`, `delete`, `head`, `request(method, url)`이 포함되어 `DefaultRequestBuilder`를 반환하며, 전송 후 `DefaultResponse`를 얻습니다. 기본 슬롯은 `thread_local! { LazyCell<RefCell<Option<...>>> }`로 저장되며, 미사용 시에는 할당되지 않습니다.

이 편의 경로는 구체적인 드라이버 타입을 제거해야 하므로, 각 호출 시 로컬 퓨처를 박싱합니다. 타입화된 `Client`와 전체 미들웨어 파이프라인은 제로 박싱을 유지합니다. 클라이언트가 설치되지 않은 상태에서 전송하면 `ReqError::NoDefaultClient`를 반환합니다.

## 연결 재사용 및 프로토콜 협상

HTTP/1.1 연결은 사이트별로 `ConnPool`에 저장됩니다. 응답 본문이 완전히 배수되고 `keep-alive`가 유효한 경우, 리스가 `mark_reusable`로 풀에 반환됩니다. 조기 폐기, 프로토콜 오류, 타임아웃 연결은 즉시 닫힙니다. 실행자의 1 Hz 회수 훅은 만료된 유휴 연결을 정리하며, `Client::idle_conn_cnt()`, `idle_site_cnt()`로 풀 상태를 관찰할 수 있습니다.

HTTP/2 연결은 사이트별로 단일 코어 맵에 저장되며, 동일 연결의 여러 요청은 각각 독립적인 `H2Stream`을 보유합니다. 연결이 `GOAWAY`를 수신하거나 전송 실패 또는 닫힌 경우, 다음 조회 시 제거되고 필요 시 새로 생성됩니다. 맵에는 사이트 상한이 설정되어 있으며, 초과 시 먼저 사용 불가능한 연결을 제거합니다.

프로토콜 선택 시:

- 평문 + `H2PriorKnowledge`: `TcpStream`을 직접 분리하고 HTTP/2 사전 지식을 전송합니다.
- 평문 + 기타 정책: HTTP/1.1을 사용합니다.
- TLS: 핸드셰이크 후 ALPN을 읽습니다. `h2`가 협상되면 TLS 스트림을 분리하여 HTTP/2로 전환하고, 그렇지 않으면 HTTP/1.1을 사용합니다.

URL 호스트가 IPv4 또는 IPv6 리터럴이면 DNS 조회 없이 직접 연결하고, 기타 호스트는 RFC 8305의 Happy Eyeballs v2에 따라 처리합니다: AAAA와 A를 병렬로 조회하고, 패밀리별로 교차 정렬하며, 250ms 간격으로 다음 연결을 시도합니다. 첫 번째 성공자가 승리하고 나머지 시도를 취소합니다. 한 패밀리의 조회 실패 또는 빈 결과는 다른 패밀리에는 영향을 주지 않습니다.

리다이렉트는 기본 최대 5회까지 지원하며, 301, 302, 303, 307, 308을 지원합니다. 303과 301/302의 비멱등 요청은 `GET`으로 전환되고 요청 본문이 폐기되며, 해당 본문을 설명하는 필드도 삭제됩니다. 307/308은 메서드와 재전송 가능한 요청 본문을 유지하며, 재전송이 불가능하면 응답을 원본으로 반환합니다. 상대 `Location`은 RFC 3986에 따라 병합되며, `#fragment`와 같은 순수 조각 참조는 현재 경로와 쿼리 문자열을 유지합니다. 크로스 오리진 점프 시 `authorization`, `cookie`, `proxy-authorization`, 구 `host` 필드가 삭제됩니다. 점프 횟수를 초과하면 `ReqError::TooManyRedirect`를 반환하고, `with_max_redirect`를 0으로 설정하면 리다이렉트를 따르지 않고 `3xx` 응답을 직접 반환합니다.

## 모듈 구조

- `src/client.rs`: 클라이언트, 빌더, 요청 및 응답, 기본 클라이언트 및 프로토콜 디스패치.
- `src/mid.rs`: `AsyncFn` 미들웨어, `Next`, `pipe`, `Middleware` 및 재시도, 타임아웃, 헤더 주입.
- `src/auth.rs`: URL 파싱 및 24바이트 인라인 authority.
- `src/pool.rs`: 사이트 및 총량 기반의 유휴 연결 풀 및 회수 훅.
- `src/h1.rs`: HTTP/1.1 메시지 스캐닝, 헤더 파싱, 청크 디코딩 및 요청 인코딩.
- `src/hpack.rs`: RFC 7541 정적 테이블, 표준 Huffman 인코딩/디코딩 및 4 KB 동적 테이블.
- `src/h2.rs`: RFC 9113 프레임 인코딩/디코딩, 양방향 트래픽 제어, 스트림 상태 머신 및 연결 진입점.
- `src/error.rs`: 통합 `ReqError`, 의존성 오류 투명 전달.
- `tests/client.rs`: HTTP/1.1, HTTP/2, 파일 업로드, 리다이렉트, JSON, 미들웨어, 기본 클라이언트 및 TLS 엔드투엔드 테스트 케이스.
- `tests/h2.rs`: HPACK 인코딩/디코딩, 프레임 상태 머신, 트래픽 제어, 취소 및 웨이크업 회귀 테스트 케이스.
- `tests/miri_mem.rs`: 취소, 반패킷 재시도, 100스트림 취소, 회수 제로화 및 1000 연결 밀도 감사.

## 테스트

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`의 시뮬레이션 부분은 Miri의 트리 번로와 엄격한 소스 체크 아래 실행됩니다. 실제 루프백 부분은 Linux와 macOS에서 1,000개의 키어프리 연결을 설정하고 `ktls_cnt`, `user_tls_size`, `rss_delta_kb`, `kb_per_conn`을 출력한 후, 디스크립터 수량이 시작점으로 복귀했는지 검증합니다. Linux에서 `ktls`가 활성화되고 커널에 `tls` 모듈이 로드된 경우, `ktls_cnt`는 1000, `user_tls_size`는 0이어야 하며, 그렇지 않으면 사용자 영역 TLS로 회귀하여 연결당 사용량이 2 KB 미만이어야 합니다.
