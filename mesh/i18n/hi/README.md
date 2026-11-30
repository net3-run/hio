[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio रनटाइम का क्रॉस-कोर कंम्यूनिकेशन लेयर, शेयर्ड-मेमोरी मल्टीकोर और थ्रेड-बाइंड रनटाइम के लिए। यह प्रत्येक कोर जोड़ी के लिए एक डायरेक्टेड SPSC (सिंगल-प्रोड्यूसर-सिंगल-कंज़्यूमर) चैनल बनाए रखता है, प्रत्येक कोर के लिए एक ऐसे इनबॉक्स बनाए रखता है जिसमें बाहरी प्रोड्यूसर समानांतर रूप से लिख सकें, और क्रॉस-कोर विजिल के समन्वय के लिए त्रि-अवस्था स्लीप एज का उपयोग करता है।

चैनल और इनबॉक्स के ऊपर दो सबसिस्टम प्रदान किए जाते हैं: `SockDispatcher` लिसनिंग साइड पर प्राप्त अ-बाइंड सॉकेट को लोड के आधार पर विभिन्न कोरों में वितरित करता है; `SpawnHub` प्रत्येक कोर के लिए इनबॉक्स स्थापित करता है और उन्हें worker तथा client में विभाजित करता है, `SpawnClient::spawn_on` एक `!Send` फ्यूचर को निर्दिष्ट कोर पर निष्पादन हेतु प्रेषित करता है। दोनों पथ केवल स्वामित्व का हस्तांतरण करते हैं, कार्य की स्थिति साझा नहीं करते।

## मुख्य विशेषताएँ

- तनिक (लेज़ी) आवंटन वाला डायरेक्टेड SPSC मैट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` केवल `core_cnt²` `CachePad<LazySpscRing<T>>` हेडर आवंटित करता है, स्लॉट एरे का आवंटन प्रथम लेखन पर ही होता है। अ-संचारित निर्देशित जोड़ी और अ-उपयोगी विकर्ण स्लॉट मेमोरी नहीं घोंघाते। `CachePad` x86_64 तथा aarch64 पर 128 बाइट एलाइनमेंट के अनुसार व्यवस्थित रहता है, पड़ोसी निर्देशित जोड़ी एक-दूसरी की कैश लाइन की प्रतियोगिता नहीं करती। मैट्रिक्स `!Sync` है; `split` प्रत्येक कोर के लिए एक अद्वितीय `CoreEndpoint` अलग करता है; एंडपॉइंट `Send` परंतु `!Sync` है, जिससे हर रिंग में केवल एक प्रोड्यूसर थ्रेड और एक कंज़्यूमर थ्रेड रहने की गारंटी होती है।
- घुसपैठ वाली MPSC इनबॉक्स: `MpscInbox<T>` प्रत्येक मान के लिए एक `#[repr(C)]` एनvelope आवंटित करता है, लिंक नोड फ़ील्ड शून्य पर स्थित है, इसलिये प्रत्येक इनक्यूवरी में केवल एक बॉक्सिंग आवंटन और एक अ-प्रतीक्षा `swap` होता है। इनक्यूवरी में पहले पेंडिंग काउंट बढ़ाया जाता है, फिर लिंक प्रकाशित किया जाता है, स्लीप एज की पुनः-परीक्षण में जो तत्व लिंक हो रहे हों वह नज़र नहीं फूटते; कंज़्यूमर साइड की `try_pop` जब `PopRes::Busy` से टकराती है तो बैकऑफ़ का उपयोग करती है, खाली स्पिन नहीं करती। प्रोड्यूसर `MpscPush<'_, T>` के द्वारा लिखते हैं, इनबॉक्स स्वयं `!Sync` रहता है, सिंगल-कंज़्यूमर प्रतिबद्धता का पालन होता है।
- त्रि-अवस्था स्लीप एज विजिल: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` तीनों अवस्थाओं के द्वारा दोनों पक्षों का समन्वय करता है। प्रोड्यूसर पहले संदेश प्रकाशित करता है, `light_barrier` निष्पादित करता है, फिर अवस्था पढ़ता है; केवल `CORE_SLEEPING -> CORE_NOTIFIED` यह संकीर्ण एज ही `RemoteWake` को कर्नल में प्रवेश हेतु कॉल करता है। कंज़्यूमर `prepare_sleep` पहले स्लीप अवस्था में प्रवेश करता है, `heavy_barrier` निष्पादित करता है, फिर क्यू का पुनः-परीक्षण करता है, केवल तभी जब वास्तव में कार्य न हो तभी हंग की अनुमति होती है; हंग से लौटने पर `finish_sleep` कॉल होता है। `WakeMatrix<R>` प्रत्येक कोर के लिए एक स्वतंत्र कैश-लाइन-एलाइन्ड गेट संजोग रखा है, `new` के द्वारा स्वतंत्र रूप से अवस्था बनाई जा सकती है, या `new_with_state` के द्वारा निष्पादक का `CoreState` साझा किया जा सकता है।
- रिमोट निष्पादन `!Send` फ्यूचर: `SpawnClient::spawn_on` की प्रतिबद्धताएँ `F: AsyncFnOnce() -> T + Send + 'static` तथा `T: Send + 'static` हैं; क्लोज़र वातावरण और आउटपुट को थ्रेड-क्रॉसिंग चाहिए, क्लोज़र द्वारा लक्ष्य कोर के भीतर निर्मित फ्यूचर `!Send` हो सकता है, `Rc`, `Cell`, `RefCell` धारण कर सकता है। लक्ष्य कोर थ्रेड `CoreContext` में प्रवेश के बाद क्लोज़र निष्पादित करता है और `try_spawn_local` से फ्यूचर स्कीड्यूल करता है; पैनिक कापचर्ड करके `MeshError::TaskPanicked` में रूपांतरित कर दिया जाता है। परिणाम `RemoteJoinHandle<T>` के द्वारा लौटता है, यह हैंडल सिंगल-वैल्यू ऐटमिक स्लॉट पर आधारित है, मूल कोर, तीसरे कोर, या बाहरी निष्पादक में प्रतीक्षा की जा सकती है; हैंडल फेंकने से केवल प्रतीक्षा हट जाती है, कार्य रद्द नहीं होता।
- सॉकेट डिस्पैचिंग: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` कोर संख्या, रिंग क्षमता, विजिल मैट्रिक्स और चयन नीति को स्थिर करता है; `split` प्रत्येक कोर को एक `SockCorePort`, साझा `Arc<CoreLoadTable>` और `Arc<WakeMatrix<R>>` प्रदान करता है। `CoreLoadTable` प्रत्येक कोर के लिए एक कैश-लाइन-एलाइन्ड `AtomicU32` रखता है; `SelectPolicy::PowerOfTwo` केवल दो लूज़ रीड करता है और स्थिर समय में लक्ष्य चुनता है; `RoundRobin` पोर्ट-निजी कर्सर का उपयोग करता है; `LeastLoaded` रेखीय स्कैन करता है। प्रत्येक डिस्पैच में पहले `OwnedConnGuard::acquire` लक्ष्य लोड स्लॉट को आरक्षित करता है; रिंग पूर्ण, रद्दीकरण या बंद होने पर एनvelope के विघटन के साथ स्वतः रोलबैक होता है। लक्ष्य कोर `try_recv_from` या `drain_inbox` के द्वारा `AdoptedSock<S>` प्राप्त करता है; सॉकेट के जीवित रहने के दौरान लोड काउंट बना रहता है, गार्ड रिलीज़ होने पर उस कोर का काउंट एक घट जाता है, अन्य कनेक्शन न होने पर शून्य हो जाता है।

## मॉड्यूल संरचना

- `src/lib.rs`: मॉड्यूल घोषणाएँ, crate-रूट रि-एक्सपोर्ट, crate-स्तरीय दस्तावेज़ीकरण और वैश्विक लिनट प्रतिबंध।
- `src/error.rs`: `MeshError` के विभिन्न विफलता ब्रांच तथा `Result<T>` एलियास।
- `src/spsc.rs`: `MeshSpscMatrix` तथा प्रत्येक कोर का एंडपॉइंट `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` तथा प्रोड्यूसर हैंडल `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` त्रि-अवस्था एज तथा `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` तथा सिंगल-वैल्यू रीटर्न स्लॉट।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` तथा `SelectPolicy`।
- `examples/spawn_dispatch.rs`: रिमोट निष्पादन `!Send` फ्यूचर तथा कोर-वार सॉकेट डिस्पैचिंग का पूर्ण प्रदर्शन।

## उपयोग उदाहरण

निम्नलिखित पूर्ण चालू-उदाहरण `examples/spawn_dispatch.rs` के संगत है:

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

## डिज़ाइन पृष्ठभूमि

क्रॉस-कोर संचार के दो सामान्य उपाय हैं: एक वैश्विक क्यू साझा करना, या प्रत्येक कोर जोड़ी के लिए स्वतंत्र चैनल बनाना। वैश्विक क्यू को वैश्विक सिंक्रनाइज़ेशन की आवश्यकता होती है, कोर जितने ज़्यादा उतनी प्रतियोगिता ज़्यादा; स्वतंत्र चैनल प्रतियोगिता को एक कोर जोड़ी तक सीमित रखते हैं, परंतु `core_cnt²` रिंग स्लॉट मेमोरी वास्तविक संचार मात्रा से कहीं अधिक हो सकती है। `hio_mesh` स्वतंत्र चैनल की अ-लॉक प्रकृति को बनाए रखता है, एक साथ स्लॉट आवंटन को प्रथम लेखन तक स्थगित करता है: स्थिर लागत केवल `core_cnt²` रिंग हेडर तथा `core_cnt` विजिल गेट है, वास्तविक लागत सक्रिय निर्देशित जोड़ी के साथ बढ़ती है। आलस्य कोर जोड़ी न तो स्लॉट आवंटित करती है, न ही कैश लाइन प्रतियोगिता उत्पन्न करती है।

स्लीप एज का डिज़ाइन दोनों पक्षों की लागत के असममिति के लिए है। प्रोड्यूसर प्रत्येक संदेश पर केवल एक `light_barrier` तथा एक अवस्था रीड करता है; चल रहा या पहले से सूचित लक्ष्य सिस्टम कॉल उत्पन्न नहीं करता; कंज़्यूमर प्रत्येक हंग पर केवल एक `heavy_barrier` करता है, और स्लीप अवस्था में प्रवेश के बाद क्यू पुनः-परीक्षण से लुप्त विजिल विंडो को सील करता है। केवल वह संदेश जो वास्तव में `CORE_SLEEPING -> CORE_NOTIFIED` पार करता है वह बैकएंड विजिल कॉल करता है, इसलिये उच्च-थ्रुपुट पथ यूज़र स्तर पर रहता है, और केवल आलस्य पथ कर्नल की लागत उठाता है। गेट को कोर-वार स्वतंत्र कैश लाइन में भरा जाता है, एक प्रोड्यूसर की सूचना पड़ोसी कोर की स्लीप अवस्था को निष्क्रिय नहीं करती।

सॉकेट प्लेसमेंट द्वितीय-क्रम एश्वरता चयन का उपयोग करता है: प्रत्येक बार केवल दो कोरों की लूज़ काउंट पढ़ी जाती है और हल्का चुना जाता है, वैश्विक लॉक की आवश्यकता नहीं, न ही सारे कोरों की ऐटमिक स्नैपशॉट। `CoreLoadTable` के काउंटर स्वतंत्र हैं, चयन परिणाम केवल प्लेसमेंट संकेत है, सिंक्रनाइज़ेशन बिंदु नहीं; वास्तविक सटीकता `OwnedConnGuard` द्वारा सुनिश्चित की जाती है, रिंग पूर्ण, रद्दीकरण और बंद होने पर एनvelope विघटन के समय सटीक रूप से एक आरक्षण रोलबैक होता है। सलेक्टर अवस्था पोर्ट के साथ अपने कोर पर रहती है, `PowerOfTwo` तथा `RoundRobin` स्थिर समय के हैं, `LeastLoaded` रेखीय स्कैन है।
