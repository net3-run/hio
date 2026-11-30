[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio-ის რაუნტტაიმის კერნოებს შორის კომუნიკაციის ფენა, ორიენტირებულია გაზიარებული მემორიის მულტიკერნულ და ტრედიზე მიბმულ რაუნტტაიმზე. ის თითოეული კერნოს წყვილისთვის მართავს მიმართულ SPSC არხს, თითოეული კერნოსთვის მართავს ინბოქსს, სადაც გარე პროდუცენტებს შეუძლიათ პარალელურად წერდნენ, და სამი მდგომარეობის ძინის edge-ით კოორდინირებს კერნოებს შორის დაღვიძებებს.

არხისა და ინბოქსის ფენაზე ორი სუბსისტემას სთავაზობს: `SockDispatcher` მიმსმენის მხრიდან მიღებულ, კერნოს მიუბმელ სოკეტებს დატვირთვის მიხედვით განაწილებს კერნოებზე; `SpawnHub` კერნოების მიხედვით ქმნის ინბოქსებს და იყოფა `worker`-ებად და `client`-ებად, `SpawnClient::spawn_on` `!Send` future-ს მითითებულ კერნოზე გადასცემს შესრულებისთვის. ორივე გზა მხოლოდ ownership-ს გადასცემს, ამოცანის მდგომარეობას არ გაზიარებს.

## ძირითადი თავისებურებები

- ლაზი განაწილების მიმართული SPSC მატრიცა: `MeshSpscMatrix::new(core_cnt, ring_cap)` მხოლოდ `core_cnt²` `CachePad<LazySpscRing<T>>` სათაურს ანაწილებს, სლოტების მასივი პირველი წერისას იანაწილება. ნაკომუნიკირებ მიმართულ წყლებთან და გამოუყენებ დიაგონალებთან სლოტების მემორია არ იკავება. `CachePad` x86_64-ზე და aarch64-ზე 128 ბაიტზეა გასწორებული, მომდრახველი მიმართული წყლები ერთმანეთს კეშ-ლაინებისთვის არ ებრძოლებიან. მატრიცა `!Sync`-ია, `split` კერნოების მიხედვით ამოკვეთს ერთადერთ `CoreEndpoint`-ს; endpoint-ი `Send`-ია, მაგრამ `!Sync`, რაც უზრუნველყოფს, რომ თითოეულ რინგს მხოლოდ ერთი პროდუცენტის ტრედი და ერთი კონსუმენტის ტრედი აქვს.
- ინტრუზიული MPSC ინბოქსი: `MpscInbox<T>` თითოეული მნიშვნელობისთვის ანაწილებს `#[repr(C)]` envelope-ს, link-node მდებარეობს field-0-ზე, ამიტომ ერთი enqueue მხოლოდ ერთი boxing allocation-ს და ერთი lock-free `swap`-ს მოიცავს. Enqueue ჯერ ზრდის pending count-ს, შემდეგ აქვეყნებს link-ს; ძინის edge-ის recheck კავშირში მყოფ ელემენტს არ გაუვარდება; კონსუმენტის `try_pop`, როცა ხვდება `PopRes::Busy`-ს, backoff-ს იყენებს, არა busy-spin-ს. პროდუცენტები წერენ `MpscPush<'_, T>`-ით, ინბოქსი თავად `!Sync` რჩება, ერთი კონსუმენტის შეზღუდვა მოქმედია.
- სამი მდგომარეობის ძინის edge დაღვიძება: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING` და `CORE_NOTIFIED` სამი მდგომარეობით აკოორდინებს ორივე მხარეს. პროდუცენტი ჯერ აქვეყნებს შეტყობინებას, `light_barrier`-ის შემდეგ წასვამს მდგომარეობას; მხოლოდ `CORE_SLEEPING -> CORE_NOTIFIED` narrow edge წარმოქმნის `RemoteWake`-ს ბირთვში შესვლისთვის. კონსუმენტის `prepare_sleep` ჯერ იღებს ძინის მდგომარეობას, აკეთებს `heavy_barrier`-ს, შემდეგ რაუნგს ხელახლა შეურწმუნებს, მხოლოდ რეალურად მუშაობის არარსებობისას იღებს suspend-ის უფლებას; suspend-დან დაბრუნების შემდეგ გამოიძახება `finish_sleep`. `WakeMatrix<R>` თითოეული კერნოსთვის ინახავს დამოუკიდებელ, კეშ-ლაინზე გასწორებულ gate-ს, შეიძლება `new`-ით დამოუკიდებელი მდგომარეობის შექმნა ან `new_with_state`-ით executor-ის `CoreState`-ის გაზიარება.
- REMOTE შესრულების `!Send` future: `SpawnClient::spawn_on` შეზღუდვებია `F: AsyncFnOnce() -> T + Send + 'static` და `T: Send + 'static`; closure-ის გარემო და output უნდა გადავიდეს thread-ებს შორის, target core-ში closure-ის მიერ შექმნილი future შეიძლება იყოს `!Send` და შეიცავდეს `Rc`, `Cell`, `RefCell`. target core closure-ს იშვრულებს, როცა thread `CoreContext`-ში შეაღწევს, და future-ს `try_spawn_local`-ით დააგეგმავს; panic იჭერება და გარდაიქმნება `MeshError::TaskPanicked`-ად. შედეგი `RemoteJoinHandle<T>`-ით დაბრუნდება, ეს handle ერთი მნიშვნელობის atomic slot-ზეა დაფუძნებული და შეიძლება ი-await-დეს საწყის კერნოში, მესამე კერნოში ან გარე executor-ში; handle-ის drop მხოლოდ await-ს აშლავს, ამოცანას არ აუქმებს.
- სოკეტების dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ფიქსირებს კერნოების რაოდენობას, რინგის capacity-ს, wake matrix-ს და selection policy-ს, `split` თითოეული კერნოსთვის აძლევს `SockCorePort`-ს, გაზიარებულ `Arc<CoreLoadTable>`-ს და `Arc<WakeMatrix<R>>`-ს. `CoreLoadTable` თითო კერნოსთვის არის ერთი კეშ-ლაინზე გასწორებული `AtomicU32`; `SelectPolicy::PowerOfTwo` მხოლოდ ორ relaxed read-ს აკეთებს და მუდმივ დროში ირჩევს target-ს, `RoundRobin` იყენებს port-ის private cursor-ს, `LeastLoaded` ხარისხული სკანის. თითოეული dispatch-ისას ჯერ `OwnedConnGuard::acquire` იკავებს target-ის load slot-ს, ring full, cancel ან close-ის შემთხვევაში envelope-ის destruct-ისას ავტომატურად rollback-დება. target core `try_recv_from`-ით ან `drain_inbox`-ით იღებს `AdoptedSock<S>`-ს, სოკეტის ცოცხლობის განმავლობაში load count-ი ინახავს, guard-ის drop-ის შემდეგ ამ კერნოს count-ი ერთით მცირდება, სხვა კავშირების არარსებობისას ნულდება.

## მოდულების სტრუქტურა

- `src/lib.rs`: მოდულების დეკლარაციები, crate root-ის რე-ექსპორტი, crate-ის დონის დოკუმენტაცია და გლობალური lint შეზღუდვები.
- `src/error.rs`: `MeshError`-ის შეცდომის ვარიანტები და `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` და per-core endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` და producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` სამი მდგომარეობის edge და `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` და ერთი მნიშვნელობის return slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` და `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future-ის REMOTE შესრულებისა და per-core სოკეტების dispatch-ის სრული დემონსტრაცია.

## გამოყენების მაგალითები

ქვემოთ სრულად შესრულებადი მაგალითი შეესაბამება `examples/spawn_dispatch.rs`-ს:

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

## დიზაინის კონტექსტი

კერნოებს შორის კომუნიკაცია ორი ხშირი მიდგომა აქვს: ერთი გლობალური რაუნგის გაზიარება ან თითოეული კერნოს წყვილისთვის დამოუკიდებელი არხის შექმნა. გაზიარებული რაუნგი გლობალური სინქრონიზაციას საჭიროებს, რაც კერნოების რაოდენობის ზრდასთან ერთად კონტენციას გაზრდის; დამოუკიდებელი არხები კონტენციას ორ კერნოს წყვილზე ართმევს, მაგრამ `core_cnt²` რინგის სლოტების მემორია შეიძლება რეალური კომუნიკაციის მოცულობას დიდხანს აჯობებდეს. `hio_mesh` დამოუკიდებული არხის lock-free თვისებას ინარჩუნებს, ამავდროულად სლოტების განაწილებას ადოულებს პირველ წერამდე: ფიქსირებული ღირებულება მხოლოდ `core_cnt²` რინგის სათაურები და `core_cnt` wake gate-ებია, რეალური ღირებულება აქტიური მიმართული წყლების ზრდასთან ერთად იზრდება. idle კერნოს წყლები არც სლოტებს ანაწილებენ და არც კეშ-ლაინის კონტენციას ქმნიან.

ძინის edge-ის დიზაინი ორივე მხარის ღირებულების ასიმეტრიას სცემს. პროდუცენტი თითოეულ შეტყობინებაზე მხოლოდ ერთ `light_barrier`-ს და ერთი მდგომარეობის read-ს აკეთებს, running ან უკვე notified target-ი system call-ს არ იწვევს; კონსუმენტი თითოეულ suspend-ზე მხოლოდ ერთ `heavy_barrier`-ს აკეთებს და ძინის მდგომარეობაში შესვლის შემდეგ რაუნგის recheck-ით ახურებს lost wakeup-ის ფანჯარას. მხოლოდ `CORE_SLEEPING -> CORE_NOTIFIED`-ს რეალურად გადაკვეთა backend-ის wakeup-ს იწვევს, ამიტომ high-throughput გზა user-space-ში რჩება, idle გზა kernel-ის ღირებულებას ახდის. gate-ები კერნოების მიხედვით დამოუკიდებლად ივსება კეშ-ლაინებით, ერთი პროდუცენტის notification მეზობელი კერნოს ძინის მდგომარეობას არ ინვალიდებს.

სოკეტების განთავსება two-choice random selection-ს იყენებს: ყოველ საშუალოდ ორი კერნოს relaxed count-ის read-ს აკეთებს და უფრო მსუბუქს ირჩევს, გლობალური lock არ არის საჭირო, არც ყველა კერნოს atomic snapshot-ი. `CoreLoadTable`-ის counters ერთმანეთისგან დამოუკიდებია, არჩევის შედეგი მხოლოდ placement hint-ია და არა sync point; რეალური სისწორე `OwnedConnGuard` უზრუნველყოფს, ring full, cancel და close envelope-ის destruct-ისას ზუსტად ერთი occupation-ის rollback-ს აკეთებს. selector-ის state port-თან ერთად საკუთარ კერნოზე რჩება, `PowerOfTwo` და `RoundRobin` constant time-ია, `LeastLoaded` ხარისხული სკანისაა.
