# hio_linux

Backend Linux do runtime hio, que fornece simultaneamente o loop de eventos de conclusão `io_uring` e o loop de eventos de prontidão `epoll`, oferecendo ao loop de execução mononúcleo deteção de topologia, despertar entre threads, slots de arquivo fixos, TCP, TLS de kernel, processamento em lote e agregação de segmentos UDP, sockets de domínio Unix e primitivas de arquivo assíncronas.

Um artefato de publicação seleciona automaticamente o backend conforme o ambiente de execução: kernels novos usam `io_uring`, kernels antigos ou containers restritos caem para `epoll`. Os dois loops compartilham o mesmo conjunto de tipos públicos; `LinuxDriver` e cada handle são enumerações de backend em tempo de compilação, e a camada de protocolo não precisa conhecer a implementação real.

Requisições de kernel de conclusão mantêm buffers e estado de descritores até o retorno; threads de sistema comuns não pertencem a nenhum ring. `hio_linux` fixa instâncias de ring, slots em trânsito e pools de buffer em um único núcleo de trabalho, compartilhando apenas o handle de despertar entre threads `LinuxWake`; o despertar prioriza a flag atômica compartilhada de acordado, e núcleos de trabalho no mesmo processo podem entregar eventos de conclusão diretamente via ring de mensagens.

## Características principais

- Adaptação automática de duplo backend: `LinuxBackend` distingue auto, forçado `io_uring` e forçado `epoll`; o modo auto armazena a conclusão da sondagem em um cache tri-state de nível de processo (desconhecido, disponível, indisponível). Quando desconhecido, consulta primeiro `io_uring_disabled` e depois cria o ring na prática; sucesso registra disponível, rejeição de capacidade registra indisponível; quando disponível, cria o ring diretamente, se desabilitado em tempo de execução então altera para indisponível; quando indisponível, usa diretamente `epoll`. Escassez transitória de recursos apenas faz fallback, sem alterar o cache.
- Falha implica fallback: quando `io_uring_setup` retorna `ENOSYS`, `EPERM`, `EACCES` ou `EINVAL`, registra como permanentemente indisponível e alterna para `epoll`; sistemas com `io_uring_disabled=2` não são sondados. Demais erros, exceto escassez transitória, são propagados inalterados e não são cacheados.
- Erros imediatos ao usar handles entre backends: passar um socket ou arquivo de um loop `epoll` para o driver `io_uring` retorna `InvalidInput`, sem tocar em descritores que não pertencem a esse loop.
- Interface de kernel sem encapsulamento: itens de fila de submissão, itens de fila de conclusão e cabeçalho de anel compartilhado são mapeados byte a byte conforme a ABI do kernel, verificados por asserções de tamanho e deslocamento em tempo de compilação, sem bibliotecas de encapsulamento de terceiros.
- Negociação progressiva de funcionalidades: a inicialização do anel faz fallback em flags `EINVAL` conforme o nível de suporte da versão do kernel; a detecção de opcodes e o registro de descritores de anel são habilitados de forma best-effort, recaindo em caminhos genéricos quando ausentes.
- Wake-up híbrido entre núcleos: `LinuxWake` mantém a flag de acordado, o `eventfd` e o descritor do anel de destino; quando o núcleo de destino não está em espera, nenhuma chamada de sistema é disparada; entre núcleos de trabalho, a prioridade é para entrega sem alça via `IORING_OP_MSG_RING`, e threads comuns fazem fallback para `eventfd`.
- Cancelamento assíncrono e reuso de órfãos: `OpFuture`, ao ser descartado em estado em voo, transfere a propriedade do buffer para o contexto do slot e enfileira um cancelamento assíncrono; após o retorno tardio do kernel, libera buffers, empréstimos do anel de buffers ou novos descritores de recepção.
- Espera com uma única submissão: a sondagem de despertar e as submissões pendentes entram no kernel na mesma `submit_and_wait(1, ...)`; as rodadas de espera não incorrem mais em uma chamada de sistema adicional para realizar a submissão.
- Reutilização de buffers temporários: a abertura de caminhos curtos e as pequenas operações scatter-gather compartilham o `ScratchPool` do driver; os buffers de caminho e as tabelas `iovec` são reutilizados entre rodadas e, na ociosidade, a recuperação é controlada conforme o limite de retenção.
- Busca única de slot: os eventos de conclusão usam uma única chamada a `get_checked_mut` para validar a geração e obter o slot ao mesmo tempo; conclusões já liberadas ou expiradas são descartadas diretamente, sem consultar a tabela novamente.
- Destruição síncrona: `LinuxFile` e `LinuxSock` compartilham um `Rc<OwnedFd>` confinado a uma única thread, e cada operação em andamento mantém um clone; `Drop`, por meio das implementações padrão de `file_drop` / `sock_drop`, realiza o cancelamento e a liberação segura na thread chamadora, sem enfileirar tarefas.
- Recuperação ociosa condicionada: `has_dirty_reclaim` só assume o valor verdadeiro quando o slab tem páginas recuperáveis, um hook de recuperação foi registrado ou os buffers temporários excedem o limite de retenção; assim, o loop ocioso pode bloquear indefinidamente, sem espera ativa.
- Fatias de características ortogonais: `uring`, `poll` e `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` são controladas individualmente na compilação; alvos não Linux compilam como uma biblioteca vazia, garantindo que o workspace de nível superior possa concluir verificações multiplataforma.
- Detecção de hardware e ambiente: o módulo `tune` lê `topology/core_type` e `cpu_capacity` para distinguir núcleos Perf/Eff (quando o arquivo não existe ou o valor é desconhecido, todos são tratados como Perf), segue a cadeia ancestral do `cpu.max` do cgroup v2 do processo atual (ou `cpu.cfs_quota_us` sob o mount v1 `cpu,cpuacct`) para determinar a cota de CPU, e infere o modo de baixo consumo a partir do nível da plataforma ACPI ou do estado da bateria; `profile_env` monta os resultados em `ProfileEnv`. `probe_eff_cpu_li` fornece a lista de núcleos de eficiência dentro da mesma sondagem, `confine_eff_cpu` restringe workers bloqueantes a esse conjunto, `bind_local_numa` define `MPOL_PREFERRED` para o nó NUMA do primeiro núcleo permitido, e chamadores que já possuem a topologia usam `bind_local_numa_node` para especificar o nó diretamente; quando o kernel não suporta, a permissão é insuficiente ou o nó está fora dos limites, retorna `false` sem falhar.
- Primitivas Linux compartilhadas: topologia, relógio, motor de sinais, varredura de diretórios em lote, derivação de processos, memória compartilhada, monitoramento de arquivos e TLS de kernel são implementados centralmente em [hio_linux_sys](https://docs.rs/hio_linux_sys); este crate apenas faz binding de contrato e reexportação.

## Gates de funcionalidade

| Nome da característica | Ativa em conjunto | Capacidades novas |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Característica padrão | `uring`, `poll` | Backends duplos selecionáveis |
| `uring` | Nenhum | Loop de conclusão `io_uring`, opcodes de ring brutos `op_code` |
| `poll` | `hio_epoll` | Loop de prontidão `epoll` |
| `net` | Nenhum | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` compartilhados pelos dois backends; tabela de slots de arquivo fixos do `io_uring` |
| `tcp` | `net` | `TcpDriver`; no `io_uring`, ring de buffers com recebimento gerenciado (incluindo reabastecimento `ENOBUFS`) e `SEND_ZC`; no `epoll`, envio/recebimento dirigido por prontidão |
| `ktls` | Nenhum | Instalação de chaves `SOL_TLS` / `TCP_ULP`; com `tcp` também ativo, `LinuxSock` implementa `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, envio/recebimento em lote de 64 pacotes e fast-path de burst não bloqueante; no `io_uring`, agregação de segmentos GSO/GRO adicional |
| `uds` | `net` | Implementação de `UdsDriver`, conexões e I/O assíncronas em paths e sockets abstratos `AF_UNIX` |
| `fs` | Nenhum | `LinuxFile`, `FsDriver` com leitura/escrita em posição fixa, `O_DIRECT`, `fsync`/`fdatasync`, pré-alocação e gerenciamento de diretórios |
| `signal` | Nenhum | `SignalDriver`, `LinuxSignal`; ambos os backends compartilham processadores `sigaction` e slots de descritor de despertar |
| `shm` | Nenhum | `ShmDriver` e `LinuxShm` |
| `proc` | Nenhum | `ProcSpawnDriver`, `proc_spawn` e `proc_kill` |
| `tty` | Nenhum | `TtyDriver` e `LinuxRawGuard` |
| `watch` | Nenhum | `WatchDriver`, monitoramento de diretórios, espera de término de processos e espera de descritor bruto |

É necessário pelo menos `uring` ou `poll`; caso contrário, a compilação para alvos Linux falha. Com `fs` e `tcp` ativos simultaneamente, `LinuxDriver` implementa adicionalmente `SendFileDriver`: `io_uring` usa pool de pipes com `splice`, `epoll` usa `sendfile`.

## Layout de arquivos

Este crate retém apenas a seleção de backend e a camada de handles portáveis; as implementações dos dois loops de eventos residem em seus respectivos crates de backend.

- `src/lib.rs`: organização de módulos, gates de funcionalidade e exportações públicas da raiz do crate.
- `src/tune.rs`: tipos de núcleo P/E e lista de núcleos de eficiência, cota de CPU de cgroup, estado de baixo consumo e detecção de vínculo local NUMA.
- `src/select/mod.rs`: seleção de `LinuxBackend`, sondagem de uso único e encaminhamento de contrato para enumerações de `LinuxDriver` / `LinuxWake` / `LinuxPlatform` e de cada handle.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` compartilhados pelos dois backends, e instalação de chaves via `AsKtlsFd` em `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: encaminham os contratos de cada driver para `io_uring` ou `epoll` conforme o backend atual.
- Topologia, relógio, motor de sinais, varredura de diretórios em lote, derivação de processos, memória compartilhada, monitoramento de arquivos e TLS de kernel são implementados por hio_linux_sys; a raiz do crate apenas reexporta `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` e as interfaces kTLS.
- A implementação de conclusão `io_uring` (ABI de kernel, ring, cancelamento, despertar, sockets, ring de buffers e primitivas de arquivo) reside em [hio_uring](https://docs.rs/hio_uring).
- A implementação de prontidão `epoll` reside em [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstração de wake-up entre threads, nop assíncrono e devolução de buffer com timeout.

## Uso e interface

O exemplo completo e executável abaixo corresponde a `examples/wake_cancel.rs`:

```rust
//! Mistura de despertar, nop assíncrono e devolução de buffer por tempo limite em um único loop de eventos Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Demonstração de execução.
  pub fn run() -> io::Result<()> {
    // Nops brutos e slots de tempo limite existem apenas no backend de conclusão.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Threads de sistema comuns não detêm ring, portanto apenas incrementam a contagem de eventos.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Nops assíncronos são concluídos pelo mesmo loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // O tempo limite mantém o buffer vivo; após expirar, devolve-o inalterado.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Seleção de Backend

- `LinuxBackend::Auto` faz sondagem automática por padrão: a variável de ambiente `HIO_LINUX_BACKEND` tem prioridade, seguida pela leitura de `/proc/sys/kernel/io_uring_disabled`, e finalmente uma verificação com `io_uring_setup` real; o ring estabelecido com sucesso é usado diretamente, sem criar um ring de sondagem extra.
- `HIO_LINUX_BACKEND` aceita `auto`, `uring`, `io_uring`, `epoll` e `poll`; outros valores retornam `InvalidInput`.
- `LinuxDriver::with_backend` permite forçar explicitamente o backend; solicitar um backend não compilado retorna `Unsupported`.
- `LinuxDriver::backend` retorna o `IoUring` ou `Epoll` efetivamente em uso.
- `LinuxPlatform::new_driver` é equivalente a `LinuxDriver::new`, usando o modo automático.

### Driver básico e wake-up entre núcleos

- `LinuxPlatform` implementa `Platform`, criando via `new_driver` um `Rc<LinuxDriver>` vinculado à thread atual e um `LinuxWake` passável entre threads.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e fornece `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` e métodos de observação de estado (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). O backend `epoll` não possui slots de ring brutos; esses métodos de observação retornam zero ou `false`, e os métodos de submissão retornam `Unsupported`.
- `LinuxWake` implementa `RemoteWake`; `wake` é para uso por threads comuns, e `wake_from_core` prioriza entrega direta via ring de mensagens quando a thread chamada detém o driver e ambas as pontas são `io_uring`, caso contrário recorre a `eventfd`.
- `op_code` expõe as constantes de opcode `io_uring` usadas pelos probes internos.

### Detecção de topologia e relógio

- `LinuxTopo` implementa `Topology`, lendo CPUs do sistema, nós NUMA, grupos de hyperthreading e limites de cpuset/cgroup, e fornecendo vínculo de afinidade de núcleo.
- `LinuxClock` implementa `Clock`; `mono_now_ns` retorna timestamp monótono em nanossegundos.
- `platform::IS_NATIVE` indica se a compilação atual é direcionada a plataforma Linux.

### Sockets genéricos e tabela de arquivos fixos

Requer o gate `net`.

- `UnboundSock` encapsula um descritor de socket de baixo nível ainda não vinculado a um loop de eventos específico (implementa `AsRawFd` e `AsFd`; `domain` / `sock_type` consulta a família de protocolo e o tipo), podendo ser migrado para o núcleo de destino via `sock_adopt`.
- `LinuxSock` é composto por variantes `io_uring` ou `epoll`, fornecendo `raw_fd`, `domain`, `sock_type` e `detach_fd`; a variante `io_uring` possui ainda o índice de slot de arquivo fixo `fixed_idx`, com cancelamento automático do slot e fechamento do descritor na destruição da propriedade.
- `LinuxBufPool` e `LinuxManagedBuf` fornecem buffers de recepção gerenciados por arena de páginas, com observação de `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; a variante `io_uring` adiciona `pbuf_active`, `enobuf_cnt` e `alloc` direto, enquanto a variante `epoll` aloca sob demanda via dica de bytes do kernel.
- Ambos os backends de `LinuxDriver` implementam `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` por padrão); a observação da tabela de arquivos fixos (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) retorna zero sob `epoll`.

### Transferência TCP e criptografia de kernel

- Com o gate `tcp` habilitado, `LinuxDriver` implementa `TcpDriver`, cobrindo `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (suporte a TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- Com `tcp` e `ktls` habilitados simultaneamente, exportam-se `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, constantes `TLS_CIPHER_*` e estruturas da família `TlsCryptoInfo`; `LinuxSock` fornece `AsKtlsFd` disponível para injeção de chaves de TX/RX no kernel.

### Loteamento UDP e agregação de segmentos

Requer o gate `udp`.

- `LinuxDriver` implementa `UdpDriver`, incluindo configuração síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), RX/TX assíncrono de pacote único e em lote (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e caminho rápido não-bloqueante (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O limite por lote é 64 datagramas; o limite de payload GSO por pacote convergido por família de protocolo é IPv4 65507 bytes / IPv6 nativo 65487 bytes (o probe `gso_max_seg` falha ou degrada retornando 1); quando o kernel não suporta `UDP_SEGMENT` ou retorna erro por exceder o limite, a transmissão é automaticamente segmentada ou redirecionada para o caminho `sendmmsg`.

### Sockets de domínio Unix

Requer o gate `uds`.

- `LinuxDriver` implementa `UdsDriver`, fornecendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, com suporte a sockets por caminho e namespace abstrato.

### Operações de arquivo e envio zero-copy

- Com a característica `fs` habilitada, exporta-se `LinuxFile` (`raw_fd` e `AsRawFd`); `LinuxDriver` implementa `FsDriver` com `Cap::direct_io` verdadeiro, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sob `io_uring`, `SyncMode::Data` e `SyncMode::Barrier` usam `IORING_FSYNC_DATASYNC`; sob `epoll`, correspondem a `fdatasync`; `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por padrão, bem como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Com `fs` e `tcp` habilitados simultaneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` cacheia pares de pipes no núcleo e transporta assincronamente intervalos de arquivo para sockets de streaming via `splice`; `epoll` usa `sendfile(2)` para o mesmo envio sem cópia.
- `io_uring` suporta buffers fixos: `register_buf_li` registra `IORING_REGISTER_BUFFERS` com uma lista de `IoSliceRaw`; `file_read_fixed_at` e `file_write_fixed_at` operam por índice de slot via `READ_FIXED` / `WRITE_FIXED`, eliminando o custo de lock de página por transferência; `unregister_buf_li` cancela o registro, e a destruição do driver também cancela automaticamente antes de fechar o ring.
- `register_buf_li` é um método `unsafe`: durante o registro, o endereço e o comprimento do buffer devem permanecer válidos, sem ser liberados ou realocados. O backend `epoll` não possui tabela de buffers fixos; o registro retorna `Unsupported` e o cancelamento é uma operação nula.

### Compilação cruzada não-Linux

Em alvos não Linux, tipos de driver, rede e arquivo não são exportados; o corpo do crate é vazio, garantindo que o workspace de nível superior possa concluir compilação e verificação multiplataforma em ambientes como macOS e Windows.
