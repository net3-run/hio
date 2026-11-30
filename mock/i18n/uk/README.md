[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Детермінований хаотичний бекенд для hio, що забезпечує відтворюване інжегування збоїв, чисто в оперативній пам'яті файлову систему та мережу для одноядерного подієвого циклу, а також годинник ручного просування. Він об'єднує подання, завершення, скасування та звільнення завершувальних операцій в одному тестовому циклі, що дозволяє багаторазово перевіряти шляхи zero-copy, позичення буфера та звільнення сторінок без справжнього ядра.

## Основні особливості

- Одноядерне інжегування збоїв: усі операції чергуються на драйвері в одному потоці; за зерном інжуються завершення вперезмішаному порядку, обрізані передачі, вичерпання керованих буферів та запізнювані завершення.
- Сторінкова таблиця слотів: `PagedSlab` уміщує 64 активних слотів на сторінці 4 КБ; повністю порожні сторінки звільняються за рівнем експоненційного ковзного середнього під час періодичного або ручного звільнення; звільнення підвищує `gen_floor`, тому запізнюване завершення не потрапить у повторно використаний слот.
- Двостадійний zero-copy: `tcp_send_zc` спочатку отримує завершення з прапорцем `MORE`, буфер ще тримає ядро; потім `NOTIF` прокидає завдання та повертає той самий блок. Якщо завдання викинуто, токен `ManuallyDrop` залишає власність у слоті, а звільнення відбувається лише при надходженні сповіщення.
- Чисто в оперативній пам'яті бекенд: `MockFs` зберігає дерево каталогів та вміст файлів; `MockNet` з'єднує потокові кінці через кільцеві буфери байтів; датаграми підтримують пакетне отримання та відправлення, розвантаження сегментів і біт явного сповіщення про зайнятість.
- Ін'єкція сигналів у стані пам'яті: `SignalState` підтримує спостереження за `MockSignal` за допомогою вільного списку слотів, `inject_signal` та `inject_signal_err` латчують ін'єкцію та збої за бітовою карткою сигналів, між послідовними `await` жодної події не втрачається, без системних викликів та атомарних інструкцій.
- Годинник ручного просування: `MockClock` не читає час операційної системи, просувається кроками тестовим циклом; драйвер на кожен крок просунується рівно на один мілісекунду.
- Відтворюваність за зерном: те саме зерно `ChaosCfg` генерує ту саму послідовність збоїв; лічильники та зміни слотів і сторінок можна порівнювати покроково.

## Розміщення файлів

| Файл                     | Вміст                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Експорт модулів; публічний інтерфейс імпортується з кореня пакету.                                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` та потоки випадковості.                              |
| `src/clock.rs`           | `MockClock` та константа наносекунд за мілісекунду.                                                            |
| `src/wake.rs`            | `MockWake`, потоковий реєстр пробудження та номер драйвера.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` та вільний список слотів сигналів.                                |
| `src/topo.rs`            | `MockTopo` та фіксована конфігурація з 12 обробників.                                                          |
| `src/fs.rs`              | Чисто в пам'яті дерево каталогів `MockFs` та дескриптори `MockFile`.                                           |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` та `MockUnboundSock`.                                   |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, черга операцій та різні асинхронні завдання.                                     |
| `examples/mock_chaos.rs` | Повна демонстрація: топологія, zero-copy, скасування, файли, позичені буфери, звільнення сторінок та годинник. |

## Використання та інтерфейс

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

Повну робочу демонстрацію див. [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Інтерфейс

### Драйвер та платформа

`MockPlatform` реалізує `Platform`: `probe_topo` повертає `MockTopo`, `new_driver` повертає драйвер та дескриптор пробудження; пов'язані типи `Topo`, `Wake` та `Driver` — це відповідно `MockTopo`, `MockWake` та `MockDriver`.

`MockDriver` тримає стан усього тестового циклу та може використовуватися лише в потоці, що його створив.

- `new` / `with_chaos`: створюють спокійний драйвер за `DriverCfg` або з явним хаотичним конфігураційним об'єктом; обидва повертають `Rc<Self>` та `MockWake`.
- `tick`: переміщує буферну чергу до списку активних операцій і просунується на один крок; повертає кількість завершених операцій на цьому кроці.
- `advance_clock` / `now_ns`: ручне просування або читання модельного часу.
- `chaos_stat`: отримати знімок лічильників.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: кількість активних слотів, кількість сторінок 4 КБ, межа покоління та накопичена кількість звільнених сторінок.
- `tcp_pair` / `uds_pair`: створити пару з'єднаних потокових кінців.
- `set_direct_supported`: визначити, чи приймати безбуферне відкриття.
- `take_wake_cnt` / `take_wake_record`: прочитати та обнулити локальні записи пробудження; другий одночасно повертає останнє джерельне ядро, зареєстроване через `wake_from_core` у потоці-власнику.
- Реалізує `Clock`: `now_ns` прокидає до модельного годинника.
- Реалізує `IoDriver`: `flush_submit` переміщує буферну чергу, `submit_wait` просунується на один крок, `reclaim_idle` негайно звільняє вільні сторінки, `local_wake` повертає дескриптор пробудження, що вказує на цей цикл.
- Також реалізує `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` та `FsDriver`, вставляючи запити файлів і сокетів в один і той самий список активних операцій.

### Хаотична конфігурація та лічильники

`ChaosCfg` описує частку збоїв; відсоткові поля, встановлені через методи `with_*`, обрізаються до 100.

- `seed`: зерно відтворюваного потоку випадковості.
- `reorder_pct`: відсоток завершень у перемішаному порядку.
- `short_io_pct`: відсоток передач, що обрізаються.
- `short_max_len`: максимальна довжина обрізаної передачі в байтах.
- `enobufs_pct`: відсоток невдачних виділень керованих буферів.
- `zc_notif_delay_max`: максимальна кількість тактів затримки перед сповіщенням zero-copy.
- `stale_cqe_pct`: відсоток залишених запізнюваних завершень.
- `reclaim_every_tick`: кожні скільки тактів звільняти вільні сторінки; нуль означає вимкнено.
- `new`: спокійна конфігурація без інжегування збоїв; `Default` еквівалентний `new(0)`.
- `stress`: інтенсивна конфігурація: перемішування 40%, обрізання передачі 35%, обмеження обрізаної передачі 64 байти, вичерпання 15%, затримка сповіщення 3 такти, запізнювання 30%, звільнення кожні 16 тактів.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: поступове перевизначення відповідних полів.

`ChaosStat` зберігає лічильники: `submit_cnt` — кількість подань, `complete_cnt` — кількість завершень, `reorder_cnt` — кількість перемішувань, `short_io_cnt` — кількість обрізаних передач, `enobufs_cnt` — кількість вичерпань (враховуються як вичерпання пула, так і інжеговане вичерпання), `zc_more_cnt` — кількість перших завершень з `MORE`, `zc_notif_cnt` — кількість завершень сповіщень, `cancel_cnt` — кількість викинутих активних завдань, `orphan_drop_cnt` — кількість звільнених осиротілих слотів (враховуються звільнені осиротілі слоти при завершенні та незайняті кінці, звільнені при знищенні), `stale_cqe_injected_cnt` — кількість інжегованих запізнюваних завершень, `stale_cqe_ignored_cnt` — кількість викинутих запізнюваних завершень, `reclaim_page_cnt` — кількість звільнених сторінок.

`MOCK_ENOBUFS_MSG` — повідомлення про помилку, що супроводжує інжеговане вичерпання; `is_enobufs` визначає, чи є помилка саме цим інжегуванням, за умови, що це `OutOfMemory` і повідомлення містить `ENOBUFS`.

### Топологія

`MockTopo` імітує 2 NUMA-вузли, кожен має 2 ядра продуктивності та 2 ядра енергоефективності; кожне ядро продуктивності має 2 гіперпоточні брати, разом 12 логічних обробників.

- `new` / `with_cpu_li` / `Default`: побудувати конфігурацію за замовчуванням або за списком обробників, наданим викликаючим.
- `reset_pin`: очистити записи про прив'язку ядра для поточного потоку.
- `Topology`: `probe` повертає фіксовану конфігурацію, `allowed_cpu_li` дає список обробників, `pin_current` фіксує поточний обробник, `pin_verify` звіряє запис.

### Пробудження

`MockWake` — міжпотоковий дескриптор пробудження, реалізує `RemoteWake`.

- `wake` / `wake_from_core`: у потоці-власнику накопичують лічильник, `wake_from_core` додатково фіксує джерельне ядро; в іншому потоці обидва лише викликають `Thread::unpark`, не змінюючи реєстр.
- Пробудження, що надійшло після знищення драйвера, не відновлює запис у реєстрі; потоковий реєстр не залишається.
- `MockDriver::take_wake_record` читає та обнуляє лічильник і останнє джерельне ядро; `take_wake_cnt` повертає лише лічильник, також обнуляючи цей запис.

### Годинник

`MockClock` — монотонний годинник, що не читає час операційної системи.

- `new`: зупиняється на нульовій позначці.
- `now_ns` / `tick_cnt`: поточна кількість наносекунд та виконаних кроків.
- `advance` / `advance_ns`: просунути за часовим інтервалом або кількістю наносекунд; насичене додавання.
- `step_tick`: просунути на задану кількість наносекунд і збільшити кількість кроків на одиницю.
- `Clock::now_ns`: імені з власним методом, прокидає до того ж значення.

### Файлова система

`MockFs` — чисто в оперативній пам'яті реалізація за `FsDriver`: кореневий каталог — `/`, шляхи розбиваються за `/` та `\` і спрощуються `.` і `..`; кожен відкритий файл відповідає одному дескриптору, список каталогів впорядкований за назвою. `MockFile` — дескриптор з номером, реалізує `Debug`.

- Під час відкриття перевіряються прапорці `direct`, `create`, `create_new` та `truncate`; батьківський шлях має бути каталогом, повторне створення повертає `AlreadyExists`.
- Читання та запис перевіряються за режимом відкриття; дозапис відбувається в кінець файлу; запис розширює файл нулями; `file_alloc` лише резервує місткість; `file_set_len` змінює довжину.
- Операції з каталогами покривають створення, рекурсивне створення, видалення файлів, видалення порожніх каталогів, перейменування, синхронізацію каталогів та отримання списку; кореневий каталог не можна видалити або перейменувати; перейменування не може перемістити каталог у власне піддерево.
- Невалідний UTF-8 у шляху, вихід за межі адресного простору, непорожній каталог тощо мапуються у відповідні `io::ErrorKind`.

Пов'язаний тип `File` у `FsDriver` — це `MockFile`; методи включають `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а також `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` у `SendFileDriver` читає вказаний діапазон з модельного файлу та записує його у потоковий кінець, повертає фактичну кількість байтів.

### Пул буферів та сокети

`MockBufPool` створюється через `NetDriver::buf_pool_new` і зберігає фіксовану кількість нульово ініціалізованих блоків.

- `total_cap` / `buf_len` / `free_cnt`: загальна кількість блоків, кількість байтів на блок та поточна кількість вільних.
- Невдаче отримання блоку повідомляє `ENOBUFS`; інжеговане вичерпання також призводить до тієї ж помилки.
- `MockManagedBuf` — позичений блок: `as_slice` повертає ініціалізований префікс, `cap` повертає повну місткість блоку; реалізує `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` та `SetLen`; при знищенні повертає блок у пул.

`MockSock` — дескриптор сокета, зареєстрований у драйвері. `MockUnboundSock` — дескриптор, відкритий драйвером, але ще не переданий подієвому циклу; `sock_adopt` звіряє драйвер і потік-власник, чужий дескриптор повідомляє `Unsupported`; прийнятий, але не призначений дескриптор реєструється при знищенні у потоці-власнику, драйвер на наступному кроці звільняє кінець.

Методи `NetDriver` — `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` та `sock_close`; два методи прийому сокетів зі стандартної бібліотеки повертають `Unsupported`.

`TcpDriver` покриває `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` та `tcp_shutdown`; `tcp_connect_with` спочатку з'єднується, потім надсилає буфер.

`UdpDriver` покриває `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` та `udp_send_gso`, а також неблокуючі `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` та `try_send_gso`. За замовчуванням розмір вантажу сегмента — 1472 байти; тимчасові порти для датаграм призначаються починаючи з 50000.

`UdsDriver` покриває `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` та `uds_shutdown`; таблиця слухання за шляхом гарантує, що той самий шлях може бути прив'язаний лише раз; локальна адреса позначається не визначеною адресою.

### Розширена хаотична симуляція

- `ExtChaosCfg` та `ExtChaosStat`: відповідно ін'єктують переповнення спостереження за каталогами (`watch_overflow_pct`), перемішування порядку (`watch_reorder_pct`), конфлікти байтових блокувань (`lock_conflict_pct`), обмеження квоти дескрипторів UDS (`handle_quota_cap`) та обрізання контрольних повідомлень (`cmsg_trunc_pct`).
- Контракт покриття: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, жорсткі посилання, м'які посилання, діапазонні блоки, часові позначки та векторне читання/записування), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` та `TtyDriver` — усі зберігають одноядерність без системних викликів та сумісність із суворими перевірками Miri.
