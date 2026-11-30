[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend de Linux para el runtime hio, implementado directamente sobre la interfaz nativa `io_uring` del kernel. Proporciona al bucle de ejecución de núcleo único detección de topología, activación híbrida, ranuras de archivos fijos, TCP, TLS en el kernel, procesamiento por lotes de UDP con agregación de segmentos, sockets de dominio Unix y primitivas asíncronas de archivos.

Las solicitudes del kernel basadas en finalización conservan los búferes y el estado de los descriptores hasta que regresan, mientras que los hilos normales del sistema no pertenecen a ningún anillo. `hio_linux` fija las instancias de anillo, las ranuras en curso y los pools de búferes a un único núcleo de trabajo, y solo comparte entre hilos el manejador de activación `LinuxWake`; la activación recurre primero a un indicador atómico compartido de estado activo, y los núcleos de trabajo del mismo proceso pueden publicar directamente eventos de finalización mediante el anillo de mensajes.

## Características principales

- Interfaz del kernel sin encapsulación: los elementos de la cola de envíos, los elementos de la cola de finalizaciones y las cabeceras compartidas del anillo se mapean byte a byte según la ABI del kernel, se validan mediante aserciones de tamaño y desplazamiento en tiempo de compilación y no utilizan bibliotecas de encapsulación de terceros.
- Negociación progresiva de características: la inicialización del anillo retira los indicadores que producen `EINVAL` según la compatibilidad de la versión del kernel; tanto el sondeo de códigos de operación como el registro de descriptores del anillo se habilitan en la medida de lo posible y, si no están disponibles, recurren a una ruta genérica.
- Activación híbrida entre núcleos: `LinuxWake` contiene el indicador de estado activo, `eventfd` y el descriptor del anillo de destino; no se invoca ninguna llamada al sistema si el núcleo de destino no está inactivo, los envíos entre núcleos de trabajo priorizan la entrega sin descriptores mediante `IORING_OP_MSG_RING`, y los hilos normales recurren a `eventfd`.
- Cancelación asíncrona y recuperación de recursos huérfanos: si `OpFuture` se descarta mientras está en curso, transfiere la propiedad del búfer al contexto de la ranura y encola una cancelación asíncrona; cuando el kernel finalmente regresa, se libera el búfer, el bloque prestado del anillo de búferes o el descriptor recién recibido.
- Espera de envío único: la sondea de despertado y el envío encolado entran al kernel a través del mismo `submit_and_wait(1, ...)`, por lo que la ronda de espera ya no paga una llamada al sistema extra por el envío.
- Reutilización de buffers temporales: las aperturas de ruta corta y las dispersiones/agrupaciones pequeñas comparten el `ScratchPool` del driver; los buffers de ruta y las tablas `iovec` se reutilizan entre rondas y la recuperación en reposo se amortigua según el límite de retención.
- Búsqueda de ranura única: los eventos de completación emplean una sola llamada a `get_checked_mut` para validar la generación y obtener la ranura a la vez; las completaciones ya liberadas o expiradas se descartan directamente, sin consulta duplicada de la tabla。
- Destrucción síncrona: `LinuxFile` y `LinuxSock` comparten un único `Rc<OwnedFd>` de núcleo; las operaciones en vuelo mantienen cada una un clon; `Drop` libera de forma segura ante cancelación en el hilo llamador vía el `file_drop` / `sock_drop` por defecto, sin encolar tareas.
- Recuperación en reposo condicional: `has_dirty_reclaim` solo se establece en verdadero cuando el slab tiene páginas recuperables, hay un gancho de recuperación registrado o el buffer encolado supera el límite de retención, de modo que el bucle de espera puede bloquearse indefinidamente sin girar en vacío。
- Partición ortogonal de características: `net`, `tcp`, `udp`, `uds`, `fs` y `ktls` se compilan de forma independiente según su activación; los destinos que no sean Linux también compilan con normalidad y solo exportan `LinuxError`.

## Control de características

| Característica                      | Activa también                           | Nuevas capacidades                                                                                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Sin características predeterminadas | Ninguna                                  | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                                                       |
| `net`                               | Ninguna                                  | Tabla dispersa de ranuras de archivos fijos, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                                 |
| `tcp`                               | `net`                                    | Implementación de `TcpDriver`, recepción gestionada mediante anillos de búferes (incluida la reposición tras `ENOBUFS`) y mecanismo de reserva para escrituras de copia cero con `SEND_ZC` |
| `ktls`                              | Ninguna (requiere activar también `tcp`) | Instalación de claves `SOL_TLS` / `TCP_ULP` y `AsKtlsFd`                                                                                                                                   |
| `udp`                               | `net`                                    | Implementación de `UdpDriver`, envío y recepción por lotes de 64 paquetes, agregación de segmentos GSO/GRO y ruta rápida no bloqueante para ráfagas                                        |
| `uds`                               | `net`                                    | Implementación de `UdsDriver`, conexión, envío y recepción asíncronos mediante sockets `AF_UNIX` con ruta o abstractos                                                                     |
| `fs`                                | Ninguna                                  | `LinuxFile`, lectura y escritura posicionales de `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preasignación y gestión de directorios                                                       |

Cuando se activan tanto `fs` como `tcp`, `LinuxDriver` implementa además `SendFileDriver`, que utiliza un pool de tuberías para realizar transferencias de copia cero de archivos a sockets mediante `splice`.

## Estructura de archivos

- `src/lib.rs`: organización de módulos, control de características y exportaciones públicas desde la raíz del crate.
- `src/error.rs`: `LinuxError` y su conversión a `io::Error`.
- `src/topo.rs`: análisis de topología de `LinuxTopo` (respeta las cuotas de cgroup/cpuset) y `LinuxClock`.
- `src/uring/abi.rs`: estructuras del kernel, constantes, `op_code` y envoltorios de llamadas al sistema de `io_uring`.
- `src/uring/ring.rs`: mapeo de memoria del anillo y avance de los cursores de envío y finalización.
- `src/uring/mod.rs`: implementaciones del bucle de eventos de `LinuxPlatform` y `LinuxDriver`.
- `src/wake.rs`: implementación de `LinuxWake` mediante un indicador atómico de estado activo, `eventfd` y activación por anillo de mensajes.
- `src/cancel.rs`: máquina de estados de cancelación y recuperación de `UringOp` y `OpFuture`, y primitivas de tiempo de espera.
- `src/net.rs`: ranuras dispersas de archivos fijos, `LinuxSock`, `UnboundSock`, `LinuxBufPool` y `NetDriver`.
- `src/bufring.rs`: anillo de búferes `PbufRing` registrado en el kernel y reciclaje de ranuras.
- `src/tcp.rs`: `TcpDriver`, envío y recepción vectorizados y establecimiento de conexiones con `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: recepción gestionada, autorrecuperación ante `ENOBUFS` del anillo de búferes y envíos de copia cero con `SEND_ZC`.
- `src/ktls.rs`: estructura de claves `SOL_TLS` e `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codificación y decodificación de mensajes de control GSO/GRO y recurso automático a rutas alternativas en kernels sin compatibilidad.
- `src/uds.rs`: `UdsDriver` y recuperación de descriptores recibidos de conexiones huérfanas.
- `src/fs.rs`: `LinuxFile` y el conjunto completo de primitivas asíncronas de archivos, directorios y sincronización de `FsDriver`.
- `src/splice.rs`: gestión de pools de tuberías y `SendFileDriver`.
- `examples/wake_cancel.rs`: demostración de activación entre hilos, operaciones nulas asíncronas y devolución de búferes tras tiempos de espera.

## Uso e interfaces

El siguiente ejemplo completo y ejecutable corresponde a `examples/wake_cancel.rs`:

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

### Controlador básico y activación entre núcleos

- `LinuxPlatform` implementa `Platform` y, mediante `new_driver`, crea un `Rc<LinuxDriver>` vinculado al hilo actual y un `LinuxWake` que puede transferirse entre hilos.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) y ofrece `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, así como métodos de observación de estado (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementa `RemoteWake`; `wake` está destinado a los hilos normales, y `wake_from_core` prioriza la publicación directa en el anillo de mensajes cuando el hilo llamante posee el controlador.
- `op_code` expone las constantes de códigos de operación de `io_uring` que utilizan los sondeos internos.

### Detección de topología y reloj

- `LinuxTopo` implementa `Topology`, lee las CPU del sistema, los nodos NUMA, los grupos de hyperthreading y las restricciones de cpuset/cgroup, y proporciona vinculación de afinidad con núcleos.
- `LinuxClock` implementa `Clock`; `mono_now_ns` devuelve una marca de tiempo monótona en nanosegundos.
- `platform::IS_NATIVE` indica si la compilación actual tiene como destino la plataforma Linux.

### Sockets genéricos y tabla de archivos fijos

Requiere activar la característica `net`.

- `UnboundSock` encapsula el descriptor de socket subyacente que aún no está vinculado a un anillo `io_uring` concreto (implementa `AsRawFd` y `AsFd`; `domain` / `sock_type` permiten consultar la familia de protocolos y el tipo), y puede migrarse al núcleo de destino mediante `sock_adopt`.
- `LinuxSock` incorpora un índice opcional de ranura de archivo fijo (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); al destruirse el objeto propietario, se anula automáticamente el registro de la ranura y se cierra el descriptor.
- `LinuxBufPool` y `LinuxManagedBuf` proporcionan búferes de recepción gestionados mediante arenas de páginas; admiten el registro de anillos de búferes en el kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` por defecto) y ofrece interfaces de observación y sondeo de la tabla de archivos fija (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Al activar el rasgo `fs` se exporta `LinuxFile` (`raw_fd` y `AsRawFd`); `LinuxDriver` implementa `FsDriver` y ofrece el sondeo de `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` y `SyncMode::Barrier` pasan por `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.
- Cuando se activan tanto `fs` como `tcp`, `LinuxDriver` implementa `SendFileDriver::send_file_raw`, almacena en caché pares de tuberías por núcleo y transfiere de forma asíncrona intervalos de archivos a sockets de flujo mediante `splice`.

### Compilación cruzada para plataformas que no son Linux

En destinos que no sean Linux, no se exportan los tipos de controlador, red ni archivos; solo se conservan `LinuxError` y `From<LinuxError> for io::Error`, lo que garantiza que el workspace superior pueda realizar compilaciones y comprobaciones multiplataforma en entornos como macOS y Windows.
