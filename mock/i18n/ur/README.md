[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio کا حتمیاتی کوس بیک اینڈ، جو سنگل کوئر ایونٹ لوپ کے قابلِِ

## بنیادی خصوصیات

- سنگل کوئر فیلز انجیکشن: تمام آپریٹیشنز ایک ہی تھریڈ کے ڈرائیو پر قطار میں لگتی ہیں، بیج کے ذریعے آؤٹ آف آرڈر کمپلیشنز، شارٹ ٹرانسفرز، منیجڈ بفر ایکسوزیشن اور تاخیری کمپلیشنز انجیکٹ کی جاتی ہیں۔
- پیجزڈ سلاٹ ٹیبل: `PagedSlab` 4KB پیج میں 64 ان-فلائٹ سلاٹ رکھتا ہے، مکمل خالی پیجز ایکسپوننشل مومنگ اویرج واٹر لیول کے مطابق پیریڈک یا مانیوئل ریکلیم پر خارج ہو جاتے ہیں؛ ریکلیم `gen_floor` کو اوپر لے جاتا ہے، تاخیری کمپلیشنز ری یوزڈ سلاٹس پر نہیں لگیں گی۔
- دو مرحلے زیرو کاپی: `tcp_send_zc` پہلے `MORE` والی کمپلیشن موصول کرتا ہے، بفر ابھی کینل کے پاس ہے، پھر `NOTIF` ٹاسک کو جگاتا ہے اور وہی بفر واپس دیتا ہے؛ جب ٹاسک ٹھوکر دیا جائے، `ManuallyDrop` ٹوکن ملکیت کو سلاٹ میں چھوڑ دیتا ہے، نوٹیفیکیشن آنے پر آزاد کیا جاتا ہے۔
- خالص میموری بیک اینڈ: `MockFs` ڈائری ٹری اور فائل کا مواد محفوظ رکھتا ہے، `MockNet` بائٹ رِنگز کے ذریعے سٹریم اینڈپوائنٹس کو جوڑتا ہے، ڈیٹاگرام بیچ بھیجنے/پڑھنے، سیگمنٹ آف لوڈ اور ایکسپلٹسٹ کونسٹیشن نوٹیفیکیشن بٹس سپورٹ کرتے ہیں۔
- درامیاتی سگنل انجیکشن: `SignalState` اسلاٹ فری لِسٹ کے ذریعے `MockSignal` کی مانیٹرنگ برقرار رکھتا ہے، `inject_signal` اور `inject_signal_err` سگنل بیٹ مَپ کے مطابق لچنگ ڈیلیوری اور فریجز انجام دیتے ہیں، مسلسل `await` کے درمیان کوئی ایونٹ ضائع نہیں ہوتا، اور کوئی سسٹم کال یا ایٹومک ہدایت درکار نہیں۔
- مانیوئل کلاک: `MockClock` آس اے ٹائیم نہیں پڑھتا، ٹیسٹ لوپ اسے اسٹیپس میں آگے بڑھاتا ہے، ڈرائیو ہر اسٹیپ میں مقررہ ایک ملی سیکنڈ آگے جاتا ہے۔
- بیج قابلِِِ: اسی `ChaosCfg` بیج ایک ہی فیلز سیکوئنس پیدا کرتا ہے، کائونٹرز اور سلاٹ پیج تبدیلیاں قدم بہ قدم موازنہ کی جا سکتی ہیں۔

## فائل لی آؤٹ

| فائل                     | مواد                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ماڈول ایکسپورٹس، سارے عوامی انٹرفیسز پیکنگ روٹ سے اِمبرٹڈ ہیں۔                |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `MOCK_ENOBUFS_MSG`، `is_enobufs` اور رینڈم اسٹریم۔   |
| `src/clock.rs`           | `MockClock` اور فی ملی سیکنڈ کا نینو سیکنڈ کانسٹنٹ۔                           |
| `src/wake.rs`            | `MockWake`، تھریڈ لوکل ویک رجسٹریشن اور ڈرائیو نمبر۔                          |
| `src/signal.rs`          | `SignalState`، `MockSignal` اور سگنل اسلاٹ فری لِسٹ۔                                |
| `src/topo.rs`            | `MockTopo` اور فکسڈ 12 پروسیسر لی آؤٹ۔                                        |
| `src/fs.rs`              | `MockFs` خالص میموری ڈائری ٹری اور `MockFile` ہینڈل۔                          |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` اور `MockUnboundSock`۔ |
| `src/driver.rs`          | `MockDriver`، `MockPlatform`، آپریٹیشن کوآ اور مختلف اِنکریٹیک ٹاسکس۔         |
| `examples/mock_chaos.rs` | مکمل ڈیمو: ٹوپولوجی، زیرو کاپی، کینسل، فائلز، لیجڈ بفر، پیج ریکلیم اور کلاک۔  |

## استعمال اور انٹرفیس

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

مکمل چلتا ڈیمو دیکھیں [examples/mock_chaos.rs](../../examples/mock_chaos.rs)۔

## انٹرفیس

### ڈرائیو اور پلیٹ فارم

`MockPlatform` `Platform` کو اِئمپلیمنٹ کرتا ہے: `probe_topo` `MockTopo` واپس کرتا ہے، `new_driver` ڈرائیو اور ویک ہینڈل واپس کرتا ہے؛ ایسوشی ایٹڈ ٹائپس `Topo`، `Wake` اور `Driver` بالترتیب `MockTopo`، `MockWake` اور `MockDriver` ہیں۔

`MockDriver` پورے ٹیسٹ لوپ کی حالت رکھتا ہے، صرف اس تھریڈ پر استعمال کیا جا سکتا ہے جس نے اسے بنایا۔

- `new` / `with_chaos`: `DriverCfg` کے مطابق کائنت ڈرائیو بنائیں، یا ایکسپلٹسٹ کوس کانفیگ کے ساتھ؛ دونوں `Rc<Self>` اور `MockWake` واپس کرتے ہیں۔
- `tick`: اسٹیجڈ کوآٹے کو ان-فلائٹ لسٹ میں ڈالتا ہے اور ایک اسٹیپ آگے بڑھاتا ہے، اس اسٹیپ میں مکمل ہونے والے آپریٹیشنز کی تعداد واپس کرتا ہے۔
- `advance_clock` / `now_ns`: مانیوئل آگے بڑھائیں یا سمولیشن ٹائیم پڑھیں۔
- `chaos_stat`: کائونٹر اسنپ شاٹ واپس لیں۔
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ان-فلائٹ سلاٹس کی تعداد، 4KB پیجز کی تعداد، جنریشن فلور اور کل ریکلیم شدہ پیجز کی تعداد۔
- `tcp_pair` / `uds_pair`: جوڑے میں کنیکٹ شدہ سٹریم اینڈپوائنٹس بنائیں۔
- `set_direct_supported`: فیصلہ کریں کہ بغیر بفر کھلنے کو قبول کیا جائے یا نہیں۔
- `take_wake_cnt` / `take_wake_record`: لوکل ویک ریکارڈ پڑھیں اور صفر کریں؛ دوسرا حالیہ بار کی `wake_from_core` کے ذریعے مالک تھریڈ پر رجسٹر شدہ سورس کور بھی واپس کرتا ہے۔
- `Clock` اِئمپلیمنٹ کرتا ہے: `now_ns` سمولیشن کلاک کو فارورڈ کرتا ہے۔
- `IoDriver` اِئمپلیمنٹ کرتا ہے: `flush_submit` اسٹیجڈ کوآٹے کو منتقل کرتا ہے، `submit_wait` ایک اسٹیپ آگے بڑھاتا ہے، `reclaim_idle` فوری طور پر آئیڈل پیجز ریکلیم کرتا ہے، `local_wake` اس لوپ کی طرف اشارہ کرنے والا ویک ہینڈل واپس کرتا ہے۔
- ساتھ ہی `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` اور `FsDriver` اِئمپلیمنٹ کرتا ہے، فائل اور سوکیٹ درخواستوں کو اسی ان-فلائٹ لسٹ میں قطار میں لگاتا ہے۔

### کوس کانفیگ اور کائونٹرز

`ChaosCfg` فیلز ریٹس کو بیان کرتا ہے، پیرسنٹیج فیلڈز `with_*` میٹھڈز کے ذریعے سیٹ کرنے پر 100 تک ٹرک ہوتے ہیں۔

- `seed`: قابلِِِ رینڈم اسٹریم کا بیج۔
- `reorder_pct`: کمپلیشن ری آرڈرنگ کا پیرسنٹیج۔
- `short_io_pct`: ٹرانسفر کو چھوٹا کرنے کا پیرسنٹیج۔
- `short_max_len`: شارٹ ٹرانسفر کی زیادہ سے زیادہ بائٹس۔
- `enobufs_pct`: منیجڈ بفر الائمیشن فیلیجر کا پیرسنٹیج۔
- `zc_notif_delay_max`: زیرو کاپی نوٹیفیکیشن سے پہلے زیادہ سے زیادہ ڈلی اسٹیپس۔
- `stale_cqe_pct`: تاخیری کمپلیشنز چھوڑنے کا پیرسنٹیج۔
- `reclaim_every_tick`: ہر کتنے ٹکس پر آئیڈل پیجز ریکلیم کریں، صفر بند ہوتا ہے۔
- `new`: کائنت کانفیگ، کوئی فیلز انجیکشن نہیں؛ `Default` `new(0)` کے برابر ہے۔
- `stress`: ہائی انٹینسیٹی کانفیگ، ری آرڈرنگ 40%، شارٹ ٹرانسفر 35%، شارٹ ٹرانسفر لیمٹ 64 بائٹس، ایکسوزیشن 15%، نوٹیفیکیشن ڈلی 3 ٹکس، تاخیری 30%، ہر 16 ٹکس پر ریکلیم۔
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ایک ایک کر کے متعلقہ فیلڈ کو اوور رائیڈ کریں۔

`ChaosStat` کائونٹرز محفوظ رکھتا ہے: `submit_cnt` سبمٹس کی تعداد، `complete_cnt` کمپلیشنز کی تعداد، `reorder_cnt` ری آرڈرز کی تعداد، `short_io_cnt` شارٹ ٹرانسفرز کی تعداد، `enobufs_cnt` ایکسوزیشن کی بارگاہ (پول ایکسوزیشن اور انجیکٹڈ ایکسوزیشن دونوں گنے جاتے ہیں)، `zc_more_cnt` `MORE` والی پہلی کمپلیشنز کی تعداد، `zc_notif_cnt` نوٹیفیکیشن کمپلیشنز کی تعداد، `cancel_cnt` ان-فلائٹ ٹاسکس کو ٹھوکر دینے کی تعداد، `orphan_drop_cnt` آزاد کیے گئے اوریفن سلاٹس کی تعداد (کمپلیشن پر آزاد کیے گئے اوریفن سلاٹس اور ڈیسٹرکشن پر آزاد کیے گئے غیر اپنایے گئے اینڈپوائنٹس دونوں گنے جاتے ہیں)، `stale_cqe_injected_cnt` انجیکٹڈ تاخیری کمپلیشنز کی تعداد، `stale_cqe_ignored_cnt` ٹھوکر دئیے گئے تاخیری کمپلیشنز کی تعداد، `reclaim_page_cnt` ریکلیم شدہ پیجز کی تعداد۔

`MOCK_ENOBUFS_MSG` انجیکٹڈ ایکسوزیشن پر لگائی جانے والی ایرر میسیج ہے؛ `is_enobufs` اس بات کا فیصلہ کرتا ہے کہ ایرر یہ انجیکشن ہے یا نہیں، شرط `OutOfMemory` ہو اور میسیج میں `ENOBUFS` شامل ہو۔

### ٹوپولوجی

`MockTopo` 2 نان-انسائیجیو میموری ایکسیس نوڈس کی سمولیشن کرتا ہے، ہر نوڈ میں 2 پرفارمنس کورز اور 2 ایفیشینسی کورز ہیں، ہر پرفارمنس کور کے 2 ہائپر تھریڈ برادرز ہیں، کل 12 لوگیکل پروسیسرز۔

- `new` / `with_cpu_li` / `Default`: ڈیفالٹ لی آؤٹ بنائیں، یا کالر کے دیے گئے پروسیسر لسٹ کے مطابق بنائیں۔
- `reset_pin`: موجودہ تھریڈ کا پِن ریکارڈ صاف کریں۔
- `Topology`: `probe` فکسڈ لی آؤٹ واپس کرتا ہے، `allowed_cpu_li` پروسیسر لسٹ دیتا ہے، `pin_current` موجودہ پروسیسر ریکارڈ کرتا ہے، `pin_verify` ریکارڈ کو تصدیق کرتا ہے۔

### ویک

`MockWake` کراس تھریڈ ویک ہینڈل ہے، `RemoteWake` اِئمپلیمنٹ کرتا ہے۔

- `wake` / `wake_from_core`: مالک تھریڈ پر کائونٹر جمع کرتے ہیں، `wake_from_core` سورس کور بھی ریکارڈ کرتا ہے؛ دوسرے تھریڈ پر دونوں صرف `Thread::unpark` کال کرتے ہیں، رجسٹریشن ٹیبل تبدیل نہیں کرتے۔
- ڈرائیو تباہ ہونے کے بعد آنے والی ویک رجسٹریشن آئٹم دوبارہ نہیں بناتی، تھریڈ لوکل رجسٹریشن ٹیبل نہیں ٹنگے گی۔
- `MockDriver::take_wake_record` کائونٹرز اور حالیہ سورس کور پڑھ کر صفر کرتا ہے؛ `take_wake_cnt` صرف کائونٹر واپس کرتا ہے، اسی طرح ریکارڈ کو صفر کرتا ہے۔

### کلاک

`MockClock` آس اے ٹائیم نہیں پڑھنے والا مونوٹونک کلاک ہے۔

- `new`: صفر پر رُک گیا۔
- `now_ns` / `tick_cnt`: موجودہ نینو سیکنڈز اور چلے گئے اسٹیپس کی تعداد۔
- `advance` / `advance_ns`: ٹائم انٹروول یا نینو سیکنڈز کے ذریعے آگے بڑھائیں، سیچریڈ ایڈیشن۔
- `step_tick`: دی گئی نینو سیکنڈز آگے بڑھائیں اور اسٹیپ کائونٹر ایک اضافہ کریں۔
- `Clock::now_ns`: اسی نام کا متعلقہ میٹھڈ، اسی ریڈنگ کو فارورڈ کرتا ہے۔

### فائل سسٹم

`MockFs` `FsDriver` کے پیچھے خالص میموری اِئمپلیمیشن ہے: رٹ ڈائری `/` ہے، راستے `/` اور `\` پر کٹ کر `.` اور `..` حل کیے جاتے ہیں، ہر کھلی فائل کے لیے ایک ہینڈل ہوتا ہے، ڈائری لسٹنگ نام کے لحاظ سے ترتیب دی جاتی ہے۔ `MockFile` نمبر شدہ ہینڈل ہے، `Debug` اِئمپلیمنٹ کرتا ہے۔

- کھولتے وقت `direct`、`create`、`create_new` اور `truncate` کی جانچ ہوتی ہے؛ والد راستہ ڈائری ہونا چاہیے، دوبارہ تخلیق `AlreadyExists` واپس کرتی ہے۔
- ریڈ/لائٹ کھولنے کے موڈ کے مطابق اجازتوں کی جانچ ہوتی ہے؛ ایپینڈ رائٹنگ فائل کے آخر میں ہوتی ہے؛ رائٹنگ فائل کو زیرو ایکسٹینڈ کرتی ہے؛ `file_alloc` صرف کیپاکیٹی ریزرو کرتا ہے؛ `file_set_len` لمبائی ایڈجسٹ کرتا ہے۔
- ڈائری آپریٹیشنز تخلیق، ریکروسیو تخلیق، فائل ڈیلیشن، خالی ڈائری ڈیلیشن، رینیم، ڈائری سینک اور لسٹنگ کو کور کرتی ہیں؛ رٹ ڈائری کو ڈیلیٹ یا رینیم نہیں کیا جا سکتا، رینیمنگ ڈائری کو اپنی ہی سبسٹری میں نہیں ڈال سکتا۔
- راستہ درست UTF-8 نہیں، رینج ایڈریس اسپیس سے باہر، ڈائری غیر خالی وغیرہ کی صورتوں کو متعلقہ `io::ErrorKind` پر ایمپ کی جاتی ہیں۔

`FsDriver` کا ایسوشی ایٹڈ ٹائپ `File` `MockFile` ہے، میٹھڈز میں `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close` اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` شامل ہیں۔

`SendFileDriver` کا `send_file_raw` سمولیشن فائل سے مقررہ رینج پڑھ کر سٹریم اینڈپوائنٹ پر لکھتا ہے، حقیقی بائٹس کی تعداد واپس کرتا ہے۔

### بفر پول اور سوکیٹس

`MockBufPool` `NetDriver::buf_pool_new` کے ذریعے بنایا جاتا ہے، مقررہ تعداد میں زیرو اِنیشنلائزڈ چانکس محفوظ رکھتا ہے۔

- `total_cap` / `buf_len` / `free_cnt`: کل چانکس، فی چانک بائٹس اور موجودہ فری تعداد۔
- چانک لینے کی ناکامی `ENOBUFS` رپورٹ کرتی ہے، انجیکٹڈ ایکسوزیشن بھی اسی ایرر پر جاتی ہے۔
- `MockManagedBuf` کرایے پر دیا گیا چانک ہے: `as_slice` اِنیشنلائزڈ پری فکس دیتا ہے، `cap` پوری چانک کیپاکیٹی دیتا ہے، `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` اور `SetLen` اِئمپلیمنٹ کرتا ہے؛ ڈیسٹرکشن پر چانک کو پول کو واپس دیتا ہے۔

`MockSock` ڈرائیو پر رجسٹرڈ سوکیٹ ہینڈل ہے۔ `MockUnboundSock` ڈرائیو کے کھلا ہوا لیکن ایونٹ لوپ کو ابھی نہیں دیا گیا ہینڈل ہے؛ `sock_adopt` ڈرائیو اور مالک تھریڈ کی تصدیق کرتا ہے، بیرونی ہینڈل `Unsupported` رپورٹ کرتا ہے؛ قبول شدہ لیکن اپنایا نہیں گیا ہینڈل مالک تھریڈ ڈیسٹرکشن پر رجسٹرڈ ہوتا ہے، اگلے اسٹیپ میں ڈرائیو اینڈپوائنٹ آزاد کرتا ہے۔

`NetDriver` کے میٹھڈز `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` اور `sock_close` ہیں، دونوں اسٹانڈرڈ لائبریری سوکیٹس سے تحویل کے میٹھڈز `Unsupported` واپس کرتے ہیں۔

`TcpDriver` میں `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` اور `tcp_shutdown` شامل ہیں؛ `tcp_connect_with` پہلے کنیکٹ کرتا ہے پھر بفر بھیجتا ہے۔

`UdpDriver` میں `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch` اور `udp_send_gso` شامل ہیں، ساتھ ہی نان-بلکنگ `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch` اور `try_send_gso` ہیں۔ ڈیفالٹ سیگمنٹ لوڈ 1472 بائٹس ہے، ڈیٹاگرام ٹیمپوری پورٹس 50000 سے تقسیم ہوتے ہیں۔

`UdsDriver` میں `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` اور `uds_shutdown` شامل ہیں؛ پاتھ لسٹننگ ٹیبل یقینی بناتا ہے کہ اسی پاتھ کو صرف ایک بار بائنڈ کیا جا سکتا ہے، لوکل ایڈریس نان-سپیفائیڈ ایڈریس سے ظاہر ہوتا ہے۔

### انپنڈڈ کیوس سمولیشن

- `ExtChaosCfg` اور `ExtChaosStat`: بالترتیب ڈائریکٹری وچ مانیٹرنگ اوورفلو (`watch_overflow_pct`)، ترتیب کے برخلاف (`watch_reorder_pct`)، بائٹ لوک کانفلکٹ (`lock_conflict_pct`)، UDS ہینڈل کوٹا کی حد (`handle_quota_cap`) اور کنٹرول میسج ٹرنکیشن (`cmsg_trunc_pct`) انجیکٹ کرتے ہیں۔
- کوریج کنٹریکٹ: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (اینوڈ، ہارڈ لنک، سافٹ لنک، رینج لوک، ٹائم اسٹیمپ اور ویکٹر ریڈ/رائیٹ)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` اور `TtyDriver`، سب ہی سنگل کور بغیر سسٹم کال کے برقرار رکھتے ہیں اور Miri کی سخت جانچ کے مطابق ڈھالے گئے ہیں۔
