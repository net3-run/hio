[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ର ନିର୍ଣ୍ଣାୟକ କାଓସ୍ ବ୍ୟାକଏଣ୍ଡ, ଏକକ-କୋର ଇଭେଣ୍ଟ ଲୁପ ପାଇଁ ପୁନଃଉତ୍ପାଦନଯୋଗ୍ୟ ଫଲ୍ଟ ଇଞ୍ଜେକ୍ସନ, ପ୍ୟୁର୍ ଇନ୍-ମେମୋରୀ ଫାଇଲସିଷ୍ଟମ ଓ ନେଟୱର୍କ, ଏବଂ ମାନୁଆଲ ଆଡଭାନ୍ସ କରାଯାଉଥିବା କ୍ଲକ ପ୍ରଦାନ କରେ। ଏହା completion-based operationsର submit, complete, cancel ଓ reclaimକୁ ସମାନ ଟେଷ୍ଟ ଲୁପରେ ରଖେ, ଯାହାଫଳରେ zero-copy, buffer leasing ଓ page reclaim ଭଳି ପାଥଗୁଡ଼ିକ ପ୍ରକୃତ kernel ବିନା ବାରମ୍ବାର ଯାଞ୍ଚ କରାଯାଇପାରେ।

## ମୁଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ଏକକ-କୋର ଫଲ୍ଟ ଇଞ୍ଜେକ୍ସନ: ସମସ୍ତ ଅପରେସନ ଏକ ହିଁ ଥ୍ରେଡର ଡ୍ରାଇଭର ଉପରେ କ୍ୟୁ ହୁଏ, ବୀଜ ଅନୁସାରେ ଅଣକ୍ରମିତ କମ୍ପ୍ଲିସନ, ଛୋଟ ଟ୍ରାନ୍ସଫର, ମ୍ୟାନେଜଡ ବଫର ଅଭାବ ଓ ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ଇଞ୍ଜେକ୍ଟ କରାଯାଏ।
- ପେଜଡ ସ୍ଲଟ୍ ଟେବୁଲ: `PagedSlab` 4KB ପୃଷ୍ଠାରେ 64 ଟି ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ ଧରେ; ସମ୍ପୂର୍ଣ୍ଣ ଖାଲି ପୃଷ୍ଠାଗୁଡ଼ିକ ଏକ୍ସପୋନେନ୍ସିଆଲ ମୁଭିଂ ଆଭରେଜ ଉଟରମାର୍କ ଅନୁସାରେ ଆବର୍ତ୍ତୀୟ କିମ୍ବା ମାନୁଆଲ ରିକ୍ଲେମ ସମୟରେ ମୁକ୍ତ କରାଯାଏ; ରିକ୍ଲେମ `gen_floor` ବଢ଼ାଏ, ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ପୁନଃବ୍ୟବହୃତ ସ୍ଲଟକୁ ହିଟ୍ କରିବ ନାହିଁ।
- ଦୁଇ-ପର୍ଯ୍ୟାୟ zero-copy: `tcp_send_zc` ପ୍ରଥମେ `MORE` ସହିତ କମ୍ପ୍ଲିସନ ପାଏ, ବଫର ତଥାପି କର୍ଣ୍ଣେଲ ଦ୍ୱାରା ଧାରିତ ଥାଏ, ପରେ `NOTIF` ଟାସ୍କକୁ ଉଠାଏ ଏବଂ ସେହି ସମାନ ବ୍ଲକ ଫେରାଏ; ଟାସ୍କ ବାଦ ଦିଆଗଲେ, `ManuallyDrop` ଟୋକନ ସ୍ଲଟରେ ମାଲିକାନା ରଖେ, ନୋଟିଫିକେସନ ଆସିବା ପରେ ହିଁ ମୁକ୍ତ ହୁଏ।
- ପ୍ୟୁର୍ ଇନ୍-ମେମୋରୀ ବ୍ୟାକଏଣ୍ଡ: `MockFs` ଡିରେକ୍ଟରୀ ଟ୍ରି ଓ ଫାଇଲ ବିଷୟବସ୍ତୁ ସଞ୍ଚୟ କରେ, `MockNet` ବାଇଟ୍ ରିଙ୍ଗ ସହିତ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟ ସଂଯୋଗ କରେ, ଡାଟାଗ୍ରାମ ବ୍ୟାଚ୍ ପଠା-ଗ୍ରହଣ, ସେଗମେଣ୍ଟେସନ ଅଫଲୋଡ ଓ ଏକ୍ସପ୍ଲିସିଟ କନଜେଷ୍ଟନ ନୋଟିଫିକେସନ ବିଟ୍ ସମର୍ଥନ କରେ।
- ମେମୋରି-ସ୍ଥାୟୀ ସିଗ୍ନାଲ୍ ଇଞ୍ଜେକ୍ସନ୍: `SignalState` ସ୍ଲଟ୍ ଫ୍ରି-ଲିଷ୍ଟ ଦ୍ୱାରା `MockSignal` ଲିଷ୍ଟେନିଂ ରକ୍ଷା କରେ, `inject_signal` ଓ `inject_signal_err` ସିଗ୍ନାଲ୍ ବିଟମ୍ୟାପ ଅନୁସାରେ ଲାଚ୍ ଡିଲିଭେରି ଓ ତୃଟ୍ଟି ପ୍ରଦାନ କରେ, କ୍ରମିକ୍ `await` ମଧ୍ୟରେ ଇଭେଣ୍ଟ ହରାଯାଏ ନାହିଁ, ସିଷ୍ଟମ୍ କଲ୍ ଓ ଆଟୋମିକ୍ ଇନଷ୍ଟ୍ରକ୍ସନ ଆବଶ୍ୟକ ନାହିଁ।
- ମାନୁଆଲ କ୍ଲକ: `MockClock` ଅପରେଟିଂ ସିଷ୍ଟମ ସମୟ ପଢ଼େ ନାହିଁ, ଟେଷ୍ଟ ଲୁପ୍ ଦ୍ୱାରା ଷ୍ଟେପ ଅନୁସାରେ ଆଗେଇ ନିଆଯାଏ, ଏବଂ ଡ୍ରାଇଭର ପ୍ରତ୍ୟେକ ଷ୍ଟେପରେ ସ୍ଥିର ଭାବରେ ଏକ ମିଲିସେକେଣ୍ଡ ଆଗେଇ ଥାଏ।
- ବୀଜ ପୁନଃଉତ୍ପାଦନଯୋଗ୍ୟ: ସମାନ `ChaosCfg` ବୀଜ ଏକ ହିଁ ଫଲ୍ଟ ସିକ୍ୱେନ୍ସ ଉତ୍ପାଦନ କରେ, କାଉଣ୍ଟର ଓ ସ୍ଲଟ ପୃଷ୍ଠା ପରିବର୍ତ୍ତନଗୁଡ଼ିକୁ ପ୍ରତ୍ୟେକ ଥର ତୁଳନା କରାଯାଇପାରେ।

## ଫାଇଲ ଲେଆଉଟ

| ଫାଇଲ                     | ବିଷୟବସ୍ତୁ                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ମଡ୍ୟୁଲ ଏକ୍ସପୋର୍ଟ, ସମସ୍ତ ସାର୍ବଜନୀନ ଇଣ୍ଟରଫେସ ପ୍ୟାକେଜ ମୂଳରୁ ଇମ୍ପୋର୍ଟ କରାଯାଏ।           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ଏବଂ ରାଣ୍ଡମ ଷ୍ଟ୍ରିମ।       |
| `src/clock.rs`           | `MockClock` ଏବଂ ପ୍ରତି ମିଲିସେକେଣ୍ଡ ପାଇଁ ନାନୋସେକେଣ୍ଡ ସ୍ଥିରାଙ୍କ।                       |
| `src/wake.rs`            | `MockWake`, ଥ୍ରେଡ୍-ଲୋକାଲ ୱେକ୍ ରେଜିଷ୍ଟ୍ରେସନ ଓ ଡ୍ରାଇଭର ଆଇଡି।                          |
| `src/signal.rs`          | `SignalState`, `MockSignal` ଓ ସିଗ୍ନାଲ୍ ସ୍ଲଟ୍ ଫ୍ରି-ଲିଷ୍ଟ।                                |
| `src/topo.rs`            | `MockTopo` ଏବଂ ସ୍ଥିର 12-ପ୍ରୋସେସର ଲେଆଉଟ।                                             |
| `src/fs.rs`              | `MockFs` ପ୍ୟୁର୍ ଇନ୍-ମେମୋରୀ ଡିରେକ୍ଟରୀ ଟ୍ରି ଓ `MockFile` ହ୍ୟାଣ୍ଡେଲ।                   |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ଓ `MockUnboundSock`।         |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ଅପରେସନ କ୍ୟୁ ଓ ବିଭିନ୍ନ ପ୍ରକାରର ଆସିନ୍କ ଟାସ୍କ।           |
| `examples/mock_chaos.rs` | ସମ୍ପୂର୍ଣ୍ଣ ଡେମୋ: ଟୋପୋଲୋଜି, zero-copy, କ୍ୟାନସେଲ, ଫାଇଲ, ଲିଜ୍ ବଫର, ପେଜ ରିକ୍ଲେମ ଓ କ୍ଲକ। |

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ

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

ସମ୍ପୂର୍ଣ୍ଣ ଚାଲୁଥିବା ଡେମୋ ଦେଖନ୍ତୁ [examples/mock_chaos.rs](../../examples/mock_chaos.rs)।

## ଇଣ୍ଟରଫେସ

### ଡ୍ରାଇଭର ଓ ପ୍ଲାଟଫର୍ମ

`MockPlatform` `Platform` କୁ ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ: `probe_topo` `MockTopo` ଫେରାଏ, `new_driver` ଡ୍ରାଇଭର ଓ ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ ଫେରାଏ; ସଂଯୁକ୍ତ ଟାଇପ୍ `Topo`, `Wake` ଓ `Driver` ଯଥାକ୍ରମେ `MockTopo`, `MockWake` ଓ `MockDriver`।

`MockDriver` ସମଗ୍ର ଟେଷ୍ଟ ଲୁପର ସ୍ଥିତି ଧାରଣ କରେ, ଏବଂ କେବଳ ଯେଉଁ ଥ୍ରେଡରେ ଏହା ସୃଷ୍ଟି ହୋଇଛି ସେହି ଥ୍ରେଡରେ ବ୍ୟବହାର କରାଯାଇପାରେ।

- `new` / `with_chaos`: `DriverCfg` ଅନୁସାରେ ଶାନ୍ତ ଡ୍ରାଇଭର ସୃଷ୍ଟି କରେ, କିମ୍ବା ସ୍ପଷ୍ଟ chaos କନଫିଗ ସହିତ ଆସେ; ଉଭୟ `Rc<Self>` ଓ `MockWake` ଫେରାଏ।
- `tick`: ସ୍ଟେଜିଂ କ୍ୟୁକୁ ଇନ୍-ଫ୍ଲାଇଟ୍ ଲିଷ୍ଟକୁ ପଠାଏ ଏବଂ ଏକ ଷ୍ଟେପ ଆଗେଇ ନେଏ, ସେହି ଷ୍ଟେପରେ ସମ୍ପୂର୍ଣ୍ଣ ହୋଇଥିବା ଅପରେସନ ସଂଖ୍ୟା ଫେରାଏ।
- `advance_clock` / `now_ns`: ମାନୁଆଲ ଭାବରେ ଆଗେଇ ନେଏ କିମ୍ବା ସିମୁଲେଟେଡ ସମୟ ପଢ଼େ।
- `chaos_stat`: କାଉଣ୍ଟର ସ୍ନାପସଟ୍ ଫେରାଏ।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ଇନ୍-ଫ୍ଲାଇଟ୍ ସ୍ଲଟ ସଂଖ୍ୟା, 4KB ପୃଷ୍ଠା ସଂଖ୍ୟା, ଜେନେରେସନ ଆରମ୍ଭ ଓ ମୋଟ ରିକ୍ଲେମ ହୋଇଥିବା ପୃଷ୍ଠା ସଂଖ୍ୟା।
- `tcp_pair` / `uds_pair`: ଏକ ଯୋଡ଼ି ସଂଯୁକ୍ତ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟ ସୃଷ୍ଟି କରେ।
- `set_direct_supported`: ବଫର ବିନା ଖୋଲିବା ଗ୍ରହଣ କରାଯିବ କି ନାହିଁ ଚୟନ କରେ।
- `take_wake_cnt` / `take_wake_record`: ସ୍ଥାନୀୟ ୱେକ୍ ରେକର୍ଡ ପଢ଼େ ଓ ଶୂନ୍ୟ କରେ; ଶେଷଟି ସହିତ ମାଲିକ ଥ୍ରେଡରେ `wake_from_core` ମାଧ୍ୟମରେ ସର୍ବଶେଷ ପଞ୍ଜୀକୃତ ଉତ୍ସ କୋର ମଧ୍ୟ ଫେରାଏ।
- `Clock` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ: `now_ns` ସିମୁଲେଟେଡ କ୍ଲକକୁ ଫରୱାର୍ଡ କରେ।
- `IoDriver` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ: `flush_submit` ସ୍ଟେଜିଂ କ୍ୟୁ ସ୍ଥାନାନ୍ତର କରେ, `submit_wait` ଏକ ଷ୍ଟେପ ଆଗେଇ ନେଏ, `reclaim_idle` ତୁରନ୍ତ ଖାଲି ପୃଷ୍ଠା ରିକ୍ଲେମ କରେ, `local_wake` ଏହି ଲୁପକୁ ଦର୍ଶାଉଥିବା ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ ଫେରାଏ।
- ସେହି ସମୟରେ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ଓ `FsDriver` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ, ଏବଂ ଫାଇଲ୍ ଓ ସକେଟ୍ ଅନୁରୋଧଗୁଡ଼ିକୁ ସମାନ ଇନ୍-ଫ୍ଲାଇଟ୍ ଲିଷ୍ଟରେ ରଖେ।

### କାଓସ୍ କନଫିଗ ଓ କାଉଣ୍ଟିଂ

`ChaosCfg` ଫଲ୍ଟ ହାର ବର୍ଣ୍ଣନା କରେ; ପ୍ରତିଶତ ଫିଲ୍ଡଗୁଡ଼ିକ `with_*` ମେଥଡ ଦ୍ୱାରା ସେଟ୍ ହେଲାବେଳେ 100 କୁ ସୀମିତ କରାଯାଏ।

- `seed`: ପୁନଃଉତ୍ପାଦନଯୋଗ୍ୟ ରାଣ୍ଡମ ଷ୍ଟ୍ରିମର ବୀଜ।
- `reorder_pct`: କମ୍ପ୍ଲିସନ ଅଣକ୍ରମିତ ହେବାର ପ୍ରତିଶତ।
- `short_io_pct`: ଟ୍ରାନ୍ସଫର ଛୋଟ ହୋଇଯିବାର ପ୍ରତିଶତ।
- `short_max_len`: ଛୋଟ ଟ୍ରାନ୍ସଫରର ସର୍ବାଧିକ ବାଇଟ ସଂଖ୍ୟା।
- `enobufs_pct`: ମ୍ୟାନେଜଡ ବଫର ଆଲୋକେସନ ବିଫଳ ହେବାର ପ୍ରତିଶତ।
- `zc_notif_delay_max`: zero-copy ନୋଟିଫିକେସନ ପୂର୍ବରୁ ସର୍ବାଧିକ ବିଳମ୍ବ ଟିକ୍ ସଂଖ୍ୟା।
- `stale_cqe_pct`: ବିଳମ୍ବିତ କମ୍ପ୍ଲିସନ ରଖିବାର ପ୍ରତିଶତ।
- `reclaim_every_tick`: ପ୍ରତି କେତେ ଟିକ୍ ପରେ ଥରେ ଖାଲି ପୃଷ୍ଠା ରିକ୍ଲେମ କରାଯିବ, ଶୂନ୍ୟ ଅର୍ଥ ବନ୍ଦ।
- `new`: ଶାନ୍ତ କନଫିଗ, କୌଣସି ଫଲ୍ଟ ଇଞ୍ଜେକ୍ଟ କରାଯାଏ ନାହିଁ; `Default` `new(0)` ସହିତ ସମାନ।
- `stress`: ଉଚ୍ଚ ତୀବ୍ରତା କନଫିଗ, ରିଅର୍ଡର 40%, ଛୋଟ ଟ୍ରାନ୍ସଫର 35%, ଛୋଟ ଟ୍ରାନ୍ସଫର ସୀମା 64 ବାଇଟ, ଏକ୍ସହସ୍ଟ 15%, ନୋଟିଫିକେସନ ବିଳମ୍ବ 3 ଟିକ୍, ଷ୍ଟେଲ 30%, ପ୍ରତି 16 ଟିକ୍ରେ ରିକ୍ଲେମ।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ପ୍ରତ୍ୟେକଟି ସମ୍ବନ୍ଧିତ ଫିଲ୍ଡକୁ ଅଲଗା ଭାବରେ ଓଭରରାଇଡ୍ କରେ।

`ChaosStat` କାଉଣ୍ଟରଗୁଡ଼ିକ ସଞ୍ଚୟ କରେ: `submit_cnt` ସବମିଟ ସଂଖ୍ୟା, `complete_cnt` କମ୍ପ୍ଲିଟ ସଂଖ୍ୟା, `reorder_cnt` ଅଣକ୍ରମିତ ସଂଖ୍ୟା, `short_io_cnt` ଛୋଟ ଟ୍ରାନ୍ସଫର ସଂଖ୍ୟା, `enobufs_cnt` ଏକ୍ସହସ୍ଟ ସଂଖ୍ୟା (ପୁଲ ଏକ୍ସହସ୍ଟ ଓ ଇଞ୍ଜେକ୍ଟ ଏକ୍ସହସ୍ଟ ଉଭୟ ଗଣନା ହୁଏ), `zc_more_cnt` `MORE` ସହିତ ପ୍ରଥମ କମ୍ପ୍ଲିଟ ସଂଖ୍ୟା, `zc_notif_cnt` ନୋଟିଫିକେସନ କମ୍ପ୍ଲିଟ ସଂଖ୍ୟା, `cancel_cnt` ଇନ୍-ଫ୍ଲାଇଟ୍ ଟାସ୍କ ବାଦ ଦିଆଯାଇଥିବା ସଂଖ୍ୟା, `orphan_drop_cnt` ମୁକ୍ତ ହୋଇଥିବା ଅନାଥ ସ୍ଲଟ ସଂଖ୍ୟା (କମ୍ପ୍ଲିଟ ସମୟରେ ମୁକ୍ତ ଅନାଥ ସ୍ଲଟ ଓ ଡ୍ରପ୍ ସମୟରେ ମୁକ୍ତ ଅଣ-ଦତ୍ତା ଏଣ୍ଡପଏଣ୍ଟ ଉଭୟ ଗଣନା ହୁଏ), `stale_cqe_injected_cnt` ଇଞ୍ଜେକ୍ଟ ହୋଇଥିବା ବିଳମ୍ବିତ କମ୍ପ୍ଲିଟ ସଂଖ୍ୟା, `stale_cqe_ignored_cnt` ବାଦ ଦିଆଯାଇଥିବା ବିଳମ୍ବିତ କମ୍ପ୍ଲିଟ ସଂଖ୍ୟା, `reclaim_page_cnt` ରିକ୍ଲେମ ହୋଇଥିବା ପୃଷ୍ଠା ସଂଖ୍ୟା।

`MOCK_ENOBUFS_MSG` ହେଉଛି ଇଞ୍ଜେକ୍ଟେଡ ଏକ୍ସହସ୍ଟ ସମୟରେ ବହନ କରାଯାଉଥିବା ତ୍ରୁଟି ସନ୍ଦେଶ; `is_enobufs` ନିର୍ଣ୍ଣୟ କରେ କି ତ୍ରୁଟିଟି ସେହି ଇଞ୍ଜେକ୍ସନ କି ନାହିଁ, ସର୍ତ୍ତ ହେଉଛି `OutOfMemory` ଏବଂ ସନ୍ଦେଶରେ `ENOBUFS` ଅଛି।

### ଟୋପୋଲୋଜି

`MockTopo` 2 ଟି NUMA (ଅଣ-ଏକୀକୃତ ମେମୋରୀ ଆକ୍ସେସ) ନୋଡ୍ ଅନୁକରଣ କରେ, ପ୍ରତ୍ୟେକ ନୋଡରେ 2 ଟି ପରଫରମାନ୍ସ କୋର ଓ 2 ଟି ଏଫିସିଏନ୍ସି କୋର ଅଛି, ପ୍ରତ୍ୟେକ ପରଫରମାନ୍ସ କୋର ସହିତ 2 ଟି ହାଇପରଥ୍ରେଡ୍ ସିବଲିଂ ଥାଏ, ମୋଟ 12 ଟି ଲଜିକାଲ ପ୍ରୋସେସର।

- `new` / `with_cpu_li` / `Default`: ଡିଫଲ୍ଟ ଲେଆଉଟ ନିର୍ମାଣ କରେ, କିମ୍ବା କଲର ଦ୍ୱାରା ଦିଆଯାଇଥିବା ପ୍ରୋସେସର ତାଲିକା ଅନୁସାରେ ନିର୍ମାଣ କରେ।
- `reset_pin`: ସାମ୍ପ୍ରତିକ ଥ୍ରେଡର CPU ପିନିଂ ରେକର୍ଡ ସଫା କରେ।
- `Topology`: `probe` ସ୍ଥିର ଲେଆଉଟ ଫେରାଏ, `allowed_cpu_li` ପ୍ରୋସେସର ତାଲିକା ଦିଏ, `pin_current` ସାମ୍ପ୍ରତିକ ପ୍ରୋସେସର ରେକର୍ଡ କରେ, `pin_verify` ରେକର୍ଡ ଯାଞ୍ଚ କରେ।

### ୱେକ୍

`MockWake` ହେଉଛି ଏକ କ୍ରସ୍-ଥ୍ରେଡ୍ ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ, ଯାହା `RemoteWake` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ।

- `wake` / `wake_from_core`: ମାଲିକ ଥ୍ରେଡରେ କାଉଣ୍ଟର ବଢ଼ାଏ, `wake_from_core` ଉତ୍ସ କୋର ମଧ୍ୟ ରେକର୍ଡ କରେ; ଅନ୍ୟ ଥ୍ରେଡରେ ଉଭୟ କେବଳ `Thread::unpark` କଲ କରେ, ରେଜିଷ୍ଟ୍ରେସନ ଟେବୁଲକୁ ପରିବର୍ତ୍ତନ କରେ ନାହିଁ।
- ଡ୍ରାଇଭର ନଷ୍ଟ ହେବା ପରେ ଆସିଥିବା ୱେକ୍ ରେଜିଷ୍ଟ୍ରେସନ ଏଣ୍ଟ୍ରି ପୁନଃନିର୍ମାଣ କରେ ନାହିଁ, ଏବଂ ଥ୍ରେଡ୍-ଲୋକାଲ ରେଜିଷ୍ଟ୍ରେସନ ଟେବୁଲରେ କିଛି ରହିଯାଏ ନାହିଁ।
- `MockDriver::take_wake_record` କାଉଣ୍ଟ ଓ ସର୍ବଶେଷ ଉତ୍ସ କୋର ପଢ଼େ ଏବଂ ଶୂନ୍ୟ କରେ; `take_wake_cnt` କେବଳ କାଉଣ୍ଟ ଫେରାଏ, ସେହିପରି ସେହି ରେକର୍ଡକୁ ଶୂନ୍ୟ କରେ।

### କ୍ଲକ

`MockClock` ହେଉଛି ଏକ ମୋନୋଟୋନିକ୍ କ୍ଲକ ଯାହା ଅପରେଟିଂ ସିଷ୍ଟମ ସମୟ ପଢ଼େ ନାହିଁ।

- `new`: ଶୂନ୍ୟ ସମୟରେ ରହେ।
- `now_ns` / `tick_cnt`: ସାମ୍ପ୍ରତିକ ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଓ ନିଷ୍ପାଦିତ ଷ୍ଟେପ ସଂଖ୍ୟା।
- `advance` / `advance_ns`: ସମୟ ବ୍ୟବଧାନ କିମ୍ବା ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଦ୍ୱାରା ଆଗେଇ ନେଏ, ସାଚୁରେଟିଂ ଆଡିସନ ସହିତ।
- `step_tick`: ଦିଆଯାଇଥିବା ନାନୋସେକେଣ୍ଡ ସଂଖ୍ୟା ଆଗେଇ ନେଏ ଏବଂ ଷ୍ଟେପ ସଂଖ୍ୟାକୁ ଏକ ବଢ଼ାଏ।
- `Clock::now_ns`: ଇନହେରେଣ୍ଟ ମେଥଡ ସହିତ ସମାନ ନାମ, ସେହି ସମାନ ପଠନକୁ ଫରୱାର୍ଡ କରେ।

### ଫାଇଲ ସିଷ୍ଟମ

`MockFs` ହେଉଛି `FsDriver` ପଛରେ ଥିବା ପ୍ୟୁର୍ ଇନ୍-ମେମୋରୀ ଇମ୍ପ୍ଲିମେଣ୍ଟେସନ: ରୁଟ୍ ଡିରେକ୍ଟରୀ `/`, ପାଥକୁ `/` ଓ `\` ଦ୍ୱାରା ବିଭାଜନ କରାଯାଏ ଏବଂ `.` ଓ `..` ସମାଧାନ କରାଯାଏ, ପ୍ରତ୍ୟେକ ଖୋଲାଯାଇଥିବା ଫାଇଲ ଏକ ହ୍ୟାଣ୍ଡେଲ ସହିତ ମେଳ ଖାଏ, ଡିରେକ୍ଟରୀ ତାଲିକା ନାମ ଅନୁସାରେ ସର୍ଟ ହୁଏ। `MockFile` ହେଉଛି ଏକ କ୍ରମାଙ୍କିତ ହ୍ୟାଣ୍ଡେଲ, ଯାହା `Debug` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ।

- ଖୋଲିବା ସମୟରେ `direct`, `create`, `create_new` ଓ `truncate` ଯାଞ୍ଚ କରାଯାଏ; ପ୍ୟାରେଣ୍ଟ ପାଥ ଏକ ଡିରେକ୍ଟରୀ ହେବା ଆବଶ୍ୟକ, ପୁନଃ ସୃଷ୍ଟି କଲେ `AlreadyExists` ଫେରାଏ।
- ପଠନ-ଲେଖନ ଖୋଲିବା ସମୟର ମୋଡ ଅନୁସାରେ ଅନୁମତି ଯାଞ୍ଚ କରେ; ଆପେଣ୍ଡ ଲେଖା ଫାଇଲ ଶେଷରେ ପଡ଼େ; ଲେଖା ଫାଇଲକୁ ଶୂନ୍ୟରେ ବିସ୍ତାର କରେ; `file_alloc` କେବଳ କ୍ଷମତା ସଂରକ୍ଷିତ କରେ; `file_set_len` ଲମ୍ବାକୁ ଆଡଜଷ୍ଟ କରେ।
- ଡିରେକ୍ଟରୀ ଅପରେସନରେ ସୃଷ୍ଟି, ପୁନରାବୃତ୍ତି ସୃଷ୍ଟି, ଫାଇଲ ଡିଲିଟ, ଖାଲି ଡିରେକ୍ଟରୀ ଡିଲିଟ, ରିନେମ, ଡିରେକ୍ଟରୀ ସିଙ୍କ ଓ ତାଲିକାଭୁକ୍ତକରଣ ଅନ୍ତର୍ଭୁକ୍ତ; ରୁଟ୍ ଡିରେକ୍ଟରୀକୁ ଡିଲିଟ କିମ୍ବା ରିନେମ କରାଯାଇପାରିବ ନାହିଁ, ରିନେମ ସମୟରେ ଡିରେକ୍ଟରୀକୁ ତାହାର ନିଜ ସବଟ୍ରିକୁ ସ୍ଥାନାନ୍ତର କରାଯାଇପାରିବ ନାହିଁ।
- ପାଥ ବୈଧ UTF-8 ନ ହେବା, ରେଞ୍ଜ ଠିକଣା ସ୍ପେସରୁ ଓଭରଫ୍ଲୋ ହେବା, ଡିରେକ୍ଟରୀ ଖାଲି ନ ଥିବା ଆଦି ଅବସ୍ଥା ସମ୍ବନ୍ଧିତ `io::ErrorKind` କୁ ମ୍ୟାପ୍ କରାଯାଏ।

`FsDriver` ର ସଂଯୁକ୍ତ ଟାଇପ୍ `File` ହେଉଛି `MockFile`, ଏଥିରେ ଥିବା ମେଥଡଗୁଡ଼ିକ ମଧ୍ୟରେ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ଏବଂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ଅନ୍ତର୍ଭୁକ୍ତ।

`SendFileDriver` ର `send_file_raw` ସିମୁଲେଟେଡ ଫାଇଲରୁ ନିର୍ଦ୍ଦିଷ୍ଟ ରେଞ୍ଜ ପଢ଼େ ଏବଂ ଷ୍ଟ୍ରିମ୍ ଏଣ୍ଡପଏଣ୍ଟରେ ଲେଖେ, ଏବଂ ପ୍ରକୃତ ବାଇଟ ସଂଖ୍ୟା ଫେରାଏ।

### ବଫର ପୁଲ ଓ ସକେଟ୍

`MockBufPool` `NetDriver::buf_pool_new` ଦ୍ୱାରା ସୃଷ୍ଟି ହୁଏ, ଏବଂ ନିର୍ଦ୍ଦିଷ୍ଟ ସଂଖ୍ୟକ ଶୂନ-ଇନିସିଆଲାଇଜଡ ବ୍ଲକ ସଞ୍ଚୟ କରେ।

- `total_cap` / `buf_len` / `free_cnt`: ମୋଟ ବ୍ଲକ ସଂଖ୍ୟା, ପ୍ରତ୍ୟେକ ବ୍ଲକର ବାଇଟ ସଂଖ୍ୟା ଓ ସାମ୍ପ୍ରତିକ ମୁକ୍ତ ସଂଖ୍ୟା।
- ବ୍ଲକ ନେବାରେ ବିଫଳ ହେଲେ `ENOBUFS` ରିପୋର୍ଟ ହୁଏ, ଇଞ୍ଜେକ୍ଟ କରାଯାଇଥିବା ଏକ୍ସହସ୍ଟ ମଧ୍ୟ ସେହି ସମାନ ତ୍ରୁଟିକୁ ନେଇଯାଏ।
- `MockManagedBuf` ହେଉଛି ଭାଡ଼ାରେ ନିଆଯାଇଥିବା ବ୍ଲକ: `as_slice` ଇନିସିଆଲାଇଜଡ ପ୍ରିଫିକ୍ସ ଦିଏ, `cap` ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ କ୍ଷମତା ଦିଏ, ଏବଂ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ଓ `SetLen` ଇମ୍ପ୍ଲିମେଣ୍ଟ କରେ; ଡ୍ରପ୍ ସମୟରେ ବ୍ଲକକୁ ପୁଲକୁ ଫେରାଇଦିଏ।

`MockSock` ହେଉଛି ଡ୍ରାଇଭରରେ ପଞ୍ଜୀକୃତ ସକେଟ୍ ହ୍ୟାଣ୍ଡେଲ। `MockUnboundSock` ହେଉଛି ଡ୍ରାଇଭର ଖୋଲିଥିବା କିନ୍ତୁ ଏପର୍ଯ୍ୟନ୍ତ ଇଭେଣ୍ଟ ଲୁପକୁ ଦିଆଯାଇନଥିବା ହ୍ୟାଣ୍ଡେଲ; `sock_adopt` ଡ୍ରାଇଭର ଓ ମାଲିକ ଥ୍ରେଡ ଯାଞ୍ଚ କରେ, ବାହ୍ୟ ହ୍ୟାଣ୍ଡେଲ `Unsupported` ରିପୋର୍ଟ କରେ; ଗ୍ରହଣ ହୋଇଛି କିନ୍ତୁ ଅପନା ହୋଇନଥିବା ହ୍ୟାଣ୍ଡେଲ ମାଲିକ ଥ୍ରେଡରେ ଡ୍ରପ୍ ସମୟରେ ପଞ୍ଜୀକୃତ ହୁଏ, ଡ୍ରାଇଭର ପରବର୍ତ୍ତୀ ଷ୍ଟେପରେ ଏଣ୍ଡପଏଣ୍ଟ ମୁକ୍ତ କରେ।

`NetDriver` ର ମେଥଡଗୁଡ଼ିକ ହେଉଛି `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ଓ `sock_close`; ଷ୍ଟାଣ୍ଡାର୍ଡ ଲାଇବ୍ରେରୀ ସକେଟରୁ ନେଇଥିବା ଦୁଇଟି ମେଥଡ `Unsupported` ଫେରାଏ।

`TcpDriver` ରେ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ଓ `tcp_shutdown` ଅନ୍ତର୍ଭୁକ୍ତ; `tcp_connect_with` ପ୍ରଥମେ ସଂଯୋଗ କରେ ତାପରେ ବଫର ପଠାଏ।

`UdpDriver` ରେ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ଓ `udp_send_gso` ଅନ୍ତର୍ଭୁକ୍ତ, ଏଥିସହ ଅବରୋଧକାରୀ (non-blocking) `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ଓ `try_send_gso` ଅଛି। ଡିଫଲ୍ଟ ସେଗମେଣ୍ଟେଡ ପେଲୋଡ 1472 ବାଇଟ, ଏବଂ ଡାଟାଗ୍ରାମ ଇଫେମେରାଲ ପୋର୍ଟ 50000 ରୁ ଆରମ୍ଭ କରି ଆବଣ୍ଟନ ହୁଏ।

`UdsDriver` ରେ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ଓ `uds_shutdown` ଅନ୍ତର୍ଭୁକ୍ତ; ପାଥ ଲିଷ୍ଟେନିଂ ଟେବୁଲ ସୁନିଶ୍ଚିତ କରେ ଯେ ସମାନ ପାଥ କେବଳ ଥରେ ବାଇଣ୍ଡ ହୋଇପାରେ, ଏବଂ ସ୍ଥାନୀୟ ଠିକଣା ଅନିର୍ଦ୍ଦିଷ୍ଟ ଠିକଣା ଦ୍ୱାରା ଦର୍ଶାଯାଏ।

### ପ୍ରସାରିତ Chaos ସିମୁଲେସନ୍

- `ExtChaosCfg` ଓ `ExtChaosStat`: ଅଲଗା ଭାବେ ଅଭିମୁଖୀ ଦିଗ ନିରୀକ୍ଷଣ ଅତିରିକ୍ତିତା (`watch_overflow_pct`), ବିହନୀୟ କ୍ରମ (`watch_reorder_pct`), ବାଇଟ୍ ଲକ୍ ସଂଘର୍ଷ (`lock_conflict_pct`), UDS ହ୍ୟାଣ୍ଡଲ୍ କ୍ୱୋଟା ସୀମା (`handle_quota_cap`), ଓ ନିୟନ୍ତ୍ରଣ ବାର୍ତ୍ତା କଟକ୍ରମଣ (`cmsg_trunc_pct`) ଅନ୍ତର୍ଭୁକ୍ତ କରେ।
- କଭରେଜ୍ କବଚା: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ହାର୍ଡ ଲିଙ୍କ, ସଫ୍ଟ ଲିଙ୍କ, ରେଞ୍ଜ ଲକ୍, ସମୟ-ମୁହୂର୍ତ୍ତ ଓ ଭେକ୍ଟର ପଢ଼ା-ଲେଖା), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ଓ `TtyDriver`, ସମସ୍ତେ ସିଙ୍ଗଲ୍-କର୍ଣ୍ଣ ନିବ୍ହେ ସିସ୍ଟମ୍ କଲ୍ ରଖି Miri କଠୋର ପରୀକ୍ଷା ପାଇଁ ଅନୁକୂଳ।
