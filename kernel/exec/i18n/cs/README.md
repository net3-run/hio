# hio_exec

Jednojádrové jádro plánování hio. Jedno vlákno operačního systému má k výhradnímu použití jedno výkonné jádro; úlohy, fronty hotových úloh, časové kolo i blokující pool patří tomuto vláknu. Horká cesta plánování je bez zamykání a nepoužívá atomické instrukce.

Nabízí vrchním vrstvám tři věci: vytvoření a probuzení úlohy, probuzení úlohy podle času splatnosti a předání blokujícího volání vláknům mimo jádro. Události dokončení předává ovladač volajícího, takže stejné jádro běží jak na ovladači reálné platformy, tak na čistě paměťovém deterministickém testovacím backendu.

## Vyhodnocení výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Přesazené počítání odkazů: 56bítová hlavička úlohy ve vláknu vlastníka používá běžné počítání; jen klonované budíky přes jádra používají vzdálené počítání; lokální probuzení, klonování i uvolnění jsou obyčejné čtení a zápis.
- Stránkové úložiště pro úlohy: pět velikostních tříd od 128 do 2048 bajtů se s 16bajtovým zarovnáním krájí z 16 KiB stránek, každé jádro si drží cache volných bloků; horká cesta odvození i dokončení nepoužívá atomické instrukce, adresa zůstává nezměněna po celou životní dobu úlohy; když se všechny celostránkové bloky vrátí, stránka se předá zpět globálnímu alokátorovi; velikostní třída nepoužitá po celém 1 Hz tpu se stejně vrátí zpět na stránku, takže volná jádra nebudou paměť dlouhodobě držet. Future s požadavkem na zarovnání nad 16 bajtů se vrátí k nezávislé alokaci na haldě.
- Probuzení kořene bez atomických operací: waker kořenového future `block_on` ukládá počítadlo referencí i bít probuzení do obyčejné buňky vlákna-vlastníka; lokální probuzení, klon i uvolnění nepoužívají atomické instrukce; pouze waker klonovaný do jiného vlákna se zvedne na silnou referenci a notifikuje smyčku atomickým polem. Mezijádrové probuzení se vysílá přes jeden bezzámkový hákový slot, při každém probuzení se již nezamyká; při signálu ukončení se nejprve čeká na vypršení mezijádrových tokénů v letu, poté se zbývající lokální reference přepočítají na počítadlo silných referencí; pozdní waker se zpětně získá posledním vláknem, které ho uvolní.
- Smyčka s jediným vstupem: executor provede každé kolo pouze jeden vstup do kontextu; probuzovací tokény, postup času a ovládání úloh se opakovaně používají ve stejném vstupním stavu; kolo bez časovačů líně vzorkuje hodiny každých 64 kol pro zpětné získání; volné nebo čistě lokální smyčky již každé kolo nevolají hodiny.
- Vzdáleným probuzením řízené adaptivní čekání: rozpočet stání se resetuje na `SHORT_SPIN_CNT` až tehdy, když se skutečně mezijádrově vrátil token, nebo když kořenový future zaznamenal vzdálené probuzení; při každém opakování čekání se rozpočet polovičí, pokud se žádné úlohy nenašly. Čistě jednojádrová I/O smyčka tak má před jádrovým čekáním nulový spin; při špičkách vzdálených výrobců pak chytne bezprostředně následující probuzení.
- Úlohy neudržují reference: úlohy odvozené přes kontext jádra pouze zaznamenají číslo kontextu, ukazatel na schránku a generaci; při vytvoření i uvolnění se ušetří jedno načtení a jedno úbytek počítadla referencí; mezijádrové tokény dopadnou přímo do této schránky, bez skenování globálního rejstříku. Schránka se opakovaně používá podle generace, vypršelé tokény se vrací odesílateli, takže pozdní waker nepíše do nového kontextu.
- Zero-allocation fronta připravených: 2 KB pevný prstenec rezidentní v L1 cache, plus slot nejnovějšího probuzení a invazivní přepřecovací seznam, který znovu používá pole hlavičky úlohy; po odeznění špičky fronta vrátí pevné obsazení.
- Constant-time timing: a four-level, 64-slot bitmap time wheel occupies 4 KB in total; the next deadline is computed in one pass via bitmap rotation and trailing-zero count, and all empty slots are skipped. A standalone `TimerSlot` is also provided, which can be re-armed and cancelled in place. `with_tick_ns` can change the tick to 250 µs or 500 µs; the four-level 64-slot layout and the 4 KB footprint remain unchanged, while the duration representable per full revolution shortens with the tick. Sub-tick deadlines take a precise nanosecond fast path: the linked list is left untouched until the deadline expires, and when cascading across levels the entire expired list is redistributed in bulk, preserving FIFO within the same slot. Bulk cancellation performs a single recompute only after removing the current minimum, avoiding a per-item rescan.
- Lazy wall clock and post-wake hooks: `now_ns` / `now_ms` read the monotonic clock cached by the executor each round; `wall_clock_us` / `wall_clock_ms` use lazy calibration to avoid high-frequency `clock_gettime` syscalls. `register_wake_hook` allows a connection pool or state machine to register a low-overhead callback by generation, invoked after the kernel wake returns.
- Weighted group scheduling: auxiliary scheduling groups are selected by minimum scaled virtual run time; share conversion now uses precomputed fixed-point reciprocals, so a single multiply-add and one right-shift suffice for billing, eliminating integer division. Each poll bills by wall-clock delta; a single billing is bounded above by one cooperative slice, and time the kernel thread is preempted by the OS is not charged to the preempted group. True blocking inside a poll likewise records only one slice, since the thread already owns the whole core and blocking tasks should be handed to the blocking pool. Cores that never used an auxiliary group skip the idle reset entirely.
- Zpětné získání volné paměti: 1 Hz hák zpětného získání postupuje se smyčkou; slotové tabulky, bufferové pooly nebo ovladače mohou tím vrátit volnou fyzickou paměť bez specializované časované úlohy; hák se nachází v husté slotové tabulce s generacemi, odregistrování i dotaz na aktivitu mají konstantní čas; snímkování tepu opětovně využívá ten samý buffer, při stabilním běhu se již nic nealokuje; volné velikostní třídy tabulky úložiště pro úlohy jsou také připojeny k tomuto tepu, a horní limit stání zahrne další čas zpětného získání pouze tehdy, když skutečně existují cache bloky.
- Líně spouštěný blokující pool: první blokující úloha vytvoří pracovní vlákno; vlákno volné déle než časový limit samo odjde; jádra nepoužívající blokující kapacitu nenechají po sobě žádná vlákna; výsledek se vrací přes bezzámkový kanál s jednou hodnotou; čekající strana při opytování nezamyká; zrušení i ukončení poolu se přepočítá na jasnou chybu.
- Uspořádané uzavírání: exekutor nejdříve uzavře kořenový budík, pak zruší aktivní úlohy, vyčistí časové kolo, sjednotí pracovní vlákna a až na závěr uvolní ovladač; pozdní probuzení narazí jen na již uzavřený signál.
- Dvousledové `no_std` + `alloc`: výchozí funkce `std` poskytuje systémové hodiny, blokující pool vláken a konverzi chyb standardní knihovny; po vypnutí výchozích funkcí se jádro plánování, časové kolo i schránka tokénů plně kompilují; lokální stav nese unifikované rozhraní slotů; platformy bez OS mohou pomocí `register_bare_tls_hook` registrovat callback „číslo aktuálního jádra + ukazatel slotu jádra"; při neregistraci se vrací na vestavěný statický slot jádra 0.

## Rozvržení souborů

- `src/lib.rs`: package-level overview and public interface exports.
- `src/task/`: task header, biased reference counting, state machine, and raw task handle.
- `src/slab.rs`: per-core size-class task-slot cache, 16 KiB page splitting, and page-level reclamation.
- `src/tls.rs`: unified slot for per-core local state, host thread-local, and bare-metal slot callbacks.
- `src/cold_mutex.rs`: cold-path mutual exclusion: host `Mutex` or bare-metal single-byte spinlock.
- `src/portable.rs`: panic convergence, reference-count overflow termination, and yield fallback.
- `src/waker.rs`: dual-path wake tables, borrowed wakers, and cross-core ticket inboxes.
- `src/queue/`: ready ring, overflow linked list, cooperative budget, and core context.
- `src/timer/`: time wheel, sleep and timeout primitives, periodic scheduling, and reclamation hooks.
- `src/blocking.rs`: on-demand blocking thread pool with idle shutdown (std only).
- `src/exec/`: executor loop, system clock, and shutdown ordering.
- `src/join.rs`: task join handle and result extensions.
- `src/comb.rs`: zero-allocation `join`, `try_join`, `select`, and `Either`.
- `src/error.rs`: task failure reasons.
- `examples/exec_loop.rs`: full demo: spawning tasks, yielding, timing, blocking, and cleanup on shutdown.

## Použití a rozhraní

```rust
//! Řízení jednoho `Executor` na deterministickém mock backendu: odvození úloh,
//! kooperativní odstoupení, čekání na sleep, interval a timeout, spuštění
//! blokujícího closure, registrace 1 Hz háku zpětného získání a demonstrace
//! zrušení pozadíových úloh při zničení executoru.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Počet přijatých tepů zpětného získání.
struct TickHook {
  /// Počet přijatých tepů.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Přepne vlajku, když future, který ho drží, je zahoden.
struct DropProbe {
  /// Vlajka sdílená s hlavním vláknem.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstračně sbíraná hodnota.
struct Summary {
  /// Výstup odvozené úlohy, čtený přes `JoinResultExt`.
  joined: u32,
  /// Výstup úlohy odvozené přes svobodné vstupní místo.
  nested: u32,
  /// Výstup spuštěného blokujícího closure.
  offloaded: u32,
  /// Počet tepů zpětného získání přijatých během spánku kořenového future.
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
    // Odvozená úloha odstoupí třikrát před tím, než vyprodukuje výsledek.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Svobodné vstupní místo ukazuje na kontext, do kterého toto vlákno vstupuje.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokující closure běží mimo jádro a přes smyčku hlásí výsledek.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Na každý cyklus jeden tep, dodává ho stejné 4 KB časové kolo.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Vnitřní sleep překročí deadline, takže soutěž nejdřív vyprší.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Zrušená úloha hlásí zrušení, ne návratovou hodnotu.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Po překročení intervalu simulovanými hodinami spustí se 1 Hz hák.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Pozadíová úloha zde čeká; zahodí se executor, bude zrušena.
    // Sonda je zachycena futurem, takže neprohlédnutá úloha ji stejně zahodí.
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

`Executor<D, C = SystemClock>` je alias pro `ExecutorWithClock<D, C>` pod `std`, který spájí jeden kontext jádra s jedním ovladačem; platformy bez OS nemají systémové hodiny, proto `Executor<D, C>` musí explicitně uvést typ hodin. Jeden generický strukt nese obě sestavy, smyčka i pořadí ukončení se píše jednou.

- `new`, `with_driver_clock`, `with_clock`: konstrukce se systémovými hodinami, vlastními hodinami ovladače nebo libovolnými hodinami; `new` je dostupný pouze pod `std`.
- `driver`, `ctx`, `local_wake`, `enter`: vrací ovladač, jaderný kontext, cyklový úchyt budení nebo vstoupí do kontextu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: odvození úlohy, odeslání blokujícího closure, nastavení jeho konfigurace před vytvořením poolu; poslední dva existují pouze pod `std`.
- `set_poll_budget`, `poll_budget`: instalace nebo čtení rozpočtu opytovávání; `PollBudget` dělí rozpočet pro kooperativní úlohy a pro uživatelské busy-polling; `from_mode` mapuje `PollMode::BusyPoll` na spin okno nepřesahující 50 µs, ostatní čekací strategie si zachovávají rozpočet přerušení.
- `register_reclaim`, `unregister_reclaim`: registrace a odebrání 1 Hz reclaim háku.
- `block_on`: pohání kořenový future. Každé kolo nejdřív vyčistí mezijádrové tokény, posune časové kolo a tep zpětného získání, provede jedno kolo kooperativního rozpočtu; jednojádrový rychlý kanál – když v lokální frontě, nerozpracovaných tocích nebo kořenovém probuzení zbývá práce – vstupuje přímo do dalšího kola, čeká pouze když jsou všechny tři prázdné. Bez deadline a při `has_dirty_reclaim()` ovladače false se předá `None` pro nekonečné čekání, jinak se čeká omezeně podle nejbližšího deadline. Kontrola lokální prázdné fronty čte pouze počítadlo délky, neskenuje hotový kruh. Kolo bez deadline, bez háku zpětného získání a s ovladačem bez špinavého stavu přeskočí čtení hodin, čtení zůstane na posledně posunutém místě; později nasmíchané relativní deadliny a periodické tepy nejdřív osvěží toto čtení hodinami, pak se přepočítají na absolutní čas. Reentrance do vlastního ovládání future se hlásí jako chyba.
- Implementuje `Clock` i `LocalSpawn`; destruktor v pevném pořadí uzavře signál, zruší úlohy, sjednotí pracovní vlákna a uvolní ovladač.

`SystemClock` používá `Instant` jako počátek, čtení je monotónní nanosekundy s vynecháním systémového spánku, dostupný pouze pod `std`. Na platformách bez OS volající strana předá své vlastní `Clock` přes `with_clock`.

### Jaderný kontext a úlohy

`CoreContext` drží frontu připravených, tabulku aktivních úloh, časové kolo, přejadernou schránku lístků a blokující pool.

- `new`, `with_now_ns`: vytvoření z nuly nebo daného čtení.
- `enter`: vstoupení do kontextu až do destrukce gardu; `spawn` odvede úlohu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: provedení jednoho kooperačního rozpočtu, běhu až po klid nebo zpracování jen vzdálených lístků.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: postup a dotazy na časovou osu; `next_deadline_ns` čte cache osvěženou při každém nasmíčení, odvolání a posunu, samotný dotaz se časového kola nepůjčuje.
- `next_slab_reclaim_ns`: další 1 Hz tep zpětného získání volných úložišť pro úlohy, vracený pouze když existují cache bloky.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` exist only under `std`.

The ready queue is driven by `CoreContext::drive_budget` and `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop`, and `clear` are crate-internal layout details. `drive_budget` returns `DriveStat { polled, has_more }`. `COOP_BUDGET` is the public cooperative budget; ring capacity, LIFO consecutive-pop limit, and fixed shapes are all crate-internal layout constants, not named externally.

`spawn_local` a `try_spawn_local` odvozují úlohu do aktuálně vstupujícího kontextu, `yield_now` odstoupí jednou a řazení předá FIFO straně. `RawTask` poskytuje plánování na úrovni úlohy, zrušení, probuzení a propojení; `TaskSched` je kontrakt plánovače nesený úlohou, `TaskHdr` je fixní 56bajtová hlavička úlohy, `current_owner_id` vrací číslo vlastníka aktuálního vlákna.

Úloha sponování čekající na `JoinHandle<T>` se řadí na FIFO stranu dokončovací notifikace, ne na nejbližší slot probuzení: stejně úrovní úlohy s právě dokončenou obvykle skončí v témže kole, spuštění sponače před tím pouze způsobí, že se znovu zablokuje. `JoinHandle<T>` implementuje `Future<Output = ExecResult<T>>`; pod `std` je tento alias `io::Result<T>`, na platformách bez OS je to alokačně nezávislé `hio_trait::IoResult<T>`; poskytuje `is_finished`, `cancel`, `detach` a `abort`. `JoinResultExt` na výsledku poskytuje `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel`, aby zrušení a panika mohly být rozlišeně zpracovány.

### Časování

`TimerWheel` is a four-level bitmap time wheel; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, and `next_deadline_ns` cover mounting, revocation, advancement, and querying. `SLOT_CNT` and `WHEEL_SPAN` are crate-internal layout constants; `NS_PER_TICK` is the public default tick, and `NS_PER_TICK_NZ` is its `NonZeroU64` form used by tick constructors. `tick_ns` and `span_ns` report the runtime tick and the longest representable duration. `WHEEL_SPAN` is always counted in ticks (2²⁴ beats), so `span_ns = WHEEL_SPAN × tick_ns`: at the default 1 ms tick that is roughly 4.7 hours, at 250 µs about 70 minutes, and at 125 µs about 35 minutes.

`sleep` a `sleep_until` vracejí `Sleep` s vloženým `TimerNode`, bez alokace paměti; node se inicializuje in-place při prvním opytu, takže vnitřní future už hotový a `Timeout` který se nikdy neopytuje, napíše pouze popisek deadline, nevytvoří node, `node` před prvním opytem vrací `None`. `timeout` a `timeout_at` vracejí `Timeout<F>`, vypršení hlásí `Elapsed`; `interval` vrací `Interval`, `tick` postupuje podle periody a přeskočí hromaděné tepy. `Deadline` přijímá `Instant` (pouze `std`) nebo nanosekundové čtení.

`register_reclaim`, `try_register_reclaim`, and `unregister_reclaim` manage 1 Hz reclamation hooks in the entered context, with period `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` reports the number of nodes triggered and hooks executed in a single advance. Registration is tied to the context entered at the call site or a context named `Executor`/`CoreContext`; the returned `ReclaimId` records the owning context and a generation-stamped slot key, and is `!Send`: unregistration checks only the owner, regardless of which context is currently entered, and returns `false` after the owner is destroyed.

`WeakReclaim<T>` před registrací sníží `Rc<T>` na slabou referenci; reklamační krok neprodlužuje životnost vlastníka: každý krok zkouší pouze jedno povýšení, je-li vlastník již uvolněn, jedná se o no-op, `is_alive` i `has_reclaim` vracejí `false` a volný cyklus se na základě toho parkuje neomezeně. `new` zabalí vlastníka, `is_alive` přímo kontroluje živost.

### Blokující pool

Blokující pool je celé pod funkcí `std`. `BlockingPool` vytvoří první pracovní vlákno až při prvním `spawn`; vlákno volné déle než `idle_timeout` samo odjde.

- `new(cfg)`, `with_wake(cfg, wake)`: vytvoření poolu podle konfigurace; druhý varianta přispívá se zdrojem probuzení cyklu.
- `spawn`: odeslání uzávory a vracení `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sledování počtů nebo uzavření poolu.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: výchozí limit `DEFAULT_MAX_THREAD`, výchozí volnost `DEFAULT_IDLE_TIMEOUT`; `worker_init` je hák provedený jednou každým pracovním vláknem před první úlohou, výchozí je no-op; platforma jím může nastavit vazbu na energoúsporné jádro nebo pozadíový QoS.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, nabízí `is_finished`, `cancel` a `abort`; zahození úchytu úlohu zruší.
- `spawn_blocking` a `try_spawn_blocking`: odeslání uzávory do aktuálně vstupeného kontextu.

### Přejaderné budení a chyby

`WakeDrainQueue` je schránka lítků na straně vlastnického vlákna; `set_remote_wake` nainstaluje zdroj probuzení cyklu; `WakeReturn` je produkční handle předaný vzdálenému vláknu.

Cross-core tickets land directly on the task record's inbox pointer, bypassing any registry and taking no lock. Inboxes are reused by generation; tickets with a generation mismatch are returned to the sender as-is, so a late waker cannot write into a new context. When a context is destroyed, its inbox returns to the in-process reuse pool rather than being unregistered.

`ExecError` rozlišuje zrušení úlohy, paniku úlohy, chybějící executor a ukončený executor; pod `std` se konvertuje na `std::io::Error`, na platformách bez OS na `hio_trait::IoError`, s konkrétním důvodem zakódovaným v poli originálního systémového kódu – `JoinResultExt` tak i nadále umí rozlišit zrušení od paniky. `TaskWakeRef` zůstává 8bajtový bezatomický handle, `TaskHdr` zůstává 56 bajtů, obě se upevní kompilačním `assert_size!`.

## Podrobnosti vyhodnocení výkonu

${ ./bench/detail.md }
