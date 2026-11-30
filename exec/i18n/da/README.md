[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio's enkeltkernet-planlægningskerne. Et operativsystemtråd ejer eksklusivt en executionskerne; opgaver, klar-køen, tidshulet og blok-puljen tilhører alle tråden. Planlægningens varme sti anskaffer ingen låse og udsteder ingen atomære instruktioner.

Den tilbyder det øverste lag tre funktioner: at oprette og vække opgaver, at vække opgaver efter en udløbetid, og at delegere blokerende kald til tråde uden for kerne. Fuldbydelsesbegivenheder sendes ind af kaldendes driver, så samme kerne kan køre på både en reel platformdriver og en deterministisk testbagende i ren hukommelse.

## Kerneegenskaber

- Forudjusteret referencetælling: 56-bytes opgavehoved bruger en almindelig tæller i ejertråden; kun tværkerne-klonede våkkere bruger fjernt tælling. Lokal vækning, kloning og frigørelse er alle almindelige læs/skriv.
- Opgaver bærer ingen referencer: opgaver udledt gennem kerne-kontekst registrerer kun tilhørende tråd og kontekstnummer; oprettelse og frigørelse kræver hver ét færre referencetælling. Indbakken opslås først efter nummer, når en kupon vender tilbage.
- Allokationsfri klar-kø: en 2 KB fast ring bor permanent i L1-cache; derudover en seneste-vækning slot og en intrusiv overflow-peeked, der genbruger opgavehovedfelter. Når topbelastningen ebbes, vender køen tilbage til sin faste plads.
- Konstant tid tidsbestemmelse: et firetrins 64-slot bitmap tidshul optager i alt 4 KB; næste udløbetid beregnes i ét trin ved bitmap-rotation og antal af bageste nulle, og alle tomme slots springes over.
- Inaktiv hukommelsesgenopvinding: en 1 Hz genopvindingshook fremskridter sammen med loopet; slot-tabel, bufferpulje eller driver kan herved returnere inaktiv fysisk hukommelse uden en dedikeret tidsbaseret opgave.
- Løjetstart blok-pulje: den første blokerende opgave opretter først en arbejds-tråd; efter inaktivtidsudløb trækker tråden sig selv tilbage, og kerner, der ikke bruger blokade-funktionen, efterlader ingen tråde.
- Ordnet lukning: afvikleren lukker først den rod-vækning, derefter annullerer aktive opgaver, rydder tidshulet, samler arbejds-tråde, og endelig frigør driveren. For sent komne vækninger rammer kun den lukkede signal.

## Filstruktur

| Fil                     | Indhold                                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkeniveauoversigt og eksport af offentligt interface.                                      |
| `src/task.rs`           | Opgavehoved, forudjusteret referencetælling, statmaskine og rå opgavehåndtag.                |
| `src/waker.rs`          | Dobbeltsti vækningstabel, lånt våkker og tværkerne kupon-indboks.                            |
| `src/queue.rs`          | Klar-ring, overflow-peeked, samarbejdsbudget og kerne-kontekst.                              |
| `src/timer.rs`          | Tidshul, søvn- og timeout-primitiver, periodisk tidbaseret og genopvindingshooks.            |
| `src/blocking.rs`       | Blokerende tråd-pulje, der oprettes efter behov og trækker sig tilbage ved inaktivitet.      |
| `src/exec.rs`           | Afviklerloop, systemur og lukkerækkefølge.                                                   |
| `src/join.rs`           | Opgave-join-håndtag og resultat-udvidelse.                                                   |
| `src/error.rs`          | Årsager til opgavefejl.                                                                      |
| `examples/exec_loop.rs` | Komplet demo: udledning af opgaver, afståelse, tidbaseret, blokade og oprydning ved lukning. |

## Brug og interface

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

Den komplette demo findes i `examples/exec_loop.rs` og køres på en deterministisk testbagende.

## Interface

### Afvikler

`Executor<D, C = SystemClock>` binder en kerne-kontekst sammen med en driver.

- `new`, `with_driver_clock`, `with_clock`: konstruktion med henholdsvis systemur, driverens eget ur eller et vilkårligt ur.
- `driver`, `ctx`, `local_wake`, `enter`: hent driver, kerne-kontekst, loop-vækningshåndtag, eller træd ind i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: udled en opgave, indsend en blokerende closure, og sæt konfigurationen, før puljen oprettes.
- `register_reclaim`, `unregister_reclaim`: tilføj eller fjern en 1 Hz genopvindingshook.
- `block_on`：Driver den rødfuture. Hver runde rydder først mellemkerne-billetter, advancerer tidshjulet og genvindingsbeat, og udfører én omgang af samarbejdsbudget; enkeltekernens hurtigsti går direkte til næste runde, hvis der stadig er arbejde i den lokale kø, uafsluttede billetter eller rod-vækning – der ventes kun, når alle tre er tomme. Ved ingen timers og drivets `has_dirty_reclaim()` er falsk, indstilles `None` for uendelig blokering; ellers ventes med begrænset tid baseret på den nærmeste deadline. Den lokale tom-kø-test læser kun længdetallet og scanner ikke klaringsringen. Genindgang inden for den selv drevne future giver en direkte fejl.
- Implementerer `Clock` og `LocalSpawn`; destruktøren lukker signalet, annullerer opgaver, samler arbejds-tråde og frigør driveren i en fast rækkefølge.

`SystemClock` bruger `Instant` som oprindspunkt; læsninger er monotone nanosekunder, der udelader system-søvntid.

### Kerne-kontekst og opgaver

`CoreContext` indeholder klar-køen, aktive-opgaver-tabel, tidshul, tværkerne kupon-indboks og blok-pulje.

- `new`, `with_now_ns`: oprettelse fra nul eller et givet læsning.
- `enter`: træd ind i konteksten indtil vagten destrueres; `spawn` udleder en opgave.
- `drive_budget`, `drive_until_idle`, `drain_remote`: udfør en runde samarbejdsbudget, kør indtil tomgang, eller behandl kun fjerntliggende kuponer.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: fremskridt og forespørgsler på tidslinjen.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` er en allokationsfri klar-kø, der tilbyder `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` og længdeforespørgsel; `drive_budget` returnerer `DriveStat { polled, has_more }`. Den faste form beskrives af konstanterne `L1_RING_CAP`, `LIFO_STREAK_MAX` og `COOP_BUDGET`.

`spawn_local` og `try_spawn_local` udleder opgaver til den aktuelle indtrådte kontekst; `yield_now` afstår en gang og overdrager omplanlægning til FIFO-enden. `RawTask` og `LocalWakeHandle` tilbyder opgave-niveau planlægning, annullering, vækning og join; `TaskSched` er den planlæggeraftale, som opgaven bærer; `TaskHdr` er det faste 56-bytes opgavehoved; `current_owner_id` returnerer den aktuelle tråds ejernummer.

`JoinHandle<T>` implementerer `Future<Output = io::Result<T>>` og tilbyder `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilbyder på resultatet `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, så annullering og panik kan behandles forskelligt.

### Timer

`TimerWheel` er et firetrins bitmap tidshul; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` dækker montering, afmontering, fremskridt og forespørgsler; `TOTAL_SLOT`, `WHEEL_SPAN` og `NS_PER_TICK` beskriver dens faste skala.

`sleep` og `sleep_until` returnerer en `Sleep` med et indlejret `TimerNode` og allokerer ikke hukommelse; `timeout` og `timeout_at` returnerer `Timeout<F>`, og timeout rapporterer `Elapsed`; `interval` returnerer `Interval`, og `tick` fremskridter med cyklisk interval og springer tilbageholdte beats over. `Deadline` accepterer `Instant` eller et nanosekundlæsning.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` administrerer den 1 Hz genopvindingshook, der indtræder i konteksten, med en periode på `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer antallet af udløste noder og udførte hooks pr. fremskridt.

### Blok-pulje

`BlockingPool` opretter først den første arbejds-tråd ved den første `spawn`; tråde, der er inaktive i længere tid end `idle_timeout`, trækker sig selv tilbage.

- `new`, `with_wake`: oprettelse henholdsvis uden eller med en loop-vækningskilde.
- `spawn`: indsend en closure og returner `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observer tellet eller luk puljen.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: forligelsesgrænse `DEFAULT_MAX_THREAD`, forligelsestid `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>` og tilbyder `is_finished`, `cancel` og `abort`; at smide håndtaget annullerer opgaven.
- `spawn_blocking` og `try_spawn_blocking`: indsend en closure til den aktuelle indtrådte kontekst.

### Tværkerne-vækning og fejl

`WakeDrainQueue` er ejertrådens kupon-indboks; `set_remote_wake` installerer en loop-vækningskilde; `WakeReturn` er det producenthåndtag, der gives til en fjerntliggende tråd; `WakerRef` er en lånt våkker, der ikke øger tællingen.

Hver kerne-konteksts indboks registreres i et skifte-registrat efter ejertråd og kontekstnummer; når en kupon vender tilbage til en opgave, hentes producenthåndtaget efter nummer. Indbakken registreres først ved lukning; for sent komne kuponer frigøres af afsenderen på stedet.

`ExecError` skelner mellem opgave-annullering, opgave-panik, manglede afvikler og lukket afvikler, og kan konverteres til `std::io::Error`.
