[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime ၏ core-maung cross-core communication layer ဖြစ်ပြီး shared-memory multicore နှင့် thread-bound runtime များအတွက် ရည်ရွယ်သည်။ Core တစ်စုံတစ်တွဲအတွက် directed single-producer single-consumer channel တစ်ခု၊ core တစ်ခုစီအတွက် external producer များ ကွန်ကတ်အဖြစ် မှတ်မိတ်နိုင်သော inbox တစ်ခု ရိတ်ထားပြီး၊ tri-state sleep edge ဖြင့် cross-core wakeup ကို ပေါင်းစည်းညှိနှိပ်သည်။

Channel နှင့် inbox အပေါ်တွင် subsystem နှစ်ခု ပေးအပ်သည်။ `SockDispatcher` သည် listener ဘက်မှ ရရှိသော unbound socket များကို load အရ core များထဲ ချဲ့လှော့ပေးသည်။ `SpawnHub` သည် core တစ်ခုစီအတွက် inbox တည်ဆောက်ပြီး worker နှင့် client သို့ ခွဲထုတ်သည်။ `SpawnClient::spawn_on` သည် `!Send` future ကို ခန့်သတ်ထားသော core တွင် အလုပ်လုပ်အောင် ပို့ဆောင်သည်။ လမ်းကြောင်းနှစ်ခုစလုံးသည် ownership ပဲ ကူးယူခြင်းဖြစ်ပြီး task state ကို မမျှဝေပါ။

## Core အဓိက ထူးခြားချက်များ

- Lazily allocated directed SPSC matrix။ `MeshSpscMatrix::new(core_cnt, ring_cap)` သည် `core_cnt²` ပြည့်သော `CachePad<LazySpscRing<T>>` အပေါ်ပိုင်း များသာ assign လုပ်ပြီး၊ slot array သည် ပထမအကြိမ် ဝရီးသည့်အခါမှ assign ခံရသည်။ မစာကပြသော directed pair များနှင့် မအသုံးပြုသော diagonal များသည် slot memory မယူဘူး။ `CachePad` သည် x86_64 နှင့် aarch64 တွင် 128 byte align လုပ်ထားပြီး၊ ဘေးချင်း directed pair များသည် cache line ကို မစီးကွက်ကြဘူး။ Matrix သည် `!Sync` ဖြစ်ပြီး၊ `split` သည် core တစ်ခုစီအတွက် `CoreEndpoint` တစ်ခုတည်းကို ခွဲထုတ်ပေးသည်။ Endpoint သည် `Send` ဖြစ်သော်လည်း `!Sync` ဖြစ်ကာ၊ ring တစ်ခုစီတွင် producer thread တစ်ခုတည်းနှင့် consumer thread တစ်ခုတည်းသာ ရှိစေသည်။
- Intrusive MPSC inbox။ `MpscInbox<T>` သည် value တစ်ခုစီအတွက် `#[repr(C)]` envelope တစ်ခု assign လုပ်ပြီး၊ linked node သည် field zero တွင်ရှိသဖြင့် enqueue တစ်ကြိမ်တွင် boxing allocation တစ်ကြိမ်နှင့် wait-free `swap` တစ်ကြိမ်သာ လိုသည်။ Enqueue သည် pending count ကို ပေါ်အားမြှင့်ပြီးမှ link ကို publish လုပ်ကာ၊ sleep edge re-check သည် link လုပ်နေသော element များကို မဖျက်မလျက်ခံစေသည်။ Consumer ဘက်၏ `try_pop` သည် `PopRes::Busy` ကိုတွေ့ရလျှင် backoff သုံးပြီး spin မလုပ်တော့ပါ။ Producer သည် `MpscPush<'_, T>` ဖြင့် ဝရီးသေးပြီး၊ inbox ကိုယ်တိုင် `!Sync` ဖြစ်နေကာ single-consumer constraint မှာ အတည်မပြန်။
- Tri-state sleep edge wakeup။ `CoreWakeGate<R>` သည် `CORE_RUNNING`၊ `CORE_SLEEPING`၊ `CORE_NOTIFIED` ခုတ်သုံးခုဖြင့် ဘက်နှစ်ဘက်ကို ညှိနှိပ်သည်။ Producer သည် message ကို ပထမ publish လုပ်ပြီး၊ `light_barrier` လုပ်ကာ state ကို ဖတ်သည်။ `CORE_SLEEPING -> CORE_NOTIFIED` သို့မှသာ `RemoteWake` ကို kernel သို့ဝင် အသုံးပြုသည်။ Consumer `prepare_sleep` သည် ပထမ sleep state သို့ဝင်ပြီး၊ `heavy_barrier` လုပ်ကာ၊ queue ကို ပြန်ဖတ်သည်။ တကယ်မအလုပ်မရှိမှ suspend ချွင့်ပြုပြီး၊ suspend မှ ပြန်လာလျှင် `finish_sleep` ကို တွေ့သည်။ `WakeMatrix<R>` သည် core တစ်ခုစီအတွက် cache-line aligned gate တစ်ခုတည်းကို ထိန်းသိမ်းထားပြီး၊ `new` ဖြင့် လွတ်လပ်စွာ တည်ဆောက်နိုင်သလို `new_with_state` ဖြင့် executor ၏ `CoreState` ကို မျှဝေနိုင်သည်။
- Remote အတွက် `!Send` future အလုပ်လုပ်စေခြင်း။ `SpawnClient::spawn_on` ၏ constraint မှာ `F: AsyncFnOnce() -> T + Send + 'static` နှင့် `T: Send + 'static` ဖြစ်ပြီး၊ closure environment နှင့် output သည် thread ကျော်သွားရတော့သည်။ Target core အတွင်း closure က ထုတ်လုပ်သော future သည် `!Send` ဖြစ်နိုင်ပြီး `Rc`၊ `Cell`၊ `RefCell` ကို ဆွဲသိမ်းထားနိုင်သည်။ Target core သည် thread သည် `CoreContext` သို့ဝင်ပြီးမှ closure ကို execute လုပ်ကာ `try_spawn_local` ဖြင့် future ကို schedule လုပ်သည်။ Panic သည် catch လုပ်ပြီး `MeshError::TaskPanicked` သို့ ပြောင်းလဲသည်။ Result သည် `RemoteJoinHandle<T>` မှတစ်ဆင့် ပြန်လာပြီး၊ handle ထိုသည် single-value atomic slot ပေါ်တွင် အခြေခံကာ မူလ core၊ တတိယ core သို့မဟုတ် external executor တွင် မျှော်လင့်စွာ ပြန်လက်ခံနိုင်သည်။ Handle ကို drop လျှင် မျှော်လင့်ကိုသာ ချွေတာပြီး task ကို မ cancel လုပ်တော့ပါ။
- Socket dispatch။ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` သည် core ကြည့်ရှု၊ ring capacity၊ wake matrix နှင့် selection policy ကို ပုံသေချိတ်ဆက်သည်။ `split` သည် core တစ်ခုစီအတွက် `SockCorePort` တစ်ခု၊ shared `Arc<CoreLoadTable>` နှင့် `Arc<WakeMatrix<R>>` ကို ပေးအပ်သည်။ `CoreLoadTable` သည် core တစ်ခုစီအတွက် cache-line aligned `AtomicU32` တစ်ခုဖြစ်သည်။ `SelectPolicy::PowerOfTwo` သည် relaxed read နှစ်ကြိမ်သာလုပ်ပြီး constant time ထဲ target ကိုရွေးယူသည်။ `RoundRobin` သည် port private cursor ကို သုံးပြီး၊ `LeastLoaded` သည် linear scan လုပ်သည်။ Dispatch တစ်ကြိမ်တိုင်း ပထမ `OwnedConnGuard::acquire` ဖြင့် target load slot ကို ထုတ်ယူပြီး၊ ring ပြည့်၊ cancel သို့မဟုတ် close ဖြစ်သောအခါ envelope drop လိုက်သလို auto rollback ခံရသည်။ Target core သည် `try_recv_from` သို့ `drain_inbox` မှတစ်ဆင့် `AdoptedSock<S>` ကို ရယူပြီး၊ socket သက်ဝင်စဉ် load count ကို ထိန်းသိမ်းကာ၊ guard ကို release လျှင် ထို core ၏ count ကို လျှော့ပြီး၊ အခြား connection မရှိလျှင် သုညဖြစ်သွားသည်။

## Module ဖွဲ့စည်းပုံ

- `src/lib.rs`။ Module declaration များ၊ crate root re-export များ၊ crate-level documentation နှင့် global lint constraints များ။
- `src/error.rs`။ `MeshError` ၏ failure branch များနှင့် `Result<T>` alias။
- `src/spsc.rs`။ `MeshSpscMatrix` နှင့် core တစ်ခုစီ၏ endpoint `CoreEndpoint`။
- `src/mpsc.rs`။ `MpscInbox` နှင့် producer handle `MpscPush`။
- `src/wake.rs`။ `CoreWakeGate` tri-state edge နှင့် `WakeMatrix`။
- `src/spawn.rs`။ `SpawnHub`၊ `SpawnClient`၊ `SpawnWorker`၊ `RemoteJoinHandle` နှင့် single-value return slot။
- `src/dispatch.rs`။ `SockDispatcher`၊ `SockCorePort`၊ `SockDispatchSplit`၊ `SockEnvelope`၊ `AdoptedSock`၊ `CoreLoadTable`၊ `OwnedConnGuard`၊ `CoreSelector` နှင့် `SelectPolicy`。
- `examples/spawn_dispatch.rs`။ Remote အတွက် `!Send` future အလုပ်လုပ်စေခြင်းနှင့် core အလိုက် socket dispatch ပြသနည်းပြမှု။

## အသုံးပြုမှု ဥပမာ

အောက်ပါ fully runnable ဥပမာသည် `examples/spawn_dispatch.rs` နှင့် ကိုက်ညီသည်။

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

## Design နောက်ခံ

Cross-core communication အတွက် ယေဘုယျ လုပ်ဆောင်နည်းနှစ်မျိုးရှိသည်။ global queue တစ်ခု မျှဝေခြင်း၊ သို့မဟုတ် core တစ်စုံတစ်တွဲအတွက် independent channel တည်ဆောက်ခြင်း။ Shared queue သည် global sync လိုသဖြင့် core များမည်မျှများလဲ contention ကို ပိုမိုကြီးမားစေသည်။ Independent channel သည် contention ကို core တစ်စုံတစ်တွဲကြားသာ ကန့်သတ်ပြီး၊ သို့သော် `core_cnt²` ring များ၏ slot memory သည် တကယ်တမ်း communication volume နှင့်မလိုက်လျောချိတ်ပြည့်နိုင်သည်။ `hio_mesh` သည် independent channel ၏ lock-free ဂုဏ်သတ္တိကို ထိန်းသိမ်းထားပြီး၊ slot allocation ကို ပထမအကြိမ် ဝရီးသည့်အချိန်ထိ နှောင့်ယူသည်။ Fixed cost မှာ `core_cnt²` ring header များနှင့် `core_cnt` wake gate များသာရှိပြီး၊ actual cost သည် active directed pair များဖြင့် တိုးတက်သည်။ Idle core pair များသည် slot မassign လုပ်ဘူး၊ cache line contention မဖြစ်စေဘူး။

Sleep edge design သည် ဘက်နှစ်ဘက်၏ cost မညီမျှမှုကို target လုပ်ထားသည်။ Producer သည် message တစ်ခုအတွက် `light_barrier` တစ်ကြိမ်နှင့် state read တစ်ကြိမ်သာလုပ်ပြီး၊ running သို့မဟုတ် already notified target များသည် syscall မစက်တော့ပါ။ Consumer သည် suspend တစ်ကြိမ်အတွက် `heavy_barrier` တစ်ကြိမ်သာလုပ်ကာ၊ sleep state သို့ဝင်ပြီးမှ queue re-check ဖြင့် lost wakeup window ကို ပိတ်ဆို့သည်။ `CORE_SLEEPING -> CORE_NOTIFIED` ကို တကယ်ကျော်သွားသော message များသာ backend wake ကို စက်ပြီး၊ ယင်းအတွက် high-throughput path သည် user space တွင် နေရာချထားကာ idle path တွင်သာ kernel cost ကို ငွေချေသည်။ Gate များသည် core တစ်ခုစီအတွက် cache line ကို အမှီသုံးဆန့်သည်။ Producer တစ်ဦး၏ notification သည် ဘေးချင်း core ၏ sleep state ကို မ invalidate လုပ်တော့ပါ။

Socket placement သည် quadratic random selection ကို သုံးထားသည်။ တစ်ကြိမ်တိုင်း core နှစ်ခု၏ relaxed count များသာ ဖတ်ပြီး အပေါ့ဆုံးကို ရွေးယူကာ၊ global lock မလိုဘူး၊ core အားလုံး၏ atomic snapshot မလိုဘူး။ `CoreLoadTable` ၏ counter များသည် အလွတ်လပ်စွာ နေရာချထားပြီး၊ selection result သည် placement hintသာဖြစ်ကာ sync point မဟုတ်သည်။ တကယ်တမ်း correctness သည် `OwnedConnGuard` မှ အာမခံသည်။ Ring ပြည့်၊ cancel နှင့် close များသည် envelope drop ချိန်တွင် တိကျစွာ ချက်ချင်း rollback လုပ်သည်။ Selector state သည် port နှင့်အတူ local core တွင် နေရာချထားပြီး၊ `PowerOfTwo` နှင့် `RoundRobin` သည် constant time ဖြစ်ကာ၊ `LeastLoaded` သည် linear scan ဖြစ်သည်။
