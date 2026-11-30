[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Kernela nav-berxwedana tek-kernê ya hio. Hila OSek bi temamî serkeftina yek navberxwedanê bi xwe dike; kar, rêzikên amadebûyî, çerxên demjimêrê û holên girtî her wiha bi vê hilayê ve girêdayî ne. Rêya germ a nav-berxwedanê qûfan nanexwîne û ne fermandarên atomîk jî naderê.

Ji qereba serî ve sê tiştan pêşkêş dike: çêkirin û vexwendina kar, vexwendina kar li gorî dema dawî, û dayîna bîrînên girtî bo hilên derveyî kernek. Rûdawanên temamkirinê ji aliyê drîvera bi kar tîner ve têne birîn, lewma heman kernel hem li ser drîvera platforma rastîn kar dike, hem jî li ser paşxaneya ceribana diyarkirî ya tena bîran.

## Taybetmendiyên sereke

- Hejmartina referansê ya şaşxwestî: Sereka karekî ya 56 bayê di hila bi kar tînerê de hejmarbûna asayî bikar tîne; tena vexwînerên klonkirî yên navberkern li ser hejmarbûna dûr diçin. Vexwandin, klonkirin û berdanîna cihê tena xwendin û nivîsandina asayî ne.
- Kar referansê nagirin: Karên bi navxeyna kernek ji ber çêkirinê tena hila bi kar tîner û hejmarên navxeynê toliya dikin; çêkirin û berdanîn her yek carekî hejmartina referansê kêm dike; sandoka dîl tena dema şîret vedigere li gorî hejmarê lêgerînê dike.
- Rêzika amadebûyî ya bê daxwaz: Xeleka 2 KB ya sabît her dem di bîra yekem de mayî ye; carekî din tena yek slotê vexwandina dawî û rêzeke derve ya li gorî qadên sereka karekî heye; dema lêkçûnê derbas bibe, rêzika dîsa li xala sabît vedigere.
- Demjimêra dema neguher: Çerxa demjimêrê ya çar-qatî ya 64 slotan û nexşeya wê bi tevahî 4 KB digire; dema dawî ya paşîn bi zivirîna nexşeyê û hejmartina sifirên dawî carekî tê dîtin, slotên vala hemû tê derbas kirin.
- Vegertandina bîra vala: Çavkaniya vegertandina 1 Hz bi çerxeke karê re pêş ve diçe; tabloya slotan, hoka tamponê an drîver dikare bi vê ve bîra fîzîkî ya vala vegere, bêyî karekî demjimêrê yê serbixwe.
- Hoka girtî ya dereng dest pê kirin: Hila karê girtî yê yekem tena dema çêbûna karê hilê çalak dike; piştî dema valahiya derbasbûyî, hila bi xwe derdikeve; kernek ku ji hêza girtî nekar tê de hila nayê mayîn.
- Girtina rêkûpêk: Çalakker berê girtina vexwandina serî, paşê betalkirina karên çalak, valakirina çerxa demjimêrê, danîna hilên çalak û di dawî de berdanîna drîverê; vexwandinên dereng tena li sînyala girtî dicin.

## Arasteya pelan

| Pel                     | Naver                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pêşkira serekeya pakêtê û derxistina rêjên giştî.                                               |
| `src/task.rs`           | Sereka karekî, hejmartina referansê ya şaşxwestî, makîneya rewş û desteka karekî ya xwîl.       |
| `src/waker.rs`          | Tabloya vexwandinê ya du-rêyî, vexwînerê bi berhevî û sandoka şîretên navberkern.               |
| `src/queue.rs`          | Xeleka amadebûyî, rêzeke derve, budçeya hevkarî û navxeyna kernek.                              |
| `src/timer.rs`          | Çerxa demjimêrê, bingehên xew û demdirêjî, demjimêra perîyodîk û çavkaniya vegertandinê.        |
| `src/blocking.rs`       | Hoka hilên girtî yên bi daxwazê çêkirî û di xewê de derdikevin.                                 |
| `src/exec.rs`           | Çerxa çalakkerê, demjimêra pergalê û rêza girtinê.                                              |
| `src/join.rs`           | Desteka girêdana karekî û firehkirina encamê.                                                   |
| `src/error.rs`          | Sedemên şikestina karekî.                                                                       |
| `examples/exec_loop.rs` | Nîşandana temam: çêkirina karekî, dayîna carê, demjimêrkirin, girtin û paqijkirin dema girtinê. |

## Bikaranîn û Rêje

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

Nîşandana temam li `examples/exec_loop.rs` ye, li ser paşxaneya ceribana diyarkirî tê meşandin.

## Rêje

### Çalakker

`Executor<D, C = SystemClock>` yek navxeyna kernek û yek drîvera girê dike.

- `new`, `with_driver_clock`, `with_clock`: bi demjimêra pergalê, demjimêra xwe ya drîverê an demjimêra her tiştî ve çêdibin.
- `driver`, `ctx`, `local_wake`, `enter`: drîvera, navxeyna kernek, desteka vexwandina çerxeyî ve dixin, an navxeynê de diçin.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: karekî çêdikin, kapa girtî birin, an beriya çêbûna hokê ew ayar nîşan dikin.
- `register_reclaim`, `unregister_reclaim`: çavkaniya vegertandina 1 Hz zêde dikin an jê dibirin.
- `block_on`：root future-yê bikişîne. Her dorê pêşî biletên nav-hêlî vala dike, çerxê demê û rêjeya standinê pê de dike, yek dorê budceya hevbeşkarî pê de dike; rêya lezgîn a yek-hêlî, heke di kûra herêmî, biletên çavêtinî an baskirina rootê hîn kar hebe, raster dorê din dixe, tenê heke her sê vala bin digire. Bê dembar û dema `has_dirty_reclaim()` ya driver-ê şaş e, `None` tê dayîn û bêdawî digire, na li gorî dawîroja nêzîktirîn bi sînor digire. Pêşxistina kûra valayî ya herêmî tenê hejmarê dirêjahiyê dixwîne, çerxa amadeyê nadin ser. Vevegerûna di nav future-a xwe-biderxîn de raster astebûnê çêdike.
- `Clock` û `LocalSpawn` dide; valakirin bi rêzeke sabît sînyala digire, karekî betal dike, hilên çalak danî dike û drîvera berdidide.

`SystemClock` bi `Instant` wekî xala sifirê ye, nirx lêdanê nanosekondên yekalî ye, dema xewa pergalê ji derve ye.

### Navxeyna Kernek û Kar

`CoreContext` rêzika amadebûyî, tabloya karên çalak, çerxa demjimêrê, sandoka şîretên navberkern û hoka girtî di dest de dike.

- `new`, `with_now_ns`: ji sifirê an ji nirxê diyarkirî ve çêdike.
- `enter`: navxeynê de diçe heya ku stûrka valakirinê dike; `spawn` karekî çêdike.
- `drive_budget`, `drive_until_idle`, `drain_remote`: yek budçeya hevkarî çalak dike, heya valahiya tê, an tena şîretên dûr dixe.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: dema pêş dike û li ser xêza demê pirsê dike.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` rêzika amadebûyî ya bê daxwaz e, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` û pirsê dirêjahiyê pêşkêş dike; `drive_budget` `DriveStat { polled, has_more }` vedigerîne. Şiklê sabît bi domdarên `L1_RING_CAP`, `LIFO_STREAK_MAX` û `COOP_BUDGET` tê ravekirin.

`spawn_local` û `try_spawn_local` karekî ji navxeyna niha ve çêdikin; `yield_now` carekê dayîne û rêzkirina nû dide aliyê FIFO. `RawTask` û `LocalWakeHandle` nav-berxwedana asta karekî, betalkirin, vexwandin û girêdanê pêşkêş dikin; `TaskSched` peymana nav-berxwedanê ya karekî ye, `TaskHdr` sereka karekî ya 56 bayê ya sabît e, `current_owner_id` hejmara bi kar tînerê ya hila niha vedigere.

`JoinHandle<T>` `Future<Output = io::Result<T>>` dide; `is_finished`, `cancel`, `detach` û `abort` pêşkêş dike. `JoinResultExt` li ser encamê `exec_error`, `is_cancelled`, `is_panicked` û `unwrap_or_cancel` pêşkêş dike, da ku betalkirin û panîkê ji hev cuda were xwestin.

### Demjimêrkirin

`TimerWheel` çerxa demjimêrê ya çar-qatî ya nexşeya bitan e; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` girêdan, vekişandin, pêşvebirin û pirsê dipêkin; `TOTAL_SLOT`, `WHEEL_SPAN` û `NS_PER_TICK` pîvana sabîta wê rave dikin.

`sleep` û `sleep_until` `Sleep` bi `TimerNode` ve tê de vedigerin, bîra naxwazin; `timeout` û `timeout_at` `Timeout<F>` vedigerin, demdirêjî `Elapsed` nîşan dide; `interval` `Interval` vedigerîne, `tick` bi perîyodîk pêş ve diçe û rêzikên kombûyî derbas dike. `Deadline` `Instant` an nirxê nanosekonan qebûl dike.

`register_reclaim`, `try_register_reclaim` û `unregister_reclaim` çavkaniya vegertandina 1 Hz ya navxeynê birêve dibin, perîyodîk `RECLAIM_INTERVAL_NS` e; `TimerStat { fired, reclaimed }` hejmara gorihanên di yek pêşvebirinê de û hejmara çavkaniyên çalakkirî nîşan dide.

### Hoka Girtî

`BlockingPool` tena di `spawn` a yekem de hila çalaka yekem çêdike; hila ku xewê wê ji `idle_timeout` zêdetir e bi xwe derdikeve.

- `new`, `with_wake`: bê çavkaniya vexwandina çerxeyî an bi wê ve çêdike.
- `spawn`: kapa birin û `BlockingHandle<R>` vedigere.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hejmaran bi çavdîrî dike an hoka digire.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: sînorê bijêrkirinê `DEFAULT_MAX_THREAD`, xewê bijêrkirinê `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` dide; `is_finished`, `cancel` û `abort` pêşkêş dike; desteka avêtinê karekî betal dike.
- `spawn_blocking` û `try_spawn_blocking`: kapa ber navxeyna niha ve dibirin.

### Vexwandina Navberkern û Çewtî

`WakeDrainQueue` sandoka şîretên aliyê hila bi kar tînerê ye; `set_remote_wake` çavkaniya vexwandina çerxeyî saz dike; `WakeReturn` desteka hilberînera ji hila dûr ve tê de ye; `WakerRef` vexwînerê bi berhevî ye ku hejmarbûnê nêzide.

Sandoka her navxeyna kernekê bi hejmara hila bi kar tînerê û navxeynê li navtabloya parçeyî tê toliya kirin; karekî dema şîret vedigere, li gorî hejmarê desteka hilberînerê digire. Sandok tena dema girtinê tê beranîn; şîretên dereng ji aliyê bişîner ve li cihê xwe tên berdan.

`ExecError` betalkirina karekî, panîka karekî, kêmasiya çalakkerê û girtina çalakkerê ji hev cuda dike, û dikare wekî `std::io::Error` were guhertin.
