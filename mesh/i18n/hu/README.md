# hio_mesh

A hio futtatókörnyezet magok közti kommunikációs rétege, megosztott memóriás többmagos és szálhoz rögzített futtatókörnyezetekhez. Minden magpárra fenntart egy irányított, egytermelő-egyesfogyasztó csatornát, minden maghoz egy bejövő dobozt, amelybe külső termelők párhuzamosan írhatnak, és alvásél-koordinálással szabályozza a magok közti ébresztést.

A csatornák és bejövő dobozok felett három alrendszt biztosít: a `SockDispatcher` a figyelő oldalon megérkezett, nem kötött szoketeket terhelés szerint szórja a magokra; a `SpawnHub` magonként létrehoz bejövő dobozt és szétválasztja worker és client részre, a `SpawnClient::spawn_on` egy `!Send` future-t meghatározott magra küld futtatásra; a `Sharded<T>` minden maghoz egy dedikált szálon tart egy `!Send` szolgáltatási példányt, és magok közti hívási bejáratot biztosít. Ezek az útvonalak kizárólag tulajdonjogot adnak át, feladat-állapotot nem osztanak meg.

## Főbb jellemzők

- Lazy-allokációs irányított SPSC mátrix: a `MeshSpscMatrix::new(core_cnt, ring_cap)` csak `core_cnt²` db `CachePad<LazySpscRing<T>>` fejből áll, a slot-array-ek csak az első írásnál kerülnek allokációra. A nem kommunikáló irányított párok és a nem használt átlók nem foglalnak slotot. A `CachePad` x86_64-en és aarch64-en 128 bájtra igazodik, így a szomszédos irányított párok nem versengenek cache-sorért. A mátrix `!Sync`, a `split` magonként egyetlen `CoreEndpoint`-et válogat ki; az endpoint `Send`, de `!Sync`, így minden gyűrűhöz pontosan egy producer- és egy consumer-szál tartozik.
- Segmentált, doboz nélküli MPSC bejövő doboz: az `MpscInbox<T>` közvetlenül `hio_queue::MpscSeg<T>`-ben tárolja az értékeket; az első beírás előtt nem foglal memóriát, az állandó forgalom 64 idomos blokkokban cirkulál, két tartalék blokk megtartásával, így már nem dobozol minden üzenetet. A beírás előtt `pending_cnt.fetch_add(1, Release)` fut le, majd íródik az érték; az alvásél újbóli ellenőrzése nem hagy ki publikálás alatt álló elemet. A `try_pop` kiemelés után `fetch_sub(1, AcqRel)`-t fut; foglalva de még nem publikált elem esetén backoff-ot (visszalépést) alkalmaz üres pánikolás helyett. A `trim_spare` visszaadja a tartalék blokkot. A termelő `MpscPush<'_, T>`-on keresztül ír, a bejövő doboz maga `!Sync` marad, és az egyes fogyasztó kényszere érvényes.
- Alvásél-ébresztés: a `CoreWakeGate<R>` négy állapottal koordinál mindkét oldalt: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; az állapotgép az `hio_queue::SleepGate`-t használja fel, és ugyanazt a Dekker-élvot zárja le a futtatóval és az egyéb hio komponensekkel. A termelő először publikálja az üzenetet, majd `light_barrier`-t futtatva olvas el állapotot; csak a `CORE_SLEEPING -> CORE_PENDING` szűk él hívja meg a `RemoteWake`-et a magba belépéshez, a háttér fogadása után áll `CORE_NOTIFIED`-ra. A `CORE_PENDING`-re futó termelő megvárja az átvétel véglegesítését, nem tekinti be nem juttatott átvételt bejelentettnek; ébresztési hiba esetén az él visszalép `CORE_SLEEPING`-re, és a következő termelő (vagy a hívó újrapróbálkozása) ismét indítja az ébresztést. A fogyasztó `prepare_sleep`-je először alvási állapotba lép (a művelet önmagában futtat teljes folyamatú írópuffer-üresítést), majd újból ellenőrzi a sort, és csak ha ténylegesen nincs munka, hagy parkolni; a parkolás visszatérése után `finish_sleep`-t hív. A `WakeMatrix<R>` minden maghoz egy gyorsítótároló-sorba igazított, önálló ajtót tárol; a `new`-val függetlenül építhető, a `new_with_state`-tel pedig a futtató `CoreState`-jét megoszthatja.
- Távoll `!Send` future futtatása: a `SpawnClient::spawn_on` kötettései `F: AsyncFnOnce() -> T + Send + 'static` és `T: Send + 'static`; a zárkör környezete és kimenete szálak közti áthelyezést igényel, de a zárkör a célmagon belül konstruált future `!Send` lehet, és `Rc`-t, `Cell`-t, `RefCell`-t tarthat. A célmag a szál `CoreContext`-be lépése után futtatja a zárkört, és `try_spawn_local`-al ütemezi a future-t; a panik fogása után `MeshError::TaskPanicked`-ra alakul. Az eredményt `RemoteJoinHandle<T>`-ben adják vissza; a kezelő `hio_queue::Oneshot` zár nélküli egyértékű csatornára épül, a célmag eredmény publikálása zár nélkül történik, és a kezelővel várhat az eredeti magon, egy harmadikon vagy egy külső futtatóban. A kezelő eldobása csak a várakozást oldja fel, nem szünteti meg a feladatot.
- Szimmetrikus darabos konténer: a `Sharded<T>` minden maghoz egy dedikált szálon konstruál egy `!Send` szolgáltatási példányt; az `invoke_on` / `invoke_on_all` / `map_reduce` magok közti hívásokat hajt végre és eredményeket gyűjt össze; a `stop` először üresíti a feladatokat, majd egyenként szabadít fel. Az `invoke_on` egyetlen ébresztést ad le: a feladat besorolása után a darab saját gyök-ébresztője egyszerre jelöli a cél future-ot és ébreszti a ciklust; a darab-ciklus és a leállási jelzés ugyanazt a zár nélküli ébresztési slotot osztozza, a régi ébresztő cseréje csak a régi dobozt akasztja a nyugdíjazási láncoltra, és a slot dekonstruálásakor szabadul fel. A `start_with_arg` magonkénti paramétert fogad; a `start_with_enter` a vezérlő felépítése után egy a munkaszál életidejéig élő belépő őröt állít be, amely lefedi az `init`-et és az összes hívást; a `start_with_enter_tick` a darab futtatóját a hívó futtatókörnyezetének időzítő-ütemében futtatja.
- Szoket-diszpécslés: a `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` rögzíti a magok számát, a gyűrűkapacitást, az ébresztési mátrixot és a kiválasztási stratégiát; a `split` magonként egy `SockCorePort`-ot, közös `Arc<CoreLoadTable>`-t és `Arc<WakeMatrix<R>>`-t ad. A `CoreLoadTable` magonként egy gyorsítótároló-sorba igazított `AtomicU32`-t tart; a `SelectPolicy::PowerOfTwo` csak két lazább olvasást hajt végre és állandó időben választ célt, a `RoundRobin` port-privát kursorral működik, a `LeastLoaded` lineárisan szkenel; a véletlenségi forrás `fastrand::Rng`, a seed-et a hívó adja. Minden diszpécselés előtt az `OwnedConnGuard::acquire` foglalja le a cél terhelési slotját; a gyűrű megtelése, lemondás vagy bezárás esetén a boríték dekonstruálásával automatikusan visszavon. A célmag `try_recv_from`-mal vagy `drain_inbox`-szal kap meg egy `AdoptedSock<S>`-t; a szoket életideje alatt a terhelésszámláló megmarad, az őr felszabadításakor a mag számlálója eggyel csökken, más kapcsolat nélkül nullára.

## Fájl-elrendezés

- `src/lib.rs`: moduldeklarációk, crate-gyökre való újrakötési exportok, crate-szintű dokumentáció és globális lint-korlátok.
- `src/error.rs`: a `MeshError` egyes hibaágai és a `Result<T>` alias.
- `src/spsc.rs`: a `MeshSpscMatrix` és a magonkénti endpoint `CoreEndpoint`.
- `src/mpsc.rs`: az `MpscInbox` és a producer-handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` négyállapotú él és `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` és a `hio_queue::Oneshot`-on alapuló `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` szimmetrikus darabos konténer, kétfázisú indítás és belépő őr életciklus.
- `src/dispatch.rs`: a `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` és a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: teljes demó a távolsági `!Send` future futtatásról és a magonkénti socket-dispatchről.

## Használat és interfész

A következő teljes, futtatható példa az `examples/spawn_dispatch.rs`-t mutatja:

```rust
//! Egy `!Send` future futtatása egy munkamagon, és a szoketek elosztása a hálózat magjai között.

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

/// Távoll generálású munkamag befogadása.
const SPAWN_CORE: usize = 0;

/// A diszpécsernek átadott szoketek száma.
const CONN_CNT: usize = 16;

/// A diszpécser által lefedett magok száma.
const CORE_CNT: usize = 3;

/// Gyűrűkapacitás: minden elosztott szoket befér, a sor megtelése nem okoz visszavonást.
const RING_CAP: usize = CONN_CNT;

/// Munkamenetenkénti művelet- és feladatköltség keret.
const BUDGET: usize = 32;

/// Lineáris szoket szimulálása: nem `Copy`, ezért diszpécselésnél valós leíróként mozog.
struct MockUnboundSock {
  /// Fájllíró helyett egyedi azonosító.
  fd_id: usize,
}

/// A szoket-azonosítóból levezetett determinisztikus társoldali cím.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Korlátlan csatornán alapuló ébresztési kezelő.
///
/// Az alvás újbóli ellenőrzése és a parkolás közötti ébresztések a sorban maradnak, így
/// a munkaszál nem blokkol már leadott értesítésen.
#[derive(Clone)]
struct ParkWake {
  /// Egy parkolt munkaszál ébresztése.
  tx: Sender<()>,
}

impl ParkWake {
  /// A munkaszál által tartott fogadó vég és a kezelő létrehozása.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Kezelő létrehozása egy soha nem parkoló maghoz.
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

/// Várakozó szálak parkolásából felszabadító lokális feladat-ébresztő.
struct ThreadWake {
  /// A `block_on`-ban blokkolt szál.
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

/// A `fut` hajtatása befejezésig a hívó szalon.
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

/// Egy magon generált műveletek és lokális feladatok üresítése, amíg be nem áll a `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // A `run_step` először a sorban álló műveleteket futtatja, majd az alvásajtó teljes barrier-e alatt
    // újból ellenőrzi a bejövő dobozt és a lokális sorokat, csak utána hagy parkolni.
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

/// Egy `!Send` future futtatása a `SPAWN_CORE`-n és az eredményre várakozás.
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
    // Két `Rc<Cell>` lokális változó teszi `!Send`-dé a future-t; mindkettőt csak
    // a munkamagon hozzák létre és használják, soha a hívó szalon.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // A parkolt munkaszál felszabadítása, hogy a ciklusa észrevegye a leállási jelet.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Szimulált szoketek elosztása két véletlen kiválasztással, terhelésszabadítás ellenőrzésével.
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

  // A 0. mag fogadó: minden szoketet a hatvány-két véletlen
  // stratégia választ, és a célmag irányított gyűrűjén keresztül mozog.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Minden port a saját magjára küldött szoketeket üresíti ki.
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

  // A fogadott szoketek eldobása minden őrt felszabadít, és a terheléstáblát nulláz.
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

## Tervezési háttér

A magok közti kommunikációnak két gyakoribb megközelítése van: közös globális sor, vagy minden magpárra külön csatorna. A közös sor globális szinkronizációt igényel, és minél több mag, annál hevesebb a vitatás; a külön csatornák a vitatást egyetlen magpárra korlátozzák, de a `core_cnt²` gyűrű idom-memóriája jóval meghaladhatja a tényleges kommunikációs forgalmat. A `hio_mesh` megőrzi a külön csatornák zár nélküli természetét, miközben az idom-kihasználást az első írásig halasztja: a fix költség mindössze `core_cnt²` gyűrűfej és `core_cnt` ébresztési ajtó, a tényleges költség pedig az aktív irányított párok növekedésével nő. Inaktív magpárok nem használnak idomot, és gyorsítótároló-sor-vitatást sem okoznak.

Az alvásél kialakítása mindkét oldal költségeinek aszimmetriáját célozza meg. A termelő minden üzeneten csak egyetlen `light_barrier`-t és egyetlen állapotolvasást fut le; `CORE_RUNNING` vagy `CORE_NOTIFIED` cél esetén nem indul rendszerhívás. A fogyasztó minden parkolásnál egyetlen `heavy_barrier`-t fut, és az alvási állapotba lépés utáni sorújbé ellenőrzéssel lezárja az elveszett ébresztés ablakát. Csak a `CORE_SLEEPING`-ről `CORE_PENDING`-re történő átállást végző termelő hívja meg a háttér ébresztését, a háttér fogadása után publikálja a `CORE_NOTIFIED`-et; sikertelenségnél visszalép `CORE_SLEEPING`-re, és a későbbi termelők értesítései újból indítják az ébresztést. A `CORE_PENDING`-re futó, úton lévő átvételt megérintő termelő megvárja a véglegesítést, így nem léphet fel olyan él, ahol az átvehette de soha nem juttatott üzenetet bejelentettnek tekintik. Az ajtók magonként függetlenül töltik a gyorsítótároló-sorokat; egy termelő értesítése nem érvényteleníti a szomszédos mag alvási állapotát.

A socket-elhelyezés másodlagos véletlenszerű választást alkalmaz: minden alkalommal két mag laza számlálóját olvassa és a könnyebbet választja; globális lockra nincs szükség, sem egy minden magra kiterjedő atomi pillanatképére. A `CoreLoadTable` számlálói egymástól függetlenek; a választás eredménye csupán elhelyezési utalás, nem szinkronizációs pont. A valódi helyességet az `OwnedConnGuard` garantálja: a gyűrű telítettsége, az elvetés és a bezárás a borító destruktusával pontosan egyszer visszavonja a foglalást. A választó állapot a porttal együtt a helyi magon marad; a `PowerOfTwo` és a `RoundRobin` konstans idejű, a `LeastLoaded` lineáris pásztázás.
