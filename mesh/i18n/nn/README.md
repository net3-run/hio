# hio_mesh

Kommunikasjonslaget på tvers av kjernar i hio-køyretida, retta mot fleirkjerna system med delt minne og trådbundne køyretider. Det held éin retta kanal med éin produsent og éin konsument for kvart kjernepar, ein innboks for kvar kjerne som eksterne produsentar kan skrive til samstundes, og det samordnar vekking på tvers av kjernar med ein søvnkant.

Oppå kanalane og innboksane finst tre delsystem: `SockDispatcher` fordeler ubundne soklar som lyttesida har motteke, etter last til dei ulike kjernane; `SpawnHub` opprettar ein innboks per kjerne og deler han i worker og client, der `SpawnClient::spawn_on` leverer ein `!Send`-future til ei gitt kjerne for køyring; `Sharded<T>` held éi `!Send`-tenesteinstans per kjerne på ein eigen tråd og tilbyr eit inngangspunkt for kall på tvers av kjernar. Alle desse vegane overfører berre eigarskap og deler ikkje oppgåvetilstand.

## Kjernetrekk

- Riktig SPSC-matrise med latent allokering: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokerer berre `core_cnt²` `CachePad<LazySpscRing<T>>`-hovud, medan posisjonsarrayen vert allokerert ved første skrive. Ubrukte riktige par og ubrukte diagonalar tek ikkje posisjonsminne. `CachePad` er 128-byte justert på x86_64 og aarch64, slik at nabopar ikkje konkurrerer om kasselinjer. Matrisa er `!Sync`, `split` deler ut einskilte `CoreEndpoint` per kjerne; endepunktet er `Send` men `!Sync`, noko som sikrar at kvar ring har berre eitt produsenttråd og eitt forbrukartråd.
- Segmentert bokslaust MPSC-innboks: `MpscInbox<T>` lagrar verdiane direkte som `hio_queue::MpscSeg<T>`, tildeler ikkje noko før første innsetting, brukar 64-sporsblokker på nytt ved stabil trafikk og held to reserveblokker, og gjer ikkje kvar melding om til ein boks lenger. Ved innsetting blir `pending_cnt.fetch_add(1, Release)` køyrt først og deretter verdien skriven; ein ny kontroll på søvnkanten vil ikkje misse element som er i ferd med å bli publiserte. Etter at `try_pop` har henta ut, køyrer `fetch_sub(1, AcqRel)`; når ein treffer eit element som har fått plass men enno ikkje er publisert, trekkjer han seg tilbake i staden for å spinne, og `trim_spare` kan levere tilbake reserveblokker. Produsentar skriv gjennom `MpscPush<'_, T>`, medan innboksen sjølv held seg `!Sync`, slik at éin-konsument-vilkåret held.
- Søvnkantvekking: `CoreWakeGate<R>` samordnar dei to sidene gjennom fire tilstandar: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` og `CORE_NOTIFIED`; tilstandsmaskinen brukar `hio_queue::SleepGate` på nytt og utgjer saman med utføraren og andre hio-komponentar den same Dekker-kanten. Produsenten publiserer meldinga først, køyrer `light_barrier` og les deretter statusen; berre den smale kanten `CORE_SLEEPING -> CORE_PENDING` kallar `RemoteWake` inn i kjernen, og først etter at bakenden godtek, blir `CORE_NOTIFIED` sett. Produsentar som treffer eit krav under veg mot `CORE_PENDING`, ventar på at dette kravet skal falle på plass, og handsamar ikkje eit krav som er sett fram men aldri levert, som varsla; dersom vekkinga feilar, blir kanten ført tilbake til `CORE_SLEEPING`, og neste produsent (eller eit nytt forsøk frå kallaren) startar vekkinga på nytt. Konsumenten `prepare_sleep` går først inn i søvntilstanden (operasjonen tek med seg tømming av skrivebufferen for heile prosessen), kontrollerer deretter køen på nytt og får berre suspendere når det verkeleg ikkje finst arbeid; når suspenderinga kjem tilbake, blir `finish_sleep` kalla. `WakeMatrix<R>` held éin eigen cachelinjejustert port per kjerne; han kan opprettast med eigen tilstand via `new`, eller dela utførarens `CoreState` via `new_with_state`.
- Fjernkøyring av `!Send`-future-ar: `SpawnClient::spawn_on` har vilkåra `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`; lukkingsmiljøet og utdata må kunne kryssa trådgrenser, medan future-en som lukkinga byggjer inne i målkjernen, kan vere `!Send` og halde `Rc`, `Cell` eller `RefCell`. Målkjernen køyrer lukkinga etter at tråden har gått inn i `CoreContext`, og planlegg future-en med `try_spawn_local`; panic blir fanga og gjort om til `MeshError::TaskPanicked`. Resultatet kjem tilbake gjennom `RemoteJoinHandle<T>`, eit handtak som byggjer på den låsefrie éinverdi-kanalen `hio_queue::Oneshot`; målkjernen publiserer resultatet utan låsing, og det kan ventast på i opphavskjernen, i ein tredje kjerne eller i ein ekstern utførar; å kaste handtaket opphevar berre ventinga og avbryt ikkje oppgåva.
- Symmetrisk shard-container: `Sharded<T>` byggjer éin `!Send`-tenesteinstans per kjerne på ein eigen tråd; `invoke_on` / `invoke_on_all` / `map_reduce` kallar på tvers av kjernar og samlar resultata, medan `stop` tømmer oppgåvene først og hentar deretter inn kvar og éin. `invoke_on` sender berre éi vekking: etter at oppgåva er sett i kø, markerer den eigen rotvekkjar til sharden mål-future-en og vekkjer løkka samstundes; shard-løkka og stoppsignalet deler same låsefrie vekkjespor, og når ein gammal vekkjar blir bytt ut, blir berre den gamle boksen hengd på pensjonslista og frigjord når sporet blir destruert. `start_with_arg` tek imot argument per kjerne; `start_with_enter` installerer, etter at drivaren er bygd, ei inngangsvakt som varer så lenge arbeidstråden lever, fram til avslutning, og dekkjer `init` og alle kall; `start_with_enter_tick` lèt shard-utføraren bruke tidsmåleaksen til kallaren sin køyretid.
- Sokkelfordeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastset talet på kjernar, ringkapasiteten, vekkematrisa og valstrategien; `split` gjev éin `SockCorePort` per kjerne, ein delt `Arc<CoreLoadTable>` og ein delt `Arc<WakeMatrix<R>>`. `CoreLoadTable` har éin cachelinjejustert `AtomicU32` per kjerne; `SelectPolicy::PowerOfTwo` gjer berre to relaxerte lesingar og vel mål i konstant tid, `RoundRobin` brukar ein portsprivat peikar, og `LeastLoaded` skannar lineært; tilfeldskjelda er `fastrand::Rng` med frø gitt av kallaren. Kvar fordeling byrjar med at `OwnedConnGuard::acquire` legg beslag på lastsporet til målet; ved full ring, avbryting eller lukking blir det automatisk rulla tilbake saman med konvolutten når han blir destruert. Målkjernen får `AdoptedSock<S>` gjennom `try_recv_from` eller `drain_inbox`; lastteljinga held seg medan sokkelen lever, og når vakt blir sleppt, blir teljinga for denne kjernen redusert med éin og går til null når det ikkje finst andre tilkoplingar.

## Filoppsett

- `src/lib.rs`: Modullag, crate-rot-omeksporteringar, crate-nivå dokumentasjon og globale lint-restriksjonar.
- `src/error.rs`: Dei ulike feilgrenene til `MeshError` og `Result<T>`-aliaset.
- `src/spsc.rs`: `MeshSpscMatrix` og kjerneendepunkt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og produsenthandtak `MpscPush`.
- `src/wake.rs`: Firetilstandskanten `CoreWakeGate` og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` bygd på `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>`, symmetrisk shard-container, tofaseoppstart og livssyklusen til inngangsvakta.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Full demonstrasjon av fjernutføring av `!Send`-futurar og per-kjerne sokkfordeling.

## Bruk og grensesnitt

Følgjande fullt køyrbare døme samsvarar med `examples/spawn_dispatch.rs`:

```rust
//! Køyrer `!Send`-future-ar på arbeidskjernar og fordeler soklar mellom kjernane i mesh.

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

/// Arbeidskjernen som tek imot fjernoppstarta arbeid.
const SPAWN_CORE: usize = 0;

/// Talet på soklar som blir overletne til fordelaren.
const CONN_CNT: usize = 16;

/// Talet på kjernar som fordelaren dekkjer.
const CORE_CNT: usize = 3;

/// Ringkapasitet: kvar distribuert sokkel får plass, og det blir ikkje rulla tilbake ved full kø.
const RING_CAP: usize = CONN_CNT;

/// Budsjett for jobbar og oppgåver som arbeidstråden handsamar per runde.
const BUDGET: usize = 32;

/// Simulert lineær sokkel: ikkje `Copy`, og blir difor flytta som ein verkeleg deskriptor ved fordeling.
struct MockUnboundSock {
  /// Unik identifikator som står i staden for ein fildeskriptor.
  fd_id: usize,
}

/// Deterministisk motpartadresse utleidd frå sokkelidentifikatoren.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vekkjehandtak som er støtta av ein kanal utan grense.
///
/// Vekkingar som blir sende mellom søvngjenkontroll og suspendering, blir liggande i køen, slik at
/// arbeidstråden ikkje blokkerer på varslingar som allereie har skjedd.
#[derive(Clone)]
struct ParkWake {
  /// Vekkjer ein arbeidstråd som er suspendert.
  tx: Sender<()>,
}

impl ParkWake {
  /// Opprettar mottakarsida og det tilhøyrande handtaket som arbeidstråden held.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Opprettar eit handtak for kjernar som aldri blir suspenderte.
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

/// Lokal oppgåvevekkjar som løyser opp ei ventande tråd frå suspendering.
struct ThreadWake {
  /// Tråd som er blokkert i `block_on`.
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

/// Driv `fut` på kallartråden til han er ferdig.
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

/// Tømmer oppstarta jobbar og lokale oppgåver for éin kjerne, til `stop` blir sett.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` køyrer først jobbar i kø, deretter under full barriere i søvnporten
    // kontrollerer han innboksen og den lokale køen på nytt, og først då kan han suspenderast.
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

/// Køyrer ein `!Send`-future på `SPAWN_CORE` og ventar på resultatet.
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
    // To lokale `Rc<Cell>`-variablar gjer denne future-en `!Send`; begge blir berre
    // oppretta og bruka på arbeidskjernen, aldri på kallartråden.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Frigjer den suspenderte arbeidstråden slik at løkka hans kan sjå stoppflagget.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Fordeler simulerte soklar med kvadratisk tilfeldig val og kontrollerer at lasta blir frigjord.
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

  // Kjerne 0 er mottakaren: kvar sokkel blir vald med kvadratisk tilfeldig
  // strategi og flytt gjennom den retta ringen til målkjernen.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Kvar port tømmer soklar som er sende til eigen kjerne.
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

  // Å kaste dei mottekne soklane frigjer alle vakter og nullstiller lasttabellen.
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

## Bakgrunn i designet

Kommunikasjon på tvers av kjernar kan gjerast på to vanlege måtar: dele ein global kø, eller opprette ein eigen kanal for kvart kjernepar. Ein delt kø krev global synkronisering, og jo fleire kjernar ein har, jo hardare blir konkurransen; eigne kanalar avgrensar konkurransen til eitt kjernepar, men minnet til spora i `core_cnt²` ringar kan bli langt større enn den faktiske kommunikasjonsmengda. `hio_mesh` bevarar den låsefrie eigenskapen til eigne kanalar, men utset tildelinga av spor til første skriving: den faste kostnaden er berre `core_cnt²` ringhovud og `core_cnt` vekkjeportar, medan den faktiske kostnaden veks med talet på aktive retta par. Ledige kjernepar blir ikkje tildelte spor og skaper ingen konkurranse på cachelinjer.

Utforminga av søvnkanten tek omsyn til at kostnadene på dei to sidene er asymmetriske. Produsenten utfører berre éin `light_barrier` og éin statuslesing per melding; mål som er `CORE_RUNNING` eller `CORE_NOTIFIED`, utløyser ingen systemkall. Konsumenten utfører berre éin `heavy_barrier` kvar gong han blir suspendert, og tettar vindauga for tapte vekkingar med ein ny køkontroll etter at han har gått inn i søvntilstanden. Berre produsentar som krev overgangen frå `CORE_SLEEPING` til `CORE_PENDING`, kallar bakendens vekking; først når bakenden godtek, blir `CORE_NOTIFIED` publisert. Ved feil går ein tilbake til `CORE_SLEEPING`, og varsel frå seinare produsentar startar denne vekkinga på nytt. Produsentar som treffer eit krav under veg mot `CORE_PENDING`, ventar til kravet er avgjort før dei avgjer, og difor kan ein ikkje få ein kant der «kravt, men aldri levert» blir handsama som varsla. Portane er kvar for seg fylte ut til cachelinjelengd per kjerne, slik at eit varsel frå ein produsent ikkje gjer søvntilstanden til ein nabokjerne ugyldig.

Sokkplasering brukar kvadratisk tilfeldig val: kvar gong les ein berre to kjernar sine slappe tal og vel den letteste; ingen global lås, ingen atomar snapshots over alle kjernar. `CoreLoadTable` si teller er kvar for seg, valresultatet er berre ein plasseringshint, ikkje ein samordningspunkt; eigentleg korrektheit sikrast av `OwnedConnGuard`, full ring, avbrott og stengje tilbakefører nøyaktig éin opning ved konvolutt-deskonstruksjon. Selektor-tilstanden heldst i kjernen med porten, `PowerOfTwo` og `RoundRobin` er konstant tid, `LeastLoaded` er lineær skanning.
