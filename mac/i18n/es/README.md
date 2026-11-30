[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

El backend de macOS para el runtime de hio, implementado directamente sobre la interfaz `kevent64` de `kqueue`, proporciona al bucle de ejecución de un solo núcleo la gestión de topología y calidad de servicio, la activación entre hilos, la caché de listo de sockets, TCP, UDP, sockets de dominio Unix y un pool de archivos con arranque bajo demanda.

macOS no dispone de `eventfd`, ni permite el envío asíncrono sobre sockets. `hio_mac` usa un descriptor `kqueue` para albergar el bucle; el envío, la cosecha y la activación convergen en una única ruta. Los archivos regulares no pueden gestionarse con `kqueue`; se delegan a los hilos del pool de archivos, activados bajo demanda.

## Características principales

- Bucle de eventos de descriptor único: el envío, la cosecha y el despertar comparten un único `kqueue`; los cambios se envían al kernel en lotes de 128 y se lee el acuse `EV_ERROR`, y el tamaño máximo de lote de eventos es también 128.
- Listo por flanco: en la primera adopción se almacenan temporalmente `EVFILT_READ` y `EVFILT_WRITE` (`EV_CLEAR`) y se registran en lote con el siguiente `submit_wait`; en régimen estable, el envío y la recepción ya no generan nuevos registros. Cada socket se enlaza directamente a la caché de un solo núcleo `Rc<SockReady>`; la ruta crítica es sin bloqueo.
- Despertar entre hilos: `MacWake` mantiene una bandera compartida de vigilia y un `EVFILT_USER` registrado; mientras el bucle objetivo está en ejecución solo se modifica la bandera, y solo cuando el objetivo está dormido o a punto de dormir se entra en el kernel con `NOTE_TRIGGER`.
- Colocación por calidad de servicio: `MacTopo` resuelve núcleos de rendimiento y de eficiencia a partir de `hw.perflevel*`; al colocar se establece la clase de calidad de servicio de `pthread` y se adjunta una pista de afinidad de caché Mach.
- Pool de disco opcional: `FsPool` se inicia en la primera operación de archivo; los hilos de trabajo residen en núcleos de rendimiento con `QOS_CLASS_USER_INITIATED`, evitando el coste de latencia de activación interclúster ante picos síncronos. El núcleo y los hilos de trabajo se comunican mediante dos anillos SPSC alineados a 128 bytes; los slots del anillo se limitan a una línea de caché (`FsOp` ≤ 48 bytes, `SubJob` y `DoneJob` ≤ 64 bytes). Las cajas `OpenPath` e `IovSet` inactivas se devuelven al pool para su reutilización.
- Destrucción síncrona: `Drop` en `MacFile` y `MacSock` libera directamente los descriptors y los registros de listo mediante `file_drop` / `sock_drop` por defecto en el hilo que invoca, sin asignar tareas ni depender de que el bucle esté en ejecución.
- Cortes de características ortogonales: `net`, `tcp`, `udp`, `uds` y `fs` están controlados de forma independiente; las primitivas correspondientes se introducen bajo demanda.

## Control de características

| Nombre de característica     | Activación asociada | Nuevas capacidades                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Característica vacía por defecto | Ninguna       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | Ninguna       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、tabla de sockets listos                                |
| `tcp`      | `net`    | implementación de `TcpDriver`, establecimiento de conexión con `connectx`, envío y recepción vectorial, recepción de paquetes gestionada según la indicación de `kevent64_s::data`                    |
| `udp`      | `net`    | implementación de `UdpDriver`, envío y recepción por lotes de 64 paquetes, envío y recepción ECN, verificación del destino del socket de conexión                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（transferencia atómica de múltiples manejadores `SCM_RIGHTS`）                                    |
| `fs`       | Ninguna       | `MacFile`、`FsOp`、`FsPool`、conjunto completo de archivos asíncronos y `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | Ninguna       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/tubería）y `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Ninguna       | `ShmDriver` y `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Ninguna       | `ProcSpawnDriver`（herencia de lista blanca `posix_spawnp`、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Ninguna       | `TtyDriver` y `MacRawGuard`                                                                         |
| `signal`   | Ninguna       | `SignalDriver` y `MacSignal`（`EVFILT_SIGNAL`）                                                     |

Cuando `fs` y `tcp` están activos simultáneamente, `MacDriver` implementa además `SendFileDriver`, que traslada intervalos de archivo al socket mediante `sendfile` de Darwin.

## Distribución de archivos

- `src/lib.rs`: organización de módulos, control de características y exportaciones públicas en la raíz del crate.
- `src/error.rs`: `MacError` y su conversión a `io::Error`.
- `src/topo.rs`: resolución de topología y colocación por calidad de servicio de `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bandera compartida de vigilia e implementación del despertar vía `EVFILT_USER` en `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` y bucle de eventos `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codificación de direcciones de socket y espera de disponibilidad.
- `src/tcp.rs`: `TcpDriver`, conexión vía `connectx`, envío y recepción vectoriales, recepción administrada y `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, procesamiento por lotes de `recvmsg_x`/`sendmsg_x` y respaldo datagrama a datagrama.
- `src/uds.rs`: `UdsDriver`, codificación de direcciones de dominio Unix y recuperación de rutas obsoletas.
- `src/fs_pool.rs`: `FsPool`, anillos de un solo productor y un solo consumidor, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` y `SendFileDriver`.
- `examples/wake_cancel.rs`: demostración de despertar entre hilos, vaciado auxiliar, envío en espera y recuperación de ociosos.

## Uso e interfaces

El siguiente ejemplo completo y ejecutable corresponde a `examples/wake_cancel.rs`:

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

### Driver base y despertar entre hilos

- `MacPlatform` implementa `Platform`; `probe_topo` devuelve `MacTopo` y `new_driver` crea un `Rc<MacDriver>` vinculado al hilo actual junto con un `MacWake` transmisible entre hilos. `MacDriver::new` está disponible como equivalente.
- `MacDriver` implementa `IoDriver` y ofrece `flush_submit`, `submit_wait`, `reclaim_idle` y `local_wake`. `submit_wait(None)` espera hasta completar, despertar o señal; `Some(d)` limita la duración de la espera; los tiempos de espera superiores a `i32::MAX` segundos se truncan.
- `MacDriver` incluye además `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` y `register_aux_drain`. Con `net` activado se ofrecen `ready_live_cnt` y `ready_seg_cnt`; con `fs` activado se ofrecen `fs_pool_started` y `fs_pool`.
- `AuxDrain::drain` devuelve el número de elementos procesados en el ciclo actual. `submit_wait` vacía una vez las fuentes registradas antes de dormir y otra al regresar, de modo que los elementos que introduce el hilo del núcleo no necesitan esperar al temporizador y los que introducen otros hilos llegan junto con el despertar.
- `MacWake` implementa `RemoteWake`; `wake` puede llamarse desde cualquier hilo. Tras el cierre del manejador, la llamada se convierte en una operación nula; mientras el bucle objetivo está en ejecución solo se fija la bandera compartida, y solo cuando el objetivo está ocioso se activa `EVFILT_USER`.

### Detección de topología y reloj

- `MacTopo` implementa `Topology` y lee `hw.nperflevels` junto con `hw.perflevel{level}.logicalcpu` y `hw.perflevel{level}.physicalcpu`, etiquetando el nivel cero como núcleo de rendimiento y el resto como núcleos de eficiencia; si falta dicho árbol, se recurre a `hw.logicalcpu`, `hw.ncpu` y `hw.physicalcpu`.
- `pin_current` establece `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` según el tipo de núcleo y escribe una etiqueta de afinidad de caché mediante `thread_affinity_policy`; `pin_verify` recupera la política de afinidad y, si el kernel no soporta la consulta, recurre a la pista de calidad de servicio del propio hilo.
- `MacClock` implementa `Clock`; tanto `now_ns` como `mono_now_ns` leen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Este reloj lo proporciona commpage, la muestra no genera una llamada al sistema y es monótono a lo largo del ciclo de vida del proceso.
- El módulo `platform` solo existe en compilaciones para macOS; `IS_NATIVE` es siempre verdadero.

### Sockets y búferes genéricos

Requiere la característica `net`.

- `UnboundSock` encapsula un descriptor aún no asignado a ningún bucle; implementa `AsRawFd` y `AsFd`, permite consultar el grupo de protocolos y el tipo mediante `domain` y `sock_type`, y se transfiere por valor entre núcleos.
- `MacSock` es un socket ya adoptado por el bucle; ofrece `raw_fd`, `domain`, `sock_type` y `AsRawFd`. Este tipo no es transmisible entre hilos; al desestructurar se libera la ranura de disponibilidad.
- `MacBufPool` ofrece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` y `mapped_byte_cnt`; `MacManagedBuf` ofrece `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` y `SetLen`.
- `MacDriver` implementa `NetDriver` y proporciona `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` y el `sock_drop` por defecto. Todos los descriptors nuevos se configuran uniformemente como no bloqueantes, con `FD_CLOEXEC` y `SO_NOSIGPIPE`, y se aplican la reutilización de direcciones, `TCP_NODELAY`, los buffers de envío/recepción e `IPV6_V6ONLY` según `SockCfg`.
- La codificación de direcciones escribe `sin_len` o `sin6_len`; al decodificar se verifica primero que la longitud cubre el grupo de protocolos y el correspondiente variante, y luego se leen los campos.

### Transmisión TCP y envío de archivos

- Con la característica `tcp` activada, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- `tcp_connect_with` intenta primero `connectx` para enviar el primer paquete junto con el SYN; si el kernel rechaza la llamada, se retrocede a `connect` ordinario más envío. Al completar la conexión asíncrona, `SO_ERROR` distingue éxito de rechazo.
- El envío y recepción vectoriales usan `readv` y `writev`; hasta 16 `iovec` se colocan en la pila y, al excederlo, se mueven al montón sujetados por `IOV_MAX`. `tcp_send_zc` no tiene ruta de copia cero en Darwin y es equivalente a `tcp_send`.
- `tcp_recv_managed` lee la pista de bytes que transporta el evento de disponibilidad; si es necesario, se verifica con `FIONREAD` y una `MSG_PEEK`, y se presta el bloque de piscina de tamaño mínimo según la pista; si la pista es inexacta, se devuelve el bloque y se vuelve a dormir.
- Cuando `fs` y `tcp` están activos simultáneamente, `MacDriver::send_file_fd` y `SendFileDriver::send_file_raw` usan `sendfile` para trasladar intervalos de archivo. El kernel escribe también el número de bytes avanzados ante `EAGAIN` o interrupción por señal; el bucle avanza la posición en consecuencia. Las solicitudes de longitud cero devuelven directamente antes de la llamada.

### Procesamiento por lotes UDP y ECN

Requiere la característica `udp`.

- `MacDriver` implementa `UdpDriver`, que incluye configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío y recepción asíncrona de paquetes individuales y por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) y rutas rápidas no bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límite por lote es de 64 datagramas. `recvmsg_x` y `sendmsg_x` se resuelven mediante `dlsym(RTLD_DEFAULT, ...)` en el primer uso y se cachean por proceso; si el símbolo no existe o devuelve `ENOSYS`, `ENOTSUP` o `EOPNOTSUPP`, se retrocede a `recvmsg` y `sendmsg` datagrama a datagrama. En compilaciones de depuración, definir `HIO_MAC_UDP_NO_MSG_X` fuerza la ruta de respaldo.
- `MsghdrX` se declara según `struct msghdr_x` de XNU; aserciones en tiempo de compilación fijan cada desplazamiento de campo del `msghdr` público y la dimensión y alineación totales sobre dicha estructura.
- El receptor lee la clase de tráfico de cada paquete mediante `IP_RECVTOS` o `IPV6_RECVTCLASS` y toma los dos bits bajos como código ECN; `set_tos_ecn` escribe en `IP_TOS` e `IPV6_TCLASS` respectivamente.
- El envío por lotes en sockets conectados primero obtiene el par medio de `getpeername` y compara paquete a paquete; si no coincide se informa `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente la dirección de destino en la ruta rápida de conexión.
- `set_gro` acepta la solicitud pero no ejecuta fusión; `gso_max_seg` devuelve 1. `udp_send_gso` entrega cada segmento como datagrama independiente a la llamada por lotes.

### Sockets de dominio Unix

Requiere la característica `uds`.

- `MacDriver` implementa `UdsDriver` y ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`.
- La ruta debe ser una ruta de sistema de archivos no vacía: los nombres abstractos con primer byte NUL se rechazan, y un NUL interno o una ruta que junto con el NUL final no cabe en `sun_path` también produce error; al codificar se escribe `sun_len`, cuya longitud cubre el grupo de protocolos, la ruta y el NUL final.
- Ante `EADDRINUSE` en `uds_bind`, se intenta primero una conexión sonda por datagrama a esa ruta: solo las entradas obsoletas que sigan siendo archivos de socket y devuelvan `ECONNREFUSED` se eliminan y se reintenta; los monitores activos, archivos regulares, directorios y enlaces simbólicos se dejan intactos.

### Operaciones de archivos y piscina de disco

Requiere la característica `fs`.

- `MacFile` ofrece `raw_fd`, `AsRawFd` y `Debug`. El descriptor se almacena como `Rc<OwnedFd>`; las operaciones en curso mantienen su propio clon y, tras cancelar el future y descartar el manejador, lo cierra el último propietario.
- `FsPool` se inicia bajo demanda mediante `MacDriver::fs_pool`. `submit` devuelve `FsFuture`; `submit_batch` devuelve un `Vec<FsFuture<R>>` ordenado según la entrada, y su salida es `(FsOutcome, R)`. `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` y `worker_qos` sirven para observación.
- `FsOp` ofrece `nop`, `callback` y los constructores no seguros `read_at` y `write_at`, que exigen que el llamador garantice la vida del descriptor y del búfer. Si el future se descarta anticipadamente, se corta según la bandera de cancelación de la ranura del anillo; la carga abandonada permanece junto a la ranura y es liberada por el hilo del núcleo al vaciar los eventos de finalización.
- Entre el núcleo y los hilos de trabajo hay dos anillos de un solo productor y un solo consumidor de 256 ranuras; cada uno de los dos índices ocupa una línea de caché de 128 bytes. Tanto el hilo de trabajo antes de dormir como el hilo del núcleo antes de golpear el timbre ejecutan una barrera `SeqCst`, evitando que en ARM64 el reordenamiento de almacenes y cargas pierda el despertar. El hilo de trabajo captura el pánico de la operación y publica una finalización de error, evitando que una ranura del anillo se pierda permanentemente.
- `MacDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, el `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.
- Darwin no tiene `O_DIRECT`; `direct_supported` devuelve verdadero y al abrir se desactiva la caché de búfer unificado del descriptor mediante `F_NOCACHE`; rechazar dicha pista haría fallar la apertura. `no_cache` solo intenta desactivar la caché. La lectura y escritura ordinarias se delegan al hilo de trabajo mediante `pread` y `pwrite` respectivamente, con una longitud por operación no mayor a `i32::MAX`; los manejadores con `O_APPEND` usan `write` porque XNU descarta la semántica de apéndice en `pwrite`.
- En `file_sync`, `SyncMode::Data` y `SyncMode::Barrier` usan `F_BARRIERFSYNC`, y `SyncMode::Full` usa `F_FULLFSYNC`; si el volumen no soporta el comando correspondiente, se recurre a `fsync`. `fs_sync_dir` abre el directorio con `O_DIRECTORY` y ejecuta `F_FULLFSYNC`.
- `file_alloc` reserva hasta el final objetivo con `F_PREALLOCATE` y `F_PEOFPOSMODE`, primero exigiendo contigüidad y, si falla, volviendo a intentarlo sin ella. `file_advise` usa `F_RDAHEAD` para activar o desactivar la lectura anticipada secuencial; `Advise::DontNeed` devuelve directamente.

### Compilación cruzada no macOS

En objetivos no macOS no se compilan los módulos de driver, red ni archivo; solo se exportan `MacError` y `From<MacError> for io::Error`, y el módulo `platform` tampoco existe. El espacio de trabajo superior puede así completar compilación y verificación multiplataforma en entornos como Linux y Windows.
