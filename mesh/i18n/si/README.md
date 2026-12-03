# hio_mesh

hio ජාලිකාවේ ඉරිමූලිකා අතර සන්නිවේදන ස්ථරයයි, භාජනීක ශරීර බහු ඉරිමූලිකා හා තෛරික් සම්බන්ධක ජාලිකා සඳහා අරමුණු කර ඇත. එය ඉරිමූලිකා සෑම යුගලයක් සඳහා දිශානිශ්චිත ඒක-ජනක-ඒක-පාරිභෝගික පාර්ශවයක් පවත්වා ගනී, සෑම ඉරිමූලිකාවක් සඳහා බාහිර ජනකයෝ සමාන්තර ලිපිකරණය කළ හැකි ආගාමී ලැයිස්තුවක් පවත්වා ගනී, සුතන ඉරිමූලිකා බොදවීම් සැකසීම සඳහා නින්දා ආශ්ථා සමාලෝචනය කරයි.

පාර්ශවයන් හා ආගාමී ලැයිස්තු මත ඛණ්ඩ පද්ධති තුනක්: `SockDispatcher` අන්වීක්ෂණ පාර්ශවයේ ලැබෙන බන්ධිත නොවූ සොකට් භාරය අනුව ඉරිමූලිකා අතර බෙදාහරවයි; `SpawnHub` ඉරිමූලිකාවකට ආගාමී ලැයිස්තුවක් ගොඩනගා worker සහ client ලෙස කොටස් කරයි, `SpawnClient::spawn_on` `!Send` අනාගතයක් නිශ්චිත ඉරිමූලිකාවකට අනුග්‍රහය කරයි; `Sharded<T>` සෑම ඉරිමූලිකාවකටම විෂිෂ්ට තෛරික් එකක `!Send` සේවා ඉතිහාසයක් පවත්වා ගනී, සුතන ඉරිමූලිකා උරා ගැනීම් ප්‍රවේශයක් ලබා දෙයි. මෙම මාර්ග සියල්ලම ප්‍රමුඛතාවය පමණක් ගෙන යයි, කාර්ය තත්ත්වය බෙදාහරවන්නේ නැත.

## Core Features

- Lazy-allocated directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` headers පමණක් allocate කරනවා, slot arrays first write එකේදී allocate වෙනවා. Uncommunicated directed pairs සහ unused diagonals slot memory නොයෙන්නේ. `CachePad` x86_64 සහ aarch64 වල 128-byte alignment එකක් maintain කරනවා, adjacent directed pairs cache line contention කරන්නේ නැහැ. Matrix එක `!Sync` වෙනවා, `split` core එකකට unique `CoreEndpoint` එකක් cut out කරනවා; endpoint එක `Send` නමුත් `!Sync`, ring එකකට producer thread එකක් සහ consumer thread එකක් පමණක් තිබෙන බලගත වෙනවා.
- ඛණ්ඩකාරී බහාලීම-රහිත MPSC ආගාමී ලැයිස්තුව: `MpscInbox<T>` ඉතිහාසය `hio_queue::MpscSeg<T>` ඔස්සේ සෘජුවම සුරකින අතර, ප්‍රථම ලැයිස්තුකරණයට පෙර පරිනිෂ්පාදනයක් නොවන අතර, ස්ථීර ප්‍රවාහය 64-ස්ථාන කූඩ අනුව නැවත භාවිතා කර සූදානම් කූඩ දෙකක් පවත්වා ගනී, සෑම තොරතුරක් සඳහාම බහාලීම ඉවත් කරයි. ලැයිස්තුකරණය ප්‍රථමයෙන් `pending_cnt.fetch_add(1, Release)` පසුව ඉතිහාසය ලියයි, නින්දා ආශ්ථා නැවත පරීක්ෂාව ප්‍රකාශනය කරන ලද ඉතිහාසයක් හිස් නොකරයි; `try_pop` ඉවත් කිරීමෙන් පසු `fetch_sub(1, AcqRel)`, ප්‍රමුඛතාවය ගත වූ නමුත් ප්‍රකාශනය නොවූ ඉතිහාසයකට හමු වූ විට පසාස්ථානික වේ නමුත් සුන්දර නොවේ, `trim_spare` සූදානම් කූඩ නැවත ලබා ගත හැක. ජනකයෝ `MpscPush<'_, T>` මඟින් ලියති, ආගාමී ලැයිස්තුව ඉතිහාසයෙන් `!Sync` ලෙස පවතී, ඒක-පාරිභෝගික සීමාව සත්‍ය වේ.
- නින්දා ආශ්ථා බොදවීම: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` අවස්ථා හතරෙන් දෙපාර්ශවයක් සමාලෝචනය කරයි, අවස්ථා යන්ත්‍රය `hio_queue::SleepGate` ඔස්සේ භාවිතා කර, ජාලිකා හා අනෙක් hio ආදාර සමඟ එකම Dekker ආශ්ථා එකම දෙසට අවසන් කරයි. ජනකය ප්‍රථමයෙන් තොරතුර ප්‍රකාශනය කර, `light_barrier` අනුග්‍රහය කර, අවස්ථාව කියවයි; `CORE_SLEEPING -> CORE_PENDING` සිහින් ආශ්ථා මිතය පමණක් `RemoteWake` පද්ධතියට ඇතුළු වීමට උරා ගනී, පසුපැති පිළිගැනීමෙන් පසු `CORE_NOTIFIED` සැකසේ. `CORE_PENDING` සමඟ ගැටෙන ජනකය මෙම පිළිගැනීම අවසන් වන තාක්කු රැඳී සිටී, ලැබුණු පිළිගැනීම දැනුම් දී සිටින බව පවත්වන්නේ නැත; බොදවීම අසාර්ථක වූ විට ආශ්ථාව `CORE_SLEEPING` දෙසට ආපසු ගනී, ඊළඟ ජනකය (හෝ අභයාත්මකය පුනරාවර්තනය) බොදවීම නැවත අරඹයි. පාරිභෝගිකය `prepare_sleep` ප්‍රථමයෙන් නින්දා අවස්ථාවට පිවිසෙයි (මෙම ක්‍රියාව සම්පූර්ණ ක්‍රියාත්මක වර්තන ලිපිකරණ බෆර් අයදුම ස්වාභාවිකව ආවරණය කරයි), පසුව ලැයිස්තුව නැවත පරීක්ෂා කරයි, තාත්වික වශයෙන් කාර්යයක් නොමැති විට පමණක් රැඳවීම ඉඩ දෙයි; රැඳවීමෙන් පසු `finish_sleep` කැඳවයි. `WakeMatrix<R>` සෑම ඉරිමූලිකාවක් සඳහා ස්වාධීන කැෂ්-රේඛා-සමාලෝචිත දොරක් සුරකින අතර, `new` ඔස්සේ ස්වාධීනව ගොඩනගා ගත හැක, `new_with_state` ඔස්සේ ජාලිකාවේ `CoreState` බෙදාහරවිය හැක.
- දුරස්ථ ඉතිහාසය `!Send` අනාගතය: `SpawnClient::spawn_on` යේ සීමාව `F: AsyncFnOnce() -> T + Send + 'static` හා `T: Send + 'static` වන අතර, ක්ලෝසර් ඉසව් හා ප්‍රතිපාදනය තෛරික් අතර ගෙන යාම අවශ්‍ය වන අතර, ඉලක්ක ඉරිමූලිකාව තුළ ඉදි කළ ක්ලෝසර් අනාගතය `!Send` විය හැක, `Rc`, `Cell`, `RefCell` ආරක්ෂා කරගත හැක. ඉලක්ක ඉරිමූලිකාව තෛරික් `CoreContext` තුළට ඇතුළු වූ පසු ක්ලෝසර් ක්‍රියාත්මක කරයි, `try_spawn_local` මඟින් අනාගතය කෝෂීකරණය කරයි; panic අල්ලා ගෙන `MeshError::TaskPanicked` බවට පරිවර්තනය කරයි. ප්‍රතිපාදනය `RemoteJoinHandle<T>` මඟින් ප්‍රතිපාදනය කරයි, මෙම හැන්ඩ්ලය `hio_queue::Oneshot` උපද්‍රෝෂ-රහිත ඒක-අගය පාර්ශවයක පදනම් වන අතර, ඉලක්ක ඉරිමූලිකාව ප්‍රතිපාදනය ප්‍රකාශනය කරන විට උපද්‍රෝෂයක් නොලැබේ, ප්‍රථම ඉරිමූලිකාව, තුන් පාර්ශව ඉරිමූලිකාව හෝ බාහිර ජාලිකාවක රැඳී සිටිය හැක; හැන්ඩ්ලය ඉවත් කිරීම රැඳී සිටීම පමණක් ඉවත් කරයි, කාර්යය අවකාශනය කරන්නේ නැත.
- සමමිතික ඛණ්ඩකාරී ආදාර: `Sharded<T>` සෑම ඉරිමූලිකාවකටම විෂිෂ්ට තෛරික් එකක `!Send` සේවා ඉතිහාසයක් ගොඩනගයි, `invoke_on` / `invoke_on_all` / `map_reduce` ඉරිමූලිකා අතර උරා ගැනීම් කර ප්‍රතිපාදන එකතු කරයි, `stop` ප්‍රථමයෙන් කාර්ය හිස් කර එකින් එක නැවත ලබා ගනී. `invoke_on` බොදවීම වාරයක් පමණක් යවයි: කාර්ය ලැයිස්තුකරණයෙන් පසු ඛණ්ඩයේම මූලික බොදවන්නා ඉලක්ක අනාගතය සහ බොදවීමේ දූම් පිරිසැලසුම දෙකම එකවර සැකසයි; ඛණ්ඩ දූම් පිරිසැලසුම හා නවතුන් අවධානය එකම උපද්‍රෝෂ-රහිත බොදවීමේ ස්ථානය බෙදාහරවයි, පරණ බොදවන්නා ආදාරය වානිවෘත්ත ෆෝකාවට එකතු කර, ස්ථානය විමෝචනය වන තෙක් රැඳී සිටී. `start_with_arg` ඉරිමූලිකා පරාමිතියක් පිළිගනී, `start_with_enter` චාලකය ගොඩනැගීමෙන් පසු ව්‍යාපාරික තෛරික් නිවහිතිය දක්වා පවතින ඇතුළු වීමේ ආරක්ෂකයක් ස්ථාපනය කරයි, `init` හා සෑම උරා ගැනීමක්ම ආවරණය කරයි; `start_with_enter_tick` ඛණ්ඩ චාලකය අභයාත්මකය ජාලිකාවේ තීරු මිනුම අනුගමනය කරයි.
- සොකට් බෙදාහැරීම: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ඉරිමූලිකා සංඛ්‍යාව, වළල්ල ධාරිතාව, බොදවීම මාත්‍රිකාව හා තෝරාගැනීම ක්‍රමවේදය නිශ්චිත කරයි, `split` ඉරිමූලිකාවකට `SockCorePort` එකක්, බෙදාහරවූ `Arc<CoreLoadTable>` හා `Arc<WakeMatrix<R>>` ලබා දෙයි. `CoreLoadTable` ඉරිමූලිකාවකට කැෂ්-රේඛා-සමාලෝචිත `AtomicU32` එකක්; `SelectPolicy::PowerOfTwo` පිහිදිම පරීක්ෂා දෙකක් පමණක් කර ස්ථිර කාලයක ඉලක්කය තෝරයි, `RoundRobin` භූමිය-ගෞණික සංචාලකයක් භාවිතා කරයි, `LeastLoaded` රේඛීය පරීක්ෂාවක් කරයි; අහඹු මූලය `fastrand::Rng`, බීජය අභයාත්මකය ලබා දේ. සෑම බෙදාහැරීමක් සඳහා ප්‍රථමයෙන් `OwnedConnGuard::acquire` ඉලක්ක භාර ස්ථානය ගන්නා අතර, වළල්ල පුරා, අවකාශනය හෝ වසා දැමීම සිදුවූ විට ආවරණය විමෝචනයෙන් ස්වයංක්‍රීයව ආපසු ගනී. ඉලක්ක ඉරිමූලිකාව `try_recv_from` හෝ `drain_inbox` මඟින් `AdoptedSock<S>` ලබා ගනී, සොකට් පවතින කාලය තුළ භාර ගණනය ආරක්ෂා කර, ආවරණය ඉවත් කළ විට ඉරිමූලිකා ගණනය එකක් අඩු කරයි, අනෙක් සම්බන්ධතා නොමැති විති ශූන්‍ය කරයි.

## ඛණ්ඩකාරි ඉතිහාසය

- `src/lib.rs`: module declarations, crate root re-exports, crate-level docs සහ global lint constraints.
- `src/error.rs`: `MeshError` failure branches සහ `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` සහ core-wise endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` සහ producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` හතර-අවස්ථා ආශ්ථා හා `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` හා `hio_queue::Oneshot` පදනම් `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` සමමිතික ඛණ්ඩකාරී ආදාර, දෙ-චක්‍ර ආරම්භය හා ඇතුළු වීම ආරක්ෂක ජීවිත චක්‍රය.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` සහ `SelectPolicy`.
- `examples/spawn_dispatch.rs`: remote `!Send` future execution සහ core-wise socket dispatch complete demo.

## භාවිතය හා අතුරු මුහුණත

පහත complete runnable example එක `examples/spawn_dispatch.rs` ට correspond වෙනවා:

```rust
//! ව්‍යාපාරික ඉරිමූලිකාවක `!Send` අනාගතයක් ක්‍රියාත්මක කර, mesh ඉරිමූලිකා අතර සොකට් බෙදාහරවයි.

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

/// දුරස්ථව උත්පාදනය වූ ව්‍යාපාරික ඉරිමූලිකාවක් පිළිගනී.
const SPAWN_CORE: usize = 0;

/// බෙදාහැරීමේකරුට දෙන සොකට් සංඛ්‍යාව.
const CONN_CNT: usize = 16;

/// බෙදාහැරීමේකරය ආවරණය කරන ඉරිමූලිකා සංඛ්‍යාව.
const CORE_CNT: usize = 3;

/// වළල්ල ධාරිතාව: සෑම බෙදාහරවූ සොකට් එකක්ම ගත හැකි අතර, රැංචි ප්‍රමාණය නිසා ආපසු ගැනීමක් නොවේ.
const RING_CAP: usize = CONN_CNT;

/// සෑම චක්‍රයකටම ව්‍යාපාරික තෛරික් විසින් සැලසුම් කරන කාර්ය හා අනාගත ඉතිහාස.
const BUDGET: usize = 32;

/// රේඛීය සොකට් අනුකරණය: `Copy` නොවන අතර, බෙදාහැරීමේදී තාත්වික විස්තාරකයක් ලෙස ගෙන යනු ලැබේ.
struct MockUnboundSock {
  /// ගොඩනැගිලි විස්තාරකය වෙනුවට ඒකාකාර හැඳුනුම.
  fd_id: usize,
}

/// සොකට් හැඳුනුමෙන් උප්පන්නා නිශ්චිත ප්‍රතිපාර්ශව ලිපිගතිය.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// අසීමිත පාර්ශවයක් ඔස්සේ මූලික බොදවීම හැන්ඩ්ලය.
///
/// නින්දා නැවත පරීක්ෂාව හා රැඳවීම අතර යවන බොදවීම් ලැයිස්තුවේ රැඳී සිටී, එබැවින්
/// ව්‍යාපාරික තෛරික් දැනටමත් සිදු වූ දැනුම් දීමක අවහිර නොවේ.
#[derive(Clone)]
struct ParkWake {
  /// රැඳී සිටින ව්‍යාපාරික තෛරික් බොදවයි.
  tx: Sender<()>,
}

impl ParkWake {
  /// ව්‍යාපාරික තෛරික් දරන පිළිපිදීම සහ අනුරූප හැන්ඩ්ලය සාදයි.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// කිසි විටෙක රැඳුණු ඉරිමූලිකාවක් සඳහා හැන්ඩ්ලයක් සාදයි.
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

/// අපේක්තා තෛරික් රැඳී සිටීම ඉවත් කරන ස්ථානීය කාර්ය බොදවන්නා.
struct ThreadWake {
  /// `block_on` තුළ අවහිර වූ තෛරික්.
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

/// අභයාත්මක තෛරික් මත `fut` සම්පූර්ණ වන තෙක් චාලනය කරයි.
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

/// ඉරිමූලිකාවක් සඳහා උත්පාදිත කාර්ය හා ස්ථානීය කාර්ය හිස් කරයි, `stop` සැකසෙන තෙක්.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ප්‍රථමයෙන් ඛණ්ඩකාරී කාර්ය චාලනය කරයි, පසුව නින්දා දොරේ සම්පූර්ණ බාධකය යටතේ
    // ආගාමී ලැයිස්තුව හා ස්ථානීය පාර්ශවය නැවත පරීක්ෂා කරයි, පසුව රැඳවීමට ඉඩ දෙයි.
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

/// `SPAWN_CORE` මත `!Send` අනාගතයක් ක්‍රියාත්මක කර ප්‍රතිපාදනය රැඳී සිටී.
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
    // `Rc<Cell>` ස්ථානීය විචල්‍ය දෙකක් මෙම අනාගතය `!Send` කරයි; දෙකම
    // ව්‍යාපාරික ඉරිමූලිකාවේ පමණක් සාදා භාවිතා කරයි, අභයාත්මක තෛරික් නොවේ.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // රැඳී සිටින ව්‍යාපාරික තෛරික් මුදා දා, ඊට දූම් පිරිසැලසුම නවතුන් අවධානය නිරීක්ෂණය කරයි.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// වාර්ගික අහඹු තෝරාගැනීමෙන් සිම්පූල සොකට් බෙදාහරවයි, භාර ඉවත් කිරීම පරීක්ෂා කරයි.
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

  // ඉරිමූලිකා 0 ස්වීකාරකය ලෙස ක්‍රියා කරයි: සෑම සොකට් එකක්ම වාර්ගික අහඹු
  // ක්‍රමවේදයෙන් තෝරා, ඉලක්ක ඉරිමූලිකාවේ දිශානිශ්චිත වළල්ල මඟින් ගෙන යනු ලැබේ.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // සෑම භූමියක්ම ආපසු ඉරිමූලිකාවට යවන සොකට් හිස් කරයි.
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

  // පිළිගත් සොකට් ඉවත් කිරීම සියලු ආවරණ මුදා දා, භාර මාත්‍රිකාව ශූන්‍ය කරයි.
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

## Design Background

ඉරිමූලිකා අතර සන්නිවේදනය සඳහා සාමාන්‍ය ක්‍රමවේද දෙකක්: ගෝලීය පාර්ශවයක් එකම බෙදාහරවීම, හෝ ඉරිමූලිකා සෑම යුගලයක් සඳහා ස්වාධීන පාර්ශවයක් ගොඩනගා ගැනීම. ගෝලීය පාර්ශවයකට ගෝලීය සමාලෝචනය අවශ්‍ය වන අතර, ඉරිමූලිකා වැඩි වන තරමට තරඟය දැඩි වේ; ස්වාධීන පාර්ශවයන් තරඟය ඉරිමූලිකා යුගලයකට සීමා කරයි, නමුත් `core_cnt²` වළල්ලු ආසන මතකය උක්තින් සන්නිවේදන ප්‍රමාණය ටිකටි ඉක්මවා යයි. `hio_mesh` ස්වාධීන පාර්ශවයේ උපද්‍රෝෂ-රහිත ස්වභාවය පවත්වා ගනී, ආසන පරිනිෂ්පාදනය ප්‍රථම ලිපිකරණය දක්වා ප්‍රමාද කරයි: නිර්දිෂ්ට පිරිවැ `core_cnt²` වළල්ලු ශිර්ෂ හා `core_cnt` බොදවීම දොර පමණක් වන අතර, තාත්වික පිරිවැ සක්‍රීය දිශානිශ්චිත යුගල වර්ධනයත් සමඟ වර්ධනය වේ. නිෂ්ක්‍රිය ඉරිමූලිකා යුගලය ආසන පරිනිෂ්පාදනයක් නොකරයි, කැෂ් රේඛා තරඟයකටත් මුල නොදේ.

නින්දා ආශ්ථා සැලසුම දෙපාර්ශවයේ පිරිවැ අසමමිතියට ගොඩනැගිලි ය. ජනකය සෑම තොරතුරක් සඳහාම `light_barrier` එකක් හා අවස්ථා කියවීමක් පමණක් කරයි, `CORE_RUNNING` හෝ `CORE_NOTIFIED` ඉලක්ක පද්ධති කථනයක් අනුග්‍රහය නොකරයි; පාරිභෝගිකය සෑම රැඳවීමක් සඳහාම `heavy_barrier` එකක් පමණක් කරයි, නින්දා අවස්ථාවට ඇතුළු වූ පසු ලැයිස්තුව නැවත පරීක්ෂා කර බොදවීම් උදාසීන ඡන්දා ආවරණය කරයි. `CORE_SLEEPING` සිට `CORE_PENDING` දක්වා පිළිගැනීම කරන ජනකය පමණක් පසුපැති බොදවීම උරා ගනී, පසුපැති පිළිගැනීමෙන් පසු `CORE_NOTIFIED` ප්‍රකාශනය කරයි; අසාර්ථක වූ විට ආශ්ථාව `CORE_SLEEPING` දෙසට ආපසු ගනී, පසුපස ජනකයන්ගේ දැනුම් දීම මෙම බොදවීම නැවත අරඹයි. `CORE_PENDING` මාර්ගයේ පිළිගැනීම සමඟ ගැටෙන ජනකය එය අවසන් වන තාක්කු රැඳී සිටී, එබැවින් "පිළිගත් නමුත් කිසි විටෙක ලැබුණු" ආශ්ථාව දැනුම් දී සිටින බවට සැලකීමක් සිදු නොවේ. දොර ඉරිමූලිකාවක් සඳහා ස්වාධීන කැෂ් රේඛාවකට පුරවන අතර, එක් ජනකයක දැනුම් දීම ආසන්න ඉරිමූලිකාවේ නින්දා අවස්ථාව අපාදාන නොකරයි.

Socket placement quadratic random selection භාවිතා කරනවා: time එකකට core දෙකක relaxed counts read කරලා lighter one select කරනවා, global lock අවශ්‍ය නැහැ, all cores atomic snapshot අවශ්‍ය නැහැ. `CoreLoadTable` counters independent, selection result placement hint පමණක්, synchronization point නැහැ; true correctness `OwnedConnGuard` guarantee කරනවා, ring full, cancel, close envelope drop එකේදී occupancy එක precise rollback කරනවා. Selector state port එකෙන් local core එකේ remain කරනවා, `PowerOfTwo` සහ `RoundRobin` constant time, `LeastLoaded` linear scan.
