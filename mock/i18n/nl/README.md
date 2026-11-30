[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Deterministische chaosbackend voor hio, die voor de enkelkern eventloop reproduceerbare foutinjectie, een volledig in-geheugen bestandssysteem en netwerk, en een handmatig te vorderen klok biedt. Het plaatst het indienen, voltooien, annuleren en hergebruiken van voltoeiingsoperaties in dezelfde testlus, zodat paden zoals zero-copy, bufferhuur en paginareclaim herhaald kunnen worden geverifieerd zonder een echte kernel.

## Kernkenmerken

- Enkelkern foutinjectie: alle operaties worden in de driver op dezelfde thread in de wachtrij geplaatst; per seed worden willekeurige volgorde van voltooiingen, afgekapte overdrachten, beheerde bufferuitputting en vertraagde voltooiingen geïnjecteerd.
- Paginatie-slot-tabel: `PagedSlab` huisvest 64 inloop slots in 4 KB-pagina's; volledig lege pagina's worden bij periodieke of handmatige reclaim vrijgegeven, op basis van een exponentieel gemiddeld waterpeil; reclaims verhoogt `gen_floor`, zodat vertraagde voltooiingen geen hergebruikte slot raken.
- Tweefase zero-copy: `tcp_send_zc` ontvangt eerst een voltooiing met `MORE`, waarbij de buffer nog door de kernel wordt beheerd; pas daarna wekt `NOTIF` de taak en geeft dezelfde buffer terug. Wanneer de taak wordt verworpen, laat het `ManuallyDrop`-token de eigendom in de slot achter, en pas bij aankomst van de melding wordt het vrijgegeven.
- Volledig in-geheugen backend: `MockFs` bewaart de mapstructuur en bestandsinhoud; `MockNet` verbindt stromeindpunten via byte-ringen; datagrams ondersteunen batch-onvangst en -verzending, segmentoffloading en expliciete congestie-indicatorbits.
- Signaalinjectie op geheugenniveau: `SignalState` onderhoudt `MockSignal`-luisters via een slotvrijlijst, `inject_signal` en `inject_signal_err` latches en injecteert fouten op basis van een signaalbitmap, geen events gaan verloren tussen opeenvolgende `await`s, zonder systeemoproepen en atomaire instructies.
- Handmatige klok: `MockClock` leest geen besturingssysteem-tijd; de testlus vordert per stap, en de driver schuift elke stap exact één milliseconde vooruit.
- Reproduceerbaar via seed: dezelfde `ChaosCfg`-seed levert dezelfde foutvolgorde op; tellers en slot-/paginaveranderingen kunnen stapsgewijs worden vergeleken.

## Bestandsindeling

| Bestand                  | Inhoud                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module-exports; alle publieke interfaces worden ingevoerd vanuit het pakkethoofd.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` en de willekeurige stroom.                    |
| `src/clock.rs`           | `MockClock` en de nanoseconde-constanten per milliseconde.                                              |
| `src/wake.rs`            | `MockWake`, threadlokale wake-registratie en drivernummering.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` en de slotvrijlijst voor signalen.                                |
| `src/topo.rs`            | `MockTopo` en de vaste indeling van 12 processors.                                                      |
| `src/fs.rs`              | `MockFs` in-geheugen mapstructuur en `MockFile`-handvatten.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` en `MockUnboundSock`.                            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operatiewachtrij en diverse asynchrone taken.                             |
| `examples/mock_chaos.rs` | Volledige demonstratie: topologie, zero-copy, annulering, bestanden, bufferhuur, paginareclaim en klok. |

## Gebruik en interface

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

Zie voor een volledige, draaibare demonstratie [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interface

### Driver en platform

`MockPlatform` implementeert `Platform`: `probe_topo` geeft `MockTopo` terug, `new_driver` geeft de driver en het wake-handvat terug; de geassocieerde types `Topo`, `Wake` en `Driver` zijn respectievelijk `MockTopo`, `MockWake` en `MockDriver`.

`MockDriver` beheert de volledige toestand van de testlus en mag alleen op de thread die hem heeft aangemaakt worden gebruikt.

- `new` / `with_chaos`: maakt een rustige driver aan op basis van `DriverCfg`, of met een expliciete chaosconfiguratie; beide geven `Rc<Self>` en `MockWake` terug.
- `tick`: plaatst de wachtrij in de inlooplijst en vordert een stap; geeft het aantal in deze stap voltooide operaties terug.
- `advance_clock` / `now_ns`: handmatig vorderen of de simulerings-tijd opvragen.
- `chaos_stat`: de tellers-snapshot ophalen.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: aantal actieve slots, aantal 4 KB-pagina's, generatie-vloer en cumulatief aantal hergebruikte pagina's.
- `tcp_pair` / `uds_pair`: een paar aangesloten stromeindpunten aanmaken.
- `set_direct_supported`: instellen of bufferloos openen wordt geaccepteerd.
- `take_wake_cnt` / `take_wake_record`: de lokale wake-registratie lezen en op nul zetten; de laatste geeft daarnaast de meest recente bronkern terug die via `wake_from_core` op de eigenaars-thread werd geregistreerd.
- Implementeert `Clock`: `now_ns` wordt doorgegeven aan de simuleringsklok.
- Implementeert `IoDriver`: `flush_submit` verplaatst de wachtrij, `submit_wait` vordert een stap, `reclaim_idle` hergebruikt vrije pagina's direct, `local_wake` geeft een wake-handvat terug dat naar deze lus wijst.
- Implementeert tevens `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` en `FsDriver`, en rangschikt bestands- en socketverzoeken in dezelfde inlooplijst.

### Chaosconfiguratie en tellers

`ChaosCfg` beschrijft de foutpercentages; percentagevelden worden bij instellen via `with_*`-methoden afgekapt op 100.

- `seed`: seed voor de reproduceerbare willekeurige stroom.
- `reorder_pct`: percentage voor willekeurige volgorde van voltooiingen.
- `short_io_pct`: percentage voor afgekapte overdrachten.
- `short_max_len`: maximale bytegroote van afgekapte overdrachten.
- `enobufs_pct`: percentage voor het mislukken van beheerde bufferallocatie.
- `zc_notif_delay_max`: maximaal aantal ticks vertraging vóór de zero-copy-melding.
- `stale_cqe_pct`: percentage voor achtergebleven vertraagde voltooiingen.
- `reclaim_every_tick`: hergebruik vrije pagina's elke N ticks; nul staat voor uitgeschakeld.
- `new`: rustige configuratie zonder foutinjectie; `Default` is equivalent aan `new(0)`.
- `stress`: hoge-intensiteitsconfiguratie, 40% willekeurige volgorde, 35% afgekapte overdrachten, afkaplimiet 64 bytes, 15% uitputting, meldvertraging 3 ticks, 30% vertraagd, reclaim elke 16 ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: veld voor veld het corresponderende veld overschrijven.

`ChaosStat` bewaart tellers: `submit_cnt` aantal ingediend, `complete_cnt` aantal voltooid, `reorder_cnt` aantal willekeurige volgorde, `short_io_cnt` aantal afgekapte overdrachten, `enobufs_cnt` aantal uitputtingen (zowel pool-uitputting als geïnjecteerde uitputting worden geteld), `zc_more_cnt` eerste voltooiingen met `MORE`, `zc_notif_cnt` melding-voltooiingen, `cancel_cnt` verworpen inloop taken, `orphan_drop_cnt` aantal vrijgegeven wees-slots (wees-slots vrijgegeven bij voltooiing en niet-geadopteerde eindpunten vrijgegeven bij destructie worden beide geteld), `stale_cqe_injected_cnt` aantal geïnjecteerde vertraagde voltooiingen, `stale_cqe_ignored_cnt` aantal verworpen vertraagde voltooiingen, `reclaim_page_cnt` aantal hergebruikte pagina's.

`MOCK_ENOBUFS_MSG` is de foutmelding die bij geïnjecteerde uitputting wordt meegegeven; `is_enobufs` bepaalt of een fout van deze injectie komt, aan de voorwaarde `OutOfMemory` en de melding bevat `ENOBUFS`.

### Topologie

`MockTopo` simuleert 2 NUMA-knooppunten, elk met 2 prestatiekernen en 2 energie-efficiënte kernen; elke prestatiekern heeft 2 SMT-broers, in totaal 12 logische processors.

- `new` / `with_cpu_li` / `Default`: de standaardindeling aanmaken, of op basis van de door de aanroeper opgegeven processorlijst.
- `reset_pin`: de core-pinning-registratie van de huidige thread wissen.
- `Topology`: `probe` geeft de vaste indeling terug, `allowed_cpu_li` levert de processorlijst, `pin_current` registreert de huidige processor, `pin_verify` controleert de registratie.

### Wake

`MockWake` is een cross-thread wake-handvat en implementeert `RemoteWake`.

- `wake` / `wake_from_core`: op de eigenaars-thread wordt de teller verhoogd; `wake_from_core` registreert daarnaast de bronkern. Op andere threads roepen beide slechts `Thread::unpark` aan en wijzigen het registratietabellen niet.
- Wake-signalen die na destructie van de driver aankomen, herbouwen geen registratie; de threadlokale registratie blijft niet achter.
- `MockDriver::take_wake_record` leest de tellers en de meest recente bronkern en zet ze op nul; `take_wake_cnt` geeft alleen de tellers terug en zet deze registratie eveneens op nul.

### Klok

`MockClock` is een monotone klok die de besturingssysteem-tijd niet leest.

- `new`: staat stil op het nulpunt.
- `now_ns` / `tick_cnt`: huidige nanoseconden en aantal uitgevoerde stappen.
- `advance` / `advance_ns`: vorderen met een tijdsinterval of een aantal nanoseconden, met verzadigde optelling.
- `step_tick`: vorderen met een gegeven aantal nanoseconden en de stapenteller met één verhogen.
- `Clock::now_ns`: zelfde naam als de intrinsieke methode, wordt doorgegeven naar dezelfde lezing.

### Bestandssysteem

`MockFs` is de volledig in-geheugen implementatie achter `FsDriver`: de hoofdmapp is `/`, paden worden opgesplitst op `/` en `\` en opgelost voor `.` en `..`; elk geopend bestand heeft een handvat, maplijsten zijn alfabetisch gesorteerd. `MockFile` is een genummerd handvat en implementeert `Debug`.

- Bij openen worden `direct`, `create`, `create_new` en `truncate` gecontroleerd; het ouderpad moet een map zijn; dubbel aanmaken geeft `AlreadyExists` terug.
- Lezen en schrijven worden per openmodustus gecontroleerd op rechten; append-schrijven gaat naar het einde van het bestand; schrijven vult het bestand op met nullen; `file_alloc` reserveert alleen capaciteit; `file_set_len` past de lengte aan.
- Mapoperaties omvatten aanmaken, recursief aanmaken, bestand verwijderen, lege map verwijderen, hernoemen, map synchroniseren en opsommen; de hoofdmapp kan niet worden verwijderd of hernoemd, en hernoemen mag een map niet in zijn eigen subtak plaatsen.
- Onvervalide UTF-8-paden, reeksen die de adresruimte overschrijden, niet-lege mappen enz. worden afgebeeld op de bijbehorende `io::ErrorKind`.

De geassocieerde type `File` van `FsDriver` is `MockFile`; de methoden omvatten `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, alsook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` van `SendFileDriver` leest een gespecificeerd bereik uit het simulatiebestand en schrijft het naar het stromeindpunt; geeft het daadwerkelijke aantal bytes terug.

### Bufferpools en sockets

`MockBufPool` wordt aangemaakt door `NetDriver::buf_pool_new` en bewaart een vast aantal nulgeinitialiseerde segmenten.

- `total_cap` / `buf_len` / `free_cnt`: totaal aantal segmenten, bytes per segment en het momenteel vrije aantal.
- Mislukken van een segment-opvraag geeft `ENOBUFS` terug; geïnjecteerde uitputting leidt ook naar dezelfde fout.
- `MockManagedBuf` is een uitgeleend segment: `as_slice` geeft het geïnitialiseerde voorvoegsel, `cap` geeft de totale capaciteit van het segment; implementeert `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` en `SetLen`; bij destructie wordt het segment aan de pool teruggegeven.

`MockSock` is een socket-handvat dat bij de driver is geregistreerd. `MockUnboundSock` is een handvat dat de driver heeft geopend maar nog niet aan de eventlus heeft overgedragen; `sock_adopt` controleert de driver en de eigenaars-thread, buitenlandse handvatten geven `Unsupported`; geaccepteerde maar niet geadopteerde handvatten worden geregistreerd bij destructie op de eigenaars-thread, en de driver vrijgegeven het eindpunt in de volgende stap.

De methoden van `NetDriver` zijn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close`; de twee methoden die overnemen van standaardbibliotheek-sockets geven `Unsupported` terug.

`TcpDriver` dekt `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`; `tcp_connect_with` verbindt eerst en zendt daarna de buffer.

`UdpDriver` dekt `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` en `udp_send_gso`; daarnaast niet-blokkerende `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` en `try_send_gso`. De standaardsegmentlading is 1472 bytes; datagram-tijdpoorten worden vanaf 50000 toegekend.

`UdsDriver` dekt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`; de padluistertabel zorgt dat elk pad slechts één keer kan worden gebonden; lokale adressen worden weergegeven als onbepaald adres.

### Uitgebreide chaossimulatie

- `ExtChaosCfg` en `ExtChaosStat`: injecteren respectievelijk overloop van directory-watching (`watch_overflow_pct`), willekeurige volgorde (`watch_reorder_pct`), byteslotconflicten (`lock_conflict_pct`), UDS-handlekwota-max (`handle_quota_cap`) en truncatie van controleberichten (`cmsg_trunc_pct`).
- Contractdekking: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, harde koppels, zachte koppels, rangevergrendeling, tijdstempels en vectorlezen/schrijven), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` en `TtyDriver`, allemaal op één kern zonder systeemoproepen en conform de strikte Miri-controles.
