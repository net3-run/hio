[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ਦੀ ਡਿਟਰਮਿਨਿਸਟਿਕ ਚੋਸ ਬੈਕਐਂਡ, ਜੋ ਸਿੰਗਲ-ਕੋਰ ਈਵੈਂਟ ਲੂਪ ਲਈ ਰੀਪ੍ਰੋਡੁਸੀਭਲ ਫ਼ੌਲਟ ਇਨਜੈਕਸ਼ਨ, ਪਿਊਰ ਇਨ-ਮੈਮੋਰੀ ਫਾਈਲਸਿਸਟਮ ਤੇ ਨੈੱਟਵਰਕ, ਤੇ ਮੈਨੁਅਲੀ ਅੱਗੇ ਵਧਾਏ ਕਲੌਕ ਦਾ ਸਮਰਥਨ ਕਰਦੀ ਹੈ। ਇਹ ਕੰਪਲੀਸ਼ਨ-ਤੌਰ 'ਤੇ ਓਪਰੇਸ਼ਨਾਂ ਦਾ ਕਮਿਟ, ਕੰਪਲੀਟ, ਕੈਂਸਲ ਤੇ ਰਿਕਲੇਮ ਉਸੇ ਟੈਸਟ ਲੂਪ ਵਿੱਚ ਸਥਾਪਿਤ ਕਰਦੀ ਹੈ, ਤਾਂ ਜੋ ਜ਼ੀਰੋ-ਕੋਪੀ, ਬਾਫ਼ਰ ਲੀਜਿੰਗ ਤੇ ਪੇਜ ਰਿਕਲੇਮੇਸ਼ਨ ਦੇ ਪਾਥ ਨੂੰ ਅਸਲ ਕਿਰਨਲ ਦੇ ਬਿਨਾਂ ਵਾਰ-ਵਾਰ ਪ੍ਰਮਾਣਿਤ ਕੀਤਾ ਜਾ ਸਕੇ।

## ਕੋਰ ਫ਼ੀਚਰ

- ਸਿੰਗਲ-ਕੋਰ ਫ਼ੌਲਟ ਇਨਜੈਕਸ਼ਨ: ਸਾਰੇ ਓਪਰੇਸ਼ਨ ਉਸੇ ਥ੍ਰੈਡ ਦੇ ਡ੍ਰਾਈਵਰ 'ਤੇ ਲਾਈਨ ਵਿੱਚ ਲੱਗਦੇ ਹਨ, ਸੀਡ ਅਨੁਸਾਰ ਆਊਟ-ਆਫ਼-ਆਰਡਰ ਕੰਪਲੀਸ਼ਨ, ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ, ਮੈਨੇਜਡ ਬਾਫ਼ਰ ਐਕਸਹੌਸ਼ਟਨ ਤੇ ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਇਨਜੈਕਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਪੇਜਡ ਸਲਾਟ ਟੇਬਲ: `PagedSlab` 4KB ਪੇਜਾਂ ਵਿੱਚ 64 ਇਨ-ਫ਼ਲਾਈਟ ਸਲਾਟਾਂ ਨੂੰ ਰੱਖਦੀ ਹੈ; ਪੂਰੀ-ਖਾਲੀ ਪੇਜਾਂ ਦਾ ਰਿਲੀਜ਼ ਇੱਕ ਐਕਸਪੋਨੈਂਸ਼ੀਅਲ ਮੋਵਿੰਗ ਐਵਰੇਜ ਵਾਟਰਮਾਰਕ ਅਨੁਸਾਰ ਪੀਰੀਓਡਿਕ ਜਾਂ ਮੈਨੁਅਲ ਰਿਕਲੇਮੇਸ਼ਨ ਦੌਰਾਨ ਹੁੰਦਾ ਹੈ; ਰਿਕਲੇਮੇਸ਼ਨ `gen_floor` ਨੂੰ ਉੱਪਰ ਲੈ ਜਾਂਦੀ ਹੈ, ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਰੀਊਜ਼ਡ ਸਲਾਟਾਂ ਨੂੰ ਹਿੱਟ ਨਹੀਂ ਕਰਦੇ।
- ਟੂ-ਫ਼ੇਜ਼ ਜ਼ੀਰੋ-ਕੋਪੀ: `tcp_send_zc` ਪਹਿਲਾਂ `MORE` ਵਾਲਾ ਕੰਪਲੀਸ਼ਨ ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ, ਬਾਫ਼ਰ ਅਜੇ ਕਿਰਨਲ ਕੋਲ ਰਹਿੰਦਾ ਹੈ, ਫ਼ਿਰ `NOTIF` ਟਾਸਕ ਨੂੰ ਜਾਗਾਉਂਦਾ ਹੈ ਤੇ ਉਹੀ ਬਲੌਕ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਜਦੋਂ ਟਾਸਕ ਡ੍ਰਾਪ ਹੋਵੇ, `ManuallyDrop` ਟੋਕਨ ਮਲਕੀਅਤ ਸਲਾਟ ਵਿੱਚ ਛੱਡਦਾ ਹੈ, ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਆਉਣ 'ਤੇ ਰਿਲੀਜ਼ ਹੁੰਦਾ ਹੈ।
- ਪਿਊਰ ਇਨ-ਮੈਮੋਰੀ ਬੈਕਐਂਡ: `MockFs` ਡਾਇਰੈਕਟਰੀ ਟ੍ਰੀ ਤੇ ਫਾਈਲ ਕਾਂਟੈਂਟ ਸੰਭਾਲਦਾ ਹੈ, `MockNet` ਬਾਈਟ ਰਿੰਗ ਨਾਲ ਸਟ੍ਰਿਮ ਐਂਡਪੁਆਇੰਟਸ ਨੂੰ ਜੋੜਦਾ ਹੈ; ਡਾਟਾਗ੍ਰਾਮ ਬੈਚ ਸੈਂਡ/ਰਿਸੀਵ, ਸੈਗਮੈਂਟੇਸ਼ਨ ਓਫ਼ਲੋਡ ਤੇ ਐਕਸਪਲਿਸਿਟ ਕਾਂਜੈਸ਼ਟਨ ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਬਿਟ ਦਾ ਸਮਰਥਨ ਕਰਦੇ ਹਨ।
- ਮੈਮੋਰੀ-ਸਟੇਟ ਸਿਗਨਲ ਇੰਜੈਕਸ਼ਨ: `SignalState` ਸਲਾਟ ਫ੍ਰੀ-ਲਿਸਟ ਰਾਹੀਂ `MockSignal` ਮਾਨੀਟਰਿੰਗ ਕਾਇਮ ਰੱਖਦਾ ਹੈ, `inject_signal` ਤੇ `inject_signal_err` ਸਿਗਨਲ ਬਿਟਮੈਪ ਅਨੁਸਾਰ ਲੈਂਚ ਡਿਲੀਵਰੀ ਤੇ ਫ਼ੋਲਟਿਅੂਜ਼ ਨਿਸ਼ਚਿਤ ਕਰਦੇ ਹਨ, ਲਗਾਤਾਰ `await` ਦੇ ਵਿਚਕਾਰ ਕੋਈ ਈਵੈਂਟ ਗੁਆਚਦਾ ਨਹੀਂ, ਸਿਸਟਮ ਕਾਲਾਂ ਤੇ ਐਟਮਿਕ ਇੰਸਟ੍ਰਕਸ਼ਨਾਂ ਦੀ ਲੋੜ ਨਹੀਂ।
- ਮੈਨੁਅਲ ਕਲੌਕ: `MockClock` ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਦਾ ਸਮਾਂ ਨਹੀਂ ਪੜ੍ਹਦਾ; ਟੈਸਟ ਲੂਪ ਕਦਮ-ਦਰ-ਕਦਮ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ, ਹਰ ਕਦਮ ਤੈਅ ਇਕ ਮਿਲੀਸਿਕੰਡ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ।
- ਸੀਡ ਰੀਪ੍ਰੋਡੁਸੀਭਲਿਟੀ: ਉਹੀ `ChaosCfg` ਸੀਡ ਉਹੀ ਫ਼ੌਲਟ ਸੀਕੁਐਂਸ ਪੈਦਾ ਕਰਦਾ ਹੈ; ਕਾਊਂਟਰ ਤੇ ਸਲਾਟ ਪੇਜ ਬਦਲਾਅ ਕਦਮ-ਦਰ-ਕਦਮ ਤੁਲਨਾ ਕੀਤੇ ਜਾ ਸਕਦੇ ਹਨ।

## ਫਾਈਲ ਲੇਆਊਟ

| ਫਾਈਲ                     | ਸਮੱਗਰੀ                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ਮੋਡਿਊਲ ਐਕਸਪੋਰਟ; ਪਬਲਿਕ ਇੰਟਰਫ਼ੇਸ ਫ਼ਰਮ ਪੈਕ ਰੂਟ ਤੋਂ ਇੰਪੋਰਟ।                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ਤੇ ਰੈਂਡਮ ਸਟ੍ਰੀਮ।         |
| `src/clock.rs`           | `MockClock` ਤੇ ਪ੍ਰਤੀ-ਮਿਲੀਸਿਕੰਡ ਨਾਨੋਸਿਕੰਡ ਕਾਂਸਟੈਂਟ।                                 |
| `src/wake.rs`            | `MockWake`, ਥ੍ਰੈਡ-ਲੋਕਲ ਵੇਕ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਤੇ ਡ੍ਰਾਈਵਰ ਨੰਬਰ।                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` ਤੇ ਸਿਗਨਲ ਸਲਾਟ ਫ੍ਰੀ-ਲਿਸਟ।                                |
| `src/topo.rs`            | `MockTopo` ਤੇ ਤੈਅ 12 ਪ੍ਰੋਸੈਸਰ ਲੇਆਊਟ।                                               |
| `src/fs.rs`              | `MockFs` ਪਿਊਰ ਇਨ-ਮੈਮੋਰੀ ਡਾਇਰੈਕਟਰੀ ਟ੍ਰੀ ਤੇ `MockFile` ਹੈਂਡਲ।                        |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ਤੇ `MockUnboundSock`।       |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ਓਪਰੇਸ਼ਨ ਕੁਇਊ ਤੇ ਤਰ੍ਹਾਂ-ਤਰ੍ਹਾਂ ਦੇ ਅਸੀਂਕ੍ਰਿਅ ਟਾਸਕ।     |
| `examples/mock_chaos.rs` | ਪੂਰਾ ਡਿਮੋ: ਟੌਪੋਲੋਜੀ, ਜ਼ੀਰੋ-ਕੋਪੀ, ਕੈਂਸਲ, ਫਾਈਲ, ਲੀਜ਼ਡ ਬਾਫ਼ਰ, ਪੇਜ ਰਿਕਲੇਮੇਸ਼ਨ ਤੇ ਕਲੌਕ। |

## ਵਰਤੋਂ ਤੇ ਇੰਟਰਫ਼ੇਸ

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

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

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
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

/// Prints the 12-CPU, two-node topology and one core placement.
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

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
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

/// Drops a zero-copy future while the kernel still owns its buffer.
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

  // The future is gone, yet the slot still owns the buffer.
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

/// Writes a mock file, reserves space and streams it onto a mock socket.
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

/// Rents managed receive buffers and tolerates the injected exhaustion.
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

/// Fills several slot pages, then returns the idle pages to the allocator.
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
  // Let the late completions of the recycled pages arrive and be discarded.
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

/// Reads both clocks and advances the driver time by hand.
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

/// Prints the counters collected by the chaos engine.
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

ਪੂਰਾ ਚੱਲਣ-ਯੋਗ ਡਿਮੋ [examples/mock_chaos.rs](../../examples/mock_chaos.rs) ਵਿੱਚ ਵੇਖੋ।

## ਇੰਟਰਫ਼ੇਸ

### ਡ੍ਰਾਈਵਰ ਤੇ ਪਲਾਟਫ਼ਾਰਮ

`MockPlatform` `Platform` ਨੂੰ ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ: `probe_topo` `MockTopo` ਵਾਪਸ ਕਰਦਾ ਹੈ, `new_driver` ਡ੍ਰਾਈਵਰ ਤੇ ਵੇਕ ਹੈਂਡਲ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਅਸੋਸੀਏਟਡ ਟਾਈਪ `Topo`, `Wake` ਤੇ `Driver` ਕ੍ਰਮਵਾਰ `MockTopo`, `MockWake` ਤੇ `MockDriver` ਹਨ।

`MockDriver` ਪੂਰੇ ਟੈਸਟ ਲੂਪ ਦੀ ਸਥਿਤੀ ਸੰਭਾਲਦਾ ਹੈ; ਇਸ ਨੂੰ ਸਿਰਫ਼ ਉਸ ਥ੍ਰੈਡ 'ਤੇ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ ਜਿਸ ਨੇ ਇਸ ਨੂੰ ਬਣਾਇਆ।

- `new` / `with_chaos`: `DriverCfg` ਅਨੁਸਾਰ ਸ਼ਾਂਤ ਡ੍ਰਾਈਵਰ ਬਣਾਉਂਦਾ ਹੈ, ਜਾਂ ਸਪੱਸ਼ਟ ਚੋਸ ਕਾਨਫ਼ਿਗ ਦੇ ਨਾਲ; ਦੋਵੇਂ `Rc<Self>` ਤੇ `MockWake` ਵਾਪਸ ਕਰਦੇ ਹਨ।
- `tick`: ਸਟੇਜਡ ਕੁਇਊ ਨੂੰ ਇਨ-ਫ਼ਲਾਈਟ ਲਿਸਟ ਵਿੱਚ ਭੇਜਦਾ ਹੈ ਤੇ ਇੱਕ ਕਦਮ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ; ਇਸ ਕਦਮ ਵਿੱਚ ਕੰਪਲੀਟ ਹੋਏ ਓਪਰੇਸ਼ਨਾਂ ਦੀ ਗਿਣਤੀ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `advance_clock` / `now_ns`: ਮੈਨੁਅਲੀ ਅੱਗੇ ਵਧਾਉਂਦਾ ਜਾਂ ਸਿਮੂਲੇਟਡ ਸਮਾਂ ਪੜ੍ਹਦਾ ਹੈ।
- `chaos_stat`: ਕਾਊਂਟਰ ਸਨਾਪਸ਼ਾਟ ਲੈਂਦਾ ਹੈ।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ਇਨ-ਫ਼ਲਾਈਟ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ, 4KB ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ, ਜੈਨੇਰੇਸ਼ਨ ਫ਼ਲੋਰ ਤੇ ਕੁੱਲ ਰਿਕਲੇਮਡ ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ।
- `tcp_pair` / `uds_pair`: ਇੱਕ ਜੋੜਾ ਕਨੈਕਟਡ ਸਟ੍ਰਿਮ ਐਂਡਪੁਆਇੰਟਸ ਬਣਾਉਂਦਾ ਹੈ।
- `set_direct_supported`: ਚੁਣਦਾ ਹੈ ਕਿ ਬਿਨਾਂ-ਬਾਫ਼ਰ ਓਪਨ ਕਬੂਲ ਕਰਨਾ ਹੈ ਜਾਂ ਨਹੀਂ।
- `take_wake_cnt` / `take_wake_record`: ਲੋਕਲ ਵੇਕ ਰਿਕਾਰਡ ਪੜ੍ਹਕੇ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ; ਦੂਜਾ ਹਾਲਤਕਾਰਤਾ ਵਿੱਚ ਸਿਰਫ਼ ਕਾਊਂਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਪਹਿਲਾਂ ਦਾ `take_wake_record` ਇਸ ਤੋਂ ਇਲਾਵਾ ਅਖੀਰੀ ਵਾਰ ਓਨਰ ਥ੍ਰੈਡ ਰਾਹੀਂ `wake_from_core` ਰਜਿਸਟਰ ਹੋਣ ਵਾਲੀ ਸੋਰਸ ਕੋਰ ਵੀ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `Clock` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ: `now_ns` ਸਿਮੂਲੇਟਡ ਕਲੌਕ ਤੇ ਫ਼ਾਰਵਰਡ ਕਰਦਾ ਹੈ।
- `IoDriver` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ: `flush_submit` ਸਟੇਜਡ ਕੁਇਊ ਹੋਲਦਾ ਹੈ, `submit_wait` ਇੱਕ ਕਦਮ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ, `reclaim_idle` ਤੁਰੰਤ ਆਇਡਲ ਪੇਜ ਰਿਕਲੇਮ ਕਰਦਾ ਹੈ, `local_wake` ਇਸ ਲੂਪ ਵੱਲ ਸੂਚਿਤ ਵੇਕ ਹੈਂਡਲ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਇੱਕੋ ਸਮੇਂ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ਤੇ `FsDriver` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ; ਫਾਈਲ ਤੇ ਸਾਕੇਟ ਰਿਕੁਐਸਟਾਂ ਨੂੰ ਉਸੇ ਇਨ-ਫ਼ਲਾਈਟ ਲਿਸਟ ਵਿੱਚ ਲਾਈਨ ਵਿੱਚ ਲਗਾਉਂਦਾ ਹੈ।

### ਚੋਸ ਕਾਨਫ਼ਿਗ ਤੇ ਕਾਊਂਟ

`ChaosCfg` ਫ਼ੌਲਟ ਰੇਟ ਦਾ ਵੇਰਣਨ ਕਰਦਾ ਹੈ; ਪ੍ਰਸੈਂਟੇਜ ਫ਼ੀਲਡਾਂ `with_*` ਮੈਥਡਾਂ ਰਾਹੀਂ ਸੈੱਟ ਕਰਨ 'ਤੇ 100 ਤੱਕ ਟ੍ਰਿੰਕ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।

- `seed`: ਰੀਪ੍ਰੋਡੁਸੀਭਲ ਰੈਂਡਮ ਸਟ੍ਰੀਮ ਦਾ ਸੀਡ।
- `reorder_pct`: ਕੰਪਲੀਸ਼ਨ ਰੀਆਰਡਰ ਦੇ ਪ੍ਰਸੈਂਟ।
- `short_io_pct`: ਟ੍ਰਾਂਸਫ਼ਰ ਟ੍ਰੰਕੇਟਿਡ ਹੋਣ ਦੇ ਪ੍ਰਸੈਂਟ।
- `short_max_len`: ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ ਦਾ ਵੱਧੋ-ਵੱਧ ਬਾਈਟਾਂ।
- `enobufs_pct`: ਮੈਨੇਜਡ ਬਾਫ਼ਰ ਅਲੌਕੇਸ਼ਨ ਫ਼ੇਲ ਦੇ ਪ੍ਰਸੈਂਟ।
- `zc_notif_delay_max`: ਜ਼ੀਰੋ-ਕੋਪੀ ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਤੋਂ ਪਹਿਲਾਂ ਦਾ ਵੱਧੋ-ਵੱਧ ਡੇਲੀ ਟਿੱਕਸ।
- `stale_cqe_pct`: ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਛੱਡਣ ਦੇ ਪ੍ਰਸੈਂਟ।
- `reclaim_every_tick`: ਹਰ ਕਿੰਨੇ ਟਿੱਕ 'ਤੇ ਆਇਡਲ ਪੇਜ ਰਿਕਲੇਮ ਕਰਨਾ ਹੈ; ਜ਼ੀਰੋ ਦਾ ਮਤਲਬ ਬੰਦ।
- `new`: ਸ਼ਾਂਤ ਕਾਨਫ਼ਿਗ, ਕੋਈ ਫ਼ੌਲਟ ਇਨਜੈਕਟ ਨਹੀਂ; `Default` `new(0)` ਦੇ ਬਰਾਬਰ।
- `stress`: ਉੱਚ-ਤਣਾਅ ਕਾਨਫ਼ਿਗ — ਰੀਆਰਡਰ 40%, ਛੋਟਾ ਟ੍ਰਾਂਸਫ਼ਰ 35%, ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ ਲੀਮਿਟ 64 ਬਾਈਟ, ਐਕਸਹੌਸ਼ਟਨ 15%, ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਡੇਲੀ 3 ਟਿੱਕ, ਦੇਰੀ-ਵਾਲੇ 30%, ਹਰ 16 ਟਿੱਕ 'ਤੇ ਰਿਕਲੇਮ।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ਹਰ ਫ਼ੀਲਡ ਵਿਅਕਤੀਗਤ ਤੌਰ 'ਤੇ ਓਵਰਰਾਈਡ।

`ChaosStat` ਕਾਊਂਟਰ ਸੰਭਾਲਦਾ ਹੈ: `submit_cnt` ਸਬਮਿਟ ਗਿਣਤੀ, `complete_cnt` ਕੰਪਲੀਟ ਗਿਣਤੀ, `reorder_cnt` ਰੀਆਰਡਰ ਗਿਣਤੀ, `short_io_cnt` ਛੋਟੇ ਟ੍ਰਾਂਸਫ਼ਰ ਗਿਣਤੀ, `enobufs_cnt` ਐਕਸਹੌਸ਼ਟਨ ਗਿਣਤੀ (ਪੂਲ ਐਕਸਹੌਸ਼ਟਨ ਤੇ ਇਨਜੈਕਟਡ ਐਕਸਹੌਸ਼ਟਨ ਦੋਵੇਂ ਸ਼ਾਮਲ), `zc_more_cnt` `MORE` ਵਾਲਾ ਪਹਿਲਾ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `zc_notif_cnt` ਨੋਟੀਫ਼ਿਕੇਸ਼ਨ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `cancel_cnt` ਇਨ-ਫ਼ਲਾਈਟ ਟਾਸਕ ਡ੍ਰਾਪਡ ਗਿਣਤੀ, `orphan_drop_cnt` ਰਿਲੀਜ਼ ਹੋਏ ਓਰਫ਼ਨ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ (ਕੰਪਲੀਸ਼ਨ 'ਤੇ ਰਿਲੀਜ਼ ਹੋਏ ਓਰਫ਼ਨ ਸਲਾਟ ਤੇ ਡੈਸਟ੍ਰਕਟ 'ਤੇ ਰਿਲੀਜ਼ ਹੋਏ ਅਣ-ਅਪਣਾਏ ਐਂਡਪੁਆਇੰਟ ਦੋਵੇਂ ਸ਼ਾਮਲ), `stale_cqe_injected_cnt` ਇਨਜੈਕਟ ਕੀਤੇ ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `stale_cqe_ignored_cnt` ਡ੍ਰਾਪ ਕੀਤੇ ਦੇਰੀ-ਵਾਲੇ ਕੰਪਲੀਸ਼ਨ ਗਿਣਤੀ, `reclaim_page_cnt` ਰਿਕਲੇਮਡ ਪੇਜਾਂ ਗਿਣਤੀ।

`MOCK_ENOBUFS_MSG` ਇਨਜੈਕਟਡ ਐਕਸਹੌਸ਼ਟਨ 'ਤੇ ਰੱਖੇ ਜਾਂਦਾ ਐਰਰ ਮੈਸੇਜ ਹੈ; `is_enobufs` ਇਹ ਜਾਂਚਦਾ ਹੈ ਕਿ ਐਰਰ ਉਸ ਇਨਜੈਕਸ਼ਨ ਦਾ ਹੈ ਜਾਂ ਨਹੀਂ — ਸ਼ਰਤ `OutOfMemory` ਹੋਣੀ ਚਾਹੀਦੀ ਹੈ ਤੇ ਮੈਸੇਜ ਵਿੱਚ `ENOBUFS` ਸ਼ਾਮਲ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ।

### ਟੌਪੋਲੋਜੀ

`MockTopo` 2 NUNM (NON-UNIFORM MEMORY ACCESS) ਨੋਡ ਦਾ ਸਿਮੂਲੇਸ਼ਨ ਕਰਦਾ ਹੈ; ਹਰ ਨੋਡ 'ਤੇ 2 ਪ੍ਰਿਫ਼ਾਰਮੈਂਸ ਕੋਰ ਤੇ 2 ਐਨਰਜੀ-ਐਫ਼ਿਸ਼ੀਐਂਟ ਕੋਰ ਹਨ, ਹਰ ਪ੍ਰਿਫ਼ਾਰਮੈਂਸ ਕੋਰ ਨਾਲ 2 ਹੈਰਟ-ਥ੍ਰੈਡ ਬ੍ਰਦਰ, ਕੁੱਲ 12 ਲੌਜਿਕਲ ਪ੍ਰੋਸੈਸਰ।

- `new` / `with_cpu_li` / `Default`: ਡਿਫ਼ੌਲਟ ਲੇਆਊਟ ਬਣਾਉਂਦਾ ਹੈ, ਜਾਂ ਕਾਲਰ ਦੁਆਰਾ ਦਿੱਤੇ ਗਏ ਪ੍ਰੋਸੈਸਰ ਲਿਸਟ ਅਨੁਸਾਰ ਬਣਾਉਂਦਾ ਹੈ।
- `reset_pin`: ਕਰੰਟ ਥ੍ਰੈਡ ਦਾ ਕੋਰ-ਪਿੰਨ ਰਿਕਾਰਡ ਸਾਫ਼ ਕਰਦਾ ਹੈ।
- `Topology`: `probe` ਤੈਅ ਲੇਆਊਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, `allowed_cpu_li` ਪ੍ਰੋਸੈਸਰ ਲਿਸਟ ਦਿੰਦਾ ਹੈ, `pin_current` ਕਰੰਟ ਪ੍ਰੋਸੈਸਰ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ, `pin_verify` ਰਿਕਾਰਡ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ।

### ਵੇਕ

`MockWake` ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕ ਹੈਂਡਲ ਹੈ; ਇਹ `RemoteWake` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ।

- `wake` / `wake_from_core`: ਓਨਰ ਥ੍ਰੈਡ 'ਤੇ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ; `wake_from_core` ਸੋਰਸ ਕੋਰ ਵੀ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ; ਦੂਜੇ ਥ੍ਰੈਡ 'ਤੇ ਦੋਵੇਂ ਸਿਰਫ਼ `Thread::unpark` ਕਾਲ ਕਰਦੇ ਹਨ, ਰਜਿਸਟ੍ਰੀ ਨਹੀਂ ਬਦਲਦੇ।
- ਡ੍ਰਾਈਵਰ ਖਤਮ ਹੋਣ ਤੋਂ ਬਾਅਦ ਆਉਣ ਵਾਲੇ ਵੇਕ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਐਂਟਰੀ ਦੁਬਾਰਾ ਨਹੀਂ ਬਣਾਉਂਦੇ; ਥ੍ਰੈਡ-ਲੋਕਲ ਰਜਿਸਟ੍ਰੀ ਰਿਹਾ ਹੋਈ ਨਹੀਂ।
- `MockDriver::take_wake_record` ਕਾਊਂਟ ਤੇ ਅਖੀਰੀ ਸੋਰਸ ਕੋਰ ਪੜ੍ਹਕੇ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ; `take_wake_cnt` ਸਿਰਫ਼ ਕਾਊਂਟ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਉਹੀ ਰਿਕਾਰਡ ਜ਼ੀਰੋ ਕਰਦਾ ਹੈ।

### ਕਲੌਕ

`MockClock` ਇੱਕ ਮਨੋਟੋਨਿਕ ਕਲੌਕ ਹੈ ਜੋ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਦਾ ਸਮਾਂ ਨਹੀਂ ਪੜ੍ਹਦਾ।

- `new`: ਜ਼ੀਰੋ ਟਾਈਮ 'ਤੇ ਰੁਕਦਾ ਹੈ।
- `now_ns` / `tick_cnt`: ਕਰੰਟ ਨਾਨੋਸਿਕੰਡ ਤੇ ਚੱਲੇ ਕਦਮਾਂ ਦੀ ਗਿਣਤੀ।
- `advance` / `advance_ns`: ਸਮਾਂ-ਅੰਤਰ ਜਾਂ ਨਾਨੋਸਿਕੰਡ ਅਨੁਸਾਰ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ; ਸੈਚੁਰੇਟਿਡ ਐਡਿਸ਼ਨ।
- `step_tick`: ਦਿੱਤੇ ਨਾਨੋਸਿਕੰਡ ਅੰਤਰ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ ਤੇ ਕਦਮਾਂ ਦੀ ਗਿਣਤੀ ਵਧਾਉਂਦਾ ਹੈ।
- `Clock::now_ns`: ਅੰਤਰੀ ਮੈਥਡ ਦੇ ਨਾਮ ਸਮਾਨ; ਉਹੀ ਰਿਡਿੰਗ ਤੇ ਫ਼ਾਰਵਰਡ ਕਰਦਾ ਹੈ।

### ਫਾਈਲ ਸਿਸਟਮ

`MockFs` `FsDriver` ਦੇ ਪਿੱਛੇ ਦਾ ਪਿਊਰ ਇਨ-ਮੈਮੋਰੀ ਅੰਦਾਜ਼ ਹੈ: ਰੂਟ ਡਾਇਰੈਕਟਰੀ `/` ਹੈ; ਪਾਥ `/` ਤੇ `\` ਨਾਲ ਕਟੇ ਜਾਂਦੇ ਹਨ ਤੇ `.` ਤੇ `..` ਹੱਲ ਹੁੰਦੇ ਹਨ; ਹਰ ਖੋਲ੍ਹੀ ਗਈ ਫਾਈਲ ਇੱਕ ਹੈਂਡਲ ਨਾਲ ਜੁੜਦੀ ਹੈ; ਡਾਇਰੈਕਟਰੀ ਲਿਸਟ ਨਾਮ ਅਨੁਸਾਰ ਸੋਰਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `MockFile` ਨੰਬਰਡ ਹੈਂਡਲ ਹੈ; ਇਹ `Debug` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ।

- ਖੋਲ੍ਹਣ 'ਤੇ `direct`, `create`, `create_new` ਤੇ `truncate` ਦੀ ਜਾਂਚ ਹੁੰਦੀ ਹੈ; ਮਾਤਾ-ਪਾਥ ਡਾਇਰੈਕਟਰੀ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ; ਦੁਪਟੇ ਕ੍ਰਿਏਟ `AlreadyExists` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਪੜ੍ਹ-ਲਿਖਤ ਖੋਲ੍ਹਣ ਵੇਲੇ ਦੇ ਮੋਡ ਅਨੁਸਾਰ ਪਰਮਿਸ਼ਨ ਜਾਂਚਦੀ ਹੈ; ਐਪਸੈਂਡ-ਵ੍ਰਾਈਟ ਫਾਈਲ ਦੇ ਅੰਤ 'ਤੇ ਪੈਂਦਾ ਹੈ; ਲਿਖਤ ਫਾਈਲ ਨੂੰ ਜ਼ੀਰੋ-ਐਕਸਟੈਂਡ ਕਰਦੀ ਹੈ; `file_alloc` ਸਿਰਫ਼ ਕੈਪੈਸਿਟੀ ਰਿਜ਼ਰਵ ਕਰਦਾ ਹੈ; `file_set_len` ਲੰਬਾਈ ਤੋੜਦਾ ਹੈ।
- ਡਾਇਰੈਕਟਰੀ ਓਪਰੇਸ਼ਨ ਕ੍ਰਿਏਟ, ਰੀਕੁਰਸੀਵ ਕ੍ਰਿਏਟ, ਫਾਈਲ ਡਿਲੀਟ, ਖਾਲੀ ਡਾਇਰੈਕਟਰੀ ਡਿਲੀਟ, ਰੀਨੇਮ, ਡਾਇਰੈਕਟਰੀ ਸਿੰਕ ਤੇ ਲਿਸਟ ਕਵਰ ਕਰਦੇ ਹਨ; ਰੂਟ ਡਾਇਰੈਕਟਰੀ ਨੂੰ ਡਿਲੀਟ ਜਾਂ ਰੀਨੇਮ ਨਹੀਂ ਕੀਤਾ ਜਾ ਸਕਦਾ; ਰੀਨੇਮ ਡਾਇਰੈਕਟਰੀ ਨੂੰ ਆਪਣੇ ਭਾਜ਼ ਟ੍ਰੀ ਵਿੱਚ ਨਹੀਂ ਘੋਲ ਸਕਦਾ।
- ਪਾਥ ਜੇ ਸਹੀ UTF-8 ਨਾ ਹੋਵੇ, ਰੇਂਜ ਐਡਰੈਸ ਸਪੇਸ ਤੋਂ ਬਾਹਰ ਹੋਵੇ, ਡਾਇਰੈਕਟਰੀ ਖਾਲੀ ਨਾ ਹੋਵੇ — ਇਹ ਸਾਰੇ ਐਸੇ `io::ErrorKind` ਤੇ ਮੈਪ ਹੁੰਦੇ ਹਨ।

`FsDriver` ਦਾ ਅਸੋਸੀਏਟਡ ਟਾਈਪ `File` `MockFile` ਹੈ; ਮੈਥਡਾਂ ਵਿੱਚ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ਸ਼ਾਮਲ ਹਨ।

`SendFileDriver` ਦਾ `send_file_raw` ਸਿਮੂਲੇਟਡ ਫਾਈਲ ਤੋਂ ਦਿੱਤਾ ਅੰਤਰ ਪੜ੍ਹਕੇ ਸਟ੍ਰਿਮ ਐਂਡਪੁਆਇੰਟ 'ਤੇ ਲਿਖਦਾ ਹੈ; ਅਸਲ ਬਾਈਟਾਂ ਵਾਪਸ ਕਰਦਾ ਹੈ।

### ਬਾਫ਼ਰ ਪੂਲ ਤੇ ਸਾਕੇਟ

`MockBufPool` `NetDriver::buf_pool_new` ਦੁਆਰਾ ਬਣਾਇਆ ਜਾਂਦਾ ਹੈ; ਇਹ ਤੈਅ ਗਿਣਤੀ ਦੇ ਜ਼ੀਰੋ-ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਚੰਕ ਸੰਭਾਲਦਾ ਹੈ।

- `total_cap` / `buf_len` / `free_cnt`: ਕੁੱਲ ਚੰਕ, ਹਰ ਚੰਕ ਦੇ ਬਾਈਟ ਤੇ ਕਰੰਟ ਖਾਲੀ ਚੰਕਾਂ ਦੀ ਗਿਣਤੀ।
- ਚੰਕ ਲੈਣ 'ਤੇ ਫ਼ੇਲ਼ `ENOBUFS` ਦਿੰਦਾ ਹੈ; ਇਨਜੈਕਟਡ ਐਕਸਹੌਸ਼ਟਨ ਵੀ ਉਸੇ ਐਰਰ 'ਤੇ ਜਾਂਦਾ ਹੈ।
- `MockManagedBuf` ਕਿਰਾਏ 'ਤੇ ਦਿੱਤਾ ਚੰਕ ਹੈ: `as_slice` ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਪ੍ਰਿਫ਼ਿਕਸ ਦਿੰਦਾ ਹੈ, `cap` ਪੂਰੇ ਚੰਕ ਦੀ ਕੈਪੈਸਿਟੀ ਦਿੰਦਾ ਹੈ; ਇਹ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ਤੇ `SetLen` ਅਮਲ ਵਿੱਚ ਲਾਉਂਦਾ ਹੈ; ਡੈਸਟ੍ਰਕਟ 'ਤੇ ਚੰਕ ਪੂਲ ਨੂੰ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

`MockSock` ਡ੍ਰਾਈਵਰ 'ਤੇ ਰਜਿਸਟਰ ਕੀਤਾ ਸਾਕੇਟ ਹੈਂਡਲ ਹੈ। `MockUnboundSock` ਡ੍ਰਾਈਵਰ ਦੁਆਰਾ ਖੋਲ੍ਹਿਆ ਪਰ ਅਜੇ ਈਵੈਂਟ ਲੂਪ ਨੂੰ ਨਹੀਂ ਦਿੱਤਾ ਹੈਂਡਲ ਹੈ; `sock_adopt` ਡ੍ਰਾਈਵਰ ਤੇ ਓਨਰ ਥ੍ਰੈਡ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ, ਬਾਹਰੀ ਹੈਂਡਲ `Unsupported` ਦਿੰਦਾ ਹੈ; ਅਪਾਊਜਡ ਪਰ ਅਣ-ਅਪਣਾਏ ਹੋਏ ਹੈਂਡਲ ਓਨਰ ਥ੍ਰੈਡ 'ਤੇ ਡੈਸਟ੍ਰਕਟ 'ਤੇ ਰਜਿਸਟਰ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਡ੍ਰਾਈਵਰ ਅਗਲੇ ਕਦਮ ਵਿੱਚ ਐਂਡਪੁਆਇੰਟ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ।

`NetDriver` ਦੀਆਂ ਮੈਥਡਾਂ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ਤੇ `sock_close` ਹਨ; ਦੋ ਸਟੈਂਡਰਡ-ਲਿਬਰੇਰੀ ਸਾਕੇਟ ਤੋਂ ਅਪਾਊਜ਼ ਕਰਨ ਵਾਲੀਆਂ ਮੈਥਡਾਂ `Unsupported` ਵਾਪਸ ਕਰਦੀਆਂ ਹਨ।

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਤੇ `tcp_shutdown` ਕਵਰ ਕਰਦਾ ਹੈ; `tcp_connect_with` ਪਹਿਲਾਂ ਕਨੈਕਟ ਕਰਕੇ ਬਾਫ਼ਰ ਸੈਂਡ ਕਰਦਾ ਹੈ।

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ਤੇ `udp_send_gso` ਕਵਰ ਕਰਦਾ ਹੈ; ਇਲਾਵਾ ਨਾਨ-ਬਲਾਕਿੰਗ `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ਤੇ `try_send_gso`। ਡਿਫ਼ੌਲਟ ਸੈਗਮੈਂਟ ਪੇਅਡਲੋਡ 1472 ਬਾਈਟ ਹੈ; ਡਾਟਾਗ੍ਰਾਮ ਟੈਂਪੋਰਰੀ ਪੋਰਟ 50000 ਤੋਂ ਸ਼ੁਰੂ ਹੁੰਦੇ ਹਨ।

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਕਵਰ ਕਰਦਾ ਹੈ; ਪਾਥ ਲਿਸਟਨ ਟੇਬਲ ਯਕੀਨੀ ਬਣਾਉਂਦੀ ਹੈ ਕਿ ਉਹੀ ਪਾਥ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਬਾਈਂਡ ਹੋ ਸਕਦਾ ਹੈ; ਲੋਕਲ ਐਡਰੈਸ ਅਣ-ਚੁਣਿਆ ਐਡਰੈਸ ਨਾਲ ਦਰਸਾਇਆ ਜਾਂਦਾ ਹੈ।

### ਵਿਸਥਾਰਤ ਚੇਅਸ ਸਿਮੂਲੇਸ਼ਨ

- `ExtChaosCfg` ਤੇ `ExtChaosStat`: ਅਲੱਗ-ਅਲੱਗ ਡਾਇਰੈਕਟਰੀ ਮਾਨੀਟਰਿੰਗ ਓਵਰਫਲੋ (`watch_overflow_pct`), ਗੜਬੜ ਕ੍ਰਮ (`watch_reorder_pct`), ਬਾਈਟ ਲਾਕ ਕਨਫਲਿਕਟ (`lock_conflict_pct`), UDS ਹੈਂਡਲ ਕੁਆਟਾ ਸੀਮਾ (`handle_quota_cap`) ਤੇ ਕੰਟਰੋਲ ਮੈਸੇਜ਼ ਟਰੰਕੇਸ਼ਨ (`cmsg_trunc_pct`) ਇੰਜੈਕਟ ਕਰਦੇ ਹਨ।
- ਕਵਰੇਜ਼ ਚਾਰਟ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ਹਾਰਡ-ਲਿੰਕ, ਸੌਫਟ-ਲਿੰਕ, ਰੇਂਜ ਲਾਕ, ਸਮਾਂ-ਮੋਹਰ ਤੇ ਵੈਕਟਰ ਪੜ੍ਹ-ਲਿਖਾਅ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ਤੇ `TtyDriver`, ਸਾਰੇ ਸਿੰਗਲ-ਕੋਰ ਬਿਨਾ ਸਿਸਟਮ ਕਾਲਾਂ ਦੇ ਰਹਿੰਦੇ ਹਨ ਤੇ Miri ਦੀਆਂ ਕਡਾਵਰੀ ਚੈੱਕਾਂ ਨਾਲ ਅਨੁਕੂਲ ਹਨ।
