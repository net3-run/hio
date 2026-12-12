# hio_mesh

La superkerna komunikada tavolo de la hio-funkcia-medio, celita al kompartitmemoraj multkernaj kaj fadeno-fiksaj funkciaj medioj. Ĝi por ĉiu kerna paro mantenas unu direktan unu-produkanta-unu-konsumanta kanalon, por ĉiu kerno mantenas enirkeston, en kiun eksteraj produktantoj povas konkurente skribi, kaj per dorma rando kordigas superkervan vekon.

Supre de la kanaloj kaj enirkestojoj ĝi provizas tri subsistemojn: `SockDispatcher` laŭ ŝarĝo distribuas la nebinditajn soketojn, ricevitan ĉe la aŭskulta flanko, al la kernoj; `SpawnHub` kreas enirkeston per kerno kaj dividigas ĝin en worker kaj client, `SpawnClient::spawn_on` sendas `!Send` future-n al specifita kerno por ekzuto; `Sharded<T>` por ĉiu kerno tenas unu `!Send` servan instancon en sia propra fadeno kaj provizas superkervan vokan enirejon. Ĉiuj tiuj vojoj nur transdonas proprecon, ne kompartigas taskan staton.

## Kernaj trajtoj

- Laze alokita direktita SPSC-matro: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokas nur `core_cnt²` kapojn de tipo `CachePad<LazySpscRing<T>>`; la slotaro allokas sin nur ĉe la unua skribo. Nedirektitaj paroj sen komunikado kaj nenuzita diagonalo ne okupas slotmemoron. `CachePad` estas 128-bajta alineita sur x86_64 kaj aarch64; najbaraj direktitaj paroj ne reciproke konkuras por kachlinioj. La matro estas `!Sync`; `split` eldonas unikan `CoreEndpoint`-on per kerno; la pinto estas `Send` sed `!Sync`, garantante ke ĉiu ringo havas nur unu produktantan fadeno kaj unu konsumantan fadeno.
- Segmenta senkadro MPSC enirkesto: `MpscInbox<T>` rekte per `hio_queue::MpscSeg<T>` konservas valorojn; antaŭ la unua vicmetado nenio allokas, stabile fluanta trafiko reuzas blokojn de 64 loĝejoj kaj rezervas du blokojn kiel rezervon, ne plu enkadradas por ĉiu mesaĝo. La vicmetado unue faras `pending_cnt.fetch_add(1, Release)` kaj poste skribas la valoron; la rekontrolo de la dorma rando ne misas elementon kiu estas publikigata; `try_pop` post elprenado faras `fetch_sub(1, AcqRel)`, renkontante okupitan sed nepublikigitan elementon ĝi rekuliĝas anstataŭ malokupaj turniĝoj, `trim_spare` povas restigi la rezervajn blokojn. La produktanto skribas per `MpscPush<'_, T>`, la enirkesto mem restas `!Sync`, la unu-konsumanta konstraino validas.
- Dorma-ralda veko: `CoreWakeGate<R>` per kvar statoj `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` kordigas ambaŭ flankojn; la statomaŝino reuzas `hio_queue::SleepGate` kaj, kun la ekzeklerilo kaj aliaj hio-komponantoj, fermas la saman Dekker-randon. La produktanto unue publikigas la mesaĝon, post `light_barrier` legas la staton; nur la mallarga rando `CORE_SLEEPING -> CORE_PENDING` vokas `RemoteWake` por eniri la kernalon, kaj nur post fona akcepto oni metas `CORE_NOTIFIED`. Produktanto renkontanta `CORE_PENDING` atendas ke tiu akcepto fiksiĝu, ne konsideras nenavigitan akcepton jam sciigita; se veko fiaskas, la rando revenas al `CORE_SLEEPING` kaj la sekva produktanto (aŭ la vokanta flanko reprovante) rekomencomos la vekon. La konsumanto `prepare_sleep` unue eniras la dorman staton (tiu operacio mem inkluzivas plenan procezan skri-buferrapuron), poste rekontrolas la vikon; nur vere senlaboro permesas suspendiĝon; post resanigo de suspendiĝo oni vokas `finish_sleep`. `WakeMatrix<R>` por ĉiu kerno konservas unu sendependan kaŝmemorialine-aligitan porton; oni povas per `new` sendepende krei staton, aŭ per `new_with_state` kompartigi la `CoreState` de la ekzeklerilo.
- Malproksima ekzuto de `!Send` future: la konstraino de `SpawnClient::spawn_on` estas `F: AsyncFnOnce() -> T + Send + 'static` kaj `T: Send + 'static`; la fermeta medio kaj eligo bezonas superfadene iri, la future konstruita ene de la celo-kerno per la fermaĵo povas esti `!Send` kaj teni `Rc`, `Cell`, `RefCell`. La celo-kerno post kiam la fadeno eniras `CoreContext` ekzumas la fermetaĵon kaj per `try_spawn_local` ordigas la future-n; paniko kaptiĝas kaj konvertiĝas al `MeshError::TaskPanicked`. La rezulto revenas per `RemoteJoinHandle<T>`, tiu poŝo baziĝas sur `hio_queue::Oneshot` senŝlosa unuvalora kanalo; la celo-kerno publikigas la rezulton sen ŝlosiĝo, oni povas atendi ĉe la origina kerno, ĉe tria kerno, aŭ ĉe eksteraj ekzekleroj; forlasi la poŝon nur rezigas la atendadon, ne rezignas la taskon.
- Simetria fragmenta kontejnero: `Sharded<T>` por ĉiu kerno en propra fadeno konstruas unu `!Send` servan instancon; `invoke_on` / `invoke_on_all` / `map_reduce` superkervas voki kaj kolektas rezultojn; `stop` unue malplenigas taskojn poste reuzas unopere. `invoke_on` sendas nur unu vekon: post kiam la tasko eniras la vikon, la propra radovekilo de la fragmento samtempe markas la celan Future-n kaj vekas la cirklon; la fragmenta cirklo kaj la stop-signalon kompartigas la saman senŝlosan vekon loĝejon; anstataŭigante la malnovan vekilon oni nur ŝparas la malnovan kadron al la pensioligita liglisto, atendante ke la loĝejo destruktuĝu poste liberigante. `start_with_arg` ricevas per-kernajn parametrojn; `start_with_enter` post gvidanta establiĝo instalas eniran gardiston kiu vivas kun la laborista fadeno ĝis eliro, kovrante `init` kaj ĉiujn vokojojn; `start_with_enter_tick` permesas al la fragmenta ekzeklerilo daŭrigi la timigilan takto de la vokanta funkcianta medio.
- Soketa distribuo: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksas kerna nombron, ringan kapaciton, vekmatrikson kaj elektstrategion; `split` donas por ĉiu kerno unu `SockCorePort`, kompartitan `Arc<CoreLoadTable>` kaj `Arc<WakeMatrix<R>>`. `CoreLoadTable` por ĉiu kerno havas unu kaŝmemorialine-aligitan `AtomicU32`; `SelectPolicy::PowerOfTwo` faras nur du maldetenajn legojn kaj en konstanta tempo elektas la celon; `RoundRobin` uzas portan propran kursoron; `LeastLoaded` lineare skanas; la hazardfonto estas `fastrand::Rng`, semo donita de la vokanto. Ĉe ĉiu distribuo unue `OwnedConnGuard::acquire` okupas la celan ŝarĝloĝejon; ĉe ringa plena, rezigno aŭ fermo la enŝeligo aŭtomate revenas per ĝia detruo. La celo-kerno per `try_recv_from` aŭ `drain_inbox` ricevas `AdoptedSock<S>`; dum la soketo vivas, la ŝarĝkalkulo restas; post gardista liberigo la kerna kalkulo malkreskas unuon, sen aliaj konektoj revenas al nulo.

## Dosiera agordaro

- `src/lib.rs`: modulaj deklaroj, crate-radiaj reeksportoj, crate-nivela dokumentado kaj globalaj lint-limoj.
- `src/error.rs`: la fiaskbranĉoj de `MeshError` kaj la alinomo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` kaj la por-kerna pinto `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` kaj la produktanta manĝilo `MpscPush`.
- `src/wake.rs`: la kvarstata rando de `CoreWakeGate` kaj `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` kaj `RemoteJoinHandle` bazita sur `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` simetria fragmenta kontejnero, duŝtupa komenciĝo kaj enirgardista vivdaŭro.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` kaj `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompleta demonstrado de distanca ekzesto de `!Send` future-oj kaj per-kerna soĉeta dissendo.

## Uzado kaj interfaco

La sekva kompleta, elstarigebla ekzemplo korespondas al `examples/spawn_dispatch.rs`:

```rust
//! Ekzuti `!Send` future-n ĉe laborista kerno, kaj distribui soketojn inter la kernoj de la mesh.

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

/// Rici la malproksime derivitan laboristan kernon.
const SPAWN_CORE: usize = 0;

/// Nombro de soketoj donitaj al la distribuujo.
const CONN_CNT: usize = 16;

/// Nombro de kernoj kovritaj de la distribuujo.
const CORE_CNT: usize = 3;

/// Ringa kapacito: ĉiu distribuita soketo povas esti kapacita, ne revenos pro plena viko.
const RING_CAP: usize = CONN_CNT;

/// Budĝeto de laboroj kaj taskoj traktataj de la laborista fadeno per rondo.
const BUDGET: usize = 32;

/// Simula lineara soketo: ne `Copy`, do ĉe distribuo moviĝas kiel vera priskribilo.
struct MockUnboundSock {
  /// Unika identigilo anstataŭanta dosieran priskribilon.
  fd_id: usize,
}

/// Determina kontraŭflanka adreso derivita de la soketa identigilo.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vekpoŝo subtenita de senlima kanalo.
///
/// Vekoj senditaj inter dorma rekontrolo kaj suspendiĝo restas en la viko, do
/// la laborista fadeno ne blokiĝos sur jam okazinta sciigo.
#[derive(Clone)]
struct ParkWake {
  /// Veki suspenditan laboristan fadenojn.
  tx: Sender<()>,
}

impl ParkWake {
  /// Krei la ricevilon tenatan de la laborista fadeno kaj la korespondan poŝon.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Krei poŝon por kerno kiu neniam suspendiĝas.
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

/// Lokala taskovekilo kiu rezigas la atendanta fadenojn de suspendiĝo.
struct ThreadWake {
  /// Fadenon blokita en `block_on`.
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

/// Sur la vokanta fadeno gvidi `fut` ĝis finiĝo.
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

/// Por unuopa kerno malplenigi derivitajn laborojn kaj lokajn taskojn, ĝis `stop` metas.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` unue ekzumas vikitajn laborojn, poste sub la plena barilo de la dorma poŝo
    // rekontrolas enirkeston kaj lokan vikon, poste permesas suspendiĝon.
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

/// Sur `SPAWN_CORE` ekzuti `!Send` future-n kaj atendi la rezulton.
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
    // Du `Rc<Cell>` lokaj variabloj faras la future-n `!Send`; ambaŭ nur
    // estas kreitaj kaj uzataj ĉe la laborista kerno, neniam ĉe la vokanta fadeno.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Liberigi suspenditan laboristan fadenojn, ke ĝiaj cikloj observu la stopsignalon.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Per duopa hazarda elekto distribui simulajn soketojn kaj kontroli ŝarĝliberigon.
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

  // Kerno 0 agas kiel ricevanto: ĉiu soketo per duopa hazarda
  // strategio elektita, kaj moviĝas per la direkta ringo de la celo-kerno.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ĉiu poŝo malplenigas soketojn senditajn al sia kerno.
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

  // Forlasante akceptitajn soketojn, liberigi ĉiujn gardistojn kaj nuligi la ŝarĝtablon.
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

## Dezajna fono

Superkerna komunikado havas du komunajn manierojn: kompartigi unu globalan vikon, aŭ por ĉiu kerna paro establi sendependan kanalon. Kompartita viko bezas globalan sinkronigon; kiel pli da kernoj, tiel pli da konkuro; sendependa kanalo limigas konkuron al unu kerna paro, sed la loĝeja memoro de `core_cnt²` ringoj povas superi la realan komunikkvanton. `hio_mesh` konservas la senŝlosan proprecon de sendependaj kanaloj, samtempe postigas la loĝejallokacion ĝis la unua skribo: la fiksita kosto estas nur `core_cnt²` ringaj kapoj kaj `core_cnt` vekportoj; la reala kosto kreskas kun aktivaj direktitaj paroj. Inaktivaj kernaj paroj nek allokas loĝejon nek generas kaŝmemorialinean konkuron.

La dorma-ralda dizajno celas la duflankan kostneegalecon. La produktanto por ĉiu mesaĝo ekzumas nur unufoje `light_barrier` kaj unufoje statan legadon; celo en `CORE_RUNNING` aŭ `CORE_NOTIFIED` ne vekas sistemvokojn; la konsumanto ĉe ĉiu suspendiĝo ekzumas nur unufoje `heavy_barrier`, kaj per vikrekontrolo post eniro al dorma stato fermas la perdon de vekvinkelo. Nur produktanto kiu akceptas de `CORE_SLEEPING` al `CORE_PENDING` vokas la fonan vekon; post fona akcepto oni publikigas `CORE_NOTIFIED`; fiasko revenas al `CORE_SLEEPING` kaj poste produktantoj rekomencos tiun vekon. Produktanto kiu renkontas `CORE_PENDING` enprocezan akcepton atendas ĝian fiksiĝon antaŭ decido, do ne aperos rando kie «jam akceptita sed neniam navigita» estus konsiderata kiel jam sciigita. La portoj per kerno sendepende plenigas kaŝmemorialinojn; la sciigo de unu produktanto ne invalidigos la dorman staton de najbaraj kernoj.

Soĉeta lokigo uzas duoblan hazardan elekton: ĉafoje oni legas nur la molaĵajn nombriĝojn de du kernoj kaj elektas la pli malpezan; ne bezonas globalan lokon nek atoman snapŝoton de ĉiuj kernoj. La nombriĝiloj de `CoreLoadTable` estas ĉiuj sendependaj; la elekta rezulto estas nur lokiga indiko, ne sinkroniga punkto; la vera korektajo garantiiĝas de `OwnedConnGuard` – ringplenaĵo, nuligo kaj fermiĝo ĉiuj precize retroiras unufoje okupadon ĉe la detruo de la enverŝilo. La elektora stato restas en la propra kerno kun la pordo; `PowerOfTwo` kaj `RoundRobin` estas de konstanta tempo, `LeastLoaded` faras linean esploron.
