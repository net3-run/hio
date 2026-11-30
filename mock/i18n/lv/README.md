[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio deterministiskais haosa aizmugurējā daļa, kas vienkodola notikumu ciklam sniedz atkārtojamu kļūdu injicēšanu, tīru atmiņas failu sistēmu un tīklu, kā arī manuāli virzītu pulksteni. Tas vieno pabeigtības operāciju nosūtīšanu, pabeigšanu, atcelšanu un atgūšanu vienā un tajā pašā testēšanas ciklā, ļaujot nulle-kopijas, bufera iznomāšanas un lapu atgūšanas ceļiem atkārtoti validēt bez reāla kodola.

## Galvenās iezīmes

- Vienkodola kļūdu injicēšana: visas operācijas tiek rindātas uz viena un tā paša pavediena vadītāju, pēc sēklas tiek injicēti nesakārtoti pabeigumi, īsi pārsūtojumi, iznomātu buferu izsīkšana un aizkavēti pabeigumi.
- Lapu slotu tabula: `PagedSlab` 4 KB lapās ietver 64 in-flight slotus; pilnībā tukšās lapas tiek atlaidētas, izmantojot eksponenciāli pārvietotā vidējā līmeņa slieksni, periodiskās vai manuālās atgūšanas laikā; atgūšana pacel `gen_floor`, un aizkavētie pabeigumi nenonāk atkārtoti izmantotos slotus.
- Divu posmu nulle-kopija: `tcp_send_zc` vispirsa saņem pabeigumu ar `MORE`, buferi vēl tur kodols, tad `NOTIF` pamodina uzdevumu un atgriež to pašu bloku; ja uzdevums tiek izsvītots, `ManuallyDrop` žetons īpašumu atstāj slotā, un tas tiek atbrīvots tikai paziņojuma saņemšanas brīdī.
- Tīra atmiņa aizmugurē: `MockFs` saglabā katalogu koku un failu saturu, `MockNet` ar bajtu gredzeniem savieno plūsmas galus; datogramas atbalsta batch sūtīšanu un saņemšanu, GSO segmentāciju un eksplīta pīkšņa paziņojuma bitus.
- Signāla injicēšana atmiņas stāvoklī: `SignalState` ar lokāņu brīvā saraksta palīdzību uztur `MockSignal` novērošanu, `inject_signal` un `inject_signal_err` saskaņā ar signāla bitu karti rezistē piegādi un kļūdas, starp secīgiem `await` notikumi nezūd, nav nepieciešami sistēmas izsaukumi un atomārās komandas.
- Manuāls pulkstenis: `MockClock` nolasās operētāj sistēmas laiku, testēšanas cikls to virza pakāpeniski, vadītājs katrā solī virza par fiksēti vienu milisekundi.
- Sēklas atkārtojamība: tā pati `ChaosCfg` sēkla rada to pašu kļūdu sekvenci; skaitītājus un slotu lapu izmaiņas var pakāpeniski salīdzināt.

## Failu izkārtojums

| Fails                    | Saturs                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduļu eksporti, publiskie interfeisi tiek importēti no pakuļa saknes.                                          |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` un nejaušā plūsma.                                    |
| `src/clock.rs`           | `MockClock` un nanosekunžu konstante uz milisekundi.                                                            |
| `src/wake.rs`            | `MockWake`, pavediena lokālais pamodīšanas reģistrs un vadītāja numurs.                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` un signāla lokāņu brīvais saraksts.                                |
| `src/topo.rs`            | `MockTopo` un fiksētais 12 procesoru izkārtojums.                                                               |
| `src/fs.rs`              | `MockFs` tīra atmiņa katalogu koks un `MockFile` rokturi.                                                       |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` un `MockUnboundSock`.                                    |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operāciju rinda un dažādi asinhronie uzdevumi.                                    |
| `examples/mock_chaos.rs` | Pilns demonstrācija: topoloģija, nulle-kopija, atcelšana, faili, iznomātie buferi, lapu atgūšana un pulkstenis. |

## Lietošana un interfeisi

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

Pilnu izpildāmu demonstrāciju skatīt [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfeisi

### Vadītājs un platforma

`MockPlatform` implementē `Platform`: `probe_topo` atgriež `MockTopo`, `new_driver` atgriež vadītāju un pamodīšanas rokturi; saistītie tipi `Topo`, `Wake` un `Driver` attiecīgi ir `MockTopo`, `MockWake` un `MockDriver`.

`MockDriver` satur visu testēšanas cikla stāvokli, to var izmantot tikai pavedienā, kurā tas tika izveidots.

- `new` / `with_chaos`: ar `DriverCfg` izveido mierīgu vadītāju vai ar eksplicītu haosa konfigurāciju; abi atgriež `Rc<Self>` un `MockWake`.
- `tick`: pārsūta pagaidu rindu in-flight sarakstam un veic vienu soli, atgriež šī soļa pabeigto operāciju skaitu.
- `advance_clock` / `now_ns`: manuāli virza vai nolasās simulēto laiku.
- `chaos_stat`: iegūst skaitītāju uzņēmumu.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-flight slotu skaits, 4 KB lapu skaits, ģenerācijas līmenis un kopējais atgūto lapu skaits.
- `tcp_pair` / `uds_pair`: izveido paaru savienotu plūsmas galu.
- `set_direct_supported`: izvēlas, vai pieļaut bezbufera atvēršanu.
- `take_wake_cnt` / `take_wake_record`: nolasās un nullē lokālo pamodīšanas ierakstu; otrais papildus atgriež pēdējo reizi reģistrēto avota kodolu `wake_from_core` īpašnieka pavedienā.
- Implementē `Clock`: `now_ns` pārsūta uz simulēto pulksteni.
- Implementē `IoDriver`: `flush_submit` pārvieto pagaidu rindu, `submit_wait` veic vienu soli, `reclaim_idle` nekavējoties atgūta tukšās lapas, `local_wake` atgriež pamodīšanas rokturi, kas norāda uz šo ciklu.
- Tāpat implementē `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` un `FsDriver`, izvietojot failu un ligzdu pieprasījumus tajā pašā in-flight sarakstā.

### Haosa konfigurācija un skaitītāji

`ChaosCfg` apraksta kļūdu likmi; procentu lauki, iestatīti ar `with_*` metodēm, tiek samazināti līdz 100.

- `seed`: atkārtojamas nejaušās plūsmas sēkla.
- `reorder_pct`: nesakārtoto pabeigumu procenti.
- `short_io_pct`: saīsināto pārsūtojumu procenti.
- `short_max_len`: īsā pārsūtojuma maksimālais bajtu skaits.
- `enobufs_pct`: iznomātu buferu piešķiršanas neizdošanas procenti.
- `zc_notif_delay_max`: maksimālais aizkavēto soļu skaits pirms nulle-kopijas paziņojuma.
- `stale_cqe_pct`: aizkavētu pabeigumu atstāšanas procenti.
- `reclaim_every_tick`: cik soļos atkārtot tukšo lapu atgūšanu; nulle nozīmē izslēgts.
- `new`: mierīga konfigurācija bez kļūdu injicēšanas; `Default` ekvivalents `new(0)`.
- `stress`: augstas intensitātes konfigurācija — 40 % nesakārtotība, 35 % īsi pārsūtojumi, 64 baitu maksimālais īss pārsūtojums, 15 % izsīkšana, 3 soļu paziņojuma aizkave, 30 % aizkavētie, atgūšana ik 16 soļiem.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: paļaujas pārklāj atbilstošos laukus.

`ChaosStat` saglabā skaitītājus: `submit_cnt` nosūtīto skaits, `complete_cnt` pabeigto skaits, `reorder_cnt` nesakārtoto skaits, `short_io_cnt` īso pārsūtojumu skaits, `enobufs_cnt` izsīkšanas reizes (gan poļa izsīkšana, gan injicētā izsīkšana tiek ņemtas vērā), `zc_more_cnt` ar `MORE` sākotnējo pabeigumu skaits, `zc_notif_cnt` paziņojuma pabeigumu skaits, `cancel_cnt` in-flight uzdevumu izsvītošanas skaits, `orphan_drop_cnt` atbrīvoto bērnslotu skaits (gan pabeigšanas laikā atbrīvotie bērnsloti, gan dekompozīcijas laikā atbrīvotie neadoptētie gali tiek ņemti vērā), `stale_cqe_injected_cnt` injicēto aizkavēto pabeigumu skaits, `stale_cqe_ignored_cnt` izsvītošo aizkavēto pabeigumu skaits, `reclaim_page_cnt` atgūto lapu skaits.

`MOCK_ENOBUFS_MSG` ir kļūdas ziņa, ko nēsā injicētā izsīkšana; `is_enobufs` nosaka, vai kļūda ir šī injicēšana — nosacījums ir `OutOfMemory` un ziņa satur `ENOBUFS`.

### Topoloģija

`MockTopo` simulē 2 NUMA mezglus, katrs ar 2 veiktspējas kodoliem un 2 enerģijas efektivitātes kodoliem, katrs veiktspējas kodols ar 2 hiperšķiedra brāļiem, kopā 12 loģiskie procesori.

- `new` / `with_cpu_li` / `Default`: izveido noklusējuma izkārtojumu vai pēc aicinātāja sniegtā procesoru saraksta.
- `reset_pin`: notīra šī pavediena kodola piesaistes ierakstu.
- `Topology`: `probe` atgriež fiksētu izkārtojumu, `allowed_cpu_li` dod procesoru sarakstu, `pin_current` reģistrē aktuālo kodolu, `pin_verify` pārbauda ierakstu.

### Pamodināšana

`MockWake` ir starppavedienu pamodīšanas rokturis, kas implementē `RemoteWake`.

- `wake` / `wake_from_core`: īpašnieka pavedienā palielina skaitītāju, `wake_from_core` papildus reģistrē avota kodolu; citā pavedienā abi vienkārši sauc `Thread::unpark`, neizmanto reģistru.
- Pamodināšanas, kas ierauga pēc vadītāja iznīcināšanas, neatsāk reģistra ierakstu; pavediena lokālais reģistrs nepaliek piekārps.
- `MockDriver::take_wake_record` nolasās un nullē skaitītāju un pēdējo avota kodolu; `take_wake_cnt` atgriež tikai skaitītāju, tāpat nullē šo ierakstu.

### Pulkstenis

`MockClock` ir monots pulkstenis, kas nolasās operētāj sistēmas laiku.

- `new`: apstājas nullē.
- `now_ns` / `tick_cnt`: aktuālais nanosekunžu skaits un veikto soļu skaits.
- `advance` / `advance_ns`: virza pa laika intervālu vai nanosekunžu skaitu, piesātināta saskaitīšana.
- `step_tick`: virza par doto nanosekunžu skaitu un palielina soļu skaitu par vienu.
- `Clock::now_ns`: tāds pats nosaukums kā savā metode, pārsūta uz to pašu nolasījumu.

### Failu sistēma

`MockFs` ir `FsDriver` aizmugurējā tīra atmiņa implementācija: saknes katalogs ir `/`, ceļi tiek sadalīti ar `/` un `\` un vienkāršoti `.` un `..`, katrs atvērtais fails atbilst rokturim, kataloga saraksts tiek kārtots pēc nosaukuma. `MockFile` ir numurēts rokturis, kas implementē `Debug`.

- Atvērtāj pārbaudīt `direct`, `create`, `create_new` un `truncate`; vecāka ceļam jābūt katalogam, dublēta izveide atgriež `AlreadyExists`.
- Lasīšana un rakstīšana tiek pārbaudīta pēc atvēršanas režīma; pievienošanas rakstīšana norīt faila beigās; rakstīšana ar nullēm paplašina failu; `file_alloc` tikai rezervē kapacitāti; `file_set_len` maina garumu.
- Kataloga operācijas ietver izveidi, rekursīvu izveidi, faila dzēšanu, tukša kataloga dzēšanu, pārsaukšanu, kataloga sinhronizāciju un saraksta veidošanu; saknes katalogu nevar dzēst vai pārsaukt, pārsaukšanā nevar pārvietot katalogu savā apakškogā.
- Ceļi, kas nav derīgs UTF-8, diapazona pārsniegums adresu telpā, nen tukšs katalogs utt. tiek atbilstoši kartēti `io::ErrorKind`.

`FsDriver` saistītais tips `File` ir `MockFile`; metodes ietver `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` metodes `send_file_raw` no simulētā faila nolasās norādīto diapazonu un raksta plūsmas galā, atgriežot faktisko bajtu skaitu.

### Buferu poļ un ligzdas

`MockBufPool` tiek izveidots ar `NetDriver::buf_pool_new`, saglabā fiksētu skaitu nulles inicializētu bloku.

- `total_cap` / `buf_len` / `free_cnt`: kopējais bloku skaits, bajtu skaits uz bloku un pašreizējie brīvie.
- Bloka ņemšanas kļūme atgriež `ENOBUFS`; injicētā izsīkšana nonāk tajā pašā kļūdā.
- `MockManagedBuf` ir iznomāts bloks: `as_slice` dod inicializēto prefiksu, `cap` dod visa bloka kapacitāti, implementē `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` un `SetLen`; dekompozīcijā bloks tiek atgriezts polim.

`MockSock` ir vadītājā reģistrēta ligzda rokturis. `MockUnboundSock` ir vadītāja atvērts bet vēl neizdots notikumu ciklam rokturis; `sock_adopt` pārbauda vadītāju un īpašnieka pavedienu, sveša rokturis atgriež `Unsupported`; pieņemts bet neadoptēts rokturis tiek reģistrēts īpašnieka pavediena dekompozīcijā, vadītājs nākamajā solī atbrīvo galu.

`NetDriver` metodes ietver `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` un `sock_close`; divas no standarta bibliotēkas ligzdu pāreņķemšanas metodes atgriež `Unsupported`.

`TcpDriver` pārklāj `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`; `tcp_connect_with` vispirsa savieno, tad sūta buferi.

`UdpDriver` pārklāj `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` un `udp_send_gso`, papildus neblokējošas `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` un `try_send_gso`. Noklusējuma segmenta slodze ir 1472 baji; datagramas pagaidu porti sākas no 50000.

`UdsDriver` pārklāj `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`; ceļa ligzdošanas tabula garantē, ka tas pats ceļš var saistīties tikai vienu reizi, lokālais adresu ar nesaistītu adresu atzīmē.

### Paplašinota haosa simulācija

- `ExtChaosCfg` un `ExtChaosStat`: attiecīgi injecē direktoriju novērošanas pārpilnību (`watch_overflow_pct`), nepareizu secību (`watch_reorder_pct`), baītu slēdžu konfliktus (`lock_conflict_pct`), UDS rokturu kvotu robežu (`handle_quota_cap`) un vadības pakšu apgriešanu (`cmsg_trunc_pct`).
- Pārklāšanās līgumi: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, cietās saites, mīkšās saites, diapazona slēdzes, laika zīmogi un vektoru lasīšana-rakstīšana), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` un `TtyDriver` — visi saglabā vienkodolu režīmu bez sistēmas izsaukumiem un ir pielāgoti Miri stingrajai pārbaudei.
