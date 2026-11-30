# hio

Fachada de tempo de execución asíncrona por núcleo de fío. A aplicación só depende deste único crate, e o backend de plataforma selecciónase estáticamente en tempo de compilación: Linux usa io_uring ou epoll, macOS usa kqueue, Windows usa IOCP e o hardware a baixo nivel usa o anel de completación facilitado pola placa.

Cada capa actívase segundo a necesidade: rede (TCP/UDP/UDS), ficheiros, DNS, TLS, cliente HTTP, sinais, temporizadores, planificación entre cores e canles. Non hai roubamento de traballo global nin estado compartido entre cores; cada núcleo ten o seu propio conductor, pouso de búferes e cola de tarefas, e a colaboración entre cores é exclusivamente mediante mensaxes e despertar.

## Características principais

- Dependencia única: a aplicación só escribe `use hio::...`, o backend e os paquetes de dominio ensamblanse estáticamente mediante características, e a elección de plataforma non recae en cada chamada.
- Exclusivo por núcleo: un `Runtime` conduce un núcleo, as tarefas non requiren `Send`, e o conductor, o pouso de búferes e as colas non cruzan fíos.
- Aliños de plataforma estáticos: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` liganse ao sistema obxectivo en tempo de compilación; o código de negocio instancíase monomorficamente en función diso.
- Niveis de hardware: `RuntimeBuilder` deduce a profundidade do anel, o modo de espera e o límite do pouso de bloqueo a partir dos predefinidos e a detección de hardware; `Runtime::profile` informa dos valores realmente efectivos.
- Dúas modalidades de entrada: `Runtime::block_on` é unha conducción manual; `#[hio::main]` e `#[hio::test]` ensamblan en tempo de compilación entradas de un só núcleo ou simétricas multinúcleo.
- Características ortogonais: rede, ficheiros, DNS, TLS, HTTP, sinais, canles e malla entre cores están controladas individualmente; as capas non activadas non entran no grao de dependencias.
- Fachada para hardware a baixo nivel: con `target_os = "none"` compílase con `#![no_std]` + `alloc`, consérvanse os tipos de dominio e elimínase o `Runtime` específico do anfitrión.

## Uso e interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Constrúe un tempo de execución dun só núcleo; o bucle de eventos lígase ao fío actual.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // As tarefas non requiren Send; poden capturar estado monocoro como Rc ou RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Tempo de execución dun só núcleo

`Runtime::new` constrúese coa configuración predeterminada; para especificar backend, nivel ou fixación de núcleo, úsase `RuntimeBuilder`.

- `RuntimeBuilder::new`: por defecto `Backend::Auto`, `ProfilePreset::Balanced`, sen fixación de núcleo.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` e `Iocp`; se se especifica un bucle non soportado pola plataforma actual, `build` devolve `Unsupported`.
- `preset` / `profile`: escoller un nivel, ou instalar directamente un `HardwareProfile` deducido.
- `pin_cpu` / `pin_li` / `numa_local`: ligar a un único núcleo lóxico, a un conxunto de cores ou ao nodo NUMA máis próximo.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: marca do reloio de temporización e xeometría do anel.
- `build`: crea o `Runtime`; as consultas ou rexistros rexeitados polo núcleo réxanse, e `profile` informe iso con fidelidade.

`Runtime` ofrece:

- `block_on`: conduce un futuro no fío actual, instalando o contexto de conducción activo durante a entrada.
- `spawn` / `spawn_in`: coloca tarefas `!Send` no grupo de planificación do presente núcleo, devolvendo un `JoinHandle` agardable.
- `spawn_blocking`: pasa o peche bloqueante ao pouso de fíos de traballo de arranque perezoso do presente núcleo.
- `set_group_share` / `group_share`: axustar a cota xusta do grupo de planificación.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ler o conductor, as capacidadeis, o nivel e o mango de despertar do presente núcleo.
- `current_driver` / `try_current_driver`: recuperar internamente o conductor do núcleo actual.

### Multinúcleo e entradas de macro

`run_each` crea para cada núcleo un `Runtime` ligado, executa de forma simétrica o mesmo peche e recollé os resultados por orde de núcleo.

```rust
use hio_trait::Placement;

// 4 cores devolven cada un o seu índice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` reexportanse por [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) baixo a característica `macro`. O predeterminado é `mode = "master"`; con `mode = "each"`, cada núcleo executa unha copia e devólvese o valor do núcleo 0.

```rust
use std::io;

// Ensamblaxe en tempo de compilación dunha entrada de un só núcleo.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Niveis de hardware

`ProfilePreset` ten `Balanced`, `Latency`, `Throughput` e `LowMemory`. `Runtime::profile` devolve a profundidade do anel aceptada polo conductor, `poll_mode`, `napi`, `page_byte`, entre outros; as solicitudes rexeitadas polo núcleo aparecen co valor de retroceso, sen presentar o valor solicitado como feito.

### Reexportación de módulos

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` expoñen segundo a característica os tipos do crate correspondente. `hio::time` ofrece `sleep`, `timeout` e `interval`; `hio::topo` ofrece detección topolóxica, lista de cores dispoñíbeis e fixación de núcleo.

## Control por características

| Característica | Activada en conxunto          | Capacidade engadida                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predeterminada | `macro`                       | `Runtime`, aliaos de plataforma e entradas de macro |
| `macro`    | Ninguna                         | `#[hio::main]`, `#[hio::test]`                      |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ninguna                         | Primitivas de sincronización monocoro de `hio::sync` |
| `mesh`     | Ninguna                         | Planificación entre cores de `hio::mesh`             |
| `chan`     | `hio_chan/rt`                   | Canles bloqueantes e asíncronas de `hio::chan`       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Base de sockets de `hio::net`                        |
| `tcp`      | `net`                           | Fluxos TCP e escucha de `hio::tcp`                   |
| `udp`      | `net`                           | Datagramas e envíos masivos de `hio::udp`            |
| `uds`      | `net`                           | Sockets de dominio Unix de `hio::uds`                |
| `dns`      | `net`, `udp`, `sync`           | Analizador de `hio::dns`                             |
| `fs`       | Backend `fs`                    | Ficheiros asíncronos de `hio::fs`                    |
| `tls`      | `hio_tls/ktls`                  | Fluxos TLS de `hio::tls`                             |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Cliente HTTP de `hio::req`                           |
| `req-json` | `req`                           | Corpo de solicitude JSON                              |
| `signal`   | `hio_signal`                    | Fluxo de sinais de `hio::signal`                     |
| `shm`      | `chan`                          | Memoria compartida de `hio::shm`                     |
| `watch`    | Backend `watch`                 | Observación de directores e montaxes de `hio::watch` |
| `proc`     | Backend `proc`                  | Subprocesos de `hio::proc`                           |
| `tty`      | Backend `tty`                   | Información de terminal de `hio::tty`                |
| `ext`      | Extensións de `fs`, `net`      | Opcións de ficheiros e sockets estendidas            |
| `pass`     | `uds`                           | Pasaxe de descritores de dominio Unix                |
| `bare`     | `hio_bare`                      | Backend para hardware a baixo nivel                   |
| `full`     | Todos                           | Ensamblaxe completa                                  |

Con `target_os = "none"` só se permiten as fatías `bare`, `net`, `fs` e `watch`: o `Runtime` específico do anfitrión, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock` non están dispoñíbeis en hardware a baixo nivel; ao activalos emítese un diagnóstico claro mediante `compile_error!`.
