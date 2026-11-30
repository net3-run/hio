[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio ເປັນບັກເອນກະດາສແບບແນ່ນອນ, ຕັ້ງໃຫ້ວົງຈອນເຫດການແບບແກະນໜຶ່ງໄດ້ຮັບການຖ່າຍໂອນຂໍ້ຜິດພາດທີ່ເຮັດຊ້າງໄດ້, ລະບົບໄຟລ໌ ແລະ ໂຊແລນແບບເນີ້ນເຊີແຕ່, ລວມທັງໂມງທີ່ເດີນຕາມມື. ມັນນຳການສົ່ງ, ສຳເລັດ, ຍົກເລີກ ແລະ ການຮັບກັບຂອງປະຕິບັດການແບບສຳເລັດໄປໄວ້ໃນວົງຈອນທົດສອບດຶງດູດດຶນ, ເຮັດໃຫ້ເສັ້ນທາງ zero-copy, ການໃຊ້ຄອງບັບເບີ ແລະ ການຮັບກັບເຊີສາມາດທົດສອບຊ້າງໄດ້ໂດຍບໍ່ຕ້ອງໃຊ້ kernel ສິນ.

## ຄຸນສົມບັດຫຼັກ

- ການຖ່າຍໂອນຂໍ້ຜິດພາດແບບແກະນໜຶ່ງ: ປະຕິບັດການທັງໝົດຖືກຈັດຖານໃນ driver ຂອງເທິດດຶງດູດດຶນ, ຖ່າຍໂອນຂໍ້ຜິດພາດຕາມ seed: ສຳເລັດບໍ່ຕາມລຳດັບ, ສົ່ງຂໍ້ມູນສັ້ນ, ບັບເບີທີ່ຈັດການຈົບ, ແລະ ສຳເລັດຊ້າ.
- ຕາຕະລາງ slot ແບບ page: `PagedSlab` ລວມ slot ໃນການປະມູນ 64 ໃນ page ໂຕ້ນ 4KB; page ທີ່ຫວ່າງໂຕ້ນຈະຖືກປ່ຽນຫຼັກຕາມລະດັບນ້ຳແບບ EMA ໃນການປ່ຽນຫຼັກຕາມກຳລັງ ຫຼື ດ້ວຍມື; ການປ່ຽນຫຼັກຈະຍຶດ `gen_floor` ຂຶ້ນ, ສຳເລັດຊ້າຈະບໍ່ຕົກໃສ່ slot ທີ່ໃຊ້ຊ້າງ.
- ສອງຂັ້ນ zero-copy: `tcp_send_zc` ຮັບການສຳເລັດທີ່ມີ `MORE` ກ່ອນ, ບັບເບຍຍັງຖືກຮັບຟ້າງໂດຍ kernel, ຈາກນັ້ນ `NOTIF` ຈະຕື່ນ task ແລະ ຍ້ອງຫຼັກບັບເບຍດຶງດູດດຶນ; ເມື່ອ task ຖືກຍ້ອງ, ໂທກັນ `ManuallyDrop` ຈະໄວ້ຄຸນສົມບັດໃນ slot, ເມື່ອການແຈ້ງເຕືອນຮອດຈຶ່ງປ່ຽນຫຼັກ.
- ບັກເອນແບບເນີ້ນເຊີແຕ່: `MockFs` ບັນທຶກໂຄງໄນໄຟລ໌ ແລະ ເນື້ອໄນໄຟ, `MockNet` ໃຊ້ byte ring ຕໍ່ stream endpoints; datagram ຮອງຮັບການສົ່ງ/ຮັບແບບກຸ່ມ, ການແຍກສ່ວນ (GSO) ແລະ ເງື່ອນໄຂ ECN ທີ່ຊັດເຈນ.
- ການຮອດສັນຍານໃນສະຖານະເນື້ອຄວາມ: `SignalState` ຄຸ້ມຄອງການຟັງ `MockSignal` ດ້ວຍ free list ຂອງ slot, `inject_signal` ແລະ `inject_signal_err` ຈັບການໂຈດ ແລະ ຄວາມຜິດພາດຕາມ bitmap ສັນຍານ, ບໍ່ສູນເສຍເຫດລະຫວ່າງ `await` ຕໍ່ເນື່ອງກັນ, ບໍ່ຕ້ອງການການເອີ້ດລະບົບ ແລະ ຄຳສັ່ງ atomic.
- ໂມງແບບເດີນຕາມມື: `MockClock` ບໍ່ອ່ານເວລາຂອງລະບົບປະຕິບັດການ, ຖືກເດີນໂດຍວົງຈອນທົດສອບຕາມຂັ້ນ, driver ແຕ່ລະຂັ້ນໄປຂາງຟິກສ໌ 1 ມິນລິເວດ.
- seed ເຮັດຊ້າງໄດ້: seed ດຶງດູດດຶງຂອງ `ChaosCfg` ຈະສ້າງລຳລັດຂໍ້ຜິດພາດດຶງດູດດຶງ, ຕົວເລກຄຳນວນ ແລະ ການປ່ຽນແປງຂອງ slot/page ສາມາດປຽບທຽບໄດ້ແຕ່ລະຄັ້ງ.

## ໂຄງສ້າງໄຟ

| ໄຟ                       | ພາບ                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | ການສະແດງ module, ຮາດເທດທັງໝົດນຳຈາກຂວາ package.                                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ແລະ ລຳລັບສຸກ.                  |
| `src/clock.rs`           | `MockClock` ແລະ ຄ່າຄົງທີ່ນາໆວິວິນາທີຕໍ່ມິນລິເວດ.                                         |
| `src/wake.rs`            | `MockWake`, ການລົງທະບຽນການຕື່ນແບບເທິດ local ແລະ ໂຕເລກ driver.                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` ແລະ ລາຍການສະຖານທີ່ປິ່ນປົວສັນຍານ.                                |
| `src/topo.rs`            | `MockTopo` ແລະ ໂຄງສ້າງ 12 ໂປຣເຊສເຊີທີ່ແນ່ນອນ.                                            |
| `src/fs.rs`              | `MockFs` ເປັນໂຄງໄນໄຟລ໌ແບບເນີ້ນເຊີແຕ່ ແລະ handle ຂອງ `MockFile`.                          |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ແລະ `MockUnboundSock`.            |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ວົງຈອນປະຕິບັດການ ແລະ ເມືອງ async ແຕ່ລະຊະນິດ.               |
| `examples/mock_chaos.rs` | ວຽກສະແດງທັງໝົດ: topology, zero-copy, ຍົກເລີກ, ໄຟ, ບັບເບຍທີ່ໃຊ້ຄອງ, ການຮັບກັບເຊີ ແລະ ໂມງ. |

## ການໃຊ້ ແລະ ຮາດເທດ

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

ວຽກສະແດງທີ່ເຮັດໄດ້ທັງໝົດ ເບິ່ງໄດ້ໃນ [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## ຮາດເທດ

### Driver ແລະ Platform

`MockPlatform` ເຮັດ `Platform`: `probe_topo` ຍ້ອງຫຼັກ `MockTopo`, `new_driver` ຍ້ອງຫຼັກ driver ແລະ handle ຕື່ນ; ໂທກັນສຳແໜບ `Topo`, `Wake` ແລະ `Driver` ແມ່ນ `MockTopo`, `MockWake` ແລະ `MockDriver` ຕາມລຳດັບ.

`MockDriver` ລູກຄົມສະຖານະທັງໝົດຂອງວົງຈອນທົດສອບ, ສາມາດໃຊ້ໄດ້ສະເພາະເທິດທີ່ສ້າງມັນ.

- `new` / `with_chaos`: ສ້າງ driver ແບບງົບງາມຕາມ `DriverCfg`, ຫຼື ຄວບຄຳແກ່ການຕັ້ງຄ່າ chaos ສະເພາະ; ທັງສອງຍ້ອງຫຼັກ `Rc<Self>` ແລະ `MockWake`.
- `tick`: ບ້າງວົງຈອນທີ່ຈັດຖານໄປໃນລາຍການໃນການປະມູນ ແລະ ເດີນຂັ້ນໜຶ່ງ, ຍ້ອງຫຼັກຈຳນວນປະຕິບັດການທີ່ສຳເລັດໃນຂັ້ນນີ້.
- `advance_clock` / `now_ns`: ເດີນໂມງຕາມມື ຫຼື ອ່ານເວລາແບບ simulation.
- `chaos_stat`: ຍ້ອງຫຼັກ snapshot ຂອງຕົວເລກຄຳນວນ.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ຈຳນວນ slot ໃນການປະມູນ, ຈຳນວນ page 4KB, ຈຸດເລີ່ມຕົ້ນ generation ແລະ ຈຳນວນ page ທີ່ຮັບກັບແລ້ວ.
- `tcp_pair` / `uds_pair`: ສ້າງຄູ່ stream endpoints ທີ່ເຊື່ອມຕໍ່ແລ້ວ.
- `set_direct_supported`: ເລືອກວ່າຈະຮັບການເປີດແບບບໍ່ມີບັບເບີ ຫຼື ບໍ່.
- `take_wake_cnt` / `take_wake_record`: ອ່ານ ແລະ ຕັ້ງສູນລາຍການຕື່ນທີ່ເທິດແບບ local; ສ່ວນຫຼັງຍ້ອງຫຼັກແຮກທີ່ມາສຸດທ້າຍທີ່ຕົກລົງຜ່ານ `wake_from_core` ໃນເທິດເຈົ້າຂອງ.
- ເຮັດ `Clock`: `now_ns` ເຊື່ອມຕໍ່ໄປຫາໂມງແບບ simulation.
- ເຮັດ `IoDriver`: `flush_submit` ເລື່ນວົງຈອນທີ່ຈັດຖານ, `submit_wait` ເດີນຂັ້ນໜຶ່ງ, `reclaim_idle` ຮັບກັບ page ທີ່ຫວ່າງລະຫັດ, `local_wake` ຍ້ອງຫຼັກ handle ຕື່ນທີ່ຊີ້ສູນວົງຈອນນີ້.
- ຍັງເຮັດ `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ແລະ `FsDriver`, ນຳຄວາມຕ້ອງການໄຟ ແລະ socket ໄປຈັດຖານໃນລາຍການໃນການປະມູນດຶງດູດດຶນ.

### ການຕັ້ງຄ່າ chaos ແລະ ຕົວເລກຄຳນວນ

`ChaosCfg` ເປັນການອະທິບາຍອັດຕາຂໍ້ຜິດພາດ, ເກນເປີເຊັນຕ໌ຖືກຕັດໃຫ້ບໍ່ເກີນ 100 ເມື່ອຕັ້ງຜ່ານເມທັດ `with_*`.

- `seed`: seed ຂອງລຳລັບສຸກທີ່ເຮັດຊ້າງໄດ້.
- `reorder_pct`: ເປີເຊັນຕ໌ຂອງການສຳເລັດບໍ່ຕາມລຳດັບ.
- `short_io_pct`: ເປີເຊັນຕ໌ຂອງການສົ່ງທີ່ຖືກຕັດສັ້ນ.
- `short_max_len`: ຈຳນວນ byte ສູງສຸດຂອງການສົ່ງສັ້ນ.
- `enobufs_pct`: ເປີເຊັນຕ໌ຂອງການຈັດບັບເບີທີ່ຈັດການລົ້ມເຫລວ.
- `zc_notif_delay_max`: ຈຳນວນ tick ຊ້າສູງສຸດກ່ອນການແຈ້ງເຕືອນ zero-copy.
- `stale_cqe_pct`: ເປີເຊັນຕ໌ຂອງການຖືກຍອດຄວາມສຳເລັດຊ້າໄວ້.
- `reclaim_every_tick`: ຈຳນວນ tick ທີ່ຈະຮັບກັບ page ທີ່ຫວ່າງໄພ້ຜິ່ນ, ເກນສູນໝາຍເຖິງປິດ.
- `new`: ການຕັ້ງຄ່າແບບງົບງາມ, ບໍ່ຖ່າຍໂອນຂໍ້ຜິດພາດ; `Default` ສະເໜ່ກັບ `new(0)`.
- `stress`: ການຕັ້ງຄ່າແບບແຮງ, ສຳເລັດບໍ່ຕາມລຳດັບ 40%, ສົ່ງສັ້ນ 35%, ຊ້ອນສົ່ງສັ້ນ 64 byte, ຈົບ 15%, ຄວາມຊ້າແຈ້ງເຕືອນ 3 ທ້ຽມ, ຊ້າ 30%, ຮັບກັບທຸກ 16 ທ້ຽມ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ຕັດແທນແຕ່ລະເກນຕາມລຳດັບ.

`ChaosStat` ບັນທຶກຕົວເລກຄຳນວນ: `submit_cnt` ຈຳນວນສົ່ງ, `complete_cnt` ຈຳນວນສຳເລັດ, `reorder_cnt` ຈຳນວນບໍ່ຕາມລຳດັບ, `short_io_cnt` ຈຳນວນສົ່ງສັ້ນ, `enobufs_cnt` ຈຳນວນຈົບ (ທັງ pool ຈົບ ແລະ ຖ່າຍໂອນຈົບລວມເຂົ້າ), `zc_more_cnt` ຈຳນວນສຳເລັດຄັ້ງທຳອິດທີ່ມີ `MORE`, `zc_notif_cnt` ຈຳນວນສຳເລັດແຈ້ງເຕືອນ, `cancel_cnt` ຈຳນວນເມືອງໃນການປະມູນທີ່ຖືກຍ້ອງ, `orphan_drop_cnt` ຈຳນວນ slot ອະທິຍານທີ່ຖືກປ່ຽນຫຼັກ (ທັງ slot ອະທິຍານທີ່ປ່ຽນຫຼັກເມື່ອສຳເລັດ ແລະ endpoint ທີ່ບໍ່ໄດ້ຮັບການຮັບຮອງເມື່ອ drop ລວມເຂົ້າ), `stale_cqe_injected_cnt` ຈຳນວນສຳເລັດຊ້າທີ່ຖ່າຍໂອນ, `stale_cqe_ignored_cnt` ຈຳນວນສຳເລັດຊ້າທີ່ຖືກຍ້ອງ, `reclaim_page_cnt` ຈຳນວນ page ທີ່ຮັບກັບ.

`MOCK_ENOBUFS_MSG` ແມ່ນຂໍ້ຄວາມຄວາມຜິດພາດທີ່ຕິດມາເມື່ອຊ້ອນບໍ່ພຽງພໍ; `is_enobufs` ປຶກສາວ່າຄວາມຜິດພາດແມ່ນຈາກການຊ້ອນນີ້ຫຼືບໍ່, ເງື່ອນໄຂແມ່ນ `OutOfMemory` ແລະ ຂໍ້ຄວາມມີ `ENOBUFS`.

### ຕັ້ງແບບ

`MockTopo` ສ້າງແບບປະເມີນ 2 ໂຊດ NUMA, ທຸກໂຊດມີ 2 ກີນ performance ແລະ 2 ກີນ efficiency, ທຸກກີນ performance ມີ 2 ເພີ່ນ SMT, ລວມ 12 ໂປຣເຊສເຊີ logic.

- `new` / `with_cpu_li` / `Default`: ສ້າງ layout ເດີມ, ຫຼື ສ້າງຕາມລາຍການບອກເລກ processor ທີ່ເອກະສານການເອີ້ນນຳມາ.
- `reset_pin`: ຕັ້ງສູນລາຍການປູກ core ຂອງເທິດປັດຈຸບັນ.
- `Topology`: `probe` ຍ້ອງຫຼັກ layout ທີ່ແນ່ນອນ, `allowed_cpu_li` ໃຫ້ລາຍການບອກເລກ processor, `pin_current` ບັນທຶກ processor ປັດຈຸບັນ, `pin_verify` ກວດສອບລາຍການ.

### ການຕື່ນ

`MockWake` ແມ່ນ handle ຕື່ນທີ່ຊ້ອນເທິດ, ເຮັດ `RemoteWake`.

- `wake` / `wake_from_core`: ໃນເທິດເຈົ້າຂອງ ສ້າງຕົວເລກຂຶ້ນ, `wake_from_core` ຍັງບັນທຶກ core ແຫຼ່ງ; ໃນເທິດອື່ນທັງສອງສະແດງເພື່ອຕີງ `Thread::unpark` ເທົ່ານັ້ນ, ບໍ່ປັບແປງຕາຕະລາງລົງທະບຽນ.
- ການຕື່ນທີ່ຮອດຫຼັງຈາກ driver ຖືກລະເລີ່ນ ຈະບໍ່ສ້າງລາຍການລົງທະບຽນໃໝ່, ຕາຕະລາງລົງທະບຽນແບບເທິດ local ຈະບໍ່ຄ້າງເວັ້ນ.
- `MockDriver::take_wake_record` ອ່ານ ແລະ ຕັ້ງສູນຕົວເລກ ກັບ core ແຫຼ່ງສຸດທ້າຍ; `take_wake_cnt` ຍ້ອງຫຼັກຕົວເລກເທົ່ານັ້ນ, ກໍ່ຕັ້ງສູນລາຍການນີ້ພ້ອມ.

### ໂມງ

`MockClock` ແມ່ນໂມງ monotonic ທີ່ບໍ່ອ່ານເວລາຂອງລະບົບປະຕິບັດການ.

- `new`: ຢຸດຢູ່ຈຸດເວລາສູນ.
- `now_ns` / `tick_cnt`: ຈຳນວນນາໆວິວິນາທີປັດຈຸບັນ ແລະ ຈຳນວນຂັ້ນທີ່ດຳເນີນແລ້ວ.
- `advance` / `advance_ns`: ເດີນຕາມຊ່ວງເວລາ ຫຼື ຈຳນວນນາໆວິວິນາທີ, ບວກແບບ saturating.
- `step_tick`: ເດີນຕາມຈຳນວນນາໆວິວິນາທີທີ່ກຳນົດ ແລ້ວເພີ່ມຂັ້ນໜຶ່ງ.
- `Clock::now_ns`: ມີຊື່ດຶນກັບເມທັດມີພາກ, ເຊື່ອມຕໍ່ໄປຫາຄ່າອ່ານດຶນຕໍ່.

### ລະບົບໄຟລ໌

`MockFs` ແມ່ນການປະຕິບັດແບບເນີ້ນເຊີແຕ່ຢູ່ຫຼັງ `FsDriver`: ບ້ານຫຼັກເປັນ `/`, ເສັ້ນທາງຕັດຕາມ `/` ແລະ `\` ແລະ ຄຳນວນ `.` ແລະ `..`, ໄຟທີ່ເປີດແຕ່ລະໄຟກ່ຽວຂ້າມກັບ handle ໜຶ່ງ, ລາຍການບ້ານຈັດຕາມຊື່. `MockFile` ແມ່ນ handle ທີ່ມີໂຕເລກ, ເຮັດ `Debug`.

- ເມື່ອເປີດ ກວດສອບ `direct`, `create`, `create_new` ແລະ `truncate`; ເສັ້ນທາງພໍ່ຕ້ອງເປັນບ້ານ, ສ້າງຊ້າງກັບຢ່າງໃດກໍ່ຍ້ອງຫຼັກ `AlreadyExists`.
- ອ່ານ/ຂຽນກວດສອບສິດຕາມໂໝດທີ່ເປີດ; ຂຽນແບບ append ຕົກຢູ່ສ້ອຍໄຟ; ຂຽນຈະ zero-extend ໄຟ; `file_alloc` ຮັກສາເສດພຽງແທດ; `file_set_len` ປັບປຸງຄວາມຍາວ.
- ປະຕິບັດການບ້ານຄຸມການສ້າງ, ສ້າງແບບ recursive, ລຶບໄຟ, ລຶບບ້ານຫວ່າງ, ປ່ຽນຊື່, sync ບ້ານ ແລະ ເວົ້າເບິ່ງ; ບ້ານຫຼັກບໍ່ສາມາດລຶບ ຫຼື ປ່ຽນຊື່, ປ່ຽນຊື່ບໍ່ສາມາດຍ້າງບ້ານເຂົ້າ subtree ຂອງຕົນເອງ.
- ເສັ້ນທາງບໍ່ແມ່ນ UTF-8 ທີ່ຖືກຕ້ອງ, ອຸດທາງ overflow address space, ບ້ານບໍ່ຫວ່າງ ແລະ ສະຖານະການອື່ນໆ ສະທ້ອນເປັນ `io::ErrorKind` ທີ່ກົງກັນ.

ຕົວປະສານສຳເກີດ `File` ຂອງ `FsDriver` ເປັນ `MockFile`, ເມທັດລວມມີ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` ຂອງ `SendFileDriver` ອ່ານຈາກໄຟ simulation ເຂດທີ່ກຳນົດ ແລ້ວຂຽນເຂົ້າ stream endpoint, ຍ້ອງຫຼັກຈຳນວນ byte ທີ່ຈິງ.

### ພູດບັບເບຍ ແລະ socket

`MockBufPool` ຖືກສ້າງໂດຍ `NetDriver::buf_pool_new`, ບັນທຶກ slab ແບບ zero-initialized ຈຳນວນແນ່ນອນ.

- `total_cap` / `buf_len` / `free_cnt`: ຈຳນວນ slab ທັງໝົດ, ຈຳນວນ byte ຕໍ່ slab ແລະ ຈຳນວນຫວ່າງປັດຈຸບັນ.
- ເອົາ slab ລົ້ມເຫລວ ສະແດງ `ENOBUFS`, ການຊ້ອນບໍ່ພຽງພໍກໍ່ໄປຂອງຄວາມຜິດພາດດຶນຕໍ່.
- `MockManagedBuf` ແມ່ນ slab ທີ່ໃຊ້ຄອງ: `as_slice` ຍ້ອງຫຼັກ prefix ທີ່ initialize ແລ້ວ, `cap` ຍ້ອງຫຼັກຂະໜາດ slab ທັງໝົດ, ເຮັດ `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ແລະ `SetLen`; ເມື່ອ drop ຈະຄຸ້ມ slab ກັບ pool.

`MockSock` ແມ່ນ handle socket ທີ່ລົງທະບຽນຢູ່ driver. `MockUnboundSock` ແມ່ນ handle ທີ່ driver ເປີດ ແຕ່ຍັງບໍ່ຍ້ອງຫຼັກໃຫ້ວົງຈອນເຫດການ; `sock_adopt` ກວດ driver ແລະ ເທິດເຈົ້າຂອງ, handle ຈາກນອກ ສະແດງ `Unsupported`; handle ທີ່ accept ແລ້ວ ແຕ່ບໍ່ໄດ້ຮັບການຮັບຮອງ ຈະລົງທະບຽນເມື່ອເທິດເຈົ້າຂອງ drop, driver ຂັ້ນຕໍ່ໄປຈະປ່ຽນຫຼັກ endpoint.

ເມທັດຂອງ `NetDriver` ມີ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ແລະ `sock_close`, ເມທັດສອງທີ່ຮັບເອົາ socket ຈາກ std library ຍ້ອງຫຼັກ `Unsupported`.

`TcpDriver` ປຸກປາມ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`; `tcp_connect_with` ເຊື່ອມຕໍ່ກ່ອນ ແລ້ວຈຶ່ງສົ່ງບັບເບຍ.

`UdpDriver` ປຸກປາມ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ແລະ `udp_send_gso`, ຍັງມີ non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ແລະ `try_send_gso`. payload ແຍກສ່ວນເດີມເປັນ 1472 byte, port ບໍ່ຄົງທີ່ຂອງ datagram ແບ່ງຈາກ 50000.

`UdsDriver` ປຸກປາມ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`; ຕາຕະລາງ listen ທາງເສັ້ນທາງພັນແນ່ວ່າເສັ້ນທາງດຶນ bind ໄດ້ຄັ້ງດຶນ, ລະບຸທີ່ປັດຈຸບັນໃຊ້ unaddressed address ສະທ້ອນ.

### ການຂະຫຍາຍການຈຳລອງຄອບສ໌

- `ExtChaosCfg` ແລະ `ExtChaosStat`: ເຊື່ອມຕໍ່ການເຫມາະຂອງການຟັງດິເຣັກຕໍຣີ (`watch_overflow_pct`), ການຈັດຮຽນງາມຂັ້ນຕອນ (`watch_reorder_pct`), ການຊື່ນຂອງລອກບາຍັດ (`lock_conflict_pct`), ຂີດເນື້ອທີ່ quota ຂອງ UDS handle (`handle_quota_cap`) ແລະ ການຕັດສັນຍານຄວບຄຸມ (`cmsg_trunc_pct`).
- ອະດີຕະພາບ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ລິ້ນຖືມ່າຍ, ລິ້ນຫຼາ, ລອກຂະໜາດ, ເວລາສະແດງ ແລະ ການອ່ານຂຽນ vector), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ແລະ `TtyDriver`, ທັງໝົດຮັກສາ single-core ບໍ່ມີການເອີ້ດລະບົບ ແລະ ປັບໃຫ້ເໝາະກັບ Miri ການກວດສອບເຂັ້ມງວດ.
