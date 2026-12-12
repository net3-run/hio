# hio_mock

Қисми пуштии хаоси мушаххаси hio, ки барои ҳалқаи ҳодисаҳои ядрояк воридкунии хатогиҳои такроршаванда, системаи хомотилолии файлҳо ва шабака, ҳамчунин соати пешбурди дастӣ пеш мекунад. Он супоридан, анҷом, бекор кардан ва баргардонидани амалҳои анҷомёбшударо дар як ҳалқаи санҷиш ҷамъ меорад, то роҳҳои нул-копӣ, боздоштани буфер ва баргардонидани саҳифаҳо бе ядрои воқеӣ бориҳо санҷида шаванд.

## Арзёбии хусусиятҳо

${ ./bench.md }

## Хусусиятҳои асосӣ

- Парокандаи хатогиҳои яккерона: ҳамаи амалиётҳо дар хоби якгона навбат мегиранд, бо сид парокандашавии натиҷаҳо бо тартиби тағйирёфта, интиқоли кӯтоҳ, пойдокунии бафери идораишуда ва анҷоми деррасида.
- Ҷадвали слотҳои пағаҳӣ: `PagedSlab` дар ҳар саҳифаи 4KB то 64 слоти дарроҳро нигоҳ медорад; саҳифаҳои пурра холӣ бо миёнаи экспонентии ҳаракаткунанда дар ҳангоми эҳёи давриӣ ё дастӣ озод мешаванд; эҳё `gen_floor`-ро баланд мекунад ва анҷоми деррасида ба слотҳои такрорӣ афтода нахоҳад.
- Нул-копии ду марҳилавӣ: `tcp_send_zc` аввал анҷом бо `MORE` мегирад, буфер ҳанӯз аз ҷониби ядро дорӣ мешавад, сипас `NOTIF` вазифаро боноқилид мекунад ва ҳамон қаторро бармегардонад; вақте вазифа партофта шавад, токени `hio_slab::RawGuard` дороӣро дар ҷойгошӣ нигоҳ медорад ва танҳо бо расидани огомӣ озод мешавад.
- Мувофиқати қобилиятҳо: `cap()` танҳо қобилиятҳои амалии воқеиро эълон мекунад; шабакаи хомотилолӣ тавифи TLS-и ядро надорад, бинобар ин `ktls` солост.
- Қисми пуштии хомотилолӣ: `MockFs` дарахти маҷмӯаҳо ва муҳтавои файлҳоро нигоҳ медорад, `MockNet` ноқилҳои ҷорӣро бо ҳалқаи байт пайваст мекунад; бақалҳо қабул ва фиристониши ҷамъбастшударо, борбардории тақсимшударо, фиристониши пайвастишударо (`udp_send_connected`/`try_send_connected`), TTL ва бити огоҳии дастрасии мушаххасро дастгирӣ мекунанд.
- Инҷоракунии сигналҳо дар хотира: `SignalState` бо рӯйхати озоди слотҳо назорати `MockSignal`-ро нигоҳ медорад, `inject_signal` ва `inject_signal_err` мувофиқи нақши сигналӣ интиқоли қатъӣ ва хатогиҳоро иҷро мекунанд; байни `await`-ҳои пайдарпай ҳодисаҳо аз даст намеравад, бидуни даъои системавӣ ва фармонҳои атомӣ.
- Соати дастӣ: `MockClock` вақти операциониро хонда намекунад, аз ҷониби даври озмоиш қадам-қадам пеш мерасад, ҳар қадам 1 миллисонияи мунтазам меафтад.
- Такроршавандагии сид: сиди якхелаи `ChaosCfg` ҳамон зери парокандагиро мебарорад, ҳисобкунандаҳо ва тағйироти слотҳои пағаҳӣ метавонанд рақам ба рақам муқояса шаванд.

## Сохтори файлҳо

| Файл                     | Мундариҷа                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Экспорти модулҳо, ҳамаи сатҳи ошкори ҷамъ аз решаи пайкаст ворид мешавад.                        |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ва ҷараёни тасодуфӣ.                              |
| `src/clock.rs`           | `MockClock` ва доимии наносекунди ҳар миллисония.                                                |
| `src/wake.rs`            | `MockWake`, сабти убудонии маҳалли-хобӣ ва рақами ҳаракатдиҳанда.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` ва рӯйхати озоди слотҳои сигналӣ.                                |
| `src/topo.rs`            | `MockTopo` ва сохтори 12 коркарди мустаҳкам.                                                     |
| `src/fs.rs`              | `MockFs` дарахти хоми хотира ва мӯҳри `MockFile`.                                                |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ва `MockUnboundSock`.                     |
| `src/driver/`            | `MockDriver`, `MockPlatform`, қуттии амалҳо ва гунаҳои вазифаҳои ғайриҳамкор.                        |
| `examples/mock_chaos.rs` | Намоиши пурра: тополотӣ, нул-нусхабардорӣ, бекоркунӣ, файлҳо, иҷораи бафер, эҳёи саҳифа ва соат. |

## Истифода ва сатҳи ҷамъ

```rust
//! Қисми пуштии хаоси мушаххасро дар як рӯйдод пеш мебарад: ошкор кардани топологияи моҳоятӣ, фиристониши нул-копии ду марҳилавӣ,
//! бекор кардани future ҳангоми дорӣ доштани буфер аз ҷониби ядро, фиристониши ҷории файлҳои моҳоятӣ ба сӯкти моҳоятӣ,
//! боздоштани буфери қабули идорамешаванда ва фишкастани саҳифаҳои 4KB-и ҷойгошӣ.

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

/// ғилодаи ҷараёни хатогиҳои такроршаванда.
const SEED: u64 = 0x5eed_cafe;
/// Бораки намоиши нул-копӣ.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Бораки навиштани ба файли моҳоятӣ.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Бораки фиристодан ба қабули идорамешаванда.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Миқдори наносекунда дар як миллисекундаи моҳоятӣ.
const NS_PER_MS: u64 = 1_000_000;
/// Шумораи ҷойгошҳои супоридашуда дар намоиши фишкастани саҳифа, зиёд аз ду саҳифаи 4KB.
const BURST_CNT: usize = 130;

/// Дар байни қадамҳои ҳалқа `fut`-ро пингонӣ мекунед, то анҷом ёбад.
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

/// Чопи топология бо 12 CPU, ду ноқил ва як ҷойгиркунии ядро.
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

/// Иҷрои фиристониши нул-копии ду марҳилавӣ ва баргардонидани ҳамон қатор.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Марҳилаи аввал: ядро `MORE`-ро тақдим мекунад ва буферро нигоҳ медорад.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Марҳилаи дуюм: `NOTIF` future-ро боноқилид мекунад ва ҳамон қаторро бармегардонад.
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

/// Партофтани future-и нул-копӣ ҳангоми дорӣ доштани буфер аз ҷониби ядро.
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

  // future нест шудааст, вале ҷойгош ҳанӯз буферро дорӣ аст.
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

/// Навиштани ба файли моҳоятӣ, ҷойгозошидани ҳаҷм ва фиристониши ҷории он ба сӯкти моҳоятӣ.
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

/// Боздоштани буфери қабули идорамешаванда ва қабул кардани ғамхӯрии воридшуда.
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

/// Пур кардани чанд саҳифаи ҷойгош, сипас баргардонидани саҳифаҳои холӣ ба тақсимкунанда.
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
  // Интизори расидани анҷомҳои деромадаи баргардониди саҳифа ва партофтани онҳо.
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

/// Хондани ду соат ва пеш бурдани дастии вақти равонакунанда.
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

/// Чопи ҳисобкунандаҳое, ки муҳаррики хаос ҷамъ овардааст.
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

Намоиши пурраи иҷрошаванда дар [examples/mock_chaos.rs](https://atomgit.com/net3/hio/blob/main/mock/examples/mock_chaos.rs) дида мешавад.

## Сатҳи ҷамъ

### Ҳаракатдиҳанда ва платформа

`MockPlatform` `Platform`-ро иҷро мекунад: `probe_topo` `MockTopo`-ро бармегардонад, `new_driver` ҳаракатдиҳанда ва мӯҳри убудониро бармегардонад; гунаҳои алоқаманд `Topo`, `Wake` ва `Driver` мутаносибан `MockTopo`, `MockWake` ва `MockDriver` мебошанд.

`MockDriver` ҳамаи ҳолати даври озмоишро нигоҳ медорад, танҳо дар хоби сархӯр кардашуда истифода мешавад.

- `new` / `with_chaos`: бо `DriverCfg` ҳаракатдиҳандаи осоеҳаро эҷод мекунад, ё бо танзимоти хаоси ошкор; ҳарду `Rc<Self>` ва `MockWake`-ро бармегардонанд.
- `tick`: навори муваққатиро ба рӯйхати дарроҳ мефиристад ва як қадам пеш меравад, шумораи амалиётҳои анҷомёфта дар ин қадамро бармегардонад.
- `advance_clock` / `now_ns`: пешрафт ё хондани вақти имитатсионӣ.
- `chaos_stat`: нусхаи ҳисобкунандаҳоро бармегирад.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: шумораи слотҳои дарроҳ, шумораи саҳифаҳои 4KB, асоси насл ва шумораи ҷамъии саҳифаҳои эҳёшуда.
- `tcp_pair` / `uds_pair`: ҷуфти нуқтаҳои ҷараёни пайвастшударо эҷод мекунад.
- `set_direct_io`: интихоби қабул кардани кушодашуда бе буфер ё не.
- `take_wake_cnt` / `take_wake_record`: хондан ва ба сифр овардани сабти убудонии маҳаллӣ; дуюмӣ ҳамчунин маркази сарчашмаи охиринро, ки дар хоби соҳиб тавассути `wake_from_core` сабт шудааст, бармегардонад.
- Иҷро кардани `Clock`: `now_ns` ба соати имитатсионӣ мутаваллит мешавад.
- Иҷрои `IoDriver`: `flush_submit` қуттии ҳозиршударо интиқол медиҳад, `submit_wait` танҳо як қадами маҷозиро пеш мебарад ва `timeout`-ро бешумур мекунад, `reclaim_idle` фавран саҳифаҳои холӣро бармегардонад, `local_wake` дари боноқилидро ба ин ҳалқа бармегардонад. mock рӯйдоди воқеиро park намекунад: ҳолати шабака ва файлҳо ҳама ба рӯйдоди соҳиб тааллуқ доранд, байни ду қадам манбаи берунае нест, ки амалро анҷом диҳад; боноқилиди дуртане танҳо `unpark`-и рӯйдоди соҳиб аст, барои мушоҳида park-и воқеӣ зарур аст. Блокинги воқеӣ ҳамоин мушаххасӣро вайрон мекунад ва Miri-ро аз санҷиш маҳрум месозад, бинобар ин маънои интизорӣ ба даъвокон пингонӣ ва бори дигар пеш бурданоқиб аст, на бо маънои блокинги `submit_wait`-и ядро.
- Ҳамзамон `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ва `FsDriver`-ро иҷро мекунад, дархостҳои файл ва сокетҳоро ба як рӯйхати дарроҳ ҷойгир мекунад.

### Танзимоти хаос ва ҳисобкунандаҳо

`ChaosCfg` фоизҳои хатогиҳоро тавсиф мекунад, майдонҳои фоизӣ ҳангоми танзим шудан бо усулҳои `with_*` ба 100 қатъ мешаванд.

- `seed`: сиди зери тасодуфии такроршаванда.
- `reorder_pct`: фоизи натиҷаҳои тартиби тағйирёфта.
- `short_io_pct`: фоизи интиқоли кӯтоҳкарда.
- `short_max_len`: оҳанги максималии байтҳо барои интиқоли кӯтоҳ.
- `enobufs_pct`: фоизи нокомии ҷудокунии бафери идораишуда.
- `zc_notif_delay_max`: шумораи максималии зарбаҳои таъхир пеш аз иттилооти нул-нусхабардорӣ.
- `stale_cqe_pct`: фоизи анҷоми деррасида боқимонда.
- `reclaim_every_tick`: ҳар чанд зарба саҳифаҳои холӣро эҳё кунад, сифр нишондиҳандаи хомӯшкунӣ аст.
- `new`: танзими осоеҳаро, парокандагӣ надорад; `Default` ба `new(0)` баробар аст.
- `stress`: танзими баландшадид: тартиби тағйирёфта 40%, интиқоли кӯтоҳ 35%, сарҳди интиқоли кӯтоҳ 64 байт, пойдокунӣ 15%, таъхири иттилоъ 3 зарба, деррасида 30%, ҳар 16 зарба эҳё.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: майдонҳои мутобиқро алоҳида иваз мекунад.

`ChaosStat` ҳисобкунандаҳоро нигоҳ медорад: `submit_cnt` шумораи супориданҳо, `complete_cnt` шумораи анҷомҳо, `reorder_cnt` шумораи ғайри ترتیبӣ, `short_io_cnt` шумораи интиқолҳои кӯтоҳ, `enobufs_cnt` шумораи ғамхӯриҳо (ҳам ғамхӯрии ҳавз ва ҳам ғамхӯрии воридшуда ҳисоб мешавад), `zc_more_cnt` шумораи анҷомҳои аввалин бо `MORE`, `zc_notif_cnt` шумораи анҷомҳои оғомӣ, `cancel_cnt` шумораи вазифаҳои дар сӯрав партофташуда, `orphan_drop_cnt` шумораи ҷойгошҳои ҷудои партофташуда (ҷойгошҳои ҷудои партофташуда дар вақти анҷом ва ноқилҳои қабул нашудаи партофташуда ҳангоми анҳоиршудани рӯйдоди ҳар ягон ҳисоб мешаванд), `stale_cqe_injected_cnt` шумораи анҷомҳои деромадаи воридшуда, `stale_cqe_ignored_cnt` шумораи анҷомҳои деромадаи партофташуда, `reclaim_page_cnt` шумораи саҳифаҳои баргардондашуда.

`is_enobufs` муайян мекунад, ки охато ғамхӯрии воридшуда аст ё не: ба гурӯҳи `OutOfMemory` тааллуқ дорад ва коди система ба нишонаи воридшуда `105` баробар аст. Қимати хато ғайридодакунанда аст, ғамхӯрии ҳавз ва ғамхӯрии воридшуда як хатои яксоз бармегардонанд.

### Тополотӣ

`MockTopo` ду нуқтаи дастрасии хотираи ғайримутаносибро имитатсия мекунад, ҳар нуқта 2 ядрои хосият ва 2 ядрои самаранокии энергетикӣ дорад, ҳар ядрои хосият 2 дӯсти ғайриодатии хоб дорад, ҷамъ 12 коркарди мантиқӣ.

- `new` / `with_cpu_li` / `Default`: сохтори сохтори пӯлӣ, ё бо рӯйхати коркардҳо, ки ҷонибдӯҳталаб овардааст.
- `reset_pin`: сабти бастани хоби ҷорӣро тоза мекунад.
- `Topology`: `probe` сохтори мустаҳкамро бармегардонад, `allowed_cpu_li` рӯйхати коркардҳоро медиҳад, `pin_current` коркарди ҷориро сабт мекунад, `pin_verify` сабтро санҷиш мекунад.

### Убудонӣ

`MockWake` мӯҳри убудонии байни-хобӣ аст, `RemoteWake`-ро иҷро мекунад.

- `wake` / `wake_from_core`: дар хоби соҳиб ҳисобкунандаро илова мекунад, `wake_from_core` инчунин маркази сарчашмаро сабт мекунад; дар хобҳои дигар ҳарду танҳо `Thread::unpark`-ро даъват мекунанд, ба ҷадвали сабт тағйирот намедиҳанд.
- Убудониҳо, ки пас аз иҳлоли ҳаракатдиҳанда мерасанд, вуҷуди сабтро боз эҷод намекунанд, ҷадвали маҳалли-хобӣ бозгашт намеёбад.
- `MockDriver::take_wake_record` ҳисобкунанда ва маркази охирини сарчашмаро хонида, ба сифр меорад; `take_wake_cnt` танҳо ҳисобкунандаро бармегардонад, инчунин он сабтро ба сифр меорад.

### Соат

`MockClock` соати яксатҳест, ки вақти операциониро хонда намекунад.

- `new`: дар лаҳзаи сифр қарор дорад.
- `now_ns` / `tick_cnt`: шумораи наносекундҳои ҷорӣ ва шумораи қадамҳои иҷрошуда.
- `advance` / `advance_ns`: пешравӣ бо фаввати вақт ё шумораи наносекундҳо, ҷамъбади тоқимонанда.
- `step_tick`: пешрафт бо шумораи додашудаи наносекундҳо ва зиёд кардани шумораи қадамҳо.
- `Clock::now_ns`: бо усули аслӣ исми якхела дорад, ба ҳамон хондан мутаваллит мешавад.

### Системаи файлҳо

`MockFs` иҷрои хоми хотира дар паси `FsDriver` аст: директорияи реша `/` аст, роҳҳо бо `/` ва `\` ҷудо ва `.` ва `..` ҳал мешаванд, ҳар файли кушода мӯҳре дорад, рӯйхати директорияҳо бо ном тартиб меёбанд. `MockFile` мӯҳре бо рақам аст, `Debug`-ро иҷро мекунад.

- Ҳангоми кушодан `direct`, `create`, `create_new` ва `truncate`-ро санҷиш мекунад; роҳи модарӣ бояд директория бошад, эҷоди такрорӣ `AlreadyExists`-ро бармегардонад.
- Хондани ва навиштан бо иҷозатҳо дар лаҳзаи кушодан санҷида мешавад; иловакунӣ дар охири файл афтодааст; навиштан файлро бо сифр васеъ мекунад; `file_alloc` танҳо ҳаҷм ҷудо мекунад; `file_set_len` дарозиро танзим мекунад.
- Амалҳои директория эҷод, эҷоди рекурсивӣ, несткунии файл, несткунии директорияи холӣ, исмубадилол, синхронкунии директория ва рӯйхатгириро фаро мегиранд; директорияи решаро нест кардан ё исмубадилол кардан мумкин нест, исмубадилол директорияро ба зирдарахти худ ворид наметавонад.
- Ҳолате, ки роҳ UTF-8-и дуруст нест, соҳа аз фазои суратпарто мадор аст, директория холӣ нест, ба мувофиқати `io::ErrorKind` нигаронида мешавад.

Навъи мутталиқи `FsDriver` `File` барои `MockFile` аст, усулҳо дороӣ: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, инчунин `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-и `send_file_raw` қисми муайяниро аз файли имитатсионӣ хонда ба нуқтаи ҷараён менависад, шумораи воқеии байтҳоро бармегардонад.

### Пули бафер ва сокетҳо

`MockBufPool` тавассути `NetDriver::buf_pool_new` эҷод мешавад, шумораи мусбатии қисмҳои ибтидои сифрӣро нигоҳ медорад.

- `total_cap` / `buf_len` / `free_cnt`: шумораи умумии қисмҳо, байтҳои ҳар қисм ва шумораи ҷории холӣ.
- Номафлики гирифтани қатор `ENOBUFS`-ро мегирад, ғамхӯрии воридшуда ҳам ба ҳамон хато мерасад; `buf_acquire` ва ҳама роҳҳои қабули идорамешаванда як ҳисобкунандаи ғамхӯрии воридшударо истифода мебаранд, бинобар ин ғамхӯрии ҳавзи қабули идорамешавандаи UDP дар mock низ дида мешавад.
- `MockManagedBuf` қисми иҷорашуда аст: `as_slice` пешсафи ибтидошударо медиҳад, `cap` ҳаҷми пурраи қисмро медиҳад, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ва `SetLen`-ро иҷро мекунад; ҳангоми иҳлол қисмро ба пул бармегардонад.

`MockSock` сӯкти дар равонакунанда бақайдшуда аст. `MockUnboundSock` сӯкти кушодаи равонакунанда вале ҳанӯз ба ҳалқаи ҳодисаҳо супурда нашуда аст; `sock_adopt` равонакунанда ва рӯйдоди соҳибро санҷидан аст, сӯкти бегона `Unsupported`-ро мегирад; сӯктҳои қабулшуда вале қабул нашуда, хоҳ дар ин рӯйдод хоҳ дар рӯйдоди дигар анҳоир шаванд, рақами ноқилро ба қуттии озодии баумуми равонакунанда менависанд, ки дар қадами дигари равонакунанда озод мешавад, мувофиқи шартномаи `Send` ва дороии хаттии `UnboundSock` аст.

Усулҳои `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ва `sock_close`, ду усули гузидани сокетҳои китобхонаи стандартӣ `Unsupported`-ро бармегардонанд.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ва `tcp_shutdown`-ро фаро мегирад; `tcp_connect_with` аввал пайваст шуда, баъд баферро мефиристад.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `udp_recv_from`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ва `udp_send_gso`-ро фаро мегирад, инчунин ғайриблокинги `try_recv_from`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ва `try_send_gso`. `udp_recv_meta_from` ва роҳҳои ҷамъбастшуда як маълумоти метаеро ҳисоб мекунанд: `len` аз ҳаҷми буфери қабул зиёд нест, `truncated` нишонадиҳандаи буридани бақал аст, андозаи қисм ва бити ECN бе тағйир нигоҳ дошта мешаванд; `udp_recv_managed_from`-и популӣ тавассути `buf_acquire` қатор мегирад, бо дигар роҳҳои боздошти идорамешаванда ғамхӯрии воридшударо мутабиқ дорад. Бораки популии тақсимшуда 1472 байт аст, портҳои муваққати бақалҳо аз 50000 оғоз мекунад.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ва `uds_shutdown`-ро фаро мегирад; ҷадвали пайгирии роҳ таъмин мекунад, ки як роҳ танҳо як бор пайваст карда шавад, сурати маҳаллӣ бо сурати муайяннашуда ифода мешавад.

### Симулатсияи васеъшудаи хаос

- `ExtChaosCfg` ва `ExtChaosStat`: дар алоҳида ғарқшудагии назорати директорияҳо (`watch_overflow_pct`), тағйирёбии тартиб (`watch_reorder_pct`), тараддуди қуфли байтӣ (`lock_conflict_pct`), ҳадди квотаи дастони UDS (`handle_quota_cap`) ва қатъияти паёми идорӣ (`cmsg_trunc_pct`) -ро инҷор мекунанд.
- Шартҳои фарогири: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, пайванди сахт, пайванди рамзӣ, қуфли диапазонавӣ, муҳрри вақт ва хондан/навиштани векторӣ), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ва `TtyDriver` — ҳамааш дар ядрояк, бидуни даъои системавӣ, мутобиқ ба санҷиши қатъии Miri.

## Тафсилоти арзёбии хусусиятҳо

${ ./bench/detail.md }
