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

### Asta hardware

`ProfilePreset` `Balanced`, `Latency`, `Throughput` û `LowMemory` hene. `Runtime::profile` kûrahiya xêlê ku drîver rast qebûl kir, `poll_mode`, `napi`, `page_byte` û hwd vedigerîne; daxwazên ku navxweyî red kirin bi nirxên vegerê xuya dibin, nirxa daxwazê wekî rastîn nayê nivîsîn.

### Derxistina nû ya modulên

Her yek ji `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` û `hio::tty` li gorî taybetmendiyan tiyên crate-ên bijêrkirî derdixe holê. `hio::rt` `Runtime`, `CoreCtx`, `run_each` û navgoyên statîk ên platformê peyda dike; modulê wê yê binî `tuning` koma rêzkirinê, peşînhatin û rastkirina rewşa çekê derdixe holê; `hio::r#trait` peymanên paşverok ên wekî `DriverCfg`, `PollMode` û `SetupTier` peyda dike. `hio::time` `sleep`, `timeout` û `interval` peyda dike; `hio::topo` şopandina topolojîyê, lîsteya çekên berdest û girêdana çekê peyda dike. `hio::tcp` ji bilî vê `listen`, `listen_reused`, `connect` û `connect_host` peyda dike; `hio::idle` di bin taybetmendî `idle-poll` de `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` û `idle_set_on` peyda dike; `hio::dns` di bin taybetmendî `tcp` de `connect_happy` û `connect_happy_with` dîsa derdixe holê; `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` û `ktls_compiled` dîsa derdixe holê.

## Derveçandina bi feature

| Feature       | Bi hev ve dike                          | Hêza nû                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Domend       | `macro`                         | `Runtime`, navên platformê û deroşandina macro  |
| `macro`    | Tune                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Tune                           | Rêzimanên heman-dema yê ser-tekane yê `hio::sync`    |
| `mesh`     | Tune                           | Planbûna navber-ser ya `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                   | Kanala raket û ne-raket a `hio::chan`                 |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | aliyê paşê `net`              | Bingeha sokereta `hio::net`                           |
| `tcp`      | `net`                           | Ber û guhdarîkirina TCP ya `hio::tcp`                |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` guhêdana batch a TCP ya vala bi tîrbûna bilind (qewareya sifir li ser rêya germ a normal) |
| `udp`      | `net`                           | Databag û raberûgirtina komî ya `hio::udp`           |
| `uds`      | `net`                           | Sokereta navbera Unix ya `hio::uds`                  |
| `dns`      | `net`, `udp`, `sync`            | Şîrovekerê `hio::dns`                                |
| `fs`       | aliyê paşê `fs`                 | Pelên ne-raket ê `hio::fs`                            |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | rêya TLS ya `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Karta HTTP ya `hio::req`                             |
| `req-json` | `req`                           | Laşê daxwazê JSON                               |
| `signal`   | `hio_signal`、paşverok `signal`     | rêya sînyalan ya `hio::signal`                                 |
| `shm`      | `chan`                          | Bîrxaneya parve ya `hio::shm`                         |
| `watch`    | aliyê paşê `watch`              | Guhdarîkirina peldar û montê ya `hio::watch`          |
| `proc`     | aliyê paşê `proc`               | Prosesê zarok yê `hio::proc`                          |
| `tty`      | aliyê paşê `tty`                | Agahiyên terminalê ya `hio::tty`                      |
| `ext`      | Firehkirina `fs`, `net`         | Vîyeyên firehkirinê yên dosya û socket          |
| `pass`     | `uds`                           | Derbasbûna nîşankera qada Unix                  |
| `bare`     | `hio_bare`                      | Aliyê paşê zindî                                     |
| `full`     | Hemû                            | Komkirina temam                                 |

`target_os = "none"` tenê perçeyên `bare`, `net`, `fs` û `watch` dizane: `Runtime`-ên xasê host, `chan`, `dns`, `mesh`, `signal`, `tls` û `mock` li ser bare-metal guncawar nîn in, dema tên vekirin bi `compile_error!` texmînek rasterast tê dayîn.
