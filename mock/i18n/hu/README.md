[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

A hio determinisztikus káosz háttényezője megrendezhető hibabefolyást, teljesen memóriában futó fájlrendszert és hálózatot, valamint kézzel előreújítható időegységet biztosít a magennyel végződő eseményhurok számára. Az időzített műveletek felajánlását, befejezését, megszüntetését és visszavonását ugyanabban a teszthurónban kezeli, így olyan útvonalakat, mint a nullás másolás, a gőzsír bérlése és a lap visszavonása, meg lehet itélni és újra ellenőrizni a valós kernelt nélkül.

## Fő jellemzők

- Magennyel hibabefolyás: minden művelet azon a szálon vezérelt sorban áll, az átadott számok alapján rendezetlen befejezést, rövid átvitelt, gondozott gőzsír kiégést és későbbi befejezést hoz létre.
- Lapszakasz-táblázat: a `PagedSlab` 4 KB-os lapokat használva 64 útközbeni szlotot tart, a teljesen üres lapokat az exponenciális mozgóátlagos szint alapján a ciklikus vagy kézi visszavonás során szabadítja fel; a visszavonás emelkedik a `gen_floor`, a későbbi befejezések nem találnak visszahasznált szlotot.
- Kétlépcsős nullás másolás: a `tcp_send_zc` először `MORE` megjelöléssel kap befejezést, a gőzsír még a kern által tartott, majd csak a `NOTIF` ébreszti fel a feladatot és adja vissza az ugyanazt a blokkot; a feladat eldobásakor a `ManuallyDrop` jegy a tulajdonjogot a szlotban hagyja, csak az értesítés érkezése után szabadítja fel.
- Teljesen memóriában futó háttényező: a `MockFs` a könyvtárfa és a fájltartalmat megtartja, a `MockNet` bájtkörkör üzenetküldéssel köti össze a folyamatos végpontok, a dátumgrámma támogat tömeges beküldést és felvételt, szakaszos lehordást és explicit zsebelt értesítés bitjét.
- Memóriahelyzetbeli szignálbeágyazás: a `SignalState` csatorna-szabadlistát használ a `MockSignal` figyelés fenntartásához; az `inject_signal` és az `inject_signal_err` a szignálbitmaska alapján rögzíti a szállításokat és a hibákat. Az egymást követő `await`-ek között nem marad esemény ki, nincs szükség sem rendszerhívásra, sem atomi utasításra.
- Kézi időegység: a `MockClock` nem olvassa az operációs rendszer időjét, a teszthurón lépésről lépésre halad előre, a vezérlő minden lépésben stabilan 1 milliszekundumot halad előre.
- Megrendezhető szám: az ugyanaz `ChaosCfg` szám ugyanazt a hibasorozatot hoz létre, a számlálók és a szlot-lapok változásai sorban meg lehet összehasonlítani.

## Fájlfelábra

| Fájl                     | Tartalom                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Csoportexport, a nyilvános interfészek mind a csomaggyökérből importáltak.                               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` és véletlenszerű folyam.                       |
| `src/clock.rs`           | `MockClock` és a milliszekundumnak megfelelő nanoszekundum-konstans.                                     |
| `src/wake.rs`            | `MockWake`, a szál lokális ébresztés-regisztráció és a vezérlő száma.                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` és a szignálcsatorna-szabadlista.                                |
| `src/topo.rs`            | `MockTopo` és a rögzített 12 processzoros felábra.                                                       |
| `src/fs.rs`              | `MockFs` teljesen memóriában futó könyvtárfa és `MockFile` kezelője.                                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` és `MockUnboundSock`.                             |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, műveleti sor és különböző aszinkron feladatok.                             |
| `examples/mock_chaos.rs` | Teljes bemutató: felábra, nullás másolás, megszüntetés, fájl, gőzsírbérlés, lapvisszavonás és időegység. |

## Használat és interfész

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

A teljesen futó bemutató megtekinthető [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfész

### Vezérlő és platform

A `MockPlatform` megvalósítja a `Platform`-ot: a `probe_topo` a `MockTopo`-t adja vissza, a `new_driver` a vezérlőt és az ébresztési kezelőt; a kapcsolódó típusok `Topo`, `Wake` és `Driver` a `MockTopo`, `MockWake` és `MockDriver`.

A `MockDriver` a teljes teszthurón állapotát tartja, csak azon a szálon használható, ahol meg lett hozva létre.

- `new` / `with_chaos`: a `DriverCfg` alapján csendes vezérlőt hoz létre, vagy explicit káoszkonfigurációt ad hozzá; mindkettő visszaadja az `Rc<Self>`-t és a `MockWake`-et.
- `tick`: az átállási sor minden elemét az útközbeni listába helyezi és lépést halad előre, visszaadja az előrehaladás során befejezett műveletek számát.
- `advance_clock` / `now_ns`: kézzel előrehaladás vagy a szimulált idő lekérdezése.
- `chaos_stat`: a számláló gyorskép visszaszerzése.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: útközbeni szlotok száma, 4 KB-os lapok száma, generációs alapot és halmozottan visszavont lapok száma.
- `tcp_pair` / `uds_pair`: csatlakozott folyamatos végpontok párjának létrehozása.
- `set_direct_supported`: választja ki, hogy a gőzsír nélküli nyitás elfogadja-e.
- `take_wake_cnt` / `take_wake_record`: a lokális ébresztési regisztráció leolvasása és nullázása; az utóbbi ugyanis azt is visszaadja, hogy a tulajdonosszálon legutóbb mely forrásmagot regisztrált a `wake_from_core` által.
- Megvalósítja a `Clock`: a `now_ns` a szimulált időegységre irányít.
- Megvalósítja az `IoDriver`: a `flush_submit` az átállási sorból átmozgat, a `submit_wait` egy lépést halad előre, a `reclaim_idle` a szabad lapokat azonnal visszavon, a `local_wake` a jelen huronra mutató ébresztési kezelőt ad vissza.
- Ugyanakkor megvalósítja a `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` és `FsDriver`-t, a fájl- és csatlókéréseket a jelen útközbeni listába helyezi.

### Káoszkonfiguráció és számolás

A `ChaosCfg` a hibaáratelet meghatározza, a százalékos mezők beállítása a `with_*` metódusokon keresztül 100-ra vágja.

- `seed`: a megrendezhető véletlenszerű folyam száma.
- `reorder_pct`: a rendezetlen befejezések százaléka.
- `short_io_pct`: a lecsapott átvitek százaléka.
- `short_max_len`: a rövid átvitelek maximális bájtszáma.
- `enobufs_pct`: a gondozott gőzsír felosztási hibák százaléka.
- `zc_notif_delay_max`: a nullás másolás értesítése előtti maximális késleltetési lépésszám.
- `stale_cqe_pct`: a későbbi befejezések meghagyásának százaléka.
- `reclaim_every_tick`: hány lépésenként szabadítja fel a szabad lapokat, null érték kikapcsol.
- `new`: csendes konfiguráció, nincs hibabefolyás; a `Default` egyenértékű a `new(0)`.
- `stress`: magas intenzitású konfiguráció, rendezetlen 40%, rövid átvitel 35%, rövid átvitel 64 bájt, kiégés 15%, értesítési késleltetés 3 lépés, későbbi 30%, minden 16 lépésben visszavonás.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: tétel szerint lefedi a megfelelő mezőket.

A `ChaosStat` számlálókat tárol: `submit_cnt` felajánlások száma, `complete_cnt` befejezések száma, `reorder_cnt` rendezetlen száma, `short_io_cnt` rövid átvitek száma, `enobufs_cnt` kiégések száma (a gőzsírtábla kiégése és a befolyások kiégése is számít), `zc_more_cnt` a `MORE` megjelöléssel rendelkező első befejezések száma, `zc_notif_cnt` értesítő befejezések száma, `cancel_cnt` útközbeni feladatok eldobásának száma, `orphan_drop_cnt` felszabadított árva szlotok száma (a befejezéskor felszabadított árva szlotok és a felbontáskor felszabadított örökbe nem fogott végpontok is számítanak), `stale_cqe_injected_cnt` befolyások által hozott későbbi befejezések száma, `stale_cqe_ignored_cnt` eldobott későbbi befejezések száma, `reclaim_page_cnt` visszavont lapok száma.

A `MOCK_ENOBUFS_MSG` a befolyásos kiégés során kívül töltődő hibaüzenet; a `is_enobufs` megállapítja, hogy a hiba egé a befolyásból ered, a feltétel az, hogy `OutOfMemory` és az üzenet tartalmazza a `ENOBUFS`-t.

### Felábra

A `MockTopo` 2 nem egységes memóriahozzáférésű csomópontot szimulál, minden csomópont 2 teljesítménymaggal és 2 energiahatékonyságú maggal rendelkezik, minden teljesítménymag 2 hyper-threading testvért tart, összesen 12 logikai processzor.

- `new` / `with_cpu_li` / `Default`: a szokásos felábra létrehozása, vagy a meghívó által megadott processzorlista alapján.
- `reset_pin`: a jelen szál magkötési regisztrációjának ürítése.
- `Topology`: a `probe` rögzített felábrat ad vissza, az `allowed_cpu_li` a processzorlistát adja meg, a `pin_current` a jelen processzort regisztrálja, a `pin_verify` ellenőrzi a regisztrációt.

### Ébresztés

A `MockWake` átsáli ébresztési kezelő, megvalósítja a `RemoteWake`.

- `wake` / `wake_from_core`: a tulajdonosszálon összegződik a számláló, a `wake_from_core` még a forrásmagot is regisztrálja; más szálokon mindkettő csak a `Thread::unpark`-ot hívja meg, nem módosítja a regisztrációs táblát.
- A vezérlő felbontása után érkező ébresztések nem hoznak létre új regisztrációs bejegyzést, a szál lokális regisztrációs tábla nem marad át.
- A `MockDriver::take_wake_record` leolvassa és nullázza a számlálót és a legutóbbi forrásmagot; a `take_wake_cnt` csak a számlálót adja vissza, szintén nullázza ezt a regisztrációt.

### Időegység

A `MockClock` az operációs rendszer időjét nem olvassa monoton időegység.

- `new`: a nulla időponton áll.
- `now_ns` / `tick_cnt`: a jelen nanoszekundum és a végrehajtott lépések száma.
- `advance` / `advance_ns`: időintervallum vagy nanoszekundum szerint előrehalad, saturált összeadás.
- `step_tick`: a megadott nanoszekundum előrehaladása és a lépésszám eggyel növelése.
- `Clock::now_ns`: ugyanazzal a névvel rendelkezik, mint a saját metódus, az ugyanaz mérőszámra irányít.

### Fájlrendszer

A `MockFs` a `FsDriver` mögött teljesen memóriában megvalósít: a gyökérkönyvtár `/`, az útvonal a `/` és `\` alapján választódik és a `.` és `..` alapján feloldódik, minden nyitott fájl egy kezelőhöz köt, a könyvtárlista név szerint van rendezve. A `MockFile` számozott kezelő, megvalósítja a `Debug`.

- Nyitáskor ellenőrzi a `direct`, `create`, `create_new` és `truncate`; a szülő útvonalnak könyvtárnak kell lennie, az ismételten létrehozás a `AlreadyExists`-t ad vissza.
- Az írás-olvasás a nyitási mód alapján ellenőrzi a jogosultságokat; a hozzáadás a fájl végére esik; az írás nullával szélesíti a fájlt; a `file_alloc` csak a kapacitást reservel; a `file_set_len` a hosszt állítja be.
- A könyvtári műveletek lefedik a létrehozást, a rekurzív létrehozást, a fájl törlését, az üres könyvtár törlését, az átnevezést, a könyvtár összehangolását és a felsorolást; a gyökérkönyvtár nem törölhető és nem átnevezhető, az átnevezés nem helyezheti a könyvtárt a saját alszerkőjébe.
- Az útvonal nem megfelelő UTF-8, a tartomány az címtér kiszárítása, a nem üres könyvtár stb. a megfelelő `io::ErrorKind`-re átmappolodik.

A `FsDriver` kapcsolódó típusa `File` a `MockFile`, a metódusok között szerepel a `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, valamint a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

A `SendFileDriver` `send_file_raw` metódusa a megadott tartományt olvassa a szimulált fájlból és írja a folyamatos végpontra, visszaadja az valós bájtszámot.

### Gőzsírtálca és csatló

A `MockBufPool` a `NetDriver::buf_pool_new` által hoz létre, rögzített számú nullázott blokkot tart.

- `total_cap` / `buf_len` / `free_cnt`: a blokkok teljes száma, minden blokk bájtszáma és a jelenlegi szabad száma.
- A blokk kivétele sikere a `ENOBUFS`-t jelenti, a befolyásos kiégés is ugyanazt a hibát eredményezi.
- A `MockManagedBuf` bérelt blokk: a `as_slice` a kezdeményezett előtagot adja meg, a `cap` a teljes blokk kapacitását adja meg, megvalósítja a `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` és `SetLen`; a felbontáskor visszaadja a blokkot a tálcához.

A `MockSock` a vezérlőn regisztrált csatlókezelő. A `MockUnboundSock` a vezérlő által nyitott, de még nem átadott az eseményhuron kezelő; a `sock_adopt` ellenőrzi a vezérlőt és a tulajdonosszált, külső kezelők a `Unsupported`-ot adják vissza; a megfogott, de még nem örökbe fogott kezelőket a tulajdonosszál felbontásakor regisztrálják, a vezérlő a következő lépésben szabadítja fel a végpontokat.

A `NetDriver` metódusai között szerepel a `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` és `sock_close`, a két standard könyvtári csatlóból átvételező metódus visszaadja a `Unsupported`.

A `TcpDriver` lefedi a `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`; a `tcp_connect_with` először csatlakozik, majd elküldi a gőzsírt.

A `UdpDriver` lefedi a `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` és `udp_send_gso`, továbbá a nem blokkoló `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` és `try_send_gso`. A szokásos szakaszos teher 1472 bájt, a dátumgrámma ideiglenes portja 50000-ről kerül megosztásra.

A `UdsDriver` lefedi a `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown`; az útvonal-figyelési táblázat biztosítja, hogy az ugyanaz útvonal csak egyszer köthető, a lokális címet a megadhatatlan cím jelenti.

### Kiterjesztett kaoszszimuláció

- `ExtChaosCfg` és `ExtChaosStat`: külön-külön beágyaznak könyvtárfigyelő túlfolyást (`watch_overflow_pct`), sorrendzavart (`watch_reorder_pct`), bájt-zárolási konfliktust (`lock_conflict_pct`), UDS-kezelő-kvótahatárt (`handle_quota_cap`) és vezérlőüzenet-truncálást (`cmsg_trunc_pct`).
- Lefedettségi szerződések: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, keménylinke, szoftlinke, tartományi zárolás, időbélyeg és vektoros olvasás-írás), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` és `TtyDriver`, mindegyik egymagos, rendszerhívás nélkül, és Miri szigorú ellenőrzéshez igazítva.
