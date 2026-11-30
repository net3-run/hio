[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Осорбонаи macOS барои қароргоҳи hio, мустақиман асоси интерфейси `kevent64`-и `kqueue` иҷро шудааст, ба зарибаи иҷроиши якядроя идоракунии топологӣ ва сифати хизматрасонӣ, будоғизии байнихат, кэш-и тайёрӣи сокетҳо, TCP, UDP, сокетҳои домени Unix ва пули файлҳои бо талабот оғозшаванда пешниҳод мекунад.

macOS `eventfd` надорад ва барои сокетҳо submit-и асинхронӣ мумкин нест. `hio_mac` як дескриптори `kqueue`-ро барои борбардории зариба истифода мебарад; submit, ғарм ва будоғизӣ ҳама ба як роҳ муттаҳид мешаванд; файлҳои муқаррарӣ бо `kqueue` идора намешаванд, ба хати пули файлҳои бо талабот оғозшаванда супорида мешаванд.

## Хусусиятҳои асосӣ

- Ҳалқаи ҳодисаҳои якдискрипторӣ: супоридан, ҷамъоварӣ ва бидоҳидан як `kqueue`-ро мӯшикарӣ мекунанд; тағйиротҳо ба партияҳои 128-то ба ядро супорида шуда ва барномаи `EV_ERROR`-ро мехонанд, меҳварати партияи ҳодисаҳо низ 128 аст.
- Тайёрии ба кунҷ: дар вақти аввалин қабул `EVFILT_READ` ва `EVFILT_WRITE` (`EV_CLEAR`) вақтан сабт карда мешаванд, дар давраи ояндаи `submit_wait` ҷамъбаандаро сабт мекунад, дар ҳолати муқаррарӣ ирсол ва қабул боз тағйирот пешниҳод намешавад; ҳар сокет мустақиман ба кэш-и якядрояи `Rc<SockReady>` пайваст аст, дар роҳи гарм қуфл нест.
- Бидоҳидани байнирушонаҳо: `MacWake` аломати умумии хирад ва `EVFILT_USER`-и ба қайд гиридашударо нигоҳ медорад; ҳангоми фаъолии ҳалқаи мақсаднок танҳо аломат тағйир меёбад, вақте мақсад дар хоб ё наздик ба хоб аст, бо `NOTE_TRIGGER` ба ядро ворид мешавад.
- Ҷойгиркунии сифати хизматрасонӣ: `MacTopo` ядрои иқтидорнок ва самаранокро аз `hw.perflevel*` таҳлил мекунад, ҳангоми ҷойгиркунӣ синфи сифати `pthread`-ро муқаррарӣ месозад ва нишондиҳандаи таъсусули кэши Mach-ро илова мекунад.
- Пули истинодии диски (ихтиёрӣ): `FsPool` дар аввалин амалиёти файл оғоз мешавад, хати корӣ бо `QOS_CLASS_USER_INITIATED` дар ядроҳои иҷроӣ ҷойгир мешавад, таъхироти будоғизии байникластерӣ барои нокашии синхронӣ пешгирӣ мешавад; ядро ва хати корӣ тавассути ду ҳалқаи ягонаи истеҳсолкунанда-ягонаи истеъмолкунанда (128 байт мувозинат) бо ҳам алоқа доранд, слоти ҳалқа дар як сатри кэш маҳдуд аст (`FsOp` ≤ 48 байт, `SubJob` ва `DoneJob` ≤ 64 байт), қуттиҳои `OpenPath` ва `IovSet`-и холӣ ба пу бармегарданд барои истифодаи дубора.
- Фасли синхронӣ: `Drop`-и `MacFile` ва `MacSock` мустақиман тавассути `file_drop` / `sock_drop`-и муқаррарӣ дар хати даъконӣ дескриптор ва сабти тайёрӣро озод мекунад, вазифа ҷудо намекунад ва ба иҷрои зариба вобаста нест.
- Паҳнҳои хусусиятҳои мустақил: `net`, `tcp`, `udp`, `uds`, `fs` ҳар кадом бо валиди хос, аз рӯи лозимат протипраимҳоро ворид меоранд.

## Валидҳои хусусият

| Номи хусусият | Фаъолшавии ҳамроҳ | Имкониятҳои нав |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Хусусияти пешфарзи холӣ | Ҳеҷ | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | Ҳеҷ | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ҷадвали омодагии сокетҳо |
| `tcp` | `net` | Татбиқи `TcpDriver`、сохтани пайваст бо `connectx`、ирсолу қабули векторӣ、қабули идорашавандаи бастаҳо аз рӯи ишораҳои `kevent64_s::data` |
| `udp` | `net` | Татбиқи `UdpDriver`、ирсолу қабули дастаии 64 баста、ирсолу қабули ECN、санҷиши нишонии мақсади сокети пайвастшуда |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（интиқоли атомии чанд дастгиранда тавассути `SCM_RIGHTS`） |
| `fs` | Ҳеҷ | `MacFile`、`FsOp`、`FsPool`、маҷмӯи пурраи амалиётҳои асинхронӣ бо файлҳо，инчунин `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch` | Ҳеҷ | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/қубурҳо）ва `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Ҳеҷ | `ShmDriver` ва `MacShm`（`shm_open` + `mmap`） |
| `proc` | Ҳеҷ | `ProcSpawnDriver`（меросгирии рӯйхати сафеди `posix_spawnp`、`Suspend`/`Resume`/`Kill`） |
| `tty` | Ҳеҷ | `TtyDriver` ва `MacRawGuard` |
| `signal` | Ҳеҷ | `SignalDriver` ва `MacSignal`（`EVFILT_SIGNAL`） |

Ҳангоми раҳокуни ҳамзамони `fs` ва `tcp`, `MacDriver` иловаан `SendFileDriver`-ро татбиқ мекунад ва тавассути `sendfile`-и Darwin қисмҳои файлро ба сокет мефиристад.

## Чиноркунии файлҳо

- `src/lib.rs`: ташкили модулҳо, валидҳои хусусият ва содири ҷудогонаи route-и crate.
- `src/error.rs`: `MacError` ва табдил ба `io::Error`.
- `src/topo.rs`: таҳлили топологияи `MacTopo` ва ҷойгиркунии сифати хизматрасонӣ, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: аломати умумии хирад ва татбиқи бидоҳидани `EVFILT_USER` бо номи `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ва ҳалқаи ҳодисаҳои `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кодикунии суроғаи сокетҳо ва интизори омодагӣ.
- `src/tcp.rs`: `TcpDriver`, пайвасти `connectx`, фиристони-қабули векторӣ, қабули идорашаванда ва `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, партиякунии `recvmsg_x`/`sendmsg_x` ва бозгашти пакет ба пакет.
- `src/uds.rs`: `UdsDriver`, кодикунии суроғаи доми Unix ва барқароркунии роҳҳои қадимӣ.
- `src/fs_pool.rs`: `FsPool`, ҳалқаи ягонаистеҳсолкор-ягонамухаркӣ, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ва `SendFileDriver`.
- `examples/wake_cancel.rs`: намоиши бидоҳидани байнирушона, холигирии иловагӣ, супориши таҷдидӣ ва барқароркунии бошикӯфта.

## Истифода ва интерфейслар

Нишони пурраи иҷрошавандаи зерин ба `examples/wake_cancel.rs` мувофиқат мекунад:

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

### Давити асосӣ ва бидоҳидани байнирушона

- `MacPlatform` `Platform`-ро татбиқ мекунад, `probe_topo` `MacTopo`-ро бармегардонад, `new_driver` `Rc<MacDriver>`-ро ба рушонаи ҷорӣ пайваст ва `MacWake`-ро ки метавонад байни рушонаҳо гузаронида шавад, эҳё мекунад. `MacDriver::new` ҳамчун муқобил истифода мешавад.
- `MacDriver` `IoDriver`-ро татбиқ мекунад ва `flush_submit`, `submit_wait`, `reclaim_idle` ва `local_wake`-ро пешниҳод мекунад. `submit_wait(None)` то иҷрошавӣ, бидоҳидан ё сигнал интизор мешавад, `Some(d)` давомро маҳдуд мекунад; давоми беш аз `i32::MAX` сония қатъ карда мешавад.
- `MacDriver` иловаан `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ва `register_aux_drain` дорад. Ҳангоми раҳокунии `net` `ready_live_cnt` ва `ready_seg_cnt` пешниҳод мешаванд; ҳангоми раҳокунии `fs` `fs_pool_started` ва `fs_pool`.
- `AuxDrain::drain` шумораи қисмҳоро бармегардонад, ки дар ин давр коркард шудаанд. `submit_wait` пеш аз хоб ва пас аз баргашт манбаъҳои ба қайд гиридашударо як маротиба холӣ мекунад, бинобар ин қисмҳое, ки ядрои асосӣ мефиристад, ба таймер интизор намемонанд, ва қисмҳое, ки рушонаҳои дигар мефиристад, бо бидоҳидан мегарданд.
- `MacWake` `RemoteWake`-ро татбиқ мекунад, `wake`-ро метавон дар ҳар гуна рушона даъват кард. Пас аз пӯшидани дастак даъват кор надорад; ҳангоми фаъолии ҳалқаи мақсаднок танҳо аломати умумӣ тағйир меёбад, вақте мақсад дар ҳолати бошикӯфта бошад, `EVFILT_USER`-ро мефаҳмонад.

### Таҳлили топология ва саҳефа

- `MacTopo` `Topology`-ро татбиқ мекунад, `hw.nperflevels` ва `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`-ро мехонад, дараҷаи сифрро ядрои иқтидорнок ва дигарҳоро ядрои самаранок номида, ҳангоми набудани ин дарахт ба `hw.logicalcpu`, `hw.ncpu` ва `hw.physicalcpu` бармегардад.
- `pin_current` вобаста ба намуди ядро `QOS_CLASS_USER_INTERACTIVE` ё `QOS_CLASS_UTILITY`-ро муқаррарӣ месозад ва бо `thread_affinity_policy` нишондиҳандаи таъсусули кэш менависад; `pin_verify` сиёсати таъсусулро мехонад, ҳангоми дастнаодашавии ядро аз санҷиш аз нишондиҳандаи сифати хизматрасонии ин рушона истифода мебарад.
- `MacClock` `Clock`-ро татбиқ мекунад, `now_ns` ва `mono_now_ns` ҳарду `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`-ро мехонанд. Ин саҳефа тавассути commpage пешниҳод мешавад, намунагирӣ ба даъвати системавӣ ворид намешавад ва дар давоми ҳаёти раванд монотонӣ мемонад.
- Модули `platform` танҳо дар сохтмони macOS вуҷуд дорад, `IS_NATIVE` ҳамеша ҳақиқат аст.

### Сокетҳо ва буферҳои умумӣ

Валиди `net` лозим аст.

- `UnboundSock` дискриптори набеландашударо, ки ба ягон ҳалқа тааллуқ надорад, ғамоварӣ мекунад, `AsRawFd` ва `AsFd`-ро татбиқ мекунад, бо `domain` ва `sock_type` оилаи протокол ва наморо дидан мумкин аст ва дар байни ядроҳо бо қиммат интиқол дода мешавад.
- `MacSock` сокеест, ки ҳалқа онро қабул кардааст, `raw_fd`, `domain`, `sock_type` ва `AsRawFd`-ро пешниҳод мекунад. Ин намуд байни рушонаҳо гузаронида намешавад, ҳангоми таҳрим ҷойгоҳи омодагиро бармегардонад.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ва `mapped_byte_cnt`-ро пешниҳод мекунад; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice`-ро пешниҳод мекунад ва `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ва `SetLen`-ро татбиқ мекунад.
- `MacDriver` `NetDriver`-ро амалӣ мекунад ва `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ва муқаррарии `sock_drop` пешниҳод мекунад. Дескрипторҳои нав ягона ғайриблокуноӣ, `FD_CLOEXEC` ва `SO_NOSIGPIPE` сохта мешаванд, ва бо `SockCfg` такрори адресҳо, `TCP_NODELAY`, буфери ирсол-қабул ва `IPV6_V6ONLY` татбиқ карда мешаванд.
- Кодикунии суроға ба `sin_len` ё `sin6_len` менависад; ҳангоми декодикунӣ аввал санҷида мешавад, ки дарозӣ бар оилаи суроға ва вариянти мувофиқ кофӣ бошад, сипас майдонҳо хонда мешаванд.

### Интиқоли TCP ва фиристодани файл

- Ҳангоми раҳокунии валиди `tcp`, `MacDriver` `TcpDriver`-ро татбиқ мекунад: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ва `tcp_shutdown`.
- `tcp_connect_with` аввал `connectx`-ро даъват карда яккамуни аввалро бо SYN мефиристад; агар ядро ин даъваро рад кунад, ба `connect` оддӣ ва фиристодан бармегардад. Пас аз анҷоми пайвасти ғайрисинхронӣ бо `SO_ERROR` байни муваффақият ва радшавӣ фарқ карда мешавад.
- Фиристони-қабули векторӣ `readv` ва `writev`-ро истифода мебаранд; то 16 `iovec` дар stack ҷойгир мешаванд, зиёдатӣ ба heap интиқол дода мешавад ва бо `IOV_MAX` маҳдуд мешавад. `tcp_send_zc` дар Darwin роҳи сифр-копию нест ва бо `tcp_send` якхела аст.
- `tcp_recv_managed` нишондиҳии байтҳое, ки ҳодисаи омодагӣ меорад, мехонад; ҳангоми лозим бо `FIONREAD` ва як `MSG_PEEK` санҷиш мекунад, сипас тибқи нишондиҳӣ блоки хурдтарини пулро истифода мебарад; агар нишондиҳӣ холӣ бошад, блок ба пул баргашт шуда ва ҳалқа дубора ба оромӣ меравад.
- Ҳангоми раҳокуни ҳамзамони `fs` ва `tcp`, `MacDriver::send_file_fd` ва `SendFileDriver::send_file_raw` `sendfile`-ро барои интиқоли қисмҳои файл истифода мебаранд. Ядро ҳангоми `EAGAIN` ё қатъи сигнал шумораи байтҳоро, ки пешрафта шудаанд, менависад, ҳалқа бо ин ҷоҳазро пеш мекунад; даъои сифрӣ пеш аз даъват баргашт мешавад.

### Партиякунии UDP ва ECN

Валиди `udp` лозим аст.

- `MacDriver` `UdpDriver`-ро татбиқ мекунад, ки танзими синхронӣ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), фиристони-қабули якпакетӣ ва партиявии ғайрисинхронӣ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ва роҳҳои тезии ғайрисинхронӣ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) дорад.
- Ҳадди партия то 64 дампадест. `recvmsg_x` ва `sendmsg_x` тавассути `dlsym(RTLD_DEFAULT, ...)` ҳангоми истифодаи аввал ҳал мешаванд ва дар дохили раванд кэш мекунанд; ҳангоми набудани рамз ё баргашти `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ба `recvmsg` ва `sendmsg` пакет ба пакет бармегарданд. Дар сохтмони назорат бо танзими `HIO_MAC_UDP_NO_MSG_X` роҳи бозгашт маҷбур карда мешавад.
- `MsghdrX` тибқи `struct msghdr_x`-и XNU эълон шудааст, даъвои компилатӣ ҳар майдони ҷудогонаи `msghdr`-ро бо андоза ва мувофиқати умумӣ ба ин сохтор сахт пайваст мекунад.
- Тарафи қабул бо `IP_RECVTOS` ё `IPV6_RECVTCLASS` синфи ҳаракати ҳар пакетро мехонад ва ду рақами поёнӣ-ро ҳамчун коди ECN мегирад; `set_tos_ecn` ба `IP_TOS` ва `IPV6_TCLASS` менависад.
- Фиристони партиявии сокеди пайвастшуда аввал бо `getpeername` дигарро мефиристад ва ба ҳар пакет муқоиса мекунад; ҳангоди но мувофиқат `EISCONN` иллом мешавад, то `sendmsg_x` дар роҳи тезии пайвастсозӣ суроғаи мақсадро ором нафурӯшад.
- `set_gro` даъваро қабул мекунад, аммо якҷоякунии инҳаракатро иҷро намекунад; `gso_max_seg` 1-ро бармегардонад; `udp_send_gso` ҳар қисмро ҳамчун дампади мустақил ба даъваи партиявӣ супорад.

### Сокетҳои доми Unix

Валиди `uds` лозим аст.

- `MacDriver` `UdsDriver`-ро татбиқ мекунад ва `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ва `uds_shutdown`-ро пешниҳод мекунад.
- Роҳ бояд роҳи асболи нахолӣ бошад: номи мухтасеби аввалин байти NUL-ро рад мекунад, NUL-ҳои дохилӣ ва дарозии роҳ бо NUL-и охирӣ, ки ба `sun_path` нест, низ хатогиро меёбад; ҳангоми кодикунии `sun_len` менависад, дарозӣ оилаи суроға, роҳ ва NUL-и охирӣ-ро поён мекунад.
- `uds_bind` ҳангоми `EADDRINUSE` аввал бо проби дампадӣ ба ин роҳ пайвастӣ мекунад: танҳо қайдҳои қадимӣ, ки ҳанӯз ҳам файли сокет буда ва `ECONNREFUSED`-ро бармегардонанд, ҳатм карда ба ташаббуси дубора интиқол дода мешаванд; гӯшаҳои фаъол, файлҳои оддӣ, каталогҳо ва симболиконҳо тағйир наёфта мемонанд.

### Амалиётҳои файлӣ ва пули диск

Валиди `fs` лозим аст.

- `MacFile` `raw_fd`, `AsRawFd` ва `Debug`-ро пешниҳод мекунад. Дискриптор бо `Rc<OwnedFd>` нигоҳ дошта мешавад, амалиётҳои дар роҳ клони худро нигоҳ медоранд, пас аз ларзи future ва партофтани дастак ҳанӯз ҳам охирин нигоҳкунанда пӯшида мешавад.
- `FsPool` тавассути `MacDriver::fs_pool` ба лозимат роҳандозӣ мешавад. `submit` `FsFuture`-ро бармегардонад, `submit_batch` `Vec<FsFuture<R>>`-ро тибқи тартиби воридот бармегардонад, хуруҷҳои онҳо ҳама `(FsOutcome, R)`-анд; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ва `worker_qos` барои назорати иллом истифода мешаванд.
- `FsOp` `nop`, `callback` ва сохтмонҳои ноамни `read_at`, `write_at`-ро пешниҳод мекунад, ки даъвонтаро ниҳоят дискриптор ва буфер озода бошанд. Агар future пеш аз вақт партофта шавад, бо аломати ларзӣ дар ҷойгоҳи ҳалқа қатъ мешавад, борҳои таркшуда дар ҷойгоҳ монда, аз ҷониби ядро ҳангоми анҷоми холӣ кардани ҳодисаҳо озод мешаванд.
- Байни ядро ва рушонаи корӣ ду ҳалқаи 256 ҷойгоҳии ягонаистеҳсолкор-ягонамухаркӣ аст, ҳар ду нишондиҳанда дар як қатори 128-байтии кэш ҷойгиранд; рушонаи корӣ пеш аз хоб ва ядро пеш аз задани зангор `SeqCst`-ро иҷро мекунанд, то оғози дубораи бидоҳидан дар ARM64 аз ҷараёни зангор ҷамъшавӣ наёбад. Рушонаи корӣ panic-и амалиётро фаҳмидан ва хатогиро ба анҷом иллом мекунад, то ҷойгоҳи ҳалқа даҳимавӣ аз даст нарасад.
- `MacDriver` `FsDriver`-ро амалӣ мекунад: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, муқаррарии `file_drop`, ҳамчунин `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Дар Darwin `O_DIRECT` вуҷуд надорад, `direct_supported` ҳақиқатро бармегардонад, ҳангоми кушодан бо `F_NOCACHE` кэши якҷояи буфери ин дискрипторро мехӯрад; радкунии ин нишондиҳӣ кушоданро ноком мекунад; `no_cache` танҳо кӯшиш мекунад кэшро хомӯш кунад. Хондан ва навиштани оддӣ ба таври ҷудогона бо `pread` ва `pwrite` ба рушонаи корӣ супорида мешавад, дарозии як маротиба аз `i32::MAX` зиёд набошад; дастакҳои бо `O_APPEND` ба `write` интиқол дода мешаванд, зеро XNU дар `pwrite` маънои иловакуниро мепошонад.
- `SyncMode::Data` ва `SyncMode::Barrier`-и `file_sync` аз `F_BARRIERFSYNC` мегузаранд, `SyncMode::Full` аз `F_FULLFSYNC`; ҳангоми дастнаодашавии ҳарфами оид баррои `fsync` бармегардад. `fs_sync_dir` каталогро бо `O_DIRECTORY` кушода ва `F_FULLFSYNC`-ро иҷро мекунад.
- `file_alloc` бо `F_PREALLOCATE` ва `F_PEOFPOSMODE` то охири мақсад ҷо ҷудо мекунад, аввал пайдошавиро талаб мекунад, нокомӣ пас аз нест кардани пайдошавӣ дубора кӯшиш мекунад; `file_advise` бо `F_RDAHEAD` хондани навбатии илоқаро кушояд ва хомӯш кунад, `Advise::DontNeed` бевосита баргашт мешавад.

### Сохтмони хай-максOS

Дар ҳадафҳои ғайр аз macOS модулҳои давит, торабот ва файл сохта намешаванд, танҳо `MacError` ва `From<MacError> for io::Error` содида мешаванд, модули `platform` низ вуҷуд надорад. Ин боиси ин мешавад, ки workspace-и болоӣ дар муҳитҳои Linux, Windows ва ғайра сохтмони байниситамӣ ва санҷишро ба охир расонад.
