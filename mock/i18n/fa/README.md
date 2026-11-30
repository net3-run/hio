[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

بک‌اند آشوب قطعی hio، تزریق خطای قابل بازتولید، سیستم فایل و شبکهٔ تماماً در حافظه، و ساعتی که به‌صورت دستی پیش می‌رود را برای حلقهٔ رویداد تک‌مرکزی فراهم می‌کند. این بک‌اند ارسال، تکمیل، لغو و بازیابی عملیات‌های مبتنی بر تکمیل را در همان یک حلقهٔ آزمون جای می‌دهد تا مسیرهای کپی صفر، قرض‌دهی بافر و بازیابی صفحه بتوانند بدون وجود هستهٔ واقعی بارها و بارها راستی‌آزمایی شوند.

## ویژگی‌های اصلی

- تزریق خطای تک‌مرکزی: تمام عملیات روی درایور همان یک ریسه صف می‌شوند و بر اساس دانه، تکمیل خارج از ترتیب، انتقال کوتاه، تخلیهٔ بافر مدیریت‌شده و تکمیل دیرهنگام تزریق می‌شود.
- جدول اسلات صفحه‌ای: `PagedSlab` با صفحه‌های 4KB، ۶۴ اسلات در حال اجرا را نگه می‌دارد؛ صفحه‌های کاملاً خالی بر اساس آستانهٔ میانگین متحرک نمایی، در بازیابی دوره‌ای یا دستی آزاد می‌شوند؛ بازیابی `gen_floor` را بالا می‌برد تا تکمیل‌های دیرهنگام به اسلات‌های بازاستفاده‌شده برخورد نکنند.
- کپی صفر دو مرحله‌ای: `tcp_send_zc` نخست تکمیل همراه با `MORE` را دریافت می‌کند، بافر هنوز در اختیار هسته است، سپس `NOTIF斑` وظیفه را بیدار می‌کند و همان قطعه را پس می‌آورد؛ هنگامی که وظیفه رها می‌شود، توکن `ManuallyDrop` مالکیت را در اسلات نگه می‌دارد و تنها با رسیدن اعلان آزاد می‌شود.
- بک‌اند تماماً در حافظه: `MockFs` درخت پوشه‌ها و محتوای فایل‌ها را نگه می‌دارد، `MockNet` نقاط پایانی جریان را با حلقهٔ بایتی به هم وصل می‌کند، و دیتاگرام‌ها از دریافت و ارسال دسته‌ای، بارگذاری تقسیم‌بندی و بیت اعلان ازدحام صریح پشتیبانی می‌کنند.
- تزریق سیگنال در حافظه: `SignalState` با فهرستِ آزادِ اسلات‌ها، پایشِ `MockSignal` را مدیریت می‌کند؛ `inject_signal` و `inject_signal_err` بر اساس نقشه‌ی بیتیِ سیگنال، تحویل و خطا را لاتچ‌گذاری و ارسال می‌کنند؛ در فاصله‌ی `await`های متوالی رویدادی گم نمی‌شود و نیازی به فراخوانِ سیستمی یا دستورِ اتمیک نیست.
- ساعت دستی: `MockClock` زمان سیستم‌عامل را نمی‌خواند؛ حلقهٔ آزمون آن را گام‌به‌گام پیش می‌برد و درایور در هر گام دقیقاً یک میلی‌ثانیه جلو می‌رود.
- دانه قابل بازتولید: همان دانهٔ `ChaosCfg` همان دنبالهٔ خطا را تولید می‌کند؛ تغییرات شمارنده‌ها و اسلات‌ها/صفحه‌ها را می‌توان گام‌به‌گام مقایسه کرد.

## چیدمان فایل‌ها

| فایل                     | محتوا                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | صادرات ماژول؛ رابط‌های عمومی همگی از ریشهٔ بسته وارد می‌شوند.                |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `MOCK_ENOBUFS_MSG`، `is_enobufs` و جریان تصادفی.    |
| `src/clock.rs`           | `MockClock` و ثابت نانوثانیه در هر میلی‌ثانیه.                               |
| `src/wake.rs`            | `MockWake`، ثبت بیدارسازی محلی ریسه و شمارهٔ درایور.                         |
| `src/signal.rs`          | `SignalState`، `MockSignal` و فهرستِ آزادِ اسلات‌های سیگنال.                                |
| `src/topo.rs`            | `MockTopo` و چیدمان ثابت ۱۲ پردازنده.                                        |
| `src/fs.rs`              | `MockFs` درخت پوشهٔ تماماً در حافظه و دستگیرهٔ `MockFile`.                   |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` و `MockUnboundSock`.  |
| `src/driver.rs`          | `MockDriver`، `MockPlatform`، صف عملیات و انواع وظایف ناهمگام.               |
| `examples/mock_chaos.rs` | نمایش کامل: توپولوژی، کپی صفر، لغو، فایل‌ها، بافر قرضی، بازیابی صفحه و ساعت. |

## استفاده و رابط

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

برای نمایش کامل قابل اجرا [examples/mock_chaos.rs](../../examples/mock_chaos.rs) را ببینید.

## رابط

### درایور و پلتفرم

`MockPlatform` رابط `Platform` را پیاده‌سازی می‌کند: `probe_topo` یک `MockTopo` برمی‌گرداند، `new_driver` درایور و دستگیرهٔ بیدارسازی را برمی‌گرداند؛ انواع وابستهٔ `Topo`، `Wake` و `Driver` به ترتیب `MockTopo`، `MockWake` و `MockDriver` هستند.

`MockDriver` وضعیت کل حلقهٔ آزمون را نگه می‌دارد و تنها در همان ریسه‌ای که ساخته شده قابل استفاده است.

- `new` / `with_chaos`: یک درایور آرام بر اساس `DriverCfg` می‌سازند، یا با پیکربندی آشوب صریح؛ هر دو `Rc<Self>` و `MockWake` را برمی‌گردانند.
- `tick`: صف موقت را به لیست در حال اجرا منتقل می‌کند و یک گام پیش می‌رود و تعداد عملیات تکمیل‌شده در این گام را برمی‌گرداند.
- `advance_clock` / `now_ns`: پیشبرد دستی یا خواندن زمان شبیه‌سازی‌شده.
- `chaos_stat`: گرفتن عکس فوری از شمارنده‌ها.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: تعداد اسلات‌های در حال اجرا، تعداد صفحه‌های 4KB، نقطهٔ شروع نسل و تعداد تجمعی صفحه‌های بازیابی‌شده.
- `tcp_pair` / `uds_pair`: ایجاد یک جفت نقطهٔ پایانی جریان متصل.
- `set_direct_supported`: انتخاب اینکه بازکردن بدون بافر پذیرفته شود یا خیر.
- `take_wake_cnt` / `take_wake_record`: خواندن و صفر کردن ثبت بیدارسازی محلی؛ دومی همچنین هستهٔ مبدأ را برمی‌گرداند که آخرین بار در ریسهٔ مالک از طریق `wake_from_core` ثبت شده است.
- پیاده‌سازی `Clock`: `now_ns` به ساعت شبیه‌سازی‌شده ارجاع داده می‌شود.
- پیاده‌سازی `IoDriver`: `flush_submit` صف موقت را منتقل می‌کند، `submit_wait` یک گام پیش می‌رود، `reclaim_idle` فوراً صفحه‌های بی‌کار را بازیابی می‌کند، و `local_wake` دستگیرهٔ بیدارسازی اشاره‌گر به این حلقه را برمی‌گرداند.
- همزمان `NetDriver`، `TcpDriver`، `UdpDriver`، `UdsDriver`، `SendFileDriver` و `FsDriver` را پیاده‌سازی می‌کند و درخواست‌های فایل و سوکت را در همان لیست در حال اجرا صف می‌کند.

### پیکربندی آشوب و شمارش

`ChaosCfg` نرخ خطا را توصیف می‌کند؛ فیلدهای درصدی هنگام تنظیم از طریق متدهای `with_*` در ۱۰۰ بریده می‌شوند.

- `seed`: دانهٔ جریان تصادفی قابل بازتولید.
- `reorder_pct`: درصد تکمیل خارج از ترتیب.
- `short_io_pct`: درصد انتقال‌های بریده‌شده.
- `short_max_len`: حداکثر تعداد بایت برای انتقال کوتاه.
- `enobufs_pct`: درصد شکست تخصیص بافر مدیریت‌شده.
- `zc_notif_delay_max`: حداکثر تعداد تیک تأخیر پیش از اعلان کپی صفر.
- `stale_cqe_pct`: درصد باقی‌ماندن تکمیل‌های دیرهنگام.
- `reclaim_every_tick`: هر چند تیک یک‌بار صفحه‌های بی‌کار بازیابی شوند؛ صفر یعنی غیرفعال.
- `new`: پیکربندی آرام بدون تزریق خطا؛ `Default` معادل `new(0)` است.
- `stress`: پیکربندی فشار بالا، خارج از ترتیب ۴۰٪، انتقال کوتاه ۳۵٪، حداکثر طول انتقال کوتاه ۶۴ بایت، تخلیه ۱۵٪، تأخیر اعلان ۳ تیک، دیرهنگام ۳۰٪، بازیابی هر ۱۶ تیک.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: بازنویسی آیتم‌به‌آیتم فیلدهای متناظر.

`ChaosStat` شمارنده‌ها را نگه می‌دارد: `submit_cnt` تعداد ارسال، `complete_cnt` تعداد تکمیل، `reorder_cnt` تعداد خارج از ترتیب، `short_io_cnt` تعداد انتقال کوتاه، `enobufs_cnt` تعداد تخلیه (تخلیهٔ استخر و تخلیهٔ تزریقی هر دو به حساب می‌آیند)، `zc_more_cnt` تعداد تکمیل‌های نخستی که `MORE` دارند، `zc_notif_cnt` تعداد تکمیل‌های اعلانی، `cancel_cnt` تعداد وظایف در حال اجرا که لغو شده‌اند، `orphan_drop_cnt` تعداد اسلات‌های یتیم آزادشده (اسلات‌های یتیمی که هنگام تکمیل آزاد می‌شوند و نقاط پایانی پذیرفته‌نشده‌ای که هنگام تخریب آزاد می‌شوند هر دو به شمار می‌آیند)، `stale_cqe_injected_cnt` تعداد تکمیل‌های دیرهنگام تزریق‌شده، `stale_cqe_ignored_cnt` تعداد تکمیل‌های دیرهنگام نادیده‌گرفته‌شده، `reclaim_page_cnt` تعداد صفحه‌های بازیابی‌شده.

`MOCK_ENOBUFS_MSG` پیام خطایی است که هنگام تزریق تخلیه همراه می‌شود؛ `is_enobufs` تشخیص می‌دهد که آیا خطا همان تزریق است، با این شرط که `OutOfMemory` باشد و پیام شامل `ENOBUFS` باشد.

### توپولوژی

`MockTopo` دو گره دسترسی نامتقارن به حافظه را شبیه‌سازی می‌کند؛ هر گره دارای ۲ هستهٔ عملکردی و ۲ هستهٔ کارایی است؛ هر هستهٔ عملکردی ۲ خواهر هایپرتردینگ دارد؛ در مجموع ۱۲ پردازندهٔ منطقی.

- `new` / `with_cpu_li` / `Default`: ساختن چیدمان پیش‌فرض، یا ساختن بر اساس فهرست پردازنده‌هایی که فراخوان ارائه می‌دهد.
- `reset_pin`: پاک کردن ثبت تثبیت هستهٔ ریسهٔ جاری.
- `Topology`: `probe` چیدمان ثابت را برمی‌گرداند، `allowed_cpu_li` فهرست پردازنده‌ها را می‌دهد، `pin_current` پردازندهٔ جاری را ثبت می‌کند، و `pin_verify` ثبت را بررسی می‌کند.

### بیدارسازی

`MockWake` دستگیرهٔ بیدارسازی میان‌ریسه‌ای است و `RemoteWake` را پیاده‌سازی می‌کند.

- `wake` / `wake_from_core`: روی ریسهٔ مالک شمارنده را افزایش می‌دهند، و `wake_from_core` همچنین هستهٔ مبدأ را ثبت می‌کند؛ روی ریسه‌های دیگر هر دو تنها `Thread::unpark` را فراخوانی می‌کنند و جدول ثبت را تغییر نمی‌دهند.
- بیدارسازی‌هایی که پس از تخریب درایور می‌رسند اقلام ثبت‌شده را بازسازی نمی‌کنند و جدول ثبت محلی ریسه باقی نمی‌ماند.
- `MockDriver::take_wake_record` شمارنده و آخرین هستهٔ مبدأ را می‌خواند و صفر می‌کند؛ `take_wake_cnt` فقط شمارنده را برمی‌گرداند و همان رکورد را نیز صفر می‌کند.

### ساعت

`MockClock` یک ساعت یکنواست که زمان سیستم‌عامل را نمی‌خواند.

- `new`: در لحظهٔ صفر متوقف است.
- `now_ns` / `tick_cnt`: نانوثانیهٔ جاری و تعداد گام‌های اجراشده.
- `advance` / `advance_ns`: پیشبرد بر اساس بازهٔ زمانی یا تعداد نانوثانیه، با جمع اشباعی.
- `step_tick`: پیشبرد به اندازهٔ نانوثانیه‌های داده‌شده و افزودن یک به تعداد گام‌ها.
- `Clock::now_ns`: هم‌نام با متد ذاتی، و به همان خوانش ارجاع داده می‌شود.

### سیستم فایل

`MockFs` پیاده‌سازی تماماً در حافظهٔ پشت `FsDriver` است: ریشه `/` است، مسیرها بر اساس `/` و `\` تجزیه شده و `.` و `..` را حل می‌کنند، هر فایل بازشده یک دستگیره دارد، و فهرست پوشه بر اساس نام مرتب می‌شود. `MockFile` دستگیره‌ای شماره‌دار است که `Debug` را پیاده‌سازی می‌کند.

- هنگام باز کردن، `direct`، `create`، `create_new` و `truncate` بررسی می‌شوند؛ مسیر والد باید یک پوشه باشد؛ ایجاد مکرر `AlreadyExists` را برمی‌گرداند.
- خواندن و نوشتن مجوز را بر اساس حالت زمان باز شدن بررسی می‌کنند؛ نوشتن افزودنی در انتهای فایل انجام می‌شود؛ نوشتن فایل را با صفر گسترش می‌دهد؛ `file_alloc` تنها ظرفیت را رزرو می‌کند؛ `file_set_len` طول را تنظیم می‌کند.
- عملیات پوشه شامل ایجاد، ایجاد بازگشتی، حذف فایل، حذف پوشهٔ خالی، تغییر نام، همگام‌سازی پوشه و فهرست‌کردن است؛ پوشهٔ ریشه را نمی‌توان حذف یا تغییر نام داد، و تغییر نام نمی‌تواند پوشه‌ای را به زیردرخت خودش منتقل کند.
- مواردی مانند نامعتبر بودن مسیر به‌عنوان UTF-8، سرریز بازه از فضای آدرس، و خالی نبودن پوشه به `io::ErrorKind` متناظر نگاشت می‌شوند.

نوع وابستهٔ `File` در `FsDriver` برابر `MockFile` است و متدها شامل `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، و همچنین `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir` و `fs_read_dir` هستند.

`send_file_raw` در `SendFileDriver` بازهٔ مشخصی را از فایل شبیه‌سازی‌شده می‌خواند و در نقطهٔ پایانی جریان می‌نویسد و تعداد بایت‌های واقعی را برمی‌گرداند.

### استخر بافر و سوکت

`MockBufPool` توسط `NetDriver::buf_pool_new` ساخته می‌شود و تعداد ثابتی بلوک صفرمقدار اولیه را نگه می‌دارد.

- `total_cap` / `buf_len` / `free_cnt`: تعداد کل بلوک‌ها، تعداد بایت هر بلوک و تعداد آزاد جاری.
- گرفتن بلوک با شکست `ENOBUFS` می‌دهد؛ تخلیهٔ تزریقی نیز به همان خطا می‌انجامد.
- `MockManagedBuf` بلوکی قرض‌داده‌شده است: `as_slice` پیشوند مقدار اولیه‌شده را می‌دهد، `cap` ظرفیت کل بلوک را می‌دهد، و `Deref`، `AsRef`، `Debug`، `IoBuf`، `IoBufMut` و `SetLen` را پیاده‌سازی می‌کند؛ هنگام تخریب بلوک را به استخر برمی‌گرداند.

`MockSock` دستگیرهٔ سوکتی است که روی درایور ثبت شده است. `MockUnboundSock` دستگیره‌ای است که درایور باز کرده اما هنوز به حلقهٔ رویداد تحویل نداده است؛ `sock_adopt` درایور و ریسهٔ مالک را بررسی می‌کند و دستگیره‌های بیگانه `Unsupported` را گزارش می‌دهند؛ دستگیره‌های پذیرفته‌شده اما به مالکیت درنیامده هنگام تخریب در ریسهٔ مالک ثبت می‌شوند و درایور در گام بعد نقطهٔ پایانی را آزاد می‌کند.

متدهای `NetDriver` عبارت‌اند از `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و `sock_close`؛ دو متدی که سوکت را از کتابخانهٔ استاندارد تحویل می‌گیرند `Unsupported` برمی‌گردانند.

`TcpDriver` موارد `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown` را پوشش می‌دهد؛ `tcp_connect_with` نخست متصل می‌شود سپس بافر را می‌فرستد.

`UdpDriver` موارد `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch` و `udp_send_gso` را پوشش می‌دهد، و همچنین نسخه‌های غیرمسدودکنندهٔ `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch` و `try_send_gso` را. بار مفید تقسیم‌بندی پیش‌فرض ۱۴۷۲ بایت است و پورت‌های موقت دیتاگرام از ۵۰۰۰۰ شروع به تخصیص می‌شوند.

`UdsDriver` موارد `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` را پوشش می‌دهد؛ جدول شنود مسیر تضمین می‌کند که یک مسیر تنها یک بار bind شود، و آدرس محلی با آدرس تعیین‌نشده نشان داده می‌شود.

### شبیه‌سازی آشوبِ گسترده

- `ExtChaosCfg` و `ExtChaosStat`: به‌ترتیب سرریزِ پایش دایرکتوری (`watch_overflow_pct`)، بی‌نظمیِ ترتیب (`watch_reorder_pct`)، تعارضِ قفلِ بایت (`lock_conflict_pct`)، سقفِ سهمِ دسترس UDS (`handle_quota_cap`) و قطعِ پیامِ کنترل (`cmsg_trunc_pct`) را تزریق می‌کنند.
- پوششِ قراردادها: `WatchDriver`، `MountWatchDriver`، `FsExtDriver` (inode، لینکِ سخت، لینکِ نرم، قفلِ بازه، نشانِ زمان و خواندن/نوشتنِ برداری)، `FsBulkDirDriver`، `NetExtDriver`، `UdsHandlePassDriver`، `ShmDriver`، `ProcSpawnDriver` و `TtyDriver`؛ همگی در حالتِ تک‌هسته و بدون فراخوانِ سیستمی، سازگار با بررسی‌های سختگیرانه‌ی Miri.
