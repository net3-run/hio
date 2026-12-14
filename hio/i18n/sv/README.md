# hio

En fasad för en asynkron runtime med en tråd per kärna. Applikationer är endast beroende av denna crate, och plattformsbackenden väljs statiskt vid kompilering: på Linux används io_uring eller epoll, på macOS kqueue, på Windows IOCP och på bare metal den completion ring som kortet tillhandahåller.

Både paketnamnet och biblioteksnamnet är `hio`. Kopplingssymboler som schemaläggningsgrupper, etiketter för kanaltyper och kTLS-konverteringar är markerade med `#[doc(hidden)]`; backend-kontrakt som `DriverCfg` och `PollMode` exponeras i stället via `hio::r#trait`, och den publika ytan definieras av modulerna nedan.

Each layer is enabled on demand: networking (TCP/UDP/UDS), files, DNS, TLS, HTTP client, signals, timers, cross-core scheduling and channels. There is no global work stealing and no cross-core shared state; each core owns its own driver, buffer pool, and task queue, and cross-core coordination happens only through messages and wake-ups.

## Key features

- Endast ett beroende: Applikationen skriver enbart `use hio::...`, bakändar och domänpaket assemblas statiskt via features, plattformsval görs inte per anrop.
- Per-core exclusivity: one `Runtime` drives one core; tasks are not required to be `Send`; the driver, buffer pool, and queue never cross threads.
- Statiska plattformsalias: `PlatPlatform`, `PlatDriver` och `PlatTopo` binds till målsystemet vid kompilering, och affärskoden monomorfiseras utifrån detta; `PlatWake` är väckarhandtaget som returneras av `local_wake`.
- Hardware presets: `RuntimeBuilder` derives ring depth, wait strategy, and blocking pool ceiling from the preset and hardware probing; `Runtime::profile` reports the values actually in effect.
- Inngång i två lägen: `Runtime::block_on` drivs manuellt, `#[hio::main]` och `#[hio::test]` assemblerar en singelkärnig eller symmetrisk flerkärnig inngång vid kompilering.
- Orthogonal features: networking, files, DNS, TLS, HTTP, signals, channels, and cross-core mesh are each gated independently; disabled layers do not enter the dependency graph.
- Bare-metal façade: under `target_os = "none"`, compiles with `#![no_std]` + `alloc`; domain types are retained while the host-only `Runtime` is removed.

## Usage and interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Build a single-core runtime; the event loop is bound to the current thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks need not be Send; single-threaded state such as Rc and RefCell can be captured.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` builds with the default configuration; use `RuntimeBuilder` when specifying a backend, preset, or CPU affinity.

- `RuntimeBuilder::new`: defaults to `Backend::Auto`, `ProfilePreset::Balanced`, with no CPU pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, or `Iocp`; specifying a loop unsupported on the current platform causes `build` to return `Unsupported`.
- `preset` / `profile`: select a preset, or install a derived `HardwareProfile` directly.
- `pin_cpu` / `pin_li` / `numa_local`: bind to a single logical core, a set of cores, or the nearest NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: timer-wheel tick and ring geometry.
- `build`: creates the `Runtime`; poll or registration requests rejected by the kernel fall back, and `profile` reports the actual values.

`Runtime` provides:

- `block_on`: drives a future on the current thread, installing an active driver context for its duration.
- `spawn` / `spawn_in`: lägger `!Send`-uppgifter i kö i den aktuella kärnans schemaläggningsgrupp och returnerar en `JoinHandle` som kan avvaktas; schemaläggningsgrupper och reglage för justering av andelar hämtas från `hio::rt::tuning`.
- `spawn_blocking`: hands a blocking closure to this core's lazily started worker thread pool.
- `set_group_share` / `group_share`: adjust the fair share of the scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: read this core's driver, capabilities, preset, and wake handle.
- `current_driver` / `try_current_driver`: retrieve the current core's driver from within the runtime.

### Signaler och Ctrl+C

`hio::signal` exponerar signalledningar, engångsväntan, omstart och stängningslatchar, samt en implicit Ctrl+C-ingång bunden till den aktuella körningen. `ShutdownFlag` registrerar Ctrl+C (`watch_ctrl_c_shutdown` inkluderar även Unix `SIGTERM`) i en latch som kan delas mellan kärnor. En ramcykel som inte kan vänta behöver bara polla `hit` mellan ramar.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Anrop utanför körningen returnerar ett fel istället för att falldas till false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Återställ terminalen, skriv ut en sammanfattning och avsluta.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: skapa latch, polla, läsa signaltyp, manuell inställning och återställning.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: lyssna på Ctrl+C respektive stängningssignal i den aktuella körningen, registrera leveransen i en befintlig latch och returnera backendens `SignalWatch`; anrop utanför körningen returnerar ett fel.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: kör en callback en gång vid första leveransen; uppgiften tillhör fortfarande den aktuella körningen.

När `SignalWatch` kasseras frigörs endast handtaget; lyssningsuppgiften lever kvar tillsammans med körningen. Anropa dess `abort` om avbrytning behövs.

### Fasta buffertar

`hio::fs` exponerar läsning och skrivning med registrerade buffertar som redan implementerats av backenden, så anroparen behöver inte referera till några `io_uring`-typer:

- `fixed_buf`: anger om den aktuella drivrutinen använder fasta registrerade buffertar; `epoll`, `kqueue` och IOCP returnerar `false`, och för bare metal tillhandahålls inte denna uppsättning fasad-API:er.
- `register_buf_li` / `unregister_buf_li`: registrerar ett sammanhängande minnesområde som fast buffert; minnesområdet får inte frigöras eller omallokeras medan det är registrerat.

Efter registreringen växlar vanliga anrop till `read_at` / `write_at` automatiskt till `READ_FIXED` / `WRITE_FIXED` när hela bufferten ligger inom en registrerad plats, medan buffertar som ligger utanför fortsätter att använda den vanliga vägen. Fasta överföringar innebär fortfarande att ägarskapet av bufferten följer med, och om en future avbryts behåller drivrutinen bufferten tills överföringen har slutförts. Därför behövs inget ytterligare gränssnitt med råa pekare. En vanlig orsak till att registreringen misslyckas är kärnans gräns för låst minne; `fixed_buf` är då fortfarande `true`, och anroparen bör utifrån returvärdet från `register_buf_li` avgöra om registreringen ska fortsätta. `unregister_buf_li` är `unsafe`: avregistrering får först ske när alla fasta överföringar har slutförts.

### Multi-core and macro entry

`run_each` creates a pinned `Runtime` for each core, runs the same closure symmetrically, and collects results in core order.

```rust
use hio_trait::Placement;

// 4 cores each return their own index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` och `#[hio::test]` återexporteras av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under funktionen `macro`. Standard är `mode = "master"`; vid `mode = "each"` körs en instans per kärna och värdet från kärna 0 returneras.

```rust
use std::io;

// Assembles a single-core entry point at compile time.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-server

När funktionen `srv` är aktiverad binders `hio::srv` `hio_srv` till den aktuella plattformens drivrutin och tillhandahåller `Server::bind` och `with_ctrl_c` som implicit hämtar den aktuella körningen:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Lyssningsadressen binds till körningens kärna; Ctrl+C-latchen installeras samtidigt.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: binder till den aktuella körningens kärna, en explicit nätverkskärna eller en redan lyssnande socket.
- `with_ctrl_c`: installerar en Ctrl+C-/`SIGTERM`-övervakning som endast aktiveras en gång av `serve`, vilket motsvarar att skicka med `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: hämta den drivrutinsparametrar-explicita `hio_srv::Server`.
- `with_tls` och `serve_h3` introduceras respektive av funktionerna `srv-tls` och `srv-h3`.

### Hardware presets

`ProfilePreset` offers `Balanced`, `Latency`, `Throughput`, and `LowMemory`. `Runtime::profile` returns the ring depth, `poll_mode`, `napi`, `page_byte`, and so on actually accepted by the driver; requests rejected by the kernel appear as fallback values rather than the requested ones.

### Module re-exports

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` och `hio::tty` exponerar motsvarande typer från crate'en baserat på respektive funktion. `hio::rt` tillhandahåller `Runtime`, `CoreCtx`, `run_each` samt statiska plattformalias (inkl. `PlatWake`); dess `tuning`-undermodul exponerar justering av schemaläggningsgrupper, preemption och kärntillstånd. `hio::r#trait` tillhandahåller backendkontrakt som `DriverCfg`, `PollMode` och `SetupTier`. `hio::time` tillhandahåller `sleep`, `timeout`, `interval`, `TimerSlot` samt läsning av väggklockan. `hio::slab` kompletterar med omexporterade invasiva länklistor, `WakerSlot`, `WeakHookList` och uppskjuten kö. `hio::buf` kompletterar med omexporterad `ManagedBuf` och poolade kopieringsprimitiver. `hio::sync` innehåller `watch`-broadcastkanalen. `hio::topo` tillhandahåller topologidetektering, lista över tillgängliga kärnor och kärnbindning. `hio::tcp` tillhandahåller dessutom `listen`, `listen_reused`, `connect` och `connect_host`. `hio::idle` tillhandahåller, under funktionen `idle`, `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` och `idle_set_on`. `hio::dns` omexporterar, under funktionen `tcp`, `connect_happy` och `connect_happy_with`. `hio::tls` omexporterar `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` och `ktls_compiled`. `hio::cert` aggregerar och omexporterar, under funktionen `cert`, `hio_cert` och `hio_cert_trait`. `hio::signal` tillhandahåller dessutom `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` och `watch_ctrl_c*`. Trådkontextåtkomstare och wake-up-hooks hämtas enhetligt från crate-roten: `current_driver`, `current_net_core`, `current_resolver` (samt dess `try_`-former) och `register_wake_hook` / `unregister_wake_hook`.

## Feature gating

| Feature    | Implies                         | Added capability                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard       | `macro`, `epoll`, `uring`       | `Runtime`, plattformsaliaser, makroingångar och standardhändelseloop            |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` singelkärniga synkroniseringsprimitiver |
| `mesh`     | Ingen                           | `hio::mesh` schemaläggning mellan kärnor             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blockerande och asynkrona kanaler        |
| `net`      | Bakände `net`                  | `hio::net` socketgrunden                             |
| `tcp`      | `net`                           | `hio::tcp` TCP-strömmar och lyssnare                 |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` högdensitetsbatchlyssning för inaktiv TCP (noll overhead på den normala heta sökvägen) |
| `udp`      | `net`                           | `hio::udp` datagram och partierad sänd-/mottagning   |
| `uds`      | `net`                           | `hio::uds` Unix-domänsocketar                        |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                  |
| `fs`       | Bakände `fs`                   | `hio::fs` asynkrona filer                            |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` TLS-strömmar i användarläge                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` dynamisk certifikatcache och laddningskontrakt per kärna               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Valfri kärnTLS-avlastning efter handskakning                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON request bodies                                   |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP-server                              |
| `srv-mw`   | `srv`                          | `hio::srv` allmänna HTTP-middleware                          |
| `srv-tls`  | `srv`, `tls`                   | Server-side TLS handshake                            |
| `srv-h2`   | `srv`                           | HTTP/2-server                                         |
| `srv-h3`   | `srv-tls`, `udp`               | HTTP/3-server                                         |
| `srv-cert` | `srv-tls`, `cert`              | TLS-server med dynamisk certifikatlösning baserat på SNI                      |
| `signal`   | `hio_signal`、backend-`signal`     | `hio::signal` signalström                                 |
| `shm`      | `hio_queue`                     | `hio::shm` delat minne                               |
| `watch`    | Bakände `watch`                | `hio::watch` katalog- och monteringsövervakning      |
| `proc`     | Bakände `proc`                 | `hio::proc` underprocesser                           |
| `tty`      | Bakände `tty`                  | `hio::tty` terminalinformation                       |
| `ext`      | `hio_fs`                       | `hio_fs::ext` bekväma funktioner för filsystemsextensioner |
| `bare`     | `hio_bare`                      | Brutenmaskinsbakände                                 |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Innehåller `srv-h2`/`srv-h3`/`srv-cert`, exkluderar `mock` och `bare` |

På `target_os = "none"` kan `bare`-, `net`-, `fs`-, `watch`-, `proc`-, `tty`- och `shm`-snitten kompileras; den värdspecifika `Runtime`-typen samt `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` och andra värdlager är inte tillgängliga – aktiveras de leder det till kompilationsfel (`unresolved import` eller saknad `std`).
