# hio_mesh

hio-rettidets mellomkjerne-kommunikasjonslag, rettet mot delt minne fler-kjerne og trådbundne rettider. Det vedlikeholder en rettet ensprodusent-enskonsument-kanal for hvert kjernepar, vedlikeholder en innboks for hver kjerne der eksterne produsenter kan skrive samtidighet, og koordinerer mellomkjerne-vekking med søvnkanter.

Tilbyr tre delsystemer over kanalene og innboksene: `SockDispatcher` fordeler ubundne sokkeler mottatt på lyttesiden til kjernene etter last; `SpawnHub` etablerer innbokser per kjerne og deler dem i worker og client, `SpawnClient::spawn_on` leverer en `!Send`-fremtidig til en spesifikk kjerne for eksekvering; `Sharded<T>` holder en `!Send`-tjenesteinstans i en dedikert tråd for hver kjerne og tilbyr et inngangspunkt for mellomkjerne-kall. Alle disse stiene overfører kun eierskap og deler ikke oppgavetilstand.

## Kjernefunksjoner

- Utsatt tildeling av rettet SPSC-matrise: `MeshSpscMatrix::new(core_cnt, ring_cap)` tildeler bare `core_cnt²` stikkord av type `CachePad<LazySpscRing<T>>`, mens plassen for innholdslisten først tildelles ved første skriving. Rettede par som ikke kommuniserer og ubrukte diagonalpunkter okkuperer ikke innholdsplasser. `CachePad` er 128 bytes justert på x86_64 og aarch64, slik at naborettede par ikke konkurrerer om cachelinjer. Matrisen er `!Sync`, og `split` kutter ut en unik `CoreEndpoint` per kjerne; endepunktet er `Send` men `!Sync`, noe som garanterer at hver ring bare har én produsenttråd og én forbrukertråd.
- Segmentert, boksfri MPSC-innboks: `MpscInbox<T>` lagrer verdier direkte i `hio_queue::MpscSeg<T>`, tildeler ikke før første innsending, gjenbruker 64-slokk-blokker for stabil sikt og holder to reserveblokker, og stopper med å bokse hver melding. Innsending utfører først `pending_cnt.fetch_add(1, Release)` og skriver deretter verdien, slik at søvnkantens gjenundersøkelse overser ikke elementer som publiseres; `try_pop` trekker ut og utfører deretter `fetch_sub(1, AcqRel)`, ved å finne et opptatt men upublisert element utføres avtrekk i stedet for spinning, og `trim_spare` kan returnere reserveblokker. Produsenten skriver via `MpscPush<'_, T>`, innboksen selv forblir `!Sync`, og enskonsument-begrensningen holder.
- Søvnkantvekking: `CoreWakeGate<R>` koordinerer begge sider med fire tilstander: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; tilstandsautomatet gjenbruker `hio_queue::SleepGate` og lukker den samme Dekker-kanten som eksekvereren og andre hio-komponenter. Produsenten publiserer først meldingen, utfører `light_barrier` og leser deretter tilstanden; bare den smale kanten `CORE_SLEEPING -> CORE_PENDING` utløser `RemoteWake` inn i kjernet, og backend settes `CORE_NOTIFIED` etter godtagelse. Produsenter som treffes på `CORE_PENDING` venter på at anerkjennelsen faller og behandler ikke en uutlevert anerkjennelse som varslet; ved mislykket vekking tilbakestilles kanten til `CORE_SLEEPING`, og neste produsent (eller kallerens gjentagelse) initierer vekking på nytt. Forbrukeren `prepare_sleep` går først inn i sovnetilstand (operasjonen inneholder en full prosess-skrivbuffer-utsmykket) og gjenundersøker deretter køen, suspensjon tillates kun når det virkelig ikke finnes arbeid; etter at suspensjonen returnerer, kaller man `finish_sleep`. `WakeMatrix<R>` lagrer en uavhengig cache-line-justert gate per kjerne, kan etableres uavhengig med `new`, eller dele eksekvererens `CoreState` med `new_with_state`.
- Fjern-eksekvering av `!Send`-fremtidig: begrensningen for `SpawnClient::spawn_on` er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`; lukkeomgivelsen og output må krysse tråder, men fremtidig opprettet i mål-kjernen kan være `!Send` og inneholde `Rc`, `Cell`, `RefCell`. Mål-kjernen eksekverer lukken etter at tråden går inn i `CoreContext` og skedulerer fremtidig med `try_spawn_local`; panik fanges og konverteres til `MeshError::TaskPanicked`. Resultatet returneres via `RemoteJoinHandle<T>`, som bygger på `hio_queue::Oneshot` låsfri en-verdi-kanal; mål-kjernen publiserer resultatet uten lås, og kan ventes i opprinnelig kjerne, en tredje kjerne eller eksterne eksekverer; å kaste håndtaket frigjør ventingen men kansellerer ikke oppgaven.
- Symmetrisk splittet beholder: `Sharded<T>` oppretter en `!Send`-tjenesteinstans i en dedikert tråd for hver kjerne; `invoke_on` / `invoke_on_all` / `map_reduce` utfører mellomkjerne-kall og samler resultater; `stop` tømmer oppgaver først og rydder deretter en etter en. `invoke_on` sender vekking kun én gang: etter at oppgaven er innsendt markerer splittets egen rotvekker mål-Future og vekker loopen samtidig; splitteloopen og stoppsignalet deler den samme låsfrie vekkesporet, ved å bytte ut gammel vekker henges den gamle boksen på pensjonert kjede og frigjøres først når sporet destrueres. `start_with_arg` mottar per-kjerne argumenter; `start_with_enter` installerer en inngangsverge som lever med arbeidstråden til utgang etter at driveren er etablert, dekkende `init` og alle kall; `start_with_enter_tick` lar splitteeksekvereren overta kallerens rettids timer-tak.
- Sokkelfordeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikser antall kjerner, ringkapasitet, vekkematriks og valgte strategi; `split` gir én `SockCorePort` per kjerne, delt `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` har én cache-line-justert `AtomicU32` per kjerne; `SelectPolicy::PowerOfTwo` utfører bare to slappe lesninger og velger mål i konstant tid; `RoundRobin` bruker port-private peker; `LeastLoaded` søker lineært; tilfells kilden er `fastrand::Rng` med frø gitt av kalleren. Hver fordeling begynner med at `OwnedConnGuard::acquire` opptar mål-belastningsspor; ved full ring, kansellering eller lukking tilbakestilles automatisk ved at konvolutten destrueres. Mål-kjernen mottar `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`; lastetelleren holdes ved liv mens sokkelen er aktiv, når vakter frigjøres dekres telleren for kjernen, til null hvis ingen andre tilkoblinger.

## Filoppsett

- `src/lib.rs`: modullerkåring, rot-omutgivelse for crate, crate-dokumentasjon og globale lint-begrensninger.
- `src/error.rs`: de ulike feilgrenene i `MeshError` og `Result<T>`-aliaset.
- `src/spsc.rs`: `MeshSpscMatrix` og per-kjerne-endepunktet `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og produsenthandelen `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` fire-tilstands kanter og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` basert på `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` symmetrisk splittet beholder, to-fase-oppstart og inngangsverge levetid.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: komplett demonstrasjon av fjernutføring av `!Send`-futures og per-kjerne sokkeldistribusjon.

## Bruk og grensesnitt

Følgende komplette kjørbar eksempel tilsvarer `examples/spawn_dispatch.rs`:

```rust
//! Kjør `!Send`-fremtidig på arbeidskjerne, og fordel sokkeler mellom kjernene i mesh.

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

/// Motta fjernavledt arbeidskjerne.
const SPAWN_CORE: usize = 0;

/// Antall sokkeler levert til fordelingstjenesten.
const CONN_CNT: usize = 16;

/// Antall kjerner fordelingstjenesten dekker.
const CORE_CNT: usize = 3;

/// Ringkapasitet: hver fordelte sokkel kan rommes uten at køen fyller opp og tilbakestiller.
const RING_CAP: usize = CONN_CNT;

/// Budsjett for jobber og oppgaver pr. runde for arbeidstråden.
const BUDGET: usize = 32;

/// Simulert lineær sokkel: ikke `Copy`, så fordeling flytter den som en ekte deskriptor.
struct MockUnboundSock {
  /// Entydig identifikasjon i stedet for fil-deskriptor.
  fd_id: usize,
}

/// Deterministisk motpartadresse avledet fra sokkelidentifikasjon.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vekkehåndtak støttet av ubegrenset kanal.
///
/// Vekking sendt mellom søvning gjenundersøkelse og suspensjon forblir i køen, så
/// arbeidstråden blokkerer ikke ved allerede skjedde varsler.
#[derive(Clone)]
struct ParkWake {
  /// Vekk en suspenderende arbeidstråd.
  tx: Sender<()>,
}

impl ParkWake {
  /// Opprett mottakeren som arbeidstråden holder, og tilhørende håndtak.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Opprett håndtak for kjerner som aldri suspenderer.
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

/// Løslat lokal oppgavevekker som frigjør ventende tråder fra suspensjon.
struct ThreadWake {
  /// Tråd blokkert i `block_on`.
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

/// Styr `fut` på kallertråden til fullførte.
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

/// Tøm avledte jobber og lokale oppgaver for én kjerne inntil `stop` er satt.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` kjører først innsendte jobber, deretter under søvnportes fullbarriere
    // gjenundersøker innboks og lokal kø før suspensjon tillates.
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

/// Kjør `!Send`-fremtidig på `SPAWN_CORE` og vent på resultat.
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
    // To `Rc<Cell>`-lokalvariable gjør at fremtidig blir `!Send`; begge
    // opprettes og brukes kun på arbeidskjernen, aldri på kallertråden.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Fri frigjør suspenderende arbeidstråd slik at loopen observerer stoppskjel.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Fordel simulerte sokkeler med kvadratisk tilfellsvalg, og sjekk lastfrigjøring.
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

  // Kjerne 0 fungerer som akseptør: hver sokkel velges med kvadratisk tilfellsstrategi
  // og flyttes via mål-kjernens rettede ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hver port tømmer sokkeler rettet mot sin egen kjerne.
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

  // Kaste aksepterte sokkler frigjør alle vakter, og lasttabellen nullstilles.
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

## Designbakgrunn

Mellomkjerne-kommunikasjon har to vanlige tilnærminger: dele én global kø, eller etablere uavhengige kanaler for hvert kjernepar. Felles kø krever global synkronisering, jo flere kjerner jo hardere konkurranse; uavhengige kanaler begrenser konkurranse til ett kjernepar, men `core_cnt²` ringsloker kan overstige faktisk kommunikasjonsvolum betydelig. `hio_mesh` beholder den låsfrie egenskapen til uavhengige kanaler, men utsetter sloktildeling til første skriving: fast kostnad er bare `core_cnt²` ringhodter og `core_cnt` vekkeport, faktisk kostnad vokser med aktive rettede par. Inaktive kjernepar tildeler verken sloker eller forårsaker cache-line-konkurranse.

Søvnkantdesignet er rettet mot asymmetrisk kostnad på begge sider. Produsenten utfører bare én `light_barrier` og én tilstandslasting pr. melding; mål i `CORE_RUNNING` eller `CORE_NOTIFIED` utløser ingen systemkall; forbrukeren utfører bare én `heavy_barrier` pr. suspensjon, og lukker mistet vekking-vindu med kø gjenundersøkelse etter inntreden i sovnetilstand. Bare produsenter som anerkjenner fra `CORE_SLEEPING` til `CORE_PENDING` kaller backend-vekking, og backend publiserer `CORE_NOTIFIED` etter godtagelse; ved feil tilbakestilles til `CORE_SLEEPING`, og neste produsents varsling initierer vekking på nytt. Produsenter som treffes på `CORE_PENDING` i pågang venter til anerkjennelsen faller før de bestemmer, slik at ingen kant «anerkjent men aldri levert» behandles som varslet. Porten fylles cache-line uavhengig per kjerne, slik at én produsents varsling ikke invaliderer nabokjernes sovnetilstand.

Sokkelplassering bruker tilfeldig valg på to steg: hver gang leser man bare to kjerneers slappe telling og velger den letteste, uten global lås eller atomar snapshot av alle kjerner. `CoreLoadTable`-tellerne er uavhengige per kjerne; valget er bare en plasseringshint, ikke et synkroniseringspunkt. Korrekt utøvelse sikres av `OwnedConnGuard`; full ring, avbryting og lukking tilbakemeldes nøyaktig én reservasjon ved konvoluttets destruksjon. Selectorens tilstand forblir på kjernen med porten; `PowerOfTwo` og `RoundRobin` er konstant tid, `LeastLoaded` er lineær scanning.
