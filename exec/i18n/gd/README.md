[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Kernel clàrsachaidh aon-niúclach aig hio. Tha aon snàithlean siostaim-obrachaidh a' gabhail seilbh air aon chridhe gnìomhachaidh; 's ann leis an t-snàithlean sin a tha na gnìomhan, a' chiudha deiseil, a' chuibhle-nì agus an linne bacaidh uile, agus chan eil glasan air an t-slighe theth clàrsachaidh, agus chan eilear a' leigeil a-mach stiùiridhean adamhach.

Bheir e trì rudan don t-sreath shuas: cruthachadh is dùsgadh ghnìomhan, dùsgadh ghnìomhan a rèir a' cheann-là, agus toirt ghairmean bacaidh do shnàithleanan taobh a-muigh a' chridhe. Thèid tachartasan crìochnachaidh a chur a-steach le draibhear an neach-gairm, mar sin faodaidh an aon kernel ruith air draibhear àrd-ùrlair fìor agus air cùl-taic deuchainn cinnteach cuimhne-a-mhàin.

## Prìomh fheartan

- Cunntadh iomraidh claonta: tha ceann gnìomha 56 beite a' cleachdadh cunntadh àbhaisteach air snàithlean an t-sealbhadair; chan eil ach dùisgeadair a chaidh a chlònadh thar-cheann a' gabhail a' chunntais chèin; tha dùsgadh, clònadh agus leigeil saor ionadail uile nan leughaidhean/scrìobhaidhean àbhaisteach.
- Chan eil gnìomh a' cumail iomraidh: chan eil gnìomh a thèid a ghintinn tro cho-theacsa ceinn a' clàradh ach an t-snàithlean agus àireamh a' cho-theacsa a bhuineas dha; mar sin tha aon chunntas iomraidh nas lugha aig gach cruthachadh agus leigeil saor; chan fhaighear am bogsa a-steach ach nuair a thilleas an tiogaid, agus an uair sin a rèir na h-àireimh.
- Ciudha deiseil gun riarachadh: tha fàinne stèidhichte 2 KB a' fuireach gu maireannach ann an cache L1, a bharrachd air sloc an dùisgidh as ùire agus liosta-cheangail thar-shruth ionnsaigheach a bhios ag ath-chleachdadh raointean ceinn gnìomha; às dèidh don mhullach-thuile traogh, tillidh a' chiudha chun an àite stèidhichte.
- Ùineachadh aig ùine sheasmhach: tha cuibhle-nì ceithir-ìrean le 64 sloc de bitmap a' gabhail 4 KB gu lèir; lorgar an ath cheann-là ann an aon cheum le cuairteachadh a' bhiot-mapa agus cunntadh nan neamhan aig deireadh, agus thèid seachad air a h-uile sloc falamh.
- Ath-ghleidheadh cuimhne fionn: bidh dubhan ath-ghleidhe 1 Hz a' gluasad air adhart leis an lùib; faodaidh clàran-sloc, linneachan-tasgaidh no draibhearan a chleachdadh gus cuimhne fhiosaigeach fhionn a thilleadh, gun ghnìomh ùine shònraichte.
- Linne bacaidh leisg-tòiseachaidh: 's ann aig a' chiad ghnìomh bacaidh a thèid snàithlean-obrach a chruthachadh; às dèidh an ùine fhuirich fhionn, falbhaidh an snàithlean leis fhèin; chan fhàg cridheachan nach cleachd comas bacaidh snàithlean sam bith air fhàgail.
- Dùnadh ann an òrdugh: bidh an neach-gnìomhachaidh a' dùnadh na freumh-dhùisg an toiseach, an uair sin a' cur air cùl ghnìomhan gnìomhach, a' glanadh na cuibhle-nì, a' tighinn còmhla ris na snàithlean-obrach, agus mu dheireadh a' leigeil an draibhear saor; cha bhuail dùsgadh fadalach ach comharra a tha dùinte mar-thà.

## Cruth nam faidhle

| Faidhle                 | Susbaint                                                                                              |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Geàrr-chunntas na pacaise agus às-mhalairt nan eadar-aghaidhean poblach.                              |
| `src/task.rs`           | Ceann gnìomha, cunntadh iomraidh claonta, inneal-stàite agus làmh gnìomha amh.                        |
| `src/waker.rs`          | Clàr dùisgidh dà-shligheach, dùisgeadair air iasad agus bogsa a-steach tiogaidean thar-cheann.        |
| `src/queue.rs`          | Cearcall deiseil, liosta-cheangail thar-shruth, buidseat co-obrachail agus co-theacsa ceinn.          |
| `src/timer.rs`          | Cuibhle-nì, bun-stuthan cadail is ùine-dheth, ùineachadh ràitheil agus dubhan ath-ghleidhe.           |
| `src/blocking.rs`       | Amar snàithleach bacaidh a thèid a chruthachadh air iarrtas agus a dh'fhalbhas nuair a bhios e fionn. |
| `src/exec.rs`           | Lùb an neach-gnìomhachaidh, gleoc an t-siostaim agus òrdugh dùnaidh.                                  |
| `src/join.rs`           | Làmh ceangail gnìomha agus leudachadh toraidh.                                                        |
| `src/error.rs`          | Adhbharan fàillighe gnìomha.                                                                          |
| `examples/exec_loop.rs` | Taisbeanadh slàn: gintinn ghnìomhan, leigeil seachad, ùineachadh, bacadh agus glanadh aig dùnadh.     |

## Cleachdadh agus eadar-aghaidh

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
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
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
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

Tha `Executor<D, C = SystemClock>` a' ceangal co-theacsa ceinn agus draibhear ri chèile.

- `new`, `with_driver_clock`, `with_clock`: a' togail le gleoc an t-siostaim, gleoc an draibheir fhèin no gleoc sam bith, fa leth.
- `driver`, `ctx`, `local_wake`, `enter`: a' faighinn air ais an draibhear, co-theacsa ceinn, làmh dùisgidh na lùib, no a' dol a-steach don cho-theacsa.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: a' gintinn ghnìomhan, a' cur a-steach dùnadh bacaidh, agus a' suidheachadh rèiteachadh na linne mus tèid a cruthachadh.
- `register_reclaim`, `unregister_reclaim`: a' cur ris no a' toirt air falbh dubhan ath-ghleidhe 1 Hz.
- `block_on`: Draibheas e an t-tighinn-far fhrèumh. Anns gach cuairt: glan na cìtean eadar-theip an toiseach, adhartsaich a' chuart-fuine is a' bhiatadh ath-tharraing, agus cuir a-steach buidseit co-obrachaidh aon chuairt; air an slaighe-luath aon-theip, nuair a tha ciùin sa bheulaigean, cìtean air an dàimh no bud fhrèumh fhathast aig obair, thèid a-steach don chuart san dèidhinn gu dìreach – chan eil e a' fan ach nuair a tha an triùir falamh. Gun chuart-fuine is `has_dirty_reclaim()` air an draibheadair ceàrr, cuir a-steach `None` airson blacadh gun chrìoch; ma tha, fan cuingealaichte a rèir an t-mullach-fuaidh as fhaisge. Chan eil a' dhearbhadh ciùin-falamh sa bheulaigean ach a' leughadh àireamhachadh faide, chan e sganadh na fairic deiseil. Ma bhi a' togal a-steach san t-tighinn-far a tha e a' draibheadh fhèin, gheibh e mearachd dìreach.
- A' cur `Clock` agus `LocalSpawn` an gnìomh; bidh an sgriosadair a' dùnadh nan comharran, a' cur air cùl nan gnìomhan, a' tighinn còmhla ris na snàithlean-obrach agus a' leigeil an draibhear saor ann an òrdugh stèidhichte.

Tha `SystemClock` a' cleachdadh `Instant` mar thùs; 's e luach monotoneach ann an nana-diogan a th' anns an leughadh, agus tha ùine cadail an t-siostaim air a dùnadh a-mach.

### Co-theacsa ceinn agus gnìomhan

Tha `CoreContext` a' cumail a' chiudha deiseil, clàr nan gnìomhan gnìomhach, a' chuibhle-nì, bogsa a-steach tiogaidean thar-cheann agus an linne bacaidh.

- `new`, `with_now_ns`: a' cruthachadh bho neoni no bho leughadh a chaidh a thoirt seachad.
- `enter`: a' dol a-steach don cho-theacsa gus an tèid an neach-dìon a sgrios; tha `spawn` a' gintinn ghnìomhan.
- `drive_budget`, `drive_until_idle`, `drain_remote`: a' cur a-mach aon bhuidseat cho-obrachail, a' ruith gus am bi e fionn, no a' làimhseachadh tiogaidean cèin a-mhàin.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: a' putadh na h-ùine air adhart agus a' ceasnachadh na loidhne-ùine.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

'S e `ReadyQueue` ciudha deiseil gun riarachadh, a' toirt seachad `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` agus ceist fhaid; bheir `drive_budget` air ais `DriveStat { polled, has_more }`. Tha an cruth stèidhichte air a mhìneachadh leis na seasmhaichean `L1_RING_CAP`, `LIFO_STREAK_MAX` agus `COOP_BUDGET`.

Bidh `spawn_local` agus `try_spawn_local` a' gintinn ghnìomhan a-steach don cho-theacsa a chaidh a dhol a-steach aige an-dràsta; bheir `yield_now` seachad aon uair agus a' cur an ath-òrdachaidh gu ceann FIFO. Bheir `RawTask` agus `LocalWakeHandle` clàrsachadh, cur air cùl, dùsgadh agus ceangal aig ìre gnìomha; 's e `TaskSched` an cùmhnant clàrsaire a bhios gnìomh a' giùlan, agus 's e `TaskHdr` ceann gnìomha stèidhichte de 56 beite; bheir `current_owner_id` air ais àireamh an t-sealbhadair den t-snàithlean làithreach.

Tha `JoinHandle<T>` a' cur `Future<Output = io::Result<T>>` an gnìomh, agus a' toirt seachad `is_finished`, `cancel`, `detach` agus `abort`. Air an toradh, bheir `JoinResultExt` seachad `exec_error`, `is_cancelled`, `is_panicked` agus `unwrap_or_cancel`, a' leigeil le cur air cùl agus panic a bhith air an làimhseachadh air leth.

### Ùineachadh

'S e `TimerWheel` cuibhle-nì ceithir-ìrean le bitmap; tha `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` a' còmhdach armachadh, di-ghnìomhachadh, putadh air adhart agus ceasnachadh; tha `TOTAL_SLOT`, `WHEEL_SPAN` agus `NS_PER_TICK` a' mìneachadh a sgèile stèidhichte.

Tha `sleep` agus `sleep_until` a' tilleadh `Sleep` le `TimerNode` na bhroinn, gun riarachadh cuimhne; tha `timeout` agus `timeout_at` a' tilleadh `Timeout<F>`, agus bidh ùine-dheth ag aithris `Elapsed`; tha `interval` a' tilleadh `Interval`, agus bidh `tick` a' putadh air adhart a rèir na h-ùine agus a' leum thairis air buillean a chaidh an cruinneachadh. Gabhaidh `Deadline` ri `Instant` no leughadh nana-diogan.

Tha `register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` a' stiùireadh dubhan ath-ghleidhe 1 Hz a thèid a chur a-steach don cho-theacsa, leis an ùine `RECLAIM_INTERVAL_NS`; bheir `TimerStat { fired, reclaimed }` cunntas air an àireamh de nòdaichean a chaidh am bualadh agus de dhùbhan a chaidh an cur an gnìomh ann an aon cheum air adhart.

### Linne bacaidh

Tha `BlockingPool` a' cruthachadh a' chiad snàithlean-obrach a-mhàin aig a' chiad `spawn`; bidh snàithlean a bhios fionn nas fhaide na `idle_timeout` a' falbh leis fhèin.

- `new`, `with_wake`: a' cruthachadh gun no le stòr dùisgidh na lùib.
- `spawn`: a' cur a-steach dùnadh agus a' tilleadh `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: a' coimhead air cunntasan no a' dùnadh na linne.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: a' chrìoch àbhaisteach `DEFAULT_MAX_THREAD`, an ùine fhuirich àbhaisteach `DEFAULT_IDLE_TIMEOUT`.
- Tha `BlockingHandle` a' cur `Future<Output = io::Result<R>>` an gnìomh, a' toirt seachad `is_finished`, `cancel` agus `abort`; ma thèid an làmh a thilgeil air falbh, thèid an gnìomh a chur air cùl sa bhad.
- `spawn_blocking` agus `try_spawn_blocking`: a' cur dùnadh a-steach don cho-theacsa a chaidh a dhol a-steach aige an-dràsta.

### Dùsgadh thar-cheann agus mearachdan

'S e `WakeDrainQueue` bogsa a-steach nan tiogaidean air taobh snàithlean an t-sealbhadair; tha `set_remote_wake` a' stàladh an stòir dùisgidh na lùib; 's e `WakeReturn` làmh an riochdaire a thèid a thoirt do shnàithleanan cèin; 's e `WakerRef` dùisgeadair air iasad nach meudaich an cunntas.

Tha bogsa a-steach gach co-theacsa ceinn air a chlàradh anns a' chlàr-chiùrr roinnte a rèir snàithlean an t-sealbhadair agus àireamh a' cho-theacsa; chan eilear a' lorg làmh an riochdaire a rèir na h-àireimh ach nuair a bheir gnìomh tiogaid air ais. Cha tèid am bogsa a-steach a chur às a' chlàr ach nuair a thèid a dhùnadh; bidh tiogaidean fadalach air an leigeil saor san àite leis an neach-cuir.

Tha `ExecError` a' dèanamh eadar-dhealachadh eadar cur air cùl gnìomha, panic gnìomha, executor a dhìth agus executor a chaidh a dhùnadh mar-thà, agus faodar a thionndadh gu `std::io::Error`.
