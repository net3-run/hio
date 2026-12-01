# hio_linux

Backend de Linux para el runtime hio, que proporciona simultáneamente el bucle de eventos de tipo completación de `io_uring` y el bucle de eventos de tipo listo de `epoll`, ofreciendo al bucle de ejecución de un solo núcleo detección de topología, despertar entre hilos, slots de archivo fijos, TCP, TLS del kernel, procesamiento por lotes y agregación de segmentos UDP, sockets de dominio Unix y primitivas de archivo asíncronas.

Un artefacto de publicación selecciona automáticamente el backend según el entorno de ejecución: núcleos nuevos usan `io_uring`, mientras que núcleos antiguos o contenedores restringidos caen a `epoll`. Ambos bucles comparten el mismo conjunto de tipos públicos; `LinuxDriver` y cada handle son enumeraciones de backend en tiempo de compilación, por lo que la capa de protocolo no necesita conocer la implementación real.

Las solicitudes de completación del kernel retienen los buffers y el estado descriptivo hasta que se completan; los hilos de sistema comunes no pertenecen a ningún anillo. `hio_linux` fija la instancia del anillo, los slots en tránsito y el pool de buffers en un solo núcleo de trabajo, compartiendo entre hilos únicamente el handle de despertar `LinuxWake`; el despertar prioriza la bandera atómica compartida de estado despierto, y los núcleos de trabajo del mismo proceso pueden entregar eventos de completación directamente a través del anillo de mensajes.

## Características principales

- Adaptación automática de doble backend: `LinuxBackend` distingue entre automático, `io_uring` forzado y `epoll` forzado; el modo automático almacena la conclusión de la detección en una caché de tres estados a nivel de proceso (desconocido, disponible, no disponible). Si es desconocido, primero se consulta `io_uring_disabled` y luego se crea el anillo en la práctica: éxito marca como disponible, rechazo por capacidad marca como no disponible; si es disponible, se crea el anillo directamente, si se deshabilita en tiempo de ejecución se marca como no disponible; si no es disponible, se usa `epoll` directamente. La escasez temporal de recursos solo genera un fallo, sin modificar la caché.
- Fallo implica caída inmediata: cuando `io_uring_setup` devuelve `ENOSYS`, `EPERM`, `EACCES` o `EINVAL`, se registra como permanentemente no disponible y se conmuta a `epoll`; los sistemas con `io_uring_disabled=2` no se exploran. Errores distintos a la escasez temporal se propagan tal cual sin caché.
- Los handles reportan errores de inmediato al cruzar backends: entregar un socket o archivo del bucle `epoll` al driver `io_uring` produce `InvalidInput`, sin tocar descriptores que no pertenecen a ese bucle.
- Interfaz del kernel sin encapsulación: los elementos de la cola de envíos, los elementos de la cola de finalizaciones y las cabeceras compartidas del anillo se mapean byte a byte según la ABI del kernel, se validan mediante aserciones de tamaño y desplazamiento en tiempo de compilación y no utilizan bibliotecas de encapsulación de terceros.
- Negociación progresiva de características: la inicialización del anillo retira los indicadores que producen `EINVAL` según la compatibilidad de la versión del kernel; tanto el sondeo de códigos de operación como el registro de descriptores del anillo se habilitan en la medida de lo posible y, si no están disponibles, recurren a una ruta genérica.
- Activación híbrida entre núcleos: `LinuxWake` contiene el indicador de estado activo, `eventfd` y el descriptor del anillo de destino; no se invoca ninguna llamada al sistema si el núcleo de destino no está inactivo, los envíos entre núcleos de trabajo priorizan la entrega sin descriptores mediante `IORING_OP_MSG_RING`, y los hilos normales recurren a `eventfd`.
- Cancelación asíncrona y recuperación de recursos huérfanos: si `OpFuture` se descarta mientras está en curso, transfiere la propiedad del búfer al contexto de la ranura y encola una cancelación asíncrona; cuando el kernel finalmente regresa, se libera el búfer, el bloque prestado del anillo de búferes o el descriptor recién recibido.
- Espera de envío único: la sondea de despertado y el envío encolado entran al kernel a través del mismo `submit_and_wait(1, ...)`, por lo que la ronda de espera ya no paga una llamada al sistema extra por el envío.
- Reutilización de buffers temporales: las aperturas de ruta corta y las dispersiones/agrupaciones pequeñas comparten el `ScratchPool` del driver; los buffers de ruta y las tablas `iovec` se reutilizan entre rondas y la recuperación en reposo se amortigua según el límite de retención.
- Búsqueda de ranura única: los eventos de completación emplean una sola llamada a `get_checked_mut` para validar la generación y obtener la ranura a la vez; las completaciones ya liberadas o expiradas se descartan directamente, sin consulta duplicada de la tabla。
- Destrucción síncrona: `LinuxFile` y `LinuxSock` comparten un único `Rc<OwnedFd>` de núcleo; las operaciones en vuelo mantienen cada una un clon; `Drop` libera de forma segura ante cancelación en el hilo llamador vía el `file_drop` / `sock_drop` por defecto, sin encolar tareas.
- Recuperación en reposo condicional: `has_dirty_reclaim` solo se establece en verdadero cuando el slab tiene páginas recuperables, hay un gancho de recuperación registrado o el buffer encolado supera el límite de retención, de modo que el bucle de espera puede bloquearse indefinidamente sin girar en vacío。
- Cortes de características ortogonales: `uring`, `poll` y `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` se controlan de forma independiente en la compilación; los objetivos no Linux se compilan como librería vacía, garantizando que el espacio de trabajo de nivel superior pueda completar la verificación entre plataformas.
- Detección de hardware y entorno: el módulo `tune` lee `topology/core_type` y `cpu_capacity` para distinguir núcleos Perf/Eff (si el archivo no existe o el valor es desconocido, todos se tratan como Perf), sigue la cadena de ancestros de `cpu.max` de cgroup v2 del proceso actual (o `cpu.cfs_quota_us` bajo el montaje v1 `cpu,cpuacct`) para determinar la cuota de CPU, y deduce el modo de bajo consumo a partir del nivel de plataforma ACPI o del estado de la batería; `profile_env` ensambla el resultado en `ProfileEnv`. `probe_eff_cpu_li` proporciona la lista de núcleos de alta eficiencia en la misma exploración, `confine_eff_cpu` restringe los workers bloqueantes a ese conjunto, `bind_local_numa` configura `MPOL_PREFERRED` para el nodo NUMA del primer núcleo permitido, y los llamadores que ya poseen la topología usan en su lugar `bind_local_numa_node` para especificar el nodo directamente; si el kernel no lo soporta, no hay permisos suficientes o el nodo está fuera de rango, se devuelve `false` sin generar un fallo.
- Primitivas de Linux compartidas: topología, reloj, motor de señales, escaneo de directorios por lotes, derivación de procesos, memoria compartida, vigilancia de archivos y TLS del kernel se implementan centralmente en [hio_linux_sys](https://docs.rs/hio_linux_sys); este crate solo realiza la fijación de contratos y reexportación.

## Control de características

| Nombre de característica   | Activa de forma asociada              | Nueva capacidad                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Características predeterminadas | `uring`, `poll`       | Doble backend seleccionable                                                                                   |
| `uring`  | Ninguna                    | Bucle de completación de `io_uring`, opcodes de anillo crudos `op_code`                                                  |
| `poll`   | `hio_epoll`           | Bucle de listo de `epoll`                                                                             |
| `net`    | Ninguna                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` compartidos por ambos backends; tabla de slots de archivo fijo de `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; en `io_uring`, recepción gestionada por anillo de buffers (con reabastecimiento por `ENOBUFS`) y `SEND_ZC`; en `epoll`, envío y recepción con control de listo   |
| `ktls`   | Ninguna                    | Instalación de claves `SOL_TLS` / `TCP_ULP`; si `tcp` está activo simultáneamente, `LinuxSock` implementa `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, envío y recepción por lotes de 64 paquetes y ruta rápida de ráfagas no bloqueantes; en `io_uring`, además, agregación de segmentos GSO/GRO                   |
| `uds`    | `net`                 | Implementación de `UdsDriver`, conexión y comunicación asíncronas mediante rutas de `AF_UNIX` y sockets abstractos                                       |
| `fs`     | Ninguna                    | `LinuxFile`, lectura y escritura posicionada de `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preasignación y gestión de directorios            |
| `signal` | Ninguna                    | `SignalDriver`, `LinuxSignal`; ambos backends comparten el manejador de `sigaction` y el slot de descriptor de despertar                   |
| `shm`    | Ninguna                    | `ShmDriver` y `LinuxShm`                                                                      |
| `proc`   | Ninguna                    | `ProcSpawnDriver`, `proc_spawn` y `proc_kill`                                                  |
| `tty`    | Ninguna                    | `TtyDriver` y `LinuxRawGuard`                                                                 |
| `watch`  | Ninguna                    | `WatchDriver`, vigilancia de directorios, espera de terminación de procesos y espera de descriptores crudos                                           |

Se requiere al menos `uring` o `poll`, de lo contrario la compilación para objetivos Linux fallará. Si `fs` y `tcp` están activados simultáneamente, `LinuxDriver` implementa adicionalmente `SendFileDriver`: `io_uring` usa `splice` sobre un pool de tuberías, `epoll` usa `sendfile`.

## Estructura de archivos

Este crate solo conserva la selección de backend y la capa de handles portátiles; las implementaciones de ambos bucles de eventos residen en sus respectivos crates de backend.

- `src/lib.rs`: organización de módulos, control de características y exportaciones públicas desde la raíz del crate.
- `src/tune.rs`: tipos de núcleo P/E y lista de núcleos de alta eficiencia, cuota de CPU de cgroup, estado de bajo consumo y detección de enlazado NUMA local.
- `src/select/mod.rs`: selección de `LinuxBackend`, detección de una sola vez, y reenvío de contratos para `LinuxDriver` / `LinuxWake` / `LinuxPlatform` y las enumeraciones de cada handle.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` compartidos por ambos backends, y la instalación de `AsKtlsFd` de `LinuxSock` por clave.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: reenvían los contratos de cada driver al backend actual, ya sea `io_uring` o `epoll`.
- La topología, el reloj, el motor de señales, el escaneo de directorios por lotes, la derivación de procesos, la memoria compartida, la vigilancia de archivos y el TLS del kernel se implementan en hio_linux_sys; la raíz del crate solo reexporta `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` y la interfaz de kTLS.
- La implementación de completación de `io_uring` (ABI del kernel, anillo, cancelación, despertar, sockets, anillo de buffers y primitivas de archivo) reside en [hio_uring](https://docs.rs/hio_uring).
- La implementación de listo de `epoll` reside en [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demostración de activación entre hilos, operaciones nulas asíncronas y devolución de búferes tras tiempos de espera.

## Uso e interfaces

El siguiente ejemplo completo y ejecutable corresponde a `examples/wake_cancel.rs`:

```rust
//! Despertar mixto, operación nula asíncrona y devolución de buffer con caducidad sobre un único bucle de eventos de Linux.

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

  /// Demostración de ejecución.
  pub fn run() -> io::Result<()> {
    // La operación nula cruda y los slots de caducidad solo existen en el backend de completación.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Los hilos de sistema comunes no poseen un anillo, por lo que solo pueden incrementar el contador de eventos.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // La operación nula asíncrona se completa a través del mismo bucle.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // La caducidad mantiene el buffer vivo y lo devuelve tal cual al vencer.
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

### Selección de backend

- `LinuxBackend::Auto` realiza una detección automática por defecto: primero la variable de entorno `HIO_LINUX_BACKEND`, luego la lectura de `/proc/sys/kernel/io_uring_disabled`, y finalmente una verificación con `io_uring_setup` real; el anillo creado con éxito se usa directamente sin crear un anillo de detección adicional.
- `HIO_LINUX_BACKEND` acepta `auto`, `uring`, `io_uring`, `epoll` y `poll`; cualquier otro valor devuelve `InvalidInput`.
- `LinuxDriver::with_backend` puede forzar explícitamente un backend; solicitar un backend que no se compiló devuelve `Unsupported`.
- `LinuxDriver::backend` devuelve `IoUring` o `Epoll` según el que se use realmente.
- `LinuxPlatform::new_driver` es equivalente a `LinuxDriver::new` y usa el modo automático.

### Controlador básico y activación entre núcleos

- `LinuxPlatform` implementa `Platform` y, mediante `new_driver`, crea un `Rc<LinuxDriver>` vinculado al hilo actual y un `LinuxWake` que puede transferirse entre hilos.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) y proporciona `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` así como métodos de observación de estado (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). El backend `epoll` no tiene slots crudos de anillo; estos métodos de observación devuelven cero o `false`, y los métodos de envío devuelven `Unsupported`.
- `LinuxWake` implementa `RemoteWake`; `wake` está disponible para hilos comunes, y `wake_from_core` prioriza la entrega directa por el anillo de mensajes cuando el hilo llamador posee el driver y ambos extremos son `io_uring`, de lo contrario cae a `eventfd`.
- `op_code` expone las constantes de códigos de operación de `io_uring` que utilizan los sondeos internos.

### Detección de topología y reloj

- `LinuxTopo` implementa `Topology`, lee las CPU del sistema, los nodos NUMA, los grupos de hyperthreading y las restricciones de cpuset/cgroup, y proporciona vinculación de afinidad con núcleos.
- `LinuxClock` implementa `Clock`; `mono_now_ns` devuelve una marca de tiempo monótona en nanosegundos.
- `platform::IS_NATIVE` indica si la compilación actual tiene como destino la plataforma Linux.

### Sockets genéricos y tabla de archivos fijos

Requiere activar la característica `net`.

- `UnboundSock` encapsula el descriptor de socket subyacente que aún no está vinculado a un bucle de eventos concreto (implementa `AsRawFd` y `AsFd`; `domain` / `sock_type` muestran la familia de protocolo y el tipo), y puede migrarse al núcleo destino mediante `sock_adopt`.
- `LinuxSock` se compone de variantes de `io_uring` o `epoll`, y proporciona `raw_fd`, `domain`, `sock_type` y `detach_fd`; la variante de `io_uring` además tiene el índice de slot de archivo fijo `fixed_idx`, que al destruirse la propiedad desregistra automáticamente el slot y cierra el descriptor.
- `LinuxBufPool` y `LinuxManagedBuf` proporcionan buffers de recepción gestionados por arena de páginas, con observación de `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; la variante de `io_uring` incluye además `pbuf_active`, `enobuf_cnt` y `alloc` directo, mientras que la variante de `epoll` alquila bajo demanda mediante la pista de bytes del kernel.
- Ambos backends de `LinuxDriver` implementan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` por defecto); la observación de la tabla de archivos fijos (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) devuelve cero bajo `epoll`.

### Transporte TCP y cifrado en el kernel

- Tras activar la característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que abarca `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (admite el establecimiento de conexiones con TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- Cuando se activan tanto `tcp` como `ktls`, se exportan `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, las constantes `TLS_CIPHER_*` y las estructuras de la familia `TlsCryptoInfo`; `LinuxSock` proporciona una implementación de `AsKtlsFd` que permite inyectar en el kernel las claves de transmisión y recepción.

### Procesamiento por lotes de UDP y agregación de segmentos

Requiere activar la característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, que incluye configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío y recepción asíncronos de datagramas individuales y por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), y rutas rápidas no bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límite por lote es de 64 datagramas; la carga útil máxima por paquete GSO se ajusta según la familia de protocolos a 65507 bytes para IPv4 y 65487 bytes para IPv6 nativo (`gso_max_seg` devuelve 1 si falla el sondeo o después de una degradación); si el kernel no admite `UDP_SEGMENT` o informa de un error por superar el límite, los paquetes se dividen automáticamente o se cambia a la ruta de `sendmmsg` para el envío.

### Sockets de dominio Unix

Requiere activar la característica `uds`.

- `LinuxDriver` implementa `UdsDriver` y proporciona `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`, con compatibilidad para sockets con ruta y sockets del espacio de nombres abstracto.

### Operaciones de archivos y envío de copia cero

- Al activar la característica `fs` se exporta `LinuxFile` (`raw_fd` e `AsRawFd`), y `LinuxDriver` implementa `FsDriver`: `Cap::direct_io` es verdadero, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (bajo `io_uring`, `SyncMode::Data` y `SyncMode::Barrier` usan `IORING_FSYNC_DATASYNC`; bajo `epoll`, los equivalentes a `fdatasync`; `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.
- Si `fs` y `tcp` están activados simultáneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` cachea tuberías en pares dentro del núcleo y transfiere de forma asíncrona intervalos de archivo a sockets de flujo mediante `splice`; `epoll` usa en su lugar `sendfile(2)` para completar el mismo envío sin copias.
- `io_uring` soporta buffers fijos: `register_buf_li` registra `IORING_REGISTER_BUFFERS` con una lista de `IoSliceRaw`; `file_read_fixed_at` y `file_write_fixed_at` usan `READ_FIXED` / `WRITE_FIXED` por índice de slot, ahorrando el sobrecoste de fijación de páginas en cada transferencia; `unregister_buf_li` desregistra, y al destruir el driver también se desregistra automáticamente antes de cerrar el anillo.
- `register_buf_li` es un método `unsafe`: durante el registro, la dirección y longitud del buffer deben mantenerse válidas; no pueden liberarse ni reasignarse. El backend `epoll` no tiene tabla de buffers fijos; el registro devuelve `Unsupported` y la desregización es una operación nula.

### Compilación cruzada para plataformas que no son Linux

En objetivos no Linux no se exportan drivers, tipos de red ni tipos de archivo; el cuerpo del crate es vacío, lo que garantiza que el espacio de trabajo de nivel superior pueda completar la compilación y verificación entre plataformas en entornos como macOS, Windows, etc.
