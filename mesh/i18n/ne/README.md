[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio रनटाइमको क्रस-कोर सञ्चार तह, सेयर मेमोरि मल्टिकोर र थ्रेड-बाउन्ड रनटाइमको लागि। यसले प्रत्येक कोर जोडीको लागि एउटा निर्देशित सिंगल-प्रोड्युसर सिंगल-कन्स्युमर च्यानल, र प्रत्येक कोरको लागि बाह्य प्रोड्युसरले समानान्तर लेखन गर्न सक्ने इनबक्स राख्छ, र तीन-अवस्थामिक स्लीप एजले क्रस-कोर वेकअप समन्वय गर्छ।

च्यानल र इनबक्समाथि दुई उप-प्रणाली: `SockDispatcher` ले लिस्टनिङ तिरबाट आएका अनबौन्ड सकेटहरूलाई लोड अनुसार विभिन्न कोरहरूमा वितरण गर्छ; `SpawnHub` ले कोर अनुसार इनबक्स बनाउँछ र worker र client मा विभाजन गर्छ, `SpawnClient::spawn_on` ले `!Send` future लाई निर्धारित कोरमा चलाउन पठाउँछ। दुवै बाटोमा स्वामित्व मात्र ढिल्लिन्छ, कार्य अवस्था साझा हुँदैन।

## केन्द्रिय विशेषताहरू

- लेजी एलाकेसन निर्देशित SPSC म्याट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` ले मात्र `core_cnt²` वटा `CachePad<LazySpscRing<T>>` हेडर एलाकेट गर्छ, स्लट एरे पहिलो लेखनमा मात्र एलाकेट हुन्छ। सञ्चार नभएका निर्देशित जोडीहरू र प्रयोग नभएका डायगोनलले स्लट मेमोरि खान्दैनन्। `CachePad` x86_64 र aarch64 मा 128 बाइट एलाइनमेन्ट राख्छ, आसपासका निर्देशित जोडीहरूले एकअर्कासँग क्याश लाइनको लागि संघर्ष गर्दैनन्। म्याट्रिक्स `!Sync` छ, `split` ले कोर अनुसार एउटै `CoreEndpoint` काट्छ; एण्डपాయిन्ट `Send` तर `!Sync` छ, जसले प्रत्येक रिङमा एउटा मात्र प्रोड्युसर थ्रेड र एउटा मात्र कन्स्युमर थ्रेड हुनेमा न्यून गर्छ।
- इनट्रुसिभ MPSC इनबक्स: `MpscInbox<T>` ले प्रत्येक मानको लागि एउटा `#[repr(C)]` एनभेलप एलाकेट गर्छ, लिङ्क नोड फील्ड शून्यमा हुन्छ, त्यसैले एउटा इनक्युइटमा एउटा मात्र बक्सिङ एलाकेसन र एउटा नो-वेट `swap` हुन्छ। इनक्युइटले पहिले पँडिङ गन्तक बढाउँछ र त्यसपछि लिंक प्रकाशित गर्छ, स्लीप एजको पुन:जाँचले लिंक हुँदै गरेको एलिमेन्ट गँडाउन सक्दैन; कन्स्युमर तिर `try_pop` ले `PopRes::Busy` भेट्ट्याउँदा ब्याकअफ प्रयोग गर्छ, खाली-चक्कर नग्छ। प्रोड्युसर `MpscPush<'_, T>` मार्फत लेख्छ, इनबक्स आफै `!Sync` रहन्छ, सिंगल-कन्स्युमर सङ्कल्प मान्य रहन्छ।
- तीन-अवस्थामिक स्लीप एज वेकअप: `CoreWakeGate<R>` ले `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` तीन अवस्थाहरूले दुवै तिर समन्वय गर्छ। प्रोड्युसरले पहिले सन्देश प्रकाशित गर्छ, `light_barrier` चलाएर अवस्था पढ्छ; `CORE_SLEEPING -> CORE_NOTIFIED` यो संकीर्ण एज मात्र `RemoteWake` माइनको लागि कर्नेलमा प्रवेश गर्छ। कन्स्युमर `prepare_sleep` ले पहिले स्लीप अवस्थामा जान्छ, `heavy_barrier` चलाउँछ, र कतार पुन:जाँच गर्छ, वास्तवमै काम नभएकोमा मात्र सस्पेन्ड अनुमति हुन्छ; सस्पेन्ड फर्किएपछि `finish_sleep` चलाउँछ। `WakeMatrix<R>` ले प्रत्येक कोरको लागि एउटा स्वतन्त्र क्याश-लाइन-एलाइन्ड गेट राख्छ, `new` ले स्वतन्त्र रूपमा अवस्था बनाउन सक्छ, `new_with_state` ले साझा एक्जक्युटर `CoreState` साझा गर्न सक्छ।
- रिमोट `!Send` future चलाउन: `SpawnClient::spawn_on` का संकल्पहरू `F: AsyncFnOnce() -> T + Send + 'static` र `T: Send + 'static` हुन्, क्लोजर वातावरण र आउटपुट थ्रेड-पार आवश्यक छ, क्लोजर टार्गेट कोर भित्र निर्मित future `!Send` हुन सक्छ, `Rc`, `Cell`, `RefCell` राख्न सक्छ। टार्गेट कोरले थ्रेड `CoreContext` मा प्रवेश गरेपछि क्लोजर चलाउँछ, र `try_spawn_local` ले future सुचलन गर्छ; panic पकाल्ने र `MeshError::TaskPanicked` मा रूपान्तरण हुन्छ। नतिजा `RemoteJoinHandle<T>` मार्फत फर्कन्छ, यो ह्यान्डल सिंगल-भ्याल्यु एटमिक स्लटमा आधारित छ, मूल कोर, तेस्रो कोर वा बाह्य एक्जक्युटरमा पर्न सक्छ; ह्यान्डल खाली गरेमा पर्ने सुरु हुँदैन, कार्य रद्द हुँदैन।
- सकेट डिस्प्याच: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ले कोर संख्या, रिङ क्षमता, वेक म्याट्रिक्स र छनोट नीति स्थिर गर्छ, `split` ले प्रत्येक कोरको लागि एउटा `SockCorePort`, साझा `Arc<CoreLoadTable>` र `Arc<WakeMatrix<R>>` दिन्छ। `CoreLoadTable` ले प्रत्येक कोरको लागि एउटा क्याश-लाइन-एलाइन्ड `AtomicU32` राख्छ; `SelectPolicy::PowerOfTwo` ले दुईवटा रिलैक्स्ड रिड मात्र गर्छ र स्थिर समयमा टार्गेट छनोट गर्छ, `RoundRobin` ले पोर्ट-प्राइभेट कर्सर प्रयोग गर्छ, `LeastLoaded` ले रेखीय स्क्यान गर्छ। प्रत्येक डिस्प्याचमा `OwnedConnGuard::acquire` ले टार्गेट लोड स्लट लिन्छ, रिङ पुरा, रद्द वा बन्द हुँदा एनभेलप डिस्ट्रक्सनसँग स्वचालित रूपमा रोलबैक हुन्छ। टार्गेट कोरले `try_recv_from` वा `drain_inbox` मार्फत `AdoptedSock<S>` लिन्छ, सकेट बर्तमान रहँदा लोड गन्तक रहन्छ, गार्ड रिहा हुँदा उक्त कोरको गन्तक एउटा घट्छ, अन्य कनेक्सन नभएकोमा शून्य हुन्छ।

## मोड्युल संरचना

- `src/lib.rs`: मोड्युल घोषणा, crate रूट रि-एक्सपोर्ट, crate-स्तर कागजात र ग्लोबल लिन्ट साझा।
- `src/error.rs`: `MeshError` का विफलता शाखाहरू र `Result<T>` एलियस।
- `src/spsc.rs`: `MeshSpscMatrix` र कोर-अनुसार एण्डपాయిन्ट `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` र प्रोड्युसर ह्यान्डल `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` तीन-अवस्थामिक एज र `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` र सिंगल-भ्याल्यु रिटरन स्लट।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` र `SelectPolicy`।
- `examples/spawn_dispatch.rs`: रिमोट `!Send` future चलाउन र कोर-अनुसार सकेट डिस्प्याच गर्ने पूर्ण प्रदर्शन।

## प्रयोग उदाहरण

तलको पूर्ण चलनसमर्थन उदाहरण `examples/spawn_dispatch.rs` संग सम्बन्धित छ:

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

## डिजाइन पृष्ठभूमि

क्रस-कोर सञ्चारका दुई सामान्य तरिकाहरू हुन्छन्: एउटा ग्लोबल कतार साझा गर्नु, वा प्रत्येक कोर जोडीको लागि स्वतन्त्र च्यानल बनाउनु। साझा कतारले ग्लोबल सिंक आवश्यक पर्छ, कोर बढ्दा-बढी संघर्ष बढ्छ; स्वतन्त्र च्यानलले संघर्षलाई एउटा कोर जोडीमा मात्र सीमित गर्छ, तर `core_cnt²` वटा रिङ स्लट मेमोरि वास्तविक सञ्चार मात्राभन्दा धेरै हुन सक्छ। `hio_mesh` ले स्वतन्त्र च्यानलको लक-मुक्त प्रकृति राख्छ, र स्लट एलाकेसनलाई पहिलो लेखनसम्म ढिला गर्छ: स्थिर लागत मात्र `core_cnt²` वटा रिङ हेडर र `core_cnt` वटा वेक गेट हुन्, वास्तविक लागत सक्रिय निर्देशित जोडीहरूसँग बढ्छ। खाली कोर जोडीले स्लट एलाकेट गर्दैनन्, र क्याश लाइन संघर्ष पनि हुँदैन।

स्लीप एजको डिजाइन दुवै तिर लागत असममितताको लागि छ। प्रोड्युसरले प्रत्येक सन्देशमा एउटा `light_barrier` र एउटा अवस्था पढ्ने मात्र चलाउँछ, चालूमा वा सूचित भइसकेको टार्गेटले सिस्टम कल ट्रिगर गर्दैन; कन्स्युमरले प्रत्येक सस्पेन्डमा एउटा `heavy_barrier` मात्र चलाउँछ, र स्लीप अवस्थामा प्रवेश पछिको कतार पुन:जाँचले हराएको वेकअप विन्डो बन्द गर्छ। `CORE_SLEEPING -> CORE_NOTIFIED` लाई वास्तवमै पार गर्ने सन्देश मात्र ब्याकएन्ड वेकअप चलाउँछ, त्यसैले उच्च-थ्रुपुट बाटो युजर-स्टेटमा रहन्छ, खाली बाटोमा मात्र कर्नेल लागत हुन्छ। गेटले कोर अनुसार स्वतन्त्र क्याश लाइन भर्छ, एउटा प्रोड्युसरको सूचनाले आसपासको कोरको स्लीप अवस्थालाई अमान्य बनाउँदैन।

सकेट प्लेसमेन्ट दोस्रो-अंक योग्य छनोट प्रयोग गर्छ: प्रत्येक पटक दुईवटा कोरका रिलैक्स्ड गन्तक पढेर हल्का छनोट गर्छ, ग्लोबल लक चाहिँदैन, नै सबै कोरहरूको एटमिक स्न्यापशट चाहिँदैन। `CoreLoadTable` का गन्तकहरू स्वतन्त्र हुन्, छनोट नतिजा मात्र प्लेसमेन्ट संकेत हो, सिंक बिन्दु होइन; वास्तविक सहीपन `OwnedConnGuard` ले न्यून गर्छ, रिङ पुरा, रद्द र बन्द एनभेलप डिस्ट्रक्सनमा छरछिँट रूपमा एउटा मात्र लिने रोलबैक गर्छ। सेलेक्टर अवस्था पोर्टसँगै आइसको कोरमा रहन्छ, `PowerOfTwo` र `RoundRobin` स्थिर समयमा, `LeastLoaded` रेखीय स्क्यानमा।
