[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

O núcleo de planificación de fío único de hio. Un fío do sistema operativo ten en exclusiva un núcleo de execución; as tarefas, as colas de listamento, a roda de tempo e o conxunto de bloqueo pertencen todas a ese fío. A vía quente de planificación non usa candos nin emite instrucións atómicas.

Prové tres cousas ás capas superiores: crear e espertar tarefas, espertar tarefas segundo un límite de tempo e entregar chamadas de bloqueo a fíos fora do núcleo. Os eventos de remate entran polo controlador do chamante, polo que o mesmo núcleo pode funcionar sobre controladores de plataforma reais e tamén sobre un backend de probas determinista en memoria pura.

## Características principais

- Conteo de referencia con sesgo: a cabeceira de tarefa de 56 bytes usa un contaxe ordinario no fío propietario; só os espertadores clonados entre núcleos recorren o contaxe remoto, mentres que a espertada local, o clonado e a liberación son lecturas e escrituras comúns.
- As tarefas non manteñen referencia: as tarefas derivadas a través do contexto do núcleo só rexistran o fío de pertenza e o número de contexto, reducindo o contaxe de referencia en un tanto na xeración como na liberación; a caixa de entrada só consulta polo número cando o billete retorna.
- Cola de listamento sen asignación: un aro fixo de 2 KB reside de forma permanente na caché L1; hai tamén un slot de espertada recente e unha lista encadeada intrusiva de desbordamento que reutiliza os campos da cabeceira da tarefa. Despois de que pase o pico, a cola volve á súa ocupación fixa.
- Temporización en tempo constante: a roda de tempo de catro niveis con 64 slots de bitmap ocupa un total de 4 KB; o seguinte límite de tempo calcúlase dunha soa vez mediante a rotación do bitmap e o contaxe de ceros finais, e todos os slots baleiros son omitidos.
- Recollida de memoria en ociosidade: o gancho de recollida a 1 Hz avanza co bucle; a táboa de slots, a pila de búfer ou o controlador pode devolver memoria física en ociosidade por medio deste, sen necesitar unha tarefa de temporización dedicada.
- Arranque perezoso do conxunto de bloqueo: só a primeira tarefa de bloqueo crea un fío de traballo; despois do temporizador de ociosidade, o fío remátase a si mesmo; os núcleos que non usan a capacidade de bloqueo non deixan fíos residuais.
- Apagado ordenado: o executor pecha primeiro a espertada raíz, logo cancela as tarefas activas, balea a roda de tempo, reúne os fíos de traballo e só ao final libera o controlador; as espertadas tardías só atoparán a señal xa pechada.

## Disposición de ficheiros

| Ficheiro                | Contido                                                                                                 |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Visión xeral do paquete e exportacións da interface pública.                                            |
| `src/task.rs`           | Cabeceira de tarefa, conteo de referencia con sesgo, máquina de estados e manxa da tarefa nai.          |
| `src/waker.rs`          | Táboa de espertada de dobre vía, espertadores en préstamo e caixa de entrada de billetes entre núcleos. |
| `src/queue.rs`          | Aro de listamento, lista de desbordamento, presuposto de colaboración e contexto do núcleo.             |
| `src/timer.rs`          | Roda de tempo, primitivas de sonso e tempo esgotado, temporización periódica e ganchos de recollida.    |
| `src/blocking.rs`       | Conxunto de fíos de bloqueo creado sob demanda e con saída en ociosidade.                               |
| `src/exec.rs`           | Bucle do executor, relo do sistema e orde de apagado.                                                   |
| `src/join.rs`           | Manxa de conexión de tarefas e extensión de resultado.                                                  |
| `src/error.rs`          | Causas de fallo das tarefas.                                                                            |
| `examples/exec_loop.rs` | Demostración completa: tarefas derivadas, cesión, temporización, bloqueo e limpeza no apagado.          |

## Uso e interface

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

A demostración completa está en `examples/exec_loop.rs`, executada sobre o backend de probas determinista.

## Interface

### Executor

`Executor<D, C = SystemClock>` liga un contexto de núcleo cun controlador.

- `new`, `with_driver_clock`, `with_clock`: constrúen con relo do sistema, relo propio do controlador ou calquera relo.
- `driver`, `ctx`, `local_wake`, `enter`: obteñen o controlador, o contexto de núcleo, a manxa de espertada do bucle ou entran no contexto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivan tarefas, entregan pechados de bloqueo e configuran o conxunto antes da súa creación.
- `register_reclaim`, `unregister_reclaim`: engaden e retiran ganchos de recollida a 1 Hz.
- `block_on`: conduce o futuro raíz. En cada ronda, limpa primeiro os boletos internúcleos, avanza a roda de tempo e o compás de recollida, e executa unha rolda de orzamento de colaboración; o camiño rápido monocore entra directamente na seguinte ronda cando na cola local, nos boletos pendentes ou no desperte da raíz aínda hai traballo; só espera cando as tres están baleiras. Sen temporizadores e cando o conductor `has_dirty_reclaim()` é falso, pásase `None` para un bloqueeo infinito; en caso contrario, agárdease de xeito acotado ata o límite de tempo máis próximo. A comprobación de cola local baleira só le a contaxe de lonxitude, sen escanear o anel de listo. A reentrada dentro dun futuro autoconducido produce un erro directamente.
- Implementa `Clock` e `LocalSpawn`; o destructor pecha a señal, cancela as tarefas, reúne os fíos de traballo e libera o controlador nunha orde fixa.

`SystemClock` ten como orixe `Instant`, con lecturas en nanosegundos monotóns, excluído o tempo de hibernación do sistema.

### Contexto do núcleo e tarefas

`CoreContext` contén a cola de listamento, a táboa de tarefas activas, a roda de tempo, a caixa de entrada de billetes entre núcleos e o conxunto de bloqueo.

- `new`, `with_now_ns`: créanse desde cero ou desde unha lectura dada.
- `enter`: entra no contexto ata que o garda se destrúe; `spawn` deriva tarefas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executa unha volta de presuposto de colaboración, corre ata quedar en ociosidade ou só procesa billetes remotos.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanza e consulta a liña temporal.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` é a cola de listamento sen asignación, que ofrece `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` e consulta de lonxitude; `drive_budget` devolve `DriveStat { polled, has_more }`. A forma fixa descríbena as constantes `L1_RING_CAP`, `LIFO_STREAK_MAX` e `COOP_BUDGET`.

`spawn_local` e `try_spawn_local` derivan tarefas no contexto actualmente entrado; `yield_now` cede unha vez e deixa a reordenación ao extremo FIFO. `RawTask` e `LocalWakeHandle` ofrecen planificación a nivel de tarefa, cancelación, espertada e conexión; `TaskSched` é o contrato do planificador que transporta a tarefa, `TaskHdr` é a cabeceira fixa de 56 bytes da tarefa, e `current_owner_id` devolve o número de propietario do fío actual.

`JoinHandle<T>` implementa `Future<Output = io::Result<T>>`, ofrece `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` ofrece sobre o resultado `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permitindo tratar a cancelación e o pánico de xeito distinto.

### Temporización

`TimerWheel` é unha roda de tempo de bitmap de catro niveis; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` cubren a anclaxe, a desanclaxe, o avance e a consulta; `TOTAL_SLOT`, `WHEEL_SPAN` e `NS_PER_TICK` describen a súa escala fixa.

`sleep` e `sleep_until` devolven un `Sleep` cun `TimerNode` integrado, sen asignar memoria; `timeout` e `timeout_at` devolven `Timeout<F>`, co tempo esgotado informado como `Elapsed`; `interval` devolve `Interval`, e `tick` avanza por compases e salta os compases acumulados. `Deadline` acepta `Instant` ou lecturas en nanosegundos.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` xestionan os ganchos de recollida a 1 Hz no contexto entrado, cun ciclo de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa do número de nós dispareados e do número de ganchos executados nun avance.

### Conxunto de bloqueo

`BlockingPool` só crea o primeiro fío de traballo na primeira `spawn`; os fíos en ociosidade que superan `idle_timeout` remátanse a si mesmos.

- `new`, `with_wake`: créanse sen ou cunha fonte de espertada do bucle.
- `spawn`: entrega un pechado e devolve `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observa contadores ou pecha o conxunto.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: límite por defecto `DEFAULT_MAX_THREAD`, ociosidade por defecto `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>`, ofrece `is_finished`, `cancel` e `abort`; descartar a manxa cancela a tarefa.
- `spawn_blocking` e `try_spawn_blocking`: entregan un pechado ao contexto actualmente entrado.

### Espertada entre núcleos e erros

`WakeDrainQueue` é a caixa de entrada de billetes no fío propietario; `set_remote_wake` instala a fonte de espertada do bucle; `WakeReturn` é a manxa de produtor entregada ao fío remoto; `WakerRef` é un espertador en préstamo que non incrementa o contaxe.

A caixa de entrada de cada contexto de núcleo rexístrase nun rexistro por fíos co fío propietario e o número de contexto; as tarefas só obteñen a manxa do produtor cando o billete retorna. A caixa de entrada só se baixa ao pechar; os billetes tardíos son liberados polo emisor no seu propio lugar.

`ExecError` distingue a cancelación de tarefa, o pánico de tarefa, a ausencia de executor e o executor xa pechado, e pode convertirse en `std::io::Error`.
