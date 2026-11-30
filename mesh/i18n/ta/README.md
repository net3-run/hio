[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio இயங்குநேரத்தின் கிளாஸ்கோர் தொடர்பு அடுக்கு, பகிர்ந்த நினைவகம் பலகோர் மற்றும் நூல் கட்டுநேர இயங்குநேரங்களிற்கானது. அது ஒவ்வொரு கோர் ஜோடிக்கும் ஒரு திசையுள்ள ஒற்றை உற்பத்தியாளர் ஒற்றை நுகர்வோர் சேனலை வைத்திருக்கிறது, ஒவ்வொரு கோருக்கும் வெளி உற்பத்தியாளர்கள் சங்கிலி எழுதுவதற்கான ஒரு வரவுப்பெட்டியை வைத்திருக்கிறது, மூன்று நிலை உறங்கு விளிம்புகளால் கிளாஸ்கோர் விழிப்புகளை ஒழுங்குபடுத்துகிறது.

சேனல்களும் வரவுப்பெட்டிகளும் அடிப்படையில் இரு உட்துறைகளை வழங்குகிறது: `SockDispatcher` கேட்பு பக்கம் பெறும் இணைக்கப்படாத சோக்கெட்டுகளை பதிவு அடிப்படையில் கோர்களுக்குப் பகிர்கிறது; `SpawnHub` கோர் அடிப்படையில் வரவுப்பெட்டிகளை உருவாக்கி worker மற்றும் client ஆகப் பிரிக்கிறது, `SpawnClient::spawn_on` `!Send` future-ஐ குறிப்பிட்ட கோரில் இயக்கவரிசைப்படுத்துகிறது. இரு卡路களும் சொந்தாமை மட்டுமே பரிமாற்றம் செய்கின்றன, பணி நிலையை பகிர்வதில்லை.

## முக்கிய சிறப்புகள்

- தாமதப் பகிர்வு திசையுள்ள SPSC அணி: `MeshSpscMatrix::new(core_cnt, ring_cap)` மட்டுமே `core_cnt²` `CachePad<LazySpscRing<T>>` தலைகளைப் பகிர்கிறது, குறிப்பு அரவிகள் முதல் எழுதும்போது மட்டுமே பகிரப்படுகின்றன. தொடர்பு செய்யப்படாத திசை ஜோடிகள் மற்றும் பயன்படுத்தப்படாத விட்டக்கோடுகள் குறிப்பு நினைவகத்தை எடுப்பதில்லை. `CachePad` x86_64 மற்றும் aarch64 இல் 128 பைட் துருவப்படுத்தப்படுகிறது, அருகிலுள்ள திசை ஜோடிகள் ஒன்றையொன்று காஷ் வரி போட்டியில் இழுக்கவில்லை. அணி `!Sync`, `split` ஒவ்வொரு கோரிலும் தனித்தனியான `CoreEndpoint` வெட்டுகிறது; முனை `Send` ஆனால் `!Sync`, ஒவ்வொரு மாதிலும் ஒரு உற்பத்தியாளர் நூலும் ஒரு நுகர்வோர் நூலும் மட்டுமே உறுதிசெய்யப்படுகிறது.
- நுழைவு MPSC வரவுப்பெட்டி: `MpscInbox<T>` ஒவ்வொரு மதிப்பிற்கும் ஒரு `#[repr(C)]` மூடிமடக்கு ஒதுக்குகிறது, இணை உறுப்பு புலம் பூஜ்ஜியத்தில் உள்ளது, எனவே ஒரு வரிசைப்படுத்தலுக்கு ஒரு வடிவமைப்புப் பகிர்வு மற்றும் ஒரு காத்திருக்காத `swap` மட்டுமே. வரிசைப்படுத்தல் முதலில் காத்திருக்கும் எண்ணிக்கையை அதிகரித்து பின்னர் இணையை வெளியீடு செய்கிறது, உறங்கு விளிம்பின் மறுபரிசீலனை இணைக்கப்படும் உருளைகளை விட்டுக்கொடுக்காது; நுகர்வு முனையின் `try_pop` `PopRes::Busy` சந்திக்கும்போது திடுக்கிடுதல் செய்கிறது, சுனியில் சுழலவில்லை. உற்பத்தியாளர் `MpscPush<'_, T>` மூலம் எழுதுகிறார், வரவுப்பெட்டி தன்self `!Sync` ஆக இருக்கிறது, ஒற்றை நுகர்வோர் கட்டுப்பாடு உறுதிசெய்யப்படுகிறது.
- மூன்று நிலை உறங்கு விளிம்பு விழிப்பு: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` மூன்று நிலைகளில் இருபுறமும் ஒழுங்குபடுத்துகிறது. உற்பத்தியாளர் முதலில் செய்தியை வெளியீடு செய்கிறார், `light_barrier` இயற்றிய பிறகு நிலையைப் படிக்கிறார்; `CORE_SLEEPING -> CORE_NOTIFIED` இந்த நேர விளிம்பு மட்டுமே `RemoteWake` மூலம் கெர்னல் க்குள் செல்ல கால் செய்யப்படும். நுகர்வோர் `prepare_sleep` முதலில் உறங்கு நிலைக்குள் செல்கிறார், `heavy_barrier` இயக்குகிறார், பின்னர் வரிசையை மறுபரிசீலனை செய்கிறார், உண்மையில் வேலை இல்லையே என்றால் மட்டுமே தள்ளிவைக்க அனுமதிக்கிறார்; தள்ளிவைப்பு திரும்பிய பிறகு `finish_sleep` கால் செய்யப்படுகிறது. `WakeMatrix<R>` ஒவ்வொரு கோருக்கும் தனித்தனியான காஷ் வரி துருவப்படுத்தப்பட்ட கதவை வைத்திருக்கிறது, `new` மூலம் தனித்தனியாக நிலை உருவாக்க முடியும், `new_with_state` மூலம் இயக்கனின் `CoreState` பகிர முடியும்.
- தூர இயக்கம் `!Send` future: `SpawnClient::spawn_on` கட்டுப்பாடுகள் `F: AsyncFnOnce() -> T + Send + 'static` மற்றும் `T: Send + 'static`, மூட்டை சூழல் மற்றும் வெளியீடு நூல்களுக்கு இடையே கடக்க வேண்டும், குறிப்பு கோரில் உருவாக்கப்பட்ட future `!Send` ஆக இருக்கலாம், `Rc`, `Cell`, `RefCell` வைத்திருக்கலாம். குறிப்பு கோர் நூல் `CoreContext` க்குள் சென்ற பிறகு மூட்டையை இயக்குகிறது, `try_spawn_local` மூலம் future வரிசைப்படுத்துகிறது; panic கைவிடப்பட்டு `MeshError::TaskPanicked` ஆக மாற்றப்படுகிறது. முடிவு `RemoteJoinHandle<T>` மூலம் திருப்பப்படுகிறது, இந்தக் கைது ஒரு மதிப்பு அணு குறிப்பு அடிப்படையில், முதல் கோரில், மூன்றாம் கோரில் அல்லது வெளி இயக்கனில் காத்திருக்க முடியும்; கைது தள்ளப்படுவது காத்திருப்பைத் தளர்த்தும் மட்டுமே, பணியை ரத்து செய்யாது.
- சோக்கெட் பகிர்வு: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` கோர் எண்ணிக்கை, வளைய எண், விழிப்பு அணி மற்றும் தேர்வுக் கொள்கையை நிலைபேரிக்கு வைக்கிறது, `split` ஒவ்வொரு கோருக்கு ஒரு `SockCorePort`, பகிர்ந்த `Arc<CoreLoadTable>` மற்றும் `Arc<WakeMatrix<R>>` வழங்குகிறது. `CoreLoadTable` ஒவ்வொரு கோருக்கு ஒரு காஷ் வரி துருவப்படுத்தப்பட்ட `AtomicU32`; `SelectPolicy::PowerOfTwo` இரண்டு தளர்படிவுகள் மட்டுமே படித்து மாறிலி நேரத்தில் குறிப்பைத் தேர்ந்தெடுக்கிறது, `RoundRobin` முனை தனிப்பட்ட சுட்டியைப் பயன்படுத்துகிறது, `LeastLoaded` நேர்கோடு ஸ்கேன் செய்கிறது. ஒவ்வொரு பகிர்விலும் முதலில் `OwnedConnGuard::acquire` குறிப்பு பதிவு குறிப்பை நிரப்புகிறது, வளைய நிரம்புதல், ரத்து அல்லது மூடல் நேரத்தில் மூடிமடக்கு அழிவில் தானாகவே திருப்பப்படுகிறது. குறிப்பு கோர் `try_recv_from` அல்லது `drain_inbox` மூலம் `AdoptedSock<S>` பெறுகிறது, சோக்கெட் உயிருள்ள நேரம் பதிவு எண்ணிக்கை தொடர்கிறது, காவல் வெளியிடப்பட்ட பிறகு அந்தக் கோரின் எண்ணிக்கை ஒன்று குறைக்கப்படுகிறது, மற்ற தொடர்புகள் இல்லையே என்றால் பூஜ்ஜியமாகிறது.

## மட்டு அமைப்பு

- `src/lib.rs`: மட்டு அறிமுகங்கள், crate வேர் மறுமொழிப்புகள், crate அளவு ஆவணம் மற்றும் தளர்வு lintக் கட்டுப்பாடுகள்.
- `src/error.rs`: `MeshError` க்கு ஒவ்வொரு தோல்வி கிளையையும் மற்றும் `Result<T>` அடையாளத்தையும்.
- `src/spsc.rs`: `MeshSpscMatrix` மற்றும் ஒவ்வொரு கோர் முனை `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` மற்றும் உற்பத்தியாளர் கைது `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` மூன்று நிலை விளிம்பு மற்றும் `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` மற்றும் ஒரு மதிப்பு திருப்பக் குறிப்பு.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` மற்றும் `SelectPolicy`.
- `examples/spawn_dispatch.rs`: தூர இயக்கம் `!Send` future மற்றும் கோர் அடிப்படையில் சோக்கெட் பகிர்வு முழுமையான காட்சி.

## பயன்பாட்டு மாதிரி

பின்வரும் முழுமையான இயக்கக்கூடிய மாதிரி `examples/spawn_dispatch.rs` க்கு ஏற்பட்டது:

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

## வடிவமைப்பு பின்னணி

கிளாஸ்கோர் தொடர்புக்கு இரண்டு பொதுவான வழிகள் உள்ளன: ஒரு உலகளாவிய வரிசையைப் பகிர அல்லது ஒவ்வொரு கோர் ஜோடிக்கும் தனி சேனலை உருவாக்க. உலகளாவிய வரிசை உலகளாவிய ஒத்துழைப்பைத் தேவைப்படுகிறது, கோர்கள் அதிகரிக்க அதிகரிக்க போட்டி கனமாகிறது; தனி சேனல்கள் போட்டியை ஒரு கோர் ஜோடியுக்குள் கட்டுப்படுத்துகின்றன, ஆனால் `core_cnt²` மாதங்களின் குறிப்பு நினைவகம் உண்மையான தொடர்பு அளவை விடக் குறிப்பிடத்தக்கமாக அதிகமாக இருக்கலாம். `hio_mesh` தனி சேனல்களின் தடையற்ற பண்பை வைத்திருக்கிறது, அதே சமயம் குறிப்பு பகிர்வை முதல் எழுதும்போதுவரை தாமதிக்கிறது: நிலையான செலவு `core_cnt²` மாத தலைகள் மற்றும் `core_cnt` விழிப்பு கதவுகள் மட்டுமே, உண்மையான செலவு செயல்படும் திசை ஜோடிகளுடன் வளர்கிறது. விடுப்பில் உள்ள கோர் ஜோடிகள் குறிப்புகளைப் பகிரவதில்லை, காஷ் வரி போட்டியையும் உருவாக்குவதில்லை.

உறங்கு விளிம்பின் வடிவமைப்பு இருபுறமும் செலவு அசமச்சீருக்கு அமைந்துள்ளது. உற்பத்தியாளர் ஒவ்வொரு செய்தியிலும் ஒரு `light_barrier` மற்றும் ஒரு நிலைப் படிப்பு மட்டுமே இயக்குகிறார், இயக்கநிலையில் அல்லது தெரிவிக்கப்பட்ட குறிப்பானது அமைப்பு அழைப்பைத் தூண்டாது; நுகர்வோர் ஒவ்வொரு தள்ளிவைப்பிலும் ஒரு `heavy_barrier` மட்டுமே இயக்குகிறார், உறங்கு நிலைக்குள் சென்ற பிறகான வரிசை மறுபரிசீலனை விழிப்பைத் தவற விடும் ஜன்னலை மூடுகிறது. `CORE_SLEEPING -> CORE_NOTIFIED` விளிம்பை உண்மையில் عبُر செய்த செய்திகள் மட்டுமே பின்னணி விழிப்பை அழைக்கின்றன, எனவே அதிக பரிமாற்றப் பாதை பயனாளி நிலையில் இருக்கிறது, விடுப்பு பாதை மட்டுமே கெர்னல் செலவைச் செலுத்துகிறது. கதவுகள் கோர் அடிப்படையில் தனி காஷ் வரிகளை நிரப்புகின்றன, ஒரு உற்பத்தியாளரின் அறிவிப்பு அருகிலுள்ள கோரின் உறங்கு நிலையைத் தவறுபயன்படுத்தாது.

சோக்கெட் நிலைமை இரண்டாம் நிலை சீரற்ற தேர்வைப் பயன்படுத்துகிறது: ஒவ்வொரு முறையும் இரண்டு கோரின் தளர்படிவுகள் மட்டுமே படித்து எளியவையைத் தேர்ந்தெடுக்கிறது, உலகளாவிய பூட்டு தேவையில்லை, அனைத்து கோரகளின் அணு உருப்படிகளும் தேவையில்லை. `CoreLoadTable` க்கு ஒவ்வொரு எண்ணிக்கையும் தனித்தனியானது, தேர்வு முடிவு நிலைமை உத்தாராணி மட்டுமே ஒத்துழைப்பு முன்னிலையன்று; உண்மையான துல்லியம் `OwnedConnGuard` மூலம் உறுதிசெய்யப்படுகிறது, வளைய நிரம்புதல், ரத்து மற்றும் மூடல் மூடிமடக்கு அழிவில் துல்லியமாக ஒரு நிரப்பலைத் திருப்புகிறது. தேர்விடையாள் நிலை முனையுடன் இந்த கோரில் இருக்கிறது, `PowerOfTwo` மற்றும் `RoundRobin` மாறிலி நேரம், `LeastLoaded` நேர்கோடு ஸ்கேன்.
