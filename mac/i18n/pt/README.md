# hio_mac

Backend do macOS para o runtime hio, implementado diretamente sobre a interface `kevent64` do `kqueue`, fornecendo ao ciclo de execução em núcleo único gestão de topologia e qualidade de serviço, despertar entre threads, cache de prontidão de sockets, TCP, UDP, sockets de domínio Unix e um pool de arquivos iniciado sob demanda.

O macOS não possui `eventfd` nem permite submissão assíncrona em sockets. O `hio_mac` usa um descritor `kqueue` para sustentar o loop; submissão, colheita e despertar convergem para o mesmo caminho; arquivos regulares não podem ser impulsionados pelo `kqueue` e são delegados a threads do pool de arquivos iniciado sob demanda.

## Características principais

- Loop de eventos de único descritor: submissão, colheita e despertamento compartilham um único `kqueue`; alterações são enviadas ao kernel em lotes de 128 com leitura do recibo `EV_ERROR`, e o limite de lote de eventos é igualmente 128.
- Prontidão por disparo de borda: na primeira adoção, `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`) ficam em espera, sendo registrados em lote na próxima rodada de `submit_wait`; em regime estacionário de I/O, nenhuma alteração é mais submetida; a encapsulação do handle reutiliza o `hio_reactor::Sock` do motor compartilhado, conectando-se diretamente ao cache monocore `Rc<SockReady>`, sem locks no caminho quente. Após o sucesso da submissão, o prefixo consumido escreve `set_registered(true)` diretamente, sem mais decodificar `udata` ou consultar tabelas; o overhead de marcação dos filtros de par é independente do comprimento da alteração; o prefixo consumido avança pelo cursor `change_head`, sem mais mover a cauda. Quando o prefixo é truncado no meio de um par, esse par permanece pendente e apenas o número consumido é subtraído; a liberação de um socket marca apenas a sua alteração com um túmulo e remove a entrada pendente correspondente; a cauda é compactada de uma vez na próxima submissão, sem reordenar os demais índices para cada socket.
- Liberação tardia por partição: quando um descritor é fechado com o loop ainda em empréstimo, os itens de liberação são enfileirados em grupos por loop de pertencência; cada rodada remove apenas o grupo do loop atual; itens de liberação de outros loops não participam da varredura; grupos de loops desaparecidos são liberados de forma unificada por esta thread antes da conclusão do kernel.
- Adaptação de página base e alinhamento: o buffer em lote de `getattrlistbulk` é arredondado para cima a `hio_buf::page_byte()`; informações de volume fazem fallback para a página base quando o `statfs` não relata o tamanho de bloco; intervalos de `F_PREALLOCATE` são arredondados para fora a `hio_buf::io_align()` (página base não inferior a 4 KiB), não mais tratando 4 KiB como tamanho de página da Apple Silicon.
- Despertamento entre threads: `MacWake` mantém um flag de vigília compartilhado e o `EVFILT_USER` já registrado; quando o loop de destino está ativo, apenas o flag é alterado; somente quando o alvo está inativo ou prestes a hibernar é que se entra no kernel via `NOTE_TRIGGER`.
- Posicionamento de qualidade de serviço: o `MacTopo` analisa os núcleos de desempenho e de eficiência a partir de `hw.perflevel*`; ao posicionar, define a classe de qualidade de serviço do `pthread` e anexa uma dica de afinidade de cache Mach; o loop de eventos usa `QOS_CLASS_USER_INTERACTIVE`; threads de trabalho bloqueantes podem obter `QOS_CLASS_UTILITY` via `background_worker_init`; em recusa pelo kernel, apenas a classe herdada é mantida; a classe do worker do pool de disco é auto-detectada pelo `hio_fsblock`.
- Pool de disco opcional: o `hio_fsblock::FsPool` é iniciado na primeira operação de arquivo; as threads de trabalho residem em núcleos de desempenho com `QOS_CLASS_USER_INITIATED`, evitando pagar o atraso de despertar entre clusters em picos síncronos; o núcleo e as threads de trabalho se comunicam por dois anéis de um produtor e um consumidor alinhados a 128 bytes, com slots restritos a uma linha de cache (`FsOp` ≤ 48 bytes, `SubJob` e `DoneJob` ≤ 64 bytes); caixas `OpenPath` e `IovSet` ociosas voltam ao pool para reuso.
- Destruição síncrona: o `Drop` de `MacFile` e `MacSock` libera descritores e registros de prontidão diretamente via `file_drop` / `sock_drop` padrão na thread de chamada, sem alocar tarefas e sem depender do loop em execução.
- Fatias de funcionalidade ortogonais: `net`, `tcp`, `udp`, `uds`, `fs` são controladas individualmente, trazendo as primitivas correspondentes sob demanda.

## Controle por funcionalidade

| Nome do recurso     | Ativação vinculada | Novas capacidades                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Feature padrão vazia | nenhuma       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | nenhuma       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela de prontidão compartilhada do `hio_reactor`                    |
| `tcp`      | `net`    | Implementação de `TcpDriver`, conexão via `connectx`, envio/receção vetorial, receção de pacotes sob gestão conforme `kevent64_s::data`                    |
| `udp`      | `net`    | Implementação de `UdpDriver`, envio/receção em lote de 64 pacotes, envio/receção de ECN, validação de destino de soquetes de conexão                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (transmissão atômica de múltiplos handles via `SCM_RIGHTS`)                                    |
| `fs`       | nenhuma       | `MacFile`, `FsOp`/`FsPool` do `hio_fsblock`, arquivo assíncrono completo com `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Nenhum       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/tubagens) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Nenhum       | `ShmDriver` e `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Nenhum       | `ProcSpawnDriver` (herança por lista branca com `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Nenhum       | `TtyDriver` e `MacRawGuard`                                                                         |
| `signal`   | Nenhum       | `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Quando `fs` e `tcp` estão habilitados simultaneamente, o `MacDriver` implementa adicionalmente o `SendFileDriver`, transferindo intervalos de arquivo para o soquete via `sendfile` do Darwin.

## Layout dos arquivos

- `src/lib.rs`: organização de módulos, controle por funcionalidade e exportações públicas na raiz do crate.
- `src/tune.rs`: derivação pura agnóstica de plataforma: mapeamento de classes de qualidade de serviço, arredondamento de tempo limite de espera por tick, arredondamento de intervalos de `io_align` e fallback de sondagem; testável em unidade em hosts não-Darwin.
- `src/topo.rs`: análise de topologia do `MacTopo` e posicionamento de qualidade de serviço, sondagem de página base e baixo consumo, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: implementação de despertamento `MacWake` com flag de vigília compartilhado e `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` e o loop de eventos `kevent64`, estado de prontidão compartilhado `ReactorInner`; a lista em espera usa o cursor `change_head` e marcações de túmulo para eliminar a movimentação socket a socket; o registro de esgotamento auxiliar reutiliza `hio_posix::aux`.
- `src/watch.rs`: implementação do `WatchDriver` para monitoramento de diretórios, término de processos e descritores nus; a tabela de slots reutiliza `hio_slab::GenSlab`, e o token de monitoramento preserva a marca de watch no bit mais significativo.
- `src/net.rs`: implementação de `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, e encaminhamento de `NetDriver` / `NetStdDriver` ao motor compartilhado.
- `src/tcp.rs`: encaminhamento do `TcpDriver`, estabelecimento de conexão via `connectx`, `sendfile` e envio disperso `writev` do `StreamVecHost`.
- `src/udp.rs`: encaminhamento do `UdpDriver` e processamento em lote via `recvmsg_x`/`sendmsg_x` do `UdpBatchHost` com fallback pacote a pacote.
- `src/uds.rs`: encaminhamento do `UdsDriver`; endereços de domínio Unix, vínculo e recolha de caminhos obsoletos são fornecidos pelo motor compartilhado e `hio_posix::uds`.
- `src/fs.rs`: handle opaco `MacFile`, vínculo `FsBlockHost`, encaminhamento de `FsDriver` e `SendFileDriver`; `file_alloc` arredonda o intervalo a `io_align` antes de delegar ao pool de disco; pool de disco e operações de arquivo genéricas vêm de `hio_fsblock`, e utilitários de arquivo POSIX vêm de `hio_posix`.
- `src/fs_bulk.rs`: varredura em lote e leitura de informações de volume via `getattrlistbulk` no `FsBulkDirDriver`; o buffer em lote é arredondado para cima à página base.
- `src/mount.rs`: snapshot da tabela de montagem e mesclagem de diferenças via `EVFILT_FS` + `getfsstat` (reutiliza `hio_trait::diff_mount_li`; mudanças de capacidade restante e total não são contadas como remontagem); slots de handle reutilizam `hio_slab::GenSlab`; em ausência de tamanho de bloco do volume, faz fallback para `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demonstração de despertamento entre threads, drenagem auxiliar, submissão em espera e recolhimento ocioso.

## Uso e interfaces

O exemplo completo e executável a seguir corresponde a `examples/wake_cancel.rs`:

```rust
//! Despertar entre threads, esgotamento auxiliar e submissão em espera em um único loop de eventos macOS.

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

  /// Tempo permitido para o remetente operar na demonstração.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalo entre dois despertos do remetente.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Limite superior de espera curta para encerrar a demonstração.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Número de itens que o produtor empurra em cada despertar.
  const ITEM_CNT: usize = 3;

  /// Fontes auxiliares esgotadas pelo loop antes e depois de cada espera.
  struct DrainHook {
    /// Número de itens empurrados pelo produtor mas ainda não liberados pelo loop.
    pending: Arc<AtomicUsize>,
    /// Número de itens liberados por este gancho durante o ciclo de vida do loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Executa a demonstração.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // O macOS não permite fixar o id da thread; ao posicionar, solicita-se a classe de qualidade de serviço do núcleo escolhido,
    // e anexa-se uma dica de afinidade de cache Mach a ele.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // O loop detém apenas referências fracas; a fonte gerencia seu próprio ciclo de vida.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Threads do sistema operacional comuns não detêm o loop; portanto, apenas incrementam a contagem de despertar,
    // e empurram trabalho para o esgotamento auxiliar.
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
    // Um despertar que chega antes do loop retornar ao estado ocioso torna a próxima rodada uma
    // varredura não bloqueante sem eventos do kernel; assim, o remetente continua despertando até colhear de fato um evento de despertar.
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

    // O build básico não mantém em espera nenhuma alteração de kernel; portanto, a descarga não submete nada.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A espera limitada retorna após o prazo do temporizador, mesmo sem conclusão.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // A recolha ociosa libera os buffers remanescentes de picos já esgotados.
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

- `MacPlatform` implementa `Platform`; `probe_topo` retorna `MacTopo`; `new_driver` cria um `Rc<MacDriver>` vinculado à thread atual e um `MacWake` passável entre threads, e aplica com máxima diligência `QOS_CLASS_USER_INTERACTIVE` à thread atual. `MacDriver::new` é um equivalente disponível; `new_with_tick` recebe diretamente a granularidade de espera.
- `MacDriver` implementa `IoDriver`, fornecendo `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` espera por conclusão, despertar ou sinal; `Some(d)` limita a duração da espera; com granularidade instalada, esperas não nulas são arredondadas para cima a essa granularidade; sem granularidade instalada ou espera nula, a duração original é mantida; timeouts superiores a `i32::MAX` segundos são truncados.
- `MacDriver` oferece ainda `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Com `net` ativo, fornece `ready_live_cnt` e `ready_seg_cnt`; com `fs` ativo, fornece `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` retorna o número de itens processados nesta rodada. `submit_wait` drena as fontes registradas uma vez antes de hibernar e uma vez após retornar, de modo que itens empurrados pela thread principal não precisam aguardar um temporizador, enquanto itens de outras threads chegam junto com o despertamento.
- `MacWake` implementa `RemoteWake`; `wake` pode ser chamado em qualquer thread. Após o encerramento do handle, a chamada se torna uma operação nula; quando o loop de destino está ativo, apenas o flag compartilhado é definido; o `EVFILT_USER` só é disparado quando o alvo está ocioso.

### Detecção de topologia e relógio

- `MacTopo` implementa `Topology`, lendo `hw.nperflevels` e `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, designando o nível zero como núcleo de desempenho e os demais como núcleos de eficiência; na ausência dessa árvore, recorre a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` define `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` conforme o tipo de núcleo e grava o rótulo de afinidade de cache via `thread_affinity_policy`; `pin_verify` lê de volta a política de afinidade, usando a dica de qualidade de serviço da thread atual quando o kernel não suporta consulta.
- `probe_page_byte` lê `hw.pagesize` com prioridade; em falha, faz fallback para `hio_buf::page_byte()`, e em falha adicional, 4 KiB; `probe_low_power` lê apenas `HIO_LOW_POWER` — ausência ou valor `0` resulta em `false`, evitando ativar erroneamente polling agressivo por falha de sondagem.
- `profile_env` combina página base, baixo consumo e presets em `ProfileEnv`; o macOS não possui NUMA nem cgroup, ambos mantidos desativados.
- `background_worker_init` pode ser passado diretamente a `hio_exec::BlockingCfg::with_worker_init`; na criação, o `MacDriver` usa a mesma primitiva para definir a thread atual na classe interativa. Ambos utilizam `pthread_set_qos_class_np` para definir a thread atual; em falha, apenas a classe herdada é mantida.
- `MacClock` implementa `Clock`; `now_ns` e `mono_now_ns` leem `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. O relógio é fornecido pela commpage; a amostragem não entra em chamada de sistema e permanece monótono ao longo do ciclo de vida do processo.
- O módulo `platform` existe apenas em compilações para macOS; `IS_NATIVE` é sempre verdadeiro.

### Níveis de adaptação por hardware

- O tamanho de página é determinado por `hw.pagesize`; `io_align` assume `max(4 KiB, page_byte)`; as páginas de 16 KiB da Apple Silicon, portanto, impõem simultaneamente restrições a buffers de I/O direto e intervalos de pré-alocação.
- O loop de eventos preserva por padrão a espera exata do chamador; com `new_with_tick` passando uma granularidade não nula, timeouts limitados são arredondados para cima a essa granularidade; timeout nulo ainda executa apenas uma varredura não bloqueante.
- Núcleos P/E são determinados por `hw.perflevel*`; em ausência, todos recaem para núcleos de desempenho; o loop de eventos usa a classe interativa; threads bloqueantes podem instalar a classe utilitária; a configuração pode falhar com segurança em tempo de execução; threads já vinculadas a núcleo mantêm sua classe do núcleo.
- O modo de baixo consumo é declarado pelo iniciador via `HIO_LOW_POWER` (não vazio e diferente de `0` ativa); uma vez definido, o runtime força `Interrupt` e desativa NAPI; o backend macOS não especula autonomamente o estado da bateria.

### Soquetes e buffers genéricos

Exige a funcionalidade `net` habilitada.

- `UnboundSock` encapsula um descritor ainda não alocado a um loop; implementa `AsRawFd` e `AsFd`, permite consultar a família de protocolo e o tipo via `domain` e `sock_type`, e é transferido por valor entre núcleos.
- `MacSock` é um soquete já adotado pelo loop; oferece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. O tipo não pode ser propagado entre threads; na destruição, devolve o slot de prontidão.
- `MacBufPool` e `MacManagedBuf` são aliases de tipo para `hio_buf::ManagedBufPool` e `ManagedBuf`, respectivamente, compartilhando a mesma implementação com outros backends. O pool fornece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; o buffer fornece `len`, `cap`, `is_empty`, `class`, `as_slice`, e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver`, fornecendo `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e `sock_drop` padrão. Novos descritores são uniformemente configurados como não bloqueantes, com `FD_CLOEXEC` e `SO_NOSIGPIPE`, e aplicam reuso de endereço, `TCP_NODELAY`, buffers de TX/RX e `IPV6_V6ONLY` conforme `SockCfg`.
- Na codificação do endereço, `sin_len` ou `sin6_len` é escrito; na decodificação, verifica-se primeiro se o comprimento cobre a família de endereço e a variante correspondente, antes de ler os campos.

### Transferência TCP e envio de arquivo

- Com `tcp` habilitado, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` tenta primeiro `connectx` e envia o primeiro pacote junto ao SYN; caso o kernel recuse a chamada, recorre a `connect` comum seguido de envio. Após a conclusão da conexão assíncrona, `SO_ERROR` distingue sucesso de rejeição.
- O I/O vetorial usa `readv` e `writev`; até 16 `iovec` são alocados na pilha, acima disso são movidos para a heap e limitados por `IOV_MAX`. `tcp_send_zc` não possui caminho de zero-cópia no Darwin e é equivalente a `tcp_send`.
- `tcp_recv_managed` lê a dica de bytes do evento de prontidão; quando necessário, confirma com `FIONREAD` e um `MSG_PEEK`, e então empresta o bloco de pool de menor tamanho conforme a dica; se a dica for inválida, devolve o bloco do pool e volta a hibernar.
- Com `fs` e `tcp` simultaneamente ativos, `MacDriver::send_file_fd` e `SendFileDriver::send_file_raw` usam `sendfile` para transferir intervalos de arquivo. O kernel também relata o número de bytes avançados em `EAGAIN` ou interrupção por sinal; o loop avança o deslocamento com base nisso; pedidos de comprimento zero retornam diretamente antes da chamada; sockets não em streaming reportam `InvalidInput`.

### Lote UDP e ECN

Exige a funcionalidade `udp` habilitada.

- `MacDriver` implementa `UdpDriver`, incluindo configuração síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O assíncrono individual e em lote (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e caminhos rápidos não bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O limite por lote é de 64 datagramas. `recvmsg_x` e `sendmsg_x` são resolvidos via `dlsym(RTLD_DEFAULT, ...)` no primeiro uso e cacheados por processo; em ausência de símbolo ou retorno de `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, faz-se fallback pacote a pacote para `recvmsg` e `sendmsg`. Em builds de depuração, definir `HIO_MAC_UDP_NO_MSG_X` força o caminho de fallback; a variável é lida uma vez por processo.
- `udp_send_connected` e `try_send_connected` omitem o endereço de destino em sockets já conectados, evitando que o XNU rejeite o endereço explícito com `EISCONN`.
- `MsghdrX` é declarado conforme `struct msghdr_x` do XNU; asserções em tempo de compilação fixam a cada campo do `msghdr` público, bem como o tamanho e o alinhamento gerais, na estrutura correspondente.
- No lado receptor, `IP_RECVTOS` ou `IPV6_RECVTCLASS` lê a classe de tráfego de cada pacote; os dois bits inferiores formam o código de ECN; `set_tos_ecn` escreve em `IP_TOS` e `IPV6_TCLASS` respectivamente.
- Para envio em lote em soquetes conectados, `getpeername` primeiro lê o par e compara pacote a pacote; em caso de divergência, reporta `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente o endereço de destino no caminho rápido de conexão.
- `set_gro` aceita a solicitação mas não executa a agregação; `gso_max_seg` retorna 1; `udp_send_gso` trata cada segmento como datagrama independente, entregue à chamada de lote.

### Soquetes de domínio Unix

Exige a funcionalidade `uds` habilitada.

- `MacDriver` implementa `UdsDriver`, oferecendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O caminho deve ser um caminho de sistema de arquivos não vazio: nomes abstratos com NUL no primeiro byte são rejeitados; NUL interno ou comprimento do caminho (incluindo o NUL final) que exceda `sun_path` também geram erro; na codificação, `sun_len` é escrito com comprimento cobrindo a família de endereço, o caminho e o NUL final.
- Ao encontrar `EADDRINUSE` em `uds_bind`, um probe por datagrama conecta-se ao caminho: apenas entradas obsoletas que ainda sejam arquivos de soquete e retornem `ECONNREFUSED` são removidas e a operação retomada; listeners ativos, arquivos comuns, diretórios e links simbólicos permanecem intactos.

### Liberação tardia de handles de monitoramento

- Handles de monitoramento de diretórios e de montagem, quando destruídos com o estado do loop em empréstimo, delegam slot e descritor para uma fila de liberação tardia local à thread; o fechamento ocorre na próxima rodada de `submit_wait`; o descritor permanece aberto até a conclusão de `EV_DELETE`, evitando que a exclusão colida com um novo monitoramento reutilizando o mesmo símbolo de descritor.
- Quando a fila de liberação de sockets está vazia, a rebaixação de referência fraca e a comparação de proprietário são puladas; rodadas ociosas não incorrem mais nesse overhead.

### Operações de arquivo e pool de disco

Exige a funcionalidade `fs` habilitada.

- `MacFile` oferece `raw_fd`, `AsRawFd` e `Debug`. O descritor é mantido em `Rc<OwnedFd>`; operações em andamento possuem seu próprio clone; mesmo após cancelamento do future e descarte do handle, o último detentor fecha o descritor.
- `hio_fsblock::FsPool` é iniciado sob demanda por `MacDriver::fs_pool`. `submit` retorna `FsFuture`; `submit_batch` retorna `Vec<FsFuture<R>>` ordenado pela sequência de entrada, com saída em `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` são usados para observação.
- `FsOp` oferece `nop`, `callback`, além de construtores inseguros `read_at` e `write_at` que exigem do chamador a garantia de sobrevivência do descritor e do buffer. Se o future for descartado prematuramente, o flag de cancelamento do slot do anel faz o atalho; a carga abandonada fica ancorada ao slot e é liberada pela thread principal ao drenar eventos de conclusão.
- Entre a thread principal e a thread de trabalho há dois anéis de um produtor/um consumidor com 256 slots; cada índice ocupa uma linha de cache de 128 bytes; a thread de trabalho executa uma barreira `SeqCst` antes de hibernar e a thread principal executa antes de tocar o sino, evitando que reordenação de armazenamento/carregamento em ARM64 perca o despertamento. A thread de trabalho captura pânico em operações e publica uma conclusão com erro, evitando perda permanente de slots do anel.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por padrão, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- Darwin não possui `O_DIRECT`; quando `Cap::direct_io` é verdadeiro, a abertura usa `F_NOCACHE` para desativar o cache de buffer unificado do descritor — recusa desse hint faz a abertura falhar; `no_cache` apenas tenta desativar o cache. Leitura e escrita comuns são delegadas a threads de trabalho via `pread` e `pwrite` respectivamente, com comprimento unitário não superior a `i32::MAX`; handles com `O_APPEND` usam `write` em vez disso, pois o XNU descarta a semântica de append em `pwrite`.
- Em `file_sync`, `SyncMode::Data` e `SyncMode::Barrier` usam `F_BARRIERFSYNC`; `SyncMode::Full` usa `F_FULLFSYNC`; quando o volume não suporta o comando correspondente, recorre a `fsync`. `fs_sync_dir` abre o diretório com `O_DIRECTORY` e executa `F_FULLFSYNC`.
- `file_alloc` primeiro arredonda `[off, off + len)` para fora a `io_align`, então reserva até o final do alvo com `F_PREALLOCATE` e `F_PEOFPOSMODE`, exigindo primeiro continuidade; em falha, remove a restrição de continuidade e tenta novamente; quando o arredondamento ultrapassaria `i64::MAX`, o intervalo original é mantido para decisão pela verificação de faixa; pedidos que já estavam fora dos limites retornam entrada inválida, sem wrap-around.
- Descritores abertos com `F_NOCACHE` não passam pelo cache unificado; buffers de leitura/escrita e intervalos de arquivo devem estar alinhados a fronteiras de `io_align`; o lado do buffer é garantido por `hio_buf::AlignedBuf`, e `file_advise` usa `F_RDAHEAD` para alternar a pré-leitura sequencial; `Advise::DontNeed` retorna imediatamente.

### Compilação cruzada não-macOS

Em alvos não-macOS, os módulos de driver, rede e arquivo não são compilados; o módulo `platform` também não existe; o crate mantém apenas o módulo raiz vazio. O workspace de nível superior pode, assim, concluir compilação e verificação multiplataforma em ambientes como Linux e Windows.
