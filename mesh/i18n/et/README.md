[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio ajaveo südamikevaheline suhtluskiht, mis on suunatud jagatud mäluga mitmesüdamikustele ja lõimeseotud ajaveod. See hoiab iga südamikupaariga seotud suunatud ühe-tootja-ühe-tarbija kanali, iga südamikuga seotud sisenaua, kuhu välimised tootjad saavad konkurentselt kirjutada, ning koordineerib südamikevahelisi ärkamisi kolmefaasilise une servaga.

Kanalite ja sisenaude peal pakub kiht kahte alamsüsteemi: `SockDispatcher` jaotab kuulamiskülje poolt vastu võetud sidumata soketid koormuse järgi südamikele; `SpawnHub` loob iga südamiku jaoks sisenaua ja jagab need tööliseks ja klientiks, `SpawnClient::spawn_on` suunab `!Send` future'i ettemääratud südamikule täitmiseks. Mõlemad teekonnad edastavad ainult omandit, ilma ühist ülesandeolekku.

## Põhjatomused

- Passiivselt jaotatav suunatud SPSC maatriks: `MeshSpscMatrix::new(core_cnt, ring_cap)` eraldab ainult `core_cnt²` `CachePad<LazySpscRing<T>>` pead, slotimassiivid jaotatakse esimesel kirjutamisel. Suletud suunatud paared ja kasutamata diagonaal ei hõivi slotimällu. `CachePad` on x86_64 ja aarch64 arhitektuuridel 128-baasiline joondatud, naabrpaared ei konkureeri puhverririda pärast. Maatriks on `!Sync`, `split` jagab südamike kaupa ainulaadse `CoreEndpoint`i; lõpp on `Send` aga `!Sync`, tagades, et igas ringis on üks tootjalõim ja üks tarbijalõim.
- Introsiivne MPSC sisenau: `MpscInbox<T>` eraldab igale väärtusele ühe `#[repr(C)]` kirju, side sõlm asub väljanda nullis, seega igas kirjutamises on ainult üks pakendamisjaotus ja üks ootamata `swap`. Kirjutamine suurendab esmalt ootelolekut ja avaldab seejärel sidet; une serva uuesti kontrolleerimine ei vahele jäetavat sidetavat elementi. Tarbimiskülje `try_pop` kohtub `PopRes::Busy` korral taandub, ei tegele tühja spinni. Tootja kirjutab läbi `MpscPush<'_, T>`, sisenau ise jääb `!Sync`, ühe tarbija piirang kehtib.
- Kolmefaasilise une serva ärata: `CoreWakeGate<R>` koordineerib mõlemat poolt olekute `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` abil. Tootja avaldab esmalt sõnumi, teeb `light_barrier`i ja lugematule olekut; ainult kitsas serv `CORE_SLEEPING -> CORE_NOTIFIED` kutsub `RemoteWake`i, mis suundub tuumasse. Tarbija `prepare_sleep` siseneb esmalt unele, teeb `heavy_barrier`i, kontrollib uuesti järjekorda, ja ainult kui tööd pole, lubab kinnitada; kinnitamise tagasisaatmisel kutsub `finish_sleep`i. `WakeMatrix<R>` hoiab iga südamiku jaoks iseseisvalt puhverririda joondatud värava, saab oleku luuda iseseisvalt `new`iga või jagada ajaveoga `CoreState` läbi `new_with_state`.
- Kaugtäitmine `!Send` future'i: `SpawnClient::spawn_on` piirang on `F: AsyncFnOnce() -> T + Send + 'static` ja `T: Send + 'static`. Suletud funktsiooni keskkond ja väljund peavad lõimede vahel liikuma, suletud funktsiooni sihi südamiku sees konstrueeritud future võib olla `!Send` ja hoida `Rc`, `Cell` või `RefCell`. Sihi südamik täidab suletud funktsiooni pärast lõime sisenemist `CoreContext`i ja suunab future'i läbi `try_spawn_local`; panic peetakse kinni ja teisaldatakse `MeshError::TaskPanicked`iks. Tulemus tagastatakse läbi `RemoteJoinHandle<T>`, käsitlus põhineb ühe väärtuse aatomslotil, ootada saab algssüdamikul, kolmandal südamikul või väliku ajaveos; käsitluse viskamine lõpetab ainult ootamise, mitte ülesande tühistamist.
- Soketi jaotus: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikseerib südamike arvu, ringivõimsuse, ärkamaatriksi ja valikupoliitika, `split` annab igale südamikule ühe `SockCorePort`i, jagatud `Arc<CoreLoadTable>` ja `Arc<WakeMatrix<R>>`. `CoreLoadTable` hoiab iga südamiku jaoks ühe puhverririda joondatud `AtomicU32`i; `SelectPolicy::PowerOfTwo` teeb ainult kaks lõdva lugemist ja valib sihikohe konstantse ajaga, `RoundRobin` kasutab porta privaatset kursorit, `LeastLoaded` lineaarse skaneerimise. Iga jaotus algab `OwnedConnGuard::acquire`ga, mis hõivab sihi koormussloti; ringi täitumine, tühistamine või suletamine kehtib kirju destrueerimisel automaatselt tagasi. Sihi südamik saab `AdoptedSock<S>`i läbi `try_recv_from`i või `drain_inbox`i; soketi eluajaks koormusloendur jääb, kaitsja vabastamisel vähendatakse sel südamikul loendurit ühe võrra, ilma muude sidemeteta nulliks.

## Moodulite struktuur

- `src/lib.rs`: moodulide deklareerimine, crate juure reeksport, crate tasandi dokumentatsioon ja globaalsed lint piirangud.
- `src/error.rs`: `MeshError` mitmed ebaõnnestumise harud ja `Result<T>` pseudonim.
- `src/spsc.rs`: `MeshSpscMatrix` ja iga südamiku lõpp `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ja tootja käsitlus `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` kolmefaasiline serv ja `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ja ühe väärtuse tagasisaatmise slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ja `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kaugtäitmine `!Send` future'i ja südamike kaupa soketi jaotuse täielik demonstratsioon.

## Kasutuse näide

Järgmine täielik täidetav näide vastab `examples/spawn_dispatch.rs`ile:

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

## Kujunduse taust

Südamikevahelisel suhtlusel on kaks levinud lähenemist: ühe globaalse järjekorra jagamine või iga südamikupaarile eraldi kanali loomine. Jagatud järjekord vajab globaalset sünkroniseerimist, mida rohkem südamike, seda raskem konkurents; eraldised kanali piiravad konkurentsi ühe paari vahel, kuid `core_cnt²` ringi slotimälu võib ületada tegelike andmekoguse. `hio_mesh` säilitab eraldiste kanalite lukustamatu omaduse ja lükkab samal ajal slotijaotust esimesele kirjutamisele: fikseeritud kulud on ainult `core_cnt²` ringipea ja `core_cnt` ärkaväravat, tegelik kulu kasvab aktiivsete suunatud paariarvuga. Lahked südamikupaarid ei jaota slotimällu ega tekita puhverririda konkurentsi.

Une serva kujundus vastab kahe poole asümmeetrilistele kuludele. Tootja teeb igas sõnumis ainult ühe `light_barrier`i ja ühe olekulu; tööle- või teatatud sihi ei käivita süsteemikut. Tarbija iga kinnitamine teeb ainult ühe `heavy_barrier`i ja kasutab unele sisenemise järgneva järjekorra uuesti kontrollimist, et katta kadunud ärkama akent. Ainult sõnumid, mis tõesti ületavad `CORE_SLEEPING -> CORE_NOTIFIED`, käivendavad backendi ärkamise; seega kõrge läbilaskevõime teekond jääb kasutajaküljele ja vaba teekond kannab tuumakulu. Värav täidab iga südamik iseseisvalt puhverriridaga, ühe tootja teavitus ei toeta naabersüdamikute unele kehtetuks.

Soketi paigutuses kasutatakse kaheikvaliku meetodit: igal korral loetakse ainult kahe südamiku lõdva loendurit ja valitakse kergem – globaalset lukku ei ole vaja ega kõigi südamike aatomsnappi. `CoreLoadTable` loendurid on omavahel iseseisvad; valiku tulemus on vaid paigutusvihje, mitte sünkroniseerimispunkt. Tõeline õigsus on tagatud `OwnedConnGuard`i kaudu: ringi täitumine, tühistamine ja suletamine käivitavad kirju destrueerimisel täpselt ühe hõibe tagasivõtmise. Valiku olek jääb porta kaupa käesolevasse südamikku; `PowerOfTwo` ja `RoundRobin` on konstantse ajaga, `LeastLoaded` on lineaarne skaneerimine.
