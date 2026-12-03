# hio_mesh

Mezijádrová komunikační vrstva runtime hio pro vícejádrová prostředí se sdílenou pamětí a vláknem vázané runtime. Pro každý pár jader udržuje směrovaný kanál s jediným producentem a jediným konzumentem, pro každé jádro drží schránku, do které mohou externí producenti zapisovat konkurentně, a k koordinaci mezijádrového probuzení využívá spací okraje.

Nad kanály a schránkami poskytuje tři subsystémy: `SockDispatcher` rozprostírá nezavázané sokety přijaté na poslouchající straně podle zátěže mezi jádra; `SpawnHub` pro každé jádro zřizuje schránku a dělí ji na worker a client, `SpawnClient::spawn_on` odešle `!Send` future k provedení na určené jádro; `Sharded<T>` pro každé jádro drží instanci služby `!Send` na vyhradním vlákně a nabízí vstupní bod pro mezijádrová volání. Všechny tyto cesty předávají pouze vlastnictví, sdílený stav úlohy nepřenáší.

## Klíčové vlastnosti

- Líně alokovaný směrový SPSC matic: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje pouze `core_cnt²` hlaviček `CachePad<LazySpscRing<T>>`, pole slotů se alokuje až při prvním zápisu. Nekomunikující směrové páry i nepoužité diagonály nezabírají paměť slotů. `CachePad` je zarovnané na 128 bajtů na x86_64 i aarch64, sousední směrové páry se navzájí nepouštují o cache linie. Matice je `!Sync`, `split` vyčlení unikátní `CoreEndpoint` pro každé jádro; endopoint je `Send` ale `!Sync`, což zajišťuje, že každá kománek má právě jeden producentní a jeden spotřebitelský thread.
- Segmentovaná bezbalíčkovací MPSC schránka: `MpscInbox<T>` ukládá hodnoty přímo v `hio_queue::MpscSeg<T>`, před prvním zařazením nic nealokuje, stabilní tok opotřebovuje bloky po 64 slotech a drží dva záložní bloky, žádná zpráva se již nebalí do boxu. Při zařazování se nejprve provede `pending_cnt.fetch_add(1, Release)` a teprve pak se zapíše hodnota; překontrolování spacího okraje nepřehlédne element právě publikovaný. `try_pop` po vytažení provede `fetch_sub(1, AcqRel)`, narazí-li na obsazené ale nepublikované sloty, oddaluje se místo prázdného cyklu; `trim_spare` umí vrátit záložní bloky. Producenti zapisují přes `MpscPush<'_, T>`, samotná schránka zůstává `!Sync`, omezení na jediného konzumenta platí.
- Probuzení spacím okrajem: `CoreWakeGate<R>` koordinuje obě strany čtyřmi stavy `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stavový automat opotřebovává `hio_queue::SleepGate` a uzavírá jeden Dekkerův okraj společný s executerem a dalšími komponentami hio. Producent nejprve publikuje zprávu, po provedení `light_barrier` přečte stav; pouze úzký okraj `CORE_SLEEPING -> CORE_PENDING` volá `RemoteWake` do jádra systému, `CORE_NOTIFIED` se nastaví až po přijetí backendem. Producent, který narazí na `CORE_PENDING`, čká na dorazení tohoto přebírání, nedoručené přebírání se nepovažuje za oznámené; selže-li probuzení, okraj se vrátí do `CORE_SLEEPING` a další producent (nebo opakování volajícím) obnoví probuzení. Konzument `prepare_sleep` nejprve vstoupí do spánkového stavu (tato operace zahrnuje vyladění zápisových bufferů celého procesu), poté překontroluje frontu, uspání je povoleno pouze tehdy, když opravdu žádná práce není; po návratu z uspání zavolá `finish_sleep`. `WakeMatrix<R>` pro každé jádro drží samostatnou bránu zarovnanou na cache řádku; stav lze vytvořit nezávisle přes `new`, nebo sdílet `CoreState` executersu přes `new_with_state`.
- Vzdálené provedení `!Send` future: omezení `SpawnClient::spawn_on` je `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; prostředí uzávěrky a výstup musí křížit vlákna, future sestavené v cílovém jádru může být `!Send` a může držet `Rc`, `Cell`, `RefCell`. Cílové jádro provede uzávěrku poté, co vlákno vstoupí do `CoreContext`, a future rozvrží přes `try_spawn_local`; panic se zachytí a převede na `MeshError::TaskPanicked`. Výsledek se vrácí přes `RemoteJoinHandle<T>`, tento úchyt je založen na bezuzavíracím kanálu jediné hodnoty `hio_queue::Oneshot`, cílové jádro publikuje výsledek bez uzávěru; čekat lze na původním jádru, třetím jádru nebo externím executersu; zahození úchytu jen ukončí čekání, úlohu nezruší.
- Symetrický rozdělený kontejner: `Sharded<T>` pro každé jádro sestaví instanci služby `!Send` na vyhradním vlákně, `invoke_on` / `invoke_on_all` / `map_reduce` volá přes jádra a agreguje výsledky, `stop` nejprve vyprázdní úlohy a pak je postupně uvolní. `invoke_on` pošle jen jedno probuzení: po zařazení úlohy do fronty kořenný buditel daného rozdělení zároveň označí cílový Future a probudí smyčku; smyčka rozdělení a signál zastavení sdílí ten stejný bezuzavírací probuzovací slot, při výměně starého buditele se starý box pouze připojí k seznamu do penze a uvolní se až při destrukci slotu. `start_with_arg` přijímá parametry pro každé jádro, `start_with_enter` po sestavení driveru nainstaluje vstupního strážce, který s pracovním vláknem žije až do ukončení a pokrývá `init` i všechna volání; `start_with_enter_tick` nechá rozděleného executersa pokračovat v časovačových krocích runtime volajícího.
- Rozpočítání soketů: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` pevně určí počet jader, kapacitu prstence, matici probuzení a strategii výběru; `split` pro každé jádro vygeneruje jeden `SockCorePort`, sdílený `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` drží pro každé jádro jeden cache-řádkem zarovnaný `AtomicU32`; `SelectPolicy::PowerOfTwo` provede jen dvě uvolněné čtení a v konstantním čase vybere cíl, `RoundRobin` používá privátní kurzor portu, `LeastLoaded` lineárně prohledává; zdroj náhody je `fastrand::Rng`, semínko určí volající. Při každém rozpočítání se nejdříve `OwnedConnGuard::acquire` obsadí cílový slot zátěže, při plném prstenci, zrušení nebo zavření se automaticky vrací při destrukci obálky. Cílové jádro získá `AdoptedSock<S>` přes `try_recv_from` nebo `drain_inbox`, selama soket žije, počet zátěže se drží, po uvolnění strážce se počet daného jádra sníží o jedno a při nepřítomnosti jiných spojení klesne na nulu.

## Dispozice souborů

- `src/lib.rs`: deklarace modulů, reexporty kořene crate, dokumentace na úrovni crate a globální lint omezení.
- `src/error.rs`: jednotlivé chybové větve `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a endopoint každého jádra `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a producentní handle `MpscPush`.
- `src/wake.rs`: čtyřstavový okraj `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` založená na `hio_queue::Oneshot`.
- `src/sharded.rs`: symetrický rozdělený kontejner `Sharded<T>`, dvoustupňové spuštění a životní cyklus vstupního strážce.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletní ukázka vzdáleného spuštění `!Send` future a rozpojení socketů podle jader.

## Použití a rozhraní

Níže uvedený kompletní spustitelný příklad odpovídá `examples/spawn_dispatch.rs`:

```rust
//! Provedení `!Send` future na pracovním jádru a rozpočítání soketů mezi jádry mesh.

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

/// Přijetí vzdáleně odvozeného pracovního jádra.
const SPAWN_CORE: usize = 0;

/// Počet soketů předaných distribuérovi.
const CONN_CNT: usize = 16;

/// Počet jader pokrytých distribuérem.
const CORE_CNT: usize = 3;

/// Kapacita prstence: pojme každý rozpočítaný soket, nedojde k odvolání kvůli plné frontě.
const RING_CAP: usize = CONN_CNT;

/// Rozpočet prací a úloh zpracovaných pracovním vláknem v každém kole.
const BUDGET: usize = 32;

/// Simulovaný lineární soket: není `Copy`, při rozpočítání se přemístí jako skutečný deskriptor.
struct MockUnboundSock {
  /// Jediný identifikátor místo popisovače souboru.
  fd_id: usize,
}

/// Deterministická adresa vzdáleného konce odvozená z identifikátoru soketu.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Úchyt probuzení podpořený neomezeným kanálem.
///
/// Probuzení vydané mezi překontrolováním spánku a uspáním zůstane ve frontě, proto
/// pracovní vlákno se nezasekne na již vydaném oznámení.
#[derive(Clone)]
struct ParkWake {
  /// Probuzení uspáného pracovního vlákna.
  tx: Sender<()>,
}

impl ParkWake {
  /// Vytvoření přijímací strany držené pracovním vláknem a odpovídajícího úchytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Vytvoření úchytu pro jádro, které se nikdy neuspa.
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

/// Místní buditel úloh pro ukončení uspání čekajícího vlákna.
struct ThreadWake {
  /// Vlákno blokované v `block_on`.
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

/// Na volajícím vlákně rozehnat `fut` do dokončení.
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

/// Pro jediné jádro vyprázdnit odvozené práce a místní úlohy, dokud se nenastaví `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` nejdřív provede čekající práce, poté pod plnou bariérou spací brány
    // překontroluje schránku a místní frontu a teprve pak dovolí uspání.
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

/// Provedení `!Send` future na `SPAWN_CORE` a čekání na výsledek.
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
    // Dvě lokální proměnné `Rc<Cell>` dělají z future `!Send`; obě se
    /// vytvářejí a používají pouze na pracovním jádru, nikdy na volajícím vlákně.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Uvolnění uspáného pracovního vlákna, ať jeho smyčka zahlédne zastavovací příznak.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Rozpočítání simulovaných soketů dvojím náhodným výběrem a kontrola uvolnění zátěže.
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

  // Jádro 0 hraje roli přijímajícího: každý soket vybere
  // dvojí náhodná strategie a přesměruje přes směrovaný prstenec cílového jádra.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Každý port vyprázdní sokety určené svému jádru.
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

  // Zahození přijatých soketů uvolní všechny strážce a tabulku zátěže svede na nulu.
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

## Zázemí návrhu

Mezijádrová komunikace má dvě běžné cesty: sdílená globální fronta, nebo samostatný kanál pro každý pár jader. Sdílená fronta vyžaduje globální synchronizaci – čím víc jader, tím větší konkurence; samostatné kanály omezí konkurenci na jeden pár jader, ale paměť slotů pro `core_cnt²` prstenců může daleko přesahovat skutečný objem komunikace. `hio_mesh` si zachovává bezuzavírací povahu samostatných kanálů a zároveň odkládá alokaci slotů až na první zápis: pevná cena je jen `core_cnt²` hlaviček prstenců a `core_cnt` buditelů, skutečná cena roste s počtem aktivních směrových párů. Neaktivní páry jader nealokuje žádné sloty ani nezpůsobují konflikt cache řádků.

Design spacího okraje odpovídá asymetrickým nákladům obou stran. Producent pro každou zprávu provede jen jedno `light_barrier` a jedno čtení stavu; cíl `CORE_RUNNING` nebo `CORE_NOTIFIED` nevyžaduje systémové volání. Konzument při každém uspání provede jen jedno `heavy_barrier` a překontrolováním fronty po vstupu do spánkového stavu uzavře okno ztraceného probuzení. Volat backend probuzení je povinen jen producent, který přebírá z `CORE_SLEEPING` do `CORE_PENDING`; `CORE_NOTIFIED` se publikuje až po přijetí backendem. Selže-li, okraj se vrátí do `CORE_SLEEPING` a oznámení dalšího producenta obnoví probuzení. Producent, který narazí na `CORE_PENDING` s právě proběhujícím přebíráním, počká, než se rozhodne, a tím se zabrání okraji, kdy by se „přebíráno, ale nikdy nedoručeno“ považovalo za oznámeno. Brány pro každé jádro samostatně vyplňují cache řádky, oznámení jednoho producenta nezneplatní spací stav sousedního jádra.

Umisťování socketů používá dvouvolbovou náhodnou volbu: při každém kroku se čtou pouze relaxované hodnoty počítadel dvou jader a vybere se méně zatížené, není potřeba globální zámek ani atomární snapshot všech jader. Počítadla v `CoreLoadTable` jsou na sebe nezávislá, výsledek volby je pouze hint k umístění, nikoli synchronizační bod; skutečnou správnost zajišťuje `OwnedConnGuard`, při plné komouze, zrušení i uzavření se obsazení přesně jednou odvolá při destrukci obálky. Stav voliče zůstává na daném portu a jádře, `PowerOfTwo` i `RoundRobin` běží v konstantním čase, `LeastLoaded` provádí lineární sken.
