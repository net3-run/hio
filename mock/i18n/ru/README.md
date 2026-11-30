[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Детерминированный хаотический бэкенд hio для одноядерного событийного цикла: воспроизводимое внедрение отказов, файловая система и сеть на чистой памяти, а также вручную управляемые часы. Операции с завершением — подача, завершение, отмена и освобождение — выполняются в одном тестовом цикле, что позволяет многократно проверять пути нулевого копирования, аренды буферов и освобождения страниц без реального ядра.

## Основные особенности

- Внедрение отказов на одном ядре: все операции выстраиваются в очередь драйвера на одном потоке; по семени внедряются завершение в неправильном порядке, укороченная передача, исчерпание управляемых буферов и запоздалые завершения.
- Страничная таблица слотов: `PagedSlab` размещает 64 активных слотов в 4-КБ страницах; полностью пустые страницы освобождаются при периодическом или ручном сборе по уровню экспоненциального скользящего среднего; освобождение повышает `gen_floor`, и запоздалые завершения не попадают в переиспользуемые слоты.
- Двухэтапное нулевое копирование: `tcp_send_zc` сначала получает завершение с флагом `MORE` — буфер ещё удерживается ядром; затем `NOTIF` будит задачу и возвращает тот же блок. При отбрасывании задачи токен `ManuallyDrop` оставляет право собственности в слоте, и освобождение происходит только по прибытии уведомления.
- Бэкенд на чистой памяти: `MockFs` хранит дерево каталогов и содержимое файлов, `MockNet` соединяет потоковые конечные точки кольцами байтов; датаграммы поддерживают пакетную отправку и приём, разгрузку сегментации и биты явного уведомления о конгестии.
- Инъекция сигналов в памяти: `SignalState` поддерживает наблюдение `MockSignal` через свободный список слотов, `inject_signal` и `inject_signal_err` фиксируют доставку и сбой по маске сигнала, не теряя событий между последовательными `await`, без системных вызовов и атомарных инструкций.
- Ручные часы: `MockClock` не читает время ОС; тестовый цикл продвигает его по шагам, и драйвер на каждом шаге сдвигает время ровно на 1 мс.
- Воспроизводимость по семени: одинаковое семя `ChaosCfg` порождает ту же последовательность отказов; изменения счётчиков и страниц слотов можно сравнивать шаг за шагом.

## Структура файлов

| Файл                     | Содержимое                                                                                                       |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Экспорт модулей; все публичные интерфейсы импортируются из корня пакета.                                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` и поток случайных чисел.                               |
| `src/clock.rs`           | `MockClock` и константа наносекунд в миллисекунде.                                                               |
| `src/wake.rs`            | `MockWake`, потоколокальная регистрация пробуждений и номера драйверов.                                          |
| `src/signal.rs`          | `SignalState`, `MockSignal` и свободный список сигнальных слотов.                                |
| `src/topo.rs`            | `MockTopo` и фиксированная топология из 12 процессоров.                                                          |
| `src/fs.rs`              | Дерево каталогов `MockFs` на чистой памяти и дескрипторы `MockFile`.                                             |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` и `MockUnboundSock`.                                      |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, очередь операций и различные асинхронные задачи.                                   |
| `examples/mock_chaos.rs` | Полная демонстрация: топология, нулевое копирование, отмена, файлы, аренда буферов, освобождение страниц и часы. |

## Использование и интерфейсы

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

Полная работающая демонстрация — в [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Интерфейсы

### Драйвер и платформа

`MockPlatform` реализует `Platform`: `probe_topo` возвращает `MockTopo`, `new_driver` — драйвер и дескриптор пробуждения; ассоциативные типы `Topo`, `Wake` и `Driver` — это `MockTopo`, `MockWake` и `MockDriver` соответственно.

`MockDriver` хранит состояние всего тестового цикла и может использоваться только в потоке, где он был создан.

- `new` / `with_chaos`: создаёт «тихий» драйвер по `DriverCfg` или с явной конфигурацией хаоса; оба возвращают `Rc<Self>` и `MockWake`.
- `tick`: переносит отложенную очередь в список операций в перелёте и делает один шаг; возвращает число завершённых операций на данном шаге.
- `advance_clock` / `now_ns`: ручное продвижение или чтение симулированного времени.
- `chaos_stat`: извлекает снимок счётчиков.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: число активных слотов, число страниц 4 КБ, нижняя граница поколения и накопленное число освобождённых страниц.
- `tcp_pair` / `uds_pair`: создаёт пару подключённых потоковых конечных точек.
- `set_direct_supported`: определяет, принимаются ли небуферизованные открытия.
- `take_wake_cnt` / `take_wake_record`: считывает и обнуляет локальную запись о пробуждениях; вторая также возвращает последнее исходное ядро, зарегистрированное в потоке-владельце через `wake_from_core`.
- Реализация `Clock`: `now_ns` пересылает запрос в симулированные часы.
- Реализация `IoDriver`: `flush_submit` переносит отложенную очередь, `submit_wait` делает один шаг, `reclaim_idle` немедленно освобождает неиспользуемые страницы, `local_wake` возвращает дескриптор пробуждения, указывающий на данный цикл.
- Также реализует `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` и `FsDriver`, помещая запросы к файлам и сокетам в один и тот же список операций в перелёте.

### Конфигурация хаоса и счётчики

`ChaosCfg` описывает вероятности отказов; процентные поля при установке через методы `with_*` ограничиваются значением 100.

- `seed`: семя воспроизводимого потока случайных чисел.
- `reorder_pct`: процент завершений в неправильном порядке.
- `short_io_pct`: процент укороченных передач.
- `short_max_len`: максимальная длина укороченной передачи в байтах.
- `enobufs_pct`: процент неудачных аллокаций управляемых буферов.
- `zc_notif_delay_max`: максимальная задержка в тактах перед уведомлением о нулевом копировании.
- `stale_cqe_pct`: процент запоздалых завершений.
- `reclaim_every_tick`: период освобождения неиспользуемых страниц в тактах; ноль означает отключение.
- `new`: «тихая» конфигурация без внедрения отказов; `Default` эквивалентен `new(0)`.
- `stress`: высоконагруженная конфигурация — 40 % завершений в неправильном порядке, 35 % укороченных передач, лимит 64 байта, 15 % исчерпаний, задержка уведомления 3 такта, 30 % запоздалых, освобождение каждые 16 тактов.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: поэлементная переопределение соответствующих полей.

`ChaosStat` хранит счётчики: `submit_cnt` — подача, `complete_cnt` — завершение, `reorder_cnt` — переупорядочение, `short_io_cnt` — укороченные передачи, `enobufs_cnt` — исчерпания (считываются и исчерпание пула, и внедрённое исчерпание), `zc_more_cnt` — первые завершения с `MORE`, `zc_notif_cnt` — завершения уведомлений, `cancel_cnt` — отброшенные операции в перелёте, `orphan_drop_cnt` — освобождённые осиротевшие слоты (считываются и осиротевшие слоты, освобождённые при завершении, и неусыновлённые конечные точки, освобождённые при деструкции), `stale_cqe_injected_cnt` — внедрённые запоздалые завершения, `stale_cqe_ignored_cnt` — проигнорированные запоздалые завершения, `reclaim_page_cnt` — число освобождённых страниц.

`MOCK_ENOBUFS_MSG` — текстовое сообщение об ошибке, присваиваемое при внедрении исчерпания; `is_enobufs` определяет, является ли ошибка данным внедрением, при условии `OutOfMemory` и наличии `ENOBUFS` в сообщении.

### Топология

`MockTopo` моделирует 2 узла NUMA; каждый содержит 2 производительных ядра и 2 энергоэффективных ядра; каждое производительное ядро имеет 2 SMT-потока, итого 12 логических процессоров.

- `new` / `with_cpu_li` / `Default`: создаёт топологию по умолчанию или по списку процессоров, переданному вызывающей стороной.
- `reset_pin`: сбрасывает запись о привязке к ядру для текущего потока.
- `Topology`: `probe` возвращает фиксированную топологию, `allowed_cpu_li` выдаёт список процессоров, `pin_current` фиксирует текущий процессор, `pin_verify` проверяет привязку.

### Пробуждение

`MockWake` — дескриптор межпоточного пробуждения, реализует `RemoteWake`.

- `wake` / `wake_from_core`: в потоке-владельце инкрементируют счётчик, `wake_from_core` дополнительно фиксирует исходное ядро; в ином потоке оба просто вызывают `Thread::unpark`, не изменяя таблицу регистрации.
- Пробуждения, пришедшие после уничтожения драйвера, не восстанавливают запись в таблице; потоколокальная таблица не удерживается.
- `MockDriver::take_wake_record` читает и обнуляет счётчик и последнее исходное ядро; `take_wake_cnt` возвращает только счётчик, также обнуляя запись.

### Часы

`MockClock` — монотонные часы, не читающие время операционной системы.

- `new`: нулевая точка отсчёта.
- `now_ns` / `tick_cnt`: текущее время в наносекундах и число выполненных шагов.
- `advance` / `advance_ns`: продвижение на временной интервал или на число наносекунд; сложение с насыщением.
- `step_tick`: продвигает на заданное число наносекунд и увеличивает счётчик шагов на единицу.
- `Clock::now_ns`: одноимённый метод трейта; пересылает запрос к тому же значению.

### Файловая система

`MockFs` — реализация `FsDriver` на чистой памяти: корневой каталог — `/`, пути разбиваются по `/` и `\`, компоненты `.` и `..` разрешаются; каждому открытому файлу соответствует дескриптор, список каталогов сортируется по имени. `MockFile` — дескриптор с номером, реализует `Debug`.

- При открытии проверяются флаги `direct`, `create`, `create_new` и `truncate`; родительский путь должен быть каталогом, повторное создание возвращает `AlreadyExists`.
- Чтение и запись проверяют права согласно режиму открытия; дозапись происходит в конец файла; запись расширяет файл нулями; `file_alloc` лишь резервирует объём; `file_set_len` изменяет длину.
- Операции с каталогами: создание, рекурсивное создание, удаление файла, удаление пустого каталога, переименование, синхронизация и перечисление; корневой каталог нельзя удалить или переименовать, каталог нельзя переместить в собственное поддерево.
- Недопустимый UTF-8 в пути, выход за пределы пространства адресов, непустой каталог и подобные ситуации отображаются в соответствующие значения `io::ErrorKind`.

Ассоциативный тип `File` в `FsDriver` — это `MockFile`; методы включают `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а также `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` в `SendFileDriver` считывает заданный диапазон из симулируемого файла и записывает его в потоковую конечную точку, возвращая фактическое число байтов.

### Пул буферов и сокеты

`MockBufPool` создаётся через `NetDriver::buf_pool_new` и хранит фиксированное число нулевых блоков.

- `total_cap` / `buf_len` / `free_cnt`: общее число блоков, размер блока в байтах и текущее число свободных.
- Неудачное получение блока возвращает `ENOBUFS`; внедрённое исчерпание ведёт к той же ошибке.
- `MockManagedBuf` — выданный блок: `as_slice` возвращает инициализированный префикс, `cap` — полный объём блока; реализует `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` и `SetLen`; при деструкции блок возвращается в пул.

`MockSock` — дескриптор сокета, зарегистрированный в драйвере. `MockUnboundSock` — дескриптор, открытый драйвером, но ещё не переданный в событийный цикл; `sock_adopt` проверяет драйвер и поток-владельца, чужой дескриптор возвращает `Unsupported`; принятый, но не усыновлённый дескриптор регистрируется при деструкции в потоке-владельце, и драйвер на следующем шаге освобождает конечную точку.

Методы `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`; два метода перехвата стандартных сокетов возвращают `Unsupported`.

`TcpDriver` покрывает `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`; `tcp_connect_with` сначала устанавливает соединение, затем отправляет буфер.

`UdpDriver` покрывает `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` и `udp_send_gso`, а также неблокирующие `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` и `try_send_gso`. По умолчанию нагрузка сегмента — 1472 байта, временные порты датаграмм назначаются начиная с 50000.

`UdsDriver` покрывает `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`; таблица прослушивания по пути гарантирует, что один путь может быть привязан только один раз; локальный адрес представлен неопределённым адресом.

### Расширенная хаотическая симуляция

- `ExtChaosCfg` и `ExtChaosStat`: инжектируют переполнение наблюдения каталога (`watch_overflow_pct`), нарушение порядка (`watch_reorder_pct`), конфликт байтовых блокировок (`lock_conflict_pct`), лимит квоты дескрипторов UDS (`handle_quota_cap`) и усечение контрольных сообщений (`cmsg_trunc_pct`).
- Покрытие контрактов: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, жёсткие и символические ссылки, диапазоновые блокировки, метки времени и векторные операции чтения/записи), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` и `TtyDriver` — все в однопоточном режиме без системных вызовов и совместимые со строгими проверками Miri.
