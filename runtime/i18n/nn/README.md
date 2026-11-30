# hio

Asynkron runtimefasade med ein tråd per kjerne. Applikasjonen er avhengig av berre éin crate; platformbackenden vert statisk valt ved kompileringsstadiet: Linux bruker io_uring eller epoll, macOS bruker kqueue, Windows bruker IOCP, og bare-metal bruker fullføringsringen som plattformen tilbyr.

Kvart lag aktiverast etter behov: nettverk (TCP/UDP/UDS), filar, DNS, TLS, HTTP-klient, signal, tidtakarar, mellomkjernarskedulering og kanalar. Ingen global arbeidsstjeling, og ingen delte tilstand mellom kjernar; kvar kjerne eigne sin eigen drivar, buffarpool og oppgåvekø, og samarbeid mellom kjernar skjenst berre gjennom meldingar og vekjar.

## Kjernetrekk

- Éin avhengigheit: applikasjonen skriv berre `use hio::...`; backend og fagpakkar vert statisk samansette via eigenskapar, og plattformval ikkje vert utført ved kvar enkelt kall.
- Eksklusiv per kjerne: éin `Runtime` driv éin kjerne, oppgåver krev ikkje `Send`, drivar, buffarpool og kø kryssar aldri trådar.
- Statiske plattformalias: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` vert bundne til målsystemet ved kompileringsstadiet; forretningskode monomorfiserast deretter.
- Hardwareprofil: `RuntimeBuilder` utleid ringdjup, ventemodus og blokkeringspoolgrense frå forhandssettar og hardwareundersøkjing; `Runtime::profile` rapporterer dei faktiske gjeldande verdiene.
- To inngangsmodar: `Runtime::block_on` for manuelt driv; `#[hio::main]` og `#[hio::test]` samanset single-core eller symmetrisk fleirkjerne-inngang ved kompileringsstadiet.
- Ortogonale eigenskapar: nettverk, filar, DNS, TLS, HTTP, signal, kanalar og mellomkjernamellomverk er kvar for seg gata; ikkje-aktive lag ikkje kome med i avhengigheitsgraphen.
- Bare-metal fasade: ved `target_os = "none"` vert det kompillert med `#![no_std]` + `alloc`, fagtypar vert bevarte, og vertspesifikke `Runtime` vert fjerna.

## Bruk og grensesnitt

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bygg ein enkelkjernaruntime; hendingssyklusløypan er bunden til gjeldande tråd.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Oppgåver krev ikkje Send; ein kan fange eintrådstilstandar som Rc og RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Enkelkjernaruntime

`Runtime::new` byggast med standardoppsetjing; bruk `RuntimeBuilder` når ein skal spesifisere backend, profil eller kjernebinding.

- `RuntimeBuilder::new`: standard `Backend::Auto`, `ProfilePreset::Balanced`, ingen kjernebinding.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` og `Iocp`; når ein spesifiserer ein hendingssyklusløypan som den gjeldande platformen ikkje støttar, returnerer `build` `Unsupported`.
- `preset` / `profile`: vel eit profilnivå, eller installer direkte ein utleidd `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: bind til éin logisk kjerne, ein gruppe kjernar eller det nærmaste NUMA-nødet.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tidsrullsteg og ringgeometri.
- `build`: skaper `Runtime`; polling eller registrering som kjernen avvise fell attende til standardverdiar, og `profile` rapporterer dei faktiske verdiene.

`Runtime` tilberer:

- `block_on`: driv ein framtid i gjeldande tråd, monter aktiv drivarkontekst medan ein er inne.
- `spawn` / `spawn_in`: legg `!Send`-oppgåver i skeduleringsgruppa for denne kjernen, returnerer ein avventbar `JoinHandle`.
- `spawn_blocking`: overlatar blokkerande lukka funksjonar til det latstarta arbeidstrådspoolen for denne kjernen.
- `set_group_share` / `group_share`: juster den rettlege delen av skeduleringsgruppa.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: les drivar, kapasitetar, profil og vekesekvens for denne kjernen.
- `current_driver` / `try_current_driver`: henta drivaren for den gjeldande kjernen internt i runtime.

### Fleire kjernar og makroinngangar

`run_each` etablerer ein bunden `Runtime` for kvar kjerne, køyrer symmetrisk på same lukka funksjon, og samlar resultat i kjerneorden til slutt.

```rust
use hio_trait::Placement;

// Fire kjernar gje kvar sin eigen indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` er omeksporterte av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under `macro`-eigenskapen. Standard er `mode = "master"`; med `mode = "each"` køyrer kvar kjerne eiga kopie, og verdien frå kjerne 0 vert returnert.

```rust
use std::io;

// Samansett enkelkjernainngang ved kompileringsstadiet.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardwareprofil

`ProfilePreset` har `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` gjev attende ringdjupna som drivaren faktisk godtok, `poll_mode`, `napi`, `page_byte` m.m.; ynske som kjernen avvise visast som tilbakefallsverdiar, ikkje som om ynskte verdier var faktiske.

### Omeksportering av modular

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksporterer typar frå tilhøyrande crate etter eigenskap. `hio::time` tilberer `sleep`, `timeout` og `interval`; `hio::topo` tilberer topologisk undersøkjing, tilgjengeleg kjernehander og kjernebinding.

## Eigenskapsgate

| Eigenskap  | Aktiverer i samband            | Ny evne                                              |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard   | `macro`                         | `Runtime`, plattformaliasar og makroinngangar        |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` ein-kjerne synkroniseringsurprongar      |
| `mesh`     | Ingen                           | `hio::mesh` mellomkjernarskedulering                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerande og asynkrone kanalar         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | `hio::net` sokkelgrunnlag                            |
| `tcp`      | `net`                           | `hio::tcp` TCP-strøm og lyttar                       |
| `udp`      | `net`                           | `hio::udp` datagram og bulk-sending/mottaking        |
| `uds`      | `net`                           | `hio::uds` Unix-domene-sokklar                      |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` DNS-utlesar                               |
| `fs`       | Backend `fs`                    | `hio::fs` asynkron filhåndtering                     |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-strøm                                 |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-begjæringsbrønn                                 |
| `signal`   | `hio_signal`                    | `hio::signal` signalstrømar                          |
| `shm`      | `chan`                          | `hio::shm` delt minne                                |
| `watch`    | Backend `watch`                 | `hio::watch` katalog- og monteringsvakt             |
| `proc`     | Backend `proc`                  | `hio::proc` underprosesser                           |
| `tty`      | Backend `tty`                   | `hio::tty` terminalinformasjon                       |
| `ext`      | `fs`-, `net`-utvidingar         | Utvidde fil- og sokkelval                            |
| `pass`     | `uds`                           | Unix-domene-deskriptoroverføring                     |
| `bare`     | `hio_bare`                      | Bare-metal-backend                                   |
| `full`     | Alle                            | Full utstyrsamling                                   |

`target_os = "none"` tillèt berre `bare`, `net`, `fs` og `watch`-slisar: vertspesifikke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` er utilgjengelege på bare-metal; aktivering gjev ei tydeleg diagnose via `compile_error!`.
