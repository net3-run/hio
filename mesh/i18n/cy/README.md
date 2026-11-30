[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Haen gyfathëbu rhwng-groes runtime hio, wedi'i bwyntio at lluos-groes gofod rhannu a runtime rhwymo ffyn. Mae'n cynnal sianel un-gynhyrchydd un-defnyddiwr unig gyfeiriadol ar gyfer pob pâr o groes a mewnflwch ar gyfer pob craidd y gall cynhyrchwyr allanol ysgrifennu iddo'n gyfoethredol, ac yn cydlynu gweu rhwng-groes drwy ymyl gweddi tri-statws.

Ar y sianelau a mewnflwychau, mae'n darparu dau is-ran system: `SockDispatcher` yn gwasgaru sietiau heb eu cysylltu a dderifir gan ochr wrando i groesau yn ôl llwyth; `SpawnHub` yn sefydlu mewnflwychau yn ôl craidd ac yn eu rhannu i worker a client, a `SpawnClient::spawn_on` yn rhoi `!Send` future i gwaith ar craidd penodol. Mae'r ddau lwybr yn trosglwyddo eiddoedd yn unig, heb rannu sefyllfaoedd tasgau.

## Pwnciau craidd

- Matrics SPSC cyfeiriadol â dosbarthiad oedi: `MeshSpscMatrix::new(core_cnt, ring_cap)` dim ond yn dosbarthu `core_cnt²` pennau `CachePad<LazySpscRing<T>>`, ac mae'r arae safleddau'n cael ei ddatblygu ar y gynta ysgrifeniad. Nid yw pâr cyfeiriedig heb gyfathëbu na'r diagoel heb ei ddefnyddio'n cymryd cofnod safleddau. Mae `CachePad` wedi'i alinio i 128 beit ar x86_64 a aarch64, felly nid yw pâr cyfeiriedig cyfagos yn gystadleuo am liniau cach. Mae'r matrics yn `!Sync`; mae `split` yn torri `CoreEndpoint` unigol ar gyfer pob craidd. Mae'r pennod yn `Send` ond `!Sync`, gan sicrhau bod un ffyn cynhyrchu a un ffyn ddefnyddio ar bob cylch.
- Mewnflwch MPSC gwrthrychol: mae `MpscInbox<T>` yn dosbarthu tawellfa `#[repr(C)]` ar gyfer pob gwerth, gyda nodyn cyfrwng ar faes sero, felly dim ond un dosbarthiad blasio a un `swap` heb aros ar bob mewn-enwi. Mae mewn-enwi'n cynyddu'r cyfrif disgyn yn gyntaf yna'n cyhoeddi'r cyfrwng; nid yw ail-gwilio'r ymyl gweddi'n methu ag elfen sydd yn cael ei chysylltu. Pan fydd `try_pop` ar y pen defnyddio'n cyfarfod â `PopRes::Busy`, mae'n defnyddio gwrthgynyddiad, heb gylchio'n wag. Mae cynhyrchwyr yn ysgrifennu drwy `MpscPush<'_, T>`; mae'r mewnflwch ei hun yn aros yn `!Sync`, felly mae'r rhwymder un-defnyddiwr yn dal.
- Gweu ymyl gweddi tri-statws: mae `CoreWakeGate<R>` yn cydlynu'r ddwy ochr drwy dair statws `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Mae'r cynhyrchydd yn cyhoeddi'r neges yn gyntaf, yn gweithredu `light_barrier` yna'n darlliw'r statws; dim ond yr ymyl tanaidd `CORE_SLEEPING -> CORE_NOTIFIED` sy'n alw `RemoteWake` i fyned i'r cefn. Mae `prepare_sleep` y defnyddiwr yn myned i statws gweddi yn gyntaf, yn gweithredu `heavy_barrier`, yna'n ail-gwilio'r cylch; dim ond pan nad oes gwaith yn sicr y mae gweithredu'n cael ei ganiatáu; ar dychwelyd o'r gweithredu, mae'n alw `finish_sleep`. Mae `WakeMatrix<R>` yn cadw ymyl alinedig linell cach annibynnol ar gyfer pob craidd; gellir defnyddio `new` ar gyfer sefyllfa annibynnol, neu `new_with_state` i rannu `CoreState` y gweithgynydd.
- Gweithredu `!Send` future ar y pellter: mae rhwymediadau `SpawnClient::spawn_on` yn `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; mae amgylchedd y closydd a'r allbwn angen croesi ffynnau, ond gall y future a adeiladwyddir gan y closydd ar y craidd targed fod yn `!Send`, ac gall dal `Rc`, `Cell`, `RefCell`. Mae'r craidd targed yn gweithredu'r closydd ar ôl i'r ffyn fewn i `CoreContext`, ac yn defnyddio `try_spawn_local` i drefnu'r future; mae panic yn cael ei hapio a'i newid i `MeshError::TaskPanicked`. Mae'r canlyniad yn dod yn ôl trwy `RemoteJoinHandle<T>`, sydd wedi'i seilio ar safle atomig un-gwerth, ac y gellir aros amdano ar y craidd gwreiddiol, craidd trydydd, neu gweithgynydd allanol; tynnu'r llwybr dim ond yn datgodi'r aros, heb ganslo'r tasg.
- Dosbarthu sietiau: mae `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` yn llywio nifer y groes, cynhwysedd y cylch, matrics gweu a pholisi dewis; mae `split` yn rhoi `SockCorePort` i bob craidd, `Arc<CoreLoadTable>` cyffredinol a `Arc<WakeMatrix<R>>`. Mae `CoreLoadTable` yn cadw `AtomicU32` alinedig linell cach ar gyfer pob craidd; dim ond dwi darganfod ymlusig sydd gan `SelectPolicy::PowerOfTwo` ac mae'n dewis y targed mewn amser cyson, mae `RoundRobin` yn defnyddio cyrsor preifat y port, ac mae `LeastLoaded` yn siarad llinol. Ar bob dosbarthiad, mae `OwnedConnGuard::acquire` yn cymryd y safle llwyth targed yn gyntaf; ar gylch llawn, canslo neu gau, mae'r gymell yn cael ei phwrthdroi yn awtomatig wrth i'r tawellfa ddaddeillio. Mae'r craidd targed yn derbyn `AdoptedSock<S>` trwy `try_recv_from` neu `drain_inbox`; mae cyfrif llwyth y craidd yn aros tra byw y siet, ac mae'r gwarcheid ar y craidd yn lleihau'r cyfrif ar ddatgofnodi, gan gyrraedd sero pan nad oes cysylltiad arall.

## Strwythur modwlau

- `src/lib.rs`: cyhoeddiadau modwlau, ail-ecseniadau safbwynt cronfa, dogfennaeth lefel cronfa a chydlynniant lint byd-eang.
- `src/error.rs`: gweithrediadau methiant `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a phennod craidd `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a llwybr cynhyrchu `MpscPush`.
- `src/wake.rs`: ymyl gweddi tri-statws `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` a safle ad-dro un-gwerth.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dangoswll llawn o weithredu `!Send` future ar y pellter a dosbarthu sietiau yn ôl craidd.

## Enghraifft ddefnydd

Mae'r enghraifft gyflawn a weithredol isod yn cyfateb i `examples/spawn_dispatch.rs`:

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

## Cefndir dylunio

Mae dau ddull cyffredin ar gyfer cyfathëbu rhwng-groes: rhannu tawellfa fyd-eang, neu adeiladu sianel annibynnol ar gyfer pob pâr o groes. Mae tawellfa fyd-eang yn gofyn am gydlyniad byd-eang; mae lluosach o groesau yn golygu gwrthdaro mwy; mae sianel annibynnol yn cyfyngu gwrthdaro rhwng pâr un o groesau, ond gall cofnod safleddau `core_cnt²` sylfaen oesio gwell na chymaint o gyfathëbu gwirion. Mae `hio_mesh` yn cadw ansawdd heb-llwygrwynt y sianelau annibynnol, tra'n oedi dosbarthiad safleddau i'r gynta ysgrifeniad: dim ond y cost cyson yw `core_cnt²` pen cylch a `core_cnt` ymyl gweu, a'r gwirion cost yn tyfu gyda pâr cyfeiriedig gweithredol. Nid yw pâr groesau gwag yn dosbarthu safleddau na chynhyrchu gwrthdaro liniau cach.

Mae dyluniad ymyl gweddi yn cyfaddawd â chost anghymeredol y ddwy ochr. Ar bob neges, dim ond un `light_barrier` a un darlliw statws sydd gan y cynhyrchydd; nid yw craidd targed sydd yn gweithredu neu wedi'i hysbysu yn triggio alw system; ar bob gweithredu, dim ond un `heavy_barrier` sydd gan y defnyddiwr, ac mae ail-gwilio'r cylch ar ôl myned i statws gweddi yn cau'r ffenestr gweu collwedig. Dim ond neges sy'n gorgyffred yr ymyl `CORE_SLEEPING -> CORE_NOTIFIED` sy'n alw gweu cefndrol, felly mae'r llwybr cynhyrchiant uchel yn aros yn y statws defnyddiwr, ac mae'r llwybr gwag yn talu cost y cefn. Mae'r ymylau wedi'u llenwi'n annibynnol fesul craidd mewn liniau cach; nid yw hysbysiad gan gynhyrchydd un yn dirwystro statws gweddi croesau cyfagos.

Mae gosod sietiau yn defnyddio dewis hafaldrin ail-radd: ar bob tro, dim ond cyfrifon ymlusig dau craidd sy'n cael eu darlliw ac yn dewis y mwyaf ysgafn, heb loch byd-eang na pherthun atomig o bob craidd. Mae cyfrifwyr `CoreLoadTable` yn annibynnol, a canlyniad y dewis yw awgrym gosod yn unig, nid bwynt cydlyniad; mae'r cywirdeb go iawn yn cael ei gysylltu gan `OwnedConnGuard`, gan wneud cylch llawn, canslo a chau i bwrthdroi un cymryd yn union wrth i'r tawellfa ddaddeillio. Mae sefyllfa'r dewisydd yn aros gyda'r port ar y craidd lleol; mae `PowerOfTwo` a `RoundRobin` yn amser cyson, a `LeastLoaded` yn siarad llinol.
