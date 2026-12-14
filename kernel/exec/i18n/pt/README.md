# hio_exec

O núcleo de agendamento mononúcleo do hio. Uma thread do sistema operacional detém exclusivamente um núcleo de execução; tarefas, filas de prontidão, rodas de temporização e pools de bloqueio pertencem a essa thread. O caminho quente do agendamento não usa locks nem emite instruções atômicas.

Oferece três coisas às camadas superiores: criar e despertar tarefas, despertar tarefas por prazo de expiração e delegar chamadas bloqueantes a threads fora do núcleo. Os eventos de conclusão são enviados pelo driver da parte chamadora, de modo que o mesmo núcleo pode rodar sobre drivers reais de plataforma ou sobre um backend de teste determinístico em memória pura.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Contagem de referências com viés: o cabeçalho de tarefa de 56 bytes usa contagem simples na thread proprietária; apenas os despertadores clonados entre núcleos recorrem à contagem remota. Despertações locais, clonagens e liberações são leituras e gravações normais.
- Slots de tarefa paginados: cinco classes de tamanho de 128 a 2048 bytes, alinhadas a 16 bytes, fatiadas de páginas de 16 KiB; cada núcleo mantém um cache de blocos livres. Os caminhos quentes de derivação e conclusão não emitem instruções atômicas, e os endereços não mudam durante a vida útil da tarefa. Quando todos os blocos de uma página são devolvidos, a página é devolvida diretamente ao alocador global; classes de tamanho não usadas por um tique de 1 Hz consecutivo também empurram os blocos em cache de volta à página, de modo que núcleos ociosos não retêm memória por tempo prolongado. Futures com requisitos de alinhamento superiores a 16 bytes recuam para alocação independente na heap.
- Acordamento raiz com zero atômicas: o despertador do futuro raiz `block_on` coloca a contagem de referência e o bit de acordamento em unidades comuns da thread proprietária; acordamento local, clonagem e liberação não emitem instruções atômicas. Somente despertadores clonados para outras threads são promovidos a referências fortes e notificam o laço por meio de campos atômicos. O acordamento entre núcleos é emitido por um slot de gancho sem lock, sem mais locks a cada acordamento; ao receber o sinal de encerramento, primeiro aguarda a saída dos sinais entre núcleos em trânsito, em seguida converte as referências locais restantes em contagem de referência forte, e despertadores tardios são recuperados pela última thread que os libera.
- Laço de entrada única: o executor faz apenas uma entrada de contexto por rodada; ingressos de acordamento, avanço temporal e condução de tarefas reutilizam o mesmo estado de entrada. Rodadas sem temporizadores amostram o relógio de forma preguiçosa a cada 64 rodadas para reutilização; loops ociosos ou puramente locais não chamam mais o relógio a cada rodada.
- Espinhamento adaptativo dirigido por acordamento remoto: o orçamento de estadia só é resetado para `SHORT_SPIN_CNT` quando ingressos realmente retornaram entre núcleos ou o futuro raiz observou um acordamento remoto; a cada espinhamento sem trabalho, o valor é reduzido pela metade. Loops de I/O puramente mononúcleo, portanto, têm zero espinhamento antes da espera no kernel, e ainda assim capturam o próximo acordamento imediatamente subsequente em rajadas de produtores remotos.
- Tarefas não retêm referências: tarefas derivadas pelo contexto do núcleo registram apenas o identificador do contexto, o ponteiro da caixa de entrada e a geração; cada operação de criação e liberação economiza uma contagem de referência; ingressos entre núcleos caem diretamente naquela caixa de entrada, sem mais varredura do registro global. Caixas de entrada são reutilizadas por geração; ingressos expirados são devolvidos ao remetente, de modo que despertadores tardios não escrevem em novos contextos.
- Fila de prontidão sem alocação: um anel fixo de 2 KB permanece na cache de nível 1, acrescido de um slot de último desperto e uma lista de transbordo intrusiva que reutiliza campos do cabeçalho da tarefa; quando o pico passa, a fila retorna à sua ocupação fixa.
- Temporização de tempo constante: a roda de tempo de quatro níveis com 64 slots em bitmap ocupa 4 KB no total; o próximo prazo é calculado em uma única passada por rotação do bitmap e contagem de zeros no final, pulando todos os slots vazios; há ainda um `TimerSlot` independente, que pode ser recarregado e cancelado no local. `with_tick_ns` permite alterar a escala para 250 µs ou 500 µs, sem alterar o layout de quatro níveis com 64 slots nem a ocupação de 4 KB; a duração representável por uma volta completa da roda diminui conforme a escala. Prazos subescala seguem o caminho rápido de nanossegundos exatos: enquanto não expirarem, a lista encadeada permanece intacta; em cascata entre níveis, toda a lista de expirações é redistribuída em lote, mantendo a ordem FIFO dentro do mesmo slot. O cancelamento em lote recalcula apenas uma vez após remover o valor mínimo atual, evitando varreduras repetidas item a item.
- Relógio de parede preguiçoso e ganchos pós-despertar: `now_ns` / `now_ms` leem o relógio monotônico em cache do executor por rodada; `wall_clock_us` / `wall_clock_ms` usam calibração preguiçosa para evitar chamadas de sistema `clock_gettime` de alta frequência; `register_wake_hook` permite que pools de conexões ou máquinas de estado registrem callbacks de baixo custo por geração, a serem executados após o retorno do kernel ao despertar.
- Agendamento por grupos ponderados: os grupos auxiliares de agendamento são selecionados pelo menor tempo de execução virtual escalonado; a conversão de cotas passa a usar inversos fixos pré-calculados, de modo que a cobrança se resolve com uma multiplicação-acumulação e um deslocamento à direita, sem divisão inteira. A cada sondagem a cobrança é baseada no delta do relógio de parede, com um teto de uma fatia cooperativa por cobrança; o tempo em que a thread do núcleo é preempcionada pelo sistema operacional não é debitado ao grupo preempcionado. O bloqueio real dentro de uma sondagem também contabiliza apenas uma fatia, pois já monopoliza o núcleo inteiro — a tarefa bloqueada deveria ter sido entregue ao pool de bloqueio. Núcleos que nunca utilizam grupos auxiliares pulam completamente a reinicialização em ocioso.
- Recuperação de memória ociosa: o gancho de recuperação de 1 Hz avança com o laço; tabelas de slots, pools de buffers ou drivers podem usá-lo para devolver memória física ociosa, sem necessidade de tarefa de temporização dedicada; ganchos são armazenados em uma tabela de slots densa com gerações, e descadastro e verificação de atividade têm tempo constante; o instantâneo do tique reutiliza o mesmo buffer, sem alocação durante a execução estável; as classes de tamanho ociosas da tabela de slots de tarefas também se conectam a esse tique, e o tempo da próxima recuperação só é incluído no limite de estadia quando efetivamente há blocos em cache.
- Pool de bloqueio com inicialização preguiçosa: a primeira tarefa de bloqueio cria as threads de trabalho; após o tempo limite de ociosidade, as threads encerram por conta própria; núcleos que não usam a capacidade de bloqueio não deixam threads residuais; resultados são devolvidos por um canal de valor único sem lock; o lado que espera faz polling sem lock; cancelamento e encerramento do pool se resolvem em erros explícitos.
- Encerramento ordenado: o executor primeiro fecha o despertador raiz, depois cancela tarefas ativas, esvazia a roda de tempo, junta as threads de trabalho e, por último, libera o driver; despertações tardias apenas atingirão o sinal já fechado.
- Trilha dupla `no_std` + `alloc`: o recurso padrão `std` fornece relógio do sistema, pool de threads de bloqueio e conversão de erros da biblioteca padrão; com os recursos padrão desativados, o núcleo de agendamento, a roda de temporização e a caixa de entrada de ingressos compilam completamente; o estado local passa a ser sustentado por uma interface unificada de slots; plataformas bare-metal podem usar `register_bare_tls_hook` para registrar um callback de "identificador do núcleo atual + ponteiro de slot por núcleo"; quando não registrado, recorre ao slot estático embutido do núcleo 0.

## Estrutura de arquivos

- `src/lib.rs`: visão geral do pacote e exportação das interfaces públicas.
- `src/task/`: cabeçalhos de tarefa, contagem de referências com bias, máquinas de estado e handles brutos de tarefa.
- `src/slab.rs`: caches de slots de tarefa por classe de tamanho e núcleo, fragmentação em blocos de 16 KiB e reciclagem ao nível da página.
- `src/tls.rs`: slots unificados para estado local do núcleo, dados locais da thread hospedeira e callbacks de slots em modo nu.
- `src/cold_mutex.rs`: exclusão mútua para caminhos frios: `Mutex` do hospedeiro ou spinlock de um byte em modo nu.
- `src/portable.rs`: convergência em pânico, terminação por overflow de contagem de referências e recuo por yield.
- `src/waker.rs`: tabela de despertar de dois caminhos, wakers emprestados e caixas de entrada de tickets entre núcleos.
- `src/queue/`: anel de prontos, lista encadeada de overflow, orçamento cooperativo e contexto do núcleo.
- `src/timer/`: roda de tempo, primitivas de sono e timeout, temporização periódica e ganchos de reciclagem.
- `src/blocking.rs`: pool de threads bloqueantes criado sob demanda e encerrado em ocioso (somente `std`).
- `src/exec/`: ciclo do executor, relógio do sistema e sequência de desligamento.
- `src/join.rs`: handles de junção de tarefas e extensão de resultados.
- `src/comb.rs`: `join`, `try_join`, `select` e `Either` sem alocação.
- `src/error.rs`: motivos de falha das tarefas.
- `examples/exec_loop.rs`: demonstração completa: criação de tarefas derivadas, yield, temporização, bloqueio e limpeza no desligamento.

## Uso e interface

```rust
//! Conduz um `Executor` em um backend mock determinístico: derivar tarefas,
//! ceder cooperativamente, aguardar sleep, interval e timeout, descarregar um
//! closure de bloqueio, montar um gancho de recuperação de 1 Hz e demonstrar, na destruição do executor,
//! a tarefa em segundo plano sendo cancelada.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Conta o número de tiques de recuperação recebidos.
struct TickHook {
  /// Número de tiques recebidos.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Define uma flag quando o futuro que o detém é descartado.
struct DropProbe {
  /// Flag compartilhada com a thread principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor coletado para demonstração.
struct Summary {
  /// Saída da tarefa derivada, lida via `JoinResultExt`.
  joined: u32,
  /// Saída de tarefa derivada por uma entrada livre.
  nested: u32,
  /// Saída da closure de bloqueio descarregada.
  offloaded: u32,
  /// Número de tiques de recuperação recebidos durante o sono do futuro raiz.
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
    // A tarefa derivada cede três vezes antes de produzir o valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // A entrada livre aponta para o contexto em que a thread atual entrou.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A closure de bloqueio executa fora do núcleo e retorna o resultado pelo laço.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Um tique por período, fornecido pela mesma roda de temporização de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // O sleep interno excede o prazo, portanto a corrida expira primeiro.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A tarefa cancelada relata cancelamento em vez do valor de retorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Após o relógio simulado ultrapassar um intervalo, o gancho de 1 Hz é disparado.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A tarefa em segundo plano estaciona aqui; descartar o executor a cancela.
    // O probe é capturado pelo futuro, de modo que uma tarefa não polida ainda assim o descarta.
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

`Executor<D, C = SystemClock>` é um alias de `ExecutorWithClock<D, C>` sob `std`, vinculando um contexto de núcleo a um driver; bare-metal não tem relógio do sistema, portanto `Executor<D, C>` deve especificar explicitamente o tipo de relógio. Uma única estrutura genérica suporta ambas as construções, e a ordem do laço e do encerramento é escrita uma única vez.

- `new`, `with_driver_clock`, `with_clock`: constrói respectivamente com relógio do sistema, relógio próprio do driver ou relógio arbitrário; `new` está disponível apenas sob `std`.
- `driver`, `ctx`, `local_wake`, `enter`: recuperam o driver, o contexto de núcleo, o handle do despertador do ciclo ou entram no contexto.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: deriva tarefas, submete closures de bloqueio e configura o pool antes da criação; os dois últimos existem apenas sob `std`.
- `set_poll_budget`, `poll_budget`: instala ou lê o orçamento de polling; `PollBudget` divide em orçamento para tarefas cooperativas e orçamento de polling ativo em modo usuário; `from_mode` mapeia `PollMode::BusyPoll` para uma janela de espinhamento de no máximo 50 µs; as demais estratégias de espera mantêm o orçamento de interrupção.
- `register_reclaim`, `unregister_reclaim`: adicionam ou removem ganchos de recuperação a 1 Hz.
- `block_on`: conduz o futuro raiz. A cada rodada, primeiro limpa ingressos entre núcleos, avança a roda de temporização e o tique de recuperação, e executa uma rodada do orçamento cooperativo; o caminho rápido mononúcleo avança diretamente para a próxima rodada enquanto a fila local, ingressos pendentes ou acordamento raiz ainda têm trabalho; somente quando os três estão vazios espera. Sem temporizadores e com `has_dirty_reclaim()` do driver falso, `None` é passado para bloqueio infinito; caso contrário, espera limitada pelo prazo mais próximo. O julgamento de fila local vazia lê apenas a contagem de comprimento, sem varrer o anel de prontidão. Rodadas em que a roda de temporização não tem prazos, não tem ganchos de recuperação e o driver não está sujo pulam a leitura do relógio; a leitura permanece no ponto do último avanço; prazos relativos e tiques periódicos montados posteriormente primeiro atualizam essa leitura com o relógio e depois a resolvem em tempo absoluto. Reentrar dentro de um futuro conduzido por si mesmo resulta em erro direto.
- Implementa `Clock` e `LocalSpawn`; a destruição encerra sinais, cancela tarefas, junta as threads de trabalho e libera o driver em ordem fixa.

`SystemClock` usa `Instant` como origem; as leituras são nanossegundos monótonos, excluindo tempo de hibernação do sistema; disponível apenas sob `std`. Em bare-metal, o chamador fornece seu próprio `Clock` via `with_clock`.

### Contexto de núcleo e tarefas

`CoreContext` mantém a fila de prontidão, a tabela de tarefas ativas, a roda de tempo, a caixa de entrada de bilhetes entre núcleos e o pool de bloqueio.

- `new`, `with_now_ns`: criam a partir de zero ou a partir de uma leitura fornecida.
- `enter`: entra no contexto até a destruição do guard; `spawn` deriva tarefas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executam um ciclo de orçamento de cooperação, rodam até a ociosidade, ou processam apenas bilhetes remotos.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avança e consulta a linha temporal; `next_deadline_ns` lê um cache atualizado a cada montagem, cancelamento e avanço; a consulta em si não empresta a roda de temporização.
- `next_slab_reclaim_ns`: o próximo tique de 1 Hz para recuperação de slots de tarefa ociosos; retorna apenas quando há blocos em cache.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` existem apenas sob `std`.

A fila de prontos é acionada por `CoreContext::drive_budget` e `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` e `clear` são detalhes de layout internos ao crate. `drive_budget` retorna `DriveStat { polled, has_more }`. `COOP_BUDGET` é o orçamento cooperativo público; a capacidade do anel, o limite de retiradas LIFO consecutivas e as formas fixas são constantes de layout internas ao crate, sem nomes expostos externamente.

`spawn_local` e `try_spawn_local` derivam tarefas para o contexto atualmente entrado; `yield_now` cede uma vez e delega a reordenação à extremidade FIFO. `RawTask` fornece agendamento, cancelamento, acordamento e junção em nível de tarefa; `TaskSched` é o contrato de agendamento carregado pela tarefa; `TaskHdr` é um cabeçalho de tarefa fixo de 56 bytes; `current_owner_id` retorna o identificador do proprietário da thread atual.

Tarefas de junção que esperam `JoinHandle<T>` são enfileiradas na extremidade FIFO pela notificação de conclusão em vez do slot de acordamento mais recente: tarefas do mesmo nível que acabaram de completar geralmente terminam na mesma rodada; executar a parte que junta primeiro apenas a faria bloquear novamente. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; sob `std` esse alias é `io::Result<T>`; em bare-metal é `hio_trait::IoResult<T>` independente de alocação; fornece `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` fornece no resultado `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permitindo tratamento diferenciado de cancelamento e pânico.

### Cronometragem

`TimerWheel` é uma roda de tempo de quatro níveis baseada em bitmap. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` e `next_deadline_ns` cobrem montagem, desativação, avanço e consulta; `SLOT_CNT` e `WHEEL_SPAN` são constantes de layout internas ao crate, `NS_PER_TICK` é a escala padrão pública e `NS_PER_TICK_NZ` é sua forma `NonZeroU64` para uso por construtores de escala; `tick_ns` e `span_ns` informam a escala de execução e a maior duração representável. `WHEEL_SPAN` é sempre contado em unidades de escala (2²⁴ ticks), de modo que `span_ns = WHEEL_SPAN × tick_ns`: com a escala padrão de 1 ms, cerca de 4,7 h; a 250 µs, cerca de 70 min; a 125 µs, cerca de 35 min.

`sleep` e `sleep_until` retornam `Sleep` com `TimerNode` incorporado, sem alocar memória; o nó é inicializado no local na primeira polinização, de modo que um `Timeout` cujo futuro interno já está pronto e nunca é polido apenas grava a descrição do prazo sem construir o nó; `node` retorna `None` antes da primeira polinização. `timeout` e `timeout_at` retornam `Timeout<F>`; expiração relata `Elapsed`; `interval` retorna `Interval`; `tick` avança por período e pula tiques acumulados. `Deadline` aceita `Instant` (somente `std`) ou leitura em nanossegundos.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gerenciam ganchos de reciclagem de 1 Hz que entram no contexto, com intervalo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa o número de nós acionados e de ganchos executados em um avanço. O registro ocorre no contexto em que a chamada entra, ou no contexto nomeado por `Executor`/`CoreContext`. O `ReclaimId` retornado registra o contexto proprietário e a chave do slot com sua geração, e é `!Send`: a desregistro consulta apenas o proprietário, independentemente de qual contexto está sendo acessado no momento; após a destruição do proprietário, retorna `false`.

`WeakReclaim<T>` rebaixa `Rc<T>` para referência fraca antes de registrar; o batimento de reclusão não estende a vida útil do proprietário: cada batimento tenta apenas uma atualização, quando o proprietário já foi liberado torna-se uma operação nula, `is_alive` e `has_reclaim` retornam `false`, e o loop ocioso permanece estacionado indefinidamente com base nisso. `new` envolve o proprietário, `is_alive` verifica a atividade diretamente.

### Pool de bloqueio

O pool de bloqueio como um todo reside sob o recurso `std`. `BlockingPool` cria a primeira thread de trabalho apenas no primeiro `spawn`; threads ociosas por mais de `idle_timeout` encerram por conta própria.

- `new(cfg)`, `with_wake(cfg, wake)`: cria o pool conforme a configuração; o último adiciona uma fonte de despertar do loop.
- `spawn`: submete o closure e retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observam contagens ou encerram o pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: limite padrão `DEFAULT_MAX_THREAD`, ociosidade padrão `DEFAULT_IDLE_TIMEOUT`; `worker_init` é um gancho executado uma vez por cada thread de trabalho antes da primeira tarefa; o padrão é noop; a plataforma pode usá-lo para configurar binding de núcleo de eficiência energética ou QoS em segundo plano.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>`, oferecendo `is_finished`, `cancel` e `abort`; descartar o handle cancela a tarefa.
- `spawn_blocking` e `try_spawn_blocking`: submetem o closure ao contexto atualmente ativo.

### Despertação entre núcleos e erros

`WakeDrainQueue` é a caixa de entrada de tíquetes no lado da thread proprietária; `set_remote_wake` instala a fonte de despertar do loop; `WakeReturn` é o handle do produtor entregue à thread remota.

Os tickets entre núcleos são entregues diretamente ao ponteiro da caixa de entrada registrado na tarefa, sem passar por nenhum registro nem adquirir locks. A caixa de entrada é reutilizada por geração; tickets cuja geração não corresponde são devolvidos intactos ao remetente, de modo que wakers atrasados não escrevem no novo contexto. Quando o contexto é destruído, a caixa de entrada retorna ao pool de reutilização intra-processo, em vez de ser desregistrada.

`ExecError` distingue cancelamento de tarefa, pânico de tarefa, executor ausente e executor encerrado; sob `std` converte para `std::io::Error`; em bare-metal converte para `hio_trait::IoError`, codificando a causa específica no campo de código de sistema bruto; `JoinResultExt` assim ainda distingue cancelamento de pânico. `TaskWakeRef` mantém um manipulador de 8 bytes sem atômicas; `TaskHdr` mantém 56 bytes; ambos são fixados por `assert_size!` em tempo de compilação.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
