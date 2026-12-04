# hio_mesh

hio-ის runtime-ის ბირთვებსშორისი კომუნიკაციის ფენა, განკუთვნილი საერთო მეხსიერების მრავალბირთვიანი და ნაკადზე მიბმული runtime-ებისთვის. ის ყოველი წყვილი ბირთვისთვის ინახავს მიმართულ ერთმწარმოებლიან-ერთმომხმარებლიან არხს, ყოველი ბირთვისთვის — შემომავალ ყუთს, რომელშიც გარე მწარმოებლებს შეუძლიათ კონკურენტულად ჩაწერონ, და ძილის კიდის მეშვეობით ახდენს ბირთვებსშორისი გაღვიძების კოორდინაციას.

არხსა და შემომავალ ყუთებზე დაშენებულია სამი ქვესისტემა: `SockDispatcher` მოსმენის მხარეს მიღებულ, ჯერ დაუკავშირებელ სოკეტებს დატვირთვის მიხედვით ანაწილებს ბირთვებზე; `SpawnHub` ბირთვების მიხედვით ქმნის შემომავალ ყუთებს და ჰყოფს worker-ად და client-ად, `SpawnClient::spawn_on` კი `!Send` future-ს გადასცემს მითითებულ ბირთვს შესასრულებლად; `Sharded<T>` ყოველი ბირთვისთვის მიძღვნილ ნაკადზე ინახავს `!Send` სერვისის ეგზემპლარს და აწვდის ბირთვებსშორისი გამოძახების შესასვლელს. ეს გზები მხოლოდ მფლობელობას გადასცემს და არ იზიარებს დავალების მდგომარეობას.

## ძირითადი თავისებურებები

- ლაზი განაწილების მიმართული SPSC მატრიცა: `MeshSpscMatrix::new(core_cnt, ring_cap)` მხოლოდ `core_cnt²` `CachePad<LazySpscRing<T>>` სათაურს ანაწილებს, სლოტების მასივი პირველი წერისას იანაწილება. ნაკომუნიკირებ მიმართულ წყლებთან და გამოუყენებ დიაგონალებთან სლოტების მემორია არ იკავება. `CachePad` x86_64-ზე და aarch64-ზე 128 ბაიტზეა გასწორებული, მომდრახველი მიმართული წყლები ერთმანეთს კეშ-ლაინებისთვის არ ებრძოლებიან. მატრიცა `!Sync`-ია, `split` კერნოების მიხედვით ამოკვეთს ერთადერთ `CoreEndpoint`-ს; endpoint-ი `Send`-ია, მაგრამ `!Sync`, რაც უზრუნველყოფს, რომ თითოეულ რინგს მხოლოდ ერთი პროდუცენტის ტრედი და ერთი კონსუმენტის ტრედი აქვს.
- სეგმენტირებული უყუთო MPSC შემომავალი ყუთი: `MpscInbox<T>` მნიშვნელობებს უშუალოდ `hio_queue::MpscSeg<T>`-ში ინახავს, პირველ ჩასმამდე მეხსიერებას არ ანაწილებს, სტაბილური ნაკადისას 64-სლოტიან ბლოკებს ხელახლა იყენებს და ორ სარეზერვო ბლოკს ინახავს, და ყოველი შეტყობინებისთვის ყუთში აღარ ათავსებს. რიგში ჩასმისას ჯერ `pending_cnt.fetch_add(1, Release)` სრულდება, შემდეგ იწერება მნიშვნელობა; ძილის კიდეზე ხელახალი შემოწმება ვერ გამოტოვებს გამოქვეყნების პროცესში მყოფ ელემენტებს; `try_pop` ამოღების შემდეგ ასრულებს `fetch_sub(1, AcqRel)`, და როცა ხვდება დაკავებულ, მაგრამ ჯერ გამოუქვეყნებელ ელემენტს, უკან იხევს და ცარიელზე არ ტრიალებს; `trim_spare` შეუძლია სარეზერვო ბლოკების დაბრუნება. მწარმოებლები წერენ `MpscPush<'_, T>`-ის მეშვეობით, თავად შემომავალი ყუთი რჩება `!Sync`-ად, ერთმომხმარებლიანი შეზღუდვა დაცულია.
- ძილის კიდის გაღვიძება: `CoreWakeGate<R>` ორ მხარეს ათანხმებს ოთხი მდგომარეობით — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; მდგომარეობათა მანქანა იმეორებს `hio_queue::SleepGate`-ს და executor-სა და hio-ს სხვა კომპონენტებთან ერთად ხურავს ერთსა და იმავე Dekker-ის კიდეს. მწარმოებელი ჯერ აქვეყნებს შეტყობინებას, ასრულებს `light_barrier`-ს და შემდეგ კითხულობს მდგომარეობას; მხოლოდ ამ ვიწრო კიდეზე — `CORE_SLEEPING -> CORE_PENDING` — იწოდება `RemoteWake` ბირთვში შესვლისთვის, და მხოლოდ backend-ის მიღების შემდეგ ინიშნება `CORE_NOTIFIED`. `CORE_PENDING`-ზე მოხვედრილი მწარმოებელი დაელოდება ამ მოთხოვნის დასრულებას და მიუწოდებელ მოთხოვნას არ ჩათვლის უკვე შეტყობინებულად; გაღვიძების წარუმატებლობისას კიდე უბრუნდება `CORE_SLEEPING`-ს, და შემდეგი მწარმოებელი (ან გამომძახებლის ხელახალი ცდა) ხელახლა იწყებს გაღვიძებას. მომხმარებელი `prepare_sleep`-ით ჯერ გადადის ძილის მდგომარეობაში (ეს ოპერაცია თან ახლავს მთელი პროცესის ჩაწერის ბუფერის გადატენას), შემდეგ ხელახლა ამოწმებს რიგს, და მხოლოდ მაშინ, როცა ნამდვილად არ არის სამუშაო, უშვებს შეჩერებას; შეჩერებიდან დაბრუნების შემდეგ იძახებს `finish_sleep`-ს. `WakeMatrix<R>` ყოველი ბირთვისთვის ინახავს დამოუკიდებელ, ქეშის ხაზზე გასწორებულ კარიბჭეს; მისი დამოუკიდებელი მდგომარეობის შექმნა შესაძლებელია `new`-ით, ხოლო executor-ის `CoreState`-ის გაზიარებით — `new_with_state`-ით.
- `!Send` future-ის დისტანციური შესრულება: `SpawnClient::spawn_on`-ის შეზღუდვებია `F: AsyncFnOnce() -> T + Send + 'static` და `T: Send + 'static`; closure-ის გარემოსა და შედეგს ნაკადებს შორის გადატანა სჭირდება, ხოლო სამიზნე ბირთვში closure-ის მიერ აგებული future შეიძლება იყოს `!Send` და ინახავდეს `Rc`-ს, `Cell`-ს, `RefCell`-ს. სამიზნე ბირთვი closure-ს ასრულებს მას შემდეგ, რაც ნაკადი შევა `CoreContext`-ში, და future-ს გეგმავს `try_spawn_local`-ით; panic-ი დაიჭერდება და გარდაიქმნება `MeshError::TaskPanicked`-ად. შედეგი ბრუნდება `RemoteJoinHandle<T>`-ის მეშვეობით; ეს handle დაფუძნებულია `hio_queue::Oneshot`-ის უსაკეტო ერთმნიშვნელოვან არხზე, სამიზნე ბირთვი შედეგის გამოქვეყნებისას lock-ს არ იყენებს, და მისი ლოდინი შესაძლებელია თავდაპირველ ბირთვზე, მესამე ბირთვზე ან გარე executor-ში; handle-ის გაუქმება მხოლოდ ლოდინს წყვეტს და არ აუქმებს დავალებას.
- სიმეტრიული შარდირებული კონტეინერი: `Sharded<T>` ყოველი ბირთვისთვის მიძღვნილ ნაკადზე ქმნის `!Send` სერვისის ეგზემპლარს; `invoke_on` / `invoke_on_all` / `map_reduce` ბირთვებსშორისი გამოძახებისას აგროვებს შედეგებს, ხოლო `stop` ჯერ აცლის დავალებების რიგს და შემდეგ სათითაოდ ათავისუფლებს რესურსებს. `invoke_on` მხოლოდ ერთ გაღვიძებას აგზავნის: დავალების რიგში ჩასმის შემდეგ shard-ის საკუთარი root waker ერთდროულად აღნიშნავს სამიზნე Future-ს და აღვიძებს ციკლს; shard-ის ციკლი და გაჩერების სიგნალი იზიარებენ ერთსა და იმავე უსაკეტო გაღვიძების უჯრას, ძველი waker-ის შეცვლისას მხოლოდ ძველი ყუთი ეკიდება საპენსიო სიას, და ის გათავისუფლდება მხოლოდ უჯრის განადგურებისას. `start_with_arg` იღებს თითო ბირთვის პარამეტრებს; `start_with_enter` მძღოლის აგების შემდეგ აყენებს შესვლის გუშაგს, რომელიც სამუშაო ნაკადთან ერთად ცოცხლობს გასვლამდე და ფარავს `init`-სა და ყველა გამოძახებას; `start_with_enter_tick` shard-ის executor-ს აძლევს საშუალებას, გააგრძელოს გამომძახებელი runtime-ის ტაიმერის ტიკის გამოყენება.
- სოკეტების განაწილება: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` აფიქსირებს ბირთვების რაოდენობას, რგოლის ტევადობას, გაღვიძების მატრიცასა და არჩევის პოლიტიკას; `split` იძლევა თითო ბირთვზე ერთ `SockCorePort`-ს, საერთო `Arc<CoreLoadTable>`-ს და `Arc<WakeMatrix<R>>`-ს. `CoreLoadTable`-ში თითო ბირთვისთვის არის ქეშის ხაზზე გასწორებული `AtomicU32`; `SelectPolicy::PowerOfTwo` მხოლოდ ორჯერ აკეთებს relaxed წაკითხვას და მუდმივ დროში ირჩევს სამიზნეს, `RoundRobin` იყენებს პორტის ლოკალურ კურსორს, `LeastLoaded` — წრფივ სკანირებას; შემთხვევითობის წყაროა `fastrand::Rng`, seed-ს კი გამომძახებელი აძლევს. ყოველი განაწილებისას ჯერ `OwnedConnGuard::acquire` იკავებს სამიზნე დატვირთვის სლოტს; რგოლის სავსეობის, გაუქმების ან დახურვისას კონვერტის განადგურებასთან ერთად ავტომატურად ხდება უკან დაბრუნება. სამიზნე ბირთვი `try_recv_from`-ით ან `drain_inbox`-ით იღებს `AdoptedSock<S>`-ს; სოკეტის ცხოვრების განმავლობაში დატვირთვის მრიცხველი შენარჩუნებულია, გუშაგის გათავისუფლების შემდეგ ამ ბირთვის მრიცხველი მცირდება ერთით და ნულდება, თუ სხვა კავშირები არ არის.

## ფაილების განლაგება

- `src/lib.rs`: მოდულების დეკლარაციები, crate root-ის რე-ექსპორტი, crate-ის დონის დოკუმენტაცია და გლობალური lint შეზღუდვები.
- `src/error.rs`: `MeshError`-ის შეცდომის ვარიანტები და `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` და per-core endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` და producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate`-ის ოთხმდგომარეობიანი კიდე და `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` და `hio_queue::Oneshot`-ზე დაფუძნებული `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` სიმეტრიული შარდირებული კონტეინერი, ორფაზიანი გაშვება და შესვლის გუშაგის სიცოცხლის ციკლი.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` და `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future-ის REMOTE შესრულებისა და per-core სოკეტების dispatch-ის სრული დემონსტრაცია.

## გამოყენება და ინტერფეისი

ქვემოთ სრულად შესრულებადი მაგალითი შეესაბამება `examples/spawn_dispatch.rs`-ს:

```rust
//! სამუშაო ბირთვზე ვუშვებთ `!Send` future-ს და ვანაწილებთ სოკეტებს mesh-ის ბირთვებს შორის.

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

/// დისტანციურად წარმოქმნილი სამუშაო ბირთვის მიმღები.
const SPAWN_CORE: usize = 0;

/// გამანაწილებლისთვის გადაცემული სოკეტების რაოდენობა.
const CONN_CNT: usize = 16;

/// გამანაწილებლის მიერ დაფარული ბირთვების რაოდენობა.
const CORE_CNT: usize = 3;

/// რგოლის ტევადობა: ყოველი განაწილებული სოკეტი ეტევა, და რიგის სავსეობის გამო უკან დაბრუნება არ მოხდება.
const RING_CAP: usize = CONN_CNT;

/// თითოეულ რაუნდში სამუშაო ნაკადის მიერ დამუშავებული სამუშაოებისა და დავალებების ბიუჯეტი.
const BUDGET: usize = 32;

/// ხაზოვანი სოკეტის სიმულაცია: არ არის `Copy`, ამიტომ განაწილებისას რეალური descriptor-ივით გადაადგილდება.
struct MockUnboundSock {
  /// ფაილის descriptor-ის შემცვლელი უნიკალური იდენტიფიკატორი.
  fd_id: usize,
}

/// სოკეტის იდენტიფიკატორიდან წარმოებული დეტერმინისტული თანამოსაუბრის მისამართი.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// უსაზღვრო არხით მხარდაჭერილი გაღვიძების handle.
///
/// ძილის ხელახალ შემოწმებასა და შეჩერებას შორის გაგზავნილი გაღვიძება რჩება რიგში, ამიტომ
/// სამუშაო ნაკადი არ დაიბლოკება უკვე მომხდარ შეტყობინებაზე.
#[derive(Clone)]
struct ParkWake {
  /// აღვიძებს უკვე შეჩერებულ სამუშაო ნაკადს.
  tx: Sender<()>,
}

impl ParkWake {
  /// ქმნის სამუშაო ნაკადისთვის კუთვნილ მიმღებ ბოლოსა და შესაბამის handle-ს.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ქმნის handle-ს ბირთვისთვის, რომელიც არასდროს იჩერებს თავს.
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

/// ლოკალური დავალების waker, რომელიც ხსნის მოსაცდელი ნაკადის შეჩერებას.
struct ThreadWake {
  /// ნაკადი, რომელიც დაბლოკილია `block_on`-ში.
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

/// გამომძახებელ ნაკადზე `fut`-ს ამუშავებს დასრულებამდე.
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

/// ერთი ბირთვისთვის აცლის წარმოქმნილ სამუშაოებსა და ლოკალურ დავალებებს, სანამ `stop` დაყენდება.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ჯერ რიგში მდგომ სამუშაოებს ასრულებს, შემდეგ კი ძილის კარიბჭის სრული ბარიერის ქვეშ
    // ხელახლა ამოწმებს შემომავალ ყუთსა და ლოკალურ რიგს, და მხოლოდ ამის შემდეგ უშვებს შეჩერებას.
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

/// `SPAWN_CORE`-ზე უშვებს `!Send` future-ს და ელოდება შედეგს.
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
    // ორი ლოკალური ცვლადი `Rc<Cell>` ამ future-ს ხდის `!Send`; ორივე მხოლოდ
    // სამუშაო ბირთვზე იქმნება და გამოიყენება, არასდროს — გამომძახებელ ნაკადზე.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // ათავისუფლებს შეჩერებულ სამუშაო ნაკადს, რათა მისმა ციკლმა დაინახოს გაჩერების დროშა.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ორმაგი შემთხვევითი არჩევანის სტრატეგიით ანაწილებს სიმულირებულ სოკეტებს და ამოწმებს დატვირთვის გათავისუფლებას.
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

  // ბირთვი 0 მოქმედებს როგორც მიმღები: ყოველი სოკეტი ორმაგი შემთხვევითი
  // სტრატეგიით შეირჩევა და მოძრაობს სამიზნე ბირთვის მიმართულ რგოლში.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ყოველი პორტი აცლის თავისი ბირთვისთვის გამიზნულ სოკეტებს.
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

  // მიღებული სოკეტების გაუქმება ათავისუფლებს ყველა გუშაგს და დატვირთვის ცხრილს ნულამდე აყვანს.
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

ბირთვებსშორისი კომუნიკაციის ორი გავრცელებული მიდგომა არსებობს: საერთო გლობალური რიგის გაზიარება ან ყოველი წყვილი ბირთვისთვის ცალკე არხის შექმნა. გაზიარებული რიგი მოითხოვს გლობალურ სინქრონიზაციას და რაც მეტია ბირთვი, მით უფრო იზრდება კონკურენცია; ცალკე არხები კონკურენციას ერთ წყვილ ბირთვამდე ზღუდავს, მაგრამ `core_cnt²` რგოლის სლოტების მეხსიერება შეიძლება ბევრად აღემატებოდეს ფაქტობრივ კომუნიკაციის მოცულობას. `hio_mesh` ინარჩუნებს ცალკე არხების უსაკეტო თვისებებს და ამავდროულად სლოტების გამოყოფას პირველ ჩაწერამდე გადებს: ფიქსირებული ღირებულებაა მხოლოდ `core_cnt²` რგოლის თავი და `core_cnt` გაღვიძების კარიბჭე, ხოლო ფაქტობრივი ღირებულება იზრდება აქტიურ მიმართულ წყვილებთან ერთად. უსაქმური ბირთვების წყვილები არც სლოტებს გამოყოფენ და არც ქეშის ხაზის კონკურენციას წარმოქმნიან.

ძილის კიდის დიზაინი გამომდინარეობს ორი მხარის ასიმეტრიული ხარჯებიდან. მწარმოებელი ყოველ შეტყობინებაზე მხოლოდ ერთხელ ასრულებს `light_barrier`-ს და ერთხელ კითხულობს მდგომარეობას; `CORE_RUNNING` ან `CORE_NOTIFIED` სამიზნე სისტემურ გამოძახებას არ იწვევს; მომხმარებელი ყოველი შეჩერებისას მხოლოდ ერთხელ ასრულებს `heavy_barrier`-ს და ძილის მდგომარეობაში შესვლის შემდეგ რიგის ხელახალი შემოწმებით ფარავს გამოტოვებული გაღვიძების ფანჯარას. მხოლოდ ის მწარმოებელი იძახებს backend-ის გაღვიძებას, რომელიც `CORE_SLEEPING`-იდან `CORE_PENDING`-მდე აცხადებს მოთხოვნას, და backend-ის მიღების შემდეგ მხოლოდ მაშინ ქვეყნდება `CORE_NOTIFIED`; წარუმატებლობისას უბრუნდება `CORE_SLEEPING`, და შემდგომი მწარმოებლის შეტყობინება ხელახლა იწყებს ამ გაღვიძებას. მწარმოებელი, რომელიც მოხვდება `CORE_PENDING`-ში მიმდინარე მოთხოვნაზე, დაელოდება მის დასრულებას და მერე გადაწყვეტს, ამიტომ არ არსებობს „მოთხოვნილი, მაგრამ არასოდეს მიწოდებული“ კიდე, რომელიც უკვე შეტყობინებულად ჩაითვლება. კარიბჭე თითო ბირთვისთვის დამოუკიდებლად ივსება ქეშის ხაზის ზომამდე, და ერთი მწარმოებლის შეტყობინება არ აუქმებს მეზობელი ბირთვის ძილის მდგომარეობას.

სოკეტების განთავსება two-choice random selection-ს იყენებს: ყოველ საშუალოდ ორი კერნოს relaxed count-ის read-ს აკეთებს და უფრო მსუბუქს ირჩევს, გლობალური lock არ არის საჭირო, არც ყველა კერნოს atomic snapshot-ი. `CoreLoadTable`-ის counters ერთმანეთისგან დამოუკიდებია, არჩევის შედეგი მხოლოდ placement hint-ია და არა sync point; რეალური სისწორე `OwnedConnGuard` უზრუნველყოფს, ring full, cancel და close envelope-ის destruct-ისას ზუსტად ერთი occupation-ის rollback-ს აკეთებს. selector-ის state port-თან ერთად საკუთარ კერნოზე რჩება, `PowerOfTwo` და `RoundRobin` constant time-ია, `LeastLoaded` ხარისხული სკანისაა.
