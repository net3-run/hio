[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Croílár sceidealaithe aon-chroí de hio. Glanann snáithe óstáin amháin ar chroí eisteachta, agus tá gach tasc, ciorcal réidh, roth ama agus linéal bacaithe ag an snáithe seo; ní ghlantar an bealach te sceidealaithe, agus ní fhorghníomhaítear aon ordú atá atomach.

Cuireann sé trí rud ar fáil do na sraitheanna uile: cruthú agus dlúithe tascanna, dlúithe tascanna de réir na teidime deiridh, agus seachadadh gcur isteach bacaithe chuig snáitheanna lasmuigh den chroí. Déantar imeachtaí críochnaithe a thabhairt isteach ag an tiomáint iarrthóra, ionas gur féidir leis an gcroílár céanna a bheith ag rith ar thiomáintí ardáin fíor nó ar chúlraí tástála deimhnitheacha atá i memori amháin.

## Príomhgnéithe

- Comhaireamh tagartha atá claonta: úsáideann ceann tasc 56 chlóimh comhaireamh cuinge de ghnáth ar an snáithe úinéireachta, agus ní hionann agus comhaireamh iargúlta ach do mhodhanna dlúithe a chlónaíonn idir croíláir; is léamh agus scríobh de ghnáth iad dlúithe, clónáil agus scaoileadh áitiúla.
- Ní gá go gcoimeádann tasc tagairt: ní thaifeadann tascanna a dhéantar trí chomhthéacs croí ach an snáithe a bhfuil siad ag seo agus uimhir an chomhthéacs; tá comhaireamh tagartha amháin níos lú ag gach ceann le chéile le cruthú agus le scaoileadh. Ní fhaightear an bosca ionchuir ach de réir uimhreach nuair a fhreagraíonn na ticéid.
- Ciorcal réidh le scéal nialasach: ciorcal seasta 2 KB atá i gcónaí i mbac-chóireála cinéil, áit ar leith le láriona dlúithe is déanaí agus srait inmheánach sár-réimse a athúsáideann réimsí an cheann tasc; tar éis don mhargadh a bhogadh cúl, filleann an ciorcal ar a úsáid seasta.
- Am le teorainn sheasta: roth ama le léaráid bith, ceithre leibhéal le 64 socail, a thagann go 4 KB ar fad; fhaightear an teidim deiridh seo trí rothlú na léaráide bithe agus comhaireamh amháin ar an nGeneartha nialasach, agus seasann gach socal folamh.
- Athchúrsáil memóra folamh: cloig athchúrsála 1 Hz a leanann céim an chiorcal; is féidir le táblai socail, linéal coimeádán nó tiomáintí an memóra fhisiciúil folamh a thabhairt ar ais gan tasc ama a bhunú go speisialta.
- Linéal bacaithe a thosú go lagéar: ní chruthaítear snáithe oibriúcháin ach nuair a bhíonn an chéad tasc bacaithe ann; tar éis teorainn ama folamh, fágann an snáithe post é féin, agus ní fhanann aon snáithe ar croíláir nach n-úsáideann an chumas bacaithe.
- Dúnadh in eagar: dúnann an execútálaí dlúithe bonn ar dtús, ansin cuireann sé tascanna gníomhacha ar ceal, glanann sé an roth ama, aghaidh leis an snáithe oibriúcháin, agus scaoileann sé an tiomáint i ndeireadh na bhfear; ní bhaineann dlúithe déanach ach le comhartha atá dúnta cheana.

## Fáillíocht comhaid

| Comhad                  | Inneall                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Forléargas pacáiste agus onnmhairiú comhéadan oscailte.                                                  |
| `src/task.rs`           | Ceann tasc, comhaireamh tagartha claonta, meaisín stát agus lámhleabhar tasc scéal.                      |
| `src/waker.rs`          | Tábla dlúithe cosán dóigh, mhodh dlúithe a thógtar ar iasacht agus bosca ionchuir ticéad idir chroíláir. |
| `src/queue.rs`          | Ciorcal réidh, srait sár-réimse, buiséad comhoibrithe agus comhthéacs croí.                              |
| `src/timer.rs`          | Roth ama, gaol bacaithe agus neamhghaol, am cairteach agus cloig athchúrsála.                            |
| `src/blocking.rs`       | Linéal snáithe bacaithe atá á chruthú de réir riachtanais agus a fhágann an post nuair atá sé folamh.    |
| `src/exec.rs`           | Ciorcal execútálaí, clog an chórais agus ord dúnadh.                                                     |
| `src/join.rs`           | Lámhleabhar ceangail tasc agus síneadh thorthaí.                                                         |
| `src/error.rs`          | Cúis theip tasc.                                                                                         |
| `examples/exec_loop.rs` | Taispeáint iomlán: tascanna a chruthú, folaiú, am a shocrú, bacadh agus glantachán le linn dúnadh.       |

## Úsáid agus comhéadan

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

Féach ar `examples/exec_loop.rs` le haghaidh taispeána iomlán, atá á rith ar chúlra tástála deimhnitheach.

## Comhéadan

### An Execútálaí

Baineann `Executor<D, C = SystemClock>` comhthéacs croí agus tiomáint le chéile.

- `new`, `with_driver_clock`, `with_clock`: tógtar iad le clog an chórais, clog an tiomáinti féin, nó clog ar bith, faoi seach.
- `driver`, `ctx`, `local_wake`, `enter`: fáil ar an tiomáint, comhthéacs croí, lámhleabhar dlúithe ciorcal, nó dul isteach i gcomhthéacs.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: tascanna a chruthú, gcur isteach bacaithe a chomhlánú, agus a shocruithe a shocrú sula gcruthaítear an linéal.
- `register_reclaim`, `unregister_reclaim`: cloig athchúrsála 1 Hz a chur leis nó a bhaint de.
- `block_on`: tarchur ar an bhfíseach fuaite. Gach cuairt, glan na bileoga idirchearnacha ar dtús, bealach ar an gcaolamaire ama agus ar an bplean giniúna, ginearálta buiséid choigigh amháin; bealach tapa amháin cherna ag dul láithreach chuig an gcéad chéad cheann eile nuair a bhfuil oibre sa chúis áitiúil, sna bileoga ag feitheamh nó sa cuimseach ar fhíseach fuaite, ní fhéitear ach nuair a bhfuil na trí ar fad folamh. Nuair nach bhfuil aon spriocghnéas agus go bhfuil `has_dirty_reclaim()` breagach, cuir isteach `None` chun blocaigh gan teorainn; ar an gcéad chéad chéad, feithimh teoranta de réir spriocghnéas is gaire. Níl an tonna a chéad chéad cheann áitiúil ach uimhir dhlíth; ní scríobh an cuais réidh. Má dhéantar iontráil arís laistigh d'físeach fuaite féin, botún díreach.
- Cuireann sé `Clock` agus `LocalSpawn` i bhfeidhm; dúnann sé na comharthaí, cuireann sé tascanna ar ceal, aghaidh leis an snáithe oibriúcháin agus scaoileann sé an tiomáint i gcomhthéacs dólaim díghéar.

Úsáideann `SystemClock` `Instant` mar bhunús, léiríonn léamha i nanosoicind mhonaileach, agus diúltaíonn sé do am codlata an chórais.

### Comhthéacs Croí agus Tascanna

Coimeádann `CoreContext` ciorcal réidh, tábla tascanna gníomhacha, roth ama, bosca ionchuir ticéad idir chroíláir agus linéal bacaithe.

- `new`, `with_now_ns`: tógtar iad ó thosaigh zero nó ó léamh a sholáthraítear.
- `enter`: dul isteach i gcomhthéacs go dtí go mbíonn gléas diolamaithe; tascanna a chruthú le `spawn`.
- `drive_budget`, `drive_until_idle`, `drain_remote`: buiséad comhoibrithe a fhorghníomhú, rith go dtí folacht, nó próiseáil ticéad iargúlta amháin.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: an líne ama a bhogadh agus a fhiosrú.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

Is ciorcal réidh le scéal nialasach `ReadyQueue`, a sholáthraíonn `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` agus fiosrú faoi fhad; tugann `drive_budget` `DriveStat { polled, has_more }` ar ais. Tugtar cur scéal ar an bhfoirm seasta le hurlamanna `L1_RING_CAP`, `LIFO_STREAK_MAX` agus `COOP_BUDGET`.

Cruthaíonn `spawn_local` agus `try_spawn_local` tascanna go dtí an comhthéacs atá istigh faoi láthair, agus tugann `yield_now` folaiú uair amháin, ag tabhairt athsocraithe chuig an deireadh FIFO. Soláthraíonn `RawTask` agus `LocalWakeHandle` sceidealú, cealú, dlúithe agus ceangal ag leibhéal an tasc; is conradh sceidealaithe atá á iompar ag an tasc é `TaskSched`, is ceann tasc seasta 56 chlóimh é `TaskHdr`, agus tugann `current_owner_id` uimhir an úinéara don snáithe atá ann faoi láthair ar ais.

Cuireann `JoinHandle<T>` `Future<Output = io::Result<T>>` i bhfeidhm, ag soláthraí `is_finished`, `cancel`, `detach` agus `abort`. Soláthraíonn `JoinResultExt` `exec_error`, `is_cancelled`, `is_panicked` agus `unwrap_or_cancel` ar thorthaí, rud a chuireann ar chumas cealú agus eagla a phróiseáil ar leith.

### Am

Is roth ama le léaráid bith ceithre leibhéal `TimerWheel` é, agus clúdaíonn `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` mонтор, aistríú, bogadh agus fiosrú; tugtar cur scéal ar a scóib seasta le hurlamanna `TOTAL_SLOT`, `WHEEL_SPAN` agus `NS_PER_TICK`.

Tugtar `Sleep` le `TimerNode` ann ar ais le `sleep` agus `sleep_until`, gan memóra a shannadh; tugtar `Timeout<F>` ar ais le `timeout` agus `timeout_at`, agus tuairisceoidh sé `Elapsed` ar mhoill; tugtar `Interval` ar ais le `interval`, agus bogann `tick` de réir an chlib agus déanann sé scóib a shéanadh. Glacann `Deadline` le `Instant` nó le léamha i nanosoicind.

Rialaíonn `register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` cloig athchúrsála 1 Hz a téann isteach sa chomhthéacs, le cicil de `RECLAIM_INTERVAL_NS`; cuireann `TimerStat { fired, reclaimed }` in iúl líon na nduineadh a bhíonn i bhfeidhm agus líon na gcloch a fhorghníomhaítear i bogadh amháin.

### Linéal bacaithe

Ní chruthaíonn `BlockingPool` an chéad snáithe oibriúcháin ach ag an gcéad `spawn`, agus fágann snáitheanna a bhíonn folamh níos faide ná `idle_timeout` an post é féin.

- `new`, `with_wake`: tógtar iad gan sruth dlúithe ciorcal, nó le sruth dlúithe ciorcal.
- `spawn`: cumradh bacaithe a chomhlánú agus `BlockingHandle<R>` a thabhairt ar ais.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: línte a fhiosrú nó an linéal a dhúnadh.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: teorann gnáth `DEFAULT_MAX_THREAD`, agus gnáth-folamh `DEFAULT_IDLE_TIMEOUT`.
- Cuireann `BlockingHandle` `Future<Output = io::Result<R>>` i bhfeidhm, ag soláthraí `is_finished`, `cancel` agus `abort`; má fhágtar an lámhleabhar, cuirtear an tasc ar ceal.
- `spawn_blocking` agus `try_spawn_blocking`: cumradh bacaithe a chomhlánú go dtí an comhthéacs atá istigh faoi láthair.

### Dlúithe idir chroíláir agus earráidí

Is bosca ionchuir ticéad ag an snáithe úinéireachta é `WakeDrainQueue`, agus cuireann `set_remote_wake` sruth dlúithe ciorcal i bhfeidhm; is lámhleabhar táirge a thugtar do snáithe iargúlta é `WakeReturn`; is mhodh dlúithe é `WakerRef` a thógtar ar iasacht, gan an comhaireamh a mhéadú.

Cláraítear bosca ionchuir gach comhthéacs croí i dtábla clárúcháin cinéil de réir an snáithe úinéireachta agus uimhir an chomhthéacs; ní fhaightear an lámhleabhar táirge ach de réir uimhreach nuair a fhreagraíonn an tasc na ticéid. Ní fhuascailtear é ach nuair a dhúntar an bosca ionchuir, agus scaoileann an t-asbheannach ticéad déanach in áit.

Cuireann `ExecError` cealú tasc, eagla tasc, easnamh execútálaí, agus dúnadh an execútálaí ar leith, agus is féidir é a aistriú go `std::io::Error`.
