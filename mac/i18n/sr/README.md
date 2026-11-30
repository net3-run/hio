[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS backend za hio runtime, direktno implementiran na interfejsu `kevent64` biblioteke `kqueue`, koji jednoj izvodnoj petlji sa jednim jezgrom obezbeđuje upravljanje topologijom i kvalitetom usluge, buđenje između niti, keš spremnosti soketa, TCP, UDP, Unix domenske sokete i file pool koji se pokreće po zahtevu.

macOS nema `eventfd` i ne podržava asinhronu submisiju na soketima. `hio_mac` nosi petlju na jednom `kqueue` deskriptoru; submisija, berba i buđenje konvergiraju u isti put; redovni fajlovi ne mogu da ih `kqueue` vođi, pa se prepustaju niti file poola koji se pokreće po zahtevu.

## Кључне карактеристике

- Циклус догађаја са једним дескриптором: сабмија, реколт и будиње деле исти `kqueue`; измене се у пакетима по 128 предају кернелу уз читање `EV_ERROR` одговора, а горња граница за пакет догађаја је исто 128.
- Spremnost na ivici: prvo usvajanje privremeno čuva `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), koji se sledećom rundom `submit_wait` šalju u batch za registraciju; u stabilnom stanju slanje i primanje više ne podnose izmene; svaki socket direktno je povezan sa `Rc<SockReady>` kešom za jedno jezgro, topla staza je bez zaključavanja.
- Међунаредно будиње: `MacWake` држи заједничку заставицу буђења и регистрован `EVFILT_USER`; када циљни циклус ради, мења се само заставица; само када циљ спава или је на прагу спавања, `NOTE_TRIGGER` улази у кернел.
- Пласмирање квалитета сервиса: `MacTopo` парсира перформансна и ефикасна језгра из `hw.perflevel*`; при пласмирању поставља `pthread` класу квалитета сервиса и додаје Mach хинт за афинитет кеша.
- Opcioni disk pool: `FsPool` se pokreće pri prvoj operaciji na fajlu, radne niti borave na performansnim jezgrama sa oznakom `QOS_CLASS_USER_INITIATED`, izbegavajući latenciju buđenja između klastrera kod sinhronih naglica; jezgro i radna nit komuniciraju preko dva prstena s jednim proizvođačem i jednim korisnikom, poravnatih na 128 bajtova, sa mestima ograničenim na jednu keš liniju (`FsOp` ≤ 48 bajtova, `SubJob` i `DoneJob` ≤ 64 bajtova); neaktivni `OpenPath` i `IovSet` kontejneri se vraćaju u pool radi ponovne upotrebe.
- Sinhrona dekonstrukcija: `Drop` za `MacFile` i `MacSock` direktno oslobađa deskriptore i registracije spremnosti putem podrazumevanih `file_drop` / `sock_drop` na niti koja poziva, bez alociranja zadataka i bez zavisnosti od rada petlje.
- Ортогонални фиче резови: `net`, `tcp`, `udp`, `uds`, `fs` су сваки засебно гатицирани; одговарајући примитиви се увукују по потреби.

## Гатицање фича

| Naziv funkcionalnosti | Uključuje i | Nove mogućnosti                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Podrazumevana prazna funkcionalnost | Nema | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Nema     | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela spremnosti soketova                                |
| `tcp`      | `net`    | Implementacija `TcpDriver`, uspostavljanje veze preko `connectx`, vektorski slanje/prijem, upravljeni prijem na osnovu uputstava iz `kevent64_s::data`                    |
| `udp`      | `net`    | Implementacija `UdpDriver`, grupisani slanje/prijem od 64 paketa, ECN slanje/prijem, validacija odredišta povezanih soketova                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomsko prosleđivanje više ručki preko `SCM_RIGHTS`)                                    |
| `fs`       | Nema     | `MacFile`, `FsOp`, `FsPool`, kompletan asinhroni skup datotečnih operacija i `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Nema     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cevi) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Nema     | `ShmDriver` i `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Nema     | `ProcSpawnDriver` (nasleđivanje bele liste putem `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Nema     | `TtyDriver` i `MacRawGuard`                                                                         |
| `signal`   | Nema     | `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Када се истовремено активирају `fs` и `tcp`, `MacDriver` додатно имплементира `SendFileDriver`, који преко Darwin `sendfile` слање датотеоке опсеге у сокет.

## Распоред датотека

- `src/lib.rs`: организација модула, гатицање фича и јавни извози на корену crate-а.
- `src/error.rs`: `MacError` и конверзија у `io::Error`.
- `src/topo.rs`: парсирање топологије и пласмирање квалитета сервиса кроз `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: заједничка заставица буђења и `EVFILT_USER` имплементација будиња `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` и `kevent64` циклус догађаја.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодирање адреса сокета и чекање спремности.
- `src/tcp.rs`: `TcpDriver`, успостављање везе кроз `connectx`, векторско слање/примање, управљано примање пакета и `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, пакетна обрада `recvmsg_x`/`sendmsg_x` и по-пакетни fallback.
- `src/uds.rs`: `UdsDriver`, кодирање Unix доменских адреса и рекулација застарелих пута.
- `src/fs_pool.rs`: `FsPool`, SPSC прстен, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрација међунаредног будиња, помоћног исцртавања, привремене сабмије и рекулације слободног.

## Користење и интерфејси

Следећи комплетан покретан пример одговара `examples/wake_cancel.rs`:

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

### Основни драйвер и међунаредно будиње

- `MacPlatform` имплементира `Platform`; `probe_topo` враћа `MacTopo`; `new_driver` ствара `Rc<MacDriver>` везан за текућу нит и `MacWake` који се може пренети преко нити. `MacDriver::new` је еквивалентно доступан.
- `MacDriver` имплементира `IoDriver`, пружа `flush_submit`, `submit_wait`, `reclaim_idle` и `local_wake`. `submit_wait(None)` чека до завршетка, будиња или сигнала; `Some(d)` ограничава време чекања; истек преко `i32::MAX` секунди се сече.
- `MacDriver` има и `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` и `register_aux_drain`. Након активирања `net` долазе `ready_live_cnt`, `ready_seg_cnt`; након активирања `fs` долазе `fs_pool_started` и `fs_pool`.
- `AuxDrain::drain` враћа број обрађених ставки у овој рунди. `submit_wait` пре спавања и после повратка по једном исцртава регистроване изворе, тако да ставке које језгро утери не морају чекати тајмер, док ставке које друге нити утери стигају уз будиње.
- `MacWake` имплементира `RemoteWake`; `wake` се може позвати из било које нити. После затварања ручке позив постаје noop; када циљни циклус ради, поставља се само заједничка заставица; `EVFILT_USER` се тригурира само када је циљ слободан.

### Детекција топологије и сат

- `MacTopo` имплементира `Topology`, чита `hw.nperflevels` као и `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; ниво нула се означава као перформансно језгро, остали као ефикасна. Уколико дрво не постоји, fallback на `hw.logicalcpu`, `hw.ncpu` и `hw.physicalcpu`.
- `pin_current` поставља `QOS_CLASS_USER_INTERACTIVE` или `QOS_CLASS_UTILITY` према типу језгра и уписује хинт за афинитет кеша кроз `thread_affinity_policy`; `pin_verify` чита повратно афинитетну политику, а када кернел не подржава упит, користи се квалитет-сервис хинт текуће нити.
- `MacClock` имплементира `Clock`; `now_ns` и `mono_now_ns` читају `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Овај сат пружа commpage; мерење не улази у системски позив и остаје монотон током животног века процеса.
- Модул `platform` постоји само у macOS грађама; `IS_NATIVE` је увек истино.

### Генерички сокети и буфери

Потребно је активирати `net` фичу.

- `UnboundSock` упакује дескриптор који још није припада некому циклусу; имплементира `AsRawFd` и `AsFd`; породица протокола и тип се гледају кроз `domain` и `sock_type`; преноси се по вредности између језгара.
- `MacSock` је сокет који је циклус прихватио; пружа `raw_fd`, `domain`, `sock_type` и `AsRawFd`. Овај тип не прелазиме нити; при деструкцији враћа слот спремности.
- `MacBufPool` пружа `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `MacManagedBuf` пружа `len`, `cap`, `is_empty`, `class`, `as_slice` и имплементира `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` и `SetLen`.
- `MacDriver` implementira `NetDriver`, obezbeđujući `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` i podrazumevani `sock_drop`. Novi deskriptori se ujednačeno postavljaju u neneblokirajući režim, `FD_CLOEXEC` i `SO_NOSIGPIPE`, a prema `SockCfg` primenjuje se ponovna upotreba adrese, `TCP_NODELAY`, bufferi za slanje i primanje te `IPV6_V6ONLY`.
- Кодирање адресе уписује `sin_len` или `sin6_len`; при декодирању се прво проверава да дужина покрива породицу адресе и одговарајућу варијанту, па се читају поља.

### TCP трансфер и слање датотека

- Након активирања `tcp` фиче, `MacDriver` имплементира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_connect_with` преферира `connectx` и слање првог пакета уз SYN; када кернел одбије позив, враћа се на обичан `connect` са сланим. Након асинхрног успостављања везе, `SO_ERROR` разликује успех од одбијања.
- Векторско слање/примање користи `readv` и `writev`; до 16 `iovec` стављају се на стек, више се преместе на хип и ограничени су `IOV_MAX`. `tcp_send_zc` нема zero-copy пут у Darwin-у, идентичан је `tcp_send`.
- `tcp_recv_managed` чита хинт о броју бајта који носи догађај спремности; по потреби проверава `FIONREAD` и једним `MSG_PEEK`, па позајмљује минимални блок из базена према хинту; када хинт промаши, блок се враћа и поново се спава.
- Када су истовремено активни `fs` и `tcp`, `MacDriver::send_file_fd` и `SendFileDriver::send_file_raw` користе `sendfile` за премештање датотеочних опсега. Кернел при `EAGAIN` или прекиду сигналом такође пише број премештених бајта; циклус према томе помера офсет. Захтев нуле дужине директно се враћа пре позива.

### UDP пакетна обрада и ECN

Потребно је активирати `udp` фичу.

- `MacDriver` имплементира `UdpDriver`, укључује синхрону конфигурацију (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрону по-пакетну и пакетну слање/примање (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокирајући брзи пут (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Горња граница по пакета је 64 датаграма. `recvmsg_x` и `sendmsg_x` се резолвују преко `dlsym(RTLD_DEFAULT, ...)` при првом коришћењу и кеширају по процесу; када је симбол непознат или враћа `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, враћа се по-пакетно на `recvmsg` и `sendmsg`. Дигнустичка грађа са `HIO_MAC_UDP_NO_MSG_X` приморава fallback пут.
- `MsghdrX` је декларисана према XNU `struct msghdr_x`; компилерски асерти пине сваки офсет поља јавног `msghdr` као и укупну димензију и поравнање на ту структуру.
- Примар чита категорију тока по пакету преко `IP_RECVTOS` или `IPV6_RECVTCLASS`, узимајући два најнижа бита као ECN код-тачку; `set_tos_ecn` уписује у `IP_TOS` и `IPV6_TCLASS` одвојено.
- Пакетно слање за конектоване сокете прво `getpeername`-ом чита даљину и по-пакетно поредјује; при неусклађености извештава `EISCONN`, избегавајући да `sendmsg_x` на брзом конектном путу ћутке игнорише дестинацију.
- `set_gro` прихвата захтев али не извршава спајање; `gso_max_seg` враћа 1; `udp_send_gso` предаје сваки сегмент као независни датаграм пакетном позиву.

### Unix доменски сокети

Потребно је активирати `uds` фичу.

- `MacDriver` имплементира `UdsDriver`, пружа `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Пут мора бити непразан пут у системат датотека: апстрактна имена са NUL првим бајтом се одбацују; унутрашњи NUL и пут који заједно са завршним NUL не стаје у дужину `sun_path` такође дају грешку; при кодирању се уписује `sun_len`, дужина покрива породицу адресе, пут и завршни NUL.
- Када `uds_bind` наиђе на `EADDRINUSE`, прво се датаграм-пробама конектује тај пут: само застарели унос који је и даље сокет-датотека и враћа `ECONNREFUSED` се брише и покушава поново; активни лиснери, обичне датотеке, директоријуми и симболичке везе остају непометнути.

### Датотеочне операције и диск бавен

Потребно је активирати `fs` фичу.

- `MacFile` пружа `raw_fd`, `AsRawFd` и `Debug`. Дескриптор се чува као `Rc<OwnedFd>`; операције у току држе сопствену клину; када се future откаже и ручка одбаци, ипак последњи држилац затвара.
- `FsPool` се покреће по потреби кроз `MacDriver::fs_pool`. `submit` враћа `FsFuture`; `submit_batch` враћа `Vec<FsFuture<R>>` поређан по редоследу уноса, излаз је увек `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` и `worker_qos` служе за посматрање.
- `FsOp` пружа `nop`, `callback` и небезбедне конструкторе `read_at`, `write_at` који захтевају да позивајући обезбеди преживљавање дескриптора и буфера. Ако се future раније одбаци, кратки пут се узима кроз заставицу откакања слота прстена; напуштено оптеретење стаја до слота, а језгро га ослобађа при исцртавању завршних догађаја.
- Између језгра и радних нити су два прстена са 256 слотова (SPSC); оба индекса заузимају по једну кеш-линију од 128 бајта. Пре спавања радне нити и пре куцања на џингл језгра, извршава се `SeqCst` баријера, избегавајући изгуби будиња од реордерирања уписа и читања на ARM64. Радна нит захвата panic операције и објављује грешку-завршетак, избегавајући трајан губитак слота прстена.
- `MacDriver` implementira `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, podrazumevani `file_drop`, kao i `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin не posedује `O_DIRECT`; `direct_supported` враћа истино, при отварању се `F_NOCACHE`-ом искључује унифицирано кеширање за тај дескриптор — одбијање хинта би изазвало неуспех отварања; `no_cache` само покушава да искључи кеш. Обично читање/слање се деле радним нитима преко `pread` и `pwrite`, једна дужина не прелази `i32::MAX`; ручке са `O_APPEND` прелазе на `write`, јер XNU на `pwrite` одбацује апенд семантику.
- Код `file_sync`, `SyncMode::Data` и `SyncMode::Barrier` иду кроз `F_BARRIERFSYNC`, `SyncMode::Full` кроз `F_FULLFSYNC`; када волумен не подржава одговарајућу команду, fallback на `fsync`. `fs_sync_dir` отвара директоријум са `O_DIRECTORY` и извршава `F_FULLFSYNC`.
- `file_alloc` користи `F_PREALLOCATE` и `F_PEOFPOSMODE` за резервисање до циљног краја; прво се захтева континуитет, при неуспеху се уклања и покушава поново. `file_advise` користи `F_RDAHEAD` за укључивање/искључивање секвенцијалног пре-читања; `Advise::DontNeed` директно враћа.

### Крос-компајл без macOS-а

На не-macOS циљевима не компилују се модул драйвера, мреже и датотека; извози се само `MacError` и `From<MacError> for io::Error`, модул `platform` не постоји. Горњи воркспејст због тога може завршити крос-платформу компилацију и проверу у окружењима као Linux, Windows и сл.
