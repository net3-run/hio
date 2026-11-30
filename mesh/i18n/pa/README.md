[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio ਰਨਟਾਈਮ ਦਾ ਕ੍ਰੋਸ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ ਲੇਅਰ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ ਮਲਟੀ-ਕੋਰ ਅਤੇ ਥ੍ਰੇਡ-ਬਾਊਂਡਿੰਗ ਰਨਟਾਈਮ ਲਈ। ਇਹ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਇੱਕ ਡਾਇਰਕਟਿਡ SPSC ਚੈਨਲ ਕਾਇਮ ਰੱਖਦਾ ਹੈ, ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਇਨਬੌਕਸ ਕਾਇਮ ਰੱਖਦਾ ਹੈ ਜਿਸ 'ਚ ਬਾਹਰੀ ਪ੍ਰੋਡਿਊਸਰ ਏਂਡਰੈਂਟਲੀ ਲਿਖ ਸਕਦੇ ਹਨ, ਅਤੇ ਥ੍ਰੀ-ਸਟੇਟ ਸਲੀਪ ਇੱਜ ਨਾਲ ਕ੍ਰੋਸ-ਕੋਰ ਵੇਕਅੱਪ ਨੂੰ ਸਹਿ-ਕੋਆਰਡੀਨੇਟ ਕਰਦਾ ਹੈ।

ਚੈਨਲ ਅਤੇ ਇਨਬੌਕਸ ਉੱਪਰ ਦੋ ਸਬ-ਸਿਸਟਮ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ: `SockDispatcher` ਲਿਸਨਿੰਗ ਸਾਈਡ ਤੇ ਮਿਲੇ ਅਣਬਾਈਂਡ ਸਾਕੇਟਾਂ ਨੂੰ ਲੋਡ-ਬਲੈਂਸਿੰਗ ਨਾਲ ਕੋਰਾਂ 'ਚ ਵੰਡਦਾ ਹੈ; `SpawnHub` ਕੋਰ-ਵਾਧੀ ਇਨਬੌਕਸ ਬਣਾਉਂਦਾ ਅਤੇ worker ਤੇ client 'ਚ ਵੰਡਦਾ ਹੈ, `SpawnClient::spawn_on` `!Send` ਫਿਊਚਰ ਨੂੰ ਨਿਰਦਿਸ਼ਟ ਕੋਰ 'ਤੇ ਚਲਾਉਣ ਲਈ ਖੇਪਦਾ ਹੈ। ਦੋਵੇਂ ਪਾਥ ਸਿਰਫ਼ ਅਧਿਕਾਰ ਤਾਂਹਦੇ ਹਨ, ਟਾਸਕ ਸਟੇਟ ਸ਼ੇਅਰ ਨਹੀਂ ਕਰਦੇ।

## ਕੋਰ ਫੀਚਰ

- ਲੇਜ਼ੀ-ਆਲੋਕੇਟਿਡ ਡਾਇਰਕਟਿਡ SPSC ਮੈਟ੍ਰਿਕਸ: `MeshSpscMatrix::new(core_cnt, ring_cap)` ਸਿਰਫ਼ `core_cnt²` `CachePad<LazySpscRing<T>>` ਹੈੱਡਰ ਆਲੋਕੇਟ ਕਰਦਾ ਹੈ, ਸਲੋਟ ਏਰੇਅ ਨੂੰ ਸਿਰਫ਼ ਪਹਿਲੀ ਲਿਖਾਈ ਤੇ ਆਲੋਕੇਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਅਣਕਮਿਊਨਿਕੇਟਿਡ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਅਤੇ ਅਵਰਤਿਊਡ ਡਾਇਗੋਨਲ ਸਲੋਟ ਮੈਮੋਰੀ ਨਹੀਂ ਲੈਂਦੇ। `CachePad` x86_64 ਅਤੇ aarch64 'ਤੇ 128 ਬਾਈਟ ਐਲਾਈਨਮੈਂਟ 'ਤੇ ਹੁੰਦਾ ਹੈ, ਐਡਜ਼ੈਂਟ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਕੈਸ਼ ਲਾਈਨ ਖੋਹ ਨਹੀਂ ਕਰਦੇ। ਮੈਟ੍ਰਿਕਸ `!Sync` ਹੈ, `split` ਕੋਰ-ਵਾਧੀ ਯੂਨਿਕ `CoreEndpoint` ਕੱਢਦਾ ਹੈ; ਐਂਡਪੋਇੰਟ `Send` ਪਰ `!Sync` ਹੈ, ਜੋ ਯਕੀਨੀ ਬਣਾਉਂਦਾ ਹੈ ਕਿ ਹਰ ਰਿੰਗ 'ਚ ਸਿਰਫ਼ ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰੇਡ ਅਤੇ ਇੱਕ ਕੰਜਿਊਮਰ ਥ੍ਰੇਡ ਹੋਵੇ।
- ਇੰਟ੍ਰਿਊਸਿਵ MPSC ਇਨਬੌਕਸ: `MpscInbox<T>` ਹਰ ਵੈਲਿਊ ਲਈ ਇੱਕ `#[repr(C)]` ਐਨਵੈਲਪ ਆਲੋਕੇਟ ਕਰਦਾ ਹੈ, ਲਿੰਕ ਨੋਡ ਫੀਲਡ ਜ਼ੀਰੋ 'ਤੇ ਹੁੰਦਾ ਹੈ, ਇਸਲਈ ਇੱਕ ਇਨਕਿਊ ਕੇਵਲ ਇੱਕ ਬਕਸਿੰਗ ਐਲੋਕੇਸ਼ਨ ਅਤੇ ਇੱਕ ਵੇਟ-ਫ੍ਰੀ `swap` ਕਰਦਾ ਹੈ। ਇਨਕਿਊ ਪਹਿਲਾਂ ਪੈਂਡਿੰਗ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ ਫਿਰ ਲਿੰਕ ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, ਸਲੀਪ ਇੱਜ ਦਾ ਰੀ-ਚੈੱਕ ਲਿੰਕਿੰਗ ਤੱਥ ਲੁੱਕੇ ਨਹੀਂ ਜਾਂਦਾ; ਕੰਜਿਊਮਰ ਸਾਈਡ `try_pop` `PopRes::Busy` 'ਤੇ ਬੈਕਆਫ਼ ਵਰਤਦਾ ਹੈ, ਹੁਲਾ ਜਾਂਦਾ ਨਹੀਂ। ਪ੍ਰੋਡਿਊਸਰ `MpscPush<'_, T>` ਰਾਹੀਂ ਲਿਖਦੇ ਹਨ, ਇਨਬੌਕਸ ਆਪ `!Sync` ਰਹਿੰਦਾ ਹੈ, ਸਿੰਗਲ-ਕੰਜਿਊਮਰ ਬਾਊਂਡ ਸਚਾ ਰਹਿੰਦਾ ਹੈ।
- ਥ੍ਰੀ-ਸਟੇਟ ਸਲੀਪ ਇੱਜ ਵੇਕਅੱਪ: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ਤਿੰਨ ਸਟੇਟਾਂ ਨਾਲ ਦੋਵਾਂ ਪਾਸਿਆਂ ਦਾ ਸਹਿ-ਕੋਆਰਡੀਨੇਸ਼ਨ ਕਰਦਾ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਪਹਿਲਾਂ ਮੈਸੇਜ਼ ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, `light_barrier` ਚਲਾ ਕੇ ਸਟੇਟ ਪੜ੍ਹਦਾ ਹੈ; ਸਿਰਫ਼ `CORE_SLEEPING -> CORE_NOTIFIED` ਇਹ ਤੰਗ ਇੱਜੀ ਹੈ ਜਿੱਥੇ `RemoteWake` ਕਾਲ ਕੀਤੀ ਜਾਂਦੀ ਹੈ। ਕੰਜਿਊਮਰ `prepare_sleep` ਪਹਿਲਾਂ ਸਲੀਪ ਸਟੇਟ 'ਚ ਦਾਖਲ ਹੁੰਦਾ ਹੈ, `heavy_barrier` ਚਲਾਉਂਦਾ ਹੈ, ਫਿਰ ਕੋਆ ਦਾ ਰੀ-ਚੈੱਕ ਕਰਦਾ ਹੈ, ਸਿਰਫ਼ ਅਸਲ ਵਿੱਚ ਕੋਈ ਕੰਮ ਨਾ ਹੋਵੇ ਤਾਂ ਸੁਸਪੈਂਡ ਆਜ਼ਾਦ; ਸੁਸਪੈਂਡ ਵਾਪਸੀ ਮਗਰੋਂ `finish_sleep` ਕਾਲਦਾ ਹੈ। `WakeMatrix<R>` ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਅਲੱਗ ਕੈਸ਼-ਲਾਈਨ-ਐਲਾਈਨਿਡ ਗੇਟ ਸੰਭਾਲਦਾ ਹੈ, `new` ਨਾਲ ਅਲੱਗ ਸਟੇਟ ਬਣਾ ਸਕਦਾ ਹੈ, `new_with_state` ਨਾਲ ekਸਕਿਊਟਰ ਦਾ `CoreState` ਸ਼ੇਅਰ ਕਰ ਸਕਦਾ ਹੈ।
- ਰਿਮੋਟ `!Send` ਫਿਊਚਰ ਚਲਾਉਣਾ: `SpawnClient::spawn_on` ਦੀ ਬਾਊਂਡ `F: AsyncFnOnce() -> T + Send + 'static` ਅਤੇ `T: Send + 'static` ਹੈ, ਕਲੋਜ਼ਰਾਈਨ ਏਨਵਾਇਰਨਮੈਂਟ ਅਤੇ ਔਪਟਿਊਟ ਕ੍ਰੋਸ-ਥ੍ਰੇਡ ਰਹਿਣੇ ਚਾਹੀਦੇ ਹਨ, ਕਲੋਜ਼ਰਾਈਨ ਤੇ ਨਿਰਮਿਤ ਫਿਊਚਰ `!Send` ਹੋ ਸਕਦਾ ਹੈ, `Rc`, `Cell`, `RefCell` ਰੱਖ ਸਕਦਾ ਹੈ। ਟਾਰਗੇਟ ਕੋਰ ਥ੍ਰੇਡ `CoreContext` 'ਚ ਆਉਣ ਤੇ ਕਲੋਜ਼ਰਾਈਨ ਚਲਾਉਂਦਾ ਹੈ, `try_spawn_local` ਨਾਲ ਫਿਊਚਰ ਸੈਡਿਊਲ ਕਰਦਾ ਹੈ; ਪੈਨਿਕ ਕੈਪਚਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ `MeshError::TaskPanicked` 'ਚ ਬਦਲਦਾ ਹੈ। ਨਤੀਜਾ `RemoteJoinHandle<T>` ਰਾਹੀਂ ਮਿਲਦਾ ਹੈ, ਇਹ ਹੈਂਡਲ ਸਿੰਗਲ-ਵੈਲਿਊ ਏਟਮਿਕ ਸਲੋਟ ਤੇ ਆਧਾਰਿਤ ਹੈ, ਮੂਲ ਕੋਰ, ਤੀਜੇ ਕੋਰ, ਜਾਂ ਬਾਹਰੀ ekਸਕਿਊਟਰ 'ਚ await ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; ਹੈਂਡਲ ਛੱਡਣਾ ਸਿਰਫ਼ await ਖਤਮ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੈਂਸਲ ਨਹੀਂ ਕਰਦਾ।
- ਸਾਕੇਟ ਡਿਸਪੈਚ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ਕੋਰ ਗਿਣਤੀ, ਰਿੰਗ ਕੈਪਾਸਿਟੀ, ਵੇਕ ਮੈਟ੍ਰਿਕਸ ਅਤੇ ਸਿਲੈਕਸ਼ਨ ਪਾਲੀਸੀ ਫਿਕਸ ਕਰਦਾ ਹੈ, `split` ਹਰ ਕੋਰ 'ਤੇ ਇੱਕ `SockCorePort`, ਸ਼ੇਅਰਡ `Arc<CoreLoadTable>` ਅਤੇ `Arc<WakeMatrix<R>>` ਦਿੰਦਾ ਹੈ। `CoreLoadTable` ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਕੈਸ਼-ਲਾਈਨ-ਐਲਾਈਨਿਡ `AtomicU32`; `SelectPolicy::PowerOfTwo` ਸਿਰਫ਼ ਦੋ ਲਕਸ਼ ਰਿੱਡ ਕਰਦਾ ਹੈ ਅਤੇ ਕੋਂਸਟੈਂਟ ਟਾਈਮ 'ਚ ਟਾਰਗੇਟ ਚੁਣਦਾ ਹੈ, `RoundRobin` ਪੋਰਟ-ਪ੍ਰਾਈਵਟ ਕਰਸਰ ਵਰਤਦਾ ਹੈ, `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਕਰਦਾ ਹੈ। ਹਰ ਡਿਸਪੈਚ 'ਚ ਪਹਿਲਾਂ `OwnedConnGuard::acquire` ਟਾਰਗੇਟ ਲੋਡ ਸਲੋਟ ਚੁੱਕਦਾ ਹੈ, ਰਿੰਗ ਫੁੱਲ, ਕੈਂਸਲ ਜਾਂ ਕਲੋਜ਼ ਤੇ ਐਨਵੈਲਪ ਡਿਸਟ੍ਰਕਟਸ਼ਨ ਨਾਲ ਓਟੋਮੈਟਿਕ ਰੋਲਬੈਕ ਹੁੰਦਾ ਹੈ। ਟਾਰਗੇਟ ਕੋਰ `try_recv_from` ਜਾਂ `drain_inbox` ਰਾਹੀਂ `AdoptedSock<S>` ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ, ਸਾਕੇਟ ਜੀਵਨ ਕਾਲ 'ਚ ਲੋਡ ਕਾਊਂਟ ਰਹਿੰਦਾ ਹੈ, ਗਾਰਡ ਰਿਲੀਜ਼ ਕਰਨ ਤੇ ਉਹ ਕੋਰ ਦਾ ਕਾਊਂਟ ਇੱਕ ਘਟਦਾ ਹੈ, ਬਾਕੀ ਕੋਈ ਕਨੈਕਸ਼ਨ ਨਾ ਹੋਵੇ ਤਾਂ ਜ਼ੀਰੋ ਹੋ ਜਾਂਦਾ ਹੈ।

## ਮੌਡਿਊਲ ਢਾਂਚਾ

- `src/lib.rs`: ਮੌਡਿਊਲ ਡਿਕਲੇਰੇਸ਼ਨ, crate ਰੁੱਟ ਰੀ-ਐਕਸਪੋਰਟ, crate-ਲੈਵਲ ਡੌਕਿਊਮੈਂਟੇਸ਼ਨ ਅਤੇ ਗਲੋਬਲ ਲਿੰਟ ਬਾਊਂਡਸ।
- `src/error.rs`: `MeshError` ਦੇ ਹਰ ਫੈਲਿਊਰ ਬ੍ਰਾਂਚ ਅਤੇ `Result<T>` ਐਲੀਅਸ।
- `src/spsc.rs`: `MeshSpscMatrix` ਅਤੇ ਕੋਰ-ਵਾਧੀ ਐਂਡਪੋਇੰਟ `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ਅਤੇ ਪ੍ਰੋਡਿਊਸਰ ਹੈਂਡਲ `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ਥ੍ਰੀ-ਸਟੇਟ ਇੱਜ ਅਤੇ `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ਅਤੇ ਸਿੰਗਲ-ਵੈਲਿਊ ਰਿਟਰਨ ਸਲੋਟ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ਅਤੇ `SelectPolicy`।
- `examples/spawn_dispatch.rs`: ਰਿਮੋਟ `!Send` ਫਿਊਚਰ ਚਲਾਉਣਾ ਅਤੇ ਕੋਰ-ਵਾਧੀ ਸਾਕੇਟ ਡਿਸਪੈਚ ਦਾ ਪੂਰਾ ਡੈਮੋ।

## ਯੂਜ਼ੇਜ਼ ਏਗਜ਼ੈਂਪਲ

ਹੇਠ ਦਿੱਤਾ ਪੂਰਾ ਚਲਾਇਆ ਜਾਣ ਯੋਗ ਏਗਜ਼ੈਂਪਲ `examples/spawn_dispatch.rs` ਨਾਲ ਜੁੜਦਾ ਹੈ:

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

## ਡਿਜ਼ਾਈਨ ਪਿਛੋਕੜ

ਕ੍ਰੋਸ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ 'ਚ ਦੋ ਆਮ ਤਰੀਕੇ ਹਨ: ਇੱਕ ਗਲੋਬਲ ਕੋਆ ਸ਼ੇਅਰ ਕਰਨਾ, ਜਾਂ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਅਲੱਗ ਚੈਨਲ ਬਣਾਉਣਾ। ਸ਼ੇਅਰਡ ਕੋਆ ਲਈ ਗਲੋਬਲ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਚਾਹੀਦੀ ਹੈ, ਜਿੰਨੇ ਵੱਧ ਕੋਰ ਉੱਨੀ ਜ਼ਿਆਦਾ ਖੋਹ; ਅਲੱਗ ਚੈਨਲ ਖੋਹ ਨੂੰ ਇੱਕ ਜੋੜੇ ਤੱਕ ਸੀਮਿਤ ਕਰਦੇ ਹਨ, ਪਰ `core_cnt²` ਰਿੰਗਾਂ ਦੀ ਸਲੋਟ ਮੈਮੋਰੀ ਅਸਲ ਕਮਿਊਨਿਕੇਸ਼ਨ ਤੋਂ ਕਾਫੀ ਵੱਧ ਹੋ ਸਕਦੀ ਹੈ। `hio_mesh` ਅਲੱਗ ਚੈਨਲਾਂ ਦੀ ਲੌਕ-ਫ੍ਰੀ ਧਰਮ ਬਣਾਈ ਰੱਖਦਾ ਹੈ, ਸਮੇਸ਼ ਸਲੋਟ ਐਲੋਕੇਸ਼ਨ ਨੂੰ ਪਹਿਲੀ ਲਿਖਾਈ ਤੱਕ ਮੁਕਲਾਹਾ ਕਰਦਾ ਹੈ: ਫਿਕਸਡ ਕਾਸਟ ਸਿਰਫ਼ `core_cnt²` ਰਿੰਗ ਹੈੱਡਰ ਅਤੇ `core_cnt` ਵੇਕ ਗੇਟ ਹਨ, ਅਸਲ ਕਾਸਟ ਐਕਟਿਵ ਡਾਇਰਕਟਿਡ ਜੋੜਿਆਂ ਨਾਲ ਵਧਦਾ ਹੈ। ਆਈਡਲ ਕੋਰ ਜੋੜੇ ਨਾ ਤਾਂ ਸਲੋਟ ਆਲੋਕੇਟ ਕਰਦੇ ਹਨ, ਨਾ ਕੈਸ਼-ਲਾਈਨ ਖੋਹ ਪੈਦਾ ਕਰਦੇ ਹਨ।

ਸਲੀਪ ਇੱਜ ਦਾ ਡਿਜ਼ਾਈਨ ਦੋਵਾਂ ਪਾਸਿਆਂ ਦੀ ਅਸਮਮਿਤ ਕਾਸਟ ਲਈ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਹਰ ਮੈਸੇਜ਼ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `light_barrier` ਅਤੇ ਇੱਕ ਸਟੇਟ ਰਿੱਡ ਕਰਦਾ ਹੈ, ਰਨਿੰਗ ਜਾਂ ਨੋਟੀਫਾਈਡ ਟਾਰਗੇਟ ਸਿਸਟਮ ਕਾਲ ਨਹੀਂ ਚਲਾਉਂਦਾ; ਕੰਜਿਊਮਰ ਹਰ ਸੁਸਪੈਂਡ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `heavy_barrier` ਕਰਦਾ ਹੈ, ਅਤੇ ਸਲੀਪ ਸਟੇਟ 'ਚ ਦਾਖਲ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕੋਆ ਰੀ-ਚੈੱਕ ਨਾਲ ਲੁੱਕੇ ਵੇਕਅੱਪ ਵਿੰਡੋ ਨੂੰ ਬੰਦ ਕਰਦਾ ਹੈ। ਸਿਰਫ਼ `CORE_SLEEPING -> CORE_NOTIFIED` ਕਰੋਸ਼ ਕਰਨ ਵਾਲੇ ਮੈਸੇਜ਼ ਹੀ ਬੈਕਏਂਡ ਵੇਕਅੱਪ ਕਾਲ ਕਰਦੇ ਹਨ, ਇਸਲਈ ਹਾਈ-ਥਰੁਪੁੱਟ ਪਾਥ ਯੂਜ਼ਰ-ਸਪੇਸ 'ਚ ਰਹਿੰਦਾ ਹੈ, ਆਈਡਲ ਪਾਥ ਹੀ ਕਰਨਲ ਕਾਸਟ ਭੁਗਤਾਨ ਕਰਦਾ ਹੈ। ਗੇਟ ਕੋਰ-ਵਾਧੀ ਅਲੱਗ ਕੈਸ਼ ਲਾਈਨ 'ਚ ਭਰੇ ਜਾਂਦੇ ਹਨ, ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਦਾ ਨੋਟੀਫਿਕੇਸ਼ਨ ਐਡਜ਼ੈਂਟ ਕੋਰਾਂ ਦੀ ਸਲੀਪ ਸਟੇਟ ਨੂੰ ਇਨਵੈਲਿਡ ਨਹੀਂ ਕਰਦਾ।

ਸਾਕੇਟ ਪਲੇਸਮੈਂਟ ਕੁਆਡਰੇਟਿਕ ਰੈਂਡਮ ਸਿਲੈਕਸ਼ਨ ਵਰਤਦਾ ਹੈ: ਹਰ ਵਾਰ ਸਿਰਫ਼ ਦੋ ਕੋਰਾਂ ਦੇ ਲਕਸ਼ ਕਾਊਂਟ ਪੜ੍ਹੇ ਜਾਂਦੇ ਹਨ ਅਤੇ ਹਲਕਾ ਵਾਲਾ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ, ਗਲੋਬਲ ਲਾਕ ਨਹੀਂ ਚਾਹੀਦੀ, ਨਾ ਸਾਰੇ ਕੋਰਾਂ ਦਾ ਏਟਮਿਕ ਸਨੈਪਸ਼ਾਟ। `CoreLoadTable` ਦੇ ਕਾਊਂਟਰ ਇੱਕ-ਦੂਜੇ ਤੋਂ ਅਲੱਗ ਹਨ, ਸਿਲੈਕਸ਼ਨ ਨਤੀਜਾ ਸਿਰਫ਼ ਪਲੇਸਮੈਂਟ ਹਿੰਤ ਹੈ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਪੋਆਂਟ ਨਹੀਂ; ਅਸਲ ਸਹੀਤਾ `OwnedConnGuard` ਦੁਆਰਾ ਪੱਕੀ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਰਿੰਗ ਫੁੱਲ, ਕੈਂਸਲ ਅਤੇ ਕਲੋਜ਼ ਸਾਰੇ ਐਨਵੈਲਪ ਡਿਸਟ੍ਰਕਟਸ਼ਨ 'ਤੇ ਧਿਆਨ ਨਾਲ ਇੱਕ ਵਾਰ ਚੁੱਕਣਾ ਰੋਲਬੈਕ ਕਰਦੇ ਹਨ। ਸਿਲੈਕਟਰ ਸਟੇਟ ਪੋਰਟ ਨਾਲ ਅਪਣੇ ਕੋਰ 'ਤੇ ਰਹਿੰਦਾ ਹੈ, `PowerOfTwo` ਅਤੇ `RoundRobin` ਕੋਂਸਟੈਂਟ-ਟਾਈਮ ਹਨ, `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਹੈ।
