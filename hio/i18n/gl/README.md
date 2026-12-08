# hio

Fachada dun tempo de execución asíncrono dunha soa liña por núcleo. A aplicación só depende deste único crate; o backend da plataforma selecciónase estáticamente en compilación: Linux usa io_uring ou epoll, macOS usa kqueue, Windows usa IOCP e a plataforma bare-metal usa o anel de completación proporcionado pola placa.

O nome do paquete e o nome da biblioteca son ambos `hio`. Os símbolos de cableado como grupos de axustamento, etiquetas de tipo de canal e conversións kTLS márcanse como `#[doc(hidden)]`; os contratos de backend como `DriverCfg`, `PollMode`, etc., expóñense agora a través de `hio::r#trait`, e a superficie pública cumpre os módulos descritos a continuación.

Cada capa actívase segundo a necesidade: rede (TCP/UDP/UDS), ficheiros, DNS, TLS, cliente HTTP, sinais, temporizadores, planificación entre cores e canles. Non hai roubamento de traballo global nin estado compartido entre cores; cada núcleo ten o seu propio conductor, pouso de búferes e cola de tarefas, e a colaboración entre cores é exclusivamente mediante mensaxes e despertar.

## Características principais

- Dependencia única: a aplicación só escribe `use hio::...`; o backend e os paquetes de dominio móntanse estaticamente mediante características, e a elección de plataforma non recae en cada chamada.
- Exclusivo por núcleo: un `Runtime` conduce un núcleo, as tarefas non requiren `Send`, e o conductor, o pouso de búferes e as colas non cruzan fíos.
- Alías estáticas da plataforma: `PlatPlatform`, `PlatDriver` e `PlatTopo` ligan o sistema obxectivo en compilación e o código de negocios monomorfízase en función delas; `PlatWake` é o manipio de despertar que devolve `local_wake`.
- Niveis de hardware: `RuntimeBuilder` deduce a profundidade do anel, o modo de espera e o límite do pouso de bloqueo a partir dos predefinidos e a detección de hardware; `Runtime::profile` informa dos valores realmente efectivos.
- Entrada bimodal: `Runtime::block_on` impítese manualmente; `#[hio::main]` e `#[hio::test]` montan en tempo de compilación unha entrada monocore ou de multicore simétrico.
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
- `spawn` / `spawn_in`: encolan tarefas `!Send` no grupo de axustamento deste núcleo e devolven un `JoinHandle` agardable; os grupos de axustamento e os axustes de cota obtéñense de `hio::rt::tuning`.
- `spawn_blocking`: pasa o peche bloqueante ao pouso de fíos de traballo de arranque perezoso do presente núcleo.
- `set_group_share` / `group_share`: axustar a cota xusta do grupo de planificación.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ler o conductor, as capacidadeis, o nivel e o mango de despertar do presente núcleo.
- `current_driver` / `try_current_driver`: recuperar internamente o conductor do núcleo actual.

### Memorias fixas

`hio::fs` expón a lectura e escritura de memoria rexistrada xa implementada polo backend; a parte que invoca non necesita nomear os tipos de `io_uring`:

- `fixed_buf`: se o controlador actual suporta memoria rexistrada fixa; `epoll`, `kqueue` e IOCP devolven `false`, e a plataforma bare-metal non ofrece este conxunto de fachadas.
- `register_buf_li` / `unregister_buf_li`: rexistran un tramo de memoria contigua como memoria fixa; durante o rexistro, esta memoria non debe liberarse nin reasignarse.

Despois do rexistro, as operacións ordinarias `read_at` / `write_at` empregan automaticamente `READ_FIXED` / `WRITE_FIXED` cando a memoria cae por completo nun chan rexistrado; as memorias que quedan fóra continúan polo camiño ordinario. A transferencia fixa segue a levar a propiedade da memoria; cando se cancela o future, o controlador retén a memoria ata a súa completación, polo que non se precisan interfaces adicionais con apunts crus. Causa habitual do fallo do rexistro é o límite de memoria bloqueada do núcleo; nese caso `fixed_buf` segue sendo `true` e a parte que invoca debe decidir en función do valor devolto por `register_buf_li` se continúa rexistrando. `unregister_buf_li` é `unsafe`: hai que agardar a que todas as transferencias fixas se completan antes de desrexistrar.

### Multinúcleo e entradas de macro

`run_each` crea para cada núcleo un `Runtime` ligado, executa de forma simétrica o mesmo peche e recollé os resultados por orde de núcleo.

```rust
use hio_trait::Placement;

// 4 cores devolven cada un o seu índice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` reexportanse por [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) baixo a característica `macro`. Por defecto, `mode = "master"`; cando `mode = "each"`, cada core executa unha copia e devólvese o valor do core 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` expón os tipos do crate correspondente segundo a función. `hio::rt` proporciona `Runtime`, `CoreCtx`, `run_each` e alias de plataforma estáticos; o seu submódulo `tuning` expón os grupos de axendemento, o preacoplamento e o axuste do estado dos núcleos. `hio::r#trait` proporciona `DriverCfg`, `PollMode` e `SetupTier`, entre outros contratos do backend. `hio::time` proporciona `sleep`, `timeout` e `interval`; `hio::topo` proporciona detección da topoloxía, lista de núcleos dispoñibles e ligazón a núcleos. `hio::tcp` tamén proporciona `listen`, `listen_reused`, `connect` e `connect_host`; `hio::idle` baixo a función `idle-poll` proporciona `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on`; `hio::dns` baixo a función `tcp` reexporta `connect_happy` e `connect_happy_with`; `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` e `ktls_compiled`.

## Control por características

| Característica | Activada en conxunto          | Capacidade engadida                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predeterminada | `macro`                       | `Runtime`, aliaos de plataforma e entradas de macro |
| `macro`    | Ningún                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ningún                           | `hio::sync` primitivas de sincronización monocore    |
| `mesh`     | Ningún                           | `hio::mesh` planificación entre cores                |
| `chan`     | `hio_chan/rt`                   | `hio::chan` canles de bloqueo e asíncronas          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` base de sockets                            |
| `tcp`      | `net`                           | `hio::tcp` fluxos TCP e escoita                       |
| `idle-poll`| `tcp`, `hio_idle`               | Escucha por lotes de TCP ocioso de alta densidade en `hio::idle` (sen custo na ruta crítica habitual) |
| `udp`      | `net`                           | `hio::udp` datagramas e envío/recepción por lotes    |
| `uds`      | `net`                           | `hio::uds` sockets de dominio Unix                    |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analizador                                 |
| `fs`       | backend `fs`                    | `hio::fs` ficheiros asíncronos                        |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Fluxo TLS en `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` cliente HTTP                                |
| `req-json` | `req`                           | Corpo de solicitude JSON                              |
| `signal`   | `hio_signal`, `signal` do backend | Fluxo de sinais en `hio::signal`                                 |
| `shm`      | `chan`                          | `hio::shm` memoria compartida                         |
| `watch`    | backend `watch`                 | `hio::watch` monitorización de directorios e montaxes  |
| `proc`     | backend `proc`                  | `hio::proc` subprocesos                               |
| `tty`      | backend `tty`                   | `hio::tty` información do terminal                    |
| `ext`      | Extensións de `fs`, `net`      | Opcións de ficheiros e sockets estendidas            |
| `pass`     | `uds`                           | Pasaxe de descritores de dominio Unix                |
| `bare`     | `hio_bare`                      | backend de metal nu                                   |
| `full`     | Todos                           | Ensamblaxe completa                                  |

Con `target_os = "none"` só se permiten as fatías `bare`, `net`, `fs` e `watch`: o `Runtime` específico do anfitrión, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock` non están dispoñíbeis en hardware a baixo nivel; ao activalos emítese un diagnóstico claro mediante `compile_error!`.
