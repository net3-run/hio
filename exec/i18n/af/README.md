[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio se enkern-skeduleringskern. Een bedieningstelseldraad het uitsluitlike beslag op een uitvoeringskern; take, gereedstapel, tydwiel en blokkeringspoel behoort almal aan daardie draad. Die skedulerings-hotpad gebruik geen slotte nie en voer ook geen atomiese opdragte uit nie.

Dit bied boontoe drie dinge: skep en wek 'n taak, wek 'n taak teen 'n uiterste deadline, en oorhandig blokkerende oproepe aan buitekern-drades. Voltooi-gebeurtenisse word deur die aanroeper se drywer ingevoer, sodat dieselfde kern op 'n werklike platformdrywer kan hardloop as op 'n suiwer-geheue deterministiese toets-terugkant.

## Kernkenmerke

- Gebaasde verwysingstelling: die 56-baie taakkop gebruik 'n gewone teller in die eienaar-draad; slegs die oor-kern geklone wekker volg die verre teller; plaaslike wekking, kloning en vrylating is gewone lees-skrif-bewerkinge.
- Taakke hou geen verwysings nie: taakke wat via die kernkonteks afgelei word, registreer slegs die behorende draad en konteksnommer; skepping en vrylating vereis elkeen een minder verwysingsteller; die inkas word slegs per nommer opgehaal wanneer 'n biljet terugvloei.
- Geen-toewysing gereedkoe: 'n 2 KB vaste ring bly in die L1-cache; daar is ook 'n laas-gegewe slot en 'n invasiestof-oorloop-lys wat taakkopvelders hergebruik; nadat 'n piek verby is, keer die koe terug na sy vaste grootte.
- Konstante-tyd tydmeting: vier vlakke 64-slot bitmap-tydwiele beslaan in totaal 4 KB; die volgende uiterste deadline word in een slag bereken deur bitmap-rotering en stert-nul-teller; leë slots word heeltemal oorslaan.
- Vry-geheue herwinning: 'n 1 Hz herwinning-haak verloop saam met die siklus; slottabels, buffertoete of drywers kan hiermee vry fisiese geheue teruggee, sonder 'n wydingdelegde getyde taak.
- Traag-opstart blokkeringstoet: die eerste blokkerende taak skep die werker-draad; na 'n vrye-tyd-tydverloop sluit die draad van homself af; kerne wat blokkerende vermoë nie gebruik nie, hou geen draad oor nie.
- Gekleurde ontsluiting: die uitvoerder sluit eers die wortel-wekker, kanselleer dan aktiewe taakke, skoon die tydwiel, verenig werker-drades en vry die drywer laastens; late wek-gebeurtenisse tref slegs 'n reeds-toe-uitsending.

## Lêerindeling

| Lêer                    | Inhoud                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkies-oorhoof en openbare koppelvlak-eksporte.                                           |
| `src/task.rs`           | Taakkop, gebaasde verwysingstelling, toestandsmasjien en rawe taak-handvatsel.             |
| `src/waker.rs`          | Dual-pad wekkertabel, geleende wekker en oor-kern biljet-inkas.                            |
| `src/queue.rs`          | Gereed-ring, oorloop-lys, saamwerkingsbegroting en kernkonteks.                            |
| `src/timer.rs`          | Tydwiel, slaap- en tydverloop-primitiewe, periodieke tydmeting en herwinnings-hake.        |
| `src/blocking.rs`       | Op-eis-skep, vrye-tyd-aftree blokkeringswerker-toet.                                       |
| `src/exec.rs`           | Uitvoerder-siklus, stelselklok en ontsluiting-volgorde.                                    |
| `src/join.rs`           | Taak-samevoeg-handvatsel en resultaat-uitbreiding.                                         |
| `src/error.rs`          | Taak-misluk-oorsake.                                                                       |
| `examples/exec_loop.rs` | Volledige dempo: taak-afleiding, opgee, tydmeting, blokkering en skoonmaak by ontsluiting. |

## Gebruik en koppelvlak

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

Volledige dempo in `examples/exec_loop.rs`, wat op 'n deterministiese toets-terugkant loop.

## Koppelvlak

### Uitvoerder

`Executor<D, C = SystemClock>` koppel 'n kernkonteks aan 'n drywer.

- `new`, `with_driver_clock`, `with_clock`: skep met stelselklok, drywer-eie klok of willekeurige klok, onderskeidelik.
- `driver`, `ctx`, `local_wake`, `enter`: haal die drywer, kernkonteks, siklus-wekker-handvatsel terug, of tree die konteeks in.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: lei 'n taak af, versend 'n blokkerende sluiting, stel die toet-opstel in voor dit geskep word.
- `register_reclaim`, `unregister_reclaim`: voeg of verwyder 'n 1 Hz herwinnings-haak.
- `block_on`: Dryf die wortel-future. Elke rondte maak eers die tussen-kern-tickets leeg, bevorder die tydraad en herwinritme, en voer een ronde saamwerkingsbegroting uit; die enkel-kern-vinnigpad gaan direk na die volgende rondte wanneer die plaaslike reskoer, onbewerkte tickets of wortel-wekking nog werk het, en wag slegs as al drie leeg is. Wanneer geen opstel bestaan en die dryf se `has_dirty_reclaim()` vals is, word `None` oorgeskik vir oneindige blokkering; anders word 'n begrenste wag toegepas volgens die naaste uiterste termyn. Die plaaslike leeg-reskoer-toets lees slegs die lengtetelling en skandeer nie die gereedheidsring nie. Herinstap binne 'n future wat deur homself gedryf word, veroorsaak direk 'n fout.
- Implementeer `Clock` en `LocalSpawn`; verwoeging ontsluit op vaste volgorde: sluit uitsendings, kanselleer taakke, verenig werker-drades en vry die drywer.

`SystemClock` gebruik `Instant` as oorsprong; leeswaardes is monotoon nanosekondes, uitgesluit stelsel-slaaptyd.

### Kernkonteks en taakke

`CoreContext` hou die gereedkoe, aktiewe-taak-tabel, tydwiel, oor-kern biljet-inkas en blokkeringstoet.

- `new`, `with_now_ns`: skep uit nul of 'n gegewe leesaans.
- `enter`: tree die konteeks in tot die bewaarder verwoeg; `spawn` lei 'n taak af.
- `drive_budget`, `drive_until_idle`, `drain_remote`: voer 'n saamwerkingsbegroting uit, hardloop tot vry, of verwerk slegs verre biljette.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: vorder en query die tydllyn.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` is 'n geen-toewysing gereedkoe, wat `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` en lengte-opvrag bied; `drive_budget` gee `DriveStat { polled, has_more }` terug. Vaste vorm word beskryf deur konstantes `L1_RING_CAP`, `LIFO_STREAK_MAX` en `COOP_BUDGET`.

`spawn_local` en `try_spawn_local` lei 'n taak af na die tans-betrede konteeks; `yield_now` gee een keer op en oorlaa die herskikking aan die FIFO-einde. `RawTask` en `LocalWakeHandle` bied taak-vlak skedulering, kansellering, wekking en samevoeging; `TaskSched` is die skeduleer-vertroulikheid wat die taak dra; `TaskHdr` is die vaste 56-baie taakkop; `current_owner_id` gee die tans-draad se eienaar-nommer terug.

`JoinHandle<T>` implementeer `Future<Output = io::Result<T>>`, bied `is_finished`, `cancel`, `detach` en `abort`. `JoinResultExt` bied op die resultaat `exec_error`, `is_cancelled`, `is_panicked` en `unwrap_or_cancel`, sodat kansellering en paniek onderskeidelik hanteer kan word.

### Tydmeting

`TimerWheel` is 'n vier-vlak bitmap-tydwiel; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` dek aanslag, intrek, vordering en opvrag; `TOTAL_SLOT`, `WHEEL_SPAN` en `NS_PER_TICK` beskryf sy vaste skaal.

`sleep` en `sleep_until` gee `Sleep` met 'n ingeboude `TimerNode` terug, sonder geheu-toewysing; `timeout` en `timeout_at` gee `Timeout<F>` terug, tydverloop meld `Elapsed`; `interval` gee `Interval` terug, `tick` vorder per siklus en slaan agtergeblewe tikke oor. `Deadline` aanvaar `Instant` of 'n nanosekonde-leesaans.

`register_reclaim`, `try_register_reclaim` en `unregister_reclaim` beheer die 1 Hz herwinnings-hake in die konteeks; die siklus is `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` verslaan die aantal afgevuurde nodes en uitgevoerde hake in 'n vordering.

### Blokkeringstoet

`BlockingPool` skep die eerste werker-draad slegs by die eerste `spawn`; drade wat langer as `idle_timeout` vry is, sluit van homself af.

- `new`, `with_wake`: skep sonder of met 'n siklus-wekker-bron.
- `spawn`: versend 'n sluiting en gee `BlockingHandle<R>` terug.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: waarnem tellers of sluit die toet.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: verwerkte boon `DEFAULT_MAX_THREAD`, verwerkte vrye-tyd `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementeer `Future<Output = io::Result<R>>`, bied `is_finished`, `cancel` en `abort`; gooi die handvatsel weg om die taak te kanselleer.
- `spawn_blocking` en `try_spawn_blocking`: versend 'n sluiting na die tans-betrede konteeks.

### Oor-kern wekking en foute

`WakeDrainQueue` is die eienaar-draad-kant se biljet-inkas; `set_remote_wake` instaleer 'n siklus-wekker-bron; `WakeReturn` is die produkter-handvatsel wat aan die verre draad gegee word; `WakerRef` is 'n geleende wekker wat nie die teller verhoog nie.

Elke kernkonteks se inkas is geregistreer in 'n skof-regsiter per eienaar-draad en konteksnommer; die produkter-handvatsel word slegs per nommer opgehaal wanneer 'n biljet terugvloei. Die inkas word slegs by ontsluiting afgemeld; late biljette word deur die sender op die plek vrygemaak.

`ExecError` onderskei taak-kansellering, taak-paniek, ontbrekende uitvoerder en uitvoerder-reeds-toe, en kan na `std::io::Error` omskakel word.
