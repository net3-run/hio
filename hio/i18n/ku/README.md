# hio

Rûyê runtimeyê async ê yek-thread ji bo her coreyê. Sepan tenê bi vî crateyê yekê ve girêdayî ye; backendê platformê di dema compileyê de bi awayekî statîk tê hilbijartin: Linux io_uring an epoll bikar tîne, macOS kqueue, Windows IOCP, û bare-metal jî completion ringa ku board peyda dike bikar tîne.

Navê pakêtê û pirtûkxaneyê her du `hio` ne. Sembolên wiring ên wek komên schedulekirinê, tagên cureyên kanalan û veguherînên kTLS bi `#[doc(hidden)]` têne nîşankirin; peymanên backendê yên wek `DriverCfg` û `PollMode` niha ji hêla `hio::r#trait` ve têne eşkerekirin, û rûyê giştî li gor modulên jêrîn e.

Her qat li gorî hewazê tê vekirin: tor (TCP/UDP/UDS), dosya, DNS, TLS, HTTP client, sînyal, timer, rêvejandina navber-çekirkekî û kanal. Ne xwezdîtiya kar a global heye, ne jî rewşa parvekirî ya navber-çekirkekî; her çekirkek drîver, torba buffer û rêzika karê xwe dimale, navber-çekirkekî tenê bi peyv û vekirinê li hev dike.

## Taybetmendiyên sereke

- Girêdayî yekane: Sepik tenê `use hio::...` dinivîsin; aliyê paşê û paketa qadê bi taybetmendiyan statîk tê cemandin, hilbijartina platformê nakeve ser her bixebûnê.
- Per-çekirkekî tenê: yek `Runtime` yek çekirkek dikişîne, kar `Send` nexwaze, drîver, torba buffer û rêzik navber-xêl nadin.
- Aliasên platformê yên statîk: `PlatPlatform`, `PlatDriver` û `PlatTopo` di dema compileyê de bi pergalê hedef ve têne girêdan; koda karsaziyê li gor wan tê monomorfîzekirin; `PlatWake` handleya hişyarkirinê ye ku `local_wake` vedigerîne.
- Asta hardware: `RuntimeBuilder` li gorî destpêk û şopandina hardwareê kûrahiya xêl, awayê çavêkirinê û sînorê havzeya astengkirinê derdixîne, `Runtime::profile` nirxên rastîn ên çalak nîşan dide.
- Navçûyên du-şêwe: `Runtime::block_on` bi dest ve tê birrîn, `#[hio::main]` û `#[hio::test]` di dema kompîlasyonê de navçûyên ser-tekane an pir-ser-hevseng cem din.
- Feature-yên orthogonal: tor, dosya, DNS, TLS, HTTP, sînyal, kanal, tora navber-çekirkekî her yek bi xwe derveçîne, qatên ne-vekirî nakevin şûbe texmînê.
- Rûpêla bare-metal: bi `target_os = "none"` bi `#![no_std]` + `alloc` tê kombînasyonkirin, cureyên qadî tên parastin, `Runtime`-ên xasê host tên derxistin.

## Bikaranîn û navber

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Runtime-a yek-çekirkekî ava dike, xêla bûyeran li ser xêla niha digirêje.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Kar hewceya `Send` nake, dikare rewşên per-xêl wekî `Rc` û `RefCell` bigire.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime-a yek-çekirkekî

`Runtime::new` bi rêkûpêka domendî ava dike; dema hewce ye paşnav, ast an girêdana çekirkekê diyar bikê `RuntimeBuilder` bikar bîne.

- `RuntimeBuilder::new`: domend `Backend::Auto`, `ProfilePreset::Balanced`, çekirkek nayê girêdan.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` û `Iocp`; dema xêla ku platforma niha destek nake bê diyarkirin, `build` `Unsupported` vedigerîne.
- `preset` / `profile`: astê dibijêre, an rasterast `HardwareProfile`-ya derxistî saz dike.
- `pin_cpu` / `pin_li` / `numa_local`: yek çekirkeka lojîkî, komê çekirkek an nîv-çîpa NUMA ya nêzîk digirêje.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: pîvana timerê û geometrîya xêlê.
- `build`: `Runtime`-ek diafirîne; poll an kayîta ku navxweyî red dike vedigere, û ji hêla `profile`-ê bi rastî tê raporkirin.

`Runtime` vê dide:

- `block_on`: li ser xêla niha yek future dikişîne, di nav de konteksta drîverê çalak saz dike.
- `spawn` / `spawn_in`: karên `!Send` di nav koma schedulekirinê ya vê coreyê de têne rêzkirin, û `JoinHandle`ekî ku dikare bê await kirin vedigerînin; komên schedulekirinê û amûrên tuning ên parçeyan ji `hio::rt::tuning` têne standin.
- `spawn_blocking`: girtina astengkirinê dide havzeya xêlên kar ên vê çekirkekî ku hêlî dest pê kirin.
- `set_group_share` / `group_share`: sîsa weqên koma rêvejandinê rasterast dike.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: drîver, hêz, ast û desteka vekirinê ya vê çekirkekî dixwîne.
- `current_driver` / `try_current_driver`: navxweyî runtime drîverê çekirkeka niha vedigere.

### Sînyal û Ctrl+C

`hio::signal` herikîna sînyalan, bendana carekê, bar-kirina din û kilîta girtinê eşkere dike, herwiha xala ketina Ctrl+C a bi awayekî veşartî girêdayî dema heyî. `ShutdownFlag` Ctrl+C (`watch_ctrl_c_shutdown` herwiha `SIGTERM` a Unixê dihewîne) di kilîtekî de tomar dike ku di navbera navokan de tê parvekirin; çerxa çarçoveyan ku nikare bendê bike tenê divê di navbera çarçoveyan de `hit` bipejirîne.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Heke derveyî dema xebitandinê bê gazîkirin, xeletî vedigere; êdî wekî false nayê kurtkirin.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Termînal vedigire, kurtasî çap dike, paşê derdikeve.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: kilîtê diafirînin, pejîrandin, xwendina cureya sînyalê, danîna bi destan û radankin.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: li ser dema heyî bi rêzê li Ctrl+C û sînyalên girtinê guhdarî dikin, radestkirin di kilîta heyî de tomar dikin û `SignalWatch` a paşve vedigerînin; gazîkirina derveyî dema xebitandinê xeletî vedigerîne.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: di radestkirina yekem de carekê paşvevedanê pêk tînin, erk hîn jî bi dema heyî re girêdayî dimîne.

Gava `SignalWatch` tê avêtin, tenê dest tê betalkirin; erka guhdarîkirinê hîn jî bi dema xebitandinê re sax dimîne; heke betalkirin pêwîst be, `abort` a wê bizanînin.

### Bufferên fixed

`hio::fs` xwendin û nivîsandina bufferên tomar kirî yên ku backend ji berê ve pêk anîne eşkere dike, û bangker ne pêwîst e cureyên `io_uring` bi nav bike:

- `fixed_buf`: gelo driverê heyî bufferên tomar kirî yên fixed piştgirî dike; `epoll`, `kqueue` û IOCP `false` vedigerînin, û bare-metal vî kome rûyê peyda nake.
- `register_buf_li` / `unregister_buf_li`: perçeyek bîra berdewam wek bufferê fixed tomar dikin; di dema tomarê de ev perçeya bîrê ne divê bê serbestkirin an dîsa veqetandin.

Piştî tomarê, `read_at` / `write_at` yên asayî, dema ku buffer bi tevahî di nav slota tomar kirîyekê de bikeve, bi awayekî otomatîkî diguherin bo `READ_FIXED` / `WRITE_FIXED`; bufferên ku li derve dimînin rêya asayî didomînin. Veguhestina fixed hîn jî xwedîtiya bufferê bi xwe re digire, û dema ku future bê betalkirin driver bufferê heta temambûnê digire, ji ber vê yekê interfaceya raw pointer a zêde ne pêwîst e. Sedema gelemperî ya têkbûna tomarê sînora locked-memory ya kernelê ye; di vê rewşê de `fixed_buf` hîn jî `true` ye, û bangker divê li gor nirxa vegerê ya `register_buf_li` biryar bide ka tomarê bidomîne an na. `unregister_buf_li` `unsafe` ye: beriya unregisterkirinê divê hemî veguhestinên fixed biqedin.

### Çekirkeka pir û deroşandina macro

`run_each` ji bo her çekirkekî `Runtime`-ya girêdayî ava dike, li ser heman girtinê bi awayekî simetrîk dikişîne, di dawî de encaman li gorî rêza çekirkekî kom dike.

```rust
use hio_trait::Placement;

// 4 çekirkek her yek jindara xwe vedigerîne.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` û `#[hio::test]` ji [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) li binê taybetmendiya `macro` têne vederxistin. Bi awayê default `mode = "master"`; dema `mode = "each"` ye her ser nûserokekê dixe, nirxa serê 0-ê vedigerîne.

```rust
use std::io;

// Deroşandina yek-çekirkekî di dema kombînasyonê de tê komkirin.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Xizmetkarê HTTP

Piştî çalakkirina taybetmendiya `srv`, `hio::srv` `hio_srv` li ser ajokera platforma heyî sabît dike û `Server::bind` û `with_ctrl_c` yên ku bi awayekî veşartî dema heyî distînin peyda dike:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Adresa guhdarîkirinê li ser navoka dema xebitandinê tê girêdan, kilîta Ctrl+C jî bi wê re tê sazkirin.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: girêdana navoka dema heyî, navoka torê ya eşkere an soketa guhdarîkirî.
- `with_ctrl_c`: guhdarîkirina Ctrl+C / `SIGTERM` a ku tenê carekê ji aliyê `serve` ve tê çalakirin saz dike; ev bi derxistina `ShutdownFlag::new()` re wekhev e.
- `as_inner` / `into_inner`: `hio_srv::Server` a ku parametreyên ajokerê de eşkere ne vedigerîne.
- `with_tls` û `serve_h3` bi rêzê ji aliyê taybetmendiyên `srv-tls` û `srv-h3` ve tên peyda kirin.

### Asta hardware

`ProfilePreset` `Balanced`, `Latency`, `Throughput` û `LowMemory` hene. `Runtime::profile` kûrahiya xêlê ku drîver rast qebûl kir, `poll_mode`, `napi`, `page_byte` û hwd vedigerîne; daxwazên ku navxweyî red kirin bi nirxên vegerê xuya dibin, nirxa daxwazê wekî rastîn nayê nivîsîn.

### Derxistina nû ya modulên

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` û `hio::tty` li gorî taybetmendiyê cureyên crate-yên têkildar eşkere dikin. `hio::rt` `Runtime`、`CoreCtx`、`run_each` û navên cuda yên statîk ên platformê (di nav de `PlatWake`) peyda dike; binmodula wê ya `tuning` komên plankirinê, pêşengkirinê û sererastkirina rewşa navikan eşkere dike; `hio::r#trait` `DriverCfg`、`PollMode` û `SetupTier` û peymanên din ên paşveynê peyda dike. `hio::time` `sleep`、`timeout`、`interval`、`TimerSlot` û xwendina saeta rastîn peyda dike; `hio::slab` ji nû ve derxistinên lîsteyên girêdayî yên navxweyî, `WakerSlot`、`WeakHookList` û rêzên paşxistî pêşniyar dike; `hio::buf` ji nû ve derxistinên `ManagedBuf` û prensîbên kopîkirina pîlê pêşniyar dike; `hio::sync` kanala belavkirinê ya `watch` dihewîne; `hio::topo` keşifkirina topolojiyê, lîsteya navikên berdest û girêdana navikan peyda dike. `hio::tcp` herwiha `listen`、`listen_reused`、`connect` û `connect_host` peyda dike; `hio::idle` di bin taybetmendiya `idle` de `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` û `idle_set_on` peyda dike; `hio::dns` di bin taybetmendiya `tcp` de `connect_happy` û `connect_happy_with` ji nû ve derdixe; `hio::tls` `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` û `ktls_compiled` ji nû ve derdixe; `hio::cert` di bin taybetmendiya `cert` de `hio_cert` û `hio_cert_trait` bi hev re ji nû ve derdixe; `hio::signal` herwiha `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` û `watch_ctrl_c*` peyda dike. Akseskerên konteksta têlan û hookên piştî hişyarkirinê hemû ji kokê crate-yê tên girtin: `current_driver`、`current_net_core`、`current_resolver` (û formên wê yên `try_`) û `register_wake_hook` / `unregister_wake_hook`.

## Derveçandina bi feature

| Feature       | Bi hev ve dike                          | Hêza nû                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Binesazî       | `macro`、`epoll`、`uring`       | `Runtime`、navên statîk ên platformê、xalên ketina makroyan û çerxa bûyeran a binesazî            |
| `macro`    | Tune                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Tune                           | Rêzimanên heman-dema yê ser-tekane yê `hio::sync`    |
| `mesh`     | Tune                           | Planbûna navber-ser ya `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                   | Kanala raket û ne-raket a `hio::chan`                 |
| `net`      | aliyê paşê `net`              | Bingeha sokereta `hio::net`                           |
| `tcp`      | `net`                           | Ber û guhdarîkirina TCP ya `hio::tcp`                |
| `idle`    | `tcp`、`hio_tcp/idle`           | `hio::idle` guhdarîkirina komî ya TCP-ya vala bi tîrbûna bilind (bê xerckirina rêya germ a asayî) |
| `udp`      | `net`                           | Databag û raberûgirtina komî ya `hio::udp`           |
| `uds`      | `net`                           | Sokereta navbera Unix ya `hio::uds`                  |
| `dns`      | `net`, `udp`, `sync`            | Şîrovekerê `hio::dns`                                |
| `fs`       | aliyê paşê `fs`                 | Pelên ne-raket ê `hio::fs`                            |
| `tls`      | `hio_tls`、`hio_req?/tls`       | `hio::tls` herikên TLS ên di asta bikarhêner de                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | peymana depoyekê ya sertîfîkayên dînamîk ên yek-navikî û barandina wan di `hio::cert` de               |
| `ktls`     | `tls`、`hio_tls/ktls`、`hio_linux/ktls` | bêbarandina TLS a navokê ya vebijarkî piştî destpêkirina destdanê                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Karta HTTP ya `hio::req`                             |
| `req-json` | `req`                           | Laşê daxwazê JSON                               |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` xizmetkarê HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` navmijara giştî ya HTTP                          |
| `srv-tls`  | `srv`、`tls`                   | Destpêkirina TLS ya aliyê serverê                                      |
| `srv-h2`   | `srv`                           | Servera HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Servera HTTP/3                                        |
| `srv-cert` | `srv-tls`、`cert`              | xizmeta serverê ya TLS ku li gorî SNI-yê sertîfîkayan bi awayekî dînamîk şîfre dike                      |
| `signal`   | `hio_signal`、paşverok `signal`     | rêya sînyalan ya `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Bîra hevpar a `hio::shm`                                  |
| `watch`    | aliyê paşê `watch`              | Guhdarîkirina peldar û montê ya `hio::watch`          |
| `proc`     | aliyê paşê `proc`               | Prosesê zarok yê `hio::proc`                          |
| `tty`      | aliyê paşê `tty`                | Agahiyên terminalê ya `hio::tty`                      |
| `ext`      | `hio_fs`                       | Fonksiyonên hêsan ên berfirehkirina pergala pelan `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | Aliyê paşê zindî                                     |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` dihewîne, lê `mock` û `bare` nahewîne |

Li ser `target_os = "none"` dikare slice-ên `bare`、`net`、`fs`、`watch`、`proc`、`tty` û `shm` bên kompîlekirin; `Runtime`-a taybet ji bo hostê, herwiha `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` û yên din di asta hostê de neberdest in; piştî çalakkirinê nikarin bên kompîlekirin (`unresolved import` an `std` winda ye).
