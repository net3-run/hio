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

### Signāli un Ctrl+C

`hio::signal` nodod signālu plūsmas, vienreizēju gaidīšanu, pārlādēšanu un izslēgšanas aizlāga, kā arī Ctrl+C ieejas punktu, kura netieši saistīta ar pašreizējo izpildlaiku. `ShutdownFlag` reģistrē Ctrl+C (`watch_ctrl_c_shutdown` ietver arī Unix `SIGTERM`) aizlāgā, ko var koplietot starp kodoliem; kadrēšanas ciklam, kurā nav iespējams gaidīt, pietiek starp kadrām pārbaudīt `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Izsaukšana ārpus izpildlaika atgriež kļūdu, vairs netiek samazināta uz false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Atjauno termināli, izdod kopsavilkumu un beidz darbu.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: izveido aizlāgu, pārbauda to, izlasa signāla veidu, manuāli iestata un atiestata.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: pašreizējā izpildlaikā attiecīgi uzklausa Ctrl+C un izslēgšanas signālus, reģistrē piegādi jau esošajā aizlāgā un atgriež backend `SignalWatch`; izsaukšana ārpus izpildlaika atgriež kļūdu.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: pirmās piegādes brīdī vienreiz izpilda atgriezenisko saiti; uzdevums joprojām pieder pašreizējā izpildlaika sesijai.

`SignalWatch` iznīcināšanas gadījumā tiek atbrīvots tikai rokturis, bet novērošanas uzdevums turpina pastāvēt kopā ar izpildlaiku; atcelšanas gadījumā izsaukt tā `abort`.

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

### HTTP servera daļa

Aktivizējot funkciju `srv`, `hio::srv` piesaista `hio_srv` pašreizējās platformas draiverim un nodrošina `Server::bind` un `with_ctrl_c`, kas netieši ņem pašreizējo izpildlaiku:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Uzklausīšanas adrese tiek piesaistīta izpildlaika kodolam; Ctrl+C aizlāgs tiek uzstādīts līdz ar to.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: piesaista pašreizējā izpildlaika kodolu, skaidri norādīto tīkla kodolu vai jau uzklausītu ligzdu.
- `with_ctrl_c`: uzstāda Ctrl+C / `SIGTERM` novērošanu, ko `serve` aktivizē tikai vienreiz; ekvivalenti nodošanai `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: atgriež `hio_srv::Server` ar skaidri norādītiem draivera parametriem.
- `with_tls` un `serve_h3` ieviestas attiecīgi ar funkcijām `srv-tls` un `srv-h3`.

### Aparatūras profils

`ProfilePreset` ir `Balanced`, `Latency`, `Throughput` un `LowMemory`. `Runtime::profile` atgriež vadītāja faktiski pieņemto apļa dziļumu, `poll_mode`, `napi`, `page_byte` u.c.; kodola noraidītus pieprasījumus parāda kā atgriezenisko vērtību, nerasot pieprasīto vērtību par patiesu.

### Moduļu pāreksportēšana

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` un `hio::tty` atbilstoši funkcionalitātei atklāj attiecīgo crate tipus. `hio::rt` nodrošina `Runtime`, `CoreCtx`, `run_each` un statiskus platformas pseidonīmus (tostarp `PlatWake`), bet tā apakšmodulis `tuning` atklā plānošanas grupu, pārrāvuma un kodolu stāvokļa optimizācijas; `hio::r#trait` nodrošina `DriverCfg`, `PollMode`, `SetupTier` un citus aizmugures saskarnes līgumus. `hio::time` nodrošina `sleep`, `timeout`, `interval`, `TimerSlot` un sienas pulkstenīša lasīšanu; `hio::slab` papildus pārpublicē intruzīvus sarakstus, `WakerSlot`, `WeakHookList` un atliktu rindu; `hio::buf` papildus pārpublicē `ManagedBuf` un resursu baseina kopēšanas primitīvus; `hio::sync` ietver `watch` plašsaziņas kanālu; `hio::topo` nodrošina topoloģijas noteikšanu, pieejamo kodolu sarakstu un piesaisti kodoliem. `hio::tcp` papildus nodrošina `listen`, `listen_reused`, `connect` un `connect_host`; `hio::idle` ar funkcionalitāti `idle` nodrošina `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` un `idle_set_on`; `hio::dns` ar funkcionalitāti `tcp` pārpublicē `connect_happy` un `connect_happy_with`; `hio::tls` pārpublicē `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` un `ktls_compiled`; `hio::cert` ar funkcionalitāti `cert` apvienoti pārpublicē `hio_cert` un `hio_cert_trait`; `hio::signal` papildus nodrošina `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` un `watch_ctrl_c*`. Pavedienu konteksta piekļuves funkcijas un atmodināšanas āķi vienoti iegūst no crate saknes: `current_driver`, `current_net_core`, `current_resolver` (un tā `try_` formas) kā arī `register_wake_hook` / `unregister_wake_hook`.

## Īpašību slēdzene

| Īpašība    | Ieslēdz kopā                    | Jaunā spēja                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Pēc noklusējuma | `macro`, `epoll`, `uring` | `Runtime`, platformas pseidonīmi, makro ieejas un noklusējuma notikumu cilpa |
| `macro`    | nav                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nav                              | `hio::sync` viena kodola sinhronizācijas primitīvi                             |
| `mesh`     | nav                              | `hio::mesh` starpkodolu plānošana                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokojošie un asinhronie kanāli                           |
| `net`      | aimugure `net`                      | `hio::net` soketu pamatne                                |
| `tcp`      | `net`                           | `hio::tcp` TCP plūsmas un klausīšana                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` blīvas neaktīvās TCP masveida uzklausīšana (bez parastā darba ceļa slodzes) |
| `udp`      | `net`                           | `hio::udp` datagrams un masu sūtīšana/ņemšana                          |
| `uds`      | `net`                           | `hio::uds` UNIX domēna soketi                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` rezolutors                                    |
| `fs`       | aimugure `fs`                       | `hio::fs` asinhronās failu darbības                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` lietotāja režīma TLS straumes             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` viena kodola dinamiskā sertifikātu kešatmiņa un ielādes līgums               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | pēc saskaņošanas izvēles kodola TLS atslodze        |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klients                               |
| `req-json` | `req`                           | JSON pieprasījuma korpuss                            |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP servera daļa                        |
| `srv-mw`   | `srv`                          | `hio::srv` universāls HTTP starpārpakalpojums       |
| `srv-tls`  | `srv`、`tls`                   | Servera TLS sasaistes procedūra                                      |
| `srv-h2`   | `srv`                           | HTTP/2 serveris                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 serveris                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS serveris, kas dinamiski izšķir sertifikātus pēc SNI                      |
| `signal`   | `hio_signal`, apakšslāņa `signal`     | `hio::signal` signālu plūsma                                 |
| `shm`      | `hio_queue`                     | `hio::shm` koplietotā atmiņa                                  |
| `watch`    | aimugure `watch`                    | `hio::watch` direktoriju un montējumu uzraudzība                          |
| `proc`     | aimugure `proc`                     | `hio::proc` apakšproceses                                   |
| `tty`      | aimugure `tty`                      | `hio::tty` termināļa informācija                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` failu sistēmas paplašinājuma ērtfunkcijas                    |
| `bare`     | `hio_bare`                      | krāsā aizmugure                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Ietver `srv-h2`/`srv-h3`/`srv-cert`, neietver `mock` un `bare` |

`target_os = "none"` vidē var kompilēt `bare`, `net`, `fs`, `watch`, `proc`, `tty` un `shm` šķēlus; saimniekprogrammai paredzētais `Runtime`, kā arī `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` un citi saimniekprogrammas līmeņa komponenti nav pieejami — to aktivizēšanas gadījumā kompilācija neizdosies (`unresolved import` vai trūkstošs `std`).
