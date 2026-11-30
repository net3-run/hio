# hio

Asynkron kjørstidsfasade per kjerne. Applikasjoner avhenger kun av denne ene crate-en; plattformbakenden velges statisk ved kompilingstid: Linux bruker io_uring eller epoll, macOS bruker kqueue, Windows bruker IOCP, og bare metall bruker fullføringsringen levert av kortet.

Hvert lag aktiveres etter behov: nettverk (TCP/UDP/UDS), filer, DNS, TLS, HTTP-klient, signaler, tidsinnstillinger, tverrkjernescheduling og kanaler. Ingen global work-stealing og ingen delt tilstand tverrs kjerner; hver kjerne eier sin egen driver, buffertank og oppgavkkø, og tverrkjernesamarbeid skje kun via meldinger og vekking.

## Kjennetegn

- Enkel avhengighet: applikasjoner skriver bare `use hio::...`; bakender og domene-pakker samles statisk ved hjelp av trekk, og plattformvalg pålegges ikke per kall.
- Eksklusiv per kjerne: én `Runtime` driver én kjerne; oppgaver krever ikke `Send`, og driver, buffertank og kø deler ikke tråder.
- Statiske plattformaliaser: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` binder seg til målplattformen ved kompilingstid; forretningskoden monatiseres deretter.
- Maskinvareprofil: `RuntimeBuilder` utleder ringdybde, ventemodus og blokkerende pool-overskyt ut fra forhåndssetninger og maskinvareoppdagelse; `Runtime::profile` rapporterer gjeldende verdier.
- To inngangspunkter: `Runtime::block_on` for manuell driving; `#[hio::main]` og `#[hio::test]` samler sammen en kjernes eller symmetrisk flerkjernes inngangspunkt ved kompilingstid.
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
- `spawn` / `spawn_in`: legger `!Send`-oppgaver i kjernens scheduling-gruppe og returnerer ventbar `JoinHandle`.
- `spawn_blocking`: overlever blokkerende closure til kjernens latslått arbeidstrådspool.
- `set_group_share` / `group_share`: justerer rettferdig andel for scheduling-gruppen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leser kjernens driver, evner, profil og vekkehendel.
- `current_driver` / `try_current_driver`: henter kjernens driver innenfor kjørstiden.

### Flerkjerner og makro-innganger

`run_each` etablerer en bundet `Runtime` for hver kjerne, kjører symmetrisk på samme closure, og samler resultater i kjerne-rekkefølge til slutt.

```rust
use hio_trait::Placement;

// 4 kjerner returnerer hver sin indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` gjenergives av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under `macro`-trekk. Standard `mode = "master"`; ved `mode = "each"` kjører hver kjerne sin egen kopi og returnerer verdien fra kjerne 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer tilsvarende crate-typere etter trekk. `hio::time` tilbyr `sleep`, `timeout` og `interval`; `hio::topo` tilbyr topologi-oppdagelse, tilgjengelige kjerne-lister og kjernebinding.

## Trekkportaler

| Trekk       | Samt aktiverer                   | Nye evner                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard     | `macro`                         | `Runtime`, plattformaliaser og makro-innganger        |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` en kjernes synkronprimitives             |
| `mesh`     | Ingen                           | `hio::mesh` tverrkjernescheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende og asynkrone kanaler         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Bakende `net`                   | `hio::net` sokkellunderlag                           |
| `tcp`      | `net`                           | `hio::tcp` TCP-strøm og lytter                       |
| `udp`      | `net`                           | `hio::udp` datagram og batch send/mottak             |
| `uds`      | `net`                           | `hio::uds` Unix domenesokler                         |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                  |
| `fs`       | Bakende `fs`                    | `hio::fs` asynkrone filer                            |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-strøm                                 |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-forespørsels kropp                              |
| `signal`   | `hio_signal`                    | `hio::signal` signalstrøm                            |
| `shm`      | `chan`                          | `hio::shm` delt minne                                |
| `watch`    | Bakende `watch`                 | `hio::watch` katalog- og monter-observasjoner       |
| `proc`     | Bakende `proc`                  | `hio::proc` underprosesser                           |
| `tty`      | Bakende `tty`                   | `hio::tty` terminalinformasjon                       |
| `ext`      | `fs`, `net` utvidelser          | Utvidede fil- og sokkel-opsjoner                     |
| `pass`     | `uds`                           | Unix domene-deskriptor passering                     |
| `bare`     | `hio_bare`                      | Bare metall-bakende                                    |
| `full`     | Alle                            | Full konfigurering                                     |

`target_os = "none"` tillater kun `bare`, `net`, `fs` og `watch`-deler: vertsspesifikke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` er utilgjengelig på bare metall, og aktivering gir tydelig diagnostikk via `compile_error!`.
