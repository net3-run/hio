[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

A hio futtató magok közti kommunikációs rétege, osztat memória alapú többmagos és szálhoz kötött futtató rendszerekhez szól. Minden magpárhoz egy irányított SPSC csatornát fenntart, minden maghoz egy inbox-ot, amelybe külső előállítók párhuzamosan írhatnak, és háromállapotú alvásperemmel koordinálja a magok közti ébresztést.

A csatornák és inboxok felett két alrendszert biztosít: a `SockDispatcher` a fogadó oldalon érkező kötetlen socketeket teherelosztás alapján szétosztja a magok között; a `SpawnHub` magonként létrehozza az inboxokat és szétválasztja worker és client részre, a `SpawnClient::spawn_on` pedig egy `!Send` future-t a megadott magra dobva hajt végre. Mindkét útvonalban kizárólag a tulajdonjog kerül átvételre, a feladatállapotot nem osztják meg.

## Főbb jellemzők

- Lazy-allokációs irányított SPSC mátrix: a `MeshSpscMatrix::new(core_cnt, ring_cap)` csak `core_cnt²` db `CachePad<LazySpscRing<T>>` fejből áll, a slot-array-ek csak az első írásnál kerülnek allokációra. A nem kommunikáló irányított párok és a nem használt átlók nem foglalnak slotot. A `CachePad` x86_64-en és aarch64-en 128 bájtra igazodik, így a szomszédos irányított párok nem versengenek cache-sorért. A mátrix `!Sync`, a `split` magonként egyetlen `CoreEndpoint`-et válogat ki; az endpoint `Send`, de `!Sync`, így minden gyűrűhöz pontosan egy producer- és egy consumer-szál tartozik.
- Intruzív MPSC inbox: az `MpscInbox<T>` minden értékhez egy `#[repr(C)]` borítékot alloku, a link-csomóp a nulladik mezőben van, így egy enqueue csak egy boxing-allokáció és egy várakozásmentes `swap` eredménye. Az enqueue előbb növeli a függőben lévő számlálót, majd publikálja a linket; az alvásperem újramérésénél nem marad észreveszetlen az éppen linkelés alatt álló elem. A fogyasztó `try_pop`-je `PopRes::Busy` esetén backoff-t alkalmaz, nem spinkel. Az előállító `MpscPush<'_, T>`-on keresztül ír, az inbox önmagában `!Sync` marad, az egyszoros fogyasztó korlát teljesül.
- Háromállapotú alvásperemes ébresztés: a `CoreWakeGate<R>` a `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` három állapottal koordinálja mindkét oldalt. A producer előbb publikálja az üzenetet, `light_barrier` végrehajtása után olvassa az állapotot; csak a szűk `CORE_SLEEPING -> CORE_NOTIFIED` perem esetén hívódik meg a `RemoteWake` a kernelbe lépéshez. A fogyasztó `prepare_sleep`-e előbb belép alvásállapotba, `heavy_barrier`-t futtat, majd újramérlegeli a sort; csak ha valóban nincs munka, engedélyezi a felfüggesztést, a felfüggesztésből való visszatéréskor `finish_sleep`-t hív. A `WakeMatrix<R>` magonként egy független, cache-sorra igazított ajtót tárol; `new`-val önállóan létrehozható állapot, vagy `new_with_state`-tel megosztható a futtató `CoreState`-e.
- Távolsági `!Send` future futtatás: a `SpawnClient::spawn_on` korlátai `F: AsyncFnOnce() -> T + Send + 'static` és `T: Send + 'static`; a closure-környezet és a kimenet szálközti átvitelre szorul. A closure a cél magban konstruált future-ja lehet `!Send`, tartogathat `Rc`, `Cell`, `RefCell` példányokat. A cél mag a szál `CoreContext`-be lépése után hajtja végre a closure-t, és `try_spawn_local`-al ütemezi a future-t; a panic elkapásra kerül és `MeshError::TaskPanicked`-ként konvertálódik. Az eredményt `RemoteJoinHandle<T>`-on keresztül adják vissza; ez a handle egyértékű atomi slotra épül, várható az eredeti magban, egy harmadik magban vagy külső futtatóban is; a handle eldobása csak a várakozást szünteti meg, a feladatot nem cancellálja.
- Socket-dispatch: a `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` rögzíti a magok számát, a gyűrű kapacitását, az ébresztő mátrixot és a választási stratégiát; a `split` magonként egy `SockCorePort`-ot, megosztott `Arc<CoreLoadTable>`-t és `Arc<WakeMatrix<R>>`-t ad vissza. A `CoreLoadTable` magonként egy cache-sorra igazított `AtomicU32`-ból áll; a `SelectPolicy::PowerOfTwo` csak két laza olvast végez és konstans idő alatt választ célt, a `RoundRobin` port-privát kurzort használ, a `LeastLoaded` lineárisan pásztáz. Minden dispatch előtt az `OwnedConnGuard::acquire` foglalja le a cél teher-üresét; a gyűrű telítettsége, az elvetés vagy a bezárás esetén a borító destruktusával automatikusan visszavonul. A cél mag `try_recv_from`-mal vagy `drain_inbox`-sal veszi át az `AdoptedSock<S>`-t; a socket élettartama alatt a teher-számláló fenntartva marad, a guard felszabadításakor a mag számlálója egytelével csökken, más kapcsolat hiányában nullára csökken.

## Modulstruktúra

- `src/lib.rs`: moduldeklarációk, crate-gyökre való újrakötési exportok, crate-szintű dokumentáció és globális lint-korlátok.
- `src/error.rs`: a `MeshError` egyes hibaágai és a `Result<T>` alias.
- `src/spsc.rs`: a `MeshSpscMatrix` és a magonkénti endpoint `CoreEndpoint`.
- `src/mpsc.rs`: az `MpscInbox` és a producer-handle `MpscPush`.
- `src/wake.rs`: a `CoreWakeGate` háromállapotú pereme és a `WakeMatrix`.
- `src/spawn.rs`: a `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` és a egyértékű visszajuttatási slot.
- `src/dispatch.rs`: a `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` és a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: teljes demó a távolsági `!Send` future futtatásról és a magonkénti socket-dispatchről.

## Használati példa

A következő teljes, futtatható példa az `examples/spawn_dispatch.rs`-t mutatja:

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

## Tervezési háttér

A magok közti kommunikációnak két gyakori megközelítése van: egy globális sor megosztása, vagy minden magpárhoz külön csatorna létrehozása. A globális sor globális szinkronizációt igényel, a magok számával arányosan növekszik a versengés; a külön csatornák a versengést egy magpárra korlátozzák, de a `core_cnt²` gyűrű slot-memóriája messze meghaladhatja a tényleges kommunikáció mértékét. A `hio_mesh` fenntartja a külön csatornák lock-free tulajdonságát, egyúttal a slot-allokációt az első írásig halasztja: a fix költség csak `core_cnt²` gyűrűfej és `core_cnt` ébresztő ajtó, a tényleges költség pedig az aktív irányított párok számával arányosan nő. A tehetetlen magpárok nem allokuja slotot, és nem generálnak cache-sor versengést.

Az alvásperem kialakítása mindkét oldali költségaszimetria kezelését célozza meg. A producer üzenetenként egyetlen `light_barrier`-t futtat és egyszer olvashat állapotot; a futó vagy már értesített cél nem indít rendszerszolgáltatást. A fogyasztó felfüggesztésenként egyetlen `heavy_barrier`-t futtat, és az alvásállapotba lépést követő sor-újraméréssel lezárja a veszett ébresztés ablakát. Csak azok az üzenetek, amelyek valóban átlépik a `CORE_SLEEPING -> CORE_NOTIFIED` peremet, hívják meg a backend-ébresztést; így a nagy áttételes útvonal a felhasználói térben marad, csak a tehetetlen útvonal fizet kerneli költséget. Az ajtók magonként független cache-sort töltnek, egyetlen producer értesítése nem érvényteleníti a szomszédos mag alvásállapotát.

A socket-elhelyezés másodlagos véletlenszerű választást alkalmaz: minden alkalommal két mag laza számlálóját olvassa és a könnyebbet választja; globális lockra nincs szükség, sem egy minden magra kiterjedő atomi pillanatképére. A `CoreLoadTable` számlálói egymástól függetlenek; a választás eredménye csupán elhelyezési utalás, nem szinkronizációs pont. A valódi helyességet az `OwnedConnGuard` garantálja: a gyűrű telítettsége, az elvetés és a bezárás a borító destruktusával pontosan egyszer visszavonja a foglalást. A választó állapot a porttal együtt a helyi magon marad; a `PowerOfTwo` és a `RoundRobin` konstans idejű, a `LeastLoaded` lineáris pásztázás.
