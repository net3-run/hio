[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio रनटाइमसाठीचा आंतर-कोअर संप्रेषण स्तर, जो शेअर्ड-मेमरी मल्टीकोअर आणि थ्रेड-पिन्ड रनटाइमसाठी आहे. तो प्रत्येक कोअर जोडीसाठी एक दिग्दर्शित सिंगल-प्रोड्युसर सिंगल-कन्झ्युमर चॅनल राखतो, प्रत्येक कोअरसाठी बाह्य निर्माते समवर्तीपणे लिहू शकतील असा इनबॉक्स राखतो आणि तीन-स्थिती स्लीप एज वापरून आंतर-कोअर वेकअप समन्वयित करतो.

चॅनल आणि इनबॉक्सच्या आधारे दोन उपप्रणाली पुरवल्या जातात: `SockDispatcher` ऐकणाऱ्या बाजूला मिळालेले अनबाउंड सॉकेट लोडनुसार विविध कोअरमध्ये विखुरतो; `SpawnHub` प्रत्येक कोअरसाठी इनबॉक्स तयार करून तो worker आणि client मध्ये विभागतो, आणि `SpawnClient::spawn_on` `!Send` फ्युचर निर्दिष्ट कोअरवर चालविण्यासाठी पाठवतो. दोन्ही मार्ग फक्त मालकी हस्तांतरित करतात; कार्याची स्थिती शेअर करत नाहीत.

## मुख्य वैशिष्ट्ये

- आलसी वाटप असलेले दिग्दर्शित SPSC मॅट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` फक्त `core_cnt²` इतक्या `CachePad<LazySpscRing<T>>` शीर्षकांचे वाटप करते, तर स्लॉट अरे पहिल्यांदा लेखन झाल्यावरच वाटप केले जातात. ज्या दिग्दर्शित जोड्यांमध्ये संप्रेषण झालेले नाही आणि कर्णरेषेवरील वापरात नसलेले घटक स्लॉट मेमरी घेत नाहीत. `CachePad` x86_64 आणि aarch64 वर 128 बाइट्सने संरेखित असते, त्यामुळे शेजारील दिग्दर्शित जोड्या एकमेकांशी कॅश लाइनसाठी संघर्ष करत नाहीत. मॅट्रिक्स `!Sync` आहे; `split` प्रत्येक कोअरसाठी अद्वितीय `CoreEndpoint` वेगळा करतो; एंडपॉइंट `Send` परंतु `!Sync` असल्यामुळे प्रत्येक रिंगला एकच निर्माता थ्रेड आणि एकच ग्राहक थ्रेड असल्याची हमी मिळते.
- इंट्रुसिव्ह MPSC इनबॉक्स: `MpscInbox<T>` प्रत्येक मूल्यासाठी एक `#[repr(C)]` एन्व्हलप वाटप करतो; लिंक नोड शून्य क्रमांकाच्या फील्डमध्ये असल्यामुळे, एका एनक्यूमध्ये फक्त एक बॉक्स्ड वाटप आणि एक वेट-फ्री `swap` होतो. एनक्यू आधी प्रलंबित मोजणी वाढवतो आणि नंतर लिंक प्रकाशित करतो, त्यामुळे स्लीप एजची पुन्हा तपासणी लिंक होत असलेले घटक चुकवत नाही; ग्राहक बाजूचा `try_pop` `PopRes::Busy` आल्यावर बॅकऑफ वापरतो, रिकामी फिरत राहात नाही. निर्माते `MpscPush<'_, T>` मार्फत लिहितात, इनबॉक्स स्वतः `!Sync` राहतो, त्यामुळे एकल-ग्राहक निर्बंध कायम राहतो.
- तीन-स्थिती स्लीप एज वेकअप: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` या तीन स्थितींमधून दोन्ही बाजूंचा समन्वय साधतो. निर्माता आधी संदेश प्रकाशित करतो, `light_barrier` चालवून नंतर स्थिती वाचतो; फक्त `CORE_SLEEPING -> CORE_NOTIFIED` या अरुंद एजवर `RemoteWake` चालवून कर्नलमध्ये प्रवेश केला जातो. ग्राहकाचे `prepare_sleep` आधी स्लीप स्थितीत जाते, `heavy_barrier` चालवते आणि नंतर रांग पुन्हा तपासते; खरोखरच काम नसल्याची खात्री झाल्यावरच पार्क करण्याची परवानगी दिली जाते. पार्कमधून परत आल्यावर `finish_sleep` चालवले जाते. `WakeMatrix<R>` प्रत्येक कोअरसाठी स्वतंत्र, कॅश-लाइन-संरेखित गेट ठेवतो; `new` ने स्वतंत्र स्थिती तयार करता येते किंवा `new_with_state` ने एक्झिक्युटरची `CoreState` शेअर करता येते.
- `!Send` फ्युचर दूरस्थ चालविणे: `SpawnClient::spawn_on` चे निर्बंध `F: AsyncFnOnce() -> T + Send + 'static` आणि `T: Send + 'static` आहेत; क्लोजरचे वातावरण आणि आउटपुट थ्रेड्समध्ये जाणे आवश्यक असते, परंतु लक्ष्य कोअरमध्ये क्लोजरने तयार केलेला फ्युचर `!Send` असू शकतो आणि `Rc`, `Cell`, `RefCell` धारण करू शकतो. लक्ष्य कोअर, थ्रेड `CoreContext` मध्ये प्रवेश केल्यानंतर क्लोजर चालवतो आणि `try_spawn_local` ने फ्युचर शेड्यूल करतो; पॅनिक पकडला जातो आणि `MeshError::TaskPanicked` मध्ये रूपांतरित केला जातो. निकाल `RemoteJoinHandle<T>` मार्फत परत मिळतो; हे हँडल एकल-मूल्य अॅटॉमिक स्लॉटवर आधारित आहे आणि मूळ कोअर, तिसऱ्या कोअर किंवा बाह्य एक्झिक्युटरमध्ये त्याची प्रतीक्षा करता येते; हँडल टाकून दिल्यास फक्त प्रतीक्षा सोडली जाते, कार्य रद्द होत नाही.
- सॉकेट वितरण: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` कोअर संख्या, रिंग क्षमता, वेकअप मॅट्रिक्स आणि निवड धोरण निश्चित करतो; `split` प्रत्येक कोअरसाठी एक `SockCorePort`, तसेच शेअर केलेले `Arc<CoreLoadTable>` आणि `Arc<WakeMatrix<R>>` देते. `CoreLoadTable` प्रत्येक कोअरसाठी एक कॅश-लाइन-संरेखित `AtomicU32` ठेवतो; `SelectPolicy::PowerOfTwo` फक्त दोन रिलॅक्स्ड वाचने करतो आणि स्थिर वेळेत लक्ष्य निवडतो, `RoundRobin` पोर्ट-खाजगी कर्सर वापरतो आणि `LeastLoaded` रेषीय स्कॅन करतो. प्रत्येक वितरणात आधी `OwnedConnGuard::acquire` लक्ष्याचा लोड स्लॉट ताब्यात घेतो; रिंग भरली असल्यास, रद्द केल्यास किंवा बंद केल्यास एन्व्हलप नष्ट होताना तो ताबा आपोआप मागे घेतला जातो. लक्ष्य कोअर `try_recv_from` किंवा `drain_inbox` मार्फत `AdoptedSock<S>` मिळवतो; सॉकेट जिवंत असेपर्यंत लोड मोजणी कायम राहते, गार्ड सोडल्यानंतर त्या कोअरची मोजणी एकने कमी होते आणि दुसरे कनेक्शन नसल्यास ती शून्यावर येते.

## मॉड्यूल रचना

- `src/lib.rs`: मॉड्यूल घोषणा, क्रेट रूट री-एक्सपोर्ट्स, क्रेट-स्तरीय दस्तऐवज आणि ग्लोबल lint निर्बंध.
- `src/error.rs`: `MeshError` चे अपयशाचे विविध व्हेरियंट्स आणि `Result<T>` उपनाम.
- `src/spsc.rs`: `MeshSpscMatrix` आणि प्रति-कोअर एंडपॉइंट `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` आणि निर्माता हँडल `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ची तीन-स्थिती एज आणि `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` आणि एकल-मूल्य परतीचा स्लॉट.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` आणि `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` फ्युचर दूरस्थ चालविणे आणि प्रति-कोअर सॉकेट वितरण यांचे संपूर्ण प्रात्यक्षिक.

## वापराचे उदाहरण

खालील संपूर्ण, चालवता येण्याजोगे उदाहरण `examples/spawn_dispatch.rs` शी संबंधित आहे:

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

## रचनेची पार्श्वभूमी

आंतर-कोअर संप्रेषणासाठी दोन सामान्य पद्धती आहेत: एक ग्लोबल रांग शेअर करणे किंवा प्रत्येक कोअर जोडीसाठी स्वतंत्र चॅनल तयार करणे. शेअर केलेल्या रांगेस ग्लोबल सिंक्रोनायझेशन लागते; कोअर जितके जास्त, संघर्ष तितका जास्त. स्वतंत्र चॅनल संघर्ष कोअर जोडीपुरता मर्यादित ठेवतात, परंतु `core_cnt²` रिंगची स्लॉट मेमरी प्रत्यक्ष संप्रेषणाच्या तुलनेत खूप जास्त असू शकते. `hio_mesh` स्वतंत्र चॅनलचा लॉक-फ्री गुणधर्म कायम ठेवतो, त्याच वेळी स्लॉट वाटप पहिल्या लेखनापर्यंत पुढे ढकलतो: स्थिर खर्च फक्त `core_cnt²` रिंग शीर्षके आणि `core_cnt` वेक गेट्स इतका आहे, तर प्रत्यक्ष खर्च सक्रिय दिग्दर्शित जोड्यांच्या संख्येनुसार वाढतो. निष्क्रिय कोअर जोड्यांसाठी स्लॉट वाटप होत नाही आणि कॅश लाइन संघर्षही निर्माण होत नाही.

स्लीप एजची रचना दोन्ही बाजूंच्या खर्चातील असमानता लक्षात घेऊन केली आहे. निर्माता प्रत्येक संदेशावर फक्त एक `light_barrier` आणि एक स्थिती वाचन करतो; चालू असलेल्या किंवा आधीच सूचित केलेल्या लक्ष्यामुळे सिस्टम कॉल होत नाही; ग्राहक प्रत्येक पार्कवर फक्त एक `heavy_barrier` करतो आणि स्लीप स्थितीत गेल्यानंतर रांगेची पुन्हा तपासणी करून हरवलेल्या वेकअपची विंडो बंद करतो. `CORE_SLEEPING -> CORE_NOTIFIED` खरोखर ओलांडणारे संदेशच बॅकएंड वेकअप चालवतात, त्यामुळे उच्च-थ्रूपुट मार्ग वापरकर्ता-अवकाशात राहतो आणि कर्नलची किंमत फक्त निष्क्रिय मार्गावर चुकविली जाते. गेट्स प्रति-कोअर स्वतंत्रपणे कॅश लाइन पॅड केलेली आहेत, त्यामुळे एका निर्मात्याची सूचना शेजारील कोअरच्या स्लीप स्थिती अवैध करत नाही.

सॉकेट प्लेसमेंटसाठी पॉवर-ऑफ-टू यादृच्छिक निवड वापरली जाते: प्रत्येक वेळी फक्त दोन कोअरच्या रिलॅक्स्ड मोजण्या वाचल्या जातात आणि त्यापैकी हलकी निवडली जाते; ग्लोबल लॉक किंवा सर्व कोअरचा अॅटॉमिक स्नॅपशॉट आवश्यक नसतो. `CoreLoadTable` मधील मोजण्या एकमेकांपासून स्वतंत्र आहेत आणि निवडीचा निकाल हा प्लेसमेंटचा संकेत आहे, सिंक्रोनायझेशन बिंदू नाही; खरी योग्यता `OwnedConnGuard` द्वारे सुनिश्चित केली जाते—रिंग भरणे, रद्द करणे आणि बंद करणे या सर्वांमध्ये एन्व्हलप नष्ट होताना ताबा अचूक एकदाच रोलबॅक होतो. सिलेक्टरची स्थिती पोर्टसोबत त्या कोअरमध्येच राहते; `PowerOfTwo` आणि `RoundRobin` स्थिर वेळात चालतात, तर `LeastLoaded` रेषीय स्कॅन करतो.
