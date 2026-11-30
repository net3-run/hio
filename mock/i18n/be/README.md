[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Дэцэрмінаваны хаатычны бэкэнд hio: прадаўляе аднаваму цыклу падзей рэпрадуктуючае ўстаўленне памылак, фільзавую сістэму і сетку, якія працуюць толькі ў памяці, а таксама гадзіну з ручным адсчэпленнем. Ён замяшчае паданне, завяршэнне, адмену і перапрацоўка аперацый тыпу завяршэнне ў адным тэставым цыкле, каб сцежкі нульвога капіявання, ўзнаўлення буфераў і перапрацоўкі старонак можна было шматразова праверваць без сапраўднага ядра.

## Асноўныя асаблівасці

- Устаўленне памылак у аднавым ядры: усе аперацыі чаруюцца на драйверзе ў адным патоку; па насенні ўстаўляюцца хаатычнае завяршэнне, кароткія перадачы, вяршэнне ўпраўляемых буфераў і запаздалае завяршэнне.
- Пажынавальная табліца слотаў: `PagedSlab` утрымлівае 64 слотаў у ходзе на старонцы 4 КБ; цалкам пустыя старонкі звольняюцца пры цыклічнай ці ручной перапрацоўцы паводле ўзроўню экспанэнцыяльнага рухомага сярэдняга; перапрацоўка паднімае `gen_floor`, і запаздалае завяршэнне не трапляе ў паўторна выкарыстаны слот.
- Нульвае капіяванне ў двухэтапавым рэжыме: `tcp_send_zc` спачатку атрымлівае завяршэнне з пазнакай `MORE`, буфер усё яшчэ трымаецца ядром, потым `NOTIF` прачыняе задыненне і вяртае тую ж частку; калі задыненне скідаецца, талон `ManuallyDrop` пакідае ўласнасць у слоце, і свабодзіцца толькі пасля атрымання паведамлення.
- Чыста ў-памяці бэкэнд: `MockFs` захоўвае дрэ каталогаў і змест файлаў, `MockNet` злучае паточныя канцы з дапамогай баітавых кольцаў; датаграмы падтрымліваюць пакетнае атрыманне і перадачу, адгрузку сегментаў і яўныя біты паведамлення пра згусценне.
- Інекцыя сігналаў у памяці: `SignalState` падтрымлівае назіранне за `MockSignal` праз свабодны спіс слотаў, `inject_signal` і `inject_signal_err` фіксуюць дастаўку і збоі паводле бітровага малюнка сігналаў, без страты падзей паміж паслядоўнымі `await`, без сістэмных выклікаў і атамных інструкцый.
- Ручная гадзіна: `MockClock` не чытае час аператыўнай сістэмы; яна рухаецца па кроках тэставага цыкла, і драйвер на кожны крок рухае яе на адну мілісекунду.
- Рэпрадуктыўнасць па насенні: тое ж насенне `ChaosCfg` генеруе тую ж паслядоўнасць памылак; змены лічэннікаў і слотаў-старонак можна параўноўваць паслядоўна.

## Укладка файлаў

| Файл                     | Змест                                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Экспарт модуляў; усія публічныя інтэрфейсы імпартаваны з кораня пакета.                                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` і выпадковы паток.                                           |
| `src/clock.rs`           | `MockClock` і канстанта наносекунд за мілісекунду.                                                                     |
| `src/wake.rs`            | `MockWake`, паток-лакальныя рэгістрацыі прачонання і нумарацыя драйвераў.                                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` і свабодны спіс слотаў сігналаў.                                |
| `src/topo.rs`            | `MockTopo` і фіксаваная схема з 12 працэсарамі.                                                                        |
| `src/fs.rs`              | `MockFs` — дрэ каталогаў у памяці і дэскарыптары `MockFile`.                                                           |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` і `MockUnboundSock`.                                            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, чарга аперацый і розныя асінхронныя задыненні.                                           |
| `examples/mock_chaos.rs` | Поўная дэманстрацыя: топалогія, нульвае капіяванне, адмена, файлы, ўзнаўленыя буферы, перапрацоўка старонак і гадзіна. |

## Выкарыстанне і інтэрфейсы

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

Поўная працаздольная дэманстрацыя: [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Інтэрфейсы

### Драйвер і платформа

`MockPlatform` рэалізуе `Platform`: `probe_topo` вяртае `MockTopo`, `new_driver` вяртае драйвер і дэскарыптар прачонання; асацыяваныя тыпы `Topo`, `Wake` і `Driver` — гэта `MockTopo`, `MockWake` і `MockDriver` адпаведна.

`MockDriver` захоўвае ўвесь стан тэставага цыкла і можа выкарыстоўвацца толькі ў патоку, у якім ён быў створаны.

- `new` / `with_chaos`: стварае спакойны драйвер паводле `DriverCfg` або з яўнай хаатычнай канфігурацыяй; абодва вяртаюць `Rc<Self>` і `MockWake`.
- `tick`: пераносіць часовы чарог у спіс у ходзе і рухае на адзін крок; вяртае колькасць аперацый, завершаных на гэтым кроку.
- `advance_clock` / `now_ns`: ручнае адсчэпленне або чытанне мадэльнага часу.
- `chaos_stat`: атрымлівае сцэнку лічэннікаў.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: колькасць слотаў у ходзе, колькасць старонак 4 КБ, пачатковы нумар пакалення і агульная колькасць перапрацаваных старонак.
- `tcp_pair` / `uds_pair`: стварае пару ўзаемна падключаных паточных канцоў.
- `set_direct_supported`: вызначае, ці прымаецца адкрыццё без буфера.
- `take_wake_cnt` / `take_wake_record`: чытаюць і ачышчаюць лакальны запіс прачонання; другі аداзвае таксама апошняе ядро-крыніцу, зарэгістраванае ў уладным патоку праз `wake_from_core`.
- Рэалізуе `Clock`: `now_ns` пераносіцца ў мадэльную гадзіну.
- Рэалізуе `IoDriver`: `flush_submit` пераносіць часовы чарог, `submit_wait` рухае на адзін крок, `reclaim_idle` неадкладна перапрацоўвае свабодныя старонкі, `local_wake` вяртае дэскарыптар прачонання на гэты цыкл.
- Таксама рэалізуе `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` і `FsDriver`; запыты да файлаў і сакетаў чаруюцца ў тым жа спісе у ходзе.

### Канфігурацыя хаосу і лічэнне

`ChaosCfg` апісвае хуткасці памылак; працэнтныя палі пры ўстаўленні праз метады `with_*` абрэзаюцца да 100.

- `seed`: насенне рэпрадуктуючага выпадковага патоку.
- `reorder_pct`: працэнт хаатычнага завяршэння.
- `short_io_pct`: працэнт перадач, якія абрэзаюцца.
- `short_max_len`: максімальная колькасць байтоў для кароткіх перадач.
- `enobufs_pct`: працэнт няўдалых выдзяленняў упраўляемых буфераў.
- `zc_notif_delay_max`: максімальная колькасць тактаў затрымкі перад паведамленнем нульвога капіявання.
- `stale_cqe_pct`: працэнт пакінутых запаздалых завяршэнняў.
- `reclaim_every_tick`: кожныя столькі тактаў выконваецца перапрацоўка свабодных старонак; нуль азначае, што функцыя выключана.
- `new`: спакойная канфігурацыя, без ўстаўлення памылак; `Default` эквівалентна `new(0)`.
- `stress`: канфігурацыя высокай інтэнсіўнасці: хаатычнае завяршэнне 40 %, кароткія перадачы 35 %, мяжа кароткіх перадач 64 байты, вяршэнне 15 %, затрымка паведамлення 3 такты, запазненне 30 %, перапрацоўка кожныя 16 тактаў.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: паасобнае перапісанне адпаведных палёў.

`ChaosStat` захоўвае лічэннікі: `submit_cnt` — колькасць паданняў, `complete_cnt` — колькасць завяршэнняў, `reorder_cnt` — колькасць хаатычных завяршэнняў, `short_io_cnt` — колькасць кароткіх перадач, `enobufs_cnt` — колькасць вяршэнняў (лічацца і вяршэнне пулу, і ўстаўленае), `zc_more_cnt` — колькасць першых завяршэнняў з `MORE`, `zc_notif_cnt` — колькасць паведамляльных завяршэнняў, `cancel_cnt` — колькасць адмененых задыненняў у ходзе, `orphan_drop_cnt` — колькасць свабодных слотаў, якія выдаленыя (лічацца і слоты, выдаленыя пры завяршэнні, і няпрынятыя канцы, выдаленыя пры разбурэнні), `stale_cqe_injected_cnt` — колькасць устаўленых запаздалых завяршэнняў, `stale_cqe_ignored_cnt` — колькасць адкінутых запаздалых завяршэнняў, `reclaim_page_cnt` — колькасць перапрацаваных старонак.

`MOCK_ENOBUFS_MSG` — гэта паведамленне пра памылку, якое суправаджае ўстаўленае вяршэнне; `is_enobufs` вызначае, ці з'яўляецца памылка гэтым устаўленнем: умова — `OutOfMemory` і паведамленне змяшчае `ENOBUFS`.

### Топалогія

`MockTopo` мадэлюе 2 вузлы з неадноўным доступам да памяці, кожны з 2 ядрамі пераважнага тыпу і 2 ядрамі энергаэфектыўнасці; кожнае ядро пераважнага тыпу мае 2 SMT-старшаўскія ядзеры; усяго 12 лагічных працэсароў.

- `new` / `with_cpu_li` / `Default`: стварае зыхоўную схему або па спісе працэсароў, перададзеным кліентам.
- `reset_pin`: ачышчае запіс аб прывязцы да ядра ў бягучым патоку.
- `Topology`: `probe` вяртае фіксаваную схему, `allowed_cpu_li` дае спіс працэсароў, `pin_current` запісвае бягучы працэсар, `pin_verify` правервае запіс.

### Прачонанне

`MockWake` — гэта міжпатаковы дэскарыптар прачонання, які рэалізуе `RemoteWake`.

- `wake` / `wake_from_core`: у уладным патоку дадаюць лічэнне, `wake_from_core` таксама запісвае ядро-крыніцу; у іншым патоку абодва выклікаюць толькі `Thread::unpark` і не мяняюць рэгістр.
- Прачонанне, якое прыходзіць пасля разбурэння драйвера, не перастварае запіс у рэгістры; паток-лакальны рэгістр не застаецца.
- `MockDriver::take_wake_record` чытае і ачышчае лічэнне і апошняе ядро-крыніцу; `take_wake_cnt` вяртае толькі лічэнне, таксама ачышчае гэты запіс.

### Гадзіна

`MockClock` — гэта манатонная гадзіна, якая не чытае час аператыўнай сістэмы.

- `new`: спыняецца на нулевым моманце.
- `now_ns` / `tick_cnt`: бягучая колькасць наносекунд і выкананых крокаў.
- `advance` / `advance_ns`: рухае па інтэрвале часу або па колькасці наносекунд, з насычаным даданнем.
- `step_tick`: рухае на зададзеную колькасць наносекунд і павялічвае лік крокаў на адзін.
- `Clock::now_ns`: той жа назва, што і ўласны метад; пераносіцца ў тое ж значэнне.

### Фільзавая сістэма

`MockFs` — гэта чыста ў-памяці рэалізацыя за `FsDriver`: каранёвы каталог — `/`, шляхі разбіваюцца па `/` і `\` і спрашчаюцца `.` і `..`; кожны адкрыты файл мае свой дэскарыптар, спісы каталогаў сартаваюцца па назвах. `MockFile` — гэта нумараваны дэскарыптар, які рэалізуе `Debug`.

- Пры адкрыцці правяраюцца `direct`, `create`, `create_new` і `truncate`; бацькоўскі шлях павінен быць каталогом, паўторнае стварэнне вяртае `AlreadyExists`.
- Чытанне і запіс правяраюць дазволы паводле рэжыму адкрыцця; дадаванне запісваецца ў канец файла; запіс расцягвае файл нулямі; `file_alloc` рэзервуе толькі ёмістасць; `file_set_len` карэктуе даўжыню.
- Аперацыі з каталогамі ўключаюць стварэнне, рэкурсівнае стварэнне, выдаленне файлаў, выдаленне пустых каталогаў, пераіменаванне, сінхранізацыю каталогаў і вылічэнне; каранёвы каталог нельга выдаліць ці пераіменаваць, каталог нельга перанесці ў сваё ж паддрэва.
- Шлях, які не з'яўляецца правільным UTF-8, перавыхад за межы прасторы адрасаў, непусты каталог і іншыя выпадкі мапуецца ў адпаведныя значэнні `io::ErrorKind`.

Асацыяваны тып `File` для `FsDriver` — гэта `MockFile`; метады ўключаюць `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а таксама `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` у `SendFileDriver` чытае зададзены дыяпазон з мадэльнага файла і запісвае ў паточны канец; вяртае рэальную колькасць байтоў.

### Пул буфераў і сакеты

`MockBufPool` ствараецца праз `NetDriver::buf_pool_new` і захоўвае фіксаваную колькасць нулявых блокаў.

- `total_cap` / `buf_len` / `free_cnt`: агульная колькасць блокаў, колькасць байтоў у блоку і бягучая колькасць свабодных.
- Няўдалае атрыманне блока вяртае `ENOBUFS`; устаўленае вяршэнне таксама прыводзіць да тае ж памылкі.
- `MockManagedBuf` — гэта ўзнаўлены блок: `as_slice` дае ініцыяваны прэфікс, `cap` дае поўную ёмістасць блока; рэалізаваныя `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` і `SetLen`; пры разбурэнні блок вяртаецца ў пул.

`MockSock` — гэта зарэгістраваны на драйверзе дэскарыптар сакета. `MockUnboundSock` — гэта дэскарыптар, які адкрыты драйвером, але яшчэ не перададзены ў цыкл падзей; `sock_adopt` правервае драйвер і уладны паток, чужы дэскарыптар вяртае `Unsupported`; дэскарыптар, які быў прыняты, але не перададзены, рэгіструецца пры разбурэнні ў уладным патоку, і на наступным кроку драйвер свабодзіць канец.

Метады `NetDriver` — гэта `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` і `sock_close`; два метады пераёмкі сакетаў з стандартнай бібліятэкі вяртаюць `Unsupported`.

`TcpDriver` уключае `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` і `tcp_shutdown`; `tcp_connect_with` спачатку ўсталяўвае злучэнне, потым адпраўляе буфер.

`UdpDriver` уключае `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` і `udp_send_gso`; а таксама неблакіруючыя `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` і `try_send_gso`. Па зыходу памер карыснай нагрузкі сегмента — 1472 байты, часовыя парты датаграм прызначаюцца з 50000.

`UdsDriver` уключае `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` і `uds_shutdown`; табліца паслухоў шляхоў гарантуе, што той сам шлях можа быць прызначаны толькі адзін раз; лакальны адрас задаецца нявызначаным адрасам.

### Расшыранае хаатычнае мадэляванне

- `ExtChaosCfg` і `ExtChaosStat`: адпаведна інжэкцыя перапоўнення назірання за каталогамі (`watch_overflow_pct`), збурэння парадку (`watch_reorder_pct`), канфліктаў байтавых замкоў (`lock_conflict_pct`), ліміта кваты UDS-рукояў (`handle_quota_cap`) і абразкі ўпраўленцкіх паведамленняў (`cmsg_trunc_pct`).
- Пакрыццё кантрактаў: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, цвёрдыя спасылкі, сімвалічныя спасылкі, дыяпазонныя замкі, меткі часу і вектарнае чытанне/запіс), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` і `TtyDriver` — усе захоўваюць аднаядзерны рэжым без сістэмных выклікаў і адаптаваныя да строгага правялення Miri.
