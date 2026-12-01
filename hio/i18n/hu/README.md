# hio

Magonkénti, szálhoz kötött aszinkron futtatóközeg-burkolat. Az alkalmazás egyetlen crate-re támaszkodik; a platform-meghajtót fordításkor statikusan választják ki: Linuxon io_uring vagy epoll, macOS-on kqueue, Windowson IOCP, bare-metal esetén a lapkakészlet által biztosított teljesítési gyűrű.

A rétegek igény szerint aktiválhatók: hálózat (TCP/UDP/UDS), fájl, DNS, TLS, HTTP-kliens, jelzések, időzítők, magok közti ütemezés és csatornák. Nincs globális munkalopás, nincs magok közti megosztott állapot; minden mag saját meghajtót, puffertárcsát és feladat-sorokat birtokol, a magok közti kommunikáció csak üzenetekkel és ébresztésekkel történik.

## Főbb jellemzők

- Egyetlen függőség: az alkalmazás csak `use hio::...`-t ír, a backendek és a tartomanyi csomagok a feature-eken keresztül statikusan összeszerelődnek, a platformválasztás nem történik meg minden egyes híváskor.
- Magonkénti kizárólag: egy `Runtime` egy magot hajt, a feladatok nem igényelnek `Send`-et, a meghajtó, a puffertárcsa és a sorok nem lépnek át szálhatárokon.
- Statikus platform-aliasok: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` fordításkor rögzítik a célrendszert, az üzemi kód ezek alapján monomorfizálódik.
- Hardverprofil: a `RuntimeBuilder` előre definiált elrekeszek és hardverdetektálás alapján levezti a gyűrűmélységet, a várakozási módot és a blokkoló-pool felső korlátját; a `Runtime::profile` az élesben hatályos értékeket jelenti.
- Kétmódusú belépési pont: `Runtime::block_on` manuális meghajtású, `#[hio::main]` és `#[hio::test]` fordítási időben összeszereli az egymagos vagy szimmetrikus többmagos belépési pontot.
- Ortogonális feature-ok: hálózat, fájl, DNS, TLS, HTTP, jelzések, csatornák, magok közti háló mindegyik saját feature-kappal rendelkezik; a nem aktivált rétegek nem jelennek meg a függőséggráfban.
- Bare-metal burkolat: `target_os = "none"` esetén `#![no_std]` + `alloc` fordítással, a tartomány-típusok megőrzése, a gazda-specifikus `Runtime` eltávolítása.

## Használat és interfész

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Egyetlen magos futtatóközeg létrehozása, az eseménykörforgás a jelenlegi szálhoz kötve.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // A feladatok nem igényelnek Send-et; single-threaded állapotokat, pl. Rc-t és RefCell-t is foghatnak.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Egymagos futtatóközeg

`Runtime::new` alapértelmezett beállításokkal hozza létre; ha a meghajtót, a profilt vagy a magkötést kell megadni, `RuntimeBuilder` használata szükséges.

- `RuntimeBuilder::new`: alapértelmezetten `Backend::Auto`, `ProfilePreset::Balanced`, nincs magkötés.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` és `Iocp`; ha olyan gyűrűt adunk meg, amelyet az aktuális platform nem támogat, a `build` `Unsupported`-ot ad vissza.
- `preset` / `profile`: profilszint választása, vagy közvetlenül egy levezetett `HardwareProfile` telepítése.
- `pin_cpu` / `pin_li` / `numa_local`: egyetlen logikai maghoz, egy magcsoporthoz vagy a legközelebbi NUMA-csomphoz kötve.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: időkerék-beosztás és gyűrű-geometria.
- `build`: `Runtime` létrehozása; a mag által elutasított lekérdezések vagy regisztrációk visszaállítási értékre mennek, és a `profile` azt hitelesen jelenti.

A `Runtime` a következőket biztosítja:

- `block_on`: egy future-t hajt a jelenlegi szálon; a belépés során aktív meghajtói kontextust állít be.
- `spawn` / `spawn_in`: `!Send` feladatot rendel a jelenlegi mag ütemezési csoportjába, várható `JoinHandle`-t ad vissza.
- `spawn_blocking`: a blokkoló bezárófüggvényt a jelenlegi mag késleltetett indítási munkaszál-pooljához adja.
- `set_group_share` / `group_share`: az ütemezési csoport méltányos részarányának beállítása.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: a jelenlegi mag meghajtójának, képességeinek, profiljának és ébresztési fogantjának elolvasása.
- `current_driver` / `try_current_driver`: a futtatóközeg belső logikájában a jelenlegi mag meghajtójának visszakeresése.

### Többmagos és makro belépési pontok

`run_each`: minden maghoz kötött `Runtime`-t hoz létre, ugyanazt a bezárófüggvényt szimmetrikusan hajtja, végül magrendezés szerint gyűjti az eredményeket.

```rust
use hio_trait::Placement;

// 4 mag mindegyike saját indexét adja vissza.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Az [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) újraexportálja az `#[hio::main]`-t és az `#[hio::test]`-et a `macro` feature alatt. Alapértelmezett `mode = "master"`; `mode = "each"` esetén minden mag saját példányt futtat, és a 0-s mag értékét adja vissza.

```rust
use std::io;

// Fordításkor egyetlen magos belépési pont összeépítése.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardverprofil

Elérhető `ProfilePreset`-ek: `Balanced`, `Latency`, `Throughput` és `LowMemory`. A `Runtime::profile` a meghajtó által ténylegesen elfogadott gyűrűmélységet, `poll_mode`-ot, `napi`-t, `page_byte`-t stb. adja vissza; a mag által elutasított kérelmek visszaállítási értékkel jelennek meg, a kért értéket nem írija tényként.

### Modul-újraexportálás

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` és `hio::tty` a feature-eken keresztül a megfelelő crate típusait teszik elérhetővé. `hio::time` biztosít `sleep`, `timeout` és `interval`-t; `hio::topo` biztosít topológia-felderítést, elérhető magok listáját és magkötést.

## Feature-kapu

| Feature    | Egységesen engedélyezett        | Új képességek                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Alapértelmezett | `macro`                       | `Runtime`, platform-aliasok és makro belépési pontok |
| `macro`    | Nincs                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nincs                              | `hio::sync` egymagos szinkronizációs primitívek                             |
| `mesh`     | Nincs                              | `hio::mesh` magok közötti ütemezés                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkoló és aszinkron csatornák                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                      | `hio::net` socket-alapréteg                                |
| `tcp`      | `net`                           | `hio::tcp` TCP áram és figyelés                              |
| `udp`      | `net`                           | `hio::udp` datagram és tétel-egységű adás-vevés                          |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` feloldó                                    |
| `fs`       | backend `fs`                       | `hio::fs` aszinkron fájlműveletek                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS áram                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP kliens                               |
| `req-json` | `req`                           | JSON kérelemtest                                      |
| `signal`   | `hio_signal`                    | `hio::signal` jel-áram                                 |
| `shm`      | `chan`                          | `hio::shm` közös memória                                  |
| `watch`    | backend `watch`                    | `hio::watch` könyvtár- és mount-figyelés                          |
| `proc`     | backend `proc`                     | `hio::proc` alprocesszus                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminál-információk                                  |
| `ext`      | `fs`, `net` kiterjesztések     | Kiterjesztett fájl- és szoket-opciók                 |
| `pass`     | `uds`                           | Unix-domain deskriptor-átadás                         |
| `bare`     | `hio_bare`                      | Meztelen gép backend                                             |
| `full`     | Mind                            | Teljes összeállítás                                   |

`target_os = "none"` esetén csak `bare`, `net`, `fs` és `watch` szeletek engedélyezettek: a gazda-specifikus `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` és `mock` bare-metalon nem elérhetők; engedélyezés esetén `compile_error!` ad pontos diagnózist.
