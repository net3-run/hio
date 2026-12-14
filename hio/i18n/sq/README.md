# hio

Fasadë e runtime-it asinkron një-thread për çdo bërthamë. Aplikacioni varet vetëm nga ky crate; backend-i i platformës zgjidhet statikisht në kohën e përpilimit: Linux përdor io_uring ose epoll, macOS përdor kqueue, Windows përdor IOCP, ndërsa bare metal përdor unazën e përfundimit të ofruar nga pllaka.

Emri i paketës dhe emri i bibliotekës janë të dy `hio`. Grupet e planifikimit, etiketat e llojit të kanalit dhe simbolet e lidhjes si transformimet kTLS shënohen si `#[doc(hidden)]`; kontratat e backend-it si `DriverCfg` dhe `PollMode` ekspozohen tani nga `hio::r#trait`, dhe sipërfaqja publike përcaktohet nga modulet e mëposhtme.

Çdo shtesë aktivizohet sipas nevojës: rrjeti (TCP/UDP/UDS), skedarët, DNS, TLS, klienti HTTP, sinjalet, timerët, planifikimi ndër-bërës dhe kanale. Nuk ka vjedhje globale pune, as gjendje të përbashkët ndër-bërës; çdo bërës ka drejtuesit, rezervat e buferëve dhe kuartet e detyrave të vetë, ndërkohë që bashkëpunimi ndër-bërës ndodh vetëm përmes mesazheve dhe zgjeghjeve.

## Vetitë kryesore

- Varësi e vetme: aplikimet shkruajnë vetëm `use hio::...`, backend-et dhe paketat e fushës montohen statikisht përmes veçorive, zgjedhja e platformës nuk bie në çdo thirrje.
- Ekzclusive çdo bërës: Një `Runtime` drejton një bërës, detyrat nuk kërkojnë `Send`, drejtuesit, rezervat e buferëve dhe kuartet nuk kërcejnë thel.
- Aliaset statike të platformës: `PlatPlatform`, `PlatDriver` dhe `PlatTopo` lidhen me sistemin e synuar në kohën e përpilimit dhe kodi i biznesit monomorfizohet sipas tyre; `PlatWake` është doreza e zgjimit e kthyer nga `local_wake`.
- Shkallë hardware: `RuntimeBuilder` përllogarit thellësinë e unazës, mënyrën e pritjes dhe kufirin e rezervës së bllokimit sipas paraprakeve dhe zbulimit të harduerit; `Runtime::profile` raporton vlerat efektive reale.
- Hyrje me dy modalitete: `Runtime::block_on` drejtuar manualisht, `#[hio::main]` dhe `#[hio::test]` montohen në kohën e kompilimit për hyrje me bërthamë të vetme ose bërthama simetrike të shumëfishta.
- Veçori ortogonale: rrjeti, skedarët, DNS, TLS, HTTP, sinjalet, kanale dhe rrjetë ndër-bërës janë çdo i portëzuar veç e veç; shtresat e papërdorura nuk hyjnë në grafikun e varësive.
- Façadë baremetal: me `target_os = "none"` kompilohet me `#![no_std]` + `alloc`, ruhen tipet e fushës, hiqet `Runtime`-i i veçantë i agруnt.

## Përdorimi dhe interfaçi

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Ndërtim i runtime-it me një bërës; cicli i ngjarjeve lidhet me thelin aktual.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Detyrat nuk kërkojnë Send; mund të kapin gjendje me thel të vetëm si Rc dhe RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime me një bërës

`Runtime::new` ndërtet me konfigurimin paraprak; kur kërkohet përcaktimi i sfondit, shkallës ose lidhjes me bërësin përdoret `RuntimeBuilder`.

- `RuntimeBuilder::new`: paraprak `Backend::Auto`, `ProfilePreset::Balanced`, pa lidhje me bërës.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` dhe `Iocp`; kur caktohet një cikël që platforma aktuale nuk e mbështet, `build` kthen `Unsupported`.
- `preset` / `profile`: zgjedhje e shkallës, ose vendosje e drejtpërdrejtë e `HardwareProfile` të përllogaritur.
- `pin_cpu` / `pin_li` / `numa_local`: lidhje e një bërësi logjik veç, një grup bërësish ose një nodi NUMA më afër.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: shkallat e rrotës së kohës dhe gjeometria e unazës.
- `build`: krijon `Runtime`; ankimet ose regjistrimet e refuzuara nga bërthama tërhiqen dhe `profile` i raporton me saktësi.

`Runtime` ofron:

- `block_on`: drejton një future në thelin aktual; gjatë hyrjes vendos kontekstin aktiv të drejtuesit.
- `spawn` / `spawn_in`: vendosin detyra `!Send` në radhë në grupin e planifikimit të bërthamës aktuale dhe kthejnë një `JoinHandle` që mund të pritet; grupet e planifikimit dhe mjetet e rregullimit të kuotave merren nga `hio::rt::tuning`.
- `spawn_blocking`: dorëzon klopën bllokuese te rezervja e thelleve të punës me nisje vonë të këtij bërësi.
- `set_group_share` / `group_share`: rregullon pjesën e drejtë të grupit të planifikimit.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lexon drejtuesin, aftësitë, shkallën dhe dorën e zgjeghjes të këtij bërësi.
- `current_driver` / `try_current_driver`: brenda runtime-it merr drejtuesin e bërësit aktual.

### Sinjale dhe Ctrl+C

`hio::signal` zbulon rrjedhën e sinjaleve, pritjen njëherëshe, karikimin e tepërt dhe bllokimin e mbylljes, si edhe hyrjen e Ctrl+C të lidhur në mënyrë të nënkuptuar me rrethin aktual të ekzekutimit. `ShutdownFlag` regjistron Ctrl+C (`watch_ctrl_c_shutdown` përfshin gjithashtu `SIGTERM` të Unix-it) në një bllokim që mund të ndahet ndërmjet bërthamave; cikleve të kuadrove që nuk mund të presin u mjafton të kontrollojnë `hit` ndërmjet kuadrove.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Thirrjet jashtë rrethit të ekzekutimit kthejnë gabim dhe nuk shndërrohen më në false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Riktheje terminalin, shtyp përmbledhjen dhe pastaj dal.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: krijon bllokimin, kontrollon, lexon llojin e sinjalit, e vendos dhe e rimërisht manualisht.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: dëgjojnë përkatësisht Ctrl+C dhe sinjalin e mbylljes në rrethin aktual të ekzekutimit, e regjistrojnë dorëzimin në bllokimin ekzistues dhe kthejnë `SignalWatch`-in e backend-it; thirrjet jashtë rrethit kthejnë gabim.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ekzekutojnë një thirrje kthimi një herë gjatë dorëzimit të parë; detyra mbetet pjesë e rrethit aktual të ekzekutimit.

Kur `SignalWatch` hedhet, çaktivizohet vetëm doreza; detyra e dëgjimit vazhdon të ekzistojë së bashku me rrethin e ekzekutimit. Për ta anuluar, thirr `abort`-in e tij.

### Buferë të fiksuar

`hio::fs` ekspozon lexim/shkrim me bufer të regjistruar që backend-i ka zbatuar tashmë; thirrësi nuk ka nevojë të emërojë llojin `io_uring`:

- `fixed_buf`: nëse drejtuesi aktual përdor buferë të regjistruar të fiksuar; `epoll`, `kqueue` dhe IOCP kthejnë `false`, ndërsa bare metal nuk ofron këtë grup fasadash.
- `register_buf_li` / `unregister_buf_li`: regjistrojnë një segment memorieje të vazhdueshme si bufer të fiksuar; gjatë regjistrimit ky segment memorieje nuk duhet të lirohet ose të rishpërndahet.

Pas regjistrimit, `read_at` / `write_at` normalisht kalojnë automatikisht në `READ_FIXED` / `WRITE_FIXED` kur buferi bie plotësisht brenda një sloti regjistrimi të caktuar; buferët që bien jashtë vazhdojnë të përdorin rrugën normale. Transferimet e fiksuara ende mbajnë pronësinë e buferit; kur future anulohet, drejtuesi e mban buferin deri në përfundim, prandaj nuk nevojitet një ndërfaqe shtesë me tregues të papërpunuar. Shkaku i zakonshëm i dështimit të regjistrimit është kufiri i memories së bllokuar (locked-memory) i kernelit; në këtë rast `fixed_buf` mbetet `true`, dhe thirrësi duhet të vendosë në bazë të vlerës së kthyer nga `register_buf_li` nëse do të vazhdojë regjistrimin. `unregister_buf_li` është `unsafe`: çregjistrimi duhet të bëhet vetëm pasi të përfundojnë të gjitha transferimet e fiksuara.

### Shumë bërës dhe hyrjet makro

`run_each` ndërtet një `Runtime` të lidhur për çdo bërës, ekzekuton simetrikisht të njëjtin klop dhe në fund mbledh rezultatet sipas rendit të bërësve.

```rust
use hio_trait::Placement;

// 4 bërës çdo kthen indeksin e vet.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` dhe `#[hio::test]` rieksportohen nga [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) nën veçorin `macro`. Parazgjedhurja `mode = "master"`; kur `mode = "each"`, çdo bërthamë ekzekuton një kopje, duke kthyer vlerën e bërthamës 0.

```rust
use std::io;

// Ndarja në kohën e kompilimit e hyrjes me një bërës.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Shërbim HTTP

Pasi të aktivizohet veçoria `srv`, `hio::srv` e lidh `hio_srv` me pajësin e platformës aktuale dhe ofron `Server::bind` me marrjen në mënyrë të nënkuptuar të rrethit aktual, si edhe `with_ctrl_c`:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Adresa e dëgjimit lidhet me bërthamën e rrethit të ekzekutimit dhe bllokimi i Ctrl+C instaloher bashkë me të.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: lidhen me bërthamën e rrethit aktual të ekzekutimit, me bërthamën e rrjetit të shprehur ose me sokete që tashmë po dëgjojnë.
- `with_ctrl_c`: instalon monitorimin e Ctrl+C / `SIGTERM` që `serve` e aktivizon vetëm një herë; është e barabartë me kalimin e `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: kthejnë `hio_srv::Server` me parametra të shprehur të pajësit.
- `with_tls` dhe `serve_h3` futen përkatësisht nga veçoritë `srv-tls` dhe `srv-h3`.

### Shkallë hardware

`ProfilePreset` ka `Balanced`, `Latency`, `Throughput` dhe `LowMemory`. `Runtime::profile` kthen thellësinë e unazës që drejtuesi pranoi realisht, `poll_mode`, `napi`, `page_byte` etj.; kërkesat e refuzuara nga bërthama shfaqen si vlera të tërhequra, vlera e kërkuar nuk trajtohet si e fakti.

### Riejeksporti i moduleve

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` dhe `hio::tty` nxjerrin llojet përkatëse të crate-it sipas veçorive. `hio::rt` ofron `Runtime`, `CoreCtx`, `run_each` dhe aliasë statikë platforme (përfshirë `PlatWake`); nënmoduli `tuning` nxjerr rregullimin e grupave të planifikimit, ndërprerjes dhe gjendjes së bërthamave; `hio::r#trait` ofron kontrata backendi si `DriverCfg`, `PollMode` dhe `SetupTier`. `hio::time` ofron `sleep`, `timeout`, `interval`, `TimerSlot` dhe leximin e orës së botës; `hio::slab` shton ri-eksportimin e listave intruzive, `WakerSlot`, `WeakHookList` dhe radhëve të vonuara; `hio::buf` shton ri-eksportimin e `ManagedBuf` dhe primitiveve të kopjimit me pishinë; `hio::sync` përmban kanalin e transmetimit `watch`; `hio::topo` ofron zbulimin e topologjisë, listën e bërthamave të disponueshme dhe lidhjen me bërthamë. `hio::tcp` ofron gjithashtu `listen`, `listen_reused`, `connect` dhe `connect_host`; `hio::idle`, nën veçorinë `idle`, ofron `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` dhe `idle_set_on`; `hio::dns`, nën veçorinë `tcp`, ri-eksporton `connect_happy` dhe `connect_happy_with`; `hio::tls` ri-eksporton `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` dhe `ktls_compiled`; `hio::cert`, nën veçorinë `cert`, bashkon dhe ri-eksporton `hio_cert` dhe `hio_cert_trait`; `hio::signal` ofron gjithashtu `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` dhe `watch_ctrl_c*`. Qasësit e kontekstit të thread-it dhe varset pas zgjimit merren të gjitha nga rrënja e crate-it: `current_driver`, `current_net_core`, `current_resolver` (dhe format e `try_`) dhe `register_wake_hook` / `unregister_wake_hook`.

## Portëzimi i veçorive

| Veçoria    | Aktivizon                       | Aftësi e re                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Parazgjedhur       | `macro`, `epoll`, `uring`       | `Runtime`, emërime alternative të platformës, hyrje makrosh dhe cikël parazgjedhur i ngjarjeve            |
| `macro`    | Asnjë                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Asnjë                              | Primitivat sinkrone me bërthamë të vetme `hio::sync`                             |
| `mesh`     | Asnjë                              | Planifikimi mes bërthamave `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | Kanale bllokuese dhe asinkrone `hio::chan`                           |
| `net`      | Backend `net`                      | Baza e soketave `hio::net`                                |
| `tcp`      | `net`                           | Rryma TCP dhe dëgjimi `hio::tcp`                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | Dëgjim batch me dendësi të lartë i TCP-ve në pushim nga `hio::idle` (pa kosto në rrugën normale të nxehtë) |
| `udp`      | `net`                           | Paketat UDP dhe dërgim-pranimi në lote `hio::udp`                          |
| `uds`      | `net`                           | Soketat në domenin Unix `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | Analizuesi `hio::dns`                                    |
| `fs`       | Backend `fs`                       | Skedarët asinkronë `hio::fs`                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | Flukse TLS në nivel përdoruesi nga `hio::tls`                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Kontrata për cache-in dinamik të certifikatave në një bërthamë dhe ngarkimit brenda `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Çngarkim opsional TLS në bërthamë pas dorëzimin                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Klienti HTTP `hio::req`                               |
| `req-json` | `req`                           | Trupi i kërkesës JSON                                |
| `srv`      | `hio_srv`, `tcp`, `signal` | Shërbim HTTP nga `hio::srv`                              |
| `srv-mw`   | `srv`                          | Middleware i përgjithshëm HTTP nga `hio::srv`                          |
| `srv-tls`  | `srv`, `tls`                   | Dorezimi TLS në anën e serverit                                      |
| `srv-h2`   | `srv`                           | Serveri HTTP/2                                        |
| `srv-h3`   | `srv-tls`, `udp`                | Serveri HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Shërbim TLS që zgjidh dinamikisht certifikatat sipas SNI-së                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` rrjedë sinjal                                 |
| `shm`      | `hio_queue`                     | Memoria e përbashkët `hio::shm`                                  |
| `watch`    | Backend `watch`                    | Vëzhgimi i direktorive dhe montimeve `hio::watch`                          |
| `proc`     | Backend `proc`                     | Nën-procesi `hio::proc`                                   |
| `tty`      | Backend `tty`                      | Të dhënat e terminalit `hio::tty`                                  |
| `ext`      | `hio_fs`                       | Funksione praktike për zgjerimin e sistemit të skedarëve `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | Backend bare-metal                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Përfshin `srv-h2`/`srv-h3`/`srv-cert`, por jo `mock` dhe `bare` |

Në `target_os = "none"` mund të kompjilohen slice-ët `bare`、`net`、`fs`、`watch`、`proc`、`tty` dhe `shm`; `Runtime`-i specifik për host-in, si dhe `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` etj. në nivelin e host-it nuk janë të përdorshëm, pas aktivizimit nuk mund të kompjilohen (`unresolved import` ose mungon `std`).
