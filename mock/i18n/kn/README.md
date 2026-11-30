[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ಗೆ ಸಂಬಂಧಿಸಿದ ದೃಢತೆ-ಆಧಾರಿತ ಕಾಸ್ ಆಸ್ backend, ಏಕ-ಕರ್ಣ event loop ಗೆ ಪುನರ್-ಫಲಿತವಾಗಬಹುದಾದ fault injection, pure in-memory filesystem ಮತ್ತು network, ಹಾಗೂ manual-advance clock ಒದಗಿಸುತ್ತದೆ. ಇದು completion-type operations ಗಳ commit, complete, cancel ಮತ್ತು reclaim ಅನ್ನು ಒಂದೇ test loop ನಲ್ಲಿ ಹೊಂದಿಸಿ, zero-copy, buffer leasing ಮತ್ತು page reclaim ಪರಿಕಲ್ಪನೆಗಳನ್ನು real kernel ಇಲ್ಲದೆ ಪುನರಾಯ್ಪಾದಿಸಬಹುದಾಗಿದೆ.

## ಪ್ರಮುಖ ಲಕ್ಷಣಗಳು

- ಏಕ-ಕರ್ಣ fault injection: ಎಲ್ಲಾ operations ಒಂದೇ thread ನ driver ನಲ್ಲಿ queue ಆಗಿ, seed ಪ್ರಕಾರ out-of-order completion, short transfer, managed buffer exhaustion ಮತ್ತು late completion ಇನ್‌ಜೆಕ್ಟ್ ಮಾಡಲಾಗುತ್ತದೆ.
- Paged slot table: `PagedSlab` 4KB pages ನಲ್ಲಿ 64 in-flight slots ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಸಂಪೂರ್ಣ ಖಾಲಿ pages exponential moving average water mark ಪ್ರಕಾರ periodic reclaim ಅಥವಾ manual reclaim ಸಮಯದಲ್ಲಿ release ಆಗುತ್ತವೆ; reclaim ಮಾಡುವಾಗ `gen_floor` ಏರುತ್ತದೆ, late completion ಗಳು reused slots ಗಳನ್ನು hit ಮಾಡುವುದಿಲ್ಲ.
- Two-phase zero-copy: `tcp_send_zc` ಮೊದಲು `MORE` ಹೊಂದಿರುವ completion ಪಡೆಯುತ್ತದೆ, buffer ಆದರೂ kernel ನಿಂದ ಹಿಡಿದಿಡಲ್ಪಟ್ಟಿದೆ, ನಂತರ `NOTIF` task ಅನ್ನು wake ಮಾಡಿ ಅದೇ block ಅನ್ನು ವಾಪಸ್ ಮಾಡುತ್ತದೆ; task discard ಆದಾಗ, `ManuallyDrop` token ownership ಅನ್ನು slot ನಲ್ಲಿ ಬಿಡುತ್ತದೆ, notification ಬಂದಾಗ ಮಾತ್ರ release ಆಗುತ್ತದೆ.
- Pure in-memory backend: `MockFs` directory tree ಮತ್ತು file contents ಅನ್ನು store ಮಾಡುತ್ತದೆ, `MockNet` byte ring ಬಳಸಿ stream endpoints ಅನ್ನು connect ಮಾಡುತ್ತದೆ, datagram ಗಳಿಗೆ batch send/receive, segmentation offload ಮತ್ತು explicit congestion notification bit ಬೆಂಬಲಿಸಲಾಗಿದೆ.
- ಆವರಣ ಸ್ಥಿತಿ ಸಿಗ್ನಲ್ ಮುಳಿಗೊಳಕೆ: `SignalState` ಸ್ಲಾಟ್ ಫ್ರೀ ಲಿಸ್ಟ್ ಬಳಸಿ `MockSignal` ವೀಕ್ಷಕಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ, `inject_signal` ಮತ್ತು `inject_signal_err` ಸಿಗ್ನಲ್ ಬಿಟ್‌ಮ್ಯಾಪ್ ಪ್ರಕಾರ ಲ್ಯಾಚ್ ಮಾಡಿದ ಪ್ರದಾನ ಮತ್ತು ದೋಷಗಳನ್ನು ಒದಗಿಸುತ್ತವೆ, ಅನುಕ್ರಮ `await` ಗಳ ನಡುವೆ ಘಟನೆ ನಷ್ಟವಿಲ್ಲ, ವ್ಯವಸ್ಥೆ ಕರನಗಳೂ ಪರಮಾಣು ಸೂಚನೆಗಳೂ ಅಗತ್ಯವಿಲ್ಲ.
- Manual clock: `MockClock` OS time ಓದು ಮಾಡುವುದಿಲ್ಲ, test loop ಪ್ರತೀ step ನಲ್ಲಿ forward ಮಾಡುತ್ತದೆ, driver ಪ್ರತೀ step ನಲ್ಲಿ fixed 1 millisecond forward ಆಗುತ್ತದೆ.
- Seed-reproducible: ಒಂದೇ `ChaosCfg` seed ಒಂದೇ fault sequence ಉತ್ಪಾದಿಸುತ್ತದೆ, counters ಮತ್ತು slot page changes ಪ್ರತಿ iteration ನಲ್ಲಿ compare ಮಾಡಬಹುದು.

## file layout

| file                     | content                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | module exports, ಎಲ್ಲಾ public interfaces package root ನಿಂದ import ಆಗುತ್ತವೆ.                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ಮತ್ತು random stream.               |
| `src/clock.rs`           | `MockClock` ಮತ್ತು millisecond-ನಿಂದ nano constant.                                            |
| `src/wake.rs`            | `MockWake`, thread-local wake registration ಮತ್ತು driver number.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` ಮತ್ತು ಸಿಗ್ನಲ್ ಸ್ಲಾಟ್ ಫ್ರೀ ಲಿಸ್ಟ್.                                |
| `src/topo.rs`            | `MockTopo` ಮತ್ತು fixed 12-processor layout.                                                  |
| `src/fs.rs`              | `MockFs` pure in-memory directory tree ಮತ್ತು `MockFile` handle.                              |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ಮತ್ತು `MockUnboundSock`.              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operation queues ಮತ್ತು diverse async tasks.                    |
| `examples/mock_chaos.rs` | complete demo: topology, zero-copy, cancel, files, leased buffers, page reclaim ಮತ್ತು clock. |

## usage ಮತ್ತು interface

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

complete runnable demo [examples/mock_chaos.rs](../../examples/mock_chaos.rs) ನಲ್ಲಿ ನೋಡಿ.

## interface

### driver ಮತ್ತು platform

`MockPlatform` `Platform` ಅನ್ನು implement ಮಾಡುತ್ತದೆ: `probe_topo` `MockTopo` return ಮಾಡುತ್ತದೆ, `new_driver` driver ಮತ್ತು wake handle return ಮಾಡುತ್ತದೆ; associated types `Topo`, `Wake` ಮತ್ತು `Driver` ರಿಸ್ಪೆಕ್ಟಿವ್ಲಿ `MockTopo`, `MockWake` ಮತ್ತು `MockDriver`.

`MockDriver` ಒಟ್ಟು test loop state ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಅದನ್ನು create ಮಾಡಿದ thread ನಲ್ಲಿ ಮಾತ್ರ ಬಳಸಬಹುದು.

- `new` / `with_chaos`: `DriverCfg` ಪ್ರಕಾರ calm driver ಸೃಷ್ಟಿ, ಅಥವಾ explicit chaos config ಜೊತೆ; ಎರಡೂ `Rc<Self>` ಮತ್ತು `MockWake` return ಮಾಡುತ್ತವೆ.
- `tick`: pending queue ಅನ್ನು in-flight list ಗೆ move ಮಾಡಿ ಒಂದು step forward, ಉಪಯು step ನಲ್ಲಿ complete ಆದ operations count return ಮಾಡುತ್ತದೆ.
- `advance_clock` / `now_ns`: manual forward ಅಥವಾ simulated time ಓದು.
- `chaos_stat`: counters snapshot ಪಡೆಯಿರಿ.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slot count, 4KB page count, generation floor ಮತ್ತು cumulative reclaimed page count.
- `tcp_pair` / `uds_pair`: connected stream endpoints pair ಸೃಷ್ಟಿ.
- `set_direct_supported`: bufferless open ಅನ್ನು accept ಮಾಡುವುದನ್ನು select.
- `take_wake_cnt` / `take_wake_record`: local wake records ಓದು ಮಾಡಿ zero ಮಾಡಿ; ಹಿಂದಿನ one ಇದ್ದರೂ owner thread ಮೂಲಕ `wake_from_core` ನಲ್ಲಿ register ಆದ ಕೊನೆಯ source core return ಮಾಡುತ್ತದೆ.
- `Clock` implement: `now_ns` simulated clock ಗೆ forward ಮಾಡುತ್ತದೆ.
- `IoDriver` implement: `flush_submit` pending queue ಮಾರ್ಪಡಿಸುತ್ತದೆ, `submit_wait` ಒಂದು step forward ಮಾಡುತ್ತದೆ, `reclaim_idle` immediate idle page reclaim ಮಾಡುತ್ತದೆ, `local_wake` ಈ loop ಗೆ ಸಂಬಂಧಿಸಿದ wake handle return ಮಾಡುತ್ತದೆ.
- `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ಮತ್ತು `FsDriver` ಅನ್ನು implement ಮಾಡಿ, file ಮತ್ತು socket requests ಅನ್ನು ಒಂದೇ in-flight list ನಲ್ಲಿ queue ಮಾಡುತ್ತದೆ.

### chaos config ಮತ್ತು counters

`ChaosCfg` fault rates ಅನ್ನು describe ಮಾಡುತ್ತದೆ, percentage fields `with_*` methods ಮೂಲಕ set ಮಾಡುವಾಗ 100ಕ್ಕೆ truncate ಆಗುತ್ತದೆ.

- `seed`: reproducible random stream ರ seed.
- `reorder_pct`: completion out-of-order percentage.
- `short_io_pct`: transfer truncated ಆಗುವ percentage.
- `short_max_len`: short transfer ಗೆ maximum bytes.
- `enobufs_pct`: managed buffer allocation failure percentage.
- `zc_notif_delay_max`: zero-copy notification ಮೊದಲು maximum delay ticks.
- `stale_cqe_pct`: late completion remaining percentage.
- `reclaim_every_tick`: ಪ್ರತಿ ticks ಇಡೀ idle page reclaim ಮಾಡಲು, zero ಎಂದು off ಇರುತ್ತದೆ.
- `new`: calm config, fault ಇನ್‌ಜೆಕ್ಟ್ ಮಾಡುವುದಿಲ್ಲ; `Default` `new(0)` ಗೆ equivalent.
- `stress`: high-intensity config, reorder 40%, short transfer 35%, short transfer limit 64 bytes, exhaustion 15%, notification delay 3 ticks, late 30%, ಪ್ರತಿ 16 ticks reclaim.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: individual fields ಅನ್ನು override.

`ChaosStat` counters ಅನ್ನು store ಮಾಡುತ್ತದೆ: `submit_cnt` submit count, `complete_cnt` complete count, `reorder_cnt` reorder count, `short_io_cnt` short transfer count, `enobufs_cnt` exhaustion count (pool exhaustion ಮತ್ತು injected exhaustion ಎರಡೂ count ಆಗುತ್ತವೆ), `zc_more_cnt` `MORE` ಹೊಂದಿರುವ initial completion count, `zc_notif_cnt` notification completion count, `cancel_cnt` in-flight task discard count, `orphan_drop_cnt` release ಆದ orphan slot count (completion ಸಮಯ release ಆದ orphan slots ಮತ್ತು destructor ಸಮಯ release ಆದ unadopted endpoints ಎರಡೂ count ಆಗುತ್ತವೆ), `stale_cqe_injected_cnt` injected late completion count, `stale_cqe_ignored_cnt` discarded late completion count, `reclaim_page_cnt` reclaimed page count.

`MOCK_ENOBUFS_MSG` injected exhaustion ಸಮಯ carry ಮಾಡುವ error message; `is_enobufs` error ಆ injection ಆಗಿದೆಯೇ ಎಂದು check ಮಾಡುತ್ತದೆ, ಅರ್ಥ `OutOfMemory` ಮತ್ತು message ನಲ್ಲಿ `ENOBUFS` ಒಳಗಿರಬೇಕು.

### topology

`MockTopo` 2 NUMA nodes ಅನ್ನು simulate ಮಾಡುತ್ತದೆ, ಪ್ರತೀ node ಗೆ 2 performance cores ಮತ್ತು 2 efficiency cores, ಪ್ರತೀ performance core ಗೆ 2 SMT siblings, ಒಟ್ಟು 12 logical processors.

- `new` / `with_cpu_li` / `Default`: default layout ಸೃಷ್ಟಿ, ಅಥವಾ caller ನೀಡಿದ processor list ಪ್ರಕಾರ ಸೃಷ್ಟಿ.
- `reset_pin`: current thread ನ pinning record clear ಮಾಡಿ.
- `Topology`: `probe` fixed layout return ಮಾಡುತ್ತದೆ, `allowed_cpu_li` processor list ನೀಡುತ್ತದೆ, `pin_current` current processor ನೋಂದಾಯಿಸುತ್ತದೆ, `pin_verify` record check ಮಾಡುತ್ತದೆ.

### wake

`MockWake` cross-thread wake handle, `RemoteWake` implement ಮಾಡುತ್ತದೆ.

- `wake` / `wake_from_core`: owner thread ನಲ್ಲಿ count increment ಮಾಡಿ, `wake_from_core` source core ನೋಂದಾಯಿಸುತ್ತದೆ; ಬೇರೆ thread ನಲ್ಲಿ ಎರಡೂ `Thread::unpark` ಕರೆಯುತ್ತವೆ, registration table ಬದಲಾಯಿಸುವುದಿಲ್ಲ.
- driver destruction ನಂತರ ಬರುವ wakes registration entry rebuild ಮಾಡುವುದಿಲ್ಲ, thread-local registration table linger ಆಗುವುದಿಲ್ಲ.
- `MockDriver::take_wake_record` count ಮತ್ತು recent source core ಓದು ಮಾಡಿ zero ಮಾಡುತ್ತದೆ; `take_wake_cnt` count ಮಾತ್ರ return ಮಾಡುತ್ತದೆ, ಅದೇ record zero ಮಾಡುತ್ತದೆ.

### clock

`MockClock` OS time ಓದು ಮಾಡದ monotonic clock.

- `new`: zero time ನಲ್ಲಿ stop.
- `now_ns` / `tick_cnt`: current nanoseconds ಮತ್ತು executed steps count.
- `advance` / `advance_ns`: time interval ಅಥವಾ nanoseconds ಪ್ರಕಾರ forward, saturating add.
- `step_tick`: given nanoseconds forward ಮಾಡಿ step count 1 increase ಮಾಡಿ.
- `Clock::now_ns`: inherent method ಕ್ಕೆ same name, same reading ಗೆ forward ಮಾಡುತ್ತದೆ.

### filesystem

`MockFs` `FsDriver` ಹಿಂದಿನ pure in-memory implementation: root directory `/`, paths `/` ಮತ್ತು `\` ಪ್ರಕಾರ split ಮಾಡಿ `.` ಮತ್ತು `..` resolve, ಪ್ರತೀ open file ಗೆ handle, directory listing name ಪ್ರಕಾರ sort. `MockFile` numbered handle, `Debug` implement.

- open ಸಮಯ `direct`, `create`, `create_new` ಮತ್ತು `truncate` check; parent path directory ಆಗಿರಬೇಕು, duplicate create `AlreadyExists` return.
- read/write open ಸಮಯ mode ಪ್ರಕಾರ permission check; append write file end ನಲ್ಲಿ; write file zero-extend; `file_alloc` capacity ಮಾತ್ರ reserve; `file_set_len` length adjust.
- directory operations: create, recursive create, file delete, empty dir delete, rename, dir sync ಮತ್ತು listing; root directory delete ಅಥವಾ rename ಮಾಡುವುದು ಸಾಧ್ಯವಿಲ್ಲ, rename directory ಅನ್ನು ಅದರ ಸ್ವಯಂ subtree ಗೆ move ಮಾಡುವುದು ಸಾಧ್ಯವಿಲ್ಲ.
- path valid UTF-8 ಅಲ್ಲದ, range overflow address space, directory non-empty ಮೊದಲಿನ conditions corresponding `io::ErrorKind` ಗೆ map.

`FsDriver` ಗೆ associated type `File` `MockFile`, methods: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ಮತ್ತು `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` ನ `send_file_raw` simulated file ನಿಂದ given range ಓದು ಮಾಡಿ stream endpoint ಗೆ write ಮಾಡಿ, actual bytes count return ಮಾಡುತ್ತದೆ.

### buffer pool ಮತ್ತು socket

`MockBufPool` `NetDriver::buf_pool_new` ನಿಂದ create, fixed count zero-initialized chunks ಅನ್ನು store.

- `total_cap` / `buf_len` / `free_cnt`: total chunk count, per-chunk bytes ಮತ್ತು current free count.
- chunk get failure `ENOBUFS` report, injected exhaustion ಅದೇ error ಗೆ ಅದೇ.
- `MockManagedBuf` leased chunk: `as_slice` initialized prefix, `cap` entire chunk capacity, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` implement; destructor chunk ಅನ್ನು pool ಗೆ ವಾಪಸ್ ಮಾಡುತ್ತದೆ.

`MockSock` driver ನಲ್ಲಿ registered socket handle. `MockUnboundSock` driver open ಆದ ಆದರೆ event loop ಗೆ hand over ಆದದ್ದು; `sock_adopt` driver ಮತ್ತು owner thread verify, foreign handle `Unsupported` report; accepted ಆದ ಅಥವಾ adopted ಆದ handle owner thread destructor ನಲ್ಲಿ register, driver next step endpoint release.

`NetDriver` methods: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ಮತ್ತು `sock_close`, std library socket ನಿಂದ adopt ಮಾಡುವ ಎರಡು methods `Unsupported` return.

`TcpDriver` covers: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ಮತ್ತು `tcp_shutdown`; `tcp_connect_with` ಮೊದಲು connect ಮಾಡಿ ನಂತರ buffer send.

`UdpDriver` covers: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ಮತ್ತು `udp_send_gso`, plus non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ಮತ್ತು `try_send_gso`. default segment payload 1472 bytes, datagram temp port 50000 ಹಿಂದೆ assign.

`UdsDriver` covers: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ಮತ್ತು `uds_shutdown`; path listening table same path one time ಮಾತ್ರ bind ಮಾಡಬಹುದು, local address unspecified address ನಿಂದ represent.

### ವಿಸ್ತೃತ ಚಾಸ್ ಅನುಕರಣೆ

- `ExtChaosCfg` ಮತ್ತು `ExtChaosStat`: ಕ್ರಮವಾಗಿ ಡೈರೆಕ್ಟರಿ ವೀಕ್ಷಣೆ ಓವರ್‌ಫ್ಲೋ (`watch_overflow_pct`), ಅಸ್ಥಿರ ಕ್ರಮ (`watch_reorder_pct`), ಬೈಟ್ ಲಾಕ್ ಘರ್ಷಣೆ (`lock_conflict_pct`), UDS ಹ್ಯಾಂಡಲ್ ಕ್ವಾಟಾ ಮಿತಿ (`handle_quota_cap`) ಮತ್ತು ನಿಯಂತ್ರಣ ಸಂದೇಶ ಕುರಚ್ಛೇದನ (`cmsg_trunc_pct`) ಮುಳಿಗೊಳಿಸುತ್ತವೆ.
- ಆವರಣ ವಿನಿಮೋಚನೆ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ಕಠೀರ್ಮ ಲಿಂಕ್, ಸೋಫ್ಟ್ ಲಿಂಕ್, ಸೂಚಿ ಲಾಕ್, ಸಮಯ ಮುದ್ರೆ ಮತ್ತು ವೆಕ್ಟರ್ ಓದು/ಬರಹ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ಮತ್ತು `TtyDriver` — ಎಲ್ಲವೂ ಏಕ-ಕೋರ್, ವ್ಯವಸ್ಥೆ ಕರನಗಳಿಲ್ಲದೆ Miri ಕಠಿಣ ಪರಿಶೀಲನೆಗೆ ಹೊಂದಿಕೆಯಾಗುತ್ತವೆ.
