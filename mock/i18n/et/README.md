[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio deterministlik kaosbackend pakub ühetuumalisele sündmustetsüklile reprodutseeritavat rikkeinjektsiooni, puhtalt mälupõhist failisüsteemi ja võrku ning käsitsi edasiliigutatavat kella. See koondab lõpetamispõhiste operatsioonide esitamise, lõpetamise, tühistamise ja taaskasutamise samasse testitsüklisse, võimaldades nullkopeerimise, puhverdite laenutamise ja lehtede taaskasutamise teid korduvalt valideerida ilma tõelise kernelita.

## Põhijooned

- Ühetuumaline rikkeinjektsioon: kõik operatsioonid järjestatakse sama lõime draiveris; seemne järgi injekteeritakse vales järjekorras lõpetamisi, lühiedastusi, hallatavate puhvrite ammendumist ja hilinenud lõpetamisi.
- Leheküljestatud pesatabel: `PagedSlab` mahutab 4 KB lehele 64 töös olevat pesa; täiesti tühjad lehed vabastatakse perioodilisel või käsitsi toimival taaskasutamisel eksponentsiaalse libiseva keskmise veetaseme järgi; taaskasutamine tõstab `gen_floor` väärtust ja hilinenud lõpetamised ei taba taaskasutatud pesa.
- Kaheetapiline nullkopeerimine: `tcp_send_zc` saab esmalt `MORE`-ga lõpetamise, puhver on endiselt kerneli valduses, alles seejärel äratab `NOTIF` ülesande ja annab tagasi sama ploki; kui ülesanne jäetakse kõrvale, jätab `ManuallyDrop` token omanikuõiguse pessa ja vabastab selle alles teatise saabumisel.
- Puhtalt mälupõhine backend: `MockFs` hoiab kataloogipuud ja failisisu, `MockNet` ühendab voo otspunktid baitide ringiga; datagrammid toetavad partiilist saatmist ja vastuvõttu, segmentimise mahalaadimist ning eksplitsiitset ummikuteate bitti.
- Mälupõhine signaalide süstimine: `SignalState` haldab `MockSignal` kuulajaid pesade vabaloendi abil, `inject_signal` ja `inject_signal_err` salvestavad signaalide bitikaardi alusel edastused ja tõrked riividesse, järjestikuste `await`-de vahel ei lähe ühtki sündmust kaotsi ning süsteemikõnesid ega aatomilisi käske pole vaja.
- Käsitsi kell: `MockClock` ei loe operatsioonisüsteemi aega; testitsükkel liigutab seda sammhaaval ja draiver liigub igal sammul kindlalt ühe millisekundi edasi.
- Seemne reprodutseeritavus: sama `ChaosCfg` seeme tekitab sama rikkejada; loendureid ja pesalehtede muutusi saab samm-sammult võrrelda.

## Failide paigutus

| Fail                     | Sisu                                                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moodulite eksport; avalikud liidesed imporditakse kõik paketi juurest.                                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ja juhuslik voog.                                       |
| `src/clock.rs`           | `MockClock` ja nanosekundite konstant millisekundi kohta.                                                         |
| `src/wake.rs`            | `MockWake`, lõimekohalik äratuste register ja draiveri number.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` ja signaalipesade vabaloend.                                |
| `src/topo.rs`            | `MockTopo` ja fikseeritud 12 protsessori paigutus.                                                                |
| `src/fs.rs`              | `MockFs` puhtalt mälupõhine kataloogipuu ja `MockFile` käepide.                                                   |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ja `MockUnboundSock`.                                      |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operatsioonijärjekord ja mitmesugused asünkroonsed ülesanded.                       |
| `examples/mock_chaos.rs` | Täielik demo: topoloogia, nullkopeerimine, tühistamine, failid, laenatud puhvrid, lehtede taaskasutamine ja kell. |

## Kasutamine ja liidesed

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

Täielik jooksutatav demo asub failis [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Liidesed

### Draiver ja platvorm

`MockPlatform` rakendab `Platform`i: `probe_topo` tagastab `MockTopo`, `new_driver` tagastab draiveri ja äratuse käepideme; seotud tüübid `Topo`, `Wake` ja `Driver` on vastavalt `MockTopo`, `MockWake` ja `MockDriver`.

`MockDriver` hoiab kogu testitsükli olekut ja seda tohib kasutada ainult lõimes, kus see loodi.

- `new` / `with_chaos`: loob `DriverCfg` järgi rahuliku draiveri või lisab sellele selgesõnalise kaoskonfiguratsiooni; mõlemad tagastavad `Rc<Self>` ja `MockWake`.
- `tick`: suunab staging-järjekorra töös olevasse loendisse ja teeb ühe sammu edasi, tagastades selles sammus lõpetatud operatsioonide arvu.
- `advance_clock` / `now_ns`: käsitsi edasiliigutamine või simuleeritud aja lugemine.
- `chaos_stat`: hangib loendurite hetktõmmise.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: töös olevate pesade arv, 4 KB lehtede arv, generatsiooni algus ja taaskasutatud lehtede koguarv.
- `tcp_pair` / `uds_pair`: loob paari ühendatud voo otspunkte.
- `set_direct_supported`: valib, kas aktsepteerida puhvrita avamist.
- `take_wake_cnt` / `take_wake_record`: loeb ja nullib kohaliku äratustekirje; viimane tagastab ühtlasi viimase omanikulõimes `wake_from_core` kaudu registreeritud allikatuuma.
- Rakendab `Clock`: `now_ns` edastatakse simuleeritud kellale.
- Rakendab `IoDriver`: `flush_submit` teisaldab staging-järjekorra, `submit_wait` teeb ühe sammu edasi, `reclaim_idle` taaskasutab kohe vabad lehed, `local_wake` tagastab sellele tsüklile osutava äratuse käepideme.
- Rakendab ühtlasi `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ja `FsDriver`, paigutades faili- ja soklipäringud samasse töös olevasse loendisse.

### Kaoskonfiguratsioon ja loendurid

`ChaosCfg` kirjeldab rikkemäärasid; protsendiväljad kärbitakse 100-ni, kui need seatakse `with_*` meetoditega.

- `seed`: reprodutseeritava juhusliku voo seeme.
- `reorder_pct`: vales järjekorras lõpetamiste protsent.
- `short_io_pct`: lühendatud ülekannete protsent.
- `short_max_len`: lühikeste ülekannete maksimaalne baitide arv.
- `enobufs_pct`: hallatavate puhvrite eraldamise ebaõnnestumiste protsent.
- `zc_notif_delay_max`: maksimaalne viivitus taktides enne nullkopeerimise teatist.
- `stale_cqe_pct`: hilinenud lõpetamiste allesjätmise protsent.
- `reclaim_every_tick`: mitme takti tagant vabad lehed taaskasutatakse; null tähendab väljas.
- `new`: rahulik konfiguratsioon, rikkeid ei injekteerita; `Default` on samaväärne `new(0)`-ga.
- `stress`: kõrge intensiivsusega konfiguratsioon, vales järjekorras 40%, lühiedastus 35%, lühiedastuse ülemmäär 64 baiti, ammendumine 15%, teatise viivitus 3 takti, hilinenud 30%, taaskasutus iga 16 takti järel.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: kirjutavad ükshaaval üle vastavad väljad.

`ChaosStat` hoiab loendureid: `submit_cnt` esituste arv, `complete_cnt` lõpetamiste arv, `reorder_cnt` vales järjekorras lõpetamiste arv, `short_io_cnt` lühiülekannete arv, `enobufs_cnt` ammendumiste arv (arvestatakse nii pooli ammendumist kui ka injekteeritud ammendumist), `zc_more_cnt` `MORE`-ga esimeste lõpetamiste arv, `zc_notif_cnt` teavitusega lõpetamiste arv, `cancel_cnt` kõrvalejäetud töös olevate ülesannete arv, `orphan_drop_cnt` vabastatud orbu-pesade arv (arvestatakse nii lõpetamisel vabastatud orbu-pesi kui ka hävitamisel vabastatud adopteerimata otspunkte), `stale_cqe_injected_cnt` süstitud hilinenud lõpetamiste arv, `stale_cqe_ignored_cnt` kõrvalejäetud hilinenud lõpetamiste arv, `reclaim_page_cnt` taaskasutatud lehtede arv.

`MOCK_ENOBUFS_MSG` on veateade, mis kaasneb injekteeritud ammendumisega; `is_enobufs` määrab, kas tegu on selle injektsiooniga, kusjuures tingimus on `OutOfMemory` ja teade sisaldab `ENOBUFS`.

### Topoloogia

`MockTopo` simuleerib 2 mitteühtse mälupöördega sõlme; igas sõlmes on 2 jõudlustuuma ja 2 energiatõhusat tuuma, igal jõudlustuumal on 2 hüperlõimega sõsartuuma, kokku 12 loogilist protsessorit.

- `new` / `with_cpu_li` / `Default`: loob vaikimisi paigutuse või loob selle kutsuja antud protsessoriloendi järgi.
- `reset_pin`: tühjendab praeguse lõime tuumakinnistuse kirje.
- `Topology`: `probe` tagastab fikseeritud paigutuse, `allowed_cpu_li` annab protsessorite loendi, `pin_current` registreerib praeguse protsessori, `pin_verify` kontrollib kirjet.

### Äratamine

`MockWake` on lõimedevaheline äratuse käepide ja rakendab `RemoteWake`.

- `wake` / `wake_from_core`: omanikulõimes suurendavad loendurit; `wake_from_core` registreerib lisaks allikatuuma. Muus lõimes kutsuvad mõlemad ainult `Thread::unpark` ega kirjuta registrit üle.
- Pärast draiveri hävitamist saabunud äratused ei loo registrikirjeid uuesti; lõimekohalik registritabel ei jää kuhjuma.
- `MockDriver::take_wake_record` loeb ja nullib loenduri ning viimase allikatuuma; `take_wake_cnt` tagastab ainult loenduri ja nullib samuti selle kirje.

### Kell

`MockClock` on monotoonne kell, mis ei loe operatsioonisüsteemi aega.

- `new`: jääb nulli.
- `now_ns` / `tick_cnt`: praegune nanosekundite arv ja sooritatud sammude arv.
- `advance` / `advance_ns`: liigutab edasi ajavahemiku või nanosekundite arvu võrra, küllastuva liitmisega.
- `step_tick`: liigutab etteantud nanosekundite võrra edasi ja suurendab sammude arvu ühe võrra.
- `Clock::now_ns`: sama nimega kui omane meetod, edastab sama näidu.

### Failisüsteem

`MockFs` on `FsDriver`i taga olev puhtalt mälupõhine teostus: juurkataloog on `/`, teed tükeldatakse `/` ja `\` järgi ning `.` ja `..` lahendatakse; igal avatud failil on oma käepide, kataloogiloend on nime järgi sorteeritud. `MockFile` on nummerdatud käepide, mis rakendab `Debug`i.

- Avamisel kontrollitakse `direct`, `create`, `create_new` ja `truncate` väärtusi; vanemtee peab olema kataloog; korduval loomisel tagastatakse `AlreadyExists`.
- Lugemisel ja kirjutamisel kontrollitakse õigusi vastavalt avamise režiimile; lisakirjutus läheb faili lõppu; kirjutamine laiendab faili nullidega; `file_alloc` ainult reserveerib mahu; `file_set_len` kohandab pikkust.
- Kataloogioperaatorid hõlmavad loomist, rekursiivset loomist, faili kustutamist, tühja kataloogi kustutamist, ümbernimetamist, kataloogi sünkroonimist ja loetlemist; juurkataloogi ei saa kustutada ega ümber nimetada ning ümbernimetamisega ei tohi kataloogi viia selle enda alampuusse.
- Juhtumeid, nagu tee ei ole kehtiv UTF-8, vahemik ületab aadressiruumi või kataloog ei ole tühi, vastendatakse vastavate `io::ErrorKind` väärtustega.

`FsDriver`i seotud tüüp `File` on `MockFile`; meetodid hõlmavad järgmisi: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, samuti `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`i `send_file_raw` loeb simuleeritud failist määratud vahemiku ja kirjutab selle voo otspunkti, tagastades tegeliku baitide arvu.

### Puhvrite pool ja soklid

`MockBufPool` luuakse `NetDriver::buf_pool_new` abil ja hoiab fikseeritud arvu nulliga initsialiseeritud puhvritükke.

- `total_cap` / `buf_len` / `free_cnt`: tükkide koguarv, tüki suurus baitides ja praegune vabade arv.
- Tüki hankimise ebaõnnestumine annab `ENOBUFS`; ka injekteeritud ammendumine jõuab sama veani.
- `MockManagedBuf` on välja laenatud tükk: `as_slice` annab initsialiseeritud eesliite, `cap` annab kogu tüki mahu; rakendab `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ja `SetLen`; hävitamisel tagastatakse tükk pooli.

`MockSock` on draiveris registreeritud soklikäepide. `MockUnboundSock` on draiveri avatud, kuid sündmustetsüklile veel üle andmata käepide; `sock_adopt` kontrollib draiverit ja omanikulõime, kõrvaline käepide tagastab `Unsupported`; vastu võetud, kuid adopteerimata käepidemed registreeritakse omanikulõimes hävitamisel ja draiver vabastab otspunktid järgmisel sammul.

`NetDriver`i meetodid on `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`; kaks standardteegi soklist ülevõtmise meetodit tagastavad `Unsupported`.

`TcpDriver` hõlmab järgmisi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`; `tcp_connect_with` ühendab esmalt ja seejärel saadab puhvri.

`UdpDriver` hõlmab järgmisi: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ja `udp_send_gso`, lisaks mitteblokeerivad `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ja `try_send_gso`. Vaikimisi segmendi kasulik koormus on 1472 baiti; datagrammide efemeersed pordid eraldatakse alates 50000-st.

`UdsDriver` hõlmab järgmisi: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; teede kuulamistabel tagab, et sama teed saab siduda ainult üks kord; kohalikku aadressi tähistab määramata aadress.

### Laiendatud kaosesimulatsioon

- `ExtChaosCfg` ja `ExtChaosStat`: süstivad vastavalt kataloogi jälgimise ülevoolu (`watch_overflow_pct`), sündmuste ümberjärjestamist (`watch_reorder_pct`), baidilukkude konflikte (`lock_conflict_pct`), UDS-i pidemete kvoodi ülempiiri (`handle_quota_cap`) ja juhtsõnumite kärpimist (`cmsg_trunc_pct`).
- Hõlmatud lepingud: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode’id, kõvad lingid, sümboolsed lingid, vahemikulukud, ajatemplid ning vektorlugemine ja -kirjutamine), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ja `TtyDriver`; kõik säilitavad ühetuumalise töö ilma süsteemikõnedeta ning on kohandatud Miri rangetele kontrollidele.
