[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime-ko nukleu-arteko komunikazio gerua, partekatutako memoria duten aniztako-nukleu eta hileta-erabatzaile lotutako runtime-entzatuak. Nukleu-por bakoitzerako zuzendutako ekoizle-bakarreko kontsumotzaile-bakarreko kanal bat mantentzen du, nukleu bakoitzerako kanpoko ekoizleek paraleloan idatz ditzaketen sarrera-ontzi bat mantentzen du, eta hiru-egoerako lo-ertzaz nukleu-arteko esnatasuna koordina du.

Kanaloen eta sarrera-ontzien gainean bi azpisisema eskaintzen ditu: `SockDispatcher` entzun-aldetik jasotako loturarik gabeko socketak karga-aren arabera nukleuetara banatzen ditu; `SpawnHub` nukleu bakoitzerako sarrera-ontzia sortzen du eta worker eta client-etan zatitzen du, `SpawnClient::spawn_on` `!Send` etorkizuna nukleu zehatz batera bidaltzen du exekuziorako. Bi bideek jabetza-berotartasuna baino ez dute transferitzen, ez dute lan-egoera partekatzen.

## Ezaugarri nagusiak

- Banaketa inertsiazko zuzendutako SPSC matrixea: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` buru baino ez ditu banatzen, slot-matrizak lehen idazterakoan banatzen dira. Komunikatzen ez duten zuzendutako bikoteak eta erabili gabe dauden diagonalen ez du slot-memoria erabiltzen. `CachePad` x86_64 eta aarch64 ark 128 byteko alineamenduan dago, ondo dauden zuzendutako bikoteek ez dute cache-lerua elkarrekik erasotzen. Matrixea `!Sync` da, `split` nukleu bakoitzerako bakarreko `CoreEndpoint` ateratzen du; muturra `Send` da baina `!Sync`, ziurtatuz erlo bakoitzak ekoizle-hileta bakarra eta kontsumotzaile-hileta bakarra duela.
- Inbadiketa-estilo MPSC sarrera-ontzia: `MpscInbox<T>` balio bakoitzerako `#[repr(C)]` buztia banatzen du, lotura-nodoa zeroden eremuaren posizioan dago, beraz, sarbide bakoitzak pakete-banaketa bakarra eta espero-gabe `swap` bakarra eragin du. Sarbideak zain dagoen zenbaketa handitzen du lehen eta lotura argitaratzen du gero, lo-ertzaren berriproba ez du loturako elementua galdu; kontsumo-aldean `try_pop` `PopRes::Busy` aurkitzen duenean atzerapena erabiltzen du, ez da huts-errotara. Ekoizleak `MpscPush<'_, T>` bidez idazten du, sarrera-ontzi bera `!Sync` mantentzen du, kontsumotzaile-bakarreko murrizketa betetzen da.
- Hiru-egoerako lo-ertzaren esnatasuna: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` hiru egoerek bi aldeak koordinatzen ditu. Ekoizleak mezuak lehen argitaratzen ditu, `light_barrier` burututakoan egoera irakurtzen du; soilik `CORE_SLEEPING -> CORE_NOTIFIED` ertz estu honek `RemoteWake` deitzen du kernelera sartzeke. Kontsumotzaileak `prepare_sleep` lehen lorako lortutako egoerara sartzen du, `heavy_barrier` buratzen du, gero ilara berriro egiaztatzen du, soilik lanik ez dagoenean suspentsioa onartzen du; suspentsiotik itzulita `finish_sleep` deitzen du. `WakeMatrix<R>` nukleu bakoitzerako cache-leru alineatutako atek independentea gordetzen du, `new` erabiliz egoera independentea sor daiteke, edo `new_with_state` erabiliz exekutzailearen `CoreState` partekatzen da.
- Urruneko `!Send` etorkizuen exekuzioa: `SpawnClient::spawn_on` murrizketa `F: AsyncFnOnce() -> T + Send + 'static` eta `T: Send + 'static` dira, itxura-ingurunea eta irteera hileta-zabalkorra behar dute, itxurak nukleu-helburuan eraikitako etorkizuna `!Send` izan daiteke, `Rc`, `Cell`, `RefCell` izan ditzake. Nukleu-helburuak hiletak `CoreContext`-era sartzean itxura exekutatzen du, eta `try_spawn_local` etorkizuna programatzeko erabiltzen du; panic-a hartzen da eta `MeshError::TaskPanicked` bihurtzen da. Emaitza `RemoteJoinHandle<T>` bidez itzultzen da, eskuragai hau balio-atomiko unikoaren oinarrian dago, nukleu-jatorrian, hirugarren nukleuan edo kanpoko exekutzailean zain izan daiteke; eskuraigai berria utzi zainik askatu eta ez du zereginak atzera.
- Socketen banaketa: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` nukleu-kopurua, erlo-kapazitatea, esnatasun-matrixea eta aukeratzeko politika finkatzen ditu, `split` nukleu bakoitzerako `SockCorePort` bakarra, partekatutako `Arc<CoreLoadTable>` eta `Arc<WakeMatrix<R>>` ematen ditu. `CoreLoadTable` nukleu bakoitzerako cache-leru alineatutako `AtomicU32` bat; `SelectPolicy::PowerOfTwo` irakurketa lauso bi bakarrik egiten ditu eta uneko denboran helburua aukeratzen du, `RoundRobin` porta pribatuaren kursora erabiltzen du, `LeastLoaded` lineal-ekoskera. Banaketa bakoitzean `OwnedConnGuard::acquire` helburu-karga-slot-a okupatzen du lehen, erlo betea, bertik bektua edo itxierak buztia desagerterakoan automatikoki itzultzen du. Nukleu-helburuak `try_recv_from` edo `drain_inbox` bidez `AdoptedSock<S>` lortzen du, socketaren bizitza denboran karga-zenbaketa mantentzen du, gordak berria askatzean nukleu hori zenbaketa bat kendu eta beste konexiorik ez dagoenean zerora eramaten du.

## Moduluen egitura

- `src/lib.rs`: moduluen adierazpenak, crate-erradiz berriro esportatzea, crate-mailako dokumentazioa eta global lint murrizketak.
- `src/error.rs`: `MeshError` hutsaren adar guztiak eta `Result<T>` aliasak.
- `src/spsc.rs`: `MeshSpscMatrix` eta nukleu bakoitzerako muturra `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` eta ekoizlearen eskuragai `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` hiru-egoerako ertzak eta `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` eta balio-atomiko unikoaren itzuli-slota.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` eta `SelectPolicy`.
- `examples/spawn_dispatch.rs`: urruneko `!Send` etorkizuen exekuzioa eta nukleu-ka socketen banaketaren adibide osoa.

## Erabilera-adibidea

Honek honako adibide osatu eta exekutzeko berrantzeko da `examples/spawn_dispatch.rs`:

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

## Diseinu-historia

Nukleu-arteko komunikazioak bi modu ohiko ditu: ilara global bat partekatzea, edo nukleu-por bakoitzerako kanal independenteak sortzea. Ilara globalak sinkronizazio globala behar du; nukleu zenbat eta gehiago, konpetizioa zenbat eta larriago. Kanal independenteek konpetizioa nukleu-por bakoitzaren artean mugatzen dute, baina `core_cnt²` erloen slot-memoria erreala komunikazio-kopurua asko gainditu dezake. `hio_mesh` kanal independenteen kuko-ikusi ezaugarria mantentzen du, eta slot-banaketa lehen idazterakoan atzeratzen du: kostu finkoa `core_cnt²` erlo-buru eta `core_cnt` esnatasun-ateak baino ez da; kostu erreala, berriz, aktibo zuzendutako bikoteen kopuruarekin hazten da. Inaktibo dauden nukleu-bikoitek ez dute slotak banatzen, ez cache-leru konpetizioa sortzen dute.

Lo-ertzaren diseinuak bi aldeetako kostu-asimetrikoari buruz. Ekoizleak mezua bakoitzean `light_barrier` eta egoera-irakurketa bakarra buratzen du, martxan edo jakinarazitako helburuak ez du sistematik deitu; kontsumotzaileak suspentsio bakoitzean `heavy_barrier` bakarra buratzen du, eta lorako lortutako egoerara sartutakoan ilara berriprobatuz galdu-esnatasun-lehena ixten du. Soilik `CORE_SLEEPING -> CORE_NOTIFIED` ertzaren benetan gainditutako mezuak atzeko esnatasuna deitzen du, beraz, gailur-putz bideak erabiltzaile-mailan mantentzen da, ihes-bideak kernelaren kostua ordaintzen du. Ateak nukleu bakoitzerako cache-leru independentean betetzen du, ekoizle baten jakinarazpenak ez du ondo dauden nukleuen lorako egoera baliogabetzen.

Socketen kokapenak bigarren-mailako aukerazpen ausardetsua erabiltzen du: aldiz bakoitzean nukleu bi baino ez dira irakurketa lausoak egiten eta arinena aukeratzen da, ez du global lock behar, ez nukleu guztien atomiko-snap behar ere. `CoreLoadTable` zenbailuak bakoitzak independentea dira, aukeratzeko emaitza kokapen-oharra baino ez da, ez sinkronizazio-puntua; zuzentasun benetakoa `OwnedConnGuard` ziurtatzen du, erlo betea, bertik bektua eta itxiera buztia desagerterakoan zehaztasunarekin itzultzen dira okupazioa. Aukeratzeko egoera portaren ondoan nukleu-lokalean geratzen da, `PowerOfTwo` eta `RoundRobin` uneko denbora dute, `LeastLoaded` lineal-ekoskera.
