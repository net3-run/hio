[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

باکئەندی کایۆسی دیاریکراوی hio، بۆ خولگەی ڕووداوی یەکناوک تێخستنی هەڵەی دووبارە بەرهەمهێنراو، سیستەمی فایل و تۆڕی تەواو لە بیرگە، و کاتژمێرێکی بە دەستی پێشکەوتوو دابین دەکات. ئەو پێشکەشکردن، تەواوبوون، هەڵوەشاندنەوە و کۆکردنەوەی کردارە تەواوبووەکان لە هەمان خولی تاقیکردنەوەدا دادەنێت، بۆ ئەوەی ڕێگاکانی کۆپی سفر، بەکرێدانی بەفەر و کۆکردنەوەی لاپەڕە بەبێ ناوکێکی ڕاستەقینە چەندین جار بپشکنرێن.

## تایبەتمەندییە سەرەکییەکان

- تێخستنی هەڵە بۆ یەک ناوک: هەموو کردارەکان لەسەر شۆفێری هەمان تێم ڕیز دەکرێن، بەپێی تۆو تێخستنی تەواوبوونی ناڕێز، گواستنەوەی کورت، پڕبوونەوەی بەفەری بەڕێوەبردراو و تەواوبوونی درەنگ دەکات.
- خشتەی سلۆتی لاپەڕەدار: `PagedSlab` بە لاپەڕەی 4KB 64 سلۆتی لەکاردا دەگرێت؛ لاپەڕە تەواو بەتاڵەکان بەپێی ئاستی ئاوڕێژی جووڵەی نموودەری خشتەکە لە کۆکردنەوەی خولی یان کۆکردنەوەی بە دەستدا ئازاد دەکرێن؛ کۆکردنەوە `gen_floor` بەرز دەکاتەوە، تەواوبوونی درەنگ بە سلۆتی دووبارە بەکارهاتوو ناگات.
- کۆپی سفری دووقۆناغی: `tcp_send_zc` سەرەتا تەواوبوونێک بە `MORE` وەردەگرێت، بەفەرەکە هێشتا لەلای ناوکەوە دەگیرێت، پاشان `NOTIF` تەنها ئەرکەکە لە خەو هەڵدەدەسێنێت و هەمان پارچە دەگەڕێنێتەوە؛ کاتێک ئەرکەکە فڕێ دەدرێت، تۆکنی `ManuallyDrop` خاوەندارێتی لە سلۆتەکەدا جێدەهێڵێت و تەنها کاتێک ئاگادارکردنەوە دەگات ئازاد دەکرێت.
- باکئەندی تەواو لە بیرگە: `MockFs` درەختەڕێ و ناوەڕۆکی فایلەکان هەڵدەگرێت، `MockNet` بە ئەڵقەی بایت خاڵەکانی کۆتایی ستریم بەیەک دەبەستێتەوە؛ داتاگرامەکان پشتیگیری ناردن/وەرگرتنی کۆمەڵە، ئۆفلۆدکردنی بەشەکان و بیتی ئاگادارکردنەوەی ڕوونی خرتەبوون دەکەن.
- ئینجیکشنی سیگناڵی دۆخی تێکیاری: `SignalState` بە لیستی ئازادی سلاتەکان گەڕانی `MockSignal` بەڕێوەدەبات، `inject_signal` و `inject_signal_err` بەپێی بەیت مەیپی سیگناڵ گەیاندن و هەڵەکان لۆکە دەکەن، لە نێو `await` ی پێشکەوتوودا هیچ ڕووداوەک لەدەست ناچێت، بەبێ پێویستی بە هەڵوێستی سیستەم و ڕێنووسە ڕەسەنەکان.
- کاتژمێری بە دەست: `MockClock` کاتی سیستەمی کارپێکەر ناخوێنێتەوە، لە لایەن خولی تاقیکردنەوە بە هەنگاوەوە پێش دەخرێت، و شۆفێرەکە هەر هەنگاوێک بە جێگیری یەک میلیچرکە پێش دەچێت.
- تۆوی دووبارە بەرهەمهێنراو: هەمان تۆوی `ChaosCfg` هەمان زنجیرەی هەڵە بەرهەم دەهێنێت؛ گۆڕانکارییەکانی ژمێرەر و لاپەڕەکانی سلۆت دەتوانرێن هەنگاو بە هەنگاو بەراورد بکرێن.

## ڕێکخستنی فایل

| فایل                     | ناوەڕۆک                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | هەناردەی مۆدیولەکان؛ هەموو ڕووکارە گشتییەکان لە ڕەگی پاکێجەوە هاوردە دەکرێن.                            |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `MOCK_ENOBUFS_MSG`، `is_enobufs` و ستریمی هەڕەمەکی.                            |
| `src/clock.rs`           | `MockClock` و ژمارەی جێگیری نانۆچرکە بۆ هەر میلیچرکەیەک.                                                |
| `src/wake.rs`            | `MockWake`، تۆمارکردنی هەڵبەزاندنی ناوخۆیی تێم و ژمارەی شۆفێر.                                          |
| `src/signal.rs`          | `SignalState`، `MockSignal` و لیستی ئازادی سلاتی سیگناڵ.                                |
| `src/topo.rs`            | `MockTopo` و ڕێکخستنی جێگیری 12 پرۆسێسەر.                                                               |
| `src/fs.rs`              | `MockFs` درەختەڕێی تەواو لە بیرگە و دەسکێشی `MockFile`.                                                 |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` و `MockUnboundSock`.                             |
| `src/driver.rs`          | `MockDriver`، `MockPlatform`، ڕیزەکەی کردارەکان و ئەرکە ئاسینکرۆنییە جیاوازەکان.                        |
| `examples/mock_chaos.rs` | نمایشێکی تەواو: تۆپۆلۆژی، کۆپی سفر، هەڵوەشاندنەوە، فایل، بەفەری بەکرێدراو، کۆکردنەوەی لاپەڕە و کاتژمێر. |

## بەکارهێنان و ڕووکار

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

بروانەمەی تەواوی بەکارهێنراو لە [examples/mock_chaos.rs](../../examples/mock_chaos.rs) ببینە.

## ڕووکار

### شۆفێر و پلاتفۆرم

`MockPlatform` `Platform` جێبەجێ دەکات: `probe_topo` گەڕانەوەی `MockTopo` دەکات، `new_driver` شۆفێر و دەسکێشی هەڵبەزاندن دەگەڕێنێتەوە؛ جۆرە پەیوەندیدارەکانی `Topo`، `Wake` و `Driver` بە ڕیزبەندی `MockTopo`، `MockWake` و `MockDriver`ن.

`MockDriver` دۆخی هەموو خولی تاقیکردنەوەکە هەڵدەگرێت و تەنها لەسەر ئەو تێمەدا بەکار دەهێنرێت کە ئەوی تێدا دروست کردووە.

- `new` / `with_chaos`: بەپێی `DriverCfg` شۆفێرێکی ئارام دروست دەکات، یان ڕێکخستنی کایۆسی ئاشکرا لەگەڵدا دەبەستێت؛ هەردووکیان `Rc<Self>` و `MockWake` دەگەڕێننەوە.
- `tick`: ڕیزەکی کۆگاکرا دەخاتە لیستی لەکاردا و هەنگاوێک پێش دەخات؛ ژمارەی کردارەکانی تەواوبوو لەم هەنگاوەدا دەگەڕێنێتەوە.
- `advance_clock` / `now_ns`: بە دەست کاتی پێش دەخات یان کاتی هاوشێوەکراو دەخوێنێتەوە.
- `chaos_stat`: سنەپشۆتی ژمێرەرەکان دەگەڕێنێتەوە.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ژمارەی سلۆتەکانی لەکاردا، ژمارەی لاپەڕەکانی 4KB، خاڵی دەستپێکی نەوە و ژمارەی کۆی لاپەڕە کۆکراوەکان.
- `tcp_pair` / `uds_pair`: جووتێک خاڵی کۆتایی ستریمی پەیوەندیکراویان دروست دەکات.
- `set_direct_supported`: هەڵدەبژێرێت کە ئایا کردنەوەی بێ بەفەر پەسەند بکات.
- `take_wake_cnt` / `take_wake_record`: تۆمارەکانی هەڵبەزاندنی ناوخۆیی دەخوێننەوە و سفر دەکەنەوە؛ دووەمیان هەروەها ئەو ناوکە سەرچاوەیە دەگەڕێنێتەوە کە دوایین جار لەسەر تێمی خاوەن لە ڕێگەی `wake_from_core` تۆمار کراوە.
- `Clock` جێبەجێ دەکات: `now_ns` بۆ کاتژمێری هاوشێوەکراو دەگوازرێتەوە.
- `IoDriver` جێبەجێ دەکات: `flush_submit` ڕیزەکی کۆگاکرا دەگوازێتەوە، `submit_wait` هەنگاوێک پێش دەخات، `reclaim_idle` دەستبەجێ لاپەڕە ئیجلەکان کۆدەکاتەوە، `local_wake` دەسکێشی هەڵبەزاندنێک دەگەڕێنێتەوە کە ئاماژە بۆ ئەم خولەیە دەکات.
- هەروەها `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` و `FsDriver` جێبەجێ دەکات، و داواکارییەکانی فایل و سۆکێت لە هەمان لیستی لەکاردا ڕیز دەکات.

### ڕێکخستنی کایۆس و ژمارتن

`ChaosCfg` ڕێژەی هەڵەکان دەسەلمێنێت؛ ئەگەر خانەکانی ڕێژەی سەدایی لە ڕێگەی میتۆدەکانی `with_*` ڕێکبخرێن، بۆ 100 سنووردەکرێن.

- `seed`: تۆوی ستریمێکی هەڕەمەکی دووبارە بەرهەمهێنراو.
- `reorder_pct`: ڕێژەی سەدایی تەواوبوونی ناڕێز.
- `short_io_pct`: ڕێژەی سەدایی گواستنەوە کورتکراوەکان.
- `short_max_len`: زۆرترین ژمارەی بایت بۆ گواستنەوەی کورت.
- `enobufs_pct`: ڕێژەی سەدایی شکستهێنانی تەرخانکردنی بەفەری بەڕێوەبردراو.
- `zc_notif_delay_max`: زۆرترین ژمارەی تاکی دواکەوتن پێش ئاگادارکردنەوەی کۆپی سفر.
- `stale_cqe_pct`: ڕێژەی سەدایی بەجێهێشتنی تەواوبوونی درەنگ.
- `reclaim_every_tick`: هەر چەند تاکێک جارێک لاپەڕە ئیجلەکان کۆدەکاتەوە؛ سفر واتە ئەمە کارا نییە.
- `new`: ڕێکخستنی ئارام، هەڵە تێناخرێت؛ `Default` وەک `new(0)` وایە.
- `stress`: ڕێکخستنی زۆر بەهێز، ناڕێزی 40%، گواستنەوەی کورت 35%، سنووری گواستنەوەی کورت 64 بایت، پڕبوونەوە 15%، دواکەوتنی ئاگادارکردنەوە 3 تاک، درەنگ 30%، کۆکردنەوە هەر 16 تاکێک.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: هەر یەکێک بە یەکەوە خانەی هاوتای خۆی دەگۆڕێت.

`ChaosStat` ژمێرەرەکان هەڵدەگرێت: `submit_cnt` ژمارەی پێشکەشکردن، `complete_cnt` ژمارەی تەواوبوون، `reorder_cnt` ژمارەی ناڕێزی، `short_io_cnt` ژمارەی گواستنەوەی کورت، `enobufs_cnt` ژمارەی پڕبوونەوە (پڕبوونەوەی کۆگە و پڕبوونەوەی تێخستە هەردووکیان دەگرێتەوە)، `zc_more_cnt` ژمارەی یەکەم تەواوبوونەکان کە `MORE` لەگەڵە، `zc_notif_cnt` ژمارەی تەواوبوونی ئاگادارکردنەوە، `cancel_cnt` ژمارەی ئەرکە لەکارەکانی فڕێدراو، `orphan_drop_cnt` ژمارەی سلۆتە هەتیوەکانی ئازادکراو (سلۆتە هەتیوەکانی ئازادکراو لە کاتی تەواوبوون و خاڵە کۆتاییە نەگیراوەکانی ئازادکراو لە کاتی لەناوچوون هەردووکیان دەگرێتەوە)، `stale_cqe_injected_cnt` ژمارەی تەواوبوونی درەنگی تێخراو، `stale_cqe_ignored_cnt` ژمارەی تەواوبوونی درەنگی فڕێدراو، `reclaim_page_cnt` ژمارەی لاپەڕە کۆکراوەکان.

`MOCK_ENOBUFS_MSG` ئەو نامەی هەڵەیە کە لە کاتی تێخستنی پڕبوونەوە هەڵدەگیرێت؛ `is_enobufs` بڕیار دەدات کە ئایا هەڵەکە ئەو تێخستەیە، مەرجەکە `OutOfMemory`ە و نامەکە `ENOBUFS` لەخۆدەگرێت.

### تۆپۆلۆژی

`MockTopo` 2 گەڕەکی دەستگەیشتنی ناهاوتای بیرگە هاوشێوە دەکات، هەر گەڕەکێک 2 ناوکی ئەدای و 2 ناوکی وزەیی هەیە، هەر ناوکێکی ئەدای 2 برا هایپەرتێمەی هەیە، کۆی 12 پرۆسێسەری لۆژیکی.

- `new` / `with_cpu_li` / `Default`: ڕێکخستنی بنەڕەتی دروست دەکات، یان بەپێی لیستی پرۆسێسەرەکانی دراوە لەلایەن بانگهێشتکارەوە دروست دەکات.
- `reset_pin`: تۆمارەکانی بەستنەوەی ناوک بۆ تێمی ئێستا پاک دەکاتەوە.
- `Topology`: `probe` ڕێکخستنی جێگیر دەگەڕێنێتەوە، `allowed_cpu_li` لیستی پرۆسێسەرەکان دەدات، `pin_current` پرۆسێسەری ئێستا تۆمار دەکات، `pin_verify` تۆمارەکە پشکنین دەکات.

### هەڵبەزاندن

`MockWake` دەسکێشی هەڵبەزاندنی نێوانتێمانەیە و `RemoteWake` جێبەجێ دەکات.

- `wake` / `wake_from_core`: لەسەر تێمی خاوەن ژمێرەر کۆدەکەنەوە، `wake_from_core` هەروەها ناوکی سەرچاوە تۆمار دەکات؛ لەسەر تێمێکی تر هەردووکیان تەنها `Thread::unpark` بانگ دەکەن و خشتەی تۆمارکردن ناگۆڕن.
- هەڵبەزاندنانەی دوای لەناوچوونی شۆفێر دەگەن، تۆمارەکان دروست ناکەنەوە؛ خشتەی تۆمارکردنی ناوخۆیی تێمیش ماوە ناکات.
- `MockDriver::take_wake_record` ژمێرەر و ناوکی سەرچاوەی دوایین دەخوێنێتەوە و سفر دەکاتەوە؛ `take_wake_cnt` تەنها ژمێرەرەکە دەگەڕێنێتەوە و هەمان تۆماریش سفر دەکاتەوە.

### کاتژمێر

`MockClock` کاتژمێرێکی مۆنۆتۆنە کە کاتی سیستەمی کارپێکەر ناخوێنێتەوە.

- `new`: لە کاتی سفر دەوەستێت.
- `now_ns` / `tick_cnt`: ژمارەی نانۆچرکەی ئێستا و ژمارەی هەنگاوە جێبەجێکراوەکان.
- `advance` / `advance_ns`: بەپێی ماوەی کات یان ژمارەی نانۆچرکە پێش دەخات، کۆکردنەوەی ساتورەیت.
- `step_tick`: ژمارەی نانۆچرکەی دراو پێش دەخات و هەنگاوەکە بە یەک زیاد دەکات.
- `Clock::now_ns`: هەمان ناوە لەگەڵ میتۆدی ناوخۆیی، بۆ هەمان خواندنەوە دەگوازرێتەوە.

### سیستەمی فایل

`MockFs` لە پشتی `FsDriver`ەوە جێبەجێکردنێکی تەواو لە بیرگەیە: ڕەگی `/`ە، ڕێچکەکان بە `/` و `\` دابەش دەکرێن و `.` و `..` دەسڕێنەوە، هەر فایلێکی کراوە بە یەک دەسکێش بەستنەوەی هەیە، لیستی پەرگەکان بەپێی ناو ڕیز دەکرێن. `MockFile` دەسکێشێکی ژمارەدارە و `Debug` جێبەجێ دەکات.

- لە کاتی کردنەوە `direct`، `create`، `create_new` و `truncate` پشکنین دەکرێن؛ ڕێچکەی باوان دەبێت پەرگە بێت؛ دروستکردنی دووبارە `AlreadyExists` دەگەڕێنێتەوە.
- خوێندنەوە و نووسین بەپێی شێوازی کاتی کردنەوە دەسەڵاتەکان پشکنین دەکەن؛ نووسینی زیادەکراو لە کۆتایی فایلەکە دەکەوێت؛ نووسین بە سفر فایلەکە درێژ دەکاتەوە؛ `file_alloc` تەنها توانا پارێزگاری دەکات؛ `file_set_len` درێژییەکە ڕێکدەخات.
- کارەکانی پەرگە دروستکردن، دروستکردنی دووبارە، سڕینەوەی فایل، سڕینەوەی پەرگەی بەتاڵ، ناوگۆڕین، هاوکاتکردنی پەرگە و لیستکردن دەگرێتەوە؛ پەرگەی ڕەگ ناتوانرێت بسڕدرێتەوە یان ناوەکەی بگۆڕدرێت، ناوگۆڕین ناتوانێت پەرگەیەک بخاتە ناو ژێرپەرگەی خۆیەوە.
- حاڵەتەکانی وەک ڕێچکە نەبێت UTF-8ی دروست، مەودایەک بەستەری ناونیشان تێپەڕ بکات، پەرگە بەتاڵ نەبێت و هتد، بۆ `io::ErrorKind`ی هاوتای خۆی کێشرێنرێت.

جۆری پەیوەندیداری `File`ی `FsDriver` بریتییە لە `MockFile`؛ میتۆدەکان بریتین لە `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، و هەروەها `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.

`send_file_raw`ی `SendFileDriver` ناوچەی دیاریکراو لە فایلێکی هاوشێوەکراو دەخوێنێتەوە و دەینووسێتە خاڵی کۆتایی ستریم، ژمارەی بایتی ڕاستەقینە دەگەڕێنێتەوە.

### کۆگەی بەفەر و سۆکێت

`MockBufPool` لە لایەن `NetDriver::buf_pool_new` دروست دەکرێت و ژمارەیەکی جێگیری پارچەی سفر-ئەزاکردوو هەڵدەگرێت.

- `total_cap` / `buf_len` / `free_cnt`: کۆی پارچەکان، ژمارەی بایت بۆ هەر پارچەیەک و ژمارەی ئێستای پارچە ئازادەکان.
- وەرگرتنی پارچە شکست دەهێنێت `ENOBUFS` ڕادەگەیەنێت؛ تێخستنی پڕبوونەوەیش بۆ هەمان هەڵە دەڕوات.
- `MockManagedBuf` پارچەیەکی بەکرێدراوە: `as_slice` پێشگری ئەزاکراو دەدات، `cap` توانای هەموو پارچەکە دەدات؛ `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` و `SetLen` جێبەجێ دەکات؛ لە کاتی لەناوچوون پارچەەکە دەگەڕێنێتەوە بۆ کۆگە.

`MockSock` دەسکێشی سۆکێتێکە کە لەسەر شۆفێر تۆمار کراوە. `MockUnboundSock` دەسکێشی سۆکێتێکە کە شۆفێر کردوویەتیەوە بەڵام هێشتا بە خولی ڕووداوەکان نەدراوە؛ `sock_adopt` شۆفێر و تێمی خاوەن پشکنین دەکات، دەسکێشی نامۆ `Unsupported` ڕادەگەیەنێت؛ دەسکێشە پەسەندکراوە بەڵام نەگیراوەکان لە کاتی لەناوچوون لەسەر تێمی خاوەن تۆمار دەکرێن و شۆفێر لە هەنگاوی داهاتوودا خاڵی کۆتایی ئازاد دەکات.

`NetDriver` میتۆدەکانی `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و `sock_close`ی هەیە؛ دوو میتۆدی وەرگرتنی سۆکێت لە کتێبخانەی ستاندارد `Unsupported` دەگەڕێننەوە.

`TcpDriver` ڕووپۆشی `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown` دەکات؛ `tcp_connect_with` سەرەتا پەیوەندی دەکات و پاشان بەفەرەکە دەنێرێت.

`UdpDriver` ڕووپۆشی `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch` و `udp_send_gso` دەکات، هەروەها `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch` و `try_send_gso`ی نا-بلۆککەر هەیە. بارێکی بەشی بنەڕەتی 1472 بایتە؛ پۆرتە کاتییەکانی داتاگرام لە 50000ەوە دابەش دەکرێن.

`UdsDriver` ڕووپۆشی `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` دەکات؛ خشتەی گوێگرتنی ڕێچکە دڵنیای دەداتەوە کە هەمان ڕێچکە تەنها جارێک بەستراوە؛ ناونیشانی خۆجێی بە ناونیشانی دیاری نەکراو نیشان دەدرێت.

### سیموڵاسیۆنی شێرەی گەشەپێدراو

- `ExtChaosCfg` و `ExtChaosStat`: بە جیا جیا ئینجیکشنی تێپەرینی گەڕانی دەرە (`watch_overflow_pct`)، شێری (`watch_reorder_pct`)، تێکەڵاوی قۆناغی بەیت (`lock_conflict_pct`)، سەماوی قەبارەی هاندڵی UDS (`handle_quota_cap`) و قوتی کردن لەسەر پەیامی کۆنترۆڵ (`cmsg_trunc_pct`).
- پەیوەندی ڕووماوە: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (inode، هێرلینک، سۆفتلینک، قۆناغی مەودا، پەڕەکات و خوێندنەوە/نووسینی ڤێکتۆر)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` و `TtyDriver`، هەموو بە یەک کۆر بەبێ هەڵوێستی سیستەم بەڕێوەدەن و لەگەڵ پشکنینی هەڵبژاردەی Miri ڕێکەوتن.
