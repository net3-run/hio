[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Το καθοριστικό χαοτικό back-end του hio, παρέχει αναπαραγώσιμη ενέσιμη αποτυχία, σύστημα αρχείων και δικτυακό επίπεδο εξ ολοκλήρου σε μνήμη, καθώς και χειροκίνητα προωθούμενο ρολόι για μονοπύρηνο βρόχο γεγονότων. Τοποθετεί την υποβολή, ολοκλήρωση, ακύρωση και ανακύκλωση των εργασιών τύπου ολοκλήρωσης στον ίδιο δοκιμαστικό βρόχο, ώστε οι δρόμοι μη-αντιγραφής, ενοικίασης buffer και ανακύκλωσης σελίδων να επαληθεύονται επανειλημμένα χωρίς πραγματικό kernel.

## Βασικά χαρακτηριστικά

- Ενέσιμη αποτυχία μονοπύρηνου: Όλες οι ενέργειες αναγράφονται στην ουρά του οδηγού του ίδιου νήματος, εισάγοντας αταξία ολοκλήρωσης, σύντομες μεταφορές, εξάντλωση διαχειριζόμενων buffer και καθυστερημένες ολοκληρώσεις κατά σπόρο.
- Σελιδοποιημένος πίνακας θέσεων: Το `PagedSlab` φιλοξενεί 64 θέσεις σε-μεταφορά σε σελίδες 4KB, οι εντελώς κενές σελίδες απελευθερώνονται με βάση το επίπεδο εκθετικού κινούμενου μέσου όρου κατά την περιοδική ή χειροκίνητη ανακύκλωση· η ανακύκλωση ανυψώνει το `gen_floor`, οι καθυστερημένες ολοκληρώσεις δεν πλήττουν ξαναχρησιμοποιημένες θέσεις.
- Διφασική μη-αντιγραφή: Το `tcp_send_zc` πρώτα λαμβάνει ολοκλήρωση με `MORE`, το buffer κρατάται ακόμα από το kernel, στη συνέχεια το `NOTIF` αφυπνίζει την εργασία και επιστρέφει το ίδιο τμήμα· όταν η εργασία απορρίπτεται, το σήμα `ManuallyDrop` αφήνει την ιδιοκτησία στη θέση, η άφιξη της ενημέρωσης τότε το απελευθερώνει.
- Back-end εξ ολοκλήρου σε μνήμη: Το `MockFs` αποθηκεύει το δέντρο καταλόγων και το περιεχόμενο αρχείων, το `MockNet` συνδέει τελείωματα ροής με δακτύλια bytes, τα datagrams υποστηρίζουν μαζική αποστολή/λήψη, εκφόρτωση διαμερισμάτων (segmentation offload) και bits ECN.
- Είσοδος σήματος σε επίπεδο μνήμης: το `SignalState` διατηρεί ακρόβιωση `MockSignal` μέσω ελεύθερης λίστας θέσεων, ενώ τα `inject_signal` και `inject_signal_err` επικλειδώνουν παραδόσεις και βλάβες βάσει χάρτη σήματος· μεταξύ συνεχών `await` δεν χάνονται γεγονότα, χωρίς συστηματικές κλήσεις ούτε ατομικές εντολές.
- Χειροκίνητο ρολόι: Το `MockClock` δεν διαβάζει τον χρόνο του λειτουργικού, προωθείται από τον βρόχο δοκιμών βήμα-βήμα, κάθε βήμα προχωρά σταθερά ένα millisecond.
- Αναπαραγωγή κατά σπόρο: Ο ίδιος σπόρος `ChaosCfg` παράγει την ίδια σειρά αποτυχιών, οι μετρητές και οι αλλαγές σελίδας-θέσεων συγκρίνονται βήμα-βήμα.

## Διάταξη αρχείων

| Αρχείο                   | Περιεχόμενο                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Εξαγωγές μονάδων, τα δημόσια interfaces εισάγονται όλα από τη ρίζα του πακέτου.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` και ροή τυχαίων.                                |
| `src/clock.rs`           | `MockClock` και σταθερά nanoseconds ανά millisecond.                                                      |
| `src/wake.rs`            | `MockWake`, καταχώριση αφύπνισης νήματος-τοπικού και αριθμός οδηγού.                                      |
| `src/signal.rs`          | `SignalState`, `MockSignal` και ελεύθερη λίστα θέσεων σήματος.                                |
| `src/topo.rs`            | `MockTopo` και σταθερή διάταξη 12 επεξεργαστών.                                                           |
| `src/fs.rs`              | `MockFs` δέντρο καταλόγων σε μνήμη και handle `MockFile`.                                                 |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` και `MockUnboundSock`.                             |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ουρές εργασιών και διάφορα ασύγχρονα jobs.                                  |
| `examples/mock_chaos.rs` | Πλήρης demo: topology, μη-αντιγραφή, ακύρωση, αρχεία, ενοικιαζόμενα buffer, ανακύκλωση σελίδων και ρολόι. |

## Χρήση και interfaces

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

Πλήρες εκτελέσιμο demo στο [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfaces

### Οδηγός και πλατφόρμα

Το `MockPlatform` υλοποιεί το `Platform`: το `probe_topo` επιστρέφει `MockTopo`, το `new_driver` επιστρέφει οδηγό και handle αφύπνισης· οι σχετιζόμενοι τύποι `Topo`, `Wake` και `Driver` είναι το `MockTopo`, `MockWake` και `MockDriver` αντίστοιχα.

Το `MockDriver` κατέχει την κατάσταση του ολόκληρου δοκιμαστικού βρόχου και μπορεί να χρησιμοποιηθεί μόνο στο νήμα που το δημιούργησε.

- `new` / `with_chaos`: Δημιουργία ήρεμου οδηγού μέσω `DriverCfg`, ή με ρεξισκό χαοτικό setup· και τα δύο επιστρέφουν `Rc<Self>` και `MockWake`.
- `tick`: Μετακίνηση της προσωρινής ουράς στον κατάλογο σε-μεταφορά και προώθηση ενός βήματος, επιστρέφει τον αριθμό ολοκληρωμένων εργασιών στο βήμα.
- `advance_clock` / `now_ns`: Χειροκίνητη προώθηση ή ανάγνωση προσομοιωμένου χρόνου.
- `chaos_stat`: Ανάκτηση snapshot μετρητών.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Αριθμός ενεργών θέσεων σε-μεταφορά, σελίδων 4KB, σημείο εκκίνησης γενιάς και συνολικά ανακυκλωμένες σελίδες.
- `tcp_pair` / `uds_pair`: Δημιουργία ζεύγους συνδεδεμένων τελιωμάτων ροής.
- `set_direct_supported`: Επιλογή κατάληψης άνοιγματος χωρίς buffer.
- `take_wake_cnt` / `take_wake_record`: Ανάγνωση και μηδενισμός τοπικής καταχώρισης αφύπνισης· το δεύτερο επιστρέφει επίσης τον τελευταίο πυρήνα προέλευσης που καταχωρίστηκε μέσω `wake_from_core` στο νήμα-κατοχή.
- Υλοποίηση `Clock`: το `now_ns` προβάλλεται στο προσομοιωμένο ρολόι.
- Υλοποίηση `IoDriver`: το `flush_submit` μετακινεί την προσωρινή ουρά, το `submit_wait` προωθεί ένα βήμα, το `reclaim_idle` ανακυκλώνει αμέσως ελεύθερες σελίδες, το `local_wake` επιστρέφει handle αφύπνισης που δείχνει στον τρέχοντα βρόχο.
- Υλοποιεί επίσης `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` και `FsDriver`, τοποθετώντας αιτήματα αρχείων και socket στην ίδια ουρά σε-μεταφορά.

### Χαοτική διαμόρφωση και μετρητές

Το `ChaosCfg` περιγράφει τα ποσοστά αποτυχίας, τα πεδία ποσοστών κλώνονται στα 100 κατά τη ρύθμιση μέσω μεθόδων `with_*`.

- `seed`: Σπόρος αναπαραγώσιμης ροής τυχαίων.
- `reorder_pct`: Ποσοστό αταξίας ολοκλήρωσης.
- `short_io_pct`: Ποσοστό διακοπής μεταφοράς.
- `short_max_len`: Μέγιστο πλήθος bytes σύντομης μεταφοράς.
- `enobufs_pct`: Ποσοστό αποτυχίας 할당έυσης διαχειριζόμενου buffer.
- `zc_notif_delay_max`: Μέγιστος αριθμός ticks καθυστέρησης πριν από μη-αντιγραφική ενημέρωση.
- `stale_cqe_pct`: Ποσοστό εγκατάλειψης καθυστερημένης ολοκλήρωσης.
- `reclaim_every_tick`: Κάθε πόσα ticks ανακυκλώνεται μια ελεύθερη σελίδα, μηδέν σημαίνει απενεργοποίηση.
- `new`: Ήρεμη διαμόρφωση, χωρίς ενέσιμη αποτυχία· το `Default` ισοδυναμεί με `new(0)`.
- `stress`: Έντονη διαμόρφωση, αταξία 40%, σύντομες μεταφορές 35%, όριο σύντομης μεταφοράς 64 bytes, εξάντλωση 15%, καθυστέρηση ενημέρωσης 3 ticks, καθυστερημένες 30%, ανακύκλωση κάθε 16 ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Μεμονωμένη υπέρβαση του αντίστοιχου πεδίου.

Το `ChaosStat` διατηρεί μετρητές: `submit_cnt` αριθμός υποβολών, `complete_cnt` αριθμός ολοκληρώσεων, `reorder_cnt` αριθμός αταξιών, `short_io_cnt` αριθμός σύντομων μεταφορών, `enobufs_cnt` αριθμός εξαντλήσεων (συμπεριλαμβάνει και εξάντληση pool και ενέσιμη εξάντλωση), `zc_more_cnt` αριθμός πρώτων ολοκληρώσεων με `MORE`, `zc_notif_cnt` αριθμός ολοκληρώσεων ενημέρωσης, `cancel_cnt` αριθμός απορριφθεισών σε-μεταφορά εργασιών, `orphan_drop_cnt` αριθμός απελευθερωμένων ορφανών θέσεων (συμπεριλαμβάνει απελευθερωμένες ορφανές θέσεις κατά την ολοκλήρωση και απελευθερωμένα ανεκμισθωμένα τελείωματα κατά την αφομοίωση), `stale_cqe_injected_cnt` αριθμός ενεχυρωμένων καθυστερημένων ολοκληρώσεων, `stale_cqe_ignored_cnt` αριθμός απορριφθεισών καθυστερημένων ολοκληρώσεων, `reclaim_page_cnt` αριθμός ανακυκλωμένων σελίδων.

Το `MOCK_ENOBUFS_MSG` είναι το μήνυμα σφάλματος που συνοδεύει την ενέσιμη εξάντλωση· το `is_enobufs` ελέγχει αν το σφάλμα είναι συγκεκριμένα αυτή η ενέσιμη, με προϋπόθεση `OutOfMemory` και μήνυμα που περιέχει `ENOBUFS`.

### Topology

Το `MockTopo` προσομοιώνει 2 κόμβους NUMA, κάθε κόμβος έχει 2 πυρήνες απόδοσης και 2 πυρήνες ενεργειακής απόδοσης, κάθε πυρήνας απόδοσης έχει 2 αδελφούς υπερνήματα, συνολικά 12 λογικοί επεξεργαστές.

- `new` / `with_cpu_li` / `Default`: Δημιουργία προεπιλεγμένης διάταξης, ή δημιουργία κατά λίστα επεξεργαστών που δίνεται από τον καλούμενο.
- `reset_pin`: Καθαρισμός καταχώρισης pin του τρέχοντος νήματος.
- `Topology`: Το `probe` επιστρέφει σταθερή διάταξη, το `allowed_cpu_li` δίνει λίστα επεξεργαστών, το `pin_current` καταγράφει τρέχοντα επεξεργαστή, το `pin_verify` επιβεβαιώνει καταχώριση.

### Αφύπνιση

Το `MockWake` είναι handle δια-νηματικής αφύπνισης, υλοποιεί `RemoteWake`.

- `wake` / `wake_from_core`: Στο νήμα-κατοχή αυξάνει μετρητή, το `wake_from_core` καταγράφει επίσης πυρήνα προέλευσης· σε άλλο νήμα και τα δύο καλούν απλώς `Thread::unpark`, χωρίς αλλαγή στον πίνακα καταχώρισης.
- Αφύπνιση που φθάνει μετά από αποδόμηση οδηγού δεν επαναδημιουργεί καταχώριση, ο τοπικός πίνακας καταχώρισης δεν παραμένει.
- Το `MockDriver::take_wake_record` διαβάζει και μηδενίζει μετρητή και τελευταίο πυρήνα προέλευσης· το `take_wake_cnt` επιστρέφει μόνο τον μετρητή, επίσης μηδενίζοντας την καταχώριση.

### Ρολόι

Το `MockClock` είναι μονότονο ρολόι που δεν διαβάζει χρόνο λειτουργικού.

- `new`: Έναυσμα στο μηδέν.
- `now_ns` / `tick_cnt`: Τρέχοντες nanoseconds και εκτελεσθέντα βήματα.
- `advance` / `advance_ns`: Προώθηση κατά χρονικό διάστημα ή αριθμό nanoseconds, κορεσμένη πρόσθεση.
- `step_tick`: Προώθηση κατά δοσμένο αριθμό nanoseconds και αύξηση βημάτων κατά ένα.
- `Clock::now_ns`: Ίσο όνομα με εγγενή μέθοδο, προβάλλεται στην ίδια ανάγνωση.

### Σύστημα αρχείων

Το `MockFs` είναι υλοποίηση εξ ολοκλήρου σε μνήμη πίσω από `FsDriver`: ρίζα στο `/`, μονοπάτια κόβονται κατά `/` και `\` και αφομοιώνονται `.` και `..`, κάθε ανοιχτό αρχείο αντιστοιχεί σε handle, ενοποίηση καταλόγου κατά όνομα. Το `MockFile` είναι handle με αριθμό, υλοποιεί `Debug`.

- Κατά το άνοιγμα ελέγχονται `direct`, `create`, `create_new` και `truncate`· η γονική μονοπάτι πρέπει να είναι κατάλογος, επαναλαμβανόμενη δημιουργία επιστρέφει `AlreadyExists`.
- Διαβάζοντας-γράφοντας ελέγχεται κατά τη ρυθμισμένη λειτουργία ανοίγματος· πρόσθετη εγγραφή γίνεται στο τέλος αρχείου· εγγραφή εκτείνει αρχείο με μηδενικά· `file_alloc` κρατά μόνο χωρητικότητα· `file_set_len` ρυθμίζει μήκος.
- Οι κατάλογοι καλύπτουν δημιουργία, αναкурсική δημιουργία, διαγραφή αρχείου, διαγραφή κενού καταλόγου, μετονομασία, συγχρονισμό καταλόγου και ενοποίηση· η ρίζα δεν μπορεί να διαγραφεί ή να μετονομαστεί, η μετονομασία δεν επιτρέπει μετακίνηση καταλόγου στο υποδέντρο του.
- Μονοπάτι μη-εγκυρούμενο UTF-8, υπέρβαση εύρους address space, μη-κενός κατάλογος κ.λπ. μαπώνονται στο αντίστοιχο `io::ErrorKind`.

Οι σχετιζόμενοι τύποι `File` του `FsDriver` είναι `MockFile`, οι μέθοδοι περιλαμβάνουν `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, καθώς και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Το `SendFileDriver` `send_file_raw` διαβάζει συγκεκριμένο εύρος από προσομοιωμένο αρχείο και γράφει σε τελειωματικό ροής, επιστρέφοντας πραγματικό πλήθος bytes.

### Pool buffer και socket

Το `MockBufPool` δημιουργείται από `NetDriver::buf_pool_new`, αποθηκεύει σταθερό αριθμό μηδενικών τμημάτων.

- `total_cap` / `buf_len` / `free_cnt`: Συνολικό πλήθος τμημάτων, bytes ανά τμήμα και τρέχοντες ελεύθεροι.
- Αποτυχία λήψης τμήματος αναφέρει `ENOBUFS`, η ενέσιμη εξάντλωση καταλήγει στο ίδιο σφάλμα.
- Το `MockManagedBuf` είναι εκμισθωμένο τμήμα: το `as_slice` δίνει πρωταρχικό prefix, το `cap` δίνει πλήρη χωρητικότητα τμήματος, υλοποιεί `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` και `SetLen`· κατά την αφομοίωση επιστρέφει το τμήμα στο pool.

Το `MockSock` είναι handle socket καταχωρημένο στον οδηγό. Το `MockUnboundSock` είναι handle που ο οδηγός άνοιξε αλλά δεν έχει δοθεί στον βρόχο γεγονότων· το `sock_adopt` επιβεβαιώνει οδηγό και νήμα-κατοχή, ξένα handle αναφέρουν `Unsupported`· αποδεκτά αλλά ανεκμισθωμένα handle καταχωρούνται κατά αφομοίωση στο νήμα-κατοχή, ο οδηγός απελευθερώνει το τελειαμα στο επόμενο βήμα.

Οι μέθοδοι του `NetDriver` είναι `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` και `sock_close`, οι δύο μέθοδοι λήψης από standard library socket επιστρέφουν `Unsupported`.

Το `TcpDriver` καλύπτει `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`· το `tcp_connect_with` πρώτα συνδέει και στη συνέχεια στέλνει buffer.

Το `UdpDriver` καλύπτει `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` και `udp_send_gso`, επιπλέον non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` και `try_send_gso`. Προεπιλεγμένο διαμερίσματος payload είναι 1472 bytes, ephemeral port datagram ξεκινά από 50000.

Το `UdsDriver` καλύπτει `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`· πίνακα λίστας listening διασφαλίζει ότι το ίδιο μονοπάτι δεσμεύεται μόνο μια φορά, τοπικές διεύθυνσεις αναπαρίστανται με μη-καθορισμένη διεύθυνση.

### Έκτατη προσομοίωση χάους

- `ExtChaosCfg` και `ExtChaosStat`: εισάγουν ξεχωριστά υπέρχειμα ακρόβιωσης καταλόγου (`watch_overflow_pct`), αταξία (`watch_reorder_pct`), σύγκρουση byte lock (`lock_conflict_pct`), όριο ποσότητας handles UDS (`handle_quota_cap`) και αποκοπή ελεγκτικών μηνυμάτων (`cmsg_trunc_pct`).
- Κάλυψη συμβολαίων: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, σκληροί σύνδεσμοι, μαλακοί σύνδεσμοι, κλειδώματα εύρους, χρονόσημοι και διανυσματικές αναγνώσεις/εγγραφές), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` και `TtyDriver`· όλα σε single-core χωρίς συστηματικές κλήσεις και συμβατά με αυστηρούς ελέγχους Miri.
