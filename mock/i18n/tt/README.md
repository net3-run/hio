[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio билгеле хаос аркачасы – бер чәклә вакыйгалар циклы өчен кабатланучы хата кертү, чиста хәзерлек файл системасы һәм челтәр, шулай ук кул белән җигелә торган сәгать бирә. Ул тәмамлану тибындагы операцияләрнең тапшыруын, тәмамлануын, баш тартуын һәм кире алуын бер үк тест циклына җыя, шуңа нуль-копия, буфер ирәк алу һәм бит кире алу юлларын чын эчтәк булмыйка кабат-кабат тикшерү мөмкин.

## Төп үзенчәлекләр

- Бер чәклә хата кертү: барлык операцияләр бер үк потның драйверында тәртипкә кертелә, зурт буенча тәртипсез тәмамлау, кыска тапшыру, идарә ителгән буфер ташу һәм соңгырау тәмамлау кертелә.
- Битләнгән урын таблицасы: `PagedSlab` 4KB битләр аша 64 юлда урын тота, тулысыннан буш битләр экспоненциаль хәрәкәтле уртача савыт буенча цикл кире алу яки кул белән кире алу вакытында иреккә чыгара; кире алу `gen_floor` билгесен күтәрә, соңгырау тәмамлау кабатланган урынга тигәнми.
- Ике баскычлы нуль-копия: `tcp_send_zc` иртәрәк `MORE` белән тәмамланып ала, буфер әле эчтәктә тотыла, аннары `NOTIF` гына вазифаны яндырып шул ук блокны кире тапшыра; вазифа ташланганда `ManuallyDrop` билгесе иялекне урында калдыра, хәбәр илгә җиткәндә генә иреккә чыгара.
- Чиста хәзерлек аркача: `MockFs` каталог агачын һәм файл эчтәген саклый, `MockNet` байт түгәрәге аша агым чыгармаларын тоташтыра, датаграмма пакетлар белән җибәрү-алу, сегмент кире илгә җибәрү һәм ачык тыңсыту хәбәр итү билгесен әйли.
- Хәтердәге сигнал кирдереү: `SignalState` слот ирекле исемлеге аша `MockSignal` тыңлаучыларын саклый, `inject_signal` һәм `inject_signal_err` сигнал битмакасы буенча тапшыру һәм хата билгеләүне latch итә, бер-береннән соңгы `await` лар арасында вакыйгалар югалмый, система чакырулары һәм атомар командалар кирәкми.
- Кул белән җигелә торган сәгать: `MockClock` операцион система вакытын укыймый, тест циклы адымнар белән җигә, һәр адымда тулысыннан бер миллисекунд алга этерә.
- Зурт кабатлана ала: бер үк `ChaosCfg` зурты бер үк хата тәртибен тудыра, саналар һәм урын-бит үзгәрешләр адым-адым чагыштырыла ала.

## Файл урнашуы

| Файл                     | Эчтәк                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модуль чыгару, ачык интерфейс пакет тамырыннан кертелә.                                                    |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` һәм ocas бәйләнеш.                               |
| `src/clock.rs`           | `MockClock` һәм һәр миллисекундка нано-секунд даимие.                                                      |
| `src/wake.rs`            | `MockWake`, пот янындагы яндыру юлгаруы һәм драйвер номеры.                                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` һәм сигнал слоты ирекле исемлеге.                                |
| `src/topo.rs`            | `MockTopo` һәм бәяле 12 процессор урнашуы.                                                                 |
| `src/fs.rs`              | `MockFs` чиста хәзерлек каталог агачы һәм `MockFile` куллану ысулы.                                        |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` һәм `MockUnboundSock`.                              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, операцияләр тәртибе һәм төрле асинхрон вазифалар.                            |
| `examples/mock_chaos.rs` | Тулы демонстрация: топология, нуль-копия, баш тарту, файллар, ирәк алынган буфер, бит кире алу һәм сәгать. |

## Куллану һәм интерфейс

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

Тулы эшли ала торган демонстрация [examples/mock_chaos.rs](../../examples/mock_chaos.rs) кыскасында күрү мөмкин.

## Интерфейс

### Драйвер һәм платформа

`MockPlatform` `Platform` ны тормышка ашыра: `probe_topo` `MockTopo` кире кайтара, `new_driver` драйвер һәм яндыру куллану ысулын кире кайтара; бәйләнгән типлар `Topo`, `Wake` һәм `Driver` тиешенчә `MockTopo`, `MockWake` һәм `MockDriver` булып тора.

`MockDriver` бөтен тест циклының халәтен тотыла, генә аны тудырган потта гына кулланыла ала.

- `new` / `with_chaos`: `DriverCfg` буенча тын драйвер тудыра яки ачык хаос көйләве белән; икесе дә `Rc<Self>` һәм `MockWake` кире кайтара.
- `tick`: вакытлы тәртипне юлда исемлегә җибәрә һәм бер адым алга этерә, бу адымда тәмамланган операцияләр санын кире кайтара.
- `advance_clock` / `now_ns`: кул белән җигү яки симуляция вакытын уку.
- `chaos_stat`: саналар фотосын ала.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: юлда урыннар саны, 4KB битләр саны, код башлангыч һәм җыелмалы кире алынган битләр саны.
- `tcp_pair` / `uds_pair`: бер үзәклә тоташкан агым чыгармалар парын тудыра.
- `set_direct_supported`: буферсыз ачучы кабул итү яки итмәүне сайлый.
- `take_wake_cnt` / `take_wake_record`: яңы яндыруны укып нульгә китерә; соңгысы ия потта `wake_from_core` аша юлгарылган иң соңгы чыгу чәген дә кире кайтара.
- `Clock` ны тормышка ашыра: `now_ns` симуляция сәгатькә юнәлтелә.
- `IoDriver` ны тормышка ашыра: `flush_submit` вакытлы тәртипне күчерә, `submit_wait` бер адым алга этерә, `reclaim_idle` башлап ирек битләрне юнәлтеп кире ала, `local_wake` бу циклга күрсәтүче яндыру куллану ысулын кире кайтара.
- Шул ук вакытта `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` һәм `FsDriver` ны тормышка ашыра, файл һәм сокет соравларны бер үк юлда исемлегә тәртипкә кертә.

### Хаос көйләве һәм саналар

`ChaosCfg` хата ешлыгын тасвирлый, процент кырлары `with_*` ысулы белән көйләнгәндә 100 гә киселә.

- `seed`: кабатланучы ocas бәйләнеш зурты.
- `reorder_pct`: тәртипсез тәмамлау проценты.
- `short_io_pct`: тапшыру кыскартылу проценты.
- `short_max_len`: кыска тапшыруның иң зур байт саны.
- `enobufs_pct`: идарә ителгән буфер бүлеп бирүнең уңышсыз булу проценты.
- `zc_notif_delay_max`: нуль-копия хәбәреннән алда иң зур соңгырау тактлар саны.
- `stale_cqe_pct`: соңгырау тәмамлаулар калдыру проценты.
- `reclaim_every_tick`: һәр ничә такт саен ирек битләрне бер тапкыр кире ала, нуль – туктатуны аңлата.
- `new`: тын көйләү, хата кертелми; `Default` `new(0)` ка тигез.
- `stress`: югары көч көйләве, тәртипсезлек 40%, кыска тапшыру 35%, кыска тапшыру чиге 64 байт, ташу 15%, хәбәр соңгырау 3 такт, соңгырау 30%, һәр 16 тактта кире алу.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: кырны рәвеш рәвеш белән яңадан яза.

`ChaosStat` саналарны саклый: `submit_cnt` тапшыру саны, `complete_cnt` тәмамлау саны, `reorder_cnt` тәртипсезлек саны, `short_io_cnt` кыска тапшыру саны, `enobufs_cnt` ташу саны (күлмәк ташуы һәм кертелгән ташу бергә исәпләнә), `zc_more_cnt` `MORE` белән беренче тәмамлаулар саны, `zc_notif_cnt` хәбәр тәмамлаулары саны, `cancel_cnt` юлда вазифалар ташлануы саны, `orphan_drop_cnt` иреккә чыгарылган ятим урыннар саны (тәмамланганда иреккә чыгарылган ятим урыннар һәм иреккә чыгарылганда ияләнгән түгел чыгармалар бергә исәпләнә), `stale_cqe_injected_cnt` кертелгән соңгырау тәмамлаулар саны, `stale_cqe_ignored_cnt` ташланган соңгырау тәмамлаулар саны, `reclaim_page_cnt` кире алынган битләр саны.

`MOCK_ENOBUFS_MSG` – кертелгән ташу вакытында алып барылган хата хәбәре; `is_enobufs` хатаның шул кертелгән булуын тикшерә, шарт `OutOfMemory` һәм хәбәрдә `ENOBUFS` барлуы.

### Топология

`MockTopo` 2 бертөсле түгел хәзерлек мөрәҗәгат node'ын модельли, һәр node'та 2 өлешәү чәге һәм 2 энергия-тибәнле чәге бар, һәр өлешәү чәге 2 үтә-пот кардәшен алып бара, барлыгы 12 логик процессор.

- `new` / `with_cpu_li` / `Default`: башлангыч урнашу төзи яки чакыручы биргән процессор исемлеге буенча төзи.
- `reset_pin`: безнең потның чәккә бәйләү язмасын ташлый.
- `Topology`: `probe` бәяле урнашуны кире кайтара, `allowed_cpu_li` процессор исемлеген бирә, `pin_current` безнең процессорны яздыра, `pin_verify` язманы тикшерә.

### Яндыру

`MockWake` потлар аша яндыру куллану ысулы, `RemoteWake` ны тормышка ашыра.

- `wake` / `wake_from_core`: ия потта санну өсти, `wake_from_core` чыгу чәген дә яздыра; башка потта икесе дә бары тик `Thread::unpark` ны чакыра, юлгару таблицасын үзгәртми.
- Драйвер юк ителгәннән соң килгән яндыру юлгару элементын яңадан төзәми, пот янындагы юлгару таблицасы калып калмый.
- `MockDriver::take_wake_record` санну һәм иң соңгы чыгу чәген укый һәм нульгә китерә; `take_wake_cnt` бары тик саннуны кире кайтара, шул ук язманы нульгә китерә.

### Сәгать

`MockClock` – операцион система вакытын укымый торган бер карарлы сәгать.

- `new`: нуль мизгелдә тукта.
- `now_ns` / `tick_cnt`: безнең нано-секунд саны һәм үтәлгән адымнар саны.
- `advance` / `advance_ns`: вакыт арасы яки нано-секунд саны буенча алга этерә, туу өстәве белән.
- `step_tick`: бирелгән нано-секунд санын алга этерә һәм адымнарны бергә өсти.
- `Clock::now_ns`: үз ысулы белән ишәр атаклы, шул ук укылмага юнәлтелә.

### Файл системасы

`MockFs` – `FsDriver` арчасындагы чиста хәзерлек тормышка ашыру: тамыр каталог `/`, юллар `/` һәм `\` буенча бүленеп `.` һәм `..` аңлатыла, һәр ачык файлга бер куллану ысулы туры килә, каталог исемлеге исем буенча тәртипкә кертелә. `MockFile` – номеры булган куллану ысулы, `Debug` ны тормышка ашыра.

- Ачканда `direct`, `create`, `create_new` һәм `truncate` тикшерелә; әти юл каталог булырга тиеш, кабат тудыру `AlreadyExists` кире кайтара.
- Уку-язу ачкандагы режим буенча хокуклар тикшерелә; соңыннан яздыру файл ахырына төшә; яздыру файлны нуль белән киңәйтә; `file_alloc` бары тик сыйдырышлыкны саклый; `file_set_len` озынлыгын айкаштыра.
- Каталог гамәлләре тудыру, рекурсив тудыру, файлны ташлау, буш каталогны ташлау, исем үзгәртү, каталог синхронлау һәм исемлек чыгаруны каплый; тамыр каталогны ташлауга яки исмен үзгәртүгә ярамый, исмен үзгәртү каталогны үзенең агачы эченә күчерергә ярамый.
- Юл уңышлы UTF-8 булмау, аралык адрес киңлегеннән арып чыгу, каталог буш булмау кебек хәлләр тиешле `io::ErrorKind` кә салына.

`FsDriver` ның бәйләнгән типы `File` – `MockFile`, ысуллар арасында `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, шулай ук `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` бар.

`SendFileDriver` ның `send_file_raw` симуляция файлыннан билгеләнгән аралыкны укый һәм агым чыгармасына яза, чын байт санын кире кайтара.

### Буфер күлмәге һәм сокетлар

`MockBufPool` `NetDriver::buf_pool_new` аша тудырыла, бәяле сан нуль белән башланган блокларны саклый.

- `total_cap` / `buf_len` / `free_cnt`: блокләр гомуми саны, һәрблокка байт саны һәм безнең ирек саны.
- Блок алу уңышсыз булса `ENOBUFS` хәбәр ителә, кертелгән ташу да шул ук хатага юли.
- `MockManagedBuf` – ирәк бирелгән блок: `as_slice` башланган алгы өлешне бирә, `cap` бөтен блок сыйдырышлыгын бирә, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` һәм `SetLen` ны тормышка ашыра; иреккә чыгарылганда блок күлмәккә кире тапшырыла.

`MockSock` – драйверда юлгарылган сокет куллану ысулы. `MockUnboundSock` – драйвер ачкан, ләкин вакыйгалар циклына тапшырылмаган куллану ысулы; `sock_adopt` драйвер һәм ия потны тикшерә, чаралы куллану ысулы `Unsupported` хәбәр итә; кабул ителгән, ләкин ияләнгән түгел куллану ысулы ия потта иреккә чыгарылганда юлгарыла, драйвер киләсе адымда чыгарманы иреккә чыгара.

`NetDriver` ның ысуллары арасында `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` һәм `sock_close` бар, стандарт китапханә сокетларын кулына алучы ике ысул `Unsupported` кире кайтара.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown` ны каплый; `tcp_connect_with` башта тоташып, аннары буферне җибәрә.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` һәм `udp_send_gso` ны каплый, шулай ук торкармаучы `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` һәм `try_send_gso` бар. Башлангыч сегмент йөле 1472 байт, датаграмма вакытлы портлары 50000 дән бүлеп бирелә.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` ны каплый; юл тыңлау таблицасы бер үк юлның бер тапкыр гына бәяленүен тәэмин итә, яңы адрес мәгълүматсез адрес белән күрсәтелә.

### Хаос симуляциясен киңәйтү

- `ExtChaosCfg` һәм `ExtChaosStat`: директория тыңлау таштуы (`watch_overflow_pct`), тәртипсезлек (`watch_reorder_pct`), байт блокировкасы конфликты (`lock_conflict_pct`), UDS өлгечү квота чиге (`handle_quota_cap`) һәм контроль пакеты кисешүе (`cmsg_trunc_pct`) буенча аерым кирдереү.
- Тоткарлау шартлары: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, каты бәйләнеш, йомшак бәйләнеш, аралык блокировкасы, вакыт тамгалары һәм вектор уку-язу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` һәм `TtyDriver`, барысы да бер ядрода системалар чакыруысыз һәм Miri катгый тикшерүләренә яраклы.
