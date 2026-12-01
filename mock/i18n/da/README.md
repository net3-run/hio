[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hios deterministiske chaos-bagende, der for single-core-hændelsesløkken stiller reproducerbar fejlindsprøjtning, rene in-memory-filsystemer og netværk samt et manuelt fremadvendt ur til rådighed. Det samler indsendelse, fuldendelse, annullering og rekvirering af fuldfølsesbaserede operationer i én testløkke, så stier som zero-copy, bufferudlån og sidegenindvinding kan verificeres gentagne gange uden et reelt kernelsystem.

## Kernesegenskaber

- Single-core-fejlindsprøjtning: Alle operationer køes på driveren i samme tråd, hvor ud fra frøen indsprøjtes uordenlige fuldendelser, korte overføringer, udtømte forvaltede buffere og forsinkede fuldendelser.
- Sideslot-tabel: `PagedSlab` rummer 64 i gang-vejende slots i 4KB-sider; fuldt tomme sider frigives ved periodisk eller manuel rekvirering baseret på eksponentiel glidende gennemsnit-vandstand; rekvirering hæver `gen_floor`, så forsinkede fuldendelser ikke rammer genbrugte slots.
- To-fasets zero-copy: `tcp_send_zc` modtager først en fuldendelse med `MORE`, bufferen holdes stadig af kernen, derefter vågner `NOTIF` opgaaven og overdrager den samme blok tilbage; når opgaven smides ud, lader `ManuallyDrop`-tokenet ejendomsretten ligge i slotet, og bufferen frigives først, når notifikationen ankommer.
- Rent in-memory-bagende: `MockFs` gemmer katalogtræer og filindhold, `MockNet` forbinder strømpunkter med bytekredse, datagrammer understøtter batchsend- og -modtag, segmentoffload samt eksplisite拥塞notifikationsbit.
- Signalinjektion i hukommelse: `SignalState` vedligeholder `MockSignal`-overvågning via en fri slotliste, `inject_signal` og `inject_signal_err` låser og leverer signaler samt fejl efter signalmasken, ingen hændelser tabes mellem på hinanden følgende `await`, uden systemskald eller atomære instruktioner.
- Manuelt ur: `MockClock` læser ikke operativsystemets tid, men avanceres trinvis af testløkken; driveren fremadvendes fast én millisekond pr. skridt.
- Reproducerbart frø: Samme `ChaosCfg`-frø producerer samme fejlsekvens, så tæller- og slot-sidesvariationer kan sammenlignes skridt for skridt.

## Filopbygning

| Fil                      | Indhold                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modul-eksport; alle offentlige grænseflader importeres fra pakkeroden.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` og tilfældig strøm.                          |
| `src/clock.rs`           | `MockClock` og nanosekondkonstanten pr. millisekond.                                                   |
| `src/wake.rs`            | `MockWake`, trådspecifik wake-registrering og driver-nummer.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` og fri signall-slotliste.                                |
| `src/topo.rs`            | `MockTopo` og den faste 12-processtor-lægge.                                                           |
| `src/fs.rs`              | `MockFs` rene in-memory-katalogtræ og `MockFile`-håndtagsbeskrivelse.                                  |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.                           |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operationskøer og diverse asynkrone opgaver.                             |
| `examples/mock_chaos.rs` | Fuld demonstration: topologi, zero-copy, annullering, filer, udlånte buffere, sidegenindvinding og ur. |

## Brug og grænseflader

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

Se den fulde kørbare demonstration i [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Grænseflader

### Driver og platform

`MockPlatform` implementerer `Platform`: `probe_topo` returnerer `MockTopo`, `new_driver` returnerer driver og wake-håndtagsbeskrivelse; de tilknyttede typer `Topo`, `Wake` og `Driver` er henholdsvis `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` bærer hele testløkkens tilstand og kan kun bruges i den tråd, der skabte den.

- `new` / `with_chaos`: Opretter en rolig driver efter `DriverCfg` eller med eksplicit chaos-konfiguration; begge returnerer `Rc<Self>` og `MockWake`.
- `tick`: Flytter den afventende kø over til i gang-listen og advancerer ét skridt; returnerer antallet af operationer fuldført i dette skridt.
- `advance_clock` / `now_ns`: Manuelt fremadvending eller læsning af simuleret tid.
- `chaos_stat`: Henter et øjebliksbillede af tællerne.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Antal i gang-vejende slots, antal 4KB-sider, generationsgulv og kumulativt antal rekvirerede sider.
- `tcp_pair` / `uds_pair`: Opretter et par forbundne strømpunkter.
- `set_direct_supported`: Vælger, om ubuffrede åbninger accepteres.
- `take_wake_cnt` / `take_wake_record`: Læser og nulstiller det lokale wake-registrering; den sidstnævnte returnerer også sidst pågældende kildekern fra `wake_from_core` i ejertråden.
- Implementerer `Clock`: `now_ns` videresendes til det simulerede ur.
- Implementerer `IoDriver`: `flush_submit` flytter den afventende kø, `submit_wait` advancerer ét skridt, `reclaim_idle` rekvirerer ledige sider øjeblikkeligt, `local_wake` returnerer et wake-håndtagsbeskrivelse rettet mod denne løkke.
- Implementerer desuden `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver`, så fil- og sokleforespørgsler køes i den samme i gang-liste.

### Chaos-konfiguration og tællere

`ChaosCfg` beskriver fejlprocent; procentfelter beskåret til 100 ved indstilling via `with_*`-metoder.

- `seed`: Frøen til den reproducerbare tilfældige strøm.
- `reorder_pct`: Procentdel af fuldendelser med forstyrringsrækkefølge.
- `short_io_pct`: Procentdel af overføringer, der bliver beskåret.
- `short_max_len`: Maksimum antal bytes for korte overføringer.
- `enobufs_pct`: Procentdel af forvaltet buffer-allokeringsfejl.
- `zc_notif_delay_max`: Maksimum antal taktslag forsinkelse før zero-copy-notifikation.
- `stale_cqe_pct`: Procentdel af forsinkede fuldendelser der efterlades.
- `reclaim_every_tick`: Antal taktslag mellem hver rekvirering af ledige sider; nul deaktiverer.
- `new`: Rolig konfiguration uden fejlindsprøjtning; `Default` er ækvivalent med `new(0)`.
- `stress`: Højintensiv konfiguration, forstyrret rækkefølge 40 %, korte overføringer 35 %, kort-øvre grænse 64 bytes, udtømning 15 %, notifikationssædvanligvis 3 taktslag, forsinkelse 30 %, rekvirering hvert 16. taktslag.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Overstyrer de respektive felter enkeltvis.

`ChaosStat` gemmer tællere: `submit_cnt` antal indsendelser, `complete_cnt` antal fuldendelser, `reorder_cnt` antal forstyrrelser, `short_io_cnt` antal korte overføringer, `enobufs_cnt` antal udtømninger (både puljeudtømning og indsprøjtet udtømning tæller med), `zc_more_cnt` antal første fuldendelser med `MORE`, `zc_notif_cnt` antal notifikationsfuldendelser, `cancel_cnt` antal i gang-vejende opgaver smidt ud, `orphan_drop_cnt` antal frigivne forældreløse slots (både forældreløse slots frigivet ved fuldendelse og ubehandlede endepunkter frigivet ved destruktør tæller med), `stale_cqe_injected_cnt` antal indsprøjtede forsinkede fuldendelser, `stale_cqe_ignored_cnt` antal smidte forsinkede fuldendelser, `reclaim_page_cnt` antal rekvirerede sider.

`MOCK_ENOBUFS_MSG` er fejlbeskeden ved indsprøjet udtømning; `is_enobufs` afgør, om fejlen er denne indsprøjtning, betingelsen er `OutOfMemory` og beskeden indeholder `ENOBUFS`.

### Topologi

`MockTopo` simulerer 2 NUMA-noder, hver med 2 ydelseskerner og 2 effektivitetskerner; hver ydelseskern har 2 SMT-brødre, i alt 12 logiske processorer.

- `new` / `with_cpu_li` / `Default`: Konstruerer standardlæggen, eller en lægge baseret på den tilkaldendes processorliste.
- `reset_pin`: Rydder den aktuelle tråds kernepin-registrering.
- `Topology`: `probe` returnerer den faste lægge, `allowed_cpu_li` angiver processorlisten, `pin_current` registrerer den aktuelle procesor, `pin_verify` verificerer registreringen.

### Wake

`MockWake` er et tværgående wake-håndtagsbeskrivelse, implementerer `RemoteWake`.

- `wake` / `wake_from_core`: Inkrementerer tælleren i ejertråden; `wake_from_core` registrerer desuden kildekernen; i andre tråde kalder begge kun `Thread::unpark` og ændrer ikke registreringslisten.
- Wake-kald der ankommer efter drivers destruktør genopretter ikke registreringsposter; trådspecifikke registreringslister efterlades ikke bag.
- `MockDriver::take_wake_record` læser og nulstiller tælleren samt den seneste kildekern; `take_wake_cnt` returnerer kun tælleren, nulstiller dog også registreringen.

### Ur

`MockClock` er et monotont ur, der ikke læser operativsystemets tid.

- `new`: Står ved nul-tidspunkt.
- `now_ns` / `tick_cnt`: Aktuelt antallet af nanosekunder og udførte skridt.
- `advance` / `advance_ns`: Advancerer med tidsinterval eller antallet af nanosekunder, mættet adition.
- `step_tick`: Advancerer med givet antal nanosekunder og inkrementerer skridttælleren med én.
- `Clock::now_ns`: Samme navn som den indbyggede metode, videresendes til samme aflæsning.

### Filsystem

`MockFs` er den rene in-memory-implementation bag `FsDriver`: rodatalog er `/`, stier splittes på `/` og `\` og `.` samt `..` reduceres; hver åben fil har et håndtagsbeskrivelse, kataloglister sorteres efter navn. `MockFile` er et nummereret håndtagsbeskrivelse, implementerer `Debug`.

- Ved åbning tjekkes `direct`, `create`, `create_new` og `truncate`; forældrastien skal være et katalog, gentaget opretning returnerer `AlreadyExists`.
- Læs/skriv tjekker rettigheder efter åbningsmode; tilføjende skrivning sker i filslæben; skrivning nuludvider filen; `file_alloc` reserverer kun kapacitet; `file_set_len` justerer længden.
- Katalogoperationer dækker opretning, rekursiv opretning, slet fil, slet tomt katalog, omdøb, katalogsync og liste; rodet kan ikke slettes eller omdøbes, omdøbning kan ikke flytte et katalog ind i dets eget undertræ.
- Ikke-valideret UTF-8 i stier, intervals overflow af addresserum, ikke-tomme katalig m.fl. kortlægges til tilsvarende `io::ErrorKind`.

`FsDriver`s tilknyttede type `File` er `MockFile`; metoder omfatter `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`s `send_file_raw` læser et givent interval fra den simulerede fil og skriver det til strømpunktet; returnerer det faktiske antal bytes.

### Bufferpulje og sokler

`MockBufPool` oprettes af `NetDriver::buf_pool_new`, gemmer et fast antal nul-initialiserede blokke.

- `total_cap` / `buf_len` / `free_cnt`: Samlet antal blokke, byteantal pr. blok og aktuelt antal ledige.
- Mislykket henting af blok rapporterer `ENOBUFS`; indsprøjet udtømning rammer samme fejl.
- `MockManagedBuf` er en udlejet blok: `as_slice` returnerer den initialiserede prefix, `cap` angiver blokens fulde kapacitet; implementerer `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`; ved destruktør returneres blokken til puljen.

`MockSock` er et soklehåndtagsbeskrivelse registreret på driveren. `MockUnboundSock` er et håndtagsbeskrivelse åbnet af driveren, men endnu ikke overdraget til hændelsesløkken; `sock_adopt` verificerer driver og ejertråd, fremmede håndtagsbeskrivelse rapporteres som `Unsupported`; accepterede men ikke adopterede håndtagsbeskrivelse registreres ved ejertrådens destruktør, og driveren frigiver endepunktet næste skridt.

`NetDriver`s metoder er `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`; de to metoder der overtager fra standardbibliotekssokler returnerer `Unsupported`.

`TcpDriver` dækker `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`; `tcp_connect_with` forbinde først og sender derefter bufferen.

`UdpDriver` dækker `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` og `udp_send_gso`, desuden ikke-blokerende `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. Standard segmentload er 1472 bytes; datagrammidlertidige porte forddeles fra 50000.

`UdsDriver` dækker `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; sti-lytningstabelen sikrer, at samme sti kun kan bindes én gang; lokaladresse repræsenteres med en uspecificeret adresse.

### Udvidet chaos-simulation

- `ExtChaosCfg` og `ExtChaosStat`: injicerer henholdsvis katalogovervågning-overflow (`watch_overflow_pct`), uordnet rækkefølge (`watch_reorder_pct`), byte-låsekonflikter (`lock_conflict_pct`), UDS-håndtagskvotagørning (`handle_quota_cap`) og truncering af kontrolbeskeder (`cmsg_trunc_pct`).
- Dækningskontrakt: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hårde links, bløde links, område-låse, tidsstempler og vektor-læs/skriv), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, alle single-core uden systemskald og tilpasset Miris strikte inspektion.
