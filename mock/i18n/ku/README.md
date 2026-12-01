[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backendî kaos a diyarkirî ya hio, ji bo loopa bûyerê ya kernekî yekane veguhastina texmînê ya vegerandî, sîstema pelan û tora bi bîrê tenê, û saeta ji dest pêşvebirî peyda dike. Ew peşkeftina, temamkirina, betalkirina û vebervekirina karûbarên bûyera-dawî di heman test-loopê de dihêle, da ku rêyên zero-copy, kirîna buffer û vebervekirina rûpelan bêyî kernala rastîn carina karî bin.

## Taybetmendiyên Sereke

- Veguhastina texmînê ya kernekî yekane: hemû karûbar li ser rêza hilberînê ya heman xêzê rêzdî dibin, li gorî tohmê dawîbûna derbasî, veguhastina kurt, qelsîbûna buffer-a birêdar û dawîbûna dereng têne veguhandin.
- Tabloya slotên parçe: `PagedSlab` bi rûpelên 4KB 64 slotên kar-derbasî li xwe digire; rûpelên tevahî vala li gorî astên moving average-ê yê eksponensiyel dema vebervekirina perîodîk an ji dest serber didin; vebervekirin `gen_floor` bilind dike, dawîbûna dereng li ser slotê dubare bikaranînê nayê lûtikandin.
- Zero-copy a du-pêşve: `tcp_send_zc` pêşî dawîbûna bi `MORE` werdigire, buffer hîn jî ji alî kernalê ve tê birêvebirin, paşê `NOTIF` karê vekirandinê dixwebe û heman blokê vedidê; dema kar bê betalkirin, tokena `ManuallyDrop` xwedîtiyê di slotê de dihêle, tenê dema agahînameyê digihêje serber e.
- Backendî bi bîrê tenê: `MockFs` darê peldank û naverê pelan dihêle, `MockNet` bi byte-ring xalên torê girêdide; datagramî piştgiriya wergirtina û şandina batch, barê parçeyî û bitên agahînameya gihandina rasterast dide.
- Înjeksiyona sînyalan di rewşa bîrê de: `SignalState` bi lîsteya azad a slotan guhêdana `MockSignal` dihundirîne, `inject_signal` û `inject_signal_err` li gorî nîqaşa sînyalan ragihandin û astengiyan digirin, di navbera `await`ên li dû hev de bûyer windahî nabin, bêyî bîjeya sîstem û fermûyên atomîk.
- Saeta ji dest: `MockClock` dema sîstema karûbaran naxwîne, ji alî test-loopê ve gav bi gav pêşve diherike, her gava hilberînê bi rêkûpêk mîlîsaniyekê pêşve diherike.
- Vegerandina bi tohmê: heman tohmê `ChaosCfg` heman rêza texmînê çêdike, guherînên hejmarer û rûpelê slotan dikarin gav bi gav bên berhevkirin.

## Rêzkirinê Dosyan

| Dosya                    | Naver                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Bexşandina modulan, hemû navbera hawar ji kokê pakeyê têne bexşandin.                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` û herika rasthatinî.                       |
| `src/clock.rs`           | `MockClock` û negatîfê nanosecondê her mîlîsanîye.                                                   |
| `src/wake.rs`            | `MockWake`, tomarkirina vekirandinê ya xêza-cihê û hejmarê hilberînê.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` û lîsteya azad a slotên sînyalê.                                |
| `src/topo.rs`            | `MockTopo` û rêzkirina 12 prosesorên sabit.                                                          |
| `src/fs.rs`              | `MockFs` darê peldank a bi bîrê tenê û destê `MockFile`.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` û `MockUnboundSock`.                          |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, rêza karûbaran û carina karên asenkrone.                               |
| `examples/mock_chaos.rs` | Nîşandanê tevahî: topology, zero-copy, betalkirin, pel, buffer-a kirî, vebervekirina rûpelan û saet. |

## Bikaranîn û Navber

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

Nîşandanê tevahî ya çalakbarkirinê di [examples/mock_chaos.rs](../../examples/mock_chaos.rs) de ye.

## Navber

### Hilberîn û Platform

`MockPlatform` `Platform` dihêle: `probe_topo` `MockTopo` vedigerîne, `new_driver` hilberîn û destê vekirandinê vedigerîne; cureyên girêdayî `Topo`, `Wake` û `Driver` bi rêzê `MockTopo`, `MockWake` û `MockDriver` in.

`MockDriver` rewşa hemû test-loopê li xwe digire, tenê li ser xêza ku wê çêkiriye dikare were bikaranîn.

- `new` / `with_chaos`: li gorî `DriverCfg` hilberîna aram çêdike, an bi mîna kaosê rasterast; her du `Rc<Self>` û `MockWake` vedigerînin.
- `tick`: rêza parastî li lîsteya kar-derbasî vediguherîne û gava yekê pêşve diherîne, hejmara karûbarên dawîbûyî yên vê gavê vedigerîne.
- `advance_clock` / `now_ns`: dema simulasyonê ji dest pêşve diherîne an dixwîne.
- `chaos_stat`: mîna hejmareran vedigerîne.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: hejmara slotên kar-derbasî, hejmara rûpelên 4KB, destpêka nifşê û hejmara kumulatîf a rûpelên vebervekirî.
- `tcp_pair` / `uds_pair`: cûteyek xalên torê yên girêdayî çêdike.
- `set_direct_supported`: hilbijêrî ka vebûna bê-buffer bê qebûlkirin yan na.
- `take_wake_cnt` / `take_wake_record`: tomarkirina vekirandinê ya xêza-cihê dixwîne û sifir dike; ya duyemîn hûn çavkaniya dawî ya hilberînê ya li ser xêza xwedî ji `wake_from_core` tomarkirî jî vedigerîne.
- `Clock` dihêle: `now_ns` ber bi saeta simulasyonê ve derbas dike.
- `IoDriver` dihêle: `flush_submit` rêza parastî vediguherîne, `submit_wait` gava yekê pêşve diherîne, `reclaim_idle` rûpelên bêkar rastî vebervekişîne, `local_wake` destê vekirandinê ku nîşaneya vê loopê dide vedigerîne.
- Dema heman demê `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` û `FsDriver` dihêlin, daxwaza pelan û soketan di heman lîsteya kar-derbasî de rêzdî dike.

### Mîna Kaos û Hejmarer

`ChaosCfg` rêjeya texmînê diyar dike; qada rêjeyan dema bi rêbazên `with_*` bên danîn heta 100 tên hemberkirin.

- `seed`: tohmê herika rasthatinî ya vegerandî.
- `reorder_pct`: rêjeya derbasbûna dawîbûnê.
- `short_io_pct`: rêjeya qutbûna veguhastinê.
- `short_max_len`: hejmara mezin a byteyên veguhastina kurt.
- `enobufs_pct`: rêjeya şerpeyîya dabeşkirina buffer-a birêdar.
- `zc_notif_delay_max`: hejmara mezin a gavan ji ber agahînameya zero-copy.
- `stale_cqe_pct`: rêjeya dawîbûnên dereng bimayî.
- `reclaim_every_tick`: çend gavan carî rûpelên bêkar vebervekin, sifir tê girtin.
- `new`: mîna aram, texmînan neguhêre; `Default` wek `new(0)` ye.
- `stress`: mîna hêzdar, derbasbûn 40%, veguhastina kurt 35%, sînorê veguhastina kurt 64 byte, qelsîbûn 15%, derengîya agahînameyê 3 gav, dereng 30%, her 16 gavan vebervekirin.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: bi yekî yekî qada têkildar dagirtin.

`ChaosStat` hejmareran dihêle: `submit_cnt` hejmara peşkeftinan, `complete_cnt` hejmara dawîbûnan, `reorder_cnt` hejmara derbasbûnan, `short_io_cnt` hejmara veguhastinên kurt, `enobufs_cnt` hejmara qelsîbûnan (qelsîbûna kûp û qelsîbûna veguhandî her du tên hejmartin), `zc_more_cnt` hejmara dawîbûna destpêkê bi `MORE`, `zc_notif_cnt` hejmara dawîbûna agahînameyê, `cancel_cnt` hejmara karên kar-derbasî yên betalkirî, `orphan_drop_cnt` hejmara slotên bêserûberiyê serberdanî (slotên bêserûberiyê yên dema dawîbûnê serberdayî û xalên ne-lêwestî yên dema hilweşînê serberdayî her du tên hejmartin), `stale_cqe_injected_cnt` hejmara dawîbûnên dereng veguhandî, `stale_cqe_ignored_cnt` hejmara dawîbûnên dereng betalkirî, `reclaim_page_cnt` hejmara rûpelên vebervekirî.

`MOCK_ENOBUFS_MSG` agahînameya xebe ya dema qelsîbûna veguhandî ye; `is_enobufs` kontrol dike ka xebe ev veguhandin e yan na, şert ew e ku `OutOfMemory` be û agahîname `ENOBUFS` bigire.

### Topology

`MockTopo` 2 nûsên bîrê-ne-heman-destgirî simule dike; her nûsek 2 prosesorên performans û 2 prosesorên aramhêl hebûn, her prosesorê performansê bi 2 biraştên hyperthread, bi tevahî 12 prosesorên lojîkî.

- `new` / `with_cpu_li` / `Default`: rêzkirina bingehîn çêdike, an li gorî lîsteya prosesorên ji alî bixwîner ve hatiye dayîn çêdike.
- `reset_pin`: tomarkirina girêdana prosesorê ya xêza nûn de paşde dike.
- `Topology`: `probe` rêzkirina sabît vedigerîne, `allowed_cpu_li` lîsteya prosesoran dide, `pin_current` prosesorê niha tomarkirî dike, `pin_verify` tomarkirinê kontrol dike.

### Vekirandin

`MockWake` destê vekirandinê ya di navbera xêzan de ye, `RemoteWake` dihêle.

- `wake` / `wake_from_core`: li ser xêza xwedî hejmarer zêde dike, `wake_from_core` hûn çavkaniya hilberînê jî tomarkirî dike; li ser xêzek din her du tenê `Thread::unpark` werdigirin, tomarkirina xêza-cihê nayê guhertin.
- Vekirandinên piştî hilweşîna hilberînê nayên dubare tomarkirin; tabloya vekirandinê ya xêza-cihê nayê mamdekirin.
- `MockDriver::take_wake_record` hejmarer û çavkaniya dawî ya hilberînê dixwîne û sifir dike; `take_wake_cnt` tenê hejmarer vedigerîne, her wiha vê tomarkirinê sifir dike.

### Saet

`MockClock` saeta monoton e ku dema sîstema karûbaran naxwîne.

- `new`: li dema sifir disekine.
- `now_ns` / `tick_cnt`: nanosecondên niha û hejmara gavan êrê çalakbûyî.
- `advance` / `advance_ns`: li gorî navbêna demê an hejmara nanosecanan pêşve diherike, bi komkirina saturasyon.
- `step_tick`: hejmara nanosecan a dayî pêşve diherîne û hejmarê gavan yek zêde dike.
- `Clock::now_ns`: wekî rêbaza xwe navê wek hev e, ber heman xwendinê ve derbas dike.

### Sîstema Pelan

`MockFs` bernameya bi bîrê tenê ya li dû `FsDriver` e: kokê peldank `/` e, rêzik bi `/` û `\` tên dabeşkirin û `.` û `..` tên jêbirin, her pelê vebûyî bi destekî têkildar e, lîsteya peldank bi navî re rêz dike. `MockFile` destekî bi hejmarê ye, `Debug` dihêle.

- Dema vebûnê `direct`, `create`, `create_new` û `truncate` tên kontrolkirin; rêza dayîk divê peldank be, dubare çêkirin `AlreadyExists` vedigerîne.
- Xwendin û nivîsîn li gorî moda vebûnê destûr tên kontrolkirin; zêdekirina nivîsînê li dawiya pelê dikeve; nivîsîn pelê bi sifir fireh dike; `file_alloc` tenê qabiliyetê parastî dike; `file_set_len` dirêjahiyê rast dike.
- Karûbarên peldank çêkirin, çêkirina recursive, jêbirina pelan, jêbirina peldank vala, navandin, synchronîzekirina peldank û lîsteyê vedigire; kokê peldank nayê jêbirin an navandin, navandin nayê ku peldank di bin-darê xwe de bike.
- Rêza ne-UTF-8-a serkeftî, derbaza navbera bîrê, peldank ne-vala û rewşên din wekî `io::ErrorKind`-a têkildar tên veguhertin.

Cureyê girêdayî `File` yê `FsDriver` `MockFile` ye; rêbaz hûn `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` ya `SendFileDriver` navbera destpêkê ya dayî ji pella simulasyonê dixwîne û dike ser xala torê, hejmara rastîn a byteyan vedigerîne.

### Kûpa Buffer û Soketan

`MockBufPool` ji alî `NetDriver::buf_pool_new` ve tê çêkirin, hejmarek sabît a blokên sifirkirî dihêle.

- `total_cap` / `buf_len` / `free_cnt`: hejmara blokên tevahî, hejmara byteyan a her blok û hejmara niha ya bêkar.
- Şerpeyîya girtina blok `ENOBUFS` nîşan dide; qelsîbûna veguhandî jî ber heman xebeyê diherike.
- `MockManagedBuf` bloka kirî ye: `as_slice` pêşîya sereke ya sêwirandî dide, `cap` qabiliyeta tevahî ya blokê dide; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` û `SetLen` dihêlin; dema hilweşînê bloka kûpa vedidê.

`MockSock` destê soketa li ser hilberînê tomarkirî ye. `MockUnboundSock` destek e ku hilberîn vebûye lê hîn ji bo loopa bûyerê nehatiye dabestkirin; `sock_adopt` hilberîn û xêza xwedî kontrol dike, destên ji derve `Unsupported` nîşan didin; destên qebûlkirî lê nehiştî dema li ser xêza xwedî hilweşînê tên tomarkirin, gava pêşîn a hilberînê xalê serber dike.

Rêbazên `NetDriver` hûn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` û `sock_close`; rêbazên du yên ji soketa stdlibê girtin `Unsupported` vedigerîne.

`TcpDriver` hûn `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown` vedigire; `tcp_connect_with` pêşî girêdide paşê bufferê dişîne.

`UdpDriver` hûn `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` û `udp_send_gso` vedigire; hûn ne-blokker `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` û `try_send_gso` jî hene. Barê parçeyî bingehîn 1472 byte ye, portên demkuj ên datagramê ji 50000 dest pê dike.

`UdsDriver` hûn `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` vedigire; tabloya guhdarîkirina rêzikê piştrast dike ku heman rêzik tenê carek tê guhdarîkirin, navbêna cihî bi navbêna ne-destnîşankirî tê nîşandan.

### Sîmulasyona firehkirî ya koseyê

- `ExtChaosCfg` û `ExtChaosStat`: bi awayekî cuda qirêjiya guhêdana gotaran (`watch_overflow_pct`), nerêzkirî (`watch_reorder_pct`), têkiliya kilîdê baytî (`lock_conflict_pct`), sînorê kouta handleyên UDS (`handle_quota_cap`) û qutkirina peyama kontrolê (`cmsg_trunc_pct`) di nav de injekt dikin.
- Mîmardariya girtinê: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, girêdana hişk, girêdana nerm, kilîda rêyê, nîşana demê û xwendin û nivîsandina vektorî), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` û `TtyDriver`, hemû li ser hêza yekane bê bîjeya sîstem in û li gorî lêkolînên hişyar a Miri hevseng in.
