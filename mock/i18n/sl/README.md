[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio-jev deterministični kaotični backend, ki enojedrovni zanki dogodkov ponuja reproducibilno vstavljanje napak, čisto pomnilniški datotečni sistem in omrežje ter ročno vodljivo uro. Oddajo, dokončanje, preklic in odzivanje operacij z dokončanjem postavi v isto preskusno zanko, da se poti brez kopiranja, posojila odseka pomnilnika in odzivanja strani lahko ponovno preverjajo brez resničnega jedra.

## Glavne značilnosti

- Enojedrovno vstavljanje napak: vse operacije se razporedijo v vrsto na gonilniku ene same niti, po semenu pa se vstavlja izrazokončno dokončanje, kratki prenos, izčrpanost upravljanega odseka in zamudno dokončanje.
- Stranska tabela odprtin: `PagedSlab` v straneh po 4 KB namesti 64 aktivnih odprtin; popolnoma prazne strani se po eksponentnem premičnem povprečju vode sproščajo ob periodičnem ali ročnem odzivanju; odzivanje dvigne `gen_floor`, zamudno dokončanje pa ne doseže ponovno uporabljene odprtine.
- Dvofazno brez kopiranja: `tcp_send_zc` najprej prejme dokončanje s `MORE`, odsek pomnilnika še vedno drži jedro, nato pa `NOTIF` zbudi nalog in vrne isti blok; ko se nalog zavrže, žeton `ManuallyDrop` lastništvo pušča v odprtini, obvestilo pa ga sprošči šele ob prihodu.
- Čisto pomnilniški backend: `MockFs` shrani drevo imenikov in vsebino datotek, `MockNet` s bajtnimi obroči poveže tokovne konce; datograme podpirajo pošiljanje in prejemanje v skupinah, odložitev segmentacije in bit za eksplicitno obvestilo o gneči.
- Vpis signala v pomnilniškem stanju: `SignalState` vzdržuje poslušanje `MockSignal` s prostim seznamom predalov; `inject_signal` in `inject_signal_err` po bitnem nizu signala z zaklepom oddateta prenos in napako; med zaporednimi `await`i se ne izgubi noben dogodek, brez klicev k sistemu in atomskih ukazov.
- Ročna ura: `MockClock` ne bere sistema časa, poganja ga preskusna zanka po korakih, gonilnik pa vsak korak napreduje natanko eno milisekundo.
- Reproducibilnost po semenu: isto seme `ChaosCfg` proizvede isto zaporedje napak, števci in spremembe odprtin ter strani so možno primerjati korak za korakom.

## Postavitev datotek

| Datoteka                 | Vsebina                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula; javni vmesniki se uvozijo z vrha paketa.                                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` in naključni tok.                            |
| `src/clock.rs`           | `MockClock` in konstanta za nanosekunde na milisekundo.                                                |
| `src/wake.rs`            | `MockWake`, nitno-lokalna registracija budenja in številka gonilnika.                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` in prosti seznam signalnih predalov.                                |
| `src/topo.rs`            | `MockTopo` in fiksna postavitev 12 predelovalnikov.                                                    |
| `src/fs.rs`              | `MockFs` – čisto pomnilniško drevo imenikov in ročica `MockFile`.                                      |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` in `MockUnboundSock`.                           |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, vrsta operacij in razni asinhroni nalogi.                                |
| `examples/mock_chaos.rs` | Celoten demo: topologija, brez kopiranja, preklic, datoteke, posojilo odseka, odzivanje strani in ura. |

## Uporaba in vmesnik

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

Celoten izvedljiv demo glejte v [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Vmesnik

### Gonilnik in platforma

`MockPlatform` implementira `Platform`: `probe_topo` vrne `MockTopo`, `new_driver` vrne gonilnik in ročico za buditve; asocirani tipi `Topo`, `Wake` in `Driver` so oziroma `MockTopo`, `MockWake` in `MockDriver`.

`MockDriver` drži celoten stanje preskusne zanke in je na voljo le v niti, ki ga je ustvarila.

- `new` / `with_chaos`: ustvari mirnega gonilnika po `DriverCfg` ali z eksplicitno kaotično nastavitev; oba vrnejo `Rc<Self>` in `MockWake`.
- `tick`: prenese zadoženo vrsto v seznam aktivnih in napreduje en korak, vrne število operacij, dokončanih v tem koraku.
- `advance_clock` / `now_ns`: ročno napreduje ali prebere simulirani čas.
- `chaos_stat`: prenese posnetek števcev.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: število aktivnih odprtin, število strani 4 KB, spodnja meja generacije in skupno število odzvanih strani.
- `tcp_pair` / `uds_pair`: ustvari povezano dvojico tokovnih koncev.
- `set_direct_supported`: izbere, ali se sprejema odpiranje brez odseka.
- `take_wake_cnt` / `take_wake_record`: prebere in niči lokalno zabeležko budenja; slednja vrne tudi zadnje izvorno jedro, registrirano v lastniški niti prek `wake_from_core`.
- Implementira `Clock`: `now_ns` posreduje simulirani uri.
- Implementira `IoDriver`: `flush_submit` premakne zadoženo vrsto, `submit_wait` napreduje en korak, `reclaim_idle` takoj odziva prazne strani, `local_wake` vrne ročico za buditve, ki kaže na to zanko.
- Hkrati implementira `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` in `FsDriver`; datotečne in vtične zahteve razporedi v isti seznam aktivnih.

### Kaotične nastavitve in števci

`ChaosCfg` opisuje stopnjo napak; odstotkovna polja se pri nastavljanju z metodami `with_*` obrežejo na 100.

- `seed`: seme reproducibilnega naključnega toka.
- `reorder_pct`: odstotek izrazokončnega dokončanja.
- `short_io_pct`: odstotek prekinjenih prenosov.
- `short_max_len`: največje število bajtov kratkega prenosa.
- `enobufs_pct`: odstotek neuspehov pri dodeli upravljanega odseka.
- `zc_notif_delay_max`: največje število zamudnih korakov pred obvestilom brez kopiranja.
- `stale_cqe_pct`: odstotek zapuščenih zamudnih dokončanj.
- `reclaim_every_tick`: vsakih koliko korakov se odziva prazne strani; nič pomeni izklopljeno.
- `new`: mirna nastavitev, ne vstavlja napak; `Default` je ekvivalentno `new(0)`.
- `stress`: intenzivna nastavitev – izrazokončno 40 %, kratki prenos 35 %, zgornja meja kratkega prenosa 64 B, izčrpanost 15 %, zamuda obvestila 3 koraki, zamudno 30 %, odzivanje vsakih 16 korakov.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: prekrivanje posameznih polj.

`ChaosStat` shranjuje števce: `submit_cnt` – število oddaj, `complete_cnt` – število dokončanj, `reorder_cnt` – število izrazokončnih, `short_io_cnt` – število kratkih prenosov, `enobufs_cnt` – število izčrpanosti (izčrpanost bazena in vstavljena izčrpanost se štejeta), `zc_more_cnt` – število prvih dokončanj s `MORE`, `zc_notif_cnt` – število dokončanj obvestil, `cancel_cnt` – število zavrženih aktivnih nalogov, `orphan_drop_cnt` – število sproščenih osamljenih odprtin (osamljene odprtine, sproščene ob dokončanju, ter neprevzeti konci, sproščeni ob razgradnji, se štejeta), `stale_cqe_injected_cnt` – število vstavljenih zamudnih dokončanj, `stale_cqe_ignored_cnt` – število zavrzennih zamudnih dokončanj, `reclaim_page_cnt` – število odzvanih strani.

`MOCK_ENOBUFS_MSG` je sporočilo o napaki, priloženo ob vstavljanju izčrpanosti; `is_enobufs` preveri, ali gre za to vstavljeno napako, pogoj je `OutOfMemory` in sporočilo vsebuje `ENOBUFS`.

### Topologija

`MockTopo` simulira 2 vozla z neenakomernim dostopom do pomnilnika (NUMA); vsako vozlo ima 2 jedri za zmogljivost in 2 jedra za energetsko učinkovitost, vsako jedro za zmogljivost pa ima 2 nitni brati – skupaj 12 logičnih predelovalnikov.

- `new` / `with_cpu_li` / `Default`: konstruira privzeto postavitev ali jo sestavi po seznamu predelovalnikov, ki ga poda klicatelj.
- `reset_pin`: počisti zapis vezave trenutne niti.
- `Topology`: `probe` vrne fiksno postavitev, `allowed_cpu_li` poda seznam predelovalnikov, `pin_current` zabeleži trenutnega predelovalnika, `pin_verify` preveri zapis.

### Bujenje

`MockWake` je ročica za buditve prek nit, implementira `RemoteWake`.

- `wake` / `wake_from_core`: v lastniški niti prišteva, `wake_from_core` zabeleži tudi izvorno jedro; v drugi niti oba kličeta le `Thread::unpark` in ne posegata v register.
- Budenja, ki pridejo po uničenju gonilnika, ne ponovno ustanovijo zapisov; nitno-lokalni register ne ostane.
- `MockDriver::take_wake_record` prebere in niči števila ter zadnji izvor; `take_wake_cnt` vrne le številko, prav tako pa to zabeležko niči.

### Ura

`MockClock` je monoton ura, ki ne bere sistema časa.

- `new`: postane na ničli.
- `now_ns` / `tick_cnt`: trenutno število nanosekund in izvedenih korakov.
- `advance` / `advance_ns`: napreduje za časovni interval ali število nanosekund, z nasičenim seštevanjem.
- `step_tick`: napreduje za podano število nanosekund in poveča število korakov za eno.
- `Clock::now_ns`: enako ime kot lastna metoda, posreduje v isto uro.

### Datotečni sistem

`MockFs` je čisto pomnilniška implementacija za `FsDriver`: korenski imenik je `/`, poti se delijo po `/` in `\` ter razrešijo `.` in `..`, vsaka odprta datoteka ustreza eni ročici, seznami imenikov so razvrščeni po imenu. `MockFile` je ročica s številko, implementira `Debug`.

- Ob odpiranju se preverijo `direct`, `create`, `create_new` in `truncate`; starševa pot mora biti imenik, ponovno ustvarjanje vrne `AlreadyExists`.
- Branje in pisanje preverjata dovoljenja po načinu odpiranja; dodajanje piše na konec datoteke; pisanje prazno razširi datoteko; `file_alloc` le rezervira prostornino; `file_set_len` prilagodi dolžino.
- Imeniške operacije pokrivajo ustvarjanje, rekurzivno ustvarjanje, brisanje datoteke, brisanje praznega imenika, preimenovanje, sinhronizacijo imenika in seznami; korenskega imenika ni mogoče izbrisati ali preimenovati, preimenovanje pa ne sme premakniti imenika v njegovo lastno poddrevo.
- Neveljavno UTF-8 pot, prekorakitev naslovne zasege, neprazen imenik in podobne okoliščine se preslikajo na ustrezne `io::ErrorKind`.

Asocirani tip `File` za `FsDriver` je `MockFile`; metode vključujejo `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` za `SendFileDriver` prebere podan razpon iz simulirane datoteke in ga zapiše v tokovni konec, vrne dejansko število bajtov.

### Bazen odsekov in vtičnice

`MockBufPool` ga ustvari `NetDriver::buf_pool_new`; hrani fiksno število ničlo inicializiranih blokov.

- `total_cap` / `buf_len` / `free_cnt`: skupno število blokov, število bajtov na blok in trenutno na voljo.
- Neuspeho prevzema bloka poroči `ENOBUFS`; vstavljena izčrpanost pride na isto napako.
- `MockManagedBuf` je izposojen blok: `as_slice` poda inicializirani prefiks, `cap` kapaciteto celotnega bloka; implementira `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` in `SetLen`; ob razgradnji vrne blok v bazen.

`MockSock` je vtična ročica, registrirana v gonilniku. `MockUnboundSock` je ročica, ki jo gonilnik odpre, a še ni prenesel dogodkovni zanki; `sock_adopt` preveri gonilnik in lastniško nit, tujo ročico poroči `Unsupported`; sprejete, a ne prevzete ročice se registrirajo ob razgradnji v lastniški niti, gonilnik pa naslednji korak sprosti konec.

Metode `NetDriver` so `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` in `sock_close`; dve metodi za prevzem standardnih knjižničnih vtičnic vrne `Unsupported`.

`TcpDriver` pokriva `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`; `tcp_connect_with` najprej vzpostavi povezavo, nato pošlje odsek.

`UdpDriver` pokriva `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` in `udp_send_gso`; ter neblokirajoče `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` in `try_send_gso`. Privzeta segmentna obremenitev je 1472 B, začasni vrati datogramov se dodeljujejo od 50000.

`UdsDriver` pokriva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`; miza poslušanja poti zagotavlja, da se ista pot veže le enkrat; lokalni naslov se izraža z neopredeljenim naslovom.

### Razširjena kaotična simulacija

- `ExtChaosCfg` in `ExtChaosStat`: oziroma vpisujejo preobremenitev spremljanja mape (`watch_overflow_pct`), premešanje (`watch_reorder_pct`), spore z zaklepi (`lock_conflict_pct`), omejitev kvote ročkov UDS (`handle_quota_cap`) in odrez krmilnih sporočil (`cmsg_trunc_pct`).
- Pokritost pogodbe: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, trdne povezave, mehke povezave, območni zaklepi, časovne značke ter vektorsko branje in pisanje), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` in `TtyDriver`; vse s enim jedrom brez klicev k sistemu in usklajene s strogimi preverjanji Miri.
