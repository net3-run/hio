[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend kaotik i determinizuar i hio-s, që furnizon ciklin e ngjarjeve me bërthamë të vetme me injektim ripërsëritshëm të dështimeve, sisteme skedarish të pura në memorie dhe rrjete, si edhe orë të avancuar manualisht. Vendos dërgimin, përfundimin, anulimin dhe rimëkthimin e operacioneve me përfundim në të njëjtin cikël testi, duke e bërë të mundur që rrugët e kopjimit të zer, qirasimit të buferit dhe rimëkthimit të faqeve të verifikohen përsëritshëm pa bërthamë reale.

## Karakteristika kryesore

- Injektim dështimesh me bërthamë të vetme: të gjitha operacionet renditen në drivernë e të njëjtit skedar dhe, sipas farës, injektohen përfundime jashtë rendit, transferime të shkurtra, konsumim i plotë i buferit të menaxhuar dhe përfundime të vonuara.
- Tabelë slotesh me faqe: `PagedSlab` mbant 64 slotet e në lëvizje në faqe me 4KB; faqet e plota bosh çlirohen te rimëkthimi periodik ose manual, sipas nivelit të mesatares me lëvizje eksponenciale; rimëkthimi ngre `gen_floor` dhe përfundimet e vonuara nuk godasin slotet e ripërdorura.
- Kopjim i zer në dy faza: `tcp_send_zc` fillimisht merr një përfundim me `MORE`, buferi ende mbahet nga bërthama, pastaj `NOTIF` e zgjon detyrën dhe i kthen të njëjtin; kur detyra hiqet, token-i `ManuallyDrop` mban pronësinë në slot dhe çlirimi ndodh vetëm kur mbërrin njoftimi.
- Backend i pur në memorie: `MockFs` ruan pemën e drejtories dhe përmbajtjen e skedarëve, `MockNet` lidh përfundimet e rrjedhës me një unazë bajtesh; datagramet mbështesin dërgim/marrje me vëllim, ngarkim segmentesh dhe bitin e njoftimit eksplicit të konxhestionit.
- Injeksion i sinjalëve në memorie: `SignalState` përdor një listë të lirë slotash për mirëmbajtjen e vëzhgimit të `MockSignal`, `inject_signal` dhe `inject_signal_err` lëvishin dorëzimin dhe dështimet sipas bitmaps të sinjalëve, pa humbje eventesh ndërmjet `await` të vazhdueshëm, pa nevojë për thirrje sisteme dhe urdhër atomike.
- Orë manuale: `MockClock` nuk lexon kohën e sistemit operativ; cikli testi e avancon hap pas hapi, dhe drivi i çdo hapi përparon fiks një milisekondë.
- Riprodhueshmëri me farë: e njëjta farë e `ChaosCfg` gjeneron të njëjtën sekuencë dështimesh; numëruesit dhe ndryshimet e slot-faqeve mund të krahasohen hap pas hapi.

## Rrjedhja e skedarëve

| Skedar                   | Përmbajtje                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Eksportimi i moduleve; të gjitha interfaced publike importohen nga rrënja e paketës.                        |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` dhe rrjedhja e rastësishme.                       |
| `src/clock.rs`           | `MockClock` dhe konstantat e nanosekondave për milisekondë.                                                 |
| `src/wake.rs`            | `MockWake`, regjistrimi i zgjimit i lokal në skedar dhe numërimi i drivereve.                               |
| `src/signal.rs`          | `SignalState`, `MockSignal` dhe lista e lirë e slotave të sinjalëve.                                |
| `src/topo.rs`            | `MockTopo` dhe radhitja e fiksuar me 12 procesorë.                                                          |
| `src/fs.rs`              | `MockFs` me pemë të pur në memorie dhe dorë `MockFile`.                                                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` dhe `MockUnboundSock`.                               |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, radha e operacioneve dhe llojet e detyrave asinkrone.                         |
| `examples/mock_chaos.rs` | Demonstrim i plotë: topologji, kopjim i zer, anulim, skedarë, buferë të qirasuar, rimëkthim faqesh dhe orë. |

## Përdorimi dhe interfaced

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

Demonstrim i plotë i ekzekutueshëm: shiko [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfaced

### Drivere dhe platforma

`MockPlatform` implementon `Platform`: `probe_topo` kthen `MockTopo`, `new_driver` kthen drivernë dhe dorën e zgjimit; tipat e asociuar `Topo`, `Wake` dhe `Driver` janë përkatësisht `MockTopo`, `MockWake` dhe `MockDriver`.

`MockDriver` mban gjendjen e tërë ciklit testi dhe mund të përdoret vetëm në skedarin që e krijoi.

- `new` / `with_chaos`: krijon një driver të qetë sipas `DriverCfg`, ose me konfigurim kaotik eksplicit; të dyja kthejnë `Rc<Self>` dhe `MockWake`.
- `tick`: e dërgon radhën e fazuar në listën e në lëvizje dhe përparon një hap; kthen numrin e operacioneve të përfunduara në këtë hap.
- `advance_clock` / `now_ns`: avancim manual ose lexim i kohës së simuluar.
- `chaos_stat`: merr pamjen e numëruesve.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: numri i sloteshve në lëvizje, numri i faqeve 4KB, fillimi i brezit dhe numri kumulativ i faqeve të rimëkthyera.
- `tcp_pair` / `uds_pair`: krijon një çift përfundimesh të lidhura të rrjedhës.
- `set_direct_supported`: zgjedh të pranohet hapja pa bufer.
- `take_wake_cnt` / `take_wake_record`: lexon dhe zeriston regjistrin e zgjimit lokal; e dyta kthen gjithashtu bërthamën burimore më të fundit të regjistruar përmes `wake_from_core` në skedarin pronar.
- Implementon `Clock`: `now_ns` transferohet te ora e simuluar.
- Implementon `IoDriver`: `flush_submit` zhvendos radhën e fazuar, `submit_wait` përparon një hap, `reclaim_idle` rimëkthen menjëherë faqet inaktive, `local_wake` kthen dorën e zgjimit që tregon te ky cikël.
- Implementon gjithashtu `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` dhe `FsDriver`, duke i renditur kërkesat e skedarëve dhe soketeve në të njëjtën listë të në lëvizje.

### Konfigurim kaotik dhe numërues

`ChaosCfg` përshkruan normat e dështimeve; fushat e përqindjeve presin deri në 100 kur vendosen me metodat `with_*`.

- `seed`: farë e rrjedhjes së riprodhueshme.
- `reorder_pct`: përqindja e përfundimeve jashtë rendit.
- `short_io_pct`: përqindja e transferimeve të trunuar.
- `short_max_len`: numri maksimal i bajteve për transferime të shkurtra.
- `enobufs_pct`: përqindja e dështimeve të alokimit të buferit të menaxhuar.
- `zc_notif_delay_max`: numri maksimal i hapeve vonesë para njoftimit të kopjimit të zer.
- `stale_cqe_pct`: përqindja që lë përfundime të vonuara.
- `reclaim_every_tick`: çdo sa hape rimëkthohen faqet inaktive; zero do të thotë e çaktivuar.
- `new`: konfigurim i qetë, pa injektim dështimesh; `Default` është ekuivalente me `new(0)`.
- `stress`: konfigurim me stres të lartë, 40% rrifillim, 35% transferim i shkurtër, kufi 64 bajte, konsumim i plotë 15%, vonesë njoftimi 3 hape, përfundime të vonuara 30%, rimëkthim çdo 16 hape.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: mbërzotim fushë për fushë.

`ChaosStat` mban numëruesit: `submit_cnt` numri i dërgimeve, `complete_cnt` numri i përfundimeve, `reorder_cnt` numri i rrifillimeve, `short_io_cnt` numri i transferimeve të shkurtra, `enobufs_cnt` numri i konsumimeve të plotë (duke përfshirë si konsumimin e pushtetit ashtu edhe atë të injektuar), `zc_more_cnt` numri i përfundimeve të para me `MORE`, `zc_notif_cnt` numri i përfundimeve të njoftimit, `cancel_cnt` numri i detyrave të anuluar në lëvizje, `orphan_drop_cnt` numri i slotesh të braktisura të çliruar (duke përfshirë si slotet e braktisura të çliruar te përfundimi, ashtu edhe përfundimet e paadoptuara të çliruar te anihilimi), `stale_cqe_injected_cnt` numri i përfundimeve të vonuara të injektuara, `stale_cqe_ignored_cnt` numri i përfundimeve të vonuara të hequra, `reclaim_page_cnt` numri i faqeve të rimëkthyera.

`MOCK_ENOBUFS_MSG` është mesazhi i gabimit i mbajtur te injektimi i konsumimit; `is_enobufs` vlerëson nëse gabimi është ky injektim, me kusht se është `OutOfMemory` dhe mesazhi përmban `ENOBUFS`.

### Topologjia

`MockTopo` simulon 2 nyje qasjeje të pambarabartë në memorie (NUMA), çdo nyje ka 2 bërthama performançe dhe 2 bërthama efikasieje energjie, çdo bërthamë performançe ka 2 vëllëra hyperthreading, gjithsej 12 procesorë logjikë.

- `new` / `with_cpu_li` / `Default`: ndërtim i radhitjes së parazgjedhjes ose sipas listës së procesorëve të dhënë nga thirrësi.
- `reset_pin`: pastron regjistrin e ngjitjes të skedares aktuale.
- `Topology`: `probe` kthen radhitjen e fiksuar, `allowed_cpu_li` jep listën e procesorëve, `pin_current` regjistron procesorin aktual, `pin_verify` verifikon regjistrin.

### Zgjimi

`MockWake` është dorë zgjimi midis skedarëve, implementon `RemoteWake`.

- `wake` / `wake_from_core`: rrit numëruesin në skedarin pronar; `wake_from_core` regjistron gjithashtu bërthamën burimore; në skedarë të tjerë, të dyja thërrasin vetëm `Thread::unpark` dhe nuk ndryshojnë tabelën e regjistrit.
- Zgjimimet që mbërrijnë pas anihilimit të drivereve nuk rikrijnë të regjistruar, tabela e regjistrimit e lokale në skedar nuk mbesin të ngjitura.
- `MockDriver::take_wake_record` lexon dhe zeriston numëruesin dhe bërthamën burimore më të fundit; `take_wake_cnt` kthen vetëm numëruesin, poashtu zeriston atë regjistrim.

### Ora

`MockClock` është orë monotone që nuk lexon kohën e sistemit operativ.

- `new`: e ndaluar në kohën zero.
- `now_ns` / `tick_cnt`: numri aktual i nanosekondave dhe numri i hapeve të ekzekutuara.
- `advance` / `advance_ns`: avancim sipas intervalit kohor ose numrit të nanosekondave, me mbledhje me saturim.
- `step_tick`: avancon numrin e dhënë nanosekondash dhe rrit numrin e hapeve për një.
- `Clock::now_ns`: emër i njëjtë me metodën natyrore, transferohet te e njëjta lexim.

### Sistemi i skedarëve

`MockFs` është implementim i pur në memorie pas `FsDriver`: drejtoria rrënjë është `/`, rrugët ndahen me `/` dhe `\` dhe zgjidhen `.` dhe `..`, çdo skedar i hapur korrespondon me një dorë, listimi i drejtories renditet sipas emrit. `MockFile` është dorë e numeruar, implementon `Debug`.

- Te hapja kontrollohen `direct`, `create`, `create_new` dhe `truncate`; rruga prind duhet të jetë drejtori, krijimi i ripërsëritur kthen `AlreadyExists`.
- Leximi/shkrimi kontrollojnë permissionet sipas modelit të hapjes; shkruarja në shtim bie në fund të skedares; shkrimet e zgjasin skedarin me zer; `file_alloc` vetëm ruan kapacitetin; `file_set_len` rregullon gjatësinë.
- Operacionet e drejtories përfshijnë krijim, krijim rekursiv, fshirje skedari, fshirje drejtorieje bosh, ndërrim emri, sinkronizim drejtorieje dhe listim; drejtoria rrënjë nuk mund të fshihet ose të ndërrohet emri, ndërrimi i emrit nuk mund të zhendë drejtoren nën pemën e vet.
- Rrugat e paligjshme UTF-8, intervali që depashton hapësirën e adresave, drejtoria jo-bosh dhe raste të tjera iu mprehin `io::ErrorKind` përkatës.

Tipi i asociuar `File` i `FsDriver` është `MockFile`; metodat përfshijnë `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` i `SendFileDriver` lexon intervalin e dhënë nga skedari i simuluar dhe e shkruan te përfundimi i rrjedhës, kthen numrin real të bajteve.

### Pushteti i buferit dhe soketet

`MockBufPool` krijohet nga `NetDriver::buf_pool_new`, mban numër fiks copësh inicializuar me zer.

- `total_cap` / `buf_len` / `free_cnt`: numri total i copëve, numri i bajteve për copë dhe numri aktual i lira.
- Dështimi për t'iu marrë copë raporton `ENOBUFS`; injektimi i konsumimit të plotë ndjek të njëjtin gabim.
- `MockManagedBuf` është copë e qirasuar: `as_slice` jep prefiksin e inicializuar, `cap` jep kapacitetin e copës, implementon `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` dhe `SetLen`; te anihilimi copën i kthen pushtetit.

`MockSock` është dorë soketi e regjistruar te drivi. `MockUnboundSock` është dorë e hapur nga drivi por ende e palidhur me ciklin e ngjarjeve; `sock_adopt` verifikon drivernë dhe skedarin pronar, dorë e huaj raporton `Unsupported`; dorët e pranuar por paadoptuara regjistrohen te anihilimi në skedarin pronar, drivi i çliron përfundimin në hapin e mëvonshëm.

Metodat e `NetDriver` janë `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` dhe `sock_close`; dy metodat që marrin mbarëveshje nga soketet e bibliotekës standarde kthejnë `Unsupported`.

`TcpDriver` mbulon `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`; `tcp_connect_with` fillimisht lidh, pastaj dërgon buferin.

`UdpDriver` mbulon `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` dhe `udp_send_gso`, si dhe jo-blokuar `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` dhe `try_send_gso`. Ngarkesa e parazgjedhjes së segmenteve është 1472 bajte; portet e përkohshme të datagramave alokohen duke filluar nga 50000.

`UdsDriver` mbulon `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`; tabela e prapë-përmbylljes së rrugëve garanton që e njëjta rrugë mund të lidhet vetëm njëherë, adresa lokale shprehet me adresë të pacaktuar.

### Simulim i zgjeruar i kaosit

- `ExtChaosCfg` dhe `ExtChaosStat`: injektojnë përkatësisht mbarëngjitjen e vëzhgimit të katalogjeve (`watch_overflow_pct`), rrjedhjen e çrregullt (`watch_reorder_pct`), konfliktet e bllokimeve të byte-ve (`lock_conflict_pct`), kufirin e kotës për dorezat UDS (`handle_quota_cap`) dhe prerjen e mesazheve të kontrollit (`cmsg_trunc_pct`).
- Kontraktet e mbulesës: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, lidhje të ngurta, lidhje të buta, bllokim i gamës, tregues kohor dhe lexim-shkrim vektorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` dhe `TtyDriver`, të gjitha ruajnë një bërës të vetëm pa thirrje sisteme dhe janë të përshtatura për kontrolle të rrepta Miri.
