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

### Señales y Ctrl+C

`hio::signal` expone flujos de señales, espera de una sola vez, sobrecarga y cerrojos de cierre, además de vincular implícitamente el punto de entrada de Ctrl+C al tiempo de ejecución actual. `ShutdownFlag` registra Ctrl+C (`watch_ctrl_c_shutdown` también incluye `SIGTERM` de Unix) en un cerrojo compartible entre núcleos; los bucles de frames que no pueden esperar solo necesitan consultar `hit` entre cada frame.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Llamarlo fuera del tiempo de ejecución devuelve un error; ya no se pliega a false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Restaura la terminal, imprime un resumen y sale.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: crean el cerrojo, lo consultan, leen el tipo de señal y lo establecen o reinician manualmente.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: escuchan respectivamente Ctrl+C y las señales de cierre en el tiempo de ejecución actual, registran las entregas en el cerrojo existente y devuelven un `SignalWatch` de backend; llamarlos fuera del tiempo de ejecución devuelve un error.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ejecutan un callback una vez en la primera entrega; la tarea sigue perteneciendo al tiempo de ejecución actual.

Cuando se descarta un `SignalWatch`, solo se libera el manejador; la tarea de escucha sigue viva junto con el tiempo de ejecución. Para cancelarla, se llama a su `abort`.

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

### Servidor HTTP

Al activar la característica `srv`, `hio::srv` fija `hio_srv` al controlador de la plataforma actual y proporciona `Server::bind` y `with_ctrl_c` que obtienen implícitamente el tiempo de ejecución actual:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // La dirección de escucha se vincula al núcleo del tiempo de ejecución, y el cerrojo de Ctrl+C se instala junto con él.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: vinculan al núcleo del tiempo de ejecución actual, a un núcleo de red explícito o a un socket ya en escucha.
- `with_ctrl_c`: instala una supervisión de Ctrl+C / `SIGTERM` que solo se activa una vez mediante `serve`; equivale a pasar `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: recuperan el `hio_srv::Server` con parámetros de controlador explícitos.
- `with_tls` y `serve_h3` se introducen mediante las características `srv-tls` y `srv-h3`, respectivamente.

### Niveles de hardware

`ProfilePreset` incluye `Balanced`, `Latency`, `Throughput` y `LowMemory`. `Runtime::profile` devuelve la profundidad del anillo realmente aceptada por el controlador, `poll_mode`, `napi`, `page_byte`, etc.; las solicitudes rechazadas por el kernel aparecen como valores de retroceso, sin registrar el valor solicitado como hecho.

### Reexportación de módulos

Los módulos `hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm` y `hio::proc` junto a `hio::tty` exponen los tipos de su crate según la característica. `hio::rt` ofrece `Runtime`, `CoreCtx`, `run_each` y alias de plataforma estáticos (incluido `PlatWake`); su submódulo `tuning` expone grupos de planificación, ajustes de preemción y de estado de núcleo. `hio::r#trait` ofrece contratos de backend como `DriverCfg`, `PollMode` y `SetupTier`. `hio::time` ofrece `sleep`, `timeout`, `interval`, `TimerSlot` y lectura del reloj de pared; `hio::slab` complementa reexportando listas enlazadas intrusivas, `WakerSlot`, `WeakHookList` y colas diferidas; `hio::buf` complementa reexportando `ManagedBuf` y primitivas de copia con agrupación; `hio::sync` incluye el canal de difusión `watch`; `hio::topo` ofrece detección de topología, listas de núcleos disponibles y vinculación a núcleo. `hio::tcp` además ofrece `listen`, `listen_reused`, `connect` y `connect_host`; `hio::idle`, bajo la característica `idle`, ofrece `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on`; `hio::dns`, bajo la característica `tcp`, reexporta `connect_happy` y `connect_happy_with`; `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` y `ktls_compiled`; `hio::cert`, bajo la característica `cert`, agrupa y reexporta `hio_cert` y `hio_cert_trait`; `hio::signal` además ofrece `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` y `watch_ctrl_c*`. Los accesores del contexto del hilo y los ganchos tras el despertar se toman de forma unificada desde la raíz del crate: `current_driver`, `current_net_core`, `current_resolver` (y su forma `try_`) junto a `register_wake_hook` / `unregister_wake_hook`.

## Control por features

| Feature    | Activa además                   | Capacidades nuevas                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predeterminado | `macro`, `epoll`, `uring` | `Runtime`, alias de plataforma, puntos de entrada de macros y bucle de eventos predeterminado |
| `macro`    | Sin dependencias              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Sin dependencias              | Primitivas de sincronización de un solo núcleo en `hio::sync` |
| `mesh`     | Sin dependencias              | Despachador internúcleos en `hio::mesh`              |
| `chan`     | `hio_chan/rt`                   | Canales bloqueantes y asíncronos en `hio::chan`      |
| `net`      | Backend `net`                   | Base de sockets en `hio::net`                        |
| `tcp`      | `net`                           | Flujos y escucha TCP en `hio::tcp`                   |
| `idle` | `tcp`, `hio_tcp/idle` | Escucha masiva de TCP inactivos de alta densidad en `hio::idle` (sin coste en la ruta caliente normal) |
| `udp`      | `net`                           | Datagramas y envío/recepción por lotes en `hio::udp` |
| `uds`      | `net`                           | Sockets de dominio Unix en `hio::uds`                |
| `dns`      | `net`, `udp`, `sync`           | Resolutor DNS en `hio::dns`                          |
| `fs`       | Backend `fs`                   | Archivos asíncronos en `hio::fs`                    |
| `tls` | `hio_tls`, `hio_req?/tls` | Flujos TLS en modo usuario en `hio::tls` |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Contrato de caché dinámica de certificados por núcleo y carga en `hio::cert` |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Descarga opcional de TLS al kernel tras el handshake |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Cliente HTTP en `hio::req`                          |
| `req-json` | `req`                           | Cuerpo de petición JSON                              |
| `srv` | `hio_srv`, `tcp`, `signal` | Servidor HTTP en `hio::srv` |
| `srv-mw` | `srv` | Middleware HTTP genérico en `hio::srv` |
| `srv-tls`  | `srv`、`tls`                   | Establecimiento de TLS en el servidor                                      |
| `srv-h2`   | `srv`                           | Servidor HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Servidor HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Servidor TLS que resuelve dinámicamente certificados según SNI |
| `signal`   | `hio_signal`, backend `signal`     | Flujos de señal en `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Memoria compartida `hio::shm`                                  |
| `watch`    | Backend `watch`                 | Observación de directorios y puntos de montaje en `hio::watch` |
| `proc`     | Backend `proc`                  | Subprocesos en `hio::proc`                          |
| `tty`      | Backend `tty`                   | Información de terminal en `hio::tty`               |
| `ext`      | `hio_fs`                       | Funciones auxiliares de extensión del sistema de archivos `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | Backend baremetal                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Incluye `srv-h2`/`srv-h3`/`srv-cert`; no incluye `mock` ni `bare` |

En `target_os = "none"` se pueden compilar los slices `bare`, `net`, `fs`, `watch`, `proc`, `tty` y `shm`; el `Runtime` específico del host, así como `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` y otros componentes de la capa del host, no están disponibles y no se pueden compilar tras activarlos (`unresolved import` o falta de `std`).
