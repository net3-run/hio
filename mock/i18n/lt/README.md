[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio – deterministinis chaos galinė sistema, vieno branduolio įvykių ciklui siūlanti pakartojamą gedimų injekciją, grynamečio failų sistemą ir tinklą bei rankiniu būdu varomą laikrodį. Ji užbaigimo tipo operacijų pateikimą, užbaigimą, atšaukimą ir atkūrimą išdėsto tame pačiame testo cikle, kad nulinio kopijavimo, buferių paskolų ir puslapių atkūrimo takai galėtų būti pakartotinai patikrinti be tikrojo branduolio.

## Pagrindinės savybės

- Vieno branduolio gedimų injekcija: visos operacijos toje pačioje gijoje variklyje tvarkomos eilėje, pagal sėją injekuojamas sutrikdytos tvarkos užbaigimas, trumpi perdavimai, pavaldžių buferių išnaudojimas ir vėluojantys užbaigimai.
- Puslapiuojama slotelių lentelė: `PagedSlab` 4 KB puslapyje talpina 64 veikiamuosius slotelius; pilnai tuščius puslapius, pasiekus eksponentinio slenkamojo vidurkio vandens lygį, išleidžiama cikliame arba rankiniame atkūrimo metu; atkūrimas pakelia `gen_floor`, vėluojantys užbaigimai nepateikia į persinaudotus slotelius.
- Dviejų etapų nulinis kopijavimas: `tcp_send_zc` pirmiausia gauna su `MORE` pažymėtą užbaigimą, buferis vis dar laikomas branduolio, tada `NOTIF` pažadina užduotį ir grąžina tą patį bloką; kai užduotis paleidžiama, `ManuallyDrop` žetonas savininką palieka slotelyje, ir jis paleidžiamas tik gavus pranešimą.
- Grynamečio galinė sistema: `MockFs` saugo katalogų medį ir failų turinį, `MockNet` srautinius galus sujungia bajtų žiedais; datagramos palaiko grupinį siuntimą ir gavimą, segmentavimo išlaikymą bei eksplizityvaus sutankinimo pranešimo bitus.
- Atmintinio lygio signalo injektavimas: `SignalState` su laisvų slotų sąrašu palaiko `MockSignal` stebėjimą, o `inject_signal` ir `inject_signal_err` pagal signalo bitų paveikslėlį laikina siuntimą ir klaidas; tarp nuolatinių `await` įvykiai neprarandami, todėl sistemos kvietimų ir atominių instrukcij nereikia.
- Rankinis laikrodis: `MockClock` neskaito operacinės sistemos laiko, jį varo testo ciklas žingsniais, kiekvienas žingsnis prideda fiksuotą milisekundę.
- Pakartojama sėja: ta pati `ChaosCfg` sėja sukuria tą pačią gedimų sekvenciją, skaitiklių ir slotelių puslapių pokyčius galima palyginti žingsnis po žingsnio.

## Failų išdėstymas

| Failas                   | Turinys                                                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulių eksportas, viešos sąsajos importuojamos iš pakuotės šaknies.                                                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ir atsitiktinė srovė.                                                            |
| `src/clock.rs`           | `MockClock` ir milisekundes išreiškta nanosekundžių konstanta.                                                                             |
| `src/wake.rs`            | `MockWake`, gijos lokalias žadėjimo registras ir variklio numeris.                                                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` ir signalo slotų laisvas sąrašas.                                |
| `src/topo.rs`            | `MockTopo` ir fiksuota 12 procesorių išdėstymo topologija.                                                                                 |
| `src/fs.rs`              | `MockFs` grynamečio katalogų medis ir `MockFile` rankenėlės.                                                                               |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ir `MockUnboundSock`.                                                               |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operacijų eilė ir įvairios asinchroninės užduotys.                                                           |
| `examples/mock_chaos.rs` | Pilnas demonstracinis pavyzdys: topologija, nulinis kopijavimas, atšaukimas, failai, paskolinti buferiai, puslapių atkūrimas ir laikrodis. |

## Naudojimas ir sąsaja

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

Pilną paleidžiamą demonstraciją žr. [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Sąsaja

### Variklis ir platforma

`MockPlatform` įgyvendina `Platform`: `probe_topo` grąžina `MockTopo`, `new_driver` grąžina variklį ir žadėjimo rankenėlę; susietieji tipai `Topo`, `Wake` ir `Driver` yra atitinkamai `MockTopo`, `MockWake` ir `MockDriver`.

`MockDriver` laiko visą testo ciklo būseną, gali būti naudojama tik toje gijoje, kurioje buvo sukurta.

- `new` / `with_chaos`: pagal `DriverCfg` sukurta rami variklio konfigūracija arba su eksplizitine chaos konfigūracija; abu grąžina `Rc<Self>` ir `MockWake`.
- `tick`: perkelia laikinąją eilę į veikiamųjų sąrašą ir sužengia vienu žingsniu, grąžina šiame žingsnyje užbaigto operacijų skaičių.
- `advance_clock` / `now_ns`: rankiniu būdu pastumti arba perskaityti simuliacijos laiką.
- `chaos_stat`: gauti skaitiklių snapą.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: veikiamųjų slotelių skaičius, 4 KB puslapių skaičius, kartos pradžia ir kumuliatyvus atkurtų puslapių skaičius.
- `tcp_pair` / `uds_pair`: sukurti porą sujungtų srautinių galų.
- `set_direct_supported`: pasirinkti, ar priimti buferiu neturinčią atvėrimą.
- `take_wake_cnt` / `take_wake_record`: perskaityti ir nulinti vietinį žadėjimo registrą; antrasis taip pat grąžina paskutinį savininko gijoje per `wake_from_core` registruotą šaltinio branduolį.
- Įgyvendina `Clock`: `now_ns` nukreipia į simuliacijos laikrodį.
- Įgyvendina `IoDriver`: `flush_submit` perkeldžia laikinąją eilę, `submit_wait` sužengia vienu žingsniu, `reclaim_idle` iškart atkūrimo laisvus puslapius, `local_wake` grąžina šiam ciklo žadėjimo rankenėlę.
- Taip pat įgyvendina `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ir `FsDriver`, failų ir lizdų prašymus įdeda į tą patį veikiamųjų sąrašą.

### Chaos konfigūracija ir skaitikliai

`ChaosCfg` apibūdina gedimų dažnį; procentiniai laukai nustatomi per `with_*` metodus ir apkarponami iki 100.

- `seed`: pakartojamos atsitiktinės srovės sėja.
- `reorder_pct`: sutrikdytos tvarkos užbaigimų procentas.
- `short_io_pct`: supaprastintų perdavimų procentas.
- `short_max_len`: trumpo perdavimo didžiausias bajtų skaičius.
- `enobufs_pct`: pavaldžių buferių priskyrimo nepaklusio procentas.
- `zc_notif_delay_max`: nulinio kopijavimo pranešimo didžiausias užlaikymo žingsnių skaičius.
- `stale_cqe_pct`: paliekamų vėluojančių užbaigimų procentas.
- `reclaim_every_tick`: kiek žingsnių atkūrimo laisvus puslapius, nulis reiškia išjungti.
- `new`: rami konfigūracija, gedimų neinjekuoja; `Default` ekvivalentu `new(0)`.
- `stress`: didelio intensyvo konfigūracija – 40 % sutrikdyta tvarka, 35 % trumpi perdavimai, 64 bajtų trumpo perdavimo viršijimas, 15 % išnaudojimas, 3 žingsnių pranešimo užlaikymas, 30 % vėluojantys, atkūrimas kas 16 žingsnių.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: atskirai persvarsto atitinkamus laukus.

`ChaosStat` saugo skaitiklius: `submit_cnt` pateikimų skaičius, `complete_cnt` užbaigimų skaičius, `reorder_cnt` sutrikdytos tvarkos skaičius, `short_io_cnt` trumpų perdavimų skaičius, `enobufs_cnt` išnaudojimų skaičius (ir baseino, ir injekuoto išnaudojimo įskaičiuota), `zc_more_cnt` su `MORE` pažymėtų pirmųjų užbaigimų skaičius, `zc_notif_cnt` pranešimo užbaigimų skaičius, `cancel_cnt` veikiamų užduočių paleidimų skaičius, `orphan_drop_cnt` išleistų našta slotelių skaičius (užbaigimo metu išleistų našta slotelių ir dekonstravimo metu išleistų nepriimtų galų įskaičiuota), `stale_cqe_injected_cnt` injekuotų vėluojančių užbaigimų skaičius, `stale_cqe_ignored_cnt` paleistų vėluojančių užbaigimų skaičius, `reclaim_page_cnt` atkurtų puslapių skaičius.

`MOCK_ENOBUFS_MSG` yra injekuoto išnaudojimo klydimo žinutė; `is_enobufs` patikrina, ar klydis yra šis injektas, sąlyga – `OutOfMemory` ir žinutėje yra `ENOBUFS`.

### Topologija

`MockTopo` simuliuoja 2 ne vieningo atminties prieigos mazgus, kiekvienas mazgas turi 2 našumo branduolius ir 2 energijos efektyvumo branduolius, kiekvienas našumo branduolys turi 2 supergijų bičus, iš viso 12 loginių procesorių.

- `new` / `with_cpu_li` / `Default`: sukonstruojama numatytoji išdėstymo topologija arba pagal kviečiantį pateiktą procesorių sąrašą.
- `reset_pin`: išvaloma esamos gijos branduolio rišimo registras.
- `Topology`: `probe` grąžina fiksuotą išdėstymo topologiją, `allowed_cpu_li` pateikia procesorių sąrašą, `pin_current` užregistruoja esamą procesorių, `pin_verify` patikrina registrą.

### Žadėjimas

`MockWake` yra tarp gijų žadėjimo rankenėlė, įgyvendina `RemoteWake`.

- `wake` / `wake_from_core`: savininko gijoje prideda skaitiklį, `wake_from_core` taip pat užregistruoja šaltinio branduolį; kitoje gijoje abu tik paskambina `Thread::unpark`, registrą nepakeičia.
- Po variklio panaikinimo atvykę žadėjimai neatsistato registrą, gijos lokalias registras nelieka.
- `MockDriver::take_wake_record` perskaito ir nulinu skaitiklį bei paskutinį šaltinio branduolį; `take_wake_cnt` grąžina tik skaitiklį, taip pat nulinu šį registrą.

### Laikrodis

`MockClock` yra monotoniškas laikrodis, neskaitantis operacinės sistemos laiko.

- `new`: sustingsta ties nuliniu laiku.
- `now_ns` / `tick_cnt`: esamų nanosekundžių skaičius ir atliktų žingsnių skaičius.
- `advance` / `advance_ns`: pastumti pagal laiko intervalą arba nanosekundžių skaičių, prisotintoji sudėtis.
- `step_tick`: pastumti nurodytą nanosekundžių skaičių ir prideda vieną žingsnį.
- `Clock::now_ns`: tokiu pat pavadinimu kaip ir intrinis metodas, nukreipia į tą pačią skaitymą.

### Failų sistema

`MockFs` yra `FsDriver` už galą stovinti grynamečio įgyvendinimas: šaknis yra `/`, keliai dalijami pagal `/` ir `\` ir panaikinami `.` ir `..`, kiekvienas atidarytas failas atitinka rankenėlę, katalogų sąrašas rūšiuojamas pagal pavadinimą. `MockFile` yra numeruota rankenėlė, įgyvendina `Debug`.

- Atidarant patikrinama `direct`, `create`, `create_new` ir `truncate`; viršutinis kelias turi būti katalogas, pakartotinis sukūrimas grąžina `AlreadyExists`.
- Skaitymas ir rašymas tikrinamas pagal atidarymo režimo teises; pridėjimo rašymas atliekamas failo gale; rašymas nulių plečia failą; `file_alloc` tik rezervuoja talpą; `file_set_len` keičia ilgį.
- Katalogų operacijos apima sukūrimą, rekursyvų sukūrimą, failo šalinimą, tuščio katalogo šalinimą, pavadinimo keitimą, katalogo sinchronizavimą ir sąrašo gavimą; šaknies katalogo šalinti ar pervadinti negalima, pavadinimo keitimas negali perkelti katalogo į savo pačios pa medį.
- Jei kelias nėra legalus UTF-8, diapazonas peržengia adresų erdvę, katalogas netuščias – atitinkamai atvaizduojami `io::ErrorKind`.

`FsDriver` susietas tipas `File` yra `MockFile`, metodai: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, bei `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` `send_file_raw` iš simuliuoto failo perskaito nurodytą diapazoną ir įrašo į srautinį galą, grąžina faktinį bajtų skaičių.

### Buferių baseinas ir lizdai

`MockBufPool` sukuriamas per `NetDriver::buf_pool_new`, saugo fiksuotą skaičių nulinio iniciavimo blokų.

- `total_cap` / `buf_len` / `free_cnt`: blokų bendras skaičius, blokų bajtų skaičius ir dabartinių laisvųjų skaičius.
- Blokų ėmimo nepaklusimas praneša `ENOBUFS`, injektuotas išnaudojimas taip pat veda į tą patį klydį.
- `MockManagedBuf` yra paskolintas blokas: `as_slice` pateikia inicializuotą priešakį, `cap` pateikia viso bloko talpą, įgyvendina `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ir `SetLen`; dekonstruodama grąžina bloką į baseiną.

`MockSock` yra variklyje registruota lizdo rankenėlė. `MockUnboundSock` yra variklio atidaryta, bet dar neperduota įvykių ciklo rankenėlė; `sock_adopt` patikrina variklį ir savininko giją, svetimą rankenėlę praneša `Unsupported`; priimta, bet nepriimta rankenėlė savininko gijoje dekonstruojama registruojama, kitame variklio žingsnyje galas paleidžiama.

`NetDriver` metodai: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ir `sock_close`; du iš standartinės bibliotekos lizdų perėmimo metodai grąžina `Unsupported`.

`TcpDriver` apima `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`; `tcp_connect_with` pirmiausia jungiasi, tada siunčia buferį.

`UdpDriver` apima `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ir `udp_send_gso`, taip pat neblokuojamus `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ir `try_send_gso`. Numatytas segmentų naulinis yra 1472 bajtai, datagramos laikinosios prievados priskiriamos nuo 50000.

`UdsDriver` apima `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`; kelio priėmimo lentelė užtikrina, kad tas pats kelias gali būti prijungtas tik kartą, vietinis adresas naudojamas nepriekštas adresas.

### Išplėstinis chaoso simulavimas

- `ExtChaosCfg` ir `ExtChaosStat`: atskirai injekuoja katalogo stebėjimo perteklį (`watch_overflow_pct`), tvarkos sutrikdymą (`watch_reorder_pct`), bytų blokavimo konfliktą (`lock_conflict_pct`), UDS įrankio kvotos maximumą (`handle_quota_cap`) ir valdymo žinuties přerovny (`cmsg_trunc_pct`).
- Koveruojantys kontraktai: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, kietų jungčių, minkštų jungčių, rėmų blokavimo, laiko žymės ir vektorų skaitymo bei rašymo), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ir `TtyDriver`, visi išlaiko vieno branduolio būklę be sistemos kvietimų ir yra pritaikyti griežtoms Miri patikroms.
