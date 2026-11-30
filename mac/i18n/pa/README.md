[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ਰੱਟਾਈਮ ਦੇ macOS ਬੈਕਐਂਡ, ਜੋ ਸਿੱਧਾ `kqueue` ਦੇ `kevent64` ਇੰਟਰਫੇਸ ਉੱਤੇ ਅਭਿਭਾਸ਼ਿਤ ਹੈ, ਇਹ ਸਿੰਗਲ-ਕੋਰ ਇਕਸੀਕੂਸ਼ਨ ਲੂਪ ਨੂੰ ਟੌਪੋਲੋਜੀ ਅਤੇ ਸਰਵਿਸ ਕੁਆਲਿਟੀ ਮੈਨੇਜਮੈਂਟ, ਕ੍ਰੌਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ, ਸਾਕਟ ਰੇਡੀ ਕੈਸ਼, TCP, UDP, Unix ਡੋਮੇਨ ਸਾਕਟ ਅਤੇ ਓਨ-ਡਿਮਾਂਡ ਸਟਾਰਟ ਫਾਈਲ ਪੂਲ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

macOS ਵਿੱਚ `eventfd` ਨਹੀਂ ਹੈ, ਅਤੇ ਸਾਕਟ ਲਈ ਅਸਿੰਕ੍ਰੋਨਸ ਸਬਮਿਟ ਕਰਨਾ ਵੀ ਸੰਭਵ ਨਹੀਂ। `hio_mac` ਇੱਕ `kqueue` ਡੈਸਕ੍ਰਿਪਟਰ ਨਾਲ ਲੂਪ ਚਲਾਉਂਦਾ ਹੈ; ਸਬਮਿਟ, ਹਾਰਵੈਸਟ ਅਤੇ ਵੇਕਅੱਪ ਸਭ ਇੱਕੋ ਰਾਹ ਉੱਤੇ ਮਿਲਦੇ ਹਨ; ਨਾਰਮਲ ਫਾਈਲਾਂ `kqueue` ਦੁਆਰਾ ਡ੍ਰਾਈਵ ਨਹੀਂ ਕੀਤੀਆਂ ਜਾ ਸਕਦੀਆਂ, ਇਹਨਾਂ ਨੂੰ ਓਨ-ਡਿਮਾਂਡ ਸਟਾਰਟ ਫਾਈਲ ਪੂਲ ਥ੍ਰੈਡ ਨੂੰ ਸੌਂਪਿਆ ਜਾਂਦਾ ਹੈ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਸਿੰਗਲ-ਡਿਸਕ੍ਰਿਪਟਰ ਈਵੈਂਟ ਲੂਪ: ਸਬਮਿਸ਼ਨ, ਰੀਪਿੰਗ ਤੇ ਵੇਕਅੱਪ ਇੱਕੋ `kqueue` ਸਾਂਝਾ ਕਰਦੇ ਹਨ; ਬਦਲਾਅ 128 ਦੇ ਬੈਚ ਵਿੱਚ ਕਰਨਲ ਨੂੰ ਭੇਜੇ ਜਾਂਦੇ ਹਨ ਤੇ `EV_ERROR` ਰਿਸਿੱਪਟ ਪੜ੍ਹੀ ਜਾਂਦੀ ਹੈ, ਈਵੈਂਟ ਬੈਚ ਦੀ ਵੱਧ ਤੋਂ ਵੱਧ ਸੀਮਾ ਵੀ 128 ਹੀ ਹੈ।
- ਏਜ-ਟ੍ਰਿਗਰਡ ਰੇਡੀਨੈਸ: ਪਹਿਲੀ ਵਾਰ ਅਦੋਪਸ਼ਨ ਕਰਦੇ ਸਮੇਂ `EVFILT_READ` ਅਤੇ `EVFILT_WRITE` (`EV_CLEAR`) ਨੂੰ ਸਟੇਸ਼ ਕਰ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ, ਅਗਲੇ `submit_wait` ਚੱਕਰ ਵਿੱਚ ਬੈਚ ਰਜਿਸਟਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਸਟੀਡੀ-ਸਟੇਟ ਰਿਸੀਵ-ਸੈਂਡ ਲਈ ਕੋਈ ਬਦਲਾਅ ਸਬਮਿਟ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ; ਹਰ ਸਾਕਟ `Rc<SockReady>` ਸਿੰਗਲ-ਕੋਰ ਕੈਸ਼ ਨਾਲ ਸਿੱਧਾ ਜੁੜਿਆ ਰਹਿੰਦਾ ਹੈ, ਹੌਟ ਪਾਥ ਵਿੱਚ ਕੋਈ ਲਾਕ ਨਹੀਂ।
- ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ: `MacWake` ਸਾਂਝਾ ਅਵੇਕ ਸੀਨ ਤੇ ਰਜਿਸਟਰਡ `EVFILT_USER` ਰੱਖਦਾ ਹੈ; ਟਾਰਗੇਟ ਲੂਪ ਚੱਲ ਰਿਹਾ ਹੋਵੇ ਤਾਂ ਸਿਰਫ਼ ਸੀਨ ਬਦਲਿਆ ਜਾਂਦਾ ਹੈ, ਟਾਰਗੇਟ ਸਲੀਪ ਵਿੱਚ ਹੋਵੇ ਜਾਂ ਸਲੀਪ 'ਤੇ ਜਾਣਾ ਹੋਵੇ ਤਾਂ `NOTE_TRIGGER` ਨਾਲ ਕਰਨਲ ਵਿੱਚ ਦਾਖਲ ਹੁੰਦਾ ਹੈ।
- ਕੁਆਲਿਟੀ-ਆਫ਼-ਸਰਵਿਸ ਪਲੇਸਮੈਂਟ: `MacTopo` `hw.perflevel*` ਤੋਂ ਪਰਫ਼ਾਰਮੈਂਸ ਕੋਰ ਤੇ ਇਫ਼ਿਸ਼ੀਐਂਸੀ ਕੋਰ ਪਰਸ ਕਰਦਾ ਹੈ, ਪਲੇਸ ਕਰਦੇ ਸਮੇਂ `pthread` ਕੁਆਲਿਟੀ-ਆਫ਼-ਸਰਵਿਸ ਕਲਾਸ ਸੈੱਟ ਕਰਦਾ ਹੈ, ਤੇ Mach ਕੈਸ਼ ਅਫ਼ਿਨਿਟੀ ਹਿੰਟ ਜੋੜਦਾ ਹੈ।
- ਚੁਣਨਯੋਗ ਡਿਸਕ ਪੂਲ: `FsPool` ਪਹਿਲੀ ਫਾਈਲ ਓਪਰੇਸ਼ਨ ਉੱਤੇ ਸਟਾਰਟ ਹੁੰਦਾ ਹੈ, ਵਰਕਰ ਥ੍ਰੈਡ `QOS_CLASS_USER_INITIATED` ਨਾਲ ਪਰਫਾਰਮੈਂਸ ਕੋਰ ਉੱਤੇ ਰਹਿੰਦਾ ਹੈ, ਤਾਂ ਜੋ ਸਿੰਕ੍ਰੋਨਸ ਬਰਸਟ ਨੂੰ ਕ੍ਰੌਸ-ਕਲੱਸਟਰ ਵੇਕਅੱਪ ਡਿਲੇ ਦਾ ਖਰਚਾ ਨਾ ਬਹਾਲ ਕਰਣਾ ਪਵੇ; ਕੋਰ ਅਤੇ ਵਰਕਰ ਥ੍ਰੈਡ ਦੋ 128-ਬਾਈਟ ਅਲਾਈਨਡ ਸਿੰਗਲ-ਪ੍ਰੋਡ਼ਿਊਸਰ ਸਿੰਗਲ-ਕਨਿਊਮਰ ਰਿੰਗ ਰਾਹੀਂ ਸੰਚਾਰ ਕਰਦੇ ਹਨ, ਰਿੰਗ ਸਲਾਟ ਇੱਕ ਕੈਸ਼ ਲਾਈਨ ਵਿੱਚ ਸੀਮਤ ਹੈ (`FsOp` ≤ 48 ਬਾਈਟ, `SubJob` ਅਤੇ `DoneJob` ≤ 64 ਬਾਈਟ); ਖਾਲੀ `OpenPath` ਅਤੇ `IovSet` ਬਾਕਸ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਸਿੰਕ੍ਰੋਨਸ ਡੀਸਟ੍ਰਕਸ਼ਨ: `MacFile` ਅਤੇ `MacSock` ਦੀ `Drop` ਡਿਫੌਲਟ `file_drop` / `sock_drop` ਰਾਹੀਂ ਕਾਲਿੰਗ ਥ੍ਰੈਡ ਉੱਤੇ ਸਿੱਧਾ ਡੈਸਕ੍ਰਿਪਟਰ ਅਤੇ ਰੇਡੀ ਰਜਿਸਟਰ ਛੱਡਦੀ ਹੈ, ਕੋਈ ਟਾਸਕ ਅਲਾਕੇਟ ਨਹੀਂ ਕਰਦੀ, ਨਾ ਹੀ ਲੂਪ ਚੱਲਣ 'ਤੇ ਨਿਰਭਰ ਕਰਦੀ ਹੈ।
- ਓਰਥੋਗੋਨਲ ਫੀਚਰ ਸਲਾਈਸ: `net`, `tcp`, `udp`, `uds`, `fs` ਹਰ ਇੱਕ ਆਪਣਾ ਗੇਟਿੰਗ ਰੱਖਦਾ ਹੈ, ਡਿਮੈਂਡ ਉੱਤੇ ਸੰਬੰਧਿਤ ਪ੍ਰਿਮਿਟਿਵ ਸ਼ਾਮਲ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

## ਫੀਚਰ ਗੇਟਿੰਗ

| ਵਿਸ਼ੇਸ਼ਤਾ ਦਾ ਨਾਂ     | ਸਾਂਝੇ ਤੌਰ 'ਤੇ ਚਾਲੂ | ਨਵੀਆਂ ਸੰਭਾਵਨਾਵਾਂ                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ਡਿਫੌਲਟ ਖਾਲੀ ਵਿਸ਼ੇਸ਼ਤਾ | ਕੋਈ ਨਹੀਂ | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | ਕੋਈ ਨਹੀਂ | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ਸਾਕਿਟ ਰੀਡੀ ਟੇਬਲ                                |
| `tcp`      | `net`    | `TcpDriver` ਨੁਸਾਰ、`connectx` ਕਨੈਕਸ਼ਨ ਬਣਾਉਣਾ、ਵੈਕਟਰ ਸੈਂਡ/ਰਿਸੈਪ、`kevent64_s::data` ਟਿੱਪ ਅਨੁਸਾਰ ਹੁੱਕਡ ਪੈਕਿਟ ਰਿਸੀਵਿੰਗ                    |
| `udp`      | `net`    | `UdpDriver` ਨੁਸਾਰ、64 ਪੈਕਿਟ ਬੈਚ ਸੈਂਡ/ਰਿਸੈਪ、ECN ਸੈਂਡ/ਰਿਸੈਪ、ਕਨੈਕਟਿਡ ਸਾਕਿਟ ਟਾਰਗਟ ਵੈਰੀਫੀਕੇਸ਼ਨ                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` ਮਲਟੀ-ਹੈਂਡਲ ਐਟੋਮਿਕ ਪਾਸ）                                    |
| `fs`       | ਕੋਈ ਨਹੀਂ | `MacFile`、`FsOp`、`FsPool`、ਪੂਰਾ ਅਸਿੰਕਰਨਸ ਫਾਈਲ ਤੇ `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | ਕੋਈ ਨਹੀਂ | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/ਪਾਈਪ）ਤੇ `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | ਕੋਈ ਨਹੀਂ | `ShmDriver` ਤੇ `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | ਕੋਈ ਨਹੀਂ | `ProcSpawnDriver`（`posix_spawnp` ਵਾਈਟ-ਲਿਸਟ ਵਿਰਾਸਤ、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | ਕੋਈ ਨਹੀਂ | `TtyDriver` ਤੇ `MacRawGuard`                                                                         |
| `signal`   | ਕੋਈ ਨਹੀਂ | `SignalDriver` ਤੇ `MacSignal`（`EVFILT_SIGNAL`）                                                     |

ਜਦੋਂ `fs` ਤੇ `tcp` ਦੋਵੇਂ ਇੱਕ ਸਮੇਂ ਆਨ ਹੋਣ, ਤਾਂ `MacDriver` ਵਾਧੇ ਨਾਲ `SendFileDriver` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, Darwin `sendfile` ਰਾਹੀਂ ਫਾਈਲ ਰੇਂਜ ਸਾਕੈਟ ਵਿੱਚ ਭੇਜਦਾ ਹੈ।

## ਫਾਈਲ ਲੇਆਊਟ

- `src/lib.rs`: ਮੋਡਿਊਲ ਸੰਗਠਨ, ਫੀਚਰ ਗੇਟਿੰਗ ਤੇ ਕ੍ਰੇਟ ਰੂਟ ਪਬਲਿਕ ਐਕਸਪੋਰਟ।
- `src/error.rs`: `MacError` ਤੇ `io::Error` ਤੱਕ ਦਾ ਟ੍ਰਾਂਸਫ਼ਰ।
- `src/topo.rs`: `MacTopo` ਟੋਪੋਲੋਜੀ ਪਰਸਿੰਗ ਤੇ ਕੁਆਲਿਟੀ-ਆਫ਼-ਸਰਵਿਸ ਪਲੇਸਮੈਂਟ, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: ਸਾਂਝਾ ਅਵੇਕ ਸੀਨ ਤੇ `EVFILT_USER` ਵੇਕਅੱਪ ਇੰਪਲੀਮੈਂਟੇਸ਼ਨ `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ਤੇ `kevent64` ਈਵੈਂਟ ਲੂਪ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ਸਾਕੈਟ ਪਤਾ ਐਂਕੋਡਿੰਗ ਤੇ ਰੀਡੀਨੈਸ ਵੇਚਿੰਗ।
- `src/tcp.rs`: `TcpDriver`, `connectx` ਕਨੈਕਸ਼ਨ, ਵੈਕਟਰ I/O, ਮੈਨੇਜਡ ਰਿਸਿਵ ਤੇ `sendfile`।
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਤੇ ਪੈਕਟ-ਬਾਈ-ਪੈਕਟ ਫਾਲਬੈਕ।
- `src/uds.rs`: `UdsDriver`, Unix ਡੋਮੇਨ ਪਤਾ ਐਂਕੋਡਿੰਗ ਤੇ ਪੁਰਾਣੇ ਪਾਥ ਰਿਕਲੇਮ।
- `src/fs_pool.rs`: `FsPool`, ਸਿੰਗਲ-ਪ੍ਰੋਡਿਊਸਰ-ਸਿੰਗਲ-ਕੰਜ਼ਿਊਮਰ ਰਿੰਗ, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`: `MacFile`, `FsDriver` ਤੇ `SendFileDriver`।
- `examples/wake_cancel.rs`: ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ, ਅਊਗਡ੍ਰੇਨ, ਟੈਂਪਰੇਰੀ ਸਬਮਿਸ਼ਨ ਤੇ ਆਈਡਲ ਰਿਕਲੇਮ ਦੇਮੋ।

## ਵਰਤੋਂ ਤੇ ਇੰਟਰਫ਼ੇਸ

ਹੇਠਾਂ ਦਿੱਤਾ ਪੂਰਾ ਚੱਲਣ-ਸਮਰੱਥ ਉਦਾਹਰਨ `examples/wake_cancel.rs` ਦੇ ਸਾਂਝੇ ਹਨ:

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

### ਮੂਲ ਡ੍ਰਾਈਵਰ ਤੇ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਵੇਕਅੱਪ

- `MacPlatform` `Platform` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `probe_topo` `MacTopo` ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ, `new_driver` ਕਰੰਟ ਥ੍ਰੈਡ ਨਾਲ ਬੱਧ `Rc<MacDriver>` ਤੇ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਪਾਸ ਕਰਨ-ਸਮਰੱਥ `MacWake` ਬਣਾਉਂਦਾ ਹੈ। `MacDriver::new` ਸਮਾਨ ਤਰੀਕੇ ਨਾਲ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ।
- `MacDriver` `IoDriver` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `flush_submit`, `submit_wait`, `reclaim_idle` ਤੇ `local_wake` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `submit_wait(None)` ਕੰਪਲੀਸ਼ਨ, ਵੇਕਅੱਪ ਜਾਂ ਸਿਗਨਲ ਤੱਕ ਉਡੀਕਦਾ ਹੈ, `Some(d)` ਉਡੀਕ ਦੇ ਸਮੇਂ ਨੂੰ ਮਿਸ਼ਤ ਕਰਦਾ ਹੈ; `i32::MAX` ਸੈਕੰਡ ਤੋਂ ਵੱਧ ਦਾ ਟਾਈਮਐੱਊਟ ਕੱਟਿਆ ਜਾਂਦਾ ਹੈ।
- `MacDriver` 'ਚ ਹੋਰ `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ਤੇ `register_aux_drain` ਹਨ। `net` ਆਨ ਕਰਨ ਤੇ `ready_live_cnt`, `ready_seg_cnt` ਮਿਲਦੇ ਹਨ; `fs` ਆਨ ਕਰਨ ਤੇ `fs_pool_started` ਤੇ `fs_pool` ਮਿਲਦੇ ਹਨ।
- `AuxDrain::drain` ਹਾਲੇਕ ਪਹਿਲੀ ਵਿੱਚ ਪ੍ਰੋਸੈਸ ਹੋਏ ਆਈਟਮਾਂ ਦੀ ਗਿਣਤੀ ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ। `submit_wait` ਸਲੀਪ ਤੋਂ ਪਹਿਲਾਂ ਤੇ ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ ਰਜਿਸਟਰਡ ਸਰੋਤਾਂ ਨੂੰ ਇੱਕ-ਇੱਕ ਵਾਰ ਖਾਲੀ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ ਕੋਰ ਥ੍ਰੈਡ ਦੁਆਰਾ ਟੁੱਕੇ ਗਏ ਆਈਟਮਾਂ ਨੂੰ ਟਾਈਮਰ ਦਾ ਇੰਤਜ਼ਾਰ ਨਹੀਂ ਕਰਨਾ ਪੈਂਦਾ, ਹੋਰ ਥ੍ਰੈਡਾਂ ਦੁਆਰਾ ਟੁੱਕੇ ਆਈਟਮ ਵੇਕਅੱਪ ਨਾਲ ਸਾਂਝੇ ਪਹੁੰਚਦੇ ਹਨ।
- `MacWake` `RemoteWake` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `wake` ਕਿਸੇ ਵੀ ਥ੍ਰੈਡ ਤੋਂ ਕਾਲ ਹੋ ਸਕਦਾ ਹੈ। ਹੈਂਡਲ ਬੰਦ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕਾਲ ਇੱਕ ਖਾਲੀ ਓਪਰੇਸ਼ਨ ਬਣ ਜਾਂਦਾ ਹੈ; ਟਾਰਗੇਟ ਲੂਪ ਚੱਲ ਰਿਹਾ ਹੋਵੇ ਤਾਂ ਸਿਰਫ਼ ਸਾਂਝਾ ਸੀਨ ਸੈੱਟ ਹੁੰਦਾ ਹੈ, ਟਾਰਗੇਟ ਆਈਡਲ ਹੋਵੇ ਤਾਂ ਹੀ `EVFILT_USER` ਟ੍ਰਿਗਰ ਹੁੰਦਾ ਹੈ।

### ਟੋਪੋਲੋਜੀ ਡਿਟੈਕਸ਼ਨ ਤੇ ਕਲਾਕ

- `MacTopo` `Topology` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `hw.nperflevels` ਤੇ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ਪੜ੍ਹਦਾ ਹੈ, ਲੈਵਲ ਜ਼ੀਰੋ ਨੂੰ ਪਰਫ਼ਾਰਮੈਂਸ ਕੋਰ ਤੇ ਬਾਕੀ ਨੂੰ ਇਫ਼ਿਸ਼ੀਐਂਸੀ ਕੋਰ ਚਿੰਨ੍ਹਿਤ ਕਰਦਾ ਹੈ; ਇਹ ਟ੍ਰੀ ਉਪਲੱਬਧ ਨਾ ਹੋਵੇ ਤਾਂ `hw.logicalcpu`, `hw.ncpu` ਤੇ `hw.physicalcpu` 'ਤੇ ਫਾਲਬੈਕ ਕਰਦਾ ਹੈ।
- `pin_current` ਕੋਰ ਕਿਸਮ ਅਨੁਸਾਰ `QOS_CLASS_USER_INTERACTIVE` ਜਾਂ `QOS_CLASS_UTILITY` ਸੈੱਟ ਕਰਦਾ ਹੈ, ਤੇ `thread_affinity_policy` ਨਾਲ ਕੈਸ਼ ਅਫ਼ਿਨਿਟੀ ਲੇਬਲ ਲਿਖਦਾ ਹੈ; `pin_verify` ਅਫ਼ਿਨਿਟੀ ਪਾਲਸੀ ਪੜ੍ਹ ਕੇ ਵੇਖਦਾ ਹੈ, ਕਰਨਲ ਖੋਜ ਨਹੀਂ ਸਮਰੱਥ ਹੋਵੇ ਤਾਂ ਕਰੰਟ ਥ੍ਰੈਡ ਦਾ ਕੁਆਲਿਟੀ-ਆਫ਼-ਸਰਵਿਸ ਹਿੰਟ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।
- `MacClock` `Clock` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `now_ns` ਤੇ `mono_now_ns` ਦੋਵੇਂ `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ਪੜ੍ਹਦੇ ਹਨ। ਇਹ ਕਲਾਕ commpage ਦੁਆਰਾ ਪ੍ਰਦਾਨ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਸੈਂਪਲਿੰਗ ਸਿਸਟਮ ਕਾਲ ਵਿੱਚ ਨਹੀਂ ਜਾਂਦਾ, ਤੇ ਪ੍ਰੋਸੈਸ ਦੇ ਜੀਵਨ-ਕਾਲ ਵਿੱਚ ਮੋਨੋਟੋਨਿਕ ਰਹਿੰਦਾ ਹੈ।
- `platform` ਮੋਡਿਊਲ ਸਿਰਫ਼ macOS ਬੁੱਲਡ ਵਿੱਚ ਹੁੰਦਾ ਹੈ, `IS_NATIVE` ਹਮੇਸ਼ਾ ਸੱਚ ਹੁੰਦਾ ਹੈ।

### ਸਾਧਾਰਨ ਸਾਕੈਟ ਤੇ ਬਫ਼ਰ

`net` ਫੀਚਰ ਆਨ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ।

- `UnboundSock` ਕਿਸੇ ਵੀ ਲੂਪ ਨਾਲ ਅਜੋਖੇ ਡਿਸਕ੍ਰਿਪਟਰਾਂ ਨੂੰ ਇੰਕੈਪਸੂਲੇਟ ਕਰਦਾ ਹੈ, `AsRawFd` ਤੇ `AsFd` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `domain`, `sock_type` ਨਾਲ ਪ੍ਰੋਟੋਕੋਲ ਫ਼ੈਮਿਲੀ ਤੇ ਕਿਸਮ ਵੇਖੀ ਜਾ ਸਕਦੀ ਹੈ, ਤੇ ਕੋਰਾਂ ਵਿੱਚ ਮੁੱਲ-ਅਧਾਰਤ ਸਥਾਨਾਂਤਰ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- `MacSock` ਉਹ ਸਾਕੈਟ ਹੈ ਜੋ ਲੂਪ ਨੇ ਅਪਣਾ ਲਿਆ ਹੈ, `raw_fd`, `domain`, `sock_type` ਤੇ `AsRawFd` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਇਹ ਕਿਸਮ ਕ੍ਰਾਸ-ਥ੍ਰੈਡ ਨਹੀਂ ਜਾ ਸਕਦੀ, ਵਿਨਕਸ਼ਤਿ ਹੋਣ 'ਤੇ ਰੀਡੀਨੈਸ ਸਲਾਟ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ਤੇ `mapped_byte_cnt` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਤੇ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ਤੇ `SetLen` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ।
- `MacDriver` `NetDriver` ਅਭਿਭਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ਅਤੇ ਡਿਫੌਲਟ `sock_drop` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਨਵੇਂ ਡੈਸਕ੍ਰਿਪਟਰਾਂ ਨੂੰ ਇਕਸਾਰ ਨਾਨ-ਬਲਾਕਿੰਗ, `FD_CLOEXEC` ਅਤੇ `SO_NOSIGPIPE` ਸੈੱਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਅਤੇ `SockCfg` ਅਨੁਸਾਰ ਪਾਤਾ ਰੀਊਜ਼, `TCP_NODELAY`, ਰਿਸੀਵ-ਸੈਂਡ ਬੂਫਰ ਅਤੇ `IPV6_V6ONLY` ਲਾਗੂ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਪਤਾ ਐਂਕੋਡਿੰਗ `sin_len` ਜਾਂ `sin6_len` ਵਿੱਚ ਲਿਖੀ ਜਾਂਦੀ ਹੈ; ਡੀਕੋਡਿੰਗ ਸਮੇਂ ਪਹਿਲਾਂ ਲੰਬਾਈ ਦੀ ਜਾਂਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਕਿ ਕੀ ਉਹ ਪਤਾ ਫ਼ੈਮਿਲੀ ਤੇ ਸੰਬੰਧਿਤ ਵੇਰੀਐਂਟ ਨੂੰ ਕਵਰ ਕਰਨ ਲਈ ਕਾਫ਼ੀ ਹੈ, ਫਿਰ ਫੀਲਡ ਪੜ੍ਹੇ ਜਾਂਦੇ ਹਨ।

### TCP ਟ੍ਰਾਂਸਫ਼ਰ ਤੇ ਫਾਈਲ ਭੇਜਣਾ

- `tcp` ਫੀਚਰ ਆਨ ਕਰਨ ਤੇ, `MacDriver` `TcpDriver` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਤੇ `tcp_shutdown`।
- `tcp_connect_with` ਪਹਿਲਾਂ `connectx` ਕਾਲ ਕਰਕੇ ਪਹਿਲਾ ਪੈਕਟ SYN ਨਾਲ ਸਾਂਝਾ ਭੇਜਦਾ ਹੈ; ਕਰਨਲ ਇਸ ਕਾਲ ਨੂੰ ਅੱਖਰ ਦੇਵੇ ਤਾਂ ਆਮ `connect` ਜੋੜ ਕੇ ਭੇਜਣ 'ਤੇ ਫਾਲਬੈਕ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਅਸਿੰਕ੍ਰੋਨਸ ਕਨੈਕਸ਼ਨ ਪੂਰਾ ਹੋਣ 'ਤੇ `SO_ERROR` ਨਾਲ ਸਫ਼ਲਤਾ ਤੇ ਅੱਖਰੀ ਦਾ ਫ਼ਰਕ ਚੁੱਕਿਆ ਜਾਂਦਾ ਹੈ।
- ਵੈਕਟਰ I/O `readv` ਤੇ `writev` ਵਰਤਦਾ ਹੈ; 16 ਤੋਂ ਘੱਟ `iovec` ਸਟੈਕ ਉੱਤੇ ਰਖੇ ਜਾਂਦੇ ਹਨ, ਇਸ ਤੋਂ ਵੱਧ ਹੋਣ 'ਤੇ ਹੀਪ 'ਤੇ ਲਿਜਾਏ ਜਾਂਦੇ ਹਨ ਤੇ `IOV_MAX` ਨਾਲ ਸੀਮਿਤ ਹੁੰਦੇ ਹਨ। `tcp_send_zc` Darwin ਉੱਤੇ ਜ਼ੀਰੋ-ਕਾਪੀ ਰਸਤਾ ਨਹੀਂ, `tcp_send` ਨਾਲ ਇੱਕੋ ਜਿਹਾ ਹੈ।
- `tcp_recv_managed` ਰੀਡੀਨੈਸ ਈਵੈਂਟ ਨਾਲ ਆਏ ਬਾਈਟ ਹਿੰਟ ਨੂੰ ਪੜ੍ਹਦਾ ਹੈ, ਜ਼ਰੂਰਤ ਪੈਣ 'ਤੇ `FIONREAD` ਤੇ ਇੱਕ `MSG_PEEK` ਨਾਲ ਪੁਸ਼ਟੀ ਕਰਦਾ ਹੈ, ਫਿਰ ਹਿੰਟ ਅਨੁਸਾਰ ਸਭ ਤੋਂ ਛੋਟੇ ਸਾਈਜ਼ ਦਾ ਪੂਲ ਬਲਾਕ ਟੁੱਕਦਾ ਹੈ; ਹਿੰਟ ਗਲਤ ਹੋਵੇ ਤਾਂ ਪੂਲ ਬਲਾਕ ਵਾਪਸ ਕਰਕੇ ਦੁਬਾਰਾ ਸਲੀਪ ਕਰਦਾ ਹੈ।
- ਜਦੋਂ `fs` ਤੇ `tcp` ਦੋਵੇਂ ਇੱਕ ਸਮੇਂ ਆਨ ਹੋਣ, ਤਾਂ `MacDriver::send_file_fd` ਤੇ `SendFileDriver::send_file_raw` `sendfile` ਨਾਲ ਫਾਈਲ ਰੇਂਜ ਭੇਜਦੇ ਹਨ। ਕਰਨਲ `EAGAIN` ਜਾਂ ਸਿਗਨਲ ਇੰਟਰਫ਼ਿਰੈਪਟ 'ਤੇ ਵੀ ਚੁੱਕੇ ਬਾਈਟਾਂ ਦੀ ਗਿਣਤੀ ਲਿਖਦਾ ਹੈ, ਲੂਪ ਇਸ ਦੇ ਅਧਾਰ 'ਤੇ ਓਫ਼ਸੈਟ ਆਧਿਕ ਕਰਦਾ ਹੈ; ਜ਼ੀਰੋ ਲੰਬਾਈ ਦੀ ਵਿੰਨਾਸ਼ਤੀ ਕਾਲ ਤੋਂ ਪਹਿਲਾਂ ਹੀ ਵਾਪਸ ਹੋ ਜਾਂਦੀ ਹੈ।

### UDP ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਤੇ ECN

`udp` ਫੀਚਰ ਆਨ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ।

- `MacDriver` `UdpDriver` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ ਸਿੰਕ੍ਰੋਨਸ ਕਨਫ਼ੀਗ੍ਰੇਸ਼ਨ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ਅਸਿੰਕ੍ਰੋਨਸ ਸਿੰਗਲ-ਪੈਕਟ ਤੇ ਬੈਚ I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ਤੇ ਗੈਰ-ਬਲਾਕਿੰਗ ਫਾਸਟ-ਪਾਥ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ਸ਼ਾਮਲ ਹਨ।
- ਇੱਕ ਬੈਚ ਦੀ ਵੱਧ ਤੋਂ ਵੱਧ 64 ਡੈਟਾਗ੍ਰਾਮ ਹੁੰਦੇ ਹਨ। `recvmsg_x` ਤੇ `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ਰਾਹੀਂ ਪਹਿਲੀ ਵਾਰ ਵਰਤੋਂ 'ਤੇ ਪਰਸ ਹੁੰਦੇ ਹਨ ਤੇ ਪ੍ਰੋਸੈਸ ਪੱਧਰ 'ਤੇ ਕੈਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ; ਸਿਮਬੋਲ ਗਾਇਬ ਹੋਵੇ ਜਾਂ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ਫ਼ਿਰਿਆਉਂਦੇ ਹੋਣ ਤਾਂ ਪੈਕਟ-ਬਾਈ-ਪੈਕਟ `recvmsg` ਤੇ `sendmsg` 'ਤੇ ਫਾਲਬੈਕ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਡੀਬੱਗ ਬੁੱਲਡ ਵਿੱਚ `HIO_MAC_UDP_NO_MSG_X` ਸੈੱਟ ਕਰਕੇ ਫਾਲਬੈਕ ਪਾਥ ਨੂੰ ਮਜ਼ਬੂਰੀ ਨਾਲ ਚਲਾਇਆ ਜਾ ਸਕਦਾ ਹੈ।
- `MsghdrX` XNU ਦੇ `struct msghdr_x` ਅਨੁਸਾਰ ਦਿਆਰਿੱਥ ਹੈ, ਕੰਪਾਇਲ-ਟਾਈਮ ਐਸ਼ਰਨ ਪਬਲਿਕ `msghdr` ਦੇ ਹਰ ਫੀਲਡ ਓਫ਼ਸੈਟ ਤੇ ਪੂਰੇ ਢਾਂਚੇ ਦਾ ਸਾਈਜ਼, ਐਲਾਈਨਮੈਂਟ ਉਸ ਢਾਂਚੇ ਨਾਲ ਜੋੜਦੇ ਹਨ।
- ਰਿਸੀਵਿੰਗ ਝਾਉਕੇ `IP_RECVTOS` ਜਾਂ `IPV6_RECVTCLASS` ਰਾਹੀਂ ਹਰ ਪੈਕਟ ਦਾ ਟ੍ਰਾਫ਼ਿਕ ਕਲਾਸ ਪੜ੍ਹਦਾ ਹੈ, ਆਖਰੀ ਦੋ ਬਿੱਟ ਨੂੰ ECN ਕੋਡ-ਪੁਆਇੰਟ ਤੇ ਲਿਆਂਦਾ ਜਾਂਦਾ ਹੈ; `set_tos_ecn` `IP_TOS` ਤੇ `IPV6_TCLASS` ਵਿੱਚ ਵੱਖ-ਵੱਖ ਲਿਖਦਾ ਹੈ।
- ਕਨੈਕਟਿਡ ਸਾਕੈਟ ਲਈ ਬੈਚ ਸੈਂਡਿੰਗ ਪਹਿਲਾਂ `getpeername` ਨਾਲ ਵਿਰੋਧੀ ਪਾਸੇ ਦਾ ਪਤਾ ਪੜ੍ਹਕੇ ਹਰ ਪੈਕਟ ਨਾਲ ਮਿਲਾਉਂਦੀ ਹੈ, ਮੇਚ ਨਾ ਹੋਵੇ ਤਾਂ `EISCONN` ਰਿਪੋਰਟ ਕਰਦੀ ਹੈ, ਇਸ ਨਾਲ `sendmsg_x` ਕਨੈਕਟਿਡ ਫਾਸਟ-ਪਾਥ ਉੱਤੇ ਮੰਜ਼ਿਲ ਪਤਾ ਨੂੰ ਚੁੱਪ-ਚਾਪ ਅੱਖਰ ਨਾ ਦੇਵੇ।
- `set_gro` ਵਿੰਨਾਸ਼ਤੀ ਨੂੰ ਗ੍ਰਹਿਤ ਕਰਦਾ ਹੈ ਪਰ ਮਰਜ਼ ਨਹੀਂ ਚਲਾਉਂਦਾ, `gso_max_seg` 1 ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ; `udp_send_gso` ਹਰ ਸੈਗਮੈਂਟ ਨੂੰ ਵੱਖ ਡੈਟਾਗ੍ਰਾਮ ਵਜੋਂ ਬੈਚ ਕਾਲ ਲੱਗਾਉਂਦਾ ਹੈ।

### Unix ਡੋਮੇਨ ਸਾਕੈਟ

`uds` ਫੀਚਰ ਆਨ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ।

- `MacDriver` `UdsDriver` ਇੰਪਲੀਮੈਂਟ ਕਰਦਾ ਹੈ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- ਪਾਥ ਗੈਰ-ਖਾਲੀ ਫਾਈਲ-ਸਿਸਟਮ ਪਾਥ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ: ਪਹਿਲਾ ਬਾਈਟ NUL ਹੋਣ ਵਾਲੇ ਐਬਸਟ੍ਰੈਕਟ ਨਾਮ ਅੱਖਰੇ ਜਾਂਦੇ ਹਨ, ਅੰਦਰੂਨੀ NUL ਤੇ ਪਾਥ ਨਾਲ ਖੱਤਮ NUL ਨੂੰ `sun_path` ਦੀ ਲੰਬਾਈ ਵਿੱਚ ਨਾ ਆਉਣਾ ਵੀ ਗਲਤੀ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ; ਐਂਕੋਡਿੰਗ ਸਮੇਂ `sun_len` ਲਿਖੀ ਜਾਂਦੀ ਹੈ, ਲੰਬਾਈ ਪਤਾ ਫ਼ੈਮਿਲੀ, ਪਾਥ ਤੇ ਖੱਤਮ NUL ਨੂੰ ਕਵਰ ਕਰਦੀ ਹੈ।
- `uds_bind` `EADDRINUSE` ਮਿਲਣ 'ਤੇ ਪਹਿਲਾਂ ਡੈਟਾਗ੍ਰਾਮ ਪ੍ਰੋਬ ਨਾਲ ਉਸ ਪਾਥ ਨਾਲ ਕਨੈਕਟ ਕਰਦਾ ਹੈ: ਸਿਰਫ਼ ਉਹ ਪੁਰਾਣੇ ਐਂਟਰੀ ਜੋ ਅਜੇ ਵੀ ਸਾਕੈਟ ਫਾਈਲ ਹਨ ਤੇ `ECONNREFUSED` ਫ਼ਿਰਿਆਉਂਦੇ ਹਨ, ਉਹਨਾਂ ਨੂੰ ਮਿਟਾ ਕੇ ਦੁਬਾਰਾ ਕੋਸ਼ਿਸ਼ ਕੀਤੀ ਜਾਂਦੀ ਹੈ; ਚੱਲ ਰਹੇ ਲਿਸਟਨਰ, ਰਿਗੂਲਰ ਫਾਈਲਾਂ, ਡਾਇਰੈਕਟਰੀ ਤੇ ਸਿਮਬੋਲਿਕ ਲਿੰਕ ਅਤੇ ਰਹਿੰਦੇ ਹਨ।

### ਫਾਈਲ ਓਪਰੇਸ਼ਨ ਤੇ ਡਿਸਕ ਪੂਲ

`fs` ਫੀਚਰ ਆਨ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ।

- `MacFile` `raw_fd`, `AsRawFd` ਤੇ `Debug` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਡਿਸਕ੍ਰਿਪਟਰ `Rc<OwnedFd>` ਵਿੱਚ ਰੱਖੇ ਜਾਂਦੇ ਹਨ, ਚੱਲ ਰਹੇ ਓਪਰੇਸ਼ਨ ਆਪਣਾ ਕਲੋਨ ਰੱਖਦੇ ਹਨ, ਫਿਊਚਰ ਰੱਦ ਕਰਕੇ ਹੈਂਡਲ ਛੱਡਣ ਤੋਂ ਬਾਅਦ ਵੀ ਅੰਤਿਮ ਧਾਰਕ ਦੇਸ਼ਤ ਕਰਦਾ ਹੈ।
- `FsPool` `MacDriver::fs_pool` ਰਾਹੀਂ ਡਿਮੈਂਡ ਉੱਤੇ ਸ਼ੁਰੂ ਹੁੰਦਾ ਹੈ। `submit` `FsFuture` ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ, `submit_batch` ਇਨਪੁਟ ਕ੍ਰਮ ਅਨੁਸਾਰ ਵਿਵਸਥਿਤ `Vec<FsFuture<R>>` ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ, ਜਿਸਦਾ ਆਉਟਪੁੱਟ `(FsOutcome, R)` ਹੁੰਦਾ ਹੈ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ਤੇ `worker_qos` ਨਿਰੀਖਣ ਲਈ ਵਰਤੇ ਜਾਂਦੇ ਹਨ।
- `FsOp` `nop`, `callback`, ਤੇ ਕੋਲਰ ਨੂੰ ਡਿਸਕ੍ਰਿਪਟਰ ਤੇ ਬਫ਼ਰ ਜਿਊਂਦੇ ਰੱਖਣ ਦੀ ਜ਼ਿੰਮੇਵਾਰੀ ਰੱਖਣ ਵਾਲੇ ਅਨਸੇਫ਼ ਡੈਫ਼ਟਰ `read_at`, `write_at` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਫਿਊਚਰ ਅਗਲੇ-ਫੁਰਤੇ ਛੱਡਿਆ ਜਾਵੇ ਤਾਂ ਰਿੰਗ ਸਲਾਟ ਰੱਦ-ਸੀਨ 'ਤੇ ਸ਼ਾਰਟ-ਸਰਕਿਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਰੱਦ ਕੀਤਾ ਲੋਡ ਸਲਾਟ ਕੋਲ ਖੜ੍ਹਾ ਰਹਿੰਦਾ ਹੈ, ਕੋਰ ਥ੍ਰੈਡ ਕੰਪਲੀਸ਼ਨ ਈਵੈਂਟ ਖਾਲੀ ਕਰਦੇ ਸਮੇਂ ਛੱਡਦਾ ਹੈ।
- ਕੋਰ ਤੇ ਵਰਕਰ ਥ੍ਰੈਡਾਂ ਵਿੱਚਕਾਰ ਦੋ 256-ਸਲਾਟ ਸਿੰਗਲ-ਪ੍ਰੋਡਿਊਸਰ-ਸਿੰਗਲ-ਕੰਜ਼ਿਊਮਰ ਰਿੰਗਾਂ ਹਨ, ਦੋਵੇਂ ਇੰਡੈਕਸ ਇੱਕ-ਇੱਕ 128-ਬਾਈਟ ਕੈਸ਼ ਲਾਈਨ 'ਤੇ ਰਹਿੰਦੇ ਹਨ; ਵਰਕਰ ਥ੍ਰੈਡ ਸਲੀਪ ਵਿੱਚ ਜਾਣ ਤੋਂ ਪਹਿਲਾਂ ਤੇ ਕੋਰ ਥ੍ਰੈਡ ਡੋਰਬੈਲ ਵੱਟਾਉਣ ਤੋਂ ਪਹਿਲਾਂ ਦੋਵੇਂ `SeqCst` ਫੈਂਸ ਚਲਾਉਂਦੇ ਹਨ, ਤਾਂ ਜੋ ARM64 ਉੱਤੇ ਸਟੋਰ ਤੇ ਲੋਡ ਦੀ ਰੀਆਰੇਂਜਿੰਗ ਨਾਲ ਵੇਕਅੱਪ ਨਾ ਖੋਜ਼ ਜਾਵੇ। ਵਰਕਰ ਥ੍ਰੈਡ ਓਪਰੇਸ਼ਨ ਦੇ ਪੈਨਿਕ ਨੂੰ ਟੱਕ ਕੇ ਗਲਤੀ-ਕੰਪਲੀਸ਼ਨ ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, ਤਾਂ ਜੋ ਰਿੰਗ ਸਲਾਟ ਕਈ ਵਾਰੀ ਗੁਆਚੇ ਨਾ।
- `MacDriver` `FsDriver` ਅਭਿਭਾਸ਼ਿਤ ਕਰਦਾ ਹੈ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਡਿਫੌਲਟ `file_drop`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin ਵਿੱਚ `O_DIRECT` ਨਹੀਂ ਹੈ, `direct_supported` ਸੱਚ ਫ਼ਿਰਿਆਉਂਦਾ ਹੈ, ਖੋਲ੍ਹਣ 'ਤੇ `F_NOCACHE` ਨਾਲ ਉਹ ਡਿਸਕ੍ਰਿਪਟਰ ਦਾ ਯੂਨਾਈਫ਼ਾਈਡ ਬਫ਼ਰ ਕੈਸ਼ ਬੰਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਇਹ ਹਿੰਟ ਅੱਖਰ ਦੇਣਾ ਖੋਲ੍ਹਣ ਨੂੰ ਫ਼ੇਲ੍ਹ ਕਰਵਾ ਦਿੰਦਾ ਹੈ; `no_cache` ਸਿਰਫ਼ ਕੋਸ਼ਿਸ਼ ਕਰ ਕੇ ਕੈਸ਼ ਬੰਦ ਕਰਦਾ ਹੈ। ਰਿਗੂਲਰ ਪੜ੍ਹਨ-ਲਿਖਣ `pread` ਤੇ `pwrite` ਰਾਹੀਂ ਵਰਕਰ ਥ੍ਰੈਡ ਲੱਗਾਇਆ ਜਾਂਦਾ ਹੈ, ਇੱਕ ਵਾਰੀ ਦੀ ਲੰਬਾਈ `i32::MAX` ਤੋਂ ਵੱਧ ਨਹੀਂ; `O_APPEND` ਵਾਲੇ ਹੈਂਡਲ `write` 'ਤੇ ਬਦਲੇ ਜਾਂਦੇ ਹਨ, ਕਿਉਂਕਿ XNU `pwrite` 'ਤੇ ਅਪੈਂਡ ਸੈਮੈਂਟਿਕ ਛੱਡ ਦਿੰਦਾ ਹੈ।
- `file_sync` ਵਿੱਚ `SyncMode::Data` ਤੇ `SyncMode::Barrier` `F_BARRIERFSYNC` ਵਰਤਦੇ ਹਨ, `SyncMode::Full` `F_FULLFSYNC` ਵਰਤਦਾ ਹੈ; ਵੋਲੂਮ ਸੰਬੰਧਿਤ ਕਮਾਂਡ ਨਹੀਂ ਸਮਰੱਥ ਹੋਵੇ ਤਾਂ `fsync` 'ਤੇ ਫਾਲਬੈਕ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `fs_sync_dir` `O_DIRECTORY` ਨਾਲ ਡਾਇਰੈਕਟਰੀ ਖੋਲ੍ਹ ਕੇ `F_FULLFSYNC` ਚਲਾਉਂਦਾ ਹੈ।
- `file_alloc` `F_PREALLOCATE` ਤੇ `F_PEOFPOSMODE` ਨਾਲ ਟਾਰਗੇਟ ਔਚ ਤੱਕ ਰਿਜ਼ਰਵ ਕਰਦਾ ਹੈ, ਪਹਿਲਾਂ ਕੰਟੀਨਿਊਸਿਟੀ ਮੰਗਦਾ ਹੈ, ਫ਼ੇਲ੍ਹ ਹੋਣ 'ਤੇ ਕੰਟੀਨਿਊਸਿਟੀ ਛੱਡ ਕੇ ਦੁਬਾਰਾ ਕੋਸ਼ਿਸ਼ ਕਰਦਾ ਹੈ; `file_advise` `F_RDAHEAD` ਨਾਲ ਸੀਕੁਐਂਸ਼ੀਅਲ ਪ੍ਰੀ-ਰੀਡ ਟੌਗਲ ਕਰਦਾ ਹੈ, `Advise::DontNeed` ਸਿੱਧਾ ਵਾਪਸ ਹੁੰਦਾ ਹੈ।

### ਗੈਰ-macOS ਕ੍ਰਾਸ ਬੁੱਲਡ

ਗੈਰ-macOS ਟਾਰਗੇਟ 'ਤੇ ਡ੍ਰਾਈਵਰ, ਨੈੱਟਵਰਕ ਤੇ ਫਾਈਲ ਮੋਡਿਊਲ ਕੰਪਾਇਲ ਨਹੀਂ ਹੁੰਦੇ, ਸਿਰਫ਼ `MacError` ਤੇ `From<MacError> for io::Error` ਐਕਸਪੋਰਟ ਹੁੰਦੇ ਹਨ, `platform` ਮੋਡਿਊਲ ਵੀ ਨਹੀਂ ਹੁੰਦਾ। ਇਸ ਕਰਕੇ ਉੱਪਰਲਾ ਵਰਕਸਪੇਸ Linux, Windows ਆਦਿ ਮਾਹੌਲਾਂ ਵਿੱਚ ਕ੍ਰਾਸ-ਪਲੈਟਫ਼ਾਰਮ ਕੰਪਾਈਲੇਸ਼ਨ ਤੇ ਚੈਕ ਚੁੱਕ ਸਕਦਾ ਹੈ।
