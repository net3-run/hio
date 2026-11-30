# hio

Rûpêla runtime-a asînkron a per-xêl û per-çekirkekî. Sepan tenê li ser vê yek crate`ê texmîn e, paşnavê platformê di dema kombînasyonê de bi statîk tê diyarkirin: Linux bi io_uring an epoll bikar tîne, macOS bi kqueue, Windows bi IOCP, û bare-metal bi xêla temamkirinê ya nîv-çîp.

Her qat li gorî hewazê tê vekirin: tor (TCP/UDP/UDS), dosya, DNS, TLS, HTTP client, sînyal, timer, rêvejandina navber-çekirkekî û kanal. Ne xwezdîtiya kar a global heye, ne jî rewşa parvekirî ya navber-çekirkekî; her çekirkek drîver, torba buffer û rêzika karê xwe dimale, navber-çekirkekî tenê bi peyv û vekirinê li hev dike.

## Taybetmendiyên sereke

- Yek texmîn: sepan tenê `use hio::...` dinivîse, paşnav û pakêtên qadî bi feature-yên statîk tên komkirin, hilbijartina platformê di her bînkaranînê de nayê ketin.
- Per-çekirkekî tenê: yek `Runtime` yek çekirkek dikişîne, kar `Send` nexwaze, drîver, torba buffer û rêzik navber-xêl nadin.
- Navên statîk ên platformê: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` di dema kombînasyonê de ji bo sîstema armancê tên girêdan, koda karê li gorî wan monomorpîze dibe.
- Asta hardware: `RuntimeBuilder` li gorî destpêk û şopandina hardwareê kûrahiya xêl, awayê çavêkirinê û sînorê havzeya astengkirinê derdixîne, `Runtime::profile` nirxên rastîn ên çalak nîşan dide.
- Dûvêlî: `Runtime::block_on` bi dest dikişîne, `#[hio::main]` û `#[hio::test]` di dema kombînasyonê de deroşandina yek-çekirkekî an symmetric multiprocessing (SMP) diafirîne.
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
- `spawn` / `spawn_in`: karekî `!Send` dixe koma rêvejandina vê çekirkekî, `JoinHandle`-ya çavêkirinbar vedigerîne.
- `spawn_blocking`: girtina astengkirinê dide havzeya xêlên kar ên vê çekirkekî ku hêlî dest pê kirin.
- `set_group_share` / `group_share`: sîsa weqên koma rêvejandinê rasterast dike.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: drîver, hêz, ast û desteka vekirinê ya vê çekirkekî dixwîne.
- `current_driver` / `try_current_driver`: navxweyî runtime drîverê çekirkeka niha vedigere.

### Çekirkeka pir û deroşandina macro

`run_each` ji bo her çekirkekî `Runtime`-ya girêdayî ava dike, li ser heman girtinê bi awayekî simetrîk dikişîne, di dawî de encaman li gorî rêza çekirkekî kom dike.

```rust
use hio_trait::Placement;

// 4 çekirkek her yek jindara xwe vedigerîne.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` û `#[hio::test]` ji hêla [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) li ser feature`a `macro` ve tên derxistina nû. Domend `mode = "master"`; dema `mode = "each"` her çekirkek nûmahekek dikişîne, nirxa çekirkeka 0 vedigerîne.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` û `hio::tty` li gorî feature-an cureyên crate-ê têne derxistin. `hio::time` `sleep`, `timeout` û `interval` dide; `hio::topo` şopandina topologiyê, lîsteya çekirkekên guncawar û girêdana çekirkekê dide.

## Derveçandina bi feature

| Feature       | Bi hev ve dike                          | Hêza nû                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Domend       | `macro`                         | `Runtime`, navên platformê û deroşandina macro  |
| `macro`    | Ne heye                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ne heye                         | Cureyên heman-xêl ên `hio::sync`               |
| `mesh`     | Ne heye                         | Rêvejandina navber-çekirkekî ya `hio::mesh`    |
| `chan`     | `hio_chan/rt`                   | Kanalekî astengkirî û asînkron ê `hio::chan`   |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Paşnav `net`                    | Binge-ya socket a `hio::net`                    |
| `tcp`      | `net`                           | Rêka TCP û guhdarîkirina `hio::tcp`            |
| `udp`      | `net`                           | Datagram û şandina komkî ya `hio::udp`          |
| `uds`      | `net`                           | Socketên qada Unix ê `hio::uds`                 |
| `dns`      | `net`, `udp`, `sync`            | Parsekerê `hio::dns`                            |
| `fs`       | Paşnav `fs`                     | Dosyayên asînkron ê `hio::fs`                  |
| `tls`      | `hio_tls/ktls`                  | Rêka TLS ya `hio::tls`                          |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | HTTP client a `hio::req`                        |
| `req-json` | `req`                           | Laşê daxwazê JSON                               |
| `signal`   | `hio_signal`                    | Rêla sînyalan ya `hio::signal`                  |
| `shm`      | `chan`                          | Bîra parvekirî ya `hio::shm`                    |
| `watch`    | Paşnav `watch`                  | Guhdarîkirina qada û montajê ya `hio::watch`   |
| `proc`     | Paşnav `proc`                   | Pêvajoya perê `hio::proc`                      |
| `tty`      | Paşnav `tty`                    | Agahdariya terminalê ya `hio::tty`              |
| `ext`      | Firehkirina `fs`, `net`         | Vîyeyên firehkirinê yên dosya û socket          |
| `pass`     | `uds`                           | Derbasbûna nîşankera qada Unix                  |
| `bare`     | `hio_bare`                      | Paşnavê bare-metal                              |
| `full`     | Hemû                            | Komkirina temam                                 |

`target_os = "none"` tenê perçeyên `bare`, `net`, `fs` û `watch` dizane: `Runtime`-ên xasê host, `chan`, `dns`, `mesh`, `signal`, `tls` û `mock` li ser bare-metal guncawar nîn in, dema tên vekirin bi `compile_error!` texmînek rasterast tê dayîn.
