[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime ର macOS backend, `kqueue` ର `kevent64` interface ଉପରେ ସିଧାସଳଖ ଭାବରେ ନିର୍ମିତ, single-core execution loop କୁ topology ଓ QoS management, cross-thread wakeup, socket readiness cache, TCP, UDP, Unix domain socket ଓ on-demand file pool ପ୍ରଦାନ କରେ।

macOS ରେ `eventfd` ନାହିଁ, socket ଉପରେ async submit ମଧ୍ୟ କରାଯାଇପାରେ ନାହିଁ। `hio_mac` ଏକ `kqueue` descriptor ଦ୍ୱାରା loop ବହନ କରେ; submit, harvest ଓ wakeup ସମସ୍ତ ଗୋଟିଏ ମାତ୍ର path କୁ ମିଳିତ ହୁଏ; regular file `kqueue` ଦ୍ୱାରା drive କରାଯାଇପାରେ ନାହିଁ, on-demand file pool thread କୁ ଭାରସାମ୍ୟ ଦିଆଯାଏ।

## ମୂଳ ଲକ୍ଷଣ

- Single-descriptor event loop: submit, harvest, ଓ wakeup ସମସ୍ତେ ek hi `kqueue` ବ୍ୟବହାର କରନ୍ତି; changes 128 items-ରେ batch କରାଇ kernel-କୁ ଦିଆଯାଏ ଓ `EV_ERROR` receipt ପଢ଼ାଯାଏ, event batch maximum ମଧ୍ୟ 128 ଅଟେ।
- Edge-triggered readiness: ପ୍ରଥମ adopt ସମୟରେ `EVFILT_READ` ଓ `EVFILT_WRITE` (`EV_CLEAR`) stash କରାଯାଏ, ପରବର୍ତ୍ତୀ `submit_wait` round ରେ batch register କରାଯାଏ, steady-state I/O କୁ change submit କରାଯାଏ ନାହିଁ; ପ୍ରତ୍ୟେକ socket `Rc<SockReady>` single-core cache ସହିତ direct link, hot path lock-free।
- Cross-thread wakeup: `MacWake` shared awake flag ଓ registered `EVFILT_USER` hold କରେ; target loop running ଅବସ୍ଥାରେ କେବଳ flag modify କରାଯାଏ, target dormant କିମ୍ବା about-to-dormant ଅବସ୍ଥାରେ `NOTE_TRIGGER` ମାଧ୍ୟମରେ kernel-କୁ enter କରାଯାଏ।
- Quality-of-service placement: `MacTopo` `hw.perflevel*` ରୁ performance cores ଓ efficiency cores parse କରେ; placement ସମୟରେ `pthread` QoS class set କରେ ଓ Mach cache affinity hint attach କରେ।
- Optional disk pool: `FsPool` ପ୍ରଥମ file operation ସମୟରେ start ହୁଏ, worker thread `QOS_CLASS_USER_INITIATED` ରେ performance core ଉପରେ resident ରହେ, sync burst ପାଇଁ cross-cluster wakeup latency pay କରାଯାଏ ନାହିଁ; core ଓ worker thread ଦୁଇଟି 128 byte aligned single-producer single-consumer ring ଦ୍ୱାରା communicate କରେ, ring slot single cache line ରେ ସୀମିତ (`FsOp` ≤ 48 bytes, `SubJob` ଓ `DoneJob` ≤ 64 bytes), free `OpenPath` ଓ `IovSet` box pool କୁ ଫେରାଯାଏ।
- Sync destructor: `MacFile` ଓ `MacSock` ର `Drop` call thread ରେ ସିଧାସଳଖ default `file_drop` / `sock_drop` ମାଧ୍ୟମରେ descriptor ଓ readiness registration release କରେ, task allocate କରେ ନାହିଁ, loop running ର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ।
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` — ପ୍ରତ୍ୟେକ gated; on-demand ଅଭିଯୋଗୀ primitives introduce କରାଯାଏ।

## Feature gating

| ଫିଚର ନାମ     | ସହ-ସକ୍ରିୟ | ନୂତନ ସୁବିଧା                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ମୂଳଦୃତ୍ ଖାଲି ଫିଚର | ନାହିଁ       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | ନାହିଁ       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ସୋକେଟ୍ ପ୍ରସ୍ତୁତି ତାଲିକା                                |
| `tcp`      | `net`    | `TcpDriver` କାର୍ଯ୍ୟକରଣ, `connectx` ଦ୍ୱାରା ସଂଯୋଗ ସୃଷ୍ଟି, ଭେକ୍ଟର ପ୍ରଦାନ/ଗ୍ରହଣ, `kevent64_s::data` ସୂଚନା ଅନୁସାରେ ପ୍ରଶାସିତ ଗ୍ରହଣ                    |
| `udp`      | `net`    | `UdpDriver` କାର୍ଯ୍ୟକରଣ, ୬୪ ପ୍ୟାକେଟ୍ ବ୍ୟାଚ୍ ପ୍ରଦାନ/ଗ୍ରହଣ, ECN ପ୍ରଦାନ/ଗ୍ରହଣ, ସଂଯୁକ୍ତ ସୋକେଟ୍‌ର ଲକ୍ଷ୍ୟ ସଠିକତା ଯାଞ୍ଚ                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ବହୁ ହ୍ୟାଣ୍ଡଲ୍ ପରମାଣୁକ ପରିବହନ)                                    |
| `fs`       | ନାହିଁ       | `MacFile`, `FsOp`, `FsPool`, ସମ୍ପୂର୍ଣ୍ଣ ଅସିଂକ୍ରୋନସ୍ ଫାଇଲ୍ ଏବଂ `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | ନାହିଁ       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ପାଇପ୍) ଏବଂ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | ନାହିଁ       | `ShmDriver` ଏବଂ `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | ନାହିଁ       | `ProcSpawnDriver` (`posix_spawnp` ଶୂନ-ତାଲିକା ଉତ୍ତରାଧିକାର, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | ନାହିଁ       | `TtyDriver` ଏବଂ `MacRawGuard`                                                                         |
| `signal`   | ନାହିଁ       | `SignalDriver` ଏବଂ `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` ଓ `tcp` ଉଭା on କଲେ, `MacDriver` ଅତିରିକ୍ତକରି `SendFileDriver` implement କରେ; Darwin `sendfile` ଦ୍ୱାରା file ranges-କୁ sockets-କୁ send କରେ।

## File layout

- `src/lib.rs`: module organization, feature gating, ଓ crate root public exports।
- `src/error.rs`: `MacError` ଓ `io::Error` କୁ conversion।
- `src/topo.rs`: `MacTopo` topology parsing ଓ QoS placement, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: shared awake flag ଓ `EVFILT_USER` wakeup implementation `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ଓ `kevent64` event loop।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket address encoding ଓ readiness waiting।
- `src/tcp.rs`: `TcpDriver`, `connectx` connection, vector I/O, managed receive, ଓ `sendfile`।
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` batch processing ଓ per-packet fallback।
- `src/uds.rs`: `UdsDriver`, Unix domain address encoding ଓ stale path reclamation।
- `src/fs_pool.rs`: `FsPool`, single-producer single-consumer ring, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`: `MacFile`, `FsDriver` ଓ `SendFileDriver`।
- `examples/wake_cancel.rs`: cross-thread wakeup, auxiliary drain, staged submit, ଓ idle reclamation demonstration।

## Usage ଓ interface

ନିମ୍ନଲିଖିତ complete runnable example `examples/wake_cancel.rs` ସହିତ correspond କରେ:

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

### Basic driver ଓ cross-thread wakeup

- `MacPlatform` `Platform` implement କରେ, `probe_topo` `MacTopo` return କରେ, `new_driver` current thread-ରେ bind `Rc<MacDriver>` ଓ cross-thread passable `MacWake` create କରେ। `MacDriver::new` equivalent ଭାବେ available।
- `MacDriver` `IoDriver` implement କରେ, `flush_submit`, `submit_wait`, `reclaim_idle`, ଓ `local_wake` provide କରେ। `submit_wait(None)` completion, wakeup, କିମ୍ବା signal ପର୍ଯ୍ୟନ୍ତ wait କରେ; `Some(d)` wait duration restrict କରେ; `i32::MAX` second-ତୁ ଅଧିକ timeout truncated ହୁଏ।
- `MacDriver`-ରେ `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, ଓ `register_aux_drain` ମଧ୍ୟ ଅଛି। `net` on କଲେ `ready_live_cnt`, `ready_seg_cnt` available; `fs` on କଲେ `fs_pool_started` ଓ `fs_pool` available।
- `AuxDrain::drain` current round-ରେ processed entries count return କରେ। `submit_wait` dormant ହେବା ପୂର୍ବରୁ ଓ return ପରେ registered sources-କୁ drain କରେ, ତେଣୁ core thread-ରେ pushed entries-କୁ timer wait କରିବାକୁ ପଡ଼େ ନାହିଁ, ଅନ୍ୟା threads-ରେ pushed entries wakeup-ସହିତ arrive କରନ୍ତି।
- `MacWake` `RemoteWake` implement କରେ, `wake` କୌଣସି thread-ରେ call କରାଯାଇପାରେ। Handle close ହେଲେ call no-op ହୁଏ; target loop running ଅବସ୍ଥାରେ କେବଳ shared flag set ହୁଏ, target idle ଅବସ୍ଥାରେ `EVFILT_USER` trigger ହୁଏ।

### Topology probing ଓ clock

- `MacTopo` `Topology` implement କରେ, `hw.nperflevels` ଏବଂ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ପଢ଼େ; level zero-କୁ performance cores ଭାବରେ mark କରେ, ଅନ୍ୟା-କୁ efficiency cores ଭାବରେ; tree missing ହେଲେ `hw.logicalcpu`, `hw.ncpu`, ଓ `hw.physicalcpu`-କୁ fallback କରେ।
- `pin_current` core type ଅନୁଯାୟୀ `QOS_CLASS_USER_INTERACTIVE` କିମ୍ବା `QOS_CLASS_UTILITY` set କରେ, ଏବଂ `thread_affinity_policy` ଦ୍ୱାରା cache affinity tag write କରେ; `pin_verify` affinity policy read-back କରେ, kernel query support ନାହିଁ ହେଲେ current thread-ର QoS hint ବ୍ୟବହାର କରେ।
- `MacClock` `Clock` implement କରେ, `now_ns` ଓ `mono_now_ns` ଉଭା `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ପଢ଼ନ୍ତି। ଏହି clock commpage ଦ୍ୱାରା provided; sampling system call-ରେ enter ହୁଏ ନାହିଁ, ଏବଂ process lifetime-ରେ monotonic ରହେ।
- `platform` module କେବଳ macOS build-ରେ exists; `IS_NATIVE` always true।

### Generic sockets ଓ buffers

`net` feature on କରିବା ଦରକାର।

- `UnboundSock` ek hi loop-କୁ belong କରନ୍ତା ନାହିଁ descriptor-କୁ wrap କରେ, `AsRawFd` ଓ `AsFd` implement କରେ, `domain`, `sock_type` ଦ୍ୱାରା protocol family ଓ type dekhାଯାଇପାରେ, ଓ cores ମଧ୍ୟରେ by-value migrate ହୁଏ।
- `MacSock` ek hi loop ଦ୍ୱାରା adopted socket; `raw_fd`, `domain`, `sock_type`, ଓ `AsRawFd` provide କରେ। ଏହି type cross-thread ହୁଏ ନାହିଁ; destruct ସମୟରେ readiness slot return ହୁଏ।
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, ଓ `mapped_byte_cnt` provide କରେ; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` provide କରେ, ଏବଂ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, ଓ `SetLen` implement କରେ।
- `MacDriver` `NetDriver` implement କରେ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ଓ default `sock_drop` ପ୍ରଦାନ କରେ। ନୂତନ descriptor ସମସ୍ତ non-blocking, `FD_CLOEXEC` ଓ `SO_NOSIGPIPE` ରେ set ହୁଏ, `SockCfg` ଅନୁଯାୟୀ address reuse, `TCP_NODELAY`, I/O buffer ଓ `IPV6_V6ONLY` apply ହୁଏ।
- Address encoding `sin_len` କିମ୍ବା `sin6_len`-ରେ write ହୁଏ; decoding ସମୟରେ ପ୍ରଥମେ length enough ହେଉଛି କି validation କରାଯାଏ, ତାପରେ fields ପଢ଼ାଯାଏ।

### TCP transport ଓ file sending

- `tcp` feature on କଲେ, `MacDriver` `TcpDriver` implement କରେ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, ଓ `tcp_shutdown`।
- `tcp_connect_with` preferentially `connectx` call କରେ ଓ first packet-କୁ SYN-ସହିତ send କରେ; kernel call refuse କଲେ regular `connect` + send-କୁ fallback କରେ। Async connection complete ହେଲେ `SO_ERROR` ଦ୍ୱାରା success ଓ refusal distinguish କରାଯାଏ।
- Vector I/O `readv` ଓ `writev` ବ୍ୟବହାର କରେ; 16 ଟି ପର୍ଯ୍ୟନ୍ତ `iovec` stack-ରେ, beyond heap-କୁ move ହୁଏ ଓ `IOV_MAX` limit-ରେ bound ହୁଏ। `tcp_send_zc` Darwin-ରେ zero-copy path ନାହିଁ, `tcp_send`-ସହିତ same।
- `tcp_recv_managed` readiness event-ସହିତ carried byte hint ପଢ଼େ; ଦରକାର ହେଲେ `FIONREAD` ଓ ek hi `MSG_PEEK`-ରେ re-check କରେ, ତାପରେ hint-ଅନୁଯାୟୀ minimum-size pool block borrow କରେ; hint miss ହେଲେ pool block return କରେ ଓ re-dormant ହୁଏ।
- `fs` ଓ `tcp` ଉଭା on କଲେ, `MacDriver::send_file_fd` ଓ `SendFileDriver::send_file_raw` `sendfile` ଦ୍ୱାରା file ranges-କୁ transfer କରନ୍ତି। Kernel `EAGAIN` କିମ୍ବା signal interruption-ରେ ମଧ୍ୟ progressed bytes count write କରେ, loop offset-କୁ advance କରେ; zero-length request call ପୂର୍ବରୁ direct return ହୁଏ।

### UDP batching ଓ ECN

`udp` feature on କରିବା ଦରକାର।

- `MacDriver` `UdpDriver` implement କରେ, sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ଓ batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), ଓ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ସହିତ।
- Ek hi batch maximum 64 datagrams। `recvmsg_x` ଓ `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ଦ୍ୱାରା first use-ରେ resolve କରାଯାଏ ଓ process-ରେ cache ହୁଏ; symbol missing କିମ୍ବା `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` return କଲେ per-packet fallback `recvmsg` ଓ `sendmsg` କରାଯାଏ। Debug build-ରେ `HIO_MAC_UDP_NO_MSG_X` set କରି fallback path force କରାଯାଇପାରେ।
- `MsghdrX` XNU-ର `struct msghdr_x` ଅନୁଯାୟୀ declared; compile-time assertion public `msghdr`-ର each field offset ଓ overall size, alignment-କୁ structure-ରେ pin କରେ।
- Receiver `IP_RECVTOS` କିମ୍ବା `IPV6_RECVTCLASS` ଦ୍ୱାରା per-packet traffic class ପଢ଼େ, low 2 bits-କୁ ECN codepoint ଭାବରେ ନେଏ; `set_tos_ecn` `IP_TOS` ଓ `IPV6_TCLASS`-ରେ write କରେ।
- Connected socket-ର batch send-ରେ ପ୍ରଥମେ `getpeername` ଦ୍ୱାରା peer ପଢ଼ାଯାଏ ଓ per-packet compare କରାଯାଏ; mismatch-ରେ `EISCONN` report ହୁଏ, `sendmsg_x` connected fast path-ରେ destination address-କୁ silently ignore କରିବାରୁ avoid କରାଯାଏ।
- `set_gro` request accept କରେ କିନ୍ତୁ merging execute କରେ ନାହିଁ; `gso_max_seg` 1 return କରେ; `udp_send_gso` each segment-କୁ independent datagram ଭାବରେ batch call-କୁ hand over କରେ।

### Unix domain sockets

`uds` feature on କରିବା ଦରକାର।

- `MacDriver` `UdsDriver` implement କରେ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, ଓ `uds_shutdown` provide କରେ।
- Path non-empty filesystem path ହେବା ଦରକାର: first byte NUL abstract name reject ହୁଏ, internal NUL ଓ path+trailing NUL `sun_path`-ରେ fit ନାହିଁ କଲେ ମଧ୍ୟ error; encoding-ରେ `sun_len` write ହୁଏ, length address family, path, ଓ trailing NUL-କୁ cover କରେ।
- `uds_bind` `EADDRINUSE` encounter କଲେ datagram probe ଦ୍ୱାରା path-କୁ connect କରେ: socket file ଓ `ECONNREFUSED` return କରୁଥିବା stale entries delete ହୋଇ retry ହୁଏ; active listeners, regular files, directories, symbolic links unchanged ରହନ୍ତି।

### File operations ଓ disk pool

`fs` feature on କରିବା ଦରକାର।

- `MacFile` `raw_fd`, `AsRawFd`, ଓ `Debug` provide କରେ। Descriptor `Rc<OwnedFd>`-ରେ stored; in-flight operations own clone hold କରନ୍ତି, future cancelled ଓ handle dropped ହେଲେ final owner close କରେ।
- `FsPool` `MacDriver::fs_pool` ଦ୍ୱାରା on-demand start ହୁଏ। `submit` `FsFuture` return କରେ, `submit_batch` input order-ରେ `Vec<FsFuture<R>>` return କରେ, output ଉଭା `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, ଓ `worker_qos` observation-ପାଇଁ।
- `FsOp` `nop`, `callback`, ଓ caller-କୁ descriptor ଓ buffer lifetime guarantee କରିବାକୁ ଦେଇଥିବା unsafe constructors `read_at`, `write_at` provide କରେ। Future early dropped ହେଲେ ring slot cancel flag-ରେ short-circuit ହୁଏ; abandoned payload slot-ଠାରେ parked ହୁଏ, core thread drain complete events ସମୟରେ release କରେ।
- Core ଓ worker threads ମଧ୍ୟରେ two 256-slot single-producer single-consumer rings; two indexes each 128-byte cache line hold କରନ୍ତି। Worker thread dormant ହେବା ପୂର୍ବରୁ ଓ core thread doorbell ring-କୁ ପୂର୍ବରୁ `SeqCst` fence execute ହୁଏ, ARM64-ରେ store-load reordering ଦ୍ୱାରା wakeup miss-କୁ avoid କରେ। Worker thread operation panic capture କରେ ଓ error completion publish କରେ, ring slot permanently lost ହେବାରୁ avoid କରେ।
- `MacDriver` `FsDriver` implement କରେ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, ସହିତ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin-ରେ `O_DIRECT` ନାହିଁ; `direct_supported` true return କରେ, open-ରେ `F_NOCACHE` ଦ୍ୱାରା descriptor-ର unified buffer cache off କରେ, hint refuse କଲେ open fail ହୁଏ; `no_cache` best-effort cache off କରେ। Regular reads/writes `pread` ଓ `pwrite` ଦ୍ୱାରା worker threads-କୁ hand over ହୁଏ, single length `i32::MAX`-ତୁ ଅଧିକ ହୁଏ ନାହିଁ; `O_APPEND`-ସହିତ handles `write` ବ୍ୟବହାର କରନ୍ତି, କାରଣ XNU `pwrite`-ରେ append semantics drop କରେ।
- `file_sync`-ର `SyncMode::Data` ଓ `SyncMode::Barrier` `F_BARRIERFSYNC` path ନିଏ, `SyncMode::Full` `F_FULLFSYNC` path ନିଏ; volume command support ନାହିଁ ହେଲେ `fsync`-କୁ fallback କରେ। `fs_sync_dir` directory-କୁ `O_DIRECTORY`-ରେ open କରି `F_FULLFSYNC` execute କରେ।
- `file_alloc` `F_PREALLOCATE` ଓ `F_PEOFPOSMODE` ଦ୍ୱାରା target end ପର୍ଯ୍ୟନ୍ତ reserve କରେ, ପ୍ରଥମେ contiguous ଦାଏ, fail ହେଲେ contiguity remove କରି retry କରେ; `file_advise` `F_RDAHEAD` ଦ୍ୱାରା sequential pre-read toggle କରେ, `Advise::DontNeed` direct return କରେ।

### Non-macOS cross-build

Non-macOS targets-ରେ driver, network, file modules compile ହୁଏ ନାହିଁ; କେବଳ `MacError` ଓ `From<MacError> for io::Error` export ହୁଏ, `platform` module ମଧ୍ୟ exists ନାହିଁ। Upper workspace Linux, Windows, ଓ ଅନ୍ୟା environments-ରେ cross-platform compilation ଓ checking complete କରିପାରେ।
