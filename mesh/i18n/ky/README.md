# hio_mesh

hio иштетүү убактысынын өзөктөр аралык байланыш катмары, жалпы эстутумдуу көп өзөктүү жана жипке байланган иштетүү убактысына арналган. Ал ар бир өзөктүү жуп үчүн багытталган бир өндүрүүчү жана бир керектөөчү каналды, ар бир өзөк үчүн тышкы өндүрүүчүлөр параллель жаза ала турган кирүү кутусун кармайт жана уйку четтери менен өзөктөр аралык ойготууну шайкештештирет.

Канал жана кирүү кутусу үстүнөн үч подсистеманы сунуштайт: `SockDispatcher` угуучу тараптан алынган байланбаган сокеттерди жүккө жараша өзөктөргө бөлүштүрөт; `SpawnHub` өзөк боюнча кирүү кутусун түзүп, аны worker жана client болуп бөлөт, `SpawnClient::spawn_on` `!Send` future'ду көрсөтүлгөн өзөктө аткарууга жиберет; `Sharded<T>` ар бир өзөк үчүн атайын жипте `!Send` кызмат экземплярынын бир даанасын кармайт жана өзөктөр аралык чакыруу кирүүсүн сунуштайт. Бул жолдордун баары ээлик укугун гана өткөрөт, тапшырма абалын бөлүшпөйт.

## Негизги өзгөчөлөр

- Кеч бөлүүлүү багыттуу SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` болгону `core_cnt²` `CachePad<LazySpscRing<T>>` баштарын бөлөт, слот массиви биринчи жазууда гана бөлүнөт. Байланышпаган багыттуу жуптар жана колдонулбаган диагоналдар слот эс тутумун ээлебейт. `CachePad` x86_64 жана aarch64'та 128 байт боюнча теңдештирилген, кошуна багыттуу жуптар бири-биринин кэш жолун тартышпайт. Матрица `!Sync`, `split` ядро боюнча бир гана `CoreEndpoint'`ту бөлөт; endpoint `Send` болуп `!Sync`, ар бир каналда бир жөнөтүүчү thread жана бир келтирүүчү thread болушун камсыздайт.
- Сегменттик кутусуз MPSC кирүү кутусу: `MpscInbox<T>` маанилерди түздөн-түз `hio_queue::MpscSeg<T>` аркылуу сактайт, биринчи кезекке кошууга чейин эч нерсе бөлүштүрбөйт, туруктуу агымда 64 уячалык блоктор боюнча кайра колдонуп, эки камдык блокту кармайт, мындан ары ар бир билдирүүнү кутучага салбайт. Кезекке кошууда адегенде `pending_cnt.fetch_add(1, Release)` аткарылат, анан маани жазылат, уйку четтеринин кайра текшерүүсү жарыяланып жаткан элементтерди өткөрүп жибербейт; `try_pop` алгандан кийин `fetch_sub(1, AcqRel)` аткарат, ээленген бирок жарыяланбаган элементке туш болгондо бош айлануунун ордуна артка чегинет, `trim_spare` камдык блокторду кайтара алат. Өндүрүүчү `MpscPush<'_, T>` аркылуу жазат, кирүү кутусу өзү `!Sync` бойдон калат, бир керектөөчү чектөөсү аткарылат.
- Уйку четтери аркылуу ойготуу: `CoreWakeGate<R>` эки тарапты `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` деген төрт абал менен координациялайт, абал машинасы `hio_queue::SleepGate`ти кайра колдонуп, аткаруучу жана башка hio компоненттери менен бирдей Dekker четинде жабылат. Өндүрүүчү адегенде билдирүүнү жарыялайт, `light_barrier` аткаргандан кийин абалды окуйт; `CORE_SLEEPING -> CORE_PENDING` деген тар чети гана `RemoteWake` чакырып ядрого кирет, арткы тарап кабыл алгандан кийин гана `CORE_NOTIFIED` коюлат. `CORE_PENDING`ке туш болгон өндүрүүчү бул талаптын (claim) чечилишин күтөт, жеткирилбеген талапты билдирилген деп эсептебейт; ойготуу ишке ашпаса, четти `CORE_SLEEPING`ке кайтарат, кийинки өндүрүүчү (же чакыруучу кайталаса) ойготууну кайра баштайт. Керектөөчү `prepare_sleep` адегенде уйку абалына өтөт (бул операция бүтүндөй процесс боюнча жазуу буферин тазалайт), анан кезекти кайра текшерет, чындыгында иш жок болгондо гана илинүүгө уруксат берилет; илинүү кайткандан кийин `finish_sleep` чакырылат. `WakeMatrix<R>` ар бир өзөк үчүн өзүнчө кэш сабына туураланган дарбазаны сактайт, аны `new` менен өзүнчө түзсө болот, же `new_with_state` аркылуу аткаруучунун `CoreState`ин бөлүшүп түзсө болот.
- `!Send` future'ду алыстан аткаруу: `SpawnClient::spawn_on` чектөөсү `F: AsyncFnOnce() -> T + Send + 'static` жана `T: Send + 'static` болуп саналат, жабылуу чөйрөсү жана чыгышы жиптер аралык болушу керек, жабылуу максаттуу өзөктүн ичинде түзгөн future `!Send` боло алат, `Rc`, `Cell`, `RefCell` кармай алат. Максаттуу өзөк жип `CoreContext`ке киргенден кийин жабылууну аткарат жана future'ду `try_spawn_local` менен пландаштырат; panic кармалып, `MeshError::TaskPanicked`ке айландырылат. Натыйжа `RemoteJoinHandle<T>` аркылуу кайтарылат, бул тутка `hio_queue::Oneshot` кулпуланбаган бир маанилүү каналга негизделген, максаттуу өзөк натыйжаны жарыялаганда кулпуланбайт, аны баштапкы өзөктө, үчүнчү өзөктө же тышкы аткаруучуда күтүүгө болот; тутканы таштоо күтүүнү гана токтотот, тапшырманы жокко чыгарбайт.
- Симметриялык бөлүктөлгөн контейнер: `Sharded<T>` ар бир өзөк үчүн атайын жипте `!Send` кызмат экземплярынын бир даанасын түзөт, `invoke_on` / `invoke_on_all` / `map_reduce` өзөктөр аралык чакырып, натыйжаларды чогултат, `stop` адегенде тапшырмаларды бошотуп, анан ар бирин бир-бирден кайтарып алат. `invoke_on` бир гана ойготуу жиберет: тапшырма кезекке киргенден кийин бөлүктүн өзүнүн тамыр ойготкучу ошол эле учурда максаттуу Future'ду белгилейт жана циклды ойготот; бөлүк цикли жана токтотуу сигналы бирдей кулпуланбаган ойготуу уячасын бөлүшөт, эски ойготкучту алмаштырганда эски кутучаны гана артка кайтарылгандардын тизмесине илип, уяча жоюлганда бошотот. `start_with_arg` ар бир өзөктүн параметрлерин кабыл алат, `start_with_enter` драйвер түзүлгөндөн кийин жумушчу жип менен бирге чыкканга чейин жашай турган кирүү күзөтчүсүн орнотот, ал `init` жана бардык чакырууларды камтыйт; `start_with_enter_tick` бөлүк аткаруучусуна чакыруучунун иштетүү убактысынын таймердик тактысын улантууга мүмкүндүк берет.
- Сокеттерди бөлүштүрүү: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` өзөктөрдүн санын, шакекче сыйымдуулугун, ойготуу матрицасын жана тандоо стратегиясын бекитет, `split` ар бир өзөк үчүн бир `SockCorePort`, жалпы `Arc<CoreLoadTable>` жана `Arc<WakeMatrix<R>>` берет. `CoreLoadTable` ар бир өзөк үчүн кэш сабына туураланган `AtomicU32`; `SelectPolicy::PowerOfTwo` эки релакст окууну гана аткарат жана туруктуу убакытта максатты тандайт, `RoundRobin` порттун жеке курсорун колдонот, `LeastLoaded` сызыктуу скандайт; кокустук булагы `fastrand::Rng`, үрөндү чакыруучу берет. Ар бир бөлүштүрүүдө адегенде `OwnedConnGuard::acquire` максаттуу жүк уячасын ээлейт, шакекче толгондо, жокко чыгарылганда же жабылганда конверт жоюлганда автоматтык түрдө артка кайтарылат. Максаттуу өзөк `try_recv_from` же `drain_inbox` аркылуу `AdoptedSock<S>` алат, сокет тирүү болгон убакытта жүк эсептегичи сакталат, күзөтчү бошотулгандан кийин ошол өзөктүн эсептегичи бирге азаят, башка туташуу жок болсо нөлгө түшөт.

## Файлдардын жайгашуусу

- `src/lib.rs`: модул декларациялары, crate тамыр кайра-эксportтору, crate деңгээлдүү документация жана глобалдык lint чектөөлөрү.
- `src/error.rs`: `MeshError`'дун ар бир ийгиликсиз бөлүгү жана `Result<T>` алиаси.
- `src/spsc.rs`: `MeshSpscMatrix` жана ядро боюнча endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` жана жөнөтүүчү колдоочу `MpscPush`.
- `src/wake.rs`：`CoreWakeGate` төрт абалдуу чет жана `WakeMatrix`.
- `src/spawn.rs`：`SpawnHub`, `SpawnClient`, `SpawnWorker` жана `hio_queue::Oneshot` негизиндеги `RemoteJoinHandle`.
- `src/sharded.rs`：`Sharded<T>` симметриялуу бөлүштүрүлгөн контейнер, эки баскычтуу ишке киргизүү жана кирүү күзөтчүсүнүн жашоо цикли.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` жана `SelectPolicy`.
- `examples/spawn_dispatch.rs`: алыскы `!Send` future аткаруу жана ядро боюнча сокет бөлүштүрүүнүн толук демонстрациясы.

## Колдонуу жана интерфейс

Төмөндөгү толук иштеш мисалы `examples/spawn_dispatch.rs`'ке туура келет:

```rust
//! Жумушчу өзөктө `!Send` future'ду аткарып, meshтин өзөктөрүнүн ортосунда сокеттерди бөлүштүрүү.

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

/// Алыстан жаралган жумушчу өзөктү кабыл алуучу.
const SPAWN_CORE: usize = 0;

/// Бөлүштүрүүчүгө берилүүчү сокеттердин саны.
const CONN_CNT: usize = 16;

/// Бөлүштүрүүчү камтыган өзөктөрдүн саны.
const CORE_CNT: usize = 3;

/// Шакекче сыйымдуулугу: ар бир бөлүштүрүлгөн сокет бата алат, кезек толгонунан артка кайтарылбайт.
const RING_CAP: usize = CONN_CNT;

/// Жумушчу жиптин ар бир айлампасындагы жумуштар жана тапшырмалар бюджети.
const BUDGET: usize = 32;

/// Сызыктуу сокетти имитациялайт: `Copy` эмес, ошондуктан бөлүштүрүүдө чыныгы дескриптор сыяктуу жылат.
struct MockUnboundSock {
  /// Файл дескрипторунун ордун алмаштыруучу уникалдуу идентификатор.
  fd_id: usize,
}

/// Сокеттин идентификаторунан алынган детерминдүү каршы тараптын дареги.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Чексиз канал тарабынан камсыздалган ойготуу туткасы.
///
/// Уйкудагы кайра текшерүү менен илинүүнүн ортосунда жиберилген ойготуу кезекте калат, ошондуктан
/// жумушчу жип мурун болуп өткөн эскертүүдө бөгөлүп калбайт.
#[derive(Clone)]
struct ParkWake {
  /// Илинип турган жумушчу жипти ойготот.
  tx: Sender<()>,
}

impl ParkWake {
  /// Жумушчу жип кармай турган кабыл алуучу тарапты жана ага тиешелүү тутканы түзөт.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Эч качан илинбей турган өзөк үчүн тутка түзөт.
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

/// Күтүп жаткан жиптин илинүүсүн чечүүчү жергиликтүү тапшырма ойготкучу.
struct ThreadWake {
  /// `block_on` ичинде бөгөлүп турган жип.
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

/// `fut`'ту чакыруучу жипте аягына чейин аткарат.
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

/// Бир өзөк үчүн жаралган жумуштар менен жергиликтүү тапшырмаларды `stop` коюлганга чейин бошотуп чыгарат.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` адегенде кезектеги жумуштарды аткарат, анан уйку дарбазасынын толук барьери астында
    // кирүү кутусун жана жергиликтүү кезекти кайра текшерет, ошондон кийин гана илинүүгө уруксат берет.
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

/// `SPAWN_CORE` өзөгүндө `!Send` future'ду аткарат жана натыйжаны күтөт.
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
    // Эки жергиликтүү `Rc<Cell>` өзгөрмөсү бул future'ду `!Send` кылат; экөө тең бир гана
    // жумушчу өзөктө түзүлүп жана колдонулат, эч качан чакыруучу жипте эмес.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Илинип турган жумушчу жипти бошотуп, анын цикли токтотуу белгисин көрүшүнө жол берет.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Эки тандоолуу кокустан тандоо ыкмасы менен имитацияланган сокеттерди бөлүштүрөт жана жүктүн бошотулушун текшерет.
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

  // 0-өзөк кабыл алуучу катары иштейт: ар бир сокетти эки тандоолуу кокустан
  // стратегия тандайт жана максаттуу өзөктүн багытталган шакекчеси аркылуу жылат.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ар бир порт өзүнүн өзөгүнө багытталган сокеттерди бошотуп чыгарат.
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

  // Кабыл алынган сокеттерди таштоо бардык күзөтчүлөрдү бошотот жана жүк таблицасын нөлгө келтирет.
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

## Дизайн фонун

Өзөктөр аралык байланыштын эки кеңири таралган ыкмасы бар: бир глобалдык кезекти бөлүшүү же ар бир өзөктүү жуп үчүн өзүнчө канал түзүү. Бөлүшүлгөн кезек глобалдык синхрондоштурууну талап кылат, өзөктөр канча көп болсо, талаш ошончолук күчтүү; өзүнчө каналдар талашты бир эле өзөктүү жуптун ортосуна чектейт, бирок `core_cnt²` шакекченин уяча эстутуму реалдуу байланыш көлөмүнөн алда канча ашып кетиши мүмкүн. `hio_mesh` өзүнчө каналдардын кулпуланбаган (lock-free) касиетин сактап, ошол эле учурда уячаларды бөлүштүрүүнү биринчи жазууга чейин кийинкиге жылдырат: туруктуу чыгым `core_cnt²` шакекче баштары жана `core_cnt` ойготуу дарбазасы гана, ал эми реалдуу чыгым активдүү багытталган жуптардын өсүшү менен өсөт. Бош өзөктүү жуптар уячаларды бөлүштүрбөйт жана кэш сабынын талашын жаратпайт.

Уйку четтеринин дизайны эки тараптын чыгымдарынын асимметриясына багытталган. Өндүрүүчү ар бир билдирүүдө `light_barrier`ды бир жолу жана абалды бир жолу гана окуйт, `CORE_RUNNING` же `CORE_NOTIFIED` максаттары системалык чакырууну пайда кылбайт; керектөөчү ар бир илинүүдө `heavy_barrier`ды бир жолу гана аткарат жана уйку абалына киргенден кийинки кезекти кайра текшерүү менен жоголгон ойготуу терезесин жабат. `CORE_SLEEPING`тен `CORE_PENDING`ке өткөн өндүрүүчүлөр гана арткы тараптын ойготуусун чакырат, арткы тарап кабыл алгандан кийин гана `CORE_NOTIFIED` жарыялайт; ийгиликсиз болсо `CORE_SLEEPING`ке кайтат, кийинки өндүрүүчүлөрдүн эскертүүлөрү бул ойготууну кайра баштайт. `CORE_PENDING`тин жолдогу талабына (claim) туш болгон өндүрүүчү анын чечилишин күтүп, анан чечим кабыл алат, ошондуктан «талап кылынган, бирок эч качан жеткирилбеген» учур билдирилген чек катары кабыл алынбайт. Дарбазалар өзөктөр боюнча өзүнчө кэш саптарына толтурулат, бир өндүрүүчүнүн эскертүүсү коңшу өзөктүн уйку абалын жараксыз кылбайт.

Сокет жайгаштыруу эки жолу кокустук тандоону колдонот: ар жолу эки ядронуңун бош санагычтарын окуп жеңилириңди тандайт, глобалдык lock талап кылбайт, бардык ядролордун атомдук сүрөтүн да талап кылбайт. `CoreLoadTable`'дун санагычтары бири-бирине көз карандысыз, тандоо натыйжасы жайгаштыруу колдонулушу гана, синхронизация чекити эмес; чыныгы туруктуулук `OwnedConnGuard` менен камсыздалат, канал толгондо, жок кылууда жана жабууда конверт жок кылууда так бир ээлетүү кайтарылат. Тандоочу абалы порт менен оң ядрода калат, `PowerOfTwo` жана `RoundRobin` туруктуу убакытта, `LeastLoaded` сызыктуу сканерлөөдө.
