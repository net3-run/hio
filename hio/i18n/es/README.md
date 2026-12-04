# hio

Fachada de runtime asíncrono de un solo hilo por núcleo. La aplicación depende solo de este crate; el backend de plataforma se selecciona estáticamente en tiempo de compilación: Linux usa io_uring o epoll, macOS usa kqueue, Windows usa IOCP y en bare metal se usa el anillo de completación que proporciona la placa.

Los nombres del paquete y de la biblioteca son `hio`. Los símbolos de conexión, como los grupos de programación, las etiquetas de tipo de canal y las conversiones de kTLS, se marcan como `#[doc(hidden)]`; los contratos de backend como `DriverCfg` y `PollMode` se exponen a través de `hio::r#trait`, y la superficie pública se define por los siguientes módulos.

Cada capa se habilita bajo demanda: red (TCP/UDP/UDS), archivos, DNS, TLS, cliente HTTP, señales, temporizadores, planificación multinúcleo y canales. No hay stealing global de trabajo ni estado compartido entre núcleos; cada núcleo posee su propio controlador, pool de búferes y cola de tareas, y la colaboración inter-núcleo se limita a mensajes y wake-ups.

## Características principales

- Dependencia única: la aplicación solo escribe `use hio::...`; los paquetes de backend y de dominio se ensamblan estáticamente mediante features, y la selección de plataforma no recae en cada llamada.
- Exclusión por núcleo: un `Runtime` gobierna un solo núcleo; las tareas no requieren `Send`, y el controlador, el pool de búferes y las colas no cruzan hilos.
- Alias estáticos de plataforma: `PlatPlatform`, `PlatDriver` y `PlatTopo` se vinculan al sistema objetivo en tiempo de compilación, y el código de negocio se monomorfiza a partir de ellos; `PlatWake` es el identificador de activación que devuelve `local_wake`.
- Niveles de hardware: `RuntimeBuilder` deduce la profundidad del anillo, el modo de espera y el límite del pool bloqueante a partir de presets y la detección de hardware; `Runtime::profile` informa los valores efectivamente aplicados.
- Entrada dual: `Runtime::block_on` para control manual; `#[hio::main]` y `#[hio::test]` ensamblan en tiempo de compilación una entrada de un solo núcleo o SMP.
- Features ortogonales: red, archivos, DNS, TLS, HTTP, señales, canales y malla multinúcleo se controlan de forma independiente; las capas no habilitadas no entran en el grafo de dependencias.
- Fachada bare-metal: con `target_os = "none"` se compila con `#![no_std]` + `alloc`, conservando los tipos de dominio y eliminando el `Runtime` exclusivo del host.

## Uso e interfaz

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Construye un runtime de un solo núcleo; el bucle de eventos queda atado al hilo actual.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Las tareas no requieren Send; pueden capturar estado de un solo hilo como Rc y RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime de un solo núcleo

`Runtime::new` construye con la configuración predeterminada; para especificar el backend, el nivel de hardware o fijar el núcleo, use `RuntimeBuilder`.

- `RuntimeBuilder::new`: por defecto `Backend::Auto`, `ProfilePreset::Balanced`, sin fijar el núcleo.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` o `Iocp`; si se especifica un bucle no soportado en la plataforma actual, `build` devuelve `Unsupported`.
- `preset` / `profile`: seleccionar un nivel de hardware o instalar directamente un `HardwareProfile` deducido.
- `pin_cpu` / `pin_li` / `numa_local`: fijar a un solo núcleo lógico, a un grupo de núcleos o al nodo NUMA más cercano.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: paso del temporizador y geometría del anillo.
- `build`: crea el `Runtime`; las operaciones de polling o registro rechazadas por el kernel se retroceden y son reportadas fielmente por `profile`.

`Runtime` ofrece:

- `block_on`: conduce un future en el hilo actual, instalando el contexto de controlador activo durante la ejecución.
- `spawn` / `spawn_in`: encolan tareas `!Send` en el grupo de programación de este núcleo y devuelven un `JoinHandle` que se puede esperar; los grupos de programación y los elementos de ajuste de cuota se obtienen de `hio::rt::tuning`.
- `spawn_blocking`: delega un cierre bloqueante en el pool de threads de trabajo (iniciado bajo demanda) del núcleo local.
- `set_group_share` / `group_share`: ajusta la cuota de equidad del grupo de planificación.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leen el controlador, las capacidades, el nivel de hardware y el manejador de wake-up del núcleo local.
- `current_driver` / `try_current_driver`: recuperan el controlador del núcleo actual desde dentro del runtime.

### Búfer fijo

`hio::fs` expone lecturas y escrituras de búfer registrado que el backend ya implementa; el llamador no necesita nombrar tipos de `io_uring`:

- `fixed_buf`: si el driver actual fija búferes registrados; `epoll`, `kqueue` e IOCP devuelven `false`, y en bare metal no se ofrece este conjunto de fachadas.
- `register_buf_li` / `unregister_buf_li`: registran un bloque de memoria contigua como búfer fijo; durante el registro, esta memoria no debe liberarse ni reasignarse.

Después del registro, las llamadas normales a `read_at` / `write_at` cambian automáticamente a `READ_FIXED` / `WRITE_FIXED` cuando el búfer cae por completo dentro de una ranura de registro; los búferes que quedan fuera siguen la ruta normal. Las transferencias fijas siguen llevando la propiedad del búfer; si se cancela el future, el driver conserva el búfer hasta que se complete, por lo que no se necesita una interfaz adicional de punteros sin procesar. La causa habitual de que falle el registro es el límite de memoria bloqueada (`locked-memory`) del kernel; en ese caso `fixed_buf` sigue siendo `true`, y el llamador debe decidir si continúa registrando según el valor de retorno de `register_buf_li`. `unregister_buf_li` es `unsafe`: hay que esperar a que terminen todas las transferencias fijas antes de poder anular el registro.

### Multicúcleo y entradas de macro

`run_each` crea un `Runtime` fijado a cada núcleo, ejecuta el mismo cierre de forma simétrica y finalmente recopila los resultados en orden de núcleos.

```rust
use hio_trait::Placement;

// 4 núcleos, cada uno devuelve su propio índice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` y `#[hio::test]` se reexportan desde [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) bajo la feature `macro`. Por defecto, `mode = "master"`; con `mode = "each"`, cada núcleo ejecuta su propia copia y se devuelve el valor del núcleo 0.

```rust
use std::io;

// Ensambla una entrada de un solo núcleo en tiempo de compilación.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Niveles de hardware

`ProfilePreset` incluye `Balanced`, `Latency`, `Throughput` y `LowMemory`. `Runtime::profile` devuelve la profundidad del anillo realmente aceptada por el controlador, `poll_mode`, `napi`, `page_byte`, etc.; las solicitudes rechazadas por el kernel aparecen como valores de retroceso, sin registrar el valor solicitado como hecho.

### Reexportación de módulos

Los módulos `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` y `hio::tty` exponen los tipos del crate correspondiente según la funcionalidad habilitada. `hio::rt` proporciona `Runtime`, `CoreCtx`, `run_each` y alias de plataforma estáticos; su submódulo `tuning` expone la configuración de grupos de programación, preemption y estado de núcleos. `hio::r#trait` proporciona contratos de backend como `DriverCfg`, `PollMode` y `SetupTier`. `hio::time` proporciona `sleep`, `timeout` e `interval`; `hio::topo` proporciona detección de topología, lista de núcleos disponibles y fijación de núcleos. `hio::tcp` además proporciona `listen`, `listen_reused`, `connect` y `connect_host`; `hio::idle` con la funcionalidad `idle-poll` proporciona `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on`; `hio::dns` re-exporta `connect_happy` y `connect_happy_with` con la funcionalidad `tcp`; `hio::tls` re-exporta `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` y `ktls_compiled`.

## Control por features

| Feature    | Activa además                   | Capacidades nuevas                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predeterminada | `macro`                    | `Runtime`, aliases de plataforma y entradas de macro |
| `macro`    | Sin dependencias              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Sin dependencias              | Primitivas de sincronización de un solo núcleo en `hio::sync` |
| `mesh`     | Sin dependencias              | Despachador internúcleos en `hio::mesh`              |
| `chan`     | `hio_chan/rt`                   | Canales bloqueantes y asíncronos en `hio::chan`      |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Base de sockets en `hio::net`                        |
| `tcp`      | `net`                           | Flujos y escucha TCP en `hio::tcp`                   |
| `idle-poll`| `tcp`, `hio_idle`               | Escucha por lotes de TCP en reposo de alta densidad en `hio::idle` (sin coste en la ruta crítica habitual) |
| `udp`      | `net`                           | Datagramas y envío/recepción por lotes en `hio::udp` |
| `uds`      | `net`                           | Sockets de dominio Unix en `hio::uds`                |
| `dns`      | `net`, `udp`, `sync`           | Resolutor DNS en `hio::dns`                          |
| `fs`       | Backend `fs`                   | Archivos asíncronos en `hio::fs`                    |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Flujos TLS en `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Cliente HTTP en `hio::req`                          |
| `req-json` | `req`                           | Cuerpo de petición JSON                              |
| `signal`   | `hio_signal`, backend `signal`     | Flujos de señal en `hio::signal`                                 |
| `shm`      | `chan`                          | Memoria compartida en `hio::shm`                    |
| `watch`    | Backend `watch`                 | Observación de directorios y puntos de montaje en `hio::watch` |
| `proc`     | Backend `proc`                  | Subprocesos en `hio::proc`                          |
| `tty`      | Backend `tty`                   | Información de terminal en `hio::tty`               |
| `ext`      | Extensiones de `fs`, `net`      | Opciones extendidas de archivos y sockets            |
| `pass`     | `uds`                           | Paso de descriptores de dominio Unix                 |
| `bare`     | `hio_bare`                      | Backend baremetal                                    |
| `full`     | Todas                           | Asignación completa                                  |

`target_os = "none"` solo permite los fragmentos `bare`, `net`, `fs` y `watch`: el `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` y `mock` exclusivos del host no están disponibles en bare-metal; al habilitarlos, se emite un diagnóstico claro mediante `compile_error!`.
