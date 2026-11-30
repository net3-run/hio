[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

O núcleo de agendamento monofio de hio. Um thread do sistema operacional ocupa exclusivamente um núcleo de execução; tarefas, fila de prontidão, roda de tempo e pool de bloqueio pertencem todos a esse thread. O caminho crítico de agendamento não adquire lock nem emite instruções atômicas.

Oferece três coisas às camadas superiores: criar e despertar tarefas, despertar tarefas por prazo de expiração e delegar chamadas bloqueantes a threads fora do núcleo. Os eventos de conclusão são enviados pelo driver da parte chamadora, de modo que o mesmo núcleo pode rodar sobre drivers reais de plataforma ou sobre um backend de teste determinístico em memória pura.

## Características principais

- Contagem de referências com viés: o cabeçalho de tarefa de 56 bytes usa contagem simples na thread proprietária; apenas os despertadores clonados entre núcleos recorrem à contagem remota. Despertações locais, clonagens e liberações são leituras e gravações normais.
- Tarefas sem referência: tarefas derivadas pelo contexto de núcleo registram apenas a thread de origem e o número do contexto, economizando uma contagem na criação e outra na liberação. A caixa de entrada só consulta pelo número quando o bilhete retorna.
- Fila de prontidão sem alocação: um anel fixo de 2 KB permanece na cache de nível 1, acrescido de um slot de último desperto e uma lista de transbordo intrusiva que reutiliza campos do cabeçalho da tarefa; quando o pico passa, a fila retorna à sua ocupação fixa.
- Cronometragem em tempo constante: uma roda de tempo de quatro níveis com bitmap de 64 slots ocupa 4 KB no total; o próximo prazo é resolvido em uma única etapa por rotação do bitmap e contagem de zeros à direita, e todos os slots vazios são pulados.
- Recuperação de memória ociosa: um gancho de recuperação a 1 Hz avança com o ciclo; a tabela de slots, o pool de buffers ou o driver podem aproveitar para devolver memória física ociosa, sem necessidade de uma tarefa de agendamento dedicada.
- Início preguiçoso do pool de bloqueio: a primeira tarefa bloqueante é que cria a thread de trabalho; após o tempo limite de ociosidade, a thread encerra-se sozinha, e núcleos que não usam a capacidade de bloqueio não deixam threads residuais.
- Encerramento ordenado: o executor primeiro fecha o despertador raiz, depois cancela tarefas ativas, esvazia a roda de tempo, junta as threads de trabalho e, por último, libera o driver; despertações tardias apenas atingirão o sinal já fechado.

## Estrutura de arquivos

| Arquivo                 | Conteúdo                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Visão geral do pacote e exportação da interface pública.                                                  |
| `src/task.rs`           | Cabeçalho de tarefa, contagem de referências com viés, máquina de estados e handle bruto de tarefa.       |
| `src/waker.rs`          | Tabela de desperto de duplo caminho, despertador emprestado e caixa de entrada de bilhetes entre núcleos. |
| `src/queue.rs`          | Anel de prontidão, lista de transbordo, orçamento de cooperação e contexto de núcleo.                     |
| `src/timer.rs`          | Roda de tempo, primitivas de sono e tempo limite, agendamento periódico e ganchos de recuperação.         |
| `src/blocking.rs`       | Pool de threads bloqueantes criado sob demanda, com encerramento por ociosidade.                          |
| `src/exec.rs`           | Ciclo do executor, relógio do sistema e ordem de encerramento.                                            |
| `src/join.rs`           | Handle de união de tarefa e extensões de resultado.                                                       |
| `src/error.rs`          | Causas de falha de tarefa.                                                                                |
| `examples/exec_loop.rs` | Demonstração completa: derivação de tarefas, ceder, agendamento, bloqueio e limpeza no encerramento.      |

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

Para a demonstração completa, consulte `examples/exec_loop.rs`, executada em um backend de teste determinístico.

## Interface

### Executor

`Executor<D, C = SystemClock>` associa um contexto de núcleo a um driver.

- `new`, `with_driver_clock`, `with_clock`: constroem, respectivamente, com relógio do sistema, relógio próprio do driver ou relógio arbitrário.
- `driver`, `ctx`, `local_wake`, `enter`: recuperam o driver, o contexto de núcleo, o handle do despertador do ciclo ou entram no contexto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivam tarefas, submetem closures bloqueantes e configuram o pool antes da sua criação.
- `register_reclaim`, `unregister_reclaim`: adicionam ou removem ganchos de recuperação a 1 Hz.
- `block_on`：conduz o future raiz. A cada rodada, primeiro limpa os tickets inter-núcleo, avança a roda de tempo e o ritmo de recuperação, executa uma rodada de orçamento cooperativo; no caminho rápido de núcleo único, se a fila local, os tickets pendentes ou a ativação da raiz ainda tiverem trabalho, entra diretamente na próxima rodada; só aguarda quando os três estão vazios. Na ausência de temporizadores e com `has_dirty_reclaim()` do driver retornando falso, passa `None` para bloqueio infinito; caso contrário, aguarda de forma limitada pelo prazo de vencimento mais próximo. A verificação de fila local vazia lê apenas o contador de comprimento, sem varrer o anel de prontos. Reentrância dentro do future que está sendo conduzido resulta em erro imediato.
- Implementa `Clock` e `LocalSpawn`; a destruição encerra sinais, cancela tarefas, junta as threads de trabalho e libera o driver em ordem fixa.

`SystemClock` usa `Instant` como origem; a leitura é em nanosssegundos monotônicos, excluindo o tempo de suspensão do sistema.

### Contexto de núcleo e tarefas

`CoreContext` mantém a fila de prontidão, a tabela de tarefas ativas, a roda de tempo, a caixa de entrada de bilhetes entre núcleos e o pool de bloqueio.

- `new`, `with_now_ns`: criam a partir de zero ou a partir de uma leitura fornecida.
- `enter`: entra no contexto até a destruição do guard; `spawn` deriva tarefas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executam um ciclo de orçamento de cooperação, rodam até a ociosidade, ou processam apenas bilhetes remotos.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avançam e consultam a linha do tempo.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` é a fila de prontidão sem alocação, oferecendo `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` e consulta de comprimento; `drive_budget` retorna `DriveStat { polled, has_more }`. A forma fixa é descrita pelas constantes `L1_RING_CAP`, `LIFO_STREAK_MAX` e `COOP_BUDGET`.

`spawn_local` e `try_spawn_local` derivam tarefas no contexto atualmente ativo; `yield_now` cede uma vez e delega o reordenamento à extremidade FIFO. `RawTask` e `LocalWakeHandle` oferecem agendamento, cancelamento, despertação e união no nível da tarefa; `TaskSched` é o contrato do agendador que a tarefa carrega, `TaskHdr` é o cabeçalho fixo de 56 bytes da tarefa, e `current_owner_id` retorna o identificador do proprietário da thread atual.

`JoinHandle<T>` implementa `Future<Output = io::Result<T>>`, oferecendo `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` disponibiliza, sobre o resultado, `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permitindo tratar cancelamento e pânico de forma distinta.

### Cronometragem

`TimerWheel` é uma roda de tempo de bitmap em quatro níveis; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` cobrem acionamento, revogação, avanço e consulta; `TOTAL_SLOT`, `WHEEL_SPAN` e `NS_PER_TICK` descrevem sua escala fixa.

`sleep` e `sleep_until` retornam um `Sleep` com `TimerNode` incorporado, sem alocação de memória; `timeout` e `timeout_at` retornam `Timeout<F>`, reportando `Elapsed` em caso de expiração; `interval` retorna `Interval`, e `tick` avança pelo período, pulando batidas em espera. `Deadline` aceita `Instant` ou leitura em nanosssegundos.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gerenciam os ganchos de recuperação a 1 Hz no contexto ativo, com período `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa o número de nós disparados e de ganchos executados em um avanço.

### Pool de bloqueio

`BlockingPool` cria a primeira thread de trabalho apenas no primeiro `spawn`; threads ociosas além de `idle_timeout` encerram-se sozinhas.

- `new`, `with_wake`: criação com ou sem fonte de despertação do ciclo.
- `spawn`: submete o closure e retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observam contagens ou encerram o pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: limite padrão `DEFAULT_MAX_THREAD`, ociosidade padrão `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>`, oferecendo `is_finished`, `cancel` e `abort`; descartar o handle cancela a tarefa.
- `spawn_blocking` e `try_spawn_blocking`: submetem o closure ao contexto atualmente ativo.

### Despertação entre núcleos e erros

`WakeDrainQueue` é a caixa de entrada de bilhetes no lado da thread proprietária; `set_remote_wake` instala a fonte de despertação do ciclo; `WakeReturn` é o handle do produtor entregue à thread remota; `WakerRef` é um despertador emprestado que não incrementa a contagem.

A caixa de entrada de cada contexto de núcleo está registrada em um registro fragmentado pela thread proprietária e pelo número do contexto; o handle do produtor é obtido pelo número apenas quando o bilhete da tarefa retorna. A baixa ocorre somente no fechamento da caixa de entrada; bilhetes tardios são liberados na origem pelo remetente.

`ExecError` distingue cancelamento de tarefa, pânico de tarefa, ausência de executor e executor já encerrado, e é convertível em `std::io::Error`.
