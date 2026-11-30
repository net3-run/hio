[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS do runtime hio, implementado diretamente sobre a interface `kevent64` do `kqueue`, fornecendo ao loop de execução single-core gestão de topologia e qualidade de serviço, despertar entre threads, cache de prontidão de soquetes, TCP, UDP, soquetes de domínio Unix e pool de arquivos iniciado sob demanda.

O macOS não possui `eventfd` e não permite submissão assíncrona para soquetes. `hio_mac` carrega o loop com um descritor `kqueue`; submissão, colheita e despertar convergem para o mesmo caminho; arquivos regulares não podem ser dirigidos por `kqueue` e são delegados a threads de pool de arquivos iniciado sob demanda.

## Características principais

- Loop de eventos de único descritor: submissão, colheita e despertamento compartilham um único `kqueue`; alterações são enviadas ao kernel em lotes de 128 com leitura do recibo `EV_ERROR`, e o limite de lote de eventos é igualmente 128.
- Prontidão por borda: na primeira adoção, `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`) são armazenados temporariamente e registrados em lote na próxima chamada de `submit_wait`; no regime estacionário, nenhuma alteração é submetida para TX/RX; cada soquete conecta diretamente a um cache single-core `Rc<SockReady>`, sem bloqueios no caminho quente.
- Despertamento entre threads: `MacWake` mantém um flag de vigília compartilhado e o `EVFILT_USER` já registrado; quando o loop de destino está ativo, apenas o flag é alterado; somente quando o alvo está inativo ou prestes a hibernar é que se entra no kernel via `NOTE_TRIGGER`.
- Colocação por qualidade de serviço: `MacTopo` resolve os núcleos de desempenho e os núcleos de eficiência a partir de `hw.perflevel*`, define a classe de qualidade de serviço do `pthread` na colocação e adiciona uma dica de afinidade de cache Mach.
- Pool de disco opcional: `FsPool` é iniciado na primeira operação de arquivo; a thread de trabalho permanece em núcleos de desempenho com `QOS_CLASS_USER_INITIATED`, evitando latência de despertar entre clusters em rajadas síncronas; o núcleo e a thread de trabalho se comunicam por dois anéis single-producer single-consumer alinhados a 128 bytes, com slots restritos a uma linha de cache (`FsOp` ≤ 48 bytes, `SubJob` e `DoneJob` ≤ 64 bytes); instâncias ociosas de `OpenPath` e `IovSet` retornam ao pool para reuso.
- Destruição síncrona: o `Drop` de `MacFile` e `MacSock` libera descritores e registros de prontidão diretamente via `file_drop` / `sock_drop` padrão na thread de chamada, sem alocar tarefas e sem depender do loop em execução.
- Fatias de funcionalidade ortogonais: `net`, `tcp`, `udp`, `uds`, `fs` são controladas individualmente, trazendo as primitivas correspondentes sob demanda.

## Controle por funcionalidade

| Nome do recurso     | Ativação vinculada | Novas capacidades                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Recurso vazio por omissão | Nenhum       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Nenhum       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela de prontidão de soquetes                                |
| `tcp`      | `net`    | Implementação de `TcpDriver`, conexão via `connectx`, envio/receção vetorial, receção de pacotes sob gestão conforme `kevent64_s::data`                    |
| `udp`      | `net`    | Implementação de `UdpDriver`, envio/receção em lote de 64 pacotes, envio/receção de ECN, validação de destino de soquetes de conexão                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (transmissão atômica de múltiplos handles via `SCM_RIGHTS`)                                    |
| `fs`       | Nenhum       | `MacFile`, `FsOp`, `FsPool`, conjunto completo de arquivos assíncronos e `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Nenhum       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/tubagens) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Nenhum       | `ShmDriver` e `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Nenhum       | `ProcSpawnDriver` (herança por lista branca com `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Nenhum       | `TtyDriver` e `MacRawGuard`                                                                         |
| `signal`   | Nenhum       | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Quando `fs` e `tcp` estão habilitados simultaneamente, o `MacDriver` implementa adicionalmente o `SendFileDriver`, transferindo intervalos de arquivo para o soquete via `sendfile` do Darwin.

## Layout dos arquivos

- `src/lib.rs`: organização de módulos, controle por funcionalidade e exportações públicas na raiz do crate.
- `src/error.rs`: `MacError` e conversão para `io::Error`.
- `src/topo.rs`: resolução de topologia e colocação por qualidade de serviço do `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: implementação de despertamento `MacWake` com flag de vigília compartilhado e `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` e loop de eventos `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codificação de endereços de soquetes e espera de prontidão.
- `src/tcp.rs`: `TcpDriver`, conexão via `connectx`, I/O vetorial, recepção gerenciada e `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, processamento em lote via `recvmsg_x`/`sendmsg_x` e fallback pacote a pacote.
- `src/uds.rs`: `UdsDriver`, codificação de endereços de domínio Unix e recuperação de caminhos obsoletos.
- `src/fs_pool.rs`: `FsPool`, anéis de um produtor/um consumidor, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` e `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstração de despertamento entre threads, drenagem auxiliar, submissão em espera e recolhimento ocioso.

## Uso e interfaces

O exemplo completo e executável a seguir corresponde a `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Driver básico e despertamento entre threads

- `MacPlatform` implementa `Platform`; `probe_topo` retorna `MacTopo`; `new_driver` cria um `Rc<MacDriver>` vinculado à thread atual e um `MacWake` que pode ser propagado entre threads. `MacDriver::new` está disponível como equivalente.
- `MacDriver` implementa `IoDriver`, oferecendo `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` aguarda por conclusão, despertamento ou sinal; `Some(d)` limita a duração da espera; timeouts superiores a `i32::MAX` segundos são truncados.
- `MacDriver` disponibiliza ainda `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Com `net` habilitado, oferece `ready_live_cnt` e `ready_seg_cnt`; com `fs` habilitado, oferece `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` retorna o número de itens processados nesta rodada. `submit_wait` drena as fontes registradas uma vez antes de hibernar e uma vez após retornar, de modo que itens empurrados pela thread principal não precisam aguardar um temporizador, enquanto itens de outras threads chegam junto com o despertamento.
- `MacWake` implementa `RemoteWake`; `wake` pode ser chamado em qualquer thread. Após o encerramento do handle, a chamada se torna uma operação nula; quando o loop de destino está ativo, apenas o flag compartilhado é definido; o `EVFILT_USER` só é disparado quando o alvo está ocioso.

### Detecção de topologia e relógio

- `MacTopo` implementa `Topology`, lendo `hw.nperflevels` e `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, designando o nível zero como núcleo de desempenho e os demais como núcleos de eficiência; na ausência dessa árvore, recorre a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` define `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` conforme o tipo de núcleo e grava o rótulo de afinidade de cache via `thread_affinity_policy`; `pin_verify` lê de volta a política de afinidade, usando a dica de qualidade de serviço da thread atual quando o kernel não suporta consulta.
- `MacClock` implementa `Clock`; `now_ns` e `mono_now_ns` leem `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. O relógio é fornecido pela commpage; a amostragem não entra em chamada de sistema e permanece monótono ao longo do ciclo de vida do processo.
- O módulo `platform` existe apenas em compilações para macOS; `IS_NATIVE` é sempre verdadeiro.

### Soquetes e buffers genéricos

Exige a funcionalidade `net` habilitada.

- `UnboundSock` encapsula um descritor ainda não alocado a um loop; implementa `AsRawFd` e `AsFd`, permite consultar a família de protocolo e o tipo via `domain` e `sock_type`, e é transferido por valor entre núcleos.
- `MacSock` é um soquete já adotado pelo loop; oferece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. O tipo não pode ser propagado entre threads; na destruição, devolve o slot de prontidão.
- `MacBufPool` oferece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `MacManagedBuf` oferece `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver`, fornecendo `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e `sock_drop` padrão. Novos descritores são uniformemente configurados como não bloqueantes, com `FD_CLOEXEC` e `SO_NOSIGPIPE`, e aplicam reuso de endereço, `TCP_NODELAY`, buffers de TX/RX e `IPV6_V6ONLY` conforme `SockCfg`.
- Na codificação do endereço, `sin_len` ou `sin6_len` é escrito; na decodificação, verifica-se primeiro se o comprimento cobre a família de endereço e a variante correspondente, antes de ler os campos.

### Transferência TCP e envio de arquivo

- Com `tcp` habilitado, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` tenta primeiro `connectx` e envia o primeiro pacote junto ao SYN; caso o kernel recuse a chamada, recorre a `connect` comum seguido de envio. Após a conclusão da conexão assíncrona, `SO_ERROR` distingue sucesso de rejeição.
- O I/O vetorial usa `readv` e `writev`; até 16 `iovec` são alocados na pilha, acima disso são movidos para a heap e limitados por `IOV_MAX`. `tcp_send_zc` não possui caminho de zero-cópia no Darwin e é equivalente a `tcp_send`.
- `tcp_recv_managed` lê a dica de bytes do evento de prontidão; quando necessário, confirma com `FIONREAD` e um `MSG_PEEK`, e então empresta o bloco de pool de menor tamanho conforme a dica; se a dica for inválida, devolve o bloco do pool e volta a hibernar.
- Com `fs` e `tcp` simultaneamente habilitados, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usam `sendfile` para transferir intervalos de arquivo. O kernel também reporta o número de bytes avançados em caso de `EAGAIN` ou interrupção por sinal; o loop avança o deslocamento com base nisso; requisições de comprimento zero retornam antes da chamada.

### Lote UDP e ECN

Exige a funcionalidade `udp` habilitada.

- `MacDriver` implementa `UdpDriver`, incluindo configuração síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O assíncrono individual e em lote (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e caminhos rápidos não bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O limite de um lote é de 64 datagramas. `recvmsg_x` e `sendmsg_x` são resolvidos via `dlsym(RTLD_DEFAULT, ...)` no primeiro uso e cacheados por processo; na ausência do símbolo ou em caso de retorno `ENOSYS`, `ENOTSUP` ou `EOPNOTSUPP`, recorre a `recvmsg` e `sendmsg` pacote a pacote. Em compilações de depuração, definir `HIO_MAC_UDP_NO_MSG_X` força o caminho de fallback.
- `MsghdrX` é declarado conforme `struct msghdr_x` do XNU; asserções em tempo de compilação fixam a cada campo do `msghdr` público, bem como o tamanho e o alinhamento gerais, na estrutura correspondente.
- No lado receptor, `IP_RECVTOS` ou `IPV6_RECVTCLASS` lê a classe de tráfego de cada pacote; os dois bits inferiores formam o código de ECN; `set_tos_ecn` escreve em `IP_TOS` e `IPV6_TCLASS` respectivamente.
- Para envio em lote em soquetes conectados, `getpeername` primeiro lê o par e compara pacote a pacote; em caso de divergência, reporta `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente o endereço de destino no caminho rápido de conexão.
- `set_gro` aceita a solicitação mas não executa a agregação; `gso_max_seg` retorna 1; `udp_send_gso` trata cada segmento como datagrama independente, entregue à chamada de lote.

### Soquetes de domínio Unix

Exige a funcionalidade `uds` habilitada.

- `MacDriver` implementa `UdsDriver`, oferecendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O caminho deve ser um caminho de sistema de arquivos não vazio: nomes abstratos com NUL no primeiro byte são rejeitados; NUL interno ou comprimento do caminho (incluindo o NUL final) que exceda `sun_path` também geram erro; na codificação, `sun_len` é escrito com comprimento cobrindo a família de endereço, o caminho e o NUL final.
- Ao encontrar `EADDRINUSE` em `uds_bind`, um probe por datagrama conecta-se ao caminho: apenas entradas obsoletas que ainda sejam arquivos de soquete e retornem `ECONNREFUSED` são removidas e a operação retomada; listeners ativos, arquivos comuns, diretórios e links simbólicos permanecem intactos.

### Operações de arquivo e pool de disco

Exige a funcionalidade `fs` habilitada.

- `MacFile` oferece `raw_fd`, `AsRawFd` e `Debug`. O descritor é mantido em `Rc<OwnedFd>`; operações em andamento possuem seu próprio clone; mesmo após cancelamento do future e descarte do handle, o último detentor fecha o descritor.
- `FsPool` é iniciado sob demanda por `MacDriver::fs_pool`. `submit` retorna `FsFuture`; `submit_batch` retorna `Vec<FsFuture<R>>` na ordem de entrada, com saída `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` são usados para observabilidade.
- `FsOp` oferece `nop`, `callback`, além de construtores inseguros `read_at` e `write_at` que exigem do chamador a garantia de sobrevivência do descritor e do buffer. Se o future for descartado prematuramente, o flag de cancelamento do slot do anel faz o atalho; a carga abandonada fica ancorada ao slot e é liberada pela thread principal ao drenar eventos de conclusão.
- Entre a thread principal e a thread de trabalho há dois anéis de um produtor/um consumidor com 256 slots; cada índice ocupa uma linha de cache de 128 bytes; a thread de trabalho executa uma barreira `SeqCst` antes de hibernar e a thread principal executa antes de tocar o sino, evitando que reordenação de armazenamento/carregamento em ARM64 perca o despertamento. A thread de trabalho captura pânico em operações e publica uma conclusão com erro, evitando perda permanente de slots do anel.
- `MacDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` padrão, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- O Darwin não possui `O_DIRECT`; `direct_supported` retorna verdadeiro e, ao abrir, `F_NOCACHE` desativa o cache de buffer unificado do descritor; rejeitar essa dica faz a abertura falhar; `no_cache` apenas tenta desativar o cache. Leitura e escrita comuns são delegadas à thread de trabalho via `pread` e `pwrite`, com comprimento unitário limitado a `i32::MAX`; handles com `O_APPEND` usam `write`, pois o XNU descarta a semântica de append em `pwrite`.
- Em `file_sync`, `SyncMode::Data` e `SyncMode::Barrier` usam `F_BARRIERFSYNC`; `SyncMode::Full` usa `F_FULLFSYNC`; quando o volume não suporta o comando correspondente, recorre a `fsync`. `fs_sync_dir` abre o diretório com `O_DIRECTORY` e executa `F_FULLFSYNC`.
- `file_alloc` usa `F_PREALLOCATE` com `F_PEOFPOSMODE` para reservar até o final do alvo, exigindo primeiro continuidade; em caso de falha, remove a restrição de continuidade e tenta novamente; `file_advise` usa `F_RDAHEAD` para ativar/desativar pré-leitura sequencial; `Advise::DontNeed` retorna imediatamente.

### Compilação cruzada não-macOS

Em alvos não-macOS, os módulos de driver, rede e arquivo não são compilados; apenas `MacError` e `From<MacError> for io::Error` são exportados, e o módulo `platform` também não existe. O workspace de nível superior pode assim concluir compilação e verificação em ambientes multiplataforma como Linux e Windows.
