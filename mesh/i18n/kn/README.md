[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio ರಾನ್‌ಟೈಮ್‌ನ ಕ್ರಾಸ್-ಕೋರ್ ಸಂವಹನ ಲೇಯರ್, ಷೇರ್ಡ್ ಮೆಮೊರಿ ಮಲ್ಟಿಕೋರ್ ಮತ್ತು ಥ್ರೆಡ್-ಬೌಂಡ್ಡ್ಡ್ ರಾನ್‌ಟೈಮ್‌ಗಳಿಗೆ. ಇದು ಪ್ರತಿ ಕೋರ್ ಜೋಡಿಗೆ ಒಂದು ಏಕಮುಖಿ ಏಕ-ಪ್ರೊಡ್ಯೂಸರ್ ಏಕ-ಕ್ಯೂಮರ್ ಚಾನೆಲ್ ನಿರ್ವಹಿಸುತ್ತದೆ, ಪ್ರತಿ ಕೋರ್ಗೆ ಬಾಹ್ಯ ಪ್ರೊಡ್ಯೂಸರ್‌ಗಳು ಸಮಾನಾಂತರವಾಗಿ ಬರೆಯಬಹುದಾದ ಇನ್‌ಬೋಕ್ಸ್ ನಿರ್ವಹಿಸುತ್ತದೆ, ಮತ್ತು ತ್ರಿ-ಸ್ಥಿತಿ ಸ್ಲೀಪ್ ಎಜ್‌ನಿಂದ ಕ್ರಾಸ್-ಕೋರ್ ವೇಕ್ಅಪ್‌ನನ್ನು ನಿರ್ದೇಶಿಸುತ್ತದೆ.

ಚಾನೆಲ್‌ಗಳು ಮತ್ತು ಇನ್‌ಬೋಕ್ಸ್‌ಗಳ ಮೇಲೆ ಎರಡು ಉಪ-ವ್ಯವಸ್ಥೆಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ: `SockDispatcher` ಲಿಸ್ಟನ್ ಮಾಡುವ ಬದಿಯಲ್ಲಿ ಪಡೆದ ಅ-ಬೌಂಡ್ಡ್ಡ್ ಸಾಕೆಟ್‌ಗಳನ್ನು ಲೋಡ್ ಪ್ರಕಾರವಾಗಿ ವಿವಿಧ ಕೋರ್‌ಗಳಿಗೆ ವಿತರಿಸುತ್ತದೆ; `SpawnHub` ಕೋರ್‌ವಾರು ಇನ್‌ಬೋಕ್ಸ್‌ಗಳನ್ನು ಸ್ಥಾಪಿಸಿ worker ಮತ್ತು client ಆಗಿ ವಿಭಜಿಸುತ್ತದೆ, `SpawnClient::spawn_on` `!Send` future‌ನನ್ನು ನಿರ್ದಿಷ್ಟ ಕೋರ್‌ನಲ್ಲಿ ಚಾಲನೆಗೊಳಿಸಲು ನಿಯೋಗಿಸುತ್ತದೆ. ಎರಡೂ ಮಾರ್ಗಗಳೂ ಸ್ವಾಮ್ಯವನ್ನು ಮಾತ್ರ ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ, ಕಾರ್ಯ ಸ್ಥಿತಿಯನ್ನು ಹಂಚಿಕೊಳ್ಳುವುದಿಲ್ಲ.

## ಪ್ರಮುಖ ವಿಶೇಷಣಗಳು

- ಲೇಜಿ ಅಲೋಕೇಶನ್ ಮಾಡುವ ಏಕಮುಖಿ SPSC ಮ್ಯಾಟ್ರಿಕ್ಸ್: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` ಹೆಡರ್‌ಗಳನ್ನು ಮಾತ್ರ ಅಲೋಕೇಟ್ ಮಾಡುತ್ತದೆ, ಸ್ಲಾಟ್ ಆಯ್ನಿಯನ್ನು ಮೊದಲ ಬಾರಿ ಬರೆಯುವಾಗಲೇ ಅಲೋಕೇಟ್ ಮಾಡಲಾಗುತ್ತದೆ. ಸಂವಹನ ಮಾಡದ ಏಕಮುಖಿ ಜೋಡಿಗಳು ಮತ್ತು ಬಳಸದ ಡಯಾಗನಲ್‌ಗಳು ಸ್ಲಾಟ್ ಮೆಮೊರಿಯನ್ನು ಆಕ್ರಮಿಸುವುದಿಲ್ಲ. `CachePad` x86_64 ಮತ್ತು aarch64 ಮೇಲೆ 128 ಬೈಟ್ ಅಲೈನ್ಮೆಂಟ್‌ಗೆ ಹೊಂದಿದೆ, ಪಕ್ಕದ ಏಕಮುಖಿ ಜೋಡಿಗಳು ಪರಸ್ಪರ ಕಾಚ್ ಲೈನ್‌ಗಳಿಗಾಗಿ ಸ್ಪರ್ಧಿಸುವುದಿಲ್ಲ. ಮ್ಯಾಟ್ರಿಕ್ಸ್ `!Sync`, `split` ಕೋರ್‌ವಾರು ಏಕೈಕ `CoreEndpoint` ಅನ್ನು ಕತ್ತರಿಸುತ್ತದೆ; ಎಂಡ್‌ಪಾಯಿಂಟ್ `Send` ಆದರೆ `!Sync`, ಪ್ರತಿ ರಿಂಗ್‌ಗೆ ಒಂದೇ ಒಂದು ಪ್ರೊಡ್ಯೂಸರ್ ಥ್ರೆಡ್ ಮತ್ತು ಒಂದೇ ಒಂದು ಕನ್ಸೂಮರ್ ಥ್ರೆಡ್ ಇರುವುದನ್ನು ಖಚಿತಪಡಿಸುತ್ತದೆ.
- ಇಂಟ್ರೂಸಿವ್ MPSC ಇನ್‌ಬೋಕ್ಸ್: `MpscInbox<T>` ಪ್ರತಿ ಮೌಲ್ಯಕ್ಕೆ ಒಂದು `#[repr(C)]` ಇನ್‌ವೆಲ್ಯಾಪ್ ಅನ್ನು ಅಲೋಕೇಟ್ ಮಾಡುತ್ತದೆ, ಲಿಂಕ್ ನೋಡ್‌ನನ್ನು ಫೀಲ್ಡ್ ಶೂನಿನಲ್ಲಿ ಇರಿಸಲಾಗಿದೆ, ಆದ್ದರಿಂದ ಒಂದು ಇನ್‌ಕ್ಯೂಯ್‌ಗೆ ಒಂದು ಪ್ಯಾಕಿಂಗ್ ಅಲೋಕೇಶನ್ ಮತ್ತು ಒಂದು ವೇಟ್-ಲೆಸ್ `swap` ಮಾತ್ರ ಸಂಭವಿಸುತ್ತದೆ. ಇನ್‌ಕ್ಯೂ ಮಾಡುವಾಗ ಮೊದಲು ಪೆಂಡಿಂಗ್ ಕೌಂಟ್‌ನನ್ನು ಎಕ್ಸ್‌ಟರ್ಡ್ ಮಾಡಿ ನಂತರ ಲಿಂಕ್‌ನನ್ನು ಪುಬ್ಲಿಶ್ ಮಾಡಲಾಗುತ್ತದೆ, ಸ್ಲೀಪ್ ಎಜ್‌ನ ರೀ‌ಚೆಕ್ ಲಿಂಕ್ ಆಗುತ್ತಿರುವ ಎಲೆಮೆಂಟ್ ಅನ್ನು ಪಸೆಹೋಗುವುದಿಲ್ಲ; ಕನ್ಸೂಮರ್ ಬದಿಯ `try_pop` `PopRes::Busy` ಎದುರಾದಾಗ ಬ್ಯಾಕಾಫ್ ಬಳಸುತ್ತದೆ, ಸ್ಪಿನ್ ಮಾಡುವುದಿಲ್ಲ. ಪ್ರೊಡ್ಯೂಸರ್ `MpscPush<'_, T>` ಮೂಲಕ ಬರೆಯುತ್ತದೆ, ಇನ್‌ಬೋಕ್ಸ್ ಇನ್ನೂ `!Sync` ಆಗಿರುತ್ತದೆ, ಏಕ-ಕನ್ಸೂಮರ್ ನಿಬಂಧನೆ ಉಳಿಯುತ್ತದೆ.
- ತ್ರಿ-ಸ್ಥಿತಿ ಸ್ಲೀಪ್ ಎಜ್ ವೇಕ್ಅಪ್: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ಮೂರು ಸ್ಥಿತಿಗಳ ಮೂಲಕ ಎರಡೂ ಬದಿಗಳನ್ನು ನಿರ್ದೇಶಿಸುತ್ತದೆ. ಪ್ರೊಡ್ಯೂಸರ್ ಮೊದಲು ಸಂದೇಶವನ್ನು ಪುಬ್ಲಿಶ್ ಮಾಡಿ, `light_barrier` ನಡೆಸಿದ ನಂತರ ಸ್ಥಿತಿಯನ್ನು ಓದುತ್ತದೆ; `CORE_SLEEPING -> CORE_NOTIFIED` ಈ ಸಂಕೀರ್ಣ ಎಜ್ ಮಾತ್ರ `RemoteWake` ಅನ್ನು ಕರೆದು ಕರ್ನಲ್‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ. ಕನ್ಸೂಮರ್ `prepare_sleep` ಮೊದಲು ಸ್ಲೀಪ್ ಸ್ಥಿತಿಗೆ ಪ್ರವೇಶಿಸಿ, `heavy_barrier` ನಡೆಸಿ, ನಂತರ ಕ್ಯೂವನ್ನು ರೀ‌ಚೆಕ್ ಮಾಡುತ್ತದೆ, ನಿಜವಾಗಿಯೂ ಕಾರ್ಯವಿಲ್ಲದಂತಿದ್ದರೆ ಮಾತ್ರ ಸಸ್ಪೆಂಡ್ ಮಾಡಲು ಅನುಮತಿಸುತ್ತದೆ; ಸಸ್ಪೆಂಡ್ ರಿಟರ್ನ್ ಆದ ನಂತರ `finish_sleep` ಕರೆಯಲಾಗುತ್ತದೆ. `WakeMatrix<R>` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಒಂದು ಸ್ವತಂತ್ರ ಕಾಚ್-ಲೈನ್-ಅಲೈನ್ಡ್ ಗೇಟ್ ಇಡುತ್ತದೆ, `new` ಮೂಲಕ ಸ್ವತಂತ್ರವಾಗಿ ಸ್ಥಿತಿಯನ್ನು ನಿರ್ಮಿಸಬಹುದು, ಅಥವಾ `new_with_state` ಮೂಲಕ ಎಕ್ಸಿಕ್ಯೂಟರ್‌ನ `CoreState` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳಬಹುದು.
- ರಿಮೋಟ್‌ಗೆ `!Send` future ಅನ್ನು ಚಾಲನೆಗೊಳಿಸುವಿಕೆ: `SpawnClient::spawn_on` ನಿರ್ಬಂಧಗಳು `F: AsyncFnOnce() -> T + Send + 'static` ಮತ್ತು `T: Send + 'static`, ಕ್ಲೋಜರ್ ಪರಿಸರ ಮತ್ತು ಔಟ್‌ಪುಟ್ ಕ್ರಾಸ್-ಥ್ರೆಡ್‌ಗೆ ಅಗತ್ಯ, ಕ್ಲೋಜರ್ ಟಾರ್ಗೆಟ್ ಕೋರ್‌ನ ಒಳಗೆ ನಿರ್ಮಿಸುವ future `!Send` ಆಗಿರಬಹುದು, `Rc`, `Cell`, `RefCell` ಹೊಂದಿರಬಹುದು. ಟಾರ್ಗೆಟ್ ಕೋರ್ ಥ್ರೆಡ್ `CoreContext` ಗೆ ಪ್ರವೇಶಿಸಿದ ನಂತರ ಕ್ಲೋಜರ್ ಅನ್ನು ಚಾಲನೆ ಮಾಡಿ, `try_spawn_local` ಮೂಲಕ future ಅನ್ನು ಸ್ಕ್ಯೂಡೂಲ್ ಮಾಡುತ್ತದೆ; panic ಸೆಲೆಕ್ಟ್ ಆಗಿ `MeshError::TaskPanicked` ಆಗಿ ಪರಿವರ್ತನೆಗೊಳ್ಳುತ್ತದೆ. ಫಲಿತಾಂಶ `RemoteJoinHandle<T>` ಮೂಲಕ ರಿಟರ್ನ್ ಆಗುತ್ತದೆ, ಈ ಹ್ಯಾಂಡಲ್ ಏಕ-ಮೌಲ್ಯ ಆಟಮಿಕ್ ಸ್ಲಾಟ್ ಆಧಾರಿತ, ಮೂಲ ಕೋರ್‌ನಲ್ಲಿ, ಮೂರನೇ ಕೋರ್‌ನಲ್ಲಿ ಅಥವಾ ಬಾಹ್ಯ ಎಕ್ಸಿಕ್ಯೂಟರ್‌ನಲ್ಲಿ ಎದುರಿಸಬಹುದು; ಹ್ಯಾಂಡಲ್ ಅನ್ನು ತ್ಯಜಿಸಿದರೆ ಎಚ್ಚೆವನ್ನು ಮುಕ್ತಗೊಳಿಸುತ್ತದೆ, ಕಾರ್ಯವನ್ನು ರದ್ದುಮಾಡುವುದಿಲ್ಲ.
- ಸಾಕೆಟ್ ವಿತರಣೆ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ಕೋರ್ ಸಂಖ್ಯೆ, ರಿಂಗ್ ಕ್ಯಾಪ್ಯಾಸಿಟಿ, ವೇಕ್ ಮ್ಯಾಟ್ರಿಕ್ಸ್ ಮತ್ತು ಸೆಲೆಕ್ಷನ್ ಪಾಲಿಸಿಯನ್ನು ಸ್ಥಿರಗೊಳಿಸುತ್ತದೆ, `split` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಒಂದು `SockCorePort`, ಹಂಚಿಕೊಳ್ಳುವ `Arc<CoreLoadTable>` ಮತ್ತು `Arc<WakeMatrix<R>>` ನೀಡುತ್ತದೆ. `CoreLoadTable` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಒಂದು ಕಾಚ್-ಲೈನ್-ಅಲೈನ್ಡ್ `AtomicU32`; `SelectPolicy::PowerOfTwo` ಎರಡು ಬಾರಿ ರಿಲಾಕ್ಸ್ಡ್ ರೀಡ್ ಮಾಡಿ ಸ್ಥಿರ ಸಮಯದಲ್ಲಿ ಟಾರ್ಗೆಟ್ ಆಯ್ಕೆ ಮಾಡುತ್ತದೆ, `RoundRobin` ಪೋರ್ಟ್-ಪ್ರೈವೇಟ್ ಕರ್ಸರ್ ಬಳಸುತ್ತದೆ, `LeastLoaded` ರೇಖೀಯ ಸ್ಕ್ಯಾನ್ ಮಾಡುತ್ತದೆ. ಪ್ರತಿ ವಿತರಣೆಗೆ ಮೊದಲು `OwnedConnGuard::acquire` ಟಾರ್ಗೆಟ್ ಲೋಡ್ ಸ್ಲಾಟ್ ಅನ್ನು ಆಕ್ರಮಿಸುತ್ತದೆ, ರಿಂಗ್ ತುಂಬಿದಾಗ, ರದ್ದುಮಾಡಿದಾಗ ಅಥವಾ ಮುಚ್ಚಿದಾಗ ಇನ್‌ವೆಲ್ಯಾಪ್ ಡಿಸ್ಟ್ರಕ್ಷನ್ ಜೊತೆಗೆ ಸ್ವಯಂಚಾಲಿತವಾಗಿ ರೋಲ್‌ಬ್ಯಾಕ್ ಆಗುತ್ತದೆ. ಟಾರ್ಗೆಟ್ ಕೋರ್ `try_recv_from` ಅಥವಾ `drain_inbox` ಮೂಲಕ `AdoptedSock<S>` ಪಡೆಯುತ್ತದೆ, ಸಾಕೆಟ್ ಜೀವಂತವಿರುವವರೆಗೆ ಲೋಡ್ ಕೌಂಟ್ ಉಳಿಯುತ್ತದೆ, ಗಾರ್ಡ್ ಮುಕ್ತಗೊಂಡ ನಂತರ ಆ ಕೋರ್‌ನ ಕೌಂಟ್ ಒಂದು ಕಡಿಮೆಯಾಗುತ್ತದೆ, ಇತರ ಸಂಪರ್ಕಗಳಿಲ್ಲದಿದ್ದರೆ ಶೂನ್ಯವಾಗುತ್ತದೆ.

## ಮಾಡ್ಯೂಲ್ ರಚನೆ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ಘೋಷಣೆ, ಕ್ರೇಟ್ ರೂಟ್ ರೀ-ಎಕ್ಸ್‌ಪೋರ್ಟ್, ಕ್ರೇಟ್-ಲೆವಲ್ ಡಾಕ್ಯುಮೆಂಟೇಶನ್ ಮತ್ತು ಗ್ಲೋಬಲ್ ಲಿಂಟ್ ನಿರ್ಬಂಧಗಳು.
- `src/error.rs`: `MeshError` ನಿರ್ದಿಷ್ಟ ಫೇಲ್ ಬ್ರಾಂಚ್‌ಗಳು ಮತ್ತು `Result<T>` ಅಲ್ಯಾಸಿ.
- `src/spsc.rs`: `MeshSpscMatrix` ಮತ್ತು ಪ್ರತಿ-ಕೋರ್ ಎಂಡ್‌ಪಾಯಿಂಟ್ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ಮತ್ತು ಪ್ರೊಡ್ಯೂಸರ್ ಹ್ಯಾಂಡಲ್ `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ತ್ರಿ-ಸ್ಥಿತಿ ಎಜ್ ಮತ್ತು `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ಮತ್ತು ಏಕ-ಮೌಲ್ಯ ರಿಟರ್ನ್ ಸ್ಲಾಟ್.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ಮತ್ತು `SelectPolicy`.
- `examples/spawn_dispatch.rs`: ರಿಮೋಟ್‌ಗೆ `!Send` future ಚಾಲನೆ ಮತ್ತು ಕೋರ್-ವಾರು ಸಾಕೆಟ್ ವಿತರಣೆಯ ಸಂಪೂರ್ಣ ಡೆಮೋ.

## ಬಳಕೆ ಉದಾಹರಣೆ

ಕೆಳಗಿನ ಸಂಪೂರ್ಣ ಚಾಲನೀಯ ಉದಾಹರಣೆ `examples/spawn_dispatch.rs` ಗೆ ಸಂಬಂಧಿಸಿದೆ:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Drives `fut` on the calling thread until it completes.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Dropping the adopted sockets releases every guard and zeroes the table.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## ವಿನ್ಯಾಸ ಹಿನ್ನೆಲೆ

ಕ್ರಾಸ್-ಕೋರ್ ಸಂವಹನಕ್ಕೆ ಎರಡು ಸಾಮಾನ್ಯ ವಿಧಾನಗಳಿವೆ: ಒಂದು ಗ್ಲೋಬಲ್ ಕ್ಯೂವನ್ನು ಹಂಚಿಕೊಳ್ಳುವುದು, ಅಥವಾ ಪ್ರತಿ ಕೋರ್ ಜೋಡಿಗೆ ಸ್ವತಂತ್ರ ಚಾನೆಲ್ ಸ್ಥಾಪಿಸುವುದು. ಗ್ಲೋಬಲ್ ಕ್ಯೂ ಗ್ಲೋಬಲ್ ಸಿಂಕ್ರೊನೈಸೇಶನ್ ಅಗತ್ಯ, ಕೋರ್‌ಗಳ ಸಂಖ್ಯೆ ಹೆಚ್ಚಾದಂತೆ ಸ್ಪರ್ಧೆ ಹೆಚ್ಚು ತೀವ್ರವಾಗುತ್ತದೆ; ಸ್ವತಂತ್ರ ಚಾನೆಲ್‌ಗಳು ಸ್ಪರ್ಧೆಯನ್ನು ಒಂದು ಕೋರ್ ಜೋಡಿಗೆ ಮಾತ್ರ ಮಿತಿಗೊಳಿಸುತ್ತವೆ, ಆದರೆ `core_cnt²` ರಿಂಗ್‌ಗಳ ಸ್ಲಾಟ್ ಮೆಮೊರಿ ನಿಜವಾದ ಸಂವಹನ ಪ್ರಮಾಣಕ್ಕಿಂತ ದೊಡ್ಡ ಮಟ್ಟದಲ್ಲಿ ಮೀರಬಹುದು. `hio_mesh` ಸ್ವತಂತ್ರ ಚಾನೆಲ್‌ಗಳ ಲಾಕ್-ಲೆಸ್ ಲಕ್ಷಣವನ್ನು ಉಳಿಸಿಕೊಂಡು, ಸ್ಲಾಟ್ ಅಲೋಕೇಶನ್ ಅನ್ನು ಮೊದಲ ಬರವಣಿಗೆಯವರೆಗೆ ಒತ್ತಡಿಸುತ್ತದೆ: ಸ್ಥಿರ ವೆಚ್ಚ `core_cnt²` ರಿಂಗ್ ಹೆಡರ್‌ಗಳು ಮತ್ತು `core_cnt` ವೇಕ್ ಗೇಟ್‌ಗಳು ಮಾತ್ರ, ನಿಜವಾದ ವೆಚ್ಚ ಸಕ್ರಿಯ ಏಕಮುಖಿ ಜೋಡಿಗಳೊಂದಿಗೆ ಹೆಚ್ಚುತ್ತದೆ. ನಿರ್ಲಿಪ್ತ ಕೋರ್ ಜೋಡಿಗಳು ಸ್ಲಾಟ್ ಅನ್ನು ಅಲೋಕೇಟ್ ಮಾಡುವುದಿಲ್ಲ, ಕಾಚ್ ಲೈನ್ ಸ್ಪರ್ಧೆ ಸೃಷ್ಟಿಸುವುದಿಲ್ಲ.

ಸ್ಲೀಪ್ ಎಜ್ ವಿನ್ಯಾಸ ಎರಡೂ ಬದಿಗಳ ವೆಚ್ಚ ಅಸಮಮಿತಿಗೆ ಎದುರಿಸುತ್ತದೆ. ಪ್ರೊಡ್ಯೂಸರ್ ಪ್ರತಿ ಸಂದೇಶಕ್ಕೆ ಒಂದು ಬಾರಿ `light_barrier` ಮತ್ತು ಒಂದು ಸ್ಥಿತಿ ರೀಡ್ ಮಾತ್ರ ಮಾಡುತ್ತದೆ, ಚಾಲನೆಯಲ್ಲಿದ್ದ ಅಥವಾ ನೋಟಿಫೈ ಮಾಡಲಾಗಿದ್ದ ಟಾರ್ಗೆಟ್ ಸಿಸ್ಟಮ್ ಕಾಲ್ ಅನ್ನು ಪ್ರಚೋದಿಸುವುದಿಲ್ಲ; ಕನ್ಸೂಮರ್ ಪ್ರತಿ ಸಸ್ಪೆಂಡ್‌ಗೆ ಒಂದು ಬಾರಿ `heavy_barrier` ಮಾತ್ರ ಮಾಡುತ್ತದೆ, ಮತ್ತು ಸ್ಲೀಪ್ ಸ್ಥಿತಿಗೆ ಪ್ರವೇಶಿಸಿದ ನಂತರ ಕ್ಯೂ ರೀ‌ಚೆಕ್‌ನಿಂದ ಲಾಸ್ಟ್ ವೇಕ್ಅಪ್ ವಿಂಡೋವನ್ನು ಬंद್ ಮಾಡುತ್ತದೆ. ನಿಜವಾಗಿಯೂ `CORE_SLEEPING -> CORE_NOTIFIED` ಕ್ರಾಸ್ ಆದ ಸಂದೇಶ ಮಾತ್ರ ಬ್ಯಾಕ್ಎಂಡ್ ವೇಕ್ಅಪ್ ಅನ್ನು ಕರೆಯುತ್ತದೆ, ಆದ್ದರಿಂದ ಹೈ-ಥ್ರುಪುಟ್ ಪಾತ್ ಯೂಸರ್ ಸ್ಪೇಷ್‌ನಲ್ಲಿ ಉಳಿಯುತ್ತದೆ, ಐಡಲ್ ಪಾತ್ ಮಾತ್ರ ಕರ್ನಲ್ ವೆಚ್ಚ ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ. ಗೇಟ್‌ಗಳು ಕೋರ್‌ವಾರು ಸ್ವತಂತ್ರ ಕಾಚ್ ಲೈನ್‌ಗಳನ್ನು ಭರ್ತಿ ಮಾಡುತ್ತವೆ, ಒಂದು ಪ್ರೊಡ್ಯೂಸರ್‌ನ ನೋಟಿಫಿಕೇಶನ್ ಪಕ್ಕದ ಕೋರ್‌ಗಳ ಸ್ಲೀಪ್ ಸ್ಥಿತಿಯನ್ನು ಇನ್‌ವಲಿಡೇಟ್ ಮಾಡುವುದಿಲ್ಲ.

ಸಾಕೆಟ್ ಪ್ಲೇಸ್ಮೆಂಟ್ ಎರಡು-ಆಯ್ಕೆ ರೆಂಡಮ್ ಸೆಲೆಕ್ಷನ್ ಅನ್ನು ಬಳಸುತ್ತದೆ: ಪ್ರತಿ ಬಾರಿ ಎರಡು ಕೋರ್‌ಗಳ ರಿಲಾಕ್ಸ್ಡ್ ಕೌಂಟ್‌ಗಳನ್ನು ಮಾತ್ರ ಓದು ಮತ್ತು ಸ್ವಲ್ಪವಾದವನ್ನು ಆಯ್ಕೆ ಮಾಡಲಾಗುತ್ತದೆ, ಗ್ಲೋಬಲ್ ಲಾಕ್ ಅಗತ್ಯವಿಲ್ಲ, ಎಲ್ಲಾ ಕೋರ್‌ಗಳ ಆಟಮಿಕ್ ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಅಗತ್ಯವೂ ಇಲ್ಲ. `CoreLoadTable` ನ ಕೌಂಟರ್‌ಗಳು ಪ್ರತಿಯೂ ಸ್ವತಂತ್ರ, ಸೆಲೆಕ್ಷನ್ ಫಲಿತಾಂಶ ಪ್ಲೇಸ್ಮೆಂಟ್ ಹಿಂಟ್ ಮಾತ್ರ, ಸಿಂಕ್ರೊನೈಸೇಶನ್ ಪಾಯಿಂಟ್ ಅಲ್ಲ; ನಿಜವಾದ ಸರಿಯತೆ `OwnedConnGuard` ನಿಂದ ಖಚಿತಪಡಿಸಲ್ಪಡುತ್ತದೆ, ರಿಂಗ್ ತುಂಬಿದಾಗ, ರದ್ದುಮಾಡಿದಾಗ ಮತ್ತು ಮುಚ್ಚಿದಾಗ ಇನ್‌ವೆಲ್ಯಾಪ್ ಡಿಸ್ಟ್ರಕ್ಷನ್‌ನಲ್ಲಿ ಖಚಿತವಾಗಿ ಒಮ್ಮೆ ಆಕ್ರಮಣ ರೋಲ್‌ಬ್ಯಾಕ್ ಆಗುತ್ತದೆ. ಸೆಲೆಕ್ಟರ್ ಸ್ಥಿತಿ ಪೋರ್ಟ್ ಜೊತೆಗೆ ಆ ಕೋರ್‌ನಲ್ಲಿ ಉಳಿಯುತ್ತದೆ, `PowerOfTwo` ಮತ್ತು `RoundRobin` ಸ್ಥಿರ ಸಮಯ, `LeastLoaded` ರೇಖೀಯ ಸ್ಕ್ಯಾನ್.
