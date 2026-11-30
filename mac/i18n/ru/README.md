[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Бэкенд macOS для среды выполнения hio, реализованный непосредственно на основе интерфейса `kevent64` из `kqueue` и предоставляющий циклу выполнения на одном ядре управление топологией и качеством обслуживания, межпоточные пробуждения, кэш готовности сокетов, поддержку TCP, UDP, сокетов домена Unix и файловый пул, запускаемый по требованию.

В macOS отсутствует `eventfd`, а асинхронная отправка операций для сокетов невозможна. В `hio_mac` цикл работает на одном дескрипторе `kqueue`: отправка операций, сбор завершений и пробуждение сведены к одному пути. Обычные файлы не могут обслуживаться через `kqueue`, поэтому они передаются потокам файлового пула, запускаемого по требованию.

## Основные особенности

- Цикл событий на одном дескрипторе: отправка операций, сбор завершений и пробуждение используют общий `kqueue`; изменения передаются ядру пакетами по 128 записей с чтением квитанций `EV_ERROR`, а максимальный размер пакета событий также равен 128.
- Уведомления о готовности по фронту: при первом принятии сокета на обслуживание фильтры `EVFILT_READ` и `EVFILT_WRITE` (`EV_CLEAR`) временно сохраняются, а их регистрация пакетно отправляется при следующем вызове `submit_wait`; в установившемся режиме приём и передача больше не требуют отправки изменений. Каждый сокет напрямую связан с локальным для ядра кэшем `Rc<SockReady>`, поэтому горячий путь не использует блокировок.
- Межпоточное пробуждение: `MacWake` хранит общий флаг бодрствования и зарегистрированный `EVFILT_USER`; пока целевой цикл работает, изменяется только флаг, а обращение к ядру через `NOTE_TRIGGER` происходит лишь когда цель спит или собирается заснуть.
- Размещение с учётом качества обслуживания: `MacTopo` извлекает сведения о производительных и энергоэффективных ядрах из `hw.perflevel*`, при размещении задаёт класс качества обслуживания `pthread` и добавляет подсказку Mach о привязке к кешу.
- Необязательный дисковый пул: `FsPool` запускается при первой файловой операции; рабочие потоки с классом `QOS_CLASS_USER_INITIATED` размещаются на производительных ядрах, чтобы при синхронных всплесках нагрузки избежать задержек на пробуждение потоков в другом кластере. Основной поток и рабочие потоки взаимодействуют через два кольцевых буфера с одним производителем и одним потребителем, выровненных по 128 байтам; слоты колец умещаются в одну строку кэша (`FsOp` ≤ 48 байт, `SubJob` и `DoneJob` ≤ 64 байт), а освобождённые боксы `OpenPath` и `IovSet` возвращаются в пул для повторного использования.
- Синхронное уничтожение: деструкторы `Drop` для `MacFile` и `MacSock` напрямую через стандартные `file_drop` / `sock_drop` освобождают дескрипторы и регистрации готовности в вызывающем потоке, не создавая задач и не завися от работы цикла.
- Ортогональные срезы возможностей: `net`, `tcp`, `udp`, `uds` и `fs` управляются независимо и подключают соответствующие примитивы только по необходимости.

## Управление возможностями

| Название флага     | Также включает | Новые возможности                                                                                          |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Пустой по умолчанию | Нет       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`     |
| `net`      | Нет       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, таблица готовности сокетов                     |
| `tcp`      | `net`    | Реализация `TcpDriver`, подключение через `connectx`, векторная отправка/приём, управляемое получение пакетов по подсказке `kevent64_s::data` |
| `udp`      | `net`    | Реализация `UdpDriver`, отправка/приём партиями по 64 пакета, отправка/приём ECN, проверка назначения подключённого сокета |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (атомарная передача нескольких дескрипторов через `SCM_RIGHTS`)       |
| `fs`       | Нет       | `MacFile`, `FsOp`, `FsPool`, полный набор асинхронных файловых операций, `FsExtDriver`, `FsBulkDirDriver` (на базе `getattrlistbulk`) |
| `watch`    | Нет       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) и `MountWatchDriver` (`EVFILT_FS` + `getfsstat`)      |
| `shm`      | Нет       | `ShmDriver` и `MacShm` (`shm_open` + `mmap`)                                                           |
| `proc`     | Нет       | `ProcSpawnDriver` (наследование по белому списку на основе `posix_spawnp`, `Suspend`/`Resume`/`Kill`)   |
| `tty`      | Нет       | `TtyDriver` и `MacRawGuard`                                                                            |
| `signal`   | Нет       | `SignalDriver` и `MacSignal` (`EVFILT_SIGNAL`)                                                         |

При одновременном включении `fs` и `tcp` `MacDriver` дополнительно реализует `SendFileDriver`, передавая диапазон файла в сокет через `sendfile` в Darwin.

## Структура файлов

- `src/lib.rs`: организация модулей, управление возможностями и публичные реэкспорты корня crate.
- `src/error.rs`: `MacError` и преобразование в `io::Error`.
- `src/topo.rs`: разбор топологии и размещение с учётом качества обслуживания в `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: `MacWake` — реализация пробуждения через общий флаг бодрствования и `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` и цикл событий `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодирование адресов сокетов и ожидание готовности.
- `src/tcp.rs`: `TcpDriver`, установление соединений через `connectx`, векторизованный приём и передача, управляемый приём пакетов и `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, пакетная обработка через `recvmsg_x`/`sendmsg_x` и попакетный резервный путь.
- `src/uds.rs`: `UdsDriver`, кодирование адресов домена Unix и очистка устаревших путей.
- `src/fs_pool.rs`: `FsPool`, кольца с одним производителем и одним потребителем, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрация межпоточного пробуждения, дополнительной обработки очередей, промежуточного хранения отправок и освобождения ресурсов при простое.

## Использование и интерфейсы

Следующий полный работоспособный пример соответствует `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Базовый драйвер и межпоточное пробуждение

- `MacPlatform` реализует `Platform`; `probe_topo` возвращает `MacTopo`, а `new_driver` создаёт `Rc<MacDriver>`, привязанный к текущему потоку, и `MacWake`, который можно передавать между потоками. Также можно использовать эквивалентный `MacDriver::new`.
- `MacDriver` реализует `IoDriver` и предоставляет `flush_submit`, `submit_wait`, `reclaim_idle` и `local_wake`. `submit_wait(None)` ожидает завершения, пробуждения или сигнала, а `Some(d)` ограничивает длительность ожидания; время ожидания свыше `i32::MAX` секунд усекается.
- Кроме того, у `MacDriver` есть `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` и `register_aux_drain`. После включения `net` предоставляются `ready_live_cnt` и `ready_seg_cnt`; после включения `fs` — `fs_pool_started` и `fs_pool`.
- `AuxDrain::drain` возвращает количество записей, обработанных в текущем раунде. `submit_wait` по одному разу обрабатывает зарегистрированные источники перед засыпанием и после возврата, поэтому записи, добавленные основным потоком, не требуют ожидания таймера, а записи, добавленные другими потоками, поступают вместе с пробуждением.
- `MacWake` реализует `RemoteWake`, а `wake` можно вызывать из любого потока. После закрытия дескриптора вызов становится холостой операцией; пока целевой цикл работает, устанавливается только общий флаг, а `EVFILT_USER` активируется лишь когда цель простаивает.

### Обнаружение топологии и часы

- `MacTopo` реализует `Topology`, считывает `hw.nperflevels`, а также `hw.perflevel{level}.logicalcpu` и `hw.perflevel{level}.physicalcpu`, помечает уровень ноль как производительные ядра, а остальные — как энергоэффективные; при отсутствии этого дерева выполняется откат к `hw.logicalcpu`, `hw.ncpu` и `hw.physicalcpu`.
- `pin_current` в зависимости от типа ядра устанавливает `QOS_CLASS_USER_INTERACTIVE` или `QOS_CLASS_UTILITY` и записывает метку привязки к кешу через `thread_affinity_policy`; `pin_verify` считывает политику привязки обратно, а если ядро не поддерживает такой запрос, использует подсказку качества обслуживания текущего потока.
- `MacClock` реализует `Clock`, а `now_ns` и `mono_now_ns` считывают `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Эти часы предоставляются commpage, их опрос не требует системного вызова, а монотонность сохраняется в течение всего времени жизни процесса.
- Модуль `platform` существует только в сборках для macOS, а `IS_NATIVE` всегда истинно.

### Общие сокеты и буферы

Требуется включить возможность `net`.

- `UnboundSock` инкапсулирует дескриптор, ещё не принадлежащий какому-либо циклу, реализует `AsRawFd` и `AsFd`, позволяет просматривать семейство протоколов и тип через `domain` и `sock_type`, а также перемещаться по значению между ядрами.
- `MacSock` — сокет, принятый циклом; он предоставляет `raw_fd`, `domain`, `sock_type` и `AsRawFd`. Этот тип нельзя передавать между потоками, а при уничтожении он возвращает слот готовности.
- `MacBufPool` предоставляет `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `MacManagedBuf` предоставляет `len`, `cap`, `is_empty`, `class`, `as_slice` и реализует `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` и `SetLen`.
- `MacDriver` реализует `NetDriver` и предоставляет `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` и стандартный `sock_drop`. Для всех новых дескрипторов единообразно устанавливаются неблокирующий режим, `FD_CLOEXEC` и `SO_NOSIGPIPE`, а в соответствии с `SockCfg` настраиваются повторное использование адреса, `TCP_NODELAY`, буферы приёма и передачи и `IPV6_V6ONLY`.
- При кодировании адреса записывается `sin_len` или `sin6_len`; при декодировании сначала проверяется, что длины достаточно для семейства адресов и соответствующего варианта, а затем считываются поля.

### Передача TCP и отправка файла

- После включения возможности `tcp` `MacDriver` реализует `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_connect_with` в первую очередь вызывает `connectx` и отправляет первый пакет вместе с SYN; если ядро отклоняет этот вызов, выполняется откат к обычному `connect` с последующей отправкой. После асинхронного установления соединения `SO_ERROR` позволяет отличить успех от отказа.
- Векторизованный приём и передача используют `readv` и `writev`; до 16 `iovec` размещаются в стеке, при большем количестве — в куче, с ограничением `IOV_MAX`. В Darwin у `tcp_send_zc` нет пути с нулевым копированием, поэтому он идентичен `tcp_send`.
- `tcp_recv_managed` считывает подсказку о числе байтов из события готовности, при необходимости перепроверяет её с помощью `FIONREAD` и одного `MSG_PEEK`, затем по подсказке берёт из пула блок минимального подходящего размера; если подсказка не подтверждается, блок возвращается в пул, и поток снова засыпает.
- При одновременном включении `fs` и `tcp` `MacDriver::send_file_fd` и `SendFileDriver::send_file_raw` используют `sendfile` для передачи диапазона файла. Ядро даже при `EAGAIN` или прерывании сигналом сообщает число уже записанных байтов, и цикл соответственно сдвигает смещение; запрос нулевой длины возвращается непосредственно до вызова.

### Пакетная обработка UDP и ECN

Требуется включить возможность `udp`.

- `MacDriver` реализует `UdpDriver`, включая синхронную настройку (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронные одиночные и пакетные операции приёма и передачи (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), а также неблокирующие быстрые пути (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- В одной группе может быть не более 64 датаграмм. `recvmsg_x` и `sendmsg_x` разрешаются через `dlsym(RTLD_DEFAULT, ...)` при первом использовании и кешируются на уровне процесса; при отсутствии символа или возврате `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` выполняется попакетный откат к `recvmsg` и `sendmsg`. В отладочных сборках установка `HIO_MAC_UDP_NO_MSG_X` принудительно выбирает резервный путь.
- `MsghdrX` объявлен в соответствии с `struct msghdr_x` из XNU; утверждения времени компиляции фиксируют смещение каждого поля открытого `msghdr`, а также общий размер и выравнивание по этой структуре.
- На стороне приёма класс трафика каждого пакета считывается через `IP_RECVTOS` или `IPV6_RECVTCLASS`, а младшие два бита используются как кодовая точка ECN; `set_tos_ecn` записывает значения в `IP_TOS` и `IPV6_TCLASS` соответственно.
- Перед пакетной отправкой через подключённый сокет адрес узла сначала считывается с помощью `getpeername` и сравнивается для каждой датаграммы; при несовпадении возвращается `EISCONN`, что не позволяет `sendmsg_x` незаметно игнорировать адрес назначения на быстром пути подключённого сокета.
- `set_gro` принимает запрос, но не выполняет объединение, а `gso_max_seg` возвращает 1; `udp_send_gso` передаёт каждый сегмент пакетному вызову как отдельную датаграмму.

### Сокеты домена Unix

Требуется включить возможность `uds`.

- `MacDriver` реализует `UdsDriver` и предоставляет `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Путь должен быть непустым путём в файловой системе: абстрактные имена, первый байт которых равен NUL, отклоняются; ошибку также вызывают внутренние NUL и путь, который вместе с завершающим NUL не помещается в `sun_path`; при кодировании записывается `sun_len`, а длина охватывает семейство адресов, путь и завершающий NUL.
- При `EADDRINUSE` `uds_bind` сначала пытается подключиться к этому пути датаграммным зондом: удаляются с последующей повторной попыткой только устаревшие записи, которые по-прежнему являются файлами сокетов и возвращают `ECONNREFUSED`; активные прослушиватели, обычные файлы, каталоги и символьные ссылки остаются без изменений.

### Файловые операции и дисковый пул

Требуется включить возможность `fs`.

- `MacFile` предоставляет `raw_fd`, `AsRawFd` и `Debug`. Дескриптор хранится как `Rc<OwnedFd>`, выполняющиеся операции владеют собственными клонами, поэтому даже после отмены future и удаления дескриптора его закрывает последний владелец.
- `FsPool` запускается по требованию через `MacDriver::fs_pool`. `submit` возвращает `FsFuture`, а `submit_batch` — `Vec<FsFuture<R>>` в порядке входных данных; результатом во всех случаях является `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` и `worker_qos` предназначены для мониторинга.
- `FsOp` предоставляет `nop`, `callback`, а также небезопасные конструкторы `read_at` и `write_at`, требующие от вызывающей стороны гарантировать время жизни дескриптора и буферов. При преждевременном удалении future выполнение сокращается по флагу отмены в слоте кольца; оставленная полезная нагрузка хранится рядом со слотом и освобождается основным потоком при обработке событий завершения.
- Между основным и рабочими потоками используются два кольца на 256 слотов, каждое с одним производителем и одним потребителем; каждый из двух индексов занимает отдельную 128-байтовую строку кеша. И перед засыпанием рабочего потока, и перед подачей сигнала основным потоком выполняется барьер `SeqCst`, чтобы переупорядочивание записи и чтения на ARM64 не приводило к потере пробуждений. Рабочий поток перехватывает панику операции и публикует завершение с ошибкой, предотвращая безвозвратную потерю слота кольца.
- `MacDriver` реализует `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартный `file_drop`, а также `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- В Darwin нет `O_DIRECT`, но `direct_supported` возвращает истину: при открытии `F_NOCACHE` отключает унифицированный буферный кеш для этого дескриптора, а отклонение подсказки приводит к ошибке открытия; `no_cache` лишь пытается отключить кеш по мере возможности. Обычные чтение и запись передаются рабочим потокам через `pread` и `pwrite` соответственно, а длина одной операции не превышает `i32::MAX`; для дескрипторов с `O_APPEND` вместо этого используется `write`, поскольку XNU теряет семантику добавления при `pwrite`.
- Для `file_sync` режимы `SyncMode::Data` и `SyncMode::Barrier` используют `F_BARRIERFSYNC`, а `SyncMode::Full` — `F_FULLFSYNC`; если том не поддерживает соответствующую команду, выполняется откат к `fsync`. `fs_sync_dir` открывает каталог с `O_DIRECTORY`, после чего выполняет `F_FULLFSYNC`.
- `file_alloc` использует `F_PREALLOCATE` и `F_PEOFPOSMODE` для резервирования пространства до заданного конца файла: сначала требуется непрерывность, после неудачи это требование снимается и выполняется повторная попытка; `file_advise` включает и отключает последовательное упреждающее чтение через `F_RDAHEAD`, а `Advise::DontNeed` немедленно возвращается.

### Кросс-компиляция для платформ, отличных от macOS

Для целей, отличных от macOS, модули драйвера, сети и файлов не компилируются; экспортируются только `MacError` и `From<MacError> for io::Error`, а модуль `platform` также отсутствует. Благодаря этому вышестоящее рабочее пространство может выполнять кроссплатформенную компиляцию и проверки в Linux, Windows и других средах.
