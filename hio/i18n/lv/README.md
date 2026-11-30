# hio

Katra koda asinhronā runtime saskarne. Lietojums paļaujas tikai uz šo vienu crate; platformas aizmugurē daļa statiski noteikta kompilācijas laikā: Linux — io_uring vai epoll, macOS — kqueue, Windows — IOCP, kaila aparatūra — plates nodrošinātais pabeigšanas apļa.

Katrs slānis aktivizēts pēc nepieciešamības: tīkls (TCP/UDP/UDS), faili, DNS, TLS, HTTP klients, signāli, taimeri, starpkodu plānošana un kanāli. Nav globālas darba pārvilšanas, nav starpkodu kopīgā stāvokļa; katram kodolam ir sava vadītājs, bufera pulks un uzdevumu rinda, starpkodu sadarbība notiek tikai ar ziņām un noamudināšanu.

## Galvenās īpašības

- Viena atkarība: lietojumprogrammā raksta tikai `use hio::...`, aimugures un domēna pakotnes statiski saliek funkcijas, platformas izvēle nenonāk katrā izsaukumā.
- Katra koda izslēgums: viens `Runtime` vadina vienu kodolu, uzdevumiem nav vajadzīga `Send`, vadītājs, bufera pulks un rindas netiek pārstiegti starp šķiedrām.
- Statiski platformas pseidonīki: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` kompilācijas laikā saistīti ar mērķa sistēmu, biznesa kods tā dēļ monomorfizējas.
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
- `spawn` / `spawn_in`: ierindo `!Send` uzdevumu šī koda plānošanas grupā, atgriež gaidāmu `JoinHandle`.
- `spawn_blocking`: nodod bloķējošo apvalku šī koda slīpi sāktajam darba šķiedru pulkam.
- `set_group_share` / `group_share`: pielāgo plānošanas grupas godīgās daļas.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: izlasa šī koda vadītāju, spējas, profilu un noamudināšanas rokturi.
- `current_driver` / `try_current_driver`: runtime iekšpusē atgriež pašlaika koda vadītāju.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` un `hio::tty` atbilstoši funkcijām atklāj atbilstošu krāšu tipus. `hio::time` nodrošina `sleep`, `timeout` un `interval`; `hio::topo` nodrošina topoloģijas noteikšanu, pieejamo kodolu sarakstu un kodola piesaisti.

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
| `udp`      | `net`                           | `hio::udp` datagrams un masu sūtīšana/ņemšana                          |
| `uds`      | `net`                           | `hio::uds` UNIX domēna soketi                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` rezolutors                                    |
| `fs`       | aimugure `fs`                       | `hio::fs` asinhronās failu darbības                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS plūsmas                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klients                               |
| `req-json` | `req`                           | JSON pieprasījuma korpuss                            |
| `signal`   | `hio_signal`                    | `hio::signal` signālu plūsma                                 |
| `shm`      | `chan`                          | `hio::shm` koplietotā atmiņa                                  |
| `watch`    | aimugure `watch`                    | `hio::watch` direktoriju un montējumu uzraudzība                          |
| `proc`     | aimugure `proc`                     | `hio::proc` apakšproceses                                   |
| `tty`      | aimugure `tty`                      | `hio::tty` termināļa informācija                                  |
| `ext`      | `fs`, `net` paplašinājumi     | Paplašināti faila un ligznu parametri                 |
| `pass`     | `uds`                           | Unix domēna deskriptoru pārsūtīšana                   |
| `bare`     | `hio_bare`                      | krāsā aizmugure                                             |
| `full`     | Viss                            | Pilns salikumss                                      |

`target_os = "none"` ļauj tikai `bare`, `net`, `fs` un `watch` šķeltas: saimniekam paredzētie `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` un `mock` kailā aparatūrā nav pieejami, iedarbinot izdots skaidrs diagnostikas ziņojums ar `compile_error!`.
