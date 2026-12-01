# hio

Asynkron runtime-fasade pr. core. Applikationen afhænger kun af denne ene crate; platformbæget valges statisk i kompilingsfasen: Linux bruger io_uring eller epoll, macOS bruger kqueue, Windows bruger IOCP, og baremetal bruger det afslutningsrings-interface, som kortet leverer.

Hver lag aktiveres efter behov: netværk (TCP/UDP/UDS), filer, DNS, TLS, HTTP-klient, signaler, timer, scheduling tværs kerner og kanaler. Der er ingen global work-stealing og ingen delt tilstand mellem kerne; hver core har sin egen driver, bufferpool og opgavestak, og kommunikationen tværs kerner sker udelukkende via beskeder og wake-up.

## Centrale egenskaber

- Én enkelt afhængighed: Applikationen skriver kun `use hio::...`, backend og domænpakker samles statisk via features, og platformvalg foretages ikke ved hvert opkald.
- Udelukkende pr. core: En `Runtime` driver én core; opgaver kræver ikke `Send`, og driver, bufferpool og køer deles ikke tværs tråde.
- Statiske platform-aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo` og `PlatWake` binder til målplatformen i kompilingsfasen, hvorefter forretningskoden monomorfiseres ud fra dette.
- Hardware-niveauer: `RuntimeBuilder` udleder ringdybde, ventemetode og maksimum for blokerende pool ud fra forudindstillinger og hardware-detektion; `Runtime::profile` rapporterer de faktiske aktive værdier.
- Dobbelt indgangspunkt: `Runtime::block_on` drives manuelt; `#[hio::main]` og `#[hio::test]` konfigurerer ved kompileringstid et enkelt- eller symmetrisk multikernet-indgangspunkt.
- Ortogonale features: Netværk, filer, DNS, TLS, HTTP, signaler, kanaler og kernenetværks-grid er hver især gate-kontrolleret; inaktive lag indgår ikke i afhængighedsgrafen.
- Baremetal-fasade: Med `target_os = "none"` kompiles med `#![no_std]` + `alloc`, hvor domænetyper bevares, mens den værtsspecifikke `Runtime` udelades.

## Brug og interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bygger en single-core-runtime; eventloop er bundet til den aktuelle tråd.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Opgaver kræver ikke Send; kan fange single-threaded-tilstand som Rc og RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core-runtime

`Runtime::new` bygger med standardkonfiguration; brug `RuntimeBuilder`, hvis du skal angive backend, niveau eller core-binding.

- `RuntimeBuilder::new`: Standard er `Backend::Auto`, `ProfilePreset::Balanced` uden core-binding.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` og `Iocp`; hvis en loop, der ikke understøttes af den aktuelle platform, angives, returneres `Unsupported` fra `build`.
- `preset` / `profile`: Vælg niveau eller installer direkte et udledt `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: Binder til en enkelt logisk core, en gruppe kerner eller det nærmeste NUMA-node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: Timer-hjulsgrad og ringgeometri.
- `build`: Opretter `Runtime`; polling eller registrering, der afvises af kernen, faldes tilbage, og `profile` rapporterer ærligt.

`Runtime` tilbyder:

- `block_on`: Driver en future på den aktuelle tråd og installerer aktiv driver-kontekst under eksekveringen.
- `spawn` / `spawn_in`: Indsætter `!Send`-opgaver i kernens scheduling-gruppe og returnerer et ventbart `JoinHandle`.
- `spawn_blocking`: Overleverer blokerende closures til kernens lazy-init'de worker-trådpool.
- `set_group_share` / `group_share`: Justerer den retfærdige andel for scheduling-gruppen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Læs kernens driver, evner, niveau og wake-up-håndtag.
- `current_driver` / `try_current_driver`: Hent den aktuelle cores driver fra runtime-internt.

### Multicore og makroindgang

`run_each` opretter en bundet `Runtime` pr. core, kører symmetrisk på samme closure og samler resultaterne i kerne-rækkefølge.

```rust
use hio_trait::Placement;

// 4 kerner returnerer hver deres indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` reekporteres af [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under featuren `macro`. Standardværdien er `mode = "master"`; ved `mode = "each"` kører hver ker sin egen kopi, og værdien fra ker 0 returneres.

```rust
use std::io;

// Statisk samlet single-core-indgang i kompilingsfasen.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware-niveauer

`ProfilePreset` omfatter `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` returnerer den ringdybde, `poll_mode`, `napi`, `page_byte` m.m., som driveren faktisk accepterede; forespørgsler afvist af kernen fremstår som fallback-værdier, og de anmodede værdier hævdes ikke som faktiske.

### Module re-eksport

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer de tilsvarende crate-types via features. `hio::time` tilbyder `sleep`, `timeout` og `interval`; `hio::topo` tilbyder topologidetektion, tilgængelig kerliste og kerbinding.

## Feature-gate

| Feature    | Samtidig aktivering            | Tilføjet evne                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard   | `macro`                         | `Runtime`, platform-aliases og makroindgang          |
| `macro`    | ingen                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ingen                              | `hio::sync` enkeltkernede synkroniseringsprimitiver                             |
| `mesh`     | ingen                              | `hio::mesh` tværkern-skeulering                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokerende og asynkrone kanaler                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                      | `hio::net` socket-underlag                                |
| `tcp`      | `net`                           | `hio::tcp` TCP-strømme og lyttere                              |
| `udp`      | `net`                           | `hio::udp` datagrammer og batch afsendelse/modtagelse                          |
| `uds`      | `net`                           | `hio::uds` Unix-domænesocket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                       | `hio::fs` asynkrone filer                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-strømme                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-anmodningskroppe                                 |
| `signal`   | `hio_signal`                    | `hio::signal` signalstrøm                                 |
| `shm`      | `chan`                          | `hio::shm` delt hukommelse                                  |
| `watch`    | backend `watch`                    | `hio::watch` katalog- og mount-overvågning                          |
| `proc`     | backend `proc`                     | `hio::proc` dattersprocesser                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminalinformation                                  |
| `ext`      | `fs`, `net`-udvidelser         | Udvidede fil- og sokkeloptioner                       |
| `pass`     | `uds`                           | Unix-domæne-deskriptorvideregelse                     |
| `bare`     | `hio_bare`                      | bare-metal-backend                                             |
| `full`     | Alle                            | Fuldt udstyret                                       |

`target_os = "none"` tillader kun `bare`, `net`, `fs` og `watch`-slice: Værtsspecifikke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` er ikke tilgængelige i baremetal; aktivering medfører en eksplicit diagnostic via `compile_error!`.
