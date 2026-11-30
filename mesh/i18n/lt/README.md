[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

„hio" runtime tarpbranduolių komunikacijos sluoksnis, skirtas bendrinamos atminties daugiabranduolių ir gijoms priskirtam runtime. Kiekvienai branduolių porai jis laiko nukreiptą vieno kūrėjo ir vieno vartotojo kanalą, kiekvienam branduoliui – įeinamąją dėžutę, į kurią išoriniai kūrėjai gali konkurencingai rašyti, ir koordinuoja tarpbranduolių pabudimą trijų būsenų miego perėjimo kraštu.

Kanalų ir įeinamųjų dėžučių lygmenyje teikiamos dvi palinkomis: `SockDispatcher` pasiskirsto laukiančioje pusėje gautus neprisijungtus socketus pagal apkrovą tarp branduolių; `SpawnHub` sukuria branduolių įeinamąsias dėžutes ir jas skirsto į darbininkų ir klientų, o `SpawnClient::spawn_on` perduoda `!Send` future į nurodytą branduolį įvykdyti. Abiem maršrutams būdingas tik nuosavybės perdavimas – užduočių būsena nesidalinama.

## Pagrindinės savybės

- Leningi priskiriamos nukreiptos SPSC matricos: `MeshSpscMatrix::new(core_cnt, ring_cap)` priskiria tik `core_cnt²` `CachePad<LazySpscRing<T>>` antraščių, o slotų masyvas priskiriamas tik pirmojo rašymo metu. Nepanaudotos nukreiptos poros ir nepanaudota įstrižainė neužima slotų atminties. `CachePad` x86_64 ir aarch64 architektūrose išlyguojama pagal 128 baitų, todėl kaimyninės nukreiptos poros nesukelia kešos eilučių konfliktų. Matrica yra `!Sync`, `split` kiekvienam branduoliui išskiria vienintelį `CoreEndpoint`; galūnė yra `Send`, bet `!Sync`, užtikrinant, kad kiekviena žiedinė juosta turi tik vieną kūrėjo giją ir vieną vartotojo giją.
- Invazyvios MPSC įeinamosios dėžutės: `MpscInbox<T>` kiekvienai reikšmei priskiria `#[repr(C)]` konvortą, jungiamojo mazgo laukas yra nulis, todėl vienas įeimas reiškia tik vieną dėžutės priskyrimą ir vieną be laukimo `swap`. Įeimas pirmiausia padidina išsprendžiamų skaičių, tada publikuoja grandinės nuorodą; miego perėjimo krašto pakartotinis patikrinimas nepraleidžia jungiamo elemento; vartojimo pusės `try_pop` pasibaigus `PopRes::Busy` naudoja atitolimą, nesukdamas tuščia. Kūrėjai rašo per `MpscPush<'_, T>`, pati įeinamoji dėžutė išlieka `!Sync`, vieno vartotojo apribojimas galioja.
- Trijų būsenų miego perėjimo krašto pabudimas: `CoreWakeGate<R>` koordinuoja abi puses trimis būsenomis – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Kūrėjas pirmiausia publikuoja pranešimą, atlieka `light_barrier`, tada perskaito būseną; tik siaurasis perėjimas `CORE_SLEEPING -> CORE_NOTIFIED` iškveikia `RemoteWake` į branduolį. Vartotojas `prepare_sleep` pirmiausiai pereina į miego būseną, atlieka `heavy_barrier`, tada dar kartą patikrina eilę; suspendavimas leidžiamas tik kai tikrai nėra darbo; suspendavimui grįbus iškviesta `finish_sleep`. `WakeMatrix<R>` kiekvienam branduoliui laiko nepriklausomą kešo eilutės išlygintą vartą, galimą sukurti nepriklausomai per `new` arba dalintis vykdytojo `CoreState` per `new_with_state`.
- Nuotolinis `!Send` future vykdymas: `SpawnClient::spawn_on` apribojimai – `F: AsyncFnOnce() -> T + Send + 'static` ir `T: Send + 'static`, uždaro aplinka ir išvestis turi kisti tarp gijų, uždaroje aplinkoje tiksliniame branduolyje sukurta future gali būti `!Send`, gali laikyti `Rc`, `Cell`, `RefCell`. Tikslinis branduolys, gijai įėjus į `CoreContext`, vykdo uždaro, o future planuoja per `try_spawn_local`; panic sulaikomas ir konvertuojamas į `MeshError::TaskPanicked`. Rezultas grąžinamas per `RemoteJoinHandle<T>`, ši rankena pagrįsta vienreikšmiu atominiu slotu, galima laukti tiek pradiniam, tiek trečiam branduoliui, tiek išoriniam vykdytojui; rankenos metimas tik atleidžia laukimą, neatsaukia užduoties.
- Socketų pasiskirstymas: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksuoja branduolių skaičių, žiedo talpą, pabudimo matricą ir pasirinkimo politiką; `split` kiekvienam branduoliui suteikia po `SockCorePort`, bendrinamą `Arc<CoreLoadTable>` ir `Arc<WakeMatrix<R>>`. `CoreLoadTable` – kiekvienam branduoliui nepriklausoma kešo eilutės išlyginta `AtomicU32`; `SelectPolicy::PowerOfTwo` atlieka tik du atpalaiduotus skaitymus ir pastoviu laiku pasirenka tikslą, `RoundRobin` naudoja porto privatų kursorių, `LeastLoaded` – tiesinį skenavimą. Kiekviename pasiskirstyme pirmiausiai `OwnedConnGuard::acquire` užima tikslinį apkrovos slotą, žiedo pilnumas, atšaukimas ar uždarymas su konvortu destrukcijos metu automatiškai grąžinami. Tikslinis branduolys per `try_recv_from` arba `drain_inbox` gauna `AdoptedSock<S>`, socketo gyvavimo metu apkrovos skaitiklis išlieka, sargybos atleidus to branduolio skaitiklis sumažinamas vienetą, kai kitų ryšių nebėra – lygėja nuliui.

## Modulio struktūra

- `src/lib.rs`: modulio deklaracijos, crate šaknies perdavimas, crate lygmens dokumentacija ir globalūs lint apribojimai.
- `src/error.rs`: `MeshError` nesėkmės šakos ir `Result<T>` aliasas.
- `src/spsc.rs`: `MeshSpscMatrix` ir branduolio galūnė `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ir kūrėjo rankena `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` trijų būsenų perėjimo kraštas ir `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ir vienreikšmės atgalio slotas.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ir `SelectPolicy`.
- `examples/spawn_dispatch.rs`: nuotolinis `!Send` future vykdymas ir socketų pasiskirstymas branduoliams – pilnas demonstravimas.

## Naudojimo pavyzdžiai

Žemiau esantis pilnai veikiamas pavyzdys atitinka `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

## Projektavimo kontekstas

Tarpbranduolių komunikacijai yra du paprasti metodai: bendrinti vieną globalią eilę arba sukurti nepriklausomus kanalus kiekvienai branduolių porai. Globali eilė reikalauja globalios sinkronizacijos – kuo daugiau branduolių, tuo didesnis konfliktas; nepriklausomi kanalai riboja konfliktą iki poros branduolių, bet `core_cnt²` žiedų slotų atmintis gali gerokai viršyti realų komunikacijos kiekį. `hio_mesh` išsaugo nepriklausomų kanalų be spynų savybę, kartu slotų priskyrimą atideda pirmam rašymui: fiksuotas kaštas – tik `core_cnt²` žiedų antraščių ir `core_cnt` pabudimo vartų, o realus kaštas auga su aktyvių nukreiptų porų skaičiumi. Tuščios branduolių poros neišskiria slotų, nei sukelia kešos eilučių konfliktų.

Miego perėjimo krašto projektas orientuotas į abiejų pusių kaštų asimetriją. Kūrėjas kiekvienam pranešimui atlieka tik vieną `light_barrier` ir vieną būsenos skaitymą – veikiančiam ar jau praneštam tikslui sistemos iškviesti nereikia; vartotojas kiekvieną suspendavimą atlieka tik vieną `heavy_barrier`, ir miego būsenoje įėjus eilės pakartotinis patikrinimas užtikrina, kad praleistas pabudimas neįvyktų. Tik pranešimai, tikrai perkeliantys `CORE_SLEEPING -> CORE_NOTIFIED`, iškveikia užpakalinio pabudimo mechanizmą, todėl didelio srauto maršrutas išlieka vartotojo erdvėje, o tuščio maršruto kaštą tenka branduolys. Vartai kiekvienam branduoliui nepriklausomai užpildo kešos eilutę – vieno kūrėjo pranešimas nesudaukia kaimyninio branduolio miego būsenos.

Socketų priskyrimas naudoja antrinę atsitiktinę pasirinkimą: kiekvieną kartą skaitomi tik dviejų branduolių atpalaiduoti skaitikliai ir parenkamas lengvesnis – globalaus spynų nei visų branduolių atominių snapshotu nereikia. `CoreLoadTable` skaitikliai yra nepriklausomi, pasirinkimas – tik priskyrimo rekomendacija, o ne sinkronizacijos taškas; tikrą korektiškumą užtikrina `OwnedConnGuard`, žiedo pilnumas, atšaukimas ir uždarymas su konvortu destrukcijos metu tiksliai grąžina vieną užimimą. Selektoriaus būsena kartu su portu lieka šiame branduolyje; `PowerOfTwo` ir `RoundRobin` – pastovus laiko, `LeastLoaded` – tiesinis skenavimas.
