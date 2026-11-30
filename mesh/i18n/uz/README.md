[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime uchun yadrolararo muloqot qatlami, umumiy xotiralik koʻp yadroli va thread bogʻlangan runtime larni nishon qiladi. U har bir yadro jujligi uchun yoʻnalishli yagona ishlab chiqaruvchi–yagona isteʼmolchi kanalini saqlab turadi, har bir yadro uchun tashqi ishlab chiqaruvchilar bir vaqtda yozish mumkin boʻlgan kirish qutisini taʼminlaydi va uch holatli uyqu chegarasi orqali yadrolararo uygʻotishni muvozanatlaydi.

Kanal va kirish qutilarining ustida ikkita yostema taqdim etiladi: `SockDispatcher` eshuvchi tomondan qabul qilingan bogʻlanmagan soketlarni yuk boʻyicha yadroqlarga taqsimlaydi; `SpawnHub` yadro boʻyicha kirish qutisini tashkil qilib worker va client ga ajratadi, `SpawnClient::spawn_on` esa `!Send` future ni belgilangan yadroga joʻnatib bajaradi. Ikkala yoʻnalish ham faqat egasini oʻtkazadi, vazifa holatini umuman baham koʻrmaydi.

## Asosiy xususiyatlar

- Kechiktirilgan ajratiladigan yoʻnalishli SPSC matritsasi: `MeshSpscMatrix::new(core_cnt, ring_cap)` faqat `core_cnt²` ta `CachePad<LazySpscRing<T>>` sarlavhasini ajratadi, slot massivlari birinchi yozilish paytida ajratiladi. Muloqot qilmagan yoʻnalishli jujliklar va ishlatilmagan diagonallar slot xotirasini band qilmaydi. `CachePad` x86_64 va aarch64 da 128 baytga moslanadi, qoʻshni yoʻnalishli jujliklar kaxera qatorlari uchun raqobat qilmaydi. Matritsa `!Sync` hisoblanadi, `split` yadro boʻyicha yagona `CoreEndpoint` ni ajratib oladi; endpoint `Send` boʻlib, `!Sync` emas, shu orqali har bir halqa uchun bitta ishlab chiqaruvchi thread va bitta isteʼmolchi thread taʼminlanadi.
- Invasiv MPSC kirish qutisi: `MpscInbox<T>` har bir qiymat uchun bitta `#[repr(C)]` konvertini ajratadi, tarmoq tuguni nolda joylashgan, shuning uchun bitta navbatga qoʻshish faqat bitta qutilash ajratishi va bitta kutilmas `swap` ni oʻz ichiga oladi. Navbatga qoʻshish avval kutilayotgan sonini oshiradi, soʻngra havolani joylashtiradi; uyqu chegarasi qayta tekshiruvi tarmoqqa ulanayotgan elementni oʻtkazib yubormaydi; isteʼmolchi tomonidagi `try_pop` `PopRes::Busy` ga duch kelsa orqaga tortilishni qoʻllaydi, boʻsh aylanmaydi. Ishlab chiqaruvchi `MpscPush<'_, T>` orqali yozadi, kirish qutisi oʻzi `!Sync` boʻlib qoladi, yagona isteʼmolchi cheklovi amal qiladi.
- Uch holatli uyqu chegarasi uygʻotishi: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` uch holat orqali ikkala tomonni muvozanatlaydi. Ishlab chiqaruvchi avval xabarni joylashtiradi, `light_barrier` ni bajarib soʻngra holatni oʻqiydi; faqat `CORE_SLEEPING -> CORE_NOTIFIED` bu tor chegara `RemoteWake` ni chaqirib yadroga kiradi. Isteʼmolchi `prepare_sleep` avval uyqu holatiga oʻtadi, `heavy_barrier` ni bajaradi, soʻngra navbatni qayta tekshiradi, faqat haqiqatan ham ish boʻlmagun suspendga ruxsat beriladi; suspend qaytgan soʻng `finish_sleep` chaqiriladi. `WakeMatrix<R>` har bir yadro uchun mustaqil kaxera qatoriga moslangan eshikni saqlaydi, `new` orqali mustaqil holat qurish yoki `new_with_state` orqali ijrochi `CoreState` ni baham koʻrish mumkin.
- Uzoqdan `!Send` future ni bajarish: `SpawnClient::spawn_on` cheklovi `F: AsyncFnOnce() -> T + Send + 'static` va `T: Send + 'static`, closure muhit va chiqish maʼlumotlari threadlar orasida oʻtishi kerak, closure maqsad yadrosi ichida qurilgan future `!Send` boʻlishi mumkin, `Rc`, `Cell`, `RefCell` ni ushlab turishi mumkin. Maqsad yadro thread `CoreContext` ga kirgach closure ni bajaradi va `try_spawn_local` orqali future ni rejalashtiradi; panic ushlab olinib `MeshError::TaskPanicked` ga aylantiriladi. Natija `RemoteJoinHandle<T>` orqali qaytariladi, bu handle yagona qiymatli atomar slotga asoslangan, asl yadroda, uchinchil yadroda yoki tashqi ijrochida kutish mumkin; handle ni tashlash faqat kutishni bekor qiladi, vazifani bekor qilmaydi.
- Soket taqsimoti: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` yadro soni, halqa hajmi, uygʻotish matritsasi va tanlov strategiyasini qatʼiy sabitlashtiradi, `split` har yadro uchun bitta `SockCorePort`, baham koʻriladigan `Arc<CoreLoadTable>` va `Arc<WakeMatrix<R>>` beradi. `CoreLoadTable` har yadro uchun kaxera qatoriga moslangan `AtomicU32` hisoblanadi; `SelectPolicy::PowerOfTwo` faqat ikkita boʻshoq oʻqishni bajarib maqsadni doimiy vaqt ichida tanlaydi, `RoundRobin` port xususiy kursorni qoʻllaydi, `LeastLoaded` chiziqli skanerlashni bajaradi. Har bir taqsimotda avval `OwnedConnGuard::acquire` maqsad yuk slotini band qiladi, halqa toʻlganda, bekor qilishda yoki yopishda konvert parchalanishi bilan avtomatik orqaga qaytariladi. Maqsad yadro `try_recv_from` yoki `drain_inbox` orqali `AdoptedSock<S>` ni oladi, soket yashash davrida yuk hisobi saqlanadi, guard boʻshatilganda shu yadro hisobi bittaga kamayadi, boshqa ulanish boʻlmasa nolga qaytadi.

## Modul tuzilishi

- `src/lib.rs`: modul deklaratsiyalari, crate ildiz qayta eksporti, crate darajasidagi hujjatlar va global lint cheklovlari.
- `src/error.rs`: `MeshError` ning har xil muvaffaqatsizlik tarmoqlari va `Result<T>` sinonimi.
- `src/spsc.rs`: `MeshSpscMatrix` va yadro uchun endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` va ishlab chiqaruvchi handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` uch holatli chegarasi va `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` va yagona qiymatli qaytarish sloti.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` va `SelectPolicy`.
- `examples/spawn_dispatch.rs`: uzoqdan `!Send` future ni bajarish va yadro boʻyicha soket taqsimoti toʻliq namoyishi.

## Foydalanish namunasi

Quyidagi toʻliq ishlaydigan namunachi kod `examples/spawn_dispatch.rs` ga mos keladi:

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

## Dizayn asoslari

Yadrolararo muloqotda ikkita koʻp uchraydigan usul mavjud: umumiy global navbatni baham koʻrish yoki har bir yadro jujligi uchun mustaqil kanal yaratish. Umumiy navbat global sinxronizatsiyani talab qilinadi, yadrolar soni oshgan sayin raqobat kuchayadi; mustaqil kanallar raqobatni bitta yadro jujlisi orasida cheklaydi, lekin `core_cnt²` tadanib halqa slot xotirasi amaldagi muloqot hajmidan ancha oshishi mumkin. `hio_mesh` mustaqil kanallarning qulflisiz xususini saqlab qoladi, shu bir vaqtda slot ajratilishini birinchi yozilishga oʻtkazadi: doimiy xarajat faqat `core_cnt²` tadanib halqa sarlavhasi va `core_cnt` tadanib uygʻotish eshiklaridan iborat, amaliy xarajat faol yoʻnalishli jujliklar soni bilan oshadi. Boʻsh turgan yadro jujlari na slot ajratmaydi, na kaxera qatori raqobatini keltirib chiqarmaydi.

Uyqu chegarasi dizayni ikkala tomondagi xarajat asimmetriyasiga qaratilgan. Ishlab chiqaruvchi har bir xabar uchun faqat bitta `light_barrier` va bitta holat oʻqishini bajaradi, ishlayotgan yoki xabarlangan maqsad tizim chaqirusi yuzaga keltirmaydi; isteʼmolchi har bir suspendda faqat bitta `heavy_barrier` ni bajaradi va uyqu holatiga kirgach navbatni qayta tekshirib yoʻqolgan uygʻotish oynasini yopib qoʻyadi. Faqat haqiqatan ham `CORE_SLEEPING -> CORE_NOTIFIED` ni oʻtgan xabarlar orqaga uygʻotishni chaqiradi, shu tufayli yuqori oqim yoʻli foydalanuvchi holatda qoladi, boʻsh yoʻl faqat shu payt yadro xarajatini tortadi. Eshik yadro boʻyicha mustaqil kaxera qatorini toʻldiradi, bitta ishlab chiqaruvchini xabarnomasi qoʻshni yadro uyqu holatini bekor qilmaydi.

Soket joylashuvi ikkilik tasodifiy tanlovdan foydalanadi: har marta faqat ikkita yadro boʻshoq hisobini oʻqib eng yengilini tanlaydi, global qulf kerak emas, barcha yadroqlarning atomar snap-shot ham kerak emas. `CoreLoadTable` hisoblagichlari har biri mustaqil, tanlov natijasi faqat joylashtirish koʻrsatmasi boʻlib, sinxron nuqta emas; haqiqiy toʻgʻrilikni `OwnedConnGuard` taʼminlaydi, halqa toʻlish, bekor qilish va yopish konvert parchalanishi bilan aniq bir band qilishni orqaga qaytaradi. Tanlovchi holati port bilan bu yadroda qoladi, `PowerOfTwo` va `RoundRobin` doimiy vaqt, `LeastLoaded` chiziqli skanerlash.
