[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Nucleul de programare pe un singur nucleu al hio. Un fir de sistem de operare deține exclusiv un nucleu de execuție; taskurile, coada de gata, roata temporală și piscina de blocare aparțin acestui fir. Calea fierbinte de programare este fără blocare și nu emite instrucțiuni atomice.

Oferă straturilor superioare trei lucruri: crearea și trezirea taskurilor, trezirea taskurilor la termen limită și predarea apelurilor de blocare firelor din afara nucleului. Evenimentele de finalizare sunt furnizate de driverul apelantului, deci același nucleu poate rula atât pe drivere reale de platformă, cât și pe un backend de testare determinist, în memorie pură.

## Caracteristici principale

- Numărare de referințe cu bias: antetul de 56 de octeți al taskului folosește o numărătoare obișnuită pe firul proprietar; doar trezitoarele clonate inter-nuclear trec prin numărătoarea remote. Trezirea locală, clonarea și eliberarea sunt toate citiri/scrieri obișnuite.
- Taskurile nu dețin referințe: taskurile derivate prin contextul nuclear înregistrează doar firul proprietar și numărul de context; la generare și la eliberare se economisește câte o operație de numărare a referințelor; lădița caută după număr abia când biletul revine.
- Coadă de gata fără alocare: un inel fix de 2 KB rezident în memoria L1, plus un slot pentru ultima trezire și o listă invazivă de overflow care reutilizează câmpurile antetului de task; după ce vârfura se retrage, coada revine la ocupația fixă.
- Programare în timp constant: o roată temporală pe patru niveluri, cu hărți de biți a câte 64 de sloturi, ocupând în total 4 KB; următorul termen limită se calculează o singură dată prin rotirea hărții de biți și numărarea zerourilor din coadă, toate sloturile goale fiind ocolite.
- Recuperare a memoriei libere: un hook de recuperare la 1 Hz avansează odată cu bucla; tabla de sloturi, piscina de buffer sau driverul pot astfel returna memorie fizică liberă, fără un task de programare dedicat.
- Pornire leneagă a piscinei de blocare: abia primul task de blocare creează firul de lucru; după timeout-ul de inactivitate, firul se termină singur; nucleele care nu folosesc capacitatea de blocare nu lasă fire reziduale.
- Închidere ordonată: executorul închide mai întâi trezirea rădăcină, apoi anulează taskurile active, golește roata temporală, unește firele de lucru și abia la final eliberează driverul; trezirile întârziate ating doar semnalul deja închis.

## Dispoziția fișierelor

| Fișier                  | Conținut                                                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Prezentare generală la nivel de pachet și export interfețelor publice.                           |
| `src/task.rs`           | Antetul taskului, numărarea de referințe cu bias, mașina de stări și handle-ul de task brut.     |
| `src/waker.rs`          | Tabel de trezire pe două căi, trezitor pe împrumut și lădiță de bilete inter-nuclear.            |
| `src/queue.rs`          | Inelul de gata, lista de overflow, bugetul de cooperare și contextul nuclear.                    |
| `src/timer.rs`          | Roata temporală, primitivele de somn și timeout, programarea periodică și hook-ul de recuperare. |
| `src/blocking.rs`       | Piscina de fire de blocare creată la cerere, cu ieșire la inactivitate.                          |
| `src/exec.rs`           | Bucla executorului, ceasul de sistem și ordinea de închidere.                                    |
| `src/join.rs`           | Handle-ul de conectare a taskului și extensia rezultatului.                                      |
| `src/error.rs`          | Cauzele eșecului taskului.                                                                       |
| `examples/exec_loop.rs` | Demonstrare completă: derivare task, cedere, programare, blocare și curățare la închidere.       |

## Utilizare și interfață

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

Demonstrarea completă se găsește în `examples/exec_loop.rs`, rulat pe backendul de testare determinist.

## Interfață

### Executor

`Executor<D, C = SystemClock>` leagă un context nuclear de un driver.

- `new`, `with_driver_clock`, `with_clock`: construiește respectiv cu ceasul de sistem, ceasul propriu al driverului sau un ceas arbitru.
- `driver`, `ctx`, `local_wake`, `enter`: recuperează driverul, contextul nuclear, handle-ul de trezire în buclă, sau intră în context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivă taskuri, trimite închisori de blocare, setează configurația piscinei înainte de creare.
- `register_reclaim`, `unregister_reclaim`: adaugă sau elimină hook-uri de recuperare la 1 Hz.
- `block_on`: conduce fiul rădăcină. Fiecare rundă curță mai întâi tichetele inter-nucleu, avansează roata de timp și ritmul de recuperare, apoi execută o rundă de buget colaborativ; calea rapidă monocore intră direct în următoarea rundă când coada locală, tichetele în așteptare sau activarea rădăcină mai conțin muncă, așteptând abia când toate trei sunt goale. În absența unui cronometru și când `has_dirty_reclaim()` al driverului este fals, se pasează `None` pentru o blocare nelimitată; în caz contrar, așteptarea este limitată în funcție de termenul limită cel mai apropiat. Verificarea colei locale goale citește doar contorul de lungime, fără a scana inelul de gata. Reintrarea în fiul condus de sine declanșează direct o eroare.
- Implementează `Clock` și `LocalSpawn`; distrugerea închide semnalul, anulează taskurile, unește firele de lucru și eliberează driverul, într-o ordine fixă.

`SystemClock` are `Instant` ca origine; lectura este în nanosecunde monotone, excluzând timpul de hibernare a sistemului.

### Context nuclear și taskuri

`CoreContext` deține coada de gata, tabelul de taskuri active, roata temporală, lădița de bilete inter-nuclear și piscina de blocare.

- `new`, `with_now_ns`: creează de la zero sau dintr-o lectură dată.
- `enter`: intră în context până la distrugerea pazașului; `spawn` derivă un task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: execută o rundă de buget de cooperare, rulează până la idle, sau procesează doar biletele remote.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avansează și interoghează linia temporală.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` este o coadă de gata fără alocare, oferind `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` și interogarea lungimii; `drive_budget` returnează `DriveStat { polled, has_more }`. Forma fixă este descrisă de constantele `L1_RING_CAP`, `LIFO_STREAK_MAX` și `COOP_BUDGET`.

`spawn_local` și `try_spawn_local` derivă taskuri în contextul curent intrat; `yield_now` cedează o dată și lasă rearanjarea pe capătul FIFO. `RawTask` și `LocalWakeHandle` oferă programare, anulare, trezire și conectare la nivel de task; `TaskSched` este contractul de programator pe care taskul îl poartă; `TaskHdr` este antetul de task de 56 de octeți; `current_owner_id` returnează numărul de proprietar al firului curent.

`JoinHandle<T>` implementează `Future<Output = io::Result<T>>`, oferind `is_finished`, `cancel`, `detach` și `abort`. `JoinResultExt` oferă pe rezultat `exec_error`, `is_cancelled`, `is_panicked` și `unwrap_or_cancel`, permițând tratarea distinctă a anulării și a panicii.

### Programare temporală

`TimerWheel` este o roată temporală pe patru niveluri, cu hărți de biți; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` acoperă montarea, dezactivarea, avansarea și interogarea; `TOTAL_SLOT`, `WHEEL_SPAN` și `NS_PER_TICK` descriu marcajul său fix.

`sleep` și `sleep_until` returnează un `Sleep` cu un `TimerNode` încorporat, fără alocare; `timeout` și `timeout_at` returnează `Timeout<F>`, raportând `Elapsed` la depășire; `interval` returnează `Interval`, iar `tick` avansează ciclic, ocolind bătătorile acumulate. `Deadline` acceptă `Instant` sau o lectură în nanosecunde.

`register_reclaim`, `try_register_reclaim` și `unregister_reclaim` administrează hook-urile de recuperare la 1 Hz pentru contextul intrat, cu intervalul `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportează numărul de noduri declanșate și numărul de hook-uri executate într-o avansare.

### Piscina de blocare

`BlockingPool` creează primul fir de lucru abia la prima chemare `spawn`; firele inactive mai mult de `idle_timeout` ies singure.

- `new`, `with_wake`: creează fără sau cu sursă de trezire în buclă.
- `spawn`: trimite închisorii și returnează `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observă contoarele sau închide piscina.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: limita implicită `DEFAULT_MAX_THREAD`, inactivitatea implicită `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementează `Future<Output = io::Result<R>>`, oferind `is_finished`, `cancel` și `abort`; abandonarea handle-ului anulează taskul.
- `spawn_blocking` și `try_spawn_blocking`: trimit închisorile în contextul curent intrat.

### Trezire inter-nucleară și erori

`WakeDrainQueue` este lădița de bilete de pe partea firului proprietar; `set_remote_wake` instalează sursa de trezire în buclă; `WakeReturn` este handle-ul producătorului predat firului remote; `WakerRef` este un trezitor pe împrumut, fără incrementare a numărării.

Lădița fiecărui context nuclear este înregistrată în registrul de slice după firul proprietar și numărul de context; taskurile iau handle-ul producătorului după număr abia când biletul revine. Lădița se deblochează doar la închidere; biletele întârziate sunt eliberate pe loc de expeditor.

`ExecError` distinge anularea taskului, panica taskului, lipsa executorului și executorul deja închis, și poate fi transformat în `std::io::Error`.
