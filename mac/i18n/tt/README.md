[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime өчен macOS backend, tuğın `kqueue` ne `kevent64` interface buyenü belän implementatsiya itelgän, bir biderikli biderik epesän loopqa topologiya häm xezmät keyfäti idärene, almas threadnı oyanatu, socket ready kesh, TCP, UDP, Unix domen socketlarnı häm täläp buyenqu file poolnı bärä.

macOS'ta `eventfd` yok, häm socketlarğa asinkron tapşuru itep bulmıy. `hio_mac` ber `kqueue` deskriptor belän loopnı ütä, tapşuru, yığu häm oyanatu ber ük yulğa tötälä; gädäti fayllarnı `kqueue` idäräli alamıy, alarnı täläp buyenqu file pool threadlärenä tapşırıp birälär.

## Төп мөмкинлекләр

- Бер-дескрипторлы вакыйгалар циклы: тапшыру, җыю һәм уяту бер `kqueue`-ны уртак куллана; үзгәрешләр 128 кертмәдән партыйлар белән ядрога тапшырыла һәм `EV_ERROR` җавабы укыла, вакыйга партиясенең чиге шулай ук 128.
- Almash trigger ready: berençe qabul itüdä `EVFILT_READ` häm `EVFILT_WRITE` (`EV_CLEAR`) waqıtınça saklanä, tikälär `submit_wait` bulk tapşuru buyenqu registratsiya itälär, tögäl halfta iberü alu tapşuru üzgärешlären tapşurmıy; har bir socket `Rc<SockReady>` bir biderikli keshka tüzelä, ızan yolunda lock yok.
- Потokлар аша уяту: `MacWake` уртак аяу билгесен һәм теркәлгән `EVFILT_USER`-ны тоталар; максат циклы эшләгәндә бары тик билгәне генә үзгәртә, максат уйкыда яки уйку алдында гына `NOTE_TRIGGER` белән ядрога керә.
- Хезмәт сыйфатын урнаштыру: `MacTopo` `hw.perflevel*`-тан performance ядросы һәм efficiency ядросын аера, урнаштырганда `pthread` хезмәт сыйфаты классын билгели, әлмәстә Mach кэш эчке якынлык кәңәшен өсти.
- Saylanğan disk pool: `FsPool` berençe fayl amalında işkä tüşelä, ehläç thread `QOS_CLASS_USER_INITIATED` belän performance bideriklärdä qala, sinxron cıyış almas cluster oyanatu keçelegen tikälä; ne ehläç threadlar ike 128 byte tekärläne bir producer bir consumer halkı belän äyräleşälär, halk slotlarnı bir cache lineğa çäklänälär (`FsOp` ≤ 48 byte, `SubJob` häm `DoneJob` ≤ 64 byte), boş `OpenPath` häm `IovSet` boxlar poolğa qaytarılup tayar.
- Sinxron äyrälu: `MacFile` häm `MacSock` ne `Drop` default `file_drop` / `sock_drop` buyenü belän tapşurğan threadta deskriptorlar häm ready registratsiyaların äyräle, tapşuru paylap alıy almıy, loop ütäenüneñä saylanup almıy.
- Перпендикуляр функция кисекләре: `net`, `tcp`, `udp`, `uds`, `fs` — һәрберсе тоткарланган, кирәк булганда тиешле примитивләрне кертә.

## Функция тоткарлаучылары

| Функция исеме     | Биргә активлаштыру | Яңа мөмкинлекләр                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Тәү буш функция | Юк       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | Юк       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、сокет әзерлек таблицасы                                |
| `tcp`      | `net`    | `TcpDriver` үтәлеше、`connectx` аша тоташтыру、векторлы җибәрү/алып алу、`kevent64_s::data` киңәше буенча идарә ителгән алу                    |
| `udp`      | `net`    | `UdpDriver` үтәлеше、64 пакет партияләп җибәрү/алып алу、ECN җибәрү/алып алу、тоташкан сокет максатын тикшерү                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` күп кулланма атом тапшыруы）                                    |
| `fs`       | Юк       | `MacFile`、`FsOp`、`FsPool`、тулы асинхрон файл җыелмасы һәм `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | Юк       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/үткәргеч）һәм `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Юк       | `ShmDriver` һәм `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Юк       | `ProcSpawnDriver`（`posix_spawnp` ак исемдән мирас калу、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Юк       | `TtyDriver` һәм `MacRawGuard`                                                                         |
| `signal`   | Юк       | `SignalDriver` һәм `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` һәм `tcp` икесе дә ачылганда, `MacDriver` өстәвеннән `SendFileDriver`-ны гамәл итә, Darwin `sendfile` аша файл аралыгын сокетка җибәрә.

## Файллар урнашуы

- `src/lib.rs`: модул оештыру, функция тоткарлаучылары һәм crate тамыры ачык чыгарулары.
- `src/error.rs`: `MacError` һәм `io::Error`-га әйләндерү.
- `src/topo.rs`: `MacTopo` топология анализлау һәм хезмәт сыйфатын урнаштыру, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: уртак аяу билгесе һәм `EVFILT_USER` уяту гамәлләндерүе `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` һәм `kevent64` вакыйгалар циклы.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, сокет адрес кодлау һәм әзерлек көтү.
- `src/tcp.rs`: `TcpDriver`, `connectx` бәйләү, векторлы җибәрү/алу, идарә ителгән алу һәм `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` пакет гамәлләре һәм пакет-пакет әйләнерү.
- `src/uds.rs`: `UdsDriver`, Unix домены адрес кодлау һәм иске юл җыю.
- `src/fs_pool.rs`: `FsPool`, бер-җитештерүче-бер-кулланучы әйләнә, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` һәм `SendFileDriver`.
- `examples/wake_cancel.rs`: потokлар аша уяту, ярдәмчө бушарту, стейдж тапшыру һәм буш җыю күрсәтмәсе.

## Куллану һәм интерфейс

Түбәндәге тулы эшли торган мисал `examples/wake_cancel.rs`-ка туры килә:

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

### Нигези драйвер һәм потokлар аша уяту

- `MacPlatform` `Platform`-ны гамәл итә, `probe_topo` `MacTopo` кайтара, `new_driver` актив потokка бәйле `Rc<MacDriver>` һәм потokлар аша тапшырыла торган `MacWake` тудыра. `MacDriver::new` эквивалент рәвештә кулланыла ала.
- `MacDriver` `IoDriver`-ны гамәл итә, `flush_submit`, `submit_wait`, `reclaim_idle` һәм `local_wake` бирә. `submit_wait(None)` тамамланырга, уяуга яки сигналга кадәр көтә, `Some(d)` көтү озынлыгын чикли; `i32::MAX` секундтан озынрак вакытләр киселә.
- `MacDriver`-та шулай ук `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` һәм `register_aux_drain` бар. `net` ачылгач `ready_live_cnt`, `ready_seg_cnt` бирелә; `fs` ачылгач `fs_pool_started` һәм `fs_pool` бирелә.
- `AuxDrain::drain` бу циклда эшкә алынган кертмә санын кайтара. `submit_wait` уйку алдында һәм кайткач теркәлгән чыганакларны берәр тапкыр бушарта, шуңа күрә ядро потогы киртәгән кертмәләр вакыт укыр көтмичә, башка потokлар киртәгәннәр уяу белән бергә килә.
- `MacWake` `RemoteWake`-ны гамәл итә, `wake` теләсә кайсы потokта чакырыла ала. Кул ябылгач чакыру буш гамәлгә әйләнә; максат циклы эшләгәндә бары тик уртак билгә генә билгеләнә, максат буш халәттә булганда гына `EVFILT_USER` ачылдырыла.

### Топология эзләү һәм сәгать

- `MacTopo` `Topology`-ны гамәл итә, `hw.nperflevels` һәм `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` укый, нуль дәрәҗәсен performance ядросы дип билгели, калганнарын efficiency ядросы дип; шул ияртмә юк булганда `hw.logicalcpu`, `hw.ncpu` һәм `hw.physicalcpu`-га әйләнә.
- `pin_current` ядро төренә карап `QOS_CLASS_USER_INTERACTIVE` яки `QOS_CLASS_UTILITY` билгели, `thread_affinity_policy` аша кэш эчке якынлык билгесен яза; `pin_verify` эчке якынлык сәясәтен укый, ядро аңлауны ятмичә бу потokның хезмәт сыйфаты күрсәткечен куллана.
- `MacClock` `Clock`-ны гамәл итә, `now_ns` һәм `mono_now_ns` икесе дә `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` укый. Бу сәгать commpage тарафыннан бирелә, үлчәү систем чакыруына керми һәм процесс тормыш циклында монотонлыкны саклый.
- `platform` модуле бары тик macOS төзелешендә генә бар, `IS_NATIVE` һәрвакыт дөрес.

### Гомуми сокетлар һәм буферлар

`net` функциесе ачылырга тиеш.

- `UnboundSock` әле бер циклгә таалымалмаган дескрипторны каплый, `AsRawFd` һәм `AsFd`-ны гамәл итә, `domain`, `sock_type` аша протокол гаиләсен һәм төрен карый ала, ядролар аша кыйммәт буенча күчә ала.
- `MacSock` — цикл тарафыннан кабул ителгән сокет, `raw_fd`, `domain`, `sock_type` һәм `AsRawFd` бирә. Бу төр потokлар аша кичә алмый, деконструкторда әзерлек слотын кайтара.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` һәм `mapped_byte_cnt` бирә; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` бирә, әлмәстә `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` һәм `SetLen`-ны гамәл итә.
- `MacDriver` `NetDriver` implementatsiya, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` häm default `sock_drop` bärä. Yangı deskriptorlar tögäl blocklazmağan, `FD_CLOEXEC` häm `SO_NOSIGPIPE` bülgälänä, `SockCfg` buyenü belän adres qabul itü, `TCP_NODELAY`, iberü alu bufferlarnı häm `IPV6_V6ONLY` qullanä.
- Адрес кодлау `sin_len` яки `sin6_len` яза; декодлауда башта озынлык адрес гаиләсен һәм тиешле вариантны каплый ала торганга тикшерелә, аннан соң кырлар укыла.

### TCP транспорт һәм файл җибәрү

- `tcp` функциесе ачылгач, `MacDriver` `TcpDriver`-ны гамәл итә: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown`.
- `tcp_connect_with` башта `connectx` чакыра һәм беренче пакетны SYN белән җибәрә; ядро бу чакыруны баш тартканның гади `connect` һәм җибәрүгә әйләнә. Асинхрон бәйләү тамамлангач `SO_ERROR` аша уңыш һәм баш тарту аерыла.
- Векторлы җибәрү/алу `readv` һәм `writev` куллана; 16 `iovec`-ка кадәр стаканда, аннан артык җыентта күчә һәм `IOV_MAX` чикләре белән чикләнә. `tcp_send_zc` Darwin-та нуль-копия юлы юк, `tcp_send` белән бер үк.
- `tcp_recv_managed` әзерлек вакыйгасындагы байт күрсәткечесен укый, кирәк булса `FIONREAD` һәм бер `MSG_PEEK` белән тикшерә, аннан соң күрсәткеч буенча минималь зурлыктагы пул блогыны эчә; күрсәткеч үткәндә пул блокын кайтара һәм тагын уйкый.
- `fs` һәм `tcp` икесе дә ачылганда, `MacDriver::send_file_fd` һәм `SendFileDriver::send_file_raw` `sendfile` аша файл аралыгын күчерә. Ядро `EAGAIN` яки сигнал өзгерүе булганда да алга этелгән байтларны яза, цикл офстны шуны нигезләп этерә; нуль озынлыктагы сорав чакырылганчы турыдан-туры кайта.

### UDP пакет гамәлләре һәм ECN

`udp` функциесе ачылырга тиеш.

- `MacDriver` `UdpDriver`-ны гамәл итә, синхрон конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон бер пакет һәм пакет җибәрү/алу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) һәм блоклamı тиз юл (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) кертә.
- Бер пакет чиге — 64 датаграмма. `recvmsg_x` һәм `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` аша беренче куллануда ачыла һәм процесс кэшендә саклана; символ юк яки `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` кайтса, пакет-пакет `recvmsg` һәм `sendmsg`-га әйләнә. Тикшерү төзелешендә `HIO_MAC_UDP_NO_MSG_X` билгеләнсә, мәҗбүри әйләнерү юлы кулланыла.
- `MsghdrX` XNU-ның `struct msghdr_x` буенча аерыла, компиляция вакытындагы тикшерү гомуми `msghdr`-ның һәр кыр офстын һәм гомуми зурлыгы, тигезләүен шул структурага бәйли.
- Алучы `IP_RECVTOS` яки `IPV6_RECVTCLASS` аша пакет-пакет трафик классын укый, түбән ике битне ECN код ноктасы итеп ала; `set_tos_ecn` `IP_TOS` һәм `IPV6_TCLASS`-ка айырап яза.
- Бәйле сокетның пакет җибәрүе башта `getpeername` аша каршы тарафны укый һәм пакет-пакет чагыштыра, туры килмәгәндә `EISCONN` хәбәр итә, `sendmsg_x`-ның бәйләү тиз юлында максат адресын тынлы игъамасыз калдыруыннан саклый.
- `set_gro` соравны кабул итә, ләкин берләштерүне башкара; `gso_max_seg` 1 кайтара; `udp_send_gso` һәр кисемне бәйсез датаграмма итеп пакет чакыруына тапшыра.

### Unix домены сокетлары

`uds` функциесе ачылырга тиеш.

- `MacDriver` `UdsDriver`-ны гамәл итә, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` бирә.
- Юл буш булмаган файл системасы юлы булырга тиеш: башында NUL булган абстракт исемнәр баш тартыла, эчке NUL һәм юл белән ахыргы NUL `sun_path`-ка сыймаган озынлыклар да хата бирә; кодлауда `sun_len` яза, озынлык адрес гаиләсен, юлны һәм ахыргы NUL-ны каплый.
- `uds_bind` `EADDRINUSE` очраганда беренче датаграмма зонды белән шул юлга бәйли: бары тик тагын сокет файлы булып калган һәм `ECONNREFUSED` кайтарган иске кертмәләр атылып яңадан тырыша, актив тыңлаучылар, гади файллар, каталоглар һәм символ ялсымнар үз урынында кала.

### Файл гамәлләре һәм диск пулы

`fs` функциесе ачылырга тиеш.

- `MacFile` `raw_fd`, `AsRawFd` һәм `Debug` бирә. Дескриптор `Rc<OwnedFd>` белән саклана, юлдагы гамәлләр үз клоннарын тоталар, future бирелгәннән һәм кул ташлангачта тагын соңгы тотучы ябар.
- `FsPool` `MacDriver::fs_pool` аша кирәк булганда ишләтелә. `submit` `FsFuture` кайтара, `submit_batch` кертелеш тәртибендә җыелган `Vec<FsFuture<R>>` кайтара, чыгулары бары да `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` һәм `worker_qos` күзәтү өчен кулланыла.
- `FsOp` `nop`, `callback` һәм чакыручы тарафыннан дескрипторлар һәм буферлар яшәвен тәэмин итә торган хәтәр конструкторлар `read_at`, `write_at` бирә. future алдан атылганда әйләнә слоты бирелгән билгесе аша кыскартыла, ташланган йөк слот янында тота, ядро потогы тамамланган вакыйгаларны бушартканда җибәрелә.
- Ядро һәм эш потоклары арасында ике 256-слотлы бер-җитештерүче-бер-кулланучы әйләнә, ике индекслар һәрберсе 128-байтлы кэш сызыгына урнашкан; эш потогы уйкуга керү алдында һәм ядро потогы тавыш язу алдында `SeqCst` чигәсез гамәл башкара, ARM64-та саклау һәм укыу тәртибе үзгәрүе аша уяту югалтудан саклый. Эш потогы гамәл panic ын тотып хата тамамлауны чыгара, әйләнә слоты мәңге югалмавын тәэмин итә.
- `MacDriver` `FsDriver` implementatsiya: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, häm `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-та `O_DIRECT` юк, `direct_supported` дөрес кайтара, ачканда `F_NOCACHE` белән дескрипторның бердәш буфер кэше капталар, бу күрсәткечкә баш тарту ачудан мәхрум итә; `no_cache` мөмкинлек чикләрендә генә кэшне капый. Гади укыру/язу `pread` һәм `pwrite` аша эш потогына тапшырыла, бер тапкыр озынлык `i32::MAX`-тан артмый; `O_APPEND` белән кул `write` куллана, чөнки XNU `pwrite`-та өстәү семантикасын ташлый.
- `file_sync`-ның `SyncMode::Data` һәм `SyncMode::Barrier` `F_BARRIERFSYNC` аша, `SyncMode::Full` `F_FULLFSYNC` аша бара; том тиешле командага ия түгел булса `fsync`-ка әйләнә. `fs_sync_dir` каталогны `O_DIRECTORY` белән ачып `F_FULLFSYNC` башкара.
- `file_alloc` `F_PREALLOCATE` һәм `F_PEOFPOSMODE` аша максат ахырына кадәр резервлый, башта өзлексезлек таләп ителә, бушлай булса өзлексезлек юкка чыгарылып кабат тырыша; `file_advise` `F_RDAHEAD` аша үзгәртмә алдан укыуны ача/япа, `Advise::DontNeed` турыдан-туры кайта.

### macOS булмаган кросс-төзелеш

macOS булмаган максатларда драйвер, таварыш һәм файл модуллары компиляцияләнми, бары тик `MacError` һәм `From<MacError> for io::Error` чыгарыла, `platform` модуле дә юк. Югары эш урыны шулай итеп Linux, Windows һәм башка мохиттәләрдә кросс-платформа компиляция һәм тикшерүне тәмамлый ала.
