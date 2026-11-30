[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Jednojadrové plánovacie jadro hio. Vlákno operačného systému výhradne ovláda jedno výkonnostné jadro; úlohy, hotové fronty, časové koleso a blokujúci pool prísú tomuto vláknu. Vritickej ceste plánovača sa nepoužívajú zámky ani atómové príkazy.

Horným vrstvám poskytuje tri veci: vytvorenie a prebudenie úlohy, prebudenie úlohy podľa konečného času a odovzdanie blokujúcich volaní vonkajšovému vláknu. Kompletačné udalosti dodáva ovládač volajúcej strany, takže rovnaké jadro beží nielen na skutočných platformových ovládačoch, ale aj na deterministickom testovacom zázere v čistej pamäti.

## Kľúčové vlastnosti

- Prímka referenčné počítanie: 56-bytová hlavička úlohy v držiacej vlákne používa obyčajné počítanie; iba klonované prebúdzacie prostriedky naprieč jadrá používajú diaľkové počítanie. Lokálne prebudenie, klonovanie a uvoľnenie sú obyčajné čítania a zápisy.
- Úlohy nedržia odkazy: Úlohy odvodené cez jadrový kontext iba zaznamenávajú prislúchajúce vlákno a číslo kontextu; pri generovaní aj uvoľnení sa ušetří jedno referenčné počítanie; doručovacia schránka hľadá podľa čísla až po prúdení lístkov naspäť.
- Hotová fronta s nulovou alokáciou: 2 kB fixný prstenec rezidentný v kache L1, plus slot posledného prebudenia a invázny prebytkový zoznam, ktorý opätovne používa pole hlavičky úlohy; po odplynutí špičky sa fronta vráti k fixnej zaneprázdnenosti.
- Časovanie so stálym časom: Štyri úrovne 64-slotového bitmapového časového kolesa spolu zabierajú 4 kB; najbližší konečný čas sa vypočíta jedným krokom rotáciou bitmapy a počítaním koncových núl; všetky prázdne sloty sa preskočia.
- Slobodenie voľnej pamäte: Hák slobodenia 1 Hz sa posúva s cykлом; tabuľka slotov, buflový pool či ovládač môžu tým vrátiť voľnú fyzickú pamäť bez nutnosti špeciálnej časovacej úlohy.
- Lenivý štart blokujúceho poolu: Pracovné vlákno sa vytvorí až pri prvej blokujúcej úlohe; po prekročení času nečinnosti vlákno skončí samo; jadro, ktoré nepoužíva blokujúce kapacity, nezanecháva žiadne vlákna.
- Poradové ukončenie: Výkonár najprv uzavrie koreňové prebudenie, potom zruší aktívne úlohy, vyčistí časové koleso, zosúladí pracovné vlákna a napokon uvoľní ovládača; oneskorené prebudenia trafi iba už uzavretý signál.

## Ukladanie súborov

| Súbor                   | Obsah                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Balíkové zhrnutie a export verejných rozhraní.                                                  |
| `src/task.rs`           | Hlavička úlohy, prímka referenčné počítanie, stavový automat a hrubý úchop úlohy.               |
| `src/waker.rs`          | Dvojjazmová tabuľka prebudení, požičané prebúdzanie a cross-core lístková doručovacia schránka. |
| `src/queue.rs`          | Hotový prstenec, prebytkový zoznam, kooperatívny rozpočet a jadrový kontext.                    |
| `src/timer.rs`          | Časové koleso, spánkové a časy vyprchania prvého kroku, periodické časovanie a hák slobodenia.  |
| `src/blocking.rs`       | Blokový pool vytváraný na požiadanie s ukončením po nečinnosti.                                 |
| `src/exec.rs`           | Cyklus výkonára, systémový čas a poradie ukončovania.                                           |
| `src/join.rs`           | Úchop na spojenie úlohy a rozšírenie výsledku.                                                  |
| `src/error.rs`          | Dôvody zlyhania úlohy.                                                                          |
| `examples/exec_loop.rs` | Kompletná ukážka: odvodené úlohy, prevzdanie, časovanie, blokovanie a upratovanie pri ukončení. |

## Použitie a rozhranie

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

Kompletná ukážka je v `examples/exec_loop.rs`, beží na deterministickom testovacom zázere.

## Rozhranie

### Výkonár

`Executor<D, C = SystemClock>` spája jedným jadrovým kontextom s jedným ovládačom.

- `new`, `with_driver_clock`, `with_clock`: vytvorenie so systémovým časom, časom ovládača alebo ľubovoľným časom.
- `driver`, `ctx`, `local_wake`, `enter`: získať ovládača, jadrový kontext, cyklické prebúdzacie rozhranie alebo vstúpiť do kontextu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: odvodiť úlohu, odovdať blokujúcu uzatvorenú funkciu a nastaviť konfiguráciu pred vytvorením poolu.
- `register_reclaim`, `unregister_reclaim`: pridanie a odstránenie 1 Hz háku slobodenia.
- `block_on`：riadi koreňový future. Každé kolo najprv vyčistí medzijadrové lístky, posunie koleso času a takty uvoľňovania a vykoná jedno kolo kooperatívneho rozpočtu; rýchla cesta pre jedno jadro priamo prejde do ďalšieho kola, ak lokálna fronta, čakajúce lístky alebo koreňové prebudenie ešte majú prácu – čaká až vtedy, keď sú všetky tri prázdne. Ak nie sú naplánované časovače a `has_dirty_reclaim()` vráti nepravdu, prejaví sa `None` ako nekonečné blokovanie, inak ide o ohraničené čakanie podľa najbližšieho termínu. Lokálna kontrola prázdnej fronty číta iba počítadlo dĺžky a neskanuje pripravený kruh. Opätovný vstup do future, ktoré ovláda samotný ovládač, okamžite vráti chybu.
- Implementuje `Clock` a `LocalSpawn`; deštruktory uzavri signály, zruší úlohy, zosúladí pracovné vlákna a uvoľní ovládača v fixnom poradí.

`SystemClock` používa `Instant` ako počiatok, čítanie je monotónne nanosekundy, vylučuje systémový spánkový čas.

### Jadrový kontext a úlohy

`CoreContext` obsahuje hotovú frontu, tabuľku aktívnych úloh, časové koleso, cross-core lístkovú doručovaciu schránku a blokujúci pool.

- `new`, `with_now_ns`: vytvorenie z nuly alebo z daného čítania.
- `enter`: vstup do kontextu až do zničenia strážcu; `spawn` odvodiť úlohu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: vykonať jeden kooperatívny rozpočet, bežať k nečinnosti, alebo spracovať len diaľkové lístky.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: posun a dotaz časovej osi.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` je hotová fronta s nulovou alokáciou, ktorá poskytuje `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` a dotaz o dĺžke; `drive_budget` vráti `DriveStat { polled, has_more }`. Fixný tvar popisujú konštanty `L1_RING_CAP`, `LIFO_STREAK_MAX` a `COOP_BUDGET`.

`spawn_local` a `try_spawn_local` odvodia úlohu do aktuálne vstúpeného kontextu; `yield_now` prevzdá raz a presmeruje do FIFO konca. `RawTask` a `LocalWakeHandle` poskytujú plánovanie, zrušenie, prebudenie a spojenie na úrovni úlohy; `TaskSched` je plánovačová zmluva niesena úlohou, `TaskHdr` je fixná 56-bytová hlavička úlohy, `current_owner_id` vráti identifikačné číslo držiaceho vlákna.

`JoinHandle<T>` implementuje `Future<Output = io::Result<T>>`, poskytuje `is_finished`, `cancel`, `detach` a `abort`. `JoinResultExt` na výsledku poskytuje `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel`, čím umožňuje odlišné zaobchádzanie so zrušením a panikou.

### Časovanie

`TimerWheel` je štyriúrovňové bitmapové časové koleso; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` pokrývajú nasadenie, odvolanie, posun a dopyt; `TOTAL_SLOT`, `WHEEL_SPAN` a `NS_PER_TICK` popisujú jeho fixnú škálu.

`sleep` a `sleep_until` vrátia `Sleep` so zabudovaným `TimerNode` bez alokácie pamäte; `timeout` a `timeout_at` vrátia `Timeout<F>`, vyprchanie hlásia `Elapsed`; `interval` vráti `Interval`, `tick` posúva podľa periódy a preskakuje naskladnané údery. `Deadline` akceptuje `Instant` alebo nanosekundové čítanie.

`register_reclaim`, `try_register_reclaim` a `unregister_reclaim` riadia 1 Hz háky slobodenia vstupujúce do kontextu, perióda je `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` hlási počet spustených uzlov a vykonaných hákov v jednom posune.

### Blokový pool

`BlockingPool` vytvorí prvé pracovné vlákno až pri prvom `spawn`; vlákna nečinné dlhšie ako `idle_timeout` ukončia samé seba.

- `new`, `with_wake`: vytvorenie bez alebo so zdrojom cyklického prebudenia.
- `spawn`: odovzdanie uzatvorenej funkcie a vrátenie `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: pozorovanie počítadiel alebo ukončenie poolu.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: výchozí limit `DEFAULT_MAX_THREAD`, výchozí čas nečinnosti `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, poskytuje `is_finished`, `cancel` a `abort`; zahodenie úchopu zruší úlohu.
- `spawn_blocking` a `try_spawn_blocking`: odovzdanie uzatvorenej funkcie do aktuálne vstúpeného kontextu.

### Cross-core prebudenie a chyby

`WakeDrainQueue` je lístková doručovacia schránka na strane držiaceho vlákna; `set_remote_wake` nainštaluje zdroj cyklického prebudenia; `WakeReturn` je výrobny úchop pre diaľkové vlákno; `WakerRef` je požičané prebúdzanie bez zvýšenia počítania.

Doručovacia schránka každého jadrového kontextu je registrovaná v segmentovom registri podľa držiaceho vlákna a čísla kontextu; úloha získa výrobny úchop podľa čísla až po prúdení lístkov naspäť. Odhlásenie nastane až pri zavretí schránky; oneskorené lístky uvoľní odosielateľ na mieste.

`ExecError` rozlišuje zrušenie úlohy, panic úlohy, chýbajúci výkonár a uzatvorený výkonár, a dá sa previesť na `std::io::Error`.
