# hio_mesh

Die tuis-kern-kommunikasielaag van hio se runtime, gerig op gedeelde-geheue-multikern- en draad-gebondelde runtymes. Dit onderhou 'n gerigte enkel-produkter-enkel-verbruiker-kanaal per kernpaar, 'n inkasser per kern waar eksterne produsente concurrently kan skryf, en gebruik slaap-rande om tuis-kern-ontwakings te koördineer.

Drie onderstelsels word bo die kanale en inkassers verskaf: `SockDispatcher` versprei ongebonden sokkels vanaf die luisterkant volgens las oor die kerne; `SpawnHub` vestig inkassers per kern en skei hulle in werker en kliënt, `SpawnClient::spawn_on` lewer 'n `!Send`-toekoms af op 'n aangedui kern; `Sharded<T>` hou 'n `!Send`-dienstoewyse in op 'n gedediseerde draad per kern en bied 'n tuis-kern-aanroep-intrapunt. Hierdie paaie dra slegs eienaarskap oor en deel nie taak-toestand nie.

## Kernkenmerke

- Versuimlingsgedeelde gerigte SPSC-matriks: `MeshSpscMatrix::new(core_cnt, ring_cap)` toeken slegs `core_cnt²` `CachePad<LazySpscRing<T>>`-koppe; die sleuteltegels word slegs by die eerste skrywing toegewen. Gerigte pare wat nie kommunikeer nie en ongebruikte diagonalë beslaan geen sleuteltelem geheue nie. `CachePad` word op x86_64 en aarch64 in 128-byt lynge uitgelyn, sodat aangrensende gerigte pare nie om gheugte-lyne veg nie. Die matriks is `!Sync`; `split` skeur per kern 'n unieke `CoreEndpoint` uit; die eindpunte is `Send` maar `!Sync`, wat verseker dat elke ring slegs een produksieur-draad en een konsumpsieur-draad het.
- Gesegmenteerde, onboks MPSC-inkasser: `MpscInbox<T>` stoor waardes direk as `hio_queue::MpscSeg<T>`, allokeer nie voor die eerste inskrywing nie, hergebruik stabiele verkeer in 64-slot-blokke met twee spare-blokke, en boks nie meer per boodskap nie. Inskrywing doen eers `pending_cnt.fetch_add(1, Release)` en skryf dan die waarde; die herondersoek by die slaap-rand mis nie 'n element wat tans gepubliseer word nie; `try_pop` trek uit en doen dan `fetch_sub(1, AcqRel)`, terughalaas by 'n geplaasde maar ongepubliseerde element in plaas van besig-wag, en `trim_spare` kan spare-blokke teruggee. Produsente skryf via `MpscPush<'_, T>`; die inkasser self bly `!Sync`, en die enkel-verbruiker-beperking bly geldig.
- Slaap-rand-ontwekking: `CoreWakeGate<R>` koördineer beide kante met vier toestande – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; die toestandsmasjien hergebruik `hio_queue::SleepGate` en sluit dieselfde Dekker-rand toe as die uitvoerder en ander hio-komponente. Die produsent publiseer eers die boodskap, voer dan `light_barrier` uit en lees die toestand; slegs die smale `CORE_SLEEPING -> CORE_PENDING`-rand roep `RemoteWake` aan om in die kern te gaan, en die backend stel `CORE_NOTIFIED` slegs na aanvaarding. 'n Produsent wat in `CORE_PENDING` bots, wag tot dié aanvaarding besluit, en beskou nie 'n onbeheerde aanvaarding as kennisgegee nie; mislukte ontwekking stuur die rand terug na `CORE_SLEEPING`, en die volgende produsent (of die aanroeper se herversoek) begin die ontwekking weer. Die verbruiker `prepare_sleep` gaan eers in slaapplek (hierdie operasie verfris outomaties die skryfbuffer oor die hele prosess), dan heronderzoek hy die ry; slegs as werklik geen werk daar is nie, word opskorting toegelaat; na terugkeer van die opskorting word `finish_sleep` geroep. `WakeMatrix<R>` bewaar per kern 'n onafhanklike, cache-lyn-gealigneerde poort; 'n onafhanklike toestand kan met `new` geskep word, of `new_with_state` kan die uitvoerder se `CoreState` deel.
- Afstand-uitvoering van 'n `!Send`-toekoms: die beperkings op `SpawnClient::spawn_on` is `F: AsyncFnOnce() -> T + Send + 'static` en `T: Send + 'static`; die sluitingsomgewing en uitvoer moet oor draade dra, terwyl die toekoms wat die sluiting binne die teikenkern bou wel `!Send` kan wees en `Rc`, `Cell`, `RefCell` kan hou. Die teikenkern voer die sluiting uit nadat die draad in `CoreContext` getree is, en skeduleer die toekoms met `try_spawn_local`; 'n paniek word gevang en omgeskakel na `MeshError::TaskPanicked`. Die resultaat word via `RemoteJoinHandle<T>` teruggegee; hierdie handvat is gebaseer op `hio_queue::Oneshot` se slotlose enkel-waarde-kanaal, die teikenkern publiseer die resultaat sonder 'n slot, en dit kan gewag word op die oorspronklike kern, 'n derde kern of 'n eksterne uitvoerder; om die handvat te gooi ontbind slegs die wag en kanselleer nie die taak nie.
- Simmetriese gefragmenteerde houer: `Sharded<T>` bou per kern 'n `!Send`-dienstoewyse in op 'n gedediseerde draad; `invoke_on` / `invoke_on_all` / `map_reduce` doen tuis-kern-aanroepe en versamel resultate; `stop` dreineer eers take en herwin dan een-vir-een. `invoke_on` stuur slegs een ontwekking: nadat die taak in die ry geplaas is, merk die fragment se eie wortel-ontwekker die teiken-Toekoms en wek die lus op; die fragment-lus en die stop-signaal deel dieselfde slotlose ontwekkingsluis, en by die verwisseling van die ou ontwekker word slegs die ou boks op die aftrede-lys gekoppel, totdat die luis gedekonstrueer word en dan vrygestel word. `start_with_arg` ontvang per-kern argumente; `start_with_enter` installeer na die drywer se opbou 'n instaptewag wat saam met die werkdraad tot uittrede lewenskend, en bedek `init` en alle aanroepe; `start_with_enter_tick` laat die fragment-uitvoerder die aanroeper se runtime se tydklepkasie aanhou.
- Sokkel-verseering: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` vas die aantal kerne, ring-kapasiteit, ontwekkingsmatriks en keusiestrategie; `split` verskaf per kern 'n `SockCorePort`, 'n gedeelde `Arc<CoreLoadTable>` en 'n gedeelde `Arc<WakeMatrix<R>>`. `CoreLoadTable` bied per kern 'n cache-lyn-gealigneerde `AtomicU32`; `SelectPolicy::PowerOfTwo` doen slegs twee ontspanne lees en kies 'n teiken in konstante tyd, `RoundRobin` gebruik 'n poort-private kursor, `LeastLoaded` doen 'n lineêre deursoek; die toevalsbron is `fastrand::Rng`, met 'n saad wat die aanroeper verskaf. Elke verseering word eers deur `OwnedConnGuard::acquire` se teiken-lasluis beslag gelê; by 'n vol ring, kansellering of sluit word dit outomaties teruggetrek saam met die houers se dekonstruksie. Die teikenkern verkry 'n `AdoptedSock<S>` via `try_recv_from` of `drain_inbox`; die las-telling bly gedurende die sokkel se lewe, die wagter verlaag die teller vir daardie kern na vrylating, en dit gaan na nul as geen ander verbindings bestaan nie.

## Lêer-uitleg

- `src/lib.rs`: moduleverklarings, crate-wortel-heruitvoere, crate-vlak-dokumentasie en globale lint-beperkings.
- `src/error.rs`: `MeshError` se verskeie misluk-aksies en die `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` en die per-kern eindpunt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` en die produksieur-handvat `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` se vier-toestand-rand en `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` en die op `hio_queue::Oneshot` gebaseerde `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` simmetriese gefragmenteerde houer, tweefasie-opstart en instaptewag-lewensiklus.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` en `SelectPolicy`.
- `examples/spawn_dispatch.rs`: volledige demonstrasie van verre-uitvoering van `!Send`-toekoms en per-kern sokkelverdeling.

## Gebruik en interfasie

Die volgende volledig loopbare voorbeeld het ooreen met `examples/spawn_dispatch.rs`:

```rust
//! Voer 'n `!Send`-toekoms op 'n werkkern uit en versprei sokkels tussen die mesh se kerne.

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

/// Ontvang 'n afstand-afgeleide werkkern.
const SPAWN_CORE: usize = 0;

/// Aantal sokkels wat aan die verseerder oorgedra word.
const CONN_CNT: usize = 16;

/// Aantal kerne wat deur die verseerder gedek word.
const CORE_CNT: usize = 3;

/// Ring-kapasiteit: elke verseerde sokkel kan akkomodeer word sonder dat 'n volle ry teruggaan.
const RING_CAP: usize = CONN_CNT;

/// Begroting van werk en take wat die werkdraad per rondte verwerk.
const BUDGET: usize = 32;

/// Simulasie van 'n lineêre sokkel: nie `Copy` nie, dus word dit by verseering soos 'n werklike deskriptor verplaas.
struct MockUnboundSock {
  /// 'n Unieke identifikator ter vervanging van 'n lêerdeskriptor.
  fd_id: usize,
}

/// Deterministiese teikendomrei wat uit die sokkel-identifikator afgelei word.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 'n Ontwekkingshandvat wat deur 'n onbegrensde kanaal ondersteun word.
///
/// Ontwakings wat tussen die slaap-herondersoek en die opskorting uitgestuur word, bly in die ry, dus
/// die werkdraad sal nie op 'n reeds plaasgevonde kennisgewing blokkeer nie.
#[derive(Clone)]
struct ParkWake {
  /// Wek 'n opgeskortte werkdraad op.
  tx: Sender<()>,
}

impl ParkWake {
  /// Skep die ontvangkant wat die werkdraad hou en die ooreenkomsende handvat.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Skep 'n handvat vir 'n kern wat nooit opskort nie.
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

/// Lokale taak-ontwekker wat die wag van 'n opgeskortte draad ontbind.
struct ThreadWake {
  /// 'n Draad wat op `block_on` geblokkeer is.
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

/// Dryf `fut` op die aanroeper-draad voort totdat dit voltooi is.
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

/// Dreineer afgeleide werk en lokale take vir 'n enkele kern totdat `stop` gevestig is.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` voer eers die wagtake uit, dan onder die slaappoort se volle sper
    // heronderzoek dit die inkasser en die lokale ry, en eers dan word opskorting toegelaat.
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

/// Voer 'n `!Send`-toekoms op `SPAWN_CORE` uit en wag vir die resultaat.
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
    // Twee `Rc<Cell>`-lokale veranderlikes maak hierdie toekoms `!Send`; beide word slegs
    // op die werkkern geskep en gebruik, nooit op die aanroeper-draad nie.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Vrylaai die opgeskortte werkdraad sodat sy lus die stop-vlag kan waarnem.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Verseer gesimuleerde sokkels met kwadratiese toevalskeiding en kontroleer las-vrylating.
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

  // Kern 0 dien as akkopter: elke sokkel word deur kwadratiese toeval
  // strategie gekies en via die teikenkern se gerigte ring verplaas.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Elke poort dreineer die sokkels wat na sy eie kern bestemming is.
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

  // Gooi die aangename sokkels weg om alle wagters te vrylaai en die las-tabel na nul te stel.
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

## Ontwerp-agtergrond

Tuis-kern-kommunikasie het twee algemene benaderings: 'n globale ry deel, of onafhanklike kanale vir elke kernpaar opstel. 'n Gedeelde ry vereis globale sinkronisasie – hoe meer kerne, hoe swaarder die stryd; onafhanklike kanale beperk die stryd tot 'n kernpaar, maar die slot-geheue vir `core_cnt²` ringe kan ver bo die werklike kommunikasievolume uitloop. `hio_mesh` bewaar die slotlose aard van onafhanklike kanale en stel slot-toewysing uit tot die eerste skryf: die vaste koste is slegs `core_cnt²` ringkoppe en `core_cnt` ontwekkingspoorte; die werklike koste groei saam met aktiewe gerigte pare. Vrye kernpare wys nie slotte toe nie en veroorsaak ook nie cache-lyn-stryd nie.

Die ontwerp van die slaap-rand is gerig op koste-asimmetrie tussen die twee kante. Die produsent voer per boodskap slegs een `light_barrier` en een toestand-lees uit; 'n teiken in `CORE_RUNNING` of `CORE_NOTIFIED` aktiveer nie 'n stelselaanroep nie; die verbruiker voer per opskorting slegs een `heavy_barrier` uit en gebruik die ry-herondersoek na inslaap om die venster vir verlore ontwakings te sluit. Slegs 'n produsent wat van `CORE_SLEEPING` na `CORE_PENDING` aanvaar, roep die backend-ontwekking aan; `CORE_NOTIFIED` word slegs na backend-aanvaarding gepubliseer; by mislukking word dit teruggestuur na `CORE_SLEEPING`, en latere produsente se kennisgewings begin die ontwekking weer. 'n Produsent wat in 'n in-vlug `CORE_PENDING`-aanvaarding bots, wag tot dit besluit voordat hy beslis, sodat 'n "aangevaar maar nooit gelever nie"-rand nie as kennisgegee beskou word nie. Die poorte vul cache-lyns per kern onafhanklik; een produsent se kennisgewing maak nie 'n buurlig-kern se slaaptostoestand ongeldig nie.

Sokkel-plasing gebruik 'n sekondêre ewekansige keuse: elke keer word slegs twee kerne se ontspanne tellers gelees en die ligter een gekies; geen globale sleutel word benodig nie, en ook geen atomaire momentopname van alle kerne nie. `CoreLoadTable` se tellers is elkeen onafhanklik; die keuse-uitslag is slegs 'n plaasingswenk en nie 'n sinkronisasiepunt nie; werklike korrektheid word deur `OwnedConnGuard` verseker, en ringvol, kansellasie en sluiting rol presies een besetting terug by die konvul se ontbinding. Die selektor se toestand bly saam met die poort op die plaaslike kern; `PowerOfTwo` en `RoundRobin` is konstante tyd, `LeastLoaded` is 'n lineêre deursoek.
