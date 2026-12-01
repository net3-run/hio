[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio യുടെ നിർണ്ണായക ചോസ് ബാക്കൻഡ്; ഫിംഗിൾ ഇവൻ്റ് ലുപ്പിന് പ്രതിവർത്തനക്ഷമമായ തെറ്റ് ഇൻജെക്ഷൻ, പ്യൂർ മെമ്മറി ഫയൽ സിസ്റ്റവും നെറ്റ്വോർക്കും, കൂടാതെ മാനുവൽ പ്രൊഗ്രസ് ക്ലോക് നൽകുന്നു. ഇത് കംപ്ലീഷൻ-ബേസ്ഡ് ഓപറേഷനുകൾറെ സബ്മിറ്റ്, കംപ്ലീറ്റ്, കാൻസൽ, റികോവറി എന്നിവ ഒരേ ടെസ്റ്റിംഗ് ലുപ്പിൽ സമർപ്പിക്കുന്നു, പൂറോ കോപ്പി, ബഫർ ലീസ്, പേജ് റികോവറി തുടങ്ങിയ പാത്തുകൾ റയൽ കൺമിയലിന് ഇല്ലാതെ ആവർത്തന പരിശോധന ചെയ്യാൻ സാധ്യമാക്കുന്നു.

## കോർ ഫീച്ചറുകൾ

- ഫിംഗിൾ ഫെയിൽഓവർ ഇൻജെക്ഷൻ: എല്ലാ ഓപറേഷനുകളും ഒരേ ത്രെഡിലെ ഡ്രൈവറിൽ ക്യൂവ് ചെയ്യുന്നു, സീഡ പ്രകാരം റീഓർഡർഡ് കംപ്ലീഷൻ, ഷോർട്ട് ട്രാൻസ്മിഷൻ, മാനേജഡ് ബഫർ എക്സോസ്റ്റൻ, റെടാർഡഡ് കംപ്ലീഷൻ എന്നിവ ഇൻജെക്റ്റു ചെയ്യുന്നു.
- പേജഡ് സ്ലോട്ട് ടേബിൾ: `PagedSlab` 4KB പേജിൽ 64 ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകൾ കരുത്തുന്നു, പൂർണ്ണമായും ശൂന്യമായ പേജുകൾ എക്സ്പോണൻഷ്യൽ മൂവിംഗ് ആവറേജ് വാട്ടർമാർക്ക് പ്രകാരം പെരിവഡിക് റികോവറി അല്ലെങ്കിൽ മാനുവൽ റികോവറി സമയത്ത് പുറംകാഴ്ച ചെയ്യുന്നു; റികോവറി `gen_floor` ഉയർത്തുന്നു, റെടാർഡഡ് കംപ്ലീഷൻ റീയൂസ്ഡ് സ്ലോട്ടിനെ ഹിറ്റ് ചെയ്യില്ല.
- ടൂ-ഫേസ് പൂറോ കോപ്പി: `tcp_send_zc` ആദ്യം `MORE` വഹിച്ച കംപ്ലീഷൻ ലഭിക്കുന്നു, ബഫർ ഇപ്പോഴും കൺമീൽ ഉൾപ്പെടുത്തിയിരിക്കുന്നു, തുടർന്ന് `NOTIF` ടാസ്ക് വേക്കപ്പ് ചെയ്ത് അതേ ബ്ലോക്ക് തിരികെ നൽകുന്നു; ടാസ്ക് ഡ്രോപ്പ് ചെയ്്യപ്പെടുമ്പോൾ, `ManuallyDrop` ടോക്കൺ ഉടമസ്തവം സ്ലോട്ടിൽ നിലനിർത്തുന്നു, നോട്ടിഫിക്കേഷൻ എത്തുമ്പോൾ മാത്രം റിലീസ് ചെയ്യുന്നു.
- പൂർണ്ണ മെമ്മറി ബാക്കൻഡ്: `MockFs` ഡയറക്ടറി ട്രിയും ഫയൽ കണ്ടൻ്റും സംരക്ഷിക്കുന്നു, `MockNet` ബൈറ്റ് റിംഗ് ഉപയോഗിച്ച് സ്റ്റ്രീം എൻഡ്പോയിന്റുകൾ കണക്റ്റ് ചെയ്യുന്നു, ഡാറ്റാഗ്രാം ബാച്ച് റിസീവ്/സെൻഡ്, സെഗ്മെൻ്റ് ഓഫ്ലോഡ്, എക്സ്പ്ലിസിറ്റ് കൺഗസ്റ്റൻ നോട്ടിഫിക്കേഷൻ ബിറ്റ് എന്നിവ പിന്തുണയ്ക്കുന്നു.
- മെമ്മറി-സ്റ്റേറ്റ് സിഗ്നൽ ഇൻജക്ഷൻ: `SignalState` സോട്ട് ഫ്രീ ലിസ്റ്റ് ഉപയോഗിച്ച് `MockSignal` നിരീക്ഷണം നിലനിർത്തുന്നു; `inject_signal` ഉം `inject_signal_err`-ഉം സിഗ്നൽ ബിറ്റ്മേപ്പ് പ്രകാരം ലാച്ച് ഡെലിവറിയും ഫോൾട്ടും നടത്തുന്നു; തുടർച്ചയായ `await`-കൾക്കിടയിൽ ഇവന്റുകൾ നഷ്ടപ്പെടുന്നില്ല; സിസ്റ്റം കോളുകളും ആറ്റോമിക് ഇൻസ്റ്റർക്ഷനുകളും ആവശ്യമില്ല.
- മാനുവൽ ക്ലോക്ക്: `MockClock` ഓപ്പറേറ്റിംഗ് സിസ്റ്റം സമയം വായിക്കുന്നില്ല, ടെസ്റ്റിംഗ് ലുപ്പ് സ്പെഷ് പ്രകാരം പ്രൊഗ്രസ് ചെയ്യുന്നു, ഡ്രൈവർ ഓരോ സ്പെഷിലെ ഫിക്സ്ഡ് ഒരു മില്ലിസെക്കൻഡ് മുന്നോട്ട് പോകുന്നു.
- സീഡ് പ്രതിവർത്തനക്ഷമ: ഒരേ `ChaosCfg` സീഡ് ഒരേ ഫെയിൽഓവർ സീക്വൻസ് സൃഷ്ടിക്കുന്നു, കൗണ്ടറുകളും സ്ലോട്ട് പേജ് മാറ്റങ്ങളും ഓരോ തവണയും താരതമ്യം ചെയ്യാം.

## ഫയൽ ലേഔട്ട്

| ഫയൽ                      | കണ്ടൻ്റ്                                                                                     |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | മോഡ്യൂൾ എക്സ്പോർട്ടുകൾ, പബ്ലിക് ഇന്റർഫേസ് എല്ലാം പാക്ക് റൂട്ടിൽ നിന്ന് ഇംപോർട്ട് ചെയ്യുന്നു. |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ഉം റാൻഡം സ്ട്രീമും.                |
| `src/clock.rs`           | `MockClock` ഉം ഓരോ മില്ലിസെക്കൻഡിനും നാനോസെക്കൻഡ് കോൺസ്റ്റന്റും.                             |
| `src/wake.rs`            | `MockWake`, ത്രെഡ് ലോക്കൽ വേക്കിംഗ് റജിസ്ട്രേഷനും ഡ്രൈവർ നമ്പറും.                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` എന്നിവയും സിഗ്നൽ സോട്ട് ഫ്രീ ലിസ്റ്റും.                                |
| `src/topo.rs`            | `MockTopo` ഉം ഫിക്സ്ഡ് 12 പ്രൊസസർ ലേഔട്ടും.                                                  |
| `src/fs.rs`              | `MockFs` പൂർണ്ണ മെമ്മറി ഡയറക്ടറി ട്രിയും `MockFile` ഹാൻഡിലും.                                |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ഉം `MockUnboundSock` ഉം.              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, ഓപറേഷൻ ക്യൂവും വിവിധ അസിൻക്രണസ് ടാസ്ക്കുകളും.                  |
| `examples/mock_chaos.rs` | പൂർണ്ണ ഡെമോ: ടോപോളജി, പൂർണ്ണ കോപ്പി, കാൻസൽ, ഫയൽ, ലീസ്ഡ് ബഫർ, പേജ് റികോവറി, ക്ലോക്ക്.         |

## ഉപയോഗവും ഇന്റർഫേസും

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

പൂർണ്ണമായ റൺണബിൾ ഡെമോ [examples/mock_chaos.rs](../../examples/mock_chaos.rs) കാണുക.

## ഇന്റർഫേസ്

### ഡ്രൈവറും പ്ലാറ്റ്ഫോമും

`MockPlatform` `Platform` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു: `probe_topo` `MockTopo` തിരികെ നൽകുന്നു, `new_driver` ഡ്രൈവറും വേക്കിംഗ് ഹാൻഡിലും തിരികെ നൽകുന്നു; അസോഷിയേറ്റഡ് ടൈപ്പുകൾ `Topo`, `Wake`, `Driver` യഥാക്രമം `MockTopo`, `MockWake`, `MockDriver` ആണ്.

`MockDriver` പൂർണ്ണ ടെസ്റ്റിംഗ് ലുപ്പിന്റെ സാറ്റസ് പിടിച്ചിരിക്കുന്നു, അത് സൃഷ്ടിച്ച ത്രെഡിൽ മാത്രമേ ഉപയോഗിക്കൂ.

- `new` / `with_chaos`: `DriverCfg` പ്രകാരം ശാന്തമായ ഡ്രൈവർ സൃഷ്ടിക്കുക, അല്ലെങ്കിൽ എക്സ്പ്ലിസിറ്റ് ചോസ് കോൺഫിഗ് ഉപയോഗിച്ച്; രണ്ടും `Rc<Self>` ഉം `MockWake` ഉം തിരികെ നൽകുന്നു.
- `tick`: സ്റ്റേജഡ് ക്യൂ ഇൻ-ഫ്ലൈറ്റ് ലിസ്റ്റിലേക്ക് മാറ്റി ഒരു ഫിസിക്സ് ചെയ്യുന്നു, ഈ സ്പെഷിലെ കംപ്ലീറ്റ് ചെയ്ത ഓപറേഷൻ അളവ് തിരികെ നൽകുന്നു.
- `advance_clock` / `now_ns`: മാനുവൽ പ്രൊഗ്രസ് അല്ലെങ്കിൽ സിമുലേറ്റഡ് സമയം വായിക്കുക.
- `chaos_stat`: കൗണ്ടർ സ്നാപ്പ്ഷോട്ട് റീട്രീവ് ചെയ്യുക.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ട് എണ്ണം, 4KB പേജ് എണ്ണം, ജനറേഷൻ ഫ്ലോർ, കണിക്കുലേറ്റീവ് റികോവർഡ് പേജ് എണ്ണം.
- `tcp_pair` / `uds_pair`: ഒരു കണക്റ്റഡ് സ്റ്റ്രീം എൻഡ്പോയിന്റ് പെയർ ജനറേറ്റ് ചെയ്യുക.
- `set_direct_supported`: ബഫർലെസ് ഓപ്പൻ ഏകേളാൻ ഏറ്റുകൾ.
- `take_wake_cnt` / `take_wake_record`: ലോക്കൽ വേക്കിംഗ് റെക്കോർഡ് വായിച്ച് സിരോ ചെയ്യുക; തുടർനടപ്പ് ഓണർ ത്രെഡിൽ `wake_from_core` വഴി റജിസ്റ്റർ ചെയ്ത അവസാന സോഴ്സ് കോർ തിരികെ നൽകുന്നു.
- `Clock` ഇംപ്ലിമെൻ്റ്: `now_ns` സിമുലേറ്റഡ് ക്ലോക്കിലേക്ക് ഫോർവേഡ് ചെയ്യുന്നു.
- `IoDriver` ഇംപ്ലിമെൻ്റ്: `flush_submit` സ്റ്റേജഡ് ക്യൂ മാറ്റുന്നു, `submit_wait` ഒരു ഫിസിക്സ് ചെയ്യുന്നു, `reclaim_idle` ഐഡിൾ പേജുകൾ ഉടൻ റികോവർ ചെയ്യുന്നു, `local_wake` ഈ ലുപ്പിലേക്ക് ചൂണ്ടുന്ന വേക്കിംഗ് ഹാൻഡിൾ തിരികെ നൽകുന്നു.
- ഒരേസമയം `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, `FsDriver` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു, ഫയലുകളും സോക്കറ്റുകളും ഒരേ ഇൻ-ഫ്ലൈറ്റ് ലിസ്റ്റിൽ ക്യൂവ് ചെയ്യുന്നു.

### ചോസ് കോൺഫിഗും കൗണ്ടറുകളും

`ChaosCfg` ഫെയിൽഓർ റേറ്റുകൾ വിവരിക്കുന്നു, പർസെൻ്റേജ് ഫീൽഡുകൾ `with_*` മെത്തോഡുകൾ വഴി സെറ്റ് ചെയ്യുമ്പോൾ 100-ൽ ക്ലാമ്പ് ചെയ്യുന്നു.

- `seed`: പ്രതിവർത്തനക്ഷമ റാൻഡം സ്ട്രീത്തിന്റെ സീഡ്.
- `reorder_pct`: കംപ്ലീഷൻ റീഓർഡറിംഗിന്റെ പർസെൻ്റേജ്.
- `short_io_pct`: ട്രാൻസ്മിഷൻ ട്രങ്കേറ്റ് ചെയ്യപ്പെടുന്ന പർസെൻ്റേജ്.
- `short_max_len`: ഷോർട്ട് ട്രാൻസ്മിഷന്റെ മാക്സIMUM ബൈറ്റ് എണ്ണം.
- `enobufs_pct`: മാനേജഡ് ബഫർ അലോകേഷൻ ഫേൽ ചെയ്യുന്ന പർസെൻ്റേജ്.
- `zc_notif_delay_max`: പൂർണ്ണ കോപ്പി നോട്ടിഫിക്കേഷൻ മുൻ്റെ മാക്സIMUM ഡെലേ ടിക്കുകൾ.
- `stale_cqe_pct`: റെടാർഡഡ് കംപ്ലീഷൻ ഇടംവിടുന്ന പർസെൻ്റേജ്.
- `reclaim_every_tick`: ഏത് ടിക്കുകൾ കഴിഞ്ഞ് ഐഡിൾ പേജുകൾ റികോവർ ചെയ്യണം, സിരോ അർത്ഥം ഓഫ്.
- `new`: ശാന്ത കോൺഫിഗ്, ഫെയിൽഓർ ഇൻജെക്ട് ചെയ്യുന്നില്ല; `Default` `new(0)`-ന് തുല്യം.
- `stress`: ഉയർന്ന ഇന്റൻസിറ്റി കോൺഫിഗ്, റീഓർഡർ 40%, ഷോർട്ട് ട്രാൻസ്മിഷൻ 35%, ഷോർട്ട് ട്രാൻസ്മിഷൻ ലിമിറ്റ് 64 ബൈറ്റ്, എക്സോസ്റ്റൻ 15%, നോട്ടിഫിക്കേഷൻ ഡെലേ 3 ടിക്കുകൾ, റെടാർഡഡ് 30%, ഓരോ 16 ടിക്കുകളിലും റികോവർ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ഓരോ ഫീൽഡുകളും ഓവർറൈഡ് ചെയ്യുക.

`ChaosStat` കൗണ്ടറുകൾ സംരക്ഷിക്കുന്നു: `submit_cnt` സബ്മിറ്റ് എണ്ണം, `complete_cnt` കംപ്ലീറ്റ് എണ്ണം, `reorder_cnt` റീഓർഡർ എണ്ണം, `short_io_cnt` ഷോർട്ട് ട്രാൻസ്മിഷൻ എണ്ണം, `enobufs_cnt` എക്സോസ്റ്റൻ എണ്ണം (പൂൾ എക്സോസ്റ്റൻ, ഇൻജെക്റ്റഡ് എക്സോസ്റ്റൻ രണ്ടും ഉൾപ്പെടുന്നു), `zc_more_cnt` `MORE` വഹിച്ച ആദ്യ കംപ്ലീഷൻ എണ്ണം, `zc_notif_cnt` നോട്ടിഫിക്കേഷൻ കംപ്ലീഷൻ എണ്ണം, `cancel_cnt` ഇൻ-ഫ്ലൈറ്റ് ടാസ്കുകൾ ഡ്രോപ്പ് ചെയ്ത എണ്ണം, `orphan_drop_cnt` റിലീസ് ചെയ്ത ഓർഫൻ സ്ലോട്ട് എണ്ണം (കംപ്ലീഷൻ സമയത്ത് റിലീസ് ചെയ്ത് പ്രതിപദ്ത ഓർഫൻ സ്ലോട്ടുകളും ഡിസ്റ്റെക്ട് സമയത്ത് റിലീസ് ചെയ്ത അനാപ്റ്റ്ഡ് എൻഡ്പോയിന്റുകളും ഉൾപ്പെടുന്നു), `stale_cqe_injected_cnt` ഇൻജെക്റ്റഡ് റെടാർഡഡ് കംപ്ലീഷൻ എണ്ണം, `stale_cqe_ignored_cnt` ഡ്രോപ്പ് ചെയ്ത റെടാർഡഡ് കംപ്ലീഷൻ എണ്ണം, `reclaim_page_cnt` റികോവർഡ് പേജ് എണ്ണം.

`MOCK_ENOBUFS_MSG` ഇൻജെക്റ്റഡ് എക്സോസ്റ്റൻ സമയത്ത് വഹിക്കുന്ന എറർ മെസ്സേജ് ആണ്; `is_enobufs` എറർ അതോളം ഇൻജെക്റ്റഡ് ആണോ എന്ന് പരിശോധിക്കുന്നു, നിബന്ധന `OutOfMemory` ഉം മെസ്സേജിൽ `ENOBUFS` ഉൾപ്പെടുന്നത് ഉം.

### ടോപോളജി

`MockTopo` 2 NUMA നോഡുകൾ സിമുലേറ്റ് ചെയ്യുന്നു, ഓരോ നോഡിലും 2 പെർഫോർമൻസ് കോറുകളും 2 ഇഫിഷൻസി കോറുകളും, ഓരോ പെർഫോർമൻസ് കോറിലും 2 ഹൈപ്പർത്ത്രെഡിംഗ് ബ്രദർസും, ആകെ 12 ലോജിക്കൽ പ്രൊസസറുകൾ.

- `new` / `with_cpu_li` / `Default`: ഡിഫോൾട്ട് ലേഔട്ട് സൃഷ്ടിക്കുക, അല്ലെങ്കിൽ കോളിംഗർ നൽകിയ പ്രൊസസർ ലിസ്റ്റ് പ്രകാരം സൃഷ്ടിക്കുക.
- `reset_pin`: നിലവിലെ ത്രെഡിന്റെ പിൻനിംഗ് റെക്കോർഡ് ക്ലീർ ചെയ്യുക.
- `Topology`: `probe` ഫിക്സ്ഡ് ലേഔട്ട് തിരികെ നൽകുന്നു, `allowed_cpu_li` പ്രൊസസർ ലിസ്റ്റ് നൽകുന്നു, `pin_current` നിലവിലെ പ്രൊസസർ റെക്കോർഡ് ചെയ്യുന്നു, `pin_verify` റെക്കോർഡ് പരിശോധിക്കുന്നു.

### വേക്കിംഗ്

`MockWake` ക്രോസ്-ത്രിഡ് വേക്കിംഗ് ഹാൻഡിൾ ആണ്, `RemoteWake` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു.

- `wake` / `wake_from_core`: ഓണർ ത്രെഡിൽ കൗണ്ട് കൂട്ടുന്നു, `wake_from_core` സോഴ്സ് കോറും റെക്കോർഡ് ചെയ്യുന്നു; മറ്റുള്ള ത്രെഡുകളിൽ രണ്ടും `Thread::unpark` മാത്രം വിളിക്കുന്നു, റജിസ്റ്ററി മോഡിഫൈ ചെയ്യുന്നില്ല.
- ഡ്രൈവർ ഡിസ്റ്റെക്റ്റ് ചെയ്ത ശേഷം എത്തുന്ന വേക്കുകൾ റജിസ്ട്രേഷൻ റീക്രീട്ട് ചെയ്യില്ല, ത്രെഡ് ലോക്കൽ റജിസ്റ്ററി റെമെയ്ൻ ചെയ്യില്ല.
- `MockDriver::take_wake_record` കൗണ്ടും അവസാന സോഴ്സ് കോറും വായിച്ച് സിരോ ചെയ്യുന്നു; `take_wake_cnt` കൗണ്ട് മാത്രം തിരികെ നൽകുന്നു, അതേ റെക്കോർഡും സിരോ ചെയ്യുന്നു.

### ക്ലോക്ക്

`MockClock` ഓപ്പറേറ്റിംഗ് സിസ്റ്റം സമയം വായിക്കാത്ത മൊണോടോണിക് ക്ലോക്ക് ആണ്.

- `new`: സിരോ ടൈം റിഫറൻസിൽ നിൽക്കുന്നു.
- `now_ns` / `tick_cnt`: നിലവിലെ നാനോസെക്കൻഡ് എണ്ണവും ഏകസിറ്റ് ചെയ്ത സ്റ്റെപ്പുകളും.
- `advance` / `advance_ns`: സമയ ഇടവേവൽ അല്ലെങ്കിൽ നാനോസെക്കൻഡ് എണ്ണം പ്രൊഗ്രസ് ചെയ്യുന്നു, സറ്റുറേറ്റഡ് അഡിഷൻ.
- `step_tick`: നൽകിയ നാനോസെക്കൻഡ് എണ്ണം പ്രൊഗ്രസ് ചെയ്ത് ടിക്ക് എണ്ണം ഒന്ന് കൂട്ടുന്നു.
- `Clock::now_ns`: ഇൻഹെറിറ്റഡ് മെത്തോഡിന് തുല്യമായ പേര്, ഒരേ റീഡിംഗിലേക്ക് ഫോർവേഡ് ചെയ്യുന്നു.

### ഫയൽ സിസ്റ്റം

`MockFs` `FsDriver` ക്കുള്ള പൂർണ്ണ മെമ്മറി ഇംപ്ലിമെൻ്റ് ആണ്: റൂട്ട് ഡയറക്ടറി `/`, പാത്തുകൾ `/` ഉം `\` ഉം പ്രകാരം ഫിഗ്ലും `.` ഉം `..` ഉം റെസോൾവ് ചെയ്യുന്നു, ഓരോ ഓപ്പൻ ചെയ്ത ഫയലിനും ഒരു ഹാൻഡിൾ, ഡയറക്ടറി ലിസ്റ്റിംഗ് നാമം പ്രകാരം ഓർഡർ ചെയ്യുന്നു. `MockFile` നമ്പറോടുകൂടിയ ഹാൻഡിൾ ആണ്, `Debug` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു.

- ഓപ്പൻ സമയത്ത് `direct`, `create`, `create_new`, `truncate` പരിശോധിക്കുന്നു; പേരന്റ് പാത്ത് ഡയറക്ടറി ആയിരിക്കണം, ഡുപ്ലിക്കേറ്റ് സ്രഷ്ടി `AlreadyExists` തിരികെ നൽകുന്നു.
- റിഡ്/വൈറ്റ് ഓപ്പൻ സമയത്തെ മോഡ് പ്രകാരം പെർമിഷൻ പരിശോധിക്കുന്നു; അപ്പെൻഡ് വൈറ്റ് ഫയൽ എൻഡിൽ ലാൻഡ് ചെയ്യുന്നു; വൈറ്റ് ഫയൽ സീറോ-എക്സ്പാൻഡ് ചെയ്യുന്നു; `file_alloc` കപ്പാസിറ്റി മാത്രം റിസർവ് ചെയ്യുന്നു; `file_set_len` ലെങ്ത് അഡ്just ചെയ്യുന്നു.
- ഡയറക്ടറി ഓപറേഷനുകൾ: സ്രഷ്ടി, റക്രീവീവ് സ്രഷ്ടി, ഫയൽ ഡിലീറ്റ്, ഐഡിൾ ഡയറക്ടറി ഡിലീറ്റ്, റീനെയിം, ഡയറക്ടറി സിംക്, ലിസ്റ്റ് ചെയ്യുകൾ; റൂട്ട് ഡയറക്ടറി ഡിലീറ്റ് അല്ലെങ്കിൽ റീനെയിം ചെയ്യാൻ പറ്റില്ല, റീനെയിം ഡയറക്ടറിക്ക് സ്വന്തം സബ്ട്രിയിലേക്ക് മോവ് ചെയ്യാൻ പറ്റില്ല.
- പാത്ത് വാലിഡ് UTF-8 അല്ലാതെ, റേഞ്ച് ഏഡ്രസ് സ്പേസ് ഓവർഫ്ലോ, ഡയറക്ടറി നോൺ-എംപ്റി എന്നിവ അനുബന്ധ `io::ErrorKind`-ലേക്ക് മപ്പ് ചെയ്യുന്നു.

`FsDriver`-ന്റെ അസോഷിയേറ്റഡ് ടൈപ്പ് `File` `MockFile` ആണ്, മെത്തോഡുകൾ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, കൂടാതെ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-ന്റെ `send_file_raw` സിമുലേറ്റഡ് ഫയൽ നിന്ന് നൽകിയ റേഞ്ച് റിഡ് ചെയ്ത് സ്റ്റ്രീം എൻഡ്പോയിന്റിലേക്ക് വൈറ്റ് ചെയ്യുന്നു, ആക്ചുവൽ ബൈറ്റ് എണ്ണം തിരികെ നൽകുന്നു.

### ബഫർ പൂളും സോക്കറ്റുകളും

`MockBufPool` `NetDriver::buf_pool_new` വഴി സൃഷ്ടിക്കുന്നു, ഫിക്സ്ഡ് എണ്ണം സീറോ-ഇൻഷിലൈസഡ് ബ്ലോക്കുകൾ സംരക്ഷിക്കുന്നു.

- `total_cap` / `buf_len` / `free_cnt`: ആകെ ബ്ലോക് എണ്ണം, ഓരോ ബ്ലോക്കിന്റെയും ബൈറ്റ് എണ്ണം, നിലവിലെ ഫ്രീ എണ്ണം.
- ബ്ലോക്ക് റിക്കവറി ഫേൽ `ENOBUFS` എറർ നൽകുന്നു, ഇൻജെക്റ്റഡ് എക്സോസ്റ്റൻ അതേ എററിൽ എത്തുന്നു.
- `MockManagedBuf` ലീസ് ചെയ്ത ബ്ലോക്ക് ആണ്: `as_slice` ഇൻഷിലൈസഡ് പ്രിഫിക്സ് നൽകുന്നു, `cap` പൂർണ്ണ ബ്ലോക്ക് കപ്പാസിറ്റി നൽകുന്നു, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, `SetLen` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു; ഡിസ്റ്റെക്ട് സമയത്ത് ബ്ലോക്ക് പൂലിന് തിരികെ നൽകുന്നു.

`MockSock` ഡ്രൈവറിൽ റജിസ്റ്റർ ചെയ്ത സോക്കറ്റ് ഹാൻഡിൾ ആണ്. `MockUnboundSock` ഡ്രൈവർ ഓപ്പൻ ചെയ്ത് ഇവൻ്റ് ലുപ്പിന് അതിലേകിട്ടില്ലാത്ത ഹാൻഡിൾ ആണ്; `sock_adopt` ഡ്രൈവറും ഓണർ ത്രെഡും വെരിഫൈ ചെയ്യുന്നു, അജെയ്ൻ ഹാൻഡിളിന് `Unsupported` എറർ; അക്കെപ്റ്റ് ചെയ്ത് അലാപ്റ്റ് ചെയ്യാത്ത ഹാൻഡിളുകൾ ഓണർ ത്രെഡിൽ ഡിസ്റ്റെക്ട് സമയത്ത് റജിസ്റ്റർ ചെയ്യുന്നു, ഡ്രൈവർ അടുത്ത ടിക്കിൽ എൻഡ്പോയിണ്ട് റിലീസ് ചെയ്യുന്നു.

`NetDriver`-ന്റെ മെത്തോഡുകൾ: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`; സ്റ്റാൻഡാർഡ് ലിബ്രറി സോക്കറ്റുകളിൽ നിന്ന് അഡോപ്റ്റ് ചെയ്യുന്ന രണ്ട് മെത്തോഡുകളും `Unsupported` തിരികെ നൽകുന്നു.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown` എന്നിവ ഓവർറൈഡ് ചെയ്യുന്നു; `tcp_connect_with` ആദ്യം കണക്റ്റ് ചെയ്ത് ബഫർ സെൻഡ് ചെയ്യുന്നു.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso` എന്നിവ ഓവർറൈഡ് ചെയ്യുന്നു, കൂടാതെ നോൺ-ബ്ലോക്കിംഗ് `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso` ഉം. ഡിഫോൾട്ട് സെഗ്മെൻ്റ് പേലോഡ് 1472 ബൈറ്റ്, ഡാറ്റാഗ്രാം ടെംപോററി പോർട്ട് 50000-ൽ നിന്ന് ഏലോക്കേറ്റ് ചെയ്യുന്നു.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` എന്നിവ ഓവർറൈഡ് ചെയ്യുന്നു; പാത്ത് ലിസ്റ്റൻ ടേബിൾ ഒരേ പാത്ത് ഒരിക്കൽ മാത്രം ബൈൻഡ് ചെയ്യാനാകുമെന്ന് ഉറപ്പുവരുത്തുന്നു, ലോക്കൽ ഏഡ്രസ് അൺസ്പെസിഫൈഡ് ഏഡ്രസ് ഉപയോഗിക്കുന്നു.

### ചോസ് സിമുലേഷൻ വിപുലീകരണം

- `ExtChaosCfg` ഉം `ExtChaosStat`-ഉം: ഡയറക്ടറി വാച്ച് ഓവർഫ്ലോ (`watch_overflow_pct`), റീഓർഡറിംഗ് (`watch_reorder_pct`), ബൈറ്റ് ലോക്ക് കോൺഫ്ലിക്കറ്റ് (`lock_conflict_pct`), UDS ഹാൻഡിൽ ക്വാട്ട ഉപരിമിതി (`handle_quota_cap`), കൺട്രോൾ മെസ്സേജ് ട്രംക്കേഷൻ (`cmsg_trunc_pct`) എന്നിവ വേർതിരിച്ച് ഇൻജക്ട് ചെയ്യുന്നു.
- കവറേജ് കൺട്രാക്റ്റ്: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ഹാർഡ് ലിങ്ക്, സിംബോളിക് ലിങ്ക്, റേഞ്ച് ലോക്ക്, ടൈംസ്റ്റാമ്പ്, വെക്ടർ റെഡ്/റൈറ്റ്), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver`, `TtyDriver` എന്നിവെല്ലാം സിംഗിൾ-കോർ സിസ്റ്റം കോൾ-മുക്തമായി നിലനിർത്തി, Miri കർശന പരിശോധനയ്ക്ക് അനുയോജ്യമാക്കുന്നു.
