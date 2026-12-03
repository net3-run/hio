# hio_linux_sys

Capa de primitivas del sistema exclusiva de Linux para el runtime de hio, compartida por el backend de completación de `io_uring` y el backend de listo de `epoll`: detección de topología, reloj monótono, TLS de kernel, escaneo por lotes de directorios, derivación de procesos, memoria compartida anónima, motor de señales y monitorización de archivos y procesos basada en `inotify` y `pidfd`.

Los dos backends de Linux difieren en sus mecanismos de completación, pero las llamadas al sistema subyacentes son prácticamente idénticas. Al centralizar estas primitivas en un solo lugar, los backends solo conservan el bucle de eventos y el enlazado de contratos; las diferencias de kernel se expresan mediante `cfg` y control de características.

## Características principales

- Topología leída de una sola vez: `probe_cpu_li` solo lee la máscara de afinidad reportada por el kernel y los atributos de sysfs, de modo que las restricciones de cpuset de contenedores y `taskset` se aplican de forma nativa; los núcleos grandes y pequeños, los nodos NUMA y los grupos de núcleos SMT se analizan a la vez, y `LinuxTopo` y `LinuxClock` implementan directamente `Topology` y `Clock`.
- Afinidad y reloj separados: `pin_current` establece la máscara de afinidad y la política de memoria, `confine_current` limita la hilada a un grupo de CPUs conservando la flexibilidad de programación, `pin_verify` verifica que la hilada actual esté solo fijada a la CPU objetivo, y `mono_now_ns` lee nanosegundos de `CLOCK_MONOTONIC`.
- TLS de kernel mapeado al ABI del kernel tal cual: `TlsCryptoInfo` y las tres estructuras de claves de registro siguen el diseño byte a byte de `linux/tls.h`; tamaño, alineación y desplazamientos se validan con aserciones en tiempo de compilación, y los bytes de clave se pue- dan en la destrucción mediante una escritura volátil. `probe_kernel_tls` cachea el resultado de una sonda por proceso; tras instalar la clave, se intenta habilitar `TLS_TX_ZEROCOPY_RO` (5.19+) y `TLS_RX_EXPECT_NO_PAD` (6.0+); que un kernel antiguo las rechace no impide la instalación.
- Motor de señales a nivel de proceso: el manejador de `sigaction` solo incrementa el contador de generación sin bloqueo y escribe en el descriptor de activación registrado; `LinuxSignalState` fija la entrega en el bit pendiente por generación, y la instalación en `0 -> 1` y la restauración en `1 -> 0` comparten un solo tratamiento de proceso.
- Escaneo de directorio en un solo paso: `read_dir_bulk` itera `getdents64` sobre un descriptor de directorio, cada entrada completa sus metadatos con `statx` sobre el mismo descriptor; en kernels antiguos se retrocede a `fstatat`; `volume_info` determina espacio y plegado de mayúsculas/minúsculas mediante `statfs` y `FS_IOC_GETFLAGS`.
- Derivación de procesos sin condiciones de carrera: la búsqueda de rutas, la fusión del entorno, la codificación de argumentos, la validación de descriptores heredados y la conexión de flujos estándar se completan antes del `fork`; el hijo solo usa llamadas al sistema seguras para señales asíncronas, y un fallo de `execve` se devuelve por la tubería de errores close-on-exec para luego recoger al hijo.
- Memoria compartida anónima sellada: `shm_create` asigna con `memfd_create` y sella con `F_SEAL_SHRINK`, evitando conflictos de nombres en `/dev/shm` y residuos tras un crash; `shm_from_raw` verifica la validez del descriptor antes de tomar la propiedad.
- Monitorización con un solo descriptor: `LinuxDirWatch` solo retiene un descriptor de `inotify` no bloqueante y un identificador de watch del kernel; los nombres de evento se analizan en bytes crudos; `open_pidfd` y `reap_pidfd` esperan la terminación del hijo mediante `pidfd`, retrocediendo a `waitpid` en kernels antiguos.

## Control de características

| Nombre de característica | Activación asociada | Nueva capacidad                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Característica vacía por defecto | Ninguna | `LinuxSysError`, módulo `topo` (topología, afinidad, reloj monótono)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ninguna          | Característica vacía; las constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, las estructuras de claves de registro y `install_ktls_key` se compilan siempre en Linux |
| `proc`    | Ninguna          | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Ninguna          | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` y `POSIX_SUPPORTED` reexportado                                |
| `watch`   | Ninguna          | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

En destinos no Linux solo se compila el módulo de errores y `LinuxSysError`; todos los demás módulos se excluyen mediante `cfg`, el crate puede construirse con normalidad, lo que facilita la verificación por rebanadas de todo el workspace.

## Disposición de archivos

- `src/lib.rs`: organización de módulos y control de características.
- `src/error.rs`: `LinuxSysError` y su conversión a `IoError`.
- `src/topo.rs`: máscara de afinidad, análisis de núcleos grandes y pequeños y NUMA en sysfs, fijación de núcleos, `parse_cpu_list`, CPU actual, `LinuxTopo`, `LinuxClock` y `mono_now_ns`.
- `src/eventfd.rs`: creación y vaciado del contador de activación compartido por ambos backends de Linux.
- `src/volume.rs`: geometría de bloques de volumen y detección de plegado de mayúsculas/minúsculas, compartidos entre el escaneo por lotes de directorios y las instantáneas de montaje.
- `src/ktls.rs`: constantes de TLS de kernel, estructuras de claves de registro, `probe_kernel_tls` e `install_ktls_key` (siempre se compilan en Linux; la característica `ktls` se mantiene vacía para preservar la ortogonalidad del grafo de dependencias).
- `src/signal.rs`: manejador de `sigaction`, ranuras de descriptores de activación, registro a nivel de proceso y manejadores de señal (característica `signal`).
- `src/fs_bulk.rs`: escaneo por lotes con `getdents64` y metadatos de `statx` (característica `fs`).
- `src/proc.rs`: derivación `fork`/`execve` sin condiciones de carrera, lista blanca de descriptores y entrega de señales (característica `proc`).
- `src/shm.rs`: asignación, importación y mapeo de memoria compartida sellada con `memfd` (característica `shm`).
- `src/watch.rs`: monitorización de directorios con `inotify`, espera de salida de procesos con `pidfd` y máscara de sondeo de descriptores sin procesar (característica `watch`); `drive_dir_watch`, `wait_proc_exit` y `wait_raw_fd` concentran las únicas diferencias restantes en el flujo de espera entre los dos backends de Linux.
- `src/mount.rs`: instantánea de `/proc/self/mountinfo`, diferencias ordenadas y monitorización de montajes (característica `watch`).

## Uso e interfaz

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Solo devuelve los núcleos lógicos permitidos por la máscara de afinidad del kernel; las restricciones de cpuset de contenedores y taskset se aplican de forma nativa.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Fija la hilada actual y verifica por relectura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Reloj monótono en nanosegundos con origen arbitrario; solo comparable con lecturas del mismo reloj.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topología y reloj

`probe_cpu_li` devuelve los núcleos lógicos permitidos; `LinuxTopo` y `LinuxClock` implementan respectivamente `Topology` y `Clock`. `pin_current` fija la hilada, `confine_current` la limita a un grupo de núcleos conservando flexibilidad de programación, y `pin_verify` verifica por relectura.

### TLS de kernel

`TlsCryptoInfo` y las claves de registro de TX/RX siguen el diseño de `linux/tls.h`; `probe_kernel_tls` cachea el resultado de una sonda y `install_ktls_key` instala la clave en el socket.

### Monitorización de directorios y procesos

`LinuxDirWatch::open` crea la monitorización de `inotify`, `drain_event_li` analiza los eventos en bytes crudos; `open_pidfd` y `reap_pidfd` esperan la terminación del hijo, retrocediendo a `waitpid` en kernels antiguos.

### Memoria compartida

`shm_create` asigna con `memfd_create` y sella con `F_SEAL_SHRINK`; `shm_from_raw` verifica la validez del descriptor antes de tomar posesión de él.
