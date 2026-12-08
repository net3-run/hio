# hio

Ein asynkron runtime-fasade med éin tråd per kjerne. Applikasjonen er avhengig av berre denne craten, og plattformbackendane blir statisk valde ved kompilering: Linux brukar io_uring eller epoll, macOS brukar kqueue, Windows brukar IOCP, og bare metal brukar fullføringsringen som kortet tilbyr.

Pakkenamn og biblioteknamn er begge `hio`. Koplingssymbol som scheduleringgrupper, kanaltypesetikettar og kTLS-transformasjonar er merkte som `#[doc(hidden)]`; backendkontraktar som `DriverCfg`, `PollMode` blir no eksponerte gjennom `hio::r#trait`, og det offentlege grensesnittet følgjer modulane nedanfor.

Kvart lag aktiverast etter behov: nettverk (TCP/UDP/UDS), filar, DNS, TLS, HTTP-klient, signal, tidtakarar, mellomkjernarskedulering og kanalar. Ingen global arbeidsstjeling, og ingen delte tilstand mellom kjernar; kvar kjerne eigne sin eigen drivar, buffarpool og oppgåvekø, og samarbeid mellom kjernar skjenst berre gjennom meldingar og vekjar.

## Kjernetrekk

- Éin avhengigheit: applikasjonen skriv berre `use hio::...`, backend og domenepakkar blir statisk samansette via features, plattformvalet er ikkje knytt til kvar aufråing.
- Eksklusiv per kjerne: éin `Runtime` driv éin kjerne, oppgåver krev ikkje `Send`, drivar, buffarpool og kø kryssar aldri trådar.
- Statiske plattformalias: `PlatPlatform`, `PlatDriver` og `PlatTopo` blir bundne til målssystemet ved kompilering, og applikasjonskoden blir monomorfisert ut frå dette; `PlatWake` er vekkingshandtaket som `local_wake` returnerer.
- Hardwareprofil: `RuntimeBuilder` utleid ringdjup, ventemodus og blokkeringspoolgrense frå forhandssettar og hardwareundersøkjing; `Runtime::profile` rapporterer dei faktiske gjeldande verdiene.
- Tve-modus-inngong: `Runtime::block_on` driven manuelt, `#[hio::main]` og `#[hio::test]` samansett enkeltjerne- eller symmetrisk flerkjerne-inngong ved kompiling.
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
- `spawn` / `spawn_in`: Set `!Send`-oppgåver inn i scheduleringgruppa for denne kjernen og returnerer eit `JoinHandle` som kan ventast på; scheduleringgrupper og kvotejusteringskomponentar blir henta frå `hio::rt::tuning`.
- `spawn_blocking`: overlatar blokkerande lukka funksjonar til det latstarta arbeidstrådspoolen for denne kjernen.
- `set_group_share` / `group_share`: juster den rettlege delen av skeduleringsgruppa.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: les drivar, kapasitetar, profil og vekesekvens for denne kjernen.
- `current_driver` / `try_current_driver`: henta drivaren for den gjeldande kjernen internt i runtime.

### Faste bufferar

`hio::fs` eksponerer lesing og skriving på registrerte bufferar som backendane allereie har implementert, og kallaren treng ikkje namngje `io_uring`-typar:

- `fixed_buf`: Om den gjeldande drivaren har faste registrerte bufferar; `epoll`, `kqueue` og IOCP returnerer `false`, og bare metal tilbyr ikkje denne gruppa fasader.
- `register_buf_li` / `unregister_buf_li`: Registrerer eit samanhengande minneområde som ein fast buffer; dette minnet må ikkje frigjerast eller reallokerast i registreringsperioden.

Etter registrering vil vanlege `read_at` / `write_at` automatisk byta til `READ_FIXED` / `WRITE_FIXED` når bufferen i sin heilskap ligg innanfor eit registreringsspor, medan bufferar som ligg utanfor held fram på den vanlege vegen. Faste overføringar ber framleis med seg eigarskapen til bufferen; når futuren blir kansellert, held drivaren bufferen til overføringa er fullført, slik at det ikkje trengst noko ekstra grensesnitt med rå peikarar. Den vanlege årsaka til at registrering feilar er locked-memory-grensa i kjernen; i så fall er `fixed_buf` framleis `true`, og kallaren bør avgjere ut frå returverdien til `register_buf_li` om registreringa skal haldast fram. `unregister_buf_li` er `unsafe`: alle faste overføringar må vere fullførte før ein kan avregistrere.

### Fleire kjernar og makroinngangar

`run_each` etablerer ein bunden `Runtime` for kvar kjerne, køyrer symmetrisk på same lukka funksjon, og samlar resultat i kjerneorden til slutt.

```rust
use hio_trait::Placement;

// Fire kjernar gje kvar sin eigen indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` blir omeksportert av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under `macro`-feature. Standard: `mode = "master"`; ved `mode = "each"` køyrer kvar kjernar eige kopi, og verdien frå kjernenummer 0 blir returnert.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer typar frå tilhøyrande crate etter trekk. `hio::rt` tilhelder `Runtime`, `CoreCtx`, `run_each` og statiske plattformalias, der `tuning`-undarmodulen eksponerer justering av skeduleringsgrupper, fortrøyning og kjernestatus; `hio::r#trait` tilhelder bakkontraktar som `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` tilhelder `sleep`, `timeout` og `interval`; `hio::topo` tilhelder topologisk detektering, liste over tilgjengelege kjernar og kjernebinding. `hio::tcp` tilhelder òg `listen`, `listen_reused`, `connect` og `connect_host`; `hio::idle` tilhelder `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on` med `idle-poll`-trekket; `hio::dns` eksporterer om `connect_happy` og `connect_happy_with` med `tcp`-trekket; `hio::tls` eksporterer om `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` og `ktls_compiled`.

## Eigenskapsgate

| Eigenskap  | Aktiverer i samband            | Ny evne                                              |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard   | `macro`                         | `Runtime`, plattformaliasar og makroinngangar        |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` enkeltjerne-synkronisasjonsprimitivar   |
| `mesh`     | Ingen                           | `hio::mesh` scheduling mellom kjernar               |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokerande og asynkrone kanalar         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` socket-grunnlag                           |
| `tcp`      | `net`                           | `hio::tcp` TCP-strøm og lytting                      |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` høg-tessett batch-lytting av inaktive TCP-tilslutningar (ingen kostnad på vanleg varmpass) |
| `udp`      | `net`                           | `hio::udp` datagram og bulk sending/mottaking        |
| `uds`      | `net`                           | `hio::uds` Unix-domene-sokkellar                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS-løysar                                |
| `fs`       | backend `fs`                    | `hio::fs` asynkrone filar                            |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS-strømar                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-begjæringsbrønn                                 |
| `signal`   | `hio_signal`, bakende `signal`     | `hio::signal` signalstrøm                                 |
| `shm`      | `chan`                          | `hio::shm` delt minne                                |
| `watch`    | backend `watch`                 | `hio::watch` katalog- og monteringslytting           |
| `proc`     | backend `proc`                  | `hio::proc` underprosessar                           |
| `tty`      | backend `tty`                   | `hio::tty` terminalinformasjon                       |
| `ext`      | `fs`-, `net`-utvidingar         | Utvidde fil- og sokkelval                            |
| `pass`     | `uds`                           | Unix-domene-deskriptoroverføring                     |
| `bare`     | `hio_bare`                      | Bare-metal-backend                                   |
| `full`     | Alle                            | Full utstyrsamling                                   |

`target_os = "none"` tillèt berre `bare`, `net`, `fs` og `watch`-slisar: vertspesifikke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` er utilgjengelege på bare-metal; aktivering gjev ei tydeleg diagnose via `compile_error!`.
