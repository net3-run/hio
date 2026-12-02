# hio_linux_sys

Base de primitivas de sistema exclusivas ao Linux da runtime do hio, partilhada entre o backend de conclusão `io_uring` e o backend de prontidão `epoll`: deteção de topologia, relógio monótono, TLS de kernel, varredura em lote de diretórios, derivação de processos, memória partilhada anónima, motor de sinais e monitorização de ficheiros e processos baseada em `inotify` e `pidfd`.

Os dois backends Linux possuem mecanismos de conclusão diferentes, mas as chamadas de sistema subjacentes são praticamente idênticas. Ao centralizar estas primitivas num único local, os backends mantêm apenas o laço de eventos e a ligação de contrato; as diferenças de kernel são expressas por `cfg` e por portas de características.

## Características principais

- Topologia lida de uma só vez: `probe_cpu_li` apenas lê a máscara de afinidade reportada pelo kernel e os atributos sysfs; as restrições de cpuset de contentores e de `taskset` aplicam-se naturalmente. Núcleos grandes/pequenos, nós NUMA e grupos de núcleos SMT são analisados em conjunto; `LinuxTopo` e `LinuxClock` implementam diretamente `Topology` e `Clock`.
- Separação entre fixação de núcleo e relógio: `pin_current` define a máscara de afinidade e a política de memória, `confine_current` confina a thread a um conjunto de CPUs preservando flexibilidade de agendamento, `pin_verify` revalida se a thread atual está apenas vinculada ao CPU de destino, `mono_now_ns` lê `CLOCK_MONOTONIC` em nanossegundos.
- TLS de kernel mapeia a ABI do kernel tal como está: `TlsCryptoInfo` e as três estruturas de chave de registro seguem o layout byte a byte de `linux/tls.h`; dimensão, alinhamento e deslocamento são verificados por asserções em tempo de compilação, e os bytes da chave são zerados com escrita volatile na destruição. `probe_kernel_tls` em cache um resultado de deteção por processo; após instalação bem-sucedida da chave, tenta ativar `TLS_TX_ZEROCOPY_RO` (5.19+) e `TLS_RX_EXPECT_NO_PAD` (6.0+); rejeição por kernel antigo não afeta a instalação.
- Motor de sinais a nível de processo: o manipulador `sigaction` apenas incrementa um contador de geração sem bloqueio e escreve no descritor de despertar registado; `LinuxSignalState` retém por latch a entrega nos bits pendentes por geração; a instalação `0 -> 1` e a restauração `1 -> 0` partilham uma única disposição por processo.
- Varredura de diretório em uma única passagem: `read_dir_bulk` itera `getdents64` num descritor de diretório; cada entrada é complementada com metadados via `statx` no mesmo descritor, com recuo para `fstatat` em kernels antigos; `volume_info` determina espaço e dobramento de maiúsculas/minúsculas por `statfs` e `FS_IOC_GETFLAGS`.
- Derivação de processos sem corrida: pesquisa de caminho, mesclagem de ambiente, codificação de argumentos, validação de descritores herdados e ligação de fluxos padrão são todas concluídas antes do `fork`; o processo filho apenas executa chamadas de sistema seguras para sinais assíncronos; falha de `execve` é propagada via pipe de erro close-on-exec e o processo filho é recolhido.
- Memória partilhada anónima selada: `shm_create` aloca via `memfd_create` e sela com `F_SEAL_SHRINK`, evitando conflitos de nomenclatura em `/dev/shm` e resíduos de desfalque; `shm_from_raw` verifica a validade do descritor antes de assumir a posse.
- Monitorização com um único descritor: `LinuxDirWatch` mantém apenas um descritor `inotify` não bloqueante e um identificador de watch do kernel; nomes de eventos são analisados por bytes brutos. `open_pidfd` e `reap_pidfd` aguardam a saída do processo filho via `pidfd`, com recuo para `waitpid` em kernels antigos.

## Portas de características

| Nome da característica    | Ativa simultaneamente         | Nova capacidade                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Vazio por omissão | Nenhum              | `LinuxSysError`, módulo `topo` (topologia, fixação de núcleo, relógio monótono)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nenhum               | Vazio; constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, estruturas de chave de registro e `install_ktls_key` sempre compilados no Linux |
| `proc`    | Nenhum               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nenhum               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` e reexportação de `POSIX_SUPPORTED`                                |
| `watch`   | Nenhum               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Alvos não-Linux compilam apenas o módulo de erro e `LinuxSysError`; os restantes módulos são todos excluídos por `cfg`. O crate ainda é compilado normalmente, facilitando verificações de fatia em todo o workspace.

## Disposição de ficheiros

- `src/lib.rs`: organização de módulos e portas de características.
- `src/error.rs`: `LinuxSysError` e conversão para `IoError`.
- `src/topo.rs`: máscara de afinidade, análise de núcleos grandes/pequenos sysfs e NUMA, fixação de núcleo, `parse_cpu_list`, CPU atual, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: criação e drenagem do contador de despertar partilhado pelos dois backends Linux.
- `src/volume.rs`: geometria de blocos de volume e deteção de dobramento de maiúsculas/minúsculas, partilhada entre varredura de diretório em lote e instantâneo de montagem.
- `src/ktls.rs`: constantes de TLS de kernel, estruturas de chave de registro, `probe_kernel_tls` e `install_ktls_key` (sempre compilados no Linux; a característica `ktls` permanece vazia para manter a ortogonalidade do grafo de dependências).
- `src/signal.rs`: manipulador `sigaction`, slots de descritor de despertar, registo por processo e alças de sinal (característica `signal`).
- `src/fs_bulk.rs`: varredura em lote `getdents64` e metadados `statx` (característica `fs`).
- `src/proc.rs`: derivação `fork`/`execve` sem corrida, lista de descritores e entrega de sinais (característica `proc`).
- `src/shm.rs`: alocação, importação e mapeamento de memória partilhada `memfd` selada (característica `shm`).
- `src/watch.rs`: monitoramento de diretórios com `inotify`, espera pelo encerramento de processos com `pidfd` e máscaras de polling de descritores brutos (recurso `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` consolidam as únicas diferenças remanescentes nos fluxos de espera entre os dois back-ends do Linux.
- `src/mount.rs`: instantâneo de `/proc/self/mountinfo`, diferença ordenada e monitorização de montagens (característica `watch`).

## Utilização e interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Retorna apenas os núcleos lógicos permitidos pela máscara de afinidade do kernel; cpuset de contentores e taskset aplicam-se naturalmente.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vincula a thread atual e lê de volta para validação.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Relógio monótono em nanossegundos, origem arbitrária; apenas comparável com leituras do mesmo relógio.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia e relógio

`probe_cpu_li` retorna os núcleos lógicos permitidos; `LinuxTopo` e `LinuxClock` implementam `Topology` e `Clock` respetivamente. `pin_current` vincula a thread, `confine_current` confina a thread a um conjunto de núcleos preservando flexibilidade de agendamento, `pin_verify` lê de volta para validação.

### TLS de kernel

`TlsCryptoInfo` e chaves de registro de recepção/trasmissão seguem o layout de `linux/tls.h`; `probe_kernel_tls` em cache um resultado de deteção; `install_ktls_key` instala a chave no soquete.

### Monitorização de diretórios e processos

`LinuxDirWatch::open` cria um watch `inotify`; `drain_event_li` analisa eventos por bytes brutos; `open_pidfd` e `reap_pidfd` aguardam a saída do processo filho, com recuo para `waitpid` em kernels antigos.

### Memória partilhada

`shm_create` aloca via `memfd_create` e sela com `F_SEAL_SHRINK`; `shm_from_raw` verifica a validade antes de assumir o descritor.
