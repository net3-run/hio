[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Den deterministiske kaos-backenden til hio tilbyr reproduserbar feilinjeksjon, eit reint minnebasert filsystem og nettverk, og ei manuelt framflytta klokke for ein event-loop på éin kjerne. Han legg innsending, fullføring, avbryting og gjenvinning av fullføringstype-operasjonar i same testløkke, slik at stiar som zero-copy, bufferutlån og sidegjenvinning kan verifiserast om att og om att utan ein verkeleg kjerne.

## Kjernefunksjonar

- Feilinjeksjon på éin kjerne: alle operasjonar blir sette i kø på drivaren til same tråd, og etter frøet blir fullføringar i feil rekkefølge, korte overføringar, uttømming av administrerte buffer og seine fullføringar injiserte.
- Sideinndelt slot-tabell: `PagedSlab` huser 64 slot under arbeid i 4KB-sider; heilt tomme sider blir sleppte under periodisk eller manuell gjenvinning etter eit eksponentielt glidande gjennomsnittsvassmerke; gjenvinning hevar `gen_floor`, og seine fullføringar vil ikkje treffe gjenbrukte slot.
- Tostegs zero-copy: `tcp_send_zc` får først ei fullføring med `MORE`, medan bufferen framleis er halden av kjernen; deretter vekkjer `NOTIF` oppgåva og gir tilbake den same blokka; når oppgåva blir droppa, let `ManuallyDrop`-tokenet eigarskapet bli verande i slotet, og det blir først frigjort når varselet kjem.
- Reint minnebasert backend: `MockFs` lagrar katalogtre og filinnhald, `MockNet` koplar straumendepunkt saman med byte-ringar, og datagram støttar batchvis sending og mottak, segmentoffload og eksplisitt overbelastningsvarslingsbit.
- Injisering av minnebaserte signal: `SignalState` opprettheld `MockSignal`-lyttarar via ei friliste for slottar, `inject_signal` og `inject_signal_err` låser levering og feil etter signalbitbildet, ingen hendelser går tapt mellom påfølgjende `await`, ingen systemkall eller atomiske instruksjonar nødvendig.
- Manuell klokke: `MockClock` les ikkje operativsystemtid, blir framskriven steg for steg av testløkka, og drivaren går fast fram ein millisekund for kvart steg.
- Frøet er reproduserbart: same `ChaosCfg`-frø gir same feilsekvens, og teljarar og endringar i slot-sider kan samanliknast steg for steg.

## Filoppsett

| Fil                      | Innhald                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksportar; offentlege grensesnitt blir importerte frå crate-rota.                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` og tilfeldige straumar.                            |
| `src/clock.rs`           | `MockClock` og nanosekundkonstanten per millisekund.                                                         |
| `src/wake.rs`            | `MockWake`, trådlokal vekkeregistrering og drivarnummer.                                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` og frilisten for signal-slottar.                                |
| `src/topo.rs`            | `MockTopo` og eit fast oppsett med 12 prosessorar.                                                           |
| `src/fs.rs`              | `MockFs` med reint minnebasert katalogtre og `MockFile`-handtak.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.                                 |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operasjonskø og ulike asynkrone oppgåver.                                      |
| `examples/mock_chaos.rs` | Fullstendig demonstrasjon: topologi, zero-copy, avbryting, filer, utlånte buffer, sidegjenvinning og klokke. |

## Bruk og grensesnitt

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

Sjå [examples/mock_chaos.rs](../../examples/mock_chaos.rs) for ein fullstendig køyrbar demonstrasjon.

## Grensesnitt

### Drivar og plattform

`MockPlatform` implementerer `Platform`: `probe_topo` returnerer `MockTopo`, `new_driver` returnerer drivar og vekkehandtak; dei tilknytte typane `Topo`, `Wake` og `Driver` er høvesvis `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` held tilstanden til heile testløkka og kan berre brukast i tråden som oppretta han.

- `new` / `with_chaos`: opprettar ein roleg drivar etter `DriverCfg`, eller ein med eksplisitt kaoskonfigurasjon; begge returnerer `Rc<Self>` og `MockWake`.
- `tick`: flyttar mellomlagringskøen inn i in-flight-lista og gjer eitt steg fram, og returnerer talet på operasjonar som vart fullførte i dette steget.
- `advance_clock` / `now_ns`: framskriv eller les av simulert tid manuelt.
- `chaos_stat`: hentar eit augeblikksbilete av teljarane.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: talet på slot under arbeid, talet på 4KB-sider, starten på generasjonsnummeret og samla tal på gjenvunne sider.
- `tcp_pair` / `uds_pair`: opprettar eit par av samankopla straumendepunkt.
- `set_direct_supported`: vel om ein skal godta opning utan buffer.
- `take_wake_cnt` / `take_wake_record`: les og nullstiller den lokale vekkeregistreringa; den siste returnerer samstundes kjernen som sist vart registrert som kjelde på eigartråden via `wake_from_core`.
- Implementerer `Clock`: `now_ns` blir vidaresendt til den simulerte klokka.
- Implementerer `IoDriver`: `flush_submit` flyttar mellomlagringskøen, `submit_wait` gjer eitt steg fram, `reclaim_idle` gjenvinner ledige sider med ein gong, og `local_wake` returnerer eit vekkehandtak som peikar på denne løkka.
- Implementerer samstundes `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver`, og set fil- og socket-førespurnader i same in-flight-liste.

### Kaoskonfigurasjon og teljing

`ChaosCfg` skildrar feilratar; prosentfelta blir klypte til 100 når dei blir sette med `with_*`-metodane.

- `seed`: frøet for den reproduserbare tilfeldige straumen.
- `reorder_pct`: prosentdelen av fullføringar som blir omordna.
- `short_io_pct`: prosentdelen av overføringar som blir avkorta.
- `short_max_len`: største talet på byte for ei kort overføring.
- `enobufs_pct`: prosentdelen av tildelingar av administrerte buffer som feilar.
- `zc_notif_delay_max`: største tal på taktar med forseinking før zero-copy-varsel.
- `stale_cqe_pct`: prosentdelen av seine fullføringar som blir liggjande att.
- `reclaim_every_tick`: kor mange taktar det går mellom kvar gjenvinning av ledige sider; null tyder avslått.
- `new`: roleg konfigurasjon utan feilinjeksjon; `Default` svarar til `new(0)`.
- `stress`: konfigurasjon med høg intensitet, 40 % omordning, 35 % korte overføringar, kort overføringsgrense på 64 byte, 15 % uttømming, 3 taktar varselforseinking, 30 % seine fullføringar og gjenvinning kvart 16. takt.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: overstyrer dei tilsvarande felta eitt for eitt.

`ChaosStat` lagrar teljarar: `submit_cnt` innsendingar, `complete_cnt` fullføringar, `reorder_cnt` omordningar, `short_io_cnt` korte overføringar, `enobufs_cnt` uttømmingar (både bassenguttømming og injisert uttømming blir talde), `zc_more_cnt` første fullføringar med `MORE`, `zc_notif_cnt` varselfullføringar, `cancel_cnt` pågåande oppgåver som blir droppa, `orphan_drop_cnt` frigjorde foreldrelause slot (både foreldrelause slot frigjorde ved fullføring og ikkje-adopterte endepunkt frigjorde ved destruering blir talde), `stale_cqe_injected_cnt` injiserte seine fullføringar, `stale_cqe_ignored_cnt` droppa seine fullføringar og `reclaim_page_cnt` gjenvunne sider.

`MOCK_ENOBUFS_MSG` er feilmeldinga som blir boren med når uttømming blir injisert; `is_enobufs` avgjer om ein feil er den injiserte, med vilkåret at han er `OutOfMemory` og at meldinga inneheld `ENOBUFS`.

### Topologi

`MockTopo` simulerer 2 NUMA-noder; kvar node har 2 ytingskjernar og 2 effektivitetskjernar, kvar ytingskjerne har 2 hyperthread-søsken, til saman 12 logiske prosessorar.

- `new` / `with_cpu_li` / `Default`: konstruerer eit standardoppsett, eller eit oppsett etter prosessorlista som kallaren gir.
- `reset_pin`: nullstiller kjernebindingsregistreringa for den gjeldande tråden.
- `Topology`: `probe` returnerer eit fast oppsett, `allowed_cpu_li` gir prosessorlista, `pin_current` registrerer den gjeldande prosessoren, og `pin_verify` kontrollerer registreringa.

### Vekking

`MockWake` er eit vekkehandtak på tvers av trådar og implementerer `RemoteWake`.

- `wake` / `wake_from_core`: aukar teljaren på eigartråden, og `wake_from_core` registrerer òg kjeldekjernen; på andre trådar kallar begge berre `Thread::unpark` og skriv ikkje om registreringstabellen.
- Vekkingar som kjem etter at drivaren er øydelagd, gjenopprettar ikkje registreringsoppføringar, og den trådlokale registreringstabellen blir ikkje liggjande att.
- `MockDriver::take_wake_record` les og nullstiller teljaren og den siste kjeldekjernen; `take_wake_cnt` returnerer berre teljaren og nullstiller òg den registreringa.

### Klokke

`MockClock` er ei monotonisk klokke som ikkje les operativsystemtid.

- `new`: blir ståande på nulltidspunktet.
- `now_ns` / `tick_cnt`: gjeldande nanosekundtal og talet på utførte steg.
- `advance` / `advance_ns`: flyttar fram etter eit tidsintervall eller eit tal nanosekund, med mettande addisjon.
- `step_tick`: flyttar fram det gitte talet nanosekund og aukar stegteljaren med éin.
- `Clock::now_ns`: har same namn som metoden på typen sjølv og blir vidaresend til same avlesing.

### Filsystem

`MockFs` er den reint minnebaserte implementasjonen bak `FsDriver`: rotkatalogen er `/`, stiar blir delte på `/` og `\` og `.` og `..` blir løyste opp, kvar open fil svarar til eit handtak, og kataloglistingar blir sorterte etter namn. `MockFile` er eit handtak med nummer og implementerer `Debug`.

- Ved opning blir `direct`, `create`, `create_new` og `truncate` kontrollerte; foreldrestien må vere ein katalog, og gjenteken oppretting returnerer `AlreadyExists`.
- Lesing og skriving kontrollerer løyve etter modusen frå opninga; tilleggsskriving hamnar på slutten av fila; skriving nullutvidar fila; `file_alloc` reserverer berre kapasitet; `file_set_len` justerer lengda.
- Katalogoperasjonar dekkjer oppretting, rekursiv oppretting, sletting av filer, sletting av tomme katalogar, omdøyting, katalogsynkronisering og listing; rotkatalogen kan ikkje slettast eller døypast om, og ei omdøyting kan ikkje flytte ein katalog inn i sitt eige undertre.
- Tilfelle som at ein sti ikkje er gyldig UTF-8, at eit område går utanfor adresserommet, eller at ein katalog ikkje er tom, blir avbilda til tilsvarande `io::ErrorKind`.

Den tilknytte typen `File` til `FsDriver` er `MockFile`, og metodane omfattar `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` og `fs_read_dir`.

`send_file_raw` på `SendFileDriver` les eit gitt område frå ei simulert fil og skriv det til eit straumendepunkt, og returnerer det faktiske talet på byte.

### Bufferpool og socket

`MockBufPool` blir oppretta av `NetDriver::buf_pool_new` og held eit fast tal nullinitialiserte blokker.

- `total_cap` / `buf_len` / `free_cnt`: samla tal på blokker, talet på byte per blokk og talet på ledige blokker no.
- Å ta ei blokk feilar med `ENOBUFS`, og injisert uttømming endar òg i same feil.
- `MockManagedBuf` er ei utlånt blokk: `as_slice` gir det initialiserte prefikset, `cap` gir heile blokk-kapasiteten, og han implementerer `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`; ved destruering blir blokka levert tilbake til poolen.

`MockSock` er eit socket-handtak registrert på drivaren. `MockUnboundSock` er eit handtak som drivaren har opna, men som enno ikkje er overlevert til event-loopet; `sock_adopt` kontrollerer drivaren og eigartråden, og framande handtak feilar med `Unsupported`; handtak som er tekne imot, men ikkje adopterte, blir registrerte når dei blir øydelagde på eigartråden, og drivaren frigjer endepunktet i neste steg.

`NetDriver` har metodane `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`; dei to metodane som tar over standardbibliotek-socketar, returnerer `Unsupported`.

`TcpDriver` dekkjer `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`; `tcp_connect_with` koplar først til og sender deretter bufferen.

`UdpDriver` dekkjer `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` og `udp_send_gso`, i tillegg til dei ikkje-blokkerande `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. Standard segmentnyttelast er 1472 byte, og midlertidige portar for datagram blir tildelte frå 50000.

`UdsDriver` dekkjer `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; tabellen over lyttande stiar sikrar at same sti berre kan bindast éin gong, og lokaladressa blir uttrykt med ei uspesifisert adresse.

### Utvida kaossimulering

- `ExtChaosCfg` og `ExtChaosStat`: injiserer høvesvis overløp for katalogvakt (`watch_overflow_pct`), omattordning (`watch_reorder_pct`), bytelåsekonflikt (`lock_conflict_pct`), tak for UDS-handtakkvotering (`handle_quota_cap`) og avkortning av kontrollmelding (`cmsg_trunc_pct`).
- Dekningskontrakt: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hardlenkar, softlenkar, områdelåsar, tidsstemple og vektorlesing/skriving), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, alle bevarer einkjerrne utan systemkall og er tilpassa Miri sine strenge kontrollar.
