# hio_mesh

Sloj međujedinične komunikacije hio runtimea, namijenjen runtimeu s dijeljenom memorijom i vezanjem niti na jezgre. Za svaki par jezgri održava usmjereni kanal s jednim proizvođačem i jednim potrošačem, za svaku jezgru održava sanduk u koji vanjski proizvođači mogu istovremeno upisivati, te koristi spaveći rub za koordinaciju međujediničnog buđenja.

Nad kanalima i sanducima oslanja tri podskupa: `SockDispatcher` raspoređuje nepovezane sokete primljene na poslužnoj strani po jezgrama prema opterećenju; `SpawnHub` po jezgri izgrađuje sanduke i razdvaja ih na worker i client, `SpawnClient::spawn_on` upućuje `!Send` future na navedenu jezgru za izvršenje; `Sharded<T>` za svaku jezgru na posvećenoj niti drži jednu `!Send` instancu servisa i pruža ulaznu točku za međujedinični poziv. Sve ove putanje samo prenoše vlasništvo, ne dijele stanje zadatka.

## Ključne značajke

- Lenjivo alocirana usmjerena SPSC matrica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alocira samo `core_cnt²` glava `CachePad<LazySpscRing<T>>`, a nizove slota alocira tek pri prvom zapisu. Neaktivni usmjereni parovi i neiskorišteni dijagonali ne zauzimaju memoriju slota. `CachePad` na x86_64 i aarch64 poravna je na 128 bajtova, pa susjedni usmjereni parovi ne natječu se za redove keša. Matrica je `!Sync`, a `split` izdvaja jedinstveni `CoreEndpoint` po jezgri; krajnje točke su `Send`, ali `!Sync`, čime se osigurava da svaki prsten ima točno jednu nit proizvođača i jednu nit potrošača.
- Segmentirani MPSC sanduk bez kutija: `MpscInbox<T>` vrijednosti sprema izravno u `hio_queue::MpscSeg<T>`, prije prvog upisa se ne alokira, stabilni promet ponovno koristi blokove po 64 slotova te zadržava dva rezervna bloka, više ne vrši pakiranje svake poruke. Pri upisu prvo `pending_cnt.fetch_add(1, Release)` pa upis vrijednosti; ponovna provjera spavećeg ruba neće propustiti element u tijeku objave; `try_pop` nakon izvlačenja vrši `fetch_sub(1, AcqRel)`, naletivši na zauzeti ali neobjavljeni element povlači se umjesto da prazno kruži, `trim_spare` omogućuje povrat rezervnih blokova. Proizvođač upisuje putem `MpscPush<'_, T>`, sam sanduk ostaje `!Sync`, ograničenje na jednog potrošača vrijedi.
- Spaveći rub buđenja: `CoreWakeGate<R>` koordinira obje strane s četiri stanja `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, automatski stanje ponovno koristi `hio_queue::SleepGate` i zatvara istu Dekker rubu zajedno s izvršiteljem i drugim hio komponentama. Proizvođač prvo objavi poruku, izvrši `light_barrier` pa pročita stanje; samo uski rub `CORE_SLEEPING -> CORE_PENDING` poziva `RemoteWake` u kernel, tek nakon prihoda pozadinskog sustava postavi `CORE_NOTIFIED`. Proizvođač koji naiđe na `CORE_PENDING` čeka da se taj prevzem utvrdi, ne tretira nedostavljeno preuzimanje kao obaviješteno; kod neuspjelog buđenja vraća rub u `CORE_SLEEPING`, sljedeći proizvođač (ili ponovni poziv pozivača) ponovno pokreće buđenje. Potrošač `prepare_sleep` prvo ulazi u spaveće stanje (ta operacija uključuje ispraznjenje pisane memorije za cijeli proces), zatim ponovno provjerava red, tek kada stvarno nema posla dopušta suspend; nakon povratka sa suspenda poziva `finish_sleep`. `WakeMatrix<R>` za svaku jezgru čuva jedno neovisno kash-linijom poravnano vrata, može se neovisno izgraditi s `new`, ili dijeliti s izvršiteljem `CoreState` putem `new_with_state`.
- Udaljeno izvršavanje `!Send` futurea: ograničenja `SpawnClient::spawn_on` su `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`, okruženja zatvaranja i izlaz moraju prelaziti niti, future koji zatvaranje gradi na ciljnoj jezgri može biti `!Send`, može držati `Rc`, `Cell`, `RefCell`. Ciljna jezgra izvršava zatvaranje nakon što nit uđe u `CoreContext` i raspoređuje future s `try_spawn_local`; panic se hvata i pretvara u `MeshError::TaskPanicked`. Rezultat se vraća putem `RemoteJoinHandle<T>`, ta ručka temelji se na `hio_queue::Oneshot` bez-zaključavanja kanalu za jednu vrijednost, ciljna jezgra objavljuje rezultat bez zaključavanja, može se čekati na izvornoj jezgri, trećoj jezgri ili vanjskom izvršitelju; odbacivanje ruke samo poništava čekanje, ne otkaže zadatak.
- Simetrični sharding kontejner: `Sharded<T>` za svaku jezgru na posvećenoj niti izgrađuje jednu `!Send` instancu servisa, `invoke_on` / `invoke_on_all` / `map_reduce` međujedinični poziv i zbroj rezultata, `stop` prvo isprazni zadatke pa pojedinačno oslobodi. `invoke_on` šalje samo jedno buđenje: nakon upisa u red, vlastiti korijen buđenja shardinga istovremeno označi ciljnu Future i probudi petlju; petlja shardinga i signal zaustavljanja dijele isti bez-zaključavanja slot za buđenje, zamjena starog buđenja staru kutiju samo stavi na listu umirovljenih, oslobađa se tek kad se slot poništi. `start_with_arg` prima parametre po jezgri, `start_with_enter` nakon izgradnje pokretača instalira čuvara ulaska koji traje s radnom niti do izlaza, pokriva `init` i sve pozive; `start_with_enter_tick` omogućuje izvršitelju shardinga da prati satne tikove pozivača.
- Distribucija soketa: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksira broj jezgri, kapacitet prstena, matriks buđenja i strategiju odabira, `split` daje po jezgri jedan `SockCorePort`, podijeljeni `Arc<CoreLoadTable>` i `Arc<WakeMatrix<R>>`. `CoreLoadTable` za svaku jezgru ima jednu kash-linijom poravnanu `AtomicU32`; `SelectPolicy::PowerOfTwo` radi samo dva opuštena čitanja i odabere cilj u konstantnom vremenu, `RoundRobin` koristi privatni pokazivač porta, `LeastLoaded` linearno skenira; izvor slučajnosti je `fastrand::Rng`, sjeme daje pozivač. Svaka distribucija prvo `OwnedConnGuard::acquire` zauzme ciljni slot opterećenja, kod punog prstena, poništavanja ili zatvaranja automatski se poništa uz poništavanje omotača. Ciljna jezgra putem `try_recv_from` ili `drain_inbox` dobije `AdoptedSock<S>`, tijekom života soketa opterećenje ostaje zabilježeno, oslobađanjem čuvara se broj te jezgre smanji za jedan, kada nema drugih veza padne na nulu.

## Raspored datoteka

- `src/lib.rs`: deklaracije modula, korijen crate-a ponovno izvoz, crate-dokumentacija i globalna lint ograničenja.
- `src/error.rs`: granice neuspjeha `MeshError`-a i pseudonim `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i po-jezgre krajnje točke `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i rukometnačka proizvođača `MpscPush`.
- `src/wake.rs`: spaveći rub s četiri stanja `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` i `RemoteJoinHandle` temeljen na `hio_queue::Oneshot`.
- `src/sharded.rs`: simetrični sharding kontejner `Sharded<T>`, dvofazni start i životni ciklus čuvara ulaska.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: potpuni demo udaljenog izvršavanja `!Send` future-a i distribucije soketa po jezgri.

## Korištenje i sučelje

Sljedeći potpuni pokretljiv primjer odgovara `examples/spawn_dispatch.rs`:

```rust
//! Pokretanje `!Send` futurea na radnoj jezgri i distribucija soketa između jezgri mesha.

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

/// Prima udaljeno izvedene radne jezgre.
const SPAWN_CORE: usize = 0;

/// Broj soketa predan distributericu.
const CONN_CNT: usize = 16;

/// Broj jezgri koje distributeric pokriva.
const CORE_CNT: usize = 3;

/// Kapacitet prstena: svaki distribuirani socket se može smjestiti, bez poništavanja zbog punog reda.
const RING_CAP: usize = CONN_CNT;

/// Budžet poslova i zadataka po ciklusu radne niti.
const BUDGET: usize = 32;

/// Simulirani linearni socket: nije `Copy`, pa se pri distribuciji seli kao pravi deskriptor.
struct MockUnboundSock {
  /// Jedinstveni identifikator umjesto deskriptora datoteke.
  fd_id: usize,
}

/// Deterministička adresa suprotnog kraja izvedena iz identifikatora soketa.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Ručka buđenja poduprijeti bezgraničnim redom.
///
/// Buđenje emitirano između ponovne provjere i suspenda spavanja ostaje u redu, pa
/// radna nit ne blokira na već zadanom obavijesti.
#[derive(Clone)]
struct ParkWake {
  /// Probuditi suspenziranu radnu nit.
  tx: Sender<()>,
}

impl ParkWake {
  /// Stvoriti primajuću stranu i odgovarajuću ručku koje radna nit drži.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Stvoriti ručku za jezgru koja se nikada ne suspendira.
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

/// Lokalni buđenje za oslobađanje suspenderane niti koja čeka zadatak.
struct ThreadWake {
  /// Nit blokirana u `block_on`.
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

/// Pokretati `fut` do kraja na pozivačkoj niti.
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

/// Za jednu jezgru isprazniti izvedene poslove i lokalne zadatke, dok `stop` ne bude postavljen.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` prvo izvrši uređene poslove, zatim pod punom preprekom spavećeg vrata
    // ponovno provjeri sanduk i lokalni red, tek tada dopušta suspend.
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

/// Pokreni `!Send` future na `SPAWN_CORE` i čekaj rezultat.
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
    // Dvije lokalne varijable `Rc<Cell>` čine taj future `!Send`; obje se
    // stvaraju i koriste isključivo na radnoj jezgri, nikad na pozivačkoj niti.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Osloboditi suspendiranu radnu nit, kako bi petlja primijetila signal zaustavljanja.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuirati simulirane sokete s PowerOfTwo slučajnim odabirom i provjeriti oslobađanje opterećenja.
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

  // Jezgra 0 služi kao primaocu: svaki socket se odabere
  // PowerOfTwo strategijom i pomakne se usmjerenim prstenom ciljane jezgre.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Svaki port isprazni sokete namijenjene svojoj jezgri.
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

  // Odbacivanje prihvaćenih soketa oslobađa sve čuvare i vraća tablicu opterećenja na nulu.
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

## Kontekst dizajna

Međujedinična komunikacija ima dva uobičajena pristupa: dijeljenje jedne globalne redice ili izgradnja neovisnih kanala za svaki par jezgri. Djeljeni red zahtijeva globalnu sinkronizaciju, što s više jezgri postaje sve opterećenije; neovisni kanali ograničavaju natjecanje na par jezgri, ali memorija slotova za `core_cnt²` prstenova može daleko premašiti stvarni promet. `hio_mesh` zadržava bez-zaključavanja prirodu neovisnih kanala, ali odgađa alokaciju slotova do prvog pisanja: fiksni troškovi su samo `core_cnt²` glava prstena i `core_cnt` vrata buđenja, stvarni trošak raste s aktivnim usmjerenim parovima. Neaktivni parovi jezgri ni ne alokaju slotove, ni ne stvaraju natjecanje kash-linija.

Dizajn spavećeg ruba projektiran je na asimetriju troškova na obje strane. Proizvođač za svaku poruku izvodi samo jedan `light_barrier` i jedno čitanje stanja, cilj `CORE_RUNNING` ili `CORE_NOTIFIED` ne pokreće pozive sustava; potrošač pri svakom suspendu izvodi samo jedan `heavy_barrier` i zatvara prozor izgubljene obavijesti ponovnom provjerom redice nakon ulaska u spaveće stanje. Samo proizvođač koji preuzima iz `CORE_SLEEPING` u `CORE_PENDING` poziva pozadinsko buđenje, tek nakon prihoda pozadinskog sustava objavi `CORE_NOTIFIED`; kod neuspjeha vrati se u `CORE_SLEEPING`, obavijest sljedećeg proizvođača ponovno pokreće to buđenje. Proizvođač koji naiđe na `CORE_PENDING` u tijeku preuzimanja čeka da se utvrdi prije odluke, pa ne postoji rub gdje se „preuzeto ali nikad dostavljeno" tretira kao obaviješteno. Vrata se po jezgri popunjavaju u neovisne kash-linije, obavijest jednog proizvođača ne poništava spaveće stanje susjednih jezgri.

Plasiranje soketa koristi kvadratni slučajan odabir: svaki put se očituju samo opušteni brojači dviju jezgri i bira lakša, bez globalne brave i bez atomske fotografske snimke svih jezgri. Brojači u `CoreLoadTable` su neovisni; rezultat odabira je samo smjernica za plasiranje, a ne točka sinkronizacije. Stvarnu točnost jamči `OwnedConnGuard` – prepunjeni prsten, opoziv i zatvaranje svi točno opozivaju jedno zauimanje pri raspadu omotnice. Stanje odabirača ostaje s portom na lokalnoj jezgri; `PowerOfTwo` i `RoundRobin` su konstantnog vremena, a `LeastLoaded` linijski pregled.
