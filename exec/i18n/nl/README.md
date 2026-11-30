[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio's single-core scheduling kernel. One OS thread exclusively owns one execution core; tasks, the ready queue, the timer wheel, and the blocking pool all belong to that thread. The scheduling hot path uses no locks and issues no atomic instructions.

Het biedt aan de bovenliggende laag drie mogelijkheden: een taak aanmaken en wakker maken, een taak op deadline wakker maken, en blokkerende oproepen uitbesteden aan draden buiten de kern. Completiemodificaties worden door de driver van de aanroeper geleverd, zodat dezelfde kernel zowel op een echte platformdriver als op een zuiver in-memory deterministische testbackend kan draaien.

## Kernkenmerken

- Geforceerde referentiecounting: de 56-byte taakheader gebruikt in de eigenaardraad een gewone teller; alleen de over de kern geklonde wakers gaan via de externe teller. Lokaal wakker maken, klonen en vrijgeven zijn gewone lees/schrijfbewerkingen.
- Taken houden geen referentie: via de kerncontext afgeleide taken registreren alleen de eigenaardraad en het contextnummer, wat per creatie en per vrijgave één referentiecounting bespaart; de inbox wordt pas op nummer opgezocht wanneer tickets terugkeren.
- Zero-allocation ready-wachtrij: een 2 KB vaste ring resideert in L1-cache, aangevuld met een most-recent-wake-up slot en een invasieve overflow-lijst die taakheader-velden hergebruikt; na een piek keert de wachtrij terug naar de vaste bezetting.
- Constante-tijd timing: een vier-niveaus 64-slot bitmapietimerwiel beslaat in totaal 4 KB; de volgende deadline wordt in één beweging bepaald via bitmaserotate en het tellen van aaneenschakelende nullen, lege slots worden volledig overgeslagen.
- Vrij-geheugencollectie: een 1 Hz afvalhaak schuift mee met de loop; slottabellen, bufferpools of drivers kunnen hiermee vrij fisiek geheugen teruggeven, zonder een gespecialiseerde timer taak.
- Lazy start van de blocking pool: de eerste werkdraad wordt pas aangemaakt bij de eerste blocking taak; na de inactiviteitstijd sluit de draad zichzelf af, en kernen die de blocking-faciliteit niet gebruiken, achterlaten geen draden.
- Geordene afsluiting: de executor sluit eerst de root wake-up, annuleert daarna actieve taken, leegt de timerwiel, join de werkdaden en vrijgave de driver pas als allerlaatste; late wake-ups komen alleen op een reeds gesloten signaal terecht.

## Bestandsstructuur

| Bestand                 | Inhoud                                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakketniveau-overzicht en export van de openbare interface.                                 |
| `src/task.rs`           | Taakheader, geforceerde referentiecounting, statusautomaat en ruwe taakhok.                 |
| `src/waker.rs`          | Tweepadse wake-up tabel, geleende waker en cross-core ticket inbox.                         |
| `src/queue.rs`          | Ready-ring, overflow-lijst, coöperatief budget en kerncontext.                              |
| `src/timer.rs`          | Timerwiel, slaap- en time-out prims, periodiek timing en afvalhaken.                        |
| `src/blocking.rs`       | Blokkerende draadpool op aanvraag, met afsluiting bij inactiviteit.                         |
| `src/exec.rs`           | Executorloop, systeemklok en afsluitvolgorde.                                               |
| `src/join.rs`           | Taak join handle en resultaat extensie.                                                     |
| `src/error.rs`          | Oorzaken van taakmislukking.                                                                |
| `examples/exec_loop.rs` | Volledige demonstratie: taakderivatie, yield, timing, blocking en opruiming bij afsluiting. |

## Gebruik en interface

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

Zie `examples/exec_loop.rs` voor een volledige demonstratie, uitgevoerd op de deterministische testbackend.

## Interface

### Executor

`Executor<D, C = SystemClock>` bindt een kerncontext aan een driver.

- `new`, `with_driver_clock`, `with_clock`: construeren respectievelijk met de systeemklok, de eigen klok van de driver of een willekeurige klok.
- `driver`, `ctx`, `local_wake`, `enter`: de driver, de kerncontext of de loop-wake-up handle terugkrijgen, of de context betreden.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: een taak afleiden, een blokkerende closure indienen, of de poolconfiguratie instellen vóór poolcreatie.
- `register_reclaim`, `unregister_reclaim`: 1 Hz afvalhaken toevoegen of verwijderen.
- `block_on`: drijft de root-future aan. Aan het begin van elke ronde worden de cross-core-tickets leeggemaakt, de timerwheel en de reclaim-cadans voortgeschoven en één ronde van het coöperatieve budget uitgevoerd; het fast path voor één kern gaat direct door naar de volgende ronde zolang de lokale wachtrij, openstaande tickets of de root-wakeup nog werk bevatten, en wacht alleen als alle drie leeg zijn. Zonder timers en als `has_dirty_reclaim()` van de driver false is, wordt `None` doorgegeven om onbeperkt te blokkeren; anders wordt er begrensd gewacht tot de eerstvolgende deadline. Bij de controle of de lokale wachtrij leeg is, wordt alleen de lengteteller gelezen en wordt de ready-ring niet gescand. Herintrede vanuit een future die door dezelfde driver wordt aangedreven, leidt direct tot een fout.
- Implementeert `Clock` en `LocalSpawn`; de destructor sluit in vaste volgorde de signalen, annuleert taken, join de werkdaden en vrijgave de driver.

`SystemClock` gebruikt `Instant` als oorsprong; de leeswaarden zijn monoton in nanoseconden en sluiten systeem-slaap uit.

### Kerncontext en taken

`CoreContext` bevat de ready-wachtrij, de actieve-takentabel, de timerwiel, de cross-core ticket inbox en de blocking pool.

- `new`, `with_now_ns`: aanmaken vanuit nul of een gegeven leeswaarde.
- `enter`: de context betreden tot de guard wordt afgebroken; `spawn`: een taak afleiden.
- `drive_budget`, `drive_until_idle`, `drain_remote`: een coöperatief budget uitvoeren, draaien tot inactiviteit, of alleen externe tickets verwerken.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: de tijdlijn vooruitschrijven en raadplegen.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` is een zero-allocation ready-wachtrij die `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` en lengte-queries biedt; `drive_budget` retourneert `DriveStat { polled, has_more }`. De vaste vorm wordt beschreven door de constanten `L1_RING_CAP`, `LIFO_STREAK_MAX` en `COOP_BUDGET`.

`spawn_local` en `try_spawn_local` leiden een taak af in de huidige betreden context; `yield_now` geeft één keer op en schuift de herschedulering door naar de FIFO-kant. `RawTask` en `LocalWakeHandle` bieden taakniveau-scheduling, annulering, wake-up en join; `TaskSched` is het schedulercontract dat de taak meedraagt, `TaskHdr` is de vaste 56-byte taakheader, en `current_owner_id` retourneert het eigenaarsnummer van de huidige draad.

`JoinHandle<T>` implementeert `Future<Output = io::Result<T>>` en biedt `is_finished`, `cancel`, `detach` en `abort`. `JoinResultExt` biedt op het resultaat `exec_error`, `is_cancelled`, `is_panicked` en `unwrap_or_cancel`, zodat annulering en panics apart behandeld kunnen worden.

### Timering

`TimerWheel` is een vier-niveaus 64-slot bitmapietimerwiel; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration` en `next_deadline_ns` dekken armen, ontweren, vooruitschrijven en raadplegen; `TOTAL_SLOT`, `WHEEL_SPAN` en `NS_PER_TICK` beschrijven de vaste schaal.

`sleep` en `sleep_until` retourneren een `Sleep` met een ingebed `TimerNode` en alloceren geen geheugen; `timeout` en `timeout_at` retourneren `Timeout<F>` en melden bij time-out `Elapsed`; `interval` retourneert een `Interval` waarbij `tick` per cyclus vooruitschuift en aaneengeslagen tikken overslaat. `Deadline` accepteert een `Instant` of een nanoseconde leeswaarde.

`register_reclaim`, `try_register_reclaim` en `unregister_reclaim` beheren de 1 Hz afvalhaken in de betreden context, met als periode `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporteert het aantal geactiveerde nodes en het aantal uitgevoerde haken per vooruitschrijving.

### Blocking pool

`BlockingPool` creeert de eerste werkdraad pas bij de eerste `spawn`; draden die langer dan `idle_timeout` inactief zijn, sluiten zichzelf af.

- `new`, `with_wake`: aanmaken zonder of met een loop-wake-up bron.
- `spawn`: een closure indienen en een `BlockingHandle<R>` retourneren.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: tellingen observeren of de pool afsluiten.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: standaard limiet `DEFAULT_MAX_THREAD`, standaard inactiviteitstijd `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementeert `Future<Output = io::Result<R>>` en biedt `is_finished`, `cancel` en `abort`; de handle laten vallen annuleert de taak.
- `spawn_blocking` en `try_spawn_blocking`: een closure indienen in de huidige betreden context.

### Cross-core wake-up en fouten

`WakeDrainQueue` is de ticket inbox aan de eigenaardraadzijde; `set_remote_wake` installeert de loop-wake-up bron. `WakeReturn` is de producer-handle die aan de externe draad wordt overhandigd; `WakerRef` is een geleende waker die de referentieteller niet verhoogt.

De inbox van elke kerncontext staat geregistreerd in de gefragmenteerde registratie op eigenaardraad en contextnummer; de producer-handle wordt pas op nummer opgezocht wanneer een ticket terugkeert. De inbox wordt pas gederegistreerd bij afsluiting; late tickets worden door de zender op de plaats vrijgegeven.

`ExecError` onderscheidt taakannulering, taakpanic, ontbrekende executor en reeds afgesloten executor, en is omzetbaar naar `std::io::Error`.
