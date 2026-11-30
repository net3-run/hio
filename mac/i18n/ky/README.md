[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio иштетүүчүсүнүн macOS аркасы, `kqueue`'нун `kevent64` интерфейси аркылуу түз иштелип, жалгыз ядролук аткаруу циклине топология жана кызмат сапатын башкаруу, ар кызматтан ойгузуу, сокеттердин даярдык кэши, TCP, UDP, Unix тармак сокеттери жана талап боюнча иштетүүчү файл пулу камсыз кылат.

macOS'ta `eventfd` жок, сокеттер үчүн асинхрондуу жөнөтүү да мүмкүн эмес. `hio_mac` циклди бир `kqueue` дескриптору менен алып жүрөт; жөнөтүү, чогултуу жана ойгузуу баары бир жолго топтолот; кадимки файлдарды `kqueue` иштете албайт, алар талап боюнча иштетүүчү файл пул кызматына өткөрүлөт.

## Негизги өзгөчөлүктөр

- Бир дескриптор окуя цикли: тапшыруу, жыйноо жана ойготуу бир `kqueue`'н колдонушат; өзгөрүүлөр 128ден бир топ болуп ядрога өткөрүлүп, `EV_ERROR` жообу окулат, окуя тобу дагы 128 менен чектелет.
- Кырка бойунча ийгилик берүү: биринчи кабыл алууда `EVFILT_READ` жана `EVFILT_WRITE` (`EV_CLEAR`) убактылуу сакталып, кийинки `submit_wait` жөнөтүүдө топтук катталат, туруктуу абалдагы жөнөтүү-кабыл алууда өзгөрүүлөр жөнөтүлбөйт; ар бир сокет түздөн-түз `Rc<SockReady>` жалгыз ядролук кэшине туташтырылып, ысык жол калошсуз иштейт.
- Ар тилкелик ойготуу: `MacWake` орток оятуу белгисин жана катталган `EVFILT_USER`'ду тутат; максаттуу цикл иштеп жатканда белги гана өзгөртүлөт, максат уктаганда же укпоого дал калганда гана `NOTE_TRIGGER` менен ядрого кирет.
- Кызмат сапатын жайгаштыруу: `MacTopo` `hw.perflevel*`'тан иш-өтүм жана эффективдүү ядролорду чечмелеп алат, жайгаштырганда `pthread` кызмат сапаты классын коёт жана Mach кэш аффинити кеңешин кошот.
- Керектүү диск пулу: `FsPool` биринчи файл операциясында иштетилип, иштетүүчү кызматтар `QOS_CLASS_USER_INITIATED` классында өндөм ядролорунда жайгашып, синхрондук жарылуу учурунда ар кластердик ойгузуу кечигүүсүн төлөөдөн сактанат; ядро жана иштетүүчү кызматтар эки 128 байттык тизилгенин бир өндүрүүчү-бир колдонуучу шапкасы аркылуу байланышып, шапка чектери бир кэш сабына чектелет (`FsOp` ≤ 48 байт, `SubJob` жана `DoneJob` ≤ 64 байт), бош `OpenPath` жана `IovSet` тиркемелери кайра пулга кайтып колдонулат.
- Синхрондук жок кылуу: `MacFile` жана `MacSock`'тун `Drop`'у казалануучу кызматта негизги `file_drop` / `sock_drop` аркылуу түздөн-түз дескрипторду жана даярдык каттоосун бошотуп, иш берилбейт, цикл иштешине да көз каранды эмес.
- Перпендикулярдуу функция кесилиштери: `net`, `tcp`, `udp`, `uds`, `fs` ар бири өзүнчө башкарылат, талап кылынганда тиешелүү примитивдер кошулат.

## Функцияларды башкаруу

| Мүнөздөмө     | Кошумча иштетүү | Жаңы мүмкүнчүлүктөр                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Бөлүмсүз мүнөздөмө | Жок       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Жок       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, сокет даярдык таблицасы                                |
| `tcp`      | `net`    | `TcpDriver` иштетүү, `connectx` менен туташуу, вектордук жөнөтүү/алуу, `kevent64_s::data` боюнча башкарылуучу кабыл алуу                    |
| `udp`      | `net`    | `UdpDriver` иштетүү, 64 пакет топтук жөнөтүү/алуу, ECN жөнөтүү/алуу, туташтырылган сокеттин багытын текшерүү                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` аркылуу бир нече сабатты атомдук өткөрүү)                                    |
| `fs`       | Жок       | `MacFile`, `FsOp`, `FsPool`, толук асинхрондуу файлдар жана `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Жок       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/канал) жана `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Жок       | `ShmDriver` жана `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Жок       | `ProcSpawnDriver` (`posix_spawnp` ак тизме мураскалоо, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Жок       | `TtyDriver` жана `MacRawGuard`                                                                         |
| `signal`   | Жок       | `SignalDriver` жана `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` жана `tcp` бирге иштетилгенде, `MacDriver` кошумча `SendFileDriver`'ду ишке ашырат жана Darwin `sendfile` аркылуу файл аралыгын сокетке жөнөтөт.

## Файл жайгашуусу

- `src/lib.rs`: модулдардын уюшулушу, функцияларды башкаруу жана crate тамырынын коомдук экспорту.
- `src/error.rs`: `MacError` жана `io::Error`'го трансформация.
- `src/topo.rs`: `MacTopo` топологияны чечмелөө жана кызмат сапатын жайгаштыруу, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: орток оятуу белгиси жана `EVFILT_USER` ойготуу ишке ашыруусу `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` жана `kevent64` окуя цикли.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, сокет адресин коддоо жана даярдыкты күтүү.
- `src/tcp.rs`: `TcpDriver`, `connectx` байланыш түзүү, вектордук жөнөтүү-кабыл алуу, башкаруудагы пакет кабыл алуу жана `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` пакеттик иштетүү жана пакет-пакетке кайтаруу.
- `src/uds.rs`: `UdsDriver`, Unix домен адресин коддоо жана эски жолду кайра колдонуу.
- `src/fs_pool.rs`: `FsPool`, бир өндүрүүчү бир керектөөчү чөйрө, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` жана `SendFileDriver`.
- `examples/wake_cancel.rs`: ар тилкелик ойготуу, жардамчы дренаж, убактылуу тапшыруу жана бош калганды кайра колдонуу демонстрациясы.

## Колдонуу жана интерфейс

Төмөндөгү толук иштеп чыкылган мисал `examples/wake_cancel.rs`'ка туура келет:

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

### Негизги драйвер жана ар тилкелик ойготуу

- `MacPlatform` `Platform`'ду ишке ашырат, `probe_topo` `MacTopo`'ну кайтарат, `new_driver` азыркы тилкеге байланган `Rc<MacDriver>` жана ар тилкелик өткөрүлүүчү `MacWake`'ни түзөт. `MacDriver::new` теңдеме катары колдонууга болот.
- `MacDriver` `IoDriver`'ду ишке ашырат жана `flush_submit`, `submit_wait`, `reclaim_idle` жана `local_wake`'ну сунушат. `submit_wait(None)` аяктоо, ойготуу же сигналду күтөт, `Some(d)` күтүү убактысын чектейт; `i32::MAX` секундтан ашкан убакыт чыгышы кыскарылат.
- `MacDriver`'да ошондой эле `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` жана `register_aux_drain` бар. `net` иштетилгенден кийин `ready_live_cnt`, `ready_seg_cnt` сунушат; `fs` иштетилгенден кийин `fs_pool_started` жана `fs_pool` сунушат.
- `AuxDrain::drain` ушул айлеме иштелип чыкканын санын кайтарат. `submit_wait` уктоодон мурун жана кайтаруудан кийин катталган буларды бир жолу дренаждан өткөрөт, ошондуктан негизги тилке толгонулган элементтер таймерди күтпөстөн эле, башка тилкелер толгонулган элементтер ойготуу менен бирге жетет.
- `MacWake` `RemoteWake`'ти ишке ашырат, `wake` каалаган тилкеден чакырылат. Төшөк жабылгандан кийин чакыруу бош амал болуп калат; максаттуу цикл иштеп жатканда орток белги гана коюлат, максат бош калганда гана `EVFILT_USER` кыймылдат.

### Топологияны аныктоо жана саат

- `MacTopo` `Topology`'н ишке ашырат, `hw.nperflevels` жана `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`'ну окуп, нөлдүк деңгеети иш-өтүм ядросу катары, калгандары эффективдүү ядро катары белгиленет; ушул дарак болбосо `hw.logicalcpu`, `hw.ncpu` жана `hw.physicalcpu`'гө кайтарат.
- `pin_current` ядро түрү боюнча `QOS_CLASS_USER_INTERACTIVE` же `QOS_CLASS_UTILITY`'ни коёт жана `thread_affinity_policy` аркылуу кэш аффинити этикетин жазат; `pin_verify` аффинити саясатын кайра окуп, ядро сурама колбосо бул тилкенин кызмат сапаты кеңеши менен алмаштырат.
- `MacClock` `Clock`'ту ишке ашырат, `now_ns` жана `mono_now_ns` экөө тең `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`'ду окушат. Бул саат commpage тарабынан берилет, өлчөө системдик чакырууга кирбейт жана процесс жашоо мезгилинде монотондуу болуп калат.
- `platform` модулу гана macOS курулушунда бар, `IS_NATIVE` дайыма чын.

### Жалпы сокеттер жана буферлер

`net` функциясын иштетүү керек.

- `UnboundSock` азырынча бир циклге таандык эмес дескрипторду каптап турат, `AsRawFd` жана `AsFd`'ну ишке ашырат, `domain`, `sock_type` аркылуу протокол отрогу жана түрүн көрүүгө болот, тилкелер арасында маани боюнча көчүрөт.
- `MacSock` — цикл тарабынан кабыл алынган сокет, `raw_fd`, `domain`, `sock_type` жана `AsRawFd`'ну сунушат. Бул тип ар тилкелик өткөрүлбөйт, бузулганда даярдык оруну кайтарат.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` жана `mapped_byte_cnt`'ту сунушат; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice`'ти сунушат жана `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` жана `SetLen`'ти ишке ашырат.
- `MacDriver` `NetDriver`'ду иштелип, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` жана негизги `sock_drop` камсыз кылат. Жаңы дескрипторлор бирдей блокташпоо, `FD_CLOEXEC` жана `SO_NOSIGPIPE` режимине коюлып, `SockCfg` боюнча дарек кайра колдонуу, `TCP_NODELAY`, жөнөтүү-кабыл алуу буферы жана `IPV6_V6ONLY` колдонулат.
- Адрес коддоо `sin_len` же `sin6_len`'ге жазылат; декоддоодо биринчи узундугунун адрес отрогу жана тиешелүү вариантты камтышына жетиштэлиги текшерилип, андан кийин талаалар окулот.

### TCP берүү жана файл жөнөтүү

- `tcp` функциясы иштетилгенден кийин, `MacDriver` `TcpDriver`'ду ишке ашырат: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` жана `tcp_shutdown`.
- `tcp_connect_with` биринчи `connectx`'ти чакырып, биринчи пакетти SYN менен жөнөтөт; ядро бул чакырууну четке қалганды, кадимки `connect` жана жөнөтүүгө кайтарат. Асинхрондук байланыш түзүү аяктагандан кийин `SO_ERROR` менен ийгилик жана четке қоюу айырмаланат.
- Вектордук жөнөтүү-кабыл алуу `readv` жана `writev`'ну колдонот; 16га чейинки `iovec` стекте жайгаштырылат, андан ашканда кучага көчүрүлүп `IOV_MAX` менен чектелет. `tcp_send_zc` Darwin'да нөлдүү копиялоо жолу жок, `tcp_send`'га окшош.
- `tcp_recv_managed` даярдык окуясы менен кошо берилген байт кеңешин окуйт, зарыл болсо `FIONREAD` жана бир `MSG_PEEK` менен кайра текшерет, андан кийин кеңеш боюнча эң кичине өлчөмдүү пул блогун алат; кеңеш бошоң болсо пул блогу кайтарылып кайра уктоого кирет.
- `fs` жана `tcp` бирге иштетилгенде, `MacDriver::send_file_fd` жана `SendFileDriver::send_file_raw` `sendfile` аркылуу файл аралыгын ташыйт. Ядро `EAGAIN` же сигнал боштосунда дагы алдын ала жылышкан байт санын жазат, цикл ушул боюнча оферсти алдыга жылдырат; нөл узундуктагы суранма чакыруудан мурун түздөн-түз кайтарат.

### UDP пакеттик иштетүү жана ECN

`udp` функциясын иштетүү керек.

- `MacDriver` `UdpDriver`'ду ишке ашырат, синхрондук конфигурацияларды (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрондук бир пакет жана пакеттик жөнөтүү-кабыл алууну (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) жана блоктобоочу тез жолдорду (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) камтыйт.
- Бир пакеттин жогорку чеги 64 датаграм. `recvmsg_x` жана `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` аркылуу биринчи колдонууда чечмеленеп процесс боюнча кэшке сакталат; символ жок болсо же `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` кайтарса пакет-пакетке `recvmsg` жана `sendmsg`'га кайтарат. Отладка курулушунда `HIO_MAC_UDP_NO_MSG_X` коюлса кайтаруу жолу менен мажбурлайт.
- `MsghdrX` XNU'нун `struct msghdr_x` боюнча жарыяланат, компиляция мезгилиндеги даамдар коомдук `msghdr`'дун ар бир талаасынын жылышын жана жалпы өлчөмүн, туура чыгаруусун ушул структурага бекемдейт.
- Кабыл алуучу жак `IP_RECVTOS` же `IPV6_RECVTCLASS` аркылуу ар бир пакеттин агым класын окуйт, төмөнкү эки битти ECN коддук чекити катары алат; `set_tos_ecn` тиешелүү `IP_TOS` жана `IPV6_TCLASS`'ке жазат.
- Туташтырылган сокеттин пакеттик жөнөтүшү биринчи `getpeername` менен каршы тарапты окуп ар бир пакетти салыштырат, дал келбегенде `EISCONN`'ду билдирет, `sendmsg_x` туташтыруу тез жолунда максат адресин үнсүз игнорлосун унайт.
- `set_gro` суранманы кабыл алат бирок бириктирүүнү аткарыбайт, `gso_max_seg` 1 кайтарат; `udp_send_gso` ар бир бөлүктү көз карандысыз датаграм катары пакеттик чакырууга өткөрөт.

### Unix домен сокеттери

`uds` функциясын иштетүү керек.

- `MacDriver` `UdsDriver`'ду ишке ашырат жана `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` жана `uds_shutdown`'ду сунушат.
- Жол бош эмес файл системасы жолу болушу керек: биринчи байты NUL болгон абстракциялык ат четке қалат, ички NUL жана жол менен аяктагы NUL `sun_path` узундугуна сыйбаса ошондой эле ката коёт; коддоодо `sun_len`'ге жазылат, узундук адрес отрогу, жол жана аяктагы NUL'ду камтыйт.
- `uds_bind` `EADDRINUSE`'га тап болгонда биринчи датаграм зонду менен ушул жолго туташат: дагы сокет файлы болуп жана `ECONNREFUSED` кайтарып жаткан эски кирүүлөр гана өчүрүлүп кайра сыналат, активдүү угучулар, кадимки файлдар, каталогдор жана символдук шилтемелер өзгөрсүз калат.

### Файл амалдары жана диск пулу

`fs` функциясын иштетүү керек.

- `MacFile` `raw_fd`, `AsRawFd` жана `Debug`'ду сунушат. Дескриптор `Rc<OwnedFd>` менен сакталат, жолдогу амал өзүнүн клонулу тутат, future'ду жарок кып төшөктү таштагандан кийин дагы акыркы ээ жабып турат.
- `FsPool` `MacDriver::fs_pool` аркылуу талап кылынганда иштетилет. `submit` `FsFuture` кайтарат, `submit_batch` киргизүү тартиби боюнча тартиптелген `Vec<FsFuture<R>>` кайтарат, чыгышы баары `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` жана `worker_qos` байкоо үчүн колдонулат.
- `FsOp` `nop`, `callback` жана чакыруучу дескриптор менен буфердин жандуулугун камсыз кылууну талап кылган коопсуз эмес конструкторлор `read_at`, `write_at`'ти сунушат. future мурунтан ташталса чөйрө орунунун жарок белгиси боюнча кысык кылынат, булган жүктөм орун жанында токтоп, негизги тилке окуя аяктоону дреназдаса бошотот.
- Негизги жана ишкер тилкелердин ортосунда эки 256 орундуу бир өндүрүүчү бир керектөөчү чөйрө бар, эки индекс ар бири бир 128 байттык кэш сабын ээлейт; ишкер тилке уктоого киргөөнчө жана негизги тилке талка менен каалгочо экөө тең `SeqCst` тоосун аткарышат, ARM64'тө сактоо жана жүктөөнү кайра түзүүдөн ойготуунун жоголушун унайт. Ишкер тилке амалдын panic'ин кармайды жана ката толуктоону жарыялайт, чөйрө орунунун түбөлүк жоголушуна унайт.
- `MacDriver` `FsDriver`'ду иштелип: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, негизги `file_drop`, ошондой эле `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin'де `O_DIRECT` жок, `direct_supported` чын кайтарат, ачканда `F_NOCACHE` менен ушул дескриптордун бириктирилген буфер кэшин жаап коёт, ушул кеңеши четке қалтырса ачуу ийгиликсиз болот; `no_cache` гана аракет кылып кэшти жаба алат. Кадимки окуу жана жазуу тиешелүү `pread` жана `pwrite` менен ишкер тилкеге өткөрүлөт, бир жолу узундугу `i32::MAX`'дан ашпайт; `O_APPEND` менен төшөк `write`'ге өткөрүлөт, анткени XNU `pwrite`'де кошуп жазуу маанисин таштайт.
- `file_sync`'дун `SyncMode::Data` жана `SyncMode::Barrier` `F_BARRIERFSYNC`'ду, `SyncMode::Full` `F_FULLFSYNC`'ту колдонот; том тиешелүү буйрукту колбосо `fsync`'ке кайтарат. `fs_sync_dir` каталогду `O_DIRECTORY` менен ачып андан кийин `F_FULLFSYNC` аткарат.
- `file_alloc` `F_PREALLOCATE` жана `F_PEOFPOSMODE` менен максаттын аягына чейин алдын ала бөлөт, биринчи үзгүлтүксүздүк талап кылынат, ийгиликсиз болсо үзгүлтүксүздүктү алып кайра сынайт; `file_advise` `F_RDAHEAD` аркылуу ыкмалык алдын ала окууну басат/ачат, `Advise::DontNeed` түздөн-түз кайтарат.

### macOS эмес ар китеп курулуу

macOS эмес максатта драйвер, тармак жана файл модулдери компилеттелбейт, гана `MacError` жана `From<MacError> for io::Error` экспорттолот, `platform` модулу дагы жок. Жогорку деңгээлдеги иш аянтча ошондуктан Linux, Windows ж.б. чөйрөлөрдө платформалар аралык компиляция жана текшерүүнү аяктай алат.
