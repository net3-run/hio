[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio se deterministiese chaos-agterkant, wat 'n enkeldraade-gebeurtenissiklus herhaalbare foutinskasie, 'n suiwer geheubasede lêerstelsel en netwerk, asook 'n handmatig gevorderde horlosie verskaf. Dit plaas die inskrywing, voltooi, kansellasie en herwinning van voltooi-tipe operasies binne dieselfde toetslus, sodat paaie soos nul-kopie, bufferhuur en bladsyherwinning herhaaldelik geverifieer kan word sonder 'n werklike kern.

## Kernkenmerke

- Enkeldraade foutinskasie: Alle operasies word in die ry gestel op dieselfde draad se bestuurder, en volgens 'n saad word ongeordende voltooie, kort-oordragte, beheerde buffertekort en vertraagde voltooie ingekas.
- Geblaasde slot-tabel: `PagedSlab` gebruik 4KB bladsye wat 64 in-verblyf slots huisves; volledig leë bladsye word vrygestel tydens periodieke of handmatige herwinning, volgens 'n eksponensiële bewegende gemiddelde vlak; herwinning verhoog `gen_floor`, sodat vertraagde voltooie nie hergebruikte slots tref nie.
- Twee-stap nul-kopie: `tcp_send_zc` ontvang eers 'n voltooi met `MORE`; die buffer word nog deur die kern gehou, en `NOTIF` wakker daarna die taak en gee dieselfde blok terug. Wanneer 'n taak gewerp word, laat die `ManuallyDrop`-token die eienaarskap in die slot; die vrygawe geskied slegs wanneer die kennisgewing aankom.
- Suiwer geheubasede agterkant: `MockFs` stoor die gidsboom en lêerinhoud; `MockNet` verbind stroom-eindpunte met tekenringe; datagrams ondersteun batch-verstuur en -ontvang, segment-aflossing en die eksplisie beringskennisgewing-bit.
- In-geheue-sinaalinjasie: `SignalState` handhaaf `MockSignal`-bewaking met 'n vryelyste van slotte; `inject_signal` en `inject_signal_err` klem oorlewering en foute vas volgens die siniaal-bitkaart. Geen gebeurtenisse word verlore tussen aaneenlopende `await`-aanroepe nie, sonder stelselaanroepe of atomaire opdragte.
- Handmatige horlosie: `MockClock` lees nie stelseltyd nie; die toetslus vorder dit stap-vir-stap, en die bestuurder beweeg vir elke stap 'n fikse millisekonde vorentoe.
- Saad-herhaalbaarheid: Dieselfde `ChaosCfg`-saad produseer dieselfde foutreeks, en tellers en slot-bladsyveranderinge kan stap-vir-stap vergelyk word.

## Lêerindeling

| Lêer                     | Inhoud                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulus-eksporte; alle openbare interfasies word vanaf die pakketswortel geïmport.                        |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` en die ewekansige stroom.                       |
| `src/clock.rs`           | `MockClock` en die nanosekonde-konstante per millisekonde.                                                |
| `src/wake.rs`            | `MockWake`, draadlokale opwekregistrasie en bestuurder-nummer.                                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` en die vryelyste van signaalslotte.                                |
| `src/topo.rs`            | `MockTopo` en die vaste 12-verwerker-onderskrywing.                                                       |
| `src/fs.rs`              | `MockFs` se suiwer geheubasede gidsboom en `MockFile`-handvatsels.                                        |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` en `MockUnboundSock`.                              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operasie-rye en verskeie asinkrone take.                                    |
| `examples/mock_chaos.rs` | Volledige demo: topologie, nul-kopie, kansellasie, lêers, gehuurde buffers, bladsyherwinning en horlosie. |

## Gebruik en interfasie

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

Die volledige uitvoerbare demo is te vind by [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfasie

### Bestuurder en platform

`MockPlatform` implementeer `Platform`: `probe_topo` retourneer `MockTopo`, `new_driver` retourneer die bestuurder en die opwek-handvatsel; die geassosieerde tipes `Topo`, `Wake` en `Driver` is onderskeidelik `MockTopo`, `MockWake` en `MockDriver`.

`MockDriver` hou die volledige toetslus se toestand vas en kan slegs op die draad gebruik word waarop dit geskep is.

- `new` / `with_chaos`: skep 'n kalme bestuurder volgens `DriverCfg`, of met 'n eksplisie chaos-instelling; beide retourneer `Rc<Self>` en `MockWake`.
- `tick`: skuif die voorlopige ry na die in-verblyf-lis en vorder een stap vorentoe; retourneer die aantal operasies wat in hierdie stap voltooi is.
- `advance_clock` / `now_ns`: handmatig vorder of lees die gesimuleerde tyd.
- `chaos_stat`: haal 'n skootfoto van die tellers op.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-verblyf slots, 4KB bladsygetal, generasievloer en kumulatiewe herwonne bladsye.
- `tcp_pair` / `uds_pair`: skep 'n paar geslote stroom-eindpunte.
- `set_direct_supported`: kies of ongebufferde openinge aanvaar word of nie.
- `take_wake_cnt` / `take_wake_record`: lees en nul die plaaslike opwekrekord; die laasgenoemde retourneer ook die mees onlangse bronkern wat op die eierdraad via `wake_from_core` geregistreer is.
- Implementeer `Clock`: `now_ns` stuur deur na die gesimuleerde horlosie.
- Implementeer `IoDriver`: `flush_submit` skuif die voorlopige ry, `submit_wait` vorder een stap, `reclaim_idle` herwin onmiddellik idle bladsye, `local_wake` retourneer 'n opwek-handvatsel wat na hierdie lus wys.
- Implementeer ook `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` en `FsDriver`, en plaas lêer- en sokket-aansoeke in dieselfde in-verblyf-lis.

### Chaos-instelling en tellers

`ChaosCfg` beskryf foutkoerse; persentasievelds word via `with_*`-metodes by 100 afgesny wanneer ingestel.

- `seed`: die saad vir die herhaalbare ewekansige stroom.
- `reorder_pct`: persentasie van ongeordende voltooie.
- `short_io_pct`: persentasie van afgesnipperde oordragte.
- `short_max_len`: maksimum tekengetal vir kort oordragte.
- `enobufs_pct`: persentasie van beheerde buffer-toewysings wat misluk.
- `zc_notif_delay_max`: maksimum vertraagde tikke voor die nul-kopie-kennisgewing.
- `stale_cqe_pct`: persentasie van vertraagde voltooie wat agterbly.
- `reclaim_every_tick`: hoeveel tikke tussen herwinnings van idle bladsye; nul beteken af.
- `new`: kalme instelling, geen foutinskasie nie; `Default` is gelykstaande aan `new(0)`.
- `stress`: hoë-intensiteit instelling, ongeordendheid 40%, kort oordragte 35%, kort-oordrag-pek 64 teken, uitskakeling 15%, kennisgewing-vertraging 3 tikke, vertraagdheid 30%, herwinning elke 16 tikke.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: oor skryf die ooreenstemmende veld vir elkeen.

`ChaosStat` bewaar tellers: `submit_cnt` inskrywings, `complete_cnt` voltooie, `reorder_cnt` ongeordende, `short_io_cnt` kort oordragte, `enobufs_cnt` uitskakelings (pool-uitskakeling én ingekasde uitskakeling word tel), `zc_more_cnt` eerste voltooie met `MORE`, `zc_notif_cnt` kennisgewing-voltooie, `cancel_cnt` in-verblyf take wat gewerp is, `orphan_drop_cnt` vrygestelde wees-slots (wees-slots wat by voltooiing vrygestel word én ongeadopteer eindpunte wat by afloop vrygestel word word tel), `stale_cqe_injected_cnt` ingekasde vertraagde voltooie, `stale_cqe_ignored_cnt` verworpe vertraagde voltooie, `reclaim_page_cnt` herwonne bladsye.

`MOCK_ENOBUFS_MSG` is die foutboodskap wat saam met ingekasde uitskakeling gedra word; `is_enobufs` bepaal of 'n fout 'n sulke inskasie is, met die voorwaarde dat dit `OutOfMemory` is en die boodskap `ENOBUFS` bevat.

### Topologie

`MockTopo` simuleer 2 nie-geuniformeerde geheertoegang-knope, elk met 2 prestatiekerns en 2 doeltreffendheidskerns; elke prestatiekern het 2 oordraad-broers, in totaal 12 logiese verwerkers.

- `new` / `with_cpu_li` / `Default`: konstrueer die verstek-onderskrywing, of konstrueer volgens die aanroeper se verskafde verwerkerlys.
- `reset_pin`: skrap die huidige draad se kernbindingsrekord.
- `Topology`: `probe` retourneer die vaste onderskrywing, `allowed_cpu_li` gee die verwerkerlys, `pin_current` registreer die huidige verwerker, `pin_verify` verifieer die rekord.

### Opwek

`MockWake` is 'n oordraad-opwek-handvatsel wat `RemoteWake` implementeer.

- `wake` / `wake_from_core`: op die eierdraad word die teller opgetel, en `wake_from_core` registreer ook die bronkern; op 'n ander draad roep beide slegs `Thread::unpark` en skryf nie die registrasietabel oor nie.
- Opwakkings wat ná die bestuurder se destruksie aankom, herstel nie registrasietempe nie; die draadlokale registrasietabel bly nie agter nie.
- `MockDriver::take_wake_record` lees en nul die teller en die mees onlangse bronkern; `take_wake_cnt` retourneer slegs die teller en nul dieselfde rekord ook.

### Horlosie

`MockClock` is 'n monotoon horlosie wat die bedryfstelseltyd nie lees nie.

- `new`: begin by tyd nul.
- `now_ns` / `tick_cnt`: huidige nanosekondes en aantal uitgevoerde stappe.
- `advance` / `advance_ns`: vorder met 'n tydsinterval of nanosekondetel, met versadigende optelling.
- `step_tick`: vorder die opgegewe nanosekondetel en verhoog die staptelling met een.
- `Clock::now_ns`: dieselfde naam as die inwendige metode; stuur deur na dieselfde lesing.

### Lêerstelsel

`MockFs` is die suiwer geheubasede implementasie agter `FsDriver`: die wortelgids is `/`, paaie word op `/` en `\` opgeskeur en `.` en `..` word opgelos, elke oop lêer het 'n handvatsel, en gidslyste word per naam gesorteer. `MockFile` is 'n genommerde handvatsel wat `Debug` implementeer.

- By opening word `direct`, `create`, `create_new` en `truncate` geïnkort; die ouerpad moet 'n gids wees, en herhalende skepping retourneer `AlreadyExists`.
- Lees en skryf toetse regte volgens die openingmodus; byskryf skryf aan die lêer se einde; skryf verleng die lêer met nulle; `file_alloc` reserveer slegs kapasiteit; `file_set_len` pas die lengte aan.
- Gidsoperasies sluit in skep, rekursiewe skep, lêer-verwyder, leë gids-verwyder, hernoem, gids-sinchroniseer en oplys; die wortelgids kan nie verwyder of hernoem word nie, en 'n gids kan nie in sy eie onderboom geskuif word nie.
- Paaie wat nie geldige UTF-8 is, bereik wat die adresruimte oorloop, nie-leë gidse en derglike gevalle word na die ooreenstemmende `io::ErrorKind` gekaarte.

`FsDriver` se geassosieerde tipe `File` is `MockFile`; metodes sluit in `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` en `fs_read_dir`.

`SendFileDriver` se `send_file_raw` lees 'n opgegewe bereik uit die gesimuleerde lêer en skryf dit na die stroom-eindpunt, en retourneer die werklike tekengetal.

### Bufferpool en sokkette

`MockBufPool` word deur `NetDriver::buf_pool_new` geskep en bewaar 'n vaste aantal nul-inisialisere blokke.

- `total_cap` / `buf_len` / `free_cnt`: totale blokke, tekengetal per blok en huidige beskikbare getal.
- Blok-ontvangmislukking rappeer `ENOBUFS`; ingekasde uitskakeling lei na dieselfde fout.
- `MockManagedBuf` is 'n uitgelente blok: `as_slice` gee die geïnisiëerde voorvoegsel, `cap` gee die volledige blok-kapasiteit; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` en `SetLen` word geïmplementeer. By afloop word die blok aan die pool teruggegee.

`MockSock` is 'n sokket-handvatsel wat by die bestuurder geregistreer is. `MockUnboundSock` is 'n handvatsel wat die bestuurder oopgemaak het maar nog nie aan die gebeurtenissiklus oorgedra het nie; `sock_adopt` verifieer die bestuurder en eierdraad, en buitelandse handvatsels rappeer `Unsupported`; aanvaar maar nie aangevatte handvatsels word by die eierdraad se afloop geregistreer, en die bestuurder vry die eindpunt by die volgende stap.

`NetDriver` se metodes sluit `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close` in; die twee metodes wat standaardlibsoskette oorneem, retourneer `Unsupported`.

`TcpDriver` bedek `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`; `tcp_connect_with` verbind eers en stuur dan die buffer.

`UdpDriver` bedek `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` en `udp_send_gso`, met nie-blokkerende `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` en `try_send_gso`. Die versteksegment-laai is 1472 teken; datagram-tydelike porte word vanaf 50000 toegeken.

`UdsDriver` bedek `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`; die pad-luistertabel verseker dat 'n pad slegs een keer verbind kan word, en die plaaslike adres word as die ongemaakkte adres voorgestel.

### Uitgebreide chaos-simulasie

- `ExtChaosCfg` en `ExtChaosStat`: injekteer respektiewelik gelysener-bewaking-oorvloeien (`watch_overflow_pct`), out-van-volgorde (`watch_reorder_pct`), byteslot-konflikte (`lock_conflict_pct`), UDS-handeling-kwota-bo-grens (`handle_quota_cap`) en beheelberig-afkap (`cmsg_trunc_pct`).
- Dekkingskontrakte: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, harde skakels, sagte skakels, bereikslote, tydstempels en vektor-lees/skryf), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` en `TtyDriver`, almal behou enkelkern sonder stelselaanroepe en is kompatibel met Miri se streng kontroles.
