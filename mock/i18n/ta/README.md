[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio இன் தீர்மானமான விலகல் பின்னணி; ஒற்றை-கருவி நிகழ்வு வளையத்திற்கு மீள்வோக்கக்கூடிய பிழை-செலுத்துதல், தூய நினைவடிவில் கோப்பு-அமைப்பு மற்றும் வலைப்பின்னல், மேலும் கைமுறையாக நகர்த்தப்படும் கடிகாரம் ஆகியவற்றை வழங்குகிறது. முடிவூட்டுதல்-வகை செயல்களின் சமர்ப்பிப்பு, முடிவு, ரத்துசெய்தல், மீட்பு ஆகியவற்றை ஒரே சோதனை-வளையத்தில் வைக்க, சுழி-நகர்வு, குவிப்பு வாடகை, பக்க மீட்பு போன்ற பாதைகளை உண்மையான கருவியின்றி மீள்வோக்கமாக சோதிக்க இடமளிக்கிறது.

## முக்கியமான சிறப்புகள்

- ஒற்றை-கருவி பிழை செலுத்துதல்: அனைத்து செயல்களும் ஒரே கர்ணத்தின் இயக்கியில் வரிசைபடுத்தப்படுகின்றன; விதை அடிப்படையில் ஒழுங்கு-செய்யாத முடிவுகள், குறுகிய பரிமாற்றங்கள், மேலாளர்-குவிப்பு நிரப்பமின்மை, தாமதமான முடிவுகள் செலுத்தப்படுகின்றன.
- பக்க-பிரிவு பள்ள அட்டவணை: `PagedSlab` 4KB பக்கத்தில் 64 இயங்கு-பள்ளங்களை உள்ளடக்கி; முழுமையாக காலியான பக்கங்கள் அடுக்குத்தொகை-சராசரி-கண்ணி (EWMA) அடிப்படையில் சுழி-மீட்பு அல்லது கைமுறை மீட்பு நிகழும்போது விடுவிக்கப்படுகின்றன; மீட்பு `gen_floor` ஐ உயர்த்தி, தாமதமான முடிவுகள் மீள்பயன்படுத்தப்பட்ட பள்ளத்தை எட்டாது.
- இரண்டு-படி சுழி-நகர்வு: `tcp_send_zc` முதலில் `MORE` உடைய முடிவைப் பெறுகிறது, குவிப்பு என்னும்போது கருவியால் கைப்படுத்தப்பட்டிருக்கிறது; பிறகு `NOTIF` முழுத்தொடர்பை எழுப்பி அதே குவிப்பை மீட்டெடுத்துத் தருகிறது; முழுத்தொடர்பு கைவிடப்படும்போது, `ManuallyDrop` அங்கீகாரம் சொந்தத்தைப் பள்ளத்தில் வைத்துவிடுகிறது, அறிவிப்பு வந்தால் மட்டுமே விடுவிக்கப்படுகிறது.
- தூய நினைவடிவில் பின்னணி: `MockFs` கோப்புறை-மரம் மற்றும் கோப்பு உள்ளடக்கத்தைச் சேமிக்கிறது, `MockNet` புள்ளி-வளையத்தால் புள்ளி-முனைகளை இணைக்கிறது; புள்ளி-அட்டவணைகள் கூட்டுப் பெற-அனுப்பல், பிரிவு-தள்ளல், தெளிவான குறுக்கல்-அறிவிப்பு நிலைக்கு ஆதரவு தருகிறது.
- நினைவு-நிலை சிக்னல் செலுத்தல்: `SignalState` ஸ்லாட் இலவசப் பட்டியல் மூலம் `MockSignal` கண்காணிப்பை பராமரிக்கிறது; `inject_signal` மற்றும் `inject_signal_err` சிக்னல் பிட்மேப் அடிப்படையில் லாட்ச் செய்தல் மற்றும் தவறுகளைச் செயல்படுத்துகின்றன; தொடர் `await` களுக்கிடையே நிகழ்வு இழப்பு இல்லை; அமைப்பு அழைப்புகளும் அணு நேரடியுமே தேவையில்லை.
- கைமுறை கடிகாரம்: `MockClock` இயக்க-அமைப்பு நேரத்தைப் படிக்காது, சோதனை வளையம் படிவாரி நகர்த்துகிறது; இயக்கி ஒவ்வொரு படியும் நிலையான ஒரு மில்லிவினாடி நகர்கிறது.
- விதை மீள்வோக்கம்: ஒரே `ChaosCfg` விதை ஒரே பிழை-வரிசையை உருவாக்கும்; எண்ணிக்கைகள் மற்றும் பள்ள-பக்க மாற்றங்கள் முன்னோக்கியாக ஒப்பிட முடியும்.

## கோப்பு அமைப்பு

| கோப்பு                   | உள்ளடக்கம்                                                                                     |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | தொகுதி ஏற்றுமதி, பொதுமை இடைமுகங்கள் அனைத்தும் தொகுதி வேருடைய உள்ளீடுகள்.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` மற்றும் விரும்பி-வளையம்.             |
| `src/clock.rs`           | `MockClock` மற்றும் ஒவ்வொரு மில்லிவினாடிக்கு நானோ வினாடி மாறிலி.                               |
| `src/wake.rs`            | `MockWake`, கர்ண-உள்ளூர் எழுப்புதல் பதிவு மற்றும் இயக்க எண்.                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` மற்றும் சிக்னல் ஸ்லாட் இலவசப் பட்டியல்.                                |
| `src/topo.rs`            | `MockTopo` மற்றும் நிலையான 12 கருவி அமைப்பு.                                                   |
| `src/fs.rs`              | `MockFs` தூய நினைவடிவில் கோப்புறை-மரம் மற்றும் `MockFile` கைப்பிடி.                            |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` மற்றும் `MockUnboundSock`.              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, செயல்-வரிசை மற்றும் பல்வகை இயங்குதல்-செயல்கள்.                   |
| `examples/mock_chaos.rs` | முழுமையான விளக்கம்: வடிவம், சுழி-நகர்வு, ரத்து, கோப்பு, வாடகை-குவிப்பு, பக்க மீட்பு, கடிகாரம். |

## பயன்பாடு மற்றும் இடைமுகம்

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

முழுமையான இயக்கக்கூடிய விளக்கம் [examples/mock_chaos.rs](../../examples/mock_chaos.rs) இல் காண்க.

## இடைமுகம்

### இயக்கி மற்றும் தளம்

`MockPlatform` `Platform` ஐ செயல்படுத்துகிறது: `probe_topo` `MockTopo` ஐ திருப்பித் தரும், `new_driver` இயக்கி மற்றும் எழுப்புதல் கைப்படியைத் திருப்பித் தரும்; தொடர்புடைய வகைகள் `Topo`, `Wake` மற்றும் `Driver` முறையே `MockTopo`, `MockWake` மற்றும் `MockDriver` ஆகும்.

`MockDriver` முழு சோதனை வளையத்தின் நிலையை வைத்திருக்கிறது; இதை அதை உருவாக்கிய கர்ணத்தில் மட்டுமே பயன்படுத்த முடியும்.

- `new` / `with_chaos`: `DriverCfg` அடிப்படையில் அமைதி இயக்கியை உருவாக்கு, அல்லது வெளிப்படையான விலகல் அமைப்புடன் உருவாக்கு; இரண்டும் `Rc<Self>` மற்றும் `MockWake` ஐ திருப்பித் தரும்.
- `tick`: இடைநிறுத்தப்பட்ட வரிசையை இயங்கு-பட்டியலில் செலுத்தி ஒரு படியை நகர்த்த, இந்தப் படியில் முடிவடையும் செயல் எண்ணிக்கையைத் திருப்பித் தரும்.
- `advance_clock` / `now_ns`: கைமுறையாக நகர்த்த அல்லது மாதிரி நேரத்தைப் படிக்க.
- `chaos_stat`: எண்ணிக்கைகள் நகல்களைப் பெற.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: இயங்கு பள்ள எண்ணிக்கை, 4KB பக்க எண்ணிக்கை, ஊர்வளக் கீழ்க்கோடு, பரிமாண மீட்ட பக்க எண்ணிக்கை.
- `tcp_pair` / `uds_pair`: இணைக்கப்பட்ட புள்ளி-முனை இரட்டையை உருவாக்க.
- `set_direct_supported`: குவிப்பு-இல்லா திறப்பை ஏற்க இரண்டு விருப்பங்களில் ஒன்றைத் தேர்ந்தெடு.
- `take_wake_cnt` / `take_wake_record`: உள்ளூர் எழுப்புதல் பதிவுகளைப் படித்துப் பூஜ்ஜியம்; பின்னி மீதமுள்ள சமீபகால சொந்த-கர்ணத்தில் `wake_from_core` வழியாக பதிவு செய்த வரும் கருவியையும் திருப்பித் தரும்.
- `Clock` ஐ செயல்படுத்துகிறது: `now_ns` மாதிரி கடிகாரத்திற்கு முன்னோக்கிச் செலுத்துகிறது.
- `IoDriver` ஐ செயல்படுத்துகிறது: `flush_submit` இடைநிறுத்தப்பட்ட வரிசையை நகர்த்துகிறது, `submit_wait` ஒரு படியை நகர்த்துகிறது, `reclaim_idle` உடனுக்குடன் மூடப்பட்ட பக்கங்களை மீட்கிறது, `local_wake` இந்த வளையத்தைச் சுட்டும் எழுப்புதல் கைப்படியைத் திருப்பித் தரும்.
- அதே சமயம் `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` மற்றும் `FsDriver` ஐ செயல்படுத்துகிறது, கோப்பு மற்றும் சாக்கெட் கோரிக்கைகளை ஒரே இயங்கு-பட்டியலில் வரிசைப்படுத்துகிறது.

### விலகல் அமைப்பு மற்றும் எண்ணிக்கைகள்

`ChaosCfg` பிழை விகிதத்தை விவரிக்கிறது; சதவீத புலங்கள் `with_*` முறைகள் மூலம் அமைக்கப்படும்போது 100 வரை கிள்ளப்படுகின்றன.

- `seed`: மீள்வோக்க விரும்பி-வளையத்தின் விதை.
- `reorder_pct`: முடிவு ஒழுங்கு-செய்யாமை சதவீதம்.
- `short_io_pct`: பரிமாற்றம் சுருக்கப்படும் சதவீதம்.
- `short_max_len`: குறுகிய பரிமாற்றத்தின் அதிகபட்ச துண்மி எண்ணிக்கை.
- `enobufs_pct`: மேலாளர்-குவிப்பு ஒதுக்கல் தோல்வி சதவீதம்.
- `zc_notif_delay_max`: சுழி-நகர்வு அறிவிப்புக்கு முன் அதிகபட்ச தாமதப் படி எண்ணிக்கை.
- `stale_cqe_pct`: தாமதமான முடிவுகள் விடப்படும் சதவீதம்.
- `reclaim_every_tick`: ஒவ்வொரு சில படிகளில் ஒரு முறை மூடப்பட்ட பக்கங்களை மீட்க; பூஜ்ஜியம் என்பது இயக்கமற்றது.
- `new`: அமைதி அமைப்பு, பிழைகள் செலுத்தாது; `Default` என்பது `new(0)` க்குச் சமம்.
- `stress`: உயர்-மறுதாக்கம் அமைப்பு, ஒழுங்கு-செய்யாமை 40%, குறுகிய பரிமாற்றம் 35%, குறுகிய-பரிமாற்ற வரம்பு 64 துண்மி, நிரப்பமின்மை 15%, அறிவிப்பு தாமதம் 3 படிகள், தாமதம் 30%, 16 படிகளில் ஒரு முறை மீட்பு.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ஒவ்வொரு புலத்தையும் தனித்தனியாக மேலும் எழுத.

`ChaosStat` எண்ணிக்கைகளைச் சேமிக்கிறது: `submit_cnt` சமர்ப்பிப்பு எண், `complete_cnt` முடிவு எண், `reorder_cnt` ஒழுங்கு-செய்யாமை எண், `short_io_cnt` குறுகிய-பரிமாற்ற எண், `enobufs_cnt` நிரப்பமின்மை எண்ணிக்கை (குவிப்பு-கோப்பு நிரப்பமின்மையும் செலுத்தப்பட்ட நிரப்பமின்மையும் சேர்க்கப்படுகின்றன), `zc_more_cnt` `MORE` உடைய முதல் முடிவு எண், `zc_notif_cnt` அறிவிப்பு முடிவு எண், `cancel_cnt` இயங்கு-செயல் கைவிடப்படும் எண், `orphan_drop_cnt` மீட்கப்பட்ட தாயற்ற பள்ள எண்ணிக்கை (முடிவில் மீட்கப்படும் தாயற்ற பள்ளமும் வெறும்பொருளாக்கத்தில் மீட்கப்படும் அடையப்படாத முனைகளும் சேர்க்கப்படுகின்றன), `stale_cqe_injected_cnt` செலுத்தப்பட்ட தாமத-முடிவு எண், `stale_cqe_ignored_cnt` கைவிடப்பட்ட தாமத-முடிவு எண், `reclaim_page_cnt` மீட்ட பக்க எண்ணிக்கை.

`MOCK_ENOBUFS_MSG` நிரப்பமின்மை செலுத்தப்படும்போது கொண்டிருக்கும் பிழை செய்தி; `is_enobufs` பிழை அந்தச் செலுத்தப்பட்டதா என்பதைச் சோதிக்கிறது, நிபந்தனை `OutOfMemory` மற்றும் செய்தியில் `ENOBUFS` அடங்கியிருப்பது.

### வடிவம்

`MockTopo` 2 ஒருங்கமைவு-அற்ற நினைவடிவு அணுக்களை மாதிரி காட்டுகிறது; ஒவ்வொரு அணுவும் 2 செயல்பாட்டு கருவிகள் மற்றும் 2 ஆற்றல்-செயல்பாட்டு கருவிகளைக் கொண்டு, ஒவ்வொரு செயல்பாட்டு கருவியும் 2 மேல்நூல் சகோதரர்களைக் கொண்டு, மொத்தம் 12 செயல்பாட்டு கருவிகள்.

- `new` / `with_cpu_li` / `Default`: இயல்பு அமைப்பை உருவாக்கு, அல்லது அழைப்பாளர் தரும் கருவி பட்டியலின் படி உருவாக்கு.
- `reset_pin`: தற்போதைய கர்ணத்தின் கருவி-பிணைப்பு பதிவை அழி.
- `Topology`: `probe` நிலையான அமைப்பைத் திருப்பித் தரும், `allowed_cpu_li` கருவி பட்டியலைத் தரும், `pin_current` தற்போதைய கருவியைப் பதிவு, `pin_verify` பதிவைச் சரிபார்க்க.

### எழுப்புதல்

`MockWake` கர்ணங்களுக்கு-இடையேயான எழுப்புதல் கைப்பிடி, `RemoteWake` ஐ செயல்படுத்துகிறது.

- `wake` / `wake_from_core`: சொந்த கர்ணத்தில் எண்ணிக்கையைச் சேர்க்கிறது, `wake_from_core` வரும் கருவியையும் பதிவு செய்கிறது; மற்ற கர்ணத்தில் இரண்டும் `Thread::unpark` ஐ மட்டுமே அழைக்கும், பதிவு அட்டவணையை மாற்றாது.
- இயக்கி அழிக்கப்பட்ட பிறகும் வரும் எழுப்புதல்கள் பதிவு நிரையை மீண்டும் உருவாக்காது, கர்ண-உள்ளூர் பதிவு அட்டவணை தங்காது.
- `MockDriver::take_wake_record` எண்ணிக்கை மற்றும் சமீபகால வரும் கருவியைப் படித்துப் பூஜ்ஜியமாக்குகிறது; `take_wake_cnt` எண்ணிக்கை மட்டும் திருப்பித் தரும், அதேபோல் பதிவைப் பூஜ்ஜியமாக்கும்.

### கடிகாரம்

`MockClock` இயக்க-அமைப்பு நேரத்தைப் படிக்காத ஒரு-திசை கடிகாரம்.

- `new`: பூஜ்ஜிய நேரத்தில் நிற்க.
- `now_ns` / `tick_cnt`: தற்போதைய நானோ வினாடி எண்ணிக்கை மற்றும் நிறைவுற்ற படி எண்ணிக்கை.
- `advance` / `advance_ns`: நேர இடைவெளி அல்லது நானோ வினாடி எண்ணிக்கையால் நகர்த்த, நிரப்பு-சேர்ப்பு (saturating add).
- `step_tick`: தரப்பட்ட நானோ வினாடி எண்ணிக்கை நகர்த்தி படி எண்ணிக்கையை ஒன்று அதிகரி.
- `Clock::now_ns`: உள்ளார்ந்த முறையுடன் ஒரே பெயர், அதே படிப்பை முன்னோக்கிச் செலுத்துகிறது.

### கோப்பு-அமைப்பு

`MockFs` `FsDriver` பின்னிலுள்ள தூய நினைவடிவில் செயல்பாடு: வேர்க் கோப்புறை `/`, பாதைகள் `/` மற்றும் `\` மூலம் பிரிக்கப்பட்டு `.` மற்றும் `..` நீக்கப்படுகின்றன, ஒவ்வொரு திறக்கப்பட்ட கோப்பும் ஒரு கைப்படியுடன் தொடர்புடையது, கோப்புறை பட்டியல் பெயர் வரிசையில் அமையும். `MockFile` எண்-குறிக்கப்பட்ட கைப்பிடி, `Debug` ஐ செயல்படுத்துகிறது.

- திறப்பதில் `direct`, `create`, `create_new` மற்றும் `truncate` ஆகியவற்றைச் சோதிக்க; தாய் பாதை ஒரு கோப்புறையாக இருக்க வேண்டும், மீண்டும் உருவாக்க `AlreadyExists` திருப்பித் தரும்.
- படி-எழுது திறக்கப்பட்ட முறைக்கு அடிப்படையில் அனுமதிகளைச் சோதிக்க; மேற்போக்கு எழுத்து கோப்பு முடிவில் அமையும்; எழுது கோப்பு சுழி-விரிவு செய்யும்; `file_alloc` அளவை மட்டுமே ஒதுக்கும்; `file_set_len` நீளத்தை மாற்றுகிறது.
- கோப்புறை செயல்கள் உருவாக்குதல், மடக்கை-உருவாக்குதல், கோப்பு அழிதல், காலி-கோப்புறை அழிதல், பெயர் மாற்றுதல், கோப்புறை ஒத்திசைதல், பட்டியலிடுதல் ஆகியவற்றை உள்ளடக்குகின்றன; வேர்க் கோப்புறை அழிக்கவோ பெயர் மாற்றவோ முடியாது, பெயர் மாற்று ஒரு கோப்புறையை அதன் சொந்த மரத்திற்குள் நகர்த்த முடியாது.
- பாதை சரியான UTF-8 அல்ல, வீச்சு முகவரி-வெளியைக் கடக்கிறது, கோப்புறை காலியல்ல, போன்ற நிலைகள் தகுந்த `io::ErrorKind` க்கு வரைபடப்படுகின்றன.

`FsDriver` இன் தொடர்புடைய வகை `File` `MockFile` ஆகும்; முறைகள் `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, மற்றும் `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` இன் `send_file_raw` மாதிரி கோப்பிலிருந்து தரப்பட்ட தலைவீச்சைப் படித்து புள்ளி-முனையில் எழுதுகிறது, உண்மையான துண்மி எண்ணிக்கையைத் திருப்பித் தரும்.

### குவிப்பு-கோப்பு மற்றும் சாக்கெட்

`MockBufPool` `NetDriver::buf_pool_new` மூலம் உருவாக்கப்படுகிறது, நிலையான எண்ணிக்கையான சுழி-தொடக்கப் பிளோக்குகளைச் சேமிக்கிறது.

- `total_cap` / `buf_len` / `free_cnt`: மொத்த பிளோக்கு எண், ஒவ்வொரு பிளோக்கின் துண்மி எண்ணிக்கை மற்றும் தற்போதைய காலி எண்.
- பிளோக்கு பெறத் தோல்வி `ENOBUFS` பிழையை அறிவிக்கும்; செலுத்தப்பட்ட நிரப்பமின்மை அந்தே பிழையைச் செலுத்தும்.
- `MockManagedBuf` வாடகை-கொடுத்த பிளோக்கு: `as_slice` தொடக்ககுறியீட்டை அளிக்கிறது, `cap` முழு பிளோக்கு அளவை அளிக்கிறது; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` மற்றும் `SetLen` ஐ செயல்படுத்துகிறது; அழிப்பில் பிளோக்கைக் குவிப்பு-கோப்பிற்கு மீட்டெடுக்கிறது.

`MockSock` இயக்கியில் பதிவு செய்த சாக்கெட் கைப்பிடி. `MockUnboundSock` இயக்கி திறந்தபின் நிகழ்வு-வளையத்திற்கு வழங்காத கைப்பிடி; `sock_adopt` இயக்கி மற்றும் சொந்த கர்ணத்தைச் சரிபார்க்கிறது, வெளியே-வந்த கைப்பிடி `Unsupported` பிழையை அறிவிக்கும்; ஏற்றுக்கொண்டபின் அடையப்படாத கைப்பிடி சொந்த கர்ணத்தில் அழிக்கப்படும்போது பதிவு, இயக்கி அடுத்த படியில் முனையை விடுவிக்கிறது.

`NetDriver` இன் முறைகள் `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` மற்றும் `sock_close`; இரண்டு நேர்மறை-சூத்திர சாக்கெட் மீட்பு முறைகள் `Unsupported` திருப்பித் தரும்.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` மற்றும் `tcp_shutdown` ஐ உள்ளடக்குகிறது; `tcp_connect_with` முதலில் இணைந்து பிறகு குவிப்பை அனுப்புகிறது.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` மற்றும் `udp_send_gso` ஐ உள்ளடக்குகிறது; மேலும் இயக்கமற்ற `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` மற்றும் `try_send_gso`. இயல்புப் பிரிவு-மாதிரி 1472 துண்மி, புள்ளி-அட்டவணை தற்காலிகத் தூரங்கள் 50000 லிருந்து ஒதுக்கப்படுகின்றன.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` மற்றும் `uds_shutdown` ஐ உள்ளடக்குகிறது; பாதை-காத்திருப்பு அட்டவணை ஒரே பாதையை ஒரு முறை மட்டுமே இணைக்கக் கட்டுப்படுத்துகிறது, உள்ளூர் முகவரி குறிக்கப்படாத முகவரியால் விவரிக்கப்படுகிறது.

### விரிவாக்கப்பட்ட சூசலை சிமுலேஷன்

- `ExtChaosCfg` மற்றும் `ExtChaosStat`: தனித்தனியாக டைரக்டரி கண்காணிப்பு மிகவெள்ளல் (`watch_overflow_pct`), குறுக்குத்தொடர் மாற்றம் (`watch_reorder_pct`), பைட் லாக் முரண்பாடு (`lock_conflict_pct`), UDS ஹேண்டில் குவோட்டா மேல்வரம்பு (`handle_quota_cap`), கட்டுப்பாட்டு செய்தி துண்டிப்பு (`cmsg_trunc_pct`) ஆகியவற்றைச் செலுத்துகிறது.
- கவர்ப்பு உடன்படிமை: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, கடின இணைப்பு, மென் இணைப்பு, வரம்பு லாக், நேரமுத்திரை மற்றும் திசையன் படி-எழுது), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` மற்றும் `TtyDriver` — எல்லாம் தனி-கோர், அமைப்பு-அழைப்பு இல்லாத நிலையைக் கையாள்கிறது; Miri கண்டிப்பான சோதனைகளுக்கும் ஏற்றதாக உள்ளது.
