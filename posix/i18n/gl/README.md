# hio_posix

A base POSIX común do tempo de execución de hio, que recolle as capacidades Unix xerais compartidas polos backends de Linux e macOS: reintento de chamadas ao sistema, enderezos e opcións de socket, sockets de dominio Unix, chamadas de sistema de ficheiros e mapeo de sinais. A detección de topoloxía exclusiva de Linux, o motor de sinais, a exploración por lotes de directorios, a derivación de procesos e a supervisión de ficheiros son proporcionados por [hio_linux_sys](https://docs.rs/hio_linux_sys); a parte portable do mapeo de memoria compartida e da codificación do entorno dos subprocesos quédase aquí; a piscina de ficheiros bloqueantes e o contrato xeral de ficheiros son proporcionados por [hio_fsblock](https://docs.rs/hio_fsblock).

Os ciclos de preparación dos dous backends de sistema son distintos, pero as chamadas ao sistema subxacentes son case idénticas. Ao concentrar este código nun só lugar, cada backend só manteñ a súa propia mecánica de finalización, e as diferenzas de adaptación ao kernel expresanse de forma centralizada mediante ramas `cfg`.

## Características principais

- Codificación dunha vez dos enderezos de socket: `SockAddrBuf` soporta tanto os enderezos de lonxitude fixa de Linux como o prefío `sin_len` de Darwin; bind, connect, accept e consulta de nomes compártense.
- Eliminación de tres copias de sockets de dominio Unix: `SockAddrUn`, `bind_fd` e `reclaim_stale` manexan de forma unificada as rutas de ficheiros, o espazo de nomes abstracto de Linux e a detección de sockets residuais.
- Mapeo de sinais unificado: a conversión entre números de sinais POSIX e `SignalKind` mantense só nunha copia. Os manexadores `sigaction` de Linux, os slots de descritores de activación e o rexistro a nivel de proceso son sustentados por hio_linux_sys; `kqueue` de macOS conserva o seu propio mecanismo de instalación e transmisión.
- Memoria compartida portable: `PosixShm` unifica o mapeo `MAP_SHARED`, a validación da lonxitude do obxecto subxacente, a recoillida e liberación de descritores; o método de creación segue a ser proporcionado por cada backend.
- Base de subprocesos: `encode_env_pair` / `build_envp` completan a codificación do entorno antes de `fork` ou `posix_spawn`; `proc_kill` envía de forma unificada sinais estándar.
- Rexistro de ganchos débiles: `AuxList` usa `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) para gardar ganchos de drenado; cada rolda, os ganchos vivos promóvense a `Rc` e entréganse ao chamador; os callbacks execután despois de rematar o prestatario, son reentrables no ciclo, e os ganchos mortos elimínanse no mesmo drenado.

## Control por características

| Nome da característica       | Activación asociada | Capacidade engadida                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Característica baleira por defecto   | Ninguna       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Ninguna       | `SockAddrBuf`, `sock_name`, opcións numéricas de socket, configuración non bloqueante, axuda de escucha e `sock_fionread` explícito |
| `tcp`        | `net`    | `iov_dst` e `class_for_hint`                                              |
| `udp`        | `net`    | Opcións de recepción de clase de tráfico de datagramas                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Ninguna       | Auxiliares POSIX de apertura/sincronización/preasignación/suxestión/bloqueo de intervalo/enlazado                                |
| `signal`     | Ninguna       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Ninguna       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Ninguna       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Nos obxetivos non Unix non se compila ningún módulo; a crate segue a construírse correctamente, o que facilita a comprobación por fatiamento de todo o espazo de traballo.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos e control por características.
- `src/err.rs`: captura de erros, reintento por interrupción de sinais e construción de parámetros non válidos.
- `src/aux.rs`: rexistro de ganchos auxiliares de finalización `AuxList` (subxacente é `hio_slab::WeakHookList`) e recoillida da lista de activación.
- `src/guard.rs`: auxiliares de descritores crús `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: enderezos de socket, consulta de nomes, opcións numéricas e clasificación de tamaños de envío e recepción.
- `src/uds.rs`: enderezos de sockets de dominio Unix, apertura, vinculación e recoillida de ficheiros residuais.
- `src/fs.rs`: auxiliares de chamadas ao sistema de ficheiros e directorios POSIX.
- `src/signal.rs`: mapeo entre números de sinais POSIX e tipos de sinais, compartido por todos os backends e hio_linux_sys.
- `src/shm.rs`: mapeo `MAP_SHARED` e recoillida de descritores de memoria compartida.
- `src/proc.rs`: codificación do entorno dos subprocesos e envío de sinais.

## Uso e interface

Os seguintes exemplos requiren activar a característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificación dunha vez dos enderezos IPv4 e IPv6; bind, connect e accept comparten o mesmo búfer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // As chamadas ao sistema interrompidas por sinais repítense; outros erros devólvesen tal cal.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rechéitanse os descritores pechados para evitar pasar -1 ao kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Enderezo de socket

`SockAddrBuf` acolle tanto os enderezos de lonxitude fixa de Linux como o prefío `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` cubren bind, connect, accept e consulta de nomes.

### Reintento de chamadas ao sistema

`retry_eintr` reprime o closure cando se devolve `EINTR`; `retry_eintr_size` manexa as chamadas ao sistema que devolven `isize`; outros erros devólvense de inmediato como `IoError`; `interrupted` e `would_block` serven para distinguir entre reintento e estado de preparación.

### Auxiliares de descritores

`check_raw_fd` recha os descritores pechados antes de pasaolos ao kernel; `set_cloexec` marca o descriptor para que se libere ao pecharse.

### Rexistro de ganchos débiles

`AuxList` rexistra ganchos de drenado mediante `Weak<dyn AuxDrain>`; `register` engade, `reclaim_idle` poda os elementos mortos segundo a capacidade dispoñible, e `has_idle_capacity` permite ao ciclo de eventos determinar se é necesario drenar.
