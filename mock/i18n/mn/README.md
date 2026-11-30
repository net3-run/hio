[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio-ын тогтмол хаосын арын тал бөгөөд нэг ядртай гүйдлийн цуглуулганд давхарлагдвартай алдаа оролтын, цэвэр санаачлалд суугаа файлын систем болон сүлжээ, мөн гараар урагшлуулах цагийн хураамжийг өгнө. Гүйцэтгэл төрлийн үйлдлүүдийн илгээлт, гүйцэтгэлт, цуурах болон чөлөөлөлтийг нэг туршилтын цуглуулганд хурааж, zero-copy, буфер зээл, хуудасны чөлөөлөлт зэрэг замыг бодит kernel-гүйгээр дахин дахин баталгаажуулах боломжийг бүрдүүлнэ.

## Үндсэн онцлогууд

- Нэг ядртай алдаа оролтын: Бүх үйлдлүүд нэг утсан дахь driver-д цуваагаж, суурь ёсоор гүйцэтгэлтийн дараалал алдагдалт, богино тээлгэлт, удирдагдах буфер дуталт болон хоцролтодсон гүйцэтгэлтүүдийг оруулна.
- Хуваасан слогийн хүснэгт: `PagedSlab` нь 4KB хуудсаар 64 ширхэг явсаар байгаа слогийг агуулна. Бүрэн хоосон хуудас экспоненциал дундаж түвшний хэмжээгээр үе үед эсвэл гараар чөлөөлөх үед чөлөөлөгдөнө; чөлөөлөлт `gen_floor`-ийг дээшлүүлж, хоцролтодсон гүйцэтгэлт дахин ашиглагдсан слог хурдадгүй.
- Хоёр шаттай zero-copy: `tcp_send_zc` нь эхлээд `MORE` дахсан гүйцэтгэлт хүлээн авна, буфер ердөө л kernel-д хадгалагдаж байна, дараа нь `NOTIF`-ийг хүртэл гүйцэтгэгчдэд ямар нэг үйлдэл явагдаж, ижил хэсгийг буцааж өгнө; гүйцэтгэгч хог болж унасан үед `ManuallyDrop` нэмэгдлээр эзэмшлийг слогт хэрэглэгч үлдээх ёстай, мэдэгдэл ирж л чөлөөлнө.
- Цэвэр санаачлалд суугаа арын тал: `MockFs` нь каталогийн агс болон файлын агуулгыг хадгална, `MockNet` нь byte ring-ээр урсгалын төгсгөлийг холбоно, датаграм нь багц илгээлт/хүлээлт, хэсгэлтийн дамжуулалт, мөн ECN (тодорхойлогдсон бүслэлийн мэдэгдэл) багтаамжийг дэмжинэ.
- Цонхны дүрслэлийн дохионы шингээлт: `SignalState` нь нөөлтийн чөлөөт жагсаалтаар `MockSignal` хянахыг хадгална, `inject_signal` ба `inject_signal_err` нь дохионы бит картын дагуу илгээлт ба алдааг лач хадгална, дараах `await`-үүдийн хооронд үйл явдал алдагддаггүй, системийн дуудлага болон атом заавар шаардлагагүй.
- Гар цаг: `MockClock` нь ОС-ын цагийг уншихгүй, туршилтын цуглуулга алхам алхмаар урагшлуулна, driver-ийн алхам бүр тогтмол 1мс урагшилна.
- Суурь давхарлагдвартай: Ижил `ChaosCfg` суурь нь ижил алдаа дарааллыг үүсгэнэ, тоолуур болон слог хуудасны өөрчлөлтүүдийг нэг нэгээр нь харьцуулах боломжтой.

## Файлын байрлал

| Файл                     | Агуулга                                                                                                        |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Модулийн экспорт, нээлттэй хэрэглээний бүх хэсгийг package-ийн эхлэлдээс импортолно.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` болон санамсаргүй дараалал.                          |
| `src/clock.rs`           | `MockClock` болон millis-ийн нано-тогтмол.                                                                     |
| `src/wake.rs`            | `MockWake`, утсанд хязгаарлагдсан мэдэгдлийн бүртгэл ба driver дугаар.                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` болон дохио хослуулагчийн чөлөөт жагсаалт.                                |
| `src/topo.rs`            | `MockTopo` болон тогтмол 12 процессор бүтэц.                                                                   |
| `src/fs.rs`              | `MockFs` цэвэр санаачлалд суугаа каталогийн агс болон `MockFile` хандла.                                       |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` болон `MockUnboundSock`.                                |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, үйлдлийн цуваа болон өөр өөр async гүйцэтгэгчид.                                 |
| `examples/mock_chaos.rs` | Бүрэн ажиллагаатай дэлгэрэнгүй: топенологи, zero-copy, цуурах, файл, буфер зээл, хуудасны чөлөөлөлт болон цаг. |

## Хэрэглээ болон хэрэглээний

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

Бүрэн ажиллагаатай дэлгэрэнгүйг [examples/mock_chaos.rs](../../examples/mock_chaos.rs)-ээс харна уу.

## Хэрэглээний

### Driver болон Platform

`MockPlatform` нь `Platform`-ыг гүйцэтгэнэ: `probe_topo` нь `MockTopo`-г буцааж, `new_driver` нь driver болон мэдэгдлийн хандлыг өгнө; холбогдох төрлүүд `Topo`, `Wake`, `Driver` нь тус тусад нь `MockTopo`, `MockWake`, `MockDriver` байна.

`MockDriver` нь туршилтын бүтэн цуглуулгын байдлыг хадгална, зөвхөн үүсгэсэн утсан дээр ашиглаж болно.

- `new` / `with_chaos`: `DriverCfg`-ээр хэвийн driver үүсгэх, эсвэл тодорхой хаосын тохиргоогой; хоёр нь л `Rc<Self>` болон `MockWake`-ийг буцаана.
- `tick`: түр хадгалах цувааг явсаар байгаа жагсаалтад шилжүүлж нэг алхам урагшуулна, уг алхамд гүйцэтгэсэн үйлдлийн тоог буцаана.
- `advance_clock` / `now_ns`: гараар урагшуулах эсвэл загварчлан цагийг унших.
- `chaos_stat`: тоолуурын хэлийг буцааж авна.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: явсаар байгаа слогийн тоо, 4KB хуудасны тоо, генерацийн хөлөө болон нийт чөлөөлөгдсөн хуудасны тоо.
- `tcp_pair` / `uds_pair`: холбоос тогтоосон урсгалын төгсгөл хос үүсгэнэ.
- `set_direct_supported`: буфергүй нээлтийг хүлээн зэргэлдэх эсэхийг сонгох.
- `take_wake_cnt` / `take_wake_record`: орон нутгийн мэдэгдлийн бүртгэлийг уншиж тунгаж; хойд нь сүүлийн үед эзэн утсан дээр `wake_from_core`-ээр бүртгэсэн эхлэнг мөн буцаана.
- `Clock`-ыг гүйцэтгэнэ: `now_ns` нь загварчлан цаг руу шилжүүлнэ.
- `IoDriver`-ийг гүйцэтгэнэ: `flush_submit` түр хадгалах цувааг шилжүүлнэ, `submit_wait` нэг алхам урагшуулна, `reclaim_idle` үл хэрэгцээтэй хуудсыг шууд чөлөөлнө, `local_wake` энэ цуглуулгыг заах мэдэгдлийн хандлыг буцаана.
- Мөн `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, `FsDriver`-ийг гүйцэтгэнэ, файл болон socket хүсэлтүүдийг ижил явсаар байгаа жагсаалтад цуваална.

### Хаосын тохиргоо болон тоолуур

`ChaosCfg` нь алдаа хувь зэргийг тодорхойлно, хувийн талбаруудыг `with_*` аргаар тохиож байхад 100-д хязгаарлана.

- `seed`: давхарлагдвартай санамсаргүй дарааллын суурь.
- `reorder_pct`: гүйцэтгэлтийн дараалал алдагдалтын хувь.
- `short_io_pct`: тээлгэлт богиносон хувь.
- `short_max_len`: богино тээлгэлтийн хамгийн их байтын тоо.
- `enobufs_pct`: удирдагдах буферийн хуваариалалт алдаа хүлээсэн хувь.
- `zc_notif_delay_max`: zero-copy мэдэгдэлээс өмнөх хамгийн их хохирлын алхамын тоо.
- `stale_cqe_pct`: хоцролтодсон гүйцэтгэлт үлдээх хувь.
- `reclaim_every_tick`: хэдэн алхам бүр үл хэрэгцээтэй хуудсыг чөлөөлөх, тэг нь унтраах.
- `new`: хэвийн тохиргоо, алдаа оруулахгүй; `Default` нь `new(0)`-тэй ижил.
- `stress`: өндөр хүчтэй тохиргоо, дараалал алдагдалт 40%, богино тээлгэлт 35%, богино хязгаар 64 байт, дуталт 15%, мэдэгдлийн хохирол 3 алхам, хоцролтодсон 30%, 16 алхам бүр чөлөөлнө.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: тус бүрийн талбарыг дахин тохируулна.

`ChaosStat` нь тоолууруудыг хадгална: `submit_cnt` илгээсэн тоо, `complete_cnt` гүйцэтгэсэн тоо, `reorder_cnt` дараалал алдагдсан тоо, `short_io_cnt` богино тээлгэлтийн тоо, `enobufs_cnt` дуталтын тоо (пул дуталт болон оруулсан дуталт хоёулаа тоолно), `zc_more_cnt` `MORE` дахсан эхний гүйцэтгэлтийн тоо, `zc_notif_cnt` мэдэгдлийн гүйцэтгэлтийн тоо, `cancel_cnt` явсаар байгаа гүйцэтгэгч хог болсон тоо, `orphan_drop_cnt` чөлөөлсөн хувийн слогуудын тоо (гүйцэтгэлт үед чөлөөлсөн хувийн слог болон гүйцэтгэлтгүй төгсгөлүүд үеэр чөлөөлсөн хоёулаа тоолно), `stale_cqe_injected_cnt` оруулсан хоцролтодсон гүйцэтгэлтийн тоо, `stale_cqe_ignored_cnt` хог болсон хоцролтодсон гүйцэтгэлтийн тоо, `reclaim_page_cnt` чөлөөлөгдсөн хуудасны тоо.

`MOCK_ENOBUFS_MSG` нь дуталт оруулах үед ашиглагдах алдааны мэдэгдэл; `is_enobufs` нь алдаа энэ оролтоос утгатай эсэхийг шийднэ, нөхцөл нь `OutOfMemory` мөн мэдэгдэлд `ENOBUFS` багтсан байх.

### Топологи

`MockTopo` нь 2 ширхэг NUMA төлөвийг загварчилна, бүр нь 2 performance core болон 2 energy core, бүр performance core-д 2 ширхэг hyper-threading элэг бүхий, нийт 12 логик процессор бүхий.

- `new` / `with_cpu_li` / `Default`: үндсэн бүтцийг үүсгэх, эсвэл дуудсан тал өгсөн процессорын жагсаалтаар бүтцийг зохицох.
- `reset_pin`: орон нутгийн утсан дахь хатуу холболтын бүртгэлийг цэвэрлэх.
- `Topology`: `probe` тогтмол бүтцийг буцаана, `allowed_cpu_li` процессорын жагсаалтыг өгнө, `pin_current` одоогийн процессорыг бүртгэнэ, `pin_verify` бүртгэлийг баталгаажуулна.

### Мэдэгдэл

`MockWake` нь утсуудын хоорондох мэдэгдлийн хандла бөгөөд `RemoteWake`-ийг гүйцэтгэнэ.

- `wake` / `wake_from_core`: эзэн утсан дээр тоог нэмэгдүүлнэ, `wake_from_core` нь эхлэнг мөн бүртгэнэ; өөр утсан дээр хоёулаа зөвхөн `Thread::unpark`-ийг дууддаг, бүртгэлийн хүснэгтэд өөрчлөлт хийхгүй.
- Driver унасны дараа ирсэн мэдэгдэл бүртгэлийн зурлыг дахин үүсгэхгүй, утсанд хязгаарлагдсан бүртгэлийн хүснэгт хурдаадгүй.
- `MockDriver::take_wake_record` нь тоо болон сүүлийн эхлэнг уншиж тунгаж; `take_wake_cnt` нь зөвхөн тоог буцаана, мөн тус бүртгэлийг тунгаж.

### Цаг

`MockClock` нь ОС-ын цагийг уншдаггүй хэвчлэн цаг.

- `new`: тэг цагийн үед зогссон.
- `now_ns` / `tick_cnt`: одоогийн нано-тоо болон гүйлгэсэн алхамын тоо.
- `advance` / `advance_ns`: хугацааны завсраар эсвэл нано-тоогоор урагшуулна, хураасан нэмлэгээр.
- `step_tick`: өгөгдсөн нано-тоогоор урагшуулж алхамын тоог нэмэгдүүлнэ.
- `Clock::now_ns`: хэвийн аргатай ижил нэр, ижил утга руу шилжүүлнэ.

### Файлын систем

`MockFs` нь `FsDriver`-ийн цааш цэвэр санаачлалд суугаа гүйцэтгэл: үндсэн каталог `/`, зам `/` ба `\`-ээр хуваагдана мөн `.` болон `..`-ийг олдвох, нээсэн файл бүр нь хандалттай, каталогийн жагсаалт нэрээр нь эрэмбэлэнэ. `MockFile` нь дугаартай хандла бөгөөд `Debug`-ийг гүйцэтгэнэ.

- Нээх үед `direct`, `create`, `create_new`, `truncate`-ийг шалгана; эх зам нь каталог байх ёстой, давхарлагдвартай үүсгэхэд `AlreadyExists` буцаана.
- Унших/бичих нь нээх үеийн горимд утгаараа хязгаарлагдана; нэмж бичих нь файлын төгсгөлд орно; бичих нь файлыг нуулан дэлгэнэ; `file_alloc` нь зөвхөн багтаамжийг зарилна; `file_set_len` нь уртыг тохиолно.
- Каталогийн үйлдлүүд нь үүсгэх, рекурсив үүсгэх, файлыг унах, хоосон каталогуудыг унах, нэргэ хуулах, каталогуудыг синкрон хадгалах, жагсаахыг хамарна; үндсэн каталогуудыг унах эсвэл нэргэ хуулах боломжгүй, нэргэ хуудах нь каталогуудыг өөрийн дэд агсад татах боломжгүй.
- Зам зөв UTF-8 биш, муж хэтэрч, каталог хоосон биш гэх мэт зөрүүд харгалзах `io::ErrorKind`-эд шилжүүлнэ.

`FsDriver`-ийн холбогдох төрөл `File` нь `MockFile`, аргууд нь `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, мөн `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-ийн `send_file_raw` нь загварчлалтай файлаас тодорхой мужыг уншиж урсгалын төгсгөл рүү бичнэ, бодит байтын тоог буцаана.

### Буферийн пул болон socket

`MockBufPool` нь `NetDriver::buf_pool_new`-ээр үүсгэгдэнэ, тогтмол тооны тэгтэй инициализацийн хэсгүүдийг хадгална.

- `total_cap` / `buf_len` / `free_cnt`: нийт хэсгийн тоо, хэсэг бүрийн байтын тоо болон одоогийн чөлөөтөөр тоо.
- Хэсэг авах алдаа `ENOBUFS` өгнө, оруулсан дуталт мөн ижил алдаанд орно.
- `MockManagedBuf` нь зээлсэн хэсэг: `as_slice` нь инициализаци хийгдсэн эх хэсгийг өгнө, `cap` нь бүтэн багтаамжийг өгнө, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, `SetLen`-ийг гүйцэтгэнэ; унах үед хэсгийг пул руу буцаана.

`MockSock` нь driver-д бүртгэгдсэн socket хандалт. `MockUnboundSock` нь driver нээсэн боловч гүйцэтгэх цуглуулгад дамжуулагдаагүй хандалт; `sock_adopt` нь driver болон эзэн утсыг баталгаажуулна, гадны хандалт `Unsupported` өгнө; хүлээн авсан боловч зээлэгдээгүй хандалтууд эзэн утсан унах үед бүртгэгдэнэ, driver дараагийн алхамд төгсгөлийг чөлөөлнө.

`NetDriver`-ийн аргууд: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`; стандарт socket-ээс авах хоёр арга `Unsupported` буцаана.

`TcpDriver` нь `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`-ийг хамарна; `tcp_connect_with` нь эхлээд холбоос тогтоож дараа нь буфер илгээнэ.

`UdpDriver` нь `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`-ийг хамарна, мөн блокерийн `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`-ийг хамарна. Үндсэн хэсгийн багтаамж 1472 байт, датаграмын түр хандалт 50000-оос эхэлж хуваарилагдана.

`UdsDriver` нь `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown`-ийг хамарна; замаар сонгогдсон хүлээлтийн хүснэгт нь ижил зам зөвхөн нэг удаа сонгогдохыг баталгаажуулна, орон нутгийн хандалт нь сонгогдосон хандалтаар илэрхийлэгдэнэ.

### Хаосын загварчлалыг өргөтгөх

- `ExtChaosCfg` ба `ExtChaosStat`: харгалзан хавтас хянахын хавсаргагдал (`watch_overflow_pct`), дарааллын хураамал (`watch_reorder_pct`), байтын түлхүүрийн тэгшлэг (`lock_conflict_pct`), UDS гарааны тохиргоогийн дээд хязгаар (`handle_quota_cap`) болон удирдлагын мэдээллийн огтлол (`cmsg_trunc_pct`) шингээх.
- Хамрагдсан гэрээ: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, хатуу холбоос, зөөлөн холбоос, хүрээний түлхүүр, хугацааны хэмжигч болон векторын унших бичих), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` болон `TtyDriver`, бүгд нэг цэнхэр, систем дуудлагагүй бөгөөд Miri-ийн эрс шалгалтанд тохирох.
