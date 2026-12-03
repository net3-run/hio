# hio_mac

macOS backend за hio runtime, директно заснован на `kqueue` `kevent64` интерфејсу, обезбеђује петљи извршавања на једном језгру управљање топологијом и квалитетом сервиса, међу-нитковско буђење, кеш спремности сокета, TCP, UDP, Unix домен сокете и по захтеву покретани базен датотека.

На macOS-у не постоји `eventfd`, нити се на сокете може упути асинхроно слање. `hio_mac` носи петљу преко једног `kqueue` дескриптора; слање, берба и буђење конвергирају на исти пут; обичне датотеке не могу их да покрене `kqueue`, па се препуштају радној нитки базена датотека која се покреће по захтеву.

## Кључне карактеристике

- Циклус догађаја са једним дескриптором: сабмија, реколт и будиње деле исти `kqueue`; измене се у пакетима по 128 предају кернелу уз читање `EV_ERROR` одговора, а горња граница за пакет догађаја је исто 128.
- Покрећење ивицом: при првом усвајању привремено се чувају `EVFILT_READ` и `EVFILT_WRITE` (`EV_CLEAR`), затим се шаљу групно у наредном `submit_wait` кругу; у стабилном стању слање и примање више не шаљу промене. Омотач рукочице дели `hio_reactor::Sock` из мотора, директно повезан на `Rc<SockReady>` једнојезгрови кеш, топл пут је без закључавања. После успешног слања директно пише `set_registered(true)` на основу потрошеног префикса, више не декодује `udata` нити тражи у табели; претражна ознака упарених филтера не зависи од дужине промене; потрошени префикс се помера курсором `change_head`, реп се више не помера. Када се префикс прекине у средишту упаривања, пар остаје у чекању и одузима се само потрошен број; ослобађање сокета само ставља маркер за гроб на његове промене и уклања одговарајућу ставку у чекању, реп се сбија једним потезом при наредном слању, без преуредивања преосталих индекса по сваком сокету.
- Партиционо одложено ослобађање: када се дескриптор који се користи у петљи затвори, ставки за ослобађање се групишу по припадајућој петљи и упишу у реду; сваки круг повлачи само групу своје петље, ставки за ослобађање из других петљи не учествују у претраживању, а групе изгубљених петљи се ослобађају на овој нитки пре завршетка у језгру.
- Адаптивна основна страница и поравнање: batch бафер `getattrlistbulk` заокружује се нагоре према `hio_buf::page_byte()`; информације о запремини се повлаче на основну страницу када `statfs` не извести величину блока; интервал `F_PREALLOCATE` заокружује се напоље према `hio_buf::io_align()` (основна страница не мања од 4 KiB), више се 4 KiB не третира као величина странице за Apple Silicon.
- Међунаредно будиње: `MacWake` држи заједничку заставицу буђења и регистрован `EVFILT_USER`; када циљни циклус ради, мења се само заставица; само када циљ спава или је на прагу спавања, `NOTE_TRIGGER` улази у кернел.
- Пласман квалитета сервиса: `MacTopo` анализира перформанс језра и ефикасна језра из `hw.perflevel*`, при пласману поставља QoS класу за `pthread` и додаје Mach кеш афинитет подсказе; петља догађаја узима `QOS_CLASS_USER_INTERACTIVE`, блокирајуће радне нитке могу преко `background_worker_init` да узму `QOS_CLASS_UTILITY`, ако јеZero одбије, чува се само наследжена класа; категорију радника disk pool сам одређује `hio_fsblock`.
- Опционални диск базен: `hio_fsblock::FsPool` се покреће при првој операцији на датотеци, радне нитке остану на перформанс језрима са `QOS_CLASS_USER_INITIATED`, избегавајући да синхрон прориви плате кашњење међугрупног буђења; језгро и радне нитке комуницирају кроз два 128-бајтна поравнана прстена са једним продуцентом и једним потрошачем; слотови прстена су ограничени на једну линију кеша (`FsOp` ≤ 48 бајтова, `SubJob` и `DoneJob` ≤ 64 бајта), празни `OpenPath` и `IovSet` кутије се враћају у базен за поновну употребу.
- Sinhrona dekonstrukcija: `Drop` za `MacFile` i `MacSock` direktno oslobađa deskriptore i registracije spremnosti putem podrazumevanih `file_drop` / `sock_drop` na niti koja poziva, bez alociranja zadataka i bez zavisnosti od rada petlje.
- Ортогонални фиче резови: `net`, `tcp`, `udp`, `uds`, `fs` су сваки засебно гатицирани; одговарајући примитиви се увукују по потреби.

## Гатицање фича

| Naziv funkcionalnosti | Uključuje i | Nove mogućnosti                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Подразумевана празна карактеристика | нема       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | нема       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` заједничка табела спремности                    |
| `tcp`      | `net`    | Implementacija `TcpDriver`, uspostavljanje veze preko `connectx`, vektorski slanje/prijem, upravljeni prijem na osnovu uputstava iz `kevent64_s::data`                    |
| `udp`      | `net`    | Implementacija `UdpDriver`, grupisani slanje/prijem od 64 paketa, ECN slanje/prijem, validacija odredišta povezanih soketova                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomsko prosleđivanje više ručki preko `SCM_RIGHTS`)                                    |
| `fs`       | нема       | `MacFile`, `hio_fsblock` `FsOp`/`FsPool`, комплетне асинхроне датотеке и `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Nema     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cevi) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Nema     | `ShmDriver` i `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Nema     | `ProcSpawnDriver` (nasleđivanje bele liste putem `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Nema     | `TtyDriver` i `MacRawGuard`                                                                         |
| `signal`   | Nema     | `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Када се истовремено активирају `fs` и `tcp`, `MacDriver` додатно имплементира `SendFileDriver`, који преко Darwin `sendfile` слање датотеоке опсеге у сокет.

## Распоред датотека

- `src/lib.rs`: организација модула, гатицање фича и јавни извози на корену crate-а.
- `src/tune.rs`: платформски независна чиста изведба: мапирање QoS класа, заокруживање чекања на тик, заокруживање интервала `io_align` и резервуарска проvera, може се unit-тестирати на не-Darwin домаћину.
- `src/topo.rs`: `MacTopo` анализа топологије и пласман QoS, основна страница и провера ниског нивоа батерије, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: заједничка заставица буђења и `EVFILT_USER` имплементација будиња `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` и `kevent64` петља догађаја, заједничко стање спремности `ReactorInner`; листа у чекању користи курсор `change_head` и маркере за гроб да елиминише померање по сваком сокету, помоћно празњење регистрације поново користи `hio_posix::aux`.
- `src/watch.rs`: имплементација `WatchDriver` за праћење директорија, излаз процеса и сирових дескрипора; табела слотова поново користи `hio_slab::GenSlab`, token праћења чува високе битове watch ознаке.
- `src/net.rs`: имплементација `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, као и прослеђивање `NetDriver` / `NetStdDriver` на заједнички мотор.
- `src/tcp.rs`: прослеђивање `TcpDriver`, `connectx` повезивање, `sendfile` и `writev` распрено слање `StreamVecHost`.
- `src/udp.rs`: прослеђивање `UdpDriver` и `recvmsg_x`/`sendmsg_x` групна обрада `UdpBatchHost` и повлачење по пакету.
- `src/uds.rs`: прослеђивање `UdsDriver`; Unix домен адресе, везивање и чишћење застарелих путања обезбеђује заједнички мотор и `hio_posix::uds`.
- `src/fs.rs`: непрозирана `MacFile` рукочица, везивање `FsBlockHost`, прослеђивање `FsDriver` и `SendFileDriver`; `file_alloc` заокружује интервал на `io_align` пре него што се преда диск базену, диск базен и опште операције на датотекама долазе из `hio_fsblock`, POSIX помоћ за датотеке долази из `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` групно скенирање и читање информација о запремини; batch бафер заокружује се на основну страницу.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` снимак mape монтирања и спојавање разлике (поновна употреба `hio_trait::diff_mount_li`, промена остатака и укупног капацитета се не рачуна као поновно монтирање); слотови рукочица поново користе `hio_slab::GenSlab`, када недостаје величина блока запремине, повлачи се на `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: демонстрација међунаредног будиња, помоћног исцртавања, привремене сабмије и рекулације слободног.

## Користење и интерфејси

Следећи комплетан покретан пример одговара `examples/wake_cancel.rs`:

```rust
/// Међу-нитковско буђење, помоћно празњење и слање у чекању на једној macOS петљи догађаја.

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

  /// Дужина за коју демо дозвољава продуценту да ради.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Интервал између два буђења продуцента.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Кратко горње ограничење чекања за завршетак демоа.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Број ставки које продуцент убацује при сваком буђењу.
  const ITEM_CNT: usize = 3;

  /// Извори помоћног празњења које петља празни пре и после сваког чекања.
  struct DrainHook {
    /// Број ставки које је продуцент убацио али петља још није отпустила.
    pending: Arc<AtomicUsize>,
    /// Број ставки које ова хук ослобађа током живота петље.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Покрените демонстрацију.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // На macOS-у се не може фиксирати ID нитке, при пласману се уместо тога захтева QoS класа изабраног језгра,
    // и поред ње додаје Mach кеш афинитет подсказ.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Петља држи само слабу референцу, извор сам управља сопственим животним циклусом.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Обична оперативни системска нитка не држи петљу, зато повећава само бројач буђења,
    // и убацује рад за помоћно празњење.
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
    // Буђење које стигне пре него што петља се ресетује на мировање, учиниће наредни круг
    // не-блокерирајућим скенирањем без догађаја у језгру, зато продуцент континуисано буди, док се заиста не сабере један догађај буђења.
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

    // Основна градња не чува никакве промене у језгру, зато испуста не предаје ништа.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ограничено чекање се враћа када тајмер истекне, чак и ако није завршено.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Пуштање мировања ослобађа бафере које је оставило испуштање пробоја.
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

### Основни драйвер и међунаредно будиње

- `MacPlatform` имплементира `Platform`, `probe_topo` враћа `MacTopo`, `new_driver` прави везано за тренутну нитку `Rc<MacDriver>` и преносиви `MacWake` између нитки, и покушава да постави тренутну нитку на `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` је еквивалентно употребљив; `new_with_tick` директно прима чекајући тик.
- `MacDriver` имплементира `IoDriver`, обезбеђује `flush_submit`, `submit_wait`, `reclaim_idle` и `local_wake`. `submit_wait(None)` чека до завршетка, буђења или сигнала, `Some(d)` ограничава дужину чекања; након инсталирања тика, не-ноло чекање се заокружује нагоре на тај тик, неиснталн тик или нуло чекање остаје оригинална дужина, тајмауто већи од `i32::MAX` секунди се сече.
- `MacDriver` има и `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` и `register_aux_drain`. Када се укључи `net`, обезбеђује `ready_live_cnt`, `ready_seg_cnt`; када се укључи `fs`, обезбеђује `fs_pool_started` и `fs_pool`.
- `AuxDrain::drain` враћа број обрађених ставки у овој рунди. `submit_wait` пре спавања и после повратка по једном исцртава регистроване изворе, тако да ставке које језгро утери не морају чекати тајмер, док ставке које друге нити утери стигају уз будиње.
- `MacWake` имплементира `RemoteWake`; `wake` се може позвати из било које нити. После затварања ручке позив постаје noop; када циљни циклус ради, поставља се само заједничка заставица; `EVFILT_USER` се тригурира само када је циљ слободан.

### Детекција топологије и сат

- `MacTopo` имплементира `Topology`, чита `hw.nperflevels` као и `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; ниво нула се означава као перформансно језгро, остали као ефикасна. Уколико дрво не постоји, fallback на `hw.logicalcpu`, `hw.ncpu` и `hw.physicalcpu`.
- `pin_current` поставља `QOS_CLASS_USER_INTERACTIVE` или `QOS_CLASS_UTILITY` према типу језгра и уписује хинт за афинитет кеша кроз `thread_affinity_policy`; `pin_verify` чита повратно афинитетну политику, а када кернел не подржава упит, користи се квалитет-сервис хинт текуће нити.
- `probe_page_byte` прво чита `hw.pagesize`, на неуспех се повлачи на `hio_buf::page_byte()`, затим на 4 KiB; `probe_low_power` чита само `HIO_LOW_POWER`, недостатак или `0` значи `false`, неће погрешно укључити брзо скенирање због неуспеха провере.
- `profile_env` комбинује основну страницу, ниски ниво батерије и пресету у `ProfileEnv`; на macOS-у нема NUMA ни cgroup, ове две ствари остају искључене.
- `background_worker_init` се може директно проследити `hio_exec::BlockingCfg::with_worker_init`; при стварању `MacDriver`-а исти примитив поставља тренутну нитку на интерактивну класу. Оба користе `pthread_set_qos_class_np` за постављање тренутне нитке, неуспех само чува наследну класу.
- `MacClock` имплементира `Clock`; `now_ns` и `mono_now_ns` читају `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Овај сат пружа commpage; мерење не улази у системски позив и остаје монотон током животног века процеса.
- Модул `platform` постоји само у macOS грађама; `IS_NATIVE` је увек истино.

### Апарата адаптивни ниво

- Величина странице се узима из `hw.pagesize`, `io_align` узима `max(4 KiB, page_byte)`; 16 KiB странице на Apple Silicon-у тако ограничавају и директан I/O бафер и преалокативни интервал.
- Петља догађаја подразумевано чува тачно чекање позиваоца; када `new_with_tick` пренесе не-ноло тик, ограничено тајмауто се заокружује нагоре на тај тик, нуло тајмауто и даље ради само једно не-блокерирајуће скенирање.
- P/E језра се одређују из `hw.perflevel*`, када не постоје, свa се повлаче на перформанс језро; петља догађаја узима интерактивну класу, блокирајуће нитке могу инсталирати утилитарну класу, постављање може сигурно неуспети током извршавања, нитке које већ имају везу за језро чувају своју језру класу.
- Ниски ниво батерије проглашава позиваоц преко `HIO_LOW_POWER` (не-празно и не `0` значи укључено); када је постављено, runtime форсира `Interrupt` и искључује NAPI, macOS backend не сам претпоставља стање батерије.

### Генерички сокети и буфери

Потребно је активирати `net` фичу.

- `UnboundSock` упакује дескриптор који још није припада некому циклусу; имплементира `AsRawFd` и `AsFd`; породица протокола и тип се гледају кроз `domain` и `sock_type`; преноси се по вредности између језгара.
- `MacSock` је сокет који је циклус прихватио; пружа `raw_fd`, `domain`, `sock_type` и `AsRawFd`. Овај тип не прелазиме нити; при деструкцији враћа слот спремности.
- `MacBufPool` и `MacManagedBuf` су типске алијасе за `hio_buf::ManagedBufPool` и `ManagedBuf`, деле исту имплементацију са другим backend-има. Базен обезбеђује `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; бафер обезбеђује `len`, `cap`, `is_empty`, `class`, `as_slice`, и имплементира `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` и `SetLen`.
- `MacDriver` implementira `NetDriver`, obezbeđujući `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` i podrazumevani `sock_drop`. Novi deskriptori se ujednačeno postavljaju u neneblokirajući režim, `FD_CLOEXEC` i `SO_NOSIGPIPE`, a prema `SockCfg` primenjuje se ponovna upotreba adrese, `TCP_NODELAY`, bufferi za slanje i primanje te `IPV6_V6ONLY`.
- Кодирање адресе уписује `sin_len` или `sin6_len`; при декодирању се прво проверава да дужина покрива породицу адресе и одговарајућу варијанту, па се читају поља.

### TCP трансфер и слање датотека

- Након активирања `tcp` фиче, `MacDriver` имплементира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_connect_with` преферира `connectx` и слање првог пакета уз SYN; када кернел одбије позив, враћа се на обичан `connect` са сланим. Након асинхрног успостављања везе, `SO_ERROR` разликује успех од одбијања.
- Векторско слање/примање користи `readv` и `writev`; до 16 `iovec` стављају се на стек, више се преместе на хип и ограничени су `IOV_MAX`. `tcp_send_zc` нема zero-copy пут у Darwin-у, идентичан је `tcp_send`.
- `tcp_recv_managed` чита хинт о броју бајта који носи догађај спремности; по потреби проверава `FIONREAD` и једним `MSG_PEEK`, па позајмљује минимални блок из базена према хинту; када хинт промаши, блок се враћа и поново се спава.
- Када су истовремено укључени `fs` и `tcp`, `MacDriver::send_file_fd` и `SendFileDriver::send_file_raw` користе `sendfile` за преношење интервала датотеке. Језгро и на `EAGAIN` или прекиду сигнала напише већ померене бајтове, петља на основу тога помера помакнуће; захтев нуле дужине се директно враћа пре позива, не-стрим сокет пријављује `InvalidInput`.

### UDP пакетна обрада и ECN

Потребно је активирати `udp` фичу.

- `MacDriver` имплементира `UdpDriver`, укључује синхрону конфигурацију (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрону по-пакетну и пакетну слање/примање (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокирајући брзи пут (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Горње ограничење за једну групу је 64 датаграма. `recvmsg_x` и `sendmsg_x` се решавају преко `dlsym(RTLD_DEFAULT, ...)` при првој употреби и кеширају по процесу; када симбол не постоји или се врати `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, повлаче се по пакету на `recvmsg` и `sendmsg`. Девелоперска градња поставља `HIO_MAC_UDP_NO_MSG_X` да форсира повлачење, променљива се чита једном по процесу.
- `udp_send_connected` и `try_send_connected` на повезаном сокету изостављају одредну адресу, избегавајући да XNU одбије експлицитну адресу са `EISCONN`.
- `MsghdrX` је декларисана према XNU `struct msghdr_x`; компилерски асерти пине сваки офсет поља јавног `msghdr` као и укупну димензију и поравнање на ту структуру.
- Примар чита категорију тока по пакету преко `IP_RECVTOS` или `IPV6_RECVTCLASS`, узимајући два најнижа бита као ECN код-тачку; `set_tos_ecn` уписује у `IP_TOS` и `IPV6_TCLASS` одвојено.
- Пакетно слање за конектоване сокете прво `getpeername`-ом чита даљину и по-пакетно поредјује; при неусклађености извештава `EISCONN`, избегавајући да `sendmsg_x` на брзом конектном путу ћутке игнорише дестинацију.
- `set_gro` прихвата захтев али не извршава спајање; `gso_max_seg` враћа 1; `udp_send_gso` предаје сваки сегмент као независни датаграм пакетном позиву.

### Unix доменски сокети

Потребно је активирати `uds` фичу.

- `MacDriver` имплементира `UdsDriver`, пружа `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Пут мора бити непразан пут у системат датотека: апстрактна имена са NUL првим бајтом се одбацују; унутрашњи NUL и пут који заједно са завршним NUL не стаје у дужину `sun_path` такође дају грешку; при кодирању се уписује `sun_len`, дужина покрива породицу адресе, пут и завршни NUL.
- Када `uds_bind` наиђе на `EADDRINUSE`, прво се датаграм-пробама конектује тај пут: само застарели унос који је и даље сокет-датотека и враћа `ECONNREFUSED` се брише и покушава поново; активни лиснери, обичне датотеке, директоријуми и симболичке везе остају непометнути.

### Одложено ослобађање рукочица слушатеља

- Ручења за праћење директорија и праћење монтирања се разграђују када је стање петље позајмљено, слот и дескрипор се предају локалном одложеном реду нитке, наредни круг `submit_wait` затвара; дескрипор остаје отворен док `EV_DELETE` не заврши, избегавајући да се уклони поновна употреба истог дескрипорног симбола за ново праћење.
- Када је ред за ослобађање сокета празан, препушта се снижавање слабе референце и упоређивање власника, празни кругови више не плате део тог трошка.

### Датотеочне операције и диск бавен

Потребно је активирати `fs` фичу.

- `MacFile` пружа `raw_fd`, `AsRawFd` и `Debug`. Дескриптор се чува као `Rc<OwnedFd>`; операције у току држе сопствену клину; када се future откаже и ручка одбаци, ипак последњи држилац затвара.
- `hio_fsblock::FsPool` покреће `MacDriver::fs_pool` по захтеву. `submit` враћа `FsFuture`, `submit_batch` враћа `Vec<FsFuture<R>>` распоређено по редоследу улаза, излази су сви `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` и `worker_qos` се користе за посматрање.
- `FsOp` пружа `nop`, `callback` и небезбедне конструкторе `read_at`, `write_at` који захтевају да позивајући обезбеди преживљавање дескриптора и буфера. Ако се future раније одбаци, кратки пут се узима кроз заставицу откакања слота прстена; напуштено оптеретење стаја до слота, а језгро га ослобађа при исцртавању завршних догађаја.
- Између језгра и радних нити су два прстена са 256 слотова (SPSC); оба индекса заузимају по једну кеш-линију од 128 бајта. Пре спавања радне нити и пре куцања на џингл језгра, извршава се `SeqCst` баријера, избегавајући изгуби будиња од реордерирања уписа и читања на ARM64. Радна нит захвата panic операције и објављује грешку-завршетак, избегавајући трајан губитак слота прстена.
- `MacDriver` имплементира `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, подразумевani `file_drop`, као и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- На Darwin-у не постоји `O_DIRECT`, `Cap::direct_io` је истина, при отварању се `F_NOCACHE` искључује унификат кеш каширање за тај дескрипор, одбијање тог сугерија чини отварање неуспешним; `no_cache` само покушава да искључи кеш. Обично читање и писање се појединачно предају радном нитку преко `pread` и `pwrite`, једном дужина не прелази `i32::MAX`; ручеца са `O_APPEND` користи `write` пошто XNU одбацује семантику додавања на `pwrite`.
- Код `file_sync`, `SyncMode::Data` и `SyncMode::Barrier` иду кроз `F_BARRIERFSYNC`, `SyncMode::Full` кроз `F_FULLFSYNC`; када волумен не подржава одговарајућу команду, fallback на `fsync`. `fs_sync_dir` отвара директоријум са `O_DIRECTORY` и извршава `F_FULLFSYNC`.
- `file_alloc` прво заокружује `[off, off + len)` на `io_align` напоље, затим користи `F_PREALLOCATE` и `F_PEOFPOSMODE` да резервише до краја циља, прво захтева континуитет, на неуспех уклања континуитет и поново покушава; заокруживање које прелази `i64::MAX` чува оригинални интервал за одлуку провере опсега, захтев који је првобитно ван граница враћа невалидан улаз, не обавезује.
- Дескрипори отворени преко `F_NOCACHE` не пролазе кроз унификат кеш, бафери читања/писања и интервали датотеке треба да буду на `io_align` границама; страна бафера је обезбеђена са `hio_buf::AlignedBuf`, `file_advise` користи `F_RDAHEAD` за наредно пречекање, `Advise::DontNeed` се директно враћа.

### Крос-компајл без macOS-а

На не-macOS циљевима не граде се driver, мрежа и датотеки модул, `platform` модул не постоји, crate чува само празни коренски модул. Горњи workspace тако може завршити крос-платформско грађење и проверу на Linux, Windows и другим окружењима.
