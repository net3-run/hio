[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime యొక్క macOS backend, `kqueue` యొక్క `kevent64` interface మీద నేరుగా నిర్మించబడింది, single-core execution loop కి topology మరియు service quality management, cross-thread wakeup, socket readiness caching, TCP, UDP, Unix domain sockets మరియు on-demandగా start అయ్యే file pool అందిస్తుంది.

macOS లో `eventfd` లేదు, socket లకు asynchronous submission కూడా చేయలేము. `hio_mac` ఒక `kqueue` descriptor తో loop ను నడుపుతుంది; submission, reaping మరియు wakeup అన్నీ ఒకే path కి కలుస్తాయి; regular files `kqueue` ద్వారా drive చేయలేము, on-demandగా start అయ్యే file pool thread కి అప్పగిస్తాయి.

## కేంద్ర లక్షణాలు

- సింగిల్‌-డెస్క్రిప్టర్ ఈవెంట్ లూప్: సబ్మిట్, హార్వెస్ట్ మరియు వేక్ అన్నీ ఒకే `kqueue` పంచుకుంటాయి; మార్పులను 128-ప్రతి బ్యాచ్‌లలో కర్నెల్‌కు అప్పగించి `EV_ERROR` అవగాహనను చదువుతాయి, ఈవెంట్ బ్యాచ్ పరిమితి కూడా 128.
- Edge-triggered readiness: మొదటి adopt వద్ద `EVFILT_READ` మరియు `EVFILT_WRITE` (`EV_CLEAR`) స్థానభరణగా ఉంచుతారు, తదుపరి `submit_wait` round లో batch గా submit చేసి register చేస్తారు; steady-state I/O లో further changes submit చేయరు; ప్రతి socket ని `Rc<SockReady>` single-core cache కి direct గా connect చేస్తారు, hot path లో lock లేదు.
- క్రాస్‌-థ్రెడ్ వేక్‌-అప్: `MacWake` షేర్డ్ వేక్‌ఫుల్ ఫ్లాగ్‌ను మరియు రిజిస్టర్ చేయబడిన `EVFILT_USER` ను ఉద్యమిస్తుంది; లక్ష్య లూప్ యాక్టివ్‌గా ఉన్నప్పుడు ఫ్లాగ్‌ను మాత్రమే మార్చుతుంది, లక్ష్య స్లీప్‌లో లేదా స్లీప్‌కు వెళ్ళే ముందు మాత్రమే `NOTE_TRIGGER` ద్వారా కర్నెల్‌కు ప్రవేశిస్తుంది.
- సర్వీస్ క్వాలిటీ ప్లేస్‌మెంట్: `MacTopo` `hw.perflevel*` నుండి పెర్ఫార్మెన్స్ కోర్లు మరియు ఎఫీషియెన్సీ కోర్లను పార్స్ చేస్తుంది, ప్లేస్‌మెంట్ సమయంలో `pthread` సర్వీస్ క్వాలిటీ క్లాస్‌ను సెట్ చేసి, Mach కేష్ అఫినిటీ హింట్‌ను జోడిస్తుంది.
- Optional disk pool: `FsPool` మొదటి file operation వద్ద start అవుతుంది, worker thread `QOS_CLASS_USER_INITIATED` తో performance core లో reside అవుతుంది, synchronous burst లో cross-cluster wakeup latency ను తప్పించుకోవడానికి; core మరియు worker thread మధ్య రెండు 128 byte aligned single-producer single-consumer ring ద్వారా communicate అవుతాయి, ring slot లను single cache line కి limit చేస్తారు (`FsOp` ≤ 48 bytes, `SubJob` మరియు `DoneJob` ≤ 64 bytes), idle `OpenPath` మరియు `IovSet` boxes pool కి తిరిగి వాడుకలోకి వస్తాయి.
- Synchronous destruction: `MacFile` మరియు `MacSock` యొక్క `Drop`, default `file_drop` / `sock_drop` ద్వారా caller thread లోనే descriptor మరియు readiness registration ను release చేస్తుంది, task allocate చేయదు, loop execution మీద కూడా depend అవ్వదు.
- ఆర్థోగోనల్ ఫీచర్ స్లీసింగ్: `net`, `tcp`, `udp`, `uds`, `fs` ప్రతి ఒక్కటి డోర్‌గేటెడ్, ఆన్‌-డిమాండ్గా సముచిత ప్రమితవులను అనుచేస్తాయి.

## ఫీచర్ డోర్‌గేటింగ్

| ఫీచర్ పేరు | పాటు ప్రారంభించబడేవి | కొత్త సామర్థ్యాలు                                                                                   |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| డిఫాల్ట్ ఖాళీ ఫీచర్ | లేదు | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | లేదు     | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, సాకెట్ రెడీనెస్ జాబితా                  |
| `tcp`      | `net`    | `TcpDriver` అమలు, `connectx` ద్వారా కనెక్షన్ స్థాపన, వెక్టార్ పంపింపు/అంకరణ, `kevent64_s::data` సూచన ప్రకారం నిర్వహిత అంకరణ ప్యాకెట్లు |
| `udp`      | `net`    | `UdpDriver` అమలు, 64 ప్యాకెట్ బ్యాచ్ పంపింపు/అంకరణ, ECN పంపింపు/అంకరణ, కనెక్టెడ్ సాకెట్ లక్ష్య ధృవీకరణ |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ద్వారా మల్టీ-హ్యాండుల్ యాటామిక్ పాస్)             |
| `fs`       | లేదు     | `MacFile`, `FsOp`, `FsPool`, సంపూర్ణ అసింక్ ఫైల్ మరియు `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | లేదు     | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/పైప్) మరియు `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | లేదు     | `ShmDriver` మరియు `MacShm` (`shm_open` + `mmap`)                                                   |
| `proc`     | లేదు     | `ProcSpawnDriver` (`posix_spawnp` వైట్‌లిస్ట్ వారసత్వం, `Suspend`/`Resume`/`Kill`)                 |
| `tty`      | లేదు     | `TtyDriver` మరియు `MacRawGuard`                                                                       |
| `signal`   | లేదు     | `SignalDriver` మరియు `MacSignal` (`EVFILT_SIGNAL`)                                                   |

`fs` మరియు `tcp` రెండూ ప్రారంభించినప్పుడు, `MacDriver` అదనంగా `SendFileDriver` ని అమలు చేస్తుంది, Darwin `sendfile` ద్వారా ఫైల్ ఇంటర్వెల్‌లను సాకెట్‌కు పంపిస్తుంది.

## ఫైల్ లేఅౌట్

- `src/lib.rs`: మోడ్యూల్ ఆర్గనైజేషన్, ఫీచర్ డోర్‌గేటింగ్ మరియు క్రేట్ రూట్ పబ్లిక్ ఎక్స్‌పోర్ట్‌లు.
- `src/error.rs`: `MacError` మరియు `io::Error` లకు కాన్వర్షన్.
- `src/topo.rs`: `MacTopo` టోపోలాజీ పార్సింగ్ మరియు సర్వీస్ క్వాలిటీ ప్లేస్‌మెంట్, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: షేర్డ్ వేక్‌ఫుల్ ఫ్లాగ్ మరియు `EVFILT_USER` వేక్‌-అప్ అమలు `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` మరియు `kevent64` ఈవెంట్ లూప్.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, సాకెట్ అడ్రెస్ ఎన్‌కోడింగ్ మరియు రెడీనెస్ వేటింగ్.
- `src/tcp.rs`: `TcpDriver`, `connectx` కనెక్షన్, వెక్టర్ I/O, మేనేజ్డ్ రిసీవ్ మరియు `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` బ్యాచ్‌ప్రోసెసింగ్ మరియు ప్యాక్‌-బై‌-ప్యాక్ ఫాల్‌బ్యాక్.
- `src/uds.rs`: `UdsDriver`, Unix డొమైన్ అడ్రెస్ ఎన్‌కోడింగ్ మరియు పురాతన పాత్ రికలమేషన్.
- `src/fs_pool.rs`: `FsPool`, సింగిల్‌-ప్రొడ్యూసర్ సింగిల్‌-కన్యూమర్ రింగ్, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` మరియు `SendFileDriver`.
- `examples/wake_cancel.rs`: క్రాస్‌-థ్రెడ్ వేక్‌-అప్, ఆక్సిలియరీ డ్రెయిన్, స్టేజ్డ్ సబ్మిషన్ మరియు ఐడిల్ రికలమేషన్ డెమో.

## ఉపయోగం మరియు ఇంటర్‌ఫేస్

కింద పూర్తి రన్నబుల్ ఉదాహరణ `examples/wake_cancel.rs` కు అనుగుణంగా ఉంది:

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

### బేసిక్ డ్రైవర్ మరియు క్రాస్‌-థ్రెడ్ వేక్‌-అప్

- `MacPlatform` `Platform` ని అమలు చేస్తుంది, `probe_topo` `MacTopo` ను పుటకొడుతుంది, `new_driver` కరెంట్ థ్రెడ్‌కు బైండ్‌డ్ `Rc<MacDriver>` మరియు క్రాస్‌-థ్రెడ్ పాస్ చేయదగిన `MacWake` ను సృష్టిస్తుంది. `MacDriver::new` సమానంగా ఉపయోగించదగినది.
- `MacDriver` `IoDriver` ని అమలు చేస్తుంది, `flush_submit`, `submit_wait`, `reclaim_idle` మరియు `local_wake` ని అందిస్తుంది. `submit_wait(None)` పూర్తికావడం, వేక్ లేదా సిగ్నల్ వరకు వేచిపడుతుంది, `Some(d)` వేచిపడు కాలాన్ని పరిమితి చేస్తుంది; `i32::MAX` సెకన్లను దాటే టైమావుట్‌లు ట్రంక్ చేయబడతాయి.
- `MacDriver` లో `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` మరియు `register_aux_drain` అవిష్కృతము. `net` ప్రారంభించిన తర్వాత `ready_live_cnt`, `ready_seg_cnt` అవిష్కృతము; `fs` ప్రారంభించిన తర్వాత `fs_pool_started` మరియు `fs_pool` అవిష్కృతము.
- `AuxDrain::drain` ఈ టర్న్‌లో ప్రాసెస్ చేసిన ఎంట్రీల సంఖ్యను పుటకొడుతుంది. `submit_wait` స్లీప్ ముందు మరియు తిరిగి వచ్చిన తర్వాత రిజిస్టర్ చేయబడిన మూలాలను ఒక్కొక్కసారి డ్రెయిన్ చేస్తుంది, కాబట్టి కోర్ థ్రెడ్ పుష్ చేసిన ఎంట్రీలు టైమర్ వేచిపడకుండా, ఇతర థ్రెడ్లు పుష్ చేసిన ఎంట్రీలు వేక్‌-అప్‌తో సహా తిరిగి వస్తాయి.
- `MacWake` `RemoteWake` ని అమలు చేస్తుంది, `wake` ఏదైనా థ్రెడ్‌లో సమన్వయించవచ్చు. హ్యాండిల్ మూసిన తర్వాత పిలుపులు నూల్‌ఆప్ చేతలుగా మారుతాయి; లక్ష్య లూప్ యాక్టివ్‌గా ఉన్నప్పుడు షేర్డ్ ఫ్లాగ్‌ను మాత్రమే సెట్ చేస్తుంది, లక్ష్య ఐడిల్‌లో ఉన్నప్పుడు మాత్రమే `EVFILT_USER` ను ట్రిగ్గర్ చేస్తుంది.

### టోపోలాజీ ప్రోబ్ మరియు క్లాక్

- `MacTopo` `Topology` ని అమలు చేస్తుంది, `hw.nperflevels` మరియు `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ను చదువుతుంది, లెవల్‌-జీరోని పెర్ఫార్మెన్స్ కోర్‌గా, మిగిలిన వాటిని ఎఫీషియెన్సీ కోర్‌గా మార్క్ చేస్తుంది; ఆ ట్రీ లేనప్పుడు `hw.logicalcpu`, `hw.ncpu` మరియు `hw.physicalcpu` కు ఫాల్‌బ్యాక్ చేస్తుంది.
- `pin_current` కోర్ రకం ప్రకారం `QOS_CLASS_USER_INTERACTIVE` లేదా `QOS_CLASS_UTILITY` ను సెట్ చేసి, `thread_affinity_policy` ద్వారా కేష్ అఫినిటీ ట్యాగ్‌ను రాయడం; `pin_verify` అఫినిటీ పాలసీని చదువుతూ, కర్నెల్ క్వెరీ మద్దతించనప్పుడు థ్రెడ్ సర్వీస్ క్వాలిటీ హింట్‌ను ఉపయోగిస్తుంది.
- `MacClock` `Clock` ని అమలు చేస్తుంది, `now_ns` మరియు `mono_now_ns` రెండూ `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ను చదువుతాయి. ఆ క్లాక్ కమ్‌పేజ్ ద్వారా అందించబడుతుంది, సాంప్లయింగ్ సిస్టమ్ కాల్‌లో ప్రవేశించదు, మరియు ప్రోసెస్ లైఫ్‌టైమ్ యొక్క లోపలిలో మోనోటోనిక్‌గా ఉంటుంది.
- `platform` మోడ్యూల్ macOS బిల్డ్‌లలో మాత్రమే ఉంటుంది, `IS_NATIVE` ఎల్లప్పుడూ నిజం.

### జనరల్ సాకెట్లు మరియు బఫర్లు

`net` ఫీచర్ ప్రారంభించడం అవసరం.

- `UnboundSock` ఒక లూప్‌కు చెందని డెస్క్రిప్టర్‌ను ఎన్‌క్లాప్సులేట్ చేస్తుంది, `AsRawFd` మరియు `AsFd` ని అమలు చేస్తుంది, `domain`, `sock_type` ద్వారా ప్రోటోకాల్ ఫ్యామిలీ మరియు రకాన్ని చూడవచ్చు, మరియు కోర్ల మధ్య బై-వాల్యూ మైగ్రేట్ చేయవచ్చు.
- `MacSock` లూప్ ద్వారా ఆదోప్ట్ చేయబడిన సాకెట్, `raw_fd`, `domain`, `sock_type` మరియు `AsRawFd` ని అందిస్తుంది. ఆ రకం క్రాస్‌-థ్రెడ్ చేయలేదు, డెస్ట్రక్షన్ సమయంలో రెడీ స్లాట్‌ను తిరిగి అందిస్తుంది.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` మరియు `mapped_byte_cnt` ని అందిస్తుంది; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ని అందిస్తుంది, మరియు `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` మరియు `SetLen` ని అమలు చేస్తుంది.
- `MacDriver` `NetDriver` ను implement చేస్తుంది, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` మరియు default `sock_drop` అందిస్తుంది. Newగా create అయిన descriptor లు అన్నీ non-blocking, `FD_CLOEXEC` మరియు `SO_NOSIGPIPE` గా set చేస్తారు, `SockCfg` ప్రకారం address reuse, `TCP_NODELAY`, send/receive buffers మరియు `IPV6_V6ONLY` apply చేస్తాయి.
- అడ్రెస్ ఎన్‌కోడింగ్ `sin_len` లేదా `sin6_len` లో రాయబడుతుంది; డీ-ఎన్‌కోడింగ్ సమయంలో ముందుగా పొడవు అడ్రెస్ ఫ్యామిలీ మరియు సముచిత వేరియంట్‌ను కవర్ చేస్తుందో వెరిఫై చేసి, తర్వాత ఫీల్డ్‌లను చదువుతుంది.

### TCP ట్రాన్స్‌పోర్ట్ మరియు సెండ్-ఫైల్

- `tcp` ఫీచర్ ప్రారంభించిన తర్వాత, `MacDriver` `TcpDriver` ని అమలు చేస్తుంది: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` మరియు `tcp_shutdown`.
- `tcp_connect_with` ముందుగా `connectx` ను పిలిస్తూ మొదటి ప్యాక్‌ను SYN‌తో పంపేలా ప్రయత్నిస్తుంది; కర్నెల్ ఆ పిలుపును అస్వీకరించిందినప్పుడు సాధారణ `connect` మరియు సెండ్ కు రిగ్రెస్ చేస్తుంది. అసింక్రనస్ కనెక్షన్ పూర్తయిన తర్వాత `SO_ERROR` ద్వారా సక్సెస్ మరియు రిజెక్టెడ్‌ను వేరు చేస్తుంది.
- వెక్టర్ I/O `readv` మరియు `writev` ను ఉపయోగిస్తుంది; 16 లేదా తక్కువ `iovec` లు స్టాక్‌పై ఉంచబడతాయి, ఆ పరిమితి దాటినప్పుడు హీప్‌కు మార్చి `IOV_MAX` పరిమితికి లోబడుతాయి. `tcp_send_zc` Darwin లో జీరో-కాపీ పాత్‌తో లేదు, `tcp_send` తో సమానం.
- `tcp_recv_managed` రెడీ ఈవెంట్ తో పొందిన బైట్ హింట్‌ను చదువుతుంది, అవసరమైతే `FIONREAD` మరియు ఒక `MSG_PEEK` ద్వారా రీకాఫర్మ్ చేసి, హింట్‌కు తగినంత కనీస పరిమాణంలో అరెనా బ్లాక్‌ను లాన్‌కు తీసుకుంటుంది; హింట్ నిఖార్సయినప్పుడు అరెనా బ్లాక్‌ను తిరిగి ఇవ్వడం మరియు పునః-స్లీప్ చేయడం.
- `fs` మరియు `tcp` రెండూ ప్రారంభించినప్పుడు, `MacDriver::send_file_fd` మరియు `SendFileDriver::send_file_raw` `sendfile` ద్వారా ఫైల్ ఇంటర్వెల్‌లను తీసుకెళ్తాయి. కర్నెల్ `EAGAIN` లేదా సిగ్నల్ ఇంటర్‌రప్షన్ వేళ కూడా ఇప్పటికే పురోగమింపజేసిన బైట్ల సంఖ్యను రాయడం, లూప్ ఆ ఆధారంగా ఆఫ్‌సెట్‌ను ముందుకు తీసుకెళ్తుంది; జీరో-లెంగ్త్ రిక్వెస్ట్‌లు పిలుపు ముందు నేరే తిరిగి వస్తాయి.

### UDP బ్యాచ్‌ప్రోసెసింగ్ మరియు ECN

`udp` ఫీచర్ ప్రారంభించడం అవసరం.

- `MacDriver` `UdpDriver` ని అమలు చేస్తుంది, సింక్రనస్ కాన్ఫిగరేషన్ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), అసింక్రనస్ సింగిల్-ప్యాకెట్ మరియు బ్యాచ్ I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) మరియు నాన్‌-బ్లాకింగ్ ఫాస్ట్-పాత్‌లు (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) అవిష్కృతము.
- సింగిల్ బ్యాచ్ పరిమితి 64 డేటాగ్రామ్‌లు. `recvmsg_x` మరియు `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ద్వారా మొదటి వినియోగంలో రిజోల్వ్ చేయబడి ప్రోసెస్-స్కోప్‌లో కేషెడ్‌లు; సింబల్ లేనప్పుడు లేదా `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` పుటకొన్నప్పుడు ప్యాక్‌-బై‌-ప్యాక్ ఫాల్‌బ్యాక్ `recvmsg` మరియు `sendmsg` కు. డీబగ్ బిల్డులలో `HIO_MAC_UDP_NO_MSG_X` సెట్ చేయడం ద్వారా ఫాల్‌బ్యాక్ పాత్‌ను ఫోర్స్ చేయవచ్చు.
- `MsghdrX` XNU యొక్క `struct msghdr_x` ప్రకారం డిక్లేర్ చేయబడింది, కాంపైల్‌-టైమ్ యాస్‌షరన్‌లు పబ్లిక్ `msghdr` యొక్క ప్రతి ఫీల్డ్ ఆఫ్‌సెట్ మరియు మొత్తం పరిమాణం, అలైన్‌మెంట్‌ను ఆ నిర్మాణం పై పిన్ చేస్తాయి.
- రిసీవర్ `IP_RECVTOS` లేదా `IPV6_RECVTCLASS` ద్వారా ప్రతి ప్యాకెట్ ట్రాఫిక్ క్లాస్‌ను చదువుతూ, తక్కువ రెండు బిట్లను ECN కోడ్‌పాయింట్‌గా తీసుకుంటుంది; `set_tos_ecn` వరుసగా `IP_TOS` మరియు `IPV6_TCLASS` లో రాయడం.
- కనెక్టెడ్ సాకెట్ల బ్యాచ్ సెండ్ ముందు `getpeername` ద్వారా పీర్‌ను చదువుతూ ప్యాక్‌-బై‌-ప్యాక్ కంపేరన్ చేస్తుంది, మ్యాచ్ కానప్పుడు `EISCONN` ని రిపోర్ట్ చేసి, `sendmsg_x` కనెక్టెడ్ ఫాస్ట్-పాత్‌పై డెస్టీనేషన్ అడ్రెస్‌ను సైలెంట్‌గా ఇగ్నోర్ చేయకుండా కాపాడుతుంది.
- `set_gro` రిక్వెస్ట్‌ను అక్సెప్ట్ చేస్తుందా గ్రూపింగ్‌ను అమలు చేయదు, `gso_max_seg` 1 ను పుటకొడుతుంది; `udp_send_gso` ప్రతి సెగ్‌మెంట్‌ను స్వతంత్ర డేటాగ్రామ్‌గా బ్యాచ్ కాల్‌కు అందిస్తుంది.

### Unix డొమైన్ సాకెట్లు

`uds` ఫీచర్ ప్రారంభించడం అవసరం.

- `MacDriver` `UdsDriver` ని అమలు చేస్తుంది, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` మరియు `uds_shutdown` అవిష్కృతము.
- పాత్ ఖాళీ కాని ఫైల్‌సిస్టమ్ పాత్ అయి ఉండాలి: మొదటి బైట్ NUL గల అబ్‌స్ట్రాక్ట్ నేమ్‌లు అస్వీకరించబడతాయి, ఇంటర్నల్ NUL మరియు పాత్ + ఎండర్ NUL `sun_path` పరిమాణంలో సరిపోలనప్పుడు కూడా ఎర్రర్; ఎన్‌కోడింగ్ సమయంలో `sun_len` రాయబడుతుంది, పరిమాణం అడ్రెస్ ఫ్యామిలీ, పాత్ మరియు ఎండర్ NUL ను కవర్ చేస్తుంది.
- `uds_bind` `EADDRINUSE` గమనించినప్పుడు ముందుగా డేటాగ్రామ్ ప్రోబ్‌ ద్వారా ఆ పాత్‌కు కనెక్ట్ ప్రయత్నిస్తుంది: ఇంకా సాకెట్ ఫైల్‌గా ఉండి `ECONNREFUSED` పుటకొనే పురాతన ఎంట్రీలను మాత్రమే డిలీట్ చేసి రీట్రైలు చేస్తుంది, యాక్టివ్ లిస్టెనర్లు, సాధారణ ఫైల్‌లు, డైరెక్టరీలు మరియు సింబలిక్ లింకులు అలాగే ఉంచబడతాయి.

### ఫైల్ ఆపరేషన్‌లు మరియు డిస్క్ పూల్

`fs` ఫీచర్ ప్రారంభించడం అవసరం.

- `MacFile` `raw_fd`, `AsRawFd` మరియు `Debug` అవిష్కృతము. డెస్క్రిప్టర్ `Rc<OwnedFd>` లో సేవ్ చేయబడుతుంది, ఇన్‌-ఫ్లైట్ ఆపరేషన్లు తమ స్వంత క్లోన్‌లను హోల్డ్ చేస్తాయి, ఫ్యూచర్ క్యాన్సిల్ చేసి హ్యాండిల్ వేసివెయ్యిన తర్వాత కూడా చివరి హోల్డర్ ద్వారా మూసివేత జరుగుతుంది.
- `FsPool` `MacDriver::fs_pool` ద్వారా ఆన్‌-డిమాండ్ ప్రారంభించబడుతుంది. `submit` `FsFuture` పుటకొడుతుంది, `submit_batch` ఇన్‌పుట్ ఆర్డర్‌లో అమర్చబడిన `Vec<FsFuture<R>>` పుటకొడుతుంది, అవిషలు `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` మరియు `worker_qos` ఆబ్జర్వేషన్ కోసం ఉపయోగించబడతాయి.
- `FsOp` `nop`, `callback`, మరియు యాక్టర్ డెస్క్రిప్టర్ మరియు బఫర్లు జీవించాలని అన్వర్తించే అన్‌సేఫ్ కన్‌స్ట్రక్టర్లు `read_at`, `write_at` అవిష్కృతము. ఫ్యూచర్ ముందుగా వేసివెయ్యబడినప్పుడు రింగ్ స్లాట్ క్యాన్సిల్ ఫ్లాగ్‌తో షార్ట్‌-సర్క్యూట్, వదిలిన పెలోడ్ స్లాట్‌తో పక్కన పార్క్ చేయబడుతుంది, కోర్ థ్రెడ్ ఈవెంట్లను డ్రెయిన్ చేసినప్పుడు విడుదల చేయబడుతుంది.
- కోర్ మరియు వర్కర్ థ్రెడ్ల మధ్య రెండు 256-స్లాట్ సింగిల్‌-ప్రొడ్యూసర్ సింగిల్‌-కన్యూమర్ రింగ్‌లు, రెండు ఇండెక్స్‌లు ప్రతి ఒక్కటి 128-బైట్ కేష్ లైన్‌ను ఆక్రమిస్తాయి; వర్కర్ థ్రెడ్ స్లీప్‌కు వెళ్ళే ముందు మరియు కోర్ థ్రెడ్ డోర్‌బెల్‌ను కొట్టే ముందు రెండూ `SeqCst` ఫెన్స్‌లను ఎగ్జిక్యూట్ చేస్తాయి, ARM64 పై స్టోర్ మరియు లోడ్ రీఆర్డరింగ్ వల్ల వేక్‌-అప్ నష్టించకుండా. వర్కర్ థ్రెడ్ ఆపరేషన్ పానిక్‌ను క్యాచ్ చేసి ఎర్రర్ కంప్లిషన్‌ను ప్రకటిస్తుంది, రింగ్ స్లాట్ శాశ్వతంగా కోల్పోకుండా.
- `MacDriver` `FsDriver` ను implement చేస్తుంది: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, మరియు `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin లో `O_DIRECT` లేదు, `direct_supported` నిజాన్ని పుటకొడుతుంది, ఓపెన్ సమయంలో `F_NOCACHE` ద్వారా ఆ డెస్క్రిప్టర్ యొక్క యూనిఫైయ్డ్ బఫర్డ్ కేషింగ్‌ను ఆఫ్ చేస్తుంది, ఆ హింట్‌ను అస్వీకరించడం ఓపెన్‌ను విఫలం చేస్తుంది; `no_cache` కేవలం బెస్ట్-ఎఫర్ట్‌గా కేషింగ్‌ను ఆఫ్ చేయడం. సాధారణ రీడ్/రైట్ వరుసగా `pread` మరియు `pwrite` ద్వారా వర్కర్ థ్రెడ్‌కు అందించబడతాయి, సింగిల్ లెంగ్త్ `i32::MAX` ను దాటదు; `O_APPEND` తో ఉన్న హ్యాండుల్‌లు `write` పై మార్చబడతాయి, ఎందుకంటే XNU `pwrite` పై అపెండ్ సెమెంటిక్స్‌ను వదిలేస్తుంది.
- `file_sync` యొక్క `SyncMode::Data` మరియు `SyncMode::Barrier` `F_BARRIERFSYNC` పాత్‌ను తీసుకుంటాయి, `SyncMode::Full` `F_FULLFSYNC` పాత్‌ను తీసుకుంటుంది; వాల్యూమ్ సంబంధిత కమాండ్‌ను మద్దతించనప్పుడు `fsync` కు ఫాల్‌బ్యాక్. `fs_sync_dir` డైరెక్టరీని `O_DIRECTORY` తో ఓపెన్ చేసి `F_FULLFSYNC` అమలు చేస్తుంది.
- `file_alloc` `F_PREALLOCATE` మరియు `F_PEOFPOSMODE` ద్వారా లక్ష్య ఎండ్‌ వరకు ప్రీ-అలోకేట్ చేస్తుంది, ముందుగా కాంటిగ్యుస్‌నెస్ అడిగి, విఫలమైతే కాంటిగ్యుస్‌నెస్ తీసివేసి రీట్రైలు చేస్తుంది; `file_advise` `F_RDAHEAD` ద్వారా ఆర్డర్డ్ ప్రీ-రీడ్‌ను టోగుల్ చేస్తుంది, `Advise::DontNeed` నేరుగా తిరిగి వస్తుంది.

### నాన్-macOS క్రాస్ బిల్డ్

నాన్-macOS టార్గెట్‌లలో డ్రైవర్, నెట్‌వర్కింగ్ మరియు ఫైల్ మోడ్యూల్‌లు కంపైల్ అవ్వవు, కేవలం `MacError` మరియు `From<MacError> for io::Error` ఎక్స్‌పోర్ట్ చేయబడతాయి, `platform` మోడ్యూల్ కూడా ఉండదు. అప్‌స్ట్రీమ్ వర్క్‌స్పేస్ ఈ విధంగా Linux, Windows మొదలైన పర్యావరణాలలో క్రాస్‌-ప్లాట్‌ఫామ్ కంపైల్ మరియు చెక్‌లను పూర్తి చేసుకోవచ్చు.
