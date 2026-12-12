# hio_api

hio 스레드 로컬 비동기 런타임과 [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) 열 기반 바이너리 인코딩/디코딩을 기반으로 한 통합 HTTP(HTTP/1.1, HTTP/2, HTTP/3), 동적 인증서 캐시 및 스트리밍 배치 처리 프레임워크입니다.

RPC 요청은 모두 PUT을 사용하며, 입력, 출력 및 비즈니스 오류는 모두 icode로 인코딩합니다. 단일 요청에서 다중 동시 호출과 서버 측 스트리밍 푸시를 지원하며, 순수 약정 기반 제로 매크로 스캔을 통해 증분 열거형과 브라우저 측 호출 모듈을 자동으로 생성합니다.

## 설계 목표

- 다중 프로토콜 서버 통합: 기본적으로 HTTP/1.1을 제공하며, 기능에 따라 TLS, HTTP/2 및 자체 개발 QUIC, HTTP/3를 필요에 따라 활성화하여 일관된 라우팅 및 스트리밍 응답 추상화를 외부에 노출합니다.
- 스레드 로컬 제로 락 아키텍처: hio의 코어당 전용 이벤트 루프 모델을 유지하여 핫 패스에 코어 간 락, 원자적 연산 및 동적 분배 박싱을 도입하지 않으며, 미들웨어 체인은 컴파일 시점에 단일 상태로 고정됩니다.
- 그룹별 배치 처리 및 다중 스트리밍: 라우팅에 독립적 미들웨어를 마운트할 수 있으며, 동일한 라우팅의 동시 호출은 단일 PUT으로 묶어 전송됩니다. 서버는 동시 실행 후 완료 순서에 따라 명시적 프레임 분할로 스트리밍 응답을 다시 쓰고, 단일 호출에 대한 서버 측 지속적인 푸시도 지원합니다.
- 헤더 쓰기 배리어 메커니즘: 코드 생성기는 컴파일 시점에 인터페이스 시그니처에 SetCookie 또는 SetHeader가 포함되어 있는지 스캔하여 RpcHandler::writes_head를 생성합니다. 서버는 모든 헤더 쓰기 호출이 끝날 때까지 응답 헤더 플러시를 지연했다가, 모든 준비가 완료된 후 헤더를 통합 전송하고 스트리밍 출력을 재개합니다.
- 단일 코어 락 없는 동적 인증서 캐시: SNI에 따라 필요 시 인증서를 로드하고 동시 요청을 병합하며, 와일드카드 공유 및 만료 콜백을 지원합니다. 동일한 캐시 인스턴스는 ALPN에 따라 TCP 및 QUIC 서버 구성을 각각 출력합니다.
- 순수 약정 기반 제로 매크로 코드 생성: Rust 구문 분석으로 약정 디렉터리와 공개 비동기 함수를 스캔하여, 번호가 재사용되지 않는 함수 열거형과 디스패처를 증분으로 유지 관리하며, [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js)를 기준으로 필요에 따라 트리 셰이킹된 JS 모듈과 전체 타입 선언을 생성합니다.
- 무감각 자동 배치 통합 및 CAPTCHA 재시도: 브라우저 런타임은 라우팅에 따라 마이크로 태스크를 실행하여 자동으로 배치 통합을 수행하며, 서버 측 스트리밍 호출은 독립적으로 전송되고 취소가 가능합니다. CAPTCHA 상태 코드가 발생하면 팝업을 통합하지 않고 각 호출을 독립적으로 재시도하며, 요청 헤더를 통해 자격 증명을 다시 전달합니다.
- 중단 없는 재시작 및 우아한 종료: ShutdownFlag 신호를 통합하여 종료 시 대기열을 비우고, Linux를 위해 systemd와 연동하는 패킷 손실 없는 핫 리부트 프로세스를 제공합니다. TCP 마이그레이션 및 DCID 인코딩 기반 QUIC 커널 라우팅을 포함합니다.

## 모듈 구분

api 디렉터리에는 상위 RPC 키트만 유지합니다.

- api/core(hio_api_core): icode 기반 스트리밍 배치 처리 커널로, 명시적 응답 프레임 분할, State 상태 코드, Ctx 요청 컨텍스트 및 속성 읽기, 동일 배치 추출기 캐시, RpcHandler::writes_head 헤더 쓰기 배리어 및 StreamTx를 정의합니다.
- api/cookie(hio_api_cookie): 장치 쿠키 미들웨어 및 DeviceId 추출기로, 단일 i 쿠키에 고정 길이 식별자와 발급일이 포함됩니다.
- api/captcha(hio_api_captcha): CAPTCHA 재시도 자격 증명 추출기로, c 헤더의 패딩 없는 base64url을 디코딩합니다.
- api/gen(hio_api_gen / hio-api-gen): Rust 구문 스캔 및 코드 생성 명령줄 도구로, clap_args를 기반으로 파라미터를 파싱하여 증분 안정적 Func 열거형, 서버 디스패처, 프런트엔드 인코딩/디코딩 모듈 및 타입 선언을 생성합니다.
- api/js: 브라우저 측 런타임 _.js로, 마이크로 태스크 자동 배치 통합 큐, 스트리밍 프레임 분할 파싱, CAPTCHA 독립 재시도 및 상태 코드 훅을 제공합니다.

## 백엔드 인체공학

### 순수 약정 기반 제로 매크로 인터페이스 정의

[hpc](https://github.com/i18n-site/hpc)의 디렉터리 약정을 참조하여, 루트 디렉터리 아래 공개 하위 모듈을 스캔하면 해당 라우팅 그룹이 됩니다. 하위 모듈 내의 공개 비동기 함수는 비즈니스 함수에 프로세스 매크로를 주석으로 달지 않고 직접 인터페이스로 노출됩니다.

예를 들어 디렉터리 매핑은 다음과 같습니다.

- api/mod.rs의 pub mod pub_api는 라우팅 모듈 gen::pub_api로 노출됩니다.
- api/auth.rs의 pub async fn signin은 해당 그룹의 인터페이스로 노출됩니다.

파라미터는 타입에 따라 구문 분석 단계에서 자동으로 구분됩니다.

- &Ctx, SetCookie, SetHeader, StreamTx와 같은 프레임워크 원시 및 핸들은 프런트엔드 파라미터 목록에 포함되지 않습니다.
- 추출기는 모두 Ext를 통해 선언합니다. 예를 들어 Ext(user): Ext<AuthUser>와 같이, 비즈니스 타입은 전체 경로를 작성합니다(예: Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>). 서버 컨텍스트에서 자동으로 추출합니다.
- 나머지 모든 파라미터는 선언 순서에 따라 프런트엔드 호출 입력 파라미터로 매핑되며, 전체적으로 icode로 인코딩되어 전송됩니다.

비즈니스 함수 작성 예시:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// 단일 호출: 사용자 정의 오류 타입이 필요 없는 경우 두 번째 제네릭 파라미터를 생략
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// 사용자 정의 추출기 및 강력한 타입의 비즈니스 오류
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// 응답 헤더 쓰기 인터페이스: 시그니처에 SetCookie 또는 SetHeader가 포함된 경우 생성된 코드에서 writes_head를 true로 표시
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // CAPTCHA 상태 코드 반환 및 선택적 challenge 페이로드 포함
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // 비즈니스 오류는 ?를 통해 자동으로 강력한 타입의 오류 프레임으로 변환
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// 서버 측 스트리밍 푸시: StreamTx를 통해 항목을 지속적으로 전송
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // 클라이언트 연결이 끊어지면 send가 오류를 반환하고 즉시 종료하여 상위 태스크를 해제
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### 추출기 및 동일 배치 캐시

동일한 배치의 동시 호출은 요청 컨텍스트 Ctx를 공유합니다. 사용자 정의 추출기가 Extract를 구현하면 동일한 배치 내에서 TypeId에 따라 스레드 로컬 컨텍스트에 캐시되어, 여러 동시 하위 호출이 로그인 상태나 데이터베이스를 중복 조회하는 것을 방지합니다.

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // 프레임워크 상태 코드로 현재 하위 호출을 직접 중단
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### 헤더 쓰기 배리어 및 동시 실행

HTTP 응답 헤더는 첫 번째 응답 본문 블록이 전송되기 전에 반드시 전송되어야 하며, 그렇지 않으면 서버는 Set-Cookie를 추가로 보낼 수 없습니다.

코드 생성기는 비즈니스 함수 시그니처에 따라 RpcHandler::writes_head(&self, func_id: u32) -> bool를 생성합니다. 서버는 배치 내에 헤더 쓰기 호출이 있는지 여부에 따라 출력 모드를 전환합니다.

- 일반 배치는 헤더 쓰기 인터페이스를 포함하지 않으므로, 외부 미들웨어가 헤더를 작성한 후 즉시 HTTP 응답 헤더를 플러시하고, 하위 호출은 동시 실행 후 완료 순서에 따라 프레임을 다시 씁니다.
- 배치에 쓰기 헤더 인터페이스가 포함되면, 모든 하위 호출은 여전히 동시에 병행 시작되지만, 모든 쓰기 헤더 인터페이스가 종료되기 전까지는 HTTP 응답 헤더 전송이 보류됩니다. 먼저 완료된 일반 호출 프레임은 메모리 버퍼에 임시 저장되며, 마지막 쓰기 헤더 인터페이스가 완료되거나 조기에 종료되면 응답 헤더를 병합하여 즉시 전송하고, 이어서 버퍼를 비운 후 패스스루 스트리밍 출력을 복원합니다.

### 라우팅, 미들웨어 및 시작

라우팅은 체인형 제네릭 조립을 채택하여 일반 HTTP 라우팅과 그룹별 배치 라우팅의 공존을 지원합니다. 모든 라우팅과 미들웨어는 컴파일 시점에 단일화되어 조합되며, 동적 디스패치 오버헤드가 없습니다. 레이어는 등록 순서대로 안쪽에서 바깥쪽으로 감싸며, 나중에 등록된 레이어가 바깥쪽에 위치하여 요청을 가장 먼저 수신합니다.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // 공개 그룹: 장치 식별 쿠키 미들웨어 마운트
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // 인증 그룹: 필요에 따라 독립 미들웨어를 연결한 후 메인 라우팅에 통합
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // 일반 HTTP 라우팅
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // 공용 외부 미들웨어
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // 장치 쿠키 크로스도메인 시 자격 증명을 명시적으로 활성화해야 함
        .with_credential(true)
        // 인증 코드 재시도 헤더를 명시적으로 허용해야 함
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

하위 hio_srv::Server는 드라이버의 명시적 진입점인 Server::on(core, addr)과 Server::with_listener(listener)를 제공합니다. h3 기능이 활성화되면, with_alt_svc와 serve_h3(app, h3_cfg)를 통해 동일한 포트에서 HTTP/1.1, HTTP/2, HTTP/3를 동시에 서비스할 수 있으며, 동일한 라우팅, 미들웨어 및 종료 플래그를 공유합니다.

### 미들웨어 및 요청 유틸리티

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie)와 [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip)를 참조하여 스레드 로컬 미들웨어 및 추출기로 추상화했습니다. 장치 쿠키는 `hio_api_cookie`에서 제공하고, 일반 HTTP 미들웨어는 `hio_srv_mw`에서 제공하며, 인증 코드 자격 증명은 `hio_api_captcha`에서 제공합니다.

- CookieI: i 쿠키 하나만 사용하며, 값은 16바이트 장치 식별자에 고정 길이 4자 발급일을 결합한 것입니다. 쿠키가 없거나 유효하지 않을 경우 임의 바이트를 생성하여 base64url로 인코딩 후 배포합니다. 속성은 HttpOnly, Secure, Path=/, Partitioned이며, 유효 기간은 최대 400일로 설정됩니다.
- 자동 갱신: 발급일이 기본 약 12일 갱신 간격을 초과하거나 미래 시점에 있는 경우, 동일한 i를 재전송하고 발급일을 갱신합니다. 갱신 간격 내의 요청은 응답 헤더를 작성하지 않습니다. 엣지 프록시는 앞 22개 문자를 안정적인 라우팅 키로 사용합니다.
- 도메인 정책: 기본적으로 CookieDomain::AUTO_TLD를 사용하여 요청 Host에서 뒤쪽 주 도메인 라벨을 추출합니다(with_tld_level으로 라벨 수 조정 가능). CookieDomain::fixed로 고정 도메인을 지정하거나 CookieDomain::HOST_ONLY로 현재 Host에만 적용하는 것도 지원합니다.
- RealIp: 기본적으로 프록시 요청 헤더를 신뢰하지 않으며, .trusted() 호출 후 CF-Connecting-IP, X-Real-IP, X-Forwarded-For 우선순위로 클라이언트 실제 주소를 파싱합니다. 매칭되지 않거나 신뢰가 활성화되지 않은 경우 연결 상대 주소로 대체합니다.
- CaptchaToken: 재시도 요청 헤더 c의 base64url 인증 코드 자격 증명을 읽어 컨텍스트에 주입하여 인터페이스 검증을 지원합니다.
- Cors: CorsOrigin::Any, CorsOrigin::Echo, CorsOrigin::Fixed를 지원하며, OPTIONS 사전 검사를 자동으로 가로채 204를 반환합니다. 기본적으로 content-type만 허용하며, 인증 코드 헤더는 allow_header(hio_api_captcha::CAPTCHA_HEADER)를 통해 추가합니다.
- BodyLimit: 미들웨어 단계에서 요청 본문 바이트 길이의 상한을 검증하며, 초과 시 413 Payload Too Large를 반환합니다.
- TraceLog: 해당 Info 로그 대상이 활성화된 경우, 각 요청의 메서드, 경로, 상태 코드, 상대 주소 및 마이크로초 단위 소요 시간을 기록합니다.

## 라인 프로토콜 및 상태 코드

### 요청 및 응답 프레임 분할

요청 메서드는 PUT으로 고정되며, 요청 본문은 icode로 인코딩된 단일 CallLi입니다.

- id_li: 호출 시퀀스 번호 목록, 동일한 배치 내에서 시퀀스 번호가 중복되지 않음
- func_li: 함수 열거형 번호 목록
- arg_li: 해당 입력 파라미터의 icode 인코딩 바이트 목록

응답은 HTTP 200을 반환하며, HTTP/1.1 Transfer-Encoding: chunked 또는 HTTP/2, HTTP/3의 DATA 스트림 내에서 명시적 길이 기반 프레임 분할을 사용합니다. 파싱은 전송 계층의 패킷 분할 경계와 독립적입니다.

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

동일한 배치 내의 서로 다른 call_id는 실제 완료 순서대로 다시 작성됩니다. 서버 측 스트리밍 인터페이스는 동일한 call_id에 대해 StreamItem 프레임을 연속하여 여러 프레임 전송한 후, 마지막으로 StreamEnd 또는 오류 프레임을 보냅니다. call_id가 0이면, 전체 배치 디코딩 실패, 개수 또는 크기 초과 등 배치 수준의 프레임워크 오류를 나타냅니다.

### 상태 코드 정의

하위 계층은 u8로 단일 호출 상태를 나타내며, 프레임워크는 다음 의미를 예약합니다.

- Ok: 단일 호출 성공, 페이로드는 반환값의 icode 바이트
- StreamItem: 스트리밍으로 단일 데이터 항목 푸시, 페이로드는 항목 유형의 icode 바이트
- StreamEnd: 스트리밍 푸시 정상 종료, 페이로드는 비어 있음
- Err: 비즈니스 계층 오류 반환, 페이로드는 인터페이스 오류 유형의 icode 바이트
- Captcha: 사람-기계 인증 필요, 페이로드는 선택적 인증 코드 챌린지 데이터
- NeedSignin: 로그인하지 않음 또는 로그인 상태 만료
- NoPermission: 권한 부족
- RateLimit: 속도 제한 발생
- MissFunc: 함수 번호 미존재 또는 서비스 중단
- ArgsInvalid: 요청 본문, 입력 파라미터 또는 인증 코드 요청 헤더 디코딩 실패
- BatchLimit: 단일 배치 호출 개수 또는 페이로드 크기가 상한 초과
- Internal: 서버 측 예상치 못한 내부 오류
- MiddlewareErr: 미들웨어 거부 또는 실행 실패

### 인증 코드 재시도 메커니즘

여러 병행 하위 호출이 동시에 Captcha를 트리거하면, 프런트엔드는 인증 코드 팝업을 병합하지 않고 각 call_id별로 사용자가 등록한 비동기 인증 코드 함수를 독립적으로 트리거합니다. 자격 증명을 획득한 후 PUT 요청을 단독으로 재전송하고, HTTP 요청 헤더 c를 통해 base64url 자격 증명을 서버로 직접 전달합니다.

## 코드 생성 및 점진적 진화

### 스캔 및 명령 파라미터

명령줄 도구는 clap_args 기반으로 파라미터를 파싱하며, 지정된 소스 코드 디렉터리 내의 공개 모듈과 함수를 스캔합니다.

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- 위치 파라미터: Rust API 소스 코드 디렉터리 경로(mod.rs 또는 lib.rs 포함)
- --rs: 생성된 Rust 열거형, 라우팅 바인딩 및 디스패처 출력 디렉터리
- --js: 생성된 프론트엔드 인코딩/디코딩, 인터페이스 함수 및 타입 선언 출력 디렉터리
- --runtime: 생성 코드에서 프론트엔드 런타임 import 경로, 기본값 ./_.js
- --icode-pkg: 생성 코드에서 icode 기본 런타임 패키지 이름 import, 기본값 @i18n.site/icode
- --bigint-type: 지정된 타입 별칭을 BigInt 인코딩/디코딩(u64n 또는 i64n)으로 매핑, 쉼표 구분 또는 반복 전달 지원

### 증분 안정 열거형 및 인자 구조 생성

각 스캔 시 기존 생성 파일을 먼저 읽고 함수 전체 이름 기준으로 기존 번호를 정렬합니다; 신규 함수는 순차적으로 번호를 부여하며, 삭제된 함수는 주석으로 번호 자리 확보를 유지해 절대 재사용하지 않고, 추후 동일 이름 함수를 복원하면 원래 번호를 그대로 사용함으로써 그레이드 배포와 핫 리스타트 기간 중 이전/다음 버전 간 프로토콜 호환성을 보장합니다:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

비즈니스 함수의 프레임워크 매개변수를 제외한 인자에 대해 다음 규칙에 따라 자동 처리합니다:

- 비즈니스 인자가 0개이면 빈 페이로드를 바로 보내고 추가 구조체를 생성하지 않습니다.
- 유일한 비즈니스 인자 자체가 사용자 정의 구조체인 경우 해당 구조체를 그대로 재사용합니다.
- 단일 스칼라, 컨테이너 또는 열거형 인자, 다중 인자 함수 모두 생성 파일에서 숨겨진 인자 구조체를 자동 합성하여 icode 메타데이터 후주를 전달하고, 추후 끝에 선택 인자를 추가해도 기존 클라이언트 호환성을 깨지 않습니다.
- 비즈니스 함수가 &str 또는 &[u8]으로 인자를 수신하면, 생성된 인자 구조체는 라이프타임 매개변수를 자동으로 포함하고 요청 버퍼에서 제로-카피 borrow로 디코딩합니다; 끝의 연속 Option 인자에는 icode 기본값 마커가 자동 부착됩니다.

### 타입 가시성 추적 및 검증

스캐너는 각 라우트가 노출하는 인터페이스 루트 타입에서 시작해, 인자, 반환 값, StreamTx 엔트리 및 비즈니스 오류를 따라 모듈 및 워크스페이스 간 참조의 사용자 정의 구조체, 열거형, 타입 별칭을 하향 추적합니다:

- 인터페이스에서 실제로 도달 가능한 타입만 생성하며, 내부 비공개 데이터 구조는 프론트엔드에 노출되지 않습니다.
- 제네릭 구조체는 인터페이스 실인자에 따라 단형화되어 전개되며, type 별칭은 자동 투명 매핑됩니다.
- 필드의 skip 및 상수 default 속성을 동기화합니다; 기본값에 정적 평가가 불가능한 복잡한 식이 포함되면 스캔 시점에 오류를 발생합니다.
- 완전한 64비트 정밀도가 필요한 정수 타입에 대해, --bigint-type을 통해 지정된 별칭을 BigInt 인코딩/디코딩으로 매핑하여 브라우저의 이중 정밀도 부동소수점 정밀도 손실을 방지합니다.
- 도달 가능한 사용자 정의 타입에 icode의 Encode 또는 Decode derive가 누락되면, 스캔 단계에서 파일 경로를 직접 지정하여 오류를 발생시킵니다.

### JS 산출물 구조 및 주석 투과 전달

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js)의 정적 컴파일 스타일을 참조하여 순수 Rust로 프론트엔드 코드 생성을 구현하며, 호스트 Node 또는 Bun 런타임 의존성이 필요하지 않습니다:

- 구조체와 튜플은 기존처럼 긴밀한 위치 배열 표현을 사용하며, 컴파일 시 반복 사용되는 네이티브 조합자를 공유 _e.js와 _d.js로 추출하고, 동일 라인 서명 타입은 자동 재수출하여 재사용하며, 번들러의 tree-shaking과 결합합니다.
- 구조체에 대해 필드 인덱스 상수 객체를 동시에 생성하여, 배열 구조 분해와 인덱스 상수를 통한 필드 이름별 접근을 모두 지원하고, 제로 객체 래핑 오버헤드를 유지합니다.
- 페이로드 없는 열거형은 이름 있는 정수 상수 객체를 생성하고, 페이로드 있는 열거형은 구분 가능 튜플 유니언을 생성하며, 비즈니스 오류 열거형과 구조체는 해당 호출의 오류 디코더에 자동 바인딩됩니다.
- 각 인터페이스 파일은 ./_.js에서 기본 호출 프림이티브를 가져오고, 함수 번호, 인자 인코더, 반환 디코더, 오류 디코더를 자동 바인딩합니다.
- 완전한 .d.ts 선언 파일을 동시에 생성하며, TypeScript의 이름 있는 튜플을 이용해 모든 필드 이름, 필드 인덱스 상수 타입 및 열거형 변형 정의를 보존합니다.
- Rust 소스의 문서 주석을 추출하여 생성된 .js와 .d.ts의 함수, 매개변수, 구조체, 필드 및 열거형 변형에 자동 투과 전달합니다.

## 프론트엔드 인간공학

### 런타임 설정

프론트엔드 런타임 ./_.js가 State, StatusError 및 다음 환경 설정 훅을 내보냅니다:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// 인터페이스 기본 주소 또는 라우트 접두어 설정
setBase('/api')

// 선택: 배치 합류 상한 조정(기본값: 배치당 최대 64개 항목, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// 비동기 인증코드 팝업 로직 등록, 각 트리거 시 별도 호출하며 상호 병합하지 않음
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// 전역 상태 코드 훅 등록, 반환 값은 구독 해지에 사용할 수 있음
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### 비즈니스 호출 및 자동 배치 병합

생성된 프론트엔드 함수는 일반 비동기 함수와 동일하며, 런타임은 라우트별로 대기열을 유지하고, 마지막 선택 매개변수를 통해 signal과 headers를 전달하는 것을 지원합니다:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// 동일 이벤트 루프 내 동일 라우트로의 호출은 microtask를 통해 자동 병합되어 단일 PUT로 전송
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// 구조 분해 또는 구조체 인덱스 상수로 필드 접근 가능, 추가 래핑 객체 없음
const [uid, name] = user
console.log(uid, name, user[User.name])

// 강력한 타입의 비즈니스 오류는 자동 디코딩 후 throw
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('패스워드 오류')
  }
}

// 서버 스트리밍 푸시 반환값은 AsyncIterable이며, AbortSignal로 능동적 중단 지원
const ac = new AbortController()
for await (const chunk of complete('안녕하세요', { signal: ac.signal })) {
  processChunk(chunk)
}
```

배치 병합 및 직전송 규칙:

- 동일 라우트의 단발성 호출은 큐에 진입하고 첫 항목 추가 시 microtask를 스케줄링하여 일괄 플러시합니다; 큐 항목 수 또는 인코딩 바이트 수가 상한에 도달하면 즉시 선행 전송합니다.
- 인증코드 요청 헤더 c를 가진 재시도 호출, 단일 배치 바이트 임계치를 초과하는 대규모 페이로드, 서버 스트리밍 호출은 자동 배치 병합 큐를 우회하여 독립적으로 PUT 요청을 발화하고, 프론트엔드가 스트리밍 요청을 취소할 때 동일 배치의 짧은 호출을 오조작으로 끊는 것을 방지합니다.

## 동적 인증서 캐시

멀티 도메인 TLS 및 QUIC 시나리오를 위해 인증서 로딩 계약과 단일 코어 무잠금 캐시를 제공합니다:

- 스토리지 어댑터 분리: hio_cert_trait::CertLoader는 Send 제약을 요구하지 않아, 하위 계층이 스레드 로컬 연결 풀을 직접 보유할 수 있습니다; load는 선택적 SNI를 수신하며(SNI가 없으면 CertScope::Default 반환 가능), Exact 및 Wildcard 범위를 지원합니다.
- 동시 병합 및 도태: hio_cert::CertStore는 단일 코어 Rc 공유를 사용하며, 동시에 발생하는 동일 도메인 콜드 로딩을 단일 원천 조회로 병합하고 시간 초과로 제어합니다; S3-FIFO 및 LRU 도태 전략, 빈 결과 및 오류 네가티브 캐시, 백그라운드 정시 정리를 지원합니다.
- 만료 안전 삭제: 인증서 만료 감지 시 CertLoader::remove에 리프 인증서 SHA-256 지문을 포함하는 ExpiredCert를 전달하여, 동시 갱신 시나리오에서 새 인증서를 오삭제하는 것을 방지합니다.
- 프로토콜 간 재사용: 동일한 CertStore가 resolve_tcp와 resolve_quic를 통해 구성된 ALPN 목록에 따라 TCP와 QUIC 서버 구성을 각각 생성하고 캐시하며, SniResolve 인터페이스를 구현하여 TLS 핸드셰이크와 직접 연결합니다.

## 안정 종료 및 제로 인터럽트 재시작

### 종료 신호 및 연결 드레인

서버는 hio_signal::ShutdownFlag（Server::with_shutdown_flag 또는 패사드 Server::with_ctrl_c）를 통해 중단 및 종료 신호를 감시합니다：

- 신호를 받으면 즉시 새로운 연결 수락을 중단하고, 유휴 상태의 장시간 연결을 깨워 종료합니다. 동시에 활성 HTTP/2 및 HTTP/3 연결에 GOAWAY 프레임을 보내 클라이언트 이전을 알립니다.
- 진행 중인 요청과 활성 스트림이 drain_timeout 시간 내에 자연스럽게 완료되기를 기다린 후, 시간이 초과되면 남은 연결을 순차적으로 정리하고 프로세스를 종료합니다.

### Linux 핫 리스타트와 systemd 연동

Linux의 코어별 독립 이벤트 루프 아키텍처를 대상으로 hio_restart와 hio_quic_dcid가 협력하여 패킷 손실 없는 핫 리스타트를 구현합니다.

- 커널 분산 및 TCP 이전: 각 작업 코어는 SO_REUSEPORT를 통해 포트를 감시하며, Linux 환경에서는 KernelRouter가 공유 매핑 테이블을 생성하고 BpfProg(BPF_PROG_TYPE_SK_REUSEPORT)를 마운트합니다. 새 인스턴스가 준비되면 active_gen 세대 번호를 전환하여 새 연결이 새 프로세스로 유입되도록 하고, net.ipv4.tcp_migrate_req와 연동하여 아직 accept되지 않은 핸드셰이크 연결을 이전합니다.
- DCID 기반 QUIC 라우팅: QUIC 서버는 마법 숫자 버전, 세대 번호, 작업 코어 번호를 대상 연결 식별자 DcidRoute에 인코딩합니다. 업그레이드 기간 동안 eBPF 프로그램은 롱 헤더 핸드셰이크 패킷을 새 세대로 전달하고, 이전 세대를 포함하는 숏 헤더 데이터 패킷은 기존 프로세스의 해당 코어로 다시 전달합니다. 기존 프로세스는 HTTP/3 GOAWAY를 내려보내 클라이언트 이전을 유도합니다.
- systemd 연동 프로세스: 서비스 유닛은 Type=notify 모드를 사용하며, SdNotify를 통해 systemd에 Ready, Reloading, Stopping 상태를 보고합니다. 또한 Unix 도메인 소켓을 통해 BPF 매핑 테이블 파일 디스크립터를 전달한 후 기존 인스턴스에 데이터 비우기를 알립니다.
- 개발 환경 및 권한 제한 환경에서의 폴백: macOS 또는 CAP_BPF / CAP_NET_ADMIN 권한이 없는 환경에서는 Unix 도메인 소켓의 SCM_RIGHTS(handoff_listener)를 통해 리스닝 파일 디스크립터를 전달하는 방식으로 자동 다운그레이드하며, GOAWAY와 결합하여 연결을 정리합니다.
