[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Kerynunarlag milli kjarna í hio-virkningskerfi, hannað fyrir skipta minni-fjölarkjarakerfi og tröðubundin virkningskerfi. Það heldur eftir stýrðri einn-framleiðandi/einn-notandi leið fyrir hverja kjarnapör, innskrifarkista fyrir hvern kjarna sem ytri framleiðendur geta samhliða ritað í, og þrístilltu svefjaskauti til að samræma milli-kjarna kvikningu.

Á efri stigi leiða og innskrifarkista bjóða tveir undirkerfi: `SockDispatcher` dreifir óbundnum stöklum sem móttakinn hliðin fær eftir hleðslu yfir á kjarna; `SpawnHub` stofnar innskrifarkista fyrir hvern kjarna og skilur niður í worker og client, `SpawnClient::spawn_on` sendir `!Send` framtíða á tiltekinn kjarna til framkvæmda. Báðar vegir skila eingöngu eiginleika, deila engu verkefnastöðu.

## Kjarnaeiginleikar

- Óvænt úthlögð stýrð SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` úthlutar aðeins `core_cnt²` stk. af `CachePad<LazySpscRing<T>>` höfuðum; slóðagrunnurinn er úthlögur við fyrstu skrifa. Stýrð pör án samskipta og ónotuð þvermál nota ekki slóðminni. `CachePad` er jafnað að 128 báta á x86_64 og aarch64, nágrannastýrð pör keppa ekki um geymslulínur. Matrix er `!Sync`, `split` skilar einstökum `CoreEndpoint` fyrir hvern kjarna; endpoint er `Send` en `!Sync`, sem tryggir að hver hringur sé með einn framleiðandareglu og einn notandareglu.
- Innvæn MPSC-innskrifarkista: `MpscInbox<T>` úthlutar `#[repr(C)]` bréf fyrir hvert gildi, tenginótt er í reit núll, þannig að einn innskrifur inniheldur aðeins einn innpakka-úthlutan og einn án-bína `swap`. Innskrifun eykur ógerða teljara áður en hún gefur út tengi, svefjaskauti endurles mist ekki tengdarhlutir; notanda `try_pop` notar afturhliðrun við `PopRes::Busy` í stað tómgangs. Framleiðandi skrifar með `MpscPush<'_, T>`, innskrifarkista sjálf heldur `!Sync`, einn-notandi skilyrði gildir.
- Þrístilltur svefjaskauti kvikning: `CoreWakeGate<R>` notar `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` þrír stöður til að samræma báðar hliðar. Framleiðandi gefur til kynna skilaboð fyrst, framkvæmir `light_barrier` og les þá stöðu; aðeins þrengt skaut `CORE_SLEEPING -> CORE_NOTIFIED` kallar `RemoteWake` inn í kjarna. Notandi `prepare_sleep` fer fyrst í svefnstöðu, framkvæmir `heavy_barrier`, endurles þá hring, leyfir aðeins hlé ef engin verkefni eru; eftir hlé er kallað `finish_sleep`. `WakeMatrix<R>` geymir sjálfstæðan geymslulínujafnað gate fyrir hvern kjarna, hægt er að búa stöðu óháð með `new` eða deila `CoreState` útfærsla með `new_with_state`.
- Fjarlæg framkvæmd `!Send` framtíða: skilyrði `SpawnClient::spawn_on` eru `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`, lokaumhverfi og úttak þurfa að krossa tröðir, framtíða sem loka smíðar í markkjarna getur verið `!Send`, má halda `Rc`, `Cell`, `RefCell`. Markkjarni framkvæmir lokuna eftir sem regla fer inn í `CoreContext` og skipulagar framtíðu með `try_spawn_local`; óvartök eru tekn og breytt í `MeshError::TaskPanicked`. Úttak kemur til með `RemoteJoinHandle<T>`, handfang byggt á einn-gildi atómslóð, má bíða á upprunalegum kjarna, þriðja kjarna eða ytri útfærslu; að henda handfangi hætur aðeins birt, hætta ekki verkefni.
- Stökklauppaðfærsla: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` festur kjarnafjölda, hringstærð, kviknmatrix og valaúrræði, `split` gefur einn `SockCorePort` fyrir hvern kjarna, deilan `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` er einn geymslulínujafnaður `AtomicU32` fyrir hvern kjarna; `SelectPolicy::PowerOfTwo` les aðeins tvennt slak og velur mark á fasta tíma, `RoundRobin` notar port-eiginlega feril, `LeastLoaded` notar línulega leit. Hver uppaðfærslur teygir markhleðsluslóð með `OwnedConnGuard::acquire` fyrst, hringur fullur, afstaða eða loka hendir sjálfvirk sem bréf aflýsir. Markkjarni tekur `AdoptedSock<S>` með `try_recv_from` eða `drain_inbox`, hleðslutelja heldur þar til stöklur lifir, vörðin losar og minnkur teljara einn, nullað ef engir tengingar eru eftir.

## Birgðasamsetning

- `src/lib.rs`: birgðayfirlýsingar, crate-rót endurgjörð, crate-stig skjalaskrá og algerð límmörk.
- `src/error.rs`: mismunandi mistök-geðingar `MeshError` og `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` og kjarna endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og framleiðandi handfang `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` þrístilltur skauti og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` og einn-gildi afturhvarfs slóð.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fullkomið dæmi um fjarlæg framkvæmd `!Send` framtíða og stökklauppaðfærslu samkvæmt kjarna.

## Notadæmi

Hér er fullkomið keyrft dæmi sem samsvarar `examples/spawn_dispatch.rs`:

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

## Hönnunarbakgrunnur

Millikjarna samskipti hafa tvennt almennt aðferð: deila einum sameiginlegum runna eða stofna sjálfstæða leið fyrir hverja kjarnapör. Sameiginlegur runni krefst algerðar samstillings, fleiri kjarna = meiri keppni; sjálfstæð leið skorðar keppni að einu kjarnapari, en slóðminni `core_cnt²` hringa getur verið miklu meira en raunveruleg samskipti. `hio_mesh` heldur óleysta eiginleika sjálfstæðra leiða og þrepar slóðaúthlutan í fyrstu skrifu: föstur kostur er aðeins `core_cnt²` hringuhöfuð og `core_cnt` kviknagatar, raunverulegur kostur vex með virkum stýrðum pörum. Óvirk kjarnapör úthlitar hvorki slóð né skapar geymslulínukeppni.

Svefjaskauti hönnun miðar við ósamhverfan kost á báðum hliðum. Framleiðandi framkvæmir aðeins einn `light_barrier` og eina stöðules á hverju skilaboð, virk eða undirskildur markkjarni vaki ekki kerfiskall; notandi framkvæmir aðeins einn `heavy_barrier` við hvert hlé og þekur mista kvikna glugga með endurles hring eftir að hafa farið í svefnstöðu. Aðeins skilaboð sem raunverulega krossa `CORE_SLEEPING -> CORE_NOTIFIED` skauti kallar bak-kvikna, þannig há-afkastavegur heldst í notendumálinu og óvirk vegur ber kjarnakost. Gatar eru sjálfstæði geymslulínur per kjarna, einn framleiðandi undirskrift gæti ekki ógilt nágrannakjarna svefnstöðu.

Stökklauppsetning notar tvítíma slembival: hvert skipti les aðeins tvo slaka teljara og velur léttari, engin algerðarlás, engin atóm-snið allra kjarna. Teljarar `CoreLoadTable` eru sjálfstæðir, valniður er aðeins uppsetningarskipti ekki samstillingarpunktur; raunhæfri rétta er tryggð með `OwnedConnGuard`, hringur fullur, afstaða og loka hendir nákvæmlega einn kost við bréf aflýsingu. Veljandi stöðuhald með port á sínum kjarna, `PowerOfTwo` og `RoundRobin` eru fasta tíma, `LeastLoaded` línuleg leit.
