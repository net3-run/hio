[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio-ның анықталған хаос бекінісі, біртұтас ядролы оқиғалық циклге қайталанатын қателікті енгізу, таза жадыдағы файл жүйесі мен желі, сондай-ақ қолмен алға жылжитын сағатты қамтамасыз етеді. Ол аяқталу-түрлі операциялардың жіберуін, аяқтауын, болдырмауын және қайта өңдеуді бірдей тесттік циклге салады, бұл нөл көшіру, буфер жалғау және бет қайта өңдеу сияқты жолдарды нақты ядро болмай-ақ қайта-қайта тексеруге мүмкіндік береді.

## Негізгі ерекшеліктер

- Біртұтас ядролы қателікті енгізу: барлық операциялар бір тізбедегі драйверде кезекке тұрады, тиек бойынша ретсіз аяқталу, қысқа трансмиссия, басқарылатын буфердің толуы және кеш аяқталу енгізіледі.
- Беттік слот кестесі: `PagedSlab` 4KB беттерде 64 кезектегі слотты сыйдырады, толық бос беттер экспоненциальды көшпелі орташа деңгей бойынша циклдік немесе қолмен қайта өңдеу кезінде босатылады; қайта өңдеу `gen_floor`-ды көтереді, кеш аяқталу қайта пайдаланылған слотқа тие бермейді.
- Екі кезеңді нөл көшіру: `tcp_send_zc` алдымен `MORE` белгісі бар аяқталуды қабылдайды, буфер әлі ядро тарапында ұстаалады, содан кейін `NOTIF` тапсырманы оятып, сол бөлімді қайтадан қайтарады; тапсырма тасталғанда, `ManuallyDrop` токен иеленуді слотта қалдырады, хабарлама келгенде ғана босатылады.
- Таза жадыдағы бекініс: `MockFs` қаталар ағашын және файл мазмұнын сақтайды, `MockNet` ағынды ұштарды байт сақша арқылы қосады, датаграммалар жиынтық қабылдау-жіберуді, бөлу разгрузкасын және нақтылы тығыздану хабарлама биттерін қолдайды.
- Жадтағы сигнал енгізу: `SignalState` слоттар бос тізбегі арқылы `MockSignal` тыңдауын ұстайды, `inject_signal` мен `inject_signal_err` сигнал биттік картасы бойынша лач арқылы жеткізу мен ақауды орындайды, қатарғы `await` арасында оқиғалар жоғалмайды, жүйелік шақыру мен атомдық команда қажет емес.
- Қолмен сағат: `MockClock` операциялық жүйе уақытын оқимайды, тесттік цикл қадаммен алға жылжытады, драйвер әр қадамда нақты бір миллисекунд алға жылжиды.
- Тиек қайталануы: бірдей `ChaosCfg` тиегі бірдей қателік тізбегін береді, санағыштар мен слот-бет өзгерістері рет-ретімен салыстырылуы мүмкін.

## Файлдар жайы

| Файл                     | Мазмұны                                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модульді экспорттау, ашық интерфейстердің бәрі пакет тамырынан импортталады.                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` және кездейсоқ ағын.                       |
| `src/clock.rs`           | `MockClock` және әр миллисекундтың наносекунд тұрақтысы.                                             |
| `src/wake.rs`            | `MockWake`, тізбелік ояну тіркелеуі және драйвер нөмірі.                                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` және сигнал слот бос тізбегі.                    |
| `src/topo.rs`            | `MockTopo` және бекітілген 12 процессор жайымы.                                                      |
| `src/fs.rs`              | `MockFs` таза жадыдағы қаталар ағашы және `MockFile` сақтайыны.                                      |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` және `MockUnboundSock`.                       |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, операциялар кезегі және әртүрлі асинхронды тапсырмалар.                |
| `examples/mock_chaos.rs` | Толық демо: топология, нөл көшіру, болдырмау, файлдар, жалғау буферлері, бет қайта өңдеу және сағат. |

## Пайдалану және интерфейс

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

Толық іске қосылатын демо [examples/mock_chaos.rs](../../examples/mock_chaos.rs) құжатында.

## Интерфейс

### Драйвер және платформа

`MockPlatform` `Platform`-ды іске асырады: `probe_topo` `MockTopo`-ны қайтарады, `new_driver` драйвер мен ояну сақтайынысын қайтарады; байланыстырылған түрлер `Topo`, `Wake` және `Driver` сәйкесінше `MockTopo`, `MockWake` және `MockDriver`.

`MockDriver` бүкіл тесттік циклдің күйін ұстайды, оны қалыптастырған тізбеде ғана пайдалануға болады.

- `new` / `with_chaos`: `DriverCfg` бойынша тыныш драйвер құру, немесе нақтылы хаос конфигурациясымен; екеуі де `Rc<Self>` және `MockWake`-ті қайтарады.
- `tick`: уақытша кезекті кезектегі тізімге жіберіп, бір қадам алға жылжыту, осы қадамда аяқталған операциялар санын қайтару.
- `advance_clock` / `now_ns`: қолмен алға жылжыту немесе модельдеу уақытын оқу.
- `chaos_stat`: санағыштар сәтін алу.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: кезектегі слоттар саны, 4KB беттер саны, код бастамасы және жиынтық қайта өңделген беттер саны.
- `tcp_pair` / `uds_pair`: қосылған ағынды ұштар жұбын құру.
- `set_direct_supported`: буферсіз ашуды қабылдау таңдауы.
- `take_wake_cnt` / `take_wake_record`: жергілікті ояну жазбаларын оқу және нөлдеу; екіншісі соңғы жазба кезінде иеленуші тізбе арқылы `wake_from_core` жолымен тіркелген көз ядросын қайтарады.
- `Clock`-ты іске асыру: `now_ns` модельдік сағатқа жіберіледі.
- `IoDriver`-ды іске асыру: `flush_submit` уақытша кезекті жылжытады, `submit_wait` бір қадам алға жылжытады, `reclaim_idle` бос беттерді бірден қайта өңдейді, `local_wake` осы циклге сілтемесін ояну сақтайынысын қайтарады.
- Бір мезетте `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` және `FsDriver`-ды іске асырып, файлдар мен сокет сұраныстарын бірдей кезектегі тізімге салады.

### Хаос конфигурациясы және санағыштар

`ChaosCfg` қателік жиілігін сипаттайды, пайыздық өрістер `with_*` әдістері арқылы орнатылғанда 100-ге дейін кесіледі.

- `seed`: қайталанатын кездейсоқ ағынның тиегі.
- `reorder_pct`: аяқталудың ретсіз пайызы.
- `short_io_pct`: трансмиссияның қысқартылған пайызы.
- `short_max_len`: қысқа трансмиссияның максималды байт саны.
- `enobufs_pct`: басқарылатын буферді бөлу қатесінің пайызы.
- `zc_notif_delay_max`: нөл көшіру хабарламасы алдындағы максималды кідіріс қадам саны.
- `stale_cqe_pct`: кеш аяқталуды қалдыратын пайыз.
- `reclaim_every_tick`: қанша қадам сайын бос бетті қайта өңдеу, нөл – өшу.
- `new`: тыныш конфигурация, қателік енгізілмейді; `Default` `new(0)`-ға тең.
- `stress`: жоғары қарқындылық конфигурациясы, ретсіз 40%, қысқа трансмиссия 35%, қысқа трансмиссия лимиті 64 байт, толу 15%, хабарлама кідірісі 3 қадам, кеш 30%, әр 16 қадам сайын қайта өңдеу.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: сәйкес өрістерді жекелеп бастыру.

`ChaosStat` санағыштарды сақтайды: `submit_cnt` жіберу саны, `complete_cnt` аяқтау саны, `reorder_cnt` ретсіз саны, `short_io_cnt` қысқа трансмиссия саны, `enobufs_cnt` толу саны (пішін толуы мен енгізілген толу екеуі де есептеледі), `zc_more_cnt` `MORE` белгісі бар бірінші аяқталу саны, `zc_notif_cnt` хабарлама аяқталу саны, `cancel_cnt` кезектегі тапсырманың тасталған саны, `orphan_drop_cnt` босатылған жетім слоттар саны (аяқталу кезінде босатылған жетім слоттар мен талдану кезінде босатылған қолма-қол алынбаған ұштар екеуі де есептеледі), `stale_cqe_injected_cnt` енгізілген кеш аяқталулар саны, `stale_cqe_ignored_cnt` тасталған кеш аяқталулар саны, `reclaim_page_cnt` қайта өңделген беттер саны.

`MOCK_ENOBUFS_MSG` – енгізілген толу кезіндегі қате хабарламасы; `is_enobufs` қатенің осы енгізу болғанын анықтайды, шарты `OutOfMemory` және хабарламада `ENOBUFS` бар.

### Топология

`MockTopo` 2 біріктірілмеген жадыға қол жеткізу торабын модельдейді, әр торапта 2 қуат ядросы мен 2 энергия тиімді ядро, әр қуат ядросы 2 гиперсызық серігін қосады, барлығы 12 логикалық процессор.

- `new` / `with_cpu_li` / `Default`: әдістелген жайымды құру, немесе шақырушы берген процессор тізімі бойынша құру.
- `reset_pin`: ағымдағы тізбенің бекіту жазбасын тазалау.
- `Topology`: `probe` бекітілген жайымды қайтарады, `allowed_cpu_li` процессор тізімін береді, `pin_current` ағымдағы процессорды жазып алады, `pin_verify` жазбаны тексереді.

### Ояну

`MockWake` – тізбелік ояну сақтайынысы, `RemoteWake`-ті іске асырады.

- `wake` / `wake_from_core`: иеленуші тізбеде санақты өсіреді, `wake_from_core` қосымша көз ядросын жазып алады; басқа тізбеде екеуі де тек `Thread::unpark` шақырады, тіркеме кестесін өзгерте алмайды.
- Драйвер жойылғаннан кейін келген ояну тіркеме жазбасын қайта құрмайды, тізбелік тіркеме кестесі қалмайды.
- `MockDriver::take_wake_record` санақты және соңғы көз ядросын оқып нөлдейді; `take_wake_cnt` тек санақты қайтарады, сонымен бірге осы жазбаны нөлдейді.

### Сағат

`MockClock` – операциялық жүйе уақытын оқымайтын монотонды сағат.

- `new`: нөл сәтінде тұрады.
- `now_ns` / `tick_cnt`: ағымдағы наносекунд саны және атқарылған қадам саны.
- `advance` / `advance_ns`: уақыт аралығы немесе наносекунд саны бойынша алға жылжыту, толу қосылуы.
- `step_tick`: берілген наносекунд санын алға жылжытып, қадам санын бірге өсіреді.
- `Clock::now_ns`: өзгеше әдіспен бірдей ат, осы оқуды алға жылжытады.

### Файл жүйесі

`MockFs` – `FsDriver`-дың артындағы таза жадыдағы іске асыру: тамыр қата `/`, жолдар `/` және `\` бойынша бөлініп `.` және `..` жоқтары түсіріледі, әр ашылған файлға бір сақтайын сәйкес, қаталар тізімі ата бойынша реттеледі. `MockFile` – нөмірленген сақтайын, `Debug`-ты іске асырады.

- Ашқанда `direct`, `create`, `create_new` және `truncate` тексеріледі; ата жол қата болуы тиіс, қайта құру `AlreadyExists` қайтарады.
- Оқу-жазу ашылған кездегі режим бойынша рұқсатты тексереді; жалғау жазу файл аяғына түседі; жазу файлды нөлмен кеңейтеді; `file_alloc` тек сыйымдылықты бөледі; `file_set_len` ұзындықты реттейді.
- Қата операциялары құруды, рекурсивті құруды, файл өшуді, бос қата өшуді, ата алмастыруды, қата синхронизациясын және тізімдеуді қамтиды; тамыр қатаны өшіру немесе ата алмастыруға болмайды, ата алмастыру қатаны өз астындағы ағашқа жылжыта алмайды.
- Жол заңды UTF-8 болмаған, диапазон адрес кеңістігін асып кеткен, қата бос емес сияқты жағдайлар сәйкес `io::ErrorKind`-ке сәйкестендіріледі.

`FsDriver`-дың байланыстырылған түрі `File` – `MockFile`, әдістер: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, сондай-ақ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-дың `send_file_raw` модельдік файлдан белгіленген аралықты оқып, ағынды ұшқа жазады, нақты байт санын қайтарады.

### Буфер пішіні және сокеттер

`MockBufPool` `NetDriver::buf_pool_new` арқылы құрылады, белгілі санынан нөлмен басталған блоктерді сақтайды.

- `total_cap` / `buf_len` / `free_cnt`: блоктар жалпы саны, әр блоктың байт саны және ағымдағы бос саны.
- Блок алу қатесі `ENOBUFS` ретінде хабарланады, енгізілген толу да осы қатеке жүреді.
- `MockManagedBuf` – жалғанған блок: `as_slice` бастапқы бөлініп орындалған бөлігін береді, `cap` бүкіл блок сыйымдылығын береді, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` және `SetLen`-ді іске асырады; талдану кезінде блокты пішінге қайтарады.

`MockSock` – драйверде тіркелген сокет сақтайынысы. `MockUnboundSock` – драйвер ашқан, бірақ оқиғалық циклге тапсырылмаған сақтайын; `sock_adopt` драйвер мен иеленуші тізбені тексереді, бөтен сақтайын `Unsupported` қайтарады; қабылданған, бірақ алынбаған сақтайын иеленуші тізбеде талданғанда тіркеледі, драйвер келесі қадамда ұшты босатады.

`NetDriver` әдістері: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` және `sock_close`, стандартты кітапхана сокеттерден қолдау екі әдісі `Unsupported` қайтарады.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` және `tcp_shutdown`-ды қамтиды; `tcp_connect_with` алдымен қосылып, содан кейін буфер жібереді.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` және `udp_send_gso`-ды қамтиды, қосымша блокерсіз `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` және `try_send_gso`. Әдістелген бөлу жүгі 1472 байт, датаграммалық уақытша порт 50000-ден басталады.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` және `uds_shutdown`-ды қамтиды; жол мониторинг кестесі бір жолға бір ғана байлауға рұқсат береді, жергілікті адрес анықталмаған адреспен білдіріледі.

### Кеңейтілген хаос симуляциясы

- `ExtChaosCfg` және `ExtChaosStat`: сәйкесінше каталог тыңдауының артық өлшемі (`watch_overflow_pct`), ретсіздік (`watch_reorder_pct`), байттық құлып қақтығысы (`lock_conflict_pct`), UDS десекел квотасының жоғарғы шегі (`handle_quota_cap`) және басқару пакетінің кесілуі (`cmsg_trunc_pct`) енгізіледі.
- Қамту келісімі: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, қатаң сілтеме, жұмсақ сілтеме, аралық құлып, уақыт белгісі және векторлық оқу/жазу), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` және `TtyDriver` — барлығы бір ядролық, жүйелік шақырусыз және Miri қатты тексеруіне бейімделеді.
