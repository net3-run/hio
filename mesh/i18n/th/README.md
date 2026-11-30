[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

เลเยอร์การสื่อสารข้ามคอร์ของ hio runtime ออกแบบสำหรับ shared-memory multicore และ thread-bound runtime บำรุงรักษาช่องทางการผลิต-ผู้บริโภคเดียวแบบมีทิศทาง (directed SPSC) ต่อคู่คอร์ บำรุงรักษาดอกเก็ต (inbox) ที่ผู้ผลิตภายนอกสามารถเขียนเข้าพร้อมกันได้ต่อคอร์ และใช้ sleep edge แบบสามสถานะเพื่อประสานการปลุกข้ามคอร์

เหนือช่องทางและดอกเก็ตมีระบบย่อยสองตัว: `SockDispatcher` กระจาย socket ที่ยังไม่ bind ซึ่งรับได้จากฝั่ง listener ไปยังแต่ละคอร์ตามโหลด; `SpawnHub` สร้างดอกเก็ตตามคอร์แล้วแยกเป็น worker และ client, `SpawnClient::spawn_on` ส่งมอบ `!Send` future ไปยังคอร์ที่ระบุเพื่อประมวลผล ทั้งสองเส้นทางส่งต่อ ownership เท่านั้น ไม่แชร์สถานะงาน

## ลักษณะหลัก

- เมทริกซ์ SPSC แบบมีทิศทางที่จัดสรรตามความจำเป็น (lazy allocation): `MeshSpscMatrix::new(core_cnt, ring_cap)` จัดสรรเฉพาะ header `core_cnt²` ตัวของ `CachePad<LazySpscRing<T>>` เท่านั้น ตัวเลข slot จัดสรรเมื่อมีการเขียนครั้งแรก คู่ที่มีทิศทางที่ไม่มีการสื่อสารและแนวทแยงที่ไม่ได้ใช้ไม่กินพื้นที่ slot `CachePad` จัดแนว 128 ไบต์ทั้ง x86_64 และ aarch64 คู่ที่มีทิศทางข้างเคียงไม่แย่ง cache line กัน เมทริกซ์เป็น `!Sync`, `split` แยก `CoreEndpoint` ออกมาหนึ่งต่อคอร์; endpoint เป็น `Send` แต่ `!Sync` รับประกันว่า ring แต่ละเส้นมี thread ผู้ผลิตหนึ่งตัวและผู้บริโภคหนึ่งตัวเท่านั้น
- ดอกเก็ต MPSC แบบ侵入 (intrusive): `MpscInbox<T>` จัดสรร envelope `#[repr(C)]` หนึ่งอันต่อค่าหนึ่ง ค่า node ลิงก์อยู่ที่ฟิลด์ศูนย์ ดังนั้นการ enqueue หนึ่งครั้งมี boxing allocation เพียงครั้งเดียวและ `swap` แบบ non-blocking ครั้งเดียว การ enqueue เพิ่ม count ที่รอก่อนแล้วค่อย publish ลิงก์ ทำให้การตรวจสอบซ้ำของ sleep edge ไม่ตกหล่น elements ที่กำลังลิงก์อยู่; `try_pop` ฝั่ง consumer เมื่อเจอ `PopRes::Busy` ใช้ backoff ไม่ busy-wait ผู้ผลิตเขียนผ่าน `MpscPush<'_, T>` ดอกเก็ตเองยังคงเป็น `!Sync` เงื่อนไขผู้บริโภครายเดียวจึงเป็นจริง
- การปลุกแบบ sleep edge สามสถานะ: `CoreWakeGate<R>` ประสานสองฝั่งด้วยสถานะ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ผู้ผลิต publish ข้อความก่อน แล้ว execute `light_barrier` ก่อนอ่านสถานะ; เฉพาะ narrow edge `CORE_SLEEPING -> CORE_NOTIFIED` จึงเรียก `RemoteWake` เข้า kernel ผู้บริโภค `prepare_sleep` เข้าสถานะ sleep ก่อน execute `heavy_barrier` แล้วตรวจสอบคิวซ้ำอีกครั้ง อนุญาต suspend เฉพาะเมื่อไม่มีงานจริง; หลัง resume เรียก `finish_sleep` `WakeMatrix<R>` เก็บ gate ที่จัดแนว cache line แยกกันต่อคอร์ สร้างสถานะอิสระด้วย `new` หรือ share `CoreState` ของ executor ด้วย `new_with_state`
- การประมวลผล `!Send` future แบบรีโมต: ข้อจำกัดของ `SpawnClient::spawn_on` คือ `F: AsyncFnOnce() -> T + Send + 'static` และ `T: Send + 'static` สภาพแวดล้อมของ closure และผลลัพธ์ต้องข้าม thread, future ที่ closure สร้างในคอร์เป้าหมายเป็น `!Send` ได้ สามารถ持有 `Rc`, `Cell`, `RefCell` คอร์เป้าหมาย execute closure หลัง thread เข้า `CoreContext` แล้ว schedule future ด้วย `try_spawn_local`; panic ถูกจับและแปลงเป็น `MeshError::TaskPanicked` ผลลัพธ์ส่งกลับผ่าน `RemoteJoinHandle<T>` ซึ่งอิงจาก single-value atomic slot รอได้ทั้งในคอร์เดิม คอร์ที่สาม หรือ external executor; การ drop handle ปลดล็อกการรอเท่านั้น ไม่ยกเลิกงาน
- การกระจาย socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` กำหนดจำนวนคอร์, ความจุ ring, wake matrix และ policy การเลือก, `split` ให้ `SockCorePort` ต่อคอร์, `Arc<CoreLoadTable>` และ `Arc<WakeMatrix<R>>` ที่ share `CoreLoadTable` มี `AtomicU32` จัดแนว cache line ต่อคอร์; `SelectPolicy::PowerOfTwo` อ่านแบบ relaxed เพียงสองครั้งและเลือกเป้าหมายในเวลาคงที่, `RoundRobin` ใช้ cursor ส่วนตัวของพอร์ต, `LeastLoaded` สแกนเชิงเส้น ทุกครั้งก่อนกระจาย `OwnedConnGuard::acquire` จอง slot โหลดของเป้าหมาย เมื่อ ring เต็ม, cancel หรือ close จะ rollback อัตโนมัติเมื่อ envelope ถูก drop คอร์เป้าหมายรับ `AdoptedSock<S>` ผ่าน `try_recv_from` หรือ `drain_inbox` ในช่วงที่ socket ยัง alive โหลด count คงอยู่ หลัง guard ปล่อยลด count ของคอร์นั้นหนึ่ง หากไม่มี connection อื่นกลับเป็นศูนย์

## โครงสร้างโมดูล

- `src/lib.rs`: คำประกาศโมดูล, re-export ที่ราก crate, เอกสารระดับ crate และ lint constraint ทั่วโลก
- `src/error.rs`: แขน failure แต่ละแบบของ `MeshError` และ alias ของ `Result<T>`
- `src/spsc.rs`: `MeshSpscMatrix` และ endpoint ต่อคอร์ `CoreEndpoint`
- `src/mpsc.rs`: `MpscInbox` และ producer handle `MpscPush`
- `src/wake.rs`: sleep edge สามสถานะของ `CoreWakeGate` และ `WakeMatrix`
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` และ single-value return slot
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` และ `SelectPolicy`
- `examples/spawn_dispatch.rs`: demo เต็มรูปแบบของการประมวลผล `!Send` future แบบรีโมตและการกระจาย socket ตามคอร์

## ตัวอย่างการใช้งาน

ตัวอย่างที่ run ได้เต็มรูปแบบด้านล่างตรงกับ `examples/spawn_dispatch.rs`:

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

## บริบทการออกแบบ

การสื่อสารข้ามคอร์มีวิธีที่ใช้กันทั่วไปสองแบบ: แชร์ queue ทั่วโลก หรือสร้างช่องทางแยกต่อคู่คอร์ Queue ทั่วโลกต้องการ global sync ยิ่งคอร์มากยิ่ง contention สูง; ช่องทางแยกจำกัด contention ไว้ในคู่คอร์เดียว แต่ slot memory ของ ring `core_cnt²` เส้นอาจเกินปริมาณการสื่อสารจริงมาก `hio_mesh` ธรรมชาติ lock-free ของช่องทางแยกไว้ ขณะเดียวกันเลื่อนการจัดสรร slot ไปจนถึงการเขียนครั้งแรก: ต้นทุนคงที่จะมีเพียง ring header `core_cnt²` ตัวกับ wake gate `core_cnt` ตัว ต้นทุนจริงเพิ่มขึ้นตามจำนวนคู่อะนุภาพ (active directed pair) คู่คอร์ที่ idle ไม่จัดสรร slot และไม่สร้าง cache line contention

การออกแบบ sleep edge แก้ปัญหาต้นทุนที่ไม่สมมาตรของสองฝั่ง ผู้ผลิตต่อ message ทำ `light_barrier` ครั้งเดียวและอ่านสถานะครั้งเดียว; คอร์เป้าหมายที่ running หรือ notified ไม่ trigger syscall ผู้บริโภคต่อ suspend ทำ `heavy_barrier` ครั้งเดียว และใช้การตรวจสอบคิวซ้ำหลังเข้าสถานะ sleep ปิดช่องหน้าต่าง lost-wake; เฉพาะ message ที่ข้าม `CORE_SLEEPING -> CORE_NOTIFIED` จริงจึงเรียก backend wake ทำให้ high-throughput path อยู่ใน user space เฉพาะ idle path จึงจ่ายต้นทุน kernel Gate จัดแนว cache line แยกต่อคอร์ การ notify ของผู้ผลิตตัวหนึ่งไม่ทำให้ sleep state ของคอร์ข้างเคียง stale

การวาง socket ใช้การสุ่มเลือกสองครั้ง (power-of-two choice): อ่าน relaxed counter ของคอร์สองตัวแล้วเลือกตัวที่เบากว่า ไม่ต้องใช้ global lock และไม่ต้องการ atomic snapshot ของทุกคอร์ Counter ของ `CoreLoadTable` แยกอิสระ ผลการเลือกเป็นเพียง placement hint ไม่ใช่ synchronization point; ความถูกต้องจริงรับประกันโดย `OwnedConnGuard` เมื่อ ring เต็ม, cancel หรือ close จะ rollback การจองหนึ่งครั้งอย่างแม่นยำเมื่อ envelope ถูก drop State ของ selector อยู่กับพอร์ตในคอร์ท้องถิ่น `PowerOfTwo` และ `RoundRobin` เป็น O(1), `LeastLoaded` เป็น O(n) scan
