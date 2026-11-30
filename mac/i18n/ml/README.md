[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio റട്ടൈമിന്റെ macOS ബാക്ക്എൻഡ്, `kqueue`-ന്റെ `kevent64` ഇന്റർഫേസിനെ നേരിട്ട് അടിസ്ഥാനമാക്കി നിർമ്മിച്ചതാണ്; ഏക-ബാൾബ് എക്സിക്യൂഷൻ ലൂപ്പിന് ടോപോളജിയും സർവീസ്-ക്വാളിറ്റി മാനേജ്മെന്റും, ക്രോസ്-ത്രേഡ് വെക്കപ്പും, സോക്കറ്റ് റെഡിനസ് കേഷും, TCP, UDP, Unix ഡൊമെയ്ൻ സോക്കറ്റുകളും, ഓൺ-ഡിമാൻഡ് ഫയൽ പൂളും നൽകുന്നു.

macOS-ൽ `eventfd` ഇല്ല; സോക്കറ്റുകൾക്ക് അസിങ്ക്രൊണസ് സബ്മിഷൻ ആരംഭിക്കാനും കഴിയില്ല. `hio_mac` ഒരൊറ്റ `kqueue` ഡിസ്ക്രിപ്റ്റർ ഉപയോഗിച്ച് ലൂപ്പ് കൈകാര്യം ചെയ്യുന്നു; സബ്മിഷൻ, ഹാർവസ്റ്റിംഗ്, വെക്കപ്പ് എന്നിവെല്ലാം ഒരേ പാതയിലേക്ക് എത്തിക്കുന്നു; സാധാരണ ഫയലുകൾ `kqueue`-ഉടെ പ്രവർത്തിപ്പിക്കാൻ കഴിയില്ല, അതുകൊണ്ട് ഓൺ-ഡിമാൻഡ് ഫയൽ പൂൽ ത്രേഡുകൾക്ക് ഹാൻഡ്ഓവർ ചെയ്യുന്നു.

## പ്രധാന ഫീച്ചറുകൾ

- Single-descriptor event loop: submit, harvest, wakeup എന്നിവ ഒരേ `kqueue` shared; changes 128-ൽ batches ആയി kernel-ലേക്ക് hand off ചെയ്ത് `EV_ERROR` receipts വായിക്കുന്നു; event batch limit-വും 128 തന്നെ.
- ഇഡ്ജ്-ട്രിഗ്ഗർഡ് റെഡിനസ്: ആദ്യത്തെ അഡോപ്ഷനിൽ `EVFILT_READ` ഉം `EVFILT_WRITE` (`EV_CLEAR`) ഉം താത്കാലികമായി ശേഖരിച്ചിടുന്നു; അടുത്ത റൗണ്ട് `submit_wait`-ലൊപ്പം ബാറ്റ്ച്ച് സബ്മിഷൻ വഴി റെജിസ്റ്റർ ചെയ്യുന്നു; സ്റ്റെഡി-സ്റ്റേറ്റ് I/O-വിൽ മാറ്റങ്ങൾ സബ്മിറ്റ് ചെയ്യില്ല; ഓരോ സോക്കറ്റും `Rc<SockReady>` ഏക-ബാൾബ് കഷിലേക്ക നേരിട്ട് ബാൻഡ് ചെയ്തിരിക്കുന്നു, ഹോട്ട് പാത്ത് ലോക്ക്-ഫ്രീ.
- Cross-thread wakeup: `MacWake` shared awake flag-ും registered `EVFILT_USER` ഉം hold ചെയ്യുന്നു; target loop running ആണെങ്കിൽ flag മാറ്റം മാത്രം; target sleeping or about to sleep ആകുമ്പോൾ `NOTE_TRIGGER` ഉപയോഗിച്ച് kernel-ലേക്ക് enter ചെയ്യുന്നു.
- QoS placement: `MacTopo` `hw.perflevel*`-ൽ performance cores ഉം efficiency cores ഉം parse ചെയ്യുന്നു; placement-ൽ `pthread` QoS class set ചെയ്യുന്നു, Mach cache affinity hints-ും attach ചെയ്യുന്നു.
- ഓപ്ഷണൽ ഡിസ്ക്ക് പൂൽ: `FsPool` ആദ്യ ഫയൽ ഓപ്പറേഷനിൽ ആരംഭിക്കുന്നു; വർക്കർ ത്രേഡുകൾ `QOS_CLASS_USER_INITIATED`-ൽ പ്രഫോർമൻസ് കോറുകളിൽ പ്രവർത്തിക്കുന്നു, സിങ്ക്രണസ് ബർസ്റ്റിന്റെ ക്രോസ്-ക്ലസ്റ്റർ വെക്കപ്പ് ഡിലേ പേയ് ചെയ്യാതിരിക്കാൻ; കോറും വർക്കർ ത്രേഡുകളും 128-ബൈറ്റ് അലൈനഡ് രണ്ട് സിംഗിൾ-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ റിംഗുകളിലൂടെ സംവദിക്കുന്നു; റിംഗ് സോട്ടുകൾ ഒരൊറ്റ കാഷ് ലൈനിനുള്ളിലേക്ക് പരിധിപ്പെടുത്തിയിരിക്കുന്നു (`FsOp` ≤ 48 ബൈറ്റ്, `SubJob` ഉം `DoneJob` ≤ 64 ബൈറ്റ്), നിലയ്ക്കുന്ന `OpenPath` ഉം `IovSet` ബോക്സുകളും പൂലിലേക്ക് തിരിച്ച് പരിചലനം ചെയ്യുന്നു.
- സിംക്രണസ് ഡിസ്ട്രക്ഷൻ: `MacFile` ഉം `MacSock`-ഉം `Drop`-ൽ ഡെഫോൾട്ട് `file_drop` / `sock_drop` വഴി കാളിംഗ് ത്രേഡിൽ ഡിസ്ക്രിപ്റ്ററുകളും റെഡിനസ് റെജിസ്ട്രേഷനുകളും നേരിട്ട് റിലീസ് ചെയ്യുന്നു; ടാസ്കുകൾ അലോക്കേറ്റ് ചെയ്യില്ല, ലൂപ്പ് പ്രവർത്തിക്കണമെന്ന ആശ്രയ്യത ഇല്ല.
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` individually gated; on-demand corresponding primitives introduce ചെയ്യുന്നു.

## Feature gates

| ഫീച്ചർ പേര്   | ഒപ്പം ഏക്ടീവ് | പുതിയ സവിശേഷതകൾ                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ഡിഫോൾട്ട് ശൂന്യ ഫീച്ചർ | ഇല്ല  | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | ഇല്ല  | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、സോക്കറ്റുകളുടെ തയ്യാർ ടേബിൾ              |
| `tcp`      | `net`    | `TcpDriver` ഇംപ്ലിമെന്റേഷൻ、`connectx` കോൺക്ഷൻ സ്ഥാപനം、വെക്ടർ റിസീവ്/സെൻഡ്、`kevent64_s::data` അനുസരിച്ച് മാനേജ് ചെയ്ത റിസീവ് പാക്കറ്റുകൾ |
| `udp`      | `net`    | `UdpDriver` ഇംപ്ലിമെന്റേഷൻ、64 പാക്കറ്റ് ബാച്ച് റിസീവ്/സെൻഡ്、ECN റിസീവ്/സെൻഡ്、കോൺക്ട്ഡ് സോക്കറ്റിന്റെ ഡസ്റ്റിനേഷൻ പരിശോധന |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` മൾട്ടി-ഹാൻഡിൾ അറ്റോമിക് പാസ്）                    |
| `fs`       | ഇല്ല  | `MacFile`、`FsOp`、`FsPool`、പൂർണ്ണ അസിങ്ക്രണസ് ഫയൽ ഓപ്പറേഷനുകളും `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch`    | ഇല്ല  | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/പൈപ്പ്） ഉം `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | ഇല്ല  | `ShmDriver` ഉം `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | ഇല്ല  | `ProcSpawnDriver`（`posix_spawnp` വൈറ്റ്‌ലിസ്റ്റ് ഇൻഹെറിച്ചൻസ്、`Suspend`/`Resume`/`Kill`）          |
| `tty`      | ഇല്ല  | `TtyDriver` ഉം `MacRawGuard`                                                                         |
| `signal`   | ഇല്ല  | `SignalDriver` ഉം `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` ഉം `tcp` ഉം both enabled ആകുമ്പോൾ, `MacDriver` extra `SendFileDriver` implement ചെയ്യുന്നു; Darwin `sendfile` ഉപയോഗിച്ച് file ranges socket-ലേക്ക് send ചെയ്യുന്നു.

## File layout

- `src/lib.rs`: module organization, feature gates, crate root public exports.
- `src/error.rs`: `MacError` ഉം `io::Error`-ലേക്കുള്ള conversion.
- `src/topo.rs`: `MacTopo` topology parsing & QoS placement, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: shared awake flag & `EVFILT_USER` wakeup impl `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` & `kevent64` event loop.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket address encoding & readiness wait.
- `src/tcp.rs`: `TcpDriver`, `connectx` connect, vector I/O, managed receive & `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` batch processing & per-packet fallback.
- `src/uds.rs`: `UdsDriver`, Unix domain address encoding & stale path recovery.
- `src/fs_pool.rs`: `FsPool`, SPSC rings, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` & `SendFileDriver`.
- `examples/wake_cancel.rs`: cross-thread wakeup, aux drain, staged submit & idle reclaim demo.

## Usage & interface

താഴെ പറയുന്ന fully runnable example `examples/wake_cancel.rs`-ന് corresponding:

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

### Base driver & cross-thread wakeup

- `MacPlatform` `Platform` implement ചെയ്യുന്നു; `probe_topo` `MacTopo` return ചെയ്യുന്നു; `new_driver` current thread-ൽ bound `Rc<MacDriver>` ഉം cross-thread passable `MacWake` ഉം create ചെയ്യുന്നു. `MacDriver::new` equivalent.
- `MacDriver` `IoDriver` implement ചെയ്യുന്നു; `flush_submit`, `submit_wait`, `reclaim_idle`, `local_wake` നൽകുന്നു. `submit_wait(None)` completion, wakeup, or signal വരെ wait; `Some(d)` wait duration limit; `i32::MAX` seconds-തിലേക്ക് truncate ചെയ്യുന്നു.
- `MacDriver`-ൽ `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, `register_aux_drain` ഉണ്ട്. `net` enabled ആകുമ്പോൾ `ready_live_cnt`, `ready_seg_cnt`; `fs` enabled ആകുമ്പോൾ `fs_pool_started` & `fs_pool`.
- `AuxDrain::drain` current round-ൽ processed entries count return ചെയ്യുന്നു. `submit_wait` sleeping-െക്കും return-ലും registered sources drain ചെയ്യുന്നു; അതുകൊണ്ട് core thread push ചെയ്യുന്ന entries timer wait ചെയ്്യാനുള്ളതല്ല, other threads push ചെയ്യുന്ന entries wakeup-ലേക്ക് reach ചെയ്യുന്നു.
- `MacWake` `RemoteWake` implement ചെയ്യുന്നു; `wake` any thread-ൽ call ചെയ്യാം. Handle drop ചെയ്ത ശേഷം call no-op; target loop running ആണെങ്കിൽ shared flag set മാത്രം, target idle ആകുമ്പോൾ `EVFILT_USER` trigger ചെയ്യുന്നു.

### Topology probing & clock

- `MacTopo` `Topology` implement ചെയ്യുന്നു; `hw.nperflevels` ഉം `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` read ചെയ്യുന്നു; level zero-നെ performance cores, rest efficiency cores എന്നിങ്ങനെ label ചെയ്യുന്നു; tree ലഭ്യമല്ലെങ്കിൽ `hw.logicalcpu`, `hw.ncpu`, `hw.physicalcpu`-ലേക്ക് fallback.
- `pin_current` core type അനുസരിച്ച് `QOS_CLASS_USER_INTERACTIVE` or `QOS_CLASS_UTILITY` set ചെയ്യുന്നു; `thread_affinity_policy` ഉപയോഗിച്ച് cache affinity label write ചെയ്യുന്നു. `pin_verify` affinity policy read back ചെയ്യുന്നു; kernel query support ഇല്ലെങ്കിൽ current thread-ന്റെ QoS hint ഉപയോഗിക്കുന്നു.
- `MacClock` `Clock` implement ചെയ്യുന്നു; `now_ns` ഉം `mono_now_ns`-ഉം `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` read ചെയ്യുന്നു. Clock commpage-ൽ നിന്ന് provide ചെയ്യുന്നു, sampling system call-ലേക്ക് enter ചെയ്യാറില്ല, process lifetime-ൽ monotonic.
- `platform` module macOS builds-ൽ മാത്രം exists; `IS_NATIVE` always true.

### General socket & buffer

`net` feature enable ചെയ്യാം.

- `UnboundSock` loop-ൽ adopt ചെയ്യാത്ത descriptor-നെ wrap ചെയ്യുന്നു; `AsRawFd` & `AsFd` implement; `domain`, `sock_type` ഉപയോഗിച്ച് protocol family & type view; core-കൾക്കിടയിൽ by-value move.
- `MacSock` loop-ൽ adopt ചെയ്ത socket; `raw_fd`, `domain`, `sock_type`, `AsRawFd` നൽകുന്നു. Cross-thread possible അല്ല; drop ചെയ്യുമ്പോൾ readiness slot return ചെയ്യുന്നു.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, `mapped_byte_cnt` നൽകുന്നു; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` നൽകുന്നു, `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, `SetLen` implement.
- `MacDriver` `NetDriver` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` എന്നിവയും ഡെഫോൾട്ട് `sock_drop`-ഉം നൽകുന്നു. പുതിയ ഡിസ്ക്രിപ്റ്ററുകൾ ഏകകൃതമായി നോൺ-ബ്ലോക്കിംഗ്, `FD_CLOEXEC`, `SO_NOSIGPIPE` ആക്കി സെറ്റ് ചെയ്യുന്നു; `SockCfg`-ൽ പ്രകാരം എഡ്രസ്സ് റീയൂസ്, `TCP_NODELAY`, I/O ബഫറുകൾ, `IPV6_V6ONLY` എന്നിവ അപ്ലൈ ചെയ്യുന്നു.
- Address encoding `sin_len` or `sin6_len`-ൽ write; decoding-ൽ length sufficient അല്ലെന്ന് confirm ചെയ്ത് address family & corresponding variant read ചെയ്യുന്നു.

### TCP transport & send file

- `tcp` feature enabled ആകുമ്പോൾ, `MacDriver` `TcpDriver` implement ചെയ്യുന്നു: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`.
- `tcp_connect_with` `connectx`-നെ prefer ചെയ്ത് first packet SYN-ലേക്ക് send; kernel reject ചെയ്യുമ്പോൾ regular `connect` + send-ലേക്ക് fallback. Async connect complete ആകുമ്പോൾ `SO_ERROR` ഉപയോഗിച്ച് success & rejection distinguish ചെയ്യുന്നു.
- Vector I/O `readv` & `writev` use; 16-ൽ കുറവ് `iovec` stack-ൽ, അതിലധികം heap-ലേക്ക് move & `IOV_MAX` limit. `tcp_send_zc` Darwin-ൽ zero-copy path ഇല്ല, `tcp_send`-ൽ equivalent.
- `tcp_recv_managed` readiness event-ൽ byte hint read; `FIONREAD` & `MSG_PEEK` ഉപയോഗിച്ച് verify; hint അനുസരിച്ച് minimum size pool block borrow; hint miss ചെയ്യുമ്പോൾ pool block return & re-sleep.
- `fs` & `tcp` both enabled ആകുമ്പോൾ, `MacDriver::send_file_fd` & `SendFileDriver::send_file_raw` `sendfile` ഉപയോഗിച്ച് file ranges move ചെയ്യുന്നു. Kernel `EAGAIN` or signal interrupt-ലും advanced bytes count write ചെയ്യുന്നു; loop അനുസരിച്ച് offset advance; zero-length requests call-െക്കും direct return.

### UDP batch & ECN

`udp` feature enable ചെയ്യാം.

- `MacDriver` `UdpDriver` implement; sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet & batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Single batch limit 64 datagrams. `recvmsg_x` & `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ഉപയോഗിച്ച് first use-ൽ resolve & per-process cache; symbol missing or `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` return ചെയ്യുമ്പോൾ per-packet `recvmsg` & `sendmsg` fallback. Debug builds-ൽ `HIO_MAC_UDP_NO_MSG_X` set ചെയ്താൽ fallback path force.
- `MsghdrX` XNU-യുടെ `struct msghdr_x` പ്രകാരം declared; compile-time assertions public `msghdr`-ന്റെ each field offset & overall size/alignment pin ചെയ്യുന്നു.
- Receiver `IP_RECVTOS` or `IPV6_RECVTCLASS` ഉപയോഗിച്ച് per-packet traffic class read, low 2 bits ECN codepoints; `set_tos_ecn` `IP_TOS` & `IPV6_TCLASS`-ൽ write.
- Connected socket batch send-ൽ `getpeername` ഉപയോഗിച്ച് peer read & per-packet compare; mismatch-ൽ `EISCONN` report, `sendmsg_x` connected fast path-ൽ destination silently ignore ചെയ്്യാതിരിക്കാൻ.
- `set_gro` request accept ചെയ്യുന്നു പക്ഷേ merging execute ചെയ്യാറില്ല; `gso_max_seg` 1 return; `udp_send_gso` each segment independent datagram ആയി batch call-ലേക്ക് send.

### Unix domain sockets

`uds` feature enable ചെയ്യാം.

- `MacDriver` `UdsDriver` implement; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` നൽകുന്നു.
- Path non-empty filesystem path ആകണം: first byte NUL abstract names reject; internal NUL & path + trailing NUL `sun_path` length-ൽ fit ചെയ്യാത്തത് error; encoding-ൽ `sun_len` write, length address family, path, trailing NUL cover ചെയ്യുന്നു.
- `uds_bind` `EADDRINUSE` receive ചെയ്യുമ്പോൾ datagram probe ഉപയോഗിച്ച് path-ലേക്ക് connect: socket file ആയി മാത്രം `ECONNREFUSED` return ചെയ്യുന്ന stale entries delete & retry; active listeners, regular files, directories, symlinks unchanged.

### File operations & disk pool

`fs` feature enable ചെയ്യാം.

- `MacFile` `raw_fd`, `AsRawFd`, `Debug` നൽകുന്നു. Descriptors `Rc<OwnedFd>`-ൽ store; in-flight operations own clones hold; future cancel & handle drop ചെയ്താലും last holder close ചെയ്യുന്നു.
- `FsPool` `MacDriver::fs_pool` on-demand start. `submit` `FsFuture` return; `submit_batch` input order-ൽ `Vec<FsFuture<R>>` return; outputs `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, `worker_qos` observation-ന്.
- `FsOp` `nop`, `callback`, & caller-ന് descriptor & buffer alive confirm ചെയ്്യാൻ വേണ്ട unsafe constructors `read_at`, `write_at`. Future early drop ചെയ്യുമ്പോൾ ring slot cancel flag short-circuit; abandoned payload slot-ൽ park, core thread drain complete events-ൽ release.
- Core & worker threads-ക്കിടയിൽ two 256-slot SPSC rings; two indexes each 128-byte cache line hold; worker thread sleep-െക്കും & core thread knock-െക്കും `SeqCst` fence execute, ARM64-ൽ store/load reorder-ൽ wakeup loss prevent. Worker threads operation panic capture & error completion publish, ring slot permanent loss prevent.
- `MacDriver` `FsDriver` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ഡെഫോൾട്ട് `file_drop`, തുടർന്ന് `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-ൽ `O_DIRECT` ഇല്ല; `direct_supported` true return; open-ൽ `F_NOCACHE` ഉപയോഗിച്ച് unified buffer cache off; hint reject ചെയ്താൽ open fail; `no_cache` best-effort cache off. Regular I/O `pread` & `pwrite` ഉപയോഗിച്ച് worker threads-ലേക്ക്; single length `i32::MAX`-ൽ അധികമല്ല; `O_APPEND` handles `write` use, XNU `pwrite`-ൽ append semantics drop ചെയ്യുന്നതുകൊണ്ട്.
- `file_sync`-ൽ `SyncMode::Data` & `SyncMode::Barrier` `F_BARRIERFSYNC` use; `SyncMode::Full` `F_FULLFSYNC` use; volume support ഇല്ലെങ്കിൽ `fsync`-ലേക്ക് fallback. `fs_sync_dir` `O_DIRECTORY` ഉപയോഗിച്ച് directory open & `F_FULLFSYNC` execute.
- `file_alloc` `F_PREALLOCATE` & `F_PEOFPOSMODE` ഉപയോഗിച്ച് target end-ലേക്ക് reserve; first contiguous, fail-െങ്കിൽ contiguity drop & retry; `file_advise` `F_RDAHEAD` sequential pread toggle; `Advise::DontNeed` direct return.

### Non-macOS cross-build

Non-macOS targets-ൽ driver, network, file modules compile ചെയ്യാറില്ല; `MacError` & `From<MacError> for io::Error` മാത്രം export; `platform` module exists ചെയ്യില്ല. Upper workspace Linux, Windows etc. environments-ൽ cross-platform compile & check complete ചെയ്്യാം.
