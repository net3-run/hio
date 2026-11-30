[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ռոնթայմի macOS բեկանդը, գործնականում `kqueue`-ի `kevent64` ինտերֆեյսի հիմքում, մատուցում է մեկ մեխիկիկի կատարման ցիկլին՝ թոպոլոգիայի և ծառայության որակի կառավարում, թելերի միջև արթնացում, սոկետների պատրաստության քեշ, TCP, UDP, Unix դոմենի սոկետներ և պահանջի համար արագացված ֆայլային ավազան։

macOS-ում `eventfd` չկա, և հնարավոր չէ սոկետների նկատմամբ ասինխրոն ընդունումներ կատարել։ `hio_mac`-ը մեկ `kqueue` նկարագրիչով տեղավորում է ցիկլը. ընդունումը, հավաքումը և արթնացումը բոլորը հանգենում են մեկ ուղու վրա; սովորական ֆայլերը չեն կարող կառավարվել `kqueue`-ով և զիգվում են պահանջի համար արագացված ֆայլային ավազանի թելին։

## Ստորադաս հատկանիշներ

- Մեկ անդորիճ իրադարձային շրջան. ուղարգումը, հավաքումը և զարթացումը բաժանում են մեկ `kqueue`-ը, փոփոխությունները 128 անդամի խմբերով փոխանցվում են ծնրոնին և կարդում `EV_ERROR` հաշվեկշիռներ, իրադարձների խմբի սահմանափակումը նույնպես 128 է:
- Եզրի արձագանքող պատրաստություն՝ առաջին որդեգրման ժամանակ ժամանակավորապես պահում են `EVFILT_READ`-ը և `EVFILT_WRITE`-ը (`EV_CLEAR`), հաջորդ `submit_wait`-ի օղակի հետ զմրվում են մեկ ամբողջական գրանցմամբ. կայուն ռեժիմում ընդունումն ու ուղարկումը փոփոխություններ չեն գրանցում; յուրաքանչյուր սոկետ ուղիղ միանում է `Rc<SockReady>` մեկ մեխիկիկի քեշին, տաք ուղին առանց բանալիների։
- Փոս-նիտային զարթացում. `MacWake`-ը պահում է բաժանված արթնության շարժիչ և գրանցված `EVFILT_USER`, նպատակային շրջանը գործելիս միայն շարժիչը փոխվում է, նպատակը քնաթթուն կամ քնաթթուն ժամանակի մեջ գտնվելիս միայն `NOTE_TRIGGER`-ով մտնում է ծնրոն:
- Ծառայության որակի տեղայնացում. `MacTopo`-ը `hw.perflevel*`-ից անալիզում է աշխատանքային և արդյունավետության կորերը, տեղայնման ժամանակ կարգավորում է `pthread` ծառայության որակի դաս և ավելացնում Mach կաշեքսի փոխզգայունության ցուցում:
- Ընտրված դիսկային ավազան՝ `FsPool`-ը մեկնարկում է առաջին ֆայլային գործողության ժամանակ, աշխատանքային թելերը `QOS_CLASS_USER_INITIATED`-ով մնում են կատարողական մեխիկներում, խուսափելու սինխրոն աճային բանալիների քլաստերների միջև արթնացման ուշադրությունը վճարելուց; կորի և աշխատանքային թելերի միջև կապը տեղի է ունենում երկու 128 բայթով հավասարեցված մեկ արտադրող-մեկ սպառող օղակների միջոցով, օղակի բջիջները սահմանափակված են մեկ քեշային տողով (`FsOp` ≤ 48 բայթ, `SubJob` և `DoneJob` ≤ 64 բայթ), ազատ `OpenPath` և `IovSet` փաթեթները վերադարձվում են ավազանին վերաօգտագործման համար։
- Սինխրոն արծանացում՝ `MacFile`-ի և `MacSock`-ի `Drop`-ը ուղղակիորեն կանոնավոր `file_drop` / `sock_drop`-ի միջոցով ազատում է նկարագրիչները և պատրաստության գրանցումները կանչող թելում, չի բաշխում խնդիրներ, և չի կախվում ցիկլի աշխատանքից։
- Ուղղահայաց հատկանիշների հատվածներ. `net`, `tcp`, `udp`, `uds`, `fs`-ը յուրաքանչյուրը կողմնակի կարգավորվում է, համապատասխան նախնիները ներմուծվում են անհրաժեշտության դեպքում:

## Հատկանիշների կողմնադարձ

| Հատկանիշի անուն | Պարգեծված միացում | Ավելացված հնարավորություններ |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Տեղադրված դատարկ հատկանիշ | Ոչ | `MacPlatform`-ի, `MacDriver`-ի, `MacWake`-ի, `MacTopo`-ի, `MacClock`-ի, `mono_now_ns`-ի, `AuxDrain`-ի, `MacError`-ի |
| `net` | Ոչ | `UnboundSock`-ի, `MacSock`-ի, `MacBufPool`-ի, `MacManagedBuf`-ի, սոկետների պատրաստատվության աղյուսակի |
| `tcp` | `net` | `TcpDriver` իրականացում, `connectx` կապի հաստատում, վեկտորային ուղարկում/ընդունում, `kevent64_s::data` ցուցմունքով հսկված փաթեթների ընդունում |
| `udp` | `net` | `UdpDriver` իրականացում, 64 փաթեթների մասսային ուղարկում/ընդունում, ECN ուղարկում/ընդունում, կապված սոկետի վերջնակետի ստուգում |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` բազմաքնի ատոմային փոխանցում) |
| `fs` | Ոչ | `MacFile`, `FsOp`, `FsPool`, ամբողջական ասնխրոն ֆայլային համալիր և `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ոչ | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/խողովակապարույր) և `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ոչ | `ShmDriver` և `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ոչ | `ProcSpawnDriver` (`posix_spawnp` allowlist ժառանգում, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ոչ | `TtyDriver` և `MacRawGuard` |
| `signal` | Ոչ | `SignalDriver` և `MacSignal` (`EVFILT_SIGNAL`) |

Երբ համաժամանակ բացված են `fs` և `tcp`, `MacDriver`-ը լրացուցիչ իրականացնում է `SendFileDriver`, օգտագործելով Darwin `sendfile`-ը՝ ֆայլի միջակայքերը սոքետ ուղարկելու համար:

## Ֆայլերի տեղայնացում

- `src/lib.rs`. Մոդուլների կազմակերպում, հատկանիշների կողմնադարձ և crate արմատի հասանելի հանձնում:
- `src/error.rs`. `MacError` և `io::Error`-ի անցում:
- `src/topo.rs`. `MacTopo` թոպոլոգիայի անալիզ և ծառայության որակի տեղայնացում, `MacClock`, `mono_now_ns`:
- `src/wake.rs`. Բաժանված արթնության շարժիչ և `EVFILT_USER` զարթացման իրականացում `MacWake`:
- `src/kqueue.rs`. `MacPlatform`, `MacDriver`, `AuxDrain` և `kevent64` իրադարձային շրջան:
- `src/net.rs`. `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, սոքետ հասցեների կոդավորում և պատրաստի սպասում:
- `src/tcp.rs`. `TcpDriver`, `connectx` կապի կազմարկում, վեկտորային անգամ, կառավարվող արձագանք և `sendfile`:
- `src/udp.rs`. `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` խմբային հոսք և փոտ փոտ անգամ:
- `src/uds.rs`. `UdsDriver`, Unix դոմենային հասցեների կոդավորում և հարյուրամյա ուղիների հետադարձում:
- `src/fs_pool.rs`. `FsPool`, SPSC օղակ, `FsOp`, `FsFuture`, `FsOutcome`:
- `src/fs.rs`. `MacFile`, `FsDriver` և `SendFileDriver`:
- `examples/wake_cancel.rs`. Փոս-նիտային զարթացում, օժանդակ հետադարձում, ընկղմված ուղարգում և անգործ ժամանակի հավաքում:

## Օգտագործում և ինտերֆեյս

Բոլորովին աշխատող օրինակը համապատասխանում է `examples/wake_cancel.rs`.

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

### Նախնական անհետադիր և փոս-նիտային զարթացում

- `MacPlatform`-ը իրականացնում է `Platform`, `probe_topo` վերադարձնում է `MacTopo`, `new_driver` ստեղծում է այդ նիտին կապված `Rc<MacDriver>` և փոս-նիտա փոխանցելի `MacWake`: `MacDriver::new` համարժեք է:
- `MacDriver`-ը իրականացնում է `IoDriver`, ապահովում է `flush_submit`, `submit_wait`, `reclaim_idle` և `local_wake`: `submit_wait(None)` սպասում է հավաքման, զարթացման կամ ազդանշանի, `Some(d)` սահմանափակում է սպասման տևողությունը, `i32::MAX` վայրկյանից ավելի երկար տևողությունը կրճատվում է:
- `MacDriver`-ն ունի նաև `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` և `register_aux_drain`: `net` բացելուց հետո ապահովում է `ready_live_cnt`, `ready_seg_cnt`, `fs` բացելուց հետո՝ `fs_pool_started` և `fs_pool`:
- `AuxDrain::drain` վերադարձնում է այս անգամ հոսված մուտքերի քանակը: `submit_wait` քնաթթունից առաջ և վերադարձից հետո յուրաքանչյուրը հոսում է գրանցված աղբյուրները, ուստի կորի նիտից մուտքերը ժամանակացույց չեն սպասում, այլ նիտերի մուտքերը զարթացման հետ միասին են գալիս:
- `MacWake`-ը իրականացնում է `RemoteWake`, `wake`-ը կարելի է ձայնել ցանկացած նիտում: Հանձնաժանգվածի փակումից հետո կոչը դառնում է դատարկ, նպատակային շրջանը գործում է միայն շարժիչը փոխում, նպատակը անգործ ժամանակի մեջ զգարժանում է `EVFILT_USER`:

### Թոպոլոգիայի անալիզ և ժամանակացույց

- `MacTopo`-ը իրականացնում է `Topology`, կարդում է `hw.nperflevels` և `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ամենաբարձր մակարդակը նշում է որպես աշխատանքային կոր, բնիականները՝ որպես արդյունավետության կորեր, այդ ծառի բացակայության դեպքում հետադարձում է `hw.logicalcpu`, `hw.ncpu` և `hw.physicalcpu`:
- `pin_current` կորի տեսակով կարգավորում է `QOS_CLASS_USER_INTERACTIVE` կամ `QOS_CLASS_UTILITY` և `thread_affinity_policy`-ով գրում է կաշեքսի փոխզգայունության թվային, `pin_verify` կարդում է փոխզգայունության քաղաքականություն, ծնրոնի չհավանած դեպքում օգտագործում է այս նիտի ծառայության որակի ցուցում:
- `MacClock`-ը իրականացնում է `Clock`, `now_ns` և `mono_now_ns` երկուսն էլ կարդում են `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`: Այդ ժամանակացույցը commpage-ից է, օղակը ծնրոնային կոչ չի մտնում և պրոցեսի ամբողջ կյանքում մնում է մոնոտոն:
- `platform` մոդուլը գոյություն ունի միայն macOS կառուցվածքներում, `IS_NATIVE`-ը միշտ ճիշտ է:

### Ընդհանուր սոքետներ և հաշվեկշիռներ

Պահանջվում է `net` հատկանիշը:

- `UnboundSock`-ը փաթեթավորում է անդորիճ, որը դեռ չի բաժանված որևէ շրջանին, իրականացնում է `AsRawFd` և `AsFd`, կարելի է դիտել `domain`, `sock_type`-ով խարիսմայի և տեսակը, կորերի միջև արժեքով փոխանցվում է:
- `MacSock`-ը շրջանի կողմից ընդունված սոքետ է, ապահովում է `raw_fd`, `domain`, `sock_type` և `AsRawFd`: Այդ տեսակը փոս-նիտ փոխանցելի չէ, ավարտումից հետո պատրաստի բջիջը վերադարձվում է:
- `MacBufPool`-ը ապահովում է `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` և `mapped_byte_cnt`, `MacManagedBuf`-ը ապահովում է `len`, `cap`, `is_empty`, `class`, `as_slice` և իրականացնում է `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` և `SetLen`:
- `MacDriver`-ը իրականացնում է `NetDriver`-ը և մատուցում է `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` և կանոնավոր `sock_drop`: նոր ստեղծված նկարագրիչները ճանաչվում են ոչ թեկնապահ, `FD_CLOEXEC` և `SO_NOSIGPIPE`, ըստ `SockCfg`-ի կիրառվում են հասցեի վերաօգտագործում, `TCP_NODELAY`, ընդունման ու ուղարկման ամբույրներ և `IPV6_V6ONLY`։
- Հասցեի կոդավորումը գրում է `sin_len` կամ `sin6_len`, հապալման ժամանակ նախ ստուգվում է, որ երկարությունը բավարար է հասցեի խարիսմայի և համապատասխան տարբերակի ընդգրկման համար, ապա կարդանում են դաշտերը:

### TCP փոխանցում և ֆայլի ուղարգում

- `tcp` հատկանիշը բացելուց հետո `MacDriver`-ը իրականացնում է `TcpDriver`՝ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` և `tcp_shutdown`:
- `tcp_connect_with`-ը նախընտրում է `connectx` կոչ և առաջին փաթեթը շարժում SYN-ի հետ, ծնրոնը մերժում է կոչը հետադարձում է սովորական `connect` և ուղարգում: Ասինխրոն կապի ավարտումից հետո `SO_ERROR`-ով տարբերակվում է հաջողությունը և մերժումը:
- Վեկտորային անգամն օգտագործում է `readv` և `writev`, 16 և քիչ `iovec`-ները դրվում են շտապին, ավելին փոխանցվում է հիշողության և սահմանափակվում `IOV_MAX`-ով: `tcp_send_zc`-ը Darwin-ում զրկված փոխանցման ուղի չունի, համընկնում է `tcp_send`-ի հետ:
- `tcp_recv_managed` կարդում է պատրաստի իրադարձու հաղորդակցված բայթերի ցուցում, անհրաժեշտ ժամանակ համապատասխանեցնում է `FIONREAD`-ով և մեկ `MSG_PEEK`, ապա ցուցմամբ փաթեթավորվում է նվազագույն չափի պաշարային բջիջ, ցուցումը չարդարանալիս պաշարային բջիջը վերադարձվում է և կրկին քնաթթուն:
- Երբ համաժամանակ բացված են `fs` և `tcp`, `MacDriver::send_file_fd` և `SendFileDriver::send_file_raw` օգտագործում են `sendfile`՝ ֆայլի միջակայքերը փոխանցելու համար: Ծնրոնը `EAGAIN` կամ ազդանշանի ընդհանումից հետո նույնպես գրում է շարժված բայթերի քանակը, շրջանը համապատասխանաբար շարժում է շեղման, զրո երկարության խնդրանքը կոչից առաջ ուղիղ վերադարձվում է:

### UDP խմբային և ECN

Պահանջվում է `udp` հատկանիշը:

- `MacDriver`-ը իրականացնում է `UdpDriver`, ներառում է համաժամանակային կարգավորում (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ասինխրոն մեկ փաթեթ և խմբային անգամ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) և անսպասող արագ ուղի (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`):
- Մեկ խմբի սահմանափակումը 64 փաթեթ է: `recvmsg_x` և `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)`-ով արձագանքվում են առաջին օգտագործման ժամանակ և պրոցեսի համար պաշարվում, խաչմերուկների բացակայության կամ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` վերադարձի դեպքում փոտ փոտ անգամ `recvmsg` և `sendmsg`: Դեբագի կառուցվածքում `HIO_MAC_UDP_NO_MSG_X` կարգավորումը բարդ է անցնում փոտ փոտ ուղիով:
- `MsghdrX`-ը XNU-ի `struct msghdr_x`-ի հետ ներկայացված է, հավաքման ժամանակի հաստատումները հասանելի `msghdr`-ի յուրաքանչյուր դաշտի շեղումը և ամբողջի չափը, շտապավորումը փաթեթավորում են այդ կառույցի վրա:
- Զնուցի կողմը `IP_RECVTOS` կամ `IPV6_RECVTCLASS`-ով կարդում է ամեն փաթեթի շարժի դաս, վերցնում է վերջին երկու բիտը որպես ECN կոդ, `set_tos_ecn`-ը `IP_TOS` և `IPV6_TCLASS`-ներին առանձին գրում է:
- Կապված սոքետի խմբային ուղարգումը նախ `getpeername`-ով կարդում է հակաձայնը և փոտ փոտ համապատասխանեցնում է, համընկնման բացակայության դեպքում հաղորդում է `EISCONN`, խուսափում է `sendmsg_x`-ը կապի արագ ուղում նպատակային հասցեին աննկարահանելի մնալուց:
- `set_gro`-ը խնդրանքը ընդունում է բայց համադրություն չի իրականացնում, `gso_max_seg`-ը վերադարձնում է 1, `udp_send_gso`-ը յուրաքանչյուր մասը որպես ինքնուրույն փաթեթ խմբային կոչի է փոխանցում:

### Unix դոմենային սոքետներ

Պահանջվում է `uds` հատկանիշը:

- `MacDriver`-ը իրականացնում է `UdsDriver`, ապահովում է `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` և `uds_shutdown`:
- Ուղին պետք է լինի ոչ դատարկ ֆայլային համակարգի ուղի՝ առաջին բայթը NUL լինելու ատրիկցիոն անունները մերժվում են, ներքին NUL-ը և ուղին ավարտի NUL-ով `sun_path` երկարության մեջ չստուգվողը նույնպես սխալ է հաղորդվում, կոդավորման ժամանակ գրվում է `sun_len`, երկարությունը հստակ է հասցեի խարիսմայի, ուղու և ավարտի NUL-ի ընդգրկման համար:
- `uds_bind`-ը `EADDRINUSE`-ի դեպքում նախ ճյուղեցիկ հետազոտական կապ է կատարում այդ ուղու հետ, միայն իրենց ֆայլերի և `ECONNREFUSED` վերադարձնող հարյուրամյա մուտքերն են ջնջվում և կրկին փորձվում, ակտիվ լսողները, սովորական ֆայլերը, հավաքածուները և խորհրդանիշային հղումները մնում են ինչպես կան:

### Ֆայլային գործողություններ և թվային պաշար

Պահանջվում է `fs` հատկանիշը:

- `MacFile`-ը ապահովում է `raw_fd`, `AsRawFd` և `Debug`: Անդորիճները պահվում են `Rc<OwnedFd>`-ով, փոտ գործողությունները պահում են իրենց փոխարինողը, future-ի բեկումը և հանձնաժանգվածի տուգնումից հետո զատվում է վերջին պահողի կողմից:
- `FsPool`-ը `MacDriver::fs_pool`-ով անհրաժեշտության դեպքում մեկնաբանվում է: `submit`-ը վերադարձնում է `FsFuture`, `submit_batch`-ը՝ մուտքային հերթականությամբ դասավորված `Vec<FsFuture<R>>`, դրանց արտադրանքը `(FsOutcome, R)` է, `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` և `worker_qos` օգտագործվում են դիտարկման համար:
- `FsOp`-ը ապահովում է `nop`, `callback` և հանձնաժանգվածի ձևավորող չապահով ֆայլերի և հաշվեկշիռների գոյությունը պահանջող անվտանգ կոնստրուկտորներ `read_at`, `write_at`: Future-ի վաղ թուլացման դեպքում օղակի բջիջի փոսում ընդհատման շարժիչով կարճվում է, թուլացված ծանրաքարբանությունը բջջի անդրում ձգտվում է, կորի նիտը հավաքումից հետո թուլացնում է:
- Կորի և գործող նիտի միջև երկու 256 բջիջ SPSC օղակներ են, երկու ինդեքսերից յուրաքանչյուրը զբաղեցնում է մեկ 128 բայթ կաշեքսի տող, գործող նիտը քնաթթունից առաջ և կորի նիտը դուրդից առաջ կատարում է `SeqCst` ձող, հուսալի է ARM64-ի վրա պահի և կարդման վերակազմավորման կորուստներից, գործող նիտը գործողության փորձը բռնում և սխալ ավարտի կարգավորում է, խուսափում օղակի բջջի մշավալի կորուստից:
- `MacDriver`-ը իրականացնում է `FsDriver`-ը՝ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, կանոնավոր `file_drop`, ինչպես նաև `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`։
- Darwin-ում `O_DIRECT` չկա, `direct_supported`-ը ճիշտ է վերադարձնում, բացման ժամանակ `F_NOCACHE`-ով այդ անդորիճի միաձուլված հաշվեկշիռը փակվում է, այդ ցուցումը մերժելը բացումը կժապի, `no_cache`-ը միայն ջերդատուգում է հաշվեկշիռը փակել: Սովորական անգամ և արձագանքը `pread` և `pwrite`-ով փոխանցվում են գործող նիտին, մեկ անգամի երկարությունը `i32::MAX`-ից ավելի չէ, `O_APPEND` հետ կապված հանձնաժանգվածը `
- `file_sync`-ի `SyncMode::Data`-ը և `SyncMode::Barrier`-ը անցնում են `F_BARRIERFSYNC`, `SyncMode::Full`-ը՝ `F_FULLFSYNC`: Եթե ծավալը չի ապահովում համապատասխան հրամանը, հետադարձում է `fsync`: `fs_sync_dir`-ը `O_DIRECTORY`-ով բացում է հավաքածու և կատարում `F_FULLFSYNC`:
- `file_alloc`-ը `F_PREALLOCATE` և `F_PEOFPOSMODE`-ով արգելափակում է մինչև նպատակային վերջ, նախ պահանջում անընդմեջ տեղանվազում, անհաջողության դեպքում հեռացնում անընդմեջը և կրկին փորձում, `file_advise`-ը `F_RDAHEAD`-ով միանում կամ ընդհատում է հաջորդական նախագծում, `Advise::DontNeed`-ը ուղիղ վերադարձնում է:

### Ոչ macOS խաչակարգավորված կառուցում

Ոչ macOS նպատակների դեպքում անհետադիր, ցանցային և ֆայլային մոդուլները չեն հավաքվում, հանձնվում են միայն `MacError`-ը և `From<MacError> for io::Error`-ը, `platform` մոդուլն անգամ չկա: Աշխարհային փաթեթը հետևաբար կարող է Linux, Windows և այլ շրջաններում ավարտել խաչակարգավորված հավաքում և ստուգում:
