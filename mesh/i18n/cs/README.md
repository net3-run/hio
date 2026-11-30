[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Vrstva mezijaderní komunikace runtimeu hio pro vícejádrové a thread-bound runtime se sdílenou pamětí. Pro každý pár jader udržuje směrový kanál s jedním producentem a jedním spotřebitelem (SPSC), pro každé jádro udržuje schránku, do které mohou externí producenti zapisovat konkurentně, a koordinuje probuzení mezi jádry pomocí třistavového spánkového okraje.

Nad kanály a schránkami poskytuje dva subsystémy: `SockDispatcher` rozkládá nepřiložené sokety přijaté na naslouchací straně mezi jádra podle zatížení; `SpawnHub` vytváří schránky podle jáder a rozděluje je na worker a client, `SpawnClient::spawn_on` předává `!Send` future ke zpracování na zadané jádro. Obydvě cesty předávají pouze vlastnictví, nesdílí stav úlohy.

## Klíčové vlastnosti

- Líně alokovaný směrový SPSC matic: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje pouze `core_cnt²` hlaviček `CachePad<LazySpscRing<T>>`, pole slotů se alokuje až při prvním zápisu. Nekomunikující směrové páry i nepoužité diagonály nezabírají paměť slotů. `CachePad` je zarovnané na 128 bajtů na x86_64 i aarch64, sousední směrové páry se navzájí nepouštují o cache linie. Matice je `!Sync`, `split` vyčlení unikátní `CoreEndpoint` pro každé jádro; endopoint je `Send` ale `!Sync`, což zajišťuje, že každá kománek má právě jeden producentní a jeden spotřebitelský thread.
- Invazivní MPSC schránka: `MpscInbox<T>` pro každou hodnotu alokuje jednu `#[repr(C)]` obálku, přepojovací uzel se nachází v poli nula, takže jeden enqueue zahrnuje pouze jednu boxovací alokaci a jeden bezčekací `swap`. Enqueue nejdřív zvýší počet neprocesovaných záznamů a poté publikuje odkaz, takže přezkum při spánkovém okraji nevynechá právě se přepojující prvek; `try_pop` na spotřebitelské straně při `PopRes::Busy` používá backoff a nezaměřuje. Producent zapisuje přes `MpscPush<'_, T>`, samotná schránka zůstává `!Sync`, omezení na jednoho spotřebitele platí.
- Třistavový spánkový okraj probuzení: `CoreWakeGate<R>` koordinuje obě strany pomocí tří stavů `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Producent nejdřív zveřejní zprávu, po provedení `light_barrier` přečte stav; pouze úzký okraj `CORE_SLEEPING -> CORE_NOTIFIED` vyvolá `RemoteWake` do jádra. Spotřebitel `prepare_sleep` nejdřív přejde do spánkového stavu, provede `heavy_barrier`, poté znovu zkontroluje frontu, přerušení je povoleno pouze tehdy, když opravdu žádná práce není; po návratu z přerušení se zavolá `finish_sleep`. `WakeMatrix<R>` pro každé jádro udržuje samostatnou cache-linie zarovnanou bránu, lze ji vytvořit nezávisle přes `new` nebo sdílet `CoreState` runneru přes `new_with_state`.
- Vzdálené spuštění `!Send` future: omezení `SpawnClient::spawn_on` jsou `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`, prostředí uzávorky i výstup musí přejít mezi thready, future vytvořený uzávorkou na cílovém jádře může být `!Send` a může držet `Rc`, `Cell`, `RefCell`. Cílové jádro spustí uzávorku, až thread vstoupí do `CoreContext`, a future rozvrhne přes `try_spawn_local`; panic je odchycen a převeden na `MeshError::TaskPanicked`. Výsledek se vrací přes `RemoteJoinHandle<T>`, tento handle je založen na jednohodnotém atomárním slotu, lze na něj čekat na původním jádře, třetím jádře nebo v externím runneru; uvolnění handle odpojí čekání, ale úlohu nezruší.
- Rozpojení socketů: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixuje počet jader, kapacitu komouky, matici probuzení a strategii volby, `split` vrací pro každé jádro jedno `SockCorePort`, sdílené `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` pro každé jádro obsahuje jednu cache-linie zarovnanou `AtomicU32`; `SelectPolicy::PowerOfTwo` provede pouze dvě volná čtení a v konstantním čase vybere cíl, `RoundRobin` používá port-privátní kurzor, `LeastLoaded` provádí lineární prohledávání. Při každém rozpojení `OwnedConnGuard::acquire` nejprve obsadí cílový slot zatížení, při plné komouze, zrušení nebo uzavření se obsazení automaticky odvolá při destrukci obálky. Cílové jádro získá `AdoptedSock<S>` přes `try_recv_from` nebo `drain_inbox`, počet zatížení zůstává po celou dobu existence socketu, po uvolnění guardu se počet daného jádra sníží o jeden, při nedostatku dalších spojení klesne na nulu.

## Struktura modulů

- `src/lib.rs`: deklarace modulů, reexporty kořene crate, dokumentace na úrovni crate a globální lint omezení.
- `src/error.rs`: jednotlivé chybové větve `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a endopoint každého jádra `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a producentní handle `MpscPush`.
- `src/wake.rs`: třistavový okraj `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` a jednohodnotý slot pro vrácení.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletní ukázka vzdáleného spuštění `!Send` future a rozpojení socketů podle jader.

## Příklad použití

Níže uvedený kompletní spustitelný příklad odpovídá `examples/spawn_dispatch.rs`:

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

## Zázemí návrhu

Mezijaderní komunikace má dva běžné přístupy: sdílet globální frontu nebo vytvořit samostatný kanál pro každý pár jader. Sdílená fronta vyžaduje globální synchronizaci, čím více jader, tím intenzivnější konkurence; samostatné kanály omezují konkurenci na jeden pár jader, ale paměť slotů pro `core_cnt²` komouk může výrazně přesáhnout skutečný objem komunikace. `hio_mesh` si zachovává bezzámkovost samostatných kanálů a zároveň odloží alokaci slotů až na první zápis: pevná cena je pouze `core_cnt²` hlaviček komouk a `core_cnt` probuzovacích bran, reálná cena roste s počtem aktivních směrových párů. Neaktivní páry jader neloží sloty ani nevyvolávají konkurenci o cache linie.

Návrh spánkového okraje reaguje na asymetrii nákladů na obou stranách. Producent u každé zprávy provede pouze jedno `light_barrier` a jedno čtení stavu, aktivní nebo již notifikovaný cíl nevyvolá systémové volání; spotřebitel u každého přerušení provede pouze jedno `heavy_barrier` a přezkum fronty po vstupu do spánku uzavře okno ztraceného probuzení. Pouze zprávy, které skutečně přejdou přes `CORE_SLEEPING -> CORE_NOTIFIED`, vyvolají backend probuzení, proto zůstává cesta s vysokým výkonem v userspace a jen neaktivní cesta platí cenu v jádře. Brány jsou pro každé jádro samostatně plněny cache linkami, notifikace jednoho producenta nezneplatní spánkový stav sousedního jádra.

Umisťování socketů používá dvouvolbovou náhodnou volbu: při každém kroku se čtou pouze relaxované hodnoty počítadel dvou jader a vybere se méně zatížené, není potřeba globální zámek ani atomární snapshot všech jader. Počítadla v `CoreLoadTable` jsou na sebe nezávislá, výsledek volby je pouze hint k umístění, nikoli synchronizační bod; skutečnou správnost zajišťuje `OwnedConnGuard`, při plné komouze, zrušení i uzavření se obsazení přesně jednou odvolá při destrukci obálky. Stav voliče zůstává na daném portu a jádře, `PowerOfTwo` i `RoundRobin` běží v konstantním čase, `LeastLoaded` provádí lineární sken.
