# hio_mesh

hio चालकालावकालीन च्या क्रॉस-कोर संवाद पातळी, सामायिक स्मृती बहुकोर आणि थ्रेड-बाधक चालकालावकालीन साठी. ती प्रत्येक कोर जोडीसाठी एक दिशात्मक एका-उत्पादक-एका-वाटका चॅनेल धरून ठेवते, प्रत्येक कोरसाठी बाह्य उत्पादकांनी समांतर लिहिता येण्याजोगा इनबॉक्स ठेवते, आणि स्लीप-एजद्वारे क्रॉस-कोर जागरांचा समन्वय साधते.

चॅनेल आणि इनबॉक्सवर आधारित तीन उप-सिस्टीम प्राप्ती: `SockDispatcher` लक्षण टप्प्यावर मिळालेल्या अ-जोडलेल्या सोकेट्सचा भारानुसार विविध कोरमध्ये वांटपा करतो; `SpawnHub` प्रति-कोर इनबॉक्स तयार करून worker व client मध्ये विभागतो, `SpawnClient::spawn_on` हे `!Send` future विहित कोरवर निष्पादनासाठी पाठवतो; `Sharded<T>` प्रत्येक कोरसाठी समर्पित थ्रेडवर एक `!Send` सेवा इन्स्टन्स ठेवतो आणि क्रॉस-कोर कॉल इनट्री प्रदान करतो. ही सर्व मार्गे केवळ मालकी हस्तांतरण करतात, कार्य स्थिती सामायीकृत करत नाहीत.

## मुख्य वैशिष्ट्ये

- आलसी वाटप असलेले दिग्दर्शित SPSC मॅट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` फक्त `core_cnt²` इतक्या `CachePad<LazySpscRing<T>>` शीर्षकांचे वाटप करते, तर स्लॉट अरे पहिल्यांदा लेखन झाल्यावरच वाटप केले जातात. ज्या दिग्दर्शित जोड्यांमध्ये संप्रेषण झालेले नाही आणि कर्णरेषेवरील वापरात नसलेले घटक स्लॉट मेमरी घेत नाहीत. `CachePad` x86_64 आणि aarch64 वर 128 बाइट्सने संरेखित असते, त्यामुळे शेजारील दिग्दर्शित जोड्या एकमेकांशी कॅश लाइनसाठी संघर्ष करत नाहीत. मॅट्रिक्स `!Sync` आहे; `split` प्रत्येक कोअरसाठी अद्वितीय `CoreEndpoint` वेगळा करतो; एंडपॉइंट `Send` परंतु `!Sync` असल्यामुळे प्रत्येक रिंगला एकच निर्माता थ्रेड आणि एकच ग्राहक थ्रेड असल्याची हमी मिळते.
- विभाजित box-रहित MPSC इनबॉक्स: `MpscInbox<T>` मूल्ये थेट `hio_queue::MpscSeg<T>` मध्ये ठेवतो, पहिल्या वेळी रांगेत टाकण्यापूर्वी allocation करत नाही, स्थिर प्रवाह 64-स्लॉट ब्लॉकनुसार पुन्हा वापरतो आणि दोन संपत्ती ब्लॉक ठेवतो, प्रत्येक संदेशाला box करणार नाही. रांगेत टाकताना आधी `pending_cnt.fetch_add(1, Release)` करून मग मूल्य लिहितात, स्लीप-एजच्या पुनरीक्षणात प्रकाशीत होत असलेला घटक चुकून जात नाही; `try_pop` काढल्यानंतर `fetch_sub(1, AcqRel)` करतो, आधीच ठिकाणाच असलेला पण प्रकाशित न झालेला घटक भेटल्यास spin न करून backoff करतात, `trim_spare` संपत्ती ब्लॉक परत देऊ शकतो. उत्पादक `MpscPush<'_, T>` द्वारे लिहित, इनबॉक्स स्वतः `!Sync` राहतो, एका वाटकाची अट पूर्ण होते.
- स्लीप-एज जागर: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` या चार अवस्थांनी दोन्ही बाजूंचा समन्वय साधतो, स्थिती-यंत्र `hio_queue::SleepGate` पुनर्वापर करते, चालक व इतर hio घटकांशी एकाच Dekker एज बंद करते. उत्पादक आधी संदेश प्रकाशित करतो, `light_barrier` चालवल्यानंतर अवस्था वाचतो; फक्त `CORE_SLEEPING -> CORE_PENDING` ही किली एजच `RemoteWake` करून कर्नलमध्ये जाते, backend स्वीकारल्यानंतर `CORE_NOTIFIED` लावते. `CORE_PENDING` वर आडखळ झालेला उत्पादक या claim निश्चित होईपर्यंत वाट पाहतो, पोहोचलेली नसलेली claim notified मानत नाही; जागर अयशस्वी झाल्यास एज `CORE_SLEEPING` कडे परतवतो, पुढील उत्पादक (किंवा caller retry) जागर पुन्हा प्रारंभ करतो. वाटका `prepare_sleep` आधी स्लीप-अवस्थेत जातो (ही कृती संपूर्ण प्रक्रिया write buffer flush साठी एकत्रित), मग रांग पुन्हा तपासतो, खरोखर काम नसल्यासच suspend परवान; suspend परत आल्यानंतर `finish_sleep` चालवतो. `WakeMatrix<R>` प्रत्येक कोरसाठी स्वतंत्र cache-line-aligned gate ठेवतो, `new` ने स्वतंत्र अवस्था उभारता येते, `new_with_state` ने चालकाच्या `CoreState` सामायीकृत करता येते.
- दूरस्थ निष्पादन `!Send` future साठी: `SpawnClient::spawn_on` ची अट `F: AsyncFnOnce() -> T + Send + 'static` व `T: Send + 'static` आहे, closure वातावरण व आउटपुटला क्रॉस-थ्रेड हवा असतो, closure target कोरमध्ये तयार केलेला future `!Send` असू शकतो, `Rc`, `Cell`, `RefCell` धरू शकतो. target कोर थ्रेड `CoreContext` मध्ये गेल्यानंतर closure चालवतो आणि `try_spawn_local` ने future schedule करतो; panic catch करून `MeshError::TaskPanicked` मध्ये रूपांतरित करतात. निकाल `RemoteJoinHandle<T>` द्वारे परततो, हा handle `hio_queue::Oneshot` lock-free एक-मूल्य चॅनेलवर आधारित आहे, target कोर निकाल प्रकाशित करताना lock घेत नाही, मूळ कोर, तिसरा कोर किंवा बाह्य चालक मध्ये वाट पाहता येतो; handle टाकल्यास फक्त expect संपतो, task cancel होत नाही.
- सममिती sharded container: `Sharded<T>` प्रत्येक कोरसाठी समर्पित थ्रेडवर एक `!Send` सेवा इन्स्टन्स तयार करतो, `invoke_on` / `invoke_on_all` / `map_reduce` क्रॉस-कोर कॉल करून निकाल एकत्रित करतात, `stop` आधी tasks drain करून मग एका-एक करून reclaim करतो. `invoke_on` फक्त एकदा जागर पाठवतो: task रांगेत गेल्यानंतर shard स्वतःचा root जागरा target Future mark करून loop जागवतो; shard loop व stop signal समान lock-free जागर slot वापरतात, जुन्या जागरा बदलताना फक्त जुने box retirement linked list ला लावतात, slot destruct होईपर्यंत release करत नाहीत. `start_with_arg` प्रति-कोर parameter स्वीकारतो, `start_with_enter` driver उभारल्यानंतर वर्क थ्रेडच्या कायमतेपर्यंत राहणारा enter guard बसवतो, `init` व सर्व कॉल्स कवर करतो; `start_with_enter_tick` shard चालकला caller चालकालावकालीन timer tick वापरवतो.
- सोकेट डिस्पॅचिंग: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` कोर संख्या, ring क्षमता, जागर matrix व निवड policy निश्चित करते, `split` प्रति कोर एक `SockCorePort`, सामायिक `Arc<CoreLoadTable>` व `Arc<WakeMatrix<R>>` देतो. `CoreLoadTable` प्रत्येक कोरसाठी एक cache-line-aligned `AtomicU32` ठेवतो; `SelectPolicy::PowerOfTwo` फक्त दोन relaxed reads करून स्थिर वेळेत target निवडतो, `RoundRobin` port-निजी cursor वापरतो, `LeastLoaded` linear scan करतो; random स्रोत `fastrand::Rng` आहे, seed caller देतो. प्रत्येक डिस्पॅचमध्ये आधी `OwnedConnGuard::acquire` target load slot ocupa करते, ring पुरले, cancel किंवा close झाल्यास envelope destruct होताना आपोआप rollback होते. target कोर `try_recv_from` किंवा `drain_inbox` ने `AdoptedSock<S>` मिळवतो, सोकेट जिवंत असताना load गणती टिकते, guard release झाल्यानंतर त्या कोरची गणती एक कमी करते, इतर connection नसल्यास शून्य होते.

## फाइल विन्यस

- `src/lib.rs`: मॉड्यूल घोषणा, क्रेट रूट री-एक्सपोर्ट्स, क्रेट-स्तरीय दस्तऐवज आणि ग्लोबल lint निर्बंध.
- `src/error.rs`: `MeshError` चे अपयशाचे विविध व्हेरियंट्स आणि `Result<T>` उपनाम.
- `src/spsc.rs`: `MeshSpscMatrix` आणि प्रति-कोअर एंडपॉइंट `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` आणि निर्माता हँडल `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` चार-अवस्था एज व `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` व `hio_queue::Oneshot`-आधारित `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` सममिती sharded container, दोन-टप्प्यांची सुरुवात व enter guard जीवनचक्र.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` आणि `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` फ्युचर दूरस्थ चालविणे आणि प्रति-कोअर सॉकेट वितरण यांचे संपूर्ण प्रात्यक्षिक.

## वापर व इंटरफेस

खालील संपूर्ण, चालवता येण्याजोगे उदाहरण `examples/spawn_dispatch.rs` शी संबंधित आहे:

```rust
//! वर्क कोरवर `!Send` future चालवणे आणि mesh मधील विविध कोरमध्ये सोकेट्स डिस्पॅच करणे.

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

/// दूरस्थ spawn केलेला वर्क कोर स्वीकारणे.
const SPAWN_CORE: usize = 0;

/// डिस्पॅचरला दिलेल्या सोकेट्सची संख्या.
const CONN_CNT: usize = 16;

/// डिस्पॅचरकडून कवर केलेली कोर संख्या.
const CORE_CNT: usize = 3;

/// ring क्षमता: प्रत्येक डिस्पॅच केलेला सोकेट समर्थित करता येतो, रांग भरल्यामुळे rollback होत नाही.
const RING_CAP: usize = CONN_CNT;

/// प्रत्येक round मध्ये वर्क थ्रेडने हाताळलेल्या jobs व tasks चे बजेट.
const BUDGET: usize = 32;

/// रेषीय सोकेट सिम्युलेशन: `Copy` नाही, म्हणून डिस्पॅच करताना खऱ्या descriptor सारखा move होतो.
struct MockUnboundSock {
  /// फाइल descriptor नुसारचा एकमेव ओळख.
  fd_id: usize,
}

/// सोकेट ओळखीवरून निघणारी निश्चित प्रतिरोधावती address.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// अ-सीमित चॅनेलद्वारे आधारित जागराचा handle.
///
/// स्लीप पुनरीक्षण व suspend दरम्यान पाठवलेला जागर रांगेत राहतो, त्यामुळे
/// वर्क थ्रेड आधीच झालेल्या notification वर block होत नाही.
#[derive(Clone)]
struct ParkWake {
  /// suspend केलेला वर्क थ्रेड जागवणे.
  tx: Sender<()>,
}

impl ParkWake {
  /// वर्क थ्रेडकडे असलेला receive टोक व त्याचा संबंधित handle तयार करणे.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// कधीही suspend न होणारा कोर साठी handle तयार करणे.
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

/// expect करणाऱ्या थ्रेडच्या suspend मुक्त करणारा लोकल task जागरा.
struct ThreadWake {
  /// `block_on` मध्ये block केलेला थ्रेड.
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

/// कॉल करणारा थ्रेडवर `fut` पूर्ण होईल तोवर चालवणे.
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

/// एका कोरसाठी निलंबित jobs व लोकल tasks drain करणे, `stop` set होईल तोवर.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` आधी रांगेत असलेले jobs चालवतो, मग स्लीप gate च्या full barrier पासून
    // इनबॉक्स व लोकल रांग पुन्हा तपासतो, मग suspend करणे परवान.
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

/// `SPAWN_CORE` वर `!Send` future चालवून निकालची वाट पाहणे.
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
    // दोन `Rc<Cell>` स्थानिक चल या future ला `!Send` करतात; दोन्ही फक्त
    // वर्क कोरवर तयार व वापरले जातात, कॉल करणारा थ्रेडवर कधीही नाही.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // suspend केलेला वर्क थ्रेड सोडवा, त्याच्या loop मध्ये stop flag पाहण्यासाठी.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// द्वितीय random selection ने सिम्युलेटेड सोकेट्स डिस्पॅच करून load discharge तपासणे.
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

  // कोर 0 acceptor म्हणून: प्रत्येक सोकेट द्वितीय random
  // policy ने निवडला जातो, आणि target कोरच्या directed ring मधून move होतो.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // प्रत्येक port स्वतःच्या कोरकडे पाठवलेले सोकेट्स drain करतो.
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

  // स्वीकारलेले सोकेट्स टाकून सर्व guards सोडवतो आणि load तालिका शून्य करते.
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

## रचनेची पार्श्वभूमी

क्रॉस-कोर संवादासाठी दोन प्रचलित पद्धती: एक global रांग सामायिक करणे, किंवा प्रत्येक कोर जोडीसाठी स्वतंत्र चॅनेल उभारणे. सामायिक रांगला global sync हवा असतो, कोर जितके जास्त तितका contention जास्त; स्वतंत्र चॅनेल contention एक जोडीवर मर्यादित करतो, पण `core_cnt²` ring चे slot memory खरे संवाद प्रमाणापेक्षा खूप जास्त असू शकते. `hio_mesh` स्वतंत्र चॅनेलचा lock-free स्वभाव टिकवून slot allocation पहिल्या write पर्यंत पुसट करतो: fixed खर्च फक्त `core_cnt²` ring headers व `core_cnt` जागर gates, वास्तविक खर्च active directed जोड्यांसह वाढतो. निष्क्रिय कोर जोडी कोणतेही slot allocate करत नाही, नक्कीच cache-line contention निर्माण करत नाही.

स्लीप-एजचा डिझाइन दोन्ही बाजूंच्या खर्चाची asymmetry ध्यावात घेते. उत्पादक प्रत्येक संदेशावर फक्त एकदा `light_barrier` व एकदा अवस्था read करतो, `CORE_RUNNING` or `CORE_NOTIFIED` target system call trigger करत नाही; वाटका प्रत्येक suspend ला फक्त एकदा `heavy_barrier` करतो, स्लीप-अवस्थेत गेल्यानंतरची रांग पुनरीक्षणाने lost-wake window बंद करतो. फक्त `CORE_SLEEPING` पासून `CORE_PENDING` claim केलेला उत्पादकच backend जागरा कॉल करतो, backend स्वीकारल्यानंतर `CORE_NOTIFIED` प्रकाशित करते; अयशस्वी झाल्यास `CORE_SLEEPING` कडे परततो, पुढील उत्पादकांची notification हा जागर पुन्हा प्रारंभ करते. `CORE_PENDING` मधील in-flight claim वर आडखळ झालेला उत्पादक तो निश्चित होईपर्यंत वाट पाहतो, म्हणून "claim झाले पण कधीही पोहोचले नाही" ही एज notified मानली जात नाही. gate प्रति कोर स्वतंत्रपणे cache-line भरते, एका उत्पादकाची notification जवळच्या कोरच्या स्लीप-अवस्थाला invalidate करत नाही.

सॉकेट प्लेसमेंटसाठी पॉवर-ऑफ-टू यादृच्छिक निवड वापरली जाते: प्रत्येक वेळी फक्त दोन कोअरच्या रिलॅक्स्ड मोजण्या वाचल्या जातात आणि त्यापैकी हलकी निवडली जाते; ग्लोबल लॉक किंवा सर्व कोअरचा अॅटॉमिक स्नॅपशॉट आवश्यक नसतो. `CoreLoadTable` मधील मोजण्या एकमेकांपासून स्वतंत्र आहेत आणि निवडीचा निकाल हा प्लेसमेंटचा संकेत आहे, सिंक्रोनायझेशन बिंदू नाही; खरी योग्यता `OwnedConnGuard` द्वारे सुनिश्चित केली जाते—रिंग भरणे, रद्द करणे आणि बंद करणे या सर्वांमध्ये एन्व्हलप नष्ट होताना ताबा अचूक एकदाच रोलबॅक होतो. सिलेक्टरची स्थिती पोर्टसोबत त्या कोअरमध्येच राहते; `PowerOfTwo` आणि `RoundRobin` स्थिर वेळात चालतात, तर `LeastLoaded` रेषीय स्कॅन करतो.
