[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Tairseach easramaíochta chiníoch de chuid hio, a chuirteann ionadaíocht easramaíochta aththáithnithe, córas comhaid amháin sa chuimhne agus ar an gcóras, agus cloc a aistrítear láimhe ar fáil don lúb sheinm aonchúil. Cuireann sé cur isteach, críochnú, cealaigh agus áirí oibríochtaí críochnaitheacha laistigh den lúb tástála céanna, ag ligean do sheóideacha seiftiú gan cóip, uaillte uaillte agus áirí leathán a thréithiú arís is arís gan an croí fíor a bheith ar fáil.

## Príomhghnéithe

- Ionadaíocht easramaíochta aonchúil: Cuimhneoidh gach oibríocht ar an treoróir ar an snáithe céanna, agus ionadaítear críochnú mí-ordaithe, aistrithe gairide, eascairí uaillte uaillte agus críochnuithe moillithe de réir na síle.
- Tábla slóide leathánaithe: Glacann `PagedSlab` 64 slóid in aghaidh an leatháin 4KB; scaoiltear leatháin iomlán folamh de réir leibhéil mheánghluaiseachta easponantúil ag am áirí tréimhsiúil nó áirí láimhe; ardóidh an t-áirí `gen_floor`, ní bhreathnaíonn críochnuithe moillithe ar shlóid athúsáidte.
- Seiftiú gan cóip dhá chéim: Faigheann `tcp_send_zc` críochnú le `MORE` ar dtús, tá an bhuaicinn fós á coinneáil ag an gcroí, ansin aigéadaíonn `NOTIF` an tasc agus cuireann sé an bloic chéanna ar ais; nuair a bhaintear an tasc, bíonn an ceadlann `ManuallyDrop` ag coinníomh an úinéireachta sa slóid, agus ní scaoiltear í ach nuair a shiombhlaíonn an fiosrúint.
- Tairseach amháin sa chuimhne: Coinníonn `MockFs` crann chomhordanach agus innacs na gcomhad, ceanglaíonn `MockNet` foirtreama sreabhacha le fáinne báith, tacaíonn paiceáin sonra le cur agus glacadh leasach, díghlasáil scagáin agus suíomh fiosraithe cuingilcháin leathanachta.
- Ionstráil comharthaí in-mheamh: úsáideann `SignalState` liosta saorshaobh chun éisteacht `MockSignal` a choinneáil; dhéanann `inject_signal` agus `inject_signal_err` seachadta luachánach agus éifeachtaí de réir léaráid bhuipic an chomhartha, gan cailliúint tionscail idir `await` leanúnacha, gan gá glaocha córais ná ordúcháin adamacha.
- Cloc láimhe: Ní léann `MockClock` am an chórais oibriúcháin, aistrítear í trí na céimeanna sa lúb tástála, agus bogann an treoróir milliméadair amháin chun tosaigh gach céim.
- Síl aththáithnithe: Cruthaíonn síl `ChaosCfg` chéanna an tsraith easramaíochta chéanna, is féidir athruithe na n-uimhriteoirí agus na leathanach slóide a chur i gcomparáid céim ar chéim.

## Eagraíocht na gcomhad

| Comhad                   | Innéacs                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Aschairt mhódúl; baintear gach idirghníomhaíocht phoiblí ó fhréamh an phacáiste.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` agus sreabh nasúnda.                                   |
| `src/clock.rs`           | `MockClock` agus tairiseach nanaiméad in aghaidh an mhilliméadair.                                               |
| `src/wake.rs`            | `MockWake`, clárú aigéaduithe áitiúil snáithe agus uimhir an treoróir.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` agus liosta saorshaobh chomharthaí.                                |
| `src/topo.rs`            | `MockTopo` agus eagraíocht 12 phróiseáilí seasmhach.                                                             |
| `src/fs.rs`              | Crann chomhordanach `MockFs` amháin sa chuimhne agus láimhse `MockFile`.                                         |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` agus `MockUnboundSock`.                                   |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, cuairt oibríochta agus aicmtí asinchroneacha éagsúla.                              |
| `examples/mock_chaos.rs` | Taispeántas iomlán: toipeolaíocht, seiftiú gan cóip, cealaigh, comhaid, uaillte uaillte, áirí leathán agus cloc. |

## Úsáid agus idirghníomhaíocht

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

Feic [examples/mock_chaos.rs](../../examples/mock_chaos.rs) le haghaidh taispeántas rindre iomlán.

## Idirghníomhaíocht

### Treoróir agus áit

`MockPlatform` a athraíonn `Platform`: aigheann `probe_topo` `MockTopo`, aigheann `new_driver` an treoróir agus láimhse aigéaduithe; is iad `MockTopo`, `MockWake` agus `MockDriver` na cineálacha comhmaite `Topo`, `Wake` agus `Driver` faoina n-ord.

Coimeád `MockDriver` staid an lúib tástála iomláin; ní féidir é a úsáid ach ar an snáithe a d'fhág é.

- `new` / `with_chaos`: cruthaíonn treoróir ciúin de réir `DriverCfg`, nó le socrú easramaíochta leith; aigheann an dá cheann `Rc<Self>` agus `MockWake` faoi leith.
- `tick`: iompocann an chuar sealógaisteach isteach sa liosta in aghaidh agus aistríonn céim amháin, aigheann líon na n-oibríochtaí a críochnaíodh sa chéim seo.
- `advance_clock` / `now_ns`: aistrigh nó léigh an t-am simplithe.
- `chaos_stat`: faigh snáip sa choinseal na n-uimhriteoirí.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: líon na dslóide in aghaidh, líon na leathanach 4KB, bonn an ghineail agus líon iomlán leathanach áirithe.
- `tcp_pair` / `uds_pair`: cruthaíonn páirce foirtreama sreabhach ceangailte.
- `set_direct_supported`: roghnaíonn an gceadaítear oscailt gan buaicinn nó nach gceadaítear.
- `take_wake_cnt` / `take_wake_record`: léigh agus nialaigh an t-áit aigéaduithe áitiúil; aigheann an dara ceann freisin an croí as a dtagann an clárú is déanaí trí `wake_from_core` ar an snáithe uile.
- A athraíonn `Clock`: aigheann `now_ns` ar an gcloc simplithe.
- A athraíonn `IoDriver`: iompocann `flush_submit` an chuar sealógaisteach, aistríonn `submit_wait` céim, áiríonn `reclaim_idle` leatháin in-úsáid láithreach, aigheann `local_wake` láimhse aigéaduithe a shamhlaíonn an lúb seo.
- A athraíonn `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` agus `FsDriver` ag an am céanna, cuimhníonn iarratais comhaid agus soicéid isteach sa liosta in aghaidh chéanna.

### Socrú easramaíochta agus comhaireamh

Curann `ChaosCfg` síos ar rátaí easramaíochta; giorraítear réimseanna céatadáin go 100 nuair a shocraítear iad trí mhodhanna `with_*`.

- `seed`: síl sreafa nasúnda aththáithnithe.
- `reorder_pct`: céatadán críochnuithe mí-ordaithe.
- `short_io_pct`: céatadán aistrithe a ghearrtar.
- `short_max_len`: uasfhad aistrithe gairid in báith.
- `enobufs_pct`: céatadán teip allóchaithe buaicinn uaillte.
- `zc_notif_delay_max`: uimhir mheastánacha moille is mó roimh fhiosrúint seiftiú gan cóip.
- `stale_cqe_pct`: céatadán críochnuithe moillithe a fhágann.
- `reclaim_every_tick`: gach méid meastánacha a áirítear leatháin in-úsáid, nialas le dúchas.
- `new`: socrú ciúin, gan easramaíocht a ionadú; coibhéiseach `Default` le `new(0)`.
- `stress`: socrú ardleibhéil, mí-ordú 40%, aistrithe gairide 35%, uasteorainn aistrithe gairid 64 báit, eascairí 15%, moilliú fiosraithe 3 mheastán, moilliú 30%, áirí gach 16 mheastán.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: gníomhnaíonn gach ceann an réimse comhfhreagrach.

Coimeád `ChaosStat` uimhritheoirí: `submit_cnt` líon na gcuirte isteach, `complete_cnt` líon na gcríochnuithe, `reorder_cnt` líon na mí-orduithe, `short_io_cnt` líon aistrithe gairid, `enobufs_cnt` líon eascairí (áirítear eascairí an phuais agus eascairí ionadaithe araon), `zc_more_cnt` líon chéad chríochana le `MORE`, `zc_notif_cnt` líon críochnuithe fiosraithe, `cancel_cnt` líon tasc in aghaidh a bhaintear, `orphan_drop_cnt` líon slóide uaile a scaoiltear (áirítear slóide uaile a scaoiltear ag am críochnú agus foirtreama gan uile a scaoiltear ag am díghníomhachtú araon), `stale_cqe_injected_cnt` líon críochnuithe moillithe a ionadúladh, `stale_cqe_ignored_cnt` líon críochnuithe moillithe a neach, `reclaim_page_cnt` líon leathanach áirithe.

Is í `MOCK_ENOBUFS_MSG` an teachtaireacht earráide a iompraítear le eascairí ionadaithe; deimhneoidh `is_enobufs` an bhfuil an t-earráid ionadaíocht shonra seo, is é an coinníoll go mbeidh `OutOfMemory` agus go gcuimsíonn an teachtaireacht `ENOBUFS`.

### Toipeolaíocht

Similiúnn `MockTopo` 2 nód in-rochtana chuimhne neamhchomhsheasmhaigh, tá 2 chúil féideiríochta agus 2 chúil inbhiaíochta ag gach nód, tá 2 dhuine ceangailte cothrom ag gach cúil féideiríochta, 12 phróiseáilí leabhartha go hiomlán.

- `new` / `with_cpu_li` / `Default`: tógann eagraíocht bhonn, nó eagraíocht de réir liosta na gpróiseálí a thugann an glaoicéir.
- `reset_pin`: smaoiníonn an clárú ceangail chúil don snáithe reatha.
- `Topology`: aigheann `probe` an eagraíocht sheasmhach, aigheann `allowed_cpu_li` liosta na gpróiseálí, cláróidh `pin_current` an t-úsáideoir reatha, deimhneoidh `pin_verify` an clárú.

### Aigéadú

Is láimhse aigéaduithe idirshnáitheach é `MockWake`, a athraíonn `RemoteWake`.

- `wake` / `wake_from_core`: cuimhneoidh gach ceann ar an snáithe uile, aigheann `wake_from_core` an croí as a dtagann sé freisin; ar shnáithe eile ní ghlaoitear `Thread::unpark` ach gach ceann, gan an chlárú a athscríobh.
- Ní dhéanfar an eilimint chláraithe a athbhunú d'aigéadú a shiombhlaíonn tar éis an treoróir a dhíghníomhachtú; ní choinnítear an chlárú áitiúil snáithe.
- Léigh `MockDriver::take_wake_record` agus nialaigh an t-uimhreoir agus an croí as a dtagann is déanaí; aigheann `take_wake_cnt` an t-uimhreoir amháin, nialaíonn sé an chlárú céanna.

### Cloc

Is cloc aonfheiceach í `MockClock` nach léann am an chórais oibriúcháin.

- `new`: fanann ag an am nialas.
- `now_ns` / `tick_cnt`: líon nanaiméad reatha agus líon na gcéimeanna a d'fheidhmiú.
- `advance` / `advance_ns`: aistrigh de réir earráid ama nó líon nanaiméad, suimiú le saturach.
- `step_tick`: aistrigh an líon nanaiméad a thugtar agus cuir ceimhne amháin leis an líon céimeanna.
- `Clock::now_ns`: ainm céanna leis an modh inbhraite, aigheann an léite céanna.

### Córas comhaid

Is tairseach amháin sa chuimhne í `MockFs` taobh thiar de `FsDriver`: is é `/` an comhordanach fréamh, roinntear cosáin de réir `/` agus `\` agus díghníomhachtú `.` agus `..`, tugtar láimhse amháin do gach comhad oscailte, aicheadh liosta chomhordanach de réir ainm. Is láimhse uimhrithe é `MockFile`, a athraíonn `Debug`.

- Deimhnítear `direct`, `create`, `create_new` agus `truncate` ag am oscailte; caithfidh an cosán tuisiceach a bheith in ord, aigheann cruthú arís `AlreadyExists`.
- Deimhneoidh léamh agus scríobhadh cead de réir mhaidine a doscailt; tagann scríobhadh cuspóraí ar dheireadh an chomhaid; leathnóidh scríobhadh an comhad le nialas; cuirtear `file_alloc` suime amháin in áit; deasóidh `file_set_len` an fad.
- Cuimsíonn oibríochtaí comhordanach cruthú, cruthú uathathcháineach, scrios comhad, scrios comhordanach folamh, athainmniú, comhordanach comhordanach agus liostáil; ní féidir an comhordanach fréamh a scrios nó a athainmniú, ní féidir le hathainmniú an comhordanach a bhog isteach ina chrios féin.
- Nach cosán bailí UTF-8, aschreapadh raon sa spás seice, comhordanach neamhfolamh srl. — gach ceann máipítear chuig `io::ErrorKind` comhfhreagrach.

Is é `MockFile` an cineál comhmaite `File` i `FsDriver`, áirítear modhanna: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, agus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Léann `send_file_raw` i `SendFileDriver` earrán shonraithe ó chomhad simplithe agus scríobhann sé ar fhoirtream sreabha, aigheann líon na mbáith a chuirfear.

### Púic uaillte agus soicéid

Cruthaítear `MockBufPool` de `NetDriver::buf_pool_new`, coimeádann sé líon seasmhach blocanna nialaithe.

- `total_cap` / `buf_len` / `free_cnt`: líon iomlán blocanna, líon báith in aghaidh an bhlóic agus líon saor reatha.
- Teipeann faigh bloic, earráid `ENOBUFS`; teipeann eascairí ionadaithe ar an earráid chéanna.
- Is bloc uaillte é `MockManagedBuf`: aigheann `as_slice` réamhghhiall nialaithe, aigheann `cap` suime iomlán an bhlóic, a athraíonn `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` agus `SetLen`; nuair a dhíghníomhachtú, aigheann an bloic ar ais don phuic.

Is láimhse soicéid cláraithe ar an treoróir é `MockSock`. Is láimhse oscailte ag an treoróir ach nach seachthraidear go dtí an lúb thineachta é `MockUnboundSock`; deimhneoidh `sock_adopt` an treoróir agus an snáithe uile, aigheann láimhse aschraithe `Unsupported`; áirítear láimhse a ghlacadh ach nach nglactar nuair a dhíghníomhachtú ar an snáithe uile, scaoileann an treoróir an fhoirtream ar an gcéad chéim eile.

Áirítear modhanna `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` agus `sock_close`; aigheann an dá mhodh a ghlacann soicéid ón leabharlann chaighdeánach `Unsupported`.

Cuimsíonn `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`; nascann `tcp_connect_with` ar dtús ansin aistíonn buaicinn.

Cuimsíonn `UdpDriver`: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` agus `udp_send_gso`, chomh maith le modhanna neamh-bhlocach `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` agus `try_send_gso`. Is é 1472 báit uachtar gaireachta bhonn, agus aicheadh portanna paiceáin ama ó 50000 suas.

Cuimsíonn `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`; aicheadh liosta éisteachta cosán go gceanglaítear cosán amháin uair amháin; úsáidtear seice neamhshonraithe don seice áitiúil.

### Leathnú Samhlaíochta Chaos

- `ExtChaosCfg` agus `ExtChaosStat`: ionstráil fhilltigh éisteachta eite (`watch_overflow_pct`), tréimhsí ordnóireachta (`watch_reorder_pct`), coinbhliúchadha claonacha báite (`lock_conflict_pct`), teorainn ceithre sábhálaithe UDS (`handle_quota_cap`) agus gearradh comhaid rialaithe (`cmsg_trunc_pct`).
- Clúdach conradh: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inód, naisc chrua, naisc bhoga, claonacha raon, tarchomharthaí agus léamh/scribhníocht veicteireach), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` agus `TtyDriver`, gach ceann acu ar veicre aschór gan ghlaocha córais agus oiriúnaithe do cheachtanna géireacha Miri.
