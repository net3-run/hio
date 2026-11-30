# hio

Façadë e runtime-it asinkrone me thel çdo bërës. Aplikacioni varet vetëm nga ky crate; sfondi i platformës përzgjidhet statikisht në kohën e kompilimit: Linux përdor io_uring ose epoll, macOS përdor kqueue, Windows përdor IOCP, baremetal përdor unazën e përfundimit që ofron pllaka.

Çdo shtesë aktivizohet sipas nevojës: rrjeti (TCP/UDP/UDS), skedarët, DNS, TLS, klienti HTTP, sinjalet, timerët, planifikimi ndër-bërës dhe kanale. Nuk ka vjedhje globale pune, as gjendje të përbashkët ndër-bërës; çdo bërës ka drejtuesit, rezervat e buferëve dhe kuartet e detyrave të vetë, ndërkohë që bashkëpunimi ndër-bërës ndodh vetëm përmes mesazheve dhe zgjeghjeve.

## Vetitë kryesore

- Dhënie e vetme: Aplikacioni shkruan vetëm `use hio::...`, sfondet dhe paketat e fushës mbledhen statikisht me anë të veçorive, zgjedhja e platformës nuk bie në çdo thirrje.
- Ekzclusive çdo bërës: Një `Runtime` drejton një bërës, detyrat nuk kërkojnë `Send`, drejtuesit, rezervat e buferëve dhe kuartet nuk kërcejnë thel.
- Aliket statike të platformës: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` lidhen me sistemin e synuar në kohën e kompilimit; kodi i biznesit monomorfizohet në bazë të tyre.
- Shkallë hardware: `RuntimeBuilder` përllogarit thellësinë e unazës, mënyrën e pritjes dhe kufirin e rezervës së bllokimit sipas paraprakeve dhe zbulimit të harduerit; `Runtime::profile` raporton vlerat efektive reale.
- Hyje dyshpirtëse: `Runtime::block_on` drejton manualisht; `#[hio::main]` dhe `#[hio::test]` mbledhen në kohën e kompilimit si hyje me një bërës ose shumë bërës simetrikë.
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
- `spawn` / `spawn_in`: vendos detyra `!Send` në grupin e planifikimit të këtij bërësi; kthen `JoinHandle` të pritshëm.
- `spawn_blocking`: dorëzon klopën bllokuese te rezervja e thelleve të punës me nisje vonë të këtij bërësi.
- `set_group_share` / `group_share`: rregullon pjesën e drejtë të grupit të planifikimit.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lexon drejtuesin, aftësitë, shkallën dhe dorën e zgjeghjes të këtij bërësi.
- `current_driver` / `try_current_driver`: brenda runtime-it merr drejtuesin e bërësit aktual.

### Shumë bërës dhe hyrjet makro

`run_each` ndërtet një `Runtime` të lidhur për çdo bërës, ekzekuton simetrikisht të njëjtin klop dhe në fund mbledh rezultatet sipas rendit të bërësve.

```rust
use hio_trait::Placement;

// 4 bërës çdo kthen indeksin e vet.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` dhe `#[hio::test]` riejeksportohen nga [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) nën veçorinë `macro`. Paraprak `mode = "master"`; me `mode = "each"` çdo bërës ekzekuton një kopje dhe kthen vlerën e bërësit 0.

```rust
use std::io;

// Ndarja në kohën e kompilimit e hyrjes me një bërës.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Shkallë hardware

`ProfilePreset` ka `Balanced`, `Latency`, `Throughput` dhe `LowMemory`. `Runtime::profile` kthen thellësinë e unazës që drejtuesi pranoi realisht, `poll_mode`, `napi`, `page_byte` etj.; kërkesat e refuzuara nga bërthama shfaqen si vlera të tërhequra, vlera e kërkuar nuk trajtohet si e fakti.

### Riejeksporti i moduleve

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` dhe `hio::tty` i ekspozojnë tipet e crate-it përkatës sipas veçorive. `hio::time` ofron `sleep`, `timeout` dhe `interval`; `hio::topo` ofron zbulim të topologjisë, listë bërësish të disponueshëm dhe lidhje me bërës.

## Portëzimi i veçorive

| Veçoria    | Aktivizon                       | Aftësi e re                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Paraprake  | `macro`                         | `Runtime`, alikat e platformës dhe hyrjet makro     |
| `macro`    | Asnjë                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Asnjë                         | `hio::sync` primitivat e sinkronizimit me një bërës  |
| `mesh`     | Asnjë                         | `hio::mesh` planifikim ndër-bërës                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` kanale bllokuese dhe asinkrone          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Sfondi `net`                    | `hio::net` baza e soketeve                           |
| `tcp`      | `net`                           | `hio::tcp` rrjedhja TCP dhe dëgjimi                  |
| `udp`      | `net`                           | `hio::udp` datagrame dhe dërgim/pranim në masë       |
| `uds`      | `net`                           | `hio::uds` soketet e domenit Unix                   |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analizuesi                                |
| `fs`       | Sfondi `fs`                     | `hio::fs` skedarët asinkronë                        |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` rrjedhja TLS                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` klienti HTTP                              |
| `req-json` | `req`                           | Trupi i kërkesës JSON                                |
| `signal`   | `hio_signal`                    | `hio::signal` rrjedhja e sinjaleve                   |
| `shm`      | `chan`                          | `hio::shm` kujtesha e përbashkët                     |
| `watch`    | Sfondi `watch`                  | `hio::watch` dëgjimi i katalogut dhe montimeve       |
| `proc`     | Sfondi `proc`                   | `hio::proc` nën-përgjithësitë                        |
| `tty`      | Sfondi `tty`                    | `hio::tty` të dhënat e terminalit                    |
| `ext`      | Zgjatjet `fs`, `net`           | Zgjedhje të zgjatura skedarësh dhe soketesh          |
| `pass`     | `uds`                           | Përparim i deskritorëve të domenit Unix              |
| `bare`     | `hio_bare`                      | Sfondi baremetal                                     |
| `full`     | Të gjitha                      | Ndarje e plotë                                       |

`target_os = "none"` lejon vetëm fashat `bare`, `net`, `fs` dhe `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` dhe `mock` të veçanët për agруnt nuk janë të përdorshëm në baremetal; kur aktivizohen, jepet diagnozë e qartë me `compile_error!`.
