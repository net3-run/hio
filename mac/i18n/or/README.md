# hio_mac

hio runtime ର macOS backend, ଯାହା ସିଧାସଳଖ `kqueue` ର `kevent64` interface ଉପରେ ଗଠିତ, single-core execution loop କୁ topology ଓ ସେବା-ଗୁଣ management, cross-thread wakeup, socket readiness cache, TCP, UDP, Unix domain socket ଏବଂ on-demand start ହେଉଥିବା file pool ପ୍ରଦାନ କରେ।

macOS ରେ `eventfd` ନାହିଁ, ଏବଂ socket ଉପରେ async submit ମଧ୍ୟ କରାଯାଏ ନାହିଁ। `hio_mac` ଏକ `kqueue` descriptor ଦ୍ୱାରା loop carry କରେ; submit, reap ଓ wakeup ସବୁ same path ରେ converge କରନ୍ତି; ordinary file `kqueue` ଦ୍ୱାରା drive ହେବ ନାହିଁ, ତେଣୁ on-demand start file pool thread କୁ hand off କରାଯାଏ।

## ମୂଳ ଲକ୍ଷଣ

- Single-descriptor event loop: submit, harvest, ଓ wakeup ସମସ୍ତେ ek hi `kqueue` ବ୍ୟବହାର କରନ୍ତି; changes 128 items-ରେ batch କରାଇ kernel-କୁ ଦିଆଯାଏ ଓ `EV_ERROR` receipt ପଢ଼ାଯାଏ, event batch maximum ମଧ୍ୟ 128 ଅଟେ।
- Edge-triggered readiness: ପ୍ରଥମ adoption ସମୟରେ `EVFILT_READ` ଓ `EVFILT_WRITE` (`EV_CLEAR`) stage କରାଯାଏ, ପରବର୍ତ୍ତୀ `submit_wait` ରେ batch submit registration ହୁଏ; steady-state I/O ରେ change submit ହେବ ନାହିଁ; handle shared engine ର `hio_reactor::Sock` wrap କରେ, ସିଧାସଳଖ `Rc<SockReady>` single-core cache ଉପରେ direct connect, hot path lock-free। submit ସଫଳ ହେଲେ consumed prefix ଅନୁସାରେ direct `set_registered(true)` ଲେଖାଯାଏ, `udata` decode କିମ୍ବା lookup table କରାଯାଏ ନାହିଁ, paired filter ର marking overhead change length ଠାରୁ independent; consumed prefix `change_head` cursor ଦ୍ୱାରା advance ହୁଏ, tail move କରାଯାଏ ନାହିଁ। prefix pair ମଧ୍ୟରେ truncated ହେଲେ ସେହି pair pending ରହେ ଏବଂ କେବଳ consumed count ବିୟୋଗ ହୁଏ; socket release କଲେ କେବଳ ଏହାର changes କୁ tombstone mark କରାଯାଏ ଏବଂ corresponding pending item remove କରାଯାଏ, tail ପରବର୍ତ୍ତୀ submit ରେ one-shot compact ହୁଏ, ପ୍ରତ୍ୟେକ socket ପାଇଁ ବାକି indices reorder କରାଯାଏ ନାହିଁ।
- Partitioned deferred release: descriptor ର borrowing loop close ହେଲେ, release item ଡହରିଥିବା loop ଅନୁସାରେ group କରାଯାଇ queue ହୁଏ; ପ୍ରତ୍ୟେକ round ରେ କେବଳ ନିଜ loop ର group ନିଆଯାଏ, ଅନ୍ୟ loop ର pending release item scan ରେ include ହୁଏ ନାହିଁ; vanished loop ର group kernel complete ହେବା ପୂର୍ବରୁ current thread ଦ୍ୱାରା uniformly release ହୁଏ।
- Base page ଓ alignment adaptation: `getattrlistbulk` ର batch buffer `hio_buf::page_byte()` ଅନୁସାରେ upward round ହୁଏ, volume info `statfs` block size report କରେ ନାହିଁ ଟାଇ base page କୁ fallback କରେ; `F_PREALLOCATE` range `hio_buf::io_align()` (4 KiB ରୁ କମ୍ ନଥିବା base page) ଅନୁସାରେ outward round ହୁଏ, 4 KiB କୁ Apple Silicon ର page size ଭାବେ ନେବା ବନ୍ଦ ହୁଏ।
- Cross-thread wakeup: `MacWake` shared awake flag ଓ registered `EVFILT_USER` hold କରେ; target loop running ଅବସ୍ଥାରେ କେବଳ flag modify କରାଯାଏ, target dormant କିମ୍ବା about-to-dormant ଅବସ୍ଥାରେ `NOTE_TRIGGER` ମାଧ୍ୟମରେ kernel-କୁ enter କରାଯାଏ।
- QoS placement: `MacTopo` `hw.perflevel*` ରୁ performance core ଓ efficiency core parse କରେ, placement ସମୟରେ `pthread` QoS class set କରେ, ଏବଂ Mach cache affinity hint attach କରେ; event loop `QOS_CLASS_USER_INTERACTIVE` ନେଇଥାଏ, blocking worker thread `background_worker_init` ମାଧ୍ୟମରେ `QOS_CLASS_UTILITY` ନେଇପାରେ, kernel reject କଲେ inherited class retained ରହେ; disk pool ର worker class `hio_fsblock` ନିଜେ probe କରେ।
- Optional disk pool: `hio_fsblock::FsPool` ପ୍ରଥମ file operation ସମୟରେ start ହୁଏ, worker thread `QOS_CLASS_USER_INITIATED` ରେ performance core ଉପରେ reside କରେ, synchronous burst ର cross-cluster wakeup latency ପରିହାର କରିଥାଏ; core ଓ worker thread ଦୁଇଟି 128-byte aligned single-producer single-consumer ring ଦ୍ୱାରା communicate କରନ୍ତି, ring slot single cache line ରେ limit (`FsOp` ≤ 48 bytes, `SubJob` ଓ `DoneJob` ≤ 64 bytes), idle `OpenPath` ଓ `IovSet` box pool ରେ recycle ହୁଏ।
- Sync destructor: `MacFile` ଓ `MacSock` ର `Drop` call thread ରେ ସିଧାସଳଖ default `file_drop` / `sock_drop` ମାଧ୍ୟମରେ descriptor ଓ readiness registration release କରେ, task allocate କରେ ନାହିଁ, loop running ର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ।
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` — ପ୍ରତ୍ୟେକ gated; on-demand ଅଭିଯୋଗୀ primitives introduce କରାଯାଏ।

## Feature gating

| ଫିଚର ନାମ     | ସହ-ସକ୍ରିୟ | ନୂତନ ସୁବିଧା                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Default empty feature | ନାହିଁ       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`         |
| `net`      | ନାହିଁ       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`hio_reactor` shared readiness table                    |
| `tcp`      | `net`    | `TcpDriver` କାର୍ଯ୍ୟକରଣ, `connectx` ଦ୍ୱାରା ସଂଯୋଗ ସୃଷ୍ଟି, ଭେକ୍ଟର ପ୍ରଦାନ/ଗ୍ରହଣ, `kevent64_s::data` ସୂଚନା ଅନୁସାରେ ପ୍ରଶାସିତ ଗ୍ରହଣ                    |
| `udp`      | `net`    | `UdpDriver` କାର୍ଯ୍ୟକରଣ, ୬୪ ପ୍ୟାକେଟ୍ ବ୍ୟାଚ୍ ପ୍ରଦାନ/ଗ୍ରହଣ, ECN ପ୍ରଦାନ/ଗ୍ରହଣ, ସଂଯୁକ୍ତ ସୋକେଟ୍‌ର ଲକ୍ଷ୍ୟ ସଠିକତା ଯାଞ୍ଚ                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ବହୁ ହ୍ୟାଣ୍ଡଲ୍ ପରମାଣୁକ ପରିବହନ)                                    |
| `fs`       | ନାହିଁ       | `MacFile`、`hio_fsblock` ର `FsOp`/`FsPool`、ପୂର୍ଣ୍ଣ async file ଓ `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch`    | ନାହିଁ       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ପାଇପ୍) ଏବଂ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | ନାହିଁ       | `ShmDriver` ଏବଂ `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | ନାହିଁ       | `ProcSpawnDriver` (`posix_spawnp` ଶୂନ-ତାଲିକା ଉତ୍ତରାଧିକାର, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | ନାହିଁ       | `TtyDriver` ଏବଂ `MacRawGuard`                                                                         |
| `signal`   | ନାହିଁ       | `SignalDriver` ଏବଂ `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` ଓ `tcp` ଉଭା on କଲେ, `MacDriver` ଅତିରିକ୍ତକରି `SendFileDriver` implement କରେ; Darwin `sendfile` ଦ୍ୱାରା file ranges-କୁ sockets-କୁ send କରେ।

## File layout

- `src/lib.rs`: module organization, feature gating, ଓ crate root public exports।
- `src/tune.rs`: platform-agnostic pure derivation: QoS class mapping, wait timeout tick ଅନୁସାରେ round, `io_align` range round ଓ probe fallback, non-Darwin host ରେ unit-test ସମ୍ଭବ।
- `src/topo.rs`: `MacTopo` topology parse ଓ QoS placement, base page ଓ low-power probe, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: shared awake flag ଓ `EVFILT_USER` wakeup implementation `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ଓ `kevent64` event loop, shared readiness state `ReactorInner`; staging list `change_head` cursor ଓ tombstone mark ଦ୍ୱାରା per-socket move ହଟାଏ, auxiliary drain registration `hio_posix::aux` reuse କରେ।
- `src/watch.rs`: directory, process exit ଓ raw descriptor watch ର `WatchDriver` implementation; slot table `hio_slab::GenSlab` reuse କରେ, watch token high-bit ର watch flag retain କରେ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementation, ଏବଂ `NetDriver` / `NetStdDriver` shared engine କୁ forward।
- `src/tcp.rs`: `TcpDriver` forward, `connectx` connect, `sendfile` ଓ `StreamVecHost` ର `writev` scatter send।
- `src/udp.rs`: `UdpDriver` forward ଓ `UdpBatchHost` ର `recvmsg_x`/`sendmsg_x` batch ଏବଂ per-packet fallback।
- `src/uds.rs`: `UdsDriver` forward; Unix domain address, bind ଓ stale path reclaim shared engine ଓ `hio_posix::uds` ଦ୍ୱାରା provide ହୁଏ।
- `src/fs.rs`: opaque `MacFile` handle, `FsBlockHost` bind, `FsDriver` ଓ `SendFileDriver` forward; `file_alloc` disk pool କୁ hand କରିବା ପୂର୍ବରୁ range କୁ `io_align` ଅନୁସାରେ round କରେ, disk pool ଓ generic file operations `hio_fsblock` ରୁ ଆସେ, POSIX file helper `hio_posix` ରୁ।
- `src/fs_bulk.rs`: `FsBulkDirDriver` ର `getattrlistbulk` batch scan ଓ volume info read; batch buffer base page ଅନୁସାରେ upward round ହୁଏ।
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mount table snapshot ଓ diff merge (`hio_trait::diff_mount_li` reuse, remaining ଓ total capacity change ଦୁଇଟି ମିଶି remount ଭାବେ count ହୁଏ ନାହିଁ); handle slot `hio_slab::GenSlab` reuse କରେ, volume block size missing ହେଲେ `hio_buf::page_byte()` କୁ fallback କରେ।
- `examples/wake_cancel.rs`: cross-thread wakeup, auxiliary drain, staged submit, ଓ idle reclamation demonstration।

## Usage ଓ interface

ନିମ୍ନଲିଖିତ complete runnable example `examples/wake_cancel.rs` ସହିତ correspond କରେ:

```rust
//! ଏକ macOS event loop ଉପରେ cross-thread wakeup, auxiliary drain ଓ staging submit।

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

  /// Demo sender କୁ run କରିବାର ଅନୁମୋଦିତ ସମୟ।
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Sender ଦୁଇଟି wakeup ମଧ୍ୟରେ ଥିବା interval।
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demo ଶେଷ କରିବାର short wait upper bound।
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Producer ପ୍ରତ୍ୟେକ wakeup ରେ push କରିବାର entry ସଂଖ୍ୟା।
  const ITEM_CNT: usize = 3;

  /// Loop ପ୍ରତ୍ୟେକ wait ପୂର୍ବରୁ ଓ ପରେ drain କରିବାର auxiliary source।
  struct DrainHook {
    /// Producer push କରିସାରି loop release କରି ନଥିବା entry ସଂଖ୍ୟା।
    pending: Arc<AtomicUsize>,
    /// ଏହି hook loop lifecycle ଭିତରେ release କରିବାର entry ସଂଖ୍ୟା।
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo run କରିବା।
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ରେ thread id pin କରିବା ସମ୍ଭବ ନାହିଁ, placement ସମୟରେ chosen core ର QoS class request କରିଥାଏ,
    // ଏହାର ସହିତ Mach cache affinity hint attach କରିଥାଏ।
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop weak reference ମାତ୍ର hold କରେ, source ନିଜ lifecycle ନିଜେ manage କରେ।
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ordinary OS thread loop hold କରେ ନାହିଁ, ତେଣୁ କେବଳ wakeup count ବୃଦ୍ଧି କରାଏ,
    // ଏବଂ auxiliary drain ପାଇଁ work push କରେ।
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
    // Loop idle ରେ reset ହେବା ପୂର୍ବରୁ incoming wakeup, କେବଳ ପରବର୍ତ୍ତୀ round କୁ kernel event ନଥିବା
    // non-blocking scan ରେ ବିନ୍ମୁକ୍ତ, ତେଣୁ sender continuous wakeup କରେ, ବାସ୍ତବରେ wakeup event reap ହେବା ପର୍ଯ୍ୟନ୍ତ।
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

    // Base build କୌଣସି kernel change stage କରେ ନାହିଁ, ତେଣୁ flush କୌଣସି submit କରେ ନାହିଁ।
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait ଯଦି complete ହେବ ନାହିଁ, ମଧ୍ୟ timer expire ହେଲେ return ହୁଏ।
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim drain ହୋଇଯାଇଥିବା burst ର ବାକି buffer release କରେ।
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

### Basic driver ଓ cross-thread wakeup

- `MacPlatform` `Platform` implement କରେ, `probe_topo` `MacTopo` return କରେ, `new_driver` current thread ରେ bound `Rc<MacDriver>` ଓ cross-thread passable `MacWake` create କରେ, ଏବଂ best-effort ଭାବେ current thread କୁ `QOS_CLASS_USER_INTERACTIVE` set କରେ। `MacDriver::new` equivalent ଭାବେ use ହୁଏ; `new_with_tick` wait tick direct accept କରେ।
- `MacDriver` `IoDriver` implement କରେ, `flush_submit`, `submit_wait`, `reclaim_idle` ଓ `local_wake` provide କରେ। `submit_wait(None)` completion, wakeup କିମ୍ବା signal ପର୍ଯ୍ୟନ୍ତ wait କରେ, `Some(d)` wait duration limit କରେ; tick install ହେଲେ non-zero wait ସେହି tick ଅନୁସାରେ upward round ହୁଏ, tick install ନହେଲେ କିମ୍ବା zero wait original duration retain କରେ, `i32::MAX` second ରୁ ଅଧିକ timeout truncated ହୁଏ।
- `MacDriver` ର ଅନ୍ୟାନ୍ୟ `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ଓ `register_aux_drain`। `net` enable କଲେ `ready_live_cnt`, `ready_seg_cnt` provide ହୁଏ; `fs` enable କଲେ `fs_pool_started` ଓ `fs_pool` provide ହୁଏ।
- `AuxDrain::drain` current round-ରେ processed entries count return କରେ। `submit_wait` dormant ହେବା ପୂର୍ବରୁ ଓ return ପରେ registered sources-କୁ drain କରେ, ତେଣୁ core thread-ରେ pushed entries-କୁ timer wait କରିବାକୁ ପଡ଼େ ନାହିଁ, ଅନ୍ୟା threads-ରେ pushed entries wakeup-ସହିତ arrive କରନ୍ତି।
- `MacWake` `RemoteWake` implement କରେ, `wake` କୌଣସି thread-ରେ call କରାଯାଇପାରେ। Handle close ହେଲେ call no-op ହୁଏ; target loop running ଅବସ୍ଥାରେ କେବଳ shared flag set ହୁଏ, target idle ଅବସ୍ଥାରେ `EVFILT_USER` trigger ହୁଏ।

### Topology probing ଓ clock

- `MacTopo` `Topology` implement କରେ, `hw.nperflevels` ଏବଂ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ପଢ଼େ; level zero-କୁ performance cores ଭାବରେ mark କରେ, ଅନ୍ୟା-କୁ efficiency cores ଭାବରେ; tree missing ହେଲେ `hw.logicalcpu`, `hw.ncpu`, ଓ `hw.physicalcpu`-କୁ fallback କରେ।
- `pin_current` core type ଅନୁଯାୟୀ `QOS_CLASS_USER_INTERACTIVE` କିମ୍ବା `QOS_CLASS_UTILITY` set କରେ, ଏବଂ `thread_affinity_policy` ଦ୍ୱାରା cache affinity tag write କରେ; `pin_verify` affinity policy read-back କରେ, kernel query support ନାହିଁ ହେଲେ current thread-ର QoS hint ବ୍ୟବହାର କରେ।
- `probe_page_byte` `hw.pagesize` ପ୍ରଥମେ read କରେ, fail ହେଲେ `hio_buf::page_byte()` fallback, ପରେ 4 KiB fallback; `probe_low_power` କେବଳ `HIO_LOW_POWER` read କରେ, missing କିମ୍ବା `0` ହେଲେ `false`, probe fail ହେଲେ busy polling auto-enable ହେବ ନାହିଁ।
- `profile_env` base page, low-power ଓ preset କୁ `ProfileEnv` ରେ combine କରେ; macOS ରେ NUMA ଓ cgroup ନାହିଁ, ଦୁଇଟି ଦୁଇଟି disabled ରହନ୍ତି।
- `background_worker_init` direct ଭାବେ `hio_exec::BlockingCfg::with_worker_init` କୁ pass କରିହେବ; `MacDriver` create ସମୟରେ same primitive ଦ୍ୱାରା current thread କୁ interactive class set କରେ। ଦୁଇଟି ମିଶି `pthread_set_qos_class_np` use କରି current thread set କରନ୍ତି, fail ହେଲେ inherited class retain ହୁଏ।
- `MacClock` `Clock` implement କରେ, `now_ns` ଓ `mono_now_ns` ଉଭା `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ପଢ଼ନ୍ତି। ଏହି clock commpage ଦ୍ୱାରା provided; sampling system call-ରେ enter ହୁଏ ନାହିଁ, ଏବଂ process lifetime-ରେ monotonic ରହେ।
- `platform` module କେବଳ macOS build-ରେ exists; `IS_NATIVE` always true।

### Hardware adaptive profile

- Page size `hw.pagesize` ଅନୁସାରେ, `io_align` = `max(4 KiB, page_byte)`; Apple Silicon ର 16 KiB page ଏହା ଦ୍ୱାରା direct I/O buffer ଓ prealloc range ଉଭୟ constrain କରେ।
- Event loop default ରେ caller ର exact wait retain କରେ; `new_with_tick` ମାଧ୍ୟମରେ non-zero tick pass କଲେ, bounded timeout ସେହି tick ଅନୁସାରେ upward round ହୁଏ, zero timeout କେବଳ single non-blocking scan କରେ।
- P/E core `hw.perflevel*` ଦ୍ୱାରା determine ହୁଏ, missing ହେଲେ ସବୁ performance core ରେ fallback; event loop interactive class ନେଇଥାଏ, blocking thread utility class install କରିପାରେ, setting runtime ରେ safe fail କରିପାରେ, already pinned thread ନିଜ core class retain କରେ।
- Low-power starter ଦ୍ୱାରା `HIO_LOW_POWER` ମାଧ୍ୟମରେ declare ହୁଏ (non-empty ଏବଂ `0` ନହେଲେ enabled); set ହେଲେ runtime `Interrupt` force କରେ ଏବଂ NAPI disable କରେ, macOS backend ନିଜେ battery state guess କରେ ନାହିଁ।

### Generic sockets ଓ buffers

`net` feature on କରିବା ଦରକାର।

- `UnboundSock` ek hi loop-କୁ belong କରନ୍ତା ନାହିଁ descriptor-କୁ wrap କରେ, `AsRawFd` ଓ `AsFd` implement କରେ, `domain`, `sock_type` ଦ୍ୱାରା protocol family ଓ type dekhାଯାଇପାରେ, ଓ cores ମଧ୍ୟରେ by-value migrate ହୁଏ।
- `MacSock` ek hi loop ଦ୍ୱାରା adopted socket; `raw_fd`, `domain`, `sock_type`, ଓ `AsRawFd` provide କରେ। ଏହି type cross-thread ହୁଏ ନାହିଁ; destruct ସମୟରେ readiness slot return ହୁଏ।
- `MacBufPool` ଓ `MacManagedBuf` ପ୍ରତ୍ୟେକ `hio_buf::ManagedBufPool` ଓ `ManagedBuf` ର type alias, ଅନ୍ୟାନ୍ୟ backend ସହିତ same implementation share କରେ। Pool `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ଓ `mapped_byte_cnt` provide କରେ; buffer `len`, `cap`, `is_empty`, `class`, `as_slice` provide କରେ, ଏବଂ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ଓ `SetLen` implement କରେ।
- `MacDriver` `NetDriver` implement କରେ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ଓ default `sock_drop` ପ୍ରଦାନ କରେ। ନୂତନ descriptor ସମସ୍ତ non-blocking, `FD_CLOEXEC` ଓ `SO_NOSIGPIPE` ରେ set ହୁଏ, `SockCfg` ଅନୁଯାୟୀ address reuse, `TCP_NODELAY`, I/O buffer ଓ `IPV6_V6ONLY` apply ହୁଏ।
- Address encoding `sin_len` କିମ୍ବା `sin6_len`-ରେ write ହୁଏ; decoding ସମୟରେ ପ୍ରଥମେ length enough ହେଉଛି କି validation କରାଯାଏ, ତାପରେ fields ପଢ଼ାଯାଏ।

### TCP transport ଓ file sending

- `tcp` feature on କଲେ, `MacDriver` `TcpDriver` implement କରେ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, ଓ `tcp_shutdown`।
- `tcp_connect_with` preferentially `connectx` call କରେ ଓ first packet-କୁ SYN-ସହିତ send କରେ; kernel call refuse କଲେ regular `connect` + send-କୁ fallback କରେ। Async connection complete ହେଲେ `SO_ERROR` ଦ୍ୱାରା success ଓ refusal distinguish କରାଯାଏ।
- Vector I/O `readv` ଓ `writev` ବ୍ୟବହାର କରେ; 16 ଟି ପର୍ଯ୍ୟନ୍ତ `iovec` stack-ରେ, beyond heap-କୁ move ହୁଏ ଓ `IOV_MAX` limit-ରେ bound ହୁଏ। `tcp_send_zc` Darwin-ରେ zero-copy path ନାହିଁ, `tcp_send`-ସହିତ same।
- `tcp_recv_managed` readiness event-ସହିତ carried byte hint ପଢ଼େ; ଦରକାର ହେଲେ `FIONREAD` ଓ ek hi `MSG_PEEK`-ରେ re-check କରେ, ତାପରେ hint-ଅନୁଯାୟୀ minimum-size pool block borrow କରେ; hint miss ହେଲେ pool block return କରେ ଓ re-dormant ହୁଏ।
- `fs` ଓ `tcp` ସହରେ enable କଲେ, `MacDriver::send_file_fd` ଓ `SendFileDriver::send_file_raw` `sendfile` use କରି file range move କରନ୍ତି। Kernel `EAGAIN` କିମ୍ବା signal interrupt ସମୟରେ ମଧ୍ୟ advanced byte count write କରେ, loop ଏହା ଅନୁସାରେ offset advance କରେ; zero-length request call ପୂର୍ବରୁ direct return ହୁଏ, non-streaming socket `InvalidInput` report କରେ।

### UDP batching ଓ ECN

`udp` feature on କରିବା ଦରକାର।

- `MacDriver` `UdpDriver` implement କରେ, sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ଓ batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), ଓ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ସହିତ।
- Single batch upper limit 64 datagram। `recvmsg_x` ଓ `sendmsg_x` ପ୍ରଥମ use ସମୟରେ `dlsym(RTLD_DEFAULT, ...)` ଦ୍ୱାରା resolve ହୁଏ ଏବଂ process level cache କରେ; symbol missing କିମ୍ବା `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` return ହେଲେ per-packet fallback `recvmsg` ଓ `sendmsg` କରେ। Debug build ରେ `HIO_MAC_UDP_NO_MSG_X` set କଲେ forced fallback path ରହେ, variable process level ରେ once read ହୁଏ।
- `udp_send_connected` ଓ `try_send_connected` connected socket ଉପରେ destination address omit କରେ, XNU `EISCONN` ଦ୍ୱାରା explicit address reject ନକରିବା ପାଇଁ।
- `MsghdrX` XNU-ର `struct msghdr_x` ଅନୁଯାୟୀ declared; compile-time assertion public `msghdr`-ର each field offset ଓ overall size, alignment-କୁ structure-ରେ pin କରେ।
- Receiver `IP_RECVTOS` କିମ୍ବା `IPV6_RECVTCLASS` ଦ୍ୱାରା per-packet traffic class ପଢ଼େ, low 2 bits-କୁ ECN codepoint ଭାବରେ ନେଏ; `set_tos_ecn` `IP_TOS` ଓ `IPV6_TCLASS`-ରେ write କରେ।
- Connected socket-ର batch send-ରେ ପ୍ରଥମେ `getpeername` ଦ୍ୱାରା peer ପଢ଼ାଯାଏ ଓ per-packet compare କରାଯାଏ; mismatch-ରେ `EISCONN` report ହୁଏ, `sendmsg_x` connected fast path-ରେ destination address-କୁ silently ignore କରିବାରୁ avoid କରାଯାଏ।
- `set_gro` request accept କରେ କିନ୍ତୁ merging execute କରେ ନାହିଁ; `gso_max_seg` 1 return କରେ; `udp_send_gso` each segment-କୁ independent datagram ଭାବରେ batch call-କୁ hand over କରେ।

### Unix domain sockets

`uds` feature on କରିବା ଦରକାର।

- `MacDriver` `UdsDriver` implement କରେ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, ଓ `uds_shutdown` provide କରେ।
- Path non-empty filesystem path ହେବା ଦରକାର: first byte NUL abstract name reject ହୁଏ, internal NUL ଓ path+trailing NUL `sun_path`-ରେ fit ନାହିଁ କଲେ ମଧ୍ୟ error; encoding-ରେ `sun_len` write ହୁଏ, length address family, path, ଓ trailing NUL-କୁ cover କରେ।
- `uds_bind` `EADDRINUSE` encounter କଲେ datagram probe ଦ୍ୱାରା path-କୁ connect କରେ: socket file ଓ `ECONNREFUSED` return କରୁଥିବା stale entries delete ହୋଇ retry ହୁଏ; active listeners, regular files, directories, symbolic links unchanged ରହନ୍ତି।

### Listener handle deferred release

- Directory watch ଓ mount watch ର handle loop state borrowed ସମୟରେ drop ହେଲେ, slot ଓ descriptor thread-local deferred queue କୁ hand off ହୁଏ, ପରବର୍ତ୍ତୀ `submit_wait` ରେ close; descriptor `EV_DELETE` complete ହେବା ପର୍ଯ୍ୟନ୍ତ open ରହେ, same descriptor symbol ର ନୂଆ watch delete ର reuse ଆରମ୍ଭ ହେବ ନାହିଁ।
- Socket release queue empty ହେଲେ weak reference downgrade ଓ owner compare skip ହୁଏ, idle round ରେ ଏହି overhead ନେବ ନାହିଁ।

### File operations ଓ disk pool

`fs` feature on କରିବା ଦରକାର।

- `MacFile` `raw_fd`, `AsRawFd`, ଓ `Debug` provide କରେ। Descriptor `Rc<OwnedFd>`-ରେ stored; in-flight operations own clone hold କରନ୍ତି, future cancelled ଓ handle dropped ହେଲେ final owner close କରେ।
- `hio_fsblock::FsPool` `MacDriver::fs_pool` ଦ୍ୱାରା on-demand start ହୁଏ। `submit` `FsFuture` return କରେ, `submit_batch` input order ରେ arrange ହୋଇଥିବା `Vec<FsFuture<R>>` return କରେ, output ସବୁ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ଓ `worker_qos` observe ପାଇଁ।
- `FsOp` `nop`, `callback`, ଓ caller-କୁ descriptor ଓ buffer lifetime guarantee କରିବାକୁ ଦେଇଥିବା unsafe constructors `read_at`, `write_at` provide କରେ। Future early dropped ହେଲେ ring slot cancel flag-ରେ short-circuit ହୁଏ; abandoned payload slot-ଠାରେ parked ହୁଏ, core thread drain complete events ସମୟରେ release କରେ।
- Core ଓ worker threads ମଧ୍ୟରେ two 256-slot single-producer single-consumer rings; two indexes each 128-byte cache line hold କରନ୍ତି। Worker thread dormant ହେବା ପୂର୍ବରୁ ଓ core thread doorbell ring-କୁ ପୂର୍ବରୁ `SeqCst` fence execute ହୁଏ, ARM64-ରେ store-load reordering ଦ୍ୱାରା wakeup miss-କୁ avoid କରେ। Worker thread operation panic capture କରେ ଓ error completion publish କରେ, ring slot permanently lost ହେବାରୁ avoid କରେ।
- `MacDriver` `FsDriver` implement କରେ: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, ଏବଂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin ରେ `O_DIRECT` ନାହିଁ, `Cap::direct_io` true, open ସମୟରେ `F_NOCACHE` ଦ୍ୱାରା descriptor ର unified buffer cache off କରାଯାଏ, ଏହି hint reject କଲେ open fail ହୁଏ; `no_cache` best-effort ଭାବେ cache off କରେ। Ordinary read/write `pread` ଓ `pwrite` ମାଧ୍ୟମରେ worker thread କୁ hand ହୁଏ, single length `i32::MAX` ଅତିକ୍ରମ କରିବ ନାହିଁ; `O_APPEND` ଥିବା handle `write` use କରେ, କାରଣ XNU `pwrite` ରେ append semantics drop କରେ।
- `file_sync`-ର `SyncMode::Data` ଓ `SyncMode::Barrier` `F_BARRIERFSYNC` path ନିଏ, `SyncMode::Full` `F_FULLFSYNC` path ନିଏ; volume command support ନାହିଁ ହେଲେ `fsync`-କୁ fallback କରେ। `fs_sync_dir` directory-କୁ `O_DIRECTORY`-ରେ open କରି `F_FULLFSYNC` execute କରେ।
- `file_alloc` ପ୍ରଥମେ `[off, off + len)` କୁ `io_align` ଅନୁସାରେ outward round କରେ, ପରେ `F_PREALLOCATE` ଓ `F_PEOFPOSMODE` ଦ୍ୱାରା target end ପର୍ଯ୍ୟନ୍ତ reserve କରେ, ପ୍ରଥମେ contiguous demand କରେ, fail ହେଲେ contiguous ହଟାଇ ପୁନର୍ବର୍ତ୍ତୀ try କରେ; round `i64::MAX` ପାର ହେଲେ original range retain କରି range check ରେ decide ହୁଏ, origin ରେ ବାହାର range ର invalid input return ହୁଏ, wrap-around ହେବ ନାହିଁ।
- `F_NOCACHE` ଦ୍ୱାରା open ହୋଇଥିବା descriptor unified cache ଦେଇ ଯାଏ ନାହିଁ, read/write buffer ଓ file range `io_align` boundary ରେ ରହିବା ଉଚିତ୍; buffer side `hio_buf::AlignedBuf` ଦ୍ୱାରା guarantee ହୁଏ, `file_advise` `F_RDAHEAD` ଦ୍ୱାରା sequential pre-read toggle କରେ, `Advise::DontNeed` direct return ହୁଏ।

### Non-macOS cross-build

Non-macOS target ରେ driver, network ଓ file module compile ହୁଏ ନାହିଁ, `platform` module ମଧ୍ୟ absent, crate କେବଳ empty root module retain କରେ। Upper workspace ଏହା ଦ୍ୱାରା Linux, Windows ଆଦି environment ରେ cross-platform compile ଓ check complete କରିପାରେ।
