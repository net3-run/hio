[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Núcleo de planificación monohilo de hio. Un hilo del sistema operativo tiene en exclusiva un núcleo de ejecución; las tareas, la cola de listos, la rueda de tiempo y el pool de bloqueo pertenecen a ese hilo. La ruta caliente de planificación no adquiere bloqueos ni emite instrucciones atómicas.

Ofrece a los niveles superiores tres cosas: crear y despertar tareas, despertar tareas según fecha límite y delegar llamadas bloqueantes en hilos fuera del núcleo. Los eventos de finalización los empuja el driver del llamante, de modo que el mismo núcleo puede ejecutarse sobre drivers reales de plataforma o sobre un backend de pruebas determinista en memoria pura.

## Características principales

- Conteo de referencias con sesgo: la cabecera de tarea de 56 bytes utiliza un contador ordinario en el hilo propietario; solo los despertadores clonados entre núcleos usan el contador remoto. El despertar local, el clonado y la liberación son lecturas y escrituras ordinarias.
- Las tareas no retienen referencias: las tareas derivadas a través del contexto de núcleo solo registran su hilo y número de contexto, eliminando una referencia al generar y otra al liberar. El buzón solo las localiza por número cuando el ticket regresa.
- Cola de listos sin asignación: un anillo fijo de 2 KB reside permanentemente en caché L1, junto a un slot de último despertar y una lista intrusiva de desbordamiento que reutiliza campos de la cabecera de tarea. Tras la punta de demanda, la cola regresa a su ocupación fija.
- Temporización en tiempo constante: una rueda de tiempo de mapa de bits de cuatro niveles con 64 slots ocupa en total 4 KB; el próximo plazo límite se calcula en una sola operación mediante rotación del mapa de bits y conteo de ceros finales, saltando todos los slots vacíos.
- Recuperación de memoria libre: los ganchos de recuperación a 1 Hz avanzan con el bucle; la tabla de slots, el pool de búferes o el driver pueden aprovecharlos para devolver memoria física libre, sin necesidad de tareas de temporización dedicadas.
- Inicio diferido del pool de bloqueo: el primer trabajo bloqueante crea los hilos de trabajo; tras el tiempo de espera en estado libre, los hilos terminan por sí solos. Los núcleos que no usan la capacidad de bloqueo no retienen hilos.
- Apagado ordenado: el ejecutor cierra primero el despertador raíz, luego cancela las tareas activas, vacía la rueda de tiempo, reúne los hilos de trabajo y, al final, libera el driver. Los despertares tardíos solo encontrarán una señal ya cerrada.

## Estructura de archivos

| Archivo                 | Contenido                                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Descripción general a nivel de paquete y exportación de la API pública.                                     |
| `src/task.rs`           | Cabecera de tarea, conteo de referencias con sesgo, máquina de estados y manejador de tarea bruto.          |
| `src/waker.rs`          | Tabla de despertadores de doble vía, despertador por referencia y buzón de tickets entre núcleos.           |
| `src/queue.rs`          | Anillo de listos, lista de desbordamiento, presupuesto cooperativo y contexto de núcleo.                    |
| `src/timer.rs`          | Rueda de tiempo, primitivas de sueño y tiempo de espera, temporización periódica y ganchos de recuperación. |
| `src/blocking.rs`       | Pool de hilos de bloqueo con creación bajo demanda y salida en estado libre.                                |
| `src/exec.rs`           | Bucle del ejecutor, reloj del sistema y orden de apagado.                                                   |
| `src/join.rs`           | Manejador de unión de tareas y extensiones de resultado.                                                    |
| `src/error.rs`          | Causas de fallo de tareas.                                                                                  |
| `examples/exec_loop.rs` | Demostración completa: derivación de tareas, cesión, temporización, bloqueo y limpieza al apagar.           |

## Uso e interfaz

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

La demostración completa está en `examples/exec_loop.rs` y se ejecuta sobre el backend de pruebas determinista.

## Interfaz

### Ejecutor

`Executor<D, C = SystemClock>` asocia un contexto de núcleo con un driver.

- `new`, `with_driver_clock`, `with_clock`: construcción con el reloj del sistema, el reloj del propio driver o un reloj arbitrario, respectivamente.
- `driver`, `ctx`, `local_wake`, `enter`: recuperar el driver, el contexto de núcleo, el manejador de despertar del bucle o entrar en el contexto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivar tareas, enviar cierres bloqueantes y configurar el pool antes de su creación.
- `register_reclaim`, `unregister_reclaim`: añadir o eliminar ganchos de recuperación a 1 Hz.
- `block_on`：impulsa el future raíz. Cada ronda primero vacía los tickets intercore, avanza la rueda de tiempo y el ritmo de recolección, y ejecuta una ronda de presupuesto cooperativo; la ruta rápida de núcleo único ingresa directamente a la siguiente ronda si aún hay trabajo en la cola local, en tickets pendientes o en reactivaciones raíz, y solo espera cuando las tres están vacías. Si no hay temporizador y `has_dirty_reclaim()` del driver es falso, se pasa `None` para bloquear de forma infinita; en caso contrario, se espera de forma acotada según el plazo más cercano. La comprobación de cola local vacía solo lee el recuento de longitud; no barre el anillo de listos. Reentrar dentro de un future impulsado por el propio driver provocará un error inmediato.
- Implementa `Clock` y `LocalSpawn`; la destrucción cierra señales, cancela tareas, reúne hilos de trabajo y libera el driver en un orden fijo.

`SystemClock` toma `Instant` como origen; las lecturas son nanosegundos monótonos y excluyen el tiempo de suspensión del sistema.

### Contexto de núcleo y tareas

`CoreContext` mantiene la cola de listos, la tabla de tareas activas, la rueda de tiempo, el buzón de tickets inter-núcleo y el pool de bloqueo.

- `new`, `with_now_ns`: crear desde cero o con una lectura dada.
- `enter`: entrar en el contexto hasta que se destruya el guardián; `spawn` deriva tareas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ejecutar un ciclo de presupuesto cooperativo, hasta que quede inactivo, o procesar solo tickets remotos.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanzar y consultar la línea temporal.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` es una cola de listos sin asignación que ofrece `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` y consulta de longitud; `drive_budget` devuelve `DriveStat { polled, has_more }`. Su forma fija la describen las constantes `L1_RING_CAP`, `LIFO_STREAK_MAX` y `COOP_BUDGET`.

`spawn_local` y `try_spawn_local` derivan tareas al contexto actualmente entrado; `yield_now` cede una vez y delega la reprogramación al extremo FIFO. `RawTask` y `LocalWakeHandle` proporcionan planificación, cancelación, despertar y unión a nivel de tarea; `TaskSched` es el contrato de planificador que porta cada tarea, `TaskHdr` es la cabecera de tarea fija de 56 bytes y `current_owner_id` devuelve el identificador de propietario del hilo actual.

`JoinHandle<T>` implementa `Future<Output = io::Result<T>>` y ofrece `is_finished`, `cancel`, `detach` y `abort`. `JoinResultExt` añade sobre el resultado `exec_error`, `is_cancelled`, `is_panicked` y `unwrap_or_cancel`, permitiendo distinguir y tratar por separado la cancelación y el pánico.

### Temporización

`TimerWheel` es una rueda de tiempo de mapa de bits de cuatro niveles; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration` y `next_deadline_ns` cubren montaje, desmontaje, avance y consulta. `TOTAL_SLOT`, `WHEEL_SPAN` y `NS_PER_TICK` describen su graduación fija.

`sleep` y `sleep_until` devuelven un `Sleep` que incrusta un `TimerNode`, sin asignar memoria; `timeout` y `timeout_at` devuelven `Timeout<F>` y reportan `Elapsed` al vencer; `interval` devuelve `Interval`, y `tick` avanza por periodo omitiendo los latidos acumulados. `Deadline` acepta `Instant` o una lectura en nanosegundos.

`register_reclaim`, `try_register_reclaim` y `unregister_reclaim` gestionan los ganchos de recuperación a 1 Hz en el contexto entrado, con periodo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa del número de nodos disparados y de ganchos ejecutados en un avance.

### Pool de bloqueo

`BlockingPool` crea el primer hilo de trabajo solo en el primer `spawn`; los hilos que superan `idle_timeout` en estado libre terminan por sí solos.

- `new`, `with_wake`: creación sin o con fuente de despertar del bucle.
- `spawn`: envía el cierre y devuelve `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: consultar contadores o cerrar el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: límite por defecto `DEFAULT_MAX_THREAD`, tiempo libre por defecto `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` y ofrece `is_finished`, `cancel` y `abort`; descartar el manejador cancela la tarea.
- `spawn_blocking` y `try_spawn_blocking`: envían el cierre al contexto actualmente entrado.

### Despertar inter-núcleo y errores

`WakeDrainQueue` es el buzón de tickets en el lado del hilo propietario; `set_remote_wake` instala la fuente de despertar del bucle. `WakeReturn` es el manejador de productor entregado al hilo remoto. `WakerRef` es un despertador por referencia que no incrementa el conteo.

El buzón de cada contexto de núcleo se registra en el registro por fragmentos con el hilo propietario y el número de contexto; el manejador de productor solo se recupera por número cuando el ticket regresa. El registro se elimina únicamente al cerrar el buzón; los tickets tardíos los libera el remitente in situ.

`ExecError` distingue cancelación de tarea, pánico de tarea, ausencia de ejecutor y ejecutor ya cerrado, y puede convertirse en `std::io::Error`.
