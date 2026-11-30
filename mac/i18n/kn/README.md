[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ರನ್ನಟೈಮ್‌ನ macOS ಬ್ಯಾಕೆಂಡ್, `kqueue` ನ `kevent64` ಇಂಟರ್‌ಫೇಸ್ ಮೇಲೆ ನೇರವಾಗಿ ಕಾರ್ಯನಿರ್ವಹಿಸುವಂತೆ ರಚಿಸಲಾಗಿದೆ; ಸಿಂಗಲ್-ಕೋರ್ ಎಕ್ಸಿಷನ್ ಲೂಪ್‌ಗೆ ಟೋಪಾಲಜಿ ಮತ್ತು ಸರ್ವಿಸ್ ಕ್ವಾಲಿಟಿ ನಿರ್ವಹಣೆ, ಕ್ರಾಸ್-ಥ್ರೀಡ್ ಎಚ್ಚರಿಕೆ, ಸಾಕೆಟ್ ರೆಡಿ ಕ್ಯಾಶ್, TCP, UDP, Unix ಡೋಮೇನ್ ಸಾಕೆಟ್‌ಗಳು ಹಾಗೂ ಆವಶ್ಯಕತೆಗೆ ಪ್ರಾರಂಭಿಸುವ ಫೈಲ್ ಪೂಲ್‌ಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ.

macOS ನಲ್ಲಿ `eventfd` ಇಲ್ಲ, ಸಾಕೆಟ್‌ಗಳ ಮೇಲೆ ಅಸಿಂಕ್ರನಸ್ ಸಬ್ಮಿಟ್ ಮಾಡಲೂ ಸಾಧ್ಯವಿಲ್ಲ. `hio_mac` ಒಂದು `kqueue` ಡಿಸ್ಕ್ರಿಪ್ಟರ್ ಮೂಲಕ ಲೂಪ್‌ನ್ನು ಸಂಭಿಸುತ್ತದೆ; ಸಬ್ಮಿಟ್, ಪರಿಣಾಮ-ಸಂಗ್ರಹ ಮತ್ತು ಎಚ್ಚರಿಕೆ ಇವೆಲ್ಲವೂ ಒಂದೇ ಪಥಕ್ಕೆ ಸಂಕುಚಿತಗೊಳ್ಳುತ್ತವೆ; ಸಾಮಾನ್ಯ ಫೈಲ್‌ಗಳನ್ನು `kqueue` ಸಂಚಾಲಿಸಲಾಗದು, ಆವಶ್ಯಕತೆಗೆ ಪ್ರಾರಂಭಿಸುವ ಫೈಲ್ ಪೂಲ್ ಥ್ರೀಡ್‌ಗಳಿಗೆ ವಹಿಸಲಾಗುತ್ತದೆ.

## ಮುಖ್ಯ ಗುಣಗಳು

- ಏಕ-ಡಿಸ್ಕ್ರಿಪ್ಟರ್ ಇವೆಂಟ್ ಲೂಪ್: ಸಬ್ಮಿಟ್, ಹಾರ್ವೆಸ್ಟ್ ಮತ್ತು ವೇಕ್‌ಅಪ್ ಒಂದೇ `kqueue` ಅನ್ನು ಪಾಲು ಮಾಡುತ್ತವೆ; ಬದಲಾವಣೆಗಳನ್ನು 128 ಬ್ಯಾಚ್‌ಗಳಲ್ಲಿ ಕರ್ನಲ್‌ಗೆ ಪಂಪು ಮಾಡಲಾಗುತ್ತದೆ ಮತ್ತು `EV_ERROR` ಪ್ರತಿಕ್ರಿಯೆ ಓದಲಾಗುತ್ತದೆ, ಇವೆಂಟ್ ಬ್ಯಾಚ್ ಮಿತಿ ಕೂಡ 128.
- ಎಜ್-ಟ್ರಿಗರ್ಡ್ ರೆಡಿನೆಸ್: ಮೊದಲ ಅಳವಡಿಕೆಯಲ್ಲಿ `EVFILT_READ` ಮತ್ತು `EVFILT_WRITE` (`EV_CLEAR`) ಅನ್ನು ತಾಕಾಲಿಕವಾಗಿ ಉಳಿಸಿಡಲಾಗುತ್ತದೆ; ಮುಂದಿನ `submit_wait` ತಿರುವಿನೊಂದಿಗೆ ಪ್ಯಾಚ್‌ಾಗಿ ನೋಂದಾಯಿತು, ಸ್ಥಿರ ಸ್ಥಿತಿಯಲ್ಲಿ ಓದು-ಬರೆವಣಿಗೆ ಯಾವುದೇ ಬದಲಾವಣೆ ಸಬ್ಮಿಟ್ ಮಾಡುವುದಿಲ್ಲ; ಪ್ರತಿ ಸಾಕೆಟ್ ನೇರವಾಗಿ `Rc<SockReady>` ಸಿಂಗಲ್-ಕೋರ್ ಕ್ಯಾಶ್‌ಗೆ ಸಂಪರ್ಕಿತ, ಹಾಟ್ ಪಥದಲ್ಲಿ ಲಾಕ್ ಇಲ್ಲ.
- ಕ್ರಾಸ್-ಥ್ರೆಡ್ ವೇಕ್‌ಅಪ್: `MacWake` ಹಂಚಿಕೊಳ್ಳಲಾದ ಎಚ್ಚರ ಛಾಪು ಮತ್ತು ನೋಂದಾಯಿತ `EVFILT_USER` ಅನ್ನು ಹೊಂದಿದೆ; ಗಮ್ಯ ಲೂಪ್ ಚಲಿಸುವಾಗ ಛಾಪು ಮಾತ್ರ ಬದಲಾಯಿಸಲಾಗುತ್ತದೆ, ಗಮ್ಯ ನಿಧಾನಗೊಂಡಿರುವಾಗ ಅಥವಾ ನಿಧಾನಗೊಳ್ಳಲು ಪ್ರಾರಂಭಿಸುವಾಗ ಮಾತ್ರ `NOTE_TRIGGER` ಮೂಲಕ ಕರ್ನಲ್‌ಗೆ ಪ್ರವೇಶಿಸಲಾಗುತ್ತದೆ.
- ಸರ್ವಿಸ್‌ಕ್ವಾಲಿಟಿ ಸ್ಥಾನೀಕರಣ: `MacTopo` `hw.perflevel*` ನಿಂದ ಪರ್ಫಾರ್ಮನ್ಸ್-ಕೋರ್‌ಗಳು ಮತ್ತು ಪೂರಣ-ಕೋರ್‌ಗಳನ್ನು ವಿಭಜಿಸುತ್ತದೆ, ಸ್ಥಾನೀಕರಣದ ಸಮಯದಲ್ಲಿ `pthread` ಸರ್ವಿಸ್‌ಕ್ವಾಲಿಟಿ ವರ್ಗ ಹೊಂದಿಸುತ್ತದೆ, ಮತ್ತು Mach ಕ್ಯಾಶ್ ಅಫಿನ್‌ಟಿ ಸೂಚನೆಯನ್ನು ಸೇರಿಸುತ್ತದೆ.
- ಆಯ್ಕೆ ಡಿಸ್ಕ್ ಪೂಲ್: `FsPool` ಮೊದಲ ಫೈಲ್ ಕಾರ್ಯಾಚರಣೆಯಲ್ಲಿ ಪ್ರಾರಂಭವಾಗುತ್ತದೆ; ಕಾರ್ಯ-ಥ್ರೀಡ್‌ಗಳು `QOS_CLASS_USER_INITIATED` ನೊಂದಿಗೆ ಪರ್ಫಾರ್ಮೆನ್ಸ್ ಕೋರ್‌ಗಳಲ್ಲಿ ವಾಸಿಸುತ್ತವೆ, ಸಿಂಕ್ರನಸ್ ಫಲಕೆಲಸದ ಕ್ರಾಸ್-ಕ್ಲಸ್ಟರ್ ಎಚ್ಚರಿಕೆ ವಿಳಂಬ ಅನುಭವವನ್ನು ತಪ್ಪಿಸುತ್ತವೆ; ಕೋರ್ ಮತ್ತು ಕಾರ್ಯ ಥ್ರೀಡ್‌ಗಳು 128 ಬೈಟ್ ಸಮರ್ಪಕತೆಯ ಎರಡು ಏಕ-ಉತ್ಪಾದಕ-ಏಕ-ಬಳಕೆದಾರ ವಲಯಗಳ ಮೂಲಕ ಸಂವಾದಿಸುತ್ತವೆ; ವಲಯ ಸ್ಲಾಟ್‌ಗಳು ಏಕ ಕ್ಯಾಶ್ ಲೈನ್‌ನಲ್ಲಿ ಮಿತಿಬದ್ಧ (`FsOp` ≤ 48 ಬೈಟ್, `SubJob` ಮತ್ತು `DoneJob` ≤ 64 ಬೈಟ್); ಖಾಲಿ ಇರುವ `OpenPath` ಮತ್ತು `IovSet` ಬಾಕ್ಸ್‌ಗಳನ್ನು ಪೂಲ್‌ಗೆ ಮರಳಿಸಿ ಪುನಃಬಳಕೆ ಮಾಡಲಾಗುತ್ತದೆ.
- ಸಿಂಕ್ರನಸ್ ವಿಘಟನೆ: `MacFile` ಮತ್ತು `MacSock` ನ `Drop` ಖಂಡಿತವಾಗಿ ಡೀಫಾಲ್ಟ್ `file_drop` / `sock_drop` ಮೂಲಕ ಕರೆಯುವ ಥ್ರೀಡ್‌ನಲ್ಲಿ ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳು ಮತ್ತು ರೆಡಿ ನೋಂದಣಿಯನ್ನು ಮುಕ್ತಗೊಳಿಸುತ್ತದೆ; ಯಾವುದೇ ಟ್ಯಾಸ್ಕ್ ಅನುಬಂಧಿಸುವುದಿಲ್ಲ, ಲೂಪ್ ನಡೆವುದಕ್ಕೆ ಅವಲಂಬಿತವೂ ಆಗುವುದಿಲ್ಲ.
- ಲಂಬ ಗುಣ-ಚೀಲಗಳು: `net`, `tcp`, `udp`, `uds`, `fs` ಪ್ರತ್ಯೇಕವಾಗಿ ಗೇಟಲ್ ಮಾಡಲಾಗಿದೆ, ಅಗತ್ಯಕ್ಕೆ ಅನುಗುಣವಾಗಿ ಅನುರೂಪ ಪ್ರಮಿತಗಳನ್ನು ಪರಿಚಯಿಸಲಾಗುತ್ತದೆ.

## ಗುಣ ಗೇಟಿಂಗ್

| ವೈಶಿಷ್ಟ್ಯ ಹೆಸರು | ಸಹ ಒದಗಿಸಲ್ಪಡುವ | ಹೊಸ ಸಾಮರ್ಥ್ಯಗಳು                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ಡಿಫಾಲ್ಟ್ ಖಾಲಿ ವೈಶಿಷ್ಟ್ಯ | ಇಲ್ಲ       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | ಇಲ್ಲ       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ಸಾಕೆಟ್ ಸಿದ್ಧತೆ ಪಟ್ಟಿ                                |
| `tcp`      | `net`    | `TcpDriver` ಕಾರ್ಯನಿರ್ವಹಣೆ、`connectx` ಮೂಲಕ ಸಂಪರ್ಕ ಸ್ಥಾಪನೆ、ವೆಕ್ಟರ್ ಆದಾಣ/ಲೋಡ್、`kevent64_s::data` ಸೂಚನೆಗಳ ಪ್ರಕಾರ ಆಡಳಿತಗೊಳಿಸಿದ ಪ್ಯಾಕೆಟ್ ಅನುಕೂಲ                    |
| `udp`      | `net`    | `UdpDriver` ಕಾರ್ಯನಿರ್ವಹಣೆ、64 ಪ್ಯಾಕೆಟ್ ಬ್ಯಾಚ್ ಆದಾಣ/ಲೋಡ್、ECN ಆದಾಣ/ಲೋಡ್、ಕನೆಕ್ಟೆಡ್ ಸಾಕೆಟ್ ಗಮ್ಯ ಪರಿಶೀಲನೆ                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` ಬಹು ಹ್ಯಾಂಡಲ್ ಪರಮಾಣು ಹಂಚಿಕೆ）                                    |
| `fs`       | ಇಲ್ಲ       | `MacFile`、`FsOp`、`FsPool`、ಪೂರ್ಣ ಅಸಿಂಕ್ರೋನಸ್ ಫೈಲ್ ಮತ್ತು `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | ಇಲ್ಲ       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/ಪೈಪ್）ಮತ್ತು `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | ಇಲ್ಲ       | `ShmDriver` ಮತ್ತು `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | ಇಲ್ಲ       | `ProcSpawnDriver`（`posix_spawnp` ವೈಟ್‌ಲಿಸ್ಟ್ ವರಸಿ、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | ಇಲ್ಲ       | `TtyDriver` ಮತ್ತು `MacRawGuard`                                                                         |
| `signal`   | ಇಲ್ಲ       | `SignalDriver` ಮತ್ತು `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` ಮತ್ತು `tcp` ಇವೆರಡೂ ಒಟ್ಟು ಆನ್ ಆಗಿರುವಾಗ, `MacDriver` ಆಗಿನಿಂದ `SendFileDriver` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, Darwin `sendfile` ಮೂಲಕ ಫೈಲ್ ರೇಂಜ್‌ಗಳನ್ನು ಸಾಕೆಟ್‌ಗೆ ಕಳುಹಿಸುತ್ತದೆ.

## ಫೈಲ್ ವಿನ್ಯಾಸ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ಏರ್ಪಾಡು, ಗುಣ ಗೇಟಿಂಗ್ ಮತ್ತು ಕ್ರೇಟ್ ರೂಟ್ ಪಬ್ಲಿಕ್ ಎಕ್ಸ್‌ಪಾಟ್.
- `src/error.rs`: `MacError` ಮತ್ತು `io::Error` ಗೆ ಪರಿವರ್ತನೆ.
- `src/topo.rs`: `MacTopo` ಟೋಪೋಲಜಿ ವಿಶ್ಲೇಷಣೆ ಮತ್ತು ಸರ್ವಿಸ್‌ಕ್ವಾಲಿಟಿ ಸ್ಥಾನೀಕರಣ, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ಹಂಚಿಕೊಳ್ಳಲಾದ ಎಚ್ಚರ ಛಾಪು ಮತ್ತು `EVFILT_USER` ವೇಕ್ ಅಳವಡಿಕೆ `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ಮತ್ತು `kevent64` ಇವೆಂಟ್ ಲೂಪ್.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ಸಾಕೆಟ್ ಅಡ್ರೆಸ್ ಎನ್‌ಕೋಡಿಂಗ್ ಮತ್ತು ರೆಡಿ‌ನೆಸ್ ಅಪೇಕ್ಷೆ.
- `src/tcp.rs`: `TcpDriver`, `connectx` ಕನೆಕ್ಟ್, ವೆಕ್ಟರ್ ರೀಡ್/ವೈಟ್, ನಿರ್ವರಿತ ರೀಸೀವ್ ಮತ್ತು `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ಬ್ಯಾಚ್‌ಪ್ರೊಸೆಸಿಂಗ್ ಮತ್ತು ಪ್ಯಾಕ್ಸೆಟ್-ಬೈ-ಪ್ಯಾಕ್ಸೆಟ್ ಫೋಲ್‌ಬ್ಯಾಕ್.
- `src/uds.rs`: `UdsDriver`, Unix ಡೊಮೇನ್ ಅಡ್ರೆಸ್ ಎನ್‌ಕೋಡಿಂಗ್ ಮತ್ತು ಹಳೆಯ ಪಾತ್ ಮರುಪಡೆತ.
- `src/fs_pool.rs`: `FsPool`, ಸಿಂಗಲ್-ಪ್ರೊಡ್ಯೂಸರ್ ಸಿಂಗಲ್-ಕನ್ಸೂಮರ್ ರಿಂಗ್, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ಮತ್ತು `SendFileDriver`.
- `examples/wake_cancel.rs`: ಕ್ರಾಸ್-ಥ್ರೆಡ್ ವೇಕ್‌ಅಪ್, ಸಹಾಯಕ ಡ್ರೇನ್, ಸ್ಟೇಜ್ಡ್ ಸಬ್ಮಿಶನ್ ಮತ್ತು ಅಲೈಡ್ಲ್ ಮರುಪಡೆತ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್‌ಫೇಸ್

ಕೆಳಗಿನ ಪೂರ್ಣವಾಗಿ ರನ್ ಮಾಡಬಹುದಾದ ಉದಾಹರಣೆ `examples/wake_cancel.rs` ಗೆ ಅನುರೂಪ:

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

### ಮೂಲಭೂತ ಡ್ರೈವರ್ ಮತ್ತು ಕ್ರಾಸ್-ಥ್ರೆಡ್ ವೇಕ್‌ಅಪ್

- `MacPlatform` `Platform` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `probe_topo` `MacTopo` ಅನ್ನು ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, `new_driver` ಪ್ರಸ್ತುತ ಥ್ರೆಡ್‌ಗೆ ಬಂಧಿಸಿದ `Rc<MacDriver>` ಮತ್ತು ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಪರಿವರ್ತನೆ ಮಾಡಬಹುದಾದ `MacWake` ಅನ್ನು ರಚಿಸುತ್ತದೆ. `MacDriver::new` ಸಮಾನವಾಗಿ ಬಳಸಬಹುದು.
- `MacDriver` `IoDriver` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `flush_submit`, `submit_wait`, `reclaim_idle` ಮತ್ತು `local_wake` ಒದಗಿಸುತ್ತದೆ. `submit_wait(None)` ಪೂರ್ಣಗೊಳ್ಳುವವರೆಗೆ, ವೇಕ್ ಅಥವಾ ಸಿಗ್ನಲ್ ತನಕ ಕಾಯುತ್ತದೆ, `Some(d)` ಅಪೇಕ್ಷೆ ಅವಧಿಯನ್ನು ಮಿತಿಗೊಳಿಸುತ್ತದೆ; `i32::MAX` ಸೆಕೆಂಡ್‌ಗಳಿಗೂ ಮೀರಿದ ಟೈಮ್‌ಔಟ್ ಕೆಟ್ ಮಾಡಲಾಗುತ್ತದೆ.
- `MacDriver` ನಲ್ಲಿ `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ಮತ್ತು `register_aux_drain` ಇವೆ. `net` ಆನ್ ಮಾಡಿದ ನಂತರ `ready_live_cnt`, `ready_seg_cnt` ಒದಗಿಸಲಾಗುತ್ತದೆ; `fs` ಆನ್ ಮಾಡಿದ ನಂತರ `fs_pool_started` ಮತ್ತು `fs_pool` ಒದಗಿಸಲಾಗುತ್ತದೆ.
- `AuxDrain::drain` ಈ ರೌಂಡ್‌ನಲ್ಲಿ ಪ್ರೊಸೆಸ್ ಮಾಡಲಾದ ಎಂಟ್ರಿ ಸಂಖ್ಯೆಯನ್ನು ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ. `submit_wait` ನಿಧಾನಗೋಳಿಸುವ ಮೊದಲು ಮತ್ತು ಮರಳಿದ ನಂತರ ಎರಡೂ ಸಮಯ ನೋಂದಾಯಿತ ಮೂಲಗಳನ್ನು ಡ್ರೇನ್ ಮಾಡುತ್ತದೆ, ಆದ್ದರಿಂದ ಕೋರ್ ಥ್ರೆಡ್ ಪುಶ್ ಮಾಡಿದ ಎಂಟ್ರಿಗಳು ಟೈಮರ್ ಕಾಯುವ ಅಗತ್ಯವಿಲ್ಲ, ಬೇರೆ ಥ್ರೆಡ್‌ಗಳು ಪುಶ್ ಮಾಡಿದ ಎಂಟ್ರಿಗಳು ವೇಕ್‌ಅಪ್‌ನೊಂದಿಗೆ ಸೇರುತ್ತವೆ.
- `MacWake` `RemoteWake` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `wake` ಯಾವುದೇ ಥ್ರೆಡ್‌ನಿಂದ ಕರೆಯಬಹುದು. ಹ್ಯಾಂಡಲ್ ಮುಚ್ಚಿದ ನಂತರ ಕರತೆ no-op ಆಗುತ್ತದೆ; ಗಮ್ಯ ಲೂಪ್ ಚಲಿಸುತ್ತಿರುವಾಗ ಹಂಚಿಕೊಳ್ಳಲಾದ ಛಾಪು ಮಾತ್ರ ಹೊಂದಿಸಲಾಗುತ್ತದೆ, ಗಮ್ಯ ಅಲೈಡ್ಲ್ ಸ್ಥಿತಿಯಲ್ಲಿದ್ದಾಗ ಮಾತ್ರ `EVFILT_USER` ಪ್ರರಂಭಿಸಲಾಗುತ್ತದೆ.

### ಟೋಪೋಲಜಿ ಶೋಧನೆ ಮತ್ತು ಗಡಿಯಾರ

- `MacTopo` `Topology` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `hw.nperflevels` ಮತ್ತು `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ಓದುತ್ತದೆ, ಮಟ್ಟ ಶೂನ್ಯವನ್ನು ಪರ್ಫಾರ್ಮನ್ಸ್-ಕೋರ್ ಎಂದು ಗುರುತಿಸಿ, ಉಳಿದವನ್ನು ಪೂರಣ-ಕೋರ್ ಎಂದು ಗುರುತಿಸುತ್ತದೆ; ಈ ಟ್ರಿ ಇಲ್ಲದಾಗ `hw.logicalcpu`, `hw.ncpu` ಮತ್ತು `hw.physicalcpu` ಗೆ ಫೋಲ್‌ಬ್ಯಾಕ್.
- `pin_current` ಕೋರ್ ಪ್ರಕಾರದಂತೆ `QOS_CLASS_USER_INTERACTIVE` ಅಥವಾ `QOS_CLASS_UTILITY` ಹೊಂದಿಸುತ್ತದೆ, ಮತ್ತು `thread_affinity_policy` ಮೂಲಕ ಕ್ಯಾಶ್ ಅಫಿನ್‌ಟಿ ಟ್ಯಾಗ್ ಬರೆಯುತ್ತದೆ; `pin_verify` ಅಫಿನ್‌ಟಿ ಪಾಲಿಸಿಯನ್ನು ಪುನಃ ಓದುತ್ತದೆ, ಕರ್ನಲ್ ಪ್ರಶ್ನೆಗೆ ಬೆಂಬಲಿಸದಿದ್ದಾಗ ಪ್ರಸ್ತುತ ಥ್ರೆಡ್‌ನ ಸರ್ವಿಸ್‌ಕ್ವಾಲಿಟಿ ಸೂಚನೆಗೆ ಬದಲಾಯಿಸುತ್ತದೆ.
- `MacClock` `Clock` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `now_ns` ಮತ್ತು `mono_now_ns` ಎರಡೂ `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ಓದುತ್ತವೆ. ಈ ಗಡಿಯಾರ commpage ದಿಂದ ಒದಗಿಸಲಾಗುತ್ತದೆ, ಸ್ಯಾಂಪ್ಲಿಂಗ್ ಸಿಸ್ಟಮ್ ಕಾಲ್‌ಗೆ ಸೇರುವುದಿಲ್ಲ, ಮತ್ತು ಪ್ರಕ್ರಿಯೆ ಜೀವಿತಾವಧಿ ಕಾಲದಲ್ಲಿ ಏರುಗರಿಕೆ ಹೊಂದಿರುತ್ತದೆ.
- `platform` ಮಾಡ್ಯೂಲ್ macOS ಬಿಲ್ಡ್‌ನಲ್ಲಿ ಮಾತ್ರ ಇರುತ್ತದೆ, `IS_NATIVE` ಸದಾ ನಿಜ.

### ಸಾಮಾನ್ಯ ಸಾಕೆಟ್ ಮತ್ತು ಬಫರ್

`net` ಗುಣ ಆನ್ ಮಾಡಬೇಕು.

- `UnboundSock` ಇನ್ನೂ ಯಾವುದೇ ಲೂಪ್‌ಗೆ ಸೇರದ ಡಿಸ್ಕ್ರಿಪ್ಟರ್ ಅನ್ನು ಎನ್‌ಕೇಪ್ಸುಲೇಟ್ ಮಾಡುತ್ತದೆ, `AsRawFd` ಮತ್ತು `AsFd` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `domain`, `sock_type` ಮೂಲಕ ಪ್ರೋಟೋಕಾಲ್ ಪರಿವಾರ ಮತ್ತು ಪ್ರಕಾರ ನೋಡಬಹುದು, ಮತ್ತು ಕೋರ್‌ಗಳ ನಡುವೆ ಮೌಲ್ಯ-ಆಧಾರಿತ ಸ್ಥಳಾಂತರಿಸಬಹುದು.
- `MacSock` ಲೂಪ್‌ಗೆ ಅಳವಡಿಸಿದ ಸಾಕೆಟ್, `raw_fd`, `domain`, `sock_type` ಮತ್ತು `AsRawFd` ಒದಗಿಸುತ್ತದೆ. ಈ ಪ್ರಕಾರವು ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಅನುಗತವಲ್ಲ, ಡಿಸ್ಟ್ರಕ್ಟರ್‌ನಲ್ಲಿ ರೆಡಿ‌ನೆಸ್ ಸ್ಲಾಟ್ ಮರುಪಡೆಯುತ್ತದೆ.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ಮತ್ತು `mapped_byte_cnt` ಒದಗಿಸುತ್ತದೆ; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ಒದಗಿಸುತ್ತದೆ, ಮತ್ತು `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` ಅಳವಡಿಸುತ್ತದೆ.
- `MacDriver` `NetDriver` ಅನ್ನು ಜಾರಿಗೊಳಿಸುತ್ತದೆ; `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ಮತ್ತು ಡೀಫಾಲ್ಟ್ `sock_drop` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ. ಹೊಸ ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳನ್ನು ಏಕೀಕೃತವಾಗಿ ಬ್ಲಾಕಿಂಗ್-ಇಲ್ಲದ, `FD_CLOEXEC` ಮತ್ತು `SO_NOSIGPIPE` ಆಗಿ ಸೆಟ್ ಮಾಡಲಾಗುತ್ತದೆ; `SockCfg` ಪ್ರಕಾರ ಪ್ರೇರಕ ಪುನರ್ಬಳಕೆ, `TCP_NODELAY`, ಕಳುಹಿಸು-ಸ್ವೀಕರಿಸು ಬಫರ್ ಮತ್ತು `IPV6_V6ONLY` ಅನ್ವಯಿಸಲಾಗುತ್ತದೆ.
- ಅಡ್ರೆಸ್ ಎನ್‌ಕೋಡಿಂಗ್ `sin_len` ಅಥವಾ `sin6_len` ಗೆ ಬರೆಯುತ್ತದೆ; ಡಿಕೋಡ್‌ನಲ್ಲಿ ಮೊದಲು ಅಡ್ರೆಸ್ ಕುಟುಂಬ ಮತ್ತು ಅನುರೂಪ ವೇರಿಯಂಟ್ ಅನ್ನು ಮುಚ್ಚಲು ಉದ್ದ ಸಾಕಷ್ಟು ಇದೆಯೇ ಎಂದು ಪರಿಶೀಲಿಸಿ, ನಂತರ ಫೀಲ್ಡ್‌ಗಳನ್ನು ಓದಲಾಗುತ್ತದೆ.

### TCP ಸಾರಣೆ ಮತ್ತು ಫೈಲ್ ಕಳುಹಿಸುವಿಕೆ

- `tcp` ಗುಣ ಆನ್ ಆಗಿದ್ದರೆ, `MacDriver` `TcpDriver` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ಮತ್ತು `tcp_shutdown`.
- `tcp_connect_with` ಮೊದಲು `connectx` ಕರೆಯಲು ಪ್ರಯತ್ನಿಸಿ ಮೊದಲ ಪ್ಯಾಕ್ಸೆಟ್‌ನನ್ನು SYN‌ನೊಂದಿಗೆ ಕಳುಹಿಸುತ್ತದೆ; ಕರ್ನಲ್ ಈ ಕರತೆಯನ್ನು ನಿರಾಕರಿಸಿದಾಗ ಸಾಮಾನ್ಯ `connect` + ಸೆಂಡ್‌ಗೆ ಫೋಲ್‌ಬ್ಯಾಕ್. ಅಸಿಂಕ್ ಕನೆಕ್ಟ್ ಪೂರ್ಣಗೊಂಡ ನಂತರ `SO_ERROR` ಮೂಲಕ ಯಶಸ್ಸು ಮತ್ತು ನಿರಾಕರಣೆಯನ್ನು ವ್ಯತ್ಯಾಸಗೊಳಿಸಲಾಗುತ್ತದೆ.
- ವೆಕ್ಟರ್ ರೀಡ್/ವೈಟ್ `readv` ಮತ್ತು `writev` ಬಳಸುತ್ತದೆ; 16 ಕ್ಕಿಂತ ಕಡಿಮೆ `iovec` ಷ್ಟ್ಯಾಕ್‌ನಲ್ಲಿ ಇರುತ್ತವೆ, ಅದಕ್ಕಿಂತ ಹೆಚ್ಚಾದಾಗ ಹೀಪ್‌ಗೆ ಸ್ಥಳಾಂತರಿಸಲಾಗುತ್ತದೆ ಮತ್ತು `IOV_MAX` ಮಿತಿಯ ಅಡಿಯಲ್ಲಿರುತ್ತದೆ. Darwin ನಲ್ಲಿ `tcp_send_zc` ಗೆ ಜೀರೋ-ಕಾಪಿ ಮಾರ್ಗವಿಲ್ಲ, `tcp_send` ಗೆ ಸಮಾನ.
- `tcp_recv_managed` ರೆಡಿ‌ನೆಸ್ ಇವೆಂಟ್‌ನಿಂದ ಒದಗಿಸಲಾದ ಬೈಟ್ ಸೂಚನೆಯನ್ನು ಓದುತ್ತದೆ, ಅಗತ್ಯವಿದ್ದರೆ `FIONREAD` ಮತ್ತು ಒಮ್ಮೆ `MSG_PEEK` ಮೂಲಕ ಪುನಃ ಪರಿಶೀಲಿಸಿ, ನಂತರ ಸೂಚನೆಯ ಪ್ರಕಾರ ಕನಿಷ್ಠ ಗಾತ್ರದ ಪೂಲ್ ಬ್ಲಾಕ್ ಅನ್ನು ಬೋರೋ ಮಾಡುತ್ತದೆ; ಸೂಚನೆ ತಪ್ಪಿದಾಗ ಪೂಲ್ ಬ್ಲಾಕ್ ಮರುಪಡೆಸಿ ಪುನಃ ನಿಧಾನಗೊಳ್ಳಿ.
- `fs` ಮತ್ತು `tcp` ಎರಡೂ ಆನ್ ಆಗಿದ್ದರೆ, `MacDriver::send_file_fd` ಮತ್ತು `SendFileDriver::send_file_raw` `sendfile` ಮೂಲಕ ಫೈಲ್ ರೇಂಜ್‌ಗಳನ್ನು ಸಾಕೆಟ್‌ಗೆ ವಾಹಿಸುತ್ತವೆ. ಕರ್ನಲ್ `EAGAIN` ಅಥವಾ ಸಿಗ್ನಲ್ ಇಂಟರ್ಪ್‌ರಿಪ್ಟ್‌ನಲ್ಲೂ ಸ್ಥಳಾಂತರಿಸಲಾದ ಬೈಟ್‌ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಬರೆಯುತ್ತದೆ, ಲೂಪ್ ಇದರ ಆಧಾರದಲ್ಲಿ ಅಫ್‌ಸೆಟ್ ಆವರ್ಧಿಸುತ್ತದೆ; ಶೂನ್ಯ-ಉದ್ದದ ವರ್ತನೆ ಕರತೆಯ ಮೊದಲೇ ನೇರವಾಗಿ ಮರಳುತ್ತದೆ.

### UDP ಬ್ಯಾಚ್‌ಪ್ರೊಸೆಸಿಂಗ್ ಮತ್ತು ECN

`udp` ಗುಣ ಆನ್ ಮಾಡಬೇಕು.

- `MacDriver` `UdpDriver` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, ಸಿಂಕ್ ಕಾನ್ಫಿಗ್ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ಅಸಿಂಕ್ ಸಿಂಗಲ್-ಪ್ಯಾಕ್ಸೆಟ್ ಮತ್ತು ಬ್ಯಾಚ್ ರೀಡ್/ವೈಟ್ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), ಮತ್ತು Non-blocking ಫಾಸ್ಟ್-ಪಾತ್ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ಒಳಗೊಂಡಿದೆ.
- ಒಂದೇ ಬ್ಯಾಚ್ ಮಿತಿ 64 ಡೇಟಾಗ್ರಾಮ್‌ಗಳು. `recvmsg_x` ಮತ್ತು `sendmsg_x` ಮೊದಲ ಬಳಕೆಯಲ್ಲಿ `dlsym(RTLD_DEFAULT, ...)` ಮೂಲಕ ವಿಶ್ಲೇಷಿಸಲ್ಪಡುತ್ತವೆ ಮತ್ತು ಪ್ರಕ್ರಿಯೆ-ದಿನ ಪೂರ್ವ-ಹೊಲದಿಸಲ್ಪಡುತ್ತವೆ; ಸಿಂಬೋಲ್ ಇಲ್ಲದಿದ್ದರೆ ಅಥವಾ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ರಿಟರ್ನ್ ಆದರೆ ಪ್ಯಾಕ್ಸೆಟ್-ಬೈ-ಪ್ಯಾಕ್ಸೆಟ್ `recvmsg` ಮತ್ತು `sendmsg` ಗೆ ಫೋಲ್‌ಬ್ಯಾಕ್. ಡೀಬಾಗ್ ಕಾನ್ಫಿಗ್‌ನಲ್ಲಿ `HIO_MAC_UDP_NO_MSG_X` ಸೆಟ್ ಮಾಡುವುದರಿಂದ ಫೋಲ್‌ಬ್ಯಾಕ್ ಪಾತ್‌ನನ್ನು ಬಲವಂತದೊಂದಿಗೆ ಕರೆಯಬಹುದು.
- `MsghdrX` XNU ನ `struct msghdr_x` ಪ್ರಕಾರ ಘೋಷಿಸಲಾಗಿದೆ, ಕಂಪೈಲ್-ಟೈಮ್ ಏಸರ್ಟ್ ಪ್ರಪಬ್ಲಿಕ್ `msghdr` ನ ಪ್ರತಿ ಫೀಲ್ಡ್ ಔಟ್‌ಸೆಟ್ ಮತ್ತು ಪೂರ್ಣದ ಗಾತ್ರ, ಆಲಿನ್‌ಮೆಂಟ್ ಅನ್ನು ಆ ರಚನೆಗೆ ಲಾಕ್ ಮಾಡುತ್ತದೆ.
- ರಿಸೀವರ್‌ನಲ್ಲಿ `IP_RECVTOS` ಅಥವಾ `IPV6_RECVTCLASS` ಮೂಲಕ ಪ್ರತಿ-ಪ್ಯಾಕ್ಸೆಟ್ ಟ್ರಾಫಿಕ್ ಕ್ಲಾಸ್ ಓದಲಾಗುತ್ತದೆ, ಕೊನೆಯ ಎರಡು ಬಿಟ್‌ಗಳನ್ನು ECN ಕೋಡ್‌ಪಾಯಿಂಟ್ ಎಂದು ತೆಗೆದುಕೊಳ್ಳಲಾಗುತ್ತದೆ; `set_tos_ecn` `IP_TOS` ಮತ್ತು `IPV6_TCLASS` ಗೆ ಬರೆಯುತ್ತದೆ.
- ಕನೆಕ್ಟೆಡ್ ಸಾಕೆಟ್‌ನ ಬ್ಯಾಚ್ ಸೆಂಡ್ ಮೊದಲು `getpeername` ಮೂಲಕ ಪೀರ್ ಓದಿ ಪ್ರತಿ-ಪ್ಯಾಕ್ಸೆಟ್‌ಗೆ ಹೋಲಿಸಲಾಗುತ್ತದೆ, ಅಳಿಯದಿದ್ದಾಗ `EISCONN` ವರದಿ ಮಾಡಲಾಗುತ್ತದೆ, `sendmsg_x` ಕನೆಕ್ಟೆಡ್ ಫಾಸ್ಟ್-ಪಾತ್‌ನಲ್ಲಿ ಡೆಸ್ಟಿನೇಶನ್ ಅಡ್ರೆಸ್ ಅನ್ನು ಮೌನವಾಗಿ ನಿರ್ಲಕ್ಷಿಸದಂತೆ ತಡೆಯಲಾಗುತ್ತದೆ.
- `set_gro` ವರ್ತನೆಯನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ ಆದರೆ ಕೋರಿನಿ ಮಾಡುವುದಿಲ್ಲ, `gso_max_seg` 1 ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ; `udp_send_gso` ಪ್ರತಿ ಡಿವೈಸನ್ ಅನ್ನು ಪ್ರತ್ಯೇಕ ಡೇಟಾಗ್ರಾಮ್‌ ಆಗಿ ಬ್ಯಾಚ್ ಕರತೆಗೆ ಒಪ್ಪಿಸುತ್ತದೆ.

### Unix ಡೊಮೇನ್ ಸಾಕೆಟ್

`uds` ಗುಣ ಆನ್ ಮಾಡಬೇಕು.

- `MacDriver` `UdsDriver` ಅನ್ನು ಅಳವಡಿಸುತ್ತದೆ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ಮತ್ತು `uds_shutdown` ಒದಗಿಸುತ್ತದೆ.
- ಪಾತ್ ಶೂನ್ಯ-ಅಲ್ಲದ ಫೈಲ್‌ಸಿಸ್ಟಮ್ ಪಾತ್ ಆಗಿರಬೇಕು: ಮೊದಲ ಬೈಟ್ NUL ಆಗಿರುವ ಆಬ್‌ಸ್ಟ್ರಾಕ್ಟ್ ಹೆಸರು ನಿರಾಕರಿಸಲಾಗುತ್ತದೆ, ಒಳಗಿನ NUL ಮತ್ತು ಪಾತ್ + ಕೊನೆಯ NUL `sun_path` ಉದ್ದಕ್ಕೆ ಸಮರ್ಥವಾಗದಿದ್ದರೆ ಅದು ಸಹ ತಪ್ಪು; ಎನ್‌ಕೋಡಿಂಗ್‌ನಲ್ಲಿ `sun_len` ಬರೆಯಲಾಗುತ್ತದೆ, ಉದ್ದ ಅಡ್ರೆಸ್ ಕುಟುಂಬ, ಪಾತ್ ಮತ್ತು ಕೊನೆಯ NUL ಅನ್ನು ಒಳಗೊಂಡಿರುತ್ತದೆ.
- `uds_bind` `EADDRINUSE` ಸಂದರ್ಭದಲ್ಲಿ ಮೊದಲು ಡೇಟಾಗ್ರಾಮ್ ಪ್ರೋಬ್ ಮೂಲಕ ಆ ಪಾತ್‌ಗೆ ಕನೆಕ್ಟ್ ಮಾಡುತ್ತದೆ: ಸಾಕೆಟ್ ಫೈಲ್ ಆಗಿದ್ದು `ECONNREFUSED` ಖಾತ್ರಿಕೊಡುವ ಹಳೆಯ ಎಂಟ್ರಿ ಮಾತ್ರ ಅಳಿಸಿ ಮರುಪ್ರಯತ್ನಿಸಲಾಗುತ್ತದೆ, ಸಕ್ರಿಯ ಲಿಸ್ಟನರ್‌ಗಳು, ಸಾಮಾನ್ಯ ಫೈಲ್‌ಗಳು, ಡೈರೆಕ್ಟರಿಗಳು ಮತ್ತು ಸಿಂ‌ಲಿಂಕ್‌ಗಳು ಬದಲಾವಣೆಗೆ ಒಳಗಾಗುವುದಿಲ್ಲ.

### ಫೈಲ್ ಆಪರೇಷನ್ ಮತ್ತು ಡಿಸ್ಕ್ ಪೂಲ್

`fs` ಗುಣ ಆನ್ ಮಾಡಬೇಕು.

- `MacFile` `raw_fd`, `AsRawFd` ಮತ್ತು `Debug` ಒದಗಿಸುತ್ತದೆ. ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳನ್ನು `Rc<OwnedFd>` ನಲ್ಲಿ ಒಳಗೊಳ್ಳಲಾಗುತ್ತದೆ, ಇನ್-ಫ್ಲೈಟ್ ಆಪರೇಷನ್‌ಗಳು ತಮ್ಮದೇ ಆದ ಕ್ಲೋನ್ ಅನ್ನು ಹೊಂದಿರುತ್ತವೆ, future ರದ್ದುಗೊಳಿಸಿ ಹ್ಯಾಂಡಲ್ ಅನ್ನು ಅಪಹರಿಸಿದ ನಂತರ ಕೂಡ ಕೊನೆಯ ಹೊಂದಲಿ ಸುರಕ್ಷಿತವಾಗಿ ಮುಚ್ಚಲಾಗುತ್ತದೆ.
- `FsPool` `MacDriver::fs_pool` ಮೂಲಕ ಆನ್-ಡಿಮಾಂಡ್ ಪ್ರಾರಂಭವಾಗುತ್ತದೆ. `submit` `FsFuture` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, `submit_batch` ಇನ್‌ಪುಟ್ ಕ್ರಮಾನುಸಾರವಾಗಿ ಜೋಡಿಸಿದ `Vec<FsFuture<R>>` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, ಇವುಗಳ ಔಟ್‌ಪುಟ್ ಎರಡೂ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ಮತ್ತು `worker_qos` ಪರಿಣಾಮಕಾರಿತ್ವಕ್ಕೆ ಬಳಸಲಾಗುತ್ತದೆ.
- `FsOp` `nop`, `callback`, ಮತ್ತು ಕರತೆಗಾರರು ಡಿಸ್ಕ್ರಿಪ್ಟರ್ ಮತ್ತು ಬಫರ್ ಜೀವಂತವೆಂದು ಖಾತ್ರಿಕೊಡಬೇಕಾದ ಡ್ಯಾಂಜರ್‌ಸ್ಟ್ ಕಾನ್ಸ್ಟ್ರಕ್ಟರ್‌ಗಳ `read_at`, `write_at` ಒದಗಿಸುತ್ತದೆ. future ಅನ್ನು ಮುಂಚಿತವಾಗಿ ತ್ಯಜಿಸಿದಾಗ ರಿಂಗ್ ಸ್ಲಾಟ್ ಕ್ಯಾನ್ಸೆಲ್ ಛಾಪು ಮೂಲಕ ಶಾರ್ಟ್-ಸರ್ಕ್ಯೂಟ್ ಮಾಡಲಾಗುತ್ತದೆ, ತ್ಯಜಿಸಿದ ಲೋಡ್ ಸ್ಲಾಟ್‌ನ ಬಳಿ ನಿಲುಕುತ್ತದೆ, ಕೋರ್ ಥ್ರೆಡ್ ಕ್ಲೀರಂಸ್ ಇವೆಂಟ್‌ಗಳನ್ನು ಡ್ರೇನ್ ಮಾಡುವಾಗ ಖಾಲಿ ಮಾಡುತ್ತದೆ.
- ಕೋರ್ ಮತ್ತು ವರ್ಕರ್ ಥ್ರೆಡ್‌ಗಳ ನಡುವೆ 256 ಸ್ಲಾಟ್ ಸಿಂಗಲ್-ಪ್ರೊಡ್ಯೂಸರ್ ಸಿಂಗಲ್-ಕನ್ಸೂಮರ್ ರಿಂಗ್‌ಗಳೆರಡು, ಎರಡೂ ಇಂಡೆಕ್ಸ್‌ಗಳು ಪ್ರತಿ 128 ಬೈಟ್ ಕ್ಯಾಶ್ ಲೈನ್ ಅನ್ನು ಕಳೆಯುತ್ತವೆ; ವರ್ಕರ್ ಥ್ರೆಡ್ ನಿಧಾನಗೋಳುವ ಮೊದಲು ಮತ್ತು ಕೋರ್ ಥ್ರೆಡ್ ಡೋರ್‌ಬೆಲ್ ಬಿಡುವ ಮೊದಲು `SeqCst` ಫೆನ್ಸ್‌ಗಳನ್ನು ಮಾಡಲಾಗುತ್ತದೆ, ARM64 ನಲ್ಲಿ ಸ್ಟೋರ್ ಮತ್ತು ಲಾಡ್ ರಿಆರ್ಡರಿಂಗ್‌ನಿಂದ ವೇಕ್‌ಅಪ್ ತಪ್ಪದಂತೆ ತಡೆಯಲು. ವರ್ಕರ್ ಥ್ರೆಡ್ ಆಪರೇಷನ್ ಪ್ಯಾನಿಕ್ ಅನ್ನು ಕ್ಯಾಚ್ ಮಾಡಿ ಕ್ಲೋಚರ್ ಖಾತ್ರಿಕೊಡಿಸುತ್ತದೆ, ರಿಂಗ್ ಸ್ಲಾಟ್ ಶಾಶ್ವತವಾಗಿ ಕಳೆದುపోದಂತೆ.
- `MacDriver` `FsDriver` ಅನ್ನು ಜಾರಿಗೊಳಿಸುತ್ತದೆ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ಡೀಫಾಲ್ಟ್ `file_drop`, ಹಾಗೂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ನಲ್ಲಿ `O_DIRECT` ಇಲ್ಲ, `direct_supported` ನಿಜ ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, ಓಪನ್ ಮಾಡುವಾಗ `F_NOCACHE` ಮೂಲಕ ಆ ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ನ ಯೂನಿಫೈಡ್ ಬಫರ್ಡ್ ಕ್ಯಾಶ್ ಮುಚ್ಚಲಾಗುತ್ತದೆ, ಈ ಸೂಚನೆ ನಿರಾಕರಿಸಿದರೆ ಓಪನ್ ವಿಫಲವಾಗುತ್ತದೆ; `no_cache` ಪರಿಣಾಮಕಾರಿತ್ವದಿಂದ ಮಾತ್ರ ಕ್ಯಾಶ್ ಮುಚ್ಚುತ್ತದೆ. ಸಾಮಾನ್ಯ ರೀಡ್/ವೈಟ್ ಅನುಕ್ರಮವಾಗಿ `pread` ಮತ್ತು `pwrite` ಮೂಲಕ ವರ್ಕರ್ ಥ್ರೆಡ್‌ಗೆ ಒಪ್ಪಿಸಲಾಗುತ್ತದೆ, ಒಂದೇ ಕರತೆ ಉದ್ದ `i32::MAX` ಅನ್ನು ಮೀರಿಕೊಳ್ಳುವುದಿಲ್ಲ; `O_APPEND` ಹೊಂದಿರುವ ಹ್ಯಾಂಡಲ್‌ಗೆ `write` ಬದಲಾಗಿ ಬಳಸಲಾಗುತ್ತದೆ, ಏಕೆಂದರೆ XNU `pwrite` ನಲ್ಲಿ ಅಪೆಂಡ್ ಸೆಮ್ಯಾಂಟಿಕ್ಸ್ ಅನ್ನು ತ್ಯಜಿಸುತ್ತದೆ.
- `file_sync` ನ `SyncMode::Data` ಮತ್ತು `SyncMode::Barrier` `F_BARRIERFSYNC` ಮೂಲಕ ಹೋಗುತ್ತವೆ, `SyncMode::Full` `F_FULLFSYNC` ಮೂಲಕ ಹೋಗುತ್ತದೆ; ವಾಲ್ಯೂಂ ಅನುರೂಪ ಕಮ್ಯಾಂಡ್ ಬೆಂಬಲಿಸದಿದ್ದರೆ `fsync` ಗೆ ಫೋಲ್‌ಬ್ಯಾಕ್. `fs_sync_dir` ಡೈರೆಕ್ಟರಿ ಅನ್ನು `O_DIRECTORY` ಮೂಲಕ ಓಪನ್ ಮಾಡಿ `F_FULLFSYNC` ಮಾಡುತ್ತದೆ.
- `file_alloc` `F_PREALLOCATE` ಮತ್ತು `F_PEOFPOSMODE` ಮೂಲಕ ಗಮ್ಯ ಅಂತ್ಯಕ್ಕೆ ಮುಂಗಡವಾಗಿ ಸೀಟು ಮಾಡುತ್ತದೆ, ಮೊದಲು ಕಂಟಿಗ್ಯುಯಟಿ ಆಗಿ ಬೇಡ, ವಿಫಲವಾದರೆ ಕಂಟಿಗ್ಯುಯಟಿ ತೆಗೆದು ಮರುಪ್ರಯತ್ನಿಸುತ್ತದೆ; `file_advise` `F_RDAHEAD` ಮೂಲಕ ಸೀಕ್ವೆನ್ಷಿಯಲ್ ಪುನಃ ಓದುವಿಕೆಯನ್ನು ಸ್ವಿಚ್ ಮಾಡುತ್ತದೆ, `Advise::DontNeed` ನೇರವಾಗಿ ಮರಳುತ್ತದೆ.

### macOS-ಹೊರ ಕ್ರಾಸ್-ಬಿಲ್ಡ್

macOS-ಹೊರ ಟಾರ್ಗೆಟ್‌ಗಳಲ್ಲಿ ಡ್ರೈವರ್, ನೆಟ್‌ವರ್ಕ್ ಮತ್ತು ಫೈಲ್ ಮಾಡ್ಯೂಲ್‌ಗಳನ್ನು ಕಂಪೈಲ್ ಮಾಡಲಾಗುವುದಿಲ್ಲ, `MacError` ಮತ್ತು `From<MacError> for io::Error` ಮಾತ್ರ ಎಕ್ಸ್‌ಪಾಟ್ ಮಾಡಲಾಗುತ್ತದೆ, `platform` ಮಾಡ್ಯೂಲ್ ಇರುವುದಿಲ್ಲ. ಉನ್ನತ-ಮಟ್ಟದ ವರ್ಕ್ಸ್‌ಪೇಸ್ ಆದ್ದರಿಂದ Linux, Windows ಇತ್ಯಾದಿ ಪರಿಸರಗಳಲ್ಲಿ ಕ್ರಾಸ್-ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಕಂಪೈಲೇಶನ್ ಮತ್ತು ಪರಿಶೀಲನೆ ಪೂರ್ಣಗೊಳಿಸಬಹುದು.
