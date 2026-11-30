# hio

크로스 플랫폼 코어당 싱글스레드 저메모리 비동기 런타임으로, 저장 엔진과 다중 경로 네트워크 전송을 위해 특별히 설계되었습니다.

각 실행 코어는 독립된 사설 이벤트 루프와 메모리 풀을 실행하며, 핫패스에서 원자 연산과 잠금 경쟁을 제거하고, 고동시성 피크가 지나면 운영 체제로 유휴 물리 메모리를 자동으로 반환합니다.

## 핵심 특징

- 싱글코어 스케줄링: 56바이트 바이어스드 카운팅 태스크 헤더, 2KB 고정 레디 링과 인트루시브 오버플로 연결 리스트의 조합, 4KB 비트맵 계층형 타이머 휠을 사용하며, 싱글코어 상주 메모리는 64KB 미만이고 핫 패스에는 원자 명령이 전혀 없습니다.
- 물리 페이지 탄성적 회수: 4KB 마이크로페이지 이중 비트맵 슬롯 테이블과 단조 세대 하한 오인 방지, 5단계 페이지 정렬 버퍼 풀이 슬라이딩 수위 기준 물리 메모리를 자동으로 반환, 10만 유휴 커넥션 사용자 메모리 13MB 미만.
- 네이티브 풀플랫폼 드라이버：Linux는 최신 커널（5.1+）에서 기본적으로 `io_uring`을 사용하며 커널 오프로드를 유지하고，구형 커널 또는 제한된 컨테이너에서는 자동으로 `epoll`로 폴백합니다。`RuntimeBuilder::backend` / `Backend` 또는 `HIO_LINUX_BACKEND`로 지정할 수 있고，`Runtime::backend()`로 실제 백엔드를 조회합니다；macOS는 빅/리틀 코어 서비스 레벨 및 이벤트 바이트 힌트를 적용하며；Windows는 제로바이트 프로브와 스레드 없는 입출력 링을 통합합니다。각 플랫폼은 독립 패키지화로 격리 컴파일됩니다。
- 플랫폼 적응형 튜닝：빌드 시 저전력、cgroup CPU 쿼터 및 NUMA 로컬 노드를 탐지하여 자동으로 인터럽트 대기 방식으로 전환하고、커널 폴링 스레드를 피하며 로컬 노드에 링 큐를 할당합니다；블로킹 스레드는 플랫폼에 따라 격하됩니다（macOS 백그라운드 서비스 레벨、Windows EcoQoS、Linux 에너지 효율 코어 세트로 제한），`HIO_LOW_POWER`、`HIO_CGROUP_CPU_QUOTA`、`HIO_NO_NUMA_LOCAL`로 오버라이드할 수 있습니다。
- 기능 직교 슬라이스: 네트워크 기반, 스트리밍 전송, 데이터그램, 로컬 도메인 소켓, 파일 입출력, 도메인 이름 해석, 암호화 전송 및 하이퍼텍스트 요청이 상호 분리되어 있으며, 필요에 따라 기능을 활성화하고 미사용 모듈은 컴파일 오버헤드 제로.
- 순수 소유권 대여: 전체 스택이 소유권 대여 및 매니지드 윈도우 제로카피 모델 기반, 암호화 스트림은 이중 버퍼링 없는 인플레이스 암호화/복호화 및 커널 오프로드 지원, 요청 엔진은 인라인 사이트 키와 워드 폭 벡터 스캔 사용.

## 성능 평가

`tokio`, `smol`, `compio`, `monoio` 및 각종 채널, 큐, 바이트 버퍼 라이브러리와 11대의 실제 머신에서 동일 머신 비교를 수행하며, Linux(x86_64, aarch64), macOS, Windows를 대상으로 총 100개의 비교 가능한 시나리오를 다룹니다.

최적 경쟁 제품 대비 기하 평균 가속비(1보다 크면 hio가 더 빠름):

| 플랫폼 | 호스트 수 | 가속비 |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

동기화 프리미티브, 도메인 이름 확인, 시그널, 타이머 및 태스크 스폰은 뚜렷하게 앞서는 반면, 네트워크 소형 패킷 에코와 슬롯 테이블은 여전히 뒤처지며, 격차와 개선 항목은 [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)에 기록되어 있습니다. 분류별 집계, 시나리오별 비교 및 머신별 상세 내역은 [평가 보고서](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)를 참조하십시오.

## 계층별 패키지 구조

프로젝트는 31개의 워크스페이스 멤버를 포함합니다：6개 레이어와 POSIX 기반 레이어 합계 30개 핵심 crate，그리고 크로스 런타임 벤치마크 스위트 `hio_bench`가 추가로 있습니다。

1. 컨트랙트 레이어：`hio_trait`（버퍼 분해 프로토콜、하드웨어 토폴로지、코어 간 웨이크업 및 직교 드라이버 트레이트）。
2. 베이스 레이어：`hio_slab`（침범형 링크드 리스트 및 마이크로 페이지 슬롯 테이블）、`hio_buf`（생 포인터 분해、비원자 슬라이스 버퍼、5단계 메모리 풀 및 범용 스트림 조합자）、`hio_queue`（프로세스 간 무잠금 공유 메모리 링、시퀀스 로크 슬롯 테이블 및 주소 대기 동기화）。
3. POSIX 기반 레이어：`hio_posix`（Linux 및 macOS 백엔드가 공유하는 POSIX 래퍼）、`hio_linux_sys`（두 가지 Linux 이벤트 루프가 공유하는 시스템 프림이티브）、`hio_fsblock`（블로킹 파일 엔진）、`hio_reactor`（두 가지 POSIX 이벤트 루프가 공유하는 레디 엔진）。
4. 백엔드 레이어：`hio_uring`（제로 래핑으로 `io_uring` 링에 직접 연결）、`hio_linux`（`io_uring`과 `epoll` 자동 적응）、`hio_epoll`、`hio_mac`、`hio_win`、순수 메모리 결정적 카오스 테스트 백엔드 `hio_mock` 및 베어메탈 백엔드 `hio_bare`。
5. 스케줄링 레이어：`hio_exec`（단일 코어 이벤트 루프 및 지연 시작 블로킹 풀）、`hio_sync`（스택 인라인 제로 힙 할당 동기화 프림이티브）、`hio_mesh`（필요 시 지연 할당 코어 간 채널 메시）、`hio_chan`（블로킹 및 비동기 무잠금 채널）。
6. 도메인 레이어：`hio_signal`、`hio_net`、`hio_tcp`、`hio_udp`、`hio_uds`、`hio_fs`、`hio_dns`、`hio_tls` 및 `hio_req`。
7. 파사드 레이어：`hio_macro`（순수 표준 라이브러리 제로 의존성 프로세스 매크로）및 최상위 정적 조립 파사드 `hio`。
8. 벤치마크 스위트：`hio_bench`（크로스 런타임 벤치마크）。

## 사용 및 인터페이스

태스크 분할 및 아키텍처 진화는 [issue](https://atomgit.com/net3/hio/tree/main/issue)를 참조하십시오. 퍼사드 패키지의 패키지 이름은 `hio_runtime`이고, 라이브러리 이름은 `hio`입니다.

패사드는 기본적으로 `macro`만 활성화합니다. 아래 싱글코어 예제는 `req` 피처를 활성화해야 합니다(암묵적으로 `tcp`, `dns`, `tls`, `fs` 포함), 멀티코어 예제는 `tcp` 피처를 활성화해야 합니다.

싱글코어 극간소 실행 예:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // 클라이언트를 생성하고 HTTPS 요청을 보내며, 응답 본문 전체를 읽습니다
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

멀티코어 대칭 리스닝 예(크로스 코어 큐 오버헤드 제로):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // 리스닝 주소를 바인딩하고 재사용
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // 호스팅 윈도우로 수신한 후 제로카피로 원본 그대로 다시 쓰기
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
