# hio_exec

Núcleo de planificación de un solo núcleo de hio. Un hilo del sistema operativo posee en exclusiva un núcleo de ejecución; las tareas, las colas de listos, la rueda de temporización y el pool de bloqueo pertenecen a dicho hilo. La ruta caliente de planificación no toma bloqueos ni emite instrucciones atómicas.

Ofrece a los niveles superiores tres cosas: crear y despertar tareas, despertar tareas según fecha límite y delegar llamadas bloqueantes en hilos fuera del núcleo. Los eventos de finalización los empuja el driver del llamante, de modo que el mismo núcleo puede ejecutarse sobre drivers reales de plataforma o sobre un backend de pruebas determinista en memoria pura.

## Pruebas de rendimiento

${ ./bench.md }

## Características principales

- Conteo de referencias con sesgo: la cabecera de tarea de 56 bytes utiliza un contador ordinario en el hilo propietario; solo los despertadores clonados entre núcleos usan el contador remoto. El despertar local, el clonado y la liberación son lecturas y escrituras ordinarias.
- Rastros de tareas paginados: cinco clases de tamaño de 128 a 2048 bytes se particionan de páginas de 16 KiB con alineación de 16 bytes; cada núcleo cachea bloques libres. Las rutas calientes de creación y finalización no emiten instrucciones atómicas, y las direcciones permanecen inmutables durante la vida de la tarea. Cuando todos los bloques de una página son devueltos, la página se entrega directamente al asignador global. Una clase de tamaño que no se usa durante un ciclo completo de 1 Hz también descarga los bloques cacheados de vuelta a la página, de modo que los núcleos ociosos no retengan memoria a largo plazo. Los futures con requisitos de alineación superiores a 16 bytes recurren a asignación independiente en el montón.
- Despertar raíz sin atómicas: el despertador del future raíz de `block_on` guarda el recuento de referencias y el bit de despertar en unidades ordinarias del hilo propietario. El despertar local, el clonado y la liberación no emiten instrucciones atómicas; solo los despertadores clonados a otros hilos se promueven a referencias fuertes y notifican mediante campos atómicos. Los despertares entre núcleos se emiten a través de un único slot de gancho sin bloqueo; ya no se toma bloqueo por cada despertar. Al recibir la señal de apagado, primero se drenan las señales inter-core en tránsito y luego las referencias locales supervivientes se convierten a recuento de referencias fuertes; los despertadores tardíos los recoge el último hilo que los libera.
- Bucle de entrada única: el executor realiza solo una entrada de contexto por iteración; los tiques de despertar, el avance del tiempo y la conducción de tareas reutilizan el mismo estado de entrada. En iteraciones sin temporizadores, el reloj de recolección se muestrea de forma perezosa cada 64 iteraciones. Los bucles ociosos o puramente locales ya no invocan el reloj en cada iteración.
- Spinning adaptativo impulsado por despertar remoto: el presupuesto de espera solo se reinicia a `SHORT_SPIN_CNT` cuando realmente fluyen tiques inter-core o cuando el future raíz observa un despertar remoto. Cada ciclo de spinning que no encuentra trabajo reduce el presupuesto a la mitad. Los bucles de E/S de un solo núcleo quedan así sin spinning antes de la espera en kernel, y ante una ráfaga del productor remoto pueden capturar el siguiente despertar de inmediato.
- Las tareas no portan referencias: las tareas creadas a través del contexto de un núcleo registran únicamente el identificador del contexto, el puntero al buzones y la generación; con ello se ahorra un recuento de referencia tanto en la creación como en la destrucción. Los tiques inter-core caen directamente en el buzones correspondiente; ya no se recorre el registro global. Los buzones se reutilizan por generación y los tiques caducados se devuelven al emisor, de modo que un despertador tardío nunca escribe en un contexto nuevo.
- Cola de listos sin asignación: un anillo fijo de 2 KB reside permanentemente en caché L1, junto a un slot de último despertar y una lista intrusiva de desbordamiento que reutiliza campos de la cabecera de tarea. Tras la punta de demanda, la cola regresa a su ocupación fija.
- Temporización en tiempo constante: la rueda de tiempo de mapa de bits de cuatro niveles y 64 ranuras ocupa en total 4 KB. El próximo plazo se calcula en un solo paso mediante rotación del mapa de bits y recuento de ceros finales, saltando todas las ranuras vacías. Además se ofrece un `TimerSlot` independiente que puede reinstalarse y cancelarse in situ. `with_tick_ns` permite cambiar la escala a 250 µs o 500 µs; la disposición de cuatro niveles con 64 ranuras y el uso de 4 KB permanecen inalterados, mientras que la duración máxima representable por una vuelta completa se reduce al acortar la escala. Los plazos subescalados siguen una vía rápida de nanosegundos precisos: mientras no venzan, la lista enlazada no se modifica; al propagarse entre niveles, toda la lista de vencidos se redistribuye por lotes, manteniendo el orden FIFO dentro de cada ranura. La cancelación por lotes solo recalcula una vez tras extraer el valor mínimo actual, evitando un escaneo individual elemento a elemento.
- Reloj de pared perezoso y ganchos post-despertar: `now_ns` / `now_ms` leen el reloj monótono almacenado en caché por el ejecutor de cada vuelta; `wall_clock_us` / `wall_clock_ms` emplean calibración perezosa para evitar llamadas de sistema `clock_gettime` de alta frecuencia. `register_wake_hook` permite que pools de conexiones o máquinas de estados registren callbacks de bajo coste, organizados por generación, para ejecutarlos tras el retorno del kernel al despertar.
- Programación por grupos ponderados: los grupos de programación auxiliares se seleccionan según el tiempo de ejecución virtual escalado mínimo. La conversión de cuotas utiliza recíprocos fijos precalculados: basta una multiplicación-acumulación y un desplazamiento a la derecha para contabilizar, sin recurrir a división entera. Cada sondeo factura según la diferencia del reloj de pared, con un corte cooperativo como límite superior por factura; el tiempo en que un hilo de núcleo es interrumpido por el sistema operativo no se imputa al grupo interrumpido. Un bloqueo real dentro de `poll` también se contabiliza como un solo corte, ya que el hilo ocupa de forma exclusiva todo el núcleo y la tarea bloqueada debería haberse delegado al pool de bloqueos. Los núcleos que nunca usan grupos auxiliares omiten por completo la reanudación en estado inactivo.
- Recogida de memoria ociosa: un gancho de recogida a 1 Hz avanza con el bucle; las tablas de slots, los pools de búferes o los controladores pueden devolver memoria física ociosa a través de él sin necesidad de una tarea de temporización dedicada. Los ganchos viven en una tabla de slots densa con marcas de generación; el registro y la comprobación de actividad son de tiempo constante. La instantánea del tick reutiliza el mismo búfer, de modo que en régimen estable no se realiza ninguna asignación. Las clases de tamaño ociosas de la tabla de slots de tareas también se enganchan a este tick, y el tiempo de la próxima recogida solo entra en el límite de espera cuando efectivamente hay bloques cacheados.
- Pool de bloqueo con inicio perezoso: solo la primera tarea de bloqueo crea el hilo de trabajo; tras el tiempo de espera de ociosidad, el hilo termina por sí mismo. Los núcleos que no usaron la capacidad de bloqueo no dejan hilos residuales. El resultado se devuelve por un canal de un solo valor sin bloqueo; la parte que espera realiza polling sin tomar bloqueo, y tanto la cancelación como el cierre del pool se convierten en errores explícitos.
- Apagado ordenado: el ejecutor cierra primero el despertador raíz, luego cancela las tareas activas, vacía la rueda de tiempo, reúne los hilos de trabajo y, al final, libera el driver. Los despertares tardíos solo encontrarán una señal ya cerrada.
- Doble vía `no_std` + `alloc`: la función predeterminada `std` proporciona el reloj del sistema, el pool de hilos de bloqueo y la conversión de errores de la biblioteca estándar. Con las funciones predeterminadas desactivadas, el núcleo de planificación, la rueda de temporización y los buzones de tiques se compilan por completo; el estado local lo porta una interfaz de slot unificada. Las plataformas a desnudo pueden registrar mediante `register_bare_tls_hook` una devolución de llamada de «identificador del núcleo actual + puntero al slot por núcleo»; si no hay registro, se recurre al slot estático integrado del núcleo 0.

## Estructura de archivos

- `src/lib.rs`: descripción general a nivel de paquete y exportación de interfaces públicas.
- `src/task/`: encabezados de tarea, recuento de referencias con sesgo, máquinas de estados y manejadores de tareas primitivos.
- `src/slab.rs`: cachés de ranuras de tareas por clase de tamaño y núcleo, fragmentación en bloques de 16 KiB y reciclaje a nivel de página.
- `src/tls.rs`: ranuras unificadas para el estado local de núcleo, datos locales del hilo anfitrión y callbacks de ranuras en modo bare-metal.
- `src/cold_mutex.rs`: exclusión mutua para rutas frías: `Mutex` del anfitrión o bloqueo de autoespera de un solo byte en modo bare-metal.
- `src/portable.rs`: convergencia ante pánico, terminación por desbordamiento del recuento de referencias y retroceso mediante desalojo.
- `src/waker.rs`: tablas de despertar de doble vía, despertadores prestados y buzones de tickets entre núcleos.
- `src/queue/`: anillo de listas listas, listas enlazadas de desbordamiento, presupuesto cooperativo y contexto de núcleo.
- `src/timer/`: ruedas de tiempo, primitivas de suspensión y tiempo de espera, temporizadores periódicos y ganchos de reciclaje.
- `src/blocking.rs`: pool de hilos de bloqueo creados bajo demanda y que se retiran al quedar inactivos (solo `std`).
- `src/exec/`: bucle del ejecutor, reloj del sistema y secuencia de cierre.
- `src/join.rs`: manejadores de unión de tareas y extensión de resultados.
- `src/comb.rs`: `join`, `try_join`, `select` y `Either` sin asignaciones.
- `src/error.rs`: causas de fallo de las tareas.
- `examples/exec_loop.rs`: demostración completa: creación de tareas derivadas, desalojo, temporización, bloqueo y limpieza al cerrar.

## Uso e interfaz

```rust
//! Conducir un `Executor` sobre un backend mock determinista: crear tareas,
//! ceder de forma cooperativa, esperar sleep, interval y timeout, offload un
//! cierre de bloqueo, montar un gancho de recogida a 1 Hz y demostrar que al destruir el executor
//! las tareas en segundo plano se cancelan.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Recuenta los ticks de recogida recibidos.
struct TickHook {
  /// Número de ticks recibidos.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Establece una bandera cuando el future que lo retiene se descarta.
struct DropProbe {
  /// Bandera compartida con el hilo principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor de demostración recolectado.
struct Summary {
  /// Salida de la tarea creada, leída a través de `JoinResultExt`.
  joined: u32,
  /// Salida de una tarea creada a través de la entrada libre.
  nested: u32,
  /// Salida del cierre de bloqueo offloadado.
  offloaded: u32,
  /// Número de ticks de recogida recibidos durante el sueño del future raíz.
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
    // La tarea creada cede tres veces antes de producir su valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // La entrada libre apunta al contexto en el que el hilo actual ha entrado.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // El cierre de bloqueo se ejecuta fuera del núcleo y el resultado se devuelve a través del bucle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un tick por período, proporcionado por la misma rueda de temporización de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // El sleep interno supera el vencimiento, por lo que la carrera expira primero.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tarea cancelada informa de la cancelación en lugar del valor de retorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Tras que el reloj simulado supere un intervalo, se dispara el gancho de 1 Hz.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tarea de segundo plano reside aquí; descartar el executor la cancela.
    // El explorador lo captura el future, por lo que una tarea no consultada igualmente lo descarta.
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

`Executor<D, C = SystemClock>` es un alias de `ExecutorWithClock<D, C>` bajo `std`, que ata un contexto de núcleo a un driver. A desnudo no hay reloj del sistema, por lo que `Executor<D, C>` debe indicar el tipo de reloj explícitamente. Una sola estructura genérica cubre ambas variantes de compilación; el bucle y el orden de cierre se escriben una sola vez.

- `new`, `with_driver_clock`, `with_clock`: construcción respectivamente con el reloj del sistema, el reloj propio del driver o un reloj arbitrario; `new` solo está disponible bajo `std`.
- `driver`, `ctx`, `local_wake`, `enter`: recuperar el driver, el contexto de núcleo, el manejador de despertar del bucle o entrar en el contexto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: crear una tarea, enviar un cierre de bloqueo y configurar el pool antes de su creación; los dos últimos solo existen bajo `std`.
- `set_poll_budget`, `poll_budget`: instalar o leer el presupuesto de polling; `PollBudget` distingue entre presupuesto de tareas cooperativas y presupuesto de polling intensivo en usuario. `from_mode` mapea `PollMode::BusyPoll` a una ventana de spinn de hasta 50 µs; las demás estrategias de espera conservan el presupuesto de interrupción.
- `register_reclaim`, `unregister_reclaim`: añadir o eliminar ganchos de recuperación a 1 Hz.
- `block_on`: conduce el future raíz. Cada iteración primero vacía los tiques inter-core, avanza la rueda de temporización y el tick de recogida, y ejecuta un presupuesto cooperativo. La vía rápida de un solo núcleo entra directamente en la siguiente iteración si la cola local, los tiques pendientes o el despertar raíz aún tienen trabajo; solo espera cuando los tres están vacíos. Sin temporizadores y con `has_dirty_reclaim()` del driver en falso, se pasa `None` para un bloqueo infinito; en caso contrario se espera de forma acotada según el vencimiento más próximo. La comprobación de cola local vacía solo lee el recuento de longitud; no recorre el anillo de listos. Una iteración en la que la rueda no tiene vencimientos, no tiene ganchos de recogida y el driver no está sucio omite la lectura del reloj; la lectura queda detenida en la posición del último avance. Los vencimientos relativos y ticks periódicos montados con posterioridad primero refrescan esa lectura con el reloj y luego la resuelven a tiempo absoluto. La reentrada dentro de un future conducido por sí mismo devuelve un error directamente.
- Implementa `Clock` y `LocalSpawn`; la destrucción cierra señales, cancela tareas, reúne hilos de trabajo y libera el driver en un orden fijo.

`SystemClock` usa `Instant` como origen; su lectura son nanosegundos monótonos que excluyen el tiempo de suspensión del sistema. Solo se proporciona bajo `std`. A desnudo, el llamador pasa su propio `Clock` a través de `with_clock`.

### Contexto de núcleo y tareas

`CoreContext` mantiene la cola de listos, la tabla de tareas activas, la rueda de tiempo, el buzón de tickets inter-núcleo y el pool de bloqueo.

- `new`, `with_now_ns`: crear desde cero o con una lectura dada.
- `enter`: entrar en el contexto hasta que se destruya el guardián; `spawn` deriva tareas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ejecutar un ciclo de presupuesto cooperativo, hasta que quede inactivo, o procesar solo tickets remotos.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avance y consulta de la línea temporal. `next_deadline_ns` lee una caché que se refresca en cada montaje, retirada y avance; la consulta en sí no pide prestado la rueda.
- `next_slab_reclaim_ns`: el próximo tick de recogida de 1 Hz para slots de tareas ociosos; solo se devuelve cuando hay bloques cacheados.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` solo están disponibles bajo `std`.

La cola de listas se controla mediante `CoreContext::drive_budget` y `has_queued`. `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` y `clear` son detalles internos de la disposición del crate. `drive_budget` devuelve un `DriveStat { polled, has_more }`. `COOP_BUDGET` es el presupuesto cooperativo público; la capacidad del anillo, el límite máximo de extracciones LIFO consecutivas y las formas fijas son constantes internas del crate, sin nombres expuestos externamente.

`spawn_local` y `try_spawn_local` crean tareas en el contexto actualmente entrado; `yield_now` cede una vez y deja la reprogramación al extremo FIFO. `RawTask` ofrece planificación a nivel de tarea, cancelación, despertar y conexión. `TaskSched` es el contrato de planificador que porta la tarea; `TaskHdr` es un encabezado de tarea de 56 bytes fijos; `current_owner_id` devuelve el identificador de propietario del hilo actual.

La tarea de unión que espera un `JoinHandle<T>` se programa por notificación de finalización en el extremo FIFO, no en el slot de último despertar: las tareas hermanas de una que acaba de completarse suelen terminar en la misma iteración; ejecutar primero la parte unidora solo haría que volviera a bloquearse. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; bajo `std` ese alias es `io::Result<T>` y a desnudo es `hio_trait::IoResult<T>` independiente de asignación. Ofrece `is_finished`, `cancel`, `detach` y `abort`. `JoinResultExt` añade al resultado `exec_error`, `is_cancelled`, `is_panicked` y `unwrap_or_cancel`, permitiendo tratar la cancelación y el pánico de forma diferenciada.

### Temporización

`TimerWheel` es una rueda de tiempo de mapa de bits de cuatro niveles. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` y `next_deadline_ns` cubren la instalación, desactivación, avance y consulta. `SLOT_CNT` y `WHEEL_SPAN` son constantes internas de disposición del crate; `NS_PER_TICK` es la escala predeterminada pública y `NS_PER_TICK_NZ` es su forma `NonZeroU64` para constructores de escala. `tick_ns` y `span_ns` informan de la escala en ejecución y de la duración máxima representable. `WHEEL_SPAN` siempre se cuenta en unidades de escala (2²⁴ ticks), por lo que `span_ns = WHEEL_SPAN × tick_ns`: con 1 ms por defecto, abarca unos 4,7 h; con 250 µs, unos 70 min; con 125 µs, unos 35 min.

`sleep` y `sleep_until` devuelven `Sleep` con un `TimerNode` incrustado, sin asignación de memoria; el nodo se inicializa en sitio en el primer polling. Por tanto, un `Timeout` cuyo future interno ya está listo y nunca se consulta solo escribe la descripción del vencimiento sin construir el nodo; `node` devuelve `None` antes del primer polling. `timeout` y `timeout_at` devuelven `Timeout<F>`; el vencimiento informa `Elapsed`. `interval` devuelve `Interval`; `tick` avanza por período y omite los ticks atrasados. `Deadline` acepta `Instant` (solo `std`) o una lectura en nanosegundos.

`register_reclaim`, `try_register_reclaim` y `unregister_reclaim` gestionan los ganchos de reciclaje de 1 Hz que se asocian a un contexto, con intervalo `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` informa del número de nodos activados y de ganchos ejecutados durante un avance. El registro se asocia al contexto activo en el momento de la llamada o al contexto nombrado por `Executor`/`CoreContext`. El `ReclaimId` devuelto registra el contexto propietario y la clave de ranura con su generación, y no implementa `Send`: la desregistración solo comprueba el propietario, independientemente del contexto actualmente activo; una vez destruido el propietario, devuelve `false`.

`WeakReclaim<T>` registra tras degradar `Rc<T>` a referencia débil; el latido de reclaim no extiende la vida útil del propietario: cada latido solo intenta la promoción una vez, si el propietario ya ha sido liberado pasa a ser una operación nula, `is_alive` y `has_reclaim` devuelven `false`, y el bucle inactivo se detiene indefinidamente en consecuencia. `new` envuelve al propietario; `is_alive` verifica directamente si sigue vivo.

### Pool de bloqueo

El pool de bloqueo en su conjunto vive bajo la función `std`. `BlockingPool` crea su primer hilo de trabajo en la primera llamada a `spawn`; los hilos inactivos más allá de `idle_timeout` terminan por sí mismos.

- `new(cfg)`, `with_wake(cfg, wake)`: crean el pool según la configuración; el segundo incorpora una fuente de despertar para el bucle.
- `spawn`: envía el cierre y devuelve `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: consultar contadores o cerrar el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: límite predeterminado `DEFAULT_MAX_THREAD`, tiempo de ociosidad predeterminado `DEFAULT_IDLE_TIMEOUT`; `worker_init` es un gancho que cada hilo de trabajo ejecuta una vez antes de su primera tarea. El valor predeterminado es un no-op; la plataforma puede usarlo para fijar el anclaje a núcleos de eficiencia o la QoS de segundo plano.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` y ofrece `is_finished`, `cancel` y `abort`; descartar el manejador cancela la tarea.
- `spawn_blocking` y `try_spawn_blocking`: envían el cierre al contexto actualmente entrado.

### Despertar inter-núcleo y errores

`WakeDrainQueue` es la bandeja de billetes en el lado del hilo propietario; `set_remote_wake` instala la fuente de despertar del bucle; `WakeReturn` es el manejador de productor que se entrega al hilo remoto.

Los tickets entre núcleos se entregan directamente al puntero del buzón almacenado en el registro de la tarea, sin pasar por ningún registro ni adquirir bloqueos. Los buzones se reutilizan por generación; los tickets cuya generación no coincide se devuelven sin modificar al emisor, de modo que los despertadores retrasados no se escriben en el nuevo contexto. Al destruirse un contexto, su buzón vuelve al pool de reutilización del proceso, en lugar de ser desregistrado.

`ExecError` distingue entre cancelación de tarea, pánico de tarea, ausencia de executor y executor ya cerrado. Bajo `std` se convierte a `std::io::Error`; a desnudo, a `hio_trait::IoError`, codificando la causa concreta en el campo de código de sistema original. Por ello `JoinResultExt` sigue pudiendo distinguir cancelación de pánico. `TaskWakeRef` mantiene un manejador de 8 bytes sin atómicas; `TaskHdr` mantiene 56 bytes. Ambos quedan fijados en tiempo de compilación con `assert_size!`.

## Detalle de las pruebas de rendimiento

${ ./bench/detail.md }
