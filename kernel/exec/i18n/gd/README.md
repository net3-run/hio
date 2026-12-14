# hio_exec

Crèadh sgèith aon-chridh hio. Tha aon treid oiseag-taighe a' gabhail aon chrìd-chuir gu sònraichte; tha teirceanan, sreath-deiseil, cuileag-ama is lobhta-blocach uile air fìle air an treid sin, gun aon-dhiù air slèas teatach an sgèith, agus gun àireamhan atomach air an cur air bhog.

Bheir e trì rudan don t-sreath shuas: cruthachadh is dùsgadh ghnìomhan, dùsgadh ghnìomhan a rèir a' cheann-là, agus toirt ghairmean bacaidh do shnàithleanan taobh a-muigh a' chridhe. Thèid tachartasan crìochnachaidh a chur a-steach le draibhear an neach-gairm, mar sin faodaidh an aon kernel ruith air draibhear àrd-ùrlair fìor agus air cùl-taic deuchainn cinnteach cuimhne-a-mhàin.

## Deuchainn Coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Cunntadh iomraidh claonta: tha ceann gnìomha 56 beite a' cleachdadh cunntadh àbhaisteach air snàithlean an t-sealbhadair; chan eil ach dùisgeadair a chaidh a chlònadh thar-cheann a' gabhail a' chunntais chèin; tha dùsgadh, clònadh agus leigeil saor ionadail uile nan leughaidhean/scrìobhaidhean àbhaisteach.
- Slat-teircean pàig: tha clàran-meadhan 128 gu 2048 bheata (còig ìre) a' gearradh blocan bho shlabhraidhean 16 KiB le aonaranachd 16 bheata; tha gach cridh a' cumail càchais blocaan saor, gun àireamhan atomach air slèas teatach cruthachaidh is crìochnachaidh, is seòladh seasmhach fad beatha an teircein; nuair a thèid gach bloca slabhraidh a thilleadh, thèid an slabhraidh a chur air ais gu dìreach don roinnear iomlan, is thèid càchais clàran nach eil air an cleachdadh airson aon cheann-latha 1 Hz a sguabadh air ais don shlabhraidh, gus nach eil cridhean saor a' cumail cuimhne airson ùine fhada. Tha fuirich aig a bheil feum air aonaranachd os cionn 16 bheata a' tilleadh gu roinn sluaigh neo-eisimeileach.
- Cur-à-bhog freumh gun atom: tha an cur-à-bhog aig freumh `block_on` a' cumail àireamh-athair is bit cur-à-bhog ann am bunaidhean cumanta an treid-innle; chan eil cur-à-bhog ionadail, clòin is leasaich a' cur air bhog àireamhan atomach; chan eil ach cur-à-bhog air a chluanach gu treid eile a' dol am meud gu athair làidir is a' cur fios thar raon atomach don loop. Tha cur-à-bhog thar chrìdhean air a chur a-mach tro slat-hook gun aon-dhiù, gun aon-dhiù airson gach cur-à-bhog; aig comharra dùnaidh, feitheir leis na comharran thar-crìdhe a tha air an slèas a dhèighinn, an uair sin thionndaidhidh na h-atharr ionadail a tha air fhàgail gu àireamh-atharr làirich, is thèid cur-à-bhog an-àm a chruinneachadh leis an treid mu dheireadh a thèid a leasachadh.
- Aon-thiodhail a-steach don loop: chan eil an t-uirmeair ach aon thiodhail co-theacsa gach cearcall; tha bileagan cur-à-bhog, aiseag-ama is dràibh teirceanan a' toirt a-steach an aon staid-tiodhail; cearcall gun tomhais-ama a' seòladh gu mall an uaireadair aig gach 64 cearcall, agus loop saor no ionadail-gu-lèir nach eil a' cur an uaireadair an obair gach cearball tuilleadh.
- Snùith-fhilleach air a stiùradh le cur-à-bhog farsaing: chan eil buidseit-stail air ath-shuidheachadh gu `SHORT_SPIN_CNT` ach nuair a thill bileag thar chrìdhean dha-rìribh, no nuair a chì an t-uirmeair cur-à-bhog farsaing; gach uair snùith nach fhaigh obair, thèid a leasachadh. Mar sin, tha loop I/O aon-chridh gun snùith ro dhorchadas cridhe, agus nuair a bhios pròisealaiche farsaing a' briseadh, ghabhaidh e an cur-à-bhog a leanas.
- Teirceanan gun athair: tha teirceanan air an cruthachadh tro cho-theacsa cridhe a' clàradh àireamh co-theacsa, comharra bònca is ginealach a-mhàin, aon àireamh-athair nas lugha air gach cruthachadh is leasachadh; tha bileagan thar chrìdhean a' tighinn gu dìreach don bhònca sin, gun sgrùdadh air clàraich iomlan. Tha bònca air ath-cleachdadh a rèir ginealaich, agus tha bileagan fhillte air an cur air ais don neach-taigheadair, gus nach sgrìobh cur-à-bhog an-àm ann an co-theacsa ùr.
- Ciudha deiseil gun riarachadh: tha fàinne stèidhichte 2 KB a' fuireach gu maireannach ann an cache L1, a bharrachd air sloc an dùisgidh as ùire agus liosta-cheangail thar-shruth ionnsaigheach a bhios ag ath-chleachdadh raointean ceinn gnìomha; às dèidh don mhullach-thuile traogh, tillidh a' chiudha chun an àite stèidhichte.
- Tiogairmeachd ùine-chunbhalach: tha cuibhle-ùine bhìteaigeach ceithir-ìre le 64 shloc a’ gabhail suas 4 KB san iomlan; thèid an ath-ùine-crìochnachaidh obrachadh a-mach aon turas le rothlachadh a’ bhìteaige agus cunntadh nan neoni aig an deireadh, agus thèid a h-uile shloc falamh a leigeil seachad; tha `TimerSlot` fa leth rim faighinn cuideachd, a ghabhas ath-luchdachadh san àite agus a chur às. Faodaidh `with_tick_ns` an sgèile atharrachadh gu 250 µs no 500 µs; fuirichidh cruth na ceithir-ìre, 64-shloc agus an cleachdadh 4 KB mar an ceudna, ach ghearrar an ùine as fhaide a ghabhas riochdachadh le làn chuairt a rèir na sgèile ùire. Bidh ùine-crìochnachaidh fo-sgèile a’ cleachdadh slighe luath nan nanodiogan mionaideach; mura ruig an ùine crìochnachaidh, cumaidh e an liosta-cheangail gun atharrachadh, agus nuair a thèid e thar ìrean, thèid an liosta iomlan de phuingean-crìochnachaidh a sgaoileadh a-rithist ann am buidheann, le FIFO air fhàgail taobh a-staigh an aon shloc. Nuair a thèid iad a chur às ann am buidheann, thèid ath-chunntadh aon turas a dhèanamh dìreach às dèidh a’ phuing as lugha làithreach a thoirt air falbh, gus sgrùdadh fa leth a gach fear a sheachnadh.
- Uaireadair-balla leisg agus easgan às dèidh dùsgaidh: leughaidh `now_ns` / `now_ms` an t-uaireadair monotonach a chaidh a thasgadh leis an eagrachadair gach cuairt; cleachdaidh `wall_clock_us` / `wall_clock_ms` co-chothromachadh leisg gus gairmean-siostaim `clock_gettime` tricead-àrd a sheachnadh; leigidh `register_wake_hook` le cothlamadh-phuingean no inneal-staid easgan ìosal-chosgais a chlàradh a rèir ginealaich airson an dèidh tilleadh bho dhùsgadh an einnsein.
- Sgiobachadh buidhnean cuideamach: taghaidh am buidheann-sgiobachaidh cuideachaidh a rèir an ùine-obrachais bhirtuail as ìsle às dèidh sgrìobadh; thèid sgaoileadh nan cothrom a thionndadh gu inbhich ro-àireamhaichte, agus chan eil feum air ach iomadachadh-leasachadh aon turas agus gluasad-deas aon turas airson cunntadh, gun roinn iomlanachd shlàn-àireamhach tuilleadh; thèid cunntadh a dhèanamh gach turas-poll a rèir an eadar-dhealachaidh anns an t-uaireadair-balla, agus chan eil cunntadh aon turas nas àirde na sliseag cho-obrachail; cha tèid ùine far a bheil an t-siostam-obrachaidh air an snàithlean a’ chridhe a snàgadh a chunntadh sa bhuidheann a chaidh a snàgadh; fiù ’s ma bhios blocadh fìor taobh a-staigh poll, chan eil ach aon sliseag air a chunntadh, oir tha e mu thràth a’ gabhail an chridhe gu lèir, agus bu chòir a’ ghnìomh bhlocaichte a bhith air a chur dhan phuing-bhlocaidh; leigeadh cridhe nach do chleachd am buidheann cuideachaidh a-riamh seachad air ath-shuidheachadh falamh gu tur.
- Cruinneachadh cuimhne saor: tha croch-cruinneachaidh 1 Hz a' gluasad leis an loop, agus faodaidh clàr-slata, lobhta-buffair no dràibhear a chleachdadh gus cuimhne-fiosaigeach saor a thilleadh, gun teircean-mìnid sònraichte; tha crocha air a stòradh ann an clàr-slata dlùth le ginealach, tha chlàraich is sgrùdadh-beò ann an ùine-chàra, agus tha dealbh-cheann-latha a' cleachdadh an aon bhuffair, gun roinn aig obair seasmhach; tha clàran-meadhan saor aig clàr-slata teircean cuirmichte air an ceann-latha seo cuideachd, agus chan eil ach nuair a tha blocaan càchais ann a chur an ath àireamh-cruinneachaidh ann an cuìg-beaga stail.
- Lobhta-blocach tòiseachaidh-mall: chan eil ach an teircean-blocach ciad a' cruthachadh treid-obrach, agus nuair a ruitheas ùine-fhillte saor, thèid an treid a falbh gu tur; chan eil treidean air fàgail air cridhean nach eil air lobhta-blocach a chleachdadh; thèid toradh a thilleadh tro shlèas aon-mhùthach gun aon-dhiù, gun aon-dhiù aig seòladh feitheir, agus thèid sguir agus dùnadh lobhta a thionndadh gu mearachd shònraichte.
- Dùnadh ann an òrdugh: bidh an neach-gnìomhachaidh a' dùnadh na freumh-dhùisg an toiseach, an uair sin a' cur air cùl ghnìomhan gnìomhach, a' glanadh na cuibhle-nì, a' tighinn còmhla ris na snàithlean-obrach, agus mu dheireadh a' leigeil an draibhear saor; cha bhuail dùsgadh fadalach ach comharra a tha dùinte mar-thà.
- `no_std` + `alloc` dà-shlighe: tha an feart stannardach `std` a' toirt seachad uaireadair siostam, lobhta treid-blocach is tionndadh mearachdan leabharlann stannardach; nuair a dh'fhaidheas feartan stannardach, thèid crèadh sgèith, cuileag-ama is bònca bileagan a thomhas gu tur, agus thèid staid ionadail a chumail le eadar-aghaidh slat-aonaidh, faodaidh foirmealachd nò-gan-bhùth `register_bare_tls_hook` a chleachdadh gus "àireamh cridhe an-dràsta + comharra slat gach cridh" a chlàradh, is a tilleadh gu slat stèidhichte staitigeach cridh 0 nuair nach eil ann.

## Cruth nam faidhle

- `src/lib.rs`: ro-shealladh aig ìre a’ phacaid agus às-tharraing nan eadar-aghaidhean poblach.
- `src/task/`: ceannan ghnìomhan, cunntadh-iomraidh le claonadh, innealan-staid agus làimhsealaichean gnìomh thùsail.
- `src/slab.rs`: tasgaidhean shlocan ghnìomhan a rèir seòrsa-meud air gach cridhe, gearradh 16 KiB gach duilleag agus ath-chuairteachadh aig ìre duilleige.
- `src/tls.rs`: shlocan aon-ghnèitheach airson staid gach cridhe, staid ionadail shnàithleanan an host agus easgan shlocan gun host.
- `src/cold_mutex.rs`: eadar-theachd-shlànachaidh airson slighean fuara: `Mutex` an host no glas-spìn aon-bhaidse gun host.
- `src/portable.rs`: co-aonadh ann an suidheachadh panac, crìochnachadh air sgàth thar-sgaoilidh cunntaidh-iomraidh agus tilleadh le leigeil-seachad.
- `src/waker.rs`: clàran dùsgaidh dà-shligheach, dùsgadairean air iasad agus bogsaichean-pòsta ticheadh thar chridheachan.
- `src/queue/`: cuairt nan gnìomhan deiseil, liostaichean-sgaoilidh, buidseat co-obrachail agus co-theacsa gach cridhe.
- `src/timer/`: cuibhle-ùine, prìomh-eileamaidean cadail agus seachdain, tiogairmeachdan cearcallach agus easgan ath-chuairteachaidh.
- `src/blocking.rs`: puing shnàithleanan blocaichte a thèid a chruthachadh a rèir feum agus a leigeil às nuair a bhios e falamh (`std` a-mhàin).
- `src/exec/`: cearcall an eagrachair, uaireadair an t-siostaim agus òrdugh dùnaidh.
- `src/join.rs`: làimhsealaichean ceangail ghnìomhan agus leudachadh toraidh.
- `src/comb.rs`: `join`, `try_join`, `select` agus `Either` gun taigheadas ùr.
- `src/error.rs`: adhbharan fàilligeadh ghnìomhan.
- `examples/exec_loop.rs`: taisbeanadh iomlan: ghnìomhan às-mhalairteach, leigeil-seachad, tiogairmeachdan, blocadh agus glanadh aig dùnadh.

## Cleachdadh agus eadar-aghaidh

```rust
//! ! Driog `Executor` air cùl-raon mock deatanna: teircean air an cur air bhog,
//! ! fàg co-oibrich, feithe air sleep, interval is timeout, cuir a-mach
//! ! dòigh-dhùnaidh blocach, ceangail croch-cruinneachaidh 1 Hz, is taisbean
//! ! gu bheil teircean cùl-raon air an sguir nuair a sgaras an uirmeair.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Àireamh cheann-latha cruinneachaidh a chaidh a fhaicinn.
struct TickHook {
  /// Àireamh nan ceann-latha a chaidh a fhaicinn.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Suidich flaga nuair a thèid an future a chumail a thoirt air falbh.
struct DropProbe {
  /// Flag air a roinn leis an treid mhuin.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Luach air a chruinneachadh airson taisbeanadh.
struct Summary {
  /// Toradh teircean air a chur air bhog, air a leughadh tro `JoinResultExt`.
  joined: u32,
  /// Toradh teircean air a chur air bhog tro sheòrsaichean sgeulachd.
  nested: u32,
  /// Toradh dòigh-dhùnaidh blocach air a chur air bhog.
  offloaded: u32,
  /// Àireamh cheann-latha cruinneachaidh a chaidh a fhaicinn fhad 'sa bha an future freumh a' codladh.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Tha an teircean air a chur air bhog a' fàgadh trì tursan mus tèid luach a ghintinn.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Tha seòrsaichean sgeulachd a' comharrachadh co-theacsa far a bheil an treid a' tighinn a-steach.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Tha an dòigh-dhùnaidh blocach a' ruith a-muigh an chrìdhe, is a' cur toradh air ais tro loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Aon cheann-latha gach cearcall, air a sholair leis an aon chùileag-ama 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Tha a' chodladh a-staigh os cionn an ùine-chuir, mar sin ruitheas am farpais roimhpe.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tha an teircean air a sguir ag aithris sguir seach a' luach a thilleadh.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Às deidh don uaireadair-tomhas cearcall a ruighinn, thèid an croch 1 Hz a chur an gnìomh.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tha an teircean cùl-raon a' stèidheachadh an seo; nuair a thèid an uirmeair a thoirt air falbh, thèid a sguir.
    // Chaidh am pròin a ghrabhadh leis an future, mar sin bidh teirceanan nach eil air seòladh fhathast a' toirt air falbh e.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Tha an taisbeanadh slàn ri fhaicinn ann an `examples/exec_loop.rs`, agus e a' ruith air cùl-taic deuchainn cinnteach.

## Eadar-aghaidh

### An neach-gnìomhachaidh

Tha `Executor<D, C = SystemClock>` na ainm-eile air `ExecutorWithClock<D, C>` fo `std`, a' ceangal co-theacsa cridhe ri dràibhear; chan eil uaireadair siostam ann an nò-gan-bhùth, mar sin feumaidh seòrsa uaireadair a bhith air a shoilleireachadh gu `Executor<D, C>`. Bheir aon struct foirmealach a-mach an dithis togala, is thèid loop is òrdugh dùnaidh a sgrìobh aon uair a-mhàin.

- `new`, `with_driver_clock`, `with_clock`: togail le uaireadair siostam, uaireadair an dràibh fhèin no uaireadair sam bith; chan eil `new` ri fhaighinn ach fo `std`.
- `driver`, `ctx`, `local_wake`, `enter`: a' faighinn air ais an draibhear, co-theacsa ceinn, làmh dùisgidh na lùib, no a' dol a-steach don cho-theacsa.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: teircean a chur air bhog, dòigh-dhùnaidh blocach a chur, no cuspair a shuidheachadh ro chruthachadh an lobhta; chan eil an dàrna is an treasda ann ach fo `std`.
- `set_poll_budget`, `poll_budget`: buidseit-seòlaidh a chur an sàs no a leughadh; tha `PollBudget` a' sgaradh buidseit teircean co-oibrich is buidseit snùith-bhuaireach staid neach-cleachdaidh, is tha `from_mode` a' mapadh `PollMode::BusyPoll` gu uinneag-snùith nach eil os cionn 50 µs, is tha siostaman feitheamh eile a' cumail buidseit-interrupt.
- `register_reclaim`, `unregister_reclaim`: a' cur ris no a' toirt air falbh dubhan ath-ghleidhe 1 Hz.
- `block_on`: dràibh an future freumh. Gach cearcall, thèid bileagan thar-crìdhe a ghlanadh an toiseach, aiseag a' chùileag-ama is cheann-latha cruinneachaidh, is aon chuar buidseit co-oibrich a chur an gnìomh; air slèas luath aon-chridh, nuair a tha obair fhathast anns an sreath ionadail, bileagan ri phròiseas, no cur-à-bhog freumh, thèid a-steach don ath chearball gu dìreach, agus chan eil ach nuair a tha na trì uile falamh a bhios feitheamh. Gun tomhais-ama is `has_dirty_reclaim()` an dràibh a' faighneachd "chan eil," cuir `None` gus blocaich gun chrìch, seach sin feitheamh cuibhneach aig an ùine-chuir as ìsle. Tha dearbhadh sreath ionadail falamh a' leughadh àireamh-adhair a-mhàin, gun sgrùdadh air an cearcall-deiseil. Cearball far nach eil ùine-chuir, gun chroch-cruinneachaidh, is gun eileamaidh an dràibh, thèid an leughadh uaireadair a leum thar, is thèid an leugh a chumail aig àite an aiseag mu dheireadh; bidh ùinean-chuir buntainneach is cheann-latha cearclach air an ceangal às deidh sin a' leughadh an uaireadair an toiseach gus an leugh a shìolachadh, an uair sin a chur an cèill mar ùine-chùil. Thèid mearachd gu tur nuair a thèid re-imearsa taobh a-staigh future air a dràibheadh fhèin.
- A' cur `Clock` agus `LocalSpawn` an gnìomh; bidh an sgriosadair a' dùnadh nan comharran, a' cur air cùl nan gnìomhan, a' tighinn còmhla ris na snàithlean-obrach agus a' leigeil an draibhear saor ann an òrdugh stèidhichte.

Tha `SystemClock` a' cleachdadh `Instant` mar phoinnte-tùs, le leugh nanosecond aon-eagrach, gun ùine dhormaidh siostam, fo `std` a-mhàin. Air nò-gan-bhùth, thèid don neach-gairm `Clock` fhèin a chur tro `with_clock`.

### Co-theacsa ceinn agus gnìomhan

Tha `CoreContext` a' cumail a' chiudha deiseil, clàr nan gnìomhan gnìomhach, a' chuibhle-nì, bogsa a-steach tiogaidean thar-cheann agus an linne bacaidh.

- `new`, `with_now_ns`: a' cruthachadh bho neoni no bho leughadh a chaidh a thoirt seachad.
- `enter`: a' dol a-steach don cho-theacsa gus an tèid an neach-dìon a sgrios; tha `spawn` a' gintinn ghnìomhan.
- `drive_budget`, `drive_until_idle`, `drain_remote`: a' cur a-mach aon bhuidseat cho-obrachail, a' ruith gus am bi e fionn, no a' làimhseachadh tiogaidean cèin a-mhàin.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: aiseag is sgrùdadh slèas-ama; tha `next_deadline_ns` a' leughadh càchais a thèid a shìolachadh gach uair a thathas a ceangal, a sgur no a aiseag, is cha bhi an sgrùdadh fhèin a' toirt an cuileag-ama a-mach.
- `next_slab_reclaim_ns`: an ath cheann-latha 1 Hz airson cruinneachadh saor slat-teircean, air a thilleadh a-mhàin nuair a tha blocaan càchais ann.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; chan eil `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ann ach fo `std`.

Tha an sgioba deiseil air a stiùireadh le `CoreContext::drive_budget` agus `has_queued`; tha `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` agus `clear` nam mion-fhiosrachadh structair taobh a-staigh a’ crate. Tha `drive_budget` a’ tilleadh `DriveStat { polled, has_more }`. Tha `COOP_BUDGET` na bhuidseat co-obrachail poblach; chan eil comas na cuairte, crìoch nan leughaidhean LIFO an dèidh a chèile no na cruthan stèidhichte air an ainmeachadh a-muigh, ach ’s e cunbhalan structair taobh a-staigh a’ crate a th’ annta.

Tha `spawn_local` is `try_spawn_local` a' cur teirceanan air bhog don cho-theacsa a tha an-dràsta air tighinn a-steach, is tha `yield_now` a' fàg aon turas is a' cur òrdugh a-rèir air an deagh-fheadhainn FIFO. Tha `RawTask` a' toirt seachad sgèith, sguir, cur-à-bhog is ceangal aig ìre teircean; tha `TaskSched` na chonradh sgèith a bheir teircean a-mach, is tha `TaskHdr` na phrìomh 56 bheata seasmhach, is tha `current_owner_id` a' tilleadh àireamh-innle an treid an-dràsta.

Tha teircean tagh a bhios a' feitheamh air `JoinHandle<T>` air an cuairteachadh air an deagh-fheadhainn FIFO le fios crìochnachaidh seach slat cur-à-bhog mu dheireadh: gu tric bidh teirceanan co-ìre a chaidh a chrìochnachadh a' crìochnachadh sa chearball a tha sin, is bidh a' ruith an t-saighdeir an toiseach a' blocaich a-rithist air a dh'fhaighinn. Tha `JoinHandle<T>` a' cur `Future<Output = ExecResult<T>>` an gnìomh, fo `std` is e `io::Result<T>` an t-ainm-eile, is fo nò-gan-bhùth is e `hio_trait::IoResult<T>` gun roinn; tha `is_finished`, `cancel`, `detach` is `abort` air an solair. Tha `JoinResultExt` a' toirt `exec_error`, `is_cancelled`, `is_panicked` is `unwrap_or_cancel` air toradh, gus am faigh sguir is uasal eadar-dhealachadh.

### Ùineachadh

Tha `TimerWheel` na chuibhle-ùine bhìteaigeach ceithir-ìre; còmhdhaichidh `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` agus `next_deadline_ns` ceangal, cur às, adhartachadh agus ceasnachadh; tha `SLOT_CNT` agus `WHEEL_SPAN` nan cunbhalan structair taobh a-staigh a’ crate, agus tha `NS_PER_TICK` na sgèile bhunaiteach phoblach, agus `NS_PER_TICK_NZ` na sheòrsa `NonZeroU64` aice airson togairlichean sgèile; tha `tick_ns` agus `span_ns` a’ cur fios air sgèile obrachaidh agus an ùine as fhaide a ghabhas riochdachadh. Tha `WHEEL_SPAN` an-còmhnaidh air a chunntadh a rèir sgèile (2²⁴ ìrean), agus mar sin `span_ns = WHEEL_SPAN × tick_ns`: leis an roghainn bhunaiteach 1 ms, mu 4.7 uair a thìde; aig 250 µs, mu 70 mionaid; agus aig 125 µs, mu 35 mionaid.

Tha `sleep` is `sleep_until` a' tilleadh `Sleep` le `TimerNode` còmhdaichte, gun cuimhne air a roinn; thèid an nòd a thogail an-àite aig ciad sheòladh, mar sin bidh `Timeout` far a bheil an future a-staigh deiseil is nach eil air seòladh a sgrìobhail mìneachadh ùine-chuir a-mhàin, gun nòd a thogail, is bidh `node` a' tilleadh `None` mus tèid seòladh. Tha `timeout` is `timeout_at` a' tilleadh `Timeout<F>`, is thèid `Elapsed` a chur air aithris nuair a ruitheas an ùine; tha `interval` a' tilleadh `Interval`, is tha `tick` a' gluasad a-rèir chearcall is a' leum thar cheann-latha còmhdach. Gabhaidh `Deadline` `Instant` (gu `std` a-mhàin) no leugh nanosecond.

`register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` a’ dèiligeadh ri easgan ath-chuairteachaidh 1 Hz a thèid a chur a-steach don cho-theacsa, le eadar-ama `RECLAIM_INTERVAL_NS`; tha `TimerStat { fired, reclaimed }` a’ cur fios air an àireamh de phuingean a chaidh a ghnìomhachadh agus an àireamh de dh’easgan a chaidh a ruith ann an aon adhartachadh. Thèid clàradh a dhèanamh sa cho-theacsa a chaidh a-steach aig àm a’ ghairm, no sa cho-theacsa ainmichte le `Executor`/`CoreContext`; tha an `ReclaimId` a thèid a thoirt air ais a’ clàradh a’ cho-theacsa-sealbhaidh agus iuchair shloc le ginealach, agus chan eil e `!Send`: nuair a thèid a thoirt às, thèid sgrùdadh a dhèanamh air an t-sealbhadair a-mhàin, gun bhuaidh bho dè an co-theacsa a tha air a dhol a-steach an-dràsta; ma thèid an t-sealbhadair a sgrios, thèid `false` a thoirt air ais.

Bidh `WeakReclaim<T>` a' leasachadh `Rc<T>` gu iuchair lagh an uairsin a' clàradh; cha dhèan buid a' ghillidh beatha an seilbhiche fada: air gach buid, chan eile i a' feuchainn a leasachadh ach aon uair, nuair a tha an seilbhiche air a chur à seachd bidh i na ghnìomh gun aomach, `is_alive` agus `has_reclaim` a' cur air ais `false` a-mach, bidh an luibh fhalamh a' seasamh gun chrìoch stèidh air an sin. Bidh `new` a' pacadh an seilbhiche, bidh `is_alive` a' sealltainn an beatha gu dìreach.

### Linne bacaidh

Tha an lobhta-blocach gu lèir fon feart `std`. Chan eil `BlockingPool` a' cruthachadh a' chiad treid-obrach ach aig ciad `spawn`, is thèid treid a falbh gu tur nuair a ruitheas `idle_timeout`.

- `new(cfg)`, `with_wake(cfg, wake)`: a' cruthachadh linn a rèir a' chumraich, bidh an dàrna cuid a' toirt goirèid aghaidh na luibhe.
- `spawn`: a' cur a-steach dùnadh agus a' tilleadh `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: a' coimhead air cunntasan no a' dùnadh na linne.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ùir stannardach `DEFAULT_MAX_THREAD`, saor stannardach `DEFAULT_IDLE_TIMEOUT`; is e `worker_init` croch a chithear aon uair ro chiad teircean gach treid-obrach, gun obair mar làthair, is faodaidh foirmealachd a chleachdadh gus ceangal cridh-ìomhaigh-lùth no QoS cùl-raon a shuidheachadh.
- Tha `BlockingHandle` a' cur `Future<Output = io::Result<R>>` an gnìomh, a' toirt seachad `is_finished`, `cancel` agus `abort`; ma thèid an làmh a thilgeil air falbh, thèid an gnìomh a chur air cùl sa bhad.
- `spawn_blocking` agus `try_spawn_blocking`: a' cur dùnadh a-steach don cho-theacsa a chaidh a dhol a-steach aige an-dràsta.

### Dùsgadh thar-cheann agus mearachdan

Tha `WakeDrainQueue` mar bhogsa còmhragan taobh an t-sreang-seilbhiche, bidh `set_remote_wake` a' cur anagh air goirèid aghaidh na luibhe; `WakeReturn` mar làmh-pròdair a chaidh a thoirt don t-sreang ciar.

Thèid ticheadh thar chridheachan a chur dìreach gu comharradh-bogsa-pòsta an t-sgrìobhainn ghnìomh, gun a dhol tro chlàr-clàraidh sam bith no gun glas a chleachdadh; thèid am bogsa-pòsta ath-chleachdadh a rèir ginealaich, agus thèid ticheadh a tha leis an ginealach mearachdach a thoirt air ais don neach-stiùiridh mar a tha e, agus mar sin cha sgrìobh dùsgadair fadalach a-steach don cho-theacsa ùr; nuair a thèid co-theacsa a sgrios, thèid am bogsa-pòsta a thoirt air ais don phuing ath-chleachdaidh taobh a-staigh a’ phrògraim, seach a thoirt às.

Tha `ExecError` a' cur eadar-dhealachadh air sguir teircean, uasal teircean, uirmeair a dhìth, is uirmeair air a dhùnadh; fo `std` thionndaidhidh gu `std::io::Error`, fo nò-gan-bhùth gu `hio_trait::IoError`, le adhbhar sònraichte air a chodachadh ann an raon còd-siostam tùsail, gus am faigh `JoinResultExt` fhathast sguir is uasal a chur an eagar. Tha `TaskWakeRef` a' cumail làimhseach 8 bheata gun atom, is tha `TaskHdr` a' cumail 56 bheata, càraidean le `assert_size!` aig ùine-tomhais.

## Mion-sgiobachadh an Deuchainn Coileanaidh

${ ./bench/detail.md }
