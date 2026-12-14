# hio_exec

Das uniprocere Scheduling-Kernel von hio. Ein Betriebssystem-Thread besitzt exklusiv einen Ausführungskern; Tasks, Ready-Queues, Timer-Räder und Blockierungs-Pools gehören diesem Thread. Der Scheduling-Hot-Path verwendet weder Locks noch atomare Anweisungen.

Es bietet der oberen Ebene drei Funktionen an: das Erstellen und Wecken von Tasks, das Wecken von Tasks nach Ablauf einer Frist sowie die Überleitung blockierender Aufrufe an Threads außerhalb des Kernels. Fertigstellungsereignisse werden durch den Treiber des Aufrufenden eingespeist; dadurch lässt sich derselbe Kernel sowohl mit echten Plattformtreibern als auch mit einem rein speicherbasierten, deterministischen Testhintergrund betreiben.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Verzerrte Referenzzählung: Der 56-Byte-Task-Header verwendet im Owner-Thread eine gewöhnliche Zählung; erst über Kern-Grenzen klonter Waker greifen auf den fernen Zähler zu. Lokales Wecken, Klonen und Freigeben sind einfache Lese-/Schreibzugriffe.
- Paginierte Task-Slots: fünf Size-Klassen von 128 bis 2048 Byte werden in 16-Byte-Ausrichtung von 16-KiB-Seiten aufgeschnitten. Jeder Kern hält einen Cache freier Blöcke; der Hot-Path für Spawn und Completion emittiert keine atomaren Anweisungen, die Adresse ändert sich während der Lebensdauer einer Task nicht. Sind alle Blöcke einer Seite zurückgegeben, wird die Seite direkt an den globalen Allocator übergeben. Size-Klassen, die über einen aufeinanderfolgenden 1-Hz-Tick ungenutzt bleiben, spülen ihre Cache-Blöcke ebenfalls in die Seite zurück, sodass idle Kerne keinen Speicher langfristig halten. Futures mit Alignierungsbedarf über 16 Byte fallen auf eine separate Heap-Allokation zurück.
- Atomar-freier Root-Wake: Der Waker der `block_on`-Root-Future hält Ref-Count und Wake-Flag in gewöhnlichen Speicherzellen des Owner-Threads; lokaler Wake, Clone und Drop emittieren keine atomaren Anweisungen. Erst wenn ein Waker in einen anderen Thread geklont wird, wird er zu einer Strong-Reference aufgewertet und signalisiert den Loop über ein atomares Feld. Cross-Core-Wakes werden über einen lock-freien Hook-Slot emittiert – es wird nicht mehr pro Wake gesperrt. Beim Shutdown-Signal werden in-flight Cross-Core-Signale auf ihren Abschluss gewartet, dann werden verbleibende lokale Referenzen in Strong-Ref-Counts umgerechnet, und verspätete Waker werden vom letzten Thread, der sie freigibt, recycelt.
- Einzelner Entry pro Runde: Der Executor führt pro Runde genau einen Context-Entry aus; Wake-Tickets, Time-Advance und Task-Drive teilen denselben Entered-Zustand. Runden ohne Timer sampeln den Reclaim-Clock träge im 64-Runden-Takt; idle oder rein lokale Loops rufen die Uhr nicht mehr pro Runde auf.
- Adaptiver Spin durch Remote-Wakes: Die Park-Budget wird nur dann auf `SHORT_SPIN_CNT` zurückgesetzt, wenn tatsächlich ein Ticket cross-core zurückfließt oder die Root-Future einen Remote-Wake beobachtet; jeder Spin ohne erfasste Arbeit halbiert sie. Ein rein uniprozessorer I/O-Loop spinnt daher nullmal vor dem Kernel-Wait und erfasst bei Remote-Producer-Bursts den unmittelbar darauffolgenden Wake.
- Tasks halten keine Referenz: Tasks, die über einen Core-Context gespawnt werden, speichern nur Context-ID, In-Box-Pointer und Generation; Erzeugung und Freigabe sparen jeweils eine Ref-Count-Operation. Cross-Core-Tickets landen direkt in der In-Box; es wird keine globale Registry mehr durchsucht. In-Boxen werden pro Generation wiederverwendet, abgelaufene Tickets gehen an den Sender zurück, sodass verspätete Waker nicht in einen neuen Context geschrieben werden.
- Allocations-freie Ready-Queue: Ein 2-KB-Fix-Ring residiert im L1-Cache, dazu ein Recently-Woken-Slot und eine intrusive Overflow-Liste, die Task-Header-Felder wiederverwendet. Nach Abklingen des Peaks fällt die Queue auf ihre feste Belegung zurück.
- Konstantzeit-Timing: Das Zeitrad mit vier Stufen und 64 Slots (Bitkarte) belegt insgesamt 4 KB. Die nächste Fälligkeitszeit wird durch Rotation der Bitkarte und Zählen der nachfolgenden Nullen in einem einzigen Durchlauf ermittelt; leere Slots werden vollständig übersprungen. Zusätzlich wird ein unabhängiger `TimerSlot` bereitgestellt, der an Ort und Stelle neu geladen oder abgebrochen werden kann. Mit `with_tick_ns` lässt sich die Skala auf 250 µs oder 500 µs umstellen; die Anordnung mit vier Stufen und 64 Slots sowie der Speicherbedarf von 4 KB bleiben unverändert, während die über eine vollständige Runde darstellbare Dauer sich mit der Skala verkürzt. Subskalen-Deadlines nutzen den präzisen Nanosekunden-Schnellpfad: Solange die Deadline noch nicht erreicht ist, bleibt die verkettete Liste unverändert; beim Übersteigen einer Stufe wird die gesamte Liste bereits fälliger Einheiten in einem Batch neu verteilt, wobei innerhalb desselben Slots die FIFO-Reihenfolge gewahrt bleibt. Bei massenhaften Abbrüchen erfolgt erst nach Entfernung des aktuell kleinsten Elements eine einzige Neuberechnung, um ein wiederholtes Durchsuchen einzelner Einheiten zu vermeiden.
- Träge Wanduhr und Wakeup-Hooks: `now_ns` / `now_ms` lesen den von jedem Executor pro Runde zwischengespeicherten monotonen Zeitstempel. `wall_clock_us` / `wall_clock_ms` vermeiden häufige `clock_gettime`-Systemaufrufe durch träge Kalibrierung; `register_wake_hook` ermöglicht es Verbindungspools oder Zustandsautomaten, pro Generation einen ressourcenschonenden Callback für den Rückfall nach einem Kernel-Wakeup zu registrieren.
- Gewichtetes Gruppenscheduling: Hilfs-Scheduling-Gruppen werden anhand der kleinsten skalierten virtuellen Laufzeit ausgewählt. Die Umrechnung von Anteilen nutzt vorab berechnete Festkomma-Reziprokwerte – eine Multiplikation mit Addition und eine Rechtsverschiebung reichen für die Abrechnung, keine Ganzzahldivision mehr. Jede Abfrage wird anhand der Wanduhrdifferenz abgerechnet; die Abrechnung pro Durchlauf ist durch den kooperativen Zeitschnitt
- Idle-Memory-Reclaim: Der 1-Hz-Reclaim-Hook avanciert mit dem Loop; Slot-Tabellen, Buffer-Pools oder Treiber können so freie physische Seiten zurückgeben, ohne eine dedizierte Timer-Task zu benötigen. Der Hook lebt in einer generationierten dicht besetzten Slot-Tabelle; Deregistrierung und Liveness-Check sind konstante Zeit. Die Tick-Snapshot wiederverwendet denselben Buffer; bei stabilem Betrieb wird nicht mehr allokiert. Auch die idle Size-Klassen der Task-Slot-Tabelle hängen an diesem Tick und fließen nur in die Park-Obergrenze ein, wenn tatsächlich Caches-Blöcke vorhanden sind.
- Lazy-Start des Blockierungs-Pools: Erst die erste blockierende Task erzeugt einen Worker-Thread; nach Idle-Timeout beendet der Thread sich selbst. Kerne ohne Blockierungs-Bedürfnis hinterlassen keine Threads. Ergebnisse fließen über einen lock-freien Single-Value-Channel zurück; der Waiter spinnt lock-frei. Cancel und Pool-Shutdown werden in explizite Fehler umgewandelt.
- Geordnetes Herunterfahren: Der Executor schließt zunächst das Root-Wake, hebt dann aktive Tasks auf, leert das Timer-Rad, joined die Worker-Threads und gibt den Driver erst zuletzt frei. Verspätetes Wake trifft lediglich das bereits geschlossene Signal.
- `no_std` + `alloc` Dual-Track: Das Default-Feature `std` liefert System-Clock, Blockierungs-Pool und Standard-Library-Fehlerkonvertierung. Sind die Default-Features deaktiviert, kompiliert der Scheduling-Kernel, das Timer-Rad und die Ticket-In-Box vollständig; der lokale Zustand wird stattdessen über eine unified Slot-Schnittstelle getragen. Bare-Target-Plattformen können über `register_bare_tls_hook` einen Callback „current core ID + per-core slot pointer" registrieren; ohne Registrierung wird auf den eingebauten statischen Slot von Core 0 zurückgefallen.

## Datei-Layout

- `src/lib.rs`: Paketübersicht und Export der öffentlichen Schnittstellen.
- `src/task/`: Aufgabenkopf, Offset-Referenzzählung, Zustandsmaschine und rohe Task-Handles.
- `src/slab.rs`: Kernweise Slab-Cache nach Task-Größenklassen, 16-KiB-Seitensegmentierung und Seiten-Recycling.
- `src/tls.rs`: Einheitliche Slots für kernlokale Zustände, Host-Thread-Local und Bare-Metal-Slot-Callbacks.
- `src/cold_mutex.rs`: Exklusivität auf dem kalten Pfad: Host-`Mutex` oder Bare-Metal-Ein-Byte-Spinlock.
- `src/portable.rs`: Panikkonvergenz, Beendigung bei Referenzzählungs-Overflow und Yield-Fallback.
- `src/waker.rs`: Zweipfad-Weckertabelle, entlehnte Waker und kernübergreifende Ticket-Inbox.
- `src/queue/`: Bereitschaftsring, Überlauf-LinkedList, Kooperationsbudget und Kernkontext.
- `src/timer/`: Zeitrad, Sleep- und Timeout-Primitiven, periodische Zeitmessung und Recycling-Hooks.
- `src/blocking.rs`: Auf Abruf erstellter, bei Inaktivität beendeter Blockier-Thread-Pool (nur `std`).
- `src/exec/`: Executor-Schleife, Systemuhr und Shutdown-Reihenfolge.
- `src/join.rs`: Join-Handles für Tasks und Ergebnis-Erweiterungen.
- `src/comb.rs`: Allokationsfreie `join`, `try_join`, `select` und `Either`.
- `src/error.rs`: Ursachen für Task-Fehler.
- `examples/exec_loop.rs`: Vollständige Demo: abgeleitete Tasks, Yield, Zeitmessung, Blockierung und Bereinigung beim Shutdown.

## Verwendung und Schnittstellen

```rust
//! Auf einem deterministischen Mock-Backend einen `Executor` antreiben: Tasks spawnen,
//! kooperativ yielden, auf sleep, interval und timeout warten, eine
//! Blockierungs-Closure offloaden, einen 1-Hz-Reclaim-Hook registrieren
//! und demonstrieren, wie beim Drop des Executors eine Hintergrund-Task abgebrochen wird.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Zählt die Anzahl empfangener Reclaim-Ticks.
struct TickHook {
  /// Anzahl empfangener Ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setzt ein Flag, wenn die haltende Future discarded wird.
struct DropProbe {
  /// Flag, das mit dem Haupt-Thread geteilt wird.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrativ gesammelte Werte.
struct Summary {
  /// Output der gespawnten Task, über `JoinResultExt` lesbar.
  joined: u32,
  /// Output einer über den freien Entry-Point gespawnten Task.
  nested: u32,
  /// Output der offgeladenen Blockierungs-Closure.
  offloaded: u32,
  /// Anzahl der während des Sleeps der Root-Future empfangenen Reclaim-Ticks.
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
    // Die gespawnte Task yieldet dreimal, bevor sie einen Wert erzeugt.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Der freie Entry-Point zeigt auf den von diesem Thread betretenen Context.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Die Blockierungs-Closure läuft außerhalb des Kerns und meldet das Ergebnis über den Loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ein Tick pro Periode, bereitgestellt vom selben 4-KB-Timer-Rad.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Der innere sleep überschreitet die Deadline, daher time-out der Race zuerst.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Abgebrochene Tasks melden Cancel statt einen Rückgabewert.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nach Überschreiten eines Intervalls auf der simulierten Uhr wird der 1-Hz-Hook ausgelöst.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Die Hintergrund-Task parkt hier; der Drop des Executors bricht sie ab.
    // Der Probe wird von der Future erfasst; eine nicht gepollte Task gibt ihn trotzdem frei.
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

`Executor<D, C = SystemClock>` ist unter `std` ein Alias für `ExecutorWithClock<D, C>` und bindet einen Core-Context an einen Driver. Bare-Metal hat keine Systemuhr, daher muss bei `Executor<D, C>` der Clock-Typ explizit angegeben werden. Ein einziger generischer Struct trägt beide Builds; die Loop- und Shutdown-Sequenz wird nur einmal geschrieben.

- `new`, `with_driver_clock`, `with_clock`: Konstruktion mit System-Clock, dem eigenen Driver-Clock bzw. einer beliebigen Clock. `new` ist nur unter `std` verfügbar.
- `driver`, `ctx`, `local_wake`, `enter`: Driver, Kernkontext und Loop-Wake-Handle abgreifen oder den Kontext betreten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: Task spawnen, Blockierungs-Closure einreichen bzw. die Pool-Konfiguration vor der Erzeugung setzen; die letzten beiden existieren nur unter `std`.
- `set_poll_budget`, `poll_budget`: Polling-Budget setzen oder auslesen. `PollBudget` umfasst ein kooperatives Task-Budget und ein User-Space-Busy-Poll-Budget; `from_mode` mappt `PollMode::BusyPoll` auf ein Spin-Fenster von maximal 50 µs, alle anderen Wait-Strategien behalten das Interrupt-Budget.
- `register_reclaim`, `unregister_reclaim`: 1-Hz-Reklamations-Hook hinzufügen bzw. entfernen.
- `block_on`: Trieb die Root-Future. Pro Runde werden zuerst die Cross-Core-Tickets geleert, das Timer-Rad und der Reclaim-Tick vorangewärmt und ein kooperativer Budget-Durchlauf ausgeführt. Der uniprozessorer Fast-Path geht direkt in die nächste Runde, wenn lokale Queue, ausstehende Tickets oder Root-Wake noch Arbeit haben; nur wenn alle drei leer sind, wird gewartet. Ohne Timer und bei `has_dirty_reclaim()` des Drivers gleich `false` wird `None` als unendliche Blockierung übergeben, andernfalls wird auf die nächste Deadline bounded gewartet. Die lokale Leere-Prüfung der Queue liest nur den Längen-Zähler, ohne die Ready-Ring zu durchsuchen. In Runden ohne Deadlines, ohne Reclaim-Hooks und bei nicht-dirty Driver wird der Clock-Lesung übersprungen; die Anzeige bleibt bei der letzten Advance-Position. Danach montierte relative Deadlines und periodische Ticks refreshen diese Anzeige erst über die Uhr und werden dann in absolute Zeit umgerechnet. Re-Entry innerhalb einer von sich selbst getriebenen Future liefert direkt einen Fehler.
- Implementiert `Clock` und `LocalSpawn`; der Drop-Prozedere schließt das Signal, hebt Tasks auf, joined Worker-Threads und gibt den Driver frei – jeweils in fester Reihenfolge.

`SystemClock` basiert auf `Instant`, die Anzeige liefert monotone Nanosekunden und schließt System-Suspend-Zeiten aus; verfügbar nur unter `std`. Auf Bare-Metal übergibt der Aufrufer seinen eigenen `Clock` über `with_clock`.

### Kernkontext und Tasks

`CoreContext` hält die Ready-Queue, die aktive Task-Tabelle, das Timer-Rad, den interkern-Ticket-Eingang und den Blocking-Pool.

- `new`, `with_now_ns`: Erstellung ab null oder mit gegebenem Zeitwert.
- `enter`: Betritt den Kontext bis zum Drop der Guard; `spawn` leitet Tasks ab.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Führt eine Kooperationsbudget-Runde aus, läuft bis Idle oder verarbeitet ausschließlich ferne Tickets.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Zeitleisten vorantreiben und abfragen. `next_deadline_ns` liest einen Cache, der bei jedem Arm, Disarm und Advance aktualisiert wird; die Abfrage selbst verleiht das Timer-Rad nicht.
- `next_slab_reclaim_ns`: Nächstes 1-Hz-Reclaim-Tick für den idle-Slab-Reclaim, nur wenn Caches-Blöcke vorhanden sind.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` existieren nur unter `std`.

Die Ready-Queue wird durch `CoreContext::drive_budget` und `has_queued` angesteuert; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` und `clear` sind Layout-Details innerhalb des Crates. `drive_budget` liefert `DriveStat { polled, has_more }` zurück. `COOP_BUDGET` ist das öffentliche Kooperationsbudget; Ringkapazität, LIFO-Entnahmeobergrenze und feste Formate sind Layout-Konstanten innerhalb des Crates und werden extern nicht benannt.

`spawn_local` und `try_spawn_local` spawnen Tasks in den aktuellen Entered-Context; `yield_now` yieldet einmal und überlässt die Re-Anordnung dem FIFO-Ende. `RawTask` bietet Task-level Scheduling, Cancel, Wake und Join; `TaskSched` ist der von der Task getragene Scheduler-Vertrag, `TaskHdr` ein fester 56-Byte-Task-Header, und `current_owner_id` liefert die Owner-ID des aktuellen Threads.

Die Join-Task, die auf ein `JoinHandle<T>` wartet, wird per Fertigstellungs-Nachricht ans FIFO-Ende statt in den nächsten Wake-Slot eingereiht: Tasks derselben Stufe einer gerade fertig gewordenen Task enden üblicherweise in derselben Runde; das Vorziehen der Join-Task würde sie nur erneut blockieren. `JoinHandle<T>` implementiert `Future<Output = ExecResult<T>>`; unter `std` ist dieser Alias `io::Result<T>`, auf Bare-Metal die allokalations-unabhängige `hio_trait::IoResult<T>`; bereitgestellt werden `is_finished`, `cancel`, `detach` und `abort`. `JoinResultExt` bietet auf dem Ergebnis `exec_error`, `is_cancelled`, `is_panicked` und `unwrap_or_cancel`, sodass Cancel und Panic getrennt behandelt werden können.

### Timing

`TimerWheel` ist ein vierstufiges Bitmap-Zeitrad; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` decken Einhängen, Aufheben, Vorwärtsbewegung und Abfrage ab; `SLOT_CNT` und `WHEEL_SPAN` sind Layout-Konstanten innerhalb des Crates, `NS_PER_TICK` ist der öffentliche Standard-Tick, `NS_PER_TICK_NZ` ist dessen `NonZeroU64`-Form für den Tick-Konstruktor; `tick_ns` und `span_ns` berichten über den aktuellen Tick und die längste darstellbare Spanne. `WHEEL_SPAN` wird stets in Ticks gezählt (2²⁴ Ticks), daher gilt `span_ns = WHEEL_SPAN × tick_ns`: Standardmäßig 1 ms ≈ 4,7 h, 250 µs ≈ 70 min, 125 µs ≈ 35 min.

`sleep` und `sleep_until` liefern einen `Sleep` mit eingebettetem `TimerNode` und allozieren keinen Heap; der Node wird bei der ersten Polling-In-Place initialisiert. Da innere Futures, die nie gepollt werden, bei einem `Timeout` nur die Deadline-Beschreibung schreiben und keinen Node aufbauen, liefert `node` vor dem ersten Polling `None` zurück. `timeout` und `timeout_at` liefern `Timeout<F>`; Überlauf meldet `Elapsed`. `interval` liefert ein `Interval`; `tick` avanciert pro Periode und überspringt aufgelaufene Ticks. `Deadline` akzeptiert `Instant` (nur `std`) oder eine Nanosekunden-Anzeige.

`register_reclaim`, `try_register_reclaim` und `unregister_reclaim` verwalten 1-Hz-Recycling-Hooks im aktiven Kontext mit dem Intervall `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` berichtet über die Anzahl der bei einer Vorwärtsbewegung ausgelösten Knoten und die Anzahl der ausgeführten Hooks. Die Registrierung erfolgt im beim Aufruf aktiven Kontext oder in einem benannten Kontext von `Executor`/`CoreContext`; die zurückgelieferte `ReclaimId` dokumentiert den Owner-Kontext und einen generationierten Slot-Schlüssel und ist `!Send`: Die Abmeldung prüft nur den Owner, unabhängig vom aktuell aktiven Kontext; nach Zerstörung des Owners wird `false` zurückgeliefert.

`WeakReclaim<T>` senkt `Rc<T>` auf eine schwache Referenz ab und registriert sie anschließend. Der Reclaim-Takt verlängert die Lebensdauer des Eigentümers nicht: Pro Takt wird nur ein Upgrade versucht, ist der Eigentümer bereits freigegeben, wird die Operation zu einem No-Op. `is_alive` und `has_reclaim` geben in diesem Fall beide `false` zurück, woraufhin die Idle-Schleife unbefristet parkt. `new` kapselt den Eigentümer; `is_alive` prüft die Aktivität direkt.

### Blocking-Pool

Der gesamte Blockierungs-Pool liegt unter dem `std`-Feature. `BlockingPool` erzeugt erst beim ersten `spawn` den ersten Worker-Thread; Threads, die länger als `idle_timeout` idle sind, beenden sich selbst.

- `new(cfg)` und `with_wake(cfg, wake)`: Erzeugt den Pool gemäß Konfiguration; die zweite Variante zusätzlich mit einer Schleifen-Aufweckquelle.
- `spawn`: Reicht eine Closure ein und liefert `BlockingHandle<R>` zurück.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: Zähler abfragen oder den Pool schließen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: Default-Obergrenze `DEFAULT_MAX_THREAD`, Default-Idle `DEFAULT_IDLE_TIMEOUT`; `worker_init` ist ein Hook, der pro Worker-Thread einmal vor der ersten Task ausgeführt wird. Default ist ein No-Op; Plattformen können ihn nutzen, um Energy-Efficiency-Core-Bindings oder Background-QoS zu setzen.
- `BlockingHandle` implementiert `Future<Output = io::Result<R>>` und bietet `is_finished`, `cancel` und `abort`. Das Verwerfen der Handle bricht den Task ab.
- `spawn_blocking` und `try_spawn_blocking`: Reicht eine Closure in den aktuell betretenen Kontext ein.

### Interkern-Wake und Fehler

`WakeDrainQueue` ist das Ticket-Eingangsfach auf der Seite des Eigentümer-Threads; `set_remote_wake` installiert die Schleifen-Aufweckquelle. `WakeReturn` ist der Producer-Handle, der dem Remote-Thread übergeben wird.

Kernübergreifende Tickets gelangen direkt auf den Inbox-Zeiger der Task-Record ohne Register oder Sperrmechanismus; die Inbox wird nach Generationen wiederverwendet, Tickets mit nicht passender Generation werden unverändert an den Sender zurückgegeben, sodass verspätete Waker nicht in einen neuen Kontext geschrieben werden; bei Zerstörung des Kontexts fließt die Inbox in den prozessinternen Wiederverwendungspool, anstatt abgemeldet zu werden.

`ExecError` unterscheidet Task-Cancel, Task-Panic, fehlenden Executor und geschlossenen Executor. Unter `std` wird er in `std::io::Error` konvertiert, auf Bare-Metal in `hio_trait::IoError`; die genaue Ursache wird im Raw-System-Code-Feld kodiert, sodass `JoinResultExt` Cancel und Panic weiterhin unterscheiden kann. `TaskWakeRef` bleibt ein 8-Byte-atomar-freier Handle, `TaskHdr` bleibt 56 Byte; beide werden per Compile-Time-`assert_size!` fixiert.

## Details zur Leistungsbewertung

${ ./bench/detail.md }
