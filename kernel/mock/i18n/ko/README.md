# hio_mock

hio의 결정론적 카오스 백엔드로, 싱글코어 이벤트 루프에 대해 재현 가능한 장애 주입, 순수 인메모리 파일系统及 네트워크, 그리고 수동으로 진행하는 시계를 제공합니다. 완료형 연산의 제출, 완료, 취소, 회수를 동일한 테스트 루프에서 처리하여 제로拷贝, 버퍼 대여, 페이지 회수 경로가 실제 커널 없이 반복적으로 검증되도록 합니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 싱글코어 장애 주입: 모든 작업이 동일 스레드의 드라이버에서 큐에 쌓이며, 시드 기반으로 순서 역전 완료, 짧은 전송, 관리 버퍼 고갈, 지연 완료를 주입합니다.
- 페이지 슬롯 테이블: `PagedSlab`은 4KB 페이지로 64개의 인플라이트 슬롯을 수용하며, 완전히 비어 있는 페이지는 지수 이동 평균 수위 기준으로 주기적 회수 또는 수동 회수 시 해제됩니다. 회수 시 `gen_floor`가 상승하며, 지연 완료는 재사용 슬롯에 적중하지 않습니다.
- 두 단계 제로拷贝: `tcp_send_zc`는 먼저 `MORE`가 포함된 완료를 받고 버퍼는 여전히 커널이 보유 중이며, 이후 `NOTIF`가 태스크를 깨우고 동일한 블록을 반환합니다. 태스크가 폐기되면 `hio_slab::RawGuard` 토큰이 소유권을 슬롯에 남기고, 알림이 도착해야 방출합니다.
- 기능 일치: `cap()`는 실제 구현의 기능만 선언하며, 인메모리 네트워크에는 커널 TLS 디스크립터가 없으므로 `ktls`는 false입니다.
- 순수 인메모리 백엔드: `MockFs`가 디렉터리 트리와 파일 내용을 저장하고, `MockNet`은 바이트 링으로 스트림 엔드포인트를 연결하며, 데이터그램은 배치 송수신, 세그먼트 오프로드, 연결된 송신(`udp_send_connected`/`try_send_connected`), TTL 및 명시적 혼잡 알림 비트를 지원합니다.
- 메모리 상태 신호 인주: `SignalState`가 슬롯 자유 리스트로 `MockSignal` 리스닝을 유지하고, `inject_signal`과 `inject_signal_err`가 신호 비트맵에 따라 래칭 전달과 장애를 처리하며, 연속 `await` 사이에 이벤트가 손실되지 않고 시스템 콜과 원자 명령이 불필요합니다.
- 수동 클록: `MockClock`은 OS 시간을 읽지 않으며, 테스트 루프가 단계별로 진행하고 드라이버는 각 단계를 고정 1ms씩 진행시킵니다.
- 시드 재현성: 동일한 `ChaosCfg` 시드는 동일한 장애 시퀀스를 생성하며, 카운터 및 슬롯 페이지 변화를 단계별로 비교할 수 있습니다.

## 파일 구조

| 파일                     | 내용                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | 모듈 내보내기, 공개 인터페이스는 모두 패키지 루트에서 가져옵니다.            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` 및 랜덤 스트림.                              |
| `src/clock.rs`           | `MockClock` 및 ms당 나노초 상수.                                             |
| `src/wake.rs`            | `MockWake`, 스레드 로컬 웨이크 등록 및 드라이버 번호.                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` 및 신호 슬롯 자유 리스트.                                |
| `src/topo.rs`            | `MockTopo` 및 고정 12 프로세서 레이아웃.                                     |
| `src/fs.rs`              | `MockFs` 순수 메모리 디렉터리 트리와 `MockFile` 핸들.                        |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` 및 `MockUnboundSock`. |
| `src/driver/`            | `MockDriver`, `MockPlatform`, 연산 큐 및 다양한 비동기 태스크.                        |
| `examples/mock_chaos.rs` | 전체 데모: 토폴로지, 제로카피, 취소, 파일, 대여 버퍼, 페이지 회수 및 클록.   |

## 사용 및 인터페이스

```rust
//! 싱글스레드에서 결정론적 카오스 백엔드를 구동: 시뮬레이션 토ポロジー를 탐측하고, 두 단계 제로拷贝로 송신하며,
//! 커널이 버퍼를 보유 중인 상태에서 future를 취소하고, 시뮬레이션 파일을 스트리밍하여 시뮬레이션 소켓에 전송하며,
//! 관리받는 수신 버퍼를 대여하고 4KB 슬롯 페이지를 축소합니다.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// 재현 가능한 장애 스트림의 시드.
const SEED: u64 = 0x5eed_cafe;
/// 제로拷贝 데모의 페이로드.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// 시뮬레이션 파일에 작성하는 페이로드.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// 관리받는 수신에 전송하는 페이로드.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// 시뮬레이션 1ms의 나노초 수.
const NS_PER_MS: u64 = 1_000_000;
/// 페이지 축소 데모에서 제출하는 슬롯 수로, 4KB 페이지 두 개를 초과.
const BURST_CNT: usize = 130;

/// 루프 스텝 사이에 `fut`를 폴링하여 완료될 때까지 대기.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// CPU 12개, 2개 노드의 토ポロジー와 한 번의 코어 배치를 출력.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// 두 단계 제로拷贝 송신을 실행하고 동일한 버퍼를 반환.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 1단계: 커널이 `MORE`를 전달하고 버퍼를 유지.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // 2단계: `NOTIF`가 future를 깨우고 동일한 버퍼를 반환.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// 커널이 버퍼를 보유 중인 상태에서 제로拷贝 future를 폐기.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // future는 사라졌으나, 슬롯은 여전히 버퍼를 보유.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// 시뮬레이션 파일에 작성하고 공간을 예약한 뒤 이를 스트리밍하여 시뮬레이션 소켓에 전송.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// 관리받는 수신 버퍼를 대여하고 주입된 소진을 허용.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// 여러 슬롯 페이지를 채운 뒤, 유휴 페이지를 할당기에 반환.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // 회수될 페이지의 지연 완료가 도착하고 폐기되기를 대기.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// 두 개의 시계를 읽고 드라이버 시간을 수동으로 진행.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// 카오스 엔진이 수집한 카운터를 출력.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

완전한 실행 가능한 데모는 [examples/mock_chaos.rs](https://atomgit.com/net3/hio/blob/main/mock/examples/mock_chaos.rs)를 참조하세요.

## 인터페이스

### 드라이버 및 플랫폼

`MockPlatform`은 `Platform`을 구현합니다: `probe_topo`는 `MockTopo`를 반환하고, `new_driver`는 드라이버와 웨이크 핸들을 반환합니다. 관련형 `Topo`, `Wake`, `Driver`는 각각 `MockTopo`, `MockWake`, `MockDriver`입니다.

`MockDriver`는 전체 테스트 루프의 상태를 보유하며, 생성한 스레드에서만 사용할 수 있습니다.

- `new` / `with_chaos`: `DriverCfg`로 조용한 드라이버를 생성하거나, 명시적 혼돈 설정을 함께 사용합니다. 둘 다 `Rc<Self>`와 `MockWake`를 반환합니다.
- `tick`: 임시 큐를 인플라이트 목록에 전달하고 한 단계 진행하며, 현재 단계에서 완료된 작업 수를 반환합니다.
- `advance_clock` / `now_ns`: 수동 진행 또는 시뮬레이션 시간 읽기.
- `chaos_stat`: 카운터 스냅샷 가져오기.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: 인플라이트 슬롯 수, 4KB 페이지 수, 세대 바닥값 및 누적 회수 페이지 수.
- `tcp_pair` / `uds_pair`: 연결된 스트림 엔드포인트 한 쌍 생성.
- `set_direct_io`: 버퍼링 없는 열기를 허용할지 선택.
- `take_wake_cnt` / `take_wake_record`: 로컬 웨이크 기록을 읽고 영제로 리셋합니다. 후자는 마지막에 소유자 스레드에서 `wake_from_core`로 등록된 소스 코어도 함께 반환합니다.
- `Clock` 구현: `now_ns`가 시뮬레이션 클록으로 위임합니다.
- `IoDriver` 구현: `flush_submit`은 스테이징 큐를 이동하고, `submit_wait`는 가상 스텝 하나만 진행하며 `timeout`을 무시하고, `reclaim_idle`은 유휴 페이지를 즉시 회수하며, `local_wake`는 본 루프를 가리키는 웨이크 핸들을 반환합니다. mock은 실제 스레드를 park하지 않습니다. 네트워크 및 파일 상태는 모두 소유 스레드에 속하며, 두 스텝 사이에는 연산을 완료할 수 있는 외부 소스가 없습니다. 원격 웨이크는 소유 스레드만 `unpark`하며, 실제 park해야만 관찰할 수 있습니다. 실제 블로킹은 결정론성을 깨뜨리고 Miri 검사를 불가능하게 하므로, 대기 의미론은 호출자가 완료에 폴링하고 다시 진행해야 하며, 커널 `submit_wait`의 블로킹 의미론으로 이해해서는 안 됩니다.
- `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, `FsDriver`도 동시에 구현하여 파일 및 소켓 요청을 동일한 인플라이트 목록에 배치합니다.

### 혼돈 설정 및 카운터

`ChaosCfg`는 장애율을 설명하며, 백분율 필드는 `with_*` 메서드 설정 시 100으로 절사됩니다.

- `seed`: 재현 가능한 난수 스트림의 시드.
- `reorder_pct`: 완료 순서 역전 백분율.
- `short_io_pct`: 전송이 짧게 절단되는 백분율.
- `short_max_len`: 짧은 전송의 최대 바이트 수.
- `enobufs_pct`: 관리 버퍼 할당 실패 백분율.
- `zc_notif_delay_max`: 제로카피 알림 전 최대 지연 틱 수.
- `stale_cqe_pct`: 지연 완료를 남기는 백분율.
- `reclaim_every_tick`: 몇 틱마다 유휴 페이지를 회수할지, 0은 비활성.
- `new`: 조용한 설정, 장애 주입 없음. `Default`는 `new(0)`과 동일합니다.
- `stress`: 고강도 설정, 순서 역전 40%, 짧은 전송 35%, 짧은 전송 상한 64바이트, 고갈 15%, 알림 지연 3틱, 지연 30%, 16틱마다 회수.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: 각 필드를 개별적으로 덮어씀.

`ChaosStat`가 카운터를 저장합니다: `submit_cnt` 제출 수, `complete_cnt` 완료 수, `reorder_cnt` 순서 오류 수, `short_io_cnt` 단편 전송 수, `enobufs_cnt` 소진 횟수(풀 소진 및 주입 소진 모두 집계), `zc_more_cnt` `MORE` 포함 최초 완료 수, `zc_notif_cnt` 알림 완료 수, `cancel_cnt` 인플라이트 태스크 폐기 수, `orphan_drop_cnt` 방출된 고아 슬롯 수(완료 시 방출된 고아 슬롯과 임의 스레드 소멸 시 방출된 미수양 엔드포인트 모두 집계), `stale_cqe_injected_cnt` 주입된 지연 완료 수, `stale_cqe_ignored_cnt` 폐기된 지연 완료 수, `reclaim_page_cnt` 회수된 페이지 수.

`is_enobufs`는 오류가 주입된 소진인지 판정합니다: 분류가 `OutOfMemory`이고 시스템 코드가 주입 마커 `105`와 일치하는 경우입니다. 오류 값은 제로 할당이며, 풀 소진과 주입 소진은 동일한 오류를 반환합니다.

### 토폴로지

`MockTopo`는 NUMA(비일차 메모리 접근) 노드 2개를 시뮬레이션하며, 각 노드에는 성능 코어 2개와 에너지 효율 코어 2개, 각 성능 코어당 SMT 형제 2개가 있어 총 12개의 논리 프로세서입니다.

- `new` / `with_cpu_li` / `Default`: 기본 레이아웃을 생성하거나, 호출자가 제공한 프로세서 목록으로 생성.
- `reset_pin`: 현재 스레드의 코어 고정 기록을 초기화.
- `Topology`: `probe`는 고정 레이아웃을 반환하고, `allowed_cpu_li`는 프로세서 목록을 제공하고, `pin_current`는 현재 프로세서를 기록하며, `pin_verify`는 기록을 대조합니다.

### 웨이크

`MockWake`는 스레드 간 웨이크 핸들로, `RemoteWake`를 구현합니다.

- `wake` / `wake_from_core`: 소유자 스레드에서 카운터를 누적하며, `wake_from_core`는 소스 코어도 기록합니다. 다른 스레드에서는 둘 다 `Thread::unpark`만 호출하고 등록표를 변경하지 않습니다.
- 드라이버 소멸 후 도착하는 웨이크는 등록 항목을 재작성하지 않으며, 스레드 로컬 등록표가 유령화되지 않습니다.
- `MockDriver::take_wake_record`는 카운터와 최근 소스 코어를 읽고 영제로 리셋합니다. `take_wake_cnt`는 카운터만 반환하며, 동일하게 해당 기록을 영제로 리셋합니다.

### 클록

`MockClock`은 OS 시간을 읽지 않는 단조 클록입니다.

- `new`: 영 시점에 정지.
- `now_ns` / `tick_cnt`: 현재 나노초 수와 실행된 단계 수.
- `advance` / `advance_ns`: 시간 간격 또는 나노초 수로 진행, 포화 덧셈.
- `step_tick`: 지정된 나노초 수만큼 진행하고 단계 수를 1 증가.
- `Clock::now_ns`: 고유 메서드와 동일한 이름을 가지며, 동일한 읽기로 위임합니다.

### 파일시스템

`MockFs`는 `FsDriver` 뒤의 순수 메모리 구현입니다: 루트 디렉터리는 `/`이며, 경로는 `/`와 `\`로 분할되고 `.`와 `..`가 해소되며, 각 오픈된 파일은 하나의 핸들에 대응하고, 디렉터리 목록은 이름순으로 정렬됩니다. `MockFile`은 번호가 있는 핸들로 `Debug`를 구현합니다.

- 오픈 시 `direct`, `create`, `create_new`, `truncate`를 확인합니다. 부모 경로는 반드시 디렉터리여야 하고, 중복 생성 시 `AlreadyExists`를 반환합니다.
- 읽기/쓰기는 오픈 시 모드로 권한을 확인합니다. 추가 쓰기는 파일 끝에 기록되며, 쓰기는 파일을 영으로 확장합니다. `file_alloc`은 용량만 예약하고, `file_set_len`은 길이를 조정합니다.
- 디렉터리 작업은 생성, 재귀 생성, 파일 삭제, 빈 디렉터리 삭제, 이름 변경, 디렉터리 동기화, 나열을 포괄합니다. 루트 디렉터리는 삭제나 이름 변경이 불가능하며, 이름 변경 시 디렉터리를 자체 서브트리에 넣을 수 없습니다.
- 경로가 유효한 UTF-8이 아니거나, 주소 공간 범위를 벗어나거나, 디렉터리가 비어 있지 않는 등의 경우를 대응하는 `io::ErrorKind`로 매핑합니다.

`FsDriver`의 관련 타입 `File`은 `MockFile`이며, 메서드로는 `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` 및 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`가 있습니다.

`SendFileDriver`의 `send_file_raw`는 시뮬레이션 파일에서 지정 구간을 읽고 스트림 엔드포인트에 작성하며, 실제 바이트 수를 반환합니다.

### 버퍼 풀 및 소켓

`MockBufPool`은 `NetDriver::buf_pool_new`로 생성되며, 고정 수의 영 초기화 청크를 저장합니다.

- `total_cap` / `buf_len` / `free_cnt`: 청크 총 수, 청크당 바이트 수, 현재 유휴 수.
- 블록 획득 실패 시 `ENOBUFS`를 보고하며, 주입 소진도 동일한 오류 경로로 처리됩니다. `buf_acquire`와 각 관리받는 수신 경로는 동일한 주입 카운터를 공유하므로, UDP 관리받는 수신 데이터그램의 풀 소진도 mock에서 동일하게 관찰됩니다.
- `MockManagedBuf`는 대여된 청크입니다: `as_slice`는 초기화된 접두부를 제공하고, `cap`는 전체 청크 용량을 제공하며, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, `SetLen`을 구현합니다. 소멸 시 청크를 풀에 반환합니다.

`MockSock`은 드라이버에 등록된 소켓 핸들입니다. `MockUnboundSock`은 드라이버가 열었지만 아직 이벤트 루프에 전달되지 않은 핸들입니다. `sock_adopt`는 드라이버와 소유 스레드를 검증하고, 외부 핸들은 `Unsupported`를 보고합니다. 수락되었지만 수양되지 않은 핸들은 본 스레드든 다른 스레드든 소멸 시 엔드포인트 번호를 드라이버의 공유 방출 큐에 적고, 드라이버의 다음 스텝에서 방출하며, 이는 `UnboundSock`의 `Send` 및 선형 소유권 계약과 일치합니다.

`NetDriver`의 메서드는 `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`이며, 표준 라이브러리 소켓에서 이어받는 두 메서드는 `Unsupported`를 반환합니다.

`TcpDriver`는 `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`을 커버합니다. `tcp_connect_with`는 먼저 연결한 후 버퍼를 전송합니다.

`UdpDriver`은 `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `udp_recv_from`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch`, `udp_send_gso`를 덮어쓰고, 비블로킹 `try_recv_from`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch`, `try_send_gso`도 제공합니다. `udp_recv_meta_from`와 배치 경로는 동일한 메타데이터를 보고합니다: `len`은 수신 버퍼 용량을 초과하지 않으며, `truncated`는 데이터그램이 잘린 것을 표시하고, 세그먼트 크기와 ECN 비트는 원본 그대로 유지됩니다. 기본 `udp_recv_managed_from`는 `buf_acquire`로 블록을 획득하며, 다른 관리받는 블록 획득과 소진 주입을 공유합니다. 기본 세그먼트 페이로드는 1472바이트이며, 데이터그램 임시 포트는 50000부터 할당됩니다.

`UdsDriver`는 `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown`을 커버합니다. 경로 리스닝 테이블은 동일 경로의 1회 바인딩을 보장하며, 로컬 주소는 미지정 주소로 표현됩니다.

### 확장 카오스 시뮬레이션

- `ExtChaosCfg`와 `ExtChaosStat`: 각각 디렉터리 감시 오버플로우(`watch_overflow_pct`), 순서 교란(`watch_reorder_pct`), 바이트 락 충돌(`lock_conflict_pct`), UDS 핸들 할당량 상한(`handle_quota_cap`), 제어 패킷 절단(`cmsg_trunc_pct`)을 인주합니다.
- 커버리지 컨트랙트: `WatchDriver`, `MountWatchDriver`, `FsExtDriver`(inode, 하드링크, 심볼릭 링크, 범위 락, 타임스탬프 및 벡터 I/O), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver`, `TtyDriver` — 전체가 싱글코어 무시스템콜을 유지하고 Miri 스트릭트 체크에 대응합니다.

## 성능 평가 상세

${ ./bench/detail.md }
