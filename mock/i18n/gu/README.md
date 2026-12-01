[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ની નિર્ધારિત ઘુમાવડા-પાલખી, એક-કોર ઘટના-ચક્ર માટે પ્રતિનિધિત ખલેષ-ઇનજેક્શન, શુદ્ધ-યાદશક્તિ ફાઇલ-સિસ્ટમ અને નેટવર્ક, તથા મેન્યુઅલ-આગળ-વધાવવા ઘડિયાળ પ્રદાન કરે છે. તે પૂર્ણ-પ્રકાર ક્રિયાઓની સબમિશન, પૂર્ણતા, રદ અને રિક્લેમને એ જ ટેસ્ટ-લૂપમાં રાખે છે, જેથી શૂન્ય-કૉપી, બફર-લોન અને પેજ-રિક્લેમ જેવા માર્ગો વાસ્તવિક કોર્નલ વગર પુનરાવર્તિત રીતે ચકાસી શકાય.

## મુખ્ય લક્ષણો

- એક-કોર ખલેષ-ઇનજેક્શન: બધી ક્રિયાઓ એ જ થ્રેડના ડ્રાઇવર પર ક્રમાંવિત કરવામાં આવે છે, બીજ મુજબ અવ્યવસ્થિત પૂર્ણતા, ટૂંકા ટ્રાન્સફર, મેનેજ્ડ-બફર અમલવાવ અને મેડ પૂર્ણતા ઇનજેક્ટ કરવામાં આવે છે.
- પેજ્ડ-સ્લેબ ટેબલ: `PagedSlab` 4KB પેજમાં 64 કૉન્કિયરન્ટ સ્લૉટ ધરાવે છે; સંપૂર્ણ ખાલી પેજ એક્સપોનન્શિયલ મુવિંગ-એવરેજ વૉટરમાર્ક મુજબ પેરિોડિક રિક્લેમમેન્ટ અથવા મેન્યુઅલ રિક્લેમમેન્ટ સમયે મુક્ત થાય છે; રિક્લેમ `gen_floor` ઊંચું કરે છે, જેથી મેડ પૂર્ણતા પુનઃ-વાપરવામાં આવેલા સ્લૉટ ન ખોંચે.
- દ્વિ-તબક્કાવાળું શૂન્ય-કૉપી: `tcp_send_zc` પ્રથમ `MORE` સાથે પૂર્ણતા ગ્રહણ કરે છે, બફર હજી કોર્નલ પાસે હોય છે; પછી `NOTIF` ટાસ્કની આગાહી કરે છે અને એ જ બ્લૉક પાછો આપે છે; ટાસ્ક નાખાયેલું હોય ત્યારે `ManuallyDrop` ટૉકન માલિકી સ્લૉટમાં રાખે છે, નોટિફિકેશન આવે ત્યારે મુક્ત થાય છે.
- શુદ્ધ-યાદશક્તિ પાલખી: `MockFs` ડાયરેક્ટરી-વૃક્ષ અને ફાઇલ-સંતરણ સાચવે છે; `MockNet` બાઇટ-રિંગ વડે સ્ટ્રીમ-એન્ડપોઇન્ટ જોડે છે; ડેટાગ્રામ બેચ-સેન્ડ/રિસિવ, સેગમેન્ટ-ઓફલોડ અને સ્પષ્ટ-કન્જેસ્ટન-નોટિફિકેશન બિટ સમર્થિત છે.
- મેમરી-સ્ટેટ સિગ્નલ ઇન્જેક્શન: `SignalState` સ્લોટ ફ્રી-લિસ્ટ વાપરીને `MockSignal` મોનિટરિંગ જાળવે છે, `inject_signal` અને `inject_signal_err` સિગ્નલ બિટમેપ પ્રમાણે લેન્ચ ડિલિવરી અને ફોલ્ટ કરે છે, અવિરત `await` વચ્ચે ઇવેન્ટ્સ ગુમ નથી થતા, સિસ્ટમ કૉલ્સ કે એટોમિક ઇન્સ્ટ્રક્શનની જરૂર નથી.
- મેન્યુઅલ ઘડિયાળ: `MockClock` ઓપરેટિંગ-સિસ્ટમ સમય વાંચતો નથી; ટેસ્ટ-લૂપ દર-પગલે આગળ વધાવે છે, ડ્રાઇવર દર-પગલે બેસી રીતે એક મિલિસેકન્ડ આગળ વધે છે.
- બીજ પ્રતિનિધિત: એ જ `ChaosCfg` બીજ એ જ ખલેષ-ક્રમ ઉત્પન્ન કરે છે; કાઉન્ટર અને સ્લૉટ-પેજ પરિવર્તન દર-પગલે સરખાવી શકાય.

## ફાઇલ-વ્યવસ્થા

| ફાઇલ                     | સંતરણ                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | મૌલ્યુ-એક્સપોર્ટ; પબ્લિક ઇન્ટરફેસ બધું પેક-રૂટમાંથી ઇમ્પોર્ટ થાય છે.               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` અને રેન્ડમ-સ્ટ્રીમ.      |
| `src/clock.rs`           | `MockClock` અને દર-મિલિસેકન્ડના નેનોસેકન્ડ-નિયતાંક.                                |
| `src/wake.rs`            | `MockWake`, થ્રેડ-લોકલ વેક-રજિસ્ટ્રેશન અને ડ્રાઇવર-નંબર.                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` અને સિગ્નલ સ્લોટ ફ્રી-લિસ્ટ.                                |
| `src/topo.rs`            | `MockTopo` અને નિર્ધારિત 12-પ્રોસેસર લેઆઉટ.                                        |
| `src/fs.rs`              | `MockFs` શુદ્ધ-યાદશક્તિ ડાયરેક્ટરી-વૃક્ષ અને `MockFile` હૈન્ડલ.                    |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` અને `MockUnboundSock`.      |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ક્રિયા-ફેરફાર અને તબક્કાવાર એસિન્ક્રેનસ ટાસ્ક.       |
| `examples/mock_chaos.rs` | સંપૂર્ણ પ્રદર્શન: ટોપોલોજી, શૂન્ય-કૉપી, રદ, ફાઇલ, લોન-બફર, પેજ-રિક્લેમ અને ઘડિયાળ. |

## વાપરવું અને ઇન્ટરફેસ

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

સંપૂર્ણ ચાલવાયું પ્રદર્શન [examples/mock_chaos.rs](../../examples/mock_chaos.rs) માં જુઓ.

## ઇન્ટરફેસ

### ડ્રાઇવર અને પ્લેટફોર્મ

`MockPlatform` `Platform` અમલ કરે છે: `probe_topo` `MockTopo` પરત કરે છે, `new_driver` ડ્રાઇવર અને વેક-હૈન્ડલ પરત કરે છે; સંબંધિત પ્રકાર `Topo`, `Wake` અને `Driver` અનુક્રમે `MockTopo`, `MockWake` અને `MockDriver` છે.

`MockDriver` આખા ટેસ્ટ-લૂપની સ્થિતિ ધરાવે છે, ફક્ત તેને બનાવનારા થ્રેડ પર જ વાપરી શકાય.

- `new` / `with_chaos`: `DriverCfg` મુજબ શાંત ડ્રાઇવર બનાવે, અથવા સ્પષ્ટ ઘુમાવડા-સેટિંગ સાથે; બંને `Rc<Self>` અને `MockWake` પરત કરે છે.
- `tick`: સ્ટેન્ડિંગ-કિયુઅરને કૉન્કિયરન્ટ-લિસ્ટમાં મૂકે છે અને એક પગલું આગળ વધાવે છે, આ પગલામાં પૂર્ણ થયેલી ક્રિયાઓની સંખ્યા પરત કરે છે.
- `advance_clock` / `now_ns`: મેન્યુઅલ આગળ વધાવે અથવા સિમ્યુલેટેડ સમય વાંચે.
- `chaos_stat`: કાઉન્ટર-સ્નેપશોટ લે.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: કૉન્કિયરન્ટ-સ્લૉટ સંખ્યા, 4KB-પેજ સંખ્યા, જનરેશન-ફ્લોર અને કુલ રિક્લેમ-કરાયેલા પેજ.
- `tcp_pair` / `uds_pair`: જોડાયેલ સ્ટ્રીમ-એન્ડપોઇન્ટનું એક જોડ બનાવ.
- `set_direct_supported`: બફર-રહિત ઓપન સ્વીકારવાની પસંદગી કરો.
- `take_wake_cnt` / `take_wake_record`: લોકલ વેક-રેકોર્ડ વાંચીને શૂન્ય કરો; પછીનું ફંક્શન માલિક-થ્રેડ પર `wake_from_core` દ્વારા રજિસ્ટર કરાયેલો સૌથી અંતિમ સોર્સ-કોર પણ પરત કરે છે.
- `Clock` અમલ કરે: `now_ns` સિમ્યુલેટેડ-ક્લોક પર અગ્રણ કરે.
- `IoDriver` અમલ કરે: `flush_submit` સ્ટેન્ડિંગ-કિયુઅર ખસેડે છે, `submit_wait` એક પગલું આગળ વધાવે છે, `reclaim_idle` તરત ખાલી પેજ રિક્લેમ કરે છે, `local_wake` આ લૂપની તરફની વેક-હૈન્ડલ પરત કરે છે.
- એકસાથે `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` અને `FsDriver` અમલ કરે છે; ફાઇલ અને સોકેટ વિનંતીઓ એ જ કૉન્કિયરન્ટ-લિસ્ટમાં ક્રમાંવિત કરે છે.

### ઘુમાવડા-સેટિંગ અને કાઉન્ટર

`ChaosCfg` ખલેષ-દરનું વર્ણન કરે છે; ટકાવારી-ફીલ્ડ `with_*` મેટહોડથી સેટ કરતી વખતે 100 સુધી કાપવામાં આવે છે.

- `seed`: પ્રતિનિધિત રેન્ડમ-સ્ટ્રીમનું બીજ.
- `reorder_pct`: પૂર્ણતા-અવ્યવસ્થિતનું ટકાવાર.
- `short_io_pct`: ટ્રાન્સફર કાપવામાં આવેલું ટકાવાર.
- `short_max_len`: ટૂંકા ટ્રાન્સફરનું મહત્તમ બાઇટ.
- `enobufs_pct`: મેનેજ્ડ-બફર આલૉકેશન નિષ્ફળનું ટકાવાર.
- `zc_notif_delay_max`: શૂન્ય-કૉપી નોટિફિકેશન પહેલાનું મહત્તમ ડિલે-ટિક.
- `stale_cqe_pct`: મેડ પૂર્ણતા છોડવાનું ટકાવાર.
- `reclaim_every_tick`: દર કેટલા ટિક ખાલી પેજ રિક્લેમ કરવા, શૂન્ય એટલે બંધ.
- `new`: શાંત સેટિંગ, ખલેષ ઇનજેક્ટ નથી; `Default` એટલે `new(0)` સમાન.
- `stress`: ઉચ્ચ-દબાવ સેટિંગ, અવ્યવસ્થિત 40%, ટૂંકો ટ્રાન્સફર 35%, ટૂંકા ટ્રાન્સફર મર્યાદા 64 બાઇટ, અમલવાવ 15%, નોટિફિકેશન-ડિલે 3 ટિક, મેડ 30%, દર 16 ટિક રિક્લેમ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: દર-ફીલ્ડ માટે અલગ-અલગ ઓવરરાઇટ.

`ChaosStat` કાઉન્ટર સાચવે છે: `submit_cnt` સબમિશન-સંખ્યા, `complete_cnt` પૂર્ણતા-સંખ્યા, `reorder_cnt` અવ્યવસ્થિત-સંખ્યા, `short_io_cnt` ટૂંકા-ટ્રાન્સફર-સંખ્યા, `enobufs_cnt` અમલવાવ-સંખ્યા (પૂલ-અમલવાવ અને ઇનજેક્ટ-અમલવાવ બંને ગણાય), `zc_more_cnt` `MORE` સાથેની પ્રથમ-પૂર્ણતા-સંખ્યા, `zc_notif_cnt` નોટિફિકેશન-પૂર્ણતા-સંખ્યા, `cancel_cnt` કૉન્કિયરન્ટ-ટાસ્ક નાખ્યા-સંખ્યા, `orphan_drop_cnt` મુક્ત-કરાયેલા ઓર્ફન-સ્લૉટ-સંખ્યા (પૂર્ણતા-સમયે મુક્ત ઓર્ફન-સ્લૉટ અને ડિસ્ટ્રક્શન-સમયે મુક્ત ન-ગ્રહિત એન્ડપોઇન્ટ બંને ગણાય), `stale_cqe_injected_cnt` ઇનજેક્ટ-મેડ-પૂર્ણતા-સંખ્યા, `stale_cqe_ignored_cnt` નાખાયેલી-મેડ-પૂર્ણતા-સંખ્યા, `reclaim_page_cnt` રિક્લેમ-પેજ-સંખ્યા.

`MOCK_ENOBUFS_MSG` ઇનજેક્ટ-અમલવાવ સાથેનું એરર-સંદેશ છે; `is_enobufs` એરર કે `OutOfMemory` અને સંદેશમાં `ENOBUFS` હોય ત્યારે સત્ય.

### ટોપોલોજી

`MockTopo` 2 નોન-યુનિફોર્મ-મેમોરી-એક્સેસ નોડની મોડેલ કરે છે; દરેક નોડમાં 2 પર્ફોર્મન્સ-કોર અને 2 એફિશિયન્સી-કોર, દરેક પર્ફોર્મન્સ-કોર પર 2 હાઇપર-થ્રેડ-બ્રધર, કુલ 12 લૉજિકલ-પ્રોસેસર.

- `new` / `with_cpu_li` / `Default`: ડિફૉલ્ટ-લેઆઉટ બનાવો, અથવા કૉલર-આપેલ પ્રોસેસર-લિસ્ટ મુજબ બનાવો.
- `reset_pin`: વર્તમાન થ્રેડનું કોર-બાંધન-રેકોર્ડ શૂન્ય કરો.
- `Topology`: `probe` નિર્ધારિત-લેઆઉટ પરત કરે છે, `allowed_cpu_li` પ્રોસેસર-લિસ્ટ આપે છે, `pin_current` વર્તમાન પ્રોસેસર નોંધે છે, `pin_verify` નોંધ ચકાસે છે.

### વેક

`MockWake` ક્રોસ-થ્રેડ વેક-હૈન્ડલ છે, `RemoteWake` અમલ કરે છે.

- `wake` / `wake_from_core`: માલિક-થ્રેડ પર કાઉન્ટ વધારે, `wake_from_core` સોર્સ-કોર પણ નોંધે છે; અન્ય થ્રેડ પર બંને ફક્ત `Thread::unpark` કૉલ કરે છે, રજિસ્ટ્રેશન-ટેબલ બદલે નથી.
- ડ્રાઇવર વ્યવહારુ-બનાયેલા પછી આવતી વેક રજિસ્ટ્રેશન-આઇટમ પુનઃ-બનાવતી નથી; થ્રેડ-લોકલ રજિસ્ટ્રેશન-ટેબલ રડતી નથી.
- `MockDriver::take_wake_record` કાઉન્ટ અને સૌથી અંતિમ સોર્સ-કોર વાંચીને શૂન્ય કરે છે; `take_wake_cnt` ફક્ત કાઉન્ટ પરત કરે છે, એ જ રેકોર્ડ શૂન્ય કરે છે.

### ઘડિયાળ

`MockClock` ઓપરેટિંગ-સિસ્ટમ સમય વાંચતો નથી એવો મોનોટૉનિક-ક્લોક છે.

- `new`: શૂન્ય-સમયે રૂકેલું.
- `now_ns` / `tick_cnt`: વર્તમાન નેનોસેકન્ડ-સંખ્યા અને ચલાવેલા-પગલાં.
- `advance` / `advance_ns`: સમય-અંતર અથવા નેનોસેકન્ડ-સંખ્યા મુજબ આગળ વધારો, સચર-સરવાળો.
- `step_tick`: આપેલા નેનોસેકન્ડ આગળ વધારો અને પગલાં-સંખ્યા એક વધારો.
- `Clock::now_ns`: સ્વ-પ્રકૃતિ-મેટહોડના અમુદ, એ જ વાંચન પર અગ્રણ.

### ફાઇલ-સિસ્ટમ

`MockFs` `FsDriver` પાછળનું શુદ્ધ-યાદશક્તિ અમલ છે: મૂળ-ડાયરેક્ટરી `/`, પાથ `/` અને `\` વડે કાપીને `.` અને `..` ઉકેલવામાં આવે છે; દરેક ખુલેલી ફાઇલ એક હૈન્ડલને અનુરૂપ છે, ડાયરેક્ટરી-લિસ્ટ નામ મુજબ ક્રમબદ્ધ. `MockFile` નંબરવાળો હૈન્ડલ છે, `Debug` અમલ કરે છે.

- ખૂલવામાં `direct`, `create`, `create_new` અને `truncate` ચકાસાય છે; પિતૃ-પાથ ડાયરેક્ટરી હોવો જોઈએ, પુનઃ-નિર્માણ `AlreadyExists` પરત કરે છે.
- રિડ/રાઇટ ખૂલવાનાં મોડ મુજબ પરવાનગી ચકાસે છે; એપ્પેન્ડ-રાઇટ ફાઇલના અંતે પડે છે; રાઇટ ફાઇલને શૂન્ય-એક્સ્ટેન્ડ કરે છે; `file_alloc` ફક્ત ક્ષમતા રિઝર્વ કરે છે; `file_set_len` લંબાઈ સ્થિર કરે છે.
- ડાયરેક્ટરી-ક્રિયાઓ નિર્માણ, રેકર્સિવ-નિર્માણ, ફાઇલ-ડિલીશન, ખાલી-ડાયરેક્ટરી-ડિલીશન, રીનેમ, ડાયરેક્ટરી-સિંક અને લિસ્ટિંગને કવર કરે છે; મૂળ-ડાયરેક્ટરીને ડિલીટ કે રીનેમ કરી શકાય નહીં, રીનેમ વડે ડાયરેક્ટરીને પોતાની જ ધારીમાં ખસેડી શકાય નહીં.
- પાથ વાજબી UTF-8 ન હોવા, રેન્જ એડ્રેસ-સ્પેસમાં ઓવરફ્લો હોવા, ડાયરેક્ટરી ખાલી ન હોવા જેવા કિસ્સાઓ અનુરૂપ `io::ErrorKind` પર નકશાંકિત થાય છે.

`FsDriver` નો સંબંધિત પ્રકાર `File` એટલે `MockFile`; મેટહોડમાં `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, તથા `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` સામેલ છે.

`SendFileDriver` ની `send_file_raw` મોક-ફાઇલમાંથી અપાયેલો અંતરવાળો ભાગ વાંચીને સ્ટ્રીમ-એન્ડપોઇન્ટમાં લખે છે, વાસ્તવિક બાઇટ-સંખ્યા પરત કરે છે.

### બફર-પૂલ અને સોકેટ

`MockBufPool` `NetDriver::buf_pool_new` વડે બનાવવામાં આવે છે, નિર્ધારિત સંખ્યાના શૂન્ય-ઇનિશિયલાઇઝ्ड બ્લૉક સાચવે છે.

- `total_cap` / `buf_len` / `free_cnt`: કુલ-બ્લૉક-સંખ્યા, દર-બ્લૉક બાઇટ-સંખ્યા અને વર્તમાન-મુક્ત-સંખ્યા.
- બ્લૉક-લેવન નિષ્ફળ `ENOBUFS` બતાવે છે; ઇનજેક્ટ-અમલવાવ પણ એ જ એરર પર પહોંચે છે.
- `MockManagedBuf` લોન-આપેલો બ્લૉક છે: `as_slice` ઇનિશિયલાઇઝ्ड પ્રેફિક્સ આપે છે, `cap` બ્લૉક-ક્ષમતા આપે છે; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` અને `SetLen` અમલ કરે છે; ડિસ્ટ્રક્શન સમયે બ્લૉક પૂલ પાછો મુકે છે.

`MockSock` ડ્રાઇવર પર રજિસ્ટર કરેલો સોકેટ-હૈન્ડલ છે. `MockUnboundSock` ડ્રાઇવર-ખૂલેલો પણ હજી ઘટના-લૂપને હસ્તાંતરિત ન થયેલો હૈન્ડલ છે; `sock_adopt` ડ્રાઇવર અને માલિક-થ્રેડ ચકાસે છે, પરોક્ષ હૈન્ડલ `Unsupported` બતાવે છે; સ્વીકારાયેલો પણ ગ્રહિત ન થયેલો હૈન્ડલ માલિક-થ્રેડ-ડિસ્ટ્રક્શન સમયે રજિસ્ટર થાય છે, ડ્રાઇવર આગલા પગલાએ એન્ડપોઇન્ટ મુક્ત કરે છે.

`NetDriver` ની મેટહોડમાં `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` અને `sock_close` સામેલ છે; સ્ટેન્ડર્ડ-લાઇબ્રેરી સોકેટમાંથી હસ્તાંતરિત કરનારા બંને મેટહોડ `Unsupported` પરત કરે છે.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`ને કવર કરે છે; `tcp_connect_with` પ્રથમ કનૉક્ટ કરે છે પછી બફર સેન્ડ કરે છે.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` અને `udp_send_gso`ને કવર કરે છે; અન્યતર બ્લોકિંગ-રહિત `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` અને `try_send_gso`. ડિફૉલ્ટ સેગમેન્ટ-લોડ 1472 બાઇટ છે, ડેટાગ્રામ ટીમ્પ-પોર્ટ 50000 થી શરૂ થાય છે.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` કવર કરે છે; પાથ-લિસ્ટન-ટેબલ વડે એ જ પાથ ફક્ત એક વાર બાઇન્ડ થઈ શકે છે, લોકલ-એડ્રેસ અન-સ્પેસિફાઇડ એડ્રેસથી દર્શાવવામાં આવે છે.

### વિસ્તૃત ચોસ સિમ્યુલેશન

- `ExtChaosCfg` અને `ExtChaosStat`: વ્યક્તિગત રીતે ડાયરેક્ટરી વોચ ઓવરફ્લો (`watch_overflow_pct`), રીઓર્ડરિંગ (`watch_reorder_pct`), બાઇટ લૉક કન્ફ્લિક્ટ (`lock_conflict_pct`), UDS હેન્ડલ ક્વોટા સીમા (`handle_quota_cap`) અને કંટ્રોલ મેસેજ ટ્રંકેશન (`cmsg_trunc_pct`) ઇન્જેક્ટ કરે છે.
- કવરેજ કરાર: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, હાર્ડ લિંક, સિમ્બોલિક લિંક, રેન્જ લૉક, ટાઇમસ્ટેમ અને વેક્ટર રિડ/રાઇટ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` અને `TtyDriver`, બધા સિંગલ-કોર સિસ્ટમ કૉલ વગર રહે છે અને Miri સખત ચેક માટે અનુકૂળ છે.
