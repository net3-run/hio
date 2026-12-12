# hio_mesh

hio-runtimeets intercorekommunikationslag, rettet mod delt-hukommelses multicore og trådbundne runtime. Det vedligeholder en rettet enkelt-producent-enkelt-forbruger-kanal for hvert core-par, en indkassboks for hver core som eksterne producenter kan skrive koncurrent til, og bruger søvnkanter til at koordinere intercore-opsvingning.

Over kanaler og indkassbokse udbydes tre und subsystemer: `SockDispatcher` fordeler ubundne sockets fra lyttesiden ud over hver core baseret på belastning; `SpawnHub` opretter indkassbokse pr. core og opdeleger dem til worker og client, hvor `SpawnClient::spawn_on` sender en `!Send`-future til en bestemt core til eksekvering; `Sharded<T>` holder en `!Send`-tjenesteinstans på en dedikeret tråd for hver core og udbyder en intercore-kaldsindgang. Alle disse stier overfører kun ejerskab og deler ikke opgavelager.

## Kernefunktioner

- Lazy allokeret retningsbestemt SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokere kun `core_cnt²` `CachePad<LazySpscRing<T>>`-hoveder; slot-arrays allokere først ved første skrivning. Direkterede par, der ikke kommunikerer, og ubrugte diagonalpar optager ikke slot-hukommelse. `CachePad` er 128 byte-justeret på både x86_64 og aarch64, så nabopar ikke konkurrerer om cache-linjer. Matrixen er `!Sync`, `split` udskærer en unik `CoreEndpoint` pr. kerne; endepunktet er `Send` men `!Sync`, hvilket sikrer at hver ring kun har én producerende tråd og én forbrugertråd.
- Segmenteret låsfri MPSC-indkassboks: `MpscInbox<T>` gemmer værdier direkte i `hio_queue::MpscSeg<T>`, allokere ikke før første indrækning, stabil trafik genbruger 64-slot-blokke med to reserveblokke, og der pakkes ikke længere hver besked i en boks. Indrækning udfører først `pending_cnt.fetch_add(1, Release)` og skriver derefter værdien, søvnkanter-omundersøgelse overser ikke elementer der netop publiceres; `try_pop` udfører `fetch_sub(1, AcqRel)` efter udtagning, støder den på et reserveret men ikke publiceret element bakker det ud i stedet for at hvirvle i tomgang, `trim_spare` kan returnere reserveblokke. Producent skriver via `MpscPush<'_, T>`, indkassboksen er selv `!Sync`, enkelt-forbruger-beskrænkelsen gælder.
- Søvnkant-opsvingning: `CoreWakeGate<R>` koordinerer begge sider med fire tilstande: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, tilstandsmaskinen genbruger `hio_queue::SleepGate` og lukker den samme Dekker-kanter som executor og andre hio-komponenter. Producent publicerer besked først, udfører `light_barrier` og læser tilstand; kun den smalle kant `CORE_SLEEPING -> CORE_PENDING` kalder `RemoteWake` ind i kerneren, og sætter `CORE_NOTIFIED` efter at backend har accepteret. En producent der støder ind i `CORE_PENDING` venter på at dette krav forankres, og betragter ikke et ikke-leveret krav som notiferet; ved opsvingningsskabelig tilbagesvendes kanten til `CORE_SLEEPING`, og den næste producent (eller kalder forsøger igen) geninitierer opsvingningen. Forbruger `prepare_sleep` går først i sovetilstand (operationen inkluderer fuld proces-skrivbuffertømning), genundersøger køen, og tillader suspension kun når der faktisk intet arbejde; efter suspensionsretur kalder man `finish_sleep`. `WakeMatrix<R>` opbevarer en uafhængig cache-line-aligned gate pr. core, kan oprettes uafhængigt med `new`, eller dele executors `CoreState` med `new_with_state`.
- Fjern-eksekvering af `!Send`-future: `SpawnClient::spawn_on`'s begrænsninger er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`, lukke-miljø og output skal krydse tråde, futurerne som lukken opretter på målcoren kan være `!Send` og kan holde `Rc`, `Cell`, `RefCell`. Målcoren eksekverer lukken når tråden er gået ind i `CoreContext`, og skedulerer futureren med `try_spawn_local`; panics fanges og konverteres til `MeshError::TaskPanicked`. Resultatet returneres via `RemoteJoinHandle<T>`, som er baseret på `hio_queue::Oneshot` låsfri enkeltværdi-kanal, målcoren publicerer resultatet uden lås, kan vent på den oprindelige core, en tredje core eller eksternt executor; at smide håndtaget ophæver kun venten og afbryder ikke opgaven.
- Symmetrisk sharded-container: `Sharded<T>` konstruerer en `!Send`-tjenesteinstans på en dedikeret tråd for hver core, `invoke_on` / `invoke_on_all` / `map_reduce` udfører intercore-kald og samler resultater, `stop` tømrer først opgaverne og genindsamler derefter én ad gangen. `invoke_on` sender kun én opsvingning: efter at opgaven er indrækket markerer shardedens eget rod-opsvinger mål-Futuren og vækker loopet samtidigt; sharded-loop og stop-signal deler samme låsfri opsvingningsslot, og når den gamle opsvinger erstattes hænges den gamle boks på en pensioneringsliste og frigøres først når slotten destrueres. `start_with_arg` modtager per-core parametre, `start_with_enter` installerer en indtræds-vagter der lever sammen med arbejds tråden ud til exit efter at driveren er etableret, og dækker `init` og alle kald; `start_with_enter_tick` lader sharded-executor'eren følge kalder-runtimeens timer-tick.
- Socket-distribution: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastsætter core-antal, ring-kapacitet, opsvingningsmatrix og udvælgelsesstrategi, `split` giver hver core en `SockCorePort`, en delt `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` har en cache-line-aligned `AtomicU32` pr. core; `SelectPolicy::PowerOfTwo` udfører kun to slappe læsninger og vælger målet i konstant tid, `RoundRobin` bruger en port-private cursor, `LeastLoaded` scanninger lineært; tilfældigheds-kilden er `fastrand::Rng`, seed givet af kalderen. Hver distribution besætter først mål-belastningsslot med `OwnedConnGuard::acquire`, ved ringfuldhed, annullering eller lukning ruller det automatisk tilbage ved konvolut-destruktion. Målcoren modtager `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`, belastnings-tælleren holdes indtil sokkens levestid, guarden frigives og reducerer corens tæller med én, nul ved ingen andre connectioner.

## Filopsætning

- `src/lib.rs`: moduldeklaringer, crate-rod re-eksport, crate-niveau dokumentation og globale lint-begrænsninger.
- `src/error.rs`: de forskellige fejlgrenene for `MeshError` og `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` og pr. kerne endepunkt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og producenterhåndtag `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` fire-tilstand-kant og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` baseret på `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` symmetrisk sharded-container, to-fases opstart og indtræds-vagter-livscyklus.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fuldstændig demonstration af fjernudførelse af `!Send` futures og pr. kerne socket-distribution.

## Brug og grænseflade

Følgende fuldt kørbart eksempel svarer til `examples/spawn_dispatch.rs`:

```rust
//! Eksekverer `!Send`-futurer på arbejds-core og distribuerer sockets intercore i mesh'et.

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

/// Modtager en fjern-spawnet arbejds-core.
const SPAWN_CORE: usize = 0;

/// Antal sockets der gives til distribution.
const CONN_CNT: usize = 16;

/// Antal cores der dækkes af distributionen.
const CORE_CNT: usize = 3;

/// Ring-kapacitet: plads til hver distribueret socket, ingen rollback ved fuld kø.
const RING_CAP: usize = CONN_CNT;

/// Budget for jobs og opgaver pr. arbejds-tråd-rundgang.
const BUDGET: usize = 32;

/// Simuleret lineær socket: ikke `Copy`, flyttes ved distribution som en rigtig descriptor.
struct MockUnboundSock {
  /// Unikt ID der erstatter fil-descriptor.
  fd_id: usize,
}

/// Deterministisk modpart-adresse udledt af socket-ID.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Opsvingningshåndtag understøttet af en ubegrænset kanal.
///
/// Opsvingninger udsent mellem søvn-genundersøgelse og suspension forbliver i køen, derfor
/// blokerer arbejds-tråden ikke på allerede forefaldne notifikationer.
#[derive(Clone)]
struct ParkWake {
  /// Vækker en suspenderet arbejds-tråd.
  tx: Sender<()>,
}

impl ParkWake {
  /// Opretter modtager-enden som arbejds-tråden holder samt det tilsvarende håndtag.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Opretter håndtag for en core der aldrig suspenderes.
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

/// Lokal opgave-opsvinger der løser ventende tråds suspension.
struct ThreadWake {
  /// Tråd blokeret i `block_on`.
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

/// Driver `fut` på kalder-tråden indtil færdiggjort.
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

/// Tømrer spawmede jobs og lokale opgaver for en enkelt core indtil `stop` sættes.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` eksekverer først ventende jobs, derefter under søvn-gatens fuld barriere
    // genundersøges indkassboks og lokal kø, før suspension tillades.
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

/// Eksekverer `!Send`-future på `SPAWN_CORE` og venter på resultat.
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
    // To `Rc<Cell>`-lokalvariable gør futureren til `!Send`; begge oprettes og bruges kun
    // på arbejds-coren, aldrig på kalder-tråden.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Frigiver suspenderet arbejds-tråd så dens loop kan observere stop-flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuerer simulerede sockets med kvadratisk tilfældig udvælgelse og tjekker belastnings-frigivelse.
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

  // Core 0 fungerer som acceptor: hver socket udvælges af kvadratisk tilfældig
  // strategi og flyttes via mål-corens rettede ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hver port tømrer sockets rettet mod sin egen core.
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

  // At smide accepterede sockets frigiver alle guards og nulstiller belastningstabellen.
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

## Designbaggrund

Intercorekommunikation har to almindelige tilgange: at dele en global kø eller at oprette uafhængige kanaler for hvert core-par. En delt kø kræver global synkronisering, jo flere cores jo hårdere contention; uafhængige kanaler begrænser contention til ét core-par, men `core_cnt²` rings' slot-hukommelse kan overskride den faktiske kommunikationsmængde langt. `hio_mesh` bevarer de uafhængige kanalers låsfri egenskab, men udskyder slot-allokering til første skrivning: den faste kost er kun `core_cnt²` ring-headers og `core_cnt` opsvingningsgates, den faktiske kost vokser med aktive rettede par. Inaktive core-par allokere hverken slots eller genererer cache-line-contention.

Søvnkantsdesignet er rettet mod omkostningsasymmetri på begge sider. Producent udfører kun én `light_barrier` og én tilstandslæsning pr. besked; et mål med `CORE_RUNNING` eller `CORE_NOTIFIED` udløser ikke systemkald. Forbruger udfører kun én `heavy_barrier` pr. suspension, og genundersøgelse af køen efter indtræden i sovetilstand lukker vinduet for tabt opsvingning. Kun en producent der claimer fra `CORE_SLEEPING` til `CORE_PENDING` kalder backend-opsvingning, og publicerer `CORE_NOTIFIED` efter backendens accept; ved fejl tilbagesvendes kanten til `CORE_SLEEPING`, og en efterfølgende producents notifikation geninitierer denne opsvingning. En producent der støder ind i en in-flight `CORE_PENDING`-claim venter på at den forankres, før den beslutter, så der aldrig opstår en kant hvor "claimet men aldrig leveret" betragtes som notiferet. Gates udfyldes pr. core med uafhængige cache-lines; en producents notifikation invaliderer ikke en nabocores sovetilstand.

Socket-placering bruger et power-of-two-valg: hver gang læses kun to kernes slappede tællere, og den lettere vælges – uden global lås og uden atomære snapshots af alle kerner. `CoreLoadTable`'s tællere er hver især uafhængige; valgresultatet er kun en placeringshint, ikke et synkronisationspunkt; den egentlige korrektheit garanteres af `OwnedConnGuard`, som sikrer at ringfuld, afbrydelse og lukning ruller præcis én reservation tilbage ved konvoluttets destruktion. Selector-tilstanden forbliver på den lokale kerne sammen med porten; `PowerOfTwo` og `RoundRobin` kører i konstant tid, `LeastLoaded` scanner lineært.
