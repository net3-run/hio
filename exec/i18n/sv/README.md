[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hios enkelkärnsschemaläggarkärna. En OS-tråd äger en exekveringskärna exklusivt; uppgifter, redo-kö, timmerhjul och blockerande pool tillhör alla den tråden. Den schemaläggande kritiska sökvägen är låsfri och utför inga atomiska instruktioner.

Den erbjuder tre saker till överliggande skikt: skapa och vakna uppgifter, vakna uppgifter enligt tidsgräns, samt delegera blockerande anrop till tråder utanför kärnan. Slutevender levereras av anroparens drivrutin, så samma kärna kan köra både på drivrutiner för verkliga plattformar och på en ren minnesbaserad deterministisk testbackend.

## Huvudegenskaper

- Vinklad referensräkning: 56-bytes upgiftshuvud använder vanlig räkning hos ägartråden; endast klonade vaknare som sträcker sig mellan kärnor använder fjärrräkning. Lokal uppväckning, klonning och frigörning är alla vanliga läs-/skrivoperationer.
- Upgifter bär inga referenser: uppgifter avledda via kärnkontexten registrerar endast sin ägartråd och kontext-id. Både skapelse och frigörning sparar en referensräkning; inboxen slås upp per id först när biljetten återflödat.
- Allokationsfri redo-kö: en fast ring på 2 KB som bor i L1-cache, plus ett senast-vaknat-fält och en intrusiv overflow-länkad lista som återanvänder upgiftshuvudens fält. När toppen dragit sig tillbaka återgår kön till sin fasta storlek.
- Konstant tid för inplanering: ett fyrnivåigt 64-fälts bitmässigt timmerhjul som totalt upptar 4 KB. Nästa tidsgräns beräknas i en pass via bitmässig rotation och antal avslutande nollor; tomma fält hoppas över.
- Insamling av ledigt minne: en 1 Hz-insamlingshook avanceras med loopen. Fälttabeller, buffertpooler eller drivrutiner kan via denna återlämna ledigt fysiskt minne utan att kräva en dedikerad timeruppgift.
- Latstart av blockerande pool: den första blockerande uppgiften skapar arbetstrådar. Tråderna avslutar själva efter inaktiv tidsgräns; kärnor som aldrig använder blockeringsförmåga lämnar inga kvarvarande trådar.
- Ordnad stängning: exekveraren stänger först rotvaknandet, avbryter sedan aktiva uppgifter, rensar timmerhjul, ansluter arbetstrådarna och slutligen frigör drivrutinen. Sena vaknanden träffar bara ett stängt signal.

## Filstruktur

| Fil                     | Innehåll                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakknivåöversikt och export av publika gränssnitt.                                                        |
| `src/task.rs`           | Uppgiftshuvud, vinklad referensräkning, statismaskin och rå upgiftshandtag.                               |
| `src/waker.rs`          | Tvåvägss vaktabell, utlånat vaknare och mellan-kärns biljettinbox.                                        |
| `src/queue.rs`          | Redoring, overflow-lista, kooperativt budget och kärnkontext.                                             |
| `src/timer.rs`          | Timerhjul, sömn- och tidsgräns-primer, periodisk inplanering och insamlingsgahk.                          |
| `src/blocking.rs`       | Blockerande trådpool med skapning vid behov och avslut vid inaktivitet.                                   |
| `src/exec.rs`           | Exekverarloop, systemklocka och stängningsordning.                                                        |
| `src/join.rs`           | Anslutningshandtag för uppgifter och resultatutökning.                                                    |
| `src/error.rs`          | Anledningar till upgiftsmisslyckanden.                                                                    |
| `examples/exec_loop.rs` | Komplett demonstration: avledda uppgifter, utlämning, inplanering, blockering och rensning vid stängning. |

## Användning och gränssnitt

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

Se `examples/exec_loop.rs` för en komplett demonstration, körd på den deterministiska testbackenden.

## Gränssnitt

### Exekverare

`Executor<D, C = SystemClock>` binder ihop en kärnkontext med en drivrutin.

- `new`, `with_driver_clock`, `with_clock`: konstruerar respektive med systemklocka, drivrutinens egen klocka eller godtycklig klocka.
- `driver`, `ctx`, `local_wake`, `enter`: hämtar drivrutin, kärnkontext, loopvakningshandtag, eller går in i kontexten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: avleder uppgifter, skickar blockerande closures och ställer in poolkonfiguration före dess skapande.
- `register_reclaim`, `unregister_reclaim`: lägger till eller tar bort 1 Hz-insamlingsgahar.
- `block_on`: Driver rot-futuren. I varje varv töms först de kärnöverskridande biljetterna, timerhjulet och återvinningstakten drivs framåt och en kooperativ budgetomgång körs. Snabbvägen för en kärna går direkt till nästa varv om det finns arbete kvar i den lokala kön, bland väntande biljetter eller för rotväckningen, och väntar först när alla tre är tomma. Om ingen timer finns och drivrutinens `has_dirty_reclaim()` returnerar falskt skickas `None` för att blockera utan tidsgräns; annars sker en tidsbegränsad väntan fram till närmaste deadline. Kontrollen av om den lokala kön är tom läser endast längdräknaren och skannar inte redo-ringen. Ett reentrant anrop inifrån en future som drivs av den själv ger omedelbart ett fel.
- Implementerar `Clock` och `LocalSpawn`; destruction stänger signal, avbryter uppgifter, ansluter arbetstrådar och frigör drivrutinen i fast ordning.

`SystemClock` använder `Instant` som nollpunkt; läsvärden är monotona nanosekunder, med systemslumningstid utesluten.

### Kärnkontext och uppgifter

`CoreContext` bär redo-kön, aktivtabellen för uppgifter, timmerhjulet, mellan-kärns biljettinboxen och den blockerande poolen.

- `new`, `with_now_ns`: skapar från noll eller ett givet läsvärde.
- `enter`: går in i kontexten tills vaktobjektets destruction; `spawn` avleder uppgifter.
- `drive_budget`, `drive_until_idle`, `drain_remote`: utför en kooperativ budget, kör tills inaktivitet, eller behandlar enbart fjärrbiljetter.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avancera och fråga tidsaxeln.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` är en allokationsfri redo-kö som erbjuder `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` och längdfråga; `drive_budget` returnerar `DriveStat { polled, has_more }`. Den fasta formen beskrivs av konstanterna `L1_RING_CAP`, `LIFO_STREAK_MAX` och `COOP_BUDGET`.

`spawn_local` och `try_spawn_local` avleder uppgifter till den aktuella aktiva kontexten; `yield_now` cederar en gång och lämnar omschemaläggningen till FIFO-ändan. `RawTask` och `LocalWakeHandle` tillhandahåller upgiftslevel-schemaläggning, avbrott, vaknande och anslutning; `TaskSched` är upgiftens medförd schemaläggarkontrakt, `TaskHdr` är ett fast 56-bytes upgiftshuvud och `current_owner_id` returnerar den aktuella trådens ägar-id.

`JoinHandle<T>` implementerar `Future<Output = io::Result<T>>` och erbjuder `is_finished`, `cancel`, `detach` samt `abort`. `JoinResultExt` lägger till `exec_error`, `is_cancelled`, `is_panicked` och `unwrap_or_cancel` på resultatet, så att avbrott och panik kan behandlas olika.

### Inplanering

`TimerWheel` är ett fyrnivåigt bitmässigt timmerhjul. `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` täcker montering, återkallande, avancering och fråga; `TOTAL_SLOT`, `WHEEL_SPAN` och `NS_PER_TICK` beskriver dess fasta skala.

`sleep` och `sleep_until` returnerar en `Sleep` med inbäddad `TimerNode` utan minnesallokering; `timeout` och `timeout_at` returnerar `Timeout<F>` och rapporterar `Elapsed` vid tidsgräns; `interval` returnerar `Interval` där `tick` avancerar periodiskt och hoppar över upptäckta rytmsteg. `Deadline` accepterar antingen `Instant` eller ett nanosekunderläsvärde.

`register_reclaim`, `try_register_reclaim` och `unregister_reclaim` förvaltar 1 Hz-insamlingsgahar i den aktiva kontexten med perioden `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterar antal utlösta noder och utförda gahk per avancering.

### Blockerande trådpool

`BlockingPool` skapar den första arbetstråden först vid en `spawn`; trådar som varit inaktiva längre än `idle_timeout` avslutar sig själva.

- `new`, `with_wake`: skapas utan respektive med en loopvakningsskälla.
- `spawn`: skickar in en closure och returnerar ett `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observera räknare eller stäng poolen.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: standardövre gräns `DEFAULT_MAX_THREAD`, standardinaktivitet `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementerar `Future<Output = io::Result<R>>` och erbjuder `is_finished`, `cancel` samt `abort`; att förkasta handtaget avbryter uppgiften.
- `spawn_blocking` och `try_spawn_blocking`: skickar in closures till den aktuella aktiva kontexten.

### Mellan-kärns vaknande och fel

`WakeDrainQueue` är biljettinboxen på ägartrådssidans; `set_remote_wake` installerar loopvakningsskällan. `WakeReturn` är producentens handtag som lämnas åt fjärrtråden; `WakerRef` är en utlånat vaknare som inte ökar referensräkningen.

Varje kärnkontexts inbox registreras i en shaptrad registry med ägartråd och kontext-id. Produktenthandtaget hämtas per id först när biljetten återflödat. Innboxen avregistreras först vid stängning; sena biljetter frigörs av sändaren på plats.

`ExecError` skiljer på avbrutna uppgifter, upgiftspanik, saknad exekverare och stängd exekverare, och kan konverteras till `std::io::Error`.
