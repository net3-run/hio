[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Nucli de programació unicla de hio. Un fil del sistema operatiu és monopolitzat per un nucli d'execució; les tasques, la cua de tasques preparades, el rodat de temps i el pool de bloqueig pertanyen exclusivament a aquest fil. El camí calent de la programació no fa servir blocs ni emet instruccions atòmiques.

Proporciona tres coses a les capes superiors: crear i despertar tasques, despertar tasques segons un límit de temps, i delegar crides bloquejants en fils fora del nucli. Els esdeveniments de completament els injecta el conductor de la banda de la crida, de manera que el mateix nucli pot executar-se tant en conductors de plataformes reals com en un backend de proves determinista de memòria pura.

## Característiques principals

- Comptació de referències amb biaix: la capçalera de tasca de 56 bytes utilitza un comptador normal al fil propietari; només els despertadors clonats entre nuclis fan servir el comptador remot; el despertar local, el clonat i l'alliberament són lectures i escriptures normals.
- Les tasques no mantenen referències: les tasques derivades des del context del nucli només registren el fil associat i el número de context, estalviant un increment i un decrement de referència en la generació i l'alliberament respectivament; la bústia de recepció només busca pel número quan el tiquet torna.
- Cua de tasques preparades sense allocacions: un anell fix de 2 KB resideix permanentment a la memòria cau de primer nivell; a més, hi ha un cau de despertar recent i una llista enllaçada intrusiva d'estopament que reutilitza camps de la capçalera de tasca; quan retrocedeix el pic, la cua torna a la seva ocupació fixa.
- Temporització en temps constant: quatre nivells de rodat de temps de 64 caselles amb bitmaps ocupen 4 KB en total; el proper venciment es calcula en un sol pas mitjançant la rotació del bitmap i el compte de zeros de cua; les caselles buides s'ometen totes.
- Recuperació de memòria inactiva: un ganxo de recuperació de 1 Hz avança amb el cicle; la taula de caselles, el pool de buffers o el conductor poden aprofitar-ho per retornar memòria física lliure, sense necessitat d'una tasca programada dedicada.
- Pool de bloqueig amb inici diferit: el primer fil de treball només es crea quan arriba la primera tasca bloquejant; un cop superat el temps límit d'inactivitat, el fil s'acaba per si sol; els nuclis que no fan servir la capacitat de bloqueig no deixen fils residus.
- Tancament ordenat: l'executor primer tanca el despertar arrel, a continuació cancel·la les tasques actives, buida el rodat de temps i reunifica els fils de treball, i finalment lliura el conductor; els desperts tardans només arribaran a la senyal ja tancada.

## Disposició dels fitxers

| Fitxer                  | Contingut                                                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Visió general a nivell de paquet i exportació de la interfície pública.                           |
| `src/task.rs`           | Capçalera de tasca, comptació de referències amb biaix, màquina d'estats i mànec de tasca en cru. |
| `src/waker.rs`          | Taula de despertar de doble camí, despertador de préstec i bústia de tiquets entre nuclis.        |
| `src/queue.rs`          | Anell de tasques preparades, llista d'estopament, pressupost de cooperació i context del nucli.   |
| `src/timer.rs`          | Rotat de temps, primitius de son i temps límit, programació periòdica i ganchos de recuperació.   |
| `src/blocking.rs`       | Pool de fils de bloqueig creat sota demanda i amb sortida per inactivitat.                        |
| `src/exec.rs`           | Cicle de l'executor, rellotge del sistema i ordre de tancament.                                   |
| `src/join.rs`           | Mànec de connexió de tasca i extensions del resultat.                                             |
| `src/error.rs`          | Causa d'error de la tasca.                                                                        |
| `examples/exec_loop.rs` | Demostració completa: tasques derivades, cessió, programació, bloqueig i neteja en el tancament.  |

## Ús i interfícies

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

Vegeu la demostració completa a `examples/exec_loop.rs`, que s'executa sobre un backend de proves determinista.

## Interfícies

### Executor

`Executor<D, C = SystemClock>` associa un context de nucli amb un conductor.

- `new`, `with_driver_clock`, `with_clock`: construeixen respectivament amb el rellotge del sistema, el rellotge propi del conductor o qualsevol rellotge.
- `driver`, `ctx`, `local_wake`, `enter`: recuperen el conductor, el context del nucli, el mànec de despertar del cicle o entren al context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: deriven tasques, envien tancaments bloquejants o configuren el pool abans que es creï.
- `register_reclaim`, `unregister_reclaim`: afegeixen o eliminen ganchos de recuperació de 1 Hz.
- `block_on`: impulsa el future arrel. Cada ronda, primer es buiden els tiquets inter-nucle, s'avança el cercle de temps i el ritme de recollida, i s'executa una ronda de pressupost cooperatiu; el camí ràpid de nucli únic entra directament a la ronda següent si la cua local, els tiquets pendent o l'activació de l'arrel encara tenen feina, i només espera quan els tres estan buits. Sense temporització i quan el runtime indica que `has_dirty_reclaim()` és fals, es passa `None` per a un bloqueig infinit; en cas contrari, l'espera és limitada segons el termini més proper. La comprovació de cua local buida només llegeix el comptador de longitud i no escaneja l'anell de preparats. La reentració dins d'un future impulsat per si mateix genera un error directe.
- Implementa `Clock` i `LocalSpawn`; la destrucció tanca la senyal, cancel·la les tasques, reunifica els fils de treball i lliura el conductor en un ordre fix.

`SystemClock` té `Instant` com a origen; la lectura és en nanosegons monòtons i exclou el temps de suspensió del sistema.

### Context del nucli i tasques

`CoreContext` conté la cua de tasques preparades, la taula de tasques actives, el rodat de temps, la bústia de tiquets entre nuclis i el pool de bloqueig.

- `new`, `with_now_ns`: creen des de zero o amb una lectura donada.
- `enter`: entra al context fins que el guarda es destrueix; `spawn` deriva tasques.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executen un cicle de pressupost de cooperació, fins a l'inactivitat, o només processen tiquets remots.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avancen i interroguen la línia temporal.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` és una cua de tasques preparades sense allocacions, que ofereix `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` i consulta de longitud; `drive_budget` retorna `DriveStat { polled, has_more }`. La forma fixa la descriuen les constants `L1_RING_CAP`, `LIFO_STREAK_MAX` i `COOP_BUDGET`.

`spawn_local` i `try_spawn_local` deriven tasques al context actualment actiu; `yield_now` cedeix una vegada i delega la reprogramació a la banda FIFO. `RawTask` i `LocalWakeHandle` ofereixen programació, cancel·lació, despertar i connexió a nivell de tasca; `TaskSched` és el contracte del programador que porta la tasca, `TaskHdr` és la capçalera de tasca fixa de 56 bytes i `current_owner_id` retorna el número de propietari del fil actual.

`JoinHandle<T>` implementa `Future<Output = io::Result<T>>` i ofereix `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` afegeix al resultat `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, permetent tractar la cancel·lació i el pànic de manera diferenciada.

### Programació temporal

`TimerWheel` és un rodat de temps de bitmaps de quatre nivells; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration` i `next_deadline_ns` cobreixen la instal·lació, la revocació, l'avançament i la consulta; `TOTAL_SLOT`, `WHEEL_SPAN` i `NS_PER_TICK` descriuen la seva escala fixa.

`sleep` i `sleep_until` retornen un `Sleep` amb un `TimerNode` integrat, sense cap assignació de memòria; `timeout` i `timeout_at` retornen `Timeout<F>` i en cas de venciment reporten `Elapsed`; `interval` retorna `Interval`, i `tick` avança per períodes i omés els ticks acumulats. `Deadline` accepta `Instant` o una lectura en nanosegons.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` gestionen els ganchos de recuperació de 1 Hz del context actiu, amb un període de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa del nombre de nodes disparats i de ganchos executats en un sol avançament.

### Pool de bloqueig

`BlockingPool` només crea el primer fil de treball en el primer `spawn`; els fils que superen `idle_timeout` en estat inactiu s'acaben per si sols.

- `new`, `with_wake`: creen el pool sense o amb un origen de despertar del cicle.
- `spawn`: envia el tancament i retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observen els comptadors o tanquen el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: límit per defecte `DEFAULT_MAX_THREAD`, inactivitat per defecte `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` i ofereix `is_finished`, `cancel` i `abort`; descartar el mànec cancel·la la tasca.
- `spawn_blocking` i `try_spawn_blocking`: envien tancaments al context actualment actiu.

### Despert entre nuclis i errors

`WakeDrainQueue` és la bústia de tiquets del costat del fil propietari; `set_remote_wake` instal·la l'origen de despertar del cicle; `WakeReturn` és el mànec del productor que es passa al fil remot; `WakerRef` és un despertador de préstec que no incrementa el comptador.

La bústia de cada context de nucli es registra a un registre fragmentat pel fil propietari i el número de context; el mànec del productor només es recupera pel número quan el tiquet de la tasca torna. La bústia es dona de baixa només en tancar-se; els tiquets tardans els allibera el remitent al lloc.

`ExecError` distingeix entre cancel·lació de tasca, pànic de tasca, absència de l'executor i executor tancat, i es pot convertir a `std::io::Error`.
