[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS-бекэнды для рэалізатары hio, які непасрэдна рэалізаваны на інтэрфейсе `kevent64` з `kqueue` і забяспечвае аднаарэсінкавы выканаўчы цыкл кіраваннем талалогіяй і якасцю абслугоўвання, прабуджэннем паміж патокамі, кэшам гатоўнасці сокетаў, TCP, UDP, Unix-даменнымі сокетамі і пулам файлаў з запускам па патрэбе.

У macOS няма `eventfd`, і немагчыма ініцыяваць асінхронныя падачы для сокетаў. `hio_mac` трымае цыкл на адным дафарыпторы `kqueue`; падача, збор і прабуджэнне збіраюцца ў адно і тое ж сцэлле; звычайныя файлы не кіруюцца праз `kqueue` і перадаюцца патоку пула файлаў, які запускаецца па патрэбе.

## Асноўныя рысы

- Цыкл падзей з адным дэскрыптарам: паданне, збор і пробуджэнне дзеляць адзін `kqueue`; змены падаюцца ў ядро пачкамі па 128 з чытаннем адказу `EV_ERROR`, ліміт пачкоў падзей таксама 128.
- Гатовасць з кранцавым спрацоўваннем: пры першым прыняцці ўласнасці выпадкова захоўваюцца `EVFILT_READ` і `EVFILT_WRITE` (`EV_CLEAR`), рэгістрацыя падаецца аўтаматычна разам з наступным колам `submit_wait`; у стабільным рэжыме адпраўкі/прыёму змены больш не падаюцца; кожны сокет непасрэдна злучаны з аднаарэсінкавым кэшам `Rc<SockReady>`, цеплы шлях без замкоў.
- Пробуджэнне паміж патокамі: `MacWake` трымае раздзяляльны сцяг прабуджэння і зарэгістраваны `EVFILT_USER`; калі мэтавы цыкл актыўны, змяняецца толькі сцяг, у ядро ўходзіць праз `NOTE_TRIGGER` толькі пры пераходзе мэтавай у сон або перад ім.
- Размяшчэнне па якасці абслугоўвання: `MacTopo` вызначае перфмансныя і эфектыўныя ядры з `hw.perflevel*`, пры размяшчэнні задае клас якасці абслугоўвання `pthread` і дадае падказку афінічнасці кэшу Mach.
- Абавязковы пул дыскаў: `FsPool` запускаяцца пры першай аперацыі з файламі; рабочыя патыкі рэзідуюць на перфармэнс-ядрах з прызначэннем `QOS_CLASS_USER_INITIATED`, каб пазбегнуць затрымкі прабуджэння паміж кластэрам пры сінхронным спарке; ядро і рабочыя патыкі абмяжоўваюцца праз два выратаваных 128-байт адных аднапрынцава-аднаспажыўчых кілляў; слоты кілля абмежаваны адной кэш-радамі (`FsOp` ≤ 48 байтаў, `SubJob` і `DoneJob` ≤ 64 байтаў), свабодныя боксы `OpenPath` і `IovSet` вяртаюцца ў пул для паўторнага выкарыстання.
- Сінхроннае разбурэнне: `Drop` для `MacFile` і `MacSock` непасрэдна праз стандартны `file_drop` / `sock_drop` вызваляе дафарыпторы і рэгістрацыі гатоўнасці ў паточным патоку; не стварае задач і не залежыць ад працы цыклу.
- Артаккулярныя сэрвісныя адрэзы: `net`, `tcp`, `udp`, `uds`, `fs` каміруюцца асобна, адпаведныя прымітыўны ўводзяцца па патрэбе.

## Каміраванне функцый

| Назва ўласцівасці     | Суправаджальнае ўключэнне | Новыя магчымасці                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Зыходная пустынная ўласцівасць | Няма       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Няма       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, табліца гатовасці сокетаў                                |
| `tcp`      | `net`    | рэалізацыя `TcpDriver`, ўсталёўванне злучэння праз `connectx`, вектарная перадача/прыём, кіраваны прыём пакетаў па `kevent64_s::data`                    |
| `udp`      | `net`    | рэалізацыя `UdpDriver`, перадача/прыём партыямі па 64 пакетаў, ECN перадача/прыём, праверка мэтавага адраса злучанага сокета                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (атамная перадача некалькіх ручак праз `SCM_RIGHTS`)                                    |
| `fs`       | Няма       | `MacFile`, `FsOp`, `FsPool`, поўны набор асіхронных файлавых аперацый і `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Няма       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/трубы) і `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Няма       | `ShmDriver` і `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Няма       | `ProcSpawnDriver` (спадчынніцтва білага праз `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Няма       | `TtyDriver` і `MacRawGuard`                                                                         |
| `signal`   | Няма       | `SignalDriver` і `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Пры адначасовым уключэнні `fs` і `tcp` `MacDriver` дадаткова рэалізуе `SendFileDriver`, пераносячы дыяпазон файлаў у сокет праз `sendfile` Darwin.

## Структура файлаў

- `src/lib.rs`: арганізацыя модуляў, каміраванне функцый і публічныя экспарты караня crate.
- `src/error.rs`: `MacError` і пераўтварэнне ў `io::Error`.
- `src/topo.rs`: `MacTopo` — аналіз талогіі і размяшчэнне па якасці абслугоўвання, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: раздзяляльны сцяг прабуджэння і рэалізацыя `EVFILT_USER` — `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` і цыкл падзей `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, кадзіраванне адрасаў сокетаў і чаканне гатоўнасці.
- `src/tcp.rs`: `TcpDriver`, падключэнне праз `connectx`, вектарная перадача/адбірка, кіраваная адбірка і `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, пачкавае апрацоўванне `recvmsg_x`/`sendmsg_x` і папактавы рэзерв.
- `src/uds.rs`: `UdsDriver`, кадзіраванне адрасаў дамену Unix і выдаленне састарэлых шляхоў.
- `src/fs_pool.rs`: `FsPool`, аднапрадзельнікавае аднаспажыўчае кола, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` і `SendFileDriver`.
- `examples/wake_cancel.rs`: дэманстрацыя пробуджэння паміж патокамі, дапаможнага адрэзу, прамежкавага падання і аднаўлення ідлавага стану.

## Выкарыстанне і інтэрфейсы

Ніжэй прыводзіцца поўны працуючы прыклад, які адпавядае `examples/wake_cancel.rs`:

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

### Базавы драйвер і пробуджэнне паміж патокамі

- `MacPlatform` рэалізуе `Platform`, `probe_topo` вяртае `MacTopo`, `new_driver` стварае `Rc<MacDriver>`, павязаны з бягучым патокам, і `MacWake`, які можна перадаваць паміж патокамі. `MacDriver::new` эквівалентна даступны.
- `MacDriver` рэалізуе `IoDriver`, прапануе `flush_submit`, `submit_wait`, `reclaim_idle` і `local_wake`. `submit_wait(None)` чакае даканчэння, прабуджэнне або сігналу, `Some(d)` абмяжоўвае трываласць чакання; таймаўт больш за `i32::MAX` секунд абразваецца.
- `MacDriver` таксама мае `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` і `register_aux_drain`. Пры ўключэнні `net` даступныя `ready_live_cnt`, `ready_seg_cnt`; пры ўключэнні `fs` — `fs_pool_started` і `fs_pool`.
- `AuxDrain::drain` вяртае колькасць абпрацаваных элементаў за бягучы круг. `submit_wait` дрэнуе зарэгістраваныя крыніцы перад сном і пасля вяртання, таму элементы, пушнуваныя асноўным патокам, не чакаюць таймера, а элементы з іншых патокаў прыходзяць разам з прабуджэннем.
- `MacWake` рэалізуе `RemoteWake`, `wake` можна выклікаць у любым патoku. Пасля зачынення дзяўжыні выклік становіцца пустой аперацыяй; калі мэтавы цыкл актыўны, задаецца толькі раздзяляльны сцяг, пры ідлавым стане мэтавай трыгерызуецца `EVFILT_USER`.

### Аналіз талогіі і гадзіньнік

- `MacTopo` рэалізуе `Topology`, чытае `hw.nperflevels` а таксама `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, пазначае ўзровень нуль як перфмансныя ядры, астатнія як эфектыўныя; пры адсутнасці гэтага дрэва выкарыстоўваецца `hw.logicalcpu`, `hw.ncpu` і `hw.physicalcpu`.
- `pin_current` задае `QOS_CLASS_USER_INTERACTIVE` або `QOS_CLASS_UTILITY` па тыпе ядра і піша метку афінічнасці кэшу праз `thread_affinity_policy`; `pin_verify` чытае назад палітыку афінічнасці, пры непадтрымцы ядром запыту выкарыстоўваецца падказка якасці абслугоўвання бягучага патоку.
- `MacClock` рэалізуе `Clock`, `now_ns` і `mono_now_ns` чытаюць `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Гэты гадзіньнік абслугоўваецца commpage, адбірка не ўступае ў сістэмны выклік і захоўвае манатаннасць на працягу жыццёвага цыклу працэсу.
- Модуль `platform` існуе толькі для зборкі macOS, `IS_NATIVE` заўсёды праўда.

### Агульныя сокеты і буферы

Патрэбна ўключыць функцыю `net`.

- `UnboundSock` інкульцуе дэскрыптар, яшчэ не прызначаны для нейкага цыклу, рэалізуе `AsRawFd` і `AsFd`, дазваляе гледзець сям'ю пратаколу і тып праз `domain`, `sock_type`, і перамяшчаецца па значэнні паміж ядрамі.
- `MacSock` — гэта сокет, ужо прыняты цыклам, прапануе `raw_fd`, `domain`, `sock_type` і `AsRawFd`. Гэты тып не можа перадавацца паміж патокамі, пры разбурэнні вяртае слот гатоўнасці.
- `MacBufPool` прапануе `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` і `mapped_byte_cnt`; `MacManagedBuf` прапануе `len`, `cap`, `is_empty`, `class`, `as_slice` і рэалізуе `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` і `SetLen`.
- `MacDriver` рэалізуе `NetDriver` і забяспечвае `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` і стандартны `sock_drop`. Новаствораныя дафарыпторы абавязкова ўсталёўваюцца як небазапрацоўваючыя, з `FD_CLOEXEC` і `SO_NOSIGPIPE`; у адпаведнасці з `SockCfg` ужываецца паўторнае выкарыстанне адрасаў, `TCP_NODELAY`, буферы адпраўкі/прыёму і `IPV6_V6ONLY`.
- Кадзіраванне адрасаў піша ў `sin_len` або `sin6_len`; пры дэкадзіроўанні спачатку праверваецца, што даўжыня дастатковая для пкрыцця сем'і адрасаў і адпаведнага варыянта, потым чытаюцца поля.

### Перанос TCP і адсылка файлаў

- Пры ўключэнні функцыі `tcp` `MacDriver` рэалізуе `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` і `tcp_shutdown`.
- `tcp_connect_with` спачатку выклікае `connectx` і адсылае першы пакет разам з SYN; пры адмове ядра вяртаецца да звычайнага `connect` з перадачай. Пасля асіnxronнага падключэння `SO_ERROR` адрознівае паспях і адмову.
- Вектарная перадача/адбірка выкарыстоўвае `readv` і `writev`; да 16 `iovec` размяшчаюцца ў стасе, больш — перамяшчаюцца ў стэб і абмяжоўваюцца `IOV_MAX`. `tcp_send_zc` у Darwin не мае пуцці з нулявымі копіямі, ідэнтычны `tcp_send`.
- `tcp_recv_managed` чытае падказку байт з падзеі гатоўнасці, пры неабходнасці паўторна правервае праз `FIONREAD` і адну `MSG_PEEK`, потым бярэ мінімальны блок пула па падказцы; пры памылцы падказкі блок пула вяртаецца, і цыкл сэрвіруюцца зноў.
- Пры адначасовым уключэнні `fs` і `tcp` `MacDriver::send_file_fd` і `SendFileDriver::send_file_raw` выкарыстоўваюць `sendfile` для пераносу дыяпазонаў файлаў. Ядро пры `EAGAIN` або перапыненні сігналам таксама піша колькасць адпраўленых байт, цыкл па гэтым рухае сярэдзіну; запыт нулявой даўжыні вяртаецца адразу да выкліку.

### Пачкавая абработка UDP і ECN

Патрэбна ўключыць функцыю `udp`.

- `MacDriver` рэалізуе `UdpDriver`, уключае сіnxronныя канфігурацыі (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асіnxronныя аднапактавыя і пачкавыя перадачы/адбіркі (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) і хуткія неблакіруючыя пуцці (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максімальны памер пачкі — 64 датаграм. `recvmsg_x` і `sendmsg_x` разбяраюцца праз `dlsym(RTLD_DEFAULT, ...)` пры першым выкарыстанні і кэшуюцца на ўзроўні працэсу; пры адсутнасці сімвала або вяртанні `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` — папактавы рэзерв на `recvmsg` і `sendmsg`. У дыбагавай зборцы `HIO_MAC_UDP_NO_MSG_X` можа вымушаць рэзервовы шлях.
- `MsghdrX` абвясціцца па `struct msghdr_x` XNU, камільныя сэрвісныя сэрвісы замацоўваюць зруў кожнага поля публічнага `msghdr` і агульны памер/вырыўку да гэтага структруры.
- Прыёмны бок праз `IP_RECVTOS` або `IPV6_RECVTCLASS` чытае клас трафіку кожнага пакета, бярэ дзве ніжнія біты як код ECN; `set_tos_ecn` піша ў `IP_TOS` і `IPV6_TCLASS`.
- Пачкавая перадача для падлучаных сокетаў спачатку чытае супрацьлеглы бок праз `getpeername` і параўноўвае пакоў, пры неадпавіднасці апрачальваецца `EISCONN`, каб пазбегнуць маўклівага ігнарування мэтавага адраса `sendmsg_x` на хуткім шляху падключэння.
- `set_gro` прымае запыт, але не выконвае аб'яднанне, `gso_max_seg` вяртае 1; `udp_send_gso` перадае кожную частку як асобную датаграму ў пачкавы выклік.

### Сокеты дамену Unix

Патрэбна ўключыць функцыю `uds`.

- `MacDriver` рэалізуе `UdsDriver`, прапануе `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` і `uds_shutdown`.
- Шлях павінен быць неабяточаным шляхам у файласістэме: абстрактныя назвы з нулём першым сімвалам адкідваюцца, унутраныя нулі і даўжыня шляху з канечным нулём, якая не ўкладаецца ў `sun_path`, таксама даюць памылку; пры кадзіраванні пішацца `sun_len`, даўжыня пакрывае сямью адрасаў, шлях і канечны нуль.
- `uds_bind` пры `EADDRINUSE` спачатку падключаецца да гэтага шляху датаграмай-пробай: толькі састарэлы запіс, які яшчэ з'яўляецца файлам сокета і вяртае `ECONNREFUSED`, выдалаецца і паўтараецца; актыўны слухальнік, звычайны файл, каталог і сімвалічнае спасылка застаюцца без змен.

### Файлавая абпрацоўка і дыскавы пул

Патрэбна ўключыць функцыю `fs`.

- `MacFile` прапануе `raw_fd`, `AsRawFd` і `Debug`. Дэскрыптар захоўваецца ў `Rc<OwnedFd>`, вайтуемыя аперацыі трымаюць свае клоны; пасля адмены future і скідання дзяўжыні апошні ўладальнік закрывае.
- `FsPool` запускаецца па патрэбе праз `MacDriver::fs_pool`. `submit` вяртае `FsFuture`, `submit_batch` вяртае `Vec<FsFuture<R>>` у парадку ўваходу, выхад як `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` і `worker_qos` выкарыстоўваюцца для назірання.
- `FsOp` прапануе `nop`, `callback` і небяспечныя канструктары `read_at`, `write_at`, якія патрабуюць ад выклікальніка жывых дэскрыптары і буфера. Пры ранным скасаванні future каротка зыходзіць паводле сэрвізнага сэрвіса кола, адкінутыя нагрузкі застаюцца побач са слотам і вызваляюцца асноўным патокам пры дрэніраванні падзей канчэння.
- Паміж асноўным і працоўнымі патокамі — дзве аднапрадзельнікавыя аднаспажыўчыя колы на 256 слотаў, два індэксы займаюць па адной кэш-лініі 128 байт; перад пераходам працоўнага патоку ў сон і перад «пстрычкі» асноўнага патоку выконваецца бар'ер `SeqCst`, каб пазбегнуць страчанага прабуджэння праз перастаноўку захоўвання і загружэння на ARM64. Працоўныя патокі ловяць panic у аперацыі і публікуюць памылковае канчэнне, каб пазбегнуць страчанага колавога слота.
- `MacDriver` рэалізуе `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартны `file_drop`, а таксама `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- У Darwin няма `O_DIRECT`, `direct_supported` вяртае праўду, пры адкрыванні адключае аб'яднаны буферны кэш дэскрыптара праз `F_NOCACHE`, адмова ў гэтай падказцы прывядзе да памылкі адкрывання; `no_cache` толькі спрабуе адключыць кэш. Звычайныя чытанне/запіс падаюцца працоўным патокам праз `pread` і `pwrite`, даўжыня за раз не больш за `i32::MAX`; дзяўжыні з `O_APPEND` выкарыстоўваюць `write`, бо XNU адкідвае семантыку дапаўнення ў `pwrite`.
- `SyncMode::Data` і `SyncMode::Barrier` у `file_sync` ідуць праз `F_BARRIERFSYNC`, `SyncMode::Full` праз `F_FULLFSYNC`; пры непадтрымцы каманды тым том вяртаецца да `fsync`. `fs_sync_dir` адкрывае каталог з `O_DIRECTORY` і выконвае `F_FULLFSYNC`.
- `file_alloc` выкарыстоўвае `F_PREALLOCATE` і `F_PEOFPOSMODE` для рэзервування да канца мэтавага, спачатку патрабуе неперарывнасць, пры неўдачы паўтарае без неперарывнасці; `file_advise` перамыкае паслядоўнае прачытанне перад `F_RDAHEAD`, `Advise::DontNeed` вяртаецца адразу.

### Перасекраныя зборкі не macOS

Для не-macOS мэтаў драйверы, сеткавыя і файлавыя модулі не кампілююцца, экспартуюцца толькі `MacError` і `From<MacError> for io::Error`, модуль `platform` таксама адсутнічае. Такім чынам, верхняя працавее ў Linux, Windows і іншых асяроддзях для паміжплатформавай кампіляцыі і праверкі.
