[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Èarrach còmhdhail eadar-theasach aig runtime hio, airson runtime ioma-theasach còmhla-shlaodair is runtime ceangailte thred. Bidh e a' cumail slighe shingil aon-ghineadair aon-chluantair airson gach càbaill theasachan, a' cumail bogsa airson gach teasa far am faod gineadair a-mach sgrìobhadh gu co-dhiùbhail, agus a' còrdail dhìoghaireachd eadar-theasach le geàrr-thri-fhìor shuipneachd.

Air cnoichead an slighe is an bogsa, thèid dà shusb-siostam a shuidheachadh: `SockDispatcher` a' sgaradh soicsean gun cheangal fhaigh bhon taobh nasg a-rèir luchd air na teasachan; `SpawnHub` a' togail bogsa a-rèir teasa is a' sgaradh gu worker is client, `SpawnClient::spawn_on` a' cur `!Send` future do theas sònraichte airson a chruthachadh. Cha ghluair an dà shlighe ach seilbh, chan eil iad a' roinn staid tasgaidh.

## Prìomh-charactaran

- Matraig SPSC stiùirichte le sgaradh leagmail: `MeshSpscMatrix::new(core_cnt, ring_cap)` a' sgaradh `core_cnt²` ceann `CachePad<LazySpscRing<T>>` a-mhàin, chan eil slighe nan slots air a sgaradh ach aig a' chiad sgrìobhadh. Cha cheannaich càbaillean gun chòmhdhal is loidhnichean dìagonal nach eil air an cleachdadh cuimhne slot. Bidh `CachePad` air a shuidheachadh a-rèir 128 byte air x86_64 is aarch64, chan eil càbaillean còmhla a' sabaid air sreacan cache. Tha an matraig `!Sync`, `split` a' gearradh `CoreEndpoint` sònraichte a-rèir teasa; tha an ceann `Send` ach `!Sync`, a' dèanamh cinnteach gu bheil aon thread gineadair is aon thread cluantair anns gach fàire.
- Bogsa MPSC in-ghabhach: `MpscInbox<T>` a' sgaradh aon `#[repr(C)]` cnuas airson gach luach, tha an nòd ceangail aig raon nialas, mar sin chan eil aon stàladh ach aon sgaradh pàigheadh is aon `swap` gun dèidheadh. Bidh stàladh a' meudachadh àireamh na feumail an toiseach an uair a' foillseachadh an ceangail, chan eil ath-ath-sgrùdadh geàrr-suipneachd a' càineadh elemant sa cheangal; bidh `try_pop` aig a' chluantair a' cleachdadh sileadh nuair a choineachas e ri `PopRes::Busy`, chan eil e a' snuadh. Bidh an gineadair a' sgrìobhadh tro `MpscPush<'_, T>`, bidh am bogsa fhèin a' cumail `!Sync`, tha an crìoch aon-chluantair a' seasamh.
- Dìoghaireachd geàrr-tri-fhìor shuipneachd: Bidh `CoreWakeGate<R>` a' còrdail an dà thaobh le trì staid `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Bidh an gineadair a' foillseachadh teachdag an toiseach, a' leughadh staid às dèidh `light_barrier`; chan eil ach an geàrr-shiabal `CORE_SLEEPING -> CORE_NOTIFIED` a' gairm `RemoteWake` a-steach don niùclas. Bidh `prepare_sleep` aig a' chluantair a' falbh do staid suipneach an toiseach, a' ruith `heavy_barrier`, an uair a' re-ath-sgrùdadh a' chlàir, chan eil ach nuair nach eil work ann a' ceadachd susbaint; às dèidh tilleadh bho susbaint, bidh e a' gairm `finish_sleep`. Bidh `WakeMatrix<R>` a' cumail dàil airson gach teasa a thèid a shuidheachadh air sreacan cache aon-ghnàthaichte, faodar a chur ann le `new` gu neamhnaideach, no le `new_with_state` a' roinn `CoreState` an rùnaire.
- Cruinneachaidh `!Send` future gu farsaing: Is e `F: AsyncFnOnce() -> T + Send + 'static` is `T: Send + 'static` crìochan `SpawnClient::spawn_on`, feumaidh àrainn an clòis is toradh a ghluasad eadar thred, faodaidh an future a chuireas an clòis an sàs aig an teasa-riaghaltach a bhith `!Send`, a' cumail `Rc`, `Cell`, `RefCell`. Bidh an teasa-riaghaltach a' cur an clòis an sàs an uair a bha an thread a' falbh do `CoreContext`, agus a' sgrìobhadh an future le `try_spawn_local`; bidh panic air a ghlacadh is air a thionndadh gu `MeshError::TaskPanicked`. Bidh an toradh air a thilleadh tro `RemoteJoinHandle<T>`, stèidhichte air slot aon-luach atomach, faodar dèidheadh aig an teasa tùsail, teasa a-rìre no rùnaire a-mach; cha dh'fhuasgail cur air falbh an làimh ach an dèidheadh, chan eil e a' cur dheth an tasgaidh.
- Maiseachd soicse: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` a' seadachadh àireamh theasachan, cumail fàire, matraig dhìoghaireachd is poileasaidh taghaidh, `split` a' toirt aon `SockCorePort` do gach teasa, `Arc<CoreLoadTable>` còmhla is `Arc<WakeMatrix<R>>`. Tha `CoreLoadTable` a' cumail aon `AtomicU32` sreacan-cache-aon-ghnàthaichte do gach teasa; bidh `SelectPolicy::PowerOfTwo` a' dèanamh a-mhàin dà leughadh sgaoilte is taghadh an amas ann an àm seasmhach, bidh `RoundRobin` a' cleachdadh cuarsa prìobhaideach an port, bidh `LeastLoaded` a' scanadh gu loidhneach. Aig gach maiseachd, bidh `OwnedConnGuard::acquire` a' gabhail slot luchd an amas an toiseach, fàire luirg, cur dheth no dùnadh, bidh an cnuas a' dèanamh ath-thilgeal gu fèin-cheàrnach nuair a dh'fhuasglaidh e. Bidh an teasa-riaghaltach a' faighinn `AdoptedSock<S>` tro `try_recv_from` no `drain_inbox`, bidh àireamh luchd a' cumail fad beatha an t-soicse, nuair a dh'fhuasglas an cùis, bidh an àireamh aig an teasa a' lughdachadh aig aon, a' tilleadh gu nialas ma tha ceanglaichean eile ann.

## Structar nan modull

- `src/lib.rs`: Seanchadas modull, ath-eadar-mhaisg air fùinneag crate, doca aig ìre crate is crìochan lint farsaing.
- `src/error.rs`: Branntachan fàilligeadh gach aon de `MeshError` is abhaileas `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` is ceann-latha gach teasa `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` is làimh-sgrìobhaidh a' gineadair `MpscPush`.
- `src/wake.rs`: Geàrr-tri-fhìor `CoreWakeGate` is `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` is slot aon-luach a' tilleadh.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` is `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Taisbeanadh slàn a' cur `!Send` future gu theas eile is a' sgaradh soicsean a-rèir teasa.

## Eisimpleir chleachd

Tha an eisimpleir slàn rianachail fo dheas a' freagairt ri `examples/spawn_dispatch.rs`:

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

## Cùis dealbhadh

Tha dà dhòigh chumanta ann airson còmhdhal eadar-theasach: còmhla aon chlàr farsaing, no slighe sònraichte airson gach càbaill theasachan. Feumaidh còmhla chlàr co-sheòrsa farsaing, 's a ghabhas an sabaid a bhith nas truighe ma tha barrachd theasachan ann; bidh slighe sònraichte a' cur an t-sabaid ann an càbaill aon theasachan a-mhàin, ach faodaidh cuimhne slot `core_cnt²` fàirean a bhith nas motha na an còmhdhal fìor. Tha `hio_mesh` a' cumail nàdar gun-luchan na slighe sònraichte, a' cur sgaradh nan slots air an toiseach sgrìobhadh: chan eil cosgais sheasmhach ach `core_cnt²` ceann fàire is `core_cnt` geàrr-dhìoghaireachd, bidh cosgais fhìor a' fàs le càbaillean beòth. Chan eil càbaillean theasachan tinn a' sgaradh slots, cha bhi iad a' cruthachadh sabaid sreacan cache.

Tha dealbhadh an gheàrr-shuipneachd airson neo-chothrom cosgais eadar an dà thaobh. Bidh an gineadair a' ruith a-mhàin aon `light_barrier` is aon leughadh staid air gach teachdag, chan eil an t-amas ag obair no air a bhith air a thoirt nì a' cur air call sys-cola; bidh an cluantair a' ruith a-mhàin aon `heavy_barrier` aig gach susbaint, agus a' seacadh uinneag caillte dhìoghaireachd le ath-sgrùdadh a' chlàir às dèidh a dteòchd do staid suipneach. Chan eil ach teachdaig a thèid thairis `CORE_SLEEPING -> CORE_NOTIFIED` a' gairm dhìoghaireachd a' chùis, 's mar sin bidh slighe aon-ghluasaid a' fuireach anns an àrainn neach-cleachdaidh, chan eil cosgais niùclasail ach air an t-slighe tinn. Tha na geàrran air an ceannachadh a-rèir theasa air sreacan cache, chan eil fios agad a gheibh gineadair a' dèanamh staid suipneach teasa a' chùis a dhìth.

Tha suidheachadh soicsean a' cleachdadh taghadh air thuaiream dà-phàirteach: aig gach turadh, bidh e a' leughadh a-mhàin àireamhan sgaoilte dà theasachan is a' taghadh am fear as aotroma, chan eil e a' feumachdainn luchan farsaing, chan eil e a' feumachdainn snap atomic airson gach teasa. Tha cunntadairean `CoreLoadTable` air leighe aca fhèin, chan eil toradh taghaidh ach moladh suidheachaidh seach puing co-sheòrsa; tha dearbhadh fìor air a dhèanamh le `OwnedConnGuard`, bidh fàire luirg, cur dheth is dùnadh uile a' dèanamh ath-thilgeal mionaideach air aon ghabhail nuair a dh'fhuasglas an cnuas. Tha staid an taghair a' fuireach còmhla ris a' phort aig an teasa fhèin, bidh `PowerOfTwo` is `RoundRobin` aig àm seasmhach, bidh `LeastLoaded` a' scanadh gu loidhneach.
