[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio የሚወሰን የካዎስ ባክኤንድ ነው፤ ለነጠላ-ኮር የክስተት ዑደት ሊደገም የሚችል የብልሽት መርፌ፣ ንጹህ በማህደረ ትውስታ የተመሰረተ የፋይል ሲስተም እና ኔትወርክ፣ እንዲሁም በእጅ የሚንቀሳቀስ ሰዓት ያቀርባል። የማጠናቀቂያ አይነት ኦፕሬሽኖችን ማስገባት፣ ማጠናቀቅ፣ መሰረዝ እና መመለስ በአንድ የሙከራ ዑደት ውስጥ ያስቀምጣል፤ ይህም ዜሮ-ቅዳጅ፣ ቋት ግልባጭ እና ገጽ መመለስ መንገዶች ያለ እውነተኛ ከርነል ተደጋግሞ እንዲረጋገጡ ያስችላል።

## ዋና ባህሪያት

- የነጠላ-ኮር ብልሽት መርፌ፡ ሁሉም ኦፕሬሽኖች በአንድ ክር ድራይቨር ላይ ይሰለፋሉ፤ እንደ ዘሩ የተዘበራረቀ ማጠናቀቅ፣ አጭር ማስተላለፍ፣ የተያዘ ቋት ማሟጠጥ እና የዘገየ ማጠናቀቅ ይወጋሉ።
- የገጽ-ክፍፍል ስሎት ሠንጠረዥ፡ `PagedSlab` በ4KB ገጽ 64 በበረራ ላይ ያሉ ስሎቶችን ይይዛል፤ ሙሉ ባዶ ገጾች በኤክስፖኔንሻል ሚውቪንግ አቭሬጅ የውሃ መጠን መሰረት በየጊዜው ወይም በእጅ በሚመለሱበት ጊዜ ይለቀቃሉ፤ መመለሱ `gen_floor`ን ያነሳል፣ የዘገዩ ማጠናቀቂያዎች እንደገና ጥቅም ላይ የዋለን ስሎት አይመቱም።
- ባለሁለት ደረጃ ዜሮ-ቅዳጅ፡ `tcp_send_zc` መጀመሪያ `MORE` የያዘ ማጠናቀቅ ይቀበላል፣ ቋቱ አሁንም በከርነል ይዞ ይቆያል፣ ከዚያ `NOTIF` ብቻ ተግባሩን ቀስቅሶ ተመሳሳዩን ብሎክ ይመልሳል፤ ተግባሩ ሲጣል፣ `ManuallyDrop` ቶከን ባለቤትነቱን በስሎቱ ውስጥ ይተዋል፣ ማሳወቂያው ሲደርስ ብቻ ይለቀቃል።
- ንጹህ በማህደረ ትውስታ የተመሰረተ የኋላ ክፍል፡ `MockFs` የዳይሬክተሪ ዛፍን እና የፋይል ይዘትን ያስቀምጣል፣ `MockNet` የጅረት መጨረሻ ነጥቦችን በባይት ቀለበት ያገናኛል፤ ዳታግራሞች ባች መላክ/መቀበል፣ ክፍልፋይ ማራገፍ እና ግልጽ የመጨናነቅ ማሳወቂያ ቢት ይደግፋሉ።
- የቤተ-ሙቆ-ስቴት ሰገራ-ማስገባት፦ `SignalState` የስጋ-ፍሪ-ሊስትን በመጠቀም `MockSignal` ግንኙነትን ያስጠብቃል፣ `inject_signal` እና `inject_signal_err` በሰገራ-ቢት-ማፕ መሰረት ማስገባትንና ችግሮችን ያጠብቃሉ፣ ተከታታይ `await`ዎች መካከል ክስተቶች አይቆጠቡም፣ የስርወታ-ማዘዣ ወይም የኤቶም-ትእዛዞች አያስፈልጉም።
- በእጅ የሚቆጣጠር ሰዓት፡ `MockClock` የአሠራሽ ስርዓት ሰዓትን አያነብም፣ በሙከራ ዑደት በደረጃ ይንቀሳቀሳል፣ ድራይቨሩ በየደረጃው በቋሚነት አንድ ሚሊሰከንድ ይራመዳል።
- ዘር መደጋገም ይቻላል፡ ተመሳሳይ `ChaosCfg` ዘር አንድ አይነት የብልሽት ቅደም ተከተል ይፈጥራል፣ ቆጣሪዎች እና የስሎት ገጽ ለውጦች በየጊዜው ሊነጻጸሩ ይችላሉ።

## የፋይል አቀማመጥ

| ፋይል                      | ይዘት                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | የሞዱል ወደ ውጭ መላክ፣ ሁሉም ይፋዊ በይነገጾች ከጥቅል ስር ይገባሉ።                                 |
| `src/chaos.rs`           | `ChaosCfg`、`ChaosStat`、`MOCK_ENOBUFS_MSG`、`is_enobufs` እና የዘፈቀደ ፍሰት።      |
| `src/clock.rs`           | `MockClock` እና በየሚሊሰከንዱ ያለው የናኖሰከንድ ቋሚ።                                      |
| `src/wake.rs`            | `MockWake`፣ በክር አካባቢ ያለ የመቀስቀስ ምዝገባ እና የድራይቨር ቁጥር።                           |
| `src/signal.rs`          | `SignalState`፣ `MockSignal` እና የሰገራ-ስጋ ፍሪ-ሊስት።                                |
| `src/topo.rs`            | `MockTopo` እና ቋሚው የ12 ፕሮሰሰሮች አቀማመጥ።                                          |
| `src/fs.rs`              | `MockFs` ንጹህ በማህደረ ትውስታ የተመሰረተ የዳይሬክተሪ ዛፍ እና `MockFile` ሃንድል።                |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` እና `MockUnboundSock`። |
| `src/driver.rs`          | `MockDriver`、`MockPlatform`、የኦፕሬሽን ወረፋ እና የተለያዩ አሲንክሮን ተግባራት።              |
| `examples/mock_chaos.rs` | ሙሉ ማሳያ፡ ቶፖሎጂ፣ ዜሮ-ቅዳጅ፣ መሰረዝ፣ ፋይል፣ የተበደረ ቋት፣ ገጽ መመለስ እና ሰዓት።                   |

## አጠቃቀም እና በይነገጽ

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

ሙሉ የሚሮጥ ማሳያ በ [examples/mock_chaos.rs](../../examples/mock_chaos.rs) ይመልከቱ።

## በይነገጽ

### ድራይቨር እና ፕላትፎርም

`MockPlatform` `Platform`ን ይተገብራል፡ `probe_topo` `MockTopo`ን ይመልሳል፣ `new_driver` ድራይቨርን እና የመቀስቀሻ ሃንድልን ይመልሳል፤ ተያያዥ ዓይነቶች `Topo`፣ `Wake` እና `Driver` በቅደም ተከተል `MockTopo`፣ `MockWake` እና `MockDriver` ናቸው።

`MockDriver` ሙሉ የሙከራ ዑደቱን ሁኔታ ይይዛል፣ በተፈጠረበት ክር ላይ ብቻ መጠቀም ይችላል።

- `new` / `with_chaos`፡ በ `DriverCfg` መሰረት ፀጥ ያለ ድራይቨር ወይም ከግልጽ የካዎስ ውቅር ጋር ይፈጥራል፤ ሁለቱም `Rc<Self>` እና `MockWake` ይመልሳሉ።
- `tick`፡ በመጠባበቂያ ላይ ያለውን ወረፋ ወደ በበረራ ላይ ወደሚገኘው ዝርዝር ያስገባል እና አንድ ደረጃ ያራምዳል፣ በዚህ ደረጃ የተጠናቀቁትን ኦፕሬሽኖች ብዛት ይመልሳል።
- `advance_clock` / `now_ns`፡ በእጅ ያራምዱ ወይም የተማሰለውን ጊዜ ያንብቡ።
- `chaos_stat`፡ የቆጣሪውን ቅጽበታዊ ምስል ይመልሳል።
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`፡ በበረራ ላይ ያሉ ስሎቶች ብዛት፣ የ4KB ገጾች ብዛት፣ የትውልድ መነሻ እና በአጠቃላይ የተመለሱ ገጾች።
- `tcp_pair` / `uds_pair`፡ አንድ ጥንድ የተገናኙ የጅረት መጨረሻ ነጥቦችን ይፈጥራል።
- `set_direct_supported`፡ የቀጥታ መክፈት ድጋፍን መቀበል አለመቀበልን ይምረጡ።
- `take_wake_cnt` / `take_wake_record`፡ የአካባቢውን የመቀስቀስ መዝገቦች ያንብቡ እና ወደ ዜሮ ያስተካክሉ፤ ሁለተኛው ደግሞ በባለቤት ክር ላይ በ`wake_from_core` የተመዘገበውን የመጨረሻ የመነሻ ኮር ይመልሳል።
- `Clock`ን ይተገብራል፡ `now_ns` ወደ ሲሙሌትድ ሰዓት ይተላለፋል።
- `IoDriver`ን ይተገብራል፡ `flush_submit` መጠባበቂያ ወረፋውን ያንቀሳቅሳል፣ `submit_wait` አንድ ደረጃ ያራምዳል፣ `reclaim_idle` ባዶ ገጾችን ወዲያውኑ ይመልሳል፣ `local_wake` ወደዚህ ዑደት የሚጠቁም የመቀስቀሻ ሃንድል ይመልሳል።
- በተመሳሳይም `NetDriver`፣ `TcpDriver`፣ `UdpDriver`፣ `UdsDriver`፣ `SendFileDriver` እና `FsDriver`ን ይተገብራል፣ የፋይል እና የሶኬት ጥያቄዎችን ወደ አንድ በበረራ ላይ ዝርዝር ይሰልፋል።

### የካዎስ ውቅር እና ቆጠራ

`ChaosCfg` የብልሽት መጠኖችን ይገልጻል፤ የመቶኛ መስኮች በ`with_*` ዘዴዎች ሲቀናበሩ ወደ 100 ይቆራረጣሉ።

- `seed`፡ ሊደገም የሚችል የዘፈቀደ ፍሰት ዘር።
- `reorder_pct`፡ ማጠናቀቂያዎች የሚዘበራረቁበት መቶኛ።
- `short_io_pct`፡ ማስተላለፎች የሚቆረጡበት መቶኛ።
- `short_max_len`፡ የአጭር ማስተላለፍ ከፍተኛ ባይት ብዛት።
- `enobufs_pct`፡ የተያዘ ቋት የመመደብ ውድቀት መቶኛ።
- `zc_notif_delay_max`፡ ከዜሮ-ቅዳጅ ማሳወቂያ በፊት ያለው ከፍተኛ የዘገየ ቲክ ብዛት።
- `stale_cqe_pct`፡ የዘገዩ ማጠናቀቂያዎችን የመተው መቶኛ።
- `reclaim_every_tick`፡ በየስንት ቲክ አንድ ጊዜ ባዶ ገጾች ይመለሳሉ፤ ዜሮ ማለት ጠፍቷል ማለት ነው።
- `new`፡ ፀጥታ ያለው ውቅር፣ ብልሽት አይወጭም፤ `Default` ከ`new(0)` ጋር እኩል ነው።
- `stress`፡ ከፍተኛ ጥንካሬ ውቅር፣ መዘበራረቅ 40%፣ አጭር ማስተላለፍ 35%፣ የአጭር ማስተላለፍ ጣሪያ 64 ባይት፣ ማሟጠጥ 15%፣ የማሳወቂያ መዘግየት 3 ቲክ፣ የዘገየ 30%፣ በየ16 ቲክ መመለስ።
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`፡ ተዛማጁን መስክ አንድ በአንድ ይሽራሉ።

`ChaosStat` ቆጣሪዎችን ያስቀምጣል፡ `submit_cnt` የማስገቢያ ብዛት፣ `complete_cnt` የማጠናቀቂያ ብዛት፣ `reorder_cnt` የመዘበራረቅ ብዛት፣ `short_io_cnt` የአጭር ማስተላለፍ ብዛት፣ `enobufs_cnt` የማሟጠጥ ብዛት (የገንዳ ማሟጠጥም የመርፌ ማሟጠጥም ይቆጠራሉ)፣ `zc_more_cnt` `MORE` የያዙ የመጀመሪያ ማጠናቀቂያዎች ብዛት፣ `zc_notif_cnt` የማሳወቂያ ማጠናቀቂያዎች ብዛት፣ `cancel_cnt` በበረራ ላይ ያሉ ተግባራት የተጣሉበት ብዛት፣ `orphan_drop_cnt` የተለቀቁ ወላጅ-አልባ ስሎቶች ብዛት (በማጠናቀቅ ጊዜ የተለቀቁ ወላጅ-አልባ ስሎቶች እና በመጥፋት ጊዜ የተለቀቁ ያልተወሰዱ መጨረሻ ነጥቦች ይቆጠራሉ)፣ `stale_cqe_injected_cnt` የተወጉ የዘገዩ ማጠናቀቂያዎች ብዛት፣ `stale_cqe_ignored_cnt` የተጣሉ የዘገዩ ማጠናቀቂያዎች ብዛት፣ `reclaim_page_cnt` የተመለሱ ገጾች ብዛት።

`MOCK_ENOBUFS_MSG` በመርፌ ማሟጠጥ ጊዜ የሚሸከመው የስህተት መልእክት ነው፤ `is_enobufs` ስህተቱ የዚያ መርፌ መሆኑን ይወስናል፣ ሁኔታው `OutOfMemory` እና መልእክቱ `ENOBUFS` ማካተት ነው።

### ቶፖሎጂ

`MockTopo` 2 የNUMA ኖዶችን ያስመስላል፣ እያንዳንዱ ኖድ 2 የአፈጻጸም ኮሮች እና 2 የብቃት ኮሮች አሉት፣ እያንዳንዱ የአፈጻጸም ኮር 2 የሃይፐርትሬዲንግ ወንድሞች አሉት፣ በአጠቃላይ 12 ሎጂካል ፕሮሰሰሮች።

- `new` / `with_cpu_li` / `Default`፡ ነባሪውን አቀማመጥ ይገነባል፣ ወይም በጠሪው ከተሰጠው የፕሮሰሰሮች ዝርዝር መሰረት ይገነባል።
- `reset_pin`፡ የአሁኑ ክር የኮር ማሰሪያ መዝገቦችን ያጸዳል።
- `Topology`፡ `probe` ቋሚውን አቀማመጥ ይመልሳል፣ `allowed_cpu_li` የፕሮሰሰሮች ዝርዝር ይሰጣል፣ `pin_current` የአሁኑን ፕሮሰሰር ይመዘግባል፣ `pin_verify` መዝገቡን ያረጋግጣል።

### መቀስቀስ

`MockWake` በክሮች መካከል የሚደረግ የመቀስቀስ ሃንድል ነው፣ `RemoteWake`ን ይተገብራል።

- `wake` / `wake_from_core`፡ በባለቤት ክር ላይ ቆጣሪውን ይጨምራሉ፣ `wake_from_core` ተጨማሪም የመነሻ ኮርን ይመዘግባል፤ በሌላ ክር ላይ ሁለቱም `Thread::unpark` ብቻ ይጠራሉ፣ የምዝገባ ሠንጠረዡን አይለውጡም።
- ድራይቨሩ ከተወደመ በኋላ የሚደርሱ መቀስቀሶች የምዝገባ ግብዓቶችን አይገነቡም፣ በክር አካባቢ ያለው የምዝገባ ሠንጠረዥ አይቀርም።
- `MockDriver::take_wake_record` ቆጣሪውን እና የመጨረሻውን የመነሻ ኮር ያነባል እና ወደ ዜሮ ያስተካክላል፤ `take_wake_cnt` ቆጣሪውን ብቻ ይመልሳል፣ እንዲሁም ያንን መዝገብ ወደ ዜሮ ያስተካክላል።

### ሰዓት

`MockClock` የአሠራሽ ስርዓት ሰዓትን የማያነብ ሞኖቶኒክ ሰዓት ነው።

- `new`፡ በዜሮ ቅጽበት ላይ ይቆማል።
- `now_ns` / `tick_cnt`፡ የአሁኑ ናኖሰከንድ ብዛት እና የተፈጸሙት ደረጃዎች ብዛት።
- `advance` / `advance_ns`፡ በጊዜ ክፍተት ወይም በናኖሰከንድ ብዛት ያራምዳሉ፣ በሳቹሬሽን ይደማሩ።
- `step_tick`፡ የተሰጠውን የናኖሰከንድ ብዛት ያራምዳል እና የደረጃ ቆጣሪውን በአንድ ይጨምራል።
- `Clock::now_ns`፡ ከመጀመሪያው ዘዴ ጋር ተመሳሳይ ስም አለው፣ ወደ ተመሳሳዩ ንባብ ይተላለፋል።

### የፋይል ሲስተም

`MockFs` ከ`FsDriver` ጀርባ ያለ ንጹህ በማህደረ ትውስታ የተተገበረ ነው፡ ስር ዳይሬክተሪው `/` ነው፣ መንገዶች በ`/` እና `\` ይከፋፈላሉ እና `.` እና `..` ይጠፋሉ፣ እያንዳንዱ የተከፈተ ፋይል ከአንድ ሃንድል ጋር ይዛመዳል፣ የዳይሬክተሪ ዝርዝር በስም ይደረደራል። `MockFile` ቁጥር ያለው ሃንድል ነው፣ `Debug`ን ይተገብራል።

- በመክፈቻ ጊዜ `direct`፣ `create`፣ `create_new` እና `truncate` ይመረመራሉ፤ የወላጅ መንገዱ ዳይሬክተሪ መሆን አለበት፣ ተደጋግሞ መፍጠር `AlreadyExists` ይመልሳል።
- ማንበብ እና መጻፍ በመክፈቻ ጊዜው ሁነታ መሰረት ፈቃድ ያረጋግጣሉ፤ የመጨመሪያ ጽሑፍ በፋይሉ መጨረሻ ላይ ይወድቃል፤ ጽሑፍ ፋይሉን በዜሮ ያራዝማል፤ `file_alloc` አቅምን ብቻ ያስቀምጣል፤ `file_set_len` ርዝመቱን ያስተካክላል።
- የዳይሬክተሪ ሥራዎች መፍጠር፣ በሪከርሲቭ መፍጠር፣ ፋይል መሰረዝ፣ ባዶ ዳይሬክተሪ መሰረዝ፣ መልሶ መሰየም፣ ዳይሬክተሪ ማመሳሰል እና መዘርዘርን ይሸፍናሉ፤ ስር ዳይሬክተሪው ሊሰረዝ ወይም ሊሰየም አይችልም፣ መልሶ መሰየም ዳይሬክተሪን ወደ ራሱ ንዑስ ዛፍ ውስጥ ማንቀሳቀስ አይችልም።
- መንገዱ ትክክለኛ UTF-8 ካልሆነ፣ ክልሉ የአድራሻ ቦታውን ካለጠፋ፣ ዳይሬክተሪው ባዶ ካልሆነ እና ሌሎች ሁኔታዎች ወደሚዛመዱት `io::ErrorKind` ይቀየራሉ።

`FsDriver` ተያያዥ ዓይነት `File` ለ`MockFile` ነው፤ ዘዴዎቹ `direct_supported`፣ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir` እና `fs_read_dir` ያካትታሉ።

`SendFileDriver` የ`send_file_raw` ዘዴ ከሲሙሌትድ ፋይል የተሰጠውን ክልል አንብቦ ወደ ጅረት መጨረሻ ነጥብ ይጽፋል፣ ትክክለኛውን የባይት ብዛት ይመልሳል።

### የቋት ገንዳ እና ሶኬት

`MockBufPool` በ`NetDriver::buf_pool_new` ይፈጠራል፣ ቋሚ ብዛት ያላቸውን በዜሮ የተጀመሩ ብሎኮች ያስቀምጣል።

- `total_cap` / `buf_len` / `free_cnt`፡ አጠቃላይ የብሎክ ብዛት፣ የእያንዳንዱ ብሎክ ባይት ብዛት እና አሁን ያለው ነፃ ብዛት።
- ብሎክ መውሰድ ካልቻለ `ENOBUFS` ይመልሳል፤ የተወጣው ማሟጠጥም ወደ ተመሳሳዩ ስህተት ይደርሳል።
- `MockManagedBuf` የተከራየ ብሎክ ነው፡ `as_slice` የተጀመረውን ቅድመ ክፍል ይሰጣል፣ `cap` የሙሉ ብሎኩን አቅም ይሰጣል፣ `Deref`፣ `AsRef`፣ `Debug`፣ `IoBuf`፣ `IoBufMut` እና `SetLen`ን ይተገብራል፤ በመጥፋት ጊዜ ብሎኩን ወደ ገንዳው ይመልሳል።

`MockSock` በድራይቨሩ ላይ የተመዘገበ የሶኬት ሃንድል ነው። `MockUnboundSock` በድራይቨሩ የተከፈተ ነገር ግን ገና ለክስተት ዑደት ያልተሰጠ ሃንድል ነው፤ `sock_adopt` ድራይቨሩን እና ባለቤት ክሩን ያረጋግጣል፣ የውጭ ሃንድል `Unsupported` ይመልሳል፤ የተቀበለው ገና ያልተወሰደ ሃንድል በባለቤት ክር ላይ ሲጠፋ ይመዘገባል፣ ድራይቨሩ በሚቀጥለው ደረጃ መጨረሻ ነጥቡን ይለቃል።

`NetDriver` ዘዴዎቹ `sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new` እና `sock_close` ናቸው፤ ከስታንዳርድ ላይብረሪ ሶኬቶች የሚረከቡት ሁለቱ ዘዴዎች `Unsupported` ይመልሳሉ።

`TcpDriver` `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown`ን ይሸፍናል፤ `tcp_connect_with` መጀመሪያ ይገናኛል ከዚያ ቋቱን ይልካል።

`UdpDriver` `udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፣ `udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch` እና `udp_send_gso`ን ይሸፍናል፣ በተጨማሪም ብሎክ የማያደርጉ `try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch` እና `try_send_gso` አሉ። ነባሪው የክፍልፋይ ጭነት 1472 ባይት ነው፣ የዳታግራም ጊዜያዊ ወደቦች ከ50000 ጀምሮ ይመደባሉ።

`UdsDriver` `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown`ን ይሸፍናል፤ የመንገድ ማዳመጫ ሠንጠረዡ አንድ ዓይነት መንገድ አንድ ጊዜ ብቻ እንዲታሰር ያረጋግጣል፣ የአካባቢ አድራሻ ያልተወሰነ አድራሻ ሆኖ ይወከላል።

### የኮሳስ-ምሳሌ ማራዘብ

- `ExtChaosCfg` እና `ExtChaosStat`፦ በቀጥላ የመጋገሪያ-ግንኙነት-ጭማሪ (`watch_overflow_pct`)፣ ቅጥር-ተቃጣቢነት (`watch_reorder_pct`)፣ የባት-ቆጣሪ ተቃጣቢነት (`lock_conflict_pct`)፣ የUDS ግንኙነት-ክፍሊያ ሻፋ (`handle_quota_cap`) እና የመቆጣጠሪያ መልዕክት ምብር (`cmsg_trunc_pct`)ን ያስገባሉ።
- የሚሸፍን ንግግር፦ `WatchDriver`፣ `MountWatchDriver`፣ `FsExtDriver` (inode፣ የቋሚ-ገጽ፣ የመለወጥ-ገጽ፣ ክልል-ቆጣሪ፣ ጊዜ-ድረ-ቅጽ እና ቬክተር-ነጥብ-ማጣቀስ)፣ `FsBulkDirDriver`፣ `NetExtDriver`፣ `UdsHandlePassDriver`፣ `ShmDriver`፣ `ProcSpawnDriver` እና `TtyDriver`፣ ሁሉም ነጻ-ወጣ-ነጻ-ማዘዣ-ዘግይነት ጠብቆ Miri ጠቃቹ ፈተናን ይስማማሉ።
