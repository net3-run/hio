# hio_mac

hio рантаймының macOS артыкчасы, турыдан-туры `kqueue` ның `kevent64` интерфейсы нигезендә эшләү; бер җыелма башкару циклына топология һәм хезмәт сыйфаты башкару, чылбырлар аша уяттыру, сокет әзерлек кэш, TCP, UDP, Unix домены сокетлары һәм кирәк булганда башлы файл пулы тәкъдим итә.

macOS-та `eventfd` юк, сокетларга асинхрон тапшыру да мөмкин түгел. `hio_mac` циклны бер `kqueue` дескрипторы аша тотал; тапшыру, җыю һәм уяттыру барысы да бер юлга җыйна; гади файлларны `kqueue` йөртә алмый, алар кирәк булганда башлы файл пул чылбырына тапшырыла.

## Төп мөмкинлекләр

- Бер-дескрипторлы вакыйгалар циклы: тапшыру, җыю һәм уяту бер `kqueue`-ны уртак куллана; үзгәрешләр 128 кертмәдән партыйлар белән ядрога тапшырыла һәм `EV_ERROR` җавабы укыла, вакыйга партиясенең чиге шулай ук 128.
- Кырый-триггерлы әзерлек: беренче тапшырганда `EVFILT_READ` һәм `EVFILT_WRITE` (`EV_CLEAR`) саклана, икенче `submit_wait` циклында төркемләп теркәлә; туры алмашу циклында тагын үзгәрешләр тапшырмый; кул обёрткасы движокның `hio_reactor::Sock` белән үрәк ия, турыдан-туры `Rc<SockReady>` бер җыелма кэш белән бәйле, җылы юлда кулланма юк. Тапшыру уңышлы булгач, кулланылган алдынгы өлеш буенча турыдан-туры `set_registered(true)` языла, тагын `udata` кодламый яки таблицаны тикшерми; пар фильтрларының тамга чыгымы үзгәреш озынлыгына бәйле түгел; кулланылган алдынгы өлеш `change_head` күчеше белән алга күчә, ахыры тагын күчә торма. Алдынгы өлеш пар уртасында киселгәндә, шул пар көтә торып кала һәм бары тик кулланылган санны гына киметә; сокетны аеру бары тик аның үзгәрешләренә тамга куеп һәм тиешле көтә торучы элементны алып ташлау гына; ахыр икенче тапшыруда бер үткәндә кысыла, тагын һәр сокет өчен башка индексларны тәртипкә китерми.
- Бүленгән очыкыру: дескриптор бәйләнгән цикл ябылгач, аеру элементлары эгадәр цикл буенча төркемләнгән тәртипкә куйла; һәр циклдә бары тик үз циклның төркеме гына алына, башка циклларның көтә торучы аеру элементлары тикшерүдә катнашмый, юкка чыккан циклларның төркемнәре ядро тәмамланарга кадәр шул чылбыр тарафыннан бергә аерыла.
- Нигез бит һәм тигезләү адаптациясе: `getattrlistbulk` ның төркем буферы `hio_buf::page_byte()` буенча югарыга тигезләнә, том мәгълүматы `statfs` блок зурлыгын хәбәр итмәгәндә нигез биткә кире кайта; `F_PREALLOCATE` аралыгы `hio_buf::io_align()` (4 КиБ дән кимелмәгән нигез бит) буенча тышкыга тигезләнә, 4 КиБ Apple Silicon бит зурлыгы итеп тагын санала торма.
- Потokлар аша уяту: `MacWake` уртак аяу билгесен һәм теркәлгән `EVFILT_USER`-ны тоталар; максат циклы эшләгәндә бары тик билгәне генә үзгәртә, максат уйкыда яки уйку алдында гына `NOTE_TRIGGER` белән ядрога керә.
- Хезмәт сыйфаты урнаштыру: `MacTopo` `hw.perflevel*` дан җитезлек һәм сакчыллык җыелмаларын парсилый, урнаштыргач `pthread` хезмәт сыйфаты классын куя, һәм Mach кэш аффинитет күрсәтмәсен өсти; вакыйга циклы `QOS_CLASS_USER_INTERACTIVE` ала, тоткарланучы эш чылбырлары `background_worker_init` аша `QOS_CLASS_UTILITY` ала ала, ядро кире кагач бары тик мирасланган класс гына саклана; диск пулының worker классы `hio_fsblock` үзе парсилый.
- Искитмәлек диск пулы: `hio_fsblock::FsPool` беренче файл операциясендә башлана, эш чылбырлары `QOS_CLASS_USER_INITIATED` белән җитезлек җыелмаларында кала, синхрон штурмнар өчен кластерлар аша уяттыру чыгымыннан котыла; ядро һәм эш чылбырлары ике 128 байт тигезләнгән бер җитештерүче-бер кулланучы буинаклары аша элемтәшә, буинак слотлары бер кэш юлына чикләнә (`FsOp` ≤ 48 байт, `SubJob` һәм `DoneJob` ≤ 64 байт), буш `OpenPath` һәм `IovSet` калбырлары пулга кире кайтып каешлау өчен кулланыла.
- Sinxron äyrälu: `MacFile` häm `MacSock` ne `Drop` default `file_drop` / `sock_drop` buyenü belän tapşurğan threadta deskriptorlar häm ready registratsiyaların äyräle, tapşuru paylap alıy almıy, loop ütäenüneñä saylanup almıy.
- Перпендикуляр функция кисекләре: `net`, `tcp`, `udp`, `uds`, `fs` — һәрберсе тоткарланган, кирәк булганда тиешле примитивләрне кертә.

## Функция тоткарлаучылары

| Функция исеме     | Биргә активлаштыру | Яңа мөмкинлекләр                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Табики буш мөмкинлек | Юк       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Юк       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` үрәк әзерлек таблицасы                    |
| `tcp`      | `net`    | `TcpDriver` үтәлеше、`connectx` аша тоташтыру、векторлы җибәрү/алып алу、`kevent64_s::data` киңәше буенча идарә ителгән алу                    |
| `udp`      | `net`    | `UdpDriver` үтәлеше、64 пакет партияләп җибәрү/алып алу、ECN җибәрү/алып алу、тоташкан сокет максатын тикшерү                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` күп кулланма атом тапшыруы）                                    |
| `fs`       | Юк       | `MacFile`, `hio_fsblock` ның `FsOp`/`FsPool`, тулы асинхрон файл һәм `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Юк       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/үткәргеч）һәм `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Юк       | `ShmDriver` һәм `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Юк       | `ProcSpawnDriver`（`posix_spawnp` ак исемдән мирас калу、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Юк       | `TtyDriver` һәм `MacRawGuard`                                                                         |
| `signal`   | Юк       | `SignalDriver` һәм `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` һәм `tcp` икесе дә ачылганда, `MacDriver` өстәвеннән `SendFileDriver`-ны гамәл итә, Darwin `sendfile` аша файл аралыгын сокетка җибәрә.

## Файллар урнашуы

- `src/lib.rs`: модул оештыру, функция тоткарлаучылары һәм crate тамыры ачык чыгарулары.
- `src/tune.rs`: платформадан бәйсез чиста вывады: хезмәт сыйфаты классларын картасы, көтү вакытын такт буенча тигезләү, `io_align` аралыкны тигезләү һәм парсинг кире кайтуы, Darwin түгел хостта юнәлешле тикшерү мөмкин.
- `src/topo.rs`: `MacTopo` топология парсингы һәм хезмәт сыйфаты урнаштыруы, нигез бит һәм түбән энергия парсингы, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: уртак аяу билгесе һәм `EVFILT_USER` уяту гамәлләндерүе `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` һәм `kevent64` вакыйга циклы, үрәк әзерлек халәте `ReactorInner`; сакланган исемлек `change_head` күчеше һәм тамга тамгалары аша һәр сокетның күчерелүен бөтерә, ярдәмче бозу теркәүе `hio_posix::aux` иртенә.
- `src/watch.rs`: каталог, процесс чыгу һәм йомыш дескриптор тыңлавы өчен `WatchDriver` тормышы; слот таблицасы `hio_slab::GenSlab` иртенә, тыңлау токены югары биттәге watch тамгасын саклый.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` тормышлары, шулай ук `NetDriver` / `NetStdDriver` үрәк движокка җибәрү.
- `src/tcp.rs`: `TcpDriver` җибәрү, `connectx` тоташтыру, `sendfile` һәм `StreamVecHost` ның `writev` тарату җибәрү.
- `src/udp.rs`: `UdpDriver` җибәрү һәм `UdpBatchHost` ның `recvmsg_x`/`sendmsg_x` партлау һәм пакет-бүреп кире кайту.
- `src/uds.rs`: `UdsDriver` җибәрү; Unix домены адрес, бәйләү һәм карган юл аеруы үрәк движок һәм `hio_posix::uds` тарафыннан бирелә.
- `src/fs.rs`: йомышсыз `MacFile` кулы, `FsBlockHost` бәйләүе, `FsDriver` һәм `SendFileDriver` җибәрү; `file_alloc` диск пулына тапшыргач аралыкны `io_align` буенча тигезли, диск пулы һәм гомуми файл операцияләре `hio_fsblock` тан, POSIX файл ярдәмләре `hio_posix` тан килә.
- `src/fs_bulk.rs`: `FsBulkDirDriver` ның `getattrlistbulk` төркем сканы һәм том мәгълүматы укылу; төркем буферы нигез бит буенча югарыга тигезләнә.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` тоташтыру таблицасы тамгасы һәм аерма берләштерү (`hio_trait::diff_mount_li` иртенә, калган һәм гомуми сыйдырыш үзгәреше яңадан тоташтыру итеп саналмый); кул слотлары `hio_slab::GenSlab` иртенә, том блок зурлыгы юкка чыккач `hio_buf::page_byte()` ка кире кайта.
- `examples/wake_cancel.rs`: потokлар аша уяту, ярдәмчө бушарту, стейдж тапшыру һәм буш җыю күрсәтмәсе.

## Куллану һәм интерфейс

Түбәндәге тулы эшли торган мисал `examples/wake_cancel.rs`-ка туры килә:

```rust
//! Бер macOS вакыйга циклында чылбырлар аша уяттыру, ярдәмче бозу һәм сакланган тапшыру.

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

  /// Демонстрациягә җибәрүче эшләү вакыты бирелә.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Җибәрүче ике уяттыру арасындагы интервал.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Демонстрацияне тәмамлау өчен кыска көтү чиге.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Җитештерүче һәр уяттыруда салган элемент саны.
  const ITEM_CNT: usize = 3;

  /// Цикл һәр көтүдән алды һәм соңында бозучы ярдәмче чыганаклар.
  struct DrainHook {
    /// Җитештерүче салган, әмма цикл тагын аермаган элемент саны.
    pending: Arc<AtomicUsize>,
    /// Бу хук циклы тормыш циклында аерылган элемент саны.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Демонстрацияне башкару.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS чылбыр id ны тырнакка ала алмый, урнаштырганда сайланган җыелманың хезмәт сыйфаты классын сорый,
    // һәм аның янына Mach кэш аффинитет күрсәтмәсен өсти.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Цикл бары тик зәгыйфь референс тотал, чыганак үз тормыш циклын үзе җитәкли.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Гади ОС чылбырлары цикл тотмый, шуңа бары тик уяттыру санын гына югарытә,
    // һәм ярдәмче бозу өчен эш сала.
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
    // Цикл бушка кире кайту алдында җиткән уяттыру икенче циклы ядро вакыйгасы булмаган
    // блоксыз сканга әйләндерә, шуңа җибәрүче чын уяттыру вакыйгасы җыелганчы дәвам итә.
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

    // Нигез төзелеш берни ядро үзгәрешен саklamый, шуңа бозу берни тапшырмый.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Чикле көтү тәмамланмаса да, таймер тәмамлангач кире кайта.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Буш кайтарыш бозылган штурм калдырган буферларны аера.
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

- `MacPlatform` `Platform` тормышын гартый, `probe_topo` `MacTopo` кире кайта, `new_driver` шундагы чылбырга бәйләнгән `Rc<MacDriver>` һәм чылбырлар аша тапшырыла ала торган `MacWake` ясый, һәм мөмкин кадәр шундагы чылбырны `QOS_CLASS_USER_INTERACTIVE` итеп куя. `MacDriver::new` эквивалент рәвештә кулланыла; `new_with_tick` көтү тактын турыдан-туры кабул итә.
- `MacDriver` `IoDriver` тормышын гартый, `flush_submit`, `submit_wait`, `reclaim_idle` һәм `local_wake` тәкъдим итә. `submit_wait(None)` тәмамлану, уяттыру яки сигнал көтә, `Some(d)` көтү вакытын чикли; такт куелгач нуль булмаган көтү шул тактқа югарыга тигезләнә, такт куелмаган яки нуль көтү алдагы вакытны саклый, `i32::MAX` секундтан арткан вакыт киселә.
- `MacDriver` да `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` һәм `register_aux_drain` бар. `net` ачылгач `ready_live_cnt`, `ready_seg_cnt` тәкъдим ителә; `fs` ачылгач `fs_pool_started` һәм `fs_pool` тәкъдим ителә.
- `AuxDrain::drain` бу циклда эшкә алынган кертмә санын кайтара. `submit_wait` уйку алдында һәм кайткач теркәлгән чыганакларны берәр тапкыр бушарта, шуңа күрә ядро потогы киртәгән кертмәләр вакыт укыр көтмичә, башка потokлар киртәгәннәр уяу белән бергә килә.
- `MacWake` `RemoteWake`-ны гамәл итә, `wake` теләсә кайсы потokта чакырыла ала. Кул ябылгач чакыру буш гамәлгә әйләнә; максат циклы эшләгәндә бары тик уртак билгә генә билгеләнә, максат буш халәттә булганда гына `EVFILT_USER` ачылдырыла.

### Топология эзләү һәм сәгать

- `MacTopo` `Topology`-ны гамәл итә, `hw.nperflevels` һәм `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` укый, нуль дәрәҗәсен performance ядросы дип билгели, калганнарын efficiency ядросы дип; шул ияртмә юк булганда `hw.logicalcpu`, `hw.ncpu` һәм `hw.physicalcpu`-га әйләнә.
- `pin_current` ядро төренә карап `QOS_CLASS_USER_INTERACTIVE` яки `QOS_CLASS_UTILITY` билгели, `thread_affinity_policy` аша кэш эчке якынлык билгесен яза; `pin_verify` эчке якынлык сәясәтен укый, ядро аңлауны ятмичә бу потokның хезмәт сыйфаты күрсәткечен куллана.
- `probe_page_byte` башта `hw.pagesize` укый, уңышсыз булса `hio_buf::page_byte()` ка кире кайта, аннары 4 КиБ; `probe_low_power` бары тик `HIO_LOW_POWER` укый, юк яки `0` булса `false`, парсинг уңышсыз булса шуңа күрә баш каратма башланмый.
- `profile_env` нигез бит, түбән энергия һәм башлангыч комбинациясен `ProfileEnv` итеп кура; macOS-та NUMA һәм cgroup юк, ике параметр ябык кала.
- `background_worker_init` турыдан-туры `hio_exec::BlockingCfg::with_worker_init` кә тапшырыла; `MacDriver` булдырганда шул ук примитив белән шундагы чылбырны интерактив класс итеп куя. Икесе дә `pthread_set_qos_class_np` белән шундагы чылбырны куя, уңышсыз булса бары тик мирасланган класс гына саклана.
- `MacClock` `Clock`-ны гамәл итә, `now_ns` һәм `mono_now_ns` икесе дә `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` укый. Бу сәгать commpage тарафыннан бирелә, үлчәү систем чакыруына керми һәм процесс тормыш циклында монотонлыкны саклый.
- `platform` модуле бары тик macOS төзелешендә генә бар, `IS_NATIVE` һәрвакыт дөрес.

### Аппарат адаптациясе дәрәҗәләре

- Бит зурлыгы `hw.pagesize` буенча, `io_align` `max(4 КиБ, page_byte)` ала; Apple Silicon ның 16 КиБ битләр шулай ук туры I/O буферлар һәм алдан бүлендәрү аралыкларын чикли.
- Вакыйга циклы табики рәвештә чакыручының төгәл көтүен саклый; `new_with_tick` аша нуль булмаган такт тапшырылса, чикле вакыт шул тактқа югарыга тигезләнә, нуль вакыт бары тик бер блоксыз скан гына ясый.
- P/E җыелмалары `hw.perflevel*` буенча аермала, юк булса барысы да җитезлек җыелмасы итеп санала; вакыйга циклы интерактив класс ала, тоткарланучы чылбырлар утилити классы куя ала, куярга уңышсыз булса да бу имин, җыелмага бәйләнгән чылбырләр үз җыелма классын саклый.
- Түбән энергия башлаучы тарафыннан `HIO_LOW_POWER` белән белдерелә (буш булмаган һәм `0` булмаган очракта ачыла); куелгач рантайм `Interrupt` ны мәҗбүри итә һәм NAPI яба, macOS артыкчасы батарея халәтен үзе чыгармый.

### Гомуми сокетлар һәм буферлар

`net` функциесе ачылырга тиеш.

- `UnboundSock` әле бер циклгә таалымалмаган дескрипторны каплый, `AsRawFd` һәм `AsFd`-ны гамәл итә, `domain`, `sock_type` аша протокол гаиләсен һәм төрен карый ала, ядролар аша кыйммәт буенча күчә ала.
- `MacSock` — цикл тарафыннан кабул ителгән сокет, `raw_fd`, `domain`, `sock_type` һәм `AsRawFd` бирә. Бу төр потokлар аша кичә алмый, деконструкторда әзерлек слотын кайтара.
- `MacBufPool` һәм `MacManagedBuf` тәалыгъли `hio_buf::ManagedBufPool` һәм `ManagedBuf` тип алиаслары, башка артыкчалар белән бер тормышны кулланалар. Пул `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` һәм `mapped_byte_cnt` тәкъдим итә; буферлар `len`, `cap`, `is_empty`, `class`, `as_slice` тәкъдим итәләр, шулай ук `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` һәм `SetLen` тормышын гарталар.
- `MacDriver` `NetDriver` implementatsiya, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` häm default `sock_drop` bärä. Yangı deskriptorlar tögäl blocklazmağan, `FD_CLOEXEC` häm `SO_NOSIGPIPE` bülgälänä, `SockCfg` buyenü belän adres qabul itü, `TCP_NODELAY`, iberü alu bufferlarnı häm `IPV6_V6ONLY` qullanä.
- Адрес кодлау `sin_len` яки `sin6_len` яза; декодлауда башта озынлык адрес гаиләсен һәм тиешле вариантны каплый ала торганга тикшерелә, аннан соң кырлар укыла.

### TCP транспорт һәм файл җибәрү

- `tcp` функциесе ачылгач, `MacDriver` `TcpDriver`-ны гамәл итә: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown`.
- `tcp_connect_with` башта `connectx` чакыра һәм беренче пакетны SYN белән җибәрә; ядро бу чакыруны баш тартканның гади `connect` һәм җибәрүгә әйләнә. Асинхрон бәйләү тамамлангач `SO_ERROR` аша уңыш һәм баш тарту аерыла.
- Векторлы җибәрү/алу `readv` һәм `writev` куллана; 16 `iovec`-ка кадәр стаканда, аннан артык җыентта күчә һәм `IOV_MAX` чикләре белән чикләнә. `tcp_send_zc` Darwin-та нуль-копия юлы юк, `tcp_send` белән бер үк.
- `tcp_recv_managed` әзерлек вакыйгасындагы байт күрсәткечесен укый, кирәк булса `FIONREAD` һәм бер `MSG_PEEK` белән тикшерә, аннан соң күрсәткеч буенча минималь зурлыктагы пул блогыны эчә; күрсәткеч үткәндә пул блокын кайтара һәм тагын уйкый.
- `fs` һәм `tcp` бер үк вакытта ачылгач, `MacDriver::send_file_fd` һәм `SendFileDriver::send_file_raw` файл аралыкларын `sendfile` белән күчерә. Ядро `EAGAIN` яки сигнал бозу очракларында да алга күчерелгән байтлар санын яза, цикл шул буенча офстны алга сөрә; нуль озынлыклы таләп чакыру алдыннан турыдан-туры кире кайта, агым сокетлары `InvalidInput` бирә.

### UDP пакет гамәлләре һәм ECN

`udp` функциесе ачылырга тиеш.

- `MacDriver` `UdpDriver`-ны гамәл итә, синхрон конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон бер пакет һәм пакет җибәрү/алу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) һәм блоклamı тиз юл (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) кертә.
- Бер партлау чиге 64 пакет. `recvmsg_x` һәм `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` аша беренче кулланудә парсинләнә һәм процесс буенча кэшләнә; символ юк яки `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` кире кайтса, пакет-бүреп `recvmsg` һәм `sendmsg` ка кире кайта. Тикшерү төзелешендә `HIO_MAC_UDP_NO_MSG_X` куярга кире кайту юлын мәҗбүри итә ала, үзгәрүчән процесс буенча бер тапкыр укыла.
- `udp_send_connected` һәм `try_send_connected` тоташкан сокетларда максат адресны атларалар, XNU ның ачык адресны `EISCONN` белән кире кагудан саклыйлар.
- `MsghdrX` XNU-ның `struct msghdr_x` буенча аерыла, компиляция вакытындагы тикшерү гомуми `msghdr`-ның һәр кыр офстын һәм гомуми зурлыгы, тигезләүен шул структурага бәйли.
- Алучы `IP_RECVTOS` яки `IPV6_RECVTCLASS` аша пакет-пакет трафик классын укый, түбән ике битне ECN код ноктасы итеп ала; `set_tos_ecn` `IP_TOS` һәм `IPV6_TCLASS`-ка айырап яза.
- Бәйле сокетның пакет җибәрүе башта `getpeername` аша каршы тарафны укый һәм пакет-пакет чагыштыра, туры килмәгәндә `EISCONN` хәбәр итә, `sendmsg_x`-ның бәйләү тиз юлында максат адресын тынлы игъамасыз калдыруыннан саклый.
- `set_gro` соравны кабул итә, ләкин берләштерүне башкара; `gso_max_seg` 1 кайтара; `udp_send_gso` һәр кисемне бәйсез датаграмма итеп пакет чакыруына тапшыра.

### Unix домены сокетлары

`uds` функциесе ачылырга тиеш.

- `MacDriver` `UdsDriver`-ны гамәл итә, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` бирә.
- Юл буш булмаган файл системасы юлы булырга тиеш: башында NUL булган абстракт исемнәр баш тартыла, эчке NUL һәм юл белән ахыргы NUL `sun_path`-ка сыймаган озынлыклар да хата бирә; кодлауда `sun_len` яза, озынлык адрес гаиләсен, юлны һәм ахыргы NUL-ны каплый.
- `uds_bind` `EADDRINUSE` очраганда беренче датаграмма зонды белән шул юлга бәйли: бары тик тагын сокет файлы булып калган һәм `ECONNREFUSED` кайтарган иске кертмәләр атылып яңадан тырыша, актив тыңлаучылар, гади файллар, каталоглар һәм символ ялсымнар үз урынында кала.

### Тыңлау кулларының очыкырылган аерылма

- Каталог тыңлау һәм тоташтыру тыңлау куллары цикл халәте бәйләнгәндә ысуланганда, слот һәм дескриптор чылбыр-җирле очыкыру тәртибенә тапшырыла, икенче `submit_wait` циклында ябыла; дескриптор `EV_DELETE` тәмамланарга кадәр ачык кала, шул ук дескриптор символын яңа тыңлау өчен каешлаудан саклый.
- Сокет аерылма тәртибе буш булганда зәгыйфь референс төше һәм ия тикшерү үтәлми, буш цикллар шул өлеш чыгымын түләми.

### Файл гамәлләре һәм диск пулы

`fs` функциесе ачылырга тиеш.

- `MacFile` `raw_fd`, `AsRawFd` һәм `Debug` бирә. Дескриптор `Rc<OwnedFd>` белән саклана, юлдагы гамәлләр үз клоннарын тоталар, future бирелгәннән һәм кул ташлангачта тагын соңгы тотучы ябар.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` аша кирәк булганда башлана. `submit` `FsFuture` кире кайта, `submit_batch` кертем тәртибендә рәтләнгән `Vec<FsFuture<R>>` кире кайта, аларның чыкышлары `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` һәм `worker_qos` күзәтү өчен кулланыла.
- `FsOp` `nop`, `callback` һәм чакыручы тарафыннан дескрипторлар һәм буферлар яшәвен тәэмин итә торган хәтәр конструкторлар `read_at`, `write_at` бирә. future алдан атылганда әйләнә слоты бирелгән билгесе аша кыскартыла, ташланган йөк слот янында тота, ядро потогы тамамланган вакыйгаларны бушартканда җибәрелә.
- Ядро һәм эш потоклары арасында ике 256-слотлы бер-җитештерүче-бер-кулланучы әйләнә, ике индекслар һәрберсе 128-байтлы кэш сызыгына урнашкан; эш потогы уйкуга керү алдында һәм ядро потогы тавыш язу алдында `SeqCst` чигәсез гамәл башкара, ARM64-та саклау һәм укыу тәртибе үзгәрүе аша уяту югалтудан саклый. Эш потогы гамәл panic ын тотып хата тамамлауны чыгара, әйләнә слоты мәңге югалмавын тәэмин итә.
- `MacDriver` `FsDriver` тормышын гартый: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, табики `file_drop`, шулай ук `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-да `O_DIRECT` юк, `Cap::direct_io` чын, ачканда `F_NOCACHE` белән шул дескрипторның берләшкән буфер кэшен яба, шул тәкъдимне кире кагуча ачылма уңышсыз; `no_cache` бары тик ихтыярлы рәвештә кэшне яба. Гади уку һәм язылу тиешенчә `pread` һәм `pwrite` белән эш чылбырына тапшырыла, бер тапкыр озынлыгы `i32::MAX` тән артмый; `O_APPEND` белән кул `write` ка күчерелә, чөнки XNU `pwrite` да өстәү мәгънәсен югалта.
- `file_sync`-ның `SyncMode::Data` һәм `SyncMode::Barrier` `F_BARRIERFSYNC` аша, `SyncMode::Full` `F_FULLFSYNC` аша бара; том тиешле командага ия түгел булса `fsync`-ка әйләнә. `fs_sync_dir` каталогны `O_DIRECTORY` белән ачып `F_FULLFSYNC` башкара.
- `file_alloc` алдынгы `[off, off + len)` аралыгын `io_align` буенча тышкыга тигезли, аннары `F_PREALLOCATE` һәм `F_PEOFPOSMODE` белән максат ахырына кадәр урындарый, башта өзлексезлекне сорый, уңышсыз булса өзлексезлекне алып кайта; тигезләү `i64::MAX` ны ашканда алдагы аралык сакланып диапазон тикшерүе белән башкарыла, алдыннан чик арткан тәкъдим бөтенсез кертем кире кайта, кире кайту юк.
- `F_NOCACHE` белән ачылган дескрипторлар берләшкән кэш аша үтми, уку/язылу буферлары һәм файл аралыклары `io_align` чикләренә төшәр өчен булырга тиеш; буфер як `hio_buf::AlignedBuf` белән тәэмин ителә, `file_advise` `F_RDAHEAD` белән тәртипле алдан укыуны куя, `Advise::DontNeed` турыдан-туры кире кайта.

### macOS булмаган кросс-төзелеш

macOS түгел максатларда драйвер, торма һәм файл модульләре компиляция ителми, `platform` модуле дә юк, crate бары тик буш тамга модулен саклый. Югары эш урыны шул рәвештә Linux, Windows һ.б. мохитләрдә платформалар аша компиляция һәм тикшерүне тәмамлый ала.
