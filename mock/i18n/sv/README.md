[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hios deterministiska kaos-bakände, som för en enkärnig händelsecirkel tillhandahåller reproducerbar felinjektion, ett minnesbaserat filsystem och nätverk samt en manuellt framdriven klocka. Det samlar inlämning, slutförande, avbokning och återvinning av slutförandebaserade operationer i en gemensam testcirkel, så att nollkopieringsvägar, buffertutlåning och sidåtervinning kan verifieras upprepade gånger utan en verklig kärna.

## Huvudfunktioner

- Enkärnig felinjektion: Alla operationer köas hos drivrutinen på en enda tråd; fröstyrd ininjektion av omordnade slutföranden, avklippta överföringar, uttömd hanterad buffert och fördröjda slutföranden.
- Sidlagrad slottabell: `PagedSlab` rymmer 64 parallella slotar per 4 kB-sida. Helt tomma sidor frigörs vid periodisk eller manuell återvinning med bas på ett exponentiellt glidande medelvattenstånd; återvinning höjer `gen_floor` så att fördröjda slutföranden inte träffar återanvända slotar.
- Tvåstegad nollkopiering: `tcp_send_zc` tar först emot ett slutförande med `MORE` medan bufferten fortfarande hålls av kärnan, varefter `NOTIF` väcker uppgiften och lämnar tillbaka samma block. När uppgiften kasseras låser en `ManuallyDrop`-token äganderätten i slotten, och blocket frigörs först när aningen når.
- Minnesbaserat bakände: `MockFs` lagrar katalogträd och filinnehåll, medan `MockNet` kopplar flödesändpunkter med byte-ringar. Dataogram stöder sändning och mottagning i batch, segmenterad avlastning samt en explicit trängdhetssignalering-bit.
- Signalinjicering i minnet: `SignalState` hanterar `MockSignal`-lyssnare med en fri lista över platser. `inject_signal` och `inject_signal_err` låser in leveranser och fel utifrån signalbitmappen, utan att några händelser går förlorade mellan på varandra följande `await`-operationer och utan att kräva systemanrop eller atomära instruktioner.
- Manuell klocka: `MockClock` läser inte operativsystemets tid utan drivs av testcirkeln stegvis; varje steg i drivrutinen flyttar tiden exakt en millisekund framåt.
- Fröbaserad reproducerbarhet: Samma `ChaosCfg`-frö producerar samma felsekvens, vilket gör att räknare och sidändringar kan jämföras steg för steg.

## Fildistribution

| Fil                      | Innehåll                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulexport; publika gränssnitt importeras alla från paketets rot.                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` och slumpström.                                |
| `src/clock.rs`           | `MockClock` och nanosekundkonstanten per millisekund.                                                    |
| `src/wake.rs`            | `MockWake`, trådspecifika vaknadsregistreringar och drivarnummer.                                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` och den fria listan över signalplatser.                                |
| `src/topo.rs`            | `MockTopo` och en fast 12 processors layout.                                                             |
| `src/fs.rs`              | `MockFs` minnesbaserat katalogträd och `MockFile`-handtag.                                               |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` och `MockUnboundSock`.                            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operationsköer och olika asynkrona uppgifter.                              |
| `examples/mock_chaos.rs` | Komplett demo: topologi, nollkopiering, avbokning, filer, utlånade buffertar, sidåtervinning och klocka. |

## Användning och gränssnitt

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

En fullt körbar demo finns i [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Gränssnitt

### Drivrutiner och plattform

`MockPlatform` implementerar `Platform`: `probe_topo` returnerar `MockTopo`, och `new_driver` returnerar drivrutinen samt vaknashandtaget; associerade typer `Topo`, `Wake` och `Driver` är `MockTopo`, `MockWake` respektive `MockDriver`.

`MockDriver` innehåller tillståndet för hela testcirkeln och kan bara användas i den tråd som skapade den.

- `new` / `with_chaos`: Skapar en lugn drivrutin enligt `DriverCfg`, alternativt med en explicit kaoskonfiguration; båda returnerar `Rc<Self>` och `MockWake`.
- `tick`: Flyttar den köade kön till den parallella listan och driver ett steg; returnerar antalet slutförda operationer under steget.
- `advance_clock` / `now_ns`: Manuell framdrivning eller läsning av simulerad tid.
- `chaos_stat`: Hämtar en snapshot av räknarna.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Antal parallella slotar, antal 4 kB-sidor, generationsgolv och totalt antal återvunna sidor.
- `tcp_pair` / `uds_pair`: Skapar ett par upplänkade flödesändpunkter.
- `set_direct_supported`: Väljer om buffertlös öppning ska accepteras.
- `take_wake_cnt` / `take_wake_record`: Läser och nollställer lokala vaknadsregister; sistnämnd returnerar även den senaste källkärnan som registrerades via `wake_from_core` på ägartråden.
- Implementerar `Clock`: `now_ns` vidarebefordras till simulerade klockan.
- Implementerar `IoDriver`: `flush_submit` flyttar den köade kön, `submit_wait` driver ett steg, `reclaim_idle` återvinner inaktiva sidor omedelbart, och `local_wake` returnerar ett vaknashandtag som pekar på denna cirkel.
- Implementerar även `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` och `FsDriver`, och köar fil- och socketförfrågningar i samma parallella lista.

### Kaoskonfiguration och räknare

`ChaosCfg` beskriver felprocenter; procentsatserna kläms till 100 när de sätts via `with_*`-metoderna.

- `seed`: Frö för en reproducerbar slumpström.
- `reorder_pct`: Andel av slutföranden som ska omordnas.
- `short_io_pct`: Andel av överföringar som ska klippas kort.
- `short_max_len`: Maximalt antal byte för en kort överföring.
- `enobufs_pct`: Andel av hanterade bufferttilldelningar som ska misslyckas.
- `zc_notif_delay_max`: Maximalt antal taktslag fördröjning innan nollkopieringsaningen.
- `stale_cqe_pct`: Andel som lämnar kvar fördröjda slutföranden.
- `reclaim_every_tick`: Antal taktslag mellan varje återvinning av inaktiva sidor; noll stänger av.
- `new`: Lugn konfiguration utan felinjektion; `Default` är ekvivalent med `new(0)`.
- `stress`: Högintensiv konfiguration: 40 % omordning, 35 % kort överföring, kort maxlängd 64 byte, 15 % uttömning, 3 taktslag aningenfördröjning, 30 % fördröjda slutföranden, återvinning var 16:e taktslag.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Överstyr respektive fält individuellt.

`ChaosStat` lagrar räknare: `submit_cnt` antal inlämningar, `complete_cnt` antal slutföranden, `reorder_cnt` antal omordningar, `short_io_cnt` antal korta överföringar, `enobufs_cnt` antal uttömningar (både poolutömning och injicerad uttömning räknas), `zc_more_cnt` antal första slutföranden med `MORE`, `zc_notif_cnt` antal aningsslutföranden, `cancel_cnt` antal parallella uppgifter som kasseras, `orphan_drop_cnt` antal frislämpliga föräldralösa slotar (både föräldralösa slotar som frigörs vid slutförande och oanade ändlunkter som frigörs vid destruktorn räknas), `stale_cqe_injected_cnt` antal injicerade fördröjda slutföranden, `stale_cqe_ignored_cnt` antal förkastade fördröjda slutföranden, `reclaim_page_cnt` antal återvunna sidor.

`MOCK_ENOBUFS_MSG` är felmeddelandet som bärs vid injicerad uttömning; `is_enobufs` avgör om felet är denna injektion, villkoret är `OutOfMemory` och meddelandet innehåller `ENOBUFS`.

### Topologi

`MockTopo` simulerar två NUMA-noder, var med två prestandakärnor och två energieffektiva kärnor. Varje prestandakärna har två supertrådssyskon, vilket ger totalt 12 logiska processorer.

- `new` / `with_cpu_li` / `Default`: Bygger standardlayouten eller en layout enligt anroparens processorlista.
- `reset_pin`: Rensar den aktuella trådens kärnbundningspost.
- `Topology`: `probe` returnerar den fasta layouten, `allowed_cpu_li` ger processorlistan, `pin_current` registrerar aktuell processor, och `pin_verify` verifierar posten.

### Vackning

`MockWake` är ett tvärtråds vaknashandtag som implementerar `RemoteWake`.

- `wake` / `wake_from_core`: På ägartråden ökas räknarna; `wake_from_core` registrerar dessutom källkärnan. På andra trådar anropar båda endast `Thread::unpark` och ändrar inte registreringsposten.
- Väckningar som når efter att drivrutinen förstörts återbygger inte registreringsposten; den trådspecifika registertabellen lämnas inte kvar.
- `MockDriver::take_wake_record` läser och nollställer räknare samt senaste källkärna; `take_wake_cnt` returnerar bara räknaren men nollställer även posten.

### Klocka

`MockClock` är en monotond klocka som inte läser operativsystemets tid.

- `new`: Stannar vid nuläge.
- `now_ns` / `tick_cnt`: Aktuellt nanoantal och antal utförda steg.
- `advance` / `advance_ns`: Framdrivning med tidsintervall eller nanosekunder, mättat tillägg.
- `step_tick`: Framdrivning med angivet nanoantal, stegräknaren ökas med ett.
- `Clock::now_ns`: Samma namn som den inneboende metoden; vidarebefordras till samma mätning.

### Filsystem

`MockFs` är `FsDrivers` minnesbaserade implementation: rotkatalogen är `/`, sökvägar delas upp på `/` och `\` samt `.` och `..` upplöses, varje öppen fil motsvarar ett handtag, och kataloglistor sorteras efter namn. `MockFile` är ett numrerat handtag som implementerar `Debug`.

- Vid öppning kontrolleras `direct`, `create`, `create_new` och `truncate`; föräldersökvägen måste vara en katalog, och dubbel skapning returnerar `AlreadyExists`.
- Läs och skriv kontrollerar behörigheter enligt läget vid öppning; tilläggskrivning hamnar i filens änd, och skrivning expanderar filen med noll. `file_alloc` reserverar bara kapacitet, och `file_set_len` justerar längden.
- Katalogoperationer täcker skapande, rekursivt skapande, borttagning av filer, borttagning av tomma kataloger, omdöpt, katalogsynkronisering och listning; rotkatalogen kan inte raderas eller omdöpas, och omdöpning får inte flytta en katalog in i sin egen delträd.
- Ogiltig UTF-8 i sökväg, adressrumsoverflöde, icke-tom katalog m.m. mappas till motsvarande `io::ErrorKind`.

`FsDrivers` associerade typ `File` är `MockFile`. Metoder inkluderar `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` och `fs_read_dir`.

`SendFileDrivers` `send_file_raw` läser angiven intervall från en simulerad fil och skriver till en flödesändpunkt; returnerar faktiskt antal byte.

### Buffertpool och socketar

`MockBufPool` skapas av `NetDriver::buf_pool_new` och lagrar ett fast antal nollinitialiserade block.

- `total_cap` / `buf_len` / `free_cnt`: Totalt antal block, antal byte per block och antal lediga block för närvarande.
- Misslyckad blockhämtning rapporterar `ENOBUFS`; injicerad uttömning leder till samma fel.
- `MockManagedBuf` är ett utlånat block: `as_slice` ger initierad prefix, `cap` ger total kapacitet. Implementerar `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` och `SetLen`; blocket återlämnas till poolen vid destruktorn.

`MockSock` är ett socket-handtag registrerat hos drivrutinen. `MockUnboundSock` är ett handtag som drivrutinen öppnat men som ännu inte lämnats över till händelsecirkeln; `sock_adopt` verifierar drivrutin och ägartråd, utomstående handtag rapporterar `Unsupported`. Accepterade men inte anamma handtag registreras vid destruktorn på ägartråden, och drivrutinen frisläppar ändlunkten vid nästa steg.

`NetDrivers` metoder inkluderar `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` och `sock_close`; de två som övertar standardlibrari-socketar returnerar `Unsupported`.

`TcpDriver` täcker `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` och `tcp_shutdown`; `tcp_connect_with` kopplar först och skickar sedan bufferten.

`UdpDriver` täcker `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` och `udp_send_gso`, samt icke-blockerande `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` och `try_send_gso`. Standardsegmentlast är 1472 byte; tillfälliga dataogramportar tilldelas från 50000.

`UdsDriver` täcker `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` och `uds_shutdown`; väglägets lyssnartabell säkerställer att en och samma sökväg bara kan bindas en gång, och lokal adress anges med en ospecificerad adress.

### Utökad kaossimulering

- `ExtChaosCfg` och `ExtChaosStat`: injicerar överflöde vid katalogövervakning (`watch_overflow_pct`), omordning (`watch_reorder_pct`), bytelåskonflikter (`lock_conflict_pct`), kvottak för UDS-handtag (`handle_quota_cap`) och trunkering av kontrollmeddelanden (`cmsg_trunc_pct`).
- Kontrakt som täcks: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inoder, hårda länkar, symboliska länkar, intervallås, tidsstämplar och vektoriserade läs- och skrivoperationer), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` och `TtyDriver`. Samtliga körs fortfarande på en enda kärna utan systemanrop och är anpassade för Miri:s strikta kontroller.
