# hio

Asynkron kjøretidsfasade med én tråd per kjerne. Applikasjonen avhenger bare av denne ene crate-en, og plattformbackend-en velges statisk ved kompilering: Linux bruker io_uring eller epoll, macOS bruker kqueue, Windows bruker IOCP, og bare metal bruker fullføringsringen som kortet tilbyr.

Pakkenavnet og biblioteknavnet er begge `hio`. Koblingssymboler som schedulergrupper, kanaltypeetiketter og kTLS-konverteringer merkes som `#[doc(hidden)]`; backendkontrakter som `DriverCfg`, `PollMode` osv. eksponeres i stedet fra `hio::r#trait`, og den offentlige overflaten består av modulene nedenfor.

Hvert lag aktiveres etter behov: nettverk (TCP/UDP/UDS), filer, DNS, TLS, HTTP-klient, signaler, tidsinnstillinger, tverrkjernescheduling og kanaler. Ingen global work-stealing og ingen delt tilstand tverrs kjerner; hver kjerne eier sin egen driver, buffertank og oppgavkkø, og tverrkjernesamarbeid skje kun via meldinger og vekking.

## Kjennetegn

- Enkel avhengighet: Applikasjonen skriver bare `use hio::...`, backends og domenepakker monteres statisk via egenskaper; plattformvalg utføres ikke ved hvert kall.
- Eksklusiv per kjerne: én `Runtime` driver én kjerne; oppgaver krever ikke `Send`, og driver, buffertank og kø deler ikke tråder.
- Statiske plattformaliaser: `PlatPlatform`, `PlatDriver` og `PlatTopo` bindes til målsystemet ved kompileringstid; applikasjonskoden monomorfiseres basert på dette; `PlatWake` er vekkehåndtaket som returneres av `local_wake`.
- Maskinvareprofil: `RuntimeBuilder` utleder ringdybde, ventemodus og blokkerende pool-overskyt ut fra forhåndssetninger og maskinvareoppdagelse; `Runtime::profile` rapporterer gjeldende verdier.
- Dobbelmodus-inngang: `Runtime::block_on` driveres manuelt; `#[hio::main]` og `#[hio::test]` setter sammen en-kjerne- eller symmetrisk flerkjerne-inngang ved kompileringstid.
- Ortogonale trekk: nettverk, filer, DNS, TLS, HTTP, signaler, kanaler, tverrkjernetoppologi er hver for seg portaltstilt; inaktive lag forlater avhengighetsskjema.
- Bare metall-fasade: med `target_os = "none"` kompilert som `#![no_std]` + `alloc`, beholdt domenetypene, men fjernet vertsspesifikt `Runtime`.

## Bruk og grensesnitt

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bygger en kjernes kjørstid; hendelsløkka bindes til gjeldende tråd.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Oppgaver trenger ikke Send; kan fange singletrådstilstand som Rc og RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### En kjernes kjørstid

`Runtime::new` bygger med standardoppsett; ved behov for å spesifisere bakende, profil eller kjernebinding, bruk `RuntimeBuilder`.

- `RuntimeBuilder::new`: standard `Backend::Auto`, `ProfilePreset::Balanced`, ingen kjernebinding.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` og `Iocp`; ved angivelse av en ikke-understøttet løkke for gjeldende plattform returnerer `build` `Unsupported`.
- `preset` / `profile`: velg profil, eller installer en utledet `HardwareProfile` direkte.
- `pin_cpu` / `pin_li` / `numa_local`: binder til én logisk kjerne, et sett kjerner eller nærmeste NUMA-node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tidsrutenivåer og ringgeometri.
- `build`: lager `Runtime`; polling eller registrering som kernelen avviser, tilbakes, og `profile` rapporterer ærlig.

`Runtime` tilbyr:

- `block_on`: driver en future på gjeldende tråd og installerer aktiv driverkontekst underveis.
- `spawn` / `spawn_in`: setter `!Send`-oppgaver i schedulergruppen for denne kjernen og returnerer en ventbar `JoinHandle`; schedulergrupper og andelsjusteringsenheter hentes fra `hio::rt::tuning`.
- `spawn_blocking`: overlever blokkerende closure til kjernens latslått arbeidstrådspool.
- `set_group_share` / `group_share`: justerer rettferdig andel for scheduling-gruppen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leser kjernens driver, evner, profil og vekkehendel.
- `current_driver` / `try_current_driver`: henter kjernens driver innenfor kjørstiden.

### Signaler og Ctrl+C

`hio::signal` eksponerer signalflyter, engangsventer, overlast- og avstengningslås, samt en implisitt Ctrl+C-inngang knyttet til den aktuelle kjøretiden. `ShutdownFlag` registrerer Ctrl+C (`watch_ctrl_c_shutdown` omfatter også Unix sin `SIGTERM`) i en lås som kan deles mellom kjerner. Rammesykluser som ikke kan vente, trenger bare å pollere `hit` mellom rammene.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Anrop utenfor kjøretiden returnerer en feil og foldes ikke lenger inn til false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Gjenopprett terminalen, skriv ut en oppsummering, og avslutt deretter.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: opprette lås, pollere, lese signaltype samt manuell setting og tilbakestilling.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: lytter henholdsvis etter Ctrl+C og avstengningssignaler på den aktuelle kjøretiden, registrerer levering i en eksisterende lås og returnerer backend `SignalWatch`; anrop utenfor kjøretiden returnerer en feil.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: utfører en tilbakemelding én gang ved første levering; oppgaven tilhører fortsatt den aktuelle kjøretiden.

Når en `SignalWatch` kasseres, frigjøres kun håndtaket; lytteoppgaven består så lenge kjøretiden lever. For å avbryte, kall `abort` på den.

### Faste buffere

`hio::fs` eksponerer lesing og skriving mot registrerte buffere som backenden allerede har implementert; kallende kode trenger ikke navngi `io_uring`-typer:

- `fixed_buf`: om den gjeldende driveren har faste registrerte buffere; `epoll`, `kqueue` og IOCP returnerer `false`, og bare metal tilbyr ikke denne gruppen med fasader.
- `register_buf_li` / `unregister_buf_li`: registrerer et sammenhengende minneområde som en fast buffer; i registreringsperioden må dette minneområdet ikke frigis eller reallokeres.

Etter registrering vil vanlige `read_at` / `write_at` automatisk gå over til `READ_FIXED` / `WRITE_FIXED` når bufferen som helhet ligger innenfor et registrert spor; buffere som ligger utenfor, fortsetter på den vanlige veien. Faste overføringer bærer fortsatt bufferens eierskap, og når en future avbrytes, beholder driveren bufferen til fullføring; derfor trengs ikke et ekstra grensesnitt med råpekere. En vanlig årsak til at registrering mislykkes, er kjernens locked-memory-grense; i så fall er `fixed_buf` fortsatt `true`, og kalleren bør ut fra returverdien til `register_buf_li` avgjøre om registreringen skal fortsette. `unregister_buf_li` er `unsafe`: avregistrering kan først skje etter at alle faste overføringer er fullført.

### Flerkjerner og makro-innganger

`run_each` etablerer en bundet `Runtime` for hver kjerne, kjører symmetrisk på samme closure, og samler resultater i kjerne-rekkefølge til slutt.

```rust
use hio_trait::Placement;

// 4 kjerner returnerer hver sin indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` eksporteres på nytt av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under `macro`-egenskapen. Standard er `mode = "master"`; ved `mode = "each"` kjører hver kjerne ett eksemplar, og verdien fra kjerne 0 returneres.

```rust
use std::io;

// Kompileringsstids-samlet en kjernes inngangspunkt.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-server

Når funksjonen `srv` aktiveres, knytter `hio::srv` `hio_srv` til den aktuelle plattformdriveren og tilbyr `Server::bind` og `with_ctrl_c` som implisitt henter den aktuelle kjøretiden:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Lytteadressen bindes til kjernet i kjøretiden, og Ctrl+C-låsen installeres samtidig.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: binder til kjernet i den aktuelle kjøretiden, en eksplisitt nettkjerne eller en allerede lyttende sokkel.
- `with_ctrl_c`: installerer en Ctrl+C-/`SIGTERM`-overvåking som kun aktiveres én gang av `serve`, tilsvarende å sende inn `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: henter tilbake en `hio_srv::Server` med eksplisitte driverparametere.
- `with_tls` og `serve_h3` innføres henholdsvis av funksjonene `srv-tls` og `srv-h3`.

### Maskinvareprofil

`ProfilePreset` har `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` returnerer ringdybde, `poll_mode`, `napi`, `page_byte` etc. som driveren faktisk godtar; forespørsler avsagt av kernelen vises som tilbakefallverdier, og forespørselsverdien skrives ikke som fakta.

### Modulgjenutsending

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer typer fra tilhørende crate-er basert på funksjonalitet. `hio::rt` tilbyr `Runtime`, `CoreCtx`, `run_each` og statiske plattformaliaser (inkl. `PlatWake`), mens undermodulen `tuning` eksponerer justeringer for planleggingsgrupper, preempsjon og kjernestatus. `hio::r#trait` tilbyr backend-kontrakter som `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` tilbyr `sleep`, `timeout`, `interval`, `TimerSlot` og tilgang til vegnklokka. `hio::slab` supplerer med reeksportering av invasivt koblede lister, `WakerSlot`, `WeakHookList` og forsinkede køer. `hio::buf` supplerer med reeksportering av `ManagedBuf` og poolbaserte kopieringsprimitive. `hio::sync` inneholder `watch`-broadcastkanal. `hio::topo` tilbyr topologisk oppdagelse, tilgjengelig kjerneliste og kjernebinding. `hio::tcp` tilbyr dessuten `listen`, `listen_reused`, `connect` og `connect_host`. `hio::idle` tilbyr under `idle`-funksjonaliteten `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on`. `hio::dns` reeksporterer under `tcp`-funksjonaliteten `connect_happy` og `connect_happy_with`. `hio::tls` reeksporterer `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` og `ktls_compiled`. `hio::cert` samler under `cert`-funksjonaliteten reeksportering av `hio_cert` og `hio_cert_trait`. `hio::signal` tilbyr dessuten `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` og `watch_ctrl_c*`. Tilgang til trådkontekst og oppvåkingshaker hentes enhetlig fra crate-roten: `current_driver`, `current_net_core`, `current_resolver` (og dens `try_`-former) samt `register_wake_hook` / `unregister_wake_hook`.

## Trekkportaler

| Trekk       | Samt aktiverer                   | Nye evner                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard       | `macro`, `epoll`, `uring`       | `Runtime`, plattformaliaser, makroinngang og standard hendelsessløyfe            |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Ingen                           | `hio::sync` en-kjerne-synkroniseringsprimitiver      |
| `mesh`     | Ingen                           | `hio::mesh` tverrkjerne-scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende og asynkrone kanaler         |
| `net`      | Backend `net`                   | `hio::net` socket-grunnlag                            |
| `tcp`      | `net`                           | `hio::tcp` TCP-strømmer og lyttere                    |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` for tett samlet overvåking av inaktive TCP-tilkoblinger (uten kostnad på den varme stien) |
| `udp`      | `net`                           | `hio::udp` datagrammer og bulk send/mottak           |
| `uds`      | `net`                           | `hio::uds` Unix-domaine-sockets                       |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS-oppslager                              |
| `fs`       | Backend `fs`                    | `hio::fs` asynkrone filer                             |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` for TLS-strømmer i brukermodus                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert`-kontrakt for dynamisk sertifikatcaching og -innlasting per kjerne               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Valgfri TLS-avlastning til kjernen etter håndtrykket                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                                |
| `req-json` | `req`                           | JSON-forespørsels kropp                              |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` for HTTP-servere                              |
| `srv-mw`   | `srv`                          | `hio::srv` for generell HTTP-mellomvare                          |
| `srv-tls`  | `srv`, `tls`                   | TLS-håndtrykk på serveren                                      |
| `srv-h2`   | `srv`                           | HTTP/2-server                                        |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3-server                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS-server som dynamisk løser opp sertifikater basert på SNI                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` Signalstrøm                                 |
| `shm`      | `hio_queue`                     | `hio::shm` delt minne                                  |
| `watch`    | Backend `watch`                 | `hio::watch` overvåking av kataloger og monteringer   |
| `proc`     | Backend `proc`                  | `hio::proc` prosesser                                 |
| `tty`      | Backend `tty`                   | `hio::tty` terminalinfo                               |
| `ext`      | `hio_fs`                       | `hio_fs::ext` praktiske funksjoner for filsystemutvidelse                    |
| `bare`     | `hio_bare`                      | Baremetall-backend                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inkluderer `srv-h2`/`srv-h3`/`srv-cert`, men ikke `mock` og `bare` |

På `target_os = "none"` kan man kompilere feature-snittene `bare`, `net`, `fs`, `watch`, `proc`, `tty` og `shm`; den vertsspesifikke `Runtime`-en, samt `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` og andre vertsnivå-moduler er ikke tilgjengelige – aktivering fører til kompileringsfeil (`unresolved import` eller manglende `std`).
