# hio_posix

Base POSIX común del runtime hio, que alberga las capacidades Unix genéricas compartidas entre los backends de Linux y macOS: reintento de llamadas al sistema, direcciones y opciones de socket, sockets de dominio Unix, llamadas al sistema de archivos y mapeo de señales. La detección de topología, el motor de señales, el escaneo de directorios por lotes, la derivación de procesos y la supervisión de archivos exclusivos de Linux los proporciona [hio_linux_sys](https://docs.rs/hio_linux_sys); las partes portables del mapeo de memoria compartida y la codificación del entorno de subprocesos se mantienen aquí; el pool de archivos bloqueantes y el contrato de archivos genérico lo proporciona [hio_fsblock](https://docs.rs/hio_fsblock).

Los bucles de preparación de los dos backends de sistema son distintos, pero las llamadas al sistema subyacentes son prácticamente idénticas. Al concentrar este código en un único lugar, cada backend solo mantiene su mecanismo de finalización y las diferencias de adaptación al kernel se expresan de forma centralizada mediante ramas `cfg`.

## Características principales

- Codificación única de direcciones de socket: `SockAddrBuf` soporta simultáneamente las direcciones de longitud fija de Linux y el prefijo `sin_len` de Darwin; es compartido por bind, connect, accept y consultas de nombre.
- Elimina tres copias de sockets de dominio Unix: `SockAddrUn`, `bind_fd` y `reclaim_stale` tratan de forma unificada rutas de archivo, namespaces abstractos de Linux y la detección de sockets residuales.
- Mapeo de señales unificado: la conversión entre números de señal POSIX y `SignalKind` se mantiene en una sola copia. El procesador `sigaction` de Linux, los slots de descriptor de despierto y el registro a nivel de proceso los soporta hio_linux_sys; `kqueue` de macOS conserva su propio mecanismo de instalación y propagación.
- Memoria compartida portable: `PosixShm` unifica el mapeo `MAP_SHARED`, la validación de longitud del objeto subyacente, la adopción y liberación de descriptores; el método de creación sigue siendo proporcionado por cada backend.
- Base de subprocesos: `encode_env_pair` / `build_envp` completan la codificación del entorno antes de fork o `posix_spawn`; `proc_kill` envía de forma unificada señales estándar.
- Registro de ganchos débiles: `AuxList` utiliza `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) para almacenar ganchos de vaciado; cada ronda actualiza los ganchos vivos a `Rc` y los entrega al llamador; las callbacks se ejecutan tras la finalización del préstamo, son reentrables en el bucle y los ganchos muertos se recortan en el mismo vaciado.

## Control por características

| Nombre de característica | Activa además | Nueva capacidad                                                             |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Característica vacía por defecto | Ninguna | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Ninguna | `SockAddrBuf`, `sock_name`, opciones numéricas de socket, configuración no bloqueante, auxiliares de escucha y `sock_fionread` explícito |
| `tcp`        | `net`    | `iov_dst` y `class_for_hint`                                              |
| `udp`        | `net`    | Opción de recepción de clase de tráfico de datagramas                       |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Ninguna | Auxiliares POSIX de apertura/sincronización/preasignación/asignación/bloqueo por rango/enlaces |
| `signal`     | Ninguna | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Ninguna | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Ninguna | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Los destinos no Unix no compilan ningún módulo; el crate sigue compilando correctamente, lo que facilita las verificaciones por fragmentos en todo el workspace.

## Distribución de archivos

- `src/lib.rs`: Organización de módulos y control por características.
- `src/err.rs`: Captura de errores, reintento tras interrupción por señal y construcción de parámetros inválidos.
- `src/aux.rs`: Registro de ganchos de finalización auxiliar `AuxList` (basado en `hio_slab::WeakHookList`) y recuperación de la lista de despiertos.
- `src/guard.rs`: Auxiliares de descriptores en bruto `check_raw_fd` y `set_cloexec`.
- `src/net.rs`: Direcciones de socket, consultas de nombre, opciones numéricas y clasificación de tamaños de envío y recepción.
- `src/uds.rs`: Direcciones de sockets de dominio Unix, apertura, bind y recuperación de archivos residuales.
- `src/fs.rs`: Auxiliares de llamadas al sistema POSIX para archivos y directorios.
- `src/signal.rs`: Mapeo entre números de señal POSIX y tipos de señal, compartido por todos los backends y hio_linux_sys.
- `src/shm.rs`: Mapeo `MAP_SHARED` y adopción de descriptores de memoria compartida.
- `src/proc.rs`: Codificación del entorno de subprocesos y envío de señales.

## Uso e interfaces

El siguiente ejemplo requiere activar la característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificación única de direcciones IPv4 e IPv6; bind, connect y accept comparten el mismo búfer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Reintento cuando una llamada al sistema se interrumpe por señal; otros errores se devuelven como están.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rechaza descriptores ya cerrados para evitar pasar -1 al kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Direcciones de socket

`SockAddrBuf` aloja simultáneamente las direcciones de longitud fija de Linux y el prefijo `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` y `to_addr` cubren bind, connect, accept y consultas de nombre.

### Reintento de llamadas al sistema

`retry_eintr` vuelve a ejecutar el closure cuando se devuelve `EINTR`; `retry_eintr_size` gestiona llamadas al sistema que devuelven `isize`; los demás errores se devuelven inmediatamente como `IoError`; `interrupted` y `would_block` se utilizan para distinguir entre reintento y preparación.

### Auxiliares de descriptores

`check_raw_fd` rechaza descriptores ya cerrados antes de pasarlos al kernel; `set_cloexec` marca el descriptor como cierre automático al ejecutar.

### Registro de ganchos débiles

`AuxList` registra ganchos de vaciado mediante `Weak<dyn AuxDrain>`; `register` los agrega, `reclaim_idle` recorta los elementos muertos según la capacidad y `has_idle_capacity` permite al bucle de eventos determinar si es necesario un vaciado.
