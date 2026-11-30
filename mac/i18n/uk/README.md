[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS-бекенд рантайму hio, реалізований безпосередньо на інтерфейсі `kevent64` `kqueue`, що забезпечує однопоточному виконавчому циклу керування топологією та якістю обслуговування, міжпоточне прокидання, кешування готовності сокетів, TCP, UDP, сокетів у домені Unix та файловий пул, що запускається за потреби.

У macOS немає `eventfd`, а також неможливо ініціювати асинхронне надання для сокетів. `hio_mac` використовує єдиний дескриптор `kqueue` як основу циклу; надання, збирання та прокидання зводяться до одного шляху; звичайні файли не можуть бути оброблені через `kqueue` — їх довіряють потоку файлового пулу, що запускається за потреби.

## Основні особливості

- Цикл подій на одному дескрипторі: відправлення, збирання та пробудження спільно використовують один `kqueue`; зміни передаються ядру партіями по 128 і читається відповідь `EV_ERROR`, граничний розмір партії подій також 128.
- Тригерування за фронтом готовності: при першому призначенні тимчасово зберігаються `EVFILT_READ` та `EVFILT_WRITE` (`EV_CLEAR`), які реєструються пакетною подачею наступного кола `submit_wait`; у стаціонарному режимі надсилання та отримання не подають змін; кожен сокет безпосередньо пов'язаний з одноядерним кешем `Rc<SockReady>`, гарячий шлях без блокування.
- Пробудження між потоками: `MacWake` тримає спільний прапорець пробудження та зареєстрований `EVFILT_USER`; коли цільовий цикл працює, змінюється лише прапорець; лише коли ціль у сні чи на порозі сну, звернення до ядра відбувається через `NOTE_TRIGGER`.
- Розміщення за якістю обслуговування: `MacTopo` визначає продуктивні та ефективні ядра з `hw.perflevel*`; при розмістанові встановлюється клас якості обслуговування `pthread` і додається підказка афінітності кешу Mach.
- Необов'язковий дисковий пул: `FsPool` запускається під час першої файлової операції; робочий потік резидує на ядрі продуктивності з `QOS_CLASS_USER_INITIATED`, щоб уникнути втрат на затримку прокидання між кластерами при синхронних сплесках; ядро та робочий потік спілкуються через два кільцеві буфери за схемою «один постачальник — один споживач», вирівняні за 128 байтів, де слоти обмежені одним рядком кешу (`FsOp` ≤ 48 байтів, `SubJob` та `DoneJob` ≤ 64 байтів); вільні блоки `OpenPath` та `IovSet` повертаються до пулу для повторного використання.
- Синхронне знищення: `Drop` для `MacFile` та `MacSock` безпосередньо через типові `file_drop` / `sock_drop` вивільняє дескриптори та реєстрації готовності у потоку виклику, не створюючи завдань і не покладаючись на роботу циклу.
- Ортогональні шматки функціональності: `net`, `tcp`, `udp`, `uds`, `fs` — кожен має свій вмикач, відповідні примітиви імпортується за потреби.

## Вмикачі функціональності

| Назва функції | Вмикається разом | Нові можливості |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Типово порожня функція | Немає | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Немає    | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, таблиця готовності сокетів |
| `tcp`      | `net`    | реалізація `TcpDriver`, встановлення з'єднання через `connectx`, векторний обмін даними, кероване отримання пакетів за вказівкою `kevent64_s::data` |
| `udp`      | `net`    | реалізація `UdpDriver`, пакетний обмін даними (64 пакети), обмін ECN, перевірка призначення для з'єднаних сокетів |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (атомарна передача кількох дескрипторів через `SCM_RIGHTS`) |
| `fs`       | Немає    | `MacFile`, `FsOp`, `FsPool`, повний набір асинхронних файлових операцій, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Немає    | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/труби) та `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Немає    | `ShmDriver` та `MacShm` (`shm_open` + `mmap`) |
| `proc`     | Немає    | `ProcSpawnDriver` (спадковий білий список через `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty`      | Немає    | `TtyDriver` та `MacRawGuard` |
| `signal`   | Немає    | `SignalDriver` та `MacSignal` (`EVFILT_SIGNAL`) |

При одночасному увімкненні `fs` та `tcp` `MacDriver` додатково реалізує `SendFileDriver` і передає файлові діапазони в сокет через Darwin `sendfile`.

## Розташування файлів

- `src/lib.rs`: організація модулів, вмикачі функціональності та публічний експорт кореня crate.
- `src/error.rs`: `MacError` і перетворення в `io::Error`.
- `src/topo.rs`: `MacTopo` — аналіз топології та розміщення за якістю обслуговування, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: спільний прапорець пробудження та реалізація пробудження через `EVFILT_USER` — `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` і цикл подій `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодування адрес сокетів та очікування готовності.
- `src/tcp.rs`: `TcpDriver`, з'єднання через `connectx`, векторне відправлення й отримання, керуване отримання та `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, партійне оброблення `recvmsg_x`/`sendmsg_x` та по пакетному відкату.
- `src/uds.rs`: `UdsDriver`, кодування адрес домену Unix та прибирання застарілих шляхів.
- `src/fs_pool.rs`: `FsPool`, кільце один-виробник-один-споживач, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` та `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрація пробудження між потоками, зливу допоміжних джерел, відкладеного відправлення та звільнення бездіяльних.

## Використання та інтерфейс

Нижче наведено повний робочий приклад, що відповідає `examples/wake_cancel.rs`:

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

### Базовий драйвер та пробудження між потоками

- `MacPlatform` реалізує `Platform`, `probe_topo` повертає `MacTopo`, `new_driver` створює прив'язаний до поточного потоку `Rc<MacDriver>` та `MacWake`, що можна передавати між потоками. `MacDriver::new` також доступний.
- `MacDriver` реалізує `IoDriver` і надає `flush_submit`, `submit_wait`, `reclaim_idle` та `local_wake`. `submit_wait(None)` чекає завершення, пробудження чи сигналу; `Some(d)` обмежує тривалість очікування; тайм-аути, що перевищують `i32::MAX` секунд, обрізаються.
- `MacDriver` також має `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` та `register_aux_drain`. З увімкненим `net` доступні `ready_live_cnt`, `ready_seg_cnt`; з увімкненим `fs` — `fs_pool_started` та `fs_pool`.
- `AuxDrain::drain` повертає кількість оброблених записів цього циклу. `submit_wait` зливає зареєстровані джерела по разі перед сном і після повернення, тому записи, що вставляє основний потік, не потребують очікування таймера, а записи з інших потоків прибувають разом з пробудженням.
- `MacWake` реалізує `RemoteWake`; `wake` можна викликати з будь-якого потоку. Після закриття дескриптора виклик стає нічим; якщо цільовий цикл працює, встановлюється лише спільний прапорець; лише при бездіяльності цілі спрацьовується `EVFILT_USER`.

### Виявлення топології та годинник

- `MacTopo` реалізує `Topology`, читає `hw.nperflevels` а також `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; рівень нуль позначається як продуктивне ядро, решта — як ефективні; за відсутності цього дерева відбувається відкат до `hw.logicalcpu`, `hw.ncpu` та `hw.physicalcpu`.
- `pin_current` встановлює `QOS_CLASS_USER_INTERACTIVE` або `QOS_CLASS_UTILITY` за типом ядра і записує мітку афінітності кешу через `thread_affinity_policy`; `pin_verify` читає знову політику афінітності, а за неможливості опитування ядром — використовує підказку якості обслуговування поточного потоку.
- `MacClock` реалізує `Clock`; `now_ns` та `mono_now_ns` читають `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Цей годинник надається commpage, збирання зразків не потрапляє в системні виклики, а значення залишаються монотонними протягом усього життя процесу.
- Модуль `platform` існує лише при збірці під macOS, `IS_NATIVE` завжди істинний.

### Універсальні сокети та буфери

Потрібне увімкнення функції `net`.

- `UnboundSock` інкапсулює дескриптор, що ще не належить якомусь циклу, реалізує `AsRawFd` та `AsFd`, дозволяє переглянути сімейство протоколів і тип через `domain`, `sock_type` і передаватися за значенням між ядрами.
- `MacSock` — прийнятий циклом сокет, надає `raw_fd`, `domain`, `sock_type` та `AsRawFd`. Тип не можна передавати між потоками; при знищенні звільняє слот готовності.
- `MacBufPool` надає `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` та `mapped_byte_cnt`; `MacManagedBuf` надає `len`, `cap`, `is_empty`, `class`, `as_slice` і реалізує `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` та `SetLen`.
- `MacDriver` реалізує `NetDriver` і надає `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` та типовий `sock_drop`. Нещодавно створені дескриптори єдиним чином встановлюються як неблокуючі, з `FD_CLOEXEC` та `SO_NOSIGPIPE`, а за `SockCfg` застосовуються повторне використання адрес, `TCP_NODELAY`, буфери надсилання та отримання, а також `IPV6_V6ONLY`.
- Кодування адреси записує `sin_len` або `sin6_len`; при декодуванні спершу перевіряється, що довжина достатня для покриття сімейства адрес та відповідного варіанту, потім читаються поля.

### TCP-передача та надсилання файлів

- Після увімкнення `tcp` `MacDriver` реалізує `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` та `tcp_shutdown`.
- `tcp_connect_with` спочатку викликає `connectx`, відправляючи перший пакет разом із SYN; якщо ядро відхиляє цей виклик, відбувається відкат до звичайного `connect` з подальшим відправленням. Після асинхронного завершення з'єднання успіх і відмова розрізняються за `SO_ERROR`.
- Векторне відправлення й отримання використовує `readv` і `writev`; до 16 `iovec` розміщуються в стеку, надлишок переноситься в купу і обмежується `IOV_MAX`. `tcp_send_zc` на Darwin не має шляху нульового копіювання і збігається з `tcp_send`.
- `tcp_recv_managed` читає підказку про кількість байтів із події готовності, за потреби перевіряє через `FIONREAD` і один `MSG_PEEK`, а потім запозичує найменший блок пулу за підказкою; якщо підказка виявилася хибною, блок повертається в пул і цикл знову засинає.
- При одночасному увімкненні `fs` та `tcp` `MacDriver::send_file_fd` та `SendFileDriver::send_file_raw` використовують `sendfile` для передачі файлових діапазонів. Ядро при `EAGAIN` або перериванні сигналом також записує кількість вже переданих байтів, і цикл на цій основі просуває зсув; запити нульової довжини повертаються безпосередньо до виклику.

### Партійне оброблення UDP та ECN

Потрібне увімкнення функції `udp`.

- `MacDriver` реалізує `UdpDriver`, що включає синхронну конфігурацію (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронні одиночні та партійні відправлення й отримання (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) і неблокуючі швидкі шляхи (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Граничний розмір партії — 64 датаграми. `recvmsg_x` та `sendmsg_x` розбираються через `dlsym(RTLD_DEFAULT, ...)` при першому використанні та кешуються на рівні процесу; за відсутності символу чи повернення `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` відбувається по пакетному відкату до `recvmsg` та `sendmsg`. У відладкових збірках встановлення `HIO_MAC_UDP_NO_MSG_X` примушує шлях відкату.
- `MsghdrX` оголошується відповідно до `struct msghdr_x` XNU; ствердження на етапі компіляції закріплює зміщення кожного поля публічного `msghdr` та загальний розмір і вирівнювання до цієї структури.
- Ручка отримання читає клас трафіку кожного пакета через `IP_RECVTOS` або `IPV6_RECVTCLASS`, беручи два молодші біти як кодову точку ECN; `set_tos_ecn` окремо записує в `IP_TOS` і `IPV6_TCLASS`.
- Партійне відправлення на з'єднаному сокеті спершу читає контрагента через `getpeername` і порівнює пакет за пакетом; при невідповідності повідомляється `EISCONN`, щоб `sendmsg_x` не мовчки ігнорував адресу призначення на швидкому шляху з'єднання.
- `set_gro` приймає запит, але не виконує об'єднання; `gso_max_seg` повертає 1; `udp_send_gso` передає кожну сегмент як окрему датаграму в партійний виклик.

### Сокети домену Unix

Потрібне увімкнення функції `uds`.

- `MacDriver` реалізує `UdsDriver` і надає `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` та `uds_shutdown`.
- Шлях має бути не порожнім файловим шляхом: абстрактні імена з нульовим першим байтом відхиляються; внутрішні нулі та шлях разом із завершальним нулем, що не вкладається в довжину `sun_path`, також повертають помилку; при кодуванні записується `sun_len`, що покриває сімейство, шлях і завершальний ноль.
- `uds_bind` при `EADDRINUSE` спочатку з'єднується з цим шляхом датограмою-пробником: лише застарілий запис, який досі є файлом сокета і повертає `ECONNREFUSED`, видаляється і повторюється; активний слухач, звичайний файл, каталог і символічне посилання залишаються без змін.

### Файлові операції та дисковий пул

Потрібне увімкнення функції `fs`.

- `MacFile` надає `raw_fd`, `AsRawFd` та `Debug`. Дескриптор зберігається у `Rc<OwnedFd>`; операції в обігу тримають власні клони, а скасований future після викидання дескриптора все одно закривається останнім тримачем.
- `FsPool` стартує за потреби через `MacDriver::fs_pool`. `submit` повертає `FsFuture`, `submit_batch` повертає `Vec<FsFuture<R>>` у порядку вхідних; їхні виходи — `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` та `worker_qos` призначені для спостереження.
- `FsOp` надає `nop`, `callback`, а також небезпечні конструктори `read_at`, `write_at`, що вимагають від викликача гарантії доживання дескриптора і буфера. Якщо future знищено достроково, скорочення відбувається за прапорцем скасування слота кільця; покинуте навантаження паркується біля слота і звільняється основним потоком під час зливу подій завершення.
- Між основним і робочим потоками — два кільця один-виробник-один-споживач по 256 слотів, два індекси займають по одній кеш-рядку 128 байтів; робочий потік перед сном і основний потік перед дзвінком виконують бар'єр `SeqCst`, щоб уникнути втрати пробудження через переупорядкування записів і читань на ARM64. Робочий потік ловить panic операції і публікує помилку завершення, щоб слот кільця не втрачався назавжди.
- `MacDriver` реалізує `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, типовий `file_drop`, а також `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- У Darwin немає `O_DIRECT`; `direct_supported` повертає істинне, при відкритті вимикається єдиний буферований кеш цього дескриптора через `F_NOCACHE`, відмова від цієї підказки спричиняє невдачу відкриття; `no_cache` лише намагається вимкнути кеш. Звичайне читання й запис передаються робочому потоку через `pread` та `pwrite` з однією довжиною не більше `i32::MAX`; дескриптори з `O_APPEND` використовують `write`, оскільки XNU відкидає семантику додатку в `pwrite`.
- `SyncMode::Data` та `SyncMode::Barrier` у `file_sync` проходять через `F_BARRIERFSYNC`, `SyncMode::Full` — через `F_FULLFSYNC`; якщо томум не підтримує відповідну команду, відбувається відкат до `fsync`. `fs_sync_dir` відкриває каталог з `O_DIRECTORY` і виконує `F_FULLFSYNC`.
- `file_alloc` використовує `F_PREALLOCATE` та `F_PEOFPOSMODE` для резервування до кінця цілі; спершу вимагається безперервність, а за невдачі — повтор з вимкненою безперервністю; `file_advise` вмикає послідовне попереднє читання через `F_RDAHEAD`, `Advise::DontNeed` повертається безпосередньо.

### Хрестова збірка поза macOS

Для не-macOS цілей драйвер, мережеві та файлові модулі не компілюються; експортується лише `MacError` та `From<MacError> for io::Error`, модуль `platform` також відсутній. Виробничий робочий простір завдяки цьому може завершувати кросплатформену компіляцію та перевірку в середовищах Linux, Windows тощо.
