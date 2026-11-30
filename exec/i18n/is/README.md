[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Skiptingarkjarni hio fyrir einn kjarna. Stýrikerfisthraður einn ákvæðir framkvæmdarkjarna; verkefni, reiðubúnaröð, tímafljót og stöðvunarpösl tilheyra öll þessari þráð; heiðsta leið skiptingarar notar engar læsingu og útbýr engar atómskipanir.

Það veitir þremur hlutum upp úr: fæða og vekja verkefni, vekja verkefni samkvæmt frestsíma, og senda stöðvandi kall yfir kjarnahlutaþráði. Ljúsnarburðir eru sendar inn af stýranda kallarans, svo sá sami kjarni getur keyrt bæði á raunsamstæðum stýrum og á hreinni minni áreiðanlegu prófunarbakenda.

## Kjarnaeiginleikar

- Hliðvönduð vísunartala: 56 byggja verkefnahaus notar venjulega tölu í eigandahlutaþráð; aðeins yfir-kjarna klónaðir vekjarar nota fjarlægja tölu; staðbundin vöknun, klónun og úthöld eru venjulegar les- og skrifagerðir.
- Verkefni halda engri vísun: verkefni sem eru sköpuð í kjarnasamhengi skrá aðeins hlutaþráð og samhengjanúmer, ein vísunartala minni við sköpun og úthöld; pósthólf finnst aðeins eftir númeri þegar reiðsögn kemur aftur.
- Reiðubúnaröð án úthalds: 2 KB fastur hringur í L1 geymslu, plús einn nýlegstur vöknunarslétt og einn innkomandi ofurröð sem endurnýtir verkefnahaussvið; þegar hvíli endar snýst röðin aftur í fastan stöðugleik.
- Stöðug tíma mæling: fjórhjúpastig, 64-slétt bitamynstur tímafljót tekur samanlagt 4 KB; næsti frestsími er reiknaður í einu skrefi með bitamynstruhreining og eftirhafandi niljaatal; tómir sléttar skippaðir yfir.
- Lausri minni uppgjörð: 1 Hz uppgjörðahooki á framhlið með hliðinu; sléttatöflur, búsaðir eða stýrum geta komið lausri minni á veg þessum, án sérstaks tímaskilamál.
- Ljúgandi stöðvunarpösl: fyrsta stöðvandi verkefnið myndar vinnuthráð; lausir tímaútrás eyðir sjálfstætt; kjarnar án stöðvunarörygginda skilja engin þráð eftir.
- Raðað lokaða: keyrill lokar fyrst rót-vöknum, síðan hleypir af völdum verkefnum, hreinsar tímafljót, safnar vinnuthráðum, og loks leysir upp stýrum; seint komið vöknun hittir aðeins lokaða boð.

## Skráröðun

| Skrá                    | Innihald                                                                              |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Yfirlit við efnishóp og opinn mörk útfærsla.                                          |
| `src/task.rs`           | Verkefnahaus, hliðvönduð vísunartala, stöðumaskína og hrátt verkefnatölv.             |
| `src/waker.rs`          | Tvíleiðar vöknunartöfla, lánuð vekjari og yfir-kjarna reiðsögn pósthólf.              |
| `src/queue.rs`          | Reiðubúnahringur, ofurröð, samstarfsfjöldi og kjarnasamhengi.                         |
| `src/timer.rs`          | Tímafljót, svefn- og tímamarkaðir hnitstærðir, tímabundin skilaboð og uppgjörðahooki. |
| `src/blocking.rs`       | Stöðvunarpösl sem myndar þegar nauðsyn krefst og lokar við laust tímamörk.            |
| `src/exec.rs`           | Keyrill hlið, kerfiþýtti og lokaða raðað.                                             |
| `src/join.rs`           | Verkefni sameiningartölv og niðurstöðutillfæra.                                       |
| `src/error.rs`          | Ástæða verkefnsóhelds.                                                                |
| `examples/exec_loop.rs` | Fullkomin sýning: skipta verkefnum, láta hlið, tíma, stöðvun og hreinsun við lokaðan. |

## Notkun og mörk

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

Fullkomin sýning er í `examples/exec_loop.rs`, keyrð á áreiðanlegu prófunarbakenda með hreinni minni.

## Mörk

### Keyrill

`Executor<D, C = SystemClock>` tengir kjarnasamhengi og stýrum saman.

- `new`, `with_driver_clock`, `with_clock`: byggir með kerfiþýtti, stýrum eigin þýtti eða hvaða þýtti sem er.
- `driver`, `ctx`, `local_wake`, `enter`: nemandi stýrum, kjarnasamhengi, hliðarvöknunartölv, eða fara inn í samhengi.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: skipta verkefni, senda stöðvandlaga, stilla stöðvunarstefningu áður en pösl er myndað.
- `register_reclaim`, `unregister_reclaim`: bæta eða fjarlægja 1 Hz uppgjörðahooki.
- `block_on`: keyrir rót-future-ið. Í hverri umferð er fyrst hreinsað miða milli kjarna, tíma hjólið og endurheimtartakturinn færðir fram og ein umferð af samvinnu vinnuramma framkvæmd; hraðleiðin fyrir einn kjarna fer beint í næstu umferð ef staðværa biðröðin, biðmiðarnir eða rótarvökunin eru enn með vinnu, og bíður aðeins þegar allt þrennt er tómt. Þegar engar tímasetningar eru til og `has_dirty_reclaim()` rekstrarins er ósatt er `None` sent inn til að læsa ótímabundið, annars er beðið takmarkaðan tíma samkvæmt næstu lokafresti. Við athugun á því hvort staðværa biðröðin sé tóm er aðeins lesið úr lengdarteljaranum og tilbúinn hringurinn ekki skannaður. Endurinngangur innan future sem það sjálft keyrir gefur beina villu.
- Útfærir `Clock` og `LocalSpawn`; eyðing lokar boðum, hleypir af völdum verkefnum, safnar vinnuthráðum og leysir upp stýrum í festi röð.

`SystemClock` notar `Instant` sem upphafspunkt; mæling er stöðugur í í sekúndum, útþýttur frá kerfihröfn.

### Kjarnasamhengi og verkefni

`CoreContext` heldur reiðubúnaröð, virkum verkefnatöflum, tímafljóti, yfir-kjarna reiðsögn pósthólf og stöðvunarpösl.

- `new`, `with_now_ns`: byggir frá núlli eða með gefnum mælingu.
- `enter`: fara inn í samhengi þar til vörður eyðist; `spawn` skiptir verkefni.
- `drive_budget`, `drive_until_idle`, `drain_remote`: keyra hlið af samstarfsfjöldi, keyra þar til laust, eða vinna aðeins fjarlægir reiðsögn.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: framhliða og skýra tímalínu.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` er reiðubúnaröð án úthalds, veitir `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` og lengdargreining; `drive_budget` skilar `DriveStat { polled, has_more }`. Fastur form er lýst með fastö `L1_RING_CAP`, `LIFO_STREAK_MAX` og `COOP_BUDGET`.

`spawn_local` og `try_spawn_local` skiptir verkefni í núna innfarin samhengi; `yield_now` gefur upp hlið og skilur umraðsett yfir við FIFO endann. `RawTask` og `LocalWakeHandle` veita verkefnistigi skiptingu, afsagna, vöknun og sameining; `TaskSched` er skiptingarsamningur sem verkefni ber, `TaskHdr` er fastur 56 byggja verkefnahaus, `current_owner_id` skilar eigandanúmeri núverandi þráð.

`JoinHandle<T>` útfærir `Future<Output = io::Result<T>>`, veitir `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` veitir `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel` á niðurstöðu, svo afsögn og óvart áætlun er hægt að greina.

### Tími

`TimerWheel` er fjórhjúpastig bitamynstur tímafljót; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` nær tengslum, afsögn, framhliðun og skýring; `TOTAL_SLOT`, `WHEEL_SPAN` og `NS_PER_TICK` lýsa fastum mælikvarða.

`sleep` og `sleep_until` skilar `Sleep` með innbyrðað `TimerNode`, án minniúthalds; `timeout` og `timeout_at` skilar `Timeout<F>`, tímaútrás skilar `Elapsed`; `interval` skilar `Interval`, `tick` framhliðar samkvæmt tíma og sleppur yfir hlaðna taktum. `Deadline` tekur við `Instant` eða í sekúndum mælingu.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` stýra 1 Hz uppgjörðahooki sem fer inn í samhengi, tíma er `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` skýrir fjölda knappa sem truflast og hooka sem keyrt í einni framhliðun.

### Stöðvunarpösl

`BlockingPool` myndar fyrsta vinnuthráð einungis við fyrsta `spawn`; lausir þráðir sem fara yfir `idle_timeout` ganga sjálfstætt út.

- `new`, `with_wake`: byggir án eða með hliðarvöknunarkildi.
- `spawn`: skila daga og skilar `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: athuga tölur eða loka pösl.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: sjálfgefin takmark `DEFAULT_MAX_THREAD`, sjálfgefin laus `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` útfærir `Future<Output = io::Result<R>>`, veitir `is_finished`, `cancel` og `abort`; fjarlægging tölvinn afsagnir verkefnið.
- `spawn_blocking` og `try_spawn_blocking`: skila daga í núna innfarin samhengi.

### Yfir-kjarna vöknun og villur

`WakeDrainQueue` er reiðsögn pósthólf á eigandahlutaþráð; `set_remote_wake` setur hliðarvöknunarkildi; `WakeReturn` er framleiðandi tölv sem er sendur yfir í fjarlæg þráð; `WakerRef` er lánður vekjari án aukinnar talna.

Pósthólf fyrir hvern kjarnasamhengi er skráð í hnita skrá með eigandahlutaþráð og samhengjanúmeri; verkefni finnur framleiðandann aðeins eftir númeri þegar reiðsögn kemur aftur. Pósthólf er óskráð þegar það er lokað; seint komið reiðsögn er hreinsuð á staðnum af sendandanum.

`ExecError` greinir milli verkefnsafsnagna, verkefns óvart áætlunar, vantar keyrill og keyrill lokaður, og getur verið umbreytt í `std::io::Error`.
