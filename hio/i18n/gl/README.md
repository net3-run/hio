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

### Sinais e Ctrl+C

`hio::signal` expón o fluxo de sinais, a espera dunha soa vez, a recarga e a tranca de peche, así como a entrada de Ctrl+C vinculada implicitamente ao tempo de execución actual. `ShutdownFlag` rexistra Ctrl+C (`watch_ctrl_c_shutdown` inclúe tamén `SIGTERM` de Unix) nunha tranca compartible entre núcleos; os bucles de fotogramas que non poden esperar só necesitan consultar `hit` entre cada par de fotogramas.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Chamar fóra do tempo de execución devolve un erro; xa non se converte en false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Restaura a terminal, imprime un resumo e sae.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: crean a tranca, consultan, leen o tipo de sinal e establecen ou reinician manualmente.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: escoitan, respectivamente, Ctrl+C e os sinais de peche no tempo de execución actual, rexistran as entregas na tranca existente e devolven o `SignalWatch` do backend; chamar fóra do tempo de execución devolve un erro.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: executan unha función de retorno unha soa vez na primeira entrega; a tarefa segue pertencendo ao tempo de execución actual.

Cando se descarta `SignalWatch`, só se libera o manexo; a tarefa de escoita permanece viva co tempo de execución. Para cancelala, chámase ao seu `abort`.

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

### Servidor HTTP

Tras activar a característica `srv`, `hio::srv` fixa `hio_srv` ao controlador da plataforma actual e ofrece `Server::bind` e `with_ctrl_c` que obteñen implicitamente o tempo de execución actual:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // A dirección de escoita vincúlase ao núcleo do tempo de execución, e a tranca de Ctrl+C instálase con el.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: vinculan o núcleo do tempo de execución actual, un núcleo de rede explícito ou un zócalo xa en escoita.
- `with_ctrl_c`: instala unha supervisión de Ctrl+C / `SIGTERM` que `serve` activa só unha vez; equivale a pasar `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: recuperan o `hio_srv::Server` cuxos parámetros do controlador son explícitos.
- `with_tls` e `serve_h3` introdúcense mediante as características `srv-tls` e `srv-h3`, respectivamente.

### Niveis de hardware

`ProfilePreset` ten `Balanced`, `Latency`, `Throughput` e `LowMemory`. `Runtime::profile` devolve a profundidade do anel aceptada polo conductor, `poll_mode`, `napi`, `page_byte`, entre outros; as solicitudes rexeitadas polo núcleo aparecen co valor de retroceso, sen presentar o valor solicitado como feito.

### Reexportación de módulos

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` expoñen os tipos do crate correspondente segundo as súas características. `hio::rt` ofrece `Runtime`, `CoreCtx`, `run_each` e alias estáticos de plataforma (incluído `PlatWake`); o seu submódulo `tuning` expoñe grupos de planificación, preempción e axuste do estado dos núcleos; `hio::r#trait` ofrece contratos de backend como `DriverCfg`, `PollMode` e `SetupTier`. `hio::time` ofrece `sleep`, `timeout`, `interval`, `TimerSlot` e lectura do reloxo de parede; `hio::slab` engade a reexportación de listas encadeadas intrusivas, `WakerSlot`, `WeakHookList` e colas diferidas; `hio::buf` engade a reexportación de `ManagedBuf` e primitivas de copia con pool; `hio::sync` inclúe o canal de difusión `watch`; `hio::topo` ofrece detección de topoloxía, lista de núcleos dispoñibles e fijación a núcleos. `hio::tcp` tamén ofrece `listen`, `listen_reused`, `connect` e `connect_host`; `hio::idle`, coa característica `idle`, ofrece `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on`; `hio::dns`, coa característica `tcp`, reexporta `connect_happy` e `connect_happy_with`; `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` e `ktls_compiled`; `hio::cert`, coa característica `cert`, agrega e reexporta `hio_cert` e `hio_cert_trait`; `hio::signal` tamén ofrece `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` e `watch_ctrl_c*`. Os accesorios do contexto de fío e os ganchos posteriores ao espertar obtéñense de maneira unificada desde a raíz do crate: `current_driver`, `current_net_core`, `current_resolver` (e as súas formas `try_`) xunto con `register_wake_hook` e `unregister_wake_hook`.

## Control por características

| Característica | Activada en conxunto          | Capacidade engadida                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predeterminado | `macro`, `epoll`, `uring` | `Runtime`, alias da plataforma, entradas de macros e bucle de eventos predeterminado |
| `macro`    | Ningún                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ningún                           | `hio::sync` primitivas de sincronización monocore    |
| `mesh`     | Ningún                           | `hio::mesh` planificación entre cores                |
| `chan`     | `hio_chan/rt`                   | `hio::chan` canles de bloqueo e asíncronas          |
| `net`      | backend `net`                   | `hio::net` base de sockets                            |
| `tcp`      | `net`                           | `hio::tcp` fluxos TCP e escoita                       |
| `idle` | `tcp`, `hio_tcp/idle` | `hio::idle`: escoita por lotes de TCP ociosos de alta densidade (sen sobrecarga na ruta en quente normal) |
| `udp`      | `net`                           | `hio::udp` datagramas e envío/recepción por lotes    |
| `uds`      | `net`                           | `hio::uds` sockets de dominio Unix                    |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analizador                                 |
| `fs`       | backend `fs`                    | `hio::fs` ficheiros asíncronos                        |
| `tls` | `hio_tls`, `hio_req?/tls` | `hio::tls`: fluxos TLS en espazo de usuario |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Contrato de caché e carga dinámica de certificados por núcleo en `hio::cert`               |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Desencarga opcional de TLS ao kernel tras a apreita de mans |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` cliente HTTP                                |
| `req-json` | `req`                           | Corpo de solicitude JSON                              |
| `srv` | `hio_srv`, `tcp`, `signal` | `hio::srv`: servidor HTTP |
| `srv-mw` | `srv` | `hio::srv`: middleware HTTP xeral |
| `srv-tls`  | `srv`, `tls`                   | Poza TLS do servidor                                 |
| `srv-h2`   | `srv`                           | Servidor HTTP/2                                      |
| `srv-h3`   | `srv-tls`, `udp`               | Servidor HTTP/3                                      |
| `srv-cert` | `srv-tls`, `cert`              | Servidor TLS que resolve dinamicamente certificados segundo SNI                      |
| `signal`   | `hio_signal`, `signal` do backend | Fluxo de sinais en `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Memoria compartida de `hio::shm`                     |
| `watch`    | backend `watch`                 | `hio::watch` monitorización de directorios e montaxes  |
| `proc`     | backend `proc`                  | `hio::proc` subprocesos                               |
| `tty`      | backend `tty`                   | `hio::tty` información do terminal                    |
| `ext`      | `hio_fs`                       | Funcións convenientes da extensión do sistema de ficheiros `hio_fs::ext` |
| `bare`     | `hio_bare`                      | backend de metal nu                                   |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inclúe `srv-h2`/`srv-h3`/`srv-cert`; exclúe `mock` e `bare` |

Con `target_os = "none"` pódense compilar os cortes `bare`, `net`, `fs`, `watch`, `proc`, `tty` e `shm`; o `Runtime` específico do host, así como `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` e outros elementos da capa do host, non están dispoñibles; ao activalos, non se poden compilar (`unresolved import` ou falta de `std`).
