# hio_posix

Fundação POSIX comum do runtime hio, que reúne as capacidades Unix genéricas compartilhadas pelos backends Linux e macOS: retry de chamadas de sistema, endereços e opções de socket, sockets de domínio Unix, chamadas de sistema de filesystem e mapeamento de sinais. A descoberta de topologia exclusiva do Linux, o motor de sinais, a varredura em lote de diretórios, o spawn de processos e o monitoramento de arquivos são fornecidos por [hio_linux_sys](https://docs.rs/hio_linux_sys); a parte portável do mapeamento de memória compartilhada e da codificação de ambiente de subprocesso permanece aqui; o pool de arquivos bloqueantes e o contrato genérico de arquivos são fornecidos por [hio_fsblock](https://docs.rs/hio_fsblock).

Os loops de readiness dos dois backends de sistema diferem, mas as chamadas de sistema subjacentes são praticamente idênticas. Centralizar esse código em um único ponto permite que cada backend mantenha apenas seu mecanismo de conclusão, com as diferenças de adaptação ao kernel expressas de forma concentrada nos ramos `cfg`.

## Características principais

- Codificação única de endereços de socket: `SockAddrBuf` suporta simultaneamente endereços de tamanho fixo do Linux e o prefixo `sin_len` do Darwin, sendo compartilhado por bind, connect, accept e consulta de nome.
- Elimina três cópias de sockets de domínio Unix: `SockAddrUn`, `bind_fd` e `reclaim_stale` tratam de forma unificada caminhos de arquivo, namespaces abstratos do Linux e detecção de sockets residuais.
- Mapeamento unificado de sinais: a conversão entre números de sinal POSIX e `SignalKind` é mantida em uma única versão. Os processadores `sigaction` do Linux, os slots de descritor de wake-up e o registro em nível de processo são suportados pelo hio_linux_sys; o `kqueue` do macOS mantém seu próprio mecanismo de instalação e propagação.
- Memória compartilhada portável: `PosixShm` unifica o mapeamento `MAP_SHARED`, a validação de comprimento do objeto subjacente, a apropriação e liberação de descritores; o método de criação continua sendo fornecido por cada backend.
- Fundação de subprocesso: `encode_env_pair` / `build_envp` concluem a codificação do ambiente antes do fork ou `posix_spawn`; `proc_kill` entrega sinais padrão de forma unificada.
- Registro de hooks fracos: `AuxList` usa a `WeakHookList` do [hio_slab](https://docs.rs/hio_slab) para armazenar hooks de drenagem; a cada rodada, os hooks vivos são promovidos a `Rc` e entregues ao chamador; os callbacks executam após o fim do borrow, são reintrantáveis no loop, e hooks mortos são removidos na mesma drenagem.

## Portas de feature

| Nome da feature       | Ativa em conjunto | Capacidade adicionada                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Feature padrão vazia   | Nenhuma       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nenhuma       | `SockAddrBuf`, `sock_name`, opções inteiras de socket, configuração não-bloqueante, auxiliares de listen e `sock_fionread` explícito |
| `tcp`        | `net`    | `iov_dst` e `class_for_hint`                                              |
| `udp`        | `net`    | Opção de recebimento de classe de tráfego de datagramas                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nenhuma       | Auxiliares POSIX de open/sync/prealloc/fadvise/lock de intervalo/link                                |
| `signal`     | Nenhuma       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nenhuma       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nenhuma       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Nenhum módulo é compilado para alvos não-Unix; o crate ainda se compila normalmente, facilitando a verificação de slices em todo o workspace.

## Layout de arquivos

- `src/lib.rs`: organização de módulos e portas de feature.
- `src/err.rs`: captura de erros, retry por interrupção de sinal e construção de argumento inválido.
- `src/aux.rs`: registro de hooks de conclusão auxiliar `AuxList` (baseado em `hio_slab::WeakHookList`) e reuso da lista de wake-up.
- `src/guard.rs`: auxiliares de descritor bruto `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: endereços de socket, consulta de nome, opções inteiras e classificação de tamanho de TX/RX.
- `src/uds.rs`: endereços de socket de domínio Unix, open, bind e reuso de arquivos residuais.
- `src/fs.rs`: auxiliares de chamadas de sistema POSIX para arquivos e diretórios.
- `src/signal.rs`: mapeamento entre números de sinal POSIX e tipos de sinal, compartilhado por todos os backends e pelo hio_linux_sys.
- `src/shm.rs`: mapeamento `MAP_SHARED` e apropriação de descritores de memória compartilhada.
- `src/proc.rs`: codificação de ambiente de subprocesso e entrega de sinais.

## Uso e interface

O exemplo abaixo requer a feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codifica um endereço IPv4 e IPv6 de uma só vez; bind, connect e accept compartilham o mesmo buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Quando uma chamada de sistema é interrompida por sinal, faz-se retry; outros erros são retornados como estão.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rejeita descritores já fechados, evitando passar -1 ao kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Endereço de socket

`SockAddrBuf` acomoda simultaneamente endereços de tamanho fixo do Linux e o prefixo `sin_len` do Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` cobrem bind, connect, accept e consulta de nome.

### Retry de chamadas de sistema

`retry_eintr` reexecuta o closure quando `EINTR` é retornado; `retry_eintr_size` lida com chamadas de sistema que retornam `isize`; outros erros são retornados imediatamente como `IoError`; `interrupted` e `would_block` distinguem retry de readiness.

### Auxiliares de descritor

`check_raw_fd` rejeita descritores já fechados antes de passá-los ao kernel; `set_cloexec` define a flag close-on-exec no descritor.

### Registro de hooks fracos

`AuxList` registra hooks de drenagem como `Weak<dyn AuxDrain>`; `register` adiciona, `reclaim_idle` remove itens mortos conforme a capacidade, e `has_idle_capacity` permite ao loop de eventos decidir se é necessário drenar.
