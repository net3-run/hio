# hio

De façade van een asynchrone runtime met één thread per kern. De applicatie is alleen afhankelijk van deze ene crate; de platform-backend wordt tijdens de compilatie statisch geselecteerd: Linux gebruikt io_uring of epoll, macOS gebruikt kqueue, Windows gebruikt IOCP en bare metal gebruikt de completion-ring die door het bord wordt geleverd.

De pakketnaam en de bibliotheeknaam zijn beide `hio`. Koppelsymbolen zoals scheduling-groepen, kanaalsoort-labels en kTLS-conversies zijn gemarkeerd als `#[doc(hidden)]`; backend-contracten zoals `DriverCfg` en `PollMode` worden nu via `hio::r#trait` blootgelegd, en het publieke oppervlak wordt bepaald door de volgende modules.

Each layer is enabled on demand: network (TCP/UDP/UDS), files, DNS, TLS, HTTP client, signals, timers, cross-core scheduling and channels. No global work stealing, no cross-core shared state; each core owns its own driver, buffer pool and task queue; cross-core coordination happens only through messages and wake-ups.

## Core features

- Enkele afhankelijkheid: de applicatie schrijft alleen `use hio::...`; de back-end en domeinpakketten worden statisch geassembleerd via features, en de platformkeuze wordt niet per aanroep bepaald.
- Per-core exclusive: one `Runtime` drives one core, tasks do not require `Send`; driver, buffer pool and queues never cross threads.
- Statische platform-aliassen: `PlatPlatform`, `PlatDriver` en `PlatTopo` binden tijdens de compilatie aan het doelsysteem, en bedrijfscode monomorfiseert op basis daarvan; `PlatWake` is de wake-handle die door `local_wake` wordt geretourneerd.
- Hardware profiles: `RuntimeBuilder` derives ring depth, wait mode and blocking pool limits from presets and hardware probing; `Runtime::profile` reports the values actually in effect.
- Tweemodale ingang: `Runtime::block_on` wordt handmatig aangedreven; `#[hio::main]` en `#[hio::test]` assembleren op compileertijd een single-core- of symmetrische multicore-ingang.
- Orthogonal features: network, files, DNS, TLS, HTTP, signals, channels and cross-core mesh are each independently gated; unenabled layers do not enter the dependency graph.
- Bare-metal façade: compiles with `#![no_std]` + `alloc` under `target_os = "none"`, retains domain types, removes the host-only `Runtime`.

## Usage and interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Build a single-core runtime, event loop bound to the current thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks need not be Send; they can capture single-threaded state such as Rc and RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` builds with default configuration; use `RuntimeBuilder` when you need to specify a backend, profile or core pinning.

- `RuntimeBuilder::new`: defaults to `Backend::Auto`, `ProfilePreset::Balanced`, no core pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` and `Iocp`; specifying a loop unsupported on the current platform causes `build` to return `Unsupported`.
- `preset` / `profile`: select a profile tier, or install a derived `HardwareProfile` directly.
- `pin_cpu` / `pin_li` / `numa_local`: bind to a single logical core, a set of cores, or the nearest NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: timer-wheel tick and ring geometry.
- `build`: creates the `Runtime`; kernel-rejected polling or registrations fall back and are faithfully reported by `profile`.

`Runtime` provides:

- `block_on`: drives a future on the current thread, installing the active driver context for its duration.
- `spawn` / `spawn_in`: plaatsen `!Send`-taken in de scheduling-groep van de huidige kern en retourneren een awaitbare `JoinHandle`; de scheduling-groep en share-tuning-onderdelen worden uit `hio::rt::tuning` verkregen.
- `spawn_blocking`: hands a blocking closure to this core's lazily started worker thread pool.
- `set_group_share` / `group_share`: adjust the fair share of a scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: read this core's driver, capabilities, profile and wake handles.
- `current_driver` / `try_current_driver`: retrieve the current core's driver from within the runtime.

### Vaste buffers

`hio::fs` biedt de reeds door de backend geïmplementeerde read/write van geregistreerde buffers aan, zonder dat de aanroeper het `io_uring`-type hoeft te benoemen:

- `fixed_buf`: of de huidige driver geregistreerde buffers vastzet; `epoll`, `kqueue` en IOCP retourneren `false`, bare metal biedt deze set façades niet.
- `register_buf_li` / `unregister_buf_li`: registreert een aaneengesloten stuk geheugen als vaste buffer; tijdens de registratie mag dit geheugen niet worden vrijgegeven of opnieuw worden toegewezen.

Na registratie schakelen gewone `read_at` / `write_at` automatisch over op `READ_FIXED` / `WRITE_FIXED` wanneer de buffer in zijn geheel binnen een registratieslot valt; buffers die erbuiten vallen, blijven het gewone pad volgen. Vaste overdrachten dragen nog steeds het eigendom van de buffer met zich mee; wanneer de future wordt geannuleerd, houdt de driver de buffer tot de voltooiing vast, waardoor er geen extra interface met ruwe pointers nodig is. Een veelvoorkomende oorzaak van een mislukte registratie is de locked-memory-limiet van de kernel; in dat geval blijft `fixed_buf` `true`, en de aanroeper moet op basis van de retourwaarde van `register_buf_li` beslissen of hij door wil gaan met registreren. `unregister_buf_li` is `unsafe`: deregistratie mag pas gebeuren nadat alle vaste overdrachten zijn voltooid.

### Multi-core and macro entry points

`run_each` creates a pinned `Runtime` for each core, runs the same closure symmetrically, and collects results in core order.

```rust
use hio_trait::Placement;

// 4 cores each return their own index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` en `#[hio::test]` worden door [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) onder de `macro`-feature her-exporteerd. Standaard is `mode = "master"`; bij `mode = "each"` draait elke core een eigen instantie en wordt de waarde van core 0 teruggegeven.

```rust
use std::io;

// Assemble a single-core entry point at compile time.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware profiles

`ProfilePreset` has `Balanced`, `Latency`, `Throughput` and `LowMemory`. `Runtime::profile` returns the ring depth, `poll_mode`, `napi`, `page_byte` etc. actually accepted by the driver; kernel-rejected requests appear as fallback values, not the requested values stated as fact.

### Module re-exports

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` en `hio::tty` maken per feature de typen van het desbetreffende crate beschikbaar. `hio::rt` biedt `Runtime`, `CoreCtx`, `run_each` en statische platformaliassen; het submodul `tuning` stelt schedulinggroepen, preëmptie en core-toestandafstelling beschikbaar. `hio::r#trait` biedt backendcontracten zoals `DriverCfg`, `PollMode` en `SetupTier`. `hio::time` biedt `sleep`, `timeout` en `interval`; `hio::topo` biedt topologieonderzoek, een lijst met beschikbare cores en core-binding. `hio::tcp` biedt aanvullend `listen`, `listen_reused`, `connect` en `connect_host`; `hio::idle` biedt onder de `idle-poll`-feature `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` en `idle_set_on`; `hio::dns` herexporteert onder de `tcp`-feature `connect_happy` en `connect_happy_with`; `hio::tls` herexporteert `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` en `ktls_compiled`.

## Feature gating

| Feature    | Enables                         | New capabilities                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, platform aliases and macro entry points   |
| `macro`    | geen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | geen                           | `hio::sync` single-core synchronisatieprimitives     |
| `mesh`     | geen                           | `hio::mesh` cross-core scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende en asynchrone kanalen       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | back-end `net`                  | `hio::net` socket-basis                              |
| `tcp`      | `net`                           | `hio::tcp` TCP-streams en listening                  |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` idle TCP batchluisteren met hoge dichtheid (geen overhead op de reguliere hot path) |
| `udp`      | `net`                           | `hio::udp` datagrams en batch verzenden/ontvangen    |
| `uds`      | `net`                           | `hio::uds` Unix-domain sockets                       |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                  |
| `fs`       | back-end `fs`                   | `hio::fs` asynchrone bestanden                       |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS-stroom                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-client                               |
| `req-json` | `req`                           | JSON request bodies                                    |
| `signal`   | `hio_signal`, backend `signal`  | `hio::signal` signaalstroom                          |
| `shm`      | `chan`                          | `hio::shm` gedeeld geheugen                          |
| `watch`    | back-end `watch`                | `hio::watch` directory- en mount-wachters            |
| `proc`     | back-end `proc`                 | `hio::proc` subprocessen                              |
| `tty`      | back-end `tty`                  | `hio::tty` terminalinformatie                         |
| `ext`      | `fs`, `net` extensions          | Extended file and socket options                      |
| `pass`     | `uds`                           | Unix domain descriptor passing                          |
| `bare`     | `hio_bare`                      | bare-metal back-end                                   |
| `full`     | All                             | Full assembly                                          |

`target_os = "none"` only allows the `bare`, `net`, `fs` and `watch` slices: host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` and `mock` are unavailable on bare-metal; enabling them produces a clear diagnostic via `compile_error!`.
