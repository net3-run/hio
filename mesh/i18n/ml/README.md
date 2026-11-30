[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio റ്റൗണ്ടൈമിന്റെ കോർ-ഇടക്കുള്ള ആശയവിനിമയ പാളി, ഷെയേർഡ് മെമറി മൾട്ടികോറും ത്രെഡ്-ബൗണ്ടഡ് റ്റൗണ്ടൈമുകൾക്കുമായാണ്. ഇത് ഓരോ കോർ ജോഡിக்கும் ഒരു ഡയറക്ടഡ് സിംഗിൾ-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ ചാനൽ നിലനിർത്തുന്നു, ഓരോ കോറിനും ബാഹ്യ പ്രൊഡ്യൂസർമാർ സമാന്തരമായി എഴുതാൻ കഴിയുന്ന ഒരു ഇൻബോക്സ് നിലനിർത്തുന്നു, മൂന്ന്-സ്ഥിതി സ്ലിപ്പ് ഇഡ്ജുകൾ ഉപയോഗിച്ച് കോർ-ഇടക്കുള്ള വേക്കപ്പുകൾ ഓർഡിനേറ്റ് ചെയ്യുന്നു.

ചാനലുകളും ഇൻബോക്സുകളുമുപരി രണ്ട് സബ്‌സിസ്റ്റങ്ങൾ നൽകുന്നു: `SockDispatcher` ലിസ്റ്റൻ സൈഡിൽ ലഭിക്കുന്ന അബൗണ്ടഡ് സോക്കറ്റുകൾ ലോഡ് അനുസരിച്ച് വിവിധ കോറുകളിലേക്ക് വിതരണം ചെയ്യുന്നു; `SpawnHub` കോർ-അടിസ്ഥാനത്തിൽ ഇൻബോക്സുകൾ സ്ഥാപിച്ച് worker ഉം client ഉമായി വിഭജിക്കുന്നു, `SpawnClient::spawn_on` `!Send` future നിർദ്ദിഷ്ട കോറിൽ എക്സിക്യൂട്ട് ചെയ്യാൻ പലായനം ചെയ്യുന്നു. രണ്ട് പാതകളും സ്വത്തവകാശം മാത്രം കൈമാറുന്നു, ടാസ്ക് സ്റ്റേറ്റ് ഷെയർ ചെയ്യില്ല.

## പ്രധാന സവിശേഷതകൾ

- ലേസി ഹോക്കേറ്റുചെയ്ത ഡയറക്ടഡ് SPSC മാട്രിക്സ്: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` ഹെഡുകൾ മാത്രം ഹോക്കേറ്റ് ചെയ്യുന്നു, സളോട്ട് ഏരേസ് ആദ്യ എഴുതിൽ മാത്രം ഹോക്കേറ്റ് ചെയ്യുന്നു. ആശയവിനിമയം നടത്താത്ത ഡയറക്ടഡ് ജോഡികളും ഉപയോഗിക്കാത്ത ഡയഗണലുകളും സളോട്ട് മെമറി ഉപയോഗിക്കുന്നില്ല. `CachePad` x86_64-ലും aarch64-ലും 128 ബൈറ്റ് അലൈൻമെന്റ് പിന്തുണയ്ക്കുന്നു, അടുത്തുള്ള ഡയറക്ടഡ് ജോഡികൾ കാച്ച്-റോ കൺടെൻഷൻ തമ്മിൽ മുട്ടുകില്ല. മാട്രിക്സ് `!Sync` ആണ്, `split` കോർ-അടിസ്ഥാനത്തിൽ ഒരൊറ്റ `CoreEndpoint` വേർതിരിച്ചുനൽകുന്നു; എൻഡ്പോയിന്റ് `Send` എന്നാൽ `!Sync`, ഓരോ റിംഗിനും ഒരു പ്രൊഡ്യൂസർ ത്രെഡും ഒരു കൺസ്യൂമർ ത്രെഡും മാത്രമേ ഉണ്ടാകുമെന്ന് ഉറപ്പുനൽകുന്നു.
- ഇൻട്രൂസിവ് MPSC ഇൻബോക്സ്: `MpscInbox<T>` ഓരോ മൂല്യത്തിനും `#[repr(C)]` ഏൻവലോപ്പ് ഒന്ന് ഹോക്കേറ്റ് ചെയ്യുന്നു, ലിങ്ക് നോഡ് ഫീൽഡ് പൂജ്യത്തിലായതിനാൽ ഒരു ഇൻക്യൂയുടെയും ഒരു പേക്കിംഗ് ഹോക്കേഷനും ഒരു വെയ്റ്റ്-ഫ്രി `swap`-ഉം മാത്രം. ഇൻക്യൂ ആദ്യം പെൻഡിംഗ് കൗണ്ട് വർദ്ധിപ്പിച്ച് പിന്നെ ലിങ്ക് പ്രക്ഷേപണം ചെയ്യുന്നു, സ്ലിപ്പ് ഇഡ്ജിന്റെ പുനഃപരിശോധന ലിങ്കിംഗ് പ്രക്രിയയിലുള്ള എലമെന്റ് ഒഴുവിലാക്കില്ല; കൺസ്യൂം സൈഡിലെ `try_pop` `PopRes::Busy` കണ്ടാൽ ബാക്ക്ഓഫ് ഉപയോഗിക്കുന്നു, ഭവനത്തിൽ തിരിച്ചുപോകില്ല. പ്രൊഡ്യൂസർ `MpscPush<'_, T>` വഴി എഴുതുന്നു, ഇൻബോക്സ് സ്വയം `!Sync` ആയി നിലനിർത്തുന്നു, സിംഗിൾ-കൺസ്യൂമർ നിയമം പാലിക്കപ്പെടുന്നു.
- മൂന്ന്-സ്ഥിതി സ്ലിപ്പ് ഇഡ്ജ് വേക്കപ്പ്: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` എന്ന മൂന്ന് സ്ഥിതികൾ ഉപയോഗിച്ച് രണ്ട് വശങ്ങളും ഓർഡിനേറ്റ് ചെയ്യുന്നു. പ്രൊഡ്യൂസർ ആദ്യം സന്ദേശം പ്രക്ഷേപണം ചെയ്യുന്നു, `light_barrier` നടത്തിയ ശേഷം സ്ഥിതി വായിക്കുന്നു; `CORE_SLEEPING -> CORE_NOTIFIED` എന്ന സിംഗ്ഗ് ഇഡ്ജ് മാത്രമേ `RemoteWake` വഴി കേണലിലേക്ക് പ്രവേശിക്കൂ. കൺസ്യൂമർ `prepare_sleep` ആദ്യം സ്ലിപ്പിംഗ് സ്ഥിതിയിലേക്ക് കടക്കുന്നു, `heavy_barrier` നടത്തുന്നു, പിന്നെ ക്യൂവ് പുനഃപരിശോധന ചെയ്യുന്നു, യഥാർത്ഥത്തിൽ ജോലി ഇല്ലെങ്കിൽ മാത്രം സസ്‌പെൻഡ് ചെയ്യാൻ അനുവദിക്കുന്നു; സസ്‌പെൻഡ് തിരിച്ചുവന്ന ശേഷം `finish_sleep` വിളിക്കുന്നു. `WakeMatrix<R>` ഓരോ കോറിനും വേർതെറ്റിയ കാച്ച്-റോ അലൈൻഡ് ഗേറ്റ് ഒന്ന് സംരക്ഷിക്കുന്നു, `new` വഴി സ്വതന്ത്രമായി സ്ഥിതി സൃഷ്ടിക്കാമോ, `new_with_state` വഴി എക്സിക്യൂട്ടറുടെ `CoreState` ഷെയർ ചെയ്യാമോ.
- റിമോട്ട് എക്സിക്യൂഷൻ `!Send` future: `SpawnClient::spawn_on` ന്റെ നിബന്ധനകൾ `F: AsyncFnOnce() -> T + Send + 'static` ഉം `T: Send + 'static` ഉം; ക്ലോസറിന്റെ പരിസരവും ഔട്ട്പുറ്റും ത്രെഡ്-ക്രോസാകണം വേണം, ടാർഗറ്റ് കോറിൽ ക്ലോസർ നിർമ്മാണം ചെയ്യുന്ന future `!Send` ആകാം, `Rc`, `Cell`, `RefCell` ഹോൾഡ് ചെയ്യാം. ടാർഗറ്റ് കോർ ത്രെഡ് `CoreContext`-ലേക്ക് പ്രവേശിച്ച ശേഷം ക്ലോസർ എക്സിക്യൂട്ട് ചെയ്യുന്നു, `try_spawn_local` ഉപയോഗിച്ച് future ഷെഡ്യൂൾ ചെയ്യുന്നു; panic പിടിച്ചെടുത്ത് `MeshError::TaskPanicked`-ലേക്ക് മാറ്റുന്നു. ഫലം `RemoteJoinHandle<T>` വഴി തിരിച്ചുവരുന്നു, ഈ ഹാൻഡിൽ സിംഗിൾ-മൂല്യ അറ്റോമിക് സളോട്ടിൽ അടിസ്ഥാനപ്പെടുത്തിയാണ്, ഒറിജിനൽ കോർ, മൂന്നാം കോർ, അല്ലെങ്കിൽ ബാഹ്യ എക്സിക്യൂട്ടറിൽ വെയ്റ്റ് ചെയ്യാം; ഹാൻഡിൽ ഉപേക്ഷിച്ചാൽ വെയ്റ്റിംഗ് മാത്രം ഒഴിവാക്കുന്നു, ടാസ്ക് റദ്ദാക്കുന്നില്ല.
- സോക്കറ്റ് ഡിസ്പാച്ചിംഗ്: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` കോർ എണ്ണം, റിംഗ് ക്യാപ്പാസിറ്റി, വേക്ക് മാട്രിക്സ്, തിരഞ്ഞെടുപ്പ് നയം എന്നിവ സ്ഥിരീകരിക്കുന്നു; `split` ഓരോ കോറിനും ഒരു `SockCorePort`, ഷെയേർഡ് `Arc<CoreLoadTable>` ഉം `Arc<WakeMatrix<R>>` ഉം നൽകുന്നു. `CoreLoadTable` ഓരോ കോറിനും കാച്ച്-റോ അലൈൻഡ് `AtomicU32` ഒന്ന്; `SelectPolicy::PowerOfTwo` രണ്ട് ലോക്ക്സ് റീഡുകൾ മാത്രം നടത്തി റൊക്കൽ സമയത്ത് ലക്ഷ്യം തിരഞ്ഞെടുക്കുന്നു, `RoundRobin` പോർട്ട്-പ്രൈവേറ്റ് കർസർ ഉപയോഗിക്കുന്നു, `LeastLoaded` ലീനിയർ സ്കാൻ ചെയ്യുന്നു. ഓരോ ഡിസ്പാച്ചിലും ആദ്യം `OwnedConnGuard::acquire` ലക്ഷ്യ ലോഡ് സളോട്ട് ഓക്യൂപ്പൈ ചെയ്യുന്നു, റിംഗ് പൂർണ്ണമാകുമ്പോൾ, റദ്ദാക്കലോ, അടയ്ക്കലോ സംഭവിക്കുമ്പോൾ ഏൻവലോപ്പ് ഡിസ്റ്റ്രക്ഷനോടെ സ്വയം റോൾബാക്ക് ചെയ്യുന്നു. ടാർഗറ്റ് കോർ `try_recv_from` അല്ലെങ്കിൽ `drain_inbox` വഴി `AdoptedSock<S>` നേടുന്നു, സോക്കറ്റ് ജീവിതം മുഴുവനും ലോഡ് കൗണ്ട് നിലനിർത്തുന്നു, ഗാർഡ് റിലീസ് ചെയ്ത ശേഷം ആ കോറിന്റെ കൗണ്ട് ഒന്ന് കുറയ്ക്കുന്നു, മറ്റ് കണക്ഷനുകൾ ഇല്ലെങ്കിൽ പൂജ്യമാക്കുന്നു.

## മൊഡ്യൂൾ ഘടന

- `src/lib.rs`: മൊഡ്യൂൾ പ്രഖ്യാപനം, crate റൂട്ട് റീ-എക്സ്പോർട്ട്, crate-ലെവൽ ഡോക്യുമെന്റേഷൻ, ഗ്ലോബൽ ലിന്റ് നിബന്ധന.
- `src/error.rs`: `MeshError` ന്റെ ഓരോ ഫെയിൽയർ ബ്രാഞ്ചും `Result<T>` അലിയാസും.
- `src/spsc.rs`: `MeshSpscMatrix` ഉം കോർ-പ്രതി എൻഡ്പോയിന്റ് `CoreEndpoint` ഉം.
- `src/mpsc.rs`: `MpscInbox` ഉം പ്രൊഡ്യൂസർ ഹാൻഡിൽ `MpscPush` ഉം.
- `src/wake.rs`: `CoreWakeGate` മൂന്ന്-സ്ഥിതി ഇഡ്ജും `WakeMatrix` ഉം.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ഉം സിംഗിൾ-മൂല്യ റിട്ടേൺ സളോട്ടും.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ഉം `SelectPolicy` ഉം.
- `examples/spawn_dispatch.rs`: റിമോട്ട് എക്സിക്യൂഷൻ `!Send` future ഉം കോർ-അടിസ്ഥാനത്തിലുള്ള സോക്കറ്റ് ഡിസ്പാച്ചിംഗിന്റെയും പൂർണ്ണ ഡെമോ.

## ഉപയോഗ ഉദാഹരണങ്ങൾ

താഴെ പറയുന്ന പൂർണ്ണമായ റൺ ചെയ്യാവുന്ന ഉദാഹരണം `examples/spawn_dispatch.rs`-നോട് യുഗ്മമാണ്:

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

## ഡിസൈൻ പശ്ചാത്തലം

കോർ-ഇടക്കുള്ള ആശയവിനിമയത്തിന് രണ്ട് സാധാരണ പ്രാക്തികാലുകൾ ഉണ്ട്: ഒരു ഗ്ലോബൽ ക്യൂ ഷെയർ ചെയ്യുക, അല്ലെങ്കിൽ ഓരോ കോർ ജോഡിக்கும் സ്വതന്ത്ര ചാനലുകൾ സ്ഥാപിക്കുക. ഷെയേർഡ് ക്യൂ ഗ്ലോബൽ സിംഗ്ക്രണൈസേഷൻ ആവശ്യമാണ്, കോറുകൾ കൂടുന്തോറും കൺടെൻഷൻ കൂടുന്നു; സ്വതന്ത്ര ചാനലുകൾ കൺടെൻഷൻ ഒരു കോർ ജോഡിയിലേക്ക് പരിമിതപ്പെടുത്തുന്നു, പക്ഷേ `core_cnt²` റിംഗുകളുടെ സളോട്ട് മെമറി യഥാർത്ഥ ആശയവിനിമയ പരിമാണത്തെ കവിഞ്ഞേക്കാം. `hio_mesh` സ്വതന്ത്ര ചാനലിന്റെ ലോക്ക്-ഫ്രി ഗുണങ്ങൾ നിലനിർത്തുകയും സളോട്ട് ഹോക്കേഷൻ ആദ്യ എഴുതിലേക്ക് മാറ്റുകയും ചെയ്യുന്നു: സ്ഥിരം ചെലവ് `core_cnt²` റിംഗ് ഹെഡുകളും `core_cnt` വേക്ക് ഗേറ്റുകളും മാത്രം, യഥാർത്ഥ ചെലവ് സജീവ ഡയറക്ടഡ് ജോഡികൾക്ക് അനുസരിച്ച് വളരുന്നു. ഐഡിൾ കോർ ജോഡികൾ സളോട്ട് ഹോക്കേറ്റ് ചെയ്യാതെയും കാച്ച്-റോ കൺടെൻഷൻ ഉണ്ടാക്കതെയും.

സ്ലിപ്പ് ഇഡ്ജ് ഡിസൈൻ രണ്ട് വശങ്ങളുടെ ചെലവ് അസമത്വത്തിന് ചോർത്തുന്നു. പ്രൊഡ്യൂസർ ഓരോ സന്ദേശത്തിനും `light_barrier` ഒനെയും സ്ഥിതി റീഡ് ഒനെയും മാത്രം നടത്തുന്നു; റണ്ണിംഗിലോ അറിയിച്ചിട്ടുള്ളോ ലക്ഷ്യം സിസ്റ്റം കോൾ ട്രിഗർ ചെയ്യുന്നില്ല; കൺസ്യൂമർ ഓരോ സസ്‌പെൻഡിനും `heavy_barrier` ഒന്ന് മാത്രം നടത്തുന്നു, സ്ലിപ്പിംഗ് സ്ഥിതിയിലേക്ക് പ്രവേശിച്ച ശേഷം ക്യൂ പരിശോധന വഴി നഷ്ടപ്പെടുന്ന വേക്കപ്പ് വിൻഡോ അടച്ചുപൂട്ടുന്നു. `CORE_SLEEPING -> CORE_NOTIFIED` എന്ന ഇഡ്ജ് യഥാർത്ഥത്തിൽ കടന്നുപോകുന്ന സന്ദേശങ്ങൾ മാത്രമേ ബാക്ക്എൻഡ് വേക്കപ്പ് വിളിക്കൂ, അതിനാൽ ഹൈ-ത്രുപുട്ട് പാത്ത് യൂസർ-സ്പേസിൽ തുടരുന്നു, ഐഡിൾ പാത്ത് മാത്രം കേണൽ ചെലവ് അടയ്ക്കുന്നു. ഗേറ്റുകൾ കോർ-അടിസ്ഥാനത്തിൽ വേർതിരിഞ്ഞ കാച്ച് റോകളിൽ പൂരിപ്പിക്കുന്നു, ഒരു പ്രൊഡ്യൂസറിന്റെ അറിയിപ്പ് അടുത്ത കോറുകളുടെ സ്ലിപ്പിംഗ് സ്ഥിതി നിരസർഗ്ഗമാക്കുന്നില്ല.

സോക്കറ്റ് പ്ലേസ്മെന്റ് സെക്കൻഡ-റാൻഡം സെലക്ഷൻ ഉപയോഗിക്കുന്നു: ഓരോ തവണ രണ്ട് കോറുകളുടെ ലോക്സ് കൗണ്ടറുകൾ മാത്രം വായിച്ച് പ്രാപ്തത കുറവുള്ളത് തിരഞ്ഞെടുക്കുന്നു, ഗ്ലോബൽ ലോക്ക് വേണ്ടതില്ല, എല്ലാ കോറുകളുടെയും അറ്റോമിക് സ്നാപ്പ്ഷോട്ട് വേണ്ടതില്ല. `CoreLoadTable` ന്റെ കൗണ്ടറുകൾ വേർപെട്ട് പ്രവർത്തിക്കുന്നു, തിരഞ്ഞെടുപ്പ് ഫലം പ്ലേസ്മെന്റ് ഹിന്റ് മാത്രമാണ് സിംഗ്ക്രണൈസേഷൻ പോയിന്റ് അല്ല; യഥാർത്ഥ ശരിയായത് `OwnedConnGuard` ഉറപ്പുനൽകുന്നു, റിംഗ് പൂർണ്ണമാകുമ്പോൾ, റദ്ദാക്കലോ, അടയ്ക്കലോ സംഭവിക്കുമ്പോൾ ഏൻവലോപ്പ് ഡിസ്റ്റ്രക്ഷനോടെ കൃത്യമായി ഒരു ഓക്യൂപേഷൻ റോൾബാക്ക് ചെയ്യുന്നു. സെലക്ടർ സ്ഥിതി പോർട്ടോടൊപ്പം ലോക്കൽ കോറിൽ തുടരുന്നു, `PowerOfTwo` ഉം `RoundRobin` ഉം റൊക്കൽ സമയം, `LeastLoaded` ലീനിയർ സ്കാൻ.
