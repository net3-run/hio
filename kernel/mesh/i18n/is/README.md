# hio_mesh

Tengslalag yfir kjarna í hio-kerfistíma, þýtt fyrir felldarminn fleirra-kjarna og þræðatengdum kerfistíma. Það viðheldur beinni einn-herma einn-neytandi renni fyrir hvern kjarna, viðheldur póstskáp fyrir hvern kjarna sem ytri hermendur geta skráð samtíma, og notar svefnhjón til að samræma vökun yfir kjarna.

Á renna og póstskáp er veitt í þrjú undirkerfi: `SockDispatcher` dreifar ótengðum tenglum sem færist á hlustunarborgun út á kjarna eftir álagi; `SpawnHub` stofnar póstskáp fyrir hvern kjarna og skiptir í starfsmann og viðskipti, `SpawnClient::spawn_on` skilar `!Send` future í ákveðinn kjarna til framkvæmdar; `Sharded<T>` heldur `!Send` þjónustudæmi á eiginlegrum þræði fyrir hvern kjarna og veitir gögn yfir kjarna. Þessar leiðir flytja eingöngu eiginleika og deila ekki vinnustigi.

## Kjarnaeiginleikar

- Óvænt úthlögð stýrð SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` úthlutar aðeins `core_cnt²` stk. af `CachePad<LazySpscRing<T>>` höfuðum; slóðagrunnurinn er úthlögur við fyrstu skrifa. Stýrð pör án samskipta og ónotuð þvermál nota ekki slóðminni. `CachePad` er jafnað að 128 báta á x86_64 og aarch64, nágrannastýrð pör keppa ekki um geymslulínur. Matrix er `!Sync`, `split` skilar einstökum `CoreEndpoint` fyrir hvern kjarna; endpoint er `Send` en `!Sync`, sem tryggir að hver hringur sé með einn framleiðandareglu og einn notandareglu.
- Floytaður bótlausur MPSC-póstskápur: `MpscInbox<T>` geymir gildi beint í `hio_queue::MpscSeg<T>`, úthlutar ekki áður en fyrsta hleðslu, stöðugt streymi endurnýtir 64-gáttablokkir og geymir tveggja aukaflötir, pakkar ekki lengur hvert skilaboð í baka. Hleðslu fer fyrst í gegnum `pending_cnt.fetch_add(1, Release)` áður en gildi er skrifað, endurskoðun svefnhjóns kemur í veg fyrir að gefið eða sé tæpað; `try_pop` tekur út og `fetch_sub(1, AcqRel)`, þegar stöðugátt án útgáfu kemur fram er afturhald frekar en hringjandi bið, `trim_spare` getur skilað aukaflötum. Hermar skrifa í gegnum `MpscPush<'_, T>`, póstskápurinn sjálfur helst `!Sync`, einn-neytandi skilyrði gildir.
- Svefnhjón vökun: `CoreWakeGate<R>` samræmir báðum megin með fjórum stöðum: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stöðumálinn endurnýtir `hio_queue::SleepGate` og lýsir sama Dekker-hjóni og framkvæmdari og aðrir hio hlutir. Hermar gefur út skilaboð fyrst, les stöðu eftir `light_barrier`; aðeins þrengi hjónið `CORE_SLEEPING -> CORE_PENDING` kallar `RemoteWake` inn í kjarna, bakendi setur `CORE_NOTIFIED` aðeins eftir samþykkt. Hermar sem stöðvast á `CORE_PENDING` bíða eftir að upptakan ljúki, telja ekki ómóttaka upptöku vera tilkynnta; mistök í vökun fela hjónið aftur í `CORE_SLEEPING`, næsti hermar (eða endurprófun kallarans) setur vökunina aftur á. Neytandi `prepare_sleep` fer fyrst í svefnstöðu (aðgerðin inniheldur endurhlið á ritunarbúrfæri heildar kerfis), endurskoðar hleðslu, leyfir endurstöðvun aðeins þegar engin vinnubirðir er til staðar; eftir endurstöðvun er kallað `finish_sleep`. `WakeMatrix<R>` geymir óháðan geymsluvöru-gegnum hjón fyrir hvern kjarna, má stofna sjálfstæð með `new` eða deila `CoreState` framkvæmdara með `new_with_state`.
- Fjarframkvæmd `!Send` future: takmörkun `SpawnClient::spawn_on` er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`, loka umgerving og útganga þurfa að fara yfir þræði, future sem lokið er myndað í markkjarna getur verið `!Send` og getur haldið `Rc`, `Cell`, `RefCell`. Markkjarni framkvæmir lokað þegar þræðurinn kemur inn í `CoreContext` og skráir future með `try_spawn_local`; paníka er tekin og umbreytt í `MeshError::TaskPanicked`. Niðurstaða kemur aftur í gegnum `RemoteJoinHandle<T>`, handfangið byggir á `hio_queue::Oneshot` læsulausri einn-gildis renni, markkjarni gefur niðurstöðu án læsingar, má bíða í upphafskjarna, þriðja kjarna eða ytri framkvæmdara; að skella handfangi hreinsar aðeins bið, ekki afstæði vinnubirðir.
- Samhverf fléttubústaður: `Sharded<T>` mynda `!Send` þjónustudæmi á eiginlegrum þræði fyrir hvern kjarna, `invoke_on` / `invoke_on_all` / `map_reduce` kallar yfir kjarna og safnar niðurstöðum, `stop` hleðst úr vinnubirðir áður en hver í senn er endurheimtur. `invoke_on` sendir aðeins eina vökun: eftir að vinnubirðir er í hleðslu merkir eigin rætur vökunar fléttsins mark_future og vaknar hringjandi; hringjandi flétts og stöðunarsignal deila sama læsulausa vökunarpláss, þegar gamalt vökunar er skipt út er gamli bakinn settur í afskiptakerfið, frekari auðklókn þegar plássið er eytt. `start_with_arg` tekur við kjarnaþáttum, `start_with_enter` setur inn komuvörð sem lifir með starfsþræðinum allt að endurtekju eftir að drífur er stofnað, ræður `init` og öllum köllum; `start_with_enter_tick` gerir fléttuframkvæmdara að halda áfram tímaramma kallarans.
- Stendla dreifing: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastsetur fjölda kjarna, hringstyrk, vökunarform og valstefnu, `split` gefur `SockCorePort` fyrir hvern kjarna, deilt `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` er geymsluvöru-gegnaður `AtomicU32` fyrir hvern kjarna; `SelectPolicy::PowerOfTwo` gerir aðeins tvær slaka lestur og velur mark á fastri tíma, `RoundRobin` notar eiginleika bíðu á endastöð, `LeastLoaded` fer línulega leit; tilviljunarslembur er `fastrand::Rng`, korn gefur kalli. Hver dreifing byrjar með því að `OwnedConnGuard::acquire` tekur álagsplássið hjá markkjarna; þegar hringur er fullur, afsalað eða lokað, er endurtekja sjálfvirk með eyðingu áföturs. Markkjarni tekur `AdoptedSock<S>` í gegnum `try_recv_from` eða `drain_inbox`, álagstoll heldur í við líftíma tengils, vörður minnkar tölu kjarna um einn eftir auðklókn, núll ef engin önnur tengi eru.

## Skráauppdráttur

- `src/lib.rs`: birgðayfirlýsingar, crate-rót endurgjörð, crate-stig skjalaskrá og algerð límmörk.
- `src/error.rs`: mismunandi mistök-geðingar `MeshError` og `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` og kjarna endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og framleiðandi handfang `MpscPush`.
- `src/wake.rs`: fjögurra stiga svefnhjón `CoreWakeGate` og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` og `RemoteJoinHandle` byggð á `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` samhverf fléttubústaður, tveggja skrefa upphaf og líftími komuvörðar.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fullkomið dæmi um fjarlæg framkvæmd `!Send` framtíða og stökklauppaðfærslu samkvæmt kjarna.

## Notkun og inntak

Hér er fullkomið keyrft dæmi sem samsvarar `examples/spawn_dispatch.rs`:

```rust
//! Keyra `!Send` future á vinnukjarna og dreifa stendlum yfir kjarna í netinu.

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

/// Móttaka fjarvarpaðra vinnukjarna.
const SPAWN_CORE: usize = 0;

/// Fjöldi tengla sem er sendur til dreifara.
const CONN_CNT: usize = 16;

/// Fjöldi kjarna sem dreifari nær yfir.
const CORE_CNT: usize = 3;

/// Hringstyrkur: hver dreifður tengill passa inn, engin endurtekja vegna fullri hleðslu.
const RING_CAP: usize = CONN_CNT;

/// Vigslótt og verkefnabústaður sem starfsþræður með í hverri umferð.
const BUDGET: usize = 32;

/// Línulegur líkjahtengill: ekki `Copy`, færist því eins og raunverulegur lýskjarni við dreifingu.
struct MockUnboundSock {
  /// Einnstæður kennir sem stendur í stað skrárlýskjarna.
  fd_id: usize,
}

/// Ákveðin mótaðilja sem er dregin af tengilkennara.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vökunahandfang sem er stytt af ótakmarkaðri renni.
///
/// Vökun sem send á milli svefnendurskoðunar og endurstöðvunar verður eftir í hleðslu,
/// starfsþræður munu því ekki stöðvast við tilkynningu sem hefur átt sér stað.
#[derive(Clone)]
struct ParkWake {
  /// Vakna starfsþræð sem hefur stöðvast.
  tx: Sender<()>,
}

impl ParkWake {
  /// Stofna móttökumót sem starfsþræðurinn heldur og samsvarandi handfang.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Stofna handfang fyrir kjarna sem heldur aldrei endurstöðvun.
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

/// Vökunar sem leysir stöðvun bíðandi þræða fyrir staðbundin verkefni.
struct ThreadWake {
  /// Þræður sem stöðvast í `block_on`.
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

/// Drifa `fut` á kallaðum þræði þar til það er lokið.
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

/// Hreinsa varpað vinnslótt og staðbundið verkefni fyrir einn kjarna þar til `stop` er stillt.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` keyrar fyrst biðandi vinnslótt, síðan í gegnum heildarbóklæki svefnhjóns
    // endurskoðar póstskáp og staðbundna hleðslu áður en endurstöðvun er leyfð.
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

/// Keyra `!Send` future á `SPAWN_CORE` og bíða eftir niðurstöðu.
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
    // Tveir `Rc<Cell>` staðbundnir breytur gera future `!Send`; bæði eru
    // aðeins stofnaðir og notaðir á vinnukjarna, aldrei á kallaðum þræði.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Skila stöðvunum starfsþræði, láta hring hans sjá stöðunarmerkið.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dreifa líkjahtenglum með tvöfaldri tilviljun og skoða álagsauðklókn.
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

  // Kjarni 0 þjónar sem móttakandi: hver tengill er valdur með tvöfalda
  // stefnu og færist í gegnum beinn hring markkjarna.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Hver endastöð hreinsar tengla sem sendir á sínum kjarna.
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

  // Að skella viðteknum tenglum losar allar vörðir og núllar álagsborðið.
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

## Hönnunarbakgrunnur

Tengsl yfir kjarna eru venjulega gerð á tvo vegu: deila einni almenngildri hleðslu eða stofna óháðar rennur fyrir hvern kjarna. Almenn hleðsla krefst almenngerðar samhæfingar, fleiri kjarna fleiri álagsþrýsting; óháðar rennur takmarka álag á milli eins pörs, en gáttastofn `core_cnt²` hringja getur verið miklu meir en raunverulegur tengslafjölgun. `hio_mesh` heldur læsulausu eiginleika óhæfra renna en biður gáttastofn til fyrstu skráningu: fasti kostur er aðeins `core_cnt²` hringhöfuð og `core_cnt` vökunar, raunverulegur kostur veks með virkum stefna-pörum. Óvirk kjarna-par néttuð gátta néttuð geymsluvöru-þrýsting.

Svefnhjón hönnun er sniðin að ósamhverfri kosti á báðum megin. Hermar gerir aðeins eina `light_barrier` og eina stöðulesu fyrir hvert skilaboð, `CORE_RUNNING` eða `CORE_NOTIFIED` mark ekki örvar kerfiskall; neytandi gerir aðeins eina `heavy_barrier` við hverja endurstöðvun og notar endurskoðun hleðslu eftir svefnstöðu til að loka glataðri vökunartíma. Aðeins hermar sem tekur við úr `CORE_SLEEPING` í `CORE_PENDING` kallar bakenda vökun, bakendi gefur út `CORE_NOTIFIED` aðeins eftir samþykkt; mistök fela hjónið aftur í `CORE_SLEEPING`, síðari hermar tilkynningar munu endurnýja vökunina. Hermar sem stöðvast á `CORE_PENDING` biðandi upptöku munu bíða eftir úrslitum, því „upptaka en aldrei skilað" hjónið kemur ekki fram sem tilkynnt. Hjónum er eiginlegra geymsluvöru-fylltar fyrir hvern kjarna, tilkynning frá einum herma ólíkt ólík hliðar kjarna svefnstöðu.

Stökklauppsetning notar tvítíma slembival: hvert skipti les aðeins tvo slaka teljara og velur léttari, engin algerðarlás, engin atóm-snið allra kjarna. Teljarar `CoreLoadTable` eru sjálfstæðir, valniður er aðeins uppsetningarskipti ekki samstillingarpunktur; raunhæfri rétta er tryggð með `OwnedConnGuard`, hringur fullur, afstaða og loka hendir nákvæmlega einn kost við bréf aflýsingu. Veljandi stöðuhald með port á sínum kjarna, `PowerOfTwo` og `RoundRobin` eru fasta tíma, `LeastLoaded` línuleg leit.
