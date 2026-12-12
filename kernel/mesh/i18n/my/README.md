# hio_mesh

hio runtime ၏ cross-core communication layer ဖြစ်သည်။ shared memory multi-core နှင့် thread-bound runtime များအတွက် design လုပ်ထားသည်။ core တစ်စီအတွက် directed single-producer single-consumer channel တစ်ခုကို maintain လုပ်ပြီး၊ core တစ်စီအတွက် external producer များ concurrent ရေးနိုင်သော inbox တစ်ခုကို maintain လုပ်ပြီး၊ sleep edge ဖြင့် cross-core wake-up ကို coordinate လုပ်သည်။

channel နှင့် inbox အပေါ်တွင် subsystem သုံးခုကို offer လုပ်သည်။ `SockDispatcher` သည် listening side မှရရှိသော unbound socket များကို load ဖြင့် core များထဲ scatter လုပ်သည်။ `SpawnHub` သည် core တစ်စီအတွက် inbox တည်ဆောက်ပြီး worker နှင့် client အဖြစ် split လုပ်သည်။ `SpawnClient::spawn_on` သည် `!Send` future ကို target core ပေါ်သို့ dispatch လုပ်သည်။ `Sharded<T>` သည် core တစ်စီအတွက် dedicated thread ပေါ်တွင် `!Send` service instance တစ်ခုကို hold လုပ်ပြီး၊ cross-core call entry point ကို offer လုပ်သည်။ path အားလုံးသည် ownership သာ transfer လုပ်ပြီး၊ task state ကို share မလုပ်ပါ။

## Core အဓိက ထူးခြားချက်များ

- Lazily allocated directed SPSC matrix။ `MeshSpscMatrix::new(core_cnt, ring_cap)` သည် `core_cnt²` ပြည့်သော `CachePad<LazySpscRing<T>>` အပေါ်ပိုင်း များသာ assign လုပ်ပြီး၊ slot array သည် ပထမအကြိမ် ဝရီးသည့်အခါမှ assign ခံရသည်။ မစာကပြသော directed pair များနှင့် မအသုံးပြုသော diagonal များသည် slot memory မယူဘူး။ `CachePad` သည် x86_64 နှင့် aarch64 တွင် 128 byte align လုပ်ထားပြီး၊ ဘေးချင်း directed pair များသည် cache line ကို မစီးကွက်ကြဘူး။ Matrix သည် `!Sync` ဖြစ်ပြီး၊ `split` သည် core တစ်ခုစီအတွက် `CoreEndpoint` တစ်ခုတည်းကို ခွဲထုတ်ပေးသည်။ Endpoint သည် `Send` ဖြစ်သော်လည်း `!Sync` ဖြစ်ကာ၊ ring တစ်ခုစီတွင် producer thread တစ်ခုတည်းနှင့် consumer thread တစ်ခုတည်းသာ ရှိစေသည်။
- segmented unboxed MPSC inbox။ `MpscInbox<T>` သည် `hio_queue::MpscSeg<T>` ဖြင့် value များကို direct store လုပ်သည်။ initial enqueue မတိုင်မီ allocation မလုပ်ပါ။ stable traffic အတွက် 64-slot block ဖြင့် reuse လုပ်ပြီး spare block နှစ်ခုကို retain လုပ်ထားသည်။ message တစ်ခုစီအတွက် boxing မလဲ anymore။ enqueue တွင် `pending_cnt.fetch_add(1, Release)` ကို advance လုပ်မှ value ကို write လုပ်သည်။ sleep edge ၏ recheck သည် publishing element ကို miss မဖြစ်ပါ။ `try_pop` တွင် pop မှာပြီးနောက် `fetch_sub(1, AcqRel)` လုပ်သည်။ reserved ဖြစ်သော်လည်း publish မသေးသော element ကိုတွေ့ရပါက spin မလုပ်ဘဲ backoff လုပ်ပြီး၊ `trim_spare` ဖြင့် spare block ကို return လုပ်နိုင်သည်။ producer သည် `MpscPush<'_, T>` ဖြင့် write လုပ်ပြီး၊ inbox သည် `!Sync` ဖြစ်သည်၊ single-consumer constraint ကို uphold လုပ်သည်။
- sleep edge wake-up။ `CoreWakeGate<R>` သည် `CORE_RUNNING`၊ `CORE_SLEEPING`၊ `CORE_PENDING`၊ `CORE_NOTIFIED` နှင့် state လေးခုဖြင့် both sides ကို coordinate လုပ်သည်။ state machine သည် `hio_queue::SleepGate` ကို reuse လုပ်ပြီး၊ executor နှင့် hio component အားလုံးနှင့် same Dekker edge ကို close လုပ်သည်။ producer သည် message ကို advance public လုပ်ပြီး၊ `light_barrier` ချည်ပြီးမှ state ကို read လုပ်သည်။ `CORE_SLEEPING -> CORE_PENDING` ဟူသော narrow edge သာ `RemoteWake` ကို call လုပ်ပြီး kernel သို့ enter လုပ်သည်။ backend accept လုပ်မှ `CORE_NOTIFIED` သို့ set လုပ်သည်။ `CORE_PENDING` ကို hit ခဲ့သော producer သည် claim ချည်လက်သည်ခန့်အထိ wait လုပ်ပြီး၊ delivered မဟုတ်သေးသော claim ကို notified အဖြစ် handle မလုပ်ပါ။ wake-up fail ဖြစ်ပါက edge ကို `CORE_SLEEPING` သို့ rollback လုပ်သည်။ next producer (သို့မဟုတ် caller retry) သည် wake-up ကို restart လုပ်ပါမည်။ consumer `prepare_sleep` သည် sleep state သို့ enter လုပ်သည် (ဤ operation သည် process-wide write buffer flush ကို self-contained ပါဝင်သည်)။ ပြီးနောက် queue ကို recheck လုပ်ပြီး၊ truly work မရှိမှ suspend ခွင့်ပြုသည်။ suspend မှ return ပြီးနောက် `finish_sleep` ကို call လုပ်သည်။ `WakeMatrix<R>` သည် core တစ်စီအတွက် cache-line-aligned gate တစ်ခုကို store လုပ်ထားသည်။ `new` ဖြင့် independent state ဖြစ်စေနိုင်ပြီး၊ `new_with_state` ဖြင့် executor ၏ `CoreState` ကို share လုပ်နိုင်သည်။
- remote `!Send` future execution။ `SpawnClient::spawn_on` ၏ constraint များမှာ `F: AsyncFnOnce() -> T + Send + 'static` နှင့် `T: Send + 'static` ဖြစ်သည်။ closure environment နှင့် output သည် cross-thread လိုအပ်ပြီး၊ target core ထဲတွင် construct လုပ်သော future သည် `!Send` ဖြစ်နိုင်သည်။ `Rc`၊ `Cell`၊ `RefCell` များကို hold လုပ်နိုင်သည်။ target core သည် thread `CoreContext` သို့ enter ပြီးနောက် closure ကို execute လုပ်ပြီး၊ `try_spawn_local` ဖြင့် future ကို schedule လုပ်သည်။ panic ကို capture လုပ်ပြီး `MeshError::TaskPanicked` အဖြစ် convert လုပ်သည်။ result သည် `RemoteJoinHandle<T>` ဖြင့် return လုပ်သည်။ ဤ handle သည် `hio_queue::Oneshot` lock-free single-value channel နှင့် base ဖြစ်ပြီး၊ target core သည် result ကို publish လုပ်သည့်အခါ lock မလုပ်ပါ။ caller core၊ third core သို့မဟုတ် external executor တွင် wait လုပ်နိုင်သည်။ handle ကို drop လုပ်ပါက wait သာ release လုပ်ပြီး၊ task ကို cancel မလုပ်ပါ။
- symmetric sharded container။ `Sharded<T>` သည် core တစ်စီအတွက် dedicated thread ပေါ်တွင် `!Send` service instance တစ်ခုကို construct လုပ်သည်။ `invoke_on` / `invoke_on_all` / `map_reduce` ဖြင့် cross-core call လုပ်ပြီး result များကို aggregate လုပ်သည်။ `stop` သည် task များကို drain လုပ်ပြီးမှ逐个 reclaim လုပ်သည်။ `invoke_on` သည် wake-up တစ်ကြိမ်သာ send လုပ်သည်။ task enqueue ပြီးနောက် shard ၏ own root waker သည် target Future ကို mark လုပ်ပြီး loop ကို wake လုပ်သည်။ shard loop နှင့် stop signal သည် same lock-free wake-up slot ကို share လုပ်သည်။ old waker ကို replace လုပ်သည့်အခါ old box ကို retirement chain သို့ link လုပ်ပြီး၊ slot ကို dispose ပြီးမှ free လုပ်သည်။ `start_with_arg` သည် per-core parameter များကို accept လုပ်သည်။ `start_with_enter` သည် driver establish ပြီးနောက် work thread ၏ lifetime နှင့်သော enter guard တစ်ခုကို install လုပ်သည်။ `init` နှင့် call အားလုံးကို cover လုပ်သည်။ `start_with_enter_tick` သည် shard executor သည် caller runtime ၏ timer tick ကို follow လုပ်သည်။
- socket dispatching။ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` သည် core count၊ ring capacity၊ wake-up matrix နှင့် selection policy များကို fix လုပ်သည်။ `split` သည် core တစ်စီအတွက် `SockCorePort` တစ်ခု၊ shared `Arc<CoreLoadTable>` နှင့် `Arc<WakeMatrix<R>>` ကို give လုပ်သည်။ `CoreLoadTable` သည် core တစ်စီအတွက် cache-line-aligned `AtomicU32` တစ်ခုဖြစ်သည်။ `SelectPolicy::PowerOfTwo` သည် relaxed reads နှစ်ကြိမ်သာ make လုပ်ပြီး constant time တွင် target ကို select လုပ်သည်။ `RoundRobin` သည် port-private cursor ကို use လုပ်ပြီး၊ `LeastLoaded` သည် linear scan လုပ်သည်။ random source သည် `fastrand::Rng` ဖြစ်ပြီး၊ seed ကို caller က give လုပ်သည်။ dispatch တစ်ကြိမ်တွင် `OwnedConnGuard::acquire` ဖြင့် target load slot ကို occupy လုပ်သည်။ ring full၊ cancel သို့မဟုတ် close ဖြစ်ပါက envelope dispose ဖြင့် auto rollback လုပ်သည်။ target core သည် `try_recv_from` သို့မဟုတ် `drain_inbox` ဖြင့် `AdoptedSock<S>` ကို obtain လုပ်သည်။ socket alive ဖြစ်နေစဉ် load count ကို maintain လုပ်ထားပြီး၊ guard release ပြီးနောက် core ၏ count ကို 1 ထုတ်ပါ၊ other connection မရှိပါက zero သို့ set လုပ်သည်။

## ဖိုင်အစီအစဉ်

- `src/lib.rs`။ Module declaration များ၊ crate root re-export များ၊ crate-level documentation နှင့် global lint constraints များ။
- `src/error.rs`။ `MeshError` ၏ failure branch များနှင့် `Result<T>` alias။
- `src/spsc.rs`။ `MeshSpscMatrix` နှင့် core တစ်ခုစီ၏ endpoint `CoreEndpoint`။
- `src/mpsc.rs`။ `MpscInbox` နှင့် producer handle `MpscPush`။
- `src/wake.rs`။ `CoreWakeGate` state လေးခု edge နှင့် `WakeMatrix`။
- `src/spawn.rs`။ `SpawnHub`၊ `SpawnClient`၊ `SpawnWorker` နှင့် `hio_queue::Oneshot` based `RemoteJoinHandle`။
- `src/sharded.rs`။ `Sharded<T>` symmetric sharded container၊ two-phase startup နှင့် enter guard lifecycle။
- `src/dispatch.rs`။ `SockDispatcher`၊ `SockCorePort`၊ `SockDispatchSplit`၊ `SockEnvelope`၊ `AdoptedSock`၊ `CoreLoadTable`၊ `OwnedConnGuard`၊ `CoreSelector` နှင့် `SelectPolicy`。
- `examples/spawn_dispatch.rs`။ Remote အတွက် `!Send` future အလုပ်လုပ်စေခြင်းနှင့် core အလိုက် socket dispatch ပြသနည်းပြမှု။

## Use လုပ်ပုံနှင့် Interface

အောက်ပါ fully runnable ဥပမာသည် `examples/spawn_dispatch.rs` နှင့် ကိုက်ညီသည်။

```rust
//! worker core ပေါ်တွင် `!Send` future ကို run လုပ်ပြီး၊ mesh core များထဲတွင် socket များကို dispatch လုပ်သည်။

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

/// remote မှ spawn လုပ်ထားသော worker core ကို receive လုပ်သည်။
const SPAWN_CORE: usize = 0;

/// dispatcher သို့ hand လုပ်သော socket အရေအတွက်။
const CONN_CNT: usize = 16;

/// dispatcher ကို cover လုပ်သော core အရေအတွက်။
const CORE_CNT: usize = 3;

/// Ring capacity။ dispatch လုပ်သော socket တစ်ခုစီ fit လုပ်နိုင်ပြီး၊ queue full ဖြစ်လျှင် rollback မဖြစ်ပါ။
const RING_CAP: usize = CONN_CNT;

/// work thread round တစ်ခုအတွက် work နှင့် task budget။
const BUDGET: usize = 32;

/// linear socket ကို simulate လုပ်သည်။ `Copy` မဟုတ်သဖြင့် dispatch လုပ်သည့်အခါ real descriptor ခုသို့မဟုတ်ဘဲ move လုပ်သည်။
struct MockUnboundSock {
  /// file descriptor အစား unique identifier။
  fd_id: usize,
}

/// socket identifier မှ derive လုပ်သော deterministic peer address။
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// unbounded channel ဖြင့် back လုပ်ထားသော waker handle။
///
/// sleep recheck နှင့် suspend ကြားတွင် issue လုပ်သော wake များသည် queue ထဲတွင် remain ဖြစ်နေပြီး၊ ထို့ကြောင့်
/// work thread များသည် already occurred သော notification များပေါ်တွင် block မဖြစ်ပါ။
#[derive(Clone)]
struct ParkWake {
  /// suspended work thread ကို wake လုပ်သည်။
  tx: Sender<()>,
}

impl ParkWake {
  /// work thread များ hold လုပ်သော receiving end နှင့် corresponding handle ကို create လုပ်သည်။
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// suspend မလုပ်သော core အတွက် handle ကို create လုပ်သည်။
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

/// wait လုပ်နေသော thread များကို unsuspend လုပ်သော local task waker။
struct ThreadWake {
  /// `block_on` တွင် block ဖြစ်နေသော thread။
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

/// calling thread ပေါ်တွင် `fut` ကို complete ချိန်ထိ drive လုပ်သည်။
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

/// `stop` set ချိန်ထိ core တစ်ခုအတွက် spawned work နှင့် local task များကို drain လုပ်သည်။
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` သည် queued work ကို advance execute လုပ်ပြီး၊ sleep gate ၏ full barrier အောက်တွင်
    // inbox နှင့် local queue ကို recheck လုပ်ပြီး၊ ပြီးနောက် suspend ခွင့်ပြုသည်။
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

/// `SPAWN_CORE` ပေါ်တွင် `!Send` future ကို run လုပ်ပြီး result ကို wait လုပ်သည်။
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
    // `Rc<Cell>` local variable နှစ်ခုသည် ဤ future ကို `!Send` ဖြစ်စေသည်။ နှစ်ခုစလုံးသည်
    // worker core ပေါ်တွင်သာ create လုပ်ပြီး use လုပ်သည်။ calling thread ပေါ်တွင် မည်သည့်အခါမှ မဖြစ်ပါ။
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // suspended work thread ကို release လုပ်ပြီး၊ ၎င်း loop ကို stop flag ကို observe ချိန်ရအောင် လုပ်သည်။
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// quadratic random selection ဖြင့် simulated socket များကို dispatch လုပ်ပြီး၊ load release ကို check လုပ်သည်။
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

  // Core 0 သည် acceptor အဖြစ် act လုပ်သည်။ socket တစ်ခုစီကို quadratic random
  // policy ဖြင့် select လုပ်ပြီး၊ target core ၏ directed ring မှတစ်ဆင့် move လုပ်သည်။
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // port တစ်ခုစီသည် ၎င်း core သို့ destined ဖြစ်သော socket များကို drain လုပ်သည်။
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

  // adopted socket ကို drop လုပ်ပါက guard အားလုံးကို release လုပ်ပြီး၊ load table ကို zero သို့ set လုပ်သည်။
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

cross-core communication အတွက် common approach နှစ်ခုရှိသည်။ global queue တစ်ခုကို share လုပ်ခြင်း သို့မဟုတ် core တစ်စီအတွက် independent channel တည်ဆောက်ခြင်း။ shared queue သည် global synchronization ကို လိုအပ်သည်။ core များကွာခြားလိုင်း contention ကိုလေးလံစေသည်။ independent channel များသည် contention ကို core တစ်စီထိ limit လုပ်သော်လည်း `core_cnt²` rings ၏ slot memory သည် actual communication volume ထက် ကွာလွန်ပါသည်။ `hio_mesh` သည် independent channel များ၏ lock-free property ကို retain လုပ်ထားပြီး၊ slot allocation ကို initial write အထိ defer လုပ်ထားသည်။ fixed cost သည် `core_cnt²` ring heads နှင့် `core_cnt` wake-up gates တို့သာဖြစ်ပြီး၊ actual cost သည် active directed pairs နှင့်အတူ grow လုပ်သည်။ idle core pairs များသည် slot မ allocate လုပ်ပါ၊ cache-line contention မဖြစ်စေပါ။

sleep edge design သည် both sides ၏ asymmetric cost ကို target လုပ်ထားသည်။ producer သည် message တစ်ခုအတွက် `light_barrier` တစ်ကြိမ်နှင့် state read တစ်ကြိမ်သာ execute လုပ်သည်။ `CORE_RUNNING` သို့မဟုတ် `CORE_NOTIFIED` target များသည် system call မ trigger လုပ်ပါ။ consumer သည် suspend တစ်ကြိမ်အတွက် `heavy_barrier` တစ်ကြိမ်သာ execute လုပ်ပြီး၊ sleep state သို့ enter ပြီးနောက် queue recheck ဖြင့် lost-wakeup window ကို close လုပ်သည်။ `CORE_SLEEPING` မှ `CORE_PENDING` သို့ claim လုပ်သော producer သာ backend wake-up ကို invoke လုပ်သည်။ backend accept ပြီးနောက်မှ `CORE_NOTIFIED` ကို publish လုပ်သည်။ fail ဖြစ်ပါက `CORE_SLEEPING` သို့ rollback လုပ်သည်။ subsequent producer များ၏ notification များသည် ဤ wake-up ကို restart လုပ်သည်။ in-flight `CORE_PENDING` claim ကို hit ခဲ့သော producer သည် resolve ချိန်အထိ wait လုပ်ပြီးမှ decide လုပ်သည်။ ထို့ကြောင့် "claimed ဖြစ်သော်လည်း delivered မသေး" ဟူသော edge ကို notified အဖြစ် handle မဖြစ်ပါ။ gate များသည် core တစ်စီအတွက် cache line အလိုအလျောက် pad လုပ်ထားပြီး၊ producer တစ်ခု၏ notification သည် adjacent core ၏ sleep state ကို invalidate မလုပ်ပါ။

Socket placement သည် quadratic random selection ကို သုံးထားသည်။ တစ်ကြိမ်တိုင်း core နှစ်ခု၏ relaxed count များသာ ဖတ်ပြီး အပေါ့ဆုံးကို ရွေးယူကာ၊ global lock မလိုဘူး၊ core အားလုံး၏ atomic snapshot မလိုဘူး။ `CoreLoadTable` ၏ counter များသည် အလွတ်လပ်စွာ နေရာချထားပြီး၊ selection result သည် placement hintသာဖြစ်ကာ sync point မဟုတ်သည်။ တကယ်တမ်း correctness သည် `OwnedConnGuard` မှ အာမခံသည်။ Ring ပြည့်၊ cancel နှင့် close များသည် envelope drop ချိန်တွင် တိကျစွာ ချက်ချင်း rollback လုပ်သည်။ Selector state သည် port နှင့်အတူ local core တွင် နေရာချထားပြီး၊ `PowerOfTwo` နှင့် `RoundRobin` သည် constant time ဖြစ်ကာ၊ `LeastLoaded` သည် linear scan ဖြစ်သည်။
