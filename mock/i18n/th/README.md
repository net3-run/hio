[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

ระบบเบื้องหลัง chaos แบบ deterministic ของ hio ซึ่งให้บริการฉีดความล้มเหลวที่เรียกผลซ้ำได้ (reproducible fault injection) ระบบไฟล์และเครือข่ายในหน่วยความจำล้วน ๆ และนาฬิกาแบบผลักด้วยตนเอง สำหรับลูปเหตุการณ์แบบคอร์เดียว โดยรวมการ submit, complete, cancel และ reclaim ของการดำเนินการแบบ completion ไว้ในลูปทดสอบเดียว ทำให้ path ของ zero-copy, การยืมบัฟเฟอร์ และการ reclaim หน้าเพจ ทดสอบซ้ำได้โดยไม่ต้องใช้เคอร์เนลจริง

## จุดเด่นหลัก

- การฉีดความล้มเหลวแบบคอร์เดียว: การดำเนินการทั้งหมดเข้าคิวในไดรเวอร์บนเธรดเดียวกัน ใช้ seed ฉีดความผิดปกติในเชิงลำดับของการ complete การโอนสั้น (short transfer) การหมด managed buffer และการ complete ล่าช้า
- ตารางสล็อตแบบแบ่งหน้า: `PagedSlab` ใช้หน้าขนาด 4KB รองรับสล็อตที่กำลังดำเนินการ 64 สล็อต; หน้าว่างทั้งหมดจะถูกปล่อยเมื่อระดับน้ำแบบ EMA (exponential moving average) ถึงเกณฑ์ ทั้งในการ reclaim ตามรอบหรือ reclaim ด้วยตนเอง; การ reclaim จะยก `gen_floor` ขึ้น การ complete ล่าช้าจึงไม่ชนสล็อตที่ถูกใช้ใหม่
- Zero-copy สองขั้น: `tcp_send_zc` รับ completion พร้อม `MORE` ก่อน บัฟเฟอร์ยังถูกเคอร์เนลถืออยู่ จากนั้น `NOTIF` จึงปลุก task และส่งคืนพื้นที่เดิม; เมื่อ task ถูกทิ้ง token `ManuallyDrop` จะคง ownership ไว้ที่สล็อต จะปล่อยเมื่อ notification มาถึง
- ระบบเบื้องหลังในหน่วยความจำล้วน: `MockFs` อนุรักษ์ directory tree และเนื้อไฟล์ `MockNet` เชื่อม endpoint แบบ stream ด้วย byte ring; datagram รองรับส่ง/รับแบบ batch, segment offload และ bit ECN (Explicit Congestion Notification)
- การ inject สัญญาณใน memory state: `SignalState` ใช้ free-list ของสล็อตในการจัดการการ listen ของ `MockSignal` โดย `inject_signal` และ `inject_signal_err` จะ latch การส่งและข้อผิดพลาดตาม signal bitmap ไม่สูญเสียเหตุการณ์ระหว่าง `await` ที่ติดกัน โดยไม่จำเป็นต้องใช้ system call หรือคำสั่ง atomic。
- นาฬิกาแบบผลักด้วยตนเอง: `MockClock` ไม่อ่านเวลาของระบบปฏิบัติการ ลูปทดสอบผลักทีละขั้น แต่ละขั้นของไดรเวอร์ขยับไป 1 มิลลิวินาทีคงที่
- Seed เรียกผลซ้ำได้: `ChaosCfg` seed เดียวกันสร้างลำดับความผิดปกติชุดเดียวกัน ตัวนับและการเปลี่ยนแปลงของสล็อต/หน้าเทียบได้ทีละครั้ง

## การจัดวางไฟล์

| ไฟล์                     | เนื้อหา                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports; อินเทอร์เฟซสาธารณะทั้งหมด import จากรากของ package                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` และ random stream                    |
| `src/clock.rs`           | `MockClock` และค่าคงที่นาโนวิวิิทีต่อมิลลิวินาที                                               |
| `src/wake.rs`            | `MockWake`, การลงทะเบียน wake แบบ thread-local และ driver ID                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` และ free-list ของสล็อตสัญญาณ。                                |
| `src/topo.rs`            | `MockTopo` และโครงสร้าง 12 processor แบบคงที่                                                  |
| `src/fs.rs`              | `MockFs` directory tree ในหน่วยความจำล้วน และ `MockFile` handle                                |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` และ `MockUnboundSock`                   |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, คิวด์การดำเนินการ และ task แบบ async ต่าง ๆ                      |
| `examples/mock_chaos.rs` | การสาธิตครบถ้วน: topology, zero-copy, cancel, file, buffer leasing, page reclamation และนาฬิกา |

## การใช้งานและอินเทอร์เฟซ

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

การสาธิตแบบรันได้สมบูรณ์ ดูที่ [examples/mock_chaos.rs](../../examples/mock_chaos.rs)

## อินเทอร์เฟซ

### ไดรเวอร์และแพลตฟอร์ม

`MockPlatform` implement `Platform`: `probe_topo` คืน `MockTopo`, `new_driver` คืนไดรเวอร์และ wake handle; associated type `Topo`, `Wake` และ `Driver` คือ `MockTopo`, `MockWake` และ `MockDriver` ตามลำดับ

`MockDriver` ถือสถานะของลูปทดสอบทั้งหมด ใช้ได้เฉพาะบนเธรดที่สร้างขึ้นเท่านั้น

- `new` / `with_chaos`: สร้างไดรเวอร์แบบ calm ตาม `DriverCfg` หรือแบบมี chaos config ชัดเจน; ทั้งสองคืน `Rc<Self>` และ `MockWake`
- `tick`: ส่ง staging queue เข้ารายการใน途แล้วผลักไปหนึ่งขั้น คืนจำนวนการดำเนินการที่ complete ในขั้นนี้
- `advance_clock` / `now_ns`: ผลักหรืออ่านเวลาจำลองด้วยตนเอง
- `chaos_stat`: รับ snapshot ของตัวนับ
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: จำนวนสล็อตใน途, จำนวนหน้า 4KB, ค่า gen floor และจำนวนหน้าที่ reclaim สะสม
- `tcp_pair` / `uds_pair`: สร้างคู่ endpoint แบบ stream ที่เชื่อมต่อแล้ว
- `set_direct_supported`: ระบุว่าจะรับ open แบบ bufferless หรือไม่
- `take_wake_cnt` / `take_wake_record`: อ่านและล้าง wake record แบบ local; ตัวหลังคืน source core ที่ลงทะเบียนล่าสุดผ่าน `wake_from_core` บน owner thread ด้วย
- implement `Clock`: `now_ns` ฟอร์เวิร์ดไปนาฬิกาจำลอง
- implement `IoDriver`: `flush_submit` ย้าย staging queue, `submit_wait` ผลักไปหนึ่งขั้น, `reclaim_idle` reclaim หน้าว่างทันที, `local_wake` คืน wake handle ที่ชี้ถึงลูปนี้
- implement `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` และ `FsDriver` พร้อมกัน จัดคำขอไฟล์และ socket เข้ารายการใน途เดียวกัน

### Chaos Config และตัวนับ

`ChaosCfg` บรรยายอัตราความผิดปกติ; ฟิลด์แบบเปอร์เซ็นต์เมื่อตั้งผ่าน `with_*` จะถูก cap ที่ 100

- `seed`: seed ของ random stream ที่เรียกผลซ้ำได้
- `reorder_pct`: สัดส่วน (%) ของการ complete ที่สลับลำดับ
- `short_io_pct`: สัดส่วน (%) ของการโอนที่ถูกตัดสั้น
- `short_max_len`: จำนวนไบต์สูงสุดของการโอนสั้น
- `enobufs_pct`: สัดส่วน (%) ที่ managed buffer allocation ล้มเหลว
- `zc_notif_delay_max`: จำนวน tick สูงสุดก่อน zero-copy notification
- `stale_cqe_pct`: สัดส่วน (%) ของ stale completion ที่ทิ้งไว้
- `reclaim_every_tick`: ทุกกี่ tick ที่ reclaim หน้าว่าง; ศูนย์หมายถึงปิด
- `new`: การตั้งค่าแบบ calm ไม่ฉีดความผิดปกติ; `Default` เท่ากับ `new(0)`
- `stress`: การตั้งค่าแบบแรง — reorder 40%, short transfer 35%, short_max_len 64 ไบต์, exhaustion 15%, notification delay 3 tick, stale 30%, reclaim ทุก 16 tick
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: override ฟิลด์ที่เกี่ยวทีละรายการ

`ChaosStat` อนุรักษ์ตัวนับ: `submit_cnt` จำนวน submit, `complete_cnt` จำนวน complete, `reorder_cnt` จำนวน reorder, `short_io_cnt` จำนวน short transfer, `enobufs_cnt` จำนวน exhaustion (นับทั้ง pool exhaustion และ injected exhaustion), `zc_more_cnt` จำนวน completion แรกพร้อม `MORE`, `zc_notif_cnt` จำนวน notification completion, `cancel_cnt` จำนวน task ใน途ที่ถูกทิ้ง, `orphan_drop_cnt` จำนวนสล็อตกำพร้าที่ถูกปล่อย (นับทั้งสล็อตกำพร้าที่ปล่อยตอน complete และ endpoint ที่ยังไม่ได้ adopt ที่ปล่อยตอน drop), `stale_cqe_injected_cnt` จำนวน stale CQE ที่ inject, `stale_cqe_ignored_cnt` จำนวน stale CQE ที่ถูกทิ้ง, `reclaim_page_cnt` จำนวนหน้าที่ reclaim

`MOCK_ENOBUFS_MSG` คือ error message ที่แนบตอน inject exhaustion; `is_enobufs` ตรวจสอบว่า error เป็นการ inject ประเภทนี้หรือไม่ เงื่อนไขคือ `OutOfMemory` และข้อความต้อง contain `ENOBUFS`

### Topology

`MockTopo` จำลอง 2 NUMA node แต่ละ node มี 2 performance core และ 2 efficiency core แต่ละ performance core มี 2 SMT siblings รวม 12 logical processor

- `new` / `with_cpu_li` / `Default`: สร้าง default layout หรือสร้างจากรายการ processor ที่ caller ระบุ
- `reset_pin`: ล้าง record core affinity ของเธรดปัจจุบัน
- `Topology`: `probe` คืน layout คงที่, `allowed_cpu_li` ระบุรายการ processor, `pin_current` record processor ปัจจุบัน, `pin_verify` ตรวจ record

### Wake

`MockWake` คือ cross-thread wake handle implement `RemoteWake`

- `wake` / `wake_from_core`: เพิ่มตัวนับบน owner thread; `wake_from_core` ยัง record source core ด้วย; บนเธรดอื่นทั้งสองเรียก `Thread::unpark` เท่านั้น ไม่แก้ไข registry
- Wake ที่เข้ามาหลังไดรเวอร์ถูกทำลายไม่สร้าง registry entry ใหม่; registry แบบ thread-local ไม่ค้างอยู่
- `MockDriver::take_wake_record` อ่านและล้างตัวนับกับ source core ล่าสุด; `take_wake_cnt` คืนเฉพาะตัวนับและล้าง record นั้นเช่นกัน

### นาฬิกา

`MockClock` คือ monotonic clock ที่ไม่อ่านเวลาของระบบปฏิบัติการ

- `new`: อยู่ตรงจุดศูนย์
- `now_ns` / `tick_cnt`: จำนวนนาโนวิวิิทีปัจจุบันและจำนวนขั้นที่ดำเนินแล้ว
- `advance` / `advance_ns`: ผลักตาม interval เวลาหรือจำนวนนาโนวิวิิที แบบ saturating add
- `step_tick`: ผลักตามจำนวนนาโนวิวิิทีที่กำหนดแล้วเพิ่ม tick count หนึ่ง
- `Clock::now_ns`: ใช้ชื่อกับ inherent method เดียวกัน ฟอร์เวิร์ดไปอ่านค่าเดียวกัน

### ระบบไฟล์

`MockFs` คือ pure in-memory implementation อยู่เบื้องหลัง `FsDriver`: root คือ `/`, path แยกด้วย `/` กับ `\` และ resolve `.` กับ `..`, แต่ละไฟล์ที่ open มี handle หนึ่ง รายการ directory เรียงตามชื่อ; `MockFile` คือ handle แบบมีลำดับ implement `Debug`

- ตอน open ตรวจสอบ `direct`, `create`, `create_new` และ `truncate`; parent path ต้องเป็น directory create ซ้ำคืน `AlreadyExists`
- อ่าน/เขียนตรวจสอบสิทธิ์ตาม mode ตอน open; append เขียนที่ท้ายไฟล์; การเขียนจะ zero-extend ไฟล์; `file_alloc` reserve capacity เท่านั้น; `file_set_len` ปรับความยาว
- การดำเนินงาน directory ครอบคลุม create, recursive create, delete file, delete empty directory, rename, directory sync และ list; root directory ไม่สามารถ delete หรือ rename ได้ rename ไม่สามารถย้าย directory เข้าไปใน subtree ของตัวเองได้
- กรณี path ไม่ใช่ UTF-8 ที่ถูกต้อง, range ข้าม address space, directory ไม่ว่าง ฯลฯ mapping ไป `io::ErrorKind` ที่เหมาะสม

Associated type `File` ของ `FsDriver` คือ `MockFile`; methods ได้แก่ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` และ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`

`send_file_raw` ของ `SendFileDriver` อ่านช่วงที่ระบุจากไฟล์จำลองแล้วเขียนเข้า stream endpoint คืนจำนวนไบต์จริง

### Buffer Pool และ Socket

`MockBufPool` สร้างโดย `NetDriver::buf_pool_new` อนุรักษ์ chunk ที่ zero-initialize จำนวนคงที่

- `total_cap` / `buf_len` / `free_cnt`: จำนวน chunk ทั้งหมด, จำนวนไบต์ต่อ chunk และจำนวนว่างปัจจุบัน
- การรับ chunk ล้มเหลวส่ง `ENOBUFS`; injected exhaustion ก็ใช้ error เดียวกัน
- `MockManagedBuf` คือ chunk ที่ถูกยืม: `as_slice` ให้ initialized prefix, `cap` ให้ capacity ทั้งหมด, implement `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` และ `SetLen`; ตอน drop คืน chunk ให้ pool

`MockSock` คือ socket handle ที่ลงทะเบียนกับไดรเวอร์; `MockUnboundSock` คือ handle ที่ไดรเวอร์ open แต่ยังไม่ได้ส่งให้ event loop; `sock_adopt` ตรวจว่า driver และ owner thread ตรงกัน; foreign handle ส่ง `Unsupported`; handle ที่ accept แล้วแต่ยังไม่ได้ adopt จะลงทะเบียนตอน drop บน owner thread และไดรเวอร์จะปล่อย endpoint ในขั้นถัดไป

Methods ของ `NetDriver` ได้แก่ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` และ `sock_close`; methods สองที่รับจาก std socket คืน `Unsupported`

`TcpDriver` ครอบคลุม `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`; `tcp_connect_with` connect ก่อนแล้วจึงส่ง buffer

`UdpDriver` ครอบคลุม `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` และ `udp_send_gso` นอกจากนี้มี non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` และ `try_send_gso`; payload ของ segment โดย default 1472 ไบต์; ephemeral port ของ datagram เริ่มจาก 50000

`UdsDriver` ครอบคลุม `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`; path listen table รับรองว่า path เดียว bind ได้ครั้งเดียว; local address ใช้ unspecified address

### ขยายการจำลองความโกลาหล

- `ExtChaosCfg` และ `ExtChaosStat`: inject การ overflow ของ directory watch (`watch_overflow_pct`), การสลับลำดับ (`watch_reorder_pct`), ความขัดแย้งของ byte lock (`lock_conflict_pct`), ขีดจำกัด quota ของ UDS handle (`handle_quota_cap`) และการตัดข้อความควบคุม (`cmsg_trunc_pct`)。
- สัญญาการครอบคลุม: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, range lock, timestamp และการอ่าน/เขียนแบบ vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` และ `TtyDriver` ทั้งหมดคงไว้เป็น single-core โดยไม่มี system call และรองรับการตรวจสอบเข้มงวดของ Miri。
