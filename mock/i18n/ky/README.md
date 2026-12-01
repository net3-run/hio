[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio нун аныктуу хаос арткы аралыгы, бир ядрoluу окуялар цикли үчүн кайра жасалгыс чыңкыларды киргизүү, жадыдагы файл системасы менен тармак, ошондой эле кол менен жылдырылган саатты камсыз кылат. Ал аяктоо форматындагы операциялардын тапшырылышын, аяктоолушун, жокко чыгарылышын жана калыбына келтирилишин бир эле тест циклине коюп, нулдук копиялоо, буфер жашоосу жана бет калыбына келтирүү жолдорун чыныгы ядросуз кайра-кайра текшерүүгө мүмкүндүк берет.

## Негизги өзгөчөлүктөр

- Бир ядрoluу чыңкыларды киргизүү: бардык операциялар бир эле потоктун айдоочусунда кезекке турат, жумуш менен ыңгайсыз аяктоолор, кыска өткөрүүлөр, башкаруу буферинин жетишсиздиги жана кеч аяктоолор киргизилет.
- Беттүү слот таблицасы: `PagedSlab` 4KB беттерге 64 жол болуп жаткан слотторду сактайт, толук бош беттер экспоненциалдык жылдыруу орточосу деңгээли аркылуу периоддук же кол калыбына келтирүү учурунда бошотулат; калыбына келтирүү `gen_floor` дү жогорулатат, кеч аяктоолор кайра колдонулган слотторду баспайт.
- Эки баскычтуу нулдук копиялоо: `tcp_send_zc` биринчи болуп `MORE` менен аяктоону алат, буфер дагы системалык ядро тарабынан кармалат, андан кийин `NOTIF` иштемени ойготуп ошол эле блокту кайтат; иштеме ташталганда, `ManuallyDrop` сымбаты ээликти слотто калтырат, кабар келгенде гана бошотулат.
- Жадыдагы арткы аралык: `MockFs` директория дарактын жана файл мазмунун сактайт, `MockNet` байт чатырлары аркылуу агым чекиттерин туташтырат, даталар пакеттерин топтоштуруу менен жөнөтүү, сегменттөө жүктөө жана ачык конгенция кабарлоо биттерин колдонушат.
- Эстектөрдөк сыйнал коюп берүү: `SignalState` слоттук бош тизме аркылуу `MockSignal` тыктоочту сактайт, `inject_signal` жана `inject_signal_err` сигнал бит картасы боюнча латчтап жөнөтүү жана кемчиликтерди ишке ашырат, кезектешкен `await` аралыгында окуялар жоголбойт, системдик чалуулар жана атомдук буйруктар талап кылынбайт.
- Кол саат: `MockClock` операциялык системанын убактысын окуп чыкпайт, тест цикли аркылуу кадам менен жылдырылат, айдоочу ар бир кадамда так бир миллисекунда алга жылат.
- Жумуш кайра жасалгыс: бир эле `ChaosCfg` жумушу бир эле чыңкы ыраатын берет, эсептегичтер жана слот бет өзгөрүүлөрү ар бир жолу салыштырыла берет.

## Файл жайгашуусу

| Файл                     | Мазмун                                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модул экспорттору, ачык интерфейс кети пакет тамырынан импорттолот.                                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` жана кокустук агым.                                      |
| `src/clock.rs`           | `MockClock` жана миллисекундага туура келген нано секундасы туруктуусу.                                            |
| `src/wake.rs`            | `MockWake`, поток жергиликтүү ойготуу каттоосу жана айдоо номери.                                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` жана сигнал слоттук бош тизме.                                |
| `src/topo.rs`            | `MockTopo` жана 12 процесстордуң туруктуу жайгашуусу.                                                              |
| `src/fs.rs`              | `MockFs` жадыдагы директория дарагы жана `MockFile` колдоочусу.                                                    |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` жана `MockUnboundSock`.                                     |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, операция кезеги жана ар кандай асинхрондук иштмелер.                                 |
| `examples/mock_chaos.rs` | Толук демонстрация: топология, нулдук копиялоо, жокко чыгаруу, файл, жашоо буфер, бет калыбына келтирүү жана саат. |

## Колдонуу жана интерфейс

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

Толук иштешүүчү демонстрация [examples/mock_chaos.rs](../../examples/mock_chaos.rs) де көрүнөт.

## Интерфейс

### Айдоочу жана платформа

`MockPlatform` `Platform` дон иштейт: `probe_topo` `MockTopo` кайтарат, `new_driver` айдоочу жана ойготуу колдоочусун кайтарат; байланыштырылган типтер `Topo`, `Wake` жана `Driver` ти `MockTopo`, `MockWake` жана `MockDriver` болуп саналат.

`MockDriver` бүтөлүк тест циклинин абалын кармаша турат жана аны жараткан потоокто гана колдонсо болот.

- `new` / `with_chaos`: `DriverCfg` боюнча тынч айдоочун жаратат, же ачык хаос конфигурациясы менен кошумча; экөө тең `Rc<Self>` жана `MockWake` кайтарат.
- `tick`: даяр кезекти жол болуп жаткан тизмеге жеткирип бир кадам алдыга жылдырат, бул кадамда аякталган операциялардын санын кайтарат.
- `advance_clock` / `now_ns`: симуляциялык убактыны кол менен жылдыруу же окуу.
- `chaos_stat`: эсептегичтөрдүн учурдагы абалын алуу.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: жол болуп жаткан слот саны, 4KB бет саны, код деңгээли жана жыйынтыктолгон калыбына келтирилген бет саны.
- `tcp_pair` / `uds_pair`: туташкан агым чекиттеринин жубун жаратат.
- `set_direct_supported`: буферсиз ачууну кабыл алуу-кабыл албоону тандоо.
- `take_wake_cnt` / `take_wake_record`: жергиликтүү ойготуу жазуусун окуп нөлгө кайтаруу; экинчиси акыркы жолу ээ болгон потоокто `wake_from_core` аркылуу катталган булак ядрону да кайтарып берет.
- `Clock` дон иштейт: `now_ns` симуляциялык саатка жөнөтүлөт.
- `IoDriver` дон иштейт: `flush_submit` даяр кезекти жылдырат, `submit_wait` бир кадам алдыга жылдырат, `reclaim_idle` боштук бетти дароо калыбына келтирет, `local_wake` ушул циклге багытталган ойготуу колдоочусун кайтарат.
- Ошондой эле `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` жана `FsDriver` дон иштейт, файл жана сокет суроо-талаптарын бир эле жол болуп жаткан тизмеге коёт.

### Хаос конфигурациясы жана эсептөө

`ChaosCfg` чыңкылардын пайызын сүрөттөйт, пайыз талаалары `with_*` ыкмалары аркылуу коюлганда 100 гө чейин кесилет.

- `seed`: кайра жасалгыс кокустук агымдын жумушу.
- `reorder_pct`: аяктоолордун ыңгайсыз тартибинин пайызы.
- `short_io_pct`: өткөрүү кыскартылган пайызы.
- `short_max_len`: кыска өткөрүүнүн максималдуу байт саны.
- `enobufs_pct`: башкаруу буферини бөлүштүрүү жетишсиздигинин пайызы.
- `zc_notif_delay_max`: нулдук копиялоо кабары алдындагы максималдуу кечикүү кадам саны.
- `stale_cqe_pct`: кеч аяктоолорду калтыруунун пайызы.
- `reclaim_every_tick`: ар канча кадам боюнча боштук бетти калыбына келтирүү, нөл дегенде өчүрүлөт.
- `new`: тынч конфигурация, чыңкы киргизбейт; `Default` `new(0)` ге барабар.
- `stress`: жогорку катуу конфигурация, ыңгайсыз 40%, кыска өткөрүү 35%, кыска өткөрүү чектери 64 байт, жетишсиздик 15%, кабар кечигүүсү 3 кадам, кеч 30%, ар 16 кадамда калыбына келтирүү.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ар бир талааны өз алдынча жабуу.

`ChaosStat` эсептегичтерди сактайт: `submit_cnt` тапшырылган саны, `complete_cnt` аякталган саны, `reorder_cnt` ыңгайсыз саны, `short_io_cnt` кыска өткөрүү саны, `enobufs_cnt` жетишсиздик жолу (жыйноо жетишсиздиги да киргизилген жетишсиздик да эске алынат), `zc_more_cnt` `MORE` менен биринчи аяктоо саны, `zc_notif_cnt` кабар аяктоо саны, `cancel_cnt` жол болуп жаткан иштмелердин ташталган саны, `orphan_drop_cnt` бошотулган жетим слот саны (аяктоодо бошотулган жетим слоттор менен жок кылууда бошотулган кабыл алынбаган чекиттер да эске алынат), `stale_cqe_injected_cnt` киргизилген кеч аяктоо саны, `stale_cqe_ignored_cnt` ташталган кеч аяктоо саны, `reclaim_page_cnt` калыбына келтирилген бет саны.

`MOCK_ENOBUFS_MSG` — киргизилген жетишсиздиктеги ката билдирүүсү; `is_enobufs` катанын ошол киргизүүгө таандык экенин аныктайт, шарты `OutOfMemory` жана билдирүүдө `ENOBUFS` бар.

### Топология

`MockTopo` 2 бирдиктүү эмес жадка жетүү түйүнүн симуляциялайт, ар бир түйүндө 2 ишмердүүлүк ядросу жана 2 энергия натыйжалуулугу ядросу бар, ар бир ишмердүүлүк ядросу 2 өткөрмө туугал менен, жалпы 12 логикалык процессор.

- `new` / `with_cpu_li` / `Default`: жергиликтүү жайгашууну жаратат, же чалуучу берген процессор тизмеси боюнча жаратат.
- `reset_pin`: азыркы потооктун ядро боно жазуусун тазалоо.
- `Topology`: `probe` туруктуу жайгашууну кайтарат, `allowed_cpu_li` процессор тизмесин берет, `pin_current` азыркы процессорду каттайт, `pin_verify` жазууну текшерет.

### Ойготуу

`MockWake` — ар-поток ойготуу колдоочусу, `RemoteWake` дон иштейт.

- `wake` / `wake_from_core`: ээ болгон потоокта эсепти кошуп барат, `wake_from_core` булак ядрону да каттайт; башка потоокта экөө тең жөн `Thread::unpark` чакырат, каттоо таблицага өзгөртпөйт.
- Айдоочу жок кылынгандан кийин келген ойготуу каттоо киржигин кайра жаратпайт, потоок жергиликтүү каттоо таблица калбайт.
- `MockDriver::take_wake_record` эсеп менен акыркы булак ядрону окуп нөлгө кайтарат; `take_wake_cnt` жөн эсепти кайтарат, ошол эле жазууну нөлгө кайтарат.

### Саат

`MockClock` — операциялык системанын убактысын окуп чыкпайт моноктондук саат.

- `new`: нөл убакытта токтотулат.
- `now_ns` / `tick_cnt`: учурдагы нано секундасы жана аткарылган кадам саны.
- `advance` / `advance_ns`: убакыт аралыгы же нано секундасы боюнча жылдыруу, насыруу менен кошуп.
- `step_tick`: берилген нано секундасын жылдырып кадам санын бирге кошот.
- `Clock::now_ns`: өз ыкмасы менен бирдей аталышта, ошол эле окууга жөнөтүлөт.

### Файл системасы

`MockFs` — `FsDriver` аркасындагы жадыдагы ишмер: тамыр директория `/`, жолдор `/` жана `\` менен бөлүнүп `.` жана `..` чечилет, ар бир ачылган файл бир колдоочу таандык, директория тизмеси аталыш боюнча тартиптелет. `MockFile` номери бар колдоочу, `Debug` дон иштейт.

- Ачууда `direct`, `create`, `create_new` жана `truncate` текшерилет; ата жолу директория болушу керек, кайра жаратылганда `AlreadyExists` кайтарат.
- Окуу-жазуу ачуудагы режими боюнча укуктар текшерилет; кошумча жазуу файлдын аягына жазылат; жазуу файлды нөл кеңейтет; `file_alloc` жөн сыймукту бөлөт; `file_set_len` узундукту жөндөйт.
- Директория операциялары жаратуу, рекурсивдүү жаратуу, файлды өчүрүү, бош директорияны өчүрүү, атын өзгөртүү, директорияны синхрондоштуруу жана тизме көрсөтүүнү камтыйт; тамыр директорияны өчүрүү же атын өзгөртүү болбойт, атын өзгөртүү директорияны өзүнүн бөлүгүнө жылдыра албайт.
- Жол мыйзамдуу UTF-8 эмес, диапазон мейкиндигинен чыгуу, директория бош эмес ж.б. учурлар тиешелүү `io::ErrorKind` ге таандык болот.

`FsDriver` дун байланыштырылган `File` tipi `MockFile`, ыкмалары `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ошондой эле `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` дун `send_file_raw` симуляциялык файлдан берилген аралыкты окуп агым чекитине жазат, чыныгы байт санын кайтарат.

### Буфер жыйноосу жана сокеттер

`MockBufPool` `NetDriver::buf_pool_new` аркылуу жаратылат, туруктуу санды нөл башталган блоктору сактайт.

- `total_cap` / `buf_len` / `free_cnt`: блоктордун жалпы саны, ар бир блоктун байт саны жана азыркы бош саны.
- Блок алуу жетишсиз `ENOBUFS` берет, киргизилген жетишсиздик да ошол катаны берет.
- `MockManagedBuf` жашоого берилген блок: `as_slice` башталган алдын кыймылды кайтарат, `cap` бүт блоктун сыймукун берет, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` жана `SetLen` дон иштейт; жок кылууда блоку жыйноого кайтарат.

`MockSock` айдоочуда катталган сокет колдоочусу. `MockUnboundSock` айдоочу ачкан бирок окуя циклине өткөрүлбөгөн колдоочу; `sock_adopt` айдоочу менен ээ болгон потоокту текшерет, тышкы колдоочу `Unsupported` берет; кабыл алынган бирок жашоога берилген колдоочу ээ болгон потоокто жок кылууда катталат, айдоочу кийинки кадамда чекитти бошотот.

`NetDriver` дун ыкмалары `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` жана `sock_close`, эки стандарттык китепкана сокеттен кабыл алуу ыкмасы `Unsupported` кайтарат.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` жана `tcp_shutdown` дон камтыйт; `tcp_connect_with` биринчи туташып анан буферди жөнөтөт.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` жана `udp_send_gso` дон камтыйт, ошондой эле блокерсиз `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` жана `try_send_gso`. Демокрумент сегмент жүктөмү 1472 байт, даталар өткөрмө порттору 50000 ден башталат.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` жана `uds_shutdown` дон камтыйт; жол угуу таблица бир жолду бир гана жолу байлошу мүмкүндүгү камсыз кылат, жергиликтүү адрес көрсөтүлгөн эмес адрес менен билдирилет.

### Күтүмдүү чаташуу симуляциясын кеңейтүү

- `ExtChaosCfg` жана `ExtChaosStat`: катмардык тыктоо ашымын (`watch_overflow_pct`), тартипсиздүүлүктү (`watch_reorder_pct`), байт блоктоочу кагылыштарын (`lock_conflict_pct`), UDS колдонуу чектерин (`handle_quota_cap`) жана башкаруу пакекттерин кыскартууну (`cmsg_trunc_pct`) коюп берет.
- Контракттык камсыздоо: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, катуу шилтемелер, жумшак шилтемелер, диапазондук блоктоочтор, убакыт белгилери жана вектордук окуу-жазуу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` жана `TtyDriver` — баары бир ядролук системдик чалуусуз жана Miri катуу текшерүүгө ылайыкташтырылган.
