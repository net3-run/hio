[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio рантайміның macOS бэкенді `kqueue` жүйесінің `kevent64` интерфейсіне тікелей негізделген және бір ядролы орындау цикліне топологияны және қызмет көрсету сапасын басқаруды, ағындар аралық оятуларды, сокеттердің дайындық кэшін, TCP, UDP, Unix домендік сокеттерін және қажет кезінде іске қосылатын файлдар пулын ұсынады.

macOS жүйесінде `eventfd` жоқ, сондай-ақ сокеттерге асинхронды жіберулерді бастау мүмкін емес. `hio_mac` циклді бір `kqueue` дескрипторында жүргізеді, жіберу, аяқталған операцияларды жинау және ояту бір жолға тоғысады; қарапайым файлдарды `kqueue` арқылы басқару мүмкін болмағандықтан, олар қажет кезінде іске қосылатын файлдар пулының ағындарына беріледі.

## Негізгі ерекшеліктері

- Бір дескрипторлы оқиға циклі: ұсыну, жинау және ояту бір `kqueue`-ды ортақ пайдаланады; өзгерістер 128 жазбадан тұратын партиялармен ядроға беріліп, `EV_ERROR` жауабы оқылады, оқиғалар партиясының жоғарғы шегі де 128.
- Жиек бойынша іске қосылатын дайындық: алғаш рет иемденген кезде `EVFILT_READ` мен `EVFILT_WRITE` (`EV_CLEAR`) уақытша сақталады да, тіркеу келесі `submit_wait` раундымен топтама түрінде жіберіледі, тұрақты жіберу-қабылдау режимінде өзгерістер қайта жіберілмейді; әр сокет `Rc<SockReady>` бір ядролы кэшіне тікелей байланысады, ыстық жолда құлыптар жоқ.
- Ағындар арасында ояту: `MacWake` ортақ ояу белгісін және тіркелген `EVFILT_USER`-ді ұстайды; мақсатты цикл жұмыс істеп тұрғанда тек белгі өзгертіледі, мақсат ұйқыға кеткенде немесе ұйқыға жақындағанда ғана `NOTE_TRIGGER` арқылы ядроға кіріледі.
- Қызмет көрсету сапасын орналастыру: `MacTopo` `hw.perflevel*` ішінен өнімділік ядролары мен тиімділік ядроларын талдайды, орналастыру кезінде `pthread` қызмет көрсету сапасы класын орнатады және Mach кэш жақындығы туралы нұсқама қосады.
- Қосымша диск пулы: `FsPool` алғашқы файл операциясында іске қосылады, жұмыс ағындары `QOS_CLASS_USER_INITIATED` арқылы өнімділік ядроларында орналасады, бұл синхронды жарылыстар кезінде кластерлер аралық ояту кідірісін төлемеуге мүмкіндік береді; ядро мен жұмыс ағындары 128 байтқа тураланған екі бір өндіруші-бір тұтынушы сақинасы арқылы байланысады, сақина ұяшықтары бір кэш жолымен шектеледі (`FsOp` ≤ 48 байт, `SubJob` және `DoneJob` ≤ 64 байт), бос `OpenPath` мен `IovSet` бокстары қайта пайдалану үшін пулға қайтарылады.
- Синхронды жою: `MacFile` мен `MacSock` үшін `Drop` әдепкі `file_drop` / `sock_drop` арқылы дескрипторлар мен дайындық тіркеулерін тікелей шақырған ағында босатады, тапсырма бөлмейді және циклдің жұмыс істеуіне тәуелді емес.
- Ортогональ мүмкіндік кесінділері: `net`, `tcp`, `udp`, `uds`, `fs` әрқайсысы жеке қақпаланады, сәйкес примитивтер қажеттілігіне қарай енгізіледі.

## Мүмкіндік қақпалары

| Мүмкіндік аты | Бірге қосылатын | Жаңа қабілеттер                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Бастапқы бос мүмкіндік | Жоқ    | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Жоқ    | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket дайындық кестесі                    |
| `tcp`      | `net`  | `TcpDriver` орындауы, `connectx` арқылы қосылу, векторлық жіберу/қабылдау, `kevent64_s::data` нұсқауы бойынша басқарылатын қабылдау пакеттері |
| `udp`      | `net`  | `UdpDriver` орындауы, 64 пакетті ғұрымды жіберу/қабылдау, ECN жіберу/қабылдау, қосылған socket мақсат мекенжайын тексеру |
| `uds`      | `net`  | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` арқылы көп хандлдың атомды беруі)                   |
| `fs`       | Жоқ    | `MacFile`, `FsOp`, `FsPool`, толық асинхронды файл жинағы мен `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Жоқ    | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/құбыр) және `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Жоқ    | `ShmDriver` және `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Жоқ    | `ProcSpawnDriver` (`posix_spawnp` ақ тізім бойынша мұрагерлік, `Suspend`/`Resume`/`Kill`)              |
| `tty`      | Жоқ    | `TtyDriver` және `MacRawGuard`                                                                        |
| `signal`   | Жоқ    | `SignalDriver` және `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` және `tcp` бірге қосылғанда, `MacDriver` қосымша `SendFileDriver`-ды іске асырады және Darwin `sendfile` арқылы файл диапазонын сокетке жібереді.

## Файл құрылымы

- `src/lib.rs`: модульдерді ұйымдастыру, мүмкіндік қақпалары және crate түбірінің жария экспорттары.
- `src/error.rs`: `MacError` және оны `io::Error`-ға түрлендіру.
- `src/topo.rs`: `MacTopo` топологиясын талдау және қызмет көрсету сапасын орналастыру, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ортақ ояу белгісі және `EVFILT_USER` арқылы оятуды іске асыратын `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` және `kevent64` оқиға циклі.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, сокет мекенжайын кодтау және дайындықты күту.
- `src/tcp.rs`: `TcpDriver`, `connectx` арқылы қосылу, векторлық қабылдау/жіберу, басқарылатын қабылдау және `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` партиялық өңдеу және пакет бойынша қосалқы жолға ауысу.
- `src/uds.rs`: `UdsDriver`, Unix домендік мекенжайын кодтау және ескірген жолдарды тазалау.
- `src/fs_pool.rs`: `FsPool`, бір өндіруші-бір тұтынушы сақинасы, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` және `SendFileDriver`.
- `examples/wake_cancel.rs`: ағындар арасында ояту, көмекші сарқу, уақытша ұсыну және бос ресурстарды қайтару демонстрациясы.

## Пайдалану және интерфейс

Төмендегі толық жұмыс істейтін мысал `examples/wake_cancel.rs` файлына сәйкес келеді:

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

### Негізгі драйвер және ағындар арасында ояту

- `MacPlatform` `Platform` интерфейсін іске асырады, `probe_topo` `MacTopo` қайтарады, `new_driver` ағымдағы ағынға байланған `Rc<MacDriver>` және ағындар арасында беріле алатын `MacWake` жасайды. `MacDriver::new` те баламалы түрде қолданыла алады.
- `MacDriver` `IoDriver` интерфейсін іске асырып, `flush_submit`, `submit_wait`, `reclaim_idle` және `local_wake` ұсынады. `submit_wait(None)` аяқталуды, оятуды немесе сигналды күтеді, `Some(d)` күту ұзақтығын шектейді; `i32::MAX` секундтан асатын тайм-аут кесіледі.
- `MacDriver` қосымша `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` және `register_aux_drain` ұсынады. `net` қосылғаннан кейін `ready_live_cnt`, `ready_seg_cnt`; `fs` қосылғаннан кейін `fs_pool_started` және `fs_pool` пайда болады.
- `AuxDrain::drain` осы раундта өңделген жазбалар санын қайтарады. `submit_wait` ұйқыға кетер алдында және оралғаннан кейін тіркелген көздерді бір реттен сарқып тастайды, сондықтан ядро ағыны ұсынған жазбалар таймерді күтпейді, ал басқа ағындар ұсынған жазбалар оятумен бірге жетеді.
- `MacWake` `RemoteWake` интерфейсін іске асырады, `wake` кез келген ағында шақырыла алады. Тұтқа жабылғаннан кейін шақыру бос операцияға айналады; мақсатты цикл жұмыс істеп тұрғанда тек ортақ белгі орнатылады, мақсат бос күйде болғанда ғана `EVFILT_USER` іске қосылады.

### Топологияны анықтау және сағат

- `MacTopo` `Topology` интерфейсін іске асырады, `hw.nperflevels` және `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` мәндерін оқиды, нөлінші деңгейді өнімділік ядролары, қалғандарын тиімділік ядролары деп белгілейді; бұл ағаш болмаған жағдайда `hw.logicalcpu`, `hw.ncpu` және `hw.physicalcpu`-ға қайта оралады.
- `pin_current` ядро түріне қарай `QOS_CLASS_USER_INTERACTIVE` немесе `QOS_CLASS_UTILITY` орнатады және `thread_affinity_policy` арқылы кэш жақындығы белгісін жазады; `pin_verify` жақындық саясатын қайта оқиды, ядро сұрауды қолдамаса, ағымдағы ағынның қызмет көрсету сапасы туралы нұсқамасына көшеді.
- `MacClock` `Clock` интерфейсін іске асырады, `now_ns` және `mono_now_ns` екеуі де `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` мәнін оқиды. Бұл сағатты commpage ұсынады, өлшеу жүйелік шақыруға өтпейді және процесс өмірлік циклінде монотонды болып қалады.
- `platform` модулі тек macOS құрастырылымында болады, `IS_NATIVE` әрқашан `true` мәнінде болады.

### Жалпы сокеттер және буферлер

`net` мүмкіндігін қосу қажет.

- `UnboundSock` әлі ешбір циклге тиесілі емес дескрипторды қаптайды, `AsRawFd` және `AsFd` интерфейстерін іске асырады; `domain`, `sock_type` арқылы протоколдар отбасы мен түрін көруге болады, ол ядролар арасында мән бойынша көшіріледі.
- `MacSock` цикл қабылдаған сокет болып табылады, `raw_fd`, `domain`, `sock_type` және `AsRawFd` ұсынады. Бұл тип ағындар арасында тасымалданбайды, жойылған кезде дайындық слотын қайтарады.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` және `mapped_byte_cnt` ұсынады; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ұсынады және `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` және `SetLen` интерфейстерін іске асырады.
- `MacDriver` `NetDriver` интерфейсін іске асырып, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` және әдепкі `sock_drop` әдістерін ұсынады. Жаңадан жасалған дескрипторлардың бәріне блоктамайтын режим, `FD_CLOEXEC` және `SO_NOSIGPIPE` орнатылады, ал `SockCfg` бойынша мекенжайды қайта пайдалану, `TCP_NODELAY`, жіберу/қабылдау буферлері және `IPV6_V6ONLY` қолданылады.
- Мекенжайды кодтау кезінде `sin_len` немесе `sin6_len` жазылады; декодтау кезінде алдымен ұзындықтың протоколдар отбасы мен сәйкес нұсқаны қамтуға жеткілікті екені тексеріледі, содан кейін өрістер оқылады.

### TCP тасымалы және файл жіберу

- `tcp` мүмкіндігін қосқаннан кейін `MacDriver` `TcpDriver` интерфейсін іске асырады: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` және `tcp_shutdown`.
- `tcp_connect_with` алдымен `connectx` шақырып, бірінші пакетті SYN-мен бірге жібереді; ядро бұл шақыруды қабылдамаса, қарапайым `connect` және жіберу жолына оралады. Асинхронды қосылу аяқталғаннан кейін сәттілік пен қабылдамауды `SO_ERROR` арқылы ажыратады.
- Векторлық қабылдау/жіберу `readv` және `writev` арқылы орындалады; 16-дан аспайтын `iovec` стекте орналасады, одан асса, үйіндіге жылжытылады және `IOV_MAX` шектеуіне бағынады. `tcp_send_zc` Darwin-де нөлдік көшірме жолы жоқ, ол `tcp_send` сияқты әрекет етеді.
- `tcp_recv_managed` дайындық оқиғасы әкелген байттар туралы көрсеткішті оқиды, қажет болса `FIONREAD` және бір `MSG_PEEK` арқылы қайта тексереді, содан кейін көрсеткішке сәйкес ең аз өлшемді пул блогын қарызға алады; егер көрсеткіш расталмаса, пул блогын қайтарып, қайтадан ұйқыға кетеді.
- `fs` және `tcp` бірге қосылғанда, `MacDriver::send_file_fd` мен `SendFileDriver::send_file_raw` файл диапазонын тасымалдау үшін `sendfile` пайдаланады. Ядро `EAGAIN` немесе сигналмен үзілу кезінде де ілгерілетілген байттар санын жазады, цикл осыған сәйкес ығысуды жылжытады; ұзындығы нөлдік сұраныс шақыру алдында бірден қайтады.

### UDP партиялық өңдеу және ECN

`udp` мүмкіндігін қосу қажет.

- `MacDriver` `UdpDriver` интерфейсін іске асырады, оған синхронды конфигурациялау (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронды жалғыз пакетті және партиялық қабылдау/жіберу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) және блоктанбайтын жылдам жол (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) кіреді.
- Бір партияның жоғарғы шегі — 64 датаграмма. `recvmsg_x` және `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` арқылы бірінші қолданыста анықталып, процесс бойынша кэштеледі; символ болмаса немесе `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` қайтарса, әр пакет бойынша `recvmsg` және `sendmsg`-қа қайта оралу орындалады. Debug құрастырылымында `HIO_MAC_UDP_NO_MSG_X` орнатылса, қосалқы жолға мәжбүрлі түрде өтеді.
- `MsghdrX` XNU-дағы `struct msghdr_x` сипаттамасына сәйкес жарияланады; компиляция кезіндегі assert-тер жария `msghdr` құрылымының әр өрісінің ығысуын, жалпы өлшемі мен туралануын сол құрылымға бекітеді.
- Қабылдау жағы `IP_RECVTOS` немесе `IPV6_RECVTCLASS` арқылы әр пакеттің трафик класын оқиды, оның төменгі екі битін ECN кодтық нүктесі ретінде қабылдайды; `set_tos_ecn` сәйкесінше `IP_TOS` және `IPV6_TCLASS` мәндерін жазады.
- Қосылған сокеттің партиялық жіберуі алдымен `getpeername` арқылы қарсы жақты оқып, пакет бойынша салыстырады; сәйкес келмесе, `EISCONN` қатесін қайтарады, осылайша `sendmsg_x` қосылудың жылдам жолында межелі мекенжайды үнсіз елемей қоюына жол бермейді.
- `set_gro` сұрауды қабылдайды, бірақ біріктіруді орындамайды, `gso_max_seg` 1 қайтарады; `udp_send_gso` әр сегментті жеке датаграмма ретінде партиялық шақыруға береді.

### Unix домендік сокеттері

`uds` мүмкіндігін қосу қажет.

- `MacDriver` `UdsDriver` интерфейсін іске асырып, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` және `uds_shutdown` ұсынады.
- Жол бос емес файлдық жүйе жолы болуы керек: бірінші байты NUL болатын абстрактілі атау қабылданбайды, ішкі NUL және жолдың аяқталатын NUL-імен бірге `sun_path` ұзындығына сыймайтын жағдай да қате қайтарады; кодтау кезінде `sun_len` жазылады, ол мекенжай отбасын, жолды және аяқталатын NUL-ді қамтиды.
- `uds_bind` `EADDRINUSE` қатесін кездестіргенде алдымен сол жолға датаграмма-зонд арқылы қосылады: тек әлі де сокет файлы болып тұрған және `ECONNREFUSED` қайтарған ескірген жазба ғана жойылып, қайта әрекет жасалады; белсенді тыңдаушы, қарапайым файл, каталог және символдық сілтеме өзгертілмейді.

### Файлдық операциялар және дискілік пул

`fs` мүмкіндігін қосу қажет.

- `MacFile` `raw_fd`, `AsRawFd` және `Debug` ұсынады. Дескриптор `Rc<OwnedFd>` түрінде сақталады, орындалып жатқан операциялар өз клонын ұстайды; future тоқтатылып, тұтқа тасталғаннан кейін де оны соңғы иесі жабады.
- `FsPool` `MacDriver::fs_pool` арқылы қажеттілігіне қарай іске қосылады. `submit` `FsFuture` қайтарады, `submit_batch` кіріс ретімен орналасқан `Vec<FsFuture<R>>` қайтарады, олардың әрқайсысының шығысы `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` және `worker_qos` бақылау үшін қолданылады.
- `FsOp` `nop`, `callback`, сонымен қатар шақырушыдан дескриптор мен буфердің тірі болуын талап ететін қауіпсіз емес `read_at`, `write_at` конструкторларын ұсынады. Future мерзімінен бұрын тасталғанда, сақина слотындағы жою белгісі бойынша қысқа жолмен өтеді; бас тартылған жүктеме слоттың жанында күтіп тұрады және аяқталу оқиғаларын сарқу кезінде ядро ағыны оны босатады.
- Ядро ағыны мен жұмыс ағындарының арасында екі 256 слотты бір өндіруші-бір тұтынушы сақинасы бар, екі индекстің әрқайсысы 128 байттық кэш жолында орналасады; жұмыс ағыны ұйқыға кетер алдында және ядро ағыны қоңырау соғар алдында `SeqCst` кедергісі орындалады, бұл ARM64-те жазудың және оқудың қайта реттелуінен оятудың жоғалуын болдырмайды. Жұмыс ағыны операция panic-ін ұстап алып, қатемен аяқталуды жариялайды, осылайша сақина слоты біржола жоғалмайды.
- `MacDriver` `FsDriver` интерфейсін іске асырады: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, әдепкі `file_drop`, сондай-ақ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-де `O_DIRECT` жоқ, `direct_supported` ақиқат қайтарады; ашу кезінде сол дескриптордың біріккен буферлік кэші `F_NOCACHE` арқылы өшіріледі, бұл нұсқамадан бас тарту ашуды сәтсіз етеді; `no_cache` кэшті тек мүмкіндігінше өшіреді. Қарапайым оқу мен жазу сәйкесінше `pread` және `pwrite` арқылы жұмыс ағынына тапсырылады, бір шақырудың ұзындығы `i32::MAX`-тан аспайды; `O_APPEND` бар тұтқалар `write` қолданады, өйткені XNU `pwrite` кезінде қосу семантикасын жоғалтады.
- `file_sync` үшін `SyncMode::Data` және `SyncMode::Barrier` `F_BARRIERFSYNC` қолданады, `SyncMode::Full` `F_FULLFSYNC` қолданады; том сәйкес команданы қолдамаса, `fsync`-ке қайта оралады. `fs_sync_dir` каталогты `O_DIRECTORY` арқылы ашып, содан кейін `F_FULLFSYNC` орындайды.
- `file_alloc` `F_PREALLOCATE` және `F_PEOFPOSMODE` арқылы мақсаттың соңына дейін алдын ала бөледі, алдымен үздіксіздікті талап етеді, сәтсіз болса үздіксіздік талабын алып тастап, қайталайды; `file_advise` `F_RDAHEAD` арқылы реттік алдын ала оқуды қосады/өшіреді, `Advise::DontNeed` бірден қайтады.

### macOS емес платформаларға кросс-құрастыру

macOS емес мақсаттарда драйвер, желі және файл модульдері құрастырылмайды, тек `MacError` және `From<MacError> for io::Error` экспортталады, `platform` модулі де болмайды. Осылайша жоғарғы деңгейдегі жұмыс кеңістігі Linux, Windows және т.б. орталарда кросс-платформалық құрастыру мен тексеруді орындай алады.
