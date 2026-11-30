[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS бекендот на hio runtime-от, директно имплементиран врз `kevent64` интерфејсот на `kqueue`, кој на еднојадрениот извршен циклус му обезбедува управување со топологија и квалитет на услуга, меѓунитенско но бешење, кеш за подготвеност на сокети, TCP, UDP, Unix доменски сокети и пул на фајлови што се активира по потреба.

macOS нема `eventfd`, ниту не дозволува асинхрон поднесување на операции врз сокети. `hio_mac` со еден `kqueue` дескриптор го води циклусот; поднесувањето, жнењето и но бешењето се собираат во иста патека; обичните фајлови не можат да се побудуваат преку `kqueue`, па се префрлаат кон нитките од пул на фајлови што се активираат по потреба.

## Клучни карактеристики

- Еден-дескриптор настан цикл: испратка, жетва и буденка делат еден `kqueue`; промените се даваат на јадрето во партии од 128 и се чита `EV_ERROR` потврда, горната граница на настан партии е исто така 128.
- Раб-тригерирана подготвеност: при првото преземање се зачувуваат `EVFILT_READ` и `EVFILT_WRITE` (`EV_CLEAR`) и во следниот `submit_wait` пат се поднесуваат во пакет; во стојана состојба не се поднесуваат промени; секој сокет е директно поврзан со `Rc<SockReady>` еднојадрен кеш, на горешата патека нема лок.
- Меѓунитен буден: `MacWake` држи споделено знаменче за будност и регистриран `EVFILT_USER`; кога целниот цикл работи се менува само знаменчето, само кога целта е во сон или на праг на сон `NOTE_TRIGGER` влегува во јадрето.
- Квалитет-на-сервис позиционирање: `MacTopo` ги извлекува перформансните и efficiency јадра од `hw.perflevel*`, при позиционирање поставува `pthread` квалитет-на-сервис класа и додава Mach кеш-афинитет напути.
- Опционален пул за диск: `FsPool` се активира при првата фајл-операција; работните нитки се сместени на перформансните јадра со `QOS_CLASS_USER_INITIATED`, избегнувајќи да се плати задоцнувањето од меѓугрупно но-бешење при синхронски напад; јадрото и работните нитки комуницираат преку две 128-бајт-поравнани прстени со еден продуцент и еден конзумент; прстен-слотовите се ограничени на еден кеш-лајн (`FsOp` ≤ 48 бајта, `SubJob` и `DoneJob` ≤ 64 бајта), а слободните `OpenPath` и `IovSet` кутии се враќаат во пулот за повторна употреба.
- Синхронско разградување: `Drop` на `MacFile` и `MacSock` директно преку дефалтните `file_drop` / `sock_drop` го ослободува дескрипторот и евиденцијата за подготвеност на нитката што ја повикува, не доделува задачи и не зависи од циклусот да работи.
- Ортогонални карактеристични резеви: `net`, `tcp`, `udp`, `uds`, `fs` секој е посебно контролиран, соодветните примитиви се вчитуваат по потреба.

## Контролери на карактеристики

| Име на карактеристика | Активирање заедно | Нови можности                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Подразбирана празна карактеристика | Нема | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net` | Нема | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, табела за подготвост на socket |
| `tcp` | `net` | Имплементација на `TcpDriver`, успоставување врска со `connectx`, векторско испраќање/примање, управувано примање на пакети според насоките од `kevent64_s::data` |
| `udp` | `net` | Имплементација на `UdpDriver`, пакетно испраќање/примање од 64 пакета, испраќање/примање со ECN, проверка на одредбата на поврзаниот socket |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (атомско пренесување на повеќе рачки преку `SCM_RIGHTS`) |
| `fs` | Нема | `MacFile`, `FsOp`, `FsPool`, целосен асинхрон систем за фајлови и `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Нема | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/цевка) и `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Нема | `ShmDriver` и `MacShm` (`shm_open` + `mmap`) |
| `proc` | Нема | `ProcSpawnDriver` (наследување според дозволената листа со `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Нема | `TtyDriver` и `MacRawGuard` |
| `signal` | Нема | `SignalDriver` и `MacSignal` (`EVFILT_SIGNAL`) |

Кога `fs` и `tcp` се вклучени заедно, `MacDriver` дополнително имплементира `SendFileDriver`, преку Darwin `sendfile` внесувајќи датотечни интервали во сокет.

## Датотечна организација

- `src/lib.rs`: модулска организација, контролери на карактеристики и јавни извози на crate корен.
- `src/error.rs`: `MacError` и трансформација кон `io::Error`.
- `src/topo.rs`: `MacTopo` топологија-анализа и квалитет-на-сервис позиционирање, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: споделено знаменче за будност и `EVFILT_USER` буденка-имплементација `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` и `kevent64` настан цикл.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодирање на сокет адреси и чекање за подготност.
- `src/tcp.rs`: `TcpDriver`, `connectx` површување, векторско праќање/примање, управувани приеми и `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` бат обработка и пакет-по-пакет повраток.
- `src/uds.rs`: `UdsDriver`, Unix домен кодирање на адреси и заштита од застарени патеки.
- `src/fs_pool.rs`: `FsPool`, единечен-производител-единечен-потрошувач прстен, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрација на меѓунитен буден, помошно истување, припадена испратка и празно враќање.

## Користење и интерфејси

Следниов целосен извршен пример одговара на `examples/wake_cancel.rs`:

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

### Основен водич и меѓунитен буден

- `MacPlatform` имплементира `Platform`, `probe_topo` враќа `MacTopo`, `new_driver` креира врзан кон тековната нитка `Rc<MacDriver>` и меѓунитен пренослив `MacWake`. `MacDriver::new` е еквивалентно достапен.
- `MacDriver` имплементира `IoDriver`, обезбедува `flush_submit`, `submit_wait`, `reclaim_idle` и `local_wake`. `submit_wait(None)` чека до завршување, буден или сигнал, `Some(d)` го ограничува времето на чекање; задржување над `i32::MAX` секунди се одсекува.
- `MacDriver` има и `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` и `register_aux_drain`. Со вклучен `net` обезбедува `ready_live_cnt`, `ready_seg_cnt`; со вклучен `fs` обезбедува `fs_pool_started` и `fs_pool`.
- `AuxDrain::drain` враќа број на обработени ставки во овој круг. `submit_wait` пред сон и по враќање ги истува еднократните регистрирани извори, па ставки што главната нитка ги втислола не чекаат тајмер, а ставки што други нитки ги втислола пристигнуваат заедно со боден.
- `MacWake` имплементира `RemoteWake`, `wake` може да се повика од било која нитка. По затворање на рачката, повикувањето станува празна операција; кога целниот цикл работи се поставува само споделеното знаменче, а `EVFILT_USER` се активира само кога целта е во празно.

### Топологија-детекција и часовник

- `MacTopo` имплементира `Topology`, чита `hw.nperflevels` и `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ниво нула се означува како перформансно јадро, останатите како efficiency јадра; кога дрвото е отсуствено, се повратува кон `hw.logicalcpu`, `hw.ncpu` и `hw.physicalcpu`.
- `pin_current` поставува `QOS_CLASS_USER_INTERACTIVE` или `QOS_CLASS_UTILITY` според типот на јадро, и со `thread_affinity_policy` впишува кеш-афинитет етикета; `pin_verify` ја чита афинитет политиката, кога јадрето не поддржува прашување се користи квалитет-на-сервис напути на тековната нитка.
- `MacClock` имплементира `Clock`, `now_ns` и `mono_now_ns` читаат `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Овој часовник е обезбеден од commpage, мерењето не влегува во системски повик и останува монотон низ животот на процесот.
- `platform` модулот постои само во macOS изградба, `IS_NATIVE` секогаш е вистинито.

### Генерални сокети и буфери

Треба да се вклучи `net` карактеристика.

- `UnboundSock` инкапсулира дескриптор што сè уште не е припаднат на некој цикл, имплементира `AsRawFd` и `AsFd`, може да се проверат `domain`, `sock_type` за протоколна фамилија и тип, и да се помести по вредност меѓу нитки.
- `MacSock` е сокет прифатен од цикл, обезбедува `raw_fd`, `domain`, `sock_type` и `AsRawFd`. Овој тип не може да се пренесе меѓу нитки, при деструкција враќа подготен слот.
- `MacBufPool` обезбедува `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `MacManagedBuf` обезбедува `len`, `cap`, `is_empty`, `class`, `as_slice`, и имплементира `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` и `SetLen`.
- `MacDriver` го имплементира `NetDriver`, обезбедувајќи `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` и дефалтниот `sock_drop`. Сите нови дескриптори се поставуваат во неблокирачки режим, `FD_CLOEXEC` и `SO_NOSIGPIPE`, и според `SockCfg` се применува повторна употреба на адреси, `TCP_NODELAY`, праќачки и примачки буфери и `IPV6_V6ONLY`.
- Адресно кодирање впишува `sin_len` или `sin6_len`; при декодирање прво се проверува дека должината е доволна за да ги покрие адресната фамилија и соодветната варијанта, па се читаат полите.

### TCP пренос и испраќање датотеки

- Со вклучен `tcp` карактеристика, `MacDriver` имплементира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_connect_with` претпочита да повика `connectx` и да ја испрати првата пакетка заедно со SYN; кога јадрето го одбие, се повратува на обичен `connect` со праќање. По асинхроно површување, `SO_ERROR` го разликува успехот од одбивањето.
- Векторско праќање/примање користи `readv` и `writev`; до 16 `iovec` ставени на стекот, над тоа се преместуваат на heap и се ограничени од `IOV_MAX`. `tcp_send_zc` нема zero-copy патека на Darwin, исто како `tcp_send`.
- `tcp_recv_managed` го чита бајт-напутиот од подготен настан, кога е потребно се користи `FIONREAD` и еден `MSG_PEEK` за проверка, па според напутиот се позајмува минимален размер базен блок; кога напутиот не се оствари, базен блокот се враќа и се спие повторно.
- Кога `fs` и `tcp` се вклучени заедно, `MacDriver::send_file_fd` и `SendFileDriver::send_file_raw` користат `sendfile` за да носат датотечни интервали. Јадрето при `EAGAIN` или сигнал-прекинување исто така ги записува напред-напредените бајтови, цикл ја напредува поминувата должина; нула-должина барања директно се враќаат пред повик.

### UDP бат обработка и ECN

Треба да се вклучи `udp` карактеристика.

- `MacDriver` имплементира `UdpDriver`, вклучува синхронитети поставки (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрони пакетни и бат примања/испраќања (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и не-блокирачки брзи пати (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Горна граница за еден бат е 64 датограми. `recvmsg_x` и `sendmsg_x` се резолвираат преку `dlsym(RTLD_DEFAULT, ...)` при првото користење и се кешуваат по процес; кога симболот е отсуствено или враќа `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` се прави пакет-по-пакет повраток кон `recvmsg` и `sendmsg`. Со дебаг изградба поставување на `HIO_MAC_UDP_NO_MSG_X` принудува повраток патека.
- `MsghdrX` е декларација според XNU `struct msghdr_x`, компилер-периодни тврдења го калтираат секое поле-поминување и големината-и-порамнувањето на целината на јавниот `msghdr` на таа структура.
- Примањето преку `IP_RECVTOS` или `IPV6_RECVTCLASS` ги чита по-пакет traffic classes, земајќи ги ниските две битоци како ECN кодови; `set_tos_ecn` ги пишува `IP_TOS` и `IPV6_TCLASS` посебно.
- Поврзани сокети при бат испраќање прво ја читаат противната страна преку `getpeername` и споредуваат пакет-по-пакет; при несовпаѓање се пријавува `EISCONN`, спротивставувајќи се на тоа `sendmsg_x` на поврзана брза патека тивко да игнорира одредба.
- `set_gro` ја прима побарувањето но не извршува спојување, `gso_max_seg` враќа 1; `udp_send_gso` секој сегмент го предава како посебен датограм на бат повик.

### Unix домен сокети

Треба да се вклучи `uds` карактеристика.

- `MacDriver` имплементира `UdsDriver`, обезбедува `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Патеката мора да биде непразна файловска патека: апстрактни имиња што почнуваат со NUL се отфрлаат, внатрешни NUL и патека што со завршен NUL не влегува во должината на `sun_path` исто така даваат грешка; при кодирање се пишува `sun_len`, должина што ги покрива адресната фамилија, патеката и завршен NUL.
- `uds_bind` при `EADDRINUSE` прво пробува датограм-сонда на таа патека: само застарени ставки што сè уште се сокет-датотеки и враќаат `ECONNREFUSED` се бришат и се пробува повторно; активни слушачки, обични датотеки, директориуми и симболички врска се оставаат.

### Датотечни операции и диск базен

Треба да се вклучи `fs` карактеристика.

- `MacFile` обезбедува `raw_fd`, `AsRawFd` и `Debug`. Дескрипторите се чуваат со `Rc<OwnedFd>`, операции во тек држат сопствени клони, откако се отфрли future и се одфрли рачката, сепак последниот носител го затвора.
- `FsPool` се стартува по барање преку `MacDriver::fs_pool`. `submit` враќа `FsFuture`, `submit_batch` враќа `Vec<FsFuture<R>>` во редослед на влез, нивниот излез е `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` и `worker_qos` се за набљудување.
- `FsOp` обезбедува `nop`, `callback`, и небезбедни конструктори `read_at`, `write_at` што бараат повикот да обезбеди живот на дескрипторите и буферите. Кога future е рано одфрлен, се крати со прстен-слот откажување знаменче, напуштено оптоварување стои покрај слотот и се ослободува од главната нитка при истување на завршени настани.
- Меѓу главната и работната нитка има два 256-слот единечен-производител-единечен-потрошувач прстенови, двата индексот секој зафаќа еден 128-бајтен кеш-ред; работната нитка пред заспивање и главната нитка пред да допиќаат звонац извршуваат `SeqCst` бариерa, избегнувајќи ARM64 reorder-губење на буденка. Работната нитка фати операција panic и објавува грешка-завршување, избегнувајќи трајно губење на прстен-слот.
- `MacDriver` го имплементира `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, дефалтниот `file_drop`, и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin нема `O_DIRECT`, `direct_supported` враќа вистинито, при отворање со `F_NOCACHE` се затвора унифицираниот cache-буфер на дескрипторот, одбивањето на напутиот го прави отворањето неуспешно; `no_cache` само се обидува да го затвори кешот. Обично читање и пишување се предаваат на работната нитка преку `pread` и `pwrite`, со единечна должина до `i32::MAX`; дескриптори со `O_APPEND` користат `write` бидејќи XNU ја одбива append семантиката на `pwrite`.
- `file_sync` со `SyncMode::Data` и `SyncMode::Barrier` оди преку `F_BARRIERFSYNC`, `SyncMode::Full` преку `F_FULLFSYNC`; кога волумот не поддржува соодветна команда, се повратува кон `fsync`. `fs_sync_dir` го отвора директориумот со `O_DIRECTORY` и извршува `F_FULLFSYNC`.
- `file_alloc` користи `F_PREALLOCATE` и `F_PEOFPOSMODE` за резервирање до целната крајна точка, прво бара континуитет, по неуспех ја отстранува континуитетот и повторно пробува; `file_advise` со `F_RDAHEAD` вклучува/исклучува секвенцијално прет-читање, `Advise::DontNeed` директно се враќа.

### Не-macOS крстосана изградба

На не-macOS цели не се компазираат водич, мрежни и датотечни модули, се изложува само `MacError` и `From<MacError> for io::Error`, `platform` модулот не постои. Горната работна област може така да заврши крос-платформа компазирање и проверка на Linux, Windows и други окружуми.
