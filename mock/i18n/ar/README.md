[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

خلفية فوضى حتمية لـ hio، توفر لحلقة أحداث أحادية النواة حقن أعطال قابل للتكرار، ونظام ملفات وشبكة في ذاكرة خالصة، وساعة تُدفع يدويًا. تضع إرسال عمليات الإنجاز وإنجازها وإلغاؤها واستعادتها ضمن حلقة اختبار واحدة، مما يسمح بمسارات النسخ الصفرى وإيجار المخازن المؤقتة واستعادة الصفحات بالتحقق منها بشكل متكرر دون نواة حقيقية.

## المزايا الأساسية

- حقن أعطال أحادي النواة: تُصفَّف جميع العمليات على محرك واحد في خيط واحد، ويُحقن ترتيب إنجاز فوضوي، ونقلات قصيرة، واستنفاد المخازن المؤقتة المدارة، وإنجازات متأخرة وفقًا للبذرة.
- جدول الفتحات المصفح: تتسع `PagedSlab` 64 فتحة قيد التنفيذ في صفحات 4KB، وتُحرَّر الصفحات الفارغة كليًا وفق متوسط الحركة الأسي عند الاستعادة الدورية أو اليدوية؛ الاستعادة ترفع `gen_floor`، والإنجازات المتأخرة لن تصطدم بالفتحات المعاد استخدامها.
- نسخ صفرى من مرحلتين: يستقبل `tcp_send_zc` أول إنجاز يحمل `MORE`، لا يزال المخزن المؤقت ملكًا للنواة، ثمّ `NOTIF` يستيقظ المهمة ويعيد نفس الكتلة؛ عند ترك المهمة، يُوكل `ManuallyDrop` الملكية في الفتحة، ولا يُحرَّر إلا عند وصول الإشعار.
- خلفية ذاكرة خالصة: تحفظ `MockFs` شجرة المجلدات ومحتويات الملفات، تربط `MockNet` نقاط نهاية التدفق بحلقات بايت، وتُدعم الحزم إرسال واستقبال الدُفعات، وتفريغ المقاطع، وبت الإخطار الصريح بالازدحام.
- حقن الإشارات في حالة الذاكرة: يستخدم `SignalState` قائمة حُرّاس فارغة لإدارة الاستماع إلى `MockSignal`، وتُسجّل `inject_signal` و `inject_signal_err` قفلَ الإرسال والأعطال وفق خريطة بتّات الإشارات، دون فقدان أحداث بين `await` المتتالية، ودون حاجة إلى استدعاءات نظام أو أوامر ذرّية.
- ساعة يدوية: لا تقرأ `MockClock` وقت نظام التشغيل، بل تُدفع بخطوات من حلقة الاختبار، ويتقدم المحرك بمقدار مللي ثانية في كل خطوة.
- بذرة قابلة للتكرار: بذرة `ChaosCfg` نفسها تولّد سلسلة أعطال واحدة، ويمكن مقارنة التغييرات في العدادات وصفحات الفتحات دفعة تلو الأخرى.

## تخطيط الملفات

| الملف                    | المحتوى                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | تصدير الوحدات، جميع الواجهات العامة تُستورد من جذر الحزمة.                                          |
| `src/chaos.rs`           | `ChaosCfg`، `ChaosStat`، `MOCK_ENOBUFS_MSG`، `is_enobufs` وتدفق عشوائي.                             |
| `src/clock.rs`           | `MockClock` وثابت النانوثانية لكل مللي ثانية.                                                       |
| `src/wake.rs`            | `MockWake`، تسجيل الاستيقاظ المحلي للخيط ورقم المحرك.                                               |
| `src/signal.rs`          | `SignalState` و `MockSignal` وقائمة حُرّاس الإشارات الفارغة.                                |
| `src/topo.rs`            | `MockTopo` وتخطيط 12 معالجًا ثابت.                                                                  |
| `src/fs.rs`              | شجرة مجلدات `MockFs` في الذاكرة الخالصة ومقابض `MockFile`.                                          |
| `src/net.rs`             | `MockNet`، `MockBufPool`، `MockManagedBuf`، `MockSock` و`MockUnboundSock`.                          |
| `src/driver.rs`          | `MockDriver`، `MockPlatform`، طابور العمليات ومهام غير متزامنة متنوعة.                              |
| `examples/mock_chaos.rs` | عرض شامل: البنية، النسخ الصفرى، الإلغاء، الملفات، المخازن المؤقتة المؤجرة، استعادة الصفحات والساعة. |

## الاستخدام والواجهات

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

للاستعراض القابل للتشغيل كاملًا، راجع [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## الواجهات

### المحرك والمنصة

ينفذ `MockPlatform` الخاصية `Platform`: تُعيد `probe_topo` قيمة `MockTopo`، وتعيد `new_driver` المحرك ومقبض الاستيقاظ؛ الأنواع المرتبطة `Topo` و`Wake` و`Driver` هي `MockTopo` و`MockWake` و`MockDriver` على التوالي.

يحمل `MockDriver` حالة حلقة الاختبار كاملة، ولا يمكن استخدامه إلا في الخيط الذي أنشأه.

- `new` / `with_chaos`: ينشئ محركًا هادئًا وفق `DriverCfg`، أو يُرفق إعداد فوضى صريح؛ كلاهما يعيد `Rc<Self>` و`MockWake`.
- `tick`: يُسَلِّم الطابور المؤقت إلى قائمة قيد التنفيذ ويدفع خطوة، ويعيد عدد العمليات المكتملة في هذه الخطوة.
- `advance_clock` / `now_ns`: يدويًا تدفع أو تقرأ الوقت المُحاكى.
- `chaos_stat`: يسترد لقطة العدادات.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: عدد الفتحات قيد التنفيذ، عدد صفحات 4KB، نقطة بداية الجيل، وعدد الصفحات المستعادة المتراكمة.
- `tcp_pair` / `uds_pair`: ينشئ زوجًا من نقاط نهاية التدفق المتصلة.
- `set_direct_supported`: يختار ما إذا كان سيُقبل فتح بدون مخزن مؤقت.
- `take_wake_cnt` / `take_wake_record`: يقرأ سجل الاستيقاظ المحلي ويصفره؛ الأخير يعيد أيضًا أحدث نواة مصدر مُسجلة في خيط الملكية عبر `wake_from_core`.
- تنفيذ `Clock`: `now_ns` يُوجَّه إلى الساعة المُحاكاة.
- تنفيذ `IoDriver`: `flush_submit` ينقل الطابور المؤقت، `submit_wait` يدفع خطوة، `reclaim_idle` يستعيد الصفحات الخاملة فورًا، `local_wake` يعيد مقبض استيقاظ يشير إلى هذه الحلقة.
- تُنفَّذ أيضًا `NetDriver` و`TcpDriver` و`UdpDriver` و`UdsDriver` و`SendFileDriver` و`FsDriver`، حيث تُصفَّف طلبات الملفات والمآخذ في نفس قائمة قيد التنفيذ.

### إعداد الفوضى والعدادات

يصف `ChaosCfg` معدلات العطل، وتُقطَّع حقول النسب المئوية إلى 100 عند الإعداد عبر طرق `with_*`.

- `seed`: بذرة التدفق العشوائي القابل للتكرار.
- `reorder_pct`: نسبة الإنجاز الفوضوي.
- `short_io_pct`: نسبة النقلات القصيرة.
- `short_max_len`: الحد الأقصى لبايتات النقل القصير.
- `enobufs_pct`: نسبة فشل تخصيص المخزن المؤقت المُدار.
- `zc_notif_delay_max`: أقصى عدد نَبَاطات تأخير قبل إشعار النسخ الصفرى.
- `stale_cqe_pct`: نسبة الإنجازات المتأخرة المُتروكة.
- `reclaim_every_tick`: عدد النَبَاطات بين كل استعادة لصفحات خاملة، صفر يعني الإيقاف.
- `new`: إعداد هادئ، لا يُحقن أعطال؛ `Default` يعادل `new(0)`.
- `stress`: إعداد عالي الشدة، فوضى 40%، نقل قصير 35%، حد النقل القصير 64 بايت، استنفاد 15%، تأخير الإشعار 3 نبضات، تأخر 30%، استعادة كل 16 نبضة.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: تغطية حقل تلو الآخر.

`ChaosStat` يحفظ العدادات: `submit_cnt` عدد الإرسال، `complete_cnt` عدد الإنجاز، `reorder_cnt` عدد الفوضى، `short_io_cnt` عدد النقل القصير، `enobufs_cnt` مرات الاستنفاد (تُحتسب الاستنفاد من المسبح والاستنفاد المُحقن معًا)، `zc_more_cnt` الإنجازات الأولى الحاملة لـ`MORE`، `zc_notif_cnt` إنجازات الإشعار، `cancel_cnt` مهام قيد التنفيذ المُتروكة، `orphan_drop_cnt` الفتحات اليتيمة المُحرَّرة (تُحسب الفتحات اليتيمة المُحرَّرة عند الإنجاز والنهايات غير المُعتمدة المُحرَّرة عند التفكيك)، `stale_cqe_injected_cnt` إنجازات متأخرة مُحقونة، `stale_cqe_ignored_cnt` إنجازات متأخرة مُتجاهَلة، `reclaim_page_cnt` عدد الصفحات المستعادة.

`MOCK_ENOBUFS_MSG` هو رسالة الخطأ المرفقة عند الاستنفاد المُحقن؛ `is_enobufs` يحكم ما إذا كان الخطأ من هذا الحقن، حيث يكون الشرط `OutOfMemory` ورسالة تحتوي على `ENOBUFS`.

### البنية

يحاكي `MockTopo` عقدين لوصول ذاكرة غير متسق، لكل عقدة نواة أداء ونواة كفاءة طاقة، لكل نواة أداء خيطان شقيقان فائقان، بإجمالي 12 معالجًا منطقيًا.

- `new` / `with_cpu_li` / `Default`: يبني التخطيط الافتراضي، أو يبني وفق قائمة المعالجات المقدمة من المستدعي.
- `reset_pin`: يُمسح سجل ربط النواة للخيط الحالي.
- `Topology`: تُعيد `probe` التخطيط الثابت، تُعطي `allowed_cpu_li` قائمة المعالجات، تُسجل `pin_current` المعالج الحالي، تتحقق `pin_verify` من السجل.

### الاستيقاظ

`MockWake` هو مقبض استيقاظ بين الخيوط، ينفذ `RemoteWake`.

- `wake` / `wake_from_core`: في خيط الملكية تُجمع العدادات، وتُضيف `wake_from_core` تسجيل نواة المصدر؛ في خيط آخر، كلاهما يستدعي `Thread::unpark` فقط دون تعديل سجلات التسجيل.
- الاستيقاظ الواصل بعد تدمير المحرك لا يعيد بناء عنصر التسجيل، وسجل الخيط المحلي لا يتراكم.
- `MockDriver::take_wake_record` يقرأ العداد وأحدث نواة مصدر ويصفّرهما؛ `take_wake_cnt` يعيد العداد فقط، ويصفّر السجل بنفس الطريقة.

### الساعة

`MockClock` ساعة أحادية الاتجاه لا تقرأ وقت نظام التشغيل.

- `new`: تتوقف عند اللحظة الصفرية.
- `now_ns` / `tick_cnt`: عدد النانوثانيات الحالية وعدد الخطوات المنفذة.
- `advance` / `advance_ns`: تدفع بفارق زمني أو عدد نانوثواني، بجمع مشبع.
- `step_tick`: تدفع بالنانوثواني المحددة وتزيد الخطوة بمقدار واحد.
- `Clock::now_ns`: تحمل الاسم نفسه مع الطريقة الأصلية، تُوجَّه إلى نفس القراءة.

### نظام الملفات

`MockFs` تنفيذ ذاكرة خالصة خلف `FsDriver`: المجلد الجذر هو `/`، تُقسَّم المسارات بـ `/` و ` \` وتُبسَّط `.` و `..`، كل ملف مفتوح يقابله مقبض، وتُعرض قائمة المجلدات مرتبة بالاسم. `MockFile` مقبض مرقم، ينفذ `Debug`.

- عند الفتح يُفحص `direct` و`create` و`create_new` و`truncate`؛ يجب أن يكون المسار الأب مجلدًا، والإنشاء المكرر يعيد `AlreadyExists`.
- القراءة والكتابة تفحص الصلاحيات حسب نمط الفتح؛ الكتابة المضافة تقع في نهاية الملف؛ الكتابة توسّع الملف بالصفراء؛ `file_alloc` يحجز السعة فقط؛ `file_set_len` يعدل الطول.
- عمليات المجلدات تشمل الإنشاء، الإنشاء التسلسلي، حذف ملف، حذف مجلد فارغ، إعادة تسمية، مزامنة المجلد، والعرض؛ لا يمكن حذف أو إعادة تسمية المجلد الجذر، وإعادة التسمية لا تنقل المجلد إلى داخل شجرته الفرعية.
- المسار غير صالح كـ UTF-8، تجاوز النطاق لمساحة العناوين، والمجلد غير فارغ تُرسم إلى `io::ErrorKind` المقابل.

النوع المرتبط `File` في `FsDriver` هو `MockFile`، والطرق تشمل `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، و`fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.

`send_file_raw` في `SendFileDriver` يقرأ مدى محدد من ملف المحاكاة ويكتبه إلى نقطة نهاية التدفق، ويعيد عدد البايتات الفعلية.

### مسبح المخازن المؤقتة والمآخذ

`MockBufPool` يُنشأ عبر `NetDriver::buf_pool_new`، ويحفظ عددًا ثابتًا من الكتل مهيأة بالصفراء.

- `total_cap` / `buf_len` / `free_cnt`: إجمالي الكتل، عدد بايتات كل كتلة، والعدد الحر الحالي.
- فشل أخذ كتلة يُبلغ `ENOBUFS`، والاستنفاد المُحقن يمر عبر نفس الخطأ.
- `MockManagedBuf` هو كتلة مؤجرة: `as_slice` يعيد البادئة المهيأة، `cap` يعطي سعة الكتلة الكاملة، ينفذ `Deref` و`AsRef` و`Debug` و`IoBuf` و`IoBufMut` و`SetLen`؛ عند التفكيك تُعاد الكتلة إلى المسبح.

`MockSock` هو مقبض مأخذ مسجل على المحرك. `MockUnboundSock` هو مقبض فتحه المحرك لكنه لم يُسلَّم إلى حلقة الأحداث بعد؛ `sock_adopt` يتحقق من المحرك وخيط الملكية، المقبض الغريب يُبلغ `Unsupported`؛ المقبض المقبول غير المعتمد يُسجل عند تفكيك خيط الملكية، فيحرر المحرك النقطة النهاية في الخطوة التالية.

طرق `NetDriver` تشمل `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new` و`sock_close`؛ الطريقتان اللتان تتسلمان مأخذًا من المكتبة القياسية تعيدان `Unsupported`.

يغطي `TcpDriver` `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و`tcp_shutdown`؛ `tcp_connect_with` يتصل أولًا ثم يرسل المخزن المؤقت.

يغطي `UdpDriver` `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch` و`udp_send_gso`، إضافة إلى الطرق غير المُقَيْدة `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch` و`try_send_gso`. حجم المقطع الافتراضي 1472 بايت، ومنافذ الحزم المؤقتة تُخصص ابتداءً من 50000.

يغطي `UdsDriver` `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و`uds_shutdown`؛ جدول الاستماع بالمسار يضمن أن كل مسار يُربط مرة واحدة فقط، والعنوان المحلي يُمثل بعنوان غير محدد.

### توسيع محاكاة الفوضى

- `ExtChaosCfg` و `ExtChaosStat`: تُحقن على التوالي تجاوز حدّ استماع الدليل (`watch_overflow_pct`)، والفوضى في الترتيب (`watch_reorder_pct`)، وتعارض قفل البايتات (`lock_conflict_pct`)، وسقف حصة مقابض UDS (`handle_quota_cap`)، وقصّ حزم التحكم (`cmsg_trunc_pct`).
- تغطية العقود: `WatchDriver`، و `MountWatchDriver`، و `FsExtDriver` (inode، وروابط صلبة، وروابط رمزية، وأقفال مدى، وخطوط زمنية وقراءة/كتابة متجهية)، و `FsBulkDirDriver`، و `NetExtDriver`، و `UdsHandlePassDriver`، و `ShmDriver`، و `ProcSpawnDriver`، و `TtyDriver`، جميعها تحافظ على نواة واحدة دون استدعاءات نظام وتتوافق مع الفحوص الصارمة في Miri.
