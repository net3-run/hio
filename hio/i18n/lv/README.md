# hio

Asinhronā izpildlaika fasāde ar vienu pavedienu uz kodolu. Lietotne ir atkarīga tikai no šī crate, un platformas backend tiek statiski izvēlēts kompilācijas laikā: Linux izmanto io_uring vai epoll, macOS — kqueue, Windows — IOCP, bet bare metal — plates nodrošināto pabeigšanas gredzenu.

Pakotnes nosaukums un bibliotēkas nosaukums ir `hio`. Tādi savienojuma simboli kā plānošanas grupas, kanālu veidu atzīmes un kTLS konversija ir atzīmēti ar `#[doc(hidden)]`; backend līgumi, piemēram, `DriverCfg` un `PollMode`, tagad tiek eksponēti caur `hio::r#trait`, un publisko virsmu nosaka šādi moduļi.

Katrs slānis aktivizēts pēc nepieciešamības: tīkls (TCP/UDP/UDS), faili, DNS, TLS, HTTP klients, signāli, taimeri, starpkodu plānošana un kanāli. Nav globālas darba pārvilšanas, nav starpkodu kopīgā stāvokļa; katram kodolam ir sava vadītājs, bufera pulks un uzdevumu rinda, starpkodu sadarbība notiek tikai ar ziņām un noamudināšanu.

## Galvenās īpašības

- Viena atkarība: lietojumprogrammā raksta tikai `use hio::...`, aimugures un domēna pakotnes statiski saliek funkcijas, platformas izvēle nenonāk katrā izsaukumā.
- Katra koda izslēgums: viens `Runtime` vadina vienu kodolu, uzdevumiem nav vajadzīga `Send`, vadītājs, bufera pulks un rindas netiek pārstiegti starp šķiedrām.
- Statiskie platformas aliasi: `PlatPlatform`, `PlatDriver` un `PlatTopo` kompilācijas laikā tiek piesaistīti mērķa sistēmai, un lietotnes kods uz to pamata tiek monomorfizēts; `PlatWake` ir `local_wake` atgrieztais modināšanas rokturis.
- Aparatūras profils: `RuntimeBuilder` pēc iestatījuma un aparatūras detektēšanas izved apļa dziļumu, gaidīšanas veidu un bloķējošā pulka maksimumu, `Runtime::profile` ziņo faktiski derīgo vērtību.
- Dubultrežima ieeja: `Runtime::block_on` – manuāla vadīšana, `#[hio::main]` un `#[hio::test]` kompilācijas laikā saliek viena kodola vai simetrisko daudzkodolu ieeju.
- Perpendikulāras īpašības: tīkls, faili, DNS, TLS, HTTP, signāli, kanāli, starpkodu tīkli — katrs atsevišķi slēdzams, neaktivizētie slāņi nenonāk atkarību grafā.
- Kaila aparatūras saskarne: ar `target_os = "none"` kompilēts ar `#![no_std]` + `alloc`, saglabāti apgabala tipi, noņemts saimniekam paredzētais `Runtime`.

## Lietošana un interfeiss

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Izveido vienkoda runtime, notikumu cikls saistīts ar pašlaika šķiedru.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Uzdevumiem nav vajadzīga `Send`, var aizturēt `Rc` un `RefCell` u.c. vienas šķiedras stāvokli.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Vienskoda runtime

`Runtime::new` veidots ar noklusējuma konfigurāciju; ja jānorāda aizmugurē daļa, profils vai koda pievienojums, izmanto `RuntimeBuilder`.

- `RuntimeBuilder::new`: noklusējumā `Backend::Auto`, `ProfilePreset::Balanced`, bez koda pievienojuma.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` un `Iocp`; norādot šīs platformas netiekamo ciklu, `build` atgriež `Unsupported`.
- `preset` / `profile`: izvēlies profilu vai tieši uzinstalē izvedu `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: saista vienu loģisko kodolu, kodolu grupu vai tuvāko NUMA mezglu.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: laika riteņa skāles un apļa ģeometrija.
- `build`: izveido `Runtime`; kodola noraidītu poll vai reģistrāciju atgriež, un `profile` to godīgi ziņo.

`Runtime` nodrošina:

- `block_on`: pašlaika šķiedrā vadina vienu nākotni, ienākot uzinstalē aktīvo vadītāja kontekstu.
- `spawn` / `spawn_in`: ievieto `!Send` uzdevumu šī kodola plānošanas grupā un atgriež gaidāmu `JoinHandle`; plānošanas grupas un daļu regulēšanas elementi ir pieejami no `hio::rt::tuning`.
- `spawn_blocking`: nodod bloķējošo apvalku šī koda slīpi sāktajam darba šķiedru pulkam.
- `set_group_share` / `group_share`: pielāgo plānošanas grupas godīgās daļas.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: izlasa šī koda vadītāju, spējas, profilu un noamudināšanas rokturi.
- `current_driver` / `try_current_driver`: runtime iekšpusē atgriež pašlaika koda vadītāju.

### Fiksētie buferi

`hio::fs` eksponē jau backendā realizēto reģistrēto buferu lasīšanu/rakstīšanu; izsaucējam nav jānosauc `io_uring` tipi:

- `fixed_buf`: vai pašreizējais draivers fiksē reģistrētos buferus; `epoll`, `kqueue` un IOCP atgriež `false`, bare metal nesniedz šo fasāžu kopu.
- `register_buf_li` / `unregister_buf_li`: reģistrē nepārtrauktu atmiņas apgabalu kā fiksētu buferi; reģistrācijas laikā šo atmiņu nedrīkst atbrīvot vai realocēt.

Pēc reģistrācijas parastie `read_at` / `write_at` automātiski pārslēgsies uz `READ_FIXED` / `WRITE_FIXED`, kad buferis pilnībā atradīsies kādā reģistrētā slotā; buferi, kas atrodas ārpus tā, turpinās iet parasto ceļu. Fiksētās pārsūtīšanas joprojām pārnes bufera īpašumtiesības, un, kad future tiek atcelta, draivers patur buferi līdz pabeigšanai, tāpēc nav nepieciešama papildu neapstrādātu rādītāju saskarne. Biežs reģistrācijas neveiksmes iemesls ir kodola locked-memory ierobežojums; šajā gadījumā `fixed_buf` joprojām ir `true`, un izsaucējam pēc `register_buf_li` atgrieztās vērtības jāizlemj, vai turpināt reģistrāciju. `unregister_buf_li` ir `unsafe`: reģistrāciju drīkst atcelt tikai pēc tam, kad visas fiksētās pārsūtīšanas ir pabeigtas.

### Daudzkods un makro ieeja

`run_each` katram kodolam izveido saistītu `Runtime`, simetriski izpilda to pašu apvalku, beigās savāc rezultātus kodolu secībā.

```rust
use hio_trait::Placement;

// 4 kodi katrs atgriež savu indeksu.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` un `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pāreksportē ar `macro` funkciju. Noklusējumā `mode = "master"`; ja `mode = "each"`, katrā kodolā izpildās sava kopija, atgriež kodola Nr. 0 vērtību.

```rust
use std::io;

// Kompilācijas laikā saliek vienskoda ieeju.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Aparatūras profils

`ProfilePreset` ir `Balanced`, `Latency`, `Throughput` un `LowMemory`. `Runtime::profile` atgriež vadītāja faktiski pieņemto apļa dziļumu, `poll_mode`, `napi`, `page_byte` u.c.; kodola noraidītus pieprasījumus parāda kā atgriezenisko vērtību, nerasot pieprasīto vērtību par patiesu.

### Moduļu pāreksportēšana

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` un `hio::tty` pēc funkcijas atklāj atbilstošā crate tipus. `hio::rt` sniedz `Runtime`, `CoreCtx`, `run_each` un statiskos platformas pēseņus; tā `tuning` apakšmodulis atklāj plānošanas grupas, izspiešanu un kodola stāvokļa pielāgošanu; `hio::r#trait` sniedz apakšslāņa līgumus, piemēram, `DriverCfg`, `PollMode` un `SetupTier`. `hio::time` sniedz `sleep`, `timeout` un `interval`; `hio::topo` sniedz topoloģijas noteikšanu, pieejamo kodolu sarakstu un kodola piesaisti. `hio::tcp` papildus sniedz `listen`, `listen_reused`, `connect` un `connect_host`; `hio::idle` ar `idle-poll` funkciju sniedz `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` un `idle_set_on`; `hio::dns` ar `tcp` funkciju pārrada `connect_happy` un `connect_happy_with`; `hio::tls` pārrada `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` un `ktls_compiled`.

## Īpašību slēdzene

| Īpašība    | Ieslēdz kopā                    | Jaunā spēja                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Noklusējums | `macro`                        | `Runtime`, platformas pseidonīki un makro ieeja      |
| `macro`    | nav                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nav                              | `hio::sync` viena kodola sinhronizācijas primitīvi                             |
| `mesh`     | nav                              | `hio::mesh` starpkodolu plānošana                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokojošie un asinhronie kanāli                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | aimugure `net`                      | `hio::net` soketu pamatne                                |
| `tcp`      | `net`                           | `hio::tcp` TCP plūsmas un klausīšana                              |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` liela blīvuma tukšgaitas TCP kopā klausīšanās (bez karā ceļa izmaksu parastajā darbā) |
| `udp`      | `net`                           | `hio::udp` datagrams un masu sūtīšana/ņemšana                          |
| `uds`      | `net`                           | `hio::uds` UNIX domēna soketi                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` rezolutors                                    |
| `fs`       | aimugure `fs`                       | `hio::fs` asinhronās failu darbības                                   |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS plūsma                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klients                               |
| `req-json` | `req`                           | JSON pieprasījuma korpuss                            |
| `signal`   | `hio_signal`, apakšslāņa `signal`     | `hio::signal` signālu plūsma                                 |
| `shm`      | `chan`                          | `hio::shm` koplietotā atmiņa                                  |
| `watch`    | aimugure `watch`                    | `hio::watch` direktoriju un montējumu uzraudzība                          |
| `proc`     | aimugure `proc`                     | `hio::proc` apakšproceses                                   |
| `tty`      | aimugure `tty`                      | `hio::tty` termināļa informācija                                  |
| `ext`      | `fs`, `net` paplašinājumi     | Paplašināti faila un ligznu parametri                 |
| `pass`     | `uds`                           | Unix domēna deskriptoru pārsūtīšana                   |
| `bare`     | `hio_bare`                      | krāsā aizmugure                                             |
| `full`     | Viss                            | Pilns salikumss                                      |

`target_os = "none"` ļauj tikai `bare`, `net`, `fs` un `watch` šķeltas: saimniekam paredzētie `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` un `mock` kailā aparatūrā nav pieejami, iedarbinot izdots skaidrs diagnostikas ziņojums ar `compile_error!`.
