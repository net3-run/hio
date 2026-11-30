[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Single-Core-Scheduling-Kern von hio. Ein OS-Thread belegt einen Ausführkern exklusiv; Tasks, Ready-Queue, Timer-Rad und Blocking-Pool gehören sämtlich diesem Thread. Der Scheduling-Hot-Path ist lockfrei und emittiert keine atomaren Instruktionen.

Er stellt der上层 drei Operationen bereit: Task erzeugen und wecken, Task per Deadline wecken und Blocking-Aufrufe an Off-Core-Threads delegieren. Kompletionsereignisse liefert der Driver des Aufrufenden; derselbe Kern läuft daher sowohl auf einem echten Plattformdriver als auch auf einem rein speicherbasierten deterministischen Test-Backend.

## Kernmerkmale

- Verzerrte Referenzzählung: Der 56-Byte-Task-Header verwendet im Owner-Thread eine gewöhnliche Zählung; erst über Kern-Grenzen klonter Waker greifen auf den fernen Zähler zu. Lokales Wecken, Klonen und Freigeben sind einfache Lese-/Schreibzugriffe.
- Tasks halten keine Referenz: Per Kernkontext abgeleitete Tasks vermerken lediglich zugehörigen Thread und Kontext-ID; Anlegen und Freigeben sparen je eine Referenzzählung. Der Ticket-Eingang wird erst beim Rückfluss des Tickets per ID abgerufen.
- Allocations-freie Ready-Queue: Ein 2-KB-Fix-Ring residiert im L1-Cache, dazu ein Recently-Woken-Slot und eine intrusive Overflow-Liste, die Task-Header-Felder wiederverwendet. Nach Abklingen des Peaks fällt die Queue auf ihre feste Belegung zurück.
- Konstantzeitiges Timing: Ein vierstufiges 64-Slot-Bitmap-Timer-Rad belegt insgesamt 4 KB. Die nächste Deadline wird per Bitmap-Rotation und Trailing-Zero-Zählung in einem Schritt bestimmt; leere Slots werden übersprungen.
- Idle-Memory-Reklamation: Ein 1-Hz-Reklamations-Hook rückt mit der Schleife vor. Slot-Tabellen, Pufferpools oder Driver können ihn nutzen, um inaktiven physikalischen Speicher zurückzugeben – ohne dedizierte Timer-Task.
- Lazy-Start-Blocking-Pool: Erst der erste Blocking-Task erzeugt den Worker-Thread; nach Idle-Timeout beendet der Thread sich selbst. Kerne ohne Blocking-Nutzung hinterlassen keinen residualen Thread.
- Geordnetes Herunterfahren: Der Executor schließt zunächst das Root-Wake, hebt dann aktive Tasks auf, leert das Timer-Rad, joined die Worker-Threads und gibt den Driver erst zuletzt frei. Verspätetes Wake trifft lediglich das bereits geschlossene Signal.

## Datei-Layout

| Datei                   | Inhalt                                                                                       |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paket-Übersicht und Export der öffentlichen Schnittstelle.                                   |
| `src/task.rs`           | Task-Header, verzerrte Referenzzählung, Zustandsmaschine und roher Task-Handle.              |
| `src/waker.rs`          | Zweipfadige Wake-Tabelle, geliehener Waker und interner Ticket-Eingang.                      |
| `src/queue.rs`          | Ready-Ring, Overflow-Liste, Kooperationsbudget und Kernkontext.                              |
| `src/timer.rs`          | Timer-Rad, Sleep- und Timeout-Primitiven, zyklisches Timing und Reklamations-Hook.           |
| `src/blocking.rs`       | Blocking-Thread-Pool mit bedarfsgesteuerter Erstellung und Idle-Beendigung.                  |
| `src/exec.rs`           | Executor-Schleife, Systemuhr und Shutdown-Reihenfolge.                                       |
| `src/join.rs`           | Task-Join-Handle und Ergebnis-Erweiterungen.                                                 |
| `src/error.rs`          | Fehlerursachen bei Task-Ausfall.                                                             |
| `examples/exec_loop.rs` | Komplette Demo: Task-Ableitung, Yield, Timing, Blocking und Bereinigung beim Herunterfahren. |

## Verwendung und Schnittstellen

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

Die vollständige Demo befindet sich in `examples/exec_loop.rs` und läuft auf einem deterministischen Test-Backend.

## Schnittstellen

### Executor

`Executor<D, C = SystemClock>` bindet einen Kernkontext an einen Driver.

- `new`, `with_driver_clock`, `with_clock`: Konstruktion mit Systemuhr, eigener Driver-Uhr bzw. beliebiger Uhr.
- `driver`, `ctx`, `local_wake`, `enter`: Driver, Kernkontext und Loop-Wake-Handle abgreifen oder den Kontext betreten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: Task ableiten, Blocking-Closure einreichen und deren Konfiguration vor der Pool-Erstellung setzen.
- `register_reclaim`, `unregister_reclaim`: 1-Hz-Reklamations-Hook hinzufügen bzw. entfernen.
- `block_on`: Treibt die Root-Future. Jeder Durchgang leert zuerst die Cross-Core-Tickets, schreitet das Zeitrad und den Reklamations-Takt vor und führt eine Runde des Kooperations-Budgets aus; der Single-Core-Fast-Path springt direkt in den nächsten Durchgang, solange in der lokalen Queue, in ausstehenden Tickets oder in Root-Wakeups noch Arbeit vorliegt – erst wenn alle drei leer sind, wird gewartet. Liegen keine Timer vor und liefert der Treiber `has_dirty_reclaim()` den Wert `false`, wird `None` übergeben und es blockiert unendlich; andernfalls wird bis zur nächsten Deadline beschränkt gewartet. Die Leerheitsprüfung der lokalen Queue liest ausschließlich den Längen-Zähler und durchsucht nicht den Ready-Ring. Reentry innerhalb der eigenen getriebenen Future löst unmittelbar einen Fehler aus.
- Implementiert `Clock` und `LocalSpawn`; der Drop-Prozedere schließt das Signal, hebt Tasks auf, joined Worker-Threads und gibt den Driver frei – jeweils in fester Reihenfolge.

`SystemClock` nutzt `Instant` als Nullpunkt; Lesungen sind monotone Nanosekunden, systembedingte Standby-Zeiten ausgenommen.

### Kernkontext und Tasks

`CoreContext` hält die Ready-Queue, die aktive Task-Tabelle, das Timer-Rad, den interkern-Ticket-Eingang und den Blocking-Pool.

- `new`, `with_now_ns`: Erstellung ab null oder mit gegebenem Zeitwert.
- `enter`: Betritt den Kontext bis zum Drop der Guard; `spawn` leitet Tasks ab.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Führt eine Kooperationsbudget-Runde aus, läuft bis Idle oder verarbeitet ausschließlich ferne Tickets.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Zeitleiste voranbringen und abfragen.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ist die allocations-freie Ready-Queue mit `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` und Längenabfrage. `drive_budget` liefert `DriveStat { polled, has_more }` zurück. Die feste Geometrie wird durch die Konstanten `L1_RING_CAP`, `LIFO_STREAK_MAX` und `COOP_BUDGET` beschrieben.

`spawn_local` und `try_spawn_local` leiten Tasks in den aktuell betretenen Kontext ab; `yield_now` überlässt einen Durchgang und weist die Neuplanung an die FIFO-Seite. `RawTask` und `LocalWakeHandle` bieten taskbezogene Scheduling-, Abbruch-, Wake- und Join-Operationen. `TaskSched` ist der Scheduler-Vertrag, den ein Task mitführt; `TaskHdr` ist der 56-Byte-Task-Header; `current_owner_id` liefert die Owner-ID des aktuellen Threads.

`JoinHandle<T>` implementiert `Future<Output = io::Result<T>>` und bietet `is_finished`, `cancel`, `detach` und `abort`. `JoinResultExt` stellt auf dem Ergebnis `exec_error`, `is_cancelled`, `is_panicked` und `unwrap_or_cancel` bereit, sodass Abbruch und Panic unterscheidbar verarbeitet werden können.

### Timing

`TimerWheel` ist ein vierstufiges Bitmap-Timer-Rad. `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` decken Befestigung, Stornierung, Vorrutschen und Abfragen ab. `TOTAL_SLOT`, `WHEEL_SPAN` und `NS_PER_TICK` beschreiben seine feste Skalierung.

`sleep` und `sleep_until` liefern einen `Sleep` mit eingebettetem `TimerNode` zurück, ohne Speicher zu allozieren. `timeout` und `timeout_at` liefern `Timeout<F>`; bei Ablauf wird `Elapsed` gemeldet. `interval` liefert `Interval`; `tick` schaltet zyklisch vor und überspringt angesammelte Takte. `Deadline` akzeptiert `Instant` oder einen Nanosekunden-Wert.

`register_reclaim`, `try_register_reclaim` und `unregister_reclaim` verwalten den 1-Hz-Reklamations-Hook im Kontext; die Periode beträgt `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` meldet die Anzahl der ausgelösten Nodes und die Anzahl der ausgeführten Hooks pro Vorschritt.

### Blocking-Pool

`BlockingPool` erzeugt den ersten Worker-Thread erst beim ersten `spawn`; inaktive Threads, die die `idle_timeout` überschritten haben, beenden sich selbst.

- `new`, `with_wake`: Erstellung ohne bzw. mit Loop-Wake-Quelle.
- `spawn`: Reicht eine Closure ein und liefert `BlockingHandle<R>` zurück.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: Zähler abfragen oder den Pool schließen.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: Standardobergrenze `DEFAULT_MAX_THREAD`, Standard-Idle-Zeit `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementiert `Future<Output = io::Result<R>>` und bietet `is_finished`, `cancel` und `abort`. Das Verwerfen der Handle bricht den Task ab.
- `spawn_blocking` und `try_spawn_blocking`: Reicht eine Closure in den aktuell betretenen Kontext ein.

### Interkern-Wake und Fehler

`WakeDrainQueue` ist der Ticket-Eingang auf der Owner-Thread-Seite; `set_remote_wake` installiert die Loop-Wake-Quelle. `WakeReturn` ist der an den fernen Thread übergebene Producer-Handle. `WakerRef` ist ein geliehener Waker ohne Zählererhöhung.

Der Eingang jedes Kernkontexts ist in der sharded Registry unter Owner-Thread und Kontext-ID registriert; erst beim Rückfluss eines Tickets wird der Producer-Handle per ID abgerufen. Die Registrierung wird erst beim Schließen des Eingangs storniert; verspätete Tickets gibt der Sender vor Ort frei.

`ExecError` unterscheidet Task-Abruf, Task-Panic, fehlenden Executor und bereits geschlossenen Executor und lässt sich in `std::io::Error` konvertieren.
