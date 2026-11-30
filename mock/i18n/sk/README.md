[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Deterministický chaos backend pre hio – poskytuje reprodukovateľné inekcie závad, čistý pamäťový súborový systém aj sieť a manuálne posúvané hodiny pre jednolúčový cyklus udalostí. Odoslanie, dokončenie, zrušenie aj uvoľňovanie dokončovateľných operácií sú zosúladené do jedného testovacieho cyklu, vďaka čomu je možné opakovane overiť cesty nulového prenosu, prenájmu buffrov aj uvoľňovania strán bez skutočného jadra.

## Hlavné vlastnosti

- Inekcia závad na jednom jadre: všetky operácie sa radia do frontu na jednom vlákne; podľa semienka sa vstrekuje rozporiadkové dokončovanie, krátky prenos, vyčerpanie spravovaných buffrov a opoždčené dokončenia.
- Stránkovaná tabuľka slotov: `PagedSlab` ukladá 64 slotov v behu do strán po 4 kB; úplne prázdne stránky sa uvoľňujú pri cyklickom alebo ručnom uvoľňovaní podľa hladiny exponentiálne posunutého priemeru (EWMA); uvoľnenie zvýši `gen_floor`, takže opoždčené dokončenia netrafia opätovne použité sloty.
- Dvojfázový nulový prenos: `tcp_send_zc` najprv dostane dokončenie s príznakom `MORE` – buffer ešte drží kernel – a až následne `NOTIF` prebudí úlohu a vráti ten istý buffer; ak sa úloha zahodí, token `ManuallyDrop` ponechá vlastníctvo v slote a uvoľní sa až po príchode notifikácie.
- Čistý pamäťový backend: `MockFs` ukladá strom adresárov a obsah súborov, `MockNet` spája koncové body prúdu cez bytové prstence; datagramy podporujú dávkové odosielanie a príjem, segmentáciu GSO aj explicitné bity ECN.
- Injekcia signálov v pamäťovom stave: `SignalState` udržiava monitorovanie `MockSignal` voľným zoznamom slotov, `inject_signal` a `inject_signal_err` zaiskujú doručovanie aj poruchy podľa bitmapy signálov, medzi po sebe idúcimi `await` nedochádza k strate udalostí, bez systémových volaní ani atómových pokynov.
- Manuálne hodiny: `MockClock` nečíta systémový čas; testovací cyklus ho posúva po krokoch a každý krok zvýši čas o jeden milisekundu.
- Reprodukcia podľa semienka: rovnaké semienko v `ChaosCfg` generuje rovnakú sekvenciu závad; počítadlá a zmeny strán slotov možno porovnávať krok za krokom.

## Rozmiestnenie súborov

| Súbor                    | Obsah                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exporty modulov; verejné rozhranie sa importuje z koreňa balíka.                                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` a náhodný prúd.                                |
| `src/clock.rs`           | `MockClock` a konštanta nanosekúnd na milisekundu.                                                       |
| `src/wake.rs`            | `MockWake`, vláknomiestny register budenia a číslo riadiaceho vlákna.                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` a voľný zoznam signálových slotov.                                |
| `src/topo.rs`            | `MockTopo` a fixné rozloženie 12 procesorov.                                                             |
| `src/fs.rs`              | `MockFs` – čistý pamäťový strom adresárov a úchytka `MockFile`.                                          |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` a `MockUnboundSock`.                              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, front operácií a rôzne asynchrónne úlohy.                                  |
| `examples/mock_chaos.rs` | Úplná ukážka: topológia, nulový prenos, zrušenie, súbory, prenajaté buffery, uvoľňovanie strán a hodiny. |

## Použitie a rozhranie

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

Úplnú funkčnú ukážku nájdete v [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Rozhranie

### Riadiaci prvok a platforma

`MockPlatform` implementuje `Platform`: `probe_topo` vráti `MockTopo`, `new_driver` vráti riadiaci prvok a úchytke na budenie; asociačné typy `Topo`, `Wake` a `Driver` sú `MockTopo`, `MockWake` a `MockDriver`.

`MockDriver` drží celý stav testovacieho cyklu a dá sa používať iba na vlákne, ktoré ho vytvorilo.

- `new` / `with_chaos`: vytvorí pokojný riadiaci prvok podľa `DriverCfg`, prípadne s explicitnou chaos konfiguráciou; obe vracajú `Rc<Self>` a `MockWake`.
- `tick`: vloží do frontu čakajúce operácie a posúva o jeden krok; vráti počet dokončených operácií v tomto kroku.
- `advance_clock` / `now_ns`: manuálne posúvanie alebo čítanie simulovaného času.
- `chaos_stat`: vráti snímku počítadiel.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: počet slotov v behu, počet strán 4 kB, spodná hranica generácie a kumulatívny počet uvoľnených strán.
- `tcp_pair` / `uds_pair`: vytvorí pair pripojených koncových bodov prúdu.
- `set_direct_supported`: zvolí, či sa má akceptovať otvorenie bez buffrovania.
- `take_wake_cnt` / `take_wake_record`: prečíta a vynuluje lokálne záznamy o budení; druhý vráti aj najnovšie zdrojové jadro, na ktorom sa `wake_from_core` zaregistrovalo na vlákne vlastníka.
- Implementácia `Clock`: `now_ns` prepošle na simulované hodiny.
- Implementácia `IoDriver`: `flush_submit` premiestni čakajúci front, `submit_wait` posúva o krok, `reclaim_idle` okamžite uvoľní idle stránky, `local_wake` vráti úchytke na budenie, ktorá ukazuje na tento cyklus.
- Zároveň implementuje `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` a `FsDriver`; požiadavky na súbory a sokety sa radia do toho istého frontu operácií v behu.

### Chaos konfigurácia a počítadlá

`ChaosCfg` popisuje miery závad; percentuálne polia sa pri nastavení metódami `with_*` orežú na 100.

- `seed`: semienko pre reprodukovateľný náhodný prúd.
- `reorder_pct`: percento rozporiadkového dokončovania.
- `short_io_pct`: percento skratených prenosov.
- `short_max_len`: maximálny počet bajtov pri skrátenej transmisii.
- `enobufs_pct`: percento neúspechov alokácie spravovaných buffrov.
- `zc_notif_delay_max`: maximálny počet taktov oneskorenia pred notifikáciou nulového prenosu.
- `stale_cqe_pct`: percento opoždčených dokončení, ktoré sa ponechajú.
- `reclaim_every_tick`: po kolko taktov sa uvoľnia idle stránky; nula znamená vypnuté.
- `new`: pokojná konfigurácia bez inekcie závad; `Default` je ekvivalentné `new(0)`.
- `stress`: intenzívna konfigurácia – 40 % rozporiadkovanie, 35 % skrátené prenosy, limit skráteného prenosu 64 B, 15 % vyčerpanie, oneskorenie notifikácie 3 takty, 30 % opoždčené dokončenia, uvoľňovanie každých 16 taktov.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: postupné prepísanie príslušných polí.

`ChaosStat` ukladá počítadlá: `submit_cnt` – počet odoslaní, `complete_cnt` – počet dokončení, `reorder_cnt` – počet rozporiadkov, `short_io_cnt` – počet skrátených prenosov, `enobufs_cnt` – počet vyčerpaní (zarátaný aj vyčerpanie poolu aj inekované vyčerpanie), `zc_more_cnt` – počet prvých dokončení s príznakom `MORE`, `zc_notif_cnt` – počet dokončení notifikáciou, `cancel_cnt` – počet zahodených úloh v behu, `orphan_drop_cnt` – počet uvoľnených osamelých slotov (zarátaný uvoľnenie osamelého slotu pri dokončení aj uvoľnenie neprebraného koncového bodu pri deštrukcii), `stale_cqe_injected_cnt` – počet injektovaných opoždčených dokončení, `stale_cqe_ignored_cnt` – počet zahodených opoždčených dokončení, `reclaim_page_cnt` – počet uvoľnených strán.

`MOCK_ENOBUFS_MSG` je správa o chybe priložená pri inekovanom vyčerpaní; `is_enobufs` overí, či je chyba práve touto injekciou – podmienkou je `OutOfMemory` a správa obsahuje `ENOBUFS`.

### Topológia

`MockTopo` simuluje 2 uzly s nehomogenným prístupom k pamäti (NUMA); každý uzel má 2 výkonné jadrá a 2 jadrá energetickej účinnosti, každé výkonné jadro má 2 súrodencov hyperthreadingu – spolu 12 logických procesorov.

- `new` / `with_cpu_li` / `Default`: vytvorí výchozie rozloženie, prípadne podľa zoznamu procesorov zadaného volajúcou stranou.
- `reset_pin`: vymaže záznam o viazaní jadra pre aktuálne vlákno.
- `Topology`: `probe` vráti fixné rozloženie, `allowed_cpu_li` vráti zoznam procesorov, `pin_current` zaznamená aktuálny procesor, `pin_verify` skontroluje záznam.

### Budenie

`MockWake` je medzivraková úchytka na budenie, implementuje `RemoteWake`.

- `wake` / `wake_from_core`: na vlákne vlastníka zvýši počítadlo; `wake_from_core` navyše zapíše zdrojové jadro; na inom vlákne oba volajú iba `Thread::unpark` a nemenia register.
- Budenie, ktoré príde po deštrukcii riadiaceho prvku, nevytvorí nový register; vláknomiestny register nenecháva rezíduum.
- `MockDriver::take_wake_record` prečíta a vynuluje počítadlá aj najnovšie zdrojové jadro; `take_wake_cnt` vráti iba počítadlo, pričom ten istý záznam sa tiež vynuluje.

### Hodiny

`MockClock` je monotonné hodiny, ktoré nečítajú systémový čas.

- `new`: zastavené na nule.
- `now_ns` / `tick_cnt`: aktuálny počet nanosekúnd a počet vykonaných krokov.
- `advance` / `advance_ns`: posúvanie o časový interval alebo o počet nanosekúnd, so sýteným sčítaním.
- `step_tick`: posúva o zadaný počet nanosekúnd a zvýši počet krokov o 1.
- `Clock::now_ns`: rovnaké meno ako vlastná metóda, prepošle na ten istý údaj.

### Súborový systém

`MockFs` je čistá pamäťová implementácia za `FsDriver`: koreňový adresár je `/`, cesty sa delia podľa `/` a `\` a rozuzľujú `.` a `..`; každý otvorený súbor má priradenú úchytku, zoznam adresárov sa triedi podľa mena. `MockFile` je číslovaná úchytka, implementuje `Debug`.

- Pri otváraní sa skúša `direct`, `create`, `create_new` a `truncate`; rodičovská cesta musí byť adresár, duplicitné vytvorenie vráti `AlreadyExists`.
- Čítanie a zápis kontroluje oprávnenia podľa režimu otvorenia; pripojenie na koniec píše na koniec súboru; zápis rozšíri súbor nulami; `file_alloc` iba rezervuje kapacitu; `file_set_len` upravuje dĺžku.
- Operácie s adresármi zahŕňajú vytvorenie, rekurzívne vytvorenie, mazanie súboru, mazanie prázdneho adresára, premenovanie, synchronizáciu adresára a zoznamovanie; koreňový adresár nie je možné zmazať ani premenovať; premenovanie nedovolí presunúť adresár do vlastného podstromu.
- Ak cesta nie je platné UTF-8, rozsah presiahne adresový priestor alebo adresár nie je prázdny, mapuje sa na príslušné `io::ErrorKind`.

Asociačný typ `File` pre `FsDriver` je `MockFile`; metódy zahŕňajú `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` pre `SendFileDriver` prečíta zadaný rozsah z simulovaného súboru a zapíše do koncového bodu prúdu; vráti skutočný počet bajtov.

### Pool buffrov a sokety

`MockBufPool` sa vytvára cez `NetDriver::buf_pool_new`; ukladá fixný počet nulovo inicializovaných blokov.

- `total_cap` / `buf_len` / `free_cnt`: celkový počet blokov, počet bajtov na blok a aktuálny počet voľných.
- Zlyhanie odberu bloku hlási `ENOBUFS`; inekované vyčerpanie vedie na tú istú chybu.
- `MockManagedBuf` je požičaný blok: `as_slice` vráti inicializovanú prednú časť, `cap` vráti kapacitu celého bloku; implementuje `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` a `SetLen`; pri deštrukcii vráti blok do poolu.

`MockSock` je socketová úchytka zaregistrovaná na riadiacom prvku. `MockUnboundSock` je úchytka, ktorú riadiaci prvok otvoril, ale ešte nepredal cyklu udalostí; `sock_adopt` skontroluje riadiaci prvok a vlákno vlastníka, cudzia úchytka hlási `Unsupported`; prijatá, ale neprebraná úchytka sa zaregistruje pri deštrukcii na vlákne vlastníka a riadiaci prvok v ďalšom kroku uvoľní koncový bod.

Metódy `NetDriver` sú `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`; dve metódy pre prevzatie zo štandardných socketov vracajú `Unsupported`.

`TcpDriver` pokrýva `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`; `tcp_connect_with` najprv pripojí a následne pošle buffer.

`UdpDriver` pokrýva `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` a `udp_send_gso`; navyše nieblokovacie `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` a `try_send_gso`. Výchozia veľkosť segmentu je 1472 B; dočasné porty pre datagramy sa priraďujú od 50000.

`UdsDriver` pokrýva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`; tabuľka naslúchania po ceste zaručí, že rovnaká cesta sa dá pripojiť iba raz; lokálna adresa sa označuje nepoužitou adresou.

### Rozšíraná simulácia chaosu

- `ExtChaosCfg` a `ExtChaosStat`: injekuia prebytku monitorovania adresárov (`watch_overflow_pct`), porušenia poradí (`watch_reorder_pct`), konfliktov byte-lockov (`lock_conflict_pct`), horného limitu kvóty UDS handlesov (`handle_quota_cap`) a orezania riadiacich správ (`cmsg_trunc_pct`).
- Zmluva o krytí: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, pevné odkazy, symbolicke odkazy, rozsahové zámky, časové pečiatky a vektorový vstup/výstup), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` a `TtyDriver`, všetky udržiavajú jednójadrový režim bez systémových volaní a sú prispôsobené prísnej kontrole Miri.
