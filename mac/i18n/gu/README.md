# hio_mac

`hio` runtime ની macOS backend, સીધી `kqueue` ની `kevent64` interface પર આધારિત છે; single-core execution loop માટે topology અને service quality management, cross-thread wakeup, socket readiness cache, TCP, UDP, Unix domain sockets, અને on-demand file pool પ્રદાન કરે છે.

macOS માં `eventfd` નથી, અને sockets પર async submit શક્ય નથી. `hio_mac` એક `kqueue` descriptor થી loop દેખભાળ રાખે છે; submit, reap અને wakeup એક જ path પર સંકુચિત થાય છે; regular files ને `kqueue` દ્વારા drive કરી શકાતું નથી, તે on-demand file pool thread પર છોડવામાં આવે છે.

## મુખ્ય વિશેષતાઓ

- સિંગલ ડેસ્ક્રિપ્ટર ઇવેન્ટ લૂપ: સબમિશન, પાવરત અને વોક `kqueue` નો સંયુક્ત ઉપયોગ કરે છે; ફેરફારો 128 એન્ટ્રીના બેચમાં એન્ડકલ પાસે સોંપવામાં આવે છે અને `EV_ERROR` જવાબ વાંચવામાં આવે છે, ઇવેન્ટ બેચની ઉપર મર્યાદા પણ 128 જ છે.
- Edge-triggered readiness: પ્રથમ adopt દરમિયાન `EVFILT_READ` અને `EVFILT_WRITE` (`EV_CLEAR`) stage કરવામાં આવે છે, યમના `submit_wait` round સાથે batch register થાય છે; steady-state I/O માં કોઈ change submit નથી. Handle wrapper shared engine ની `hio_reactor::Sock` માં શેર કરે છે, `Rc<SockReady>` single-core cache સાથે સીધું connection છે, hot path lock-free છે. submit સફળ થયા પછી consumed prefix મુજબ સીધું `set_registered(true)` લખાય છે, `udata` decode કે table lookup નથી; paired filter ની tag overhead change length ની સાથે અસંબંધિત છે. Consumed prefix `change_head` cursor થી વધે છે, tail નું કોઈ move નથી. Prefix paired ની વચ્ચે truncate થાય તો તે pair pending રહે છે અને ફક્ત consumed count બાદ કરવામાં આવે છે; socket release માં ફક્ત તેની changes પર tombstone મૂકાય છે અને અનુરૂપ pending entry દૂર કરવામાં આવે છે, tail ની compression આગળના submit માં એક વાર થાય છે, દરેક socket માટે અન્ય indices નું કોઈ reorder નથી.
- Partitioned lazy release: descriptor borrow કરવામાં હોય તે loop બંધ થાય ત્યારે, release items loop ownership મુજબ queue થાય છે; દરેક round માં ફક્ત પોતાના loop ની group લેવામાં આવે છે, અન્ય loops ની pending release items scan માં સામેલ નથી, disappeared loop ની groups kernel completion પહેલાં આ thread દ્વારા release કરવામાં આવે છે.
- Base page અને alignment adaptation: `getattrlistbulk` નું batch buffer `hio_buf::page_byte()` પર round up થાય છે, volume info `statfs` block size report ન કરે ત્યારે base page પર fallback કરે છે; `F_PREALLOCATE` range `hio_buf::io_align()` (4 KiB થી ઓછું નહીં, base page) પર round out થાય છે, 4 KiB ને Apple Silicon ની page size તરીકે ધારવાનું નથી.
- ક્રોસ-થ્રેડ વોક: `MacWake` શેર થયેલ વોક ફ્લેગ અને રજિસ્ટ્રેશન થયેલ `EVFILT_USER` સાથે રહે છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર ફ્લેગ ફેરફાર કરવામાં આવે છે, લક્ષ્ય સુપ્નામાં હોય અથવા સુપ્નામાં જવાના હોય ત્યારે જ `NOTE_TRIGGER` દ્વારા કર્નલમાં પ્રવેશ કરવામાં આવે છે.
- Service quality placement: `MacTopo` `hw.perflevel*` માંથી performance cores અને efficiency cores parse કરે છે, placement દરમિયાન `pthread` service quality class સેટ કરે છે, અને Mach cache affinity hints ઉમેરે છે; event loop `QOS_CLASS_USER_INTERACTIVE` લે છે, blocking worker threads `background_worker_init` દ્વારા `QOS_CLASS_UTILITY` લેઈ શકે છે, kernel reject કરે ત્યારે ફક્ત inherited class રાખાય છે; disk pool ની worker class `hio_fsblock` દ્વારા detect કરવામાં આવે છે.
- Optional disk pool: `hio_fsblock::FsPool` પ્રથમ file operation પર start થાય છે, worker threads `QOS_CLASS_USER_INITIATED` માં performance cores પર resident રહે છે, synchronous burst માં cross-cluster wakeup latency ટાળવા માટે; core અને worker threads બે 128-byte aligned SPSC rings દ્વારા communicate કરે છે, ring slots single cache line પર મર્યાદિત છે (`FsOp` ≤ 48 byte, `SubJob` અને `DoneJob` ≤ 64 byte), idle `OpenPath` અને `IovSet` boxes pool માં reuse થાય છે.
- સિંક્રોનસ ડિસ્ટ્રક્શન: `MacFile` અને `MacSock` નું `Drop` ડિફૉલ્ટ `file_drop` / `sock_drop` દ્વારા કોલિંગ થ્રેડ પર સીધું ડિસ્ક્રિપ્ટર અને રેડીનિસ રજિસ્ટ્રેશન ફ્રી કરે છે, કોઈ ટાસ્ક એલોકેટ કરતું નથી, ને લૂપ ચાલે છે એના પર નિર્ભર પણ નથી.
- ઑર્થોગોનલ ફીચર સ્લાઇસ: `net`, `tcp`, `udp`, `uds`, `fs` એકબીજાથી સ્વતંત્ર રીતે ગેટ થયેલ છે, જરૂરિયાત અનુસાર સંબંધિત પ્રિમિટિવ લાવવામાં આવે છે.

## ફીચર ગેટિંગ

| લક્ષણ નામ   | સાથે સક્રિય | નવી ક્ષમતાઓ                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| મૂળભૂટ empty feature | નથી       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | નથી       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` shared ready table                    |
| `tcp`      | `net`    | `TcpDriver` અમલીકરણ, `connectx` કનેક્શન સ્થાપન, વેક્ટર ટ્રાન્સફર, `kevent64_s::data` પ્રમાણે મેનેજ્ડ રિસિપિયનસ  |
| `udp`      | `net`    | `UdpDriver` અમલીકરણ, 64-પેકેટ બેચ ટ્રાન્સફર, ECN ટ્રાન્સફર, કનેક્ટેડ સોકેટ ડેસ્ટિનેશન માપદંડ        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver` (`SCM_RIGHTS` મલ્ટિ-હેન્ડલ એટોમિક પાસ-થ્રૂ)                       |
| `fs`       | નથી       | `MacFile`, `hio_fsblock` ની `FsOp`/`FsPool`, સંપૂર્ણ async file અને `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | કોઈ      | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/પાઈપ) અને `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | કોઈ      | `ShmDriver` અને `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | કોઈ      | `ProcSpawnDriver` (`posix_spawnp` વ્હાઈટલિસ્ટ વારસાગત, `Suspend`/`Resume`/`Kill`)                     |
| `tty`      | કોઈ      | `TtyDriver` અને `MacRawGuard`                                                                         |
| `signal`   | કોઈ      | `SignalDriver` અને `MacSignal` (`EVFILT_SIGNAL`)                                                     |

જ્યારે `fs` અને `tcp` બંને શરૂ કરવામાં આવે, ત્યારે `MacDriver` એકધા વધારાની `SendFileDriver` ઇમ્પલેમેન્ટેશન આપે છે, જે Darwin `sendfile` દ્વારા ફાઇલ ઇન્ટરવલને સોકેટમાં પહોંચાડે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: મોડ્યુલ આયોજન, ફીચર ગેટિંગ અને crate રૂટનું પબ્લિક એક્સપોર્ટ.
- `src/tune.rs`: platform-agnostic pure derivation: service quality class mapping, wait timeout tick rounding, `io_align` range rounding અને probe fallback, non-Darwin host પર unit test કરી શકાય.
- `src/topo.rs`: `MacTopo` topology parsing અને service quality placement, base page અને low power probing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: શેર થયેલ વોક ફ્લેગ અને `EVFILT_USER` વોક ઇમ્પલેમેન્ટેશન `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` અને `kevent64` event loop, shared ready state `ReactorInner`; staging list `change_head` cursor અને tombstone marks થી per-socket moves દૂર કરે છે, auxiliary drain registration `hio_posix::aux` reuse કરે છે.
- `src/watch.rs`: directory, process exit અને bare descriptor monitoring ની `WatchDriver` implementation; slot table `hio_slab::GenSlab` reuse કરે છે, watch token upper bits માં watch flag રાખે છે.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementation, અને `NetDriver` / `NetStdDriver` shared engine તરફ forwarding.
- `src/tcp.rs`: `TcpDriver` forwarding, `connectx` connection, `sendfile` અને `StreamVecHost` ની `writev` scatter send.
- `src/udp.rs`: `UdpDriver` forwarding અને `UdpBatchHost` ની `recvmsg_x`/`sendmsg_x` batching અને per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; Unix domain addresses, binding અને stale path recycling shared engine અને `hio_posix::uds` દ્વારા પ્રદાન થાય છે.
- `src/fs.rs`: opaque `MacFile` handle, `FsBlockHost` binding, `FsDriver` અને `SendFileDriver` forwarding; `file_alloc` disk pool કડવાઈ પહેલા range ને `io_align` પર round up કરે છે, disk pool અને generic file operations `hio_fsblock` માંથી, POSIX file utilities `hio_posix` માંથી.
- `src/fs_bulk.rs`: `FsBulkDirDriver` ની `getattrlistbulk` batch scan અને volume info reading; batch buffer base page પર round up થાય છે.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mount table snapshot અને diff merge (`hio_trait::diff_mount_li` reuse, remaining અને total capacity changes બંને remount તરીકે ગણાય નથી); handle slots `hio_slab::GenSlab` reuse કરે છે, volume block size missing હોય ત્યારે `hio_buf::page_byte()` પર fallback.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વોક, ઑએક્સ ડ્રેન, સ્ટેજિંગ સબમિશન અને આઇડલ રીકોવરી ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચે આપેલ સંપૂર્ણ ચાલુ ઉદાહરણ `examples/wake_cancel.rs` સાથે મેળ ખાય છે:

```rust
//! Single macOS event loop પર cross-thread wakeup, auxiliary drain અને staged submit.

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

  /// Demo માં sender ને run કરવાની મંજૂરી મૂકતો સમય.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Sender ની બે wakeups વચ્ચેનું અંતર.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demo સમાપ્ત કરતું ટૂંકું wait upper bound.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Producer દરેક wakeup પર push કરતી entries ની સંખ્યા.
  const ITEM_CNT: usize = 3;

  /// Loop દરેક wait ની આગળ-પાછળ drain કરતું auxiliary source.
  struct DrainHook {
    /// Producer દ્વારા push થઈ ચૂકી પણ loop દ્વારા હજી release નથી થયેલી entries ની સંખ્યા.
    pending: Arc<AtomicUsize>,
    /// આ hook loop lifetime દરમિયાન release કરતી entries ની સંખ્યા.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo run કરો.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS thread id pin ન કરી શકે, placement માં ચોક્કસ core ની service quality class request કરવામાં આવે છે,
    // અને તેની પાસે Mach cache affinity hints ઉમેરવામાં આવે છે.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop ફક્ત weak reference રાખે છે, source પોતાનું lifecycle પોતે manage કરે છે.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Regular OS threads loop ને hold નથી કરતા, તેથી ફક્ત wakeup count વધારે છે,
    // અને auxiliary drain માં work push કરે છે.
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
    // Loop idle પર reset થાય એ પહેલાં આવતી wakeups, ફક્ત યમના round ને kernel event વિનાનું
    // non-blocking scan બનાવે છે, તેથી sender સતત wakeup કરે છે, જ્યાં સુધી real wakeup event reap ન થાય.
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

    // Base build કોઈ kernel change stage નથી કરતું, તેથી flush કંઈ submit નથી કરતું.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait પૂર્ણ ન થાય તો પણ timer expiry પર return થાય છે.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim drain થઈ ચૂકેલા burst માંથી ખાલી થયેલા buffers release કરે છે.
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

- `MacPlatform` `Platform` implement કરે છે, `probe_topo` `MacTopo` return કરે છે, `new_driver` current thread ની binding `Rc<MacDriver>` અને cross-thread passable `MacWake` create કરે છે, અને best-effort current thread ને `QOS_CLASS_USER_INTERACTIVE` સેટ કરે છે. `MacDriver::new` equivalent રૂપે ઉપયોગી છે; `new_with_tick` wait tick સીધો accept કરે છે.
- `MacDriver` `IoDriver` implement કરે છે, `flush_submit`, `submit_wait`, `reclaim_idle` અને `local_wake` પ્રદાન કરે છે. `submit_wait(None)` completion, wakeup કે signal સુધી wait કરે છે, `Some(d)` wait duration મર્યાદિત કરે છે; tick install થયા પછી non-zero wait તે tick પર round up થાય છે, tick install ન થયું હોય કે zero wait હોય તો original duration રહે છે, `i32::MAX` seconds થી વધુ timeout truncate થાય છે.
- `MacDriver` ની વધુ `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` અને `register_aux_drain` છે. `net` enable થયેલે `ready_live_cnt`, `ready_seg_cnt`; `fs` enable થયેલે `fs_pool_started` અને `fs_pool` પ્રદાન થાય છે.
- `AuxDrain::drain` આ સાઉથના પ્રોસેસ કરાયેલ એન્ટ્રીઓની સંખ્યા પાછી આપે છે. `submit_wait` સુપ્ના પહેલા અને પાછા ફર્યા પછી એક વાર રજિસ્ટ્રેશન થયેલ સ્થાનો ડ્રેન કરે છે, જેથી કોર થ્રેડ દ્વારા થયેલ એન્ટ્રીઓને ટાઇમરની જરૂર પડતી નથી, બીજા થ્રેડ દ્વારા થયેલ એન્ટ્રીઓ વોક સાથે આવે છે.
- `MacWake` `RemoteWake` ઇમ્પલેમેન્ટ કરે છે, `wake` કોઈપણ થ્રેડમાં કરી શકાય છે. હેન્ડલ બંધ થયા પછી કોલ શૂન્ય ઓપરેશનમાં ફેરવાય છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર શેર ફ્લેગ સેટ કરવામાં આવે છે, લક્ષ્ય આઇડલ હોય ત્યારે જ `EVFILT_USER` ટ્રિગર કરવામાં આવે છે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `MacTopo` `Topology` ઇમ્પલેમેન્ટ કરે છે, `hw.nperflevels` અને `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` વાંચે છે, સ્તર ઝેરોને પરફોર્મન્સ કોર અને બાકીને ઇફિશેન્સી કોર તરીકે લેબલ કરે છે; આ ટ્રી અભાવ હોય ત્યારે `hw.logicalcpu`, `hw.ncpu` અને `hw.physicalcpu` તરફ પાછા ફરે છે.
- `pin_current` કોર પ્રકાર અનુસાર `QOS_CLASS_USER_INTERACTIVE` અથવા `QOS_CLASS_UTILITY` સેટ કરે છે, અને `thread_affinity_policy` દ્વારા કેશ એફિનિટી ટેગ લખે છે; `pin_verify` એફિનિટી પોલિસી પાછી વાંચે છે, કર્નલ ક્વેરી સપોર્ટ ન કરે ત્યારે વર્તમાન થ્રેડના સર્વિસ ક્વોલિટી ટિપ્સનો ઉપયોગ કરે છે.
- `probe_page_byte` પ્રથમ `hw.pagesize` read કરે છે, fail પર `hio_buf::page_byte()` પર fallback, પછી 4 KiB; `probe_low_power` ફક્ત `HIO_LOW_POWER` read કરે છે, missing કે `0` હોય તો `false`, probing failure પર busy polling ચાલુ નથી થાય.
- `profile_env` base page, low power અને preset ને `ProfileEnv` માં combine કરે છે; macOS માં NUMA અને cgroup નથી, બંને off રહે છે.
- `background_worker_init` સીધો `hio_exec::BlockingCfg::with_worker_init` માં pass થઈ શકે છે; `MacDriver` creation દરમિયાન same primitive થી current thread interactive class માં સેટ થાય છે. બંને `pthread_set_qos_class_np` થી current thread સેટ કરે છે, fail પર inherited class રાખવામાં આવે છે.
- `MacClock` `Clock` ઇમ્પલેમેન્ટ કરે છે, `now_ns` અને `mono_now_ns` બંને `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` વાંચે છે. આ ક્લોક commpage દ્વારા પ્રદાન થાય છે, સેમ્પલિંગ સિસ્ટમ કોલમાં જતું નથી, અને પ્રોસેસ લાઇફટાઇમ દરમિયાન મોનોટોનિક રહે છે.
- `platform` મોડ્યુલ માત્ર macOS બનાવ પર જ હાજર રહે છે, `IS_NATIVE` સતત સાચું રહે છે.

### Hardware adaptive tiers

- Page size `hw.pagesize` પર આધારિત છે, `io_align` `max(4 KiB, page_byte)` લે છે; Apple Silicon ની 16 KiB page એ direct I/O buffers અને pre-allocation ranges બંને પર constraint મૂકે છે.
- Event loop default caller ની exact wait retain કરે છે; `new_with_tick` માં non-zero tick pass થાય ત્યારે bounded timeout તે tick પર round up થાય છે, zero timeout ફક્ત એક non-blocking scan કરે છે.
- P/E cores `hw.perflevel*` થી decide થાય છે, missing હોય ત્યારે બધા performance core તરીકે fallback થાય છે; event loop interactive class લે છે, blocking threads utility class install કરી શકે છે, setting runtime માં safe fail થઈ શકે છે, existing core binding ધરાવતા threads પોતાનો core class retain કરે છે.
- Low power starter દ્વારા `HIO_LOW_POWER` થી declare થાય છે (non-empty અને `0` નથી તો on); set થયા પછી runtime `Interrupt` enforce કરે છે અને NAPI off કરે છે, macOS backend પોતે battery status guess નથી કરતું.

### સામાન્ય સોકેટ અને બફર

`net` ફીચર શરૂ કરવું પડે.

- `UnboundSock` હજી કોઈ લૂપને સોંપવામાં ન આવેલ ડેસ્ક્રિપ્ટરને એન્કાસલેટ કરે છે, `AsRawFd` અને `AsFd` ઇમ્પલેમેન્ટ કરે છે, `domain`, `sock_type` વાપરીને પ્રોટોકોલ ફેમલી અને પ્રકાર જોઈ શકાય છે, અને કોર વચ્ચે વેલ્યુ દ્રષ્ટિએ માઇગ્રેશન કરી શકાય છે.
- `MacSock` એક લૂપ દ્વારા ગ્રહણ થયેલ સોકેટ છે, `raw_fd`, `domain`, `sock_type` અને `AsRawFd` પ્રદાન કરે છે. આ પ્રકાર થ્રેડ પાર નથી કરી શકાતો, ડીસ્ટ્રક્શન પર રેડી સ્લોટ પાછો આપવામાં આવે છે.
- `MacBufPool` અને `MacManagedBuf` અનુક્રમે `hio_buf::ManagedBufPool` અને `ManagedBuf` ના type aliases છે, અન્ય backends સાથે same implementation share કરે છે. Pool `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` અને `mapped_byte_cnt` પ્રદાન કરે છે; buffer `len`, `cap`, `is_empty`, `class`, `as_slice` પ્રદાન કરે છે, અને `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` અને `SetLen` implement કરે છે.
- `MacDriver` `NetDriver` ઇમ્પ્લિમેન્ટ કરે છે, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` અને ડિફૉલ્ટ `sock_drop` પ્રદાન કરે છે. નવા ડિસ્ક્રિપ્ટર બધા non-blocking, `FD_CLOEXEC` અને `SO_NOSIGPIPE` પર સેટ થાય છે, અને `SockCfg` પ્રમાણે એડ્રેસ રિયૂઝ, `TCP_NODELAY`, આપ-ધોન બફર અને `IPV6_V6ONLY` લાગુ કરવામાં આવે છે.
- એડ્રેસ એન્કોડિંગ `sin_len` અથવા `sin6_len` માં લખે છે; ડિકોડિંગ દરમિયાન પ્રથમ એડ્રેસ ફેમલી અને સંબંધિત વેરિયેન્ટને કવર કરવા માટે લંબાઈ પૂરતી છે કે નહીં તે ચકાસે છે, પછી ફીલ્ડ વાંચે છે.

### TCP ટ્રાન્સપોર્ટ અને ફાઇલ સેન્ડિંગ

- `tcp` ફીચર શરૂ કર્યા પછી, `MacDriver` `TcpDriver` ઇમ્પલેમેન્ટ કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_connect_with` પ્રાધાન્ય `connectx` કોલ કરે છે અને પ્રથમ પેકેટ SYN સાથે સેન્ડ કરે છે; કર્નલ આ કોલ નકારે ત્યારે સામાન્ય `connect` અને સેન્ડિંગ પર પાછું ફરે છે. એસાઇન્ક્રોનસ કનેક્શન સ્થાપન પછી `SO_ERROR` દ્વારા સફળતા અને નાકારા વચ્ચે ભેદ કરવામાં આવે છે.
- વેક્ટર રિસેવ/સેન્ડ `readv` અને `writev` વાપરે છે; 16 થી ઓછા `iovec` સ્ટેક પર રમાય છે, વધુ પડે ત્યારે હેપમાં લઈ જવામાં આવે છે અને `IOV_MAX` દ્વારા મર્યાદિત થાય છે. `tcp_send_zc` પાસે Darwin પર ઝેરો-કોપી પથ નથી, જે `tcp_send` જેવું જ છે.
- `tcp_recv_managed` રેડી ઇવેન્ટમાં સાથે આવેલ બાઇટ ટિપ્સ વાંચે છે, જરૂર પડે ત્યારે `FIONREAD` અને એક `MSG_PEEK` વાપરીને ફરીથી ચકાસે છે, પછી ટિપ્સ અનુસાર મિનિમમ સાઈઝનો પૂલ બ્લોક ઉપાડે છે; ટિપ્સ નકામી જઈને રહે ત્યારે પૂલ બ્લોક પાછો આપીને ફરીથી સુપ્નામાં જાય છે.
- `fs` અને `tcp` બંને enable થયેલે, `MacDriver::send_file_fd` અને `SendFileDriver::send_file_raw` `sendfile` થી file range transport કરે છે. Kernel `EAGAIN` કે signal interruption પર પણ already advanced byte count write કરે છે, loop તેના મુજબ offset advance કરે છે; zero-length request call પહેલાં direct return થાય છે, non-streaming socket `InvalidInput` report કરે છે.

### UDP બેચ પ્રોસેસિંગ અને ECN

`udp` ફીચર શરૂ કરવું પડે.

- `MacDriver` `UdpDriver` ઇમ્પલેમેન્ટ કરે છે, જેમાં સિનક્રોનસ કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), એસાઇન્ક્રોનસ સિંગલ-પેકેટ અને બેચ રિસેવ/સેન્ડ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) અને નોન-બ્લોકિંગ ફાસ્ટ પથ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) સમાવેલ છે.
- Single batch limit 64 datagrams છે. `recvmsg_x` અને `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` થી first use પર resolve થાય છે અને process-level cache થાય છે; symbol missing હોય કે `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` return થાય ત્યારે per-packet fallback `recvmsg` અને `sendmsg` પર થાય છે. Debug build માં `HIO_MAC_UDP_NO_MSG_X` સેટ કરવાથી fallback path enforce થઈ શકે છે, variable process-level એક વાર read થાય છે.
- `udp_send_connected` અને `try_send_connected` connected socket પર destination address omit કરે છે, XNU explicit address ને `EISCONN` થી reject કરે એ ટાળવા માટે.
- `MsghdrX` XNU ના `struct msghdr_x` અનુસાર ડેક્લેર કરવામાં આવે છે, કોમ્પાઇલ-ટાઇમ એસર્ટ પબ્લિક `msghdr` ના દરેક ફીલ્ડ આફ્સેટ અને સંપૂર્ણ સાઈઝ, એલાઇનમેન્ટને આ સ્ટ્રક્ચર પર નિર્ભેદ કરે છે.
- રિસેવિંગ સાઇડ `IP_RECVTOS` અથવા `IPV6_RECVTCLASS` દ્વારા દરેક પેકેટની ટ્રાફિક ક્લાસ વાંચે છે, બે નીચા બિટ ECN કોડપોઇન્ટ તરીકે લે છે; `set_tos_ecn` અલગઅલગ `IP_TOS` અને `IPV6_TCLASS` માં લખે છે.
- કનેક્ટેડ સોકેટના બેચ સેન્ડિંગમાં પ્રથમ `getpeername` દ્વારા પેર સાઇડ વાંચીને પેકેટ દ્રષ્ટિએ ચકાસણી કરે છે, મેળ ન ખાય ત્યારે `EISCONN` જાહેર કરે છે, `sendmsg_x` કનેક્શન ફાસ્ટ પથ પર લક્ષ્ય એડ્રેસને સતત અવગણી દે તે ટાળે છે.
- `set_gro` વિનંત સ્વીકારે છે પણ સંયુક્તિ કરતું નથી, `gso_max_seg` 1 પાછી આપે છે; `udp_send_gso` દરેક સેગમેન્ટને સ્વતંત્ર ડેટાગ્રામ તરીકે બેચ કોલ પાસે સોંપે છે.

### Unix ડોમેન સોકેટ

`uds` ફીચર શરૂ કરવું પડે.

- `MacDriver` `UdsDriver` ઇમ્પલેમેન્ટ કરે છે, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પ્રદાન કરે છે.
- પાથ ખાલી ન હોય તેવો ફાઇલ સિસ્ટમ પાથ હોવો જોઈએ: પ્રથમ બાઇટ NUL હોય તેવું એબ્સ્ટ્રાક્ટ નામ નકારવામાં આવે છે, આંતરિક NUL અને પાથ સાથે અંતિમ NUL `sun_path` માં ન અનુકૂળાય તેવી લંબાઈ પણ ભૂલ જાહેર કરે છે; એન્કોડિંગ દરમિયાન `sun_len` માં લખવામાં આવે છે, લંબાઈ એડ્રેસ ફેમલી, પાથ અને અંતિમ NUL ને કવર કરે છે.
- `uds_bind` `EADDRINUSE` આવે ત્યારે પ્રથમ ડેટાગ્રામ પ્રોબ દ્વારા આ પાથને જોડે છે: જે એણી સોકેટ ફાઇલ હોય અને `ECONNREFUSED` પાછો આપતી સ્ટેલ એન્ટ્રી જ દૂર કરીને ફરીથી કોસવામાં આવે છે, સક્રિય લિસનર, સામાન્ય ફાઇલ, ડિરેક્ટરી અને સાયમ્બોલિક લિંક પોતાના સ્વરૂપે રહે છે.

### Watch handles ની lazy release

- Directory monitoring અને mount monitoring ની handles loop state borrow થયેલી હોય ત્યારે drop થાય તો, slots અને descriptors thread-local delay queue માં hand-off થાય છે, યમના `submit_wait` round માં close થાય છે; descriptor `EV_DELETE` complete થાય ત્યા સુધી open રહે છે, same descriptor symbol ની નવી watch ની reuse/delete ટાળવા માટે.
- Socket release queue empty હોય ત્યારે weak reference downgrade અને owner comparison skip થાય છે, idle rounds માં આ overhead નથી.

### ફાઇલ ઓપરેશન અને ડિસ્ક પૂલ

`fs` ફીચર શરૂ કરવું પડે.

- `MacFile` `raw_fd`, `AsRawFd` અને `Debug` પ્રદાન કરે છે. ડેસ્ક્રિપ્ટર `Rc<OwnedFd>` સાથે સંગ્રહિત થાય છે, ઇન-ફ્લાઇટ ઓપરેશન પોતાનું ક્લોન રાખે છે, future ડ્રોપ અને હેન્ડલ છોડ્યા પછી પણ છેલ્લા હોલ્ડર દ્વારા બંધ કરવામાં આવે છે.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` દ્વારા on-demand start થાય છે. `submit` `FsFuture` return કરે છે, `submit_batch` input order માં `Vec<FsFuture<R>>` return કરે છે, તેના outputs બંને `(FsOutcome, R)` છે; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` અને `worker_qos` observation માટે છે.
- `FsOp` `nop`, `callback` પ્રદાન કરે છે, અને કોલરને ડેસ્ક્રિપ્ટર અને બફર જીવિત રાખવાની ખાતરી કરવાની જરૂર પડતા અસેફ કોન્સ્ટ્રક્ટર `read_at`, `write_at` પણ આપે છે. future આગળથી છોડવામાં આવે ત્યારે રિંગ સ્લોટ કેન્સેલ ફ્લેગ દ્વારા શોર્ટસર્કિટ થાય છે, છોડવામાં આવેલ પેલો સ્લોટ પાસે રોકાય છે, જેને કોર થ્રેડ ડ્રેન પૂલ પર પૂર્ણ ઇવેન્ટ દરમિયાન મુક્ત કરે છે.
- કોર અને વર્કર થ્રેડ વચ્ચે બે 256-સ્લોટ સિંગલ-પ્રોડ્યુસર સિંગલ-કોન્સુમર રિંગ છે, બે ઇન્ડેક્સ પ્રત્યેક એક 128-બાયટ કેશ લાઇન ઓકે રાખે છે; વર્કર થ્રેડ સુપ્નામાં જતા પહેલા અને કોર થ્રેડ ડોરબેલ કોલ કરતા પહેલા બંને `SeqCst` બેરિયર અમલ કરે છે, ARM64 પર સ્ટોરેજ અને લોડના બદલાયેલા ક્રમમાં વોક ખોવાઈ જાય તે ટાળે છે. વર્કર થ્રેડ ઓપરેશન પેનિક પકડે છે અને ભૂલ સમાપ્તિ પ્રકાશિત કરે છે, રિંગ સ્લોટ સતત ખોવાઈ જાય તે ટાળે છે.
- `MacDriver` `FsDriver` implement કરે છે: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, અને `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin માં `O_DIRECT` નથી, `Cap::direct_io` true છે, open દરમિયાન `F_NOCACHE` થી તે descriptor નું unified buffer cache band કરવામાં આવે છે, એ hint reject કરવાથી open fail થાય; `no_cache` ફક્ત best-effort cache band કરે છે. Regular reads/writes અનુક્રમે `pread` અને `pwrite` થી worker thread પર જાય છે, single length `i32::MAX` થી વધુ નથી; `O_APPEND` ધરાવતી handles `write` વાપરે છે, કારણ કે XNU `pwrite` પર append semantics drop કરે છે.
- `file_sync` ના `SyncMode::Data` અને `SyncMode::Barrier` `F_BARRIERFSYNC` પર જાય છે, `SyncMode::Full` `F_FULLFSYNC` પર જાય છે; વોલ્યુમ સંબંધિત કમાન્ડ સપોર્ટ ન કરે ત્યારે `fsync` તરફ પાછું ફરે છે. `fs_sync_dir` `O_DIRECTORY` દ્વારા ડિરેક્ટરી ઑપન કર્યા પછી `F_FULLFSYNC` અમલ કરે છે.
- `file_alloc` પહેલા `[off, off + len)` ને `io_align` પર round out કરે છે, પછી `F_PREALLOCATE` અને `F_PEOFPOSMODE` થી target end સુધી reserve કરે છે, પ્રથમ contiguous require કરે છે, fail પછી contiguity દૂર કરી ફરી try કરે છે; rounding `i64::MAX` pass કરે તો original range range check ને સુપર કરવામાં આવે છે, originally out-of-bound request invalid input return કરે છે, wrap-around નથી થાય.
- `F_NOCACHE` થી open થયેલા descriptors unified cache માંથી નથી પસાર થતા, read/write buffers અને file ranges `io_align` boundaries પર હોવા જોઈએ; buffer side `hio_buf::AlignedBuf` દ્વારા guarantee થાય છે, `file_advise` `F_RDAHEAD` થી sequential pre-read toggle કરે છે, `Advise::DontNeed` direct return થાય છે.

### બિન-macOS ક્રોસ બનાવ

Non-macOS targets પર driver, network અને file modules compile ન થાય છે, `platform` module પણ અસ્તિત્વમાં નથી, crate ફક્ત empty root module retain કરે છે. Upper-level workspace એટલે Linux, Windows વગેરે environments માં cross-platform compilation અને checks પૂર્ણ કરી શકે છે.
