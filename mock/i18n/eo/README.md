[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

La determinisma ĥaosa fono de hio alportas al la ununukla eventa ciklo reproducteblan defektan enprezon, pure-memorian dosiersistemon kaj reton, kaj mane antaŭpuŝatan horloĝon. Ĝi metas la submetadon, kompleton, nuligon kaj reokupadon de la kompletaj operacioj en la saman testciklon, tiel ke la vojoj de nulkopio, bufera prunto kaj paĝa reokupado povas esti ree kontrolitaj sen reala nuklo.

## Ĉefaj trajtoj

- Ununukla defekta enprezo: ĉiuj operacioj estas ordigitaj sur la sturilo de unu sama fadeno; laŭ semo enpreziĝas neorda kompleto, mallonga transigo, dungita bufera elĉerpiĝo kaj malfrua kompleto.
- Paĝita slotaro: `PagedSlab` en 4KB paĝoj enhavas 64 envojan sloton; tute malplenaj paĝoj estas liberigitaj laŭ ekspoenta movema meza akvoŝtupo dum perioda aŭ mana reokupado; reokupado levias `gen_floor`, kaj malfruaj kompletoj ne atingas reuzitajn slotojn.
- Dufaza nulkopio: `tcp_send_zc` unue ricevas kompleton kun `MORE`, kie la bufero ankoraŭ estas tenata de la nuklo; poste `NOTIF` vekas la taskon kaj redonas la saman blokon; kiam la tasko estas forlasita, la `ManuallyDrop` monereto tenas la posedaĵon en la sloton, kaj nur la alveno de la sciigo liberigas ĝin.
- Pure-memoria fono: `MockFs` tenas direktorian arbon kaj dosieran enhavon; `MockNet` kunligas flujajn finpunktojn per bajtaringo; datagramoj subtenas grupan sendadon kaj ricevadon, segmentan elŝargon kaj explicitan kongest-sciigan biton.
- Enmemoria signal-injekto: `SignalState` tenas liberliston de ŝlosiloj por la `MockSignal`-monitorado; `inject_signal` kaj `inject_signal_err` ŝlosas liveron kaj aŭgajn laŭ la signal-biagramo; inter sekvaj `await`-oj eventoj ne perdiĝas; sen sistemo-vokoj kaj atomaj instrukcioj.
- Mana horloĝo: `MockClock` ne legis operacisisteman tempon; la testciklo antaŭpuŝas ĝin paŝon post paŝo, kaj la sturilo antaŭpuŝas je unu milisekundo per paŝo.
- Semo reproductebla: la sama `ChaosCfg` semo produktas la saman defektan sekvon; kontiloj kaj slotpaĝaj ŝanĝoj povas esti komparitaj paŝo post paŝo.

## Dosieraj arangoj

| Dosiero                  | Enhavo                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulaj eksportaĵoj; ĉiuj publikaj interfacoj estas importitaj de la paka radiko.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` kaj hazarda fluo.                             |
| `src/clock.rs`           | `MockClock` kaj la nanosekunda konstanto por ĉiu milisekundo.                                           |
| `src/wake.rs`            | `MockWake`, fadena loka vek-registro kaj sturila numero.                                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` kaj la libera listo de signal-ŝlosiloj.                                |
| `src/topo.rs`            | `MockTopo` kaj fiksa 12-procesa aranĝo.                                                                 |
| `src/fs.rs`              | `MockFs` pure-memoria direktoria arbo kaj `MockFile` pozo.                                              |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` kaj `MockUnboundSock`.                           |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operacia vico kaj diversaj asinkronaj taskoj.                             |
| `examples/mock_chaos.rs` | Kompleta demonstrado: topologio, nulkopio, nuligo, dosieroj, prunta bufero, paĝa reokupado kaj horloĝo. |

## Uzado kaj interfacoj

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

Kompletan ruluman demonstradon vidu en [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfacoj

### Sturilo kaj platformo

`MockPlatform` implementas `Platform`: `probe_topo` revenas `MockTopo`, `new_driver` revenas sturilon kaj vek-pozon; la kointertitaj tipoj `Topo`, `Wake` kaj `Driver` estas respektive `MockTopo`, `MockWake` kaj `MockDriver`.

`MockDriver` tenas la tutaŭan staton de la testciklo kaj povas esti uzata nur en la fadeno, kiu ĝin kreas.

- `new` / `with_chaos`: laŭ `DriverCfg` krei trankvilan sturilon, aŭ kun eksplicita ĥaosa kunsigno; ambaŭ revenas `Rc<Self>` kaj `MockWake`.
- `tick`: meti la provizoran vicon en la envojan liston kaj antaŭpuŝi unu paŝon; revenas la nombron de operacioj plenigitaj en ĉi tiu paŝo.
- `advance_clock` / `now_ns`: mane antaŭpuŝi aŭ legi la simulan tempon.
- `chaos_stat`: preni kontilan enŝprucan bildon.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: nombro de envojaj slotoj, nombro de 4KB paĝoj, ĝenera fundamento kaj kumula nombro de reokupitaj paĝoj.
- `tcp_pair` / `uds_pair`: krei paron da konektitaj flujaj finpunktoj.
- `set_direct_supported`: elekti, ĉu akcepti senbujan malfermon.
- `take_wake_cnt` / `take_wake_record`: legi kaj nuli la lokan vek-registron; la lasta ankaŭ revenas la plej recentan fontan nuklon, registritan en la posedanto-fadeno per `wake_from_core`.
- Implementas `Clock`: `now_ns` transdonas al la simula horloĝo.
- Implementas `IoDriver`: `flush_submit` transloĝas la provizoran vicon, `submit_wait` antaŭpuŝas unu paŝon, `reclaim_idle` tuj reokupas liberajn paĝojn, `local_wake` revenas vek-pozon direktitan al ĉi tiu ciklo.
- Ankaŭ implementas `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` kaj `FsDriver`, metante dosierajn kaj ŝokajn petojn en la saman envojan liston.

### Ĥaosa kunsigno kaj kontiloj

`ChaosCfg` priskribas la defektan proporcilon; procentaj kampoj estas troncigitaj al 100 kiam ili estas agordataj per la `with_*` metodoj.

- `seed`: semo por reproductebla hazarda fluo.
- `reorder_pct`: procento de neorda kompleto.
- `short_io_pct`: procento de transigoj tranĉitaj al mallonga longeco.
- `short_max_len`: maksimuma bajaro por mallonga transigo.
- `enobufs_pct`: procento de dungitaj buferaj asignaj malsukcesoj.
- `zc_notif_delay_max`: maksimuma nombro da ritobatoj de malfruo antaŭ la nulkopia sciigo.
- `stale_cqe_pct`: procento de malfruaj kompletoj lasitaj en la sistemo.
- `reclaim_every_tick`: ĉiumalsup kiom da ritobatoj reokupi liberajn paĝojn; nulo indikas malŝaltiton.
- `new`: trankvila kunsigno, ne enprezas defektojn; `Default` ekivalas al `new(0)`.
- `stress`: alta-intensa kunsigno: neorda kompleto 40%, mallonga transigo 35%, mallonga limo 64 bajtoj, elĉerpiĝo 15%, sciiga malfruo 3 batoj, malfrua kompleto 30%, reokupo ĉiumalsup 16 batoj.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: kovri la korespondan kampon poste.

`ChaosStat` tenas la kontilojn: `submit_cnt` submetoj, `complete_cnt` kompletoj, `reorder_cnt` neordaj kompletoj, `short_io_cnt` mallongaj transigoj, `enobufs_cnt` elĉerpiĝoj (ambaŭ poka elĉerpiĝo kaj enpreza elĉerpiĝo estas nombrataj), `zc_more_cnt` unuaj kompletoj kun `MORE`, `zc_notif_cnt` sciigaj kompletoj, `cancel_cnt` forlasitaj envojaj taskoj, `orphan_drop_cnt` liberigitaj orfenaj slotoj (orfenaj slotoj liberigitaj dum kompleto kaj neatordigitaj finpunktoj liberigitaj dum detruiĝo estas nombrataj), `stale_cqe_injected_cnt` enprezitaj malfruaj kompletoj, `stale_cqe_ignored_cnt` forlasitaj malfruaj kompletoj, `reclaim_page_cnt` reokupitaj paĝoj.

`MOCK_ENOBUFS_MSG` estas la erara mesaĝo portata dum enpreza elĉerpiĝo; `is_enobufs` determinas, ĉu la eraro venas de tiu enprezo, la kondicio estas `OutOfMemory` kaj la mesaĝo enhavas `ENOBUFS`.

### Topologio

`MockTopo` simulas 2 nekoherentajn memoraksajn nodojn, ĉiu nodo havas 2 performancajn nuklojn kaj 2 energiefeajn nuklojn, ĉiu performanca nuklo havas 2 supertradajn fratojn, totalo 12 logikaj procesiloj.

- `new` / `with_cpu_li` / `Default`: konstrui la defaŭlan arangon, aŭ konstrui laŭ la procesa listo donita de la vokitanto.
- `reset_pin`: purigi la nuklo-ligan registron de la nuna fadeno.
- `Topology`: `probe` revenas fikan arangon, `allowed_cpu_li` donas la procan liston, `pin_current` registras la nunan procesilon, `pin_verify` kontrolas la registron.

### Vekigo

`MockWake` estas interfadena vek-pozo, implementas `RemoteWake`.

- `wake` / `wake_from_core`: en la posedanto-fadeno aldoni al la kontilo, `wake_from_core` ankaŭ registras la fontan nuklon; en alia fadeno ambaŭ nur vokas `Thread::unpark`, ne re-skrivas la registtablon.
- Vekoj, kiuj alvenas post la detruiĝo de la sturilo, ne rekonstruas registojn; la fadena loka registtablo ne stagnas.
- `MockDriver::take_wake_record` legas kaj nuligas la kontilon kaj la plej recentan fontan nuklon; `take_wake_cnt` nur revenas la kontilon, sed ankaŭ nuligas tiun registron.

### Horloĝo

`MockClock` estas monotona horloĝo, kiu ne legis operacisisteman tempon.

- `new`: halti ĉe la nul-momento.
- `now_ns` / `tick_cnt`: nuna nanosekunda nombro kaj nombro de faritaj paŝoj.
- `advance` / `advance_ns`: antaŭpuŝi laŭ tempa intervalo aŭ nanosekunda nombro, kun saturanta adicio.
- `step_tick`: antaŭpuŝi la donitan nanosekundan nombron kaj aldoni unu al la paŝnombro.
- `Clock::now_ns`: samnoma kun la propra metodo, transdonas al la sama lego.

### Dosiersistemo

`MockFs` estas la pure-memoria implemento malantaŭ `FsDriver`: la radika dosierujo estas `/`, vojoj estas dividataj laŭ `/` kaj `\` kaj rezolvitaj `.` kaj `..`, ĉiu malfermita dosiero respondas al pozo, dosierujaj listoj estas ordigitaj laŭ nomo. `MockFile` estas numerita pozo, implementas `Debug`.

- Ĉe malfermo kontroli `direct`, `create`, `create_new` kaj `truncate`; la gepatra vojo devas esti dosierujo, duplikata kreo revenas `AlreadyExists`.
- Leko kaj skribo kontrolas permesojn laŭ la malferma reĝimo; aldon-skrivo falas je la dosiera fino; skribo nul-etalas la dosieron; `file_alloc` nur rezervas kapaciton; `file_set_len` regulas la longecon.
- Dosierujaj operacioj kovras kreon, rekursivan kreon, forviŝon de dosieroj, forviŝon de malplenaj dosierujoj, renomigon, dosierujan sinkronigon kaj listigon; la radika dosierujo ne povas esti forviŝita aŭ renomigita, renomigo ne povas movi dosierujon en ĝian propran subarbron.
- Vojoj, kiuj ne estas valida UTF-8, intervaloj, kiuj translimas la adresan spacon, ne-malplenaj dosierujoj kaj similaj kazoj estas mapitaj al la korespondaj `io::ErrorKind`.

La kointertita tipo `File` de `FsDriver` estas `MockFile`; la metodoj inkludas `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` de `SendFileDriver` legas la donitan intervallon el la simula dosiero kaj skribas ĝin al la flua finpunkto, revenante la rean bajaran nombron.

### Bufara pozo kaj ŝokoj

`MockBufPool` estas kreata de `NetDriver::buf_pool_new` kaj tenas fiksan nombron da nulaj iniciitaj blokoj.

- `total_cap` / `buf_len` / `free_cnt`: totala nombro da blokoj, bajaro por ĉiu bloko kaj nuna nombro da liberaj.
- Malsukceso al la bloko donas `ENOBUFS`; la enpreza elĉerpiĝo atingas la saman eraron.
- `MockManagedBuf` estas prunta bloko: `as_slice` donas la iniciatan prefikson, `cap` donas la tutan blok kapaciton, implementas `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` kaj `SetLen`; dum detruiĝo la bloko estas redonata al la pozo.

`MockSock` estas ŝoka pozo registrita sur la sturilo. `MockUnboundSock` estas pozo malfermita de la sturilo sed ne ankoraŭ transdonita al la eventa ciklo; `sock_adopt` kontrolas la sturilon kaj la posedanto-fadenon, eksteraj pozoj donas `Unsupported`; akceptitaj sed ne atordigitaj pozoj estas registritaj dum la detruiĝo de la posedanto-fadeno, kaj la sturilo en la sekva paŝo liberigas la finpunkton.

La metodoj de `NetDriver` estas `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` kaj `sock_close`; la du metodoj, kiuj prenas ŝokojn el la normaj bibliotekoj, revenas `Unsupported`.

`TcpDriver` kovras `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`; `tcp_connect_with` unue konektas, poste sendas la buferon.

`UdpDriver` kovras `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` kaj `udp_send_gso`; plue ne blokaj `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` kaj `try_send_gso`. La defaŭta segmenta ŝargo estas 1472 bajtoj; provizoraj datagramaj pordoj estas asignataj ekde 50000.

`UdsDriver` kovras `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`; la voja aŭskult-tablo garantas, ke la sama vojo povas esti ligita nur unufoje; la loka adreso estas prezentita per nespecita adreso.

### Ekstenda kaosa simulado

- `ExtChaosCfg` kaj `ExtChaosStat`: respektive injekcas katalogan monitoran transbron (`watch_overflow_pct`), miksordon (`watch_reorder_pct`), bajtan lokkonflikton (`lock_conflict_pct`), UDS-klavkvotan limon (`handle_quota_cap`) kaj kontrol-mesaĝan trankegon (`cmsg_trunc_pct`).
- Kovra kontrakto: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, dura ligilo, mola ligilo, intervala ŝlosilo, tempomarko kaj vektora legado kaj skribo), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` kaj `TtyDriver`, ĉiuj restas unukernaj sen sistemo-vokoj kaj adaptitaj al la strikta Miri-kontrolo.
