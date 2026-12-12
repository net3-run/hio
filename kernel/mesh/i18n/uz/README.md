# hio_mesh

hio ish vaqti yadro-ari kommunikasiya qatlami, umumaqaror xotirali koʻpyadroli va xulga bogʻlangan ish vaqtlari uchun moʻljallangan. U har bir yadro juftligi uchun yoʻnalishli yagona ishlab chiqaruvchi–yagona isteʼmolchi kanali, har bir yadro uchun tashqi ishlab chiqaruvchilar bir vaqtda yozib olishi mumkin boʻlgan kutub va yadro-ari uygʻotishni muvofiqlashtirish uchun uxlash qirralaridan foydalanadi.

Kanallar va kutublar ustida uchta yostirmani taqdim etadi: `SockDispatcher` dinelayotgan tomonda olingan bogʻlanmagan soketlarni yuk boʻyicha yadrolarga tarqatadi; `SpawnHub` har bir yadro uchun kutub yaratadi va uni worker va client ga boʻlishadi, `SpawnClient::spawn_on` `!Send` kelajaklarni belgilangan yadroda bajarish uchun yetkazadi; `Sharded<T>` har bir yadro uchun ixtisoslashtirilgan xulda `!Send` xizmat namunasini saqlaydi va yadro-ari chaqiruv kirish nuqtalarini taqdim etadi. Barcha bu yoʻllar faqat egalikni uzlaydi, vazifa holatini umumaqaror qilmaydi.

## Asosiy xususiyatlar

- Kechiktirilgan ajratiladigan yoʻnalishli SPSC matritsasi: `MeshSpscMatrix::new(core_cnt, ring_cap)` faqat `core_cnt²` ta `CachePad<LazySpscRing<T>>` sarlavhasini ajratadi, slot massivlari birinchi yozilish paytida ajratiladi. Muloqot qilmagan yoʻnalishli jujliklar va ishlatilmagan diagonallar slot xotirasini band qilmaydi. `CachePad` x86_64 va aarch64 da 128 baytga moslanadi, qoʻshni yoʻnalishli jujliklar kaxera qatorlari uchun raqobat qilmaydi. Matritsa `!Sync` hisoblanadi, `split` yadro boʻyicha yagona `CoreEndpoint` ni ajratib oladi; endpoint `Send` boʻlib, `!Sync` emas, shu orqali har bir halqa uchun bitta ishlab chiqaruvchi thread va bitta isteʼmolchi thread taʼminlanadi.
- Boʻlimlangan qutulisiz MPSC kutubi: `MpscInbox<T>` qiymatlarni toʻgʻridan-toʻgʻri `hio_queue::MpscSeg<T>` orqali saqlaydi, birinchi joylashtirishdan oldin ajratish boʻlmaydi, barqaror oqim 64 oʻrinli bloklarni qayta ishlatadi va ikkita zaxira blokni saqlab qoladi, har bir xabar uchun alohida quti oʻxshatishni toʻxtatadi. Joylashtirish avval `pending_cnt.fetch_add(1, Release)` ni bajaradi, keyin qiymatni yozadi, uxlash qirrasi qayta tekshiruvida eʼlon qilinayotgan elementlarni oʻtkazib yubormaydi; `try_pop` olishdan keyin `fetch_sub(1, AcqRel)` ni bajaradi, band boʻlib eʼlon qilinmagan elementlarga uchraganda boʻsh aylanish oʻrniga orqaga chekinadi, `trim_spare` zaxira bloklarni qaytarish mumkin. Ishlab chiqaruvchi `MpscPush<'_, T>` orqali yozadi, kutubning oʻzi `!Sync` boʻlib qoladi, yagona isteʼmolchi cheklovi saqlanadi.
- Uxlash qirrasi uygʻotish: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` toʻrt holat orqali ikkala tomonni muvofiqlashtiradi, holat mashinasi `hio_queue::SleepGate` ni qayta ishlatadi va bajariuvchi hamda boshqa hio komponentlari bilan bir xil Dekker qirrasi hosil qiladi. Ishlab chiqaruvchi avval xabar eʼlon qiladi, `light_barrier` ni bajarib holatni oʻqiydi; faqat `CORE_SLEEPING -> CORE_PENDING` tor qirrasi `RemoteWake` ni yadroga kirish uchun chaqiradi, orqa tomon qabul qilgandan keyin `CORE_NOTIFIED` ni belgilaydi. `CORE_PENDING` ga uchragan ishlab chiqaruvchi bu daʼvo yakunlanishini kutinga olib, yetkazilmagan daʼvoni bildirilgan deb hisoblamaydi; uygʻotish muvaffaqiyatsiz boʻlsa qirra `CORE_SLEEPING` ga qaytariladi, keyingi ishlab chiqaruvchi (yoki chaqiruvchi qayta urinilishi) uygʻotishni qayta boshlaydi. Isteʼmolchi `prepare_sleep` avval uxlash holatiga kiradi (bu amaliyot toʻliq jarayon yozish buferini tozalashni oʻz ichiga oladi), soʻnra navbatni qayta tekshiradi, faqat haqiqatan ishlarsiz boʻlsa toʻxtatishga ruxsat beradi; toʻxtatish qaytishidan keyin `finish_sleep` ni chaqiradi. `WakeMatrix<R>` har bir yadro uchun mustaqil kechirish-satri moslashtirilgan eshik saqlaydi, `new` orqali mustaqil holat yaratish mumkin, yoki `new_with_state` orqali bajariuvchi `CoreState` ni umumaqaror qilish mumkin.
- Masofadan `!Send` kelajaklarni bajarish: `SpawnClient::spawn_on` cheklovlari `F: AsyncFnOnce() -> T + Send + 'static` va `T: Send + 'static` hisoblanadi, taniq atma muhiti va chiqish xul orqali oʻtishi kerak, maqsad yadrosida qurilgan kelajak `!Send` boʻlishi mumkin, `Rc`, `Cell`, `RefCell` ni saqlashi mumkin. Maqsad yadrosi xul `CoreContext` ga kirgandan soʻng taniq amalni bajaradi va `try_spawn_local` orqali kelajakni jadvalga qoʻyadi; paniklar ushlanib `MeshError::TaskPanicked` ga aylantiriladi. Natijalar `RemoteJoinHandle<T>` orqali qaytariladi, bu qoʻliq `hio_queue::Oneshot` qulflashsiz yagona qiymat kanali asosida qurilgan, maqsad yadrosi natijani eʼlon qilishda qulf ishlamaydi, asl yadroda, uchinchi yadroda yoki tashqi bajariuvchida kutish mumkin; qoʻliqni tashlash faqat kutishni bekor qiladi, vazifani bekor qilmaydi.
- Simmetrik parchali konteyner: `Sharded<T>` har bir yadro uchun ixtisoslashtirilgan xulda `!Send` xizmat namunasini quradi, `invoke_on` / `invoke_on_all` / `map_reduce` yadro-ari chaqiruvlarni bajaradi va natijalarni toʻplashadi, `stop` avval vazifalarni boʻshatadi, soʻnra bittadan qayta ishlaydi. `invoke_on` faqat bitta uygʻotish yuboradi: vazifa joylashtirilgandan soʻng parchaning oʻzining ildiz uygʻotgichi maqsad `Future` ni belgilab, siklni uygʻotadi; parcha sikli va toʻxtatish belgisi bir xil qulflashsiz uygʻotish slotini umumaqaror qiladi, eski uygʻotgichni almashtirish faqat eski quti yopilgan zanjirga osadi, slot bekor boʻlgunicha boʻshatilmaydi. `start_with_arg` har bir yadro uchun parametrlarni qabul qiladi, `start_with_enter` haydashchi oʻrnatilgandan keyin ishchi xul bilan yengunicha hayot doimiy kirish qoʻrigʻini oʻrnatadi, `init` va barcha chaqiruvlarni qamrab oladi; `start_with_enter_tick` parcha bajariuvchisi chaqiruvchi ish vaqti taymer tiklari boʻyicha harakatlanishini taʼminlaydi.
- Soketlarni tarqatish: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` yadrolar sonini, halqa sigʻimini, uygʻotish matritsasini va tanlash strategiyasini qatʼiy belgilaydi, `split` har bir yadroga `SockCorePort`, umumaqaror `Arc<CoreLoadTable>` va `Arc<WakeMatrix<R>>` beradi. `CoreLoadTable` har bir yadro uchun bir kechirish-satriga moslashtirilgan `AtomicU32` ni oʻz ichiga oladi; `SelectPolicy::PowerOfTwo` ikkita boʻshashilgan oʻqishni bajarib maqsadni oʻzgarmas vaqt ichida tanlaydi, `RoundRobin` portga xos kursor ishlatadi, `LeastLoaded` chiziqli skanerlash qiladi; tasodifiy manba `fastrand::Rng`, urugʻi chaqiruvchi tomonidan beriladi. Har bir tarqatish avval `OwnedConnGuard::acquire` maqsad yuk slotini band qiladi, halqa toʻlgan, bekor qilish yoki yopishda oʻralma bekor boʻlganda avtomatik qaytaradi. Maqsad yadrosi `try_recv_from` yoki `drain_inbox` orqali `AdoptedSock<S>` ni oladi, soketning umri davomida yuk hisoblangʻichi saqlanadi, qoʻriq boshib qoʻyilganda shu yadro hisoblangʻichi bittaga kamayadi, boshqa ulanishlar boʻlmasa nolga tushadi.

## Fayl joylashuvi

- `src/lib.rs`: modul deklaratsiyalari, crate ildiz qayta eksporti, crate darajasidagi hujjatlar va global lint cheklovlari.
- `src/error.rs`: `MeshError` ning har xil muvaffaqatsizlik tarmoqlari va `Result<T>` sinonimi.
- `src/spsc.rs`: `MeshSpscMatrix` va yadro uchun endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` va ishlab chiqaruvchi handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` toʻrt holatli qirra va `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` va `hio_queue::Oneshot` asosidagi `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` simmetrik parchali konteyner, ikki bosqichli yoqish va kirish qoʻrigʻi hayot davri.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` va `SelectPolicy`.
- `examples/spawn_dispatch.rs`: uzoqdan `!Send` future ni bajarish va yadro boʻyicha soket taqsimoti toʻliq namoyishi.

## Ishlatish va interfeys

Quyidagi toʻliq ishlaydigan namunachi kod `examples/spawn_dispatch.rs` ga mos keladi:

```rust
//! Ish yadrosida `!Send` kelajakni ishga tushirish va mesh yadrolari orasida soketlarni tarqatish.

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

/// Masofadan kelib chiqqon ish yadrosini qabul qilish.
const SPAWN_CORE: usize = 0;

/// Tarqatuvchiga berilgan soketlar soni.
const CONN_CNT: usize = 16;

/// Tarqatuvchi qamrab olgan yadro soni.
const CORE_CNT: usize = 3;

/// Halqa sigʻimi: barcha tarqatilgan soketlar joy topar, navbat toʻlishi sababli qaytarilish boʻlmaydi.
const RING_CAP: usize = CONN_CNT;

/// Har bir davrda ish xuli bajaradigan ishlar va vazifalar byudjeti.
const BUDGET: usize = 32;

/// Chiziqli soketni simulyatsiya qilish: `Copy` xususiyatiga ega emas, shuning uchun tarqatishda haqiqiy deskriptor kabi siljatiladi.
struct MockUnboundSock {
  /// Fayl deskriptori oʻrniga noyob identifikator.
  fd_id: usize,
}

/// Soket identifikatoridan kelib chiqqon aniq raqib manzil.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Chegarasiz kanal asosidagi uygʻotish qoʻliqi.
///
/// Uxlash qayta tekshiruvi va toʻxtatish orasida yuborilgan uygʻotish navbatda saqlanadi, shuning uchun
/// ish xuli allaqachon boʻlgan bildirishnomada bloklanmaydi.
#[derive(Clone)]
struct ParkWake {
  /// Uxlashdagi ish xulini uygʻotish.
  tx: Sender<()>,
}

impl ParkWake {
  /// Ish xuli ushlab turadigan qabul tomonini va mos qoʻliqni yaratish.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Hech qachon uxlamagan yadro uchun qoʻliq yaratish.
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

/// Kutayotgan xulning uxlashini bekor qiladigan mahalliy vazifa uygʻotgichi.
struct ThreadWake {
  /// `block_on` da bloklangan xul.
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

/// Chaqiruvchi xulda `fut` ni yakunlanishigacha haydash.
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

/// Yagona yadro uchun kelib chiqqon ishlar va mahalliy vazifalarni `stop` belgilanguniga qadar boʻshatish.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` avval navbatdagi ishlarni ishlaydi, soʻnra uxlash eshigʻi toʻliq toʻsigʻi ostida
    // kutub va mahalliy navbatni qayta tekshiradi, soʻngra faqat shunda toʻxtatishga ruxsat beradi.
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

/// `SPAWN_CORE` da `!Send` kelajakni ishga tushirib natijani kutish.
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
    // Ikki `Rc<Cell>` mahalliy oʻzgaruvchisi shu kelajakni `!Send` qiladi; ikkalasi ham faqat
    // ish yadrosida yaratiladi va ishlatiladi, hech qachon chaqiruvchi xulda emas.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Uxlayotgan ish xulini boʻshatib, uning sikli toʻxtatish belgisini kuzatishiga ruxsat berish.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Ikkinchi darajali tasodifiy tanlov orqali simulyatsiya qilingan soketlarni tarqatish va yuk boʻshatishni tekshirish.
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

  // Yadro 0 qabul qiluvchi hisoblanadi: har bir soket ikkinchi darajali tasodifiy
  // strategiya orqali tanlanadi va maqsad yadrosi yoʻnalishli halkan oʻtkaziladi.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Har bir port oʻz yadrosiga yuborilgan soketlarni boʻshatadi.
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

  // Qabul qilingan soketlarni tashlash barcha qoʻriqlarni boʻshatadi va yuk jadvalini nolga tushiradi.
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

Yadro-ari komunikatsiyada ikkita odatiy usul mavjud: bitta global navbatni umumaqaror qilish yoki har bir yadro juftligi uchun mustaqil kanallar oʻrnatish. Umumaqaror navbat global sinxronizatsiya talab etadi, yadrolar koʻp boʻlsa raqobat oʻrtaga keltiradi; mustaqil kanallar raqobatni bir yadro juftligi orasida cheklaydi, lekin `core_cnt²` halqa slotlari xotirasi haqiqiy komunikatsiya hajmidan ancha oshishi mumkin. `hio_mesh` mustaqil kanallarning qulflashsiz xususini saqlab qoladi, shu bilan birga slot ajratishni birinchi yozuvga qoldiradi: qatʼiy xarajat faqat `core_cnt²` halqa boshlari va `core_cnt` uygʻotish eshiklari, haqiqiy xarajat faol yoʻnalishli juftliklar boʻyicha oʻsadi. Boʻsh yadro juftlari na slot ajratmaydi, na kechirish satri raqobatini keltirib chiqarmaydi.

Uxlash qirrasi dizayni ikkala tomondagi asimmetrik xarajatlarga qaratilgan. Ishlab chiqaruvchi har bir xabar faqat bitta `light_barrier` va bitta holat oʻqishini bajaradi, `CORE_RUNNING` yoki `CORE_NOTIFIED` maqsadi tizim chaqiruvini keltirib chiqarmaydi; isteʼmolchi har bir toʻxtatish faqat bitta `heavy_barrier` ni bajaradi va uxlash holatiga kirgandan keyingi navbat qayta tekshiruvi yoʻqotilgan uygʻotish oynasini yopadi. Faqat `CORE_SLEEPING` dan `CORE_PENDING` ga daʼvo qilgan ishlab chiqaruvchi orqa tomon uygʻotishini chaqiradi, orqa tomon qabul qilgandan keyin `CORE_NOTIFIED` ni eʼlon qiladi; muvaffaqiyatsizlik `CORE_SLEEPING` ga qaytaradi, keyingi ishlab chiqaruvchilarning bildirishlari shu uygʻotishni qayta boshlaydi. `CORE_PENDING` da borayotgan daʼvoga uchragan ishlab chiqaruvchilar uni yakunlanishini kuzib, keyingina qaratadi, shuning uchun «daʼvo qilingan lekin hech qachon yetkazilmagan» qirrasi bildirilgan deb hisoblanmadi. Eshiklar yadro boʻyicha mustaqil toʻldirilgan kechirish satri, bitta ishlab chiqaruvchining bildirishi qoʻshni yadro uxlash holatini bekor qilmaydi.

Soket joylashuvi ikkilik tasodifiy tanlovdan foydalanadi: har marta faqat ikkita yadro boʻshoq hisobini oʻqib eng yengilini tanlaydi, global qulf kerak emas, barcha yadroqlarning atomar snap-shot ham kerak emas. `CoreLoadTable` hisoblagichlari har biri mustaqil, tanlov natijasi faqat joylashtirish koʻrsatmasi boʻlib, sinxron nuqta emas; haqiqiy toʻgʻrilikni `OwnedConnGuard` taʼminlaydi, halqa toʻlish, bekor qilish va yopish konvert parchalanishi bilan aniq bir band qilishni orqaga qaytaradi. Tanlovchi holati port bilan bu yadroda qoladi, `PowerOfTwo` va `RoundRobin` doimiy vaqt, `LeastLoaded` chiziqli skanerlash.
