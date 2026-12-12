# hio_mesh

Capa de comunicació entre nuclis del runtime hio, orientada a runtime multinucleus amb memòria compartida i amb fil units a nuclis. Mantié un canal direccional uniprodent-consumidor únic per a cada parell de nuclis, una bústia per a cada nucli on productors externs hi poden escriure en concurrent, i utilitza els flancs de son per coordinar l'activació entre nuclis.

Sobre els canals i les bústies, ofereix tres subsistemes: `SockDispatcher` distribueix els sockets no associats rebuts pel costat de escolta entre els nuclis segons la càrrega; `SpawnHub` crea bústies per nucli i les divideix en worker i client, `SpawnClient::spawn_on` envia un future `!Send` a un nucli especificat per executar-lo; `Sharded<T>` manté una instància de servei `!Send` en un fil exclusiu per nucli i proporciona punts d'entrada per a crides entre nuclis. Totes aquestes vies només transmeten propietat i no comparteixen estat de tasques.

## Característiques principals

- Matriu SPSC direccional amb assignació diferida: `MeshSpscMatrix::new(core_cnt, ring_cap)` només assigna `core_cnt²` capçals `CachePad<LazySpscRing<T>>`; els arrays de llocs s'assignen en la primera escriptura. Els parells direccionals sense comunicació i les diagonals no utilitzades no ocupen memòria de llocs. `CachePad` s'alinea a 128 bytes en x86_64 i aarch64; els parells direccionals adjacents no es disputen línies de cau entre ells. La matriu és `!Sync`; `split` extreu un `CoreEndpoint` únic per nucli; els punts finals són `Send` però `!Sync`, garantint que cada anell té un sol fil de productor i un sol fil de consumidor.
- Bústia MPSC segmentada sense caixa: `MpscInbox<T>` desa els valors directament amb `hio_queue::MpscSeg<T>`, no reserva memòria fins a la primera inserció, el trànsit estable reutilitza blocs de 64 ranures i manté dos blocs de reserva, sense empaquetar cada missatge. La inserció fa primer `pending_cnt.fetch_add(1, Release)` i després escriu el valor; la recomprovació del flanc de son no perd elements en publicació; `try_pop` fa `fetch_sub(1, AcqRel)` un cop extret, retrocedeix en lloc de girar en buit quan troba elements reservats però no publicats, i `trim_spare` pot tornar els blocs de reserva. El productor escriu mitjançant `MpscPush<'_, T>`, la bústia manté `!Sync` i es compleix el vinclat d'un sol consumidor.
- Activació per flanc de son: `CoreWakeGate<R>` coordina els dos costats amb quatre estats: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` i `CORE_NOTIFIED`. La màquina d'estats reutilitza `hio_queue::SleepGate`, tancant el mateix flanc de Dekker amb l'executor i altres components hio. El productor publica primer el missatge, executa `light_barrier` i llegeix l'estat; només el flanc estret `CORE_SLEEPING -> CORE_PENDING` crida `RemoteWake` per entrar al nucli, i el darrere només posa `CORE_NOTIFIED` un cop accepta. El productor que troba `CORE_PENDING` espera que aquesta sol·licitud es resolgui, i no considera que una sol·licitud no lliurada ja hagi estat notificada; si l'activació falla, el flanc retrocedeix a `CORE_SLEEPING` i el proper productor (o un nou intent del cridant) reinicia l'activació. El consumidor `prepare_sleep` entra primer a l'estat de son (l'operació inclou una actualització de totes les caches d'escriptura del procés), llavors recomprova la cua, i només es permet suspendre si realment no hi ha treball; un cop la suspensió retorna, crida `finish_sleep`. `WakeMatrix<R>` desa una porta alineada a línia de cau independent per nucli; es pot construir de forma independent amb `new`, o compartir el `CoreState` de l'executor amb `new_with_state`.
- Execució remota de futures `!Send`: les restriccions de `SpawnClient::spawn_on` són `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`; l'entorn de la clausura i la sortida han de travessar fils, i el future construït dins del nucli objectiu pot ser `!Send` i pot contenir `Rc`, `Cell` o `RefCell`. El nucli objectiu executa la clausura després que el fil entra a `CoreContext` i programa el future amb `try_spawn_local`; el pànic s'agafa i es converteix a `MeshError::TaskPanicked`. El resultat es retorna mitjançant `RemoteJoinHandle<T>`, un mànec basat en el canal de valor únic sense bloqueig `hio_queue::Oneshot`; el nucli objectiu publica el resultat sense bloqueig, i es pot esperar al nucli original, a un tercer nucli o a un executor extern; descartar el mànec només allibera l'espera, no cancel·la la tasca.
- Contenidor de fragments simètric: `Sharded<T>` construeix una instància de servei `!Send` en un fil exclusiu per nucli; `invoke_on` / `invoke_on_all` / `map_reduce` fan crides entre nuclis i agreguen resultats, i `stop` buida primer les tasques i després les recull un a un. `invoke_on` només envia una activació: un cop la tasca entra a la cua, l'activador arrel del fragment marca el Future objectiu i desperta el bucle alhora; el bucle del fragment i el senyal d'aturada comparteixen el mateix lloc d'activació sense bloqueig, i en substituir l'activador antic només s'enganxa la caixa vella a la llista de jubilats i es allibera quan el lloc es destrueix. `start_with_arg` rep paràmetres per nucli; `start_with_enter` instal·la una guarda d'entrada que sobreviu amb el fil de treball fins a la sortida després que el motor es construeixi, cobrint `init` i totes les crides; `start_with_enter_tick` fa que l'executor del fragment faci servir el ritme de temporitzador del runtime del cridant.
- Distribució de sockets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa el nombre de nuclis, la capacitat de l'anell, la matriu d'activació i l'estratègia de selecció; `split` proporciona un `SockCorePort` per nucli, un `Arc<CoreLoadTable>` compartit i un `Arc<WakeMatrix<R>>`. `CoreLoadTable` desa una `AtomicU32` alineada a línia de cau per nucli; `SelectPolicy::PowerOfTwo` fa només dues lectures relaxades i tria l'objectiu en temps constant, `RoundRobin` utilitza un cursor privat del port, `LeastLoaded` fa un escaneig lineal; la font aleatòria és `fastrand::Rng` i la llavor la proporciona el cridant. Cada distribució primer ocupa el lloc de càrrega objectiu mitjançant `OwnedConnGuard::acquire`; quan l'anell es trenca per estar ple, per cancel·lació o per tancament, el retrocés és automàtic amb la destrucció de l'anell. El nucli objectiu obté `AdoptedSock<S>` mitjançant `try_recv_from` o `drain_inbox`; durant la vida del socket, el comptador de càrrega es manté, i en alliberar la guarda es decrementeix el comptador d'aquell nucli, arribant a zero quan no queden altres connexions.

## Disposició de fitxers

- `src/lib.rs`: declaracions de mòduls, reexportacions a l'arrel del crate, documentació a nivell de crate i restriccions de lint globals.
- `src/error.rs`: les branques de fallada de `MeshError` i l'aliàs `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i el punt final per nucli `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i el mànec de productor `MpscPush`.
- `src/wake.rs`: flanc de quatre estats de `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` i `RemoteJoinHandle` basat en `hio_queue::Oneshot`.
- `src/sharded.rs`: contenidor de fragments simètric `Sharded<T>`, arrencada en dues fases i cicle de vida de la guarda d'entrada.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostració completa d'execució remota de futures `!Send` i distribució de socquets per nucli.

## Ús i interfície

L'example executable complet següent correspon a `examples/spawn_dispatch.rs`:

```rust
//! Executa un future `!Send` en un nucli de treball i distribueix sockets entre els nuclis del mesh.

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

/// Nucli de treball rebut des d'una arrencada remota.
const SPAWN_CORE: usize = 0;

/// Nombre de sockets que es lliuren al distribuïdor.
const CONN_CNT: usize = 16;

/// Nombre de nuclis que abasta el distribuïdor.
const CORE_CNT: usize = 3;

/// Capacitat de l'anell: prou per allotjar cada socket distribuït, sense retrocés per cua plena.
const RING_CAP: usize = CONN_CNT;

/// Pressupost de feines i tasques que el fil de treball processa per tornada.
const BUDGET: usize = 32;

/// Socket lineal simulat: no és `Copy`, per tant es mou com un descriptor real en distribuir-lo.
struct MockUnboundSock {
  /// Identificador únic que substitueix el descriptor de fitxer.
  fd_id: usize,
}

/// Adreça del costat oposat determinista derivada de la identitat del socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Mànec d'activació suportat per un canal il·limitat.
///
/// Les activacions emeses entre la recomprovació de son i la suspensió queden a la cua, per tant
/// el fil de treball no s'atura en una notificació que ja ha passat.
#[derive(Clone)]
struct ParkWake {
  /// Desperta un fil de treball suspès.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea el receptor que manté el fil de treball i el mànec corresponent.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un mànec per a un nucli que mai no se suspèn.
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

/// Activador de tasca local que allibera un fil en espera suspès.
struct ThreadWake {
  /// Fil bloquejat a `block_on`.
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

/// Impulsa `fut` al fil cridant fins a la seva finalització.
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

/// Buida les feines derivades i les tasques locals d'un nucli, fins que `stop` es posi.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` executa primer les feines en cua, després sota la barrera completa de la porta de son
    // recomprova la bústia i la cua local, i llavors permet la suspensió.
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

/// Executa un future `!Send` a `SPAWN_CORE` i espera el resultat.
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
    // dues variables locals `Rc<Cell>` fan que aquest future sigui `!Send`; ambdues només es
    // creen i utilitzen al nucli de treball, mai al fil cridant.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Allibera el fil de treball suspès perquè el seu bucle observi el senyal d'aturada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribueix sockets simulats amb selecció aleatòria de segon ordre i comprova l'alliberament de càrrega.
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

  // El nucli 0 actua com a receptor: cada socket és triat per la selecció aleatòria
  // de segon ordre, i es mou mitjançant l'anell direccional del nucli objectiu.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada port buida els sockets dirigits al seu propi nucli.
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

  // Descartar els sockets acceptats allibera totes les guardes i fa tornar la taula de càrrega a zero.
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

## Context de disseny

Hi ha dos enfocaments habituals per a la comunicació entre nuclis: compartir una cua global, o crear canals independents per a cada parell de nuclis. La cua global requereix sincronització global, i com més nuclis hi ha, més contenció; els canals independents limiten la contenció a un parell de nuclis, però la memòria de ranures de `core_cnt²` anells pot superar de llarg el volum real de comunicació. `hio_mesh` conserva la naturalesa sense bloqueig dels canals independents i alhora dil·laga la reserva de ranures fins a la primera escriptura: el cost fix són només `core_cnt²` caps d'anell i `core_cnt` portes d'activació, i el cost real creix amb les parelles direccionals actives. Els parells de nuclis inactius ni reserven ranures ni generen contenció de línies de cau.

El disseny del flanc de son atén l'asimetria de cost entre els dos costats. El productor, per missatge, només executa un `light_barrier` i una lectura d'estat; un objectiu `CORE_RUNNING` o `CORE_NOTIFIED` no dispara cap crida de sistema; el consumidor, per suspensió, només executa un `heavy_barrier` i tanca la finestra d'activació perduda amb la recomprovació de la cua un cop entra a l'estat de son. Només el productor que reclama des de `CORE_SLEEPING` a `CORE_PENDING` crida l'activació del darrere, i el darrere només publica `CORE_NOTIFIED` un cop accepta; si falla, retrocedeix a `CORE_SLEEPING` i la notificació d'un productor posterior reinicia aquesta activació. El productor que troba una reclamació en trànsit a `CORE_PENDING` espera que es resolgui abans de decidir, de manera que no apareix cap flanc on «ja reclamat però mai lliurat» es prengui per notificat. Les portes s'omplen independentment per nucli en línies de cau, de manera que la notificació d'un productor no invalida l'estat de son d'un nucli veí.

La col·locació de socquets utilitza una selecció aleatòria de dues opcions: cada vegada només es llegeixen els comptadors relaxats de dos nuclis i es tria el menys carregat, sense necessitat de perrualla global ni de fotografia atòmica de tots els nuclis. Els comptadors de `CoreLoadTable` són independents; el resultat de la selecció és només un suggeriment de col·locació, no un punt de sincronització; la correcció real està garantida per `OwnedConnGuard`, i l'ompliment de l'anell, la cancel·lació i el tancament revés exactament una reserva en la destrucció del sobre. L'estat del selector roman al nucli local amb el port; `PowerOfTwo` i `RoundRobin` són de temps constant, i `LeastLoaded` és un recorregut lineal.
