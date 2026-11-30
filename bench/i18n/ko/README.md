# hio_bench

hio 컴포넌트의 크로스 런타임 벤치마크 평가 스위트. `buf`, `slab`, `queue`, `spawn`(크로스 코어 메시 워킹 및 블로킹 오프로딩 포함), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` 총 14개 벤치마크 그룹 모두 hio 구현에 연결되어 경쟁 제품과 동일 머신에서 비교.

각 대상 호스트는 실제 하드웨어에서 네이티브로 실행되며, 이종 시뮬레이터로 대체하지 않습니다: 컴파일 능력이 있는 호스트는 자체에서 컴파일하여 실행하고, `build: false`의 순수 실행 디바이스(예: `6t`)는 `build.js`가 지정한 빌드 머신에서 크로스 컴파일하여 산출물을 실기에 배포한 후 네이티브로 실행합니다. 결과는 호스트별로 JSON으로 수집하고, 병합 시 결정론적 지문을 검증한 뒤 최종적으로 문서의 성능 섹션으로 렌더링합니다.

Linux 호스트에서 커널이 `io_uring`을 지원하지 않는 경우(예: `6t`의 Linux 4.9), 모든 `hio` 시나리오는 자동 `epoll` 폴백으로 실행됩니다; `compio`와 `monoio`는 해당 호스트에서 스킵되며 Linux의 `parity`에는 영향을 주지 않습니다. 스킵된 행은 0으로 위장하지 않고 결과에 `meta.skip_reason`을 포함하며, 문서 상세에는 "해당 없음"으로 표시하고 원인을 부기합니다. 실행 시점에 드러난 장애도 한 행만 손실됩니다: 테스트 케이스가 측정 스레드에서 예외를 던진 경우(예: 커널이 소켓 거부)에 벤치마크 프레임워크가 해당 패닉을 포착하여 해당 행 전체를 스킵으로 기록하고 원인을 명시하며, 나머지 행은 계속 측정됩니다. 다중 호스트 수집이 한 곳의 환경 문제로 무효화되지 않습니다. Direct I/O 행은 등록 시점에 목표 디렉토리를 실측합니다: `HIO_BENCH_DIRECT_DIR`으로 지정된 디렉토리가 우선하고 독점이며, 미지정 시 시스템 임시 디렉토리, `/var/tmp`, 현재 디렉토리 순으로 탐색합니다; `O_DIRECT`(Linux)/`F_NOCACHE`(macOS)/`FILE_FLAG_NO_BUFFERING`(Windows) 중 하나라도 실패하면 `reg.skip`으로 처리하며, 절대 페이지 캐시로 폴백한 뒤 `direct = true`로 표시되지 않습니다. `compio`의 Linux 리액터 메타는 `io_uring`으로 기록되며, 더 이상 `epoll`으로 오표기되지 않습니다.

## 공정성 및 메타데이터

각 행 결과에는 `meta`가 포함됩니다: 구현 라이브러리 버전, 컴파일 특성, 런타임 스레드 수, 하위 리액터(`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), Direct I/O 여부, SIMD 여부, 스킵 사유, 그리고 `hio` 런타임에서 실제로 적용된 하드웨어 프로파일 요약 `meta.profile`.

`meta.profile`은 `Runtime::profile()`과 `Runtime::cap()`이 보고하는 실제 적용값을 기록하고, `preset`은 요청한 등급을 별도로 기록합니다. 필드로 `preset`(`balanced` / `latency` / `throughput` / `low_memory`), `page_byte`과 `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode`과 `poll_us`, `net_busy_poll_us`, `napi`, 그리고 능력 비트 `cap_sqpoll` / `cap_iopoll` / `cap_napi`를 포함합니다. 커널이 거부하거나 다운그레이드한 `SqPoll` / `IoPoll` / NAPI는 폴백된 `interrupt`과 `napi = false`로 표시되며, 요청값을 사실처럼 기록하지 않습니다.

단일 머신 내에서 먼저 `direct`, 스레드 수, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, 능력 비트, `sq_cap` 및 `max_blocking`이 모두 동일한 그룹 내에서 가속비를 계산하며, Direct I/O와 페이지 캐시, 단일 스레드와 멀티스레드, 또는 다른 하드웨어 프로파일의 행을 동일한 평균에 포함하는 것은 금지됩니다. 크로스 호스트 집계는 호스트와 무관한 의도 키(시나리오, direct, 스레드 수, preset, 폴링 전략, NAPI 및 능력 비트)로 병합하며, `page_byte`, `sq_cap`, `max_blocking`은 로컬 공평성 키에서만 유효합니다; 따라서 호스트별 페이지 크기나 링 깊이가 달라도 하나의 기하평균으로 집계되며, 서로 덧셈이 안 되는 여러 그룹으로 나뉘지 않습니다. `profile`이 없는 경쟁 제품 행은 동일 시나리오의 기본 `hio` 행 그룹을 상속하여 대조군이 여전히 유효하게 유지되며, `meta`가 전혀 없는 과거 캐시는 별도 구데이터 그룹으로 분류되어 실측 프로파일과 혼합 계산되지 않습니다. `reqwest`와 `hyper`는 각각 독립된 행으로 표시되며, 동일한 상위/하위 클라이언트로 병합되지 않습니다. 원본 상세 데이터는 모든 행과 메타데이터를 보존하여 조건별 재검증이 가능하도록 합니다.

### 하드웨어 등급 및 NAPI 대조

`net/tcp_echo_64b`는 기본 `hio` 행 외에도 명시적 프로파일 대조 3개와 NAPI 대조 1개를 별도로 등록하며, 모두 독립 구현 접미사를 사용하므로 기존 기본 행 ID와 행 의미는 변경되지 않으며 기본 평균에도 포함되지 않습니다:

- `hio-latency`: `.preset(ProfilePreset::Latency)`, 타임 휠 틱 간격을 축소하고 인플라이트 버짓을 조임; 프리셋은 폴링 모드를 파생하지 않음.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)`, 링 깊이 증가와 인플라이트 예산 확장.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)`, 링 깊이와 블로킹 풀 상한 축소.
- `hio-napi`: 프로브 실행 시 프로파일을 읽고 `napi = true`를 설정하고 소켓 바이스폴링 예산을 지정하며, 드라이버가 실제 빌드 시 NAPI를 등록합니다. Linux에서만 커널이 등록을 수락하는 경우(`Runtime::profile().napi`가 true)에 측정하며, 그렇지 않으면 해당 행은 `meta.skip_reason`에 원인을 기록하고 상세에서 "해당 없음"으로 표시되며, 전체 벤치마크 실행이 실패하지 않습니다.

상기 대조 행과 기본 `hio` 행은 상세 테이블에 나란히 표시됩니다; 개요의 기하평균은 경쟁 제품과 동일 그룹의 기본 행만 집계하며, 프로파일과 NAPI 행은 기본 평균에 혼합되지 않습니다.

개요는 먼저 모든 비교 가능한 시나리오와 분류의 기하평균 가속비를 제시하고, 시나리오별로 가장 빠른 hio 구현, 최적 경쟁 제품 및 양측 중앙 레이턴시를 나열합니다. 단일 호스트 결과인 경우 측정된 호스트를 직접 명시하며, 다중 호스트 집계로 위장하지 않습니다.

NAPI는 기본적으로 비활성화되며, 명시적 등급도 대조 행에만 적용됩니다; 기본 `RuntimeBuilder::new()`는 여전히 `Balanced` 등급을 따르며 기본 행의 ID와 의미는 변하지 않습니다. 새로운 대조 행이 추가되면 레지스트리 지문이 변경되므로, 결과 병합 시 모든 호스트에서 동일한 빌드로 전체 재실행해야 합니다.

${ ./bench/overview.md }

## 시나리오

- `buf`: 할당/해제(64B~1MB 4단계), 핸들 클론, 구간 뷰, 쓰기 패딩. `hio_buf`는 `Vec`와 `bytes`와 비교. 할당, 풀 취득, 구간 뷰와 `bytes`/`hio_buf`의 핸들 클론은 바이트를 이동하지 않으며 초당 작업 수만 보고합니다; `Vec`의 전역 복사 및 쓰기 패딩만 바이트 속도로 보고합니다.
- `slab`: 슬롯 등록/해제와 핫 키 조회. `hio_slab`의 조밀 `Slab`은 세대 검증을 안 하는 `slab`과 비교; 세대 지원 `GenSlab`과 페이지형 `PagedSlab`은 동일하게 세대 검증을 하는 `slotmap`과 대조하며, 보호 레이어 자체의 오버헤드와 경쟁 제품이 세대 안전성을 위해 지불하는 비용을 각각 확인할 수 있습니다.
- `queue`: 단일 스레드 왕복, 크로스 코어 SPSC 및 4P4C 선풍. 용량 1024의 `SpscRing`, `MpmcRing`, `OneSpsc`를 `crossbeam-queue`의 `ArrayQueue`와 비교하며, SPSC 링은 `rtrb`와도 대조; 무한 분할 `SpscSeg`, `MpmcSeg`는 `SegQueue`와 비교; 크로스 코어 시나리오는 배치당 65536개 메시지로 고정 배치 타이밍을 사용하며, 표의 단일 소모 시간과 테일 레이턴시는 해당 배치 소모 시간이고 스루풋은 초당 메시지로 환산합니다. 크로스 코어 배치에서는 상주 워커 풀에 태스크만 전달하고 스레드를 재생성하지 않습니다.
- `spawn`: 빈 작업 생성 및 조인, 양보 왕복, 64 작업 일괄 생성, 크로스 코어 메시 원격 워킹, 단일 및 64 병행 블로킹 오프로딩. `hio_exec`은 `tokio`(단일 스레드 및 멀티스레드), `smol`, `compio`와 비교하며 Linux에서 `monoio` 추가; `spawn/remote_wake`는 `hio_mesh::Sharded`가 4개 상주 샤드 간에서 로테이션으로 전달; `spawn/blocking_round`와 `spawn/blocking_batch64`는 `hio_exec::spawn_blocking`이 `tokio::task::spawn_blocking`과 비교하며, 양측 모두 런타임 기본 블로킹 풀 폭을 유지(hio 기본 상한 16, tokio 기본 512). 멀티스레드 `tokio` 행은 `tokio::spawn`을 통해 일괄 작업을 실제로 워크-스티얼링 워크 스레드에 전달하며, `LocalSet`에서 공전하지 않습니다.
- `timer`: 수면 조립 후 취소, 1000개 규모 동시 수면 일괄 만료, 이미 준비된 요청의 timeout 패스. 가상 시계 시나리오(`timer/fire_batch_virtual`, hio와 시간 정지 tokio)와 실제 월시계 시나리오(`timer/fire_batch`, 나머지 런타임)은 다른 시나리오 ID를 사용하며, 리포트는 두 종류의 시계를 동일한 비교에 넣지 않습니다; 각 시나리오의 `Work::Op` 일괄 카운트(배치 × 병행 수)는 모든 런타임에서 일관됩니다.
- `sync`: 무경쟁 머뷸스락, ReadWriteLock 공유 읽기와 독점 쓰기, 시그널, oneshot, 유계 mpsc, 알림 핑퐁. `hio_sync`와 `tokio::sync`는 각자 자신의 런타임과 스택으로 비교합니다.
- `signal`: 매 라운드 자체에게 신호를 한 번 보내고 도달을 대기하며, 커널 전달과 런타임 워킹 경로를 측정. `hio_signal`은 `SIGUSR1`, `tokio::signal`은 `SIGUSR2`를 사용하며, 두 핸들러가 동일 프로세스에서 공존 가능합니다; Unix에서만 해당 시나리오를 등록.
- `chan`: 블로킹 전체 매트릭스 — 용량 1(spsc) 및 경계 100, 무계 × `spsc`, `mpsc`(1/2/4/8/16 프로듀서), `mpmc`(2/4/8/16 대칭 팬아웃), `select`(폴링/무작위/편향 3전략), 가중 `multiplex`, 1만 가드 대기 그룹과 비동기 oneshot; 동일 스택 비동기 비교는 tokio 현재 스레드에서 실행. 경쟁 제품은 `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`이며, `hio_chan`은 연결 완료. 블로킹 배치의 프로듀서/컨슈머는 상주 프로세스 레벨 워킹 풀을 사용하며, 배치 내에서 작업만 전달하고 매 라운드 `pthread_create`를 하지 않습니다. `chan/rt_*`에는 동일 스택 비동기 매트릭스가 추가로 있습니다: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, 파킹 집중형 `rt_spsc_park`, `rt_mpsc4_park`(용량 1, 메시지당 필수 파킹) 및 강제 비대칭 프로토콜 대조 행 `rt_spsc_park_asym`, `rt_mpsc4_park_asym`(구현 이름 `hio-chan-asym`; 용량 1에서 `ASYNC_SC_MAX_BOUND`는 기본적으로 대칭 SC를 선택하므로 대조 행은 반대쪽을 강제해야 비용 표기가 가능), 및 스루풋 행의 강제 SC 대조 `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc`(구현 이름 모두 `hio-chan-sc`); 메시지 수, 용량 및 프로듀서/컨슈머 위상은 블로킹 매트릭스와 일치하며, 기존 블로킹 행의 정체성은 변경되지 않습니다. `rt_select4_typed_rr`와 `rt_select4_rr`은 동일 프로토콜 동일 파라미터이며, 선택기를 단일형 `TypedSelect`로 교체할 뿐입니다; `rt_*_local_b100`은 `!Send` 로컬 엔드포인트를 사용하며 단일 스레드 `HioCore`에만 등록; park 두 행과 스루풋 행의 `_sc` 대조는 "소용량은 대칭 SC, 대용량과 무계는 비대칭"이라는 선택 규칙을 함께 지키며, `./tool/benchGuard.js`는 두 행의 중앙값 비율로 실행 가능한 회귀 임계값을 제공합니다. 경쟁 제품 기준: `hio_chan`의 async 엔드포인트는 `hio_exec`에서 실행되며, `select`는 `SelectMode::Rr`, `multiplex`는 네 개 독립 링의 `Multiplex`, `oneshot`은 네이티브 oneshot; `tokio`의 spsc/mpsc는 `tokio::sync::mpsc`를 사용하고, `rt_select4_rr`와 `rt_multiplex4`는 모두 네 개 독립 채널에서 로테이션 시작점의 `tokio::select!`(취소 안전, 메시지 유실 없음), `rt_oneshot`은 `tokio::sync::oneshot`을 사용하고, `rt_mpmc4_b100`은 mpsc 수신 측이 클론 불가로 `skip_reason`을 함께 스킵; `async-channel`, `kanal`과 `crossfire`는 네이티브 4-웨이 비동기 select/multiplex가 없으며, 그 `rt_select4_rr`/`rt_multiplex4`는 네 개 독립 유계 채널에서 실제 pending인 형평성 `select`(회전 시작점으로 네 개의 `recv` future 폴링, 4-웨이 모두 준비되지 않으면 전체 waker 등록 후 `Pending` 반환, `try_recv` + `yield`로 블로킹 위장하지 않음)를 사용하고, `rt_oneshot`은 독립 전송 작업이 수신 측 실제 pending를驱动; `async-channel`/`kanal`의 oneshot은 `bounded(1)`로 단일 핸드오프를 모의합니다.
- `net`: 64B 에코, 64 연결 동시 에코, 4KiB 4계층 프록시, 64KiB 파이프 스트림, 연결 설정 속도, UDP 핑퐁, 64패킷 UDP 벌크, `net/udp_managed_64`(동일 루프백 서버에서 관리형 풀링 수신과 고전적 호출측 버퍼 수신의 비교), Unix 도메인 에코 및 4코어 에코 메시. `std::net`, `tokio`, `smol`, `compio`(Linux에는 `monoio` 추가) 및 `hio_tcp`/`hio_udp`/`hio_uds`의 동일 시나리오 비교; `hio` 연결은 배치 간 재사용, 모든 TCP 소켓에 `TCP_NODELAY` 활성화, 전량 `write_all`, EOF `got == 0` 검사 및 종료 정리 수행. 왕복당 1회 또는 소켓 버퍼가 매만 1회마다 피어를 웨이크업해야 하는 시나리오(단일 연결 에코, 4KiB 4계층 프록시, UDP 핑퐁, 64패킷 UDP 벌크, 연결 설정 속도, 즉 `net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) 및 두 가지 파이프 스트림 scene(`net/tcp_pipe_64k`, `net/uds_echo_64k`)는 클라이언트와 서버 태스크가 동일한 런타임 스레드를 공유하게 하여 `tokio`/`smol`/`compio`의 피어 모델과 일치시키고, 스레드 간 웨이크업에 따른 스케줄링 지연이 전송 비용에 포함되지 않도록 함. 64 연결 에코(`net/tcp_echo_multi_64`)와 `net/udp_managed_64`의 관리형/고전적 두 행은 여전히 서버를 독립 런타임 스레드에 상주: 클라이언트 웨이크업마다 수십 건의 인플라이트 작업이 동반되며, 1회 웨이크업이 이미 전체 배치에 상계됨. `net/tcp_echo_multi_64`의 `hio` 동작은 2 스레드(클라이언트 1 + 서버 1), `std` 동작은 연결당 1 스레드 총 64 스레드이며, 해당 행은 단핵 비동기 모델만 측정하여 동일 코어 수 모델과 혼산하지 않음. `compio`/`monoio`에 미구현된 multi/proxy/udp-batch 행은 `skip_reason`에 명시적으로 불가로 기록됨.
- `fs`: 64MiB 순차 읽기(1MiB 블록), 4KiB 랜덤 읽기(핫 페이지 캐시), 64MiB 순차 쓰기(1MiB 블록), 파일 스위치, 4×4KiB 일괄 벡터 쓰기, 추가 hio 측 4KiB Direct 랜덤 읽기, 4KiB Direct 랜덤 쓰기와 QD=16 하이 큐 디PTH Direct 읽기. `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs`와 `hio_fs` 동일 머신 비교; 버퍼는 측정 루프 밖에서 사전 할당하고 크로스 배치 재사용, 쓰기 목표에 명시적 `truncate`. 임시 파일은 RAII 가드 삭제: 쓰기 목표는 테스트 케이스 해제 시, 공유 데이터 파일은 전체 실행 종료(panic unwind 포함) 시 일괄 삭제. 시나리오 이름의 `1m`, `4k`는 블록 길이를 의미; 순차 읽기와 순차 쓰기는 각 64MiB 이동.
- `req`: HTTP/1.1과 HTTPS Keep-Alive 재사용 연결, 16 동시 요청과 64KiB 응답 본문, 서버는 측정 배치 밖 상주이며 비동기 `reqwest`/`hyper` 클라이언트는 블로킹 API로 폴백하지 않음. 클라이언트는 각각 `hio::req`, 상위 비동기 `reqwest`(`resp.bytes().await`)와 하위 `hyper 1.x`. `hyper`는 tokio current-thread(`hyper-ct`)와 4 워커 멀티스레드(`hyper-mt`) 두 행이 있으며, `hio`/`reqwest`와 동일 루프백 서버, 동일 HTTP/1.1 연결 재사용, 동일 TLS 공급자(rustls + ring)를 사용하고 session ticket 비활성화; `reqwest`와 `hyper`는 각각 마킹, 병합되지 않음. 리포트는 요청당 월시계 시간(`ns_med`)과 초당 요청 수를 보고, 대용량 응답 본문 행은 바이트 스루풋으로 집계.
- `tls`: TLS 1.3 완전 핸드셰이크(`tls/handshake_full`), 세션 복원 핸드셰이크(`tls/handshake_resume`), 4KiB 에코, 16MiB 단방향 스트림. `hio_tls`은 `hio_tcp` 위에서 `tokio-rustls`와 비교; 서버는 독립 스레드와 런타임 사용, 완전 핸드셰이크 그룹은 세션 티켓 비활성, 복원 그룹은 서버가 티켓 발급, 클라이언트는 동일 세션 스토리지 재사용; 에코와 단방향 스트림은 첫 배치 연결 수립 후 크로스 배치 핫 연결 재사용, 전송만 측정하여 핸드셰이크를 매 샘플에 혼합하지 않음. 모든 소켓에 `TCP_NODELAY` 활성화.
- `dns`: 정적 레코드 히트, 루프백 UDP 풀-링크 조회, 64 동시 동일 이름 조회와 순수 인코딩/디코딩 마이크로 벤치마크. `hio_dns`는 극단적 `tokio` 베이스라인과 비교: 히트 시나리오는 원시 해시 테이블로 하한, 조회 시나리오는 캐시 비활성으로 인코딩, 송신/수신 및 디코딩의 실제 오버헤드만 측정; `dns/singleflight_64`는 hio가 64 대기자를 1개 인플라이트 조회로 병합하는 것을 검증하며, tokio 베이스라인은 64개 데이터그램 송신. `dns/codec_encode_query`와 `dns/codec_decode_reply_a4`는 동일 이름과 동일 4개 A 레코드 패킷을 사용하여 `hio_dns` 스택 인코딩/디코딩과 `hickory-proto` 0.25 비교. `hickory-resolver`는 두 번째 캐시/전송/싱글플라이 기본값이 완전히 다른 완전 비동기 DNS 스택을 도입하므로 여전히 연결하지 않음.
- `mock`: `hio_mock` 풀-링크 에코 회귀와 카오스 오버헤드 배수, 경쟁 제품 없음.

## 통합 벤치마크

trait는 인터페이스: 동기 시나리오는 `SyncCase` 구현, 비동기 시나리오는 `Drive` 어댑터에서 한 번 작성하여 모든 런타임에 인스턴스화, 채널 라이브러리는 토폴로지에 따라 `ChanLib`(블로킹), `MpmcLib`(멀티 컨슈머) 또는 공용 `RtLib`(비동기 엔드포인트, 블로킹과 `rt` 매트릭스가 동일 flavour를 공유하여 두 부본을 유지하지 않음)를 구현. 경쟁 제품은 `bench-라이브러리명` 피처로 개별 크롭하고, `bench` 피처는 전체 포함; `monoio`는 Linux의 `bench-monoio` 피처에서만 컴파일하여 Darwin/Windows 의존도 그래프에 포함되지 않습니다.

로컬 빠른 반복:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

벤치마크 바이너리는 `bench` 프로필을 사용: 해당 프로필의 `panic = "unwind"`는 사전 컴파일된 표준 라이브러리와 일치하며, `release` 프로필의 `immediate-abort`는 `core` 재빌드가 필요.

`--filter`는 시나리오명, `--imp`는 구현명으로 서브스트링 필터링하며 중첩 가능. 단일 구현만 실행하면 `sample`, `perf` 프로파일링과 결합하기 용이. `--exact`는 두 가지를 전체 문자열 동등 비교로 변경: 일부 시나리오명은 동반 시나리오의 접두사(`chan/rt_spsc_b100`와 그 강제 SC 대조 `chan/rt_spsc_b100_sc`)로, 서브스트링 필터는 반드시 두 행을 동시에 선택하며 프로세스 레벨 카운트는 행으로 분해할 수 없어 전체 문자열 매칭으로만 단일 행을 선택할 수 있습니다. `--sec`는 단일 타이밍 샘플의 목표 초를 설정하며 0.001~1 사이 값만 허용하고, 범위를 벗어나면 즉시 오류 종료, 조용한 절단 없음; 필터 후 측정 가능한 케이스가 없으면 동일한 방식으로 논비제로드 코드로 종료하고 더 넓은 `--filter`를 사용하도록 안내합니다.

`--out`이 지정한 리포트 파일은 각 케이스 완료 시마다 한 번씩 다시 작성되며, 단일 케이스가 죽을 경우 이미 완료된 케이스는 여전히 파일에 보존되어 카테고리별 재실행 결과와 병합 가능합니다; 정상 종료만 전체 라운드 완료를 의미하며, 수집기는 여전히 종료 코드와 레지스트리 지문으로 결과 사용 가능성을 판정합니다.

멀티호스트 실기 벤치마크(호스트 목록은 `~/.config/action/bench.js`의 내보내기 배열):

```sh
bunx rs.bench            # 전체 호스트
bunx rs.bench -H local   # 로컬만
```

원클릭 벤치마크 및 문서 렌더링(지문 검증, SVG 업로드, 오프라인 재렌더링 포함):

```sh
./bench/bench/bench.js                 # 전체 호스트
./bench/bench/bench.js --local         # 로컬のみ
./bench/bench/bench.js --host n1,sea   # 지정 호스트
./bench/bench/bench.js --render --offline
```

각 호스트가 독립적으로 실행됩니다: 한 호스트의 실패가 다른 호스트에 영향을 주지 않으며, 실패한 호스트는 이전 결과로 리포트에 표시되지 않습니다. 스크립트는 렌더링 완료 후 실패 원인을 나열하고 0이 아닌 종료 코드로 종료합니다.

## 프로세스 레벨 증거

`./tool/perfAudit.js`는 정상 중위값으로 답할 수 없는 증거를 수집하고, 출력은 `target/perf/<run_id>/<host>/`에 고정되며, 종료 또는 시그널 수신 시 임시 디렉터리를 정리합니다:

```sh
./tool/perfAudit.js hyperfine   # 콜드 스타트: net/tcp_conn_rate 및 fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine`은 `--prepare`로 우선 `sync; echo 3 > /proc/sys/vm/drop_caches`를 사용하며, 커널이 거부하면 더 긴 프리웜으로 다운그레이드; `asm`은 `hio --bench audit_atomic` 빌드 산출물에 `objdump`로 지정 심벌의 기계 코드를 추출(`--package/--bench/--example`으로 목표 변경 가능); `mca`는 동일 심벌을 `llvm-mca`에 전달하여 병목 테이블 출력; `strace`는 `epoll_wait`/`io_uring_enter`/`read`/`write` 등 시스템 콜 횟수 집계. `--runs`는 양의 정수 검증, `--warmup`은 비부정 정수 검증, `--symbol`은 쉼표 필터 후 최소 1개 심벌 유지; 실제 실행된 서브커맨드만 해당 출력 하위 디렉토리 생성. 툴은 로컬 네이티브 컴파일 필요; 원격 호스트는 현재 통일 라우팅이 없어, SSH로 목표 머신에서 네이티브 실행 가능(`tool/testRun.js` 등 실행 래핑은 아직 `perfAudit.js`에 연결되지 않으며, 후속 연결 예정).

## 부하 무관 단일 단위 작업량

`./tool/insBench.js`는 `perf stat`으로 한 시나리오가 얼마나 많은 일을 하는지 세지, 얼마나 걸렸는지를 재지 않습니다: 이웃 프로세스, 터보 부스트 및 주파수 상한이 `ns_med`를 수십 %포인트 변동시킬 수 있으나 명령어 수는 변하지 않습니다. 따라서 "변경이 실제로 더 절약되는지" 판단할 때는 이 도구를 사용하고, "사용자가 얼마나 대기하는지" 판단할 때 `ns_med`를 사용합니다.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat`는 벤치마크 프로세스 전체를 커버: 프리웜, 캘리브레이션과 측정 샘플은 동일한 행을 실행하므로, 툴은 `hio_bench`의 샘플링 구조(`iter`, `lat_iter`, `retry_cnt`)로 프로세스가 실제로 처리한 단위 수를 재구성한 후 메시지당(또는 바이트당, 작업당) 명령 수, 사이클 수, 분기 수, 분기 오류와 L1 미스를 환산. `--repeat`는 중앙값 취하고 반복 간 변동계수 제공: 동일 빌드에서 명령 수 변동은 보통 1% 이내, 세션 간은 캘리브레이션 계단 비중 차이로 약 2% 시스템 편차 가능. `--base`는 베이스라인과 현재 바이너리를 라운드별 교차 측정하여 단일 라운드 순차 실행보다 드리프트에 강함.

`--check`는 내장 자체 검증을 실행합니다. 방향: 단일형 `TypedSelect`는 이종 `Select`보다 적은 일을 해야 합니다(로컬 409.7 대 452.0 명령/메시지, 비율 0.907). 알려진 이득: 셀렉터 wake-up 수정 전후 두 바이너리를 3라운드 교차, 명령 수 541–553에서 458–462로 감소(−16.6%), 사이클 수 −19.0%, `ns_med`의 −23%와 동향; 동일 빌드 반복 변동계수 0.02%–1.1%.

벤치의 필터 기본은 서브스트링 매칭, 카운팅은 전체 프로세스이므로 한 번에 한 행만 측정할 수 있습니다: 여러 행에 매칭되면 도구는 자동으로 `--exact`로 재시도하고, 여전히 선택되지 않으면 오류를 보고하며 희석된 잘못된 수를 제시하지 않습니다. `perf_event_paranoid`이 지나치게 높으면 동일한 방식으로 오류 종료하며, 조용히 0을 반환하지 않습니다.

## 지표

각 항목은 먼저 일괄 샘플링 윈도우를 채울 때까지 반복 수를 캘리브레이션한 후, 15개 샘플을 측정하고 리포트에 중앙값, 중앙 절대 편차, P05, P95, 그리고 별도 128회 단일 작업 탐색에서 얻은 P50 / P99 / P999 테일 레이턴시를 보고; 단일 작업이 플랫폼 시계 그레인보다短时면, 탐색은 자동 일괄 작업에 대해 측정 후 환산하며 `lat_iter`에 일괄 기록하여 나노초급 작업이 0으로 양자화되는 것을 방지. 고정 배치 시나리오(예: 전체 파일 스캔)는 단일 작업 분리가 불가하여 일괄 샘플의 상위 테일로 대체하고 필드를 완전하게 유지(`lat_iter` 0). 스루풋은 `Work` 단위로 출력: 바이트 행은 대역폭, 메시지 행은 msg/s, 작업 행은 바이트 속도 위장하지 않음. 샘플의 절대 편차가 중앙값의 10%를 초과하거나, P95가 중앙값의 1.5배(일시적 스토프)를 초과하면, 최대 2개 그룹 재측정하여 분산이 작은 그룹을 채택하며, 재측정 횟수는 행에 기록하여 공유 머신의 일시적 점유가 집계에 혼입되지 않도록 함. 동일 시나리오에 여러 hio 구현이 등록된 경우, 집계는 그중 가장 빠른 하나를 최선 경쟁 제품과 비교. 진행은 표준 에러로, 표준 출력은 수집기 읽기를 위해 순수 JSON 유지.

코어 간 블로킹 채널 시나리오에서는 스레드 스케줄링 권한이 운영체제에 있으며, 동일 빌드가 서로 다른 두 가지 웨이크업 패턴에 안정적으로 떨어질 수 있고 이에 따라 1라운드 중앙값이 배 단위로 달라질 수 있습니다. 2배 미만의 격차는 1라운드만으로 판정하기 어려운 만큼, 반복 수집하거나 `--sec`를 높인 뒤에 비교해야 합니다.

${ ./bench/detail.md }
