# hio

Asinhroni runtime po jedru. Aplikacija je odvisna le od tega ene cratea; platformska ozadja se statično izberejo ob prevajanju: Linux uporablja io_uring ali epoll, macOS kqueue, Windows IOCP, gol sistem pa obroč dokončanja, ki ga zagotavlja ploščica.

Vsaka plast se omogoči po potrebi: omrežje (TCP/UDP/UDS), datoteke, DNS, TLS, HTTP klijent, signali, časovniki, medjedrsko zakazovanje in kanali. Ni globalnega krdenja dela niti medjedrskega skupnega stanja; vsako jedro ima svoj gončnik, pomnilniško skupino in vrsto nalog, med jedri pa sodelujejo le prek sporočil in zbujanja.

## Glavne lastnosti

- Ena odvisnost: aplikacija piše le `use hio::...`, ozadja in področna paketa se statično sestavijo s lastnostmi, izbira platforme pa se ne ponovi pri vsakem klicu.
- Izklučnost po jedru: en `Runtime` poganja eno jedro, naloge ne zahtevajo `Send`, gončnik, pomnilniška skupina in vrste ne presegajo posameznega potoka.
- Statični platniški vzdomki: `PlatPlatform`, `PlatDriver`, `PlatTopo` in `PlatWake` se ob prevajanju vežejo na ciljni sistem, poslovna koda pa se na podlagi tega monomorfizira.
- Strojarni razred: `RuntimeBuilder` izhaja globino obroča, način čakanja in zgornjo mejo blokirajoče skupine glede na prednastavitve in ugotovitve o strojnari, `Runtime::profile` pa poroča o dejansko veljavnih vrednostih.
- Vhod v dveh oblikah: `Runtime::block_on` poganja ročno, `#[hio::main]` in `#[hio::test]` pa sestavita enojedren ali simetrično večjedren vhod ob prevajanju.
- Pravokotne lastnosti: omrežje, datoteke, DNS, TLS, HTTP, signali, kanali in medjedrska mreža so vsake zaklenjene s svojo lastnostjo; neomogočene plasti ne vstopajo v graf odvisnosti.
- Fasada za gol sistem: ob `target_os = "none"` se prevaja z `#![no_std]` + `alloc`, ohranjajo se področni tipi, odstrani pa se gostiteljsko specifičen `Runtime`.

## Uporaba in vmesnik

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Zgradi enojedreno vrtnjo, zanka dogodkov se veže na trenutni potok.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Naloge ne potrebujejo Send, lahko pa zajamejo enojedrska stanja kot Rc in RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Enojedrna vrtnja

`Runtime::new` zgradi s privzeto nastavitev; če je treba določiti ozadje, razred ali vezanje na jedro, se uporabi `RuntimeBuilder`.

- `RuntimeBuilder::new`: privzeto `Backend::Auto`, `ProfilePreset::Balanced`, brez vezanja na jedro.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` in `Iocp`; če se določi zanka, ki jo trenutna platforma ne podpira, vrne `build` vrednost `Unsupported`.
- `preset` / `profile`: izbere razred ali neposredno namesti izpeljano `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: veže eno logično jedro, skupino jedri ali najbližji NUMA vozel.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: korak časovne zanke in geometrija obroča.
- `build`: ustvari `Runtime`; izpiti ali registracije, ki jih jedro zavrne, se izpadejo v rezervno vrednost, in `profile` o tem dejansko poroča.

`Runtime` ponuja:

- `block_on`: poganja eno prihodnost (future) v trenutnem potoku, med vstopom pa namesti kontekst dejavnega gončnika.
- `spawn` / `spawn_in`: vrsti `!Send` nalog v zakazovalno skupino tega jedra, vrne čakljiv `JoinHandle`.
- `spawn_blocking`: blokirajočo zaprto funkcijo odda v leno zagnano skupino delovnih potokov tega jedra.
- `set_group_share` / `group_share`: prilagodi pošten delež zakazovalne skupine.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: prebere gončnik, zmogljivosti, razred in ročaj zbujanja tega jedra.
- `current_driver` / `try_current_driver`: vzame gončnik trenutnega jedra znotraj vrtnje.

### Večjedrje in makro vhod

`run_each` za vsako jedro ustvari vezano `Runtime`, simetrično zažene isto zaprto funkcijo in na koncu po vrstnem redu jedri zbere rezultate.

```rust
use hio_trait::Placement;

// 4 jedra vsako vrne svojo indekso.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` in `#[hio::test]` se pod lastnostjo `macro` znova izvozi prek [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md). Privzeto je `mode = "master"`; ob `mode = "each"` vsako jedro zažene svojo kopijo in vrne vrednost jedra št. 0.

```rust
use std::io;

// Ob prevajanju sestavi enojedren vhod.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Strojarni razred

`ProfilePreset` ima `Balanced`, `Latency`, `Throughput` in `LowMemory`. `Runtime::profile` vrne globino obroča, `poll_mode`, `napi`, `page_byte` itd., ki jih gončnik dejansko sprejme; zavrnjene zahteve jedra se prikazujejo kot rezervne vrednosti, ne pa kot dejansko zahtevane.

### Ponovni izvoz moduli

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` in `hio::tty` pod lastnostmi izvozijo tipe ustreznih crateov. `hio::time` ponuja `sleep`, `timeout` in `interval`; `hio::topo` pa odkrivanje topologije, seznam na voljo jedri in vezanje na jedro.

## Krmiljenje lastnosti

| Lastnost    | Vkluči tudi                     | Nove zmogljivosti                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Privzeto    | `macro`                         | `Runtime`, platniški vzdomki in makro vhod             |
| `macro`     | Ni                              | `#[hio::main]`, `#[hio::test]`                        |
| `mock`      | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`   |
| `sync`      | Ni                              | `hio::sync` enojedrske sinhronizacijske prvine          |
| `mesh`      | Ni                              | `hio::mesh` medjedrsko zakazovanje                      |
| `chan`      | `hio_chan/rt`                   | `hio::chan` blokirajoči in asinhroni kanali             |
| `bytes`     | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                                  |
| `net`       | Ozadje `net`                    | `hio::net` podlaga za vtičnice                           |
| `tcp`       | `net`                           | `hio::tcp` TCP tok in poslušanje                         |
| `udp`       | `net`                           | `hio::udp` datagrami in skupinska oddaja/sprejem         |
| `uds`       | `net`                           | `hio::uds` Unix področni vtičniki                        |
| `dns`       | `net`, `udp`, `sync`           | `hio::dns` reševalec                                     |
| `fs`        | Ozadje `fs`                     | `hio::fs` asinhroni datoteke                             |
| `tls`       | `hio_tls/ktls`                  | `hio::tls` TLS tok                                       |
| `req`       | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP klijent                                  |
| `req-json`  | `req`                           | JSON teleso zahteve                                      |
| `signal`    | `hio_signal`                    | `hio::signal` tok signalov                               |
| `shm`       | `chan`                          | `hio::shm` skupni pomnilnik                              |
| `watch`     | Ozadje `watch`                  | `hio::watch` spremljanje imenikov in vpenjanj            |
| `proc`      | Ozadje `proc`                   | `hio::proc` podprocesi                                   |
| `tty`       | Ozadje `tty`                    | `hio::tty` informacije o končnici                         |
| `ext`       | Razširitvi `fs`, `net`          | Razširjene možnosti datotek in vtičnikov                  |
| `pass`      | `uds`                           | Prenos opisnikov Unix področja                            |
| `bare`      | `hio_bare`                      | Ozadje za gol sistem                                    |
| `full`      | Vse                             | Celotna sestava                                          |

`target_os = "none"` dovoli le rezine `bare`, `net`, `fs` in `watch`: gostiteljsko specifični `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` in `mock` so na golom sistemu nedostopni, ob omogočanju pa `compile_error!` da jasno diagnostiko.
