[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ৰ deterministic chaos backend, যি single-core event loop লৈ reproducible fault injection, সম্পূৰ্ণ in-memory ফাইলচিস্টেম আৰু নেটৱৰ্ক, লগতে manually advance কৰা clock প্ৰদান কৰে। ই completion-type operation ৰ submit, complete, cancel আৰু reclaim একে test loop ত ৰাখে, যাতে zero-copy, buffer leasing আৰু page reclamation ৰ পথবোৰ real kernel নোহোৱাকৈ বাৰে বাৰে পৰীক্ষা কৰিব পাৰি।

## মূল বৈশিষ্ট্য

- Single-core fault injection: সকলো operation একে thread ৰ driver ত queue হয়, seed অনুসৰি out-of-order completion, short transfer, managed buffer exhaustion আৰু late completion inject কৰে।
- Paged slab table: `PagedSlab` এ 4KB page ত 64 টা in-flight slot ধৰে; সম্পূৰ্ণ খালী page exponential moving average watermark অনুসৰি periodic reclaim বা manual reclaim ত মুকলি কৰা হয়; reclaim এ `gen_floor` বঢ়ায়, late completion এ reused slot নাপায়।
- দুই-পৰ্যায়ৰ zero-copy: `tcp_send_zc` ত প্ৰথমে `MORE` থকা completion পোৱা যায়, buffer তেতিয়াও kernel ৰ অধীনত থাকে, তাৰ পিছত `NOTIF` এ task唤起 কৰি একে block ঘূৰাই দিয়ে; task drop হ'লে `ManuallyDrop` token এ ownership slot ত ৰখিয়ে দিয়ে, notification আহিলেহে মুকলি কৰে।
- Purely in-memory backend: `MockFs` এ directory tree আৰু file contents সংৰক্ষণ কৰে, `MockNet` এ byte ring ৰে stream endpoint সংযোগ কৰে, datagram এ batch send/recv, segmentation offload আৰু explicit congestion notification bit সমৰ্থন কৰে।
- মেম'ৰী-স্থিতিত সংকেত ইনজেচন: `SignalState`-ই স্ল'ট-ফ্ৰী-লিষ্টৰ জৰিয়তে `MockSignal` নিগজনাৰ সংৰক্ষণ কৰে, `inject_signal` আৰু `inject_signal_err`-ই সংকেত-বাইটম'পৰু অৱলম্বনকৰি ডেলিভাৰী আৰু ৰোগৰ সংকেত প্ৰদান কৰে, ক্ৰমিক `await`-ৰ মাজত কোনো ইভেন্ট নাগ'মে, কোনো চিষ্টেম-কল বা এটমিক ইনষ্টিউচনৰ প্ৰয়োজন নাই।
- Manual clock: `MockClock` এ OS time নপঢ়ে, test loop এ step অনুসৰি আগবঢ়ায়, driver প্ৰতি step ত fixed এ মিলিসেকেণ্ড আগবাঢ়ে।
- Seed reproducible: একে `ChaosCfg` seed এ একে fault sequence উৎপন্ন কৰে, counter আৰু slot/page পৰিৱৰ্তন step-by-step তুলনা কৰিব পাৰি।

## ফাইল লেআউট

| ফাইল                     | বিষয়বস্তু                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports, public interfaces বোৰ package root ৰ পৰা import কৰা হয়।                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` আৰু random stream।                         |
| `src/clock.rs`           | `MockClock` আৰু প্ৰতি মিলিসেকেণ্ডৰ nanosecond constant।                                              |
| `src/wake.rs`            | `MockWake`, thread-local wake registration আৰু driver id।                                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` আৰু সংকেত-স্ল'ট ফ্ৰী-লিষ্ট।                                |
| `src/topo.rs`            | `MockTopo` আৰু fixed 12-processor layout।                                                            |
| `src/fs.rs`              | `MockFs` purely in-memory directory tree আৰু `MockFile` handle।                                      |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` আৰু `MockUnboundSock`।                        |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operation queue আৰু বিভিন্ন async task।                                |
| `examples/mock_chaos.rs` | সম্পূৰ্ণ demo: topology, zero-copy, cancellation, files, leased buffers, page reclamation আৰু clock। |

## ব্যৱহাৰ আৰু interface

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

সম্পূৰ্ণ চলনযোগ্য demo [examples/mock_chaos.rs](../../examples/mock_chaos.rs) ত চাওক।

## Interface

### Driver আৰু Platform

`MockPlatform` এ `Platform` implement কৰে: `probe_topo` এ `MockTopo` ঘূৰাই দিয়ে, `new_driver` এ driver আৰু wake handle ঘূৰাই দিয়ে; associated type `Topo`, `Wake` আৰু `Driver` ক্ৰমে `MockTopo`, `MockWake` আৰু `MockDriver`।

`MockDriver` এ গোটেই test loop ৰ state ৰাখে, ইয়াক কেৱল সৃষ্টি কৰা thread ত ব্যৱহাৰ কৰিব পাৰি।

- `new` / `with_chaos`: `DriverCfg` অনুসৰি calm driver সৃষ্টি কৰে, বা explicit chaos config সহ; দুয়োটাে `Rc<Self>` আৰু `MockWake` ঘূৰাই দিয়ে।
- `tick`: staging queue ক in-flight list লৈ পঠিয়াই এটা step আগবঢ়ায়, এই step ত সম্পূৰ্ণ হোৱা operation ৰ সংখ্যা ঘূৰাই দিয়ে।
- `advance_clock` / `now_ns`: manually আগবঢ়ায় বা simulated time পঢ়ে।
- `chaos_stat`: counter ৰ snapshot লয়।
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slot সংখ্যা, 4KB page সংখ্যা, generation floor আৰু cumulative reclaimed page সংখ্যা।
- `tcp_pair` / `uds_pair`: সংযুক্ত stream endpoint ৰ এযোৰ সৃষ্টি কৰে।
- `set_direct_supported`: unbuffered open গ্ৰহণ কৰিব নে নাই বাছনি কৰে।
- `take_wake_cnt` / `take_wake_record`: local wake record পঢ়ি zero কৰে; দ্বিতীয়টোে owner thread ত `wake_from_core` ৰ জৰিয়তে registration হোৱা latest source core ঘূৰাই দিয়ে।
- `Clock` implement কৰে: `now_ns` simulated clock লৈ forward কৰে।
- `IoDriver` implement কৰে: `flush_submit` এ staging queue স্থানান্তৰ কৰে, `submit_wait` এ এটা step আগবঢ়ায়, `reclaim_idle` এ তৎক্ষণাত idle page reclaim কৰে, `local_wake` এ এই loop লৈ pointer থকা wake handle ঘূৰাই দিয়ে।
- একেই সময়ে `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` আৰু `FsDriver` implement কৰে, file আৰু socket request বোৰ একে in-flight list ত ৰাখে।

### Chaos configuration আৰু counters

`ChaosCfg` এ fault rate বৰ্ণনা কৰে, percentage field বোৰ `with_*` method ৰে set কৰোঁতে 100 লৈ clamp কৰা হয়।

- `seed`: reproducible random stream ৰ seed।
- `reorder_pct`: completion out-of-order ৰ percentage।
- `short_io_pct`: transfer short হোৱাৰ percentage।
- `short_max_len`: short transfer ৰ maximum byte সংখ্যা।
- `enobufs_pct`: managed buffer allocation fail ৰ percentage।
- `zc_notif_delay_max`: zero-copy notification ৰ আগত maximum delay tick সংখ্যা।
- `stale_cqe_pct`: late completion ৰাখি থোৱাৰ percentage।
- `reclaim_every_tick`: কিমান tick ৰ মূৰে মূৰে idle page reclaim কৰে, zero মানে বন্ধ।
- `new`: calm configuration, কোনো fault inject নকৰে; `Default` মানে `new(0)` ৰ সমতুল্য।
- `stress`: high-intensity configuration, reorder 40%, short transfer 35%, short transfer max 64 byte, exhaustion 15%, notification delay 3 tick, late 30%, প্ৰতি 16 tick ত reclaim।
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: সংশ্লিষ্ট field বোৰ এটাৰ পিছত এটা override কৰে।

`ChaosStat` এ counters সংৰক্ষণ কৰে: `submit_cnt` submit সংখ্যা, `complete_cnt` complete সংখ্যা, `reorder_cnt` reorder সংখ্যা, `short_io_cnt` short transfer সংখ্যা, `enobufs_cnt` exhaustion সংখ্যা (pool exhaustion আৰু injected exhaustion দুয়োটা ধৰা হয়), `zc_more_cnt` `MORE` থকা first completion সংখ্যা, `zc_notif_cnt` notification completion সংখ্যা, `cancel_cnt` in-flight task drop সংখ্যা, `orphan_drop_cnt` মুকলি কৰা orphan slot সংখ্যা (completion ত মুকলি কৰা orphan slot আৰু destructor ত মুকলি কৰা unadopted endpoint দুয়োটা ধৰা হয়), `stale_cqe_injected_cnt` inject কৰা late completion সংখ্যা, `stale_cqe_ignored_cnt` drop কৰা late completion সংখ্যা, `reclaim_page_cnt` reclaimed page সংখ্যা।

`MOCK_ENOBUFS_MSG` হ'ল injected exhaustion ৰ সময়ত লৈ অনা error message; `is_enobufs` এ error টো সেই injection হয় নে নাই নিৰ্ণয় কৰে, চৰ্ত হ'ল `OutOfMemory` আৰু message ত `ENOBUFS` থাকিব লাগে।

### Topology

`MockTopo` এ 2 টা non-uniform memory access node simulate কৰে, প্ৰতিটো node ত 2 টা performance core আৰু 2 টা efficiency core থাকে, প্ৰতিটো performance core ত 2 টা hyperthread sibling থাকে, মুঠ 12 টা logical processor।

- `new` / `with_cpu_li` / `Default`: default layout construct কৰে, বা caller এ দিয়া processor list অনুসৰি construct কৰে।
- `reset_pin`: current thread ৰ CPU pinning record পৰিষ্কাৰ কৰে।
- `Topology`: `probe` এ fixed layout ঘূৰাই দিয়ে, `allowed_cpu_li` এ processor list দিয়ে, `pin_current` এ current processor record কৰে, `pin_verify` এ record পৰীক্ষা কৰে।

### Wake

`MockWake` হ'ল cross-thread wake handle, যি `RemoteWake` implement কৰে।

- `wake` / `wake_from_core`: owner thread ত count বঢ়ায়, `wake_from_core` এ source coreও record কৰে; অন্য thread ত দুয়োটাে কেৱল `Thread::unpark` call কৰে, registration table নসলে।
- Driver destroy হোৱাৰ পিছত অহা wake এ registration item পুনৰ নিৰ্মাণ নকৰে, thread-local registration table ত অৱশিষ্ট নাথাকে।
- `MockDriver::take_wake_record` এ count আৰু latest source core পঢ়ি zero কৰে; `take_wake_cnt` এ কেৱল count ঘূৰাই দিয়ে, সেই record টোও zero কৰে।

### Clock

`MockClock` হ'ল OS time নপঢ়া monotonic clock।

- `new`: zero time ত ৰয়।
- `now_ns` / `tick_cnt`: current nanosecond সংখ্যা আৰু executed step সংখ্যা।
- `advance` / `advance_ns`: time interval বা nanosecond সংখ্যা অনুসৰি আগবঢ়ায়, saturating addition কৰে।
- `step_tick`: দিয়া nanosecond সংখ্যা আগবঢ়ায় আৰু step count এ এক বঢ়ায়।
- `Clock::now_ns`: inherent method ৰ সৈতে একে নাম, একে reading লৈ forward কৰে।

### ফাইলচিস্টেম

`MockFs` হ'ল `FsDriver` ৰ পিছৰ purely in-memory implementation: root directory `/`, path বোৰ `/` আৰু `\` অনুসৰি split কৰি `.` আৰু `..` resolve কৰে, প্ৰতিটো open file ৰ বাবে এটা handle থাকে, directory list নাম অনুসৰি sorted। `MockFile` হ'ল number থকা handle, যি `Debug` implement কৰে।

- Open কৰোঁতে `direct`, `create`, `create_new` আৰু `truncate` পৰীক্ষা কৰে; parent path directory হ'ব লাগে, পুনৰ create কৰিলে `AlreadyExists` ঘূৰাই দিয়ে।
- Read/write এ open mode অনুসৰি permission পৰীক্ষা কৰে; append write ফাইলৰ শেষত হয়; write এ file zero-extend কৰে; `file_alloc` এ কেৱল capacity reserve কৰে; `file_set_len` এ length adjust কৰে।
- Directory operation বোৰে create, recursive create, file delete, empty directory delete, rename, directory sync আৰু list cover কৰে; root directory delete বা rename কৰিব নোৱাৰি, rename এ directory নিজৰ subtree লৈ স্থানান্তৰ কৰিব নোৱাৰি।
- Path valid UTF-8 নোহোৱা, range এ address space overflow কৰা, directory non-empty আদি অৱস্থা সংশ্লিষ্ট `io::ErrorKind` লৈ map কৰা হয়।

`FsDriver` ৰ associated type `File` হ'ল `MockFile`, method বোৰৰ ভিতৰত `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, লগতে `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` আছে।

`SendFileDriver` ৰ `send_file_raw` এ simulated file ৰ পৰা নিৰ্দিষ্ট range পঢ়ি stream endpoint লৈ লিখে, actual byte সংখ্যা ঘূৰাই দিয়ে।

### Buffer pool আৰু sockets

`MockBufPool` `NetDriver::buf_pool_new` ৰে সৃষ্টি কৰা হয়, ই fixed সংখ্যাৰ zero-initialized block সংৰক্ষণ কৰে।

- `total_cap` / `buf_len` / `free_cnt`: total block সংখ্যা, প্ৰতি block ৰ byte সংখ্যা আৰু current free সংখ্যা।
- Block লোৱাত ব্যৰ্থ হ'লে `ENOBUFS` দিয়ে, injected exhaustionও একে error লৈ যায়।
- `MockManagedBuf` হ'ল leased block: `as_slice` এ initialized prefix দিয়ে, `cap` এ গোটেই block ৰ capacity দিয়ে, ই `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` আৰু `SetLen` implement কৰে; destructor ত block টো pool লৈ ঘূৰাই দিয়ে।

`MockSock` হ'ল driver ত registered socket handle। `MockUnboundSock` হ'ল driver এ open কৰা কিন্তু event loop লৈ এতিয়াও নিদিয়া handle; `sock_adopt` এ driver আৰু owner thread পৰীক্ষা কৰে, foreign handle হ'লে `Unsupported` দিয়ে; accept কৰা কিন্তু adopt নকৰা handle owner thread ত destructor হ'লে register হয়, driver এ পিছৰ step ত endpoint মুকলি কৰে।

`NetDriver` ৰ method বোৰৰ ভিতৰত `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` আৰু `sock_close` আছে, standard library socket ৰ পৰা takeover কৰা দুটা method এ `Unsupported` ঘূৰাই দিয়ে।

`TcpDriver` এ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown` cover কৰে; `tcp_connect_with` এ প্ৰথমে connect কৰি তাৰ পিছত buffer send কৰে।

`UdpDriver` এ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` আৰু `udp_send_gso` cover কৰে, ইয়াৰ উপৰিও non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` আৰু `try_send_gso` আছে। Default segmentation payload 1472 byte, datagram ephemeral port 50000 ৰ পৰা allocate কৰা হয়।

`UdsDriver` এ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` cover কৰে; path listen table এ নিশ্চিত কৰে যে একে path এ কেৱল এবাৰ bind কৰিব পাৰি, local address unspecified address ৰে বুজোৱা হয়।

### ছ'ছ সিমুলেশ্যন সম্প্ৰসাৱন

- `ExtChaosCfg` আৰু `ExtChaosStat`: প্ৰতিটোৱেই পৃথকভাৱে ডিৰেক্টৰী নিগজনাৰ'ৰ ওভাৰফ্ল' (`watch_overflow_pct`), বিৰোধাভাৱ (`watch_reorder_pct`), বাইট-ল'ক সংঘাত (`lock_conflict_pct`), UDS হেণ্ডল-কোটাত সীমা (`handle_quota_cap`) আৰু নিয়ন্ত্ৰণ-বাৰ্তা ত্ৰুটন (`cmsg_trunc_pct`) ইনজেচন কৰে।
- কনট্ৰেক্ট কভাৰেজ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, হাৰ্ড-লিঙ্ক, ছফ্ট-লিঙ্ক, ৰেঞ্জ-ল'ক, টাইমষ্টেম্প আৰু ভেক্টৰ লিখ-পঢ়া), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` আৰু `TtyDriver`, সকলোবোৰে এক-কোৰ, চিষ্টেম-কলহীন অৱস্থাত ৰাখি Miri কঠোৰ পৰীক্ষাৰ সৈতে মানি লৈছে।
