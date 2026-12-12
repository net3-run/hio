# hio_bare

El backend bare-metal y unikernel de hio. Reemplaza las llamadas al sistema operativo mediante una `BarePlatHook` proporcionada por el código a nivel de placa: reloj monótono, esperas breves con `sevl`/`wfe`, suspensión prolongada con `wfi` e interrupciones internúcleo, y dos anillos de finalización para dispositivos de bloque y adaptadores de red. Estas capacidades de dominio —enumeración de volúmenes, supervisión de montaje, memoria compartida, aislamiento de tareas, consola y señales— se conectan a través de ganchos de dominio insertables, sin necesidad de forzar todos los dispositivos en una misma interfaz.

El controlador solo depende de `core` y `alloc`, y puede compilar directamente con `target_os = "none"`. El envío sigue controlado por el hilo de ciclo: el runtime retira descriptores de la cola de envío y programa el dispositivo; al finalizar el dispositivo, se rellena un `BareDoneItem` en el anillo de finalización del gancho; el gancho solo realiza operaciones del lado de la interrupción sin asignaciones ni bloqueos. Los ganchos de dominio se ejecutan de forma síncrona en el núcleo propietario; pueden retener brevemente la barrera de placa, pero no pueden bloquear ni suspenderse.

## Características principales

- Dos anillos de envío y dos anillos de finalización: las peticiones de dispositivo de bloque y de red se encolan por separado; el código de placa retira descriptores por cola y el lado de interrupción rellena la finalización según la clave de slot.
- Tabla de slots de crecimiento bajo demanda: al iniciar el controlador no se reservan slots; la capacidad crece por página desde la primera escritura hasta el límite `sq_cap`, y la dirección del slot permanece estable durante todo el ciclo de vida del descriptor.
- Protección contra reutilización mediante número de serie: al liberar un slot, el número de serie se incrementa; una finalización tardía tras la cancelación de una tarea se clasifica como finalización obsoleta por no coincidir el número de serie, evitando que impacte en un slot reutilizado.
- Despertar sin pérdidas: el código de despertar y el contador de finalizaciones se empaquetan en un `AtomicU64`; una única CAS reclama la notificación y avanza la generación. Antes de dormir se comprueba en la misma sección crítica; las esperas cortas usan `sevl`/`wfe`, y las largas, `wfi` junto con una interrupción entre núcleos.
- Características ortogonales: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` son independientes entre sí; todas desactivadas por defecto y pueden combinarse libremente al compilar para `aarch64-unknown-none` y `x86_64-unknown-none`.
- Hooks de dominio enchufables: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` se montan mediante `BareDriver::set_*_hook`; si falta un hook, la capacidad correspondiente devuelve `Unsupported` y `cap()` también desactiva dicha capacidad.
- Validación de propiedad de manejadores: los manejadores de monitoreo de montaje y de monitoreo de señales portan un identificador de propietario; al pasarlos a otro controlador se devuelve `InvalidInput`, evitando operaciones erróneas sobre slots no relacionados.
- Sin dependencias de la biblioteca estándar: los errores internos del controlador implementan `Display` a mano y se convierten en `hio_trait::IoError`, conservando los códigos de estado originales del dispositivo; los ganchos de dominio devuelven `IoResult` directamente y las interfaces públicas no exponen las enumeraciones de errores internas.

## Control de características

| Característica | Activa también | Nuevas capacidades |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Vacía por defecto | Ninguna | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` y `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ninguna | `ShmDriver`, `BareShmRegion`, `BareShmHook` y las constantes de alineación |
| `proc` | Ninguna | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` solo se incorpora en los componentes que necesitan tablas de ranuras reciclables; `shm` y `proc` se resuelven por completo mediante hooks de dominio, sin arrastrar esa dependencia.

## Estructura de archivos

| Archivo                  | Contenido                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exportación de módulos e interfaz pública.                           |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` y el portable `BareNullHook`.        |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, colas de descriptores y tablas de ranuras que crecen según demanda. |
| `src/future.rs`          | Tareas de operación en espera de finalización: estado, resultado de largo fijo, búfer de lectura y búfer de escritura. |
| `src/error.rs`           | Clasificación de errores internos y decodificación del estado de finalización. |
| `src/event_queue.rs`     | Cola de eventos compartida entre montaje, directorios y consola.     |
| `src/op.rs`              | Códigos de operación de descriptor, bits de opciones y bits de estado de finalización. |
| `src/fs.rs`              | Implementación de `FsDriver` y `BareFile`.                           |
| `src/fs_bulk.rs`         | Implementación de `FsBulkDirDriver`: directorios por lotes e información de volúmenes. |
| `src/net.rs`             | Implementación de `NetDriver`, `BareSock`, `BareUnboundSock` y `BareBufPool`. |
| `src/watch.rs`           | Implementación de `WatchDriver`, `BareDirWatch` y cola de eventos de directorio. |
| `src/mount.rs`           | Implementación de `MountWatchDriver`, `BareMountWatch` y cola de eventos de inserción/extracción en caliente. |
| `src/shm.rs`             | Implementación de `ShmDriver` y `BareShmRegion`.                     |
| `src/proc.rs`            | Implementación de `ProcSpawnDriver` y consulta de estado de salida.  |
| `src/tty.rs`             | Implementación de `TtyDriver`, `BareRawGuard` y cola de eventos de consola. |
| `src/signal.rs`          | Implementación de `SignalDriver`, `BareSignal` y entrega por mapa de bits de interrupción. |
| `tests/bare_sim.rs`      | Simulación determinista: inyección de finalizaciones, interrupciones inter-núcleo, expiración y cancelación. |
| `tests/bare_ext_sim.rs`  | Simulación de ganchos de dominio: enumeración de volúmenes, montaje, páginas compartidas, tareas, consola y señales. |

## Uso e interfaz

El código de placa primero implementa el gancho y luego entrega el controlador al hilo de ciclo:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Esqueleto del gancho de placa: cada método lee o maneja el hardware correspondiente.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Leer el temporizador de placa
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Disparar sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Revalidar el número de serie de despertar, luego wfi o hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Disparar interrupción inter-núcleo
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mover las finalizaciones de bloque pendientes a out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mover las finalizaciones de red pendientes a out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // El hilo de ciclo primero vacía los descriptores en etapa, los usa para programar el dispositivo y luego espera finalizaciones o un despertar inter-núcleo.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programar el dispositivo de bloque con item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` acepta `Arc<dyn BarePlatHook>`; el código de placa puede retener el manejador del mismo gancho para inyectar interrupciones, mientras el hilo de ciclo sigue poseyendo `Rc<BareDriver>`.

### Controlador

- `new` / `new_on`: crea el controlador y el manejador de despertar según `DriverCfg`; los procesadores lógicos se inician en cero por defecto.
- `with_shared_hook`: crea el controlador con un gancho compartido, facilitando que el lado de placa retenga la entrada de interrupción.
- `now_ns`: lee el reloj monótono de placa y cumple `Clock`.
- `flush_submit`: mueve los descriptores en etapa a la cola de envío accesible; si `submit_all` es falso, se mueven como máximo 32 por vez.
- `drain_blk_submit_li` / `drain_net_submit_li`: extraen descriptores según la categoría de dispositivo y devuelven el número de elementos escritos.
- `submit_wait`: primero envía y luego drena los dos anillos de finalización; si no hay finalizaciones, entra en espera corta o `wfi` según el tiempo límite; si es despertado por interrupción inter-núcleo, devuelve cero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: recuentos de ranuras en curso, finalizaciones obsoletas, huérfanos liberados por una finalización tras la cancelación, descriptores almacenados temporalmente y descriptores pendientes de recogida.
- `local_wake`: devuelve un `BareWake` que apunta a este ciclo.
- `BareQueue` distingue las colas de envío de dispositivos de bloque y de red; `slot_leak_cnt` informa de las ranuras que aún no se han devuelto al destruir el controlador, para que las pruebas a nivel de placa comprueben si hay fugas.

### Plataforma y topología

- `BarePlatform<H>` implementa `Platform`: `probe_topo` devuelve un `BareTopo` de núcleo único, `new_driver` construye el gancho con `H::default()`; las placas que requieren parámetros en tiempo de ejecución usan directamente `BareDriver::new_on`.
- `BareTopo::new` (y `Default`) construye una topología de rendimiento homogéneo con un solo núcleo; `with_cpu_li` acepta la tabla de procesadores suministrada por la placa; `pin_current` registra el núcleo actual y `pin_verify` comprueba ese registro.
- `BareWake` implementa `RemoteWake`: `wake` incrementa el número de serie de despertar y dispara una interrupción inter-núcleo; `wake_from_core` usa `sev` cuando el núcleo de origen es el núcleo propietario.

### Sistema de archivos

Al habilitar `fs`, se implementa `FsDriver`; el tipo de manejador es `BareFile` y `Cap::direct_io` es verdadero.

- Abrir, leer, escribir, sincronizar, ajustar longitud, preasignar, consejo de acceso y cerrar pasan por la cola de envío de bloque; los búferes y las rutas los retiene la tarea hasta la finalización.
- `file_stat` y `fs_stat` copian el `FileStat` que el dispositivo devuelve desde el búfer de resultado del slot; el búfer de resultado es fijo de 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` y `fs_sync_dir` solo rellenan el estado.
- `fs_read_dir` devuelve `Unsupported`: los registros de directorio llevan nombres de archivo de longitud variable que la ABI de descriptores de largo fijo no puede expresar; la placa necesita su propio formato de registro.

### Red

Al habilitar `net`, se implementa `NetDriver`.

- `sock_open` asigna un número de socket y entrega un descriptor de control a la cola de envío de red; ver el módulo `op` para los bits de opciones; `sock_adopt` convierte un manejador no ligado en un `BareSock` poseído por el ciclo.
- `buf_pool_new` devuelve un `BareBufPool`, registrando el número de fragmentos y los bytes por fragmento; se rechaza si el número de fragmentos o los bytes por fragmento es cero. `ManagedBuf` es `Vec<u8>`.
- `sock_close` pasa por el anillo de finalización de red; al finalizar, el manejador se devuelve.

### Monitoreo

Al habilitar `watch`, se implementa `WatchDriver`.

- `dir_watch_open` guarda la ruta y los bits de filtrado; rechaza un filtrado vacío. Tras captar un cambio de directorio en el hilo de ciclo, la placa llama a `inject_dir_event`; el controlador captura el evento y despierta a la tarea correspondiente.
- Al destruirse el manejador de monitoreo, se limpian sus eventos y esperandoes; no queda residuo incluso sin un `dir_watch_close` explícito.
- `dir_watch_next` retira de una sola vez todos los eventos de ese monitoreo; al cancelar la tarea solo se limpian los esperandoes, no quedan eventos residuales.
- `dir_watch_close` es idempotente; los eventos tras el cierre se descartan y las esperas posteriores devuelven `Closed`.
- `proc_wait_exit` y `raw_fd_wait` pasan por el anillo de finalizaciones de red y decodifican, respectivamente, el estado de salida y los indicadores de disponibilidad; el manejador de escucha de descriptores sin procesar es `BareRawHandle`. Si `proc` está activado y hay un hook instalado, `proc_wait_exit` consulta primero `BareProcHook::wait_exit`; cuando el hook devuelve `Unsupported`, vuelve al anillo de finalizaciones.

### Ganchos de dominio

Los hooks de dominio se guardan dentro del controlador como `&'static dyn` y se instalan con `set_*_hook`. Si un hook no está instalado, la llamada correspondiente devuelve `Unsupported` e `IoDriver::cap()` borra el bit correspondiente; la constante `CAP` sigue reflejando las características habilitadas en tiempo de compilación. `BareNullHook` es una implementación completamente vacía del hook de plataforma, destinada a pruebas y al arranque a nivel de placa cuando aún no se ha conectado el hardware.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` y `volume_info` sustentan `FsBulkDirDriver`; `mount_list` proporciona la instantánea inicial para el monitoreo de montaje. Los registros de directorio se producen directamente por la capa de volúmenes de solo lectura de placa, sin pasar por descriptores de bloque.
- `MountWatchDriver` (`watch`): `mount_watch_open` siembra la instantánea con el gancho en la primera apertura; la placa reporta inserciones/extracciones en caliente con `inject_mount_event` y el controlador actualiza la instantánea y despierta a las tareas en espera. Si un monitoreo acumula más de 8 eventos, se colapsa en un único `Overflow`; el llamador debe releer `mount_list`. El manejador porta un identificador de propietario; al pasarlo a otro controlador se devuelve `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` devuelve la dirección base del mapeo directo y un manejador físico desde el grupo de páginas físicas reservadas; el controlador valida la alineación y la longitud, y al destruirse `BareShmRegion` devuelve la cuota mediante `shm_free`. La alineación predeterminada es de 4 KiB (`BARE_SHM_ALIGN`), y `shm_create_aligned` admite hasta 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` toma el control de regiones ya transferidas mediante `shm_adopt` y, de forma predeterminada, devuelve `Unsupported`.
- `BareProcHook` (`proc`): `spawn` devuelve el pid y los manejadores de tubería de flujos estándar; `signal` entrega una `ProcSignal`; `wait_exit` informa una `ProcExitStatus`; `proc_wait_status` expone la consulta del estado de salida.
- `BareConsoleHook` (`tty`): `info` devuelve `TtyInfo`, y `set_raw` devuelve el estado original anterior al cambio; al destruirse, `BareRawGuard` restaura exactamente ese estado y puede anidarse de forma segura. La placa utiliza `inject_tty_event` para notificar pulsaciones de teclas, teclas de interrupción o cambios en el tamaño de la ventana, y `tty_next_event` despierta las tareas en espera; el límite por evento individual es `BARE_TTY_EVENT_MAX`, y los tipos de evento son `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): el manejador de interrupción solo establece bits en un mapa atómico; `take_pending` lo drena en el núcleo de ciclo; el controlador captura cada señal en el monitoreo que la solicitó y despierta la tarea, fusionando señales repetidas. `inject_signal`/`inject_signal_set` permiten que el hilo de ciclo las entregue directamente. Los manejadores de monitoreo también validan el propietario; un manejador externo devuelve `InvalidInput`.

## ABI de descriptores

`BareSubmitItem` es un descriptor de 12 campos `#[repr(C)]` (incluye un campo de relleno explícito `_pad`); `slot_key` igual a cero indica solo control, sin recuperación de finalización. El módulo `op` define códigos de operación estables:

- Operaciones de archivo del 1 al 16, operaciones de red 32 y 33, operaciones de monitoreo 48 y 49.
- `flag` porta opciones de apertura, nivel de sincronización, consejo de acceso o dirección de listo; `handle` es un manejador de archivo, socket, monitoreo o proceso; `off` con `arg0` y `arg1` portan el desplazamiento y escalares adicionales; `addr` y `len` describen la entrada, `out_addr` y `out_len` describen la salida de largo fijo.

`BareDoneItem` es un registro de 16 bytes `#[repr(C)]`: `slot_key` apunta al slot, `res` es el número de bytes, un manejador o un estado negativo, y `flag` es un indicador de listo o de salida. Un estado negativo se mapea a `IoError`, preservando el código original.

