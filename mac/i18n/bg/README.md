[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS заденният модул на hio runtime, реализиран директно върху `kevent64` интерфейса на `kqueue`; осигурява на едноядрения изпълнителен цикъл управление на топологията и качеството на обслужването, междупотоково събуждане, кеш за готовност на соковете, TCP, UDP, Unix доменни сокети и файл пул, стартиран по изискване.

macOS няма `eventfd` и не позволява асинхронни заявки за сокети. `hio_mac` използва един `kqueue` дескриптор за носене на цикъла; подаване, събиране на резултати и събуждане се събират в един и същ път; обикновените файлове не могат да бъдат управлявани от `kqueue` и се предават на потока на файл пула, стартиран по изискване.

## Основни характеристики

- Събитиев цикъл с един дескриптор: подаване, събиране и будене споделят един `kqueue`; промените се подават на ядрото в партиди от 128 и се изчитат `EV_ERROR` отговори, а максималният размер на партидите със събития също е 128.
- Готовност по фланг: при първото усвояване се запазват `EVFILT_READ` и `EVFILT_WRITE` (`EV_CLEAR`), масово се подават за регистрация в следващия кръг на `submit_wait`; в стационарно състояние изпращането и получаването повече не изпращат промени; всеки сокет е директно свързан към едноядрен `Rc<SockReady>` кеш, горещият път е безключален.
- Междинисково будене: `MacWake` държи споделен флаг за събудиране и регистрирания `EVFILT_USER`; докато целевият цикъл работи, се променя само флагът, а при сън или предстоящ сън на целевия се влиза в ядрото чрез `NOTE_TRIGGER`.
- Разместване по качество на услугата: `MacTopo` извлича перформанс и ефективни ядра от `hw.perflevel*`; при размята се задава клас за качество на `pthread` и се добавят подсказки за Mach кеш афинитет.
- Незадължителен дисков пул: `FsPool` се стартира при първа файлова операция; работният поток е закрепен за производителни ядра с `QOS_CLASS_USER_INITIATED`, за да се избегне междукластерната закъснена цена на синхронните изригвания; ядрото и работният поток общуват чрез два едно-производител/едно-потребител пръстена, подравнени до 128 байта; слотовете в пръстена са ограничени до един кешов ред (`FsOp` ≤ 48 байта, `SubJob` и `DoneJob` ≤ 64 байта); свободни кутии `OpenPath` и `IovSet` се връщат в пула за повторно използване.
- Синхронно разпадане: `Drop` на `MacFile` и `MacSock` директно освобождава дескрипторите и регистрациите на готовност в извикващия поток чрез стандартните `file_drop` / `sock_drop`, без да аллокира задачи и без да разчита на изпълнението на цикъла.
- Ортогонални характеристики: `net`, `tcp`, `udp`, `uds`, `fs` са вратарени отделно и съответните примитиви се внасят по нужда.

## Вратарене на характеристики

| Име на характеристика | Допълнително активиране | Нови възможности                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| По подразбиране: празна характеристика | Няма | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Няма     | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, таблица за готовност на socket                                |
| `tcp`      | `net`    | реализация на `TcpDriver`, `connectx` за установяване на връзка, векторно изпращане/приемане, управляемо приемане на пакети, подсказано от `kevent64_s::data`                    |
| `udp`      | `net`    | реализация на `UdpDriver`, пакетна пратка от 64 (изпращане/приемане), ECN изпращане/приемане, верификация на дестинацията на свързан socket                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (атомно предаване на множество дескриптори чрез `SCM_RIGHTS`)                                    |
| `fs`       | Няма     | `MacFile`, `FsOp`, `FsPool`, пълен набор асинхронни файлове и `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Няма     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/тръби) и `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Няма     | `ShmDriver` и `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Няма     | `ProcSpawnDriver` (наследяване по бял списък на `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Няма     | `TtyDriver` и `MacRawGuard`                                                                         |
| `signal`   | Няма     | `SignalDriver` и `MacSignal` (`EVFILT_SIGNAL`)                                                     |

При едновременно активиране на `fs` и `tcp`, `MacDriver` допълнително реализира `SendFileDriver`, чрез Darwin `sendfile` пренасяща файлов интервал в сокет.

## Файлова структура

- `src/lib.rs`: организация на модулите, вратарене на характеристики и публични експортации от корена на crate.
- `src/error.rs`: `MacError` и конверзия към `io::Error`.
- `src/topo.rs`: `MacTopo` — извличане на топология и размята по качество, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: споделен флаг за събудиране и реализация на `EVFILT_USER` будене — `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` и `kevent64` събитиев цикъл.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодиране на адреси на сокети и изчакване за готовност.
- `src/tcp.rs`: `TcpDriver`, свързване чрез `connectx`, векторен пренос, управлявано получаване и `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` партиден пренос и пакетно обратно отстъпване.
- `src/uds.rs`: `UdsDriver`, кодиране на Unix доменни адреси и почистване на остарели пътеки.
- `src/fs_pool.rs`: `FsPool`, еднопроизводително-еднопотребителни пръстени, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрация на междинисково будене, спомагателно източване, зачакване на подаване и освобождаване на незабавни ресурси.

## Използване и интерфейс

Следният пълен изпълним пример съответства на `examples/wake_cancel.rs`:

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

### Базов драйвър и междинисково будене

- `MacPlatform` реализира `Platform`; `probe_topo` връща `MacTopo`; `new_driver` създава свързан с текущата нишка `Rc<MacDriver>` и преносим междинисково `MacWake`. `MacDriver::new` е еквивалентно достъпно.
- `MacDriver` реализира `IoDriver` и предоставя `flush_submit`, `submit_wait`, `reclaim_idle` и `local_wake`. `submit_wait(None)` чака завършване, будене или сигнал; `Some(d)` ограничава времето на изчакване; изчакване над `i32::MAX` секунди се отрязва.
- `MacDriver` допълнително предлага `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` и `register_aux_drain`. При активиран `net` са достъпни `ready_live_cnt`, `ready_seg_cnt`; при активиран `fs` — `fs_pool_started` и `fs_pool`.
- `AuxDrain::drain` връща броя на обработените записи за текущия тур. `submit_wait` източва регистрираните източници по веднъж преди сън и след връщане, така че записи, вкарани от ядрената нишка, не чакат таймер, а записи от други нишки пристигат заедно с буденето.
- `MacWake` реализира `RemoteWake`; `wake` може да се повика от произволна нишка. След затваряне на ръкохватката повикването става празна операция; докато целевият цикъл работи се задава само споделеният флаг, а `EVFILT_USER` се активира само при бездействие на целевия.

### Топология и часовник

- `MacTopo` реализира `Topology`, чете `hw.nperflevels` и `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; ниво нула се означава като перформанс ядра, останалите — като ефективни; при липса на това дърво се отстъпва към `hw.logicalcpu`, `hw.ncpu` и `hw.physicalcpu`.
- `pin_current` задава `QOS_CLASS_USER_INTERACTIVE` или `QOS_CLASS_UTILITY` според типа ядро и записва кеш афинитет етикет чрез `thread_affinity_policy`; `pin_verify` изчита афинитетната политика, а при ядрена неподдръжка на изчестване се използва качествената подсказка на текущата нишка.
- `MacClock` реализира `Clock`; `now_ns` и `mono_now_ns` четат `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Този часовник се предоставя от commpage, пробата не влиза в системно обаждане и остава монотонен през целия живот на процеса.
- Модулът `platform` съществува само при macOS изграждане; `IS_NATIVE` е винаги истинен.

### Универсални сокети и буфери

Изисква се активираната `net` характеристика.

- `UnboundSock` инкапсулира дескриптор, все още не притежаван от цикъл; реализира `AsRawFd` и `AsFd`; протоколното семейство и типът се проверяват чрез `domain` и `sock_type`, а инстанцията може да се мигрира по стойност между ядра.
- `MacSock` е сокет, вече осиновен от цикъла; предоставя `raw_fd`, `domain`, `sock_type` и `AsRawFd`. Този тип не е междинисков; при унищожаване връща готовния слот.
- `MacBufPool` предоставя `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `MacManagedBuf` предоставя `len`, `cap`, `is_empty`, `class`, `as_slice` и реализира `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` и `SetLen`.
- `MacDriver` реализира `NetDriver` и предоставя `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` и стандартния `sock_drop`. Носките дескриптори се задават унифицирано като неблокиращи, с `FD_CLOEXEC` и `SO_NOSIGPIPE`; според `SockCfg` се прилагат повторно използване на адреси, `TCP_NODELAY`, буфери за изпращане и получаване и `IPV6_V6ONLY`.
- Адресното кодиране записва `sin_len` или `sin6_len`; при декодиране първо се проверява дали дължината покрива адресното семейство и съответния вариант, и чак тогава се четат полетата.

### TCP пренос и изпращане на файлове

- При активиран `tcp`, `MacDriver` реализира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_connect_with` предимно повиква `connectx` и изпраща първия пакет заедно със SYN; при отказ на ядрото се отстъпва към обикновено `connect` плюс изпращане. След завършване на асинхронното свързване `SO_ERROR` разграничава успех от отказ.
- Векторният пренос използва `readv` и `writev`; до 16 `iovec` се поставят на стека, а при повече се преместват на купчината и се ограничават от `IOV_MAX`. `tcp_send_zc` в Darwin няма пътека за нулево копиране и е еквивалентна на `tcp_send`.
- `tcp_recv_managed` изчита байт подсказката, носена от готовностното събитие; при нужда преизползва `FIONREAD` и един `MSG_PEEK` за проверка, след което заема минимален пулен блок по подсказката; при несъответствие връща пулния блок и отново заспива.
- При едновременно `fs` и `tcp`, `MacDriver::send_file_fd` и `SendFileDriver::send_file_raw` използват `sendfile` за пренасяне на файлов интервал. Ядрото при `EAGAIN` или прекъсване от сигнал също изписва изместения брой байтове, цикълът съответно напредва сместението; нулева дължина се връща директно преди обаждането.

### UDP партиди и ECN

Изисква се активираната `udp` характеристика.

- `MacDriver` реализира `UdpDriver`, включващ синхронна конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронен единичен и партиден пренос (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокиращи бързи пътеки (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максимум на партидата е 64 датаграми. `recvmsg_x` и `sendmsg_x` се разпознават чрез `dlsym(RTLD_DEFAULT, ...)` при първа употреба и се кешират на процесно ниво; при липсващ символ или връщане на `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` се отстъпва пакетно към `recvmsg` и `sendmsg`. В отладъчни изграждания `HIO_MAC_UDP_NO_MSG_X` принудително насочва към отстъпващата пътека.
- `MsghdrX` е декларирана по XNU `struct msghdr_x`; компилационни твърдения фиксират всяко офсето на публичния `msghdr` към общия размер и подравняване на структурата.
- Получаващата страна чрез `IP_RECVTOS` или `IPV6_RECVTCLASS` изчита трафик класа за всеки пакет и взима най-долните две бита като ECN код; `set_tos_ecn` записва в `IP_TOS` и `IPV6_TCLASS` съответно.
- Партиденото изпращане към свързан сокет първо изчита събеседника чрез `getpeername` и сравнява пакетно; при несъответствие се докладва `EISCONN`, за да се избегне `sendmsg_x` да мълчаливо игнорира целевия адрес в свързаната бърза пътека.
- `set_gro` приема заявката, но не извършва сливане; `gso_max_seg` връща 1; `udp_send_gso` предава всяка секция като отделна датаграма на партиденият повик.

### Unix доменни сокети

Изисква се активираната `uds` характеристика.

- `MacDriver` реализира `UdsDriver` и предоставя `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Пътът трябва да е непразна файловата пътека: абстрактно име с нулев първи байт се отхвърля, вътрешни нули и пътека, която заедно с завършващата нула не се побира в `sun_path`, също дават грешка; при кодиране се записва `sun_len`, като дължината покрива адресното семейство, пътеката и завършващата нула.
- `uds_bind` при `EADDRINUSE` първо изпраща датаграмен пробен опит към пътеката: само остарели записи, все още сокет файл, връщащи `ECONNREFUSED`, се изтриват и се опитва отново; активни слушачи, обикновени файлове, директории и символични връзки остават нетронати.

### Файлови операции и файлов пул

Изисква се активираната `fs` характеристика.

- `MacFile` предоставя `raw_fd`, `AsRawFd` и `Debug`. Дескрипторът се пази като `Rc<OwnedFd>`; в-полет операции държат собствен клон; след отменяне на future и хвърляне на ръкохватката последният притежател го затваря.
- `FsPool` се стартира по нужда от `MacDriver::fs_pool`. `submit` връща `FsFuture`; `submit_batch` връща `Vec<FsFuture<R>>`, подредено по ред на входа, като изходите са `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` и `worker_qos` са за наблюдение.
- `FsOp` предоставя `nop`, `callback` и небезопасни конструктори `read_at`, `write_at`, изискващи повикващата страна да гарантира живот на дескриптор и буфер. При преждевременно хвърляне на future пръстенният слотна отмена марка прекъсва, а напуснатото натоварване остава в слота и се освобождава от ядрената нишка при източване на завършени събития.
- Между ядрото и работните нишки има два пръстена с по 256 слота, еднопроизводително-еднопотребителни; двата индекса заемат по една кешова линия от 128 байта; преди работната нишка да заспи и преди ядрената да удари звънеца се изпълнява `SeqCst` бариера, за да се избегне загуба на будене от пререорганизация на записи и четения в ARM64. Работната нишка улавя паника на операция и публикува грешка като завършване, за да не се загуби слот в пръстена завинаги.
- `MacDriver` реализира `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартен `file_drop`, както и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin няма `O_DIRECT`; `direct_supported` връща истина; при отваряне `F_NOCACHE` изключва обединения кеш на буфери за този дескриптор — отказ на подсказката води до неуспех на отваряне; `no_cache` само се опитва да изключи кеша. Обикновено четене и запис се деเลгират на работните нишки чрез `pread` и `pwrite`, с еднократна дължина до `i32::MAX`; дръжки с `O_APPEND` използват `write`, защото XNU хвърля append семантиката при `pwrite`.
- `file_sync` с `SyncMode::Data` и `SyncMode::Barrier` минава през `F_BARRIERFSYNC`; `SyncMode::Full` през `F_FULLFSYNC`; при неподдържан от диска съответната команда се отстъпва към `fsync`. `fs_sync_dir` отваря директория с `O_DIRECTORY` и изпълнява `F_FULLFSYNC`.
- `file_alloc` използва `F_PREALLOCATE` и `F_PEOFPOSMODE`, за да резервира до края на целевия, първо като непрекъснат; при неуспех се опитва без непрекъснатост; `file_advise` превключва последователно предварително четене с `F_RDAHEAD`; `Advise::DontNeed` се връща директно.

### Кръстосано изграждане за не-macOS

За не-macOS цели драйвър, мрежови и файлови модули не се компилират; се експортират само `MacError` и `From<MacError> for io::Error`; модулът `platform` също липсва. Горното работно пространство така може да завърши междуплатформено изграждане и проверка в Linux, Windows и др. среди.
