[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Il kernel di scheduling single-core di hio. Un thread del sistema operativo possiede in esclusiva un core di esecuzione; task, coda dei task pronti, ruota temporale e pool di blocco appartengono tutti a quel thread. Il percorso critico dello scheduling non utilizza lock né istruzioni atomiche.

Offre tre funzionalità al livello superiore: creare e risvegliare task, risvegliare task in base a una scadenza e affidare le chiamate bloccanti a thread esterni al core. Gli eventi di completamento vengono inseriti dal driver del chiamante, quindi lo stesso kernel può funzionare sia su driver di piattaforme reali sia su un backend di test deterministico puramente in memoria.

## Caratteristiche principali

- Conteggio dei riferimenti con bias: nell’intestazione del task da 56 byte il thread proprietario usa conteggi ordinari; solo i waker clonati tra core usano il conteggio remoto, mentre risveglio, clonazione e rilascio locali sono semplici letture e scritture.
- I task non detengono riferimenti: i task creati tramite il contesto del core registrano solo il thread di appartenenza e il numero del contesto, richiedendo un’operazione di conteggio dei riferimenti in meno sia alla creazione sia al rilascio; l’inbox viene individuata tramite il numero solo quando il ticket ritorna.
- Coda dei task pronti senza allocazioni: un anello fisso da 2 KB resta residente nella cache L1; vi sono inoltre uno slot per il risveglio più recente e una lista intrusiva di overflow che riutilizza i campi dell’intestazione del task. Quando il picco si esaurisce, la coda torna a occupare uno spazio fisso.
- Temporizzazione a tempo costante: una ruota temporale a quattro livelli, ciascuno con una bitmap a 64 slot, occupa in totale 4 KB; la prossima scadenza si calcola in un’unica operazione tramite rotazione della bitmap e conteggio degli zeri finali, saltando tutti gli slot vuoti.
- Recupero della memoria inattiva: l’hook di recupero a 1 Hz avanza insieme al loop; tabelle degli slot, pool di buffer o driver possono così restituire la memoria fisica inutilizzata, senza un task timer dedicato.
- Pool di blocco ad avvio differito: i thread di lavoro vengono creati solo con il primo task bloccante e terminano autonomamente dopo un timeout di inattività; nei core che non usano la funzionalità di blocco non restano thread residui.
- Chiusura ordinata: l’esecutore chiude per prima cosa il risveglio radice, poi annulla i task attivi, svuota la ruota temporale, esegue il join dei thread di lavoro e solo alla fine rilascia il driver; i risvegli tardivi raggiungono soltanto un segnale già chiuso.

## Struttura dei file

| File                    | Contenuto                                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Panoramica a livello di crate ed esportazione delle interfacce pubbliche.                                                  |
| `src/task.rs`           | Intestazione del task, conteggio dei riferimenti con bias, macchina a stati e handle raw dei task.                         |
| `src/waker.rs`          | Tabella dei waker a doppio percorso, waker in prestito e inbox dei ticket tra core.                                        |
| `src/queue.rs`          | Anello dei task pronti, lista di overflow, budget cooperativo e contesto del core.                                         |
| `src/timer.rs`          | Ruota temporale, primitive di sospensione e timeout, temporizzazione periodica e hook di recupero.                         |
| `src/blocking.rs`       | Pool di thread per operazioni bloccanti, con creazione su richiesta e terminazione per inattività.                         |
| `src/exec.rs`           | Loop dell’esecutore, orologio di sistema e sequenza di chiusura.                                                           |
| `src/join.rs`           | Handle di join ed estensioni dei risultati per i task.                                                                     |
| `src/error.rs`          | Cause di fallimento dei task.                                                                                              |
| `examples/exec_loop.rs` | Demo completa: creazione di task, cessione dell’esecuzione, temporizzazione, operazioni bloccanti e pulizia alla chiusura. |

## Utilizzo e interfacce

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

Per una demo completa, vedere `examples/exec_loop.rs`, eseguita sul backend di test deterministico.

## Interfaccia

### Esecutore

`Executor<D, C = SystemClock>` associa un contesto del core a un driver.

- `new`, `with_driver_clock`, `with_clock`: costruiscono un’istanza rispettivamente con l’orologio di sistema, l’orologio del driver stesso o un orologio arbitrario.
- `driver`, `ctx`, `local_wake`, `enter`: restituiscono il driver, il contesto del core o l’handle di risveglio del loop, oppure consentono di entrare nel contesto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: effettuano lo spawn di task, inviano closure bloccanti o impostano la configurazione del pool prima della sua creazione.
- `register_reclaim`, `unregister_reclaim`: aggiungono o rimuovono hook di recupero a 1 Hz.
- `block_on`: guida la root future. Ogni turno svuota prima i ticket cross-core, avanza la ruota temporale e il battito di reclamation ed esegue un round di budget cooperativo; il percorso rapido single-core prosegue direttamente al turno successivo se la coda locale, i ticket pendenti o il wakeup della root sono ancora attivi, e attende solo quando tutti e tre risultano vuoti. In assenza di timer e con `has_dirty_reclaim()` del driver che restituisce falso, si passa `None` per un blocco indefinito; altrimenti si esegue un'attesa vincolata fino alla scadenza più prossima. La verifica di coda locale vuota legge esclusivamente il contatore di lunghezza, senza scansionare l'anello di ready. La re-intrusione all'interno della future che si sta guidando genera un errore immediato.
- Implementa `Clock` e `LocalSpawn`; il distruttore chiude il segnale, annulla i task, esegue il join dei thread di lavoro e rilascia il driver secondo un ordine fisso.

`SystemClock` usa `Instant` come origine e fornisce letture monotoniche in nanosecondi, escludendo il tempo di sospensione del sistema.

### Contesto del core e task

`CoreContext` contiene la coda dei task pronti, la tabella dei task attivi, la ruota temporale, l’inbox dei ticket tra core e il pool di blocco.

- `new`, `with_now_ns`: creano un’istanza partendo da zero o da una lettura specificata.
- `enter`: entra nel contesto finché il guard non viene distrutto; `spawn` crea un task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eseguono un ciclo nell’ambito del budget cooperativo, proseguono fino all’inattività oppure elaborano solo i ticket remoti.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: consentono di far avanzare la linea temporale e di interrogarla.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` è una coda dei task pronti senza allocazioni e offre `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` e l’interrogazione della lunghezza; `drive_budget` restituisce `DriveStat { polled, has_more }`. La configurazione fissa è descritta dalle costanti `L1_RING_CAP`, `LIFO_STREAK_MAX` e `COOP_BUDGET`.

`spawn_local` e `try_spawn_local` creano task nel contesto attualmente attivo, mentre `yield_now` cede una volta l’esecuzione e lascia il riordino all’estremità FIFO. `RawTask` e `LocalWakeHandle` offrono scheduling, annullamento, risveglio e join a livello di task; `TaskSched` è il contratto dello scheduler associato al task, `TaskHdr` è l’intestazione fissa del task da 56 byte e `current_owner_id` restituisce l’identificatore del proprietario del thread corrente.

`JoinHandle<T>` implementa `Future<Output = io::Result<T>>` e offre `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` fornisce sul risultato `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, consentendo di gestire in modo distinto annullamento e panic.

### Temporizzazione

`TimerWheel` è una ruota temporale con bitmap a quattro livelli; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` coprono attivazione, disattivazione, avanzamento e interrogazione; `TOTAL_SLOT`, `WHEEL_SPAN` e `NS_PER_TICK` descrivono la sua scala temporale fissa.

`sleep` e `sleep_until` restituiscono un `Sleep` con un `TimerNode` incorporato, senza allocare memoria; `timeout` e `timeout_at` restituiscono `Timeout<F>`, segnalando `Elapsed` in caso di scadenza; `interval` restituisce `Interval`, mentre `tick` avanza in base al periodo e salta i tick accumulati. `Deadline` accetta un `Instant` o una lettura in nanosecondi.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gestiscono gli hook di recupero a 1 Hz del contesto attivo, con periodo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` riporta il numero di nodi attivati e di hook eseguiti durante un avanzamento.

### Pool di blocco

`BlockingPool` crea il primo thread di lavoro solo al primo `spawn`; i thread inattivi oltre `idle_timeout` terminano autonomamente.

- `new`, `with_wake`: creano il pool rispettivamente senza o con una sorgente di risveglio del loop.
- `spawn`: invia una closure e restituisce `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: osservano i conteggi o chiudono il pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: limite predefinito `DEFAULT_MAX_THREAD`, timeout di inattività predefinito `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` e offre `is_finished`, `cancel` e `abort`; quando l’handle viene eliminato, il task viene annullato.
- `spawn_blocking` e `try_spawn_blocking`: inviano una closure al contesto attualmente attivo.

### Risveglio tra core ed errori

`WakeDrainQueue` è l’inbox dei ticket sul lato del thread proprietario; `set_remote_wake` installa una sorgente di risveglio del loop; `WakeReturn` è l’handle del produttore fornito al thread remoto; `WakerRef` è un waker in prestito che non incrementa il conteggio.

L’inbox di ogni contesto del core è registrata in un registro suddiviso in shard in base al thread proprietario e al numero del contesto; l’handle del produttore viene recuperato in base al numero solo quando un task restituisce un ticket. La registrazione viene rimossa solo alla chiusura dell’inbox e i ticket tardivi vengono rilasciati sul posto dal mittente.

`ExecError` distingue tra annullamento del task, panic del task, esecutore mancante ed esecutore già chiuso, e può essere convertito in `std::io::Error`.
