# hio_mesh

Vrstva medzijadrovej komunikácie pre runtime hio, určená pre viacjadré systémy s súdelanou pamäťou a runtime viazané na vlákno. Pre každý pár jadier udržiava jeden smerovaný kanál s jediným producentom a jediným spotrebiteľom, pre každé jadro udržiava poštovú schránku, do ktorej môžu externí producenti zapisovať súbežne, a pomocou spacieho okraja koordinuje prebúdanie medzi jadzormi.

Na základe kanálov a poštových schránok poskytuje tri subsystemy: `SockDispatcher` rozdeľuje nepribadené sokety prijaté na strane naslúchania podľa záťaže na jednotlivé jadrá; `SpawnHub` pre každé jadro vytvára poštovú schránku a rozdeľuje ju na worker a client, `SpawnClient::spawn_on` odovzdá `!Send` future na vykonanie na stanovenom jadre; `Sharded<T>` pre každé jadro udržiava na vyhradeneom vlákne inštanciu `!Send` servisu a poskytuje vstupný bod pre medzijadrové volania. Tieto cesty prenášajú výhradne vlastníctvo, nesúdelujú stav úloh.

## Hlavné vlastnosti

- Lenivo alokovaná orientovaná SPSC matica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje len `core_cnt²` hlavičiek `CachePad<LazySpscRing<T>>`, pole slotov sa alokuje až pri prvom zapise. Nekomunikujúce orientované dvojice a nepoužívané diagonály nezaberajú pamäť pre sloty. `CachePad` je zarovnaný na 128 bajtov na x86_64 aj aarch64, susedné orientované dvojice sa navzájom nesúťažia o cache riadky. Matica je `!Sync`, `split` vykrájavia pre každé jadro jedinečný `CoreEndpoint`; konečný bod je `Send` ale `!Sync`, čo zaisťuje, že každý prsteň má práve jedno producentské a jedno spotrebiteľské vlákno.
- Segmentovaná MPSC poštová schránka bez boxovania: `MpscInbox<T>` ukladá hodnoty priamo do `hio_queue::MpscSeg<T>`, alokácia sa uskutoční až pri prvom zaradení, stabilný tok opäť používa bloky po 64 slotoch a udržiava dva záložné bloky, už sa každá správa neboxuje. Zaradenie najprv vykoná `pending_cnt.fetch_add(1, Release)`, potom zapíše hodnotu; opakovaná kontrola spacieho okraja nevynechá práve publikovaný prvok. `try_pop` po vybratí vykoná `fetch_sub(1, AcqRel)`, pri stretnutí s obsadeným, ale ešte nepublikovaným prvkom sa spomaľuje namiesto bežania v mieste; `trim_spare` môže vrátiť záložné bloky. Producent zapisuje cez `MpscPush<'_, T>`, samotná poštová schránka zostáva `!Sync`, obmedzenie jediného spotrebiteľa platí.
- Prebúdzanie spaciím okrajom: `CoreWakeGate<R>` koordinoval obidve strany pomocou štyroch stavov `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stavový automat rezuje `hio_queue::SleepGate` a uzatvára ten istý Dekkerov okraj s executorom a ostatnými hio komponentmi. Producent najprv publikuje správu, po vykonaní `light_barrier` prečíta stav; až tento úzky okraj `CORE_SLEEPING -> CORE_PENDING` vyvolá `RemoteWake` do jadra, nastavenie `CORE_NOTIFIED` sa stane až po prijatí od backendu. Producent, ktorý narazí na `CORE_PENDING`, čaká, kým toto uznanie nedojde do konca, nerezeguje na nedoručené uznanie ako na oznámené; pri zlyhaní prebúdzania sa okraj vráti do `CORE_SLEEPING`, ďalší producent (alebo opakované volanie) spustí prebudenie znova. Spotrebiteľ `prepare_sleep` najprv prejde do spacieho stavu (táto operácia zahŕňa odplach zapisovačského buffera celého procesu), potom opäť skontroluje radu, zavesenie je povolené len ak naozaj nie je práca; po návrate zo zavesenia sa volá `finish_sleep`. `WakeMatrix<R>` pre každé jadro udržiava nezávislú bránu zarovnanú na cache líniu, možno ju vytvoriť nezávisle cez `new`, alebo zdieľať `CoreState` executora cez `new_with_state`.
- Vzdialené vykonávanie `!Send` future: obmedzenie `SpawnClient::spawn_on` je `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; prostredie uzavretia a výstup musia prechádzať medzi vláknami, future konštruované uzavretím na cieľovom jadre môže byť `!Send` a môže držať `Rc`, `Cell`, `RefCell`. Cieľové jadro vykoná uzavretie po tom, ako vlákno vstúpi do `CoreContext`, a future sa naplánuje cez `try_spawn_local`; panic sa odchytí a prekonvertuje do `MeshError::TaskPanicked`. Výsledok sa vráti cez `RemoteJoinHandle<T>`, ktorý je založený na bezzámkovom kanáli pre jednu hodnotu `hio_queue::Oneshot`; cieľové jadro publikuje výsledok bez zámku, čakať sa dá na pôvodnom jadre, na treťom jadre alebo vo vonkajšom executori; znehodnotenie úchytu len ukončí čakanie, nezneplatní úlohu.
- Symetrický šikovný kontajner: `Sharded<T>` pre každé jadro na vyhradeneom vlákne konštruuje inštanciu `!Send` servisu, `invoke_on` / `invoke_on_all` / `map_reduce` volá medzi jadzormi a agreguje výsledky, `stop` najprv vyprázdni úlohy, potom postupne uvoľní. `invoke_on` odosla len jedno prebudenie: po zaradení úlohy do rady vlastný koreňový prebudzovač tohto šikovania súčasne označí cieľový Future a prebudí slučku; slučka šikovania a signál zastavenia zdieľajú ten istý bezzámkový prebudzovací slot, pri výmene starej brány sa stará krabička len zavesí na zoznam dôchodcov, uvoľní sa až po zničení slotu. `start_with_arg` prijíma parametre pre každé jadro, `start_with_enter` po založení drivera nainštaluje vstupnú stráž, ktorá prežíva s pracovným vlakom do ukončenia a pokrýva `init` aj všetky volania; `start_with_enter_tick` nechá šikovný executor pokračovať v používaní časovačových tickov runtime volajúcej strany.
- Distribúcia soketov: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixuje počet jadier, kapacitu kruhu, maticu prebúdzania a výberovú stratégiu, `split` pre každé jadro dodá jeden `SockCorePort`, zdieľaný `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` pre každé jadro udržiava cache-líniu zarovnaný `AtomicU32`; `SelectPolicy::PowerOfTwo` vykoná len dve voľné čítania a vyberie cieľ v konštantnom čase, `RoundRobin` používa súkromný kurzor portu, `LeastLoaded` lineárne skenuje; náhodný zdroj je `fastrand::Rng`, seed dodá volajúca strana. Pri každom distribučnom kroku `OwnedConnGuard::acquire` obsadí cieľový záťažový slot, pri plnom kruhu, zrušení alebo zatvorení sa s deštrukciou obálky automaticky prehodí. Cieľové jadro získa `AdoptedSock<S>` cez `try_recv_from` alebo `drain_inbox`; počas životnosti soketu záťažové počítadlo zostáva, po uvoľnení strážky sa pre dané jadro číslo zníži o jeden, pri absencii iných spojení klesne na nulu.

## Rozmiestnenie súborov

- `src/lib.rs`: deklarácie modulov, re-exports na koreni crate, dokumentácia na úrovni crate a globálne obmedzenia lint.
- `src/error.rs`: jednotlivé chybové vetvy `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a konečný bod pre každé jadro `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a produktorský handle `MpscPush`.
- `src/wake.rs`: štvorstavový okraj `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` založený na `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` symetrický šikovný kontajner, dvojfázové spúšťanie a životný cyklus vstupnej stráže.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletná ukázka vzdialeného vykonania `!Send` futures a distribúcie soketov podľa jadier.

## Použitie a rozhranie

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/spawn_dispatch.rs`:

```rust
//! Vykonanie `!Send` future na pracovnom jadre a distribúcia soketov medzi jadzormi meshu.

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

/// Prijíma vzdialeno spustené pracovné jadro.
const SPAWN_CORE: usize = 0;

/// Počet soketov odovzdaných distribuérovi.
const CONN_CNT: usize = 16;

/// Počet jadier pokrytých distribuérom.
const CORE_CNT: usize = 3;

/// Kapacita kruhu: zahŕňa každý distribuovaný soket, žiadne odvolanie kvôli plnej radu.
const RING_CAP: usize = CONN_CNT;

/// Rozpočet prác a úloh, ktoré pracovné vlákno spracuje v každom kole.
const BUDGET: usize = 32;

/// Simulovaný lineárny soket: nie je `Copy`, preto sa pri distribúcii presúva ako skutočný deskriptor.
struct MockUnboundSock {
  /// Unikátne označenie nahradzujúce deskriptor súboru.
  fd_id: usize,
}

/// Deterministická adresa protistrany odvodená od identifikátora soketu.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Úchyt prebudenia podporovaný neobmedzeným kanálom.
///
/// Prebudenie vyslané medzi opätovnou kontrolou spánku a zavesením zostane v radu, preto
/// pracovné vlákno sa nezasekne na už vyslanom oznámení.
#[derive(Clone)]
struct ParkWake {
  /// Prebudenie zaveseného pracovného vlákna.
  tx: Sender<()>,
}

impl ParkWake {
  /// Vytvorenie prijímača držaného pracovným vlakom a príslušného úchytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Vytvorenie úchytu pre jadro, ktoré sa nikdy nezavísa.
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

/// Lokálny prebudzovač úlohy, ktorý ukončí zavesenie čakajúceho vlákna.
struct ThreadWake {
  /// Vlákno zablokované v `block_on`.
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

/// Na volajúcom vlákne poháňa `fut` až do dokončenia.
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

/// Pre jedno jadro vyprázdni odvodené práce a lokálne úlohy, kým sa nenastaví `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` najprv vykoná zaradené práce, potom pod plnou bariérou spacej brány
    // opäť skontroluje poštovú schránku a lokálny rad, a až potom povoľí zavesenie.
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

/// Vykonanie `!Send` future na `SPAWN_CORE` a čakanie na výsledok.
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
    // Dve lokálne premenné `Rc<Cell>` robia tento future `!Send`; obe sa
    // vytvárajú a používajú len na pracovnom jadre, nikdy nie na volajúcom vlákne.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Uvoľnenie zaveseného pracovného vlákna, aby jeho slučka zistila príznak zastavenia.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribúcia simulovaných soketov kvadratickou náhodnou voľbou a kontrola uvoľnenia záťaže.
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

  // Jadro 0 slúži ako prijímač: každý soket sa vyberá kvadratickou
  // stratégiou a presúva sa cez smerovaný kruh cieľového jadra.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Každý port vyprázdni sokety určené pre jeho jadro.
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

  // Znehodnotenie prijatých soketov uvoľní všetky stráže a resetuje tabuľku záťaže na nulu.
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

## Dôvody dizajnu

Medzijadrová komunikácia má dva bežné prístupy: zdieľaný globálny rad alebo nezávislé kanály pre každý pár jadier. Zdieľaný rad vyžaduje globálnu synchronizáciu, čím viac jadier, tým väčšia konkurencia; nezávislé kanály obmedzia konkurenciu na jeden pár jadier, ale pamäť slotov pre `core_cnt²` kruhov môže výrazne presahovať skutočný objem komunikácie. `hio_mesh` zachováva bezzámkovú vlastnosť nezávislých kanálov a zároveň odkladá alokáciu slotov až na prvý zápis: fixný náklad je len `core_cnt²` hláv kruhov a `core_cnt` prebudzovacích brán, skutočný náklad rastie s počtom aktívnych smerovaných párov. Neaktívne páry jadier nepriradzujú sloty ani nevyvolávajú konkurenciu na cache líniách.

Dizajn spacieho okraja smeruje na asymetrické náklady oboch strán. Producent pri každej správe vykoná len jedno `light_barrier` a jedno čítanie stavu; cieľ v stave `CORE_RUNNING` alebo `CORE_NOTIFIED` nevyvolá systémové volanie; spotrebiteľ pri každom zavesení vykoná len jedno `heavy_barrier` a opakovaná kontrola radu po vstupe do spacieho stavu uzavrie okno strateného prebudenia. Až producent, ktorý prevzme `CORE_SLEEPING` do `CORE_PENDING`, vyvolá backendové prebudenie; backend publikuje `CORE_NOTIFIED` až po prijatí; pri zlyhaní sa okraj vráti do `CORE_SLEEPING`, nasledujúce oznámenia od ďalších producentov znovu spustia toto prebudenie. Producent, ktorý narazí na bežiaci claim `CORE_PENDING`, počká, kým sa nepotvrdí, a až potom sa rozhodne, takže neexistuje okraj, kde „už prijaté, ale nikdy nedoručené" by sa považovalo za oznámené. Brány sa pre každé jadro nezávisle plnia cache línie, oznámenie od jedného producenta nespôsobí zneplatnenie spacieho stavu susedného jadra.

Umiestnenie soketov používa kvadratický náhodný výber: pri každom kroku sa prečítajú len uvoľnené počítadlá dvoch jadier a vyberie sa ľahší, bez globálnej zámky aj bez atómovej snímky všetkých jadier. Počítadlá `CoreLoadTable` sú navzájom nezávislé, výsledok výberu je len usmernenie na umiestnenie, nie synchronizačný bod; skutočnú správnosť zaisťuje `OwnedConnGuard`, plný prsteň, zrušenie aj zavretie sa presne odvážia jednou obsadením pri deštrukcii obalu. Stav selektora zostáva s portom v danom jadre, `PowerOfTwo` a `RoundRobin` sú konštantného času, `LeastLoaded` robí lineárne skenovanie.
