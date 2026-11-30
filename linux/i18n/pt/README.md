[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

O backend Linux do runtime hio, implementado diretamente sobre a interface bruta do kernel `io_uring`, fornece ao loop de execução de núcleo único: detecção de topologia, wake-up híbrido, slots de arquivo fixos, TCP, TLS de kernel, loteamento e agregação de segmentos UDP, sockets de domínio Unix e primitivas assíncronas de arquivo.

Solicitações de conclusão do kernel mantêm o estado de buffer e descritor até o retorno, e threads comuns do sistema não pertencem a nenhum anel. `hio_linux` ancora instâncias de anel, slots em voo e pools de buffer em um único núcleo de trabalho, compartilhando entre threads apenas a alça de wake-up `LinuxWake`; o wake-up prioriza a flag atômica de acordado compartilhada, e núcleos de trabalho do mesmo processo podem entregar eventos de conclusão diretamente via anel de mensagens.

## Características principais

- Interface de kernel sem encapsulamento: itens de fila de submissão, itens de fila de conclusão e cabeçalho de anel compartilhado são mapeados byte a byte conforme a ABI do kernel, verificados por asserções de tamanho e deslocamento em tempo de compilação, sem bibliotecas de encapsulamento de terceiros.
- Negociação progressiva de funcionalidades: a inicialização do anel faz fallback em flags `EINVAL` conforme o nível de suporte da versão do kernel; a detecção de opcodes e o registro de descritores de anel são habilitados de forma best-effort, recaindo em caminhos genéricos quando ausentes.
- Wake-up híbrido entre núcleos: `LinuxWake` mantém a flag de acordado, o `eventfd` e o descritor do anel de destino; quando o núcleo de destino não está em espera, nenhuma chamada de sistema é disparada; entre núcleos de trabalho, a prioridade é para entrega sem alça via `IORING_OP_MSG_RING`, e threads comuns fazem fallback para `eventfd`.
- Cancelamento assíncrono e reuso de órfãos: `OpFuture`, ao ser descartado em estado em voo, transfere a propriedade do buffer para o contexto do slot e enfileira um cancelamento assíncrono; após o retorno tardio do kernel, libera buffers, empréstimos do anel de buffers ou novos descritores de recepção.
- Espera com uma única submissão: a sondagem de despertar e as submissões pendentes entram no kernel na mesma `submit_and_wait(1, ...)`; as rodadas de espera não incorrem mais em uma chamada de sistema adicional para realizar a submissão.
- Reutilização de buffers temporários: a abertura de caminhos curtos e as pequenas operações scatter-gather compartilham o `ScratchPool` do driver; os buffers de caminho e as tabelas `iovec` são reutilizados entre rodadas e, na ociosidade, a recuperação é controlada conforme o limite de retenção.
- Busca única de slot: os eventos de conclusão usam uma única chamada a `get_checked_mut` para validar a geração e obter o slot ao mesmo tempo; conclusões já liberadas ou expiradas são descartadas diretamente, sem consultar a tabela novamente.
- Destruição síncrona: `LinuxFile` e `LinuxSock` compartilham um `Rc<OwnedFd>` confinado a uma única thread, e cada operação em andamento mantém um clone; `Drop`, por meio das implementações padrão de `file_drop` / `sock_drop`, realiza o cancelamento e a liberação segura na thread chamadora, sem enfileirar tarefas.
- Recuperação ociosa condicionada: `has_dirty_reclaim` só assume o valor verdadeiro quando o slab tem páginas recuperáveis, um hook de recuperação foi registrado ou os buffers temporários excedem o limite de retenção; assim, o loop ocioso pode bloquear indefinidamente, sem espera ativa.
- Fatias de funcionalidades ortogonais: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` são compilados como gates independentes; alvos não-Linux ainda compilam normalmente, exportando apenas `LinuxError`.

## Gates de funcionalidade

| Gate                  | Habilita em cascata                              | Capacidades adicionadas                                                                                                                                   |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Gate por padrão vazio | Nenhum                                           | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                      |
| `net`                 | Nenhum                                           | Tabela esparsa de slots de arquivo fixos, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                   |
| `tcp`                 | `net`                                            | Implementação de `TcpDriver`, recepção gerenciada por anel de buffers (incluindo reabastecimento por `ENOBUFS`) e fallback de escrita zero-copy `SEND_ZC` |
| `ktls`                | Nenhum (requer `tcp` habilitado simultaneamente) | Instalação de chaves `SOL_TLS` / `TCP_ULP` e `AsKtlsFd`                                                                                                   |
| `udp`                 | `net`                                            | Implementação de `UdpDriver`, lote de 64 pacotes para RX/TX, agregação GSO/GRO e caminho rápido não-bloqueante                                            |
| `uds`                 | `net`                                            | Implementação de `UdsDriver`, conexão assíncrona por caminho e socket de namespace abstrato `AF_UNIX`                                                     |
| `fs`                  | Nenhum                                           | `LinuxFile`, `FsDriver` com leitura/escrita pontual, `O_DIRECT`, `fsync`/`fdatasync`, pré-alocação e gerenciamento de diretório                           |

Ao habilitar simultaneamente `fs` e `tcp`, `LinuxDriver` implementa adicionalmente `SendFileDriver`, usando um pool de pipes para transferir zero-copy de arquivo para socket via `splice`.

## Layout de arquivos

- `src/lib.rs`: organização de módulos, gates de funcionalidade e exportações públicas da raiz do crate.
- `src/error.rs`: `LinuxError` e conversão para `io::Error`.
- `src/topo.rs`: `LinuxTopo` para resolução de topologia (respeitando cotas de cgroup/cpuset) e `LinuxClock`.
- `src/uring/abi.rs`: estruturas, constantes, `op_code` e encapsulamento de chamadas de sistema do kernel `io_uring`.
- `src/uring/ring.rs`: mapeamento de memória do anel, avanço de cursores de submissão e conclusão.
- `src/uring/mod.rs`: implementação do loop de eventos de `LinuxPlatform` e `LinuxDriver`.
- `src/wake.rs`: implementação de wake-up via flag atômica de acordado, `eventfd` e anel de mensagens `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` com máquina de estados de cancelamento e reuso, e primitivas de timeout.
- `src/net.rs`: slots de arquivo fixos esparsos, `LinuxSock`, `UnboundSock`, `LinuxBufPool` e `NetDriver`.
- `src/bufring.rs`: anel de buffers registrados no kernel `PbufRing` e reutilização de slots.
- `src/tcp.rs`: `TcpDriver`, RX/TX vetorial e conexão `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: recepção gerenciada, auto-saneamento de `ENOBUFS` no anel de buffers e envio zero-copy `SEND_ZC`.
- `src/ktls.rs`: estruturas de chaves `SOL_TLS` e `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codificação/decodificação de mensagens de controle GSO/GRO e fallback automático para kernels sem suporte.
- `src/uds.rs`: `UdsDriver` e reuso de descritores de recepção de conexões órfãs.
- `src/fs.rs`: `LinuxFile` e `FsDriver` com o conjunto completo de primitivas assíncronas de arquivo, diretório e sincronização.
- `src/splice.rs`: gerenciamento de pool de pipes e `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstração de wake-up entre threads, nop assíncrono e devolução de buffer com timeout.

## Uso e interface

O exemplo completo e executável abaixo corresponde a `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Driver básico e wake-up entre núcleos

- `LinuxPlatform` implementa `Platform`, criando via `new_driver` um `Rc<LinuxDriver>` vinculado à thread atual e um `LinuxWake` passável entre threads.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e oferece `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, além de métodos de observação de estado (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementa `RemoteWake`; `wake` é usado por threads comuns, e `wake_from_core` prioriza entrega direta via anel de mensagens quando a thread de invocação detém o driver.
- `op_code` expõe as constantes de opcode `io_uring` usadas pelos probes internos.

### Detecção de topologia e relógio

- `LinuxTopo` implementa `Topology`, lendo CPUs do sistema, nós NUMA, grupos de hyperthreading e limites de cpuset/cgroup, e fornecendo vínculo de afinidade de núcleo.
- `LinuxClock` implementa `Clock`; `mono_now_ns` retorna timestamp monótono em nanossegundos.
- `platform::IS_NATIVE` indica se a compilação atual é direcionada a plataforma Linux.

### Sockets genéricos e tabela de arquivos fixos

Requer o gate `net`.

- `UnboundSock` encapsula um descritor de socket de baixo nível não vinculado a um anel `io_uring` específico (implementa `AsRawFd` e `AsFd`; `domain` / `sock_type` consultam a família de protocolos e o tipo); pode ser migrado para o núcleo de destino via `sock_adopt`.
- `LinuxSock` carrega um índice opcional de slot de arquivo fixo (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), desregistrando o slot e fechando o descritor automaticamente na destruição de propriedade.
- `LinuxBufPool` e `LinuxManagedBuf` fornecem buffers de recepção gerenciados por arena de páginas; suportam registro em anel de buffers do kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e o `sock_drop` padrão) e oferece interfaces de observação da tabela de arquivos fixos e de sondagem (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Com o recurso `fs` ativado, o tipo `LinuxFile` é exportado (`raw_fd` e `AsRawFd`), `LinuxDriver` implementa `FsDriver` e oferece a verificação `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (tanto `SyncMode::Data` quanto `SyncMode::Barrier` usam `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` e o `file_drop` padrão, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- Com `fs` e `tcp` habilitados simultaneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`, cacheando pipes em pares por núcleo e transferindo assincronamente intervalos de arquivo para sockets em streaming via `splice`.

### Compilação cruzada não-Linux

Em alvos não-Linux, os tipos de driver, rede e arquivo não são exportados; mantém-se apenas `LinuxError` e `From<LinuxError> for io::Error`, garantindo que workspaces superiores possam compilar e verificar em ambientes como macOS e Windows.
