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

### Maskinvareprofil

`ProfilePreset` har `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` returnerer ringdybde, `poll_mode`, `napi`, `page_byte` etc. som driveren faktisk godtar; forespørsler avsagt av kernelen vises som tilbakefallverdier, og forespørselsverdien skrives ikke som fakta.

### Modulgjenutsending

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer typer fra de respektive cratene basert på funksjon. `hio::rt` tilbyr `Runtime`, `CoreCtx`, `run_each` og statiske plattformaliaser; dens `tuning`-undermodul eksponerer planleggjrupper, preemptsjon og kjernestatusjustering; `hio::r#trait` tilbyr backend-kontrakter som `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` tilbyr `sleep`, `timeout` og `interval`; `hio::topo` tilbyr topologidekning, tilgjengelig kjerneliste og kjernebinding. `hio::tcp` tilbyr i tillegg `listen`, `listen_reused`, `connect` og `connect_host`; `hio::idle` tilbyr `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on` under `idle-poll`-funksjonen; `hio::dns` gjennomeksporterer `connect_happy` og `connect_happy_with` under `tcp`-funksjonen; `hio::tls` gjennomeksporterer `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` og `ktls_compiled`.

## Trekkportaler

| Trekk       | Samt aktiverer                   | Nye evner                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard     | `macro`                         | `Runtime`, plattformaliaser og makro-innganger        |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Ingen                           | `hio::sync` en-kjerne-synkroniseringsprimitiver      |
| `mesh`     | Ingen                           | `hio::mesh` tverrkjerne-scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende og asynkrone kanaler         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | Backend `net`                   | `hio::net` socket-grunnlag                            |
| `tcp`      | `net`                           | `hio::tcp` TCP-strømmer og lyttere                    |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` Høytettet idle-batch-lytting for TCP (ingen kostnad i det vanlige hete sporet) |
| `udp`      | `net`                           | `hio::udp` datagrammer og bulk send/mottak           |
| `uds`      | `net`                           | `hio::uds` Unix-domaine-sockets                       |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS-oppslager                              |
| `fs`       | Backend `fs`                    | `hio::fs` asynkrone filer                             |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS-strøm                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                                |
| `req-json` | `req`                           | JSON-forespørsels kropp                              |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` Signalstrøm                                 |
| `shm`      | `chan`                          | `hio::shm` delt minne                                 |
| `watch`    | Backend `watch`                 | `hio::watch` overvåking av kataloger og monteringer   |
| `proc`     | Backend `proc`                  | `hio::proc` prosesser                                 |
| `tty`      | Backend `tty`                   | `hio::tty` terminalinfo                               |
| `ext`      | `fs`, `net` utvidelser          | Utvidede fil- og sokkel-opsjoner                     |
| `pass`     | `uds`                           | Unix domene-deskriptor passering                     |
| `bare`     | `hio_bare`                      | Baremetall-backend                                    |
| `full`     | Alle                            | Full konfigurering                                     |

`target_os = "none"` tillater kun `bare`, `net`, `fs` og `watch`-deler: vertsspesifikke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` er utilgjengelig på bare metall, og aktivering gir tydelig diagnostikk via `compile_error!`.
