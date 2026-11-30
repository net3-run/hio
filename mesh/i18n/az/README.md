[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime-ının nüvələr arası rabitə qatı; ümumi yaddaşlı çoxnüvəli və iş parçacığına bağlı runtime-lar üçün nəzərdə tutulur. Hər nüvə cütü üçün istiqamətli tək istehsalçı–tək istehlakçı kanalı saxlayır, hər nüvə üçün xarici istehsalçıların paralel yazı edə biləcəyi inbox saxlayır və üç vəziyyətli yuxu kənarı vasitəsilə nüvələr arası oyanmağı koordinasiya edir.

Kanal və inbox üzərində iki alt sistem təklif olunur: `SockDispatcher` dinləmə tərəfində alınan qeyri-bağlı socket-ləri yüklərə görə nüvələrə paylayır; `SpawnHub` nüvə üzrə inbox qurur və `worker` və `client`-ə bölür, `SpawnClient::spawn_on` `!Send` future-u müəyyən nüvəyə yerləşdirib icra edir. Hər iki yol yalnız mülkiyyəti ötürür, tapşırıq vəziyyətini paylaşmır.

## Əsas xüsusiyyətlər

- Lənə ayrılma istiqamətli SPSC matrisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` yalnız `core_cnt²` ədəd `CachePad<LazySpscRing<T>>` başlığını ayrıdır, sahə massivləri ilk yazı zamanı ayrılır. Rabitə qurulmamış istiqamətli cütlər və istifadə olunmayan diaqonal sahə yaddaşını tutmur. `CachePad` x86_64 və aarch64-da 128 bayta əlverişlidir, qonşu istiqamətli cütlər keş sətirləri üçün mübahisə aparmır. Matris `!Sync`-dir, `split` hər nüvə üçün tək `CoreEndpoint` kənarını kəsir; kənar `Send`-dir, lakin `!Sync`, bu, hər halqada yalnız bir istehsalçı iş parçacığı və bir istehlakçı iş parçacığı olduğunu təmin edir.
- İstilaçı MPSC inbox: `MpscInbox<T>` hər qiymət üçün bir `#[repr(C)]` zərfi ayrıdır, keçid düyüsü sıfır sahəsində yerləşir, buna görə bir qeydiyyat yalnız bir qutuqlaşma ayrılması və bir gözləməsizin `swap`-ı tələb edir. Qeydiyyatda əvvəlcə gözləyən say artırılır, sonra keçid dərc edilir; yuxu kənarının yenidən yoxlanışı bağlanan elementləri buraxmır. İstehlakçı tərəfində `try_pop` `PopRes::Busy`-ə rast gəldikdə geri çəkilmə istifadə edir, boş dövrdə dönmür. İstehsalçı `MpscPush<'_, T>` vasitəsilə yazır, inbox öz `!Sync` qalır, tək istehlakçı məhdudiyyəti qüvvədə qalır.
- Üç vəziyyətli yuxu kənarı oyanması: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` üç vəziyyəti ilə hər iki tərəfi koordinasiya edir. İstehsalçı əvvəlcə mesajı dərc edir, `light_barrier` icra etdikdən sonra vəziyyəti oxuyur; yalnız `CORE_SLEEPING -> CORE_NOTIFIED` dar kənarı `RemoteWake`-i kernelə daxil etdirir. İstehlakçı `prepare_sleep` əvvəlcə yuxu vəziyyətinə keçir, `heavy_barrier` icra edir, sonra növbəni yenidən yoxlayır; həqiqətən iş olmadıqda yalnız o zaman askıya almağa icazə verir, askıya almadan qayıtdıqdan sonra `finish_sleep` çağırılır. `WakeMatrix<R>` hər nüvə üçün müstəqil keş sətirində düzülmüş bir qapı saxlayır; `new` ilə müstəqil qura bilər, `new_with_state` ilə icraçının `CoreState`-ini paylaşa bilər.
- Uzaqdan `!Send` future icrası: `SpawnClient::spawn_on` məhdudiyyəti `F: AsyncFnOnce() -> T + Send + 'static` və `T: Send + 'static`-dır; bağlanma mühiti və nəticə iş parçacığın arası keçməlidir, hədəf nüvə daxilində bağlanma tərəfindən qurulan future `!Send` ola bilər, `Rc`, `Cell`, `RefCell` saxlaya bilər. Hədəf nüvə iş parçacığı `CoreContext`-ə daxil olanda bağlanmanı icra edir və `try_spawn_local` vasitəsilə future-u təşkil edir; panik tutulur və `MeshError::TaskPanicked`-ə çevrilir. Nəticə `RemoteJoinHandle<T>` vasitəsilə qaytarılır; bu tutma tək qiymətli atom sahəsi əsaslanır, ilkin nüvədə, üçüncü nüvədə və ya xarici icraçıda gözləmək olar; tutmanın buraxılması yalnız gözləməni azad edir, tapşırığı ləğv etmir.
- Socket paylanması: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` nüvə sayını, halqa tutumunu, oyanma matrisini və seçmə siyasətini sabitləşdirir; `split` hər nüvə üçün bir `SockCorePort`, ortaq `Arc<CoreLoadTable>` və `Arc<WakeMatrix<R>>` verir. `CoreLoadTable` hər nüvə üçün keş sətirində düzülmüş bir `AtomicU32`-dır; `SelectPolicy::PowerOfTwo` yalnız iki rahat oxunuş edərək sabit müddətdə hədəfi seçir, `RoundRobin` porta məxsus kürsür istifadə edir, `LeastLoaded` xətti skan edir. Hər paylamada əvvəlcə `OwnedConnGuard::acquire` hədəf yükləmə sahəsini məşğul edir, halqa dolanda, ləğv və ya bağlanma zamanı zərfin parçalanması ilə avtomatik geri çəkilir. Hədəf nüvə `try_recv_from` və ya `drain_inbox` vasitəsilə `AdoptedSock<S>` alır; socket canlı olduğu müddətdə yükləmə sayı qorunur, qoruyucu buraxıldıqda həmin nüvənin sayı bir azalır, başqa bağlantı olmadıqda sıfıra düşür.

## Modul strukturu

- `src/lib.rs`: modul bəyanları, crate kök yenidən ixracı, crate səviyyəli sənədləşmə və global lint məhdudiyyətləri.
- `src/error.rs`: `MeshError`-ın hər uğursuzluq qolu və `Result<T>` alias-ı.
- `src/spsc.rs`: `MeshSpscMatrix` və hər nüvə üçün `CoreEndpoint` kənarı.
- `src/mpsc.rs`: `MpscInbox` və istehsalçı tutması `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` üç vəziyyətli kənarı və `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` və tək qiymətli qaytarma sahəsi.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` və `SelectPolicy`.
- `examples/spawn_dispatch.rs`: uzaqdan `!Send` future icrası və nüvə üzrə socket paylamasının tam nümayişi.

## İstifadə nümunəsi

Aşağıdakı tam icra oluna bilən nümunə `examples/spawn_dispatch.rs`-ə uyğundur:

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

## Dizayn fonu

Nüvələr arası rabitə üçün iki ümumi yanaşma var: bir qlobal növbəni paylaşmaq və ya hər nüvə cütü üçün müstəqil kanal qurmaq. Qlobal növbə global sinxronizasiya tələb edir, nüvələr artdıqca mübahisə ağırlaşır; müstəqil kanallar mübahisəni bir nüvə cütləri arasında məhdudlaşdırır, lakin `core_cnt²` halqanın sahə yaddaşı real rabitə həcmindən xeyli artıq ola bilər. `hio_mesh` müstəqil kanalların kilit-siz xüsusiyyətini qoruyur, eyni zamanda sahə ayrılmasını ilk yazıya əhəlir: sabit xərc yalnız `core_cnt²` halqa başlığı və `core_cnt` oyanma qapısıdır, real xərc aktiv istiqamətli cütlərlə artır. Boşda duran nüvə cütləri nə sahə ayrır, nə də keş sətiri mübahisəsi yaradır.

Yuxu kənarı dizaynı hər iki tərəf üçün simmetrik olmayan xərclərə yönəldilir. İstehsalçı hər mesajda yalnız bir `light_barrier` və bir vəziyyət oxunuşu icra edir; işlək və ya artıq bildirmiş hədəflər sistem çağırmasını təşəvvüz etmir. İstehlakçı hər askıya almada yalnız bir `heavy_barrier` icra edir və yuxu vəziyyətinə keçdikdən sonra növbəni yenidən yoxlayaraq itkin oyanma pəncərəsini möhürləyir. Yalnız həqiqətən `CORE_SLEEPING -> CORE_NOTIFIED` kənarını keçən mesajlar backend oyanmasını çağırır, buna görə yüksək axın yolu istifadəçi rejimində qalır, boşda duran yol isə kernel xərclərini ödəyir. Qapılar nüvə üzrə müstəqil keş sətirlərində doldurulur, bir istehsalçının bildirişi qonşu nüvənin yuxu vəziyyətini təkid etmir.

Socket yerləşdirməsi ikincili təsadüfi seçimdən istifadə edir: hər dəfə yalnız iki nüvənin rahat sayını oxuyub yüngül olanı seçir, global kilid tələb etmir, bütün nüvələrin atom surətini tələb etmir. `CoreLoadTable` sayğaçları müstəqildir, seçmə nəticəsi yalnız yerləşdirmə işarəsi, sinxronizasiya nöqtəsi deyil; həqiqi düzgünlük `OwnedConnGuard` tərəfindən təmin edilir, halqa dolması, ləğv və bağlanma zərfin parçalanması zamanı bir məşğuliyyəti dəqiq geri çəkir. Seçici vəziyyəti portla birlikdə bu nüvədə qalır, `PowerOfTwo` və `RoundRobin` sabit müddətdir, `LeastLoaded` xətti skandırır.
