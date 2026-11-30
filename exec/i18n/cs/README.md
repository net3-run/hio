[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Jaderný plánovač jednoho jádra v hio. Jedno operační vlákno má výhradní přístup k jednomu jádru; úlohy, fronta připravených, časové kolo i blokující pool jsou vlastnictvím tohoto vlákna. Kritická plánovací cesta nepoužívá zámky ani neposílá atomické pokyny.

Nabízí vrchním vrstvám tři věci: vytvoření a probuzení úlohy, probuzení úlohy podle času splatnosti a předání blokujícího volání vláknům mimo jádro. Události dokončení předává ovladač volajícího, takže stejné jádro běží jak na ovladači reálné platformy, tak na čistě paměťovém deterministickém testovacím backendu.

## Klíčové vlastnosti

- Přesazené počítání odkazů: 56bítová hlavička úlohy ve vláknu vlastníka používá běžné počítání; jen klonované budíky přes jádra používají vzdálené počítání; lokální probuzení, klonování i uvolnění jsou obyčejné čtení a zápis.
- Úlohy neudržují odkazy: úlohy odvozené přes jaderný kontext jen zaznamenávají příslušné vlákno a číslo kontextu; vytvoření i uvolnění vyžadují o jeden odkaz méně; schránka najde lístek podle čísla až při jeho návratu.
- Zero-allocation fronta připravených: 2 KB pevný prstenec rezidentní v L1 cache, plus slot nejnovějšího probuzení a invazivní přepřecovací seznam, který znovu používá pole hlavičky úlohy; po odeznění špičky fronta vrátí pevné obsazení.
- Konstantní-časové časování: čtyřúrovňová 64slotová bitmapová časové kolo zabírá celkem 4 KB; další splatnost se určí jedním tahem rotací bitmapy a počítáním koncových nul, prázdné sloty se přeskočí.
- Reclaim volné paměti: 1 Hz reclaim hák se posouvá s cyklem; tabulka slotů, buffer pool nebo ovladač mohou tím vracet volnou fyzickou paměť, aniž by byla potřeba专用ní časovačská úloha.
- Lazy-start blokující pool: první blokující úloha vytvoří pracovní vlákno; po nečinném timeoutu vlákno samo ukončí; jádro, které blokující kapacitu nepoužívá, nezanechá žádná vlákna.
- Uspořádané uzavírání: exekutor nejdříve uzavře kořenový budík, pak zruší aktivní úlohy, vyčistí časové kolo, sjednotí pracovní vlákna a až na závěr uvolní ovladač; pozdní probuzení narazí jen na již uzavřený signál.

## Rozvržení souborů

| Soubor                  | Obsah                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Přehled balíčku a export veřejného rozhraní.                                        |
| `src/task.rs`           | Hlavička úlohy, přesazené počítání odkazů, stavový automat a syrový úkolevý úchyt.  |
| `src/waker.rs`          | Dvoucestná tabulka budení, půjčený budík a přejaderná schránka lístků.              |
| `src/queue.rs`          | Připravený prstenec, přepřecovací seznam, kooperační rozpočet a jaderný kontext.    |
| `src/timer.rs`          | Časové kolo, primitivy spánku a časového limitu, periodické časování a reclaim hák. |
| `src/blocking.rs`       | Blokující pool vláken vytvářený na požadavání, končící po nečinnosti.               |
| `src/exec.rs`           | Cyklus exekutoru, systémové hodiny a pořadí uzavírání.                              |
| `src/join.rs`           | Úchyt k propojení úlohy a rozšíření výsledku.                                       |
| `src/error.rs`          | Příčiny selhání úlohy.                                                              |
| `examples/exec_loop.rs` | Kompletní ukázka: odvození úlohy, výnos, časování, blokace a úklid při uzavírání.   |

## Použití a rozhraní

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

Kompletní ukázka viz `examples/exec_loop.rs`, běží na deterministickém testovacím backendu.

## Rozhraní

### Exekutor

`Executor<D, C = SystemClock>` spolejí jaderný kontext s ovladačem.

- `new`, `with_driver_clock`, `with_clock`: konstrukce se systémovými hodinami, vlastními hodinami ovladače nebo libervými hodinami.
- `driver`, `ctx`, `local_wake`, `enter`: vrací ovladač, jaderný kontext, cyklový úchyt budení nebo vstoupí do kontextu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: odvození úlohy, odeslání blokujícího uzávory, nastavení konfigurace před vytvořením poolu.
- `register_reclaim`, `unregister_reclaim`: registrace a odebrání 1 Hz reclaim háku.
- `block_on`: Řízení kořenového future. Každý cyklus nejdřív vymaže mezijádrové tikety, posune časové kolo i tempo sběru a provede jeden cyklus spolupracujícího rozpočtu. Rychlá cesta jednoho jádra přejde rovnou do dalšího cyklu, pokud místní fronta, čekající tikety či probuzení kořene stále obsahují práci; čeká se až tehdy, když jsou všechny tři prázdné. Při absenci časovačů a s hodnotou `has_dirty_reclaim()` řidiče false se předá `None` pro nekonečné čekání, jinak se čeká ohraničeně podle nejbližšího termínu. Kontrola prázdné místní fronty čte pouze počítadlo délky, neskenuje prstenec hotovosti. Znovuvstup uvnitř future řízeného tímto řidičem vyvolá okamžitou chybu.
- Implementuje `Clock` i `LocalSpawn`; destruktor v pevném pořadí uzavře signál, zruší úlohy, sjednotí pracovní vlákna a uvolní ovladač.

`SystemClock` má počátek v `Instant`, odečty jsou monotónní v nanosekundách a nezahrnují dobu systémového spánku.

### Jaderný kontext a úlohy

`CoreContext` drží frontu připravených, tabulku aktivních úloh, časové kolo, přejadernou schránku lístků a blokující pool.

- `new`, `with_now_ns`: vytvoření z nuly nebo daného čtení.
- `enter`: vstoupení do kontextu až do destrukce gardu; `spawn` odvede úlohu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: provedení jednoho kooperačního rozpočtu, běhu až po klid nebo zpracování jen vzdálených lístků.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: posun a dotaz časové osy.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` je zero-allocation fronta připravených; nabízí `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` a dotaz délky; `drive_budget` vrací `DriveStat { polled, has_more }`. Pevný tvar popisují konstanty `L1_RING_CAP`, `LIFO_STREAK_MAX` a `COOP_BUDGET`.

`spawn_local` a `try_spawn_local` vytvářejí úlohu v aktuálně vstoupeném kontextu; `yield_now` jednou předá řízení a přeplánování svěří konci FIFO. `RawTask` a `LocalWakeHandle` poskytují plánování, zrušení, probuzení a spojení na úrovni úlohy; `TaskSched` je kontrakt plánovače nesený úlohou, `TaskHdr` je pevná 56bajtová hlavička úlohy, `current_owner_id` vrací číslo vlastníka aktuálního vlákna.

`JoinHandle<T>` implementuje `Future<Output = io::Result<T>>`, nabízí `is_finished`, `cancel`, `detach` a `abort`. `JoinResultExt` na výsledku nabízí `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel`, takže zrušení a paniku lze rozlišit a ošetřit.

### Časování

`TimerWheel` je čtyřúrovňové bitmapové časové kolo; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` pokrývají nasazení, zrušení, posun a dotaz; `TOTAL_SLOT`, `WHEEL_SPAN` a `NS_PER_TICK` popisují jeho pevnou škálu.

`sleep` a `sleep_until` vracejí `Sleep` s vestavěným `TimerNode`, nealokují paměť; `timeout` a `timeout_at` vracejí `Timeout<F>`, přetížení hlásí `Elapsed`; `interval` vrací `Interval`, `tick` se posouvá periodicky a přeskočí nazpádaté klapky. `Deadline` přijímá `Instant` nebo nanosekundové čtení.

`register_reclaim`, `try_register_reclaim` a `unregister_reclaim` spravují 1 Hz reclaim hák vstupený do kontextu, období je `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` hlásí počet vyvolaných uzlů a provedených háků při jedné akci.

### Blokující pool

`BlockingPool` vytvoří první pracovní vlákno až při prvním `spawn`; vlákno nečinné déle než `idle_timeout` samo ukončí.

- `new`, `with_wake`: vytvoření bez nebo s cyklovým zdrojem budení.
- `spawn`: odeslání uzávory a vracení `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sledování počtů nebo uzavření poolu.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: výchozí limit `DEFAULT_MAX_THREAD`, výchozí nečinnost `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, nabízí `is_finished`, `cancel` a `abort`; zahození úchytu úlohu zruší.
- `spawn_blocking` a `try_spawn_blocking`: odeslání uzávory do aktuálně vstupeného kontextu.

### Přejaderné budení a chyby

`WakeDrainQueue` je schránka lístků na straně vlastnického vlákna; `set_remote_wake` instaluje cyklický zdroj probuzení; `WakeReturn` je producentský úchyt předávaný vzdálenému vláknu; `WakerRef` je půjčený budík, který nezvyšuje počet.

Schránka každého jaderného kontextu je registrována v drcovém registru podle vlastnického vlákna a čísla kontextu; úloha při návratu lístku bere výrobce podle čísla. Odregistrování proběhne až při uzavření schránky; pozdní lístek odesílatel uvolní na místě.

`ExecError` rozlišuje zrušení úlohy, paniku úlohy, chybějící exekutor a zavřený exekutor; lze ho převést na `std::io::Error`.
