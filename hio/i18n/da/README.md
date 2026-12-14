# hio

Enkelttrådet asynkron runtime-facade pr. kerne. Applikationen afhænger kun af denne ene crate, og platform-backenden vælges statisk ved kompileringstidspunktet: Linux bruger io_uring eller epoll, macOS bruger kqueue, Windows bruger IOCP, og bare metal bruger den completion-ring, som boardet tilbyder.

Pakkenavnet og biblioteksnavnet er begge `hio`. Scheduleringsgrupper, kanaltype-tags og wiring-symboler som kTLS-transformationer er markeret som `#[doc(hidden)]`; backend-kontrakter som `DriverCfg` og `PollMode` eksponeres i stedet via `hio::r#trait`, og den offentlige overflade følger modulerne nedenfor.

Hver lag aktiveres efter behov: netværk (TCP/UDP/UDS), filer, DNS, TLS, HTTP-klient, signaler, timer, scheduling tværs kerner og kanaler. Der er ingen global work-stealing og ingen delt tilstand mellem kerne; hver core har sin egen driver, bufferpool og opgavestak, og kommunikationen tværs kerner sker udelukkende via beskeder og wake-up.

## Centrale egenskaber

- Én enkelt afhængighed: Applikationen skriver kun `use hio::...`, backend og domænpakker samles statisk via features, og platformvalg foretages ikke ved hvert opkald.
- Udelukkende pr. core: En `Runtime` driver én core; opgaver kræver ikke `Send`, og driver, bufferpool og køer deles ikke tværs tråde.
- Statiske platformaliasser: `PlatPlatform`, `PlatDriver` og `PlatTopo` bindes til målsystemet ved kompileringstidspunktet, og applikationskoden bliver dermed monomorfiseret; `PlatWake` er det wake-håndtag, som `local_wake` returnerer.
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
- `spawn` / `spawn_in`: sætter `!Send`-opgaver i kø i denne kernes scheduleringsgruppe og returnerer et awaitbart `JoinHandle`; scheduleringsgrupper og komponenter til tuning af andele hentes fra `hio::rt::tuning`.
- `spawn_blocking`: Overleverer blokerende closures til kernens lazy-init'de worker-trådpool.
- `set_group_share` / `group_share`: Justerer den retfærdige andel for scheduling-gruppen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Læs kernens driver, evner, niveau og wake-up-håndtag.
- `current_driver` / `try_current_driver`: Hent den aktuelle cores driver fra runtime-internt.

### Signaler og Ctrl+C

`hio::signal` eksponerer signalløb, engangsvent, overbelastning og lukkelåse samt et implicit Ctrl+C-indgangspunkt, der bindes til den aktuelle køretid. `ShutdownFlag` registrerer Ctrl+C (`watch_ctrl_c_shutdown` inkluderer desuden Unix' `SIGTERM`) i en lås, der kan deles på tværs af kerner; ramme-loop, der ikke kan vente, pollinger blot `hit` mellem rammerne.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Anrop uden for køretiden returnerer en fejl og foldes ikke længere sammen til false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Gendan terminalen, udskriv et resumé, og afslut derefter.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: Opret lås, pollinge, læs signaltype og sæt/nulstil manuelt.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: Overvåg henholdsvis Ctrl+C og lukkesignaler på den aktuelle køretid, registrer leveringer i den eksisterende lås og returner backendens `SignalWatch`; anrop uden for køretiden returnerer en fejl.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: Udfør en callback én gang ved den første levering; opgaven forbliver knyttet til den aktuelle køretid.

Når `SignalWatch` kasseres, frigøres kun håndtaget; overvågningsopgaven lever videre med køretiden. Hvis den skal annulleres, kaldes dens `abort`.

### Faste buffere

`hio::fs` eksponerer registrerede buffer-læse-/skriveoperationer, som backenden allerede har implementeret, og kalderen behøver ikke navngive `io_uring`-typer:

- `fixed_buf`: om den aktuelle driver bruger faste registrerede buffere; `epoll`, `kqueue` og IOCP returnerer `false`, og bare metal tilbyder ikke denne facadegruppe.
- `register_buf_li` / `unregister_buf_li`: registrerer et sammenhængende stykke hukommelse som en fast buffer; under registreringen må denne hukommelse ikke frigives eller omallokeres.

Efter registreringen vil almindelige `read_at` / `write_at` automatisk skifte til `READ_FIXED` / `WRITE_FIXED`, når bufferen som helhed ligger i en registreret slot; buffere uden for fortsætter ad den normale vej. Faste overførsler bærer stadig bufferejerskab; når en future annulleres, beholder driveren bufferen indtil fuldførelse, så der er ikke behov for en ekstra rå-pointer-grænseflade. En almindelig årsag til registreringsfejl er kernens locked-memory-grænse; i dette tilfælde er `fixed_buf` stadig `true`, og kalderen bør ud fra returværdien af `register_buf_li` beslutte, om registreringen skal fortsætte. `unregister_buf_li` er `unsafe`: afregistrering må først ske, når alle faste overførsler er fuldført.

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

### HTTP-server

Når funktionen `srv` aktiveres, knytter `hio::srv` `hio_srv` til den aktuelle platformsdrev og tilbyder `Server::bind` og `with_ctrl_c`, der implicit henter den aktuelle køretid:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Adressen bindes til køretidens kerne, og Ctrl+C-låsen installeres samtidig.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: Bind til den aktuelle køretids kerne, en eksplicit netværkskerne eller en allerede lyttende sokkel.
- `with_ctrl_c`: Installer en Ctrl+C / `SIGTERM`-overvågning, der kun aktiveres én gang af `serve`; svarer til at overgive `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: Hent den `hio_srv::Server`, hvor drevparametrene er eksplicit angivet.
- `with_tls` og `serve_h3` introduceres henholdsvis af funktionerne `srv-tls` og `srv-h3`.

### Hardware-niveauer

`ProfilePreset` omfatter `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` returnerer den ringdybde, `poll_mode`, `napi`, `page_byte` m.m., som driveren faktisk accepterede; forespørgsler afvist af kernen fremstår som fallback-værdier, og de anmodede værdier hævdes ikke som faktiske.

### Module re-eksport

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer typer fra de tilsvarende crates baseret på features. `hio::rt` tilbyder `Runtime`, `CoreCtx`, `run_each` samt statiske platformsaliaser (herunder `PlatWake`); dets undermodul `tuning` eksponerer justering af scheduling-grupper, præemption og ker-tilstand. `hio::r#trait` tilbyder backend-kontrakter såsom `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` tilbyder `sleep`, `timeout`, `interval`, `TimerSlot` samt læsning af vægur; `hio::slab` genudsender invasive linkede lister, `WakerSlot`, `WeakHookList` og forsinkede køer; `hio::buf` genudsender `ManagedBuf` samt puljebaserede kopieringsprimitive; `hio::sync` indeholder `watch`-broadcastkanalen; `hio::topo` tilbyder topologidetektering, liste over ledige kerner og kerbinding. `hio::tcp` tilbyder desuden `listen`, `listen_reused`, `connect` og `connect_host`; `hio::idle` tilbyder under featuret `idle`: `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on`; `hio::dns` genudsender under featuret `tcp`: `connect_happy` og `connect_happy_with`; `hio::tls` genudsender `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` og `ktls_compiled`; `hio::cert` aggregatorer under featuret `cert` genudsendelse af `hio_cert` og `hio_cert_trait`; `hio::signal` tilbyder desuden `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` og `watch_ctrl_c*`. Trådkontekst-accessors og wake-hooks hentes samlet fra crate-roden: `current_driver`, `current_net_core`, `current_resolver` (og dennes `try_`-former) samt `register_wake_hook` / `unregister_wake_hook`.

## Feature-gate

| Feature    | Samtidig aktivering            | Tilføjet evne                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard       | `macro`, `epoll`, `uring`       | `Runtime`, platformaliaser, makroindgangspunkter og standardbegivenhedsløkke            |
| `macro`    | ingen                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ingen                              | `hio::sync` enkeltkernede synkroniseringsprimitiver                             |
| `mesh`     | ingen                              | `hio::mesh` tværkern-skeulering                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokerende og asynkrone kanaler                           |
| `net`      | backend `net`                      | `hio::net` socket-underlag                                |
| `tcp`      | `net`                           | `hio::tcp` TCP-strømme og lyttere                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle`-batchlytning for inaktive TCP-forbindelser med høj tæthed (ingen omkostninger på den normale hot path) |
| `udp`      | `net`                           | `hio::udp` datagrammer og batch afsendelse/modtagelse                          |
| `uds`      | `net`                           | `hio::uds` Unix-domænesocket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                       | `hio::fs` asynkrone filer                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls`-TLS-strømme i brugerområdet                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert`: dynamisk certifikatcache og indlæsningskontrakt på én kerne               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Valgfri TLS-aflastning i kernen efter håndtrykket                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-anmodningskroppe                                 |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv`-HTTP-server                              |
| `srv-mw`   | `srv`                          | Generisk HTTP-middleware i `hio::srv`                          |
| `srv-tls`  | `srv`,`tls`                   | Server-side TLS-håndtryk                                      |
| `srv-h2`   | `srv`                           | HTTP/2-server                                                  |
| `srv-h3`   | `srv-tls`,`udp`                | HTTP/3-server                                                  |
| `srv-cert` | `srv-tls`, `cert`              | TLS-server, der dynamisk opløser certifikater efter SNI                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` signalstrøm                                 |
| `shm`      | `hio_queue`                     | Fælles hukommelse i `hio::shm`                                |
| `watch`    | backend `watch`                    | `hio::watch` katalog- og mount-overvågning                          |
| `proc`     | backend `proc`                     | `hio::proc` dattersprocesser                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminalinformation                                  |
| `ext`      | `hio_fs`                       | Bekvemmelighedsfunktioner til filsystemudvidelse i `hio_fs::ext` |
| `bare`     | `hio_bare`                      | bare-metal-backend                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Indeholder `srv-h2`/`srv-h3`/`srv-cert`, men ikke `mock` og `bare` |

På `target_os = "none"` kan `bare`-, `net`-, `fs`-, `watch`-, `proc`-, `tty`- og `shm`-slices kompileres; den værtspecifikke `Runtime` samt `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` og andre komponenter i værtlaget er ikke tilgængelige – aktivering medfører kompileringsfejl (`unresolved import` eller manglende `std`).
