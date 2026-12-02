# hio_mesh

Қабати алоқаи байниядроии runtime-и hio, барои runtime-и бисёриядроии ҳофизаи муштарак ва ба ришта вобасташуда равона шудааст. Он барои ҳар ҷуфти ядроҳо як канали самтдори як истеҳсолкунанда/як истеъмолкунанда нигоҳ медорад, барои ҳар ядро як inbox нигоҳ медорад, ки истеҳсолкунандагони берунӣ метавонанд ба он ҳамзамон нависанд, ва бедоркунии байниядроиро бо канори хоб ҳамоҳанг мекунад.

Дар болои канал ва inbox се зерсистема пешниҳод мекунад: `SockDispatcher` сокетҳои банднашудаи дар тарафи гӯшдиҳӣ қабулшударо аз рӯи бор ба ядроҳо тақсим мекунад; `SpawnHub` барои ҳар ядро inbox месозад ва онро ба worker ва client ҷудо мекунад, `SpawnClient::spawn_on` future-и `!Send`-ро ба ядрои муайян барои иҷро мефиристад; `Sharded<T>` барои ҳар ядро дар риштаи махсус як нусхаи хизматрасонии `!Send` нигоҳ медорад ва даромадгоҳи даъвати байниядроиро таъмин мекунад. Ин роҳҳо танҳо моликиятро интиқол медиҳанд ва ҳолати вазифаро мубодила намекунанд.

## Хусусиятҳои асосӣ

- Матритсаи SPSC-и самтнок бо ҷойгиркунии оҳиста: `MeshSpscMatrix::new(core_cnt, ring_cap)` танҳо `core_cnt²` сарлавҳаи `CachePad<LazySpscRing<T>>`-ро ҷойгир мекунад, массиви ҷойҳо танҳо дар навишти аввал ҷойгир карда мешавад. Ҷуфтҳои самтнок бегоҳамовуҷуда ва хатҳои диагоналии истифоданашуда ҳеҷ ҷойро ишғол намекунанд. `CachePad` дар x86_64 ва aarch64 бо 128 байт мураттаб карда мешавад, ҷуфтҳои самтнок-и ҳамнавор сатҳи кэшро рақобат намекунад. Матритса `!Sync` аст, `split` ҳар харфакро ба `CoreEndpoint`-и ягона тақсим мекунад; endpoint `Send` аст, аммо `!Sync`, ки кафолат медиҳад ҳар як ҳалқа танҳо як нахи истеҳлъкон ва як нахи истеъмолкунанда дорад.
- Inbox-и MPSC-и сегментӣ бе box: `MpscInbox<T>` қиматҳоро мустақиман бо `hio_queue::MpscSeg<T>` нигоҳ медорад, пеш аз аввалин ба навбат гузоштан ҷудо намекунад, ҷараёни устувор бо блокҳои 64-ҷоя дубора истифода мешавад ва ду блоки захиравӣ нигоҳ дошта мешавад, дигар барои ҳар паём box карда намешавад. Ҳангоми ба навбат гузоштан аввал `pending_cnt.fetch_add(1, Release)` ва баъд қимат навишта мешавад; бозсанҷии канори хоб унсурҳои дар ҳоли нашрбударо аз даст намедиҳад; баъди гирифтани `try_pop` амали `fetch_sub(1, AcqRel)` иҷро мешавад, ҳангоми дучор шудан ба унсури ҷоигирифта вале нашрнашуда ба ҷои чархзании беҳуда бозпасӣ мекунад, `trim_spare` метавонад блокҳои захиравиро баргардонад. Истеҳсолкунанда тавассути `MpscPush<'_, T>` менависад, худи inbox ҳолати `!Sync`-ро нигоҳ медорад, маҳдудияти як истеъмолкунанда амал мекунад.
- Бедоркунии канори хоб: `CoreWakeGate<R>` бо чор ҳолати `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ду тарафро ҳамоҳанг мекунад, мошини ҳолат `hio_queue::SleepGate`-ро дубора истифода мебарад ва бо executor ва дигар компонентҳои hio ҳамон як канори Dekker-ро мебандад. Истеҳсолкунанда аввал паёмро нашр мекунад, баъд аз иҷрои `light_barrier` ҳолатро мехонад; танҳо ин канори танг `CORE_SLEEPING -> CORE_PENDING` `RemoteWake`-ро даъват мекунад ва ба kernel ворид мешавад, танҳо пас аз қабули backend `CORE_NOTIFIED` гузошта мешавад. Истеҳсолкунандае, ки ба `CORE_PENDING` бармехӯрад, интизори анҷоми ин даъво мешавад ва даъвои расониданашударо огоҳишуда ҳисоб намекунад; дар сурати нокомии бедоркунӣ канорро ба `CORE_SLEEPING` бармегардонад ва истеҳсолкунандаи навбатӣ (ё такрори даъваткунанда) бедоркуниро аз нав оғоз мекунад. Истеъмолкунанда `prepare_sleep` аввал ба ҳолати хоб медарояд (ин амал тозакунии буфери навишти тамоми процессро дар бар мегирад), баъд навбатро аз нав месанҷад; танҳо вақте ки воқеан кор нест, муаллақ шудан иҷозат дода мешавад; пас аз баргаштан аз муаллақшавӣ `finish_sleep`-ро даъват мекунад. `WakeMatrix<R>` барои ҳар ядро як дарвозаи мустақили ба хати кэш ҳамшуда нигоҳ медорад; бо `new` метавон ҳолатро мустақилона сохт ва бо `new_with_state` метавон `CoreState`-и executor-ро муштарак кард.
- Иҷрои дурдасти future-и `!Send`: маҳдудияти `SpawnClient::spawn_on` ин аст, ки `F: AsyncFnOnce() -> T + Send + 'static` ва `T: Send + 'static`; муҳити closure ва натиҷа бояд аз ришта гузаранд, future-е ки closure дар ядрои ҳадаф месозад метавонад `!Send` бошад ва метавонад `Rc`, `Cell`, `RefCell`-ро нигоҳ дорад. Ядрои ҳадаф баъд аз дохил шудани ришта ба `CoreContext` closure-ро иҷро мекунад ва future-ро бо `try_spawn_local` ба навбат мегузорад; panic гирифта шуда ба `MeshError::TaskPanicked` табдил меёбад. Натиҷа тавассути `RemoteJoinHandle<T>` бармегардад; ин даста ба канали беқулфи якқимати `hio_queue::Oneshot` асос ёфтааст, ядрои ҳадаф ҳангоми нашри натиҷа қулф намекунад ва метавон дар ядрои аввал, ядрои сеюм ё executor-и берунӣ интизор шуд; партофтани даста танҳо интизорро барҳам медиҳад, вазифаро бекор намекунад.
- Контейнери ҷузъбандии симметрӣ: `Sharded<T>` барои ҳар ядро дар риштаи махсус як нусхаи хизматрасонии `!Send` месозад; `invoke_on` / `invoke_on_all` / `map_reduce` байни ядроҳо даъват мекунанд ва натиҷаҳоро ҷамъ меоваранд; `stop` аввал вазифаҳоро холӣ мекунад ва баъд яке аз пас аз дигаре ҷамъоварӣ мекунад. `invoke_on` танҳо як маротиба бедоркунӣ мефиристад: пас аз ба навбат гузоштани вазифа, бедоркунандаи решаи худи ҷузъ ҳамзамон Future-и ҳадафро нишонагузорӣ мекунад ва ҳалқаро бедор мекунад; ҳалқаи ҷузъ ва сигнали қатъ як ҳамон як слот (ҷои) беқулфи бедоркуниро муштарак истифода мебаранд; ҳангоми иваз кардани бедоркунандаи кӯҳна танҳо қуттии кӯҳна ба рӯйхати нафақа овехта мешавад ва пас аз нестшавии слот озод карда мешавад. `start_with_arg` параметрҳои ҳар ядроро қабул мекунад; `start_with_enter` пас аз сохта шудани драйвер посбони вурудро насб мекунад, ки бо риштаи корӣ то баромадан зинда мемонад ва `init` ва ҳамаи даъватҳоро фаро мегирад; `start_with_enter_tick` ба executor-и ҷузъ имкон медиҳад, ки тики (tick)-и таймери runtime-и даъваткунандаро идома диҳад.
- Тақсимоти сокет: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` шумораи ядроҳо, ғунҷоиши ҳалқа, матрицаи бедоркунӣ ва сиёсати интихобро муқаррар мекунад; `split` барои ҳар ядро як `SockCorePort`, `Arc<CoreLoadTable>`-и муштарак ва `Arc<WakeMatrix<R>>` медиҳад. `CoreLoadTable` барои ҳар ядро як `AtomicU32`-и ба хати кэш ҳамшуда дорад; `SelectPolicy::PowerOfTwo` танҳо ду хониши сустро иҷро мекунад ва дар вақти доимӣ ҳадафро интихоб мекунад, `RoundRobin` курсори хусусии портро истифода мебарад, `LeastLoaded` скани хаттӣ мекунад; манбаи тасодуф `fastrand::Rng` аст ва тухмро даъваткунанда медиҳад. Ҳангоми ҳар тақсим аввал `OwnedConnGuard::acquire` ҷои бори ҳадафро ишғол мекунад; ҳангоми пур шудани ҳалқа, бекоркунӣ ё бастан, ҳамроҳ бо нестшавии конверт ба таври худкор баргардонда мешавад. Ядрои ҳадаф тавассути `try_recv_from` ё `drain_inbox` `AdoptedSock<S>`-ро мегирад; то замоне ки сокет зинда аст, ҳисоби бор нигоҳ дошта мешавад; пас аз озод шудани посбон ҳисоби он ядро як адад кам мешавад ва ҳангоми набудани дигар пайвастҳо ба сифр мерасад.

## Тарҳбандии файлҳо

- `src/lib.rs`: эълоноти модулҳо, бозбароради решаи crate, ҳуҷҷатноматозии сатҳи crate ва маҳдудиятҳои lint-и ҷумҳуравӣ.
- `src/error.rs`: шохаҳои хатои `MeshError` ва алиаси `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` ва endpoint-и ҳар харфак `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ва handle-и истеҳлъкунанда `MpscPush`.
- `src/wake.rs`: канори чорҳолатаи `CoreWakeGate` ва `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ва `RemoteJoinHandle`-и ба `hio_queue::Oneshot` асосёфта.
- `src/sharded.rs`: контейнери ҷузъбандии симметрии `Sharded<T>`, оғозёбии думарҳила ва давраи ҳаёти посбони вуруд.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ва `SelectPolicy`.
- `examples/spawn_dispatch.rs`: намоиши пурраи иҷрои remote-и future-и `!Send` ва тақсимоти socket ба харфакҳо.

## Истифода ва интерфейс

Намунаи пурраи коркунандаи зер мутобиқ ба `examples/spawn_dispatch.rs` аст:

```rust
//! Иҷрои future-и `!Send` дар ядрои корӣ ва тақсими сокетҳо байни ядроҳои mesh.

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

/// Ядрои кории гирандаи future-ҳои аз масофа ҳосилшуда.
const SPAWN_CORE: usize = 0;

/// Шумораи сокетҳое, ки ба тақсимкунанда дода мешаванд.
const CONN_CNT: usize = 16;

/// Шумораи ядроҳое, ки тақсимкунанда фаро мегирад.
const CORE_CNT: usize = 3;

/// Ғунҷоиши ҳалқа: ҳар сокети тақсимшуда ҷой мегирад, бинобар пур шудани навбат баргардонӣ намешавад.
const RING_CAP: usize = CONN_CNT;

/// Буҷети корҳо ва вазифаҳо барои коркард аз ҷониби риштаи корӣ дар ҳар давр.
const BUDGET: usize = 32;

/// Сокети тақлидии хаттӣ: `Copy` нест, бинобар ин ҳангоми тақсим мисли дескриптори воқеӣ кӯчонида мешавад.
struct MockUnboundSock {
  /// Идентификатори ягона ба ҷои дескриптори файл.
  fd_id: usize,
}

/// Суроғаи детерминистии тарафи муқобил, ки аз идентификатори сокет ҳосил мешавад.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Дастаи бедоркунӣ, ки бо канали беҳудуд дастгирӣ мешавад.
///
/// Бедоркуние, ки байни бозсанҷиши хоб ва муаллақшавӣ бароварда мешавад, дар навбат мемонад, бинобар ин
/// риштаи корӣ дар огоҳии аллакай рухдода блок намешавад.
#[derive(Clone)]
struct ParkWake {
  /// Риштаи кории муаллақшударо бедор мекунад.
  tx: Sender<()>,
}

impl ParkWake {
  /// Тарафи қабул ва дастаи мувофиқеро, ки риштаи корӣ нигоҳ медорад, месозад.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Барои ядроҳое, ки ҳеҷ гоҳ муаллақ намешаванд, даста месозад.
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

/// Бедоркунандаи вазифаҳои маҳаллӣ, ки риштаи интизорро аз муаллақшавӣ озод мекунад.
struct ThreadWake {
  /// Риштае, ки дар `block_on` блок шудааст.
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

/// `fut`-ро дар риштаи даъваткунанда то анҷом роҳбарӣ мекунад.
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

/// Барои як ядро корҳои ҳосилшуда ва вазифаҳои маҳаллиро то вақте ки `stop` гузошта шавад, холӣ мекунад.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` аввал корҳои дар навбат бударо иҷро мекунад, баъд дар зери монеаи пурраи дарвозаи хоб
    // inbox ва навбатҳои маҳаллиро аз нав месанҷад ва фақат баъд иҷозати муаллақшавӣ медиҳад.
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

/// future-и `!Send`-ро дар `SPAWN_CORE` иҷро мекунад ва интизори натиҷа мешавад.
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
    // Ду тағйирёфанди маҳаллии `Rc<Cell>` ин future-ро `!Send` мегардонанд; ҳар ду танҳо дар
    // ядрои корӣ сохта ва истифода мешаванд, ҳеҷ гоҳ дар риштаи даъваткунанда не.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Риштаи кории муаллақшударо озод мекунад, то ҳалқаи он ишораи қатъро бинад.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Сокетҳои тақлидиро бо ду интихоби тасодуфӣ тақсим мекунад ва озодшавии борро месанҷад.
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

  // Ядрои 0 нақши қабулкунандаро мебозад: ҳар сокет бо ду интихоби тасодуфии
  // стратегия интихоб мешавад ва тавассути ҳалқаи самтдори ядрои ҳадаф ҳаракат мекунад.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ҳар порт сокетҳои ба ядрои худ фиристодашударо холӣ мекунад.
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

  // Партофтани сокетҳои қабулшуда ҳамаи посбонҳоро озод мекунад ва ҷадвали борро ба сифр мегардонад.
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

## Заминаи таҳия

Ду усули маъмул барои алоқаи байниядроӣ вуҷуд дорад: як навбати глобалӣ мубодила кардан ё барои ҳар ҷуфти ядроҳо канали алоҳида сохтан. Навбати муштарак ҳамоҳангсозии глобалиро талаб мекунад; ҳар қадар ядроҳо зиёд бошанд, рақобат ҳамон қадар вазнинтар мешавад; каналҳои алоҳида рақобатро дар байни як ҷуфт ядро маҳдуд мекунанд, аммо хотираи ҷойҳои `core_cnt²` ҳалқаҳо метавонад аз ҳаҷми воқеии алоқа хеле зиёдтар бошад. `hio_mesh` хосияти беқулфи каналҳои алоҳидаро нигоҳ медорад ва ҳамзамон ҷудокардани ҷойҳоро ба навиштани аввалин ба таъхир меандозад: хароҷоти собит танҳо `core_cnt²` сари ҳалқаҳо ва `core_cnt` дарвозаи бедоркунӣ мебошанд; хароҷоти воқеӣ бо афзоиши ҷуфтҳои фаъоли самтдор меафзояд. Ҷуфтҳои ядрои холӣ на ҷой ҷудо мекунанд ва на рақобати хати кэш ба вуҷуд меоранд.

Тарҳи канори хоб барои асимметрияи хароҷоти ду тараф равона шудааст. Истеҳсолкунанда барои ҳар паём танҳо як маротиба `light_barrier` ва як маротиба хондани ҳолатро иҷро мекунад; ҳадафи `CORE_RUNNING` ё `CORE_NOTIFIED` даъвати системаро ба вуҷуд намеорад; истеъмолкунанда ҳангоми ҳар муаллақшавӣ танҳо як маротиба `heavy_barrier`-ро иҷро мекунад ва бо бозсанҷии навбат пас аз дохил шудан ба ҳолати хоб тирезаи бедоркунии гумшударо мепӯшад. Танҳо истеҳсолкунандае, ки аз `CORE_SLEEPING` ба `CORE_PENDING` даъво мекунад, бедоркунии backendро даъват мекунад; backend танҳо пас аз қабул `CORE_NOTIFIED`-ро нашр мекунад; дар сурати нокомӣ ба `CORE_SLEEPING` бармегардад ва огоҳии истеҳсолкунандагони минбаъда ин бедоркуниро аз нав оғоз мекунад. Истеҳсолкунандае, ки ба даъвои дар равандбудаи `CORE_PENDING` бармехӯрад, то анҷоми он интизор мешавад ва баъд қарор мекунад, бинобар ин каноре ба вуҷуд намеояд, ки "даъво шудааст, вале ҳеҷ гоҳ расонида нашудааст" бошад ва онро ҳамчун огоҳишуда ҳисоб кунанд. Дарвоза барои ҳар ядро мустақилона хати кэшро пур мекунад; огоҳии як истеҳсолкунанда ҳолати хоби ядроҳои ҳамсояро беэътибор намесозад.

Ҷойгиркунии socket бо интихоби тасодуфии дувоме коркарда мешавад: ҳар маротиба танҳо ду ҳисоббарҳамии шилпаки харфакҳо хонда шуда, сабтрин интихоб мешавад, қулфи ҷумҳуравӣ лозим нест, ва сурати атомии ҳамаи харфакҳо низ лозим нест. Ҳисоббарҳоҳои `CoreLoadTable` мустақиланд, натиҷаи интихоб танҳо ишораи ҷойгиркунӣ аст, нуқтаи ҳамгиркунӣ нест; дурустии воқеӣ бо `OwnedConnGuard` кафолат дода мешавад, пур шудани ҳалқа, бекорсозӣ ва пӯшидан ҳама дар омадани омад як бор ишғолро дақиқ бармегардонад. Ҳолати интихобкунанда бо порт дар ин харфак мемонад, `PowerOfTwo` ва `RoundRobin` дар вақти доимӣ, `LeastLoaded` бо сканни хаттӣ кор мекунанд.
