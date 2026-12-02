# hio_mesh

ชั้นการสื่อสารข้ามคอร์นของ hio runtime สำหรับ runtime แบบ shared-memory หลายคอร์นและ thread-bound แต่ละคู่คอร์นมีช่อง directed SPSC (single-producer single-consumer) หนึ่งช่อง แต่ละคอร์นมี inbox ที่ producer ภายนอกเขียนได้แบบ concurrent หนึ่งอัน และใช้ sleep-edge ประสานการปลุกข้ามคอร์น.

เหนือช่องและ inbox มีสาม subsystem: `SockDispatcher` กระจาย socket ที่ด้าน listener รับมาแต่ยังไม่ได้ bind ไปยังแต่ละคอร์นตาม load; `SpawnHub` สร้าง inbox แต่ละคอร์นแล้วแยกเป็น worker และ client โดย `SpawnClient::spawn_on` ส่ง future ที่เป็น `!Send` ไปให้คอร์นที่ระบุ; `Sharded<T>` ถือ instance ของ `!Send` service บน thread เฉพาะของแต่ละคอร์น และให้ช่องทางเรียกข้ามคอร์น เส้นทางเหล่านี้ส่งเฉพาะ ownership ไม่แบ่งปัน task state.

## ลักษณะหลัก

- เมทริกซ์ SPSC แบบมีทิศทางที่จัดสรรตามความจำเป็น (lazy allocation): `MeshSpscMatrix::new(core_cnt, ring_cap)` จัดสรรเฉพาะ header `core_cnt²` ตัวของ `CachePad<LazySpscRing<T>>` เท่านั้น ตัวเลข slot จัดสรรเมื่อมีการเขียนครั้งแรก คู่ที่มีทิศทางที่ไม่มีการสื่อสารและแนวทแยงที่ไม่ได้ใช้ไม่กินพื้นที่ slot `CachePad` จัดแนว 128 ไบต์ทั้ง x86_64 และ aarch64 คู่ที่มีทิศทางข้างเคียงไม่แย่ง cache line กัน เมทริกซ์เป็น `!Sync`, `split` แยก `CoreEndpoint` ออกมาหนึ่งต่อคอร์; endpoint เป็น `Send` แต่ `!Sync` รับประกันว่า ring แต่ละเส้นมี thread ผู้ผลิตหนึ่งตัวและผู้บริโภคหนึ่งตัวเท่านั้น
- MPSC inbox แบบ segmented ไร้ boxing: `MpscInbox<T>` เก็บค่าโดยตรงด้วย `hio_queue::MpscSeg<T>` ไม่ allocate ก่อน enqueue ครั้งแรก ทราฟฟิกนิ่งจะ reuse บล็อกล็อต 64 สล็อตและเก็บ spare block ไว้สองบล็อก ไม่ต้อง boxing ทุกข้อความ enqueue ทำ `pending_cnt.fetch_add(1, Release)` ก่อนแล้วค่อยเขียนค่า sleep-edge re-check จะไม่พลาด element ที่กำลัง publish; `try_pop` หลัง pop แล้ว `fetch_sub(1, AcqRel)` เจอ slot ที่ถูกจองไว้แต่ยังไม่ได้ publish จะ backoff แทนที่จะ spin, `trim_spare` สามารถคืน spare block ได้ producer เขียนผ่าน `MpscPush<'_, T>` ตัว inbox เองคง `!Sync` ไว้ ข้อจำกัด single-consumer ยังคงเป็นจริง.
- การปลุกแบบ sleep-edge: `CoreWakeGate<R>` ประสานทั้งสองด้านด้วย 4 สถานะ `CORE_RUNNING` `CORE_SLEEPING` `CORE_PENDING` `CORE_NOTIFIED` state machine ใช้ `hio_queue::SleepGate` เดิม แบ่งปัน Dekker edge เดียวกับ executor และองค์ประกอบ hio อื่น producer publish ข้อความก่อน จากนั้น `light_barrier` แล้วค่อยอ่านสถานะ; เฉพาะขอบแคบ `CORE_SLEEPING -> CORE_PENDING` เท่านั้นที่เรียก `RemoteWake` เข้า kernel หลัง backend รับแล้วจึงตั้ง `CORE_NOTIFIED` producer ที่ชน `CORE_PENDING` จะรอให้ claim คราวนี้ตั้งหลัก ไม่ถือว่า claim ที่ยังไม่ได้ส่งถึงคือได้แจ้งแล้ว; ถ้าการปลุกล้มเหลวจะคืน edge กลับ `CORE_SLEEPING` producer ถัดไป (หรือ caller retry) จะเริ่มปลุกใหม่ consumer `prepare_sleep` เข้าสถานะ sleep ก่อน (การนี้มาพร้อม flush write buffer ของทั้ง process) แล้วค่อย re-check queue อนุญาต suspend ได้ก็ต่อเมื่อไม่มีงานจริง; หลัง suspend กลับมาแล้วจึงเรียก `finish_sleep` `WakeMatrix<R>` เก็บ gate แบบ cache-line-aligned แยกกันสำหรับแต่ละคอร์น สร้างอิสระด้วย `new` หรือแบ่งปัน `CoreState` ของ executor ด้วย `new_with_state` ได้.
- การรัน `!Send` future แบบ remote: constraint ของ `SpawnClient::spawn_on` คือ `F: AsyncFnOnce() -> T + Send + 'static` และ `T: Send + 'static` closure environment และ output ต้องข้าม thread future ที่ closure สร้างในคอร์นเป้าหมายสามารถเป็น `!Send` ได้ ถือ `Rc` `Cell` `RefCell` ไว้ได้ คอร์นเป้าหมายรัน closure หลัง thread เข้า `CoreContext` แล้ว schedule future ด้วย `try_spawn_local`; panic ถูกจับแล้วแปลงเป็น `MeshError::TaskPanicked` ผลลัพธ์คืนผ่าน `RemoteJoinHandle<T>` ซึ่งอาศัย `hio_queue::Oneshot` ช่อง lock-free ค่าเดียว คอร์นเป้าหมาย publish ผลลัพธ์โดยไม่ lock รอได้ในคอร์นเดิม คอร์นที่สาม หรือ external executor; การทิ้ง handle เพียงยกเลิกการรอ ไม่ยกเลิก task.
- คอนเทนเนอร์แบบ symmetric sharded: `Sharded<T>` สร้าง instance ของ `!Send` service บน thread เฉพาะของแต่ละคอร์น `invoke_on` / `invoke_on_all` / `map_reduce` เรียกข้ามคอร์นแล้วรวมผล `stop` flush task ก่อนค่อย reclaim ทีละตัว `invoke_on` ปลุกเพียงครั้งเดียว: หลัง task เข้า queue root waker ของ sharded เองจะ mark Future เป้าหมายพร้อมปลุก loop พร้อมกัน; sharded loop กับ stop signal ใช้ lock-free wake slot ตัวเดียวกัน ตอนแทนที่ waker เก่าจะยึดกล่องเก่าต่อ retire linked list รอให้ slot drop แล้วค่อย release `start_with_arg` รับ parameter แต่ละคอร์น `start_with_enter` ติดตั้ง enter guard ที่อยู่ตลอดอายุ worker thread หลังสร้าง driver ครอบคลุม `init` และ invocation ทั้งหมด; `start_with_enter_tick` ให้ sharded executor ใช้ tick ของ caller runtime.
- การกระจาย socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` กำหนดจำนวนคอร์น ring capacity wake matrix และ selection policy ตัวตายตัว `split` ให้ `SockCorePort` หนึ่งอันต่อคอร์น พร้อม `Arc<CoreLoadTable>` และ `Arc<WakeMatrix<R>>` ที่แชร์ `CoreLoadTable` เก็บ `AtomicU32` แบบ cache-line-aligned หนึ่งอันต่อคอร์น; `SelectPolicy::PowerOfTwo` อ่านแบบ relaxed สองครั้งแล้วเลือกเป้าหมายใน O(1), `RoundRobin` ใช้ cursor เฉพาะพอร์ต, `LeastLoaded` สแกนเชิงเส้น; แหล่งสุ่มคือ `fastrand::Rng` seed ให้โดย caller ทุกครั้งก่อนกระจาย `OwnedConnGuard::acquire` ยึด load slot เป้าหมายก่อน ถ้า ring เต็ม cancel หรือ close จะ rollback อัตโนมัติพร้อม envelope drop คอร์นเป้าหมายรับ `AdoptedSock<S>` ผ่าน `try_recv_from` หรือ `drain_inbox` ตลอดอายุ socket load count จะคงอยู่ หลัง guard release คอร์นนั้นนับ load ลดหนึ่ง กลับเหลือศูนย์เมื่อไม่มี connection อื่น.

## โครงสร้างไฟล์

- `src/lib.rs`: คำประกาศโมดูล, re-export ที่ราก crate, เอกสารระดับ crate และ lint constraint ทั่วโลก
- `src/error.rs`: แขน failure แต่ละแบบของ `MeshError` และ alias ของ `Result<T>`
- `src/spsc.rs`: `MeshSpscMatrix` และ endpoint ต่อคอร์ `CoreEndpoint`
- `src/mpsc.rs`: `MpscInbox` และ producer handle `MpscPush`
- `src/wake.rs`: edge แบบ 4 สถานะของ `CoreWakeGate` และ `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub` `SpawnClient` `SpawnWorker` และ `RemoteJoinHandle` ที่อาศัย `hio_queue::Oneshot`.
- `src/sharded.rs`: คอนเทนเนอร์แบบ symmetric sharded `Sharded<T>` การเริ่มสองเฟสและ lifecycle ของ enter guard.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` และ `SelectPolicy`
- `examples/spawn_dispatch.rs`: demo เต็มรูปแบบของการประมวลผล `!Send` future แบบรีโมตและการกระจาย socket ตามคอร์

## การใช้งานและ interface

ตัวอย่างที่ run ได้เต็มรูปแบบด้านล่างตรงกับ `examples/spawn_dispatch.rs`:

```rust
//! รัน `!Send` future บน working core และกระจาย socket ไปยังแต่ละคอร์นของ mesh.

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

/// รับ working core ที่ spawn จาก remote.
const SPAWN_CORE: usize = 0;

/// จำนวน socket ที่ส่งให้ dispatcher.
const CONN_CNT: usize = 16;

/// จำนวนคอร์นที่ dispatcher ครอบคลุม.
const CORE_CNT: usize = 3;

/// ring capacity: socket ทุกอันที่กระจายต้องรับได้ ไม่ rollback เพราะ queue เต็ม.
const RING_CAP: usize = CONN_CNT;

/// งบประมาณ job และ task ต่อรอบที่ worker thread ประมวลผล.
const BUDGET: usize = 32;

/// จำลอง linear socket: ไม่ `Copy` ดังนั้นตอนกระจายจะ move เหมือน descriptor จริง.
struct MockUnboundSock {
  /// unique identifier แทน file descriptor.
  fd_id: usize,
}

/// deterministic peer address ที่ derive จาก socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// wake handle ที่รองรับด้วย unbounded channel.
///
/// การปลุกที่ส่งระหว่าง sleep re-check กับ suspend จะค้างใน queue ดังนั้น
/// worker thread จะไม่ block บน notification ที่เกิดแล้ว.
#[derive(Clone)]
struct ParkWake {
  /// ปลุก worker thread ที่ suspend อยู่.
  tx: Sender<()>,
}

impl ParkWake {
  /// สร้าง receiver ที่ worker thread ถือพร้อม handle ที่คู่กัน.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// สร้าง handle สำหรับคอร์นที่ไม่เคย suspend.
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

/// local task waker ที่ปลดการรอของ thread ที่ suspend.
struct ThreadWake {
  /// thread ที่ block อยู่ใน `block_on`.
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

/// drive `fut` บน calling thread จนเสร็จ.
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

/// drain spawn job และ local task ของคอร์นเดียวจน `stop` ถูกตั้ง.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` รัน queued job ก่อน แล้วจึง re-check inbox
    // และ local queue ภายใต้ full barrier ของ sleep gate จึงค่อยอนุญาต suspend.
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

/// รัน `!Send` future บน `SPAWN_CORE` แล้วรอผล.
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
    // `Rc<Cell>` สองตัวทำให้ future เป็น `!Send`; ทั้งคู่
    // สร้างและใช้บน working core เท่านั้น ไม่เคยอยู่บน calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // ปลด worker thread ที่ suspend ให้ loop ของมันเห็น stop flag
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// กระจาย socket จำลองด้วย quadratic random selection แล้วตรวจ load release.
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

  // คอร์น 0 ทำหน้าที่ accepter: ทุก socket ถูกเลือกด้วย
  // quadratic random policy แล้ว move ผ่าน directed ring ของคอร์นเป้าหมาย.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ทุก port drain socket ที่ส่งมาที่คอร์นตัวเอง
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

  // ทิ้ง socket ที่รับไว้ จะ release guard ทั้งหมด และ load table กลับเหลือศูนย์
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

การสื่อสารข้ามคอร์นมีแนวทางทั่วไปสองแบบ: แชร์ global queue หนึ่งอัน หรือสร้าง channel แยกสำหรับแต่ละคู่คอร์น Global queue ต้องการ global sync ยิ่งคอร์นมาก contention ยิ่งหนัก; channel แยกแยก contention ไว้ภายในคู่คอร์นนั้น แต่ memory ของ slot ใน ring `core_cnt²` อาจเกินทราฟฟิกจริงมาก `hio_mesh` คงคุณสมบัติ lock-free ของ channel แยกไว้ โดยเลื่อน slot allocation ไปจนถึงครั้งแรกที่เขียน ค่าคงที่คือ ring header `core_cnt²` อันและ wake gate `core_cnt` อัน ส่วนค่าจริงจะเติบโตตามจำนวนคู่ directional ที่ active คู่คอร์นที่ว่างไม่ allocate slot และไม่เกิด cache-line contention.

การออกแบบ sleep-edge เน้นความไม่สมมาตรของต้นทุนทั้งสองฝั่ง producer บนข้อความแต่ละอันทำเพียง `light_barrier` ครั้งเดียวและอ่านสถานะครั้งเดียว ถ้าเป้าหมายเป็น `CORE_RUNNING` หรือ `CORE_NOTIFIED` จะไม่เกิด system call; consumer ทุกครั้งที่ suspend ทำ `heavy_barrier` ครั้งเดียว และใช้ queue re-check หลังเข้าสถานะ sleep ปิด lost-wake window เฉพาะ producer ที่ claim จาก `CORE_SLEEPING` ไป `CORE_PENDING` เท่านั้นที่เรียก backend wake หลัง backend รับจึง publish `CORE_NOTIFIED`; ถ้าล้มเหลวจะคืน `CORE_SLEEPING` notification ของ producer ถัดไปจะเริ่ม wake ใหม่ producer ที่ชน `CORE_PENDING` ในทาง claim จะรอให้ตั้งหลักก่อนจึงตัดสินใจ จึงไม่เกิด edge ที่ "claim แล้วแต่ไม่เคยส่งถึง" กลับถูกนับว่าแจ้งแล้ว gate แต่ละคอร์นถูก padding cache-line แยกกัน notification ของ producer หนึ่งจะไม่ทำให้ sleep state ของคอร์นข้างเคียง invalidate.

การวาง socket ใช้การสุ่มเลือกสองครั้ง (power-of-two choice): อ่าน relaxed counter ของคอร์สองตัวแล้วเลือกตัวที่เบากว่า ไม่ต้องใช้ global lock และไม่ต้องการ atomic snapshot ของทุกคอร์ Counter ของ `CoreLoadTable` แยกอิสระ ผลการเลือกเป็นเพียง placement hint ไม่ใช่ synchronization point; ความถูกต้องจริงรับประกันโดย `OwnedConnGuard` เมื่อ ring เต็ม, cancel หรือ close จะ rollback การจองหนึ่งครั้งอย่างแม่นยำเมื่อ envelope ถูก drop State ของ selector อยู่กับพอร์ตในคอร์ท้องถิ่น `PowerOfTwo` และ `RoundRobin` เป็น O(1), `LeastLoaded` เป็น O(n) scan
