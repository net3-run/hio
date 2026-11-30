[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio-nun deterministik xaos tətbiqetmə təbəqəsi tək-çəkirək hadis dövrü üçün təkrarlana bilən xəta injeksiyası, saf yaddaş fayl sistemi və şəbəkə, eləcə də əl ilə irəlilədirilən saat təmin edir. O, tamamlanma tipli əməliyyatların təqdimi, tamamlanması, ləğvi və təmizlənməsini eyni test dövrü daxilinə qoyur ki, sıfır kopyalama, bufer icarəsi və səhifə təmizlənməsi kimi yollar həqiqi kernel olmadan təkrar-təkrar yoxlanılabilsin.

## Əsas xüsusiyyətlər

- Tək-çəkirək xəta injeksiyası: bütün əməliyyatlar eyni iş parçacığının sürücüsündə növbəyə düzülür, toxuma əsasən tərtibsiz tamamlanma, qısa ötürmə, idarə olunan buferin tükənməsi və gecikmiş tamamlanma injeksiya olunur.
- Səhifələnmiş slot cədvəli: `PagedSlab` 4KB səhifə içində 64 qoşulmamış slot saxlayır, tam boş səhifələr eksponensial hərəkətli orta səviyyəyə görə dövrü təmizləmə və ya əl ilə təmizləmə zamanı azad edilir; təmizləmə `gen_floor`-u qaldırır, gecikmiş tamamlanma yenidən istifadə olunan slotlara düşmür.
- İki mərhələli sıfır kopyalama: `tcp_send_zc` əvvəlcə `MORE` daşıyan tamamlanma alır, bufer hələ kernel tərəfindən saxlanılır, sonra `NOTIF` gözdəyi oyanadaraq eyni bloku geri qaytarır; gözdək atıldıqda `ManuallyDrop` jetonu mülkiyyəti slotda saxlayır, qeyd gəldikdə azad edilir.
- Saf yaddaş tətbiqetmə təbəqəsi: `MockFs` katalog ağacını və fayl məzmununu saxlayır, `MockNet` bayt halqası ilə axın nöqtələrini birləşdirir, dataqramlar toplu oxuma-yazma, bölünmüş yüklənmə və aydın kongestiya qeyd bitlərini dəstəkləyir.
- Yadda vəziyyətli siqnal enjeksiyası: `SignalState` yivaz sərbəst siyahısı ilə `MockSignal` dinləmələrini saxlayır, `inject_signal` və `inject_signal_err` siqnal bit xəritəsinə əsasən təhvil verməni və nasazlıqları qülf altında bloklayır, ardıcıl `await` arasında hadisələr itmir, sistem çağırışları və atomik əmrlər tələb olunmur.
- Əl ilə irəlilədirilən saat: `MockClock` əməliyyat sistemi vaxtını oxumur, test dövrü addım-addım irəlilədirir, sürücü hər addımda sabit bir millisaniyə irəliləyir.
- Toxum təkrarlana bilir: eyni `ChaosCfg` toxumu eyni xəta ardıcıllığını yaradır, sayğaçlar və slot-səhifə dəyişiklikləri hər dəfə müqayisə oluna bilər.

## Fayl quruluşu

| Fayl                     | Məzmun                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modul eksportları; açıq interfeyslər paket kökündən daxil edilir.                               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` və təsadüfi axın.                     |
| `src/clock.rs`           | `MockClock` və millisaniyə başına nanosaniyə sabiti.                                            |
| `src/wake.rs`            | `MockWake`, iş parçacığı lokal oyanma qeydiyyatı və sürücü nömrəsi.                             |
| `src/signal.rs`          | `SignalState`, `MockSignal` və siqnal yivazı sərbəst siyahısı.                                |
| `src/topo.rs`            | `MockTopo` və sabit 12 prosesor düzülüşü.                                                       |
| `src/fs.rs`              | `MockFs` saf yaddaş katalog ağacı və `MockFile` əlaqəsi.                                        |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` və `MockUnboundSock`.                    |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, əməliyyat növbəsi və müxtəlif sinif async gözdəklər.              |
| `examples/mock_chaos.rs` | Tam nümunə: topologiya, sıfır kopyalama, ləğv, fayl, icarə buferi, səhifə təmizlənməsi və saat. |

## İstifadə və interfeys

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

Tam işlək nümunə üçün [examples/mock_chaos.rs](../../examples/mock_chaos.rs) səhifəsinə baxın.

## Interfeys

### Sürücü və platforma

`MockPlatform` `Platform`-ı təmin edir: `probe_topo` `MockTopo` qaytarır, `new_driver` sürücünü və oyanma əlaqəsini qaytarır; assosiativ tiplər `Topo`, `Wake` və `Driver` uyğun olaraq `MockTopo`, `MockWake` və `MockDriver`-dir.

`MockDriver` bütün test dövrünün vəziyyətini saxlayır və yalnız onu yaradan iş parçacığında istifadə oluna bilər.

- `new` / `with_chaos`: `DriverCfg` əsasından sakit sürücü yaradılır, ya da açıq xaos konfiqurasiyası ilə; ikisi də `Rc<Self>` və `MockWake` qaytarır.
- `tick`: müvəqqəti növbəni qoşulmamış siyahıya keçirir və bir addım irəlilədirir, bu addımda tamamlanan əməliyyat sayını qaytarır.
- `advance_clock` / `now_ns`: əl ilə irəlilətmək və ya simulyasiya vaxtını oxumaq.
- `chaos_stat`: sayğaç snapshot-nı almaq.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: qoşulmamış slot sayı, 4KB səhifə sayı, qat səviyyəsi və cəmi təmizlənmiş səhifə sayı.
- `tcp_pair` / `uds_pair`: qoşulmuş axın nöqtələri cütü yaratmaq.
- `set_direct_supported`: bufersiz açmanın qəbul edilib-edilməyini seçmək.
- `take_wake_cnt` / `take_wake_record`: lokal oyanma qeydlərini oxuyub sıfla; ikincisi sonuncu dəfə sahib iş parçacığında `wake_from_core` vasitəsilə qeydiyyatdan keçmiş mənbə çəkrini də qaytarır.
- `Clock` təmin olunur: `now_ns` simulyasiya saatına yönəldilir.
- `IoDriver` təmin olunur: `flush_submit` müvəqqəti növbəni köçürür, `submit_wait` bir addım irəlilədirir, `reclaim_idle` boş səhifələri dərhal təmizləyir, `local_wake` bu dövrə yönələn oyanma əlaqəsini qaytarır.
- Eyni zamanda `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` və `FsDriver` təmin olunur, fayl və soket tələbləri eyni qoşulmamış siyahıya düzülür.

### Xaos konfiqurasiyası və sayğaçlar

`ChaosCfg` xəta faillərini təsvir edir, faiz sahələri `with_*` üsulları ilə qurularkən 100-ə kəsilir.

- `seed`: təkrarlana bilən təsadüfi axının toxumu.
- `reorder_pct`: tamamlanmanın tərtibsizliyi faizi.
- `short_io_pct`: ötürmənin qısaltılması faizi.
- `short_max_len`: qısa ötürmə üçün maksimum bayt sayı.
- `enobufs_pct`: idarə olunan buferin ayrılması uğursuzluğu faizi.
- `zc_notif_delay_max`: sıfır kopyalama qeydinə qədər maksimum gecikmə atış sayı.
- `stale_cqe_pct`: gecikmiş tamamlanma buraxılması faizi.
- `reclaim_every_tick`: boş səhifələrin hər neçə atışda bir təmizləndiyini göstərir, sıfır deməlidir.
- `new`: sakit konfiqurasiya, xəta injeksiyası yoxdur; `Default` `new(0)`-a ekvivalentdir.
- `stress`: yüksək intensivlik konfiqurasiyası, tərtibsizlik 40%, qısa ötürmə 35%, qısa ötürmə limiti 64 bayt, tükənmə 15%, qeyd gecikməsi 3 atış, gecikmə 30%, hər 16 atışda təmizlənmə.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: müvafiq sahələri bənd-bənd əvəz edir.

`ChaosStat` sayğaçları saxlayır: `submit_cnt` təqdim sayı, `complete_cnt` tamamlanma sayı, `reorder_cnt` tərtibsizlik sayı, `short_io_cnt` qısa ötürmə sayı, `enobufs_cnt` tükənmə sayı (pool tükənməsi və injeksiya tükənməsi hər ikisi hesaba daxildir), `zc_more_cnt` `MORE` daşıyan birinci tamamlanma sayı, `zc_notif_cnt` qeyd tamamlanma sayı, `cancel_cnt` qoşulmamış gözdəklərin atılması sayı, `orphan_drop_cnt` azad edilmiş yetim slot sayı (tamamlanma zamanı azad edilmiş yetim slotlar və ləğv zamanı azad edilmiş qəbul olunmamış nöqtələr hər ikisi hesaba daxildir), `stale_cqe_injected_cnt` injeksiya olunmuş gecikmiş tamamlanma sayı, `stale_cqe_ignored_cnt` atılmış gecikmiş tamamlanma sayı, `reclaim_page_cnt` təmizlənmiş səhifə sayı.

`MOCK_ENOBUFS_MSG` injeksiya tükənməsi zamanı daşınan xəta mətnidir; `is_enobufs` xatanın həmin injeksiyaya aid olub-olmadığını yoxlayır, şərt `OutOfMemory` olması və mətnin `ENOBUFS` ehtiva etməsidir.

### Topologiya

`MockTopo` 2 qeyri-bərabər yaddaş müraciəti (NUMA) düyünü simulyasiya edir, hər düyündə 2 performans çəkiri və 2 enerji səmərəliliyi çəkiri var, hər performans çəkiri 2 hiperxreyd qardaş daşıyır, ümumi 12 loqik prosesor.

- `new` / `with_cpu_li` / `Default`: defolt düzülüşü qurmaq, ya da çağıran tərəf təqdim etdiyi prosesor siyahısına görə qurmaq.
- `reset_pin`: cari iş parçacığının çəkirə bağlanma qeydini təmizləmək.
- `Topology`: `probe` sabit düzülüşü qaytarır, `allowed_cpu_li` prosesor siyahısını verir, `pin_current` cari prosesoru qeydə alır, `pin_verify` qeydi yoxlayır.

### Oyanma

`MockWake` iş parçacığı üzərində oyanma əlaqəsidir, `RemoteWake` təmin edir.

- `wake` / `wake_from_core`: sahib iş parçacığında sayğacı artırır, `wake_from_core` elə mənbə çəkrini də qeydə alır; başqa iş parçacığında hər ikisi yalnız `Thread::unpark` çağırır, qeydiyyat cədvəlini dəyişdirmir.
- Sürücü ləğv edildikdən sonra gələn oyanma qeydiyyat məqamını yenidən qurmur, iş parçacığı lokal qeydiyyat cədvəli saxlanmır.
- `MockDriver::take_wake_record` sayğacı və son mənbə çəkrini oxuyub sıflayır; `take_wake_cnt` yalnız sayğacı qaytarır, eyni qeydi sıflayır.

### Saat

`MockClock` əməliyyat sistemi vaxtını oxumayan monoton saatdır.

- `new`: sıfır vaxtda dayanır.
- `now_ns` / `tick_cnt`: cari nanosaniyə sayı və icra olunan addım sayı.
- `advance` / `advance_ns`: vaxt aralığına və ya nanosaniyə sayına görə irəlilətmək, doymuş toplama.
- `step_tick`: verilmiş nanosaniyə sayı qədər irəlilətmək və addım sayını bir artırmaq.
- `Clock::now_ns`: daxili metodla eyni ad, eyni oxunuşa yönəldilir.

### Fayl sistemi

`MockFs` `FsDriver`-in arxasındakı saf yaddaş tədbiqetməsidir: kök qovluq `/`-dir, yollar `/` və `\` ilə bölünür və `.` ilə `..` həll edilir, hər açılmış fayla bir əlaqə uyğundur, qovluq siyahısı ad ilə sıralanır. `MockFile` nömrələnmiş əlaqədir, `Debug` təmin edir.

- Açarkən `direct`, `create`, `create_new` və `truncate` yoxlanılır; atası yol qovluq olmalıdır, təkrar yaradma `AlreadyExists` qaytarır.
- Oxuma-yazma açılış rejimi əsasən icazə yoxlanılır; əlavə yazma faylın sonuna düşür; yazma faylını sıfırla genişləndirir; `file_alloc` yalnız yer ayrır; `file_set_len` uzunluğu tənzimləyir.
- Qovluq əməliyyatları yaratma, rekursiv yaratma, fayl silmə, boş qovluq silmə, ad dəyişdirmə, qovluq sinxronizasiyası və siyahılandırmanı əhatə edir; kök qovluq silinməz və ad dəyişdirilə bilməz, ad dəyişdirmə qovluğu öz alt-ağacına köçürə bilməz.
- Yol qanuni UTF-8 olmadıqda, aralık ünvan fəzasını aşırdıqda, qovluq boş olmadıqda və s. hallar uyğun `io::ErrorKind`-a çevrilir.

`FsDriver`-in assosiativ tipi `File` `MockFile`-dir, üsullar: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, eləcə də `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-in `send_file_raw` üsulu simulyasiya faylindən verilmiş aralığı oxuyub axın nöqtəsinə yazır, əsl bayt sayını qaytarır.

### Bufer havuzu və soketlər

`MockBufPool` `NetDriver::buf_pool_new` ilə yaradılır, sabit sayda sıfırla təsbit olunmuş blokları saxlayır.

- `total_cap` / `buf_len` / `free_cnt`: ümumi blok sayı, blok başına bayt sayı və cari boş sayı.
- Blok alma uğursuzluğu `ENOBUFS` xətası verir, injeksiya tükənməsi də eyni xəta yoluna gedir.
- `MockManagedBuf` icarəyə verilən blokdur: `as_slice` təsbit olunmuş prefiksi verir, `cap` tam blok tutumunu verir, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` və `SetLen` təmin edir; ləğv zamanı bloku havuza qaytarır.

`MockSock` sürücüdə qeydiyyatdan keçmiş soket əlaqəsidir. `MockUnboundSock` sürücünün açdığı, lakin hələ hadis dövrünə verilməmiş əlaqədir; `sock_adopt` sürücünü və sahib iş parçacığını yoxlayır, xarici əlaqələr `Unsupported` xətası verir; qəbul edilmiş, lakin qəbul olunmamış əlaqələr sahib iş parçacığı ləğv ediləndə qeydiyyatdan keçir, sürücü növbəti addımda nöqtəni azad edir.

`NetDriver` üsulları: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` və `sock_close`; standart kitabxana soketlərindən devralma üsullarının ikisi `Unsupported` qaytarır.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`-i əhatə edir; `tcp_connect_with` əvvəlcə qoşulur, sonra buferi göndərir.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` və `udp_send_gso`-ni, eləcə də bloksuz `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` və `try_send_gso`-ni əhatə edir. Defolt bölünmüş yüklənmə yükü 1472 baytdır, dataqram müvəqqəti portları 50000-dən təyinat olunur.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown`-i əhatə edir; yol qəbul cədvəli eyni yolun yalnız bir dəfə bağlanacağını təmin edir, lokal ünvan müəyyən edilməmiş ünvan ilə ifadə olunur.

### Genişləndirilmiş xaotik simulyasiya

- `ExtChaosCfg` və `ExtChaosStat`: müvafiq olaraq kataloq dinləmə taşması (`watch_overflow_pct`), qarışıq ardıcıllıq (`watch_reorder_pct`), bayt qülfü toqquşması (`lock_conflict_pct`), UDS əmranı kotlası limiti (`handle_quota_cap`) və idarəetmə mesajının kəsilməsi (`cmsg_trunc_pct`) enjeksiyası.
- Konttrakt örtüyü: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, sərt keçid, yumşaq keçid, diapazon qülfü, tarixçə damğası və vektor oxuma-yazma), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` və `TtyDriver` — hamısı tək nüvəli, sistem çağırışsız qalır və Miri sərt yoxlamalarına uyğunlaşdırılır.
