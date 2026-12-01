[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio نىڭ ئېنىق مۆلچەرلىك خەتەرلىك ئارقا قېپى، يەككە يادرو ۋەقە داۋرىغا قايتا ھاسىل قىلغۇدەك ئىنازات كىرگۈزۈش، سۇپىك خاتىرىت سىستېمىسى بىلەن تور، شۇنداقلا قول بىلەن سۈرۈلۈپ ئىلگىرىلىتىلىدىغان ۋاقىت مېخانىزمىنى تەمىنلەيدۇ. ئۇ تاماملانغان ھەرىكلەرنىڭ يوللانمىسى، تاماملىنىشى، بىكار قىلىنىشى ۋە قايتا ئىشلىتىلىشىنى ئوخشاش بىر تېست ھەل قىلىش داۋرىدا بىرلەشتۈرۈپ، نۆل كوپىيە، بۇفر ئىجاراتى ۋە بېك كېتىلۈش قاتارلىق يوللارنى ھەقىقىي يادرو يوق ھالدا قايتا-قايتا دەلىللەشكە بولىدۇ.

## ئاساسىي ئالاھىدىلىكلەر

- يەككە يادرو ئىنازات كىرگۈزۈش: بارلىق ھەرىكلەر بىر خىل ئېلېمېنتنىڭ ھەرىكلەتكۈچىدە نوپۇزغا قويۇلۇپ، كۆزى بويىچە تارتىشقىچە تاماملىنىش، قىسقا يەتكۈزۈش، باشقۇرۇلغان بۇفر تۈگەش ۋە كېچىككەن تاماملىنىش كىرگۈزۈلىدۇ.
- بېك ۋەزىمىسى: `PagedSlab` 4KB بېك ئارقىلىق 64 داۋاملىق ۋەزىمىسىنى ساقلايدۇ، پۈتۈنلىك قۇر بېكلار ئۇسسىپلېنتس ھەرىكەت ئوتتۇرىچە سەۋىيىسىگە ئاساسەن پېرىئودىك كېتىلۈشتە ياكى قول بىلەن كېتىلۈشتە ئازاد قىلىنىدۇ؛ كېتىلۈش `gen_floor` نى كۆتۈرۈپ، كېچىككەن تاماملىنىش قايتا ئىشلىتىلگەن ۋەزىمىسىگە تەسىر كۆرسەتمەيدۇ.
- ئىككى باسقۇچلۇق نۆل كوپىيە: `tcp_send_zc` ئالدى بىلەن `MORE` ئالامىتى بار تاماملىنىشنى قوبۇل قىلىدۇ، بۇفر يەنىلا يادرو تەرىپىدىن تۇتۇلۇپ تۇرىدۇ، ئاندىن `NOTIF` ۋەزىپىنى ئويغىتىپ ئوخشاش بۆلەكنى قايتۇرىدۇ؛ ۋەزىپە تاشلانسا، `ManuallyDrop` بەلگىسى مەلەكەت ھوقۇقىنى ۋەزىمىسىدە ساقلاپ قالىدۇ، بىلدۈرۈش يېتىپ كەلگەندەلا ئازاد قىلىنىدۇ.
- سۇپىك خاتىرىت ئارقا قېپى: `MockFs` مۇنبىر ئاگاچچىسى بىلەن ھۆججەت مەزمۇنىنى ساقلايدۇ، `MockNet` بېيت ھالقى ئارقىلىق ئاقىم ئۇچلىرىنى بېسىدۇ، سانلىق مەلۇمات پاتچىسى توپلام يوللاش/قوبۇل قىلىش، پارتا بوشىتىش ۋە ئېنىق قىسنەش ئۇقتۇرۇش رەڭىنى قوللايدۇ.
- ھافىزا ھالىتىدىكى سىگنال كىرگۈزۈش: `SignalState` ساقلاش ئورۇنلىرىنىڭ ئەركىن تىزىملىكى ئارقىلىق `MockSignal` كۆزىتىشىنى ساقلايدۇ، `inject_signal` ۋە `inject_signal_err` سىگنال بىت رەسىمى بويىچە لاچەك يەتكۈزۈش ۋە خاتالىق كىرگۈزۈشنى ئېلىپ بېرىدۇ، ئۇدا `await` لار ئارىسىدا ۋاقىيا يوقىمايدۇ، سىستېما قارغۇشى ۋە ئاتوملۇق بۇيرۇق كېرەك ئەمەس.
- قول بىلەن سۈرۈلۈپ ئىلگىرىلىتىلىدىغان ۋاقىت: `MockClock` ئوپېراتسىيە سىستېمىسى ۋاقىتىنى ئوقۇمايدۇ، تېست ھەل قىلىش داۋرى قەدەم-قەدەم ئىلگىرىلىتىدۇ، ھەرىكلەتكۈچى ھەر قەدەمدە بىر مىللىسېكۇنت بېكىتلىك ئىلگىرىلىشىدۇ.
- كۆز قايتا ھاسىل قىلغۇدەك: ئوخشاش `ChaosCfg` كۆزى ئوخشاش بىر ئىنازات زەنجىرىنى ھاسىل قىلىدۇ، سانلىق ۋە ۋەزىمى بېك ئۆزگىرىشلىرى بىر-بىرىمەن سېلىشتۇرۇلۇشى مۇمكىن.

## ھۆججەت تەقسىماتى

| ھۆججەت                   | مەزمۇن                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | مودۇل ئېلان قىلىش، ئوچۇق ئارائاللىقلىق ھەممىسى پاكېت يىلتىزىدىن كىرىملىنىدۇ.                    |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `MOCK_ENOBUFS_MSG`، `is_enobufs` ۋە تاسادىپىي ئاقىم.                   |
| `src/clock.rs`           | `MockClock` ۋە ھەر مىللىسېكۇنتنىڭ نانوسېكۇنت تۇراقلىق قىممىتى.                                  |
| `src/wake.rs`            | `MockWake`، ئېلېمېنت يەرلىك ئويغىتىش تىزىملىتىشى ۋە ھەرىكلەتكۈچى نومۇرى.                        |
| `src/signal.rs`          | `SignalState`، `MockSignal` ۋە سىگنال ساقلاش ئورۇنلىرىنىڭ ئەركىن تىزىملىكى.                                |
| `src/topo.rs`            | `MockTopo` ۋە بېكىتلىك 12 پروتسېسسور تەقسىماتى.                                                 |
| `src/fs.rs`              | `MockFs` سۇپىك خاتىرىت مۇنبىر ئاگاچچىسى ۋە `MockFile` ۋەزىپىسى.                                 |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` ۋە `MockUnboundSock`.                    |
| `src/driver.rs`          | `MockDriver`، `MockPlatform`، ھەرىكەت نوپۇزى ۋە ئوخشىمىغان خىل ئەسەپسىز ۋەزىپىلەر.              |
| `examples/mock_chaos.rs` | تولۇق كۆرسىتىش: توپولوگىيە، نۆل كوپىيە، بىكار قىلىش، ھۆججەت، ئىجارە بۇفر، بېك كېتىلۈش ۋە ۋاقىت. |

## ئىشلىتىش ۋە ئارائاللىقلىق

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

تولۇق ئىجرا قىلغۇدەك كۆرسىتىش [examples/mock_chaos.rs](../../examples/mock_chaos.rs) نى كۆرۈڭ.

## ئارائاللىقلىق

### ھەرىكلەتكۈچى ۋە پلاتفورما

`MockPlatform` `Platform` نى ئەمەلگە ئاسرايدۇ: `probe_topo` `MockTopo` قايتۇرىدۇ، `new_driver` ھەرىكلەتكۈچى ۋە ئويغىتىش ۋەزىپىسىنى قايتۇرىدۇ؛ مۇناسىۋەتلىك تىپ `Topo`، `Wake` ۋە `Driver` ماساۋەتتە `MockTopo`، `MockWake` ۋە `MockDriver` بولىدۇ.

`MockDriver` پۈتۈن تېست ھەل قىلىش داۋرىنىڭ ھالىتىنى تۇتۇپ تۇرىدۇ، پەقەت ئۇنى يارىتىن ئېلېمېنتتا ئىشلىتىلىدۇ.

- `new` / `with_chaos`: `DriverCfg` بويىچە تىنچ ھەرىكلەتكۈچى يارىتىدۇ، ياكى ئېنىق خەتەرلىك تەنپىلىك بىلەن؛ ھەر ئىككىسى `Rc<Self>` ۋە `MockWake` قايتۇرىدۇ.
- `tick`: ئۈنۈم نوپۇزىنى داۋاملىق تىزىملىكىگە قويۇپ بىر قەدەم ئىلگىرىلىتىدۇ، بۇ قەدەمدە تاماملانغان ھەرىكەت سانىنى قايتۇرىدۇ.
- `advance_clock` / `now_ns`: قول بىلەن ئىلگىرىلىتىش ياكى سىمۇللياتسىيە ۋاقىتىنى ئوقۇش.
- `chaos_stat`: سانلىق ئۈنۈمىنىڭ تۈرمۈكچە كۆپىنى ئېلىش.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: داۋاملىق ۋەزىمى سانى، 4KB بېك سانى، بۇلۇق باشلىنىش نۇقتىسى ۋە جەمئىي كېتىلگەن بېك سانى.
- `tcp_pair` / `uds_pair`: جۇپتلاشقان ئىككى ئاقىم ئۇچىنى يارىتىش.
- `set_direct_supported`: بۇفرسىز ئېچىشنى قوبۇل قىلىش-قىلماستىن تاللاش.
- `take_wake_cnt` / `take_wake_record`: يەرلىك ئويغىتىش تىزىملىتىشىنى ئوقۇپ نۆلگە قايتۇرىدۇ؛ ئىككىنچىسى يەنە ئەڭ يېقىنقى ھوقۇق ئىگى ئېلېمېنتتا `wake_from_core` ئارقىلىق تىزىملىتىلگەن مەنبە يادروسىنى قايتۇرىدۇ.
- `Clock` نى ئەمەلگە ئاسرايدۇ: `now_ns` سىمۇللياتسىيە ۋاقىتقا يۆنىلىدۇ.
- `IoDriver` نى ئەمەلگە ئاسرايدۇ: `flush_submit` ئۈنۈم نوپۇزىنى يۆتكەيدۇ، `submit_wait` بىر قەدەم ئىلگىرىلىتىدۇ، `reclaim_idle` دەلىك بېكلارنى دەرھال كېتىدۇ، `local_wake` بۇ ھەل قىلىش داۋرىغا كۆرسىتىدىغان ئويغىتىش ۋەزىپىسىنى قايتۇرىدۇ.
- بىرلا ۋاقىتتا `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` ۋە `FsDriver` نىمۇ ئەمەلگە ئاسرايدۇ، ھۆججەت ۋە سوكتى تەلىپلىرىنى ئوخشاش داۋاملىق تىزىملىككە نوپۇزغا قويىدۇ.

### خەتەرلىك تەنپىلىك ۋە سانلىق

`ChaosCfg` ئىنازات نىسبىتىنى تەسۋىرلايدۇ، پىرىسېنت تەرەپلىرى `with_*` ئۇسۇلى بىلەن تەڭشەلگەندە 100 گە قىسىلىدۇ.

- `seed`: قايتا ھاسىل قىلغۇدەك تاسادىپىي ئاقىمنىڭ كۆزى.
- `reorder_pct`: تارتىشقىچە تاماملىنىشنىڭ پىرىسېنتى.
- `short_io_pct`: يەتكۈزۈش قىسقارتىلغان پىرىسېنتى.
- `short_max_len`: قىسقا يەتكۈزۈشنىڭ ئەڭ چوڭ بېيت سانى.
- `enobufs_pct`: باشقۇرۇلغان بۇفر تەقسىملىنىشىدە مەغلۇب بولغان پىرىسېنتى.
- `zc_notif_delay_max`: نۆل كوپىيە ئۇقتۇرۇشتىن بۇرۇنكى ئەڭ چوڭ كېچىككەن سەن-سەن سانى.
- `stale_cqe_pct`: كېچىككەن تاماملىنىش قالدۇرۇلغان پىرىسېنتى.
- `reclaim_every_tick`: ھەر قانچە سەن-سەندە بىر قېتىم دەلىك بېكلارنى كېتىدۇ، نۆل ئېتىۋېتىشنى بىلدۈرىدۇ.
- `new`: تىنچ تەنپىلىك، ئىنازات كىرگۈزۈلمەيدۇ؛ `Default` `new(0)` بىلەن تەڭ.
- `stress`: يۇقىرى كۈچلۈك تەنپىلىك، تارتىشقىچە 40%، قىسقا يەتكۈزۈش 35%، قىسقا يەتكۈزۈش چەكلىمىسى 64 بېيت، تۈگەش 15%، ئۇقتۇرۇش كېچىكىش 3 سەن-سەن، كېچىكىش 30%، ھەر 16 سەن-سەندە كېتىدۇ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ھەر بىرى ماس تەرەپلىكنى يەرلىك ئۆزگەرتىدۇ.

`ChaosStat` سانلىق قۇرۇلمىسىنى ساقلايدۇ: `submit_cnt` يوللانما سانى، `complete_cnt` تاماملىنىش سانى، `reorder_cnt` تارتىشقىچە سانى، `short_io_cnt` قىسقا يەتكۈزۈش سانى، `enobufs_cnt` تۈگەش قېتىملىرى (ئامبار تۈگەش ۋە كىرگۈزۈلگەن تۈگەش ھەر ئىككىسى سېلىنىدۇ)، `zc_more_cnt` `MORE` ئالامىتى بار بىرىنچى تاماملىنىش سانى، `zc_notif_cnt` ئۇقتۇرۇش تاماملىنىش سانى، `cancel_cnt` داۋاملىق ۋەزىپىلەردە تاشلانغان سانى، `orphan_drop_cnt` ئازاد قىلىنغان يەتەكسىز ۋەزىمى سانى (تاماملىنىشتا ئازاد قىلىنغان يەتەكسىز ۋەزىمىلەر ۋە تۈگىتىشتە ئازاد قىلىنغان ئىگىسىز ئۇچلار ھەر ئىككىسى سېلىنىدۇ)، `stale_cqe_injected_cnt` كىرگۈزۈلگەن كېچىككەن تاماملىنىش سانى، `stale_cqe_ignored_cnt` تاشلانغان كېچىككەن تاماملىنىش سانى، `reclaim_page_cnt` كېتىلگەن بېك سانى.

`MOCK_ENOBUFS_MSG` كىرگۈزۈلگەن تۈگەشتە يۆلەنگەن خاتالىق خەۋىرى؛ `is_enobufs` خاتالىقنىڭ بۇ كىرگۈزۈش ئەمەسلىكىنى ئانلايدۇ، شەرتى `OutOfMemory` بولۇپ ۋە خەۋەردە `ENOBUFS` بارلىقى.

### توپولوگىيە

`MockTopo` 2 بىر تەڭ ئەمەس مەلۇمات ئېھتىياجى تۈگۈنىنى سىمۇللياتسىيە قىلىدۇ، ھەر بىر تۈگۈندە 2 پېرىنسىپ يادروسى ۋە 2 ئېنېرگىيە ئۈنۈمى يادروسى بار، ھەر بىر پېرىنسىپ يادروسىدا 2 ھېپېرتىرىدلىق ۋەت ۋارىس بار، جەمئىي 12 لوگىك پروتسېسسور.

- `new` / `with_cpu_li` / `Default`: بوش تەقسىماتنى قۇرىدۇ، ياكى چاقىرىغۇچى تەمىنلىگەن پروتسېسسور تىزىملىكى بويىچە قۇرىدۇ.
- `reset_pin`: ھازىرقى ئېلېمېنتنىڭ يادروغا باغلىنىش تىزىملىتىشىنى تازىلايدۇ.
- `Topology`: `probe` بېكىتلىك تەقسىماتنى قايتۇرىدۇ، `allowed_cpu_li` پروتسېسسور تىزىملىكىنى بېرىدۇ، `pin_current` ھازىرقى پروتسېسسورنى تىزىملىتىدۇ، `pin_verify` تىزىملىتىشنى تەكشۈرىدۇ.

### ئويغىتىش

`MockWake` ئېلېمېنت ئارىلىق ئويغىتىش ۋەزىپىسى، `RemoteWake` نى ئەمەلگە ئاسرايدۇ.

- `wake` / `wake_from_core`: ھوقۇق ئىگى ئېلېمېنتتا سانلىقنى قوشۇپ ئۆتىدۇ، `wake_from_core` يەنە مەنبە يادروسىنى تىزىملىتىدۇ؛ باشقا ئېلېمېنتتا ھەر ئىككىسى پەقەت `Thread::unpark` نى چاقىرىدۇ، تىزىملىتىش جەدۋىلىنى ئۆزگەرتەلمەيدۇ.
- ھەرىكلەتكۈچى تۈگىتىلگەندىن كېيىن كەلگەن ئويغىتىش تىزىملىتىش بېرىنى قايتا قۇرمىغۇ، ئېلېمېنت يەرلىك تىزىملىتىش جەدۋىلى قالمايدۇ.
- `MockDriver::take_wake_record` سانلىق ۋە ئەڭ يېقىنقى مەنبە يادروسىنى ئوقۇپ نۆلگە قايتۇرىدۇ؛ `take_wake_cnt` پەقەت سانلىقنى قايتۇرىدۇ، بۇ تىزىملىتىشمۇ نۆلگە قايتۇرۇلىدۇ.

### ۋاقىت

`MockClock` ئوپېراتسىيە سىستېمىسى ۋاقىتىنى ئوقۇمايدىغان بىر تەرەپلىك ۋاقىت سېسېمىسى.

- `new`: نۆل ۋاقىتتا توختىيدۇ.
- `now_ns` / `tick_cnt`: ھازىرقى نانوسېكۇنت سانى ۋە ئىجرا قىلىنغان قەدەم سانى.
- `advance` / `advance_ns`: ۋاقىت ئارىلىقى ياكى نانوسېكۇنت سانى بويىچە ئىلگىرىلىتىدۇ، تويۇنچە قوشىدۇ.
- `step_tick`: بېرىلگەن نانوسېكۇنت سانىغا ئىلگىرىلىتىپ قەدەم سانىنى بىر ئاشۇرىدۇ.
- `Clock::now_ns`: تەبىئىي ئۇسۇل بىلەن ئوخشاش ئىسىم، ئوخشاش ئوقۇمغا يۆنىلىدۇ.

### خاتىرىت سىستېمىسى

`MockFs` `FsDriver` نىڭ سىرتىدىكى سۇپىك خاتىرىت ئىجرائىسى: يىلتىز مۇنبىر `/`، يول `/` ۋە `\` بويىچە پارچىلىنىپ `.` ۋە `..` يۆتكىلىدۇ، ھەر بىر ئېچىلغان ھۆججەت بىر ۋەزىپىگە ماس كېلىدۇ، مۇنبىر تىزىملىكى ئاتالغۇ بويىچە تەرتىپلىنىدۇ. `MockFile` نومۇرلۇق ۋەزىپە، `Debug` نى ئەمەلگە ئاسرايدۇ.

- ئېچىلگەندە `direct`، `create`، `create_new` ۋە `truncate` تەكشۈرۈلىدۇ؛ ئاتا يول مۇنبىر بولۇشى شەرت، تەكرار يارىتىش `AlreadyExists` قايتۇرىدۇ.
- ئوقۇش/يېزىش ئېچىلغان ۋاقتىدىكى ھالىتىگە قاراپ مەلەكەتنى تەكشۈرىدۇ؛ قوشۇپ يېزىش ھۆججەت ئاخىرىغا يېزىلىدۇ؛ يېزىش ھۆججەتنى نۆلگە كېڭەيتىدۇ؛ `file_alloc` پەقەت سىغىمنى ساقلايدۇ؛ `file_set_len` ئۇزۇنلۇقنى تەڭشەيدۇ.
- مۇنبىر ھەرىكلەرى يارىتىش، رېكرېسىۋ يارىتىش، ھۆججەت ئۆچۈرۈش، قۇر مۇنبىر ئۆچۈرۈش، قايتا ئاتالاش، مۇنبىر ماسلىشىش ۋە تىزىملىنىشنى كۆپلىىدۇ؛ يىلتىز مۇنبىر ئۆچۈرۈشمۇ ياكى قايتا ئاتالاشمۇ بولمايدۇ، قايتا ئاتالاش مۇنبىرنى ئۆزىنىڭ ئاستى تۈگىنىگە يۆتكەيمەس.
- يول رەسمىي UTF-8 ئەمەسلىكى، دائىرە ئادرېس بوشلۇقىدىن ئېشىپ كېتىش، مۇنبىر قۇر بولماسلىقى قاتارلىق ئەھۋاللار ماس `io::ErrorKind` غا ئايلاندۇرۇلىدۇ.

`FsDriver` نىڭ مۇناسىۋەتلىك تىپى `File` بولۇپ `MockFile` بولىدۇ، ئۇسۇللىرى: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، شۇنداقلا `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.

`SendFileDriver` نىڭ `send_file_raw` سىمۇللياتسىيە ھۆججىتىدىن بەلگىلەنگەن ئارىلىقنى ئوقۇپ ئاقىم ئۇچىغا يېزىدۇ، ھەقىقىي بېيت سانىنى قايتۇرىدۇ.

### بۇفر ئامبارى ۋە سوكتى

`MockBufPool` `NetDriver::buf_pool_new` تەرىپىدىن يارىتىلىدۇ، بېكىتلىك ساندىكى نۆل تۇنجى قېتىملىق بۆلەكلەرنى ساقلايدۇ.

- `total_cap` / `buf_len` / `free_cnt`: بۆلەك جەمئىي سانى، ھەر بۆلەكنىڭ بېيت سانى ۋە ھازىرقى بوش سانى.
- بۆلەك ئېلىش مەغلۇب بولسا `ENOBUFS` خاتالىق بېرىلىدۇ، كىرگۈزۈلگەن تۈگەشمۇ ئوخشاش خاتالىققا يېتىدۇ.
- `MockManagedBuf` ئىجارە بېرىلگەن بۆلەك: `as_slice` تەييارلانغان ئالدى قىسمىنى بېرىدۇ، `cap` پۈتۈن بۆلەكنىڭ سىغىمىنى بېرىدۇ، `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئەمەلگە ئاسرايدۇ؛ تۈگىتىلگەندە بۆلەكنى ئامبارغا قايتۇرىدۇ.

`MockSock` ھەرىكلەتكۈچىدە تىزىملىتىلغان سوكتى ۋەزىپىسى. `MockUnboundSock` ھەرىكلەتكۈچى ئېچقان لېكىن يەنە ۋەقە داۋرىغا تەپلەنمىگەن ۋەزىپە؛ `sock_adopt` ھەرىكلەتكۈچى ۋە ھوقۇق ئىگى ئېلېمېنتنى تەكشۈرىدۇ، باشقىدىن كەلگەن ۋەزىپىگە `Unsupported` قايتۇرىدۇ؛ قوبۇل قىلىنغان لېكىن قوبۇل قىلىنمىغان ۋەزىپىلەر ھوقۇق ئىگى ئېلېمېنت تۈگىتىلگەندە تىزىملىتىلىدۇ، ھەرىكلەتكۈچى كېيىنكى قەدەمدە ئۇچنى ئازاد قىلىدۇ.

`NetDriver` نىڭ ئۇسۇللىرى: `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` ۋە `sock_close`، ستاندارد كۇتۇپخانا سوكتىدىن ئالماشتۇرۇش ئۇسۇللىرى ھەر ئىككىسى `Unsupported` قايتۇرىدۇ.

`TcpDriver` تۆۋەندىكىلەرنى كۆپلىىدۇ: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` ۋە `tcp_shutdown`؛ `tcp_connect_with` ئالدى بىلەن ئۇلىنىدۇ ئاندىن بۇفر يوللايدۇ.

`UdpDriver` تۆۋەندىكىلەرنى كۆپلىىدۇ: `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch` ۋە `udp_send_gso`، شۇنداقلا توسالما يوق `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch` ۋە `try_send_gso`. ئۆتۈنچە پارتا يۈكى 1472 بېيت، سانلىق مەلۇمات پاتچىسى ئۈنۈم پورتى 50000 دىن باشلاپ تەقسىملىنىدۇ.

`UdsDriver` تۆۋەندىكىلەرنى كۆپلىىدۇ: `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` ۋە `uds_shutdown`؛ يول كۈزۈتمە تىزىملىكى ئوخشاش يول بىر قېتىملا باغلانالايدىغانلىقىنى كاپالەتلەندۈرىدۇ، يەرلىك ئادرېس بېكىتىلمىگەن ئادرېس بىلەن ئىپادىلىنىدۇ.

### كېڭەيتىلگەن ھاوسىپىل سىمۇلياتسىيە

- `ExtChaosCfg` ۋە `ExtChaosStat`: مۇنبىر كۆزىتىشى ئېشىپ چىقىش (`watch_overflow_pct`)، تەرتىپ بۇزۇلۇش (`watch_reorder_pct`)، بېيت قۇلۇپ زىددىيىتى (`lock_conflict_pct`)، UDS قولدەك چەكلىمە يوقۇمى (`handle_quota_cap`) ۋە كونترول خەت-خات بۇلغىمى (`cmsg_trunc_pct`) كىرگۈزۈلۈيدۇ.
- قاپلاش كېلىشىملىرى: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (inode، قاتتىق كۆزىلىش، يۇمشاق كۆزىلىش، دائىرە قۇلۇپى، ۋاقىت بەلگىسى ۋە ۋېكتور ئوقۇش-يېزىش)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` ۋە `TtyDriver`، ھەممىسى بىر يادرو سىستېما قارغۇسىز ھالەتتە بولۇپ Miri قاتتىق تەكشۈرۈشىگە ماسلاشتۇرۇلغان.
