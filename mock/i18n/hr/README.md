[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Deterministički kaotični backend paketa hio, koji jednojezgrenoj petlji događaja pruža ponovljivu simulaciju kvarova, sustav datoteka isključivo u memoriji i mrežu, te sat s ručnim napredovanjem. Postavljanje, dovršavanje, poništavanje i povrat operacija tipa dovršak odvijaju se u istom testnom ciklusu, čime se staze nultokopiranja, posuđivanja rezervara i oporavka stranica mogu više puta provjeravati bez stvarne jezgre.

## Ključne značajke

- Simulacija kvarova na jednoj jezgri: sve operacije redovno se upisuju u pokretaču istog navoja, a prema sjemenu ubacuju se neredovni dovršeci, kratki prijenosi, iscrpljivanje upravljenih rezervara i kašnjeni dovršeci.
- Tablica stranica s slotovima: `PagedSlab` u stranicama od 4 KB smješta 64 slotova u tranzitu; potpuno prazne stranice oslobađaju se pri periodičnom ili ručnom oporavku prema razini eksponencijalne pokretne prosječne vrijednosti; oporavak podiže `gen_floor`, a kašnjeni dovršci ne pogoduju ponovno iskorištene slotove.
- Dvofazno nultokopiranje: `tcp_send_zc` prvo prima dovršak s oznakom `MORE`, pri čemu rezervar još drža jezgra, tek zatim `NOTIF` budi zadatak i vraća isti segment; kad se zadatak odbaci, `ManuallyDrop` žeton zadržava vlasništvo u slotu, a oslobađanje dolazi tek kad stigne obavijest.
- Backend isključivo u memoriji: `MockFs` pohranjuje hijerarhiju direktorija i sadržaj datoteka, `MockNet` povezuje točke toka putem prstenova bajtova; datograme podržavaju batch slanje i primanje, offload segmentacije i bit eksplicitne notifikacije o kongestiji.
- Injiciranje signala u memoriji: `SignalState` održava praćenje `MockSignal` pomoću slobodne liste slotova, `inject_signal` i `inject_signal_err` fiksiraju isporuku i kvarove prema bitmapi signala, bez gubitka događaja između uzastopnih `await`-ova, bez sustavnih poziva i atomskih uputa.
- Ručni sat: `MockClock` ne čita vrijeme operativnog sustava; testni ciklus ga napreduje po koracima, a pokretač na svakom koraku napreduje fiksno jedan milisekundu.
- Ponovljivost prema sjemenu: isto sjeme `ChaosCfg` generira istu sekvencu kvarova, a promjene brojača i stranica s slotovima mogu se poređati po koracima.

## Raspored datoteka

| Datoteka                 | Sadržaj                                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula; sva javna sučelja uvoze se iz korijena paketa.                                                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` i nasumična struja.                                           |
| `src/clock.rs`           | `MockClock` i konstanta nanosekundi po milisekundi.                                                                     |
| `src/wake.rs`            | `MockWake`, navojno lokalna registracija buđenja i oznaka pokretača.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` i slobodna lista signalkih slotova.                                |
| `src/topo.rs`            | `MockTopo` i fiksni raspored 12 procesora.                                                                              |
| `src/fs.rs`              | `MockFs` – čista hijerarhija direktorija u memoriji i ručka `MockFile`.                                                 |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` i `MockUnboundSock`.                                             |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, redovni popis operacija i razni asinkroni zadaci.                                         |
| `examples/mock_chaos.rs` | Potpuna demonstracija: topologija, nultokopiranje, poništavanje, datoteke, posuđeni rezervari, oporavak stranica i sat. |

## Korištenje i sučelja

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

Kompletan pokretan primjer nalazi se u [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Sučelja

### Pokretač i platforma

`MockPlatform` implementira `Platform`: `probe_topo` vraća `MockTopo`, `new_driver` vraća pokretač i ručku za buđenje; pridruženi tipovi `Topo`, `Wake` i `Driver` su `MockTopo`, `MockWake` i `MockDriver`.

`MockDriver` drži stanje cijelog testnog ciklusa i može se koristiti samo u navoju u kojem je stvoren.

- `new` / `with_chaos`: stvara smiren pokretač prema `DriverCfg` ili uz eksplicitnu kaotičnu konfiguraciju; oba vraćaju `Rc<Self>` i `MockWake`.
- `tick`: premješta privremeni redovni popis u popis operacija u tranzitu i napreduje jedan korak; vraća broj operacija dovršenih u tom koraku.
- `advance_clock` / `now_ns`: ručno napredovanje ili čitanje simuliranog vremena.
- `chaos_stat`: preuzimanje trenutka brojača.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: broj slotova u tranzitu, broj stranica od 4 KB, donja granica generacije i kumulativni broj oporavljenih stranica.
- `tcp_pair` / `uds_pair`: stvaranje para povezanih toki za streaming.
- `set_direct_supported`: odabire prihvaća li se otvaranje bez rezervara.
- `take_wake_cnt` / `take_wake_record`: čita i poništava lokalni zapis o buđenju; drugi također vraća zadnju jezgru izvora registriranu u vlasničkom navoju putem `wake_from_core`.
- Implementacija `Clock`: `now_ns` prosljeđuje na simulirani sat.
- Implementacija `IoDriver`: `flush_submit` premješta privremeni redovni popis, `submit_wait` napreduje jedan korak, `reclaim_idle` odmah oporavlja neaktivne stranice, `local_wake` vraća ručku za buđenje koja upućuje na ovaj ciklus.
- Istovremeno implementira `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` i `FsDriver`; zahtjevi datoteka i soketa upisuju se u isti popis operacija u tranzitu.

### Konfiguracija kaosa i brojači

`ChaosCfg` opisuje stope kvarova; postotna polja pri postavljanju putem metoda `with_*` ograničavaju se na 100.

- `seed`: sjeme za ponovljivu nasumičnu struju.
- `reorder_pct`: postotak neredovnih dovršaka.
- `short_io_pct`: postotak skraćenih prijenosa.
- `short_max_len`: maksimalan broj bajtova za kratki prijenos.
- `enobufs_pct`: postotak neuspješnih alokacija upravljenih rezervara.
- `zc_notif_delay_max`: maksimalni broj otkucaja kašnjenja obavijesti prije nultokopiranja.
- `stale_cqe_pct`: postotak ostavljenih kašnjenih dovršaka.
- `reclaim_every_tick`: na koliko otkucaja se oporavlja neaktivne stranice; nula znači isključeno.
- `new`: smirena konfiguracija bez ubacivanja kvarova; `Default` ekvivalentno je `new(0)`.
- `stress`: konfiguracija visokog intenziteta – nered 40 %, kratki prijenos 35 %, gornja granica kratkog prijenosa 64 bajta, iscrpljivanje 15 %, kašnjenje obavijesti 3 otkucaja, kašnjeni 30 %, oporavak svaki 16. otkucaj.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: pojedinačno prekrivanje odgovarajućih polja.

`ChaosStat` pohranjuje brojače: `submit_cnt` broj slanja, `complete_cnt` broj dovršavanja, `reorder_cnt` broj neredovnih, `short_io_cnt` broj kratkih prijenosa, `enobufs_cnt` broj iscrpljivanja (obuhvaća i iscrpljivanje rezervara i ubaceno iscrpljivanje), `zc_more_cnt` broj prvih dovršaka s `MORE`, `zc_notif_cnt` broj dovršaka obavijesti, `cancel_cnt` broj odbačenih zadataka u tranzitu, `orphan_drop_cnt` broj oslobodjenih samostalnih slotova (osloobljeni samostalni slotovi pri dovršavanju i oslobodjene neusvojene krajnje točke pri ugašavanju), `stale_cqe_injected_cnt` broj ubacenih kašnjenih dovršaka, `stale_cqe_ignored_cnt` broj odbačenih kašnjenih dovršaka, `reclaim_page_cnt` broj oporavljenih stranica.

`MOCK_ENOBUFS_MSG` je poruka o grešci prilikom ubacivanja iscrpljivanja; `is_enobufs` provjerava je li greška to ubaceno, uvjet je `OutOfMemory` i poruka sadrži `ENOBUFS`.

### Topologija

`MockTopo` simulira dva čvora s neusklađenim pristupom memoriji, svaki s 2 jezgre za performansu i 2 jezgre za energijsku efikasnost, svaka jezgra za performansu s 2 Hyperthreading brata – ukupno 12 logičkih procesora.

- `new` / `with_cpu_li` / `Default`: izgradnja zadanih rasporeda ili rasporeda prema popisu procesora koje je pozivnik dao.
- `reset_pin`: čisti zapise o vezivanju na jezgru za trenutni navoj.
- `Topology`: `probe` vraća fiksni raspored, `allowed_cpu_li` daje popis procesora, `pin_current` bilježi trenutni procesor, `pin_verify` provjerava bilješke.

### Buđenje

`MockWake` je ručka za buđenje između navoja, implementira `RemoteWake`.

- `wake` / `wake_from_core`: u vlasničkom navoju povećava brojač, `wake_from_core` bilježi i izvornu jezgru; u drugom navoju oba samo pozivaju `Thread::unpark` i ne mijenjaju registraciju.
- Buđenja koja stignu nakon ugašanja pokretača ne obnavljaju stavku registracije, a navojno lokalna tablica registracije ne ostaje.
- `MockDriver::take_wake_record` čita i poništava brojač i zadnju izvornu jezgru; `take_wake_cnt` vraća samo brojač, također poništavajući taj zapis.

### Sat

`MockClock` je monoton sat koji ne čita vrijeme operativnog sustava.

- `new`: zaustavlja se na nultom trenutku.
- `now_ns` / `tick_cnt`: trenutni broj nanosekundi i broj izvršenih koraka.
- `advance` / `advance_ns`: napredovanje po vremenskom intervalu ili broju nanosekundi, zasićeno zbrajanje.
- `step_tick`: napredovanje za zadani broj nanosekundi i povećanje brojača koraka za jedan.
- `Clock::now_ns`: istoimeno s ugrađenom metodom, prosljeđuje na isto čitanje.

### Sustav datoteka

`MockFs` je implementacija isključivo u memoriji iza `FsDriver`: korijenski direktorij je `/`, putanje se razdvajaju prema `/` i `\` te se rešavaju `.` i `..`, svaka otvorena datoteka odgovara jednoj ručki, popis direktorija sortiran je po imenu. `MockFile` je numerirana ručka, implementira `Debug`.

- Pri otvaranju provjerava se `direct`, `create`, `create_new` i `truncate`; roditeljska putanja mora biti direktorij, ponovno stvaranje vraća `AlreadyExists`.
- Čitanje i pisanje provjerava se prema modu otvaranja; pisanje u dodatak pada na kraj datoteke; pisanje null-proširuje datoteku; `file_alloc` samo rezervira kapacitet; `file_set_len` prilagođava duljinu.
- Operacije na direktorijima obuhvaćaju stvaranje, rekurzivno stvaranje, brisanje datoteke, brisanje praznog direktorija, preimenovanje, sinkronizaciju direktorija i učitavanje popisa; korijenski direktorij ne može se izbrisati niti preimenovati, preimenovanje ne smije premjestiti direktorij u vlastitu potpodhijerarhiju.
- Putanja nije ispravan UTF-8, raspon je van adresnog prostora, direktorij nije prazan – sve se to mapira na odgovarajuće `io::ErrorKind`.

Pridruženi tip `File` za `FsDriver` je `MockFile`; metode uključuju `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` u `SendFileDriver`u čita zadani raspon iz simulirane datoteke i upisuje ga u točku toka, vraća stvarni broj bajtova.

### Rezervuar bufera i soketi

`MockBufPool` stvara se putem `NetDriver::buf_pool_new`, pohranjuje fiksni broj nul-initializiranih segmenata.

- `total_cap` / `buf_len` / `free_cnt`: ukupan broj segmenata, broj bajtova po segmentu i trenutni broj slobodnih.
- Neuspješan uzimanje segmenata javlja `ENOBUFS`, ubaceno iscrpljivanje također vodi u istu grešku.
- `MockManagedBuf` je posuđeni segment: `as_slice` daje inicijalizirani prefiks, `cap` daje ukupni kapacitet segmenta, implementira `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` i `SetLen`; pri ugašanju vraća segment u rezervuar.

`MockSock` je ručka soketa registrirana u pokretaču. `MockUnboundSock` je ručka koju je pokretač otvorio, ali još nije predao petlji događaja; `sock_adopt` provjerava pokretač i vlasnički navoj, strana ručka javlja `Unsupported`; usvojene, ali neusvojene ručke registriraju se pri ugašanju u vlasničkom navoju, a pokretač oslobađa krajnju točku u sljedećem koraku.

`NetDriver` ima metode `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`; dvije metode koje preuzimaju soket iz standardne knjižnice vraćaju `Unsupported`.

`TcpDriver` pokriva `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`; `tcp_connect_with` prvo poveže, pa šalje rezervar.

`UdpDriver` pokriva `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` i `udp_send_gso`, te neblokirajuće `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` i `try_send_gso`. Zadani teret segmenta je 1472 bajta, privremene datogramne porte dodjeljuju se od 50000.

`UdsDriver` pokriva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; tablica putanja slušanja jamči da ista putanja može biti vezana samo jednom, lokalna adresa se izražava nedefiniranom adresom.

### Proširena kaosna simulacija

- `ExtChaosCfg` i `ExtChaosStat`: injiciraju prelijev poslušanja direktorija (`watch_overflow_pct`), nered (`watch_reorder_pct`), sukob bajtnih zaključanja (`lock_conflict_pct`), gornju granicu kvote UDS ručki (`handle_quota_cap`) i presijecanje kontrolnih poruka (`cmsg_trunc_pct`).
- Pokrivenost ugovora: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, tvrde veze, meke veze, rasponi zaključanja, vremenske oznake i vektorsko čitanje/pisanje), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` i `TtyDriver`, svi održavaju jednonukleusni režim bez sustavnih poziva i prilagođeni su strogoj Miri provjeri.
