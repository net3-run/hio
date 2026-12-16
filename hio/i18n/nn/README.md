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

### Signal og Ctrl+C

`hio::signal` eksponerer signalstraumar, éin-gongsventing, omlasting og stenging, i tillegg til ein implicit binding av Ctrl+C-inngangen til den noverande køyretida. `ShutdownFlag` lagrar Ctrl+C (`watch_ctrl_c_shutdown` omfattar òg Unix-signalen `SIGTERM`) i ein lås som kan delast mellom kjernar. Ein rammesløyfe som ikkje kan vente, treng berre å polla `hit` mellom kvar ramme.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Kall utanfor køyretida returnerer ein feil og blir ikkje lenger slått om til false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Gjenopprett terminalen, skriv ut eit samandrag og avslutt deretter.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: opprettar låsen, pollar, les signaltypen og set eller nullstiller han manuelt.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: lyttar på høvesvis Ctrl+C og stengingssignal i den noverande køyretida, registrerer leveransen i ein eksisterande lås og returnerer ein backend-`SignalWatch`; kall utanfor køyretida returnerer ein feil.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: køyrer ein tilbakekall éin gong ved den første leveransen, medan oppgåva framleis høyrer til den noverande køyretida.

Når ein `SignalWatch` blir kasta, blir berre handtaket frigjort; lytteoppgåva lever framleis så lenge køyretida held fram. For å avbryte han må ein kalle `abort` på han.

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

### HTTP-tenar

Når `srv`-funksjonaliteten er aktivert, knyter `hio::srv` `hio_srv` fast til drivaren for den noverande plattforma og tilbyr `Server::bind` og `with_ctrl_c` som implicit hentar den noverande køyretida:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Lytteadressa blir bunden til kjernen for køyretida, og Ctrl+C-låsen blir installert samstundes.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: bind til kjernen for den noverande køyretida, ein eksplisitt nettverkskjerne eller ein allereie lyttande sokkel.
- `with_ctrl_c`: installerer ei Ctrl+C-/`SIGTERM`-overvaking som berre blir aktivert éin gong av `serve`, og svarar til å sende inn `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: hentar tilbake ein `hio_srv::Server` med eksplisitte drivarparametrar.
- `with_tls` og `serve_h3` blir introduserte høvesvis av `srv-tls`- og `srv-h3`-funksjonalitetane.

### Hardwareprofil

`ProfilePreset` har `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` gjev attende ringdjupna som drivaren faktisk godtok, `poll_mode`, `napi`, `page_byte` m.m.; ynske som kjernen avvise visast som tilbakefallsverdiar, ikkje som om ynskte verdier var faktiske.

### Omeksportering av modular

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` eksponerer typar frå dei tilhøyrande crate-ane etter funksjonalitet. `hio::rt` tilbyr `Runtime`, `CoreCtx`, `run_each` og statiske plattformalias (inkludert `PlatWake`). Undermodulen `tuning` eksponerer justering av køyregrupper, preemtering og kjernestatus. `hio::r#trait` tilbyr backend-kontraktar som `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` tilbyr `sleep`, `timeout`, `interval`, `TimerSlot` og lesing av veggklokka. `hio::slab` legg til og eksporterer på nytt invasive kopla lister, `WakerSlot`, `WeakHookList` og utsette køer. `hio::buf` legg til og eksporterer på nytt `ManagedBuf` og primitive operasjonar for pulingskopiering. `hio::sync` inneheld `watch`-broadcast-kanalen. `hio::topo` tilbyr topologisk deteksjon, liste over tilgjengelege kjerner og kjernebinding. `hio::tcp` tilbyr dessutan `listen`, `listen_reused`, `connect` og `connect_host`. `hio::idle` tilbyr, når funksjonaliteten `idle` er aktivert, `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on`. `hio::dns` eksporterer på nytt `connect_happy` og `connect_happy_with` når funksjonaliteten `tcp` er aktivert. `hio::tls` eksporterer på nytt `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` og `ktls_compiled`. `hio::cert` samlar og eksporterer på nytt `hio_cert` og `hio_cert_trait` når funksjonaliteten `cert` er aktivert. `hio::signal` tilbyr dessutan `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` og `watch_ctrl_c*`. Tilgangar til trådkonteksten og hookar etter oppvakning hentar ein samla frå crate-rotta: `current_driver`, `current_net_core`, `current_resolver` (og `try_`-variantane) og `register_wake_hook` / `unregister_wake_hook`.

## Eigenskapsgate

| Eigenskap  | Aktiverer i samband            | Ny evne                                              |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard   | `macro`, `epoll`, `uring`       | `Runtime`, plattformalias, makroinngangar og standard hendingssløyfe            |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` enkeltjerne-synkronisasjonsprimitivar   |
| `mesh`     | Ingen                           | `hio::mesh` scheduling mellom kjernar               |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokerande og asynkrone kanalar         |
| `net`      | backend `net`                   | `hio::net` socket-grunnlag                           |
| `tcp`      | `net`                           | `hio::tcp` TCP-strøm og lytting                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` for massevising av inaktive TCP-tilkoplingar med null overhead i den vanlege varmvegen |
| `udp`      | `net`                           | `hio::udp` datagram og bulk sending/mottaking        |
| `uds`      | `net`                           | `hio::uds` Unix-domene-sokkellar                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS-løysar                                |
| `fs`       | backend `fs`                    | `hio::fs` asynkrone filar                            |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` for TLS-strømar i brukarmodus                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Kontrakt for dynamisk sertifikatcache og -lasting på eina kjerne i `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | valfri avlasting av TLS til kjernen etter handskakinga                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON-begjæringsbrønn                                 |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` for HTTP-tenar                              |
| `srv-mw`   | `srv`                          | `hio::srv` for generelt HTTP-mellomvare                          |
| `srv-tls`  | `srv`, `tls`                   | TLS-håndtrykk på tenarsida
| `srv-h2`   | `srv`                           | HTTP/2-tenar
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3-tenar
| `srv-cert` | `srv-tls`, `cert`              | TLS-tjenar som dynamisk løyser opp sertifikat etter SNI                      |
| `signal`   | `hio_signal`, bakende `signal`     | `hio::signal` signalstrøm                                 |
| `shm`      | `hio_queue`                     | Delt minne i `hio::shm`
| `watch`    | backend `watch`                 | `hio::watch` katalog- og monteringslytting           |
| `proc`     | backend `proc`                  | `hio::proc` underprosessar                           |
| `tty`      | backend `tty`                   | `hio::tty` terminalinformasjon                       |
| `ext`      | `hio_fs`                       | Hjelpefunksjonar for filsystemutvidingar i `hio_fs::ext`
| `bare`     | `hio_bare`                      | Bare-metal-backend                                   |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inkluderer `srv-h2`/`srv-h3`/`srv-cert`, men ikkje `mock` og `bare` |

På `target_os = "none"` kan ein kompilere `bare`, `net`, `fs`, `watch`, `proc`, `tty` og `shm`-snitt; den vertsspesifikke `Runtime`-en og vertsnivå-element som `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` er ikkje tilgjengelege, og kan ikkje kompilerast ved aktivering (`unresolved import` eller manglande `std`).
