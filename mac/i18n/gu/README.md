[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

`hio` રનટાઇમનું macOS બેકએન્ડ, સીધું `kqueue` ના `kevent64` ઇન્ટરફેસ પર આધારિત, એક સિંગલ-કોર એક્ઝિક્યુશન લૂપને ટોપોલોજી અને સર્વિસ ક્વોલિટી મેનેજમેન્ટ, ક્રોસ-થ્રેડ વેકઅપ, સોકેટ રેડીનેસ કેશિંગ, TCP, UDP, યુનિક્સ ડોમેન સોકેટ અને ઓન-ડિમૈન્ડ સ્ટાર્ટ થ્રેડેડ ફાઇલ પૂલ પ્રદાન કરે છે.

macOS પાસે `eventfd` નથી, અને સોકેટ પર ઍસિંક્રનસ સબમિશન પણ શક્ય નથી. `hio_mac` એક `kqueue` ડિસ્ક્રિપ્ટર વડે લૂપને વાહન રાખે છે; સબમિશન, હારવેસ્ટિંગ અને વેકઅપ બધું એક જ પાથ પર કન્વર્જ કરે છે; નોર્મલ ફાઇલોને `kqueue` થી ડ્રાઇવ કરી શકાય નહીં, તે ઓન-ડિમૈન્ડ સ્ટાર્ટ થ્રેડેડ ફાઇલ પૂલ થ્રેડને સોંપવામાં આવે છે.

## મુખ્ય વિશેષતાઓ

- સિંગલ ડેસ્ક્રિપ્ટર ઇવેન્ટ લૂપ: સબમિશન, પાવરત અને વોક `kqueue` નો સંયુક્ત ઉપયોગ કરે છે; ફેરફારો 128 એન્ટ્રીના બેચમાં એન્ડકલ પાસે સોંપવામાં આવે છે અને `EV_ERROR` જવાબ વાંચવામાં આવે છે, ઇવેન્ટ બેચની ઉપર મર્યાદા પણ 128 જ છે.
- એજ-ટ્રિગર્ડ રેડીનેસ: પ્રથમ એડોપ્ટિયનમાં `EVFILT_READ` અને `EVFILT_WRITE` (`EV_CLEAR`) સાંચાય છે, નીકલે `submit_wait` સાથે બેચ રજિસ્ટ્રેશન કરવામાં આવે છે, સ્ટેડી-સ્ટેટ આપ-ધોનમાં ફેરફાર સબમિટ થતું નથી; દરેક સોકેટ `Rc<SockReady>` સિંગલ-કોર કેશમાં સીધું કનેક્ટેડ છે, હોટ પાથ લોક-ફ્રી છે.
- ક્રોસ-થ્રેડ વોક: `MacWake` શેર થયેલ વોક ફ્લેગ અને રજિસ્ટ્રેશન થયેલ `EVFILT_USER` સાથે રહે છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર ફ્લેગ ફેરફાર કરવામાં આવે છે, લક્ષ્ય સુપ્નામાં હોય અથવા સુપ્નામાં જવાના હોય ત્યારે જ `NOTE_TRIGGER` દ્વારા કર્નલમાં પ્રવેશ કરવામાં આવે છે.
- સર્વિસ ક્વોલિટી પ્લેસમેન્ટ: `MacTopo` `hw.perflevel*` માંથી પરફોર્મન્સ કોર અને ઇફિશેન્સી કોર અનાવે છે, પ્લેસમેન્ટ દરમિયાન `pthread` સર્વિસ ક્વોલિટી ક્લાસ સેટ કરે છે, અને Mach કેશ એફિનિટી ટિપ્સ જોડે છે.
- ઓપ્શનલ ડિસ્ક પૂલ: `FsPool` પ્રથમ ફાઇલ ઓપરેશનમાં સ્ટાર્ટ થાય છે, વર્કિંગ થ્રેડ `QOS_CLASS_USER_INITIATED` સાથે પર્ફોર્મન્સ કોર પર રહે છે, સિંક્રોનસ સપાટના ક્રોસ-ક્લસ્ટર વેકઅપ ડિલેઈના ભારને ટાળે છે; કોર અને વર્કિંગ થ્રેડ બે 128-બાઇટ એલાઇન્ડ સિંગલ-પ્રોડ્યુસર-સિંગલ-કન્ઝ્યુમર રિંગ દ્વારે સંચાર કરે છે, રિંગ સ્લોટ એક કૅશ લાઈનમાં મર્યાદિત છે (`FsOp` ≤ 48 બાઇટ, `SubJob` અને `DoneJob` ≤ 64 બાઇટ), ખાલી `OpenPath` અને `IovSet` બોક્સ પૂલમાં પુનઃવપરાશ માટે મુકવામાં આવે છે.
- સિંક્રોનસ ડિસ્ટ્રક્શન: `MacFile` અને `MacSock` નું `Drop` ડિફૉલ્ટ `file_drop` / `sock_drop` દ્વારા કોલિંગ થ્રેડ પર સીધું ડિસ્ક્રિપ્ટર અને રેડીનિસ રજિસ્ટ્રેશન ફ્રી કરે છે, કોઈ ટાસ્ક એલોકેટ કરતું નથી, ને લૂપ ચાલે છે એના પર નિર્ભર પણ નથી.
- ઑર્થોગોનલ ફીચર સ્લાઇસ: `net`, `tcp`, `udp`, `uds`, `fs` એકબીજાથી સ્વતંત્ર રીતે ગેટ થયેલ છે, જરૂરિયાત અનુસાર સંબંધિત પ્રિમિટિવ લાવવામાં આવે છે.

## ફીચર ગેટિંગ

| લક્ષણ નામ   | સાથે સક્રિય | નવી ક્ષમતાઓ                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ડીફોલ્ટ ખાલી લક્ષણ | કોઈ  | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | કોઈ      | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、સોકેટ રેડિનેસ ટેબલ                          |
| `tcp`      | `net`    | `TcpDriver` અમલીકરણ, `connectx` કનેક્શન સ્થાપન, વેક્ટર ટ્રાન્સફર, `kevent64_s::data` પ્રમાણે મેનેજ્ડ રિસિપિયનસ  |
| `udp`      | `net`    | `UdpDriver` અમલીકરણ, 64-પેકેટ બેચ ટ્રાન્સફર, ECN ટ્રાન્સફર, કનેક્ટેડ સોકેટ ડેસ્ટિનેશન માપદંડ        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver` (`SCM_RIGHTS` મલ્ટિ-હેન્ડલ એટોમિક પાસ-થ્રૂ)                       |
| `fs`       | કોઈ      | `MacFile`、`FsOp`、`FsPool`、સંપૂર્ણ એસિંક્રનસ ફાઈલ સેટ અને `FsExtDriver`、`FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | કોઈ      | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/પાઈપ) અને `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | કોઈ      | `ShmDriver` અને `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | કોઈ      | `ProcSpawnDriver` (`posix_spawnp` વ્હાઈટલિસ્ટ વારસાગત, `Suspend`/`Resume`/`Kill`)                     |
| `tty`      | કોઈ      | `TtyDriver` અને `MacRawGuard`                                                                         |
| `signal`   | કોઈ      | `SignalDriver` અને `MacSignal` (`EVFILT_SIGNAL`)                                                     |

જ્યારે `fs` અને `tcp` બંને શરૂ કરવામાં આવે, ત્યારે `MacDriver` એકધા વધારાની `SendFileDriver` ઇમ્પલેમેન્ટેશન આપે છે, જે Darwin `sendfile` દ્વારા ફાઇલ ઇન્ટરવલને સોકેટમાં પહોંચાડે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: મોડ્યુલ આયોજન, ફીચર ગેટિંગ અને crate રૂટનું પબ્લિક એક્સપોર્ટ.
- `src/error.rs`: `MacError` અને `io::Error` તરફનું ટ્રાન્સફોર્મેશન.
- `src/topo.rs`: `MacTopo` ટોપોલોજી પાર્સિંગ અને સર્વિસ ક્વોલિટી પ્લેસમેન્ટ, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: શેર થયેલ વોક ફ્લેગ અને `EVFILT_USER` વોક ઇમ્પલેમેન્ટેશન `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` અને `kevent64` ઇવેન્ટ લૂપ.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, સોકેટ એડ્રેસ એન્કોડિંગ અને રેડી વેઇટિંગ.
- `src/tcp.rs`: `TcpDriver`, `connectx` કનેક્શન સ્થાપન, વેક્ટર રિસેવ/સેન્ડ, મેનેજ્ડ પેકેટ રિસેવ અને `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` બેચ પ્રોસેસિંગ અને પેકેટ દ્રષ્ટિએ પાછા ફરવું.
- `src/uds.rs`: `UdsDriver`, Unix ડોમેન એડ્રેસ એન્કોડિંગ અને સ્ટેલ પાથ પુનઃસ્થાપન.
- `src/fs_pool.rs`: `FsPool`, સિંગલ-પ્રોડ્યુસર સિંગલ-કોન્સુમર રિંગ, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` અને `SendFileDriver`.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વોક, ઑએક્સ ડ્રેન, સ્ટેજિંગ સબમિશન અને આઇડલ રીકોવરી ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચે આપેલ સંપૂર્ણ ચાલુ ઉદાહરણ `examples/wake_cancel.rs` સાથે મેળ ખાય છે:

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

### બેઝિક ડ્રાઇવર અને ક્રોસ-થ્રેડ વોક

- `MacPlatform` `Platform` ઇમ્પલેમેન્ટ કરે છે, `probe_topo` `MacTopo` પાછો આપે છે, `new_driver` વર્તમાન થ્રેડ સાથે બાંધેલ `Rc<MacDriver>` અને થ્રેડ પાર કરી શકાય તેવા `MacWake` નું સર્જન કરે છે. `MacDriver::new` સમાન રીતે ઉપયોગમાં લેઈ શકાય.
- `MacDriver` `IoDriver` ઇમ્પલેમેન્ટ કરે છે, `flush_submit`, `submit_wait`, `reclaim_idle` અને `local_wake` પ્રદાન કરે છે. `submit_wait(None)` સમાપ્તિ, વોક અથવા સિગ્નલ આવે ત્યારે સેડ થાય છે, `Some(d)` વેઇટિંગ સમયની મર્યાદા સ્થાપે છે; `i32::MAX` સેકન્ડથી વધુ થયેલ ટાઇમઆઉટ કટ કરવામાં આવે છે.
- `MacDriver` પાસે `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` અને `register_aux_drain` પણ છે. `net` શરૂ કરવા પછી `ready_live_cnt`, `ready_seg_cnt` પ્રદાન કરે છે; `fs` શરૂ કરવા પછી `fs_pool_started` અને `fs_pool` પ્રદાન કરે છે.
- `AuxDrain::drain` આ સાઉથના પ્રોસેસ કરાયેલ એન્ટ્રીઓની સંખ્યા પાછી આપે છે. `submit_wait` સુપ્ના પહેલા અને પાછા ફર્યા પછી એક વાર રજિસ્ટ્રેશન થયેલ સ્થાનો ડ્રેન કરે છે, જેથી કોર થ્રેડ દ્વારા થયેલ એન્ટ્રીઓને ટાઇમરની જરૂર પડતી નથી, બીજા થ્રેડ દ્વારા થયેલ એન્ટ્રીઓ વોક સાથે આવે છે.
- `MacWake` `RemoteWake` ઇમ્પલેમેન્ટ કરે છે, `wake` કોઈપણ થ્રેડમાં કરી શકાય છે. હેન્ડલ બંધ થયા પછી કોલ શૂન્ય ઓપરેશનમાં ફેરવાય છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર શેર ફ્લેગ સેટ કરવામાં આવે છે, લક્ષ્ય આઇડલ હોય ત્યારે જ `EVFILT_USER` ટ્રિગર કરવામાં આવે છે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `MacTopo` `Topology` ઇમ્પલેમેન્ટ કરે છે, `hw.nperflevels` અને `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` વાંચે છે, સ્તર ઝેરોને પરફોર્મન્સ કોર અને બાકીને ઇફિશેન્સી કોર તરીકે લેબલ કરે છે; આ ટ્રી અભાવ હોય ત્યારે `hw.logicalcpu`, `hw.ncpu` અને `hw.physicalcpu` તરફ પાછા ફરે છે.
- `pin_current` કોર પ્રકાર અનુસાર `QOS_CLASS_USER_INTERACTIVE` અથવા `QOS_CLASS_UTILITY` સેટ કરે છે, અને `thread_affinity_policy` દ્વારા કેશ એફિનિટી ટેગ લખે છે; `pin_verify` એફિનિટી પોલિસી પાછી વાંચે છે, કર્નલ ક્વેરી સપોર્ટ ન કરે ત્યારે વર્તમાન થ્રેડના સર્વિસ ક્વોલિટી ટિપ્સનો ઉપયોગ કરે છે.
- `MacClock` `Clock` ઇમ્પલેમેન્ટ કરે છે, `now_ns` અને `mono_now_ns` બંને `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` વાંચે છે. આ ક્લોક commpage દ્વારા પ્રદાન થાય છે, સેમ્પલિંગ સિસ્ટમ કોલમાં જતું નથી, અને પ્રોસેસ લાઇફટાઇમ દરમિયાન મોનોટોનિક રહે છે.
- `platform` મોડ્યુલ માત્ર macOS બનાવ પર જ હાજર રહે છે, `IS_NATIVE` સતત સાચું રહે છે.

### સામાન્ય સોકેટ અને બફર

`net` ફીચર શરૂ કરવું પડે.

- `UnboundSock` હજી કોઈ લૂપને સોંપવામાં ન આવેલ ડેસ્ક્રિપ્ટરને એન્કાસલેટ કરે છે, `AsRawFd` અને `AsFd` ઇમ્પલેમેન્ટ કરે છે, `domain`, `sock_type` વાપરીને પ્રોટોકોલ ફેમલી અને પ્રકાર જોઈ શકાય છે, અને કોર વચ્ચે વેલ્યુ દ્રષ્ટિએ માઇગ્રેશન કરી શકાય છે.
- `MacSock` એક લૂપ દ્વારા ગ્રહણ થયેલ સોકેટ છે, `raw_fd`, `domain`, `sock_type` અને `AsRawFd` પ્રદાન કરે છે. આ પ્રકાર થ્રેડ પાર નથી કરી શકાતો, ડીસ્ટ્રક્શન પર રેડી સ્લોટ પાછો આપવામાં આવે છે.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` અને `mapped_byte_cnt` પ્રદાન કરે છે; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` પ્રદાન કરે છે, અને `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` અને `SetLen` ઇમ્પલેમેન્ટ કરે છે.
- `MacDriver` `NetDriver` ઇમ્પ્લિમેન્ટ કરે છે, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` અને ડિફૉલ્ટ `sock_drop` પ્રદાન કરે છે. નવા ડિસ્ક્રિપ્ટર બધા non-blocking, `FD_CLOEXEC` અને `SO_NOSIGPIPE` પર સેટ થાય છે, અને `SockCfg` પ્રમાણે એડ્રેસ રિયૂઝ, `TCP_NODELAY`, આપ-ધોન બફર અને `IPV6_V6ONLY` લાગુ કરવામાં આવે છે.
- એડ્રેસ એન્કોડિંગ `sin_len` અથવા `sin6_len` માં લખે છે; ડિકોડિંગ દરમિયાન પ્રથમ એડ્રેસ ફેમલી અને સંબંધિત વેરિયેન્ટને કવર કરવા માટે લંબાઈ પૂરતી છે કે નહીં તે ચકાસે છે, પછી ફીલ્ડ વાંચે છે.

### TCP ટ્રાન્સપોર્ટ અને ફાઇલ સેન્ડિંગ

- `tcp` ફીચર શરૂ કર્યા પછી, `MacDriver` `TcpDriver` ઇમ્પલેમેન્ટ કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_connect_with` પ્રાધાન્ય `connectx` કોલ કરે છે અને પ્રથમ પેકેટ SYN સાથે સેન્ડ કરે છે; કર્નલ આ કોલ નકારે ત્યારે સામાન્ય `connect` અને સેન્ડિંગ પર પાછું ફરે છે. એસાઇન્ક્રોનસ કનેક્શન સ્થાપન પછી `SO_ERROR` દ્વારા સફળતા અને નાકારા વચ્ચે ભેદ કરવામાં આવે છે.
- વેક્ટર રિસેવ/સેન્ડ `readv` અને `writev` વાપરે છે; 16 થી ઓછા `iovec` સ્ટેક પર રમાય છે, વધુ પડે ત્યારે હેપમાં લઈ જવામાં આવે છે અને `IOV_MAX` દ્વારા મર્યાદિત થાય છે. `tcp_send_zc` પાસે Darwin પર ઝેરો-કોપી પથ નથી, જે `tcp_send` જેવું જ છે.
- `tcp_recv_managed` રેડી ઇવેન્ટમાં સાથે આવેલ બાઇટ ટિપ્સ વાંચે છે, જરૂર પડે ત્યારે `FIONREAD` અને એક `MSG_PEEK` વાપરીને ફરીથી ચકાસે છે, પછી ટિપ્સ અનુસાર મિનિમમ સાઈઝનો પૂલ બ્લોક ઉપાડે છે; ટિપ્સ નકામી જઈને રહે ત્યારે પૂલ બ્લોક પાછો આપીને ફરીથી સુપ્નામાં જાય છે.
- જ્યારે `fs` અને `tcp` બંને શરૂ કરવામાં આવે, ત્યારે `MacDriver::send_file_fd` અને `SendFileDriver::send_file_raw` `sendfile` વાપરીને ફાઇલ ઇન્ટરવલ ટ્રાન્સફર કરે છે. કર્નલ `EAGAIN` અથવા સિગ્નલ ઇન્ટરપ્શન પર પણ પહેલેથી આગળ વધેલ બાઇટની સંખ્યા લખે છે, લૂપ આ આધારે આફ્સેટ આગળ વધારે છે; ઝેરો-લંબાઈ વિનંત કોલ પહેલા જ સીધી રીતે પાછી આપવામાં આવે છે.

### UDP બેચ પ્રોસેસિંગ અને ECN

`udp` ફીચર શરૂ કરવું પડે.

- `MacDriver` `UdpDriver` ઇમ્પલેમેન્ટ કરે છે, જેમાં સિનક્રોનસ કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), એસાઇન્ક્રોનસ સિંગલ-પેકેટ અને બેચ રિસેવ/સેન્ડ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) અને નોન-બ્લોકિંગ ફાસ્ટ પથ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) સમાવેલ છે.
- સિંગલ બેચની ઉપર મર્યાદા 64 ડેટાગ્રામ છે. `recvmsg_x` અને `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` દ્વારા પ્રથમ ઉપયોગ પર પ્રિઝોલ અને પ્રોસેસ પ્રમાણે કેશ કરવામાં આવે છે; સિમ્બોલ ખોવાઈ જાય અથવા `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` પાછા આવે ત્યારે પેકેટ દ્રષ્ટિએ `recvmsg` અને `sendmsg` પર પાછું ફરે છે. ડેબગ બનાવ પર `HIO_MAC_UDP_NO_MSG_X` સેટ કરવાથી પાછા ફરવાની પથ ફરજિયાત કરી શકાય.
- `MsghdrX` XNU ના `struct msghdr_x` અનુસાર ડેક્લેર કરવામાં આવે છે, કોમ્પાઇલ-ટાઇમ એસર્ટ પબ્લિક `msghdr` ના દરેક ફીલ્ડ આફ્સેટ અને સંપૂર્ણ સાઈઝ, એલાઇનમેન્ટને આ સ્ટ્રક્ચર પર નિર્ભેદ કરે છે.
- રિસેવિંગ સાઇડ `IP_RECVTOS` અથવા `IPV6_RECVTCLASS` દ્વારા દરેક પેકેટની ટ્રાફિક ક્લાસ વાંચે છે, બે નીચા બિટ ECN કોડપોઇન્ટ તરીકે લે છે; `set_tos_ecn` અલગઅલગ `IP_TOS` અને `IPV6_TCLASS` માં લખે છે.
- કનેક્ટેડ સોકેટના બેચ સેન્ડિંગમાં પ્રથમ `getpeername` દ્વારા પેર સાઇડ વાંચીને પેકેટ દ્રષ્ટિએ ચકાસણી કરે છે, મેળ ન ખાય ત્યારે `EISCONN` જાહેર કરે છે, `sendmsg_x` કનેક્શન ફાસ્ટ પથ પર લક્ષ્ય એડ્રેસને સતત અવગણી દે તે ટાળે છે.
- `set_gro` વિનંત સ્વીકારે છે પણ સંયુક્તિ કરતું નથી, `gso_max_seg` 1 પાછી આપે છે; `udp_send_gso` દરેક સેગમેન્ટને સ્વતંત્ર ડેટાગ્રામ તરીકે બેચ કોલ પાસે સોંપે છે.

### Unix ડોમેન સોકેટ

`uds` ફીચર શરૂ કરવું પડે.

- `MacDriver` `UdsDriver` ઇમ્પલેમેન્ટ કરે છે, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પ્રદાન કરે છે.
- પાથ ખાલી ન હોય તેવો ફાઇલ સિસ્ટમ પાથ હોવો જોઈએ: પ્રથમ બાઇટ NUL હોય તેવું એબ્સ્ટ્રાક્ટ નામ નકારવામાં આવે છે, આંતરિક NUL અને પાથ સાથે અંતિમ NUL `sun_path` માં ન અનુકૂળાય તેવી લંબાઈ પણ ભૂલ જાહેર કરે છે; એન્કોડિંગ દરમિયાન `sun_len` માં લખવામાં આવે છે, લંબાઈ એડ્રેસ ફેમલી, પાથ અને અંતિમ NUL ને કવર કરે છે.
- `uds_bind` `EADDRINUSE` આવે ત્યારે પ્રથમ ડેટાગ્રામ પ્રોબ દ્વારા આ પાથને જોડે છે: જે એણી સોકેટ ફાઇલ હોય અને `ECONNREFUSED` પાછો આપતી સ્ટેલ એન્ટ્રી જ દૂર કરીને ફરીથી કોસવામાં આવે છે, સક્રિય લિસનર, સામાન્ય ફાઇલ, ડિરેક્ટરી અને સાયમ્બોલિક લિંક પોતાના સ્વરૂપે રહે છે.

### ફાઇલ ઓપરેશન અને ડિસ્ક પૂલ

`fs` ફીચર શરૂ કરવું પડે.

- `MacFile` `raw_fd`, `AsRawFd` અને `Debug` પ્રદાન કરે છે. ડેસ્ક્રિપ્ટર `Rc<OwnedFd>` સાથે સંગ્રહિત થાય છે, ઇન-ફ્લાઇટ ઓપરેશન પોતાનું ક્લોન રાખે છે, future ડ્રોપ અને હેન્ડલ છોડ્યા પછી પણ છેલ્લા હોલ્ડર દ્વારા બંધ કરવામાં આવે છે.
- `FsPool` `MacDriver::fs_pool` દ્વારા જરૂરિયાત અનુસાર શરૂ થાય છે. `submit` `FsFuture` પાછો આપે છે, `submit_batch` ઇનપુટ ક્રમ અનુસાર ગોઠવાયેલ `Vec<FsFuture<R>>` પાછો આપે છે, તેનું આઉટપુટ બધું જ `(FsOutcome, R)` છે; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` અને `worker_qos` ઑબ્ઝર્વેશન માટે વાપરવામાં આવે છે.
- `FsOp` `nop`, `callback` પ્રદાન કરે છે, અને કોલરને ડેસ્ક્રિપ્ટર અને બફર જીવિત રાખવાની ખાતરી કરવાની જરૂર પડતા અસેફ કોન્સ્ટ્રક્ટર `read_at`, `write_at` પણ આપે છે. future આગળથી છોડવામાં આવે ત્યારે રિંગ સ્લોટ કેન્સેલ ફ્લેગ દ્વારા શોર્ટસર્કિટ થાય છે, છોડવામાં આવેલ પેલો સ્લોટ પાસે રોકાય છે, જેને કોર થ્રેડ ડ્રેન પૂલ પર પૂર્ણ ઇવેન્ટ દરમિયાન મુક્ત કરે છે.
- કોર અને વર્કર થ્રેડ વચ્ચે બે 256-સ્લોટ સિંગલ-પ્રોડ્યુસર સિંગલ-કોન્સુમર રિંગ છે, બે ઇન્ડેક્સ પ્રત્યેક એક 128-બાયટ કેશ લાઇન ઓકે રાખે છે; વર્કર થ્રેડ સુપ્નામાં જતા પહેલા અને કોર થ્રેડ ડોરબેલ કોલ કરતા પહેલા બંને `SeqCst` બેરિયર અમલ કરે છે, ARM64 પર સ્ટોરેજ અને લોડના બદલાયેલા ક્રમમાં વોક ખોવાઈ જાય તે ટાળે છે. વર્કર થ્રેડ ઓપરેશન પેનિક પકડે છે અને ભૂલ સમાપ્તિ પ્રકાશિત કરે છે, રિંગ સ્લોટ સતત ખોવાઈ જાય તે ટાળે છે.
- `MacDriver` `FsDriver` ઇમ્પ્લિમેન્ટ કરે છે: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ડિફૉલ્ટ `file_drop`, તેમજ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin પાસે `O_DIRECT` નથી, `direct_supported` સાચું પાછો આપે છે, ઑપન પર `F_NOCACHE` દ્વારા આ ડેસ્ક્રિપ્ટરનો સામાન્ય બફર કેશ બંધ કરવામાં આવે છે, આ ટિપ્સને નાકારવાથી ઑપન નિષ્ફળ થાય છે; `no_cache` માત્ર કેશ બંધ કરવાનો પ્રયત્ન કરે છે. સામાન્ય રિસેવ અને સેન્ડ અલગઅલગ `pread` અને `pwrite` દ્વારા વર્કર થ્રેડ પાસે જાય છે, સિંગલ લંબાઈ `i32::MAX` ની ઘટે નથી; `O_APPEND` સાથેનો હેન્ડલ `write` વાપરે છે, કારણ કે XNU `pwrite` પર એપેન્ડ સેમેન્ટિક્સ છોડી દે છે.
- `file_sync` ના `SyncMode::Data` અને `SyncMode::Barrier` `F_BARRIERFSYNC` પર જાય છે, `SyncMode::Full` `F_FULLFSYNC` પર જાય છે; વોલ્યુમ સંબંધિત કમાન્ડ સપોર્ટ ન કરે ત્યારે `fsync` તરફ પાછું ફરે છે. `fs_sync_dir` `O_DIRECTORY` દ્વારા ડિરેક્ટરી ઑપન કર્યા પછી `F_FULLFSYNC` અમલ કરે છે.
- `file_alloc` `F_PREALLOCATE` અને `F_PEOFPOSMODE` વાપરીને લક્ષ્ય અંત સુધી અનુમાન કરે છે, પ્રથમ સતત હોવાની જરૂર રાખે છે, નિષ્ફળ થયા પછી સતતતા દૂર કરીને ફરી કોસે છે; `file_advise` `F_RDAHEAD` વાપરીને સીક્વન્શિયલ રીદ પ્રી-ફેચ ચાલુ/બંધ કરે છે, `Advise::DontNeed` સીધી રીતે પાછો આપે છે.

### બિન-macOS ક્રોસ બનાવ

બિન-macOS લક્ષ્ય પર ડ્રાઇવર, નેટવર્ક અને ફાઇલ મોડ્યુલ કોમ્પાઇલ થતા નથી, માત્ર `MacError` અને `From<MacError> for io::Error` એક્સપોર્ટ થાય છે, `platform` મોડ્યુલ પણ અસ્તિત્વમાં નથી. ઉપલા વર્કસ્પેસ આ કારણથી Linux, Windows જેવા એન્વારોનમેન્ટમાં ક્રોસ-પ્લેટફોર્મ કોમ્પાઇલ અને ચકાસણી પૂર્ણ કરી શકે છે.
