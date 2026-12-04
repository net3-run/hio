# hio

Fasada asinhronega izvajalnega okolja z eno nitjo na jedro. Aplikacija je odvisna samo od tega cratea, platformno zaledje pa je statično izbrano v času prevajanja: Linux uporablja io_uring ali epoll, macOS kqueue, Windows IOCP, goli stroj pa obroč dokončanj, ki ga ponuja plošča.

Ime paketa in ime knjižnice sta oba `hio`. Povezovalni simboli, kot so skupine za razporejanje, oznake vrst kanalov in pretvorbe kTLS, so označeni z `#[doc(hidden)]`; pogodbe zaledja, kot sta `DriverCfg` in `PollMode`, so zdaj izpostavljene prek `hio::r#trait`, javna površina pa obsega spodnje module.

Vsaka plast se omogoči po potrebi: omrežje (TCP/UDP/UDS), datoteke, DNS, TLS, HTTP klijent, signali, časovniki, medjedrsko zakazovanje in kanali. Ni globalnega krdenja dela niti medjedrskega skupnega stanja; vsako jedro ima svoj gončnik, pomnilniško skupino in vrsto nalog, med jedri pa sodelujejo le prek sporočil in zbujanja.

## Glavne lastnosti

- Enojna odvisnost: aplikacija piše samo `use hio::...`, backend in domenske pakete statično sestavijo funkcionalnosti, izbira platforme se ne izvaja pri vsakem klicu.
- Izklučnost po jedru: en `Runtime` poganja eno jedro, naloge ne zahtevajo `Send`, gončnik, pomnilniška skupina in vrste ne presegajo posameznega potoka.
- Statični vzdevki platforme: `PlatPlatform`, `PlatDriver` in `PlatTopo` so v času prevajanja vezani na ciljni sistem, poslovna koda pa se na podlagi tega monomorfizira; `PlatWake` je ročaj za zbujanje, ki ga vrne `local_wake`.
- Strojarni razred: `RuntimeBuilder` izhaja globino obroča, način čakanja in zgornjo mejo blokirajoče skupine glede na prednastavitve in ugotovitve o strojnari, `Runtime::profile` pa poroča o dejansko veljavnih vrednostih.
- Dvojni vhod: `Runtime::block_on` ročno poganja, `#[hio::main]` in `#[hio::test]` ob prevajanju sestavita vhod za enojedro ali simetrično večjedro.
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
- `spawn` / `spawn_in`: naloge `!Send` uvrstita v skupino za razporejanje tega jedra in vrneta `JoinHandle`, na katerega je mogoče čakati; skupine za razporejanje in elemente za uravnavanje deležev pridobite iz `hio::rt::tuning`.
- `spawn_blocking`: blokirajočo zaprto funkcijo odda v leno zagnano skupino delovnih potokov tega jedra.
- `set_group_share` / `group_share`: prilagodi pošten delež zakazovalne skupine.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: prebere gončnik, zmogljivosti, razred in ročaj zbujanja tega jedra.
- `current_driver` / `try_current_driver`: vzame gončnik trenutnega jedra znotraj vrtnje.

### Fiksni medpomnilniki

`hio::fs` izpostavlja branje in pisanje v registrirane medpomnilnike, ki jih zaledje že podpira; klicateljem ni treba poimenovati tipov `io_uring`:

- `fixed_buf`: ali trenutni gonilnik uporablja fiksno registrirane medpomnilnike; `epoll`, `kqueue` in IOCP vrnejo `false`, goli stroj pa ne ponuja te skupine fasad.
- `register_buf_li` / `unregister_buf_li`: neprekinjeno območje pomnilnika registrirajta kot fiksni medpomnilnik; med registracijo se ta pomnilnik ne sme sprostiti ali ponovno dodeliti.

Po registraciji se navadna `read_at` / `write_at` samodejno preusmerita na `READ_FIXED` / `WRITE_FIXED`, kadar medpomnilnik v celoti pade v registrirano režo; medpomnilniki zunaj nje še naprej uporabljajo navadno pot. Fiksni prenosi še vedno nosijo lastništvo medpomnilnika; ko se future prekliče, gonilnik medpomnilnik obdrži do dokončanja, zato dodaten vmesnik surovih kazalcev ni potreben. Pogost razlog za neuspešno registracijo je omejitev locked-memory v jedru; takrat je `fixed_buf` še vedno `true`, klicatelj pa naj se glede na vrnjeno vrednost `register_buf_li` odloči, ali bo z registracijo nadaljeval. `unregister_buf_li` je `unsafe`: odregistrirati ga je mogoče šele po dokončanju vseh fiksnih prenosov.

### Večjedrje in makro vhod

`run_each` za vsako jedro ustvari vezano `Runtime`, simetrično zažene isto zaprto funkcijo in na koncu po vrstnem redu jedri zbere rezultate.

```rust
use hio_trait::Placement;

// 4 jedra vsako vrne svojo indekso.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` in `#[hio::test]` ponovno izvozi [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod funkcionalnostjo `macro`. Privzeto `mode = "master"`; ko je `mode = "each"`, vsako jedro izvede svojo kopijo in vrne vrednost jedra 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` in `hio::tty` po značilnostih izpostavi tipe ustreznih crate. `hio::rt` priskrbi `Runtime`, `CoreCtx`, `run_each` in statične platformske ališe; njegov podmodul `tuning` izpostavi skupine za razporejanje, prekinjanje in uskladitev stanja jedra; `hio::r#trait` priskrbi `DriverCfg`, `PollMode`, `SetupTier` in druge zaveze za ozadno komponento. `hio::time` priskrbi `sleep`, `timeout` in `interval`; `hio::topo` priskrbi prepoznavanje topologije, seznam razpoložljivih jedrov in privezavo jedra. `hio::tcp` poleg tega priskrbi `listen`, `listen_reused`, `connect` in `connect_host`; `hio::idle` v značilnosti `idle-poll` priskrbi `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` in `idle_set_on`; `hio::dns` v značilnosti `tcp` ponovno izvozi `connect_happy` in `connect_happy_with`; `hio::tls` ponovno izvozi `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` in `ktls_compiled`.

## Krmiljenje lastnosti

| Lastnost    | Vkluči tudi                     | Nove zmogljivosti                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Privzeto    | `macro`                         | `Runtime`, platniški vzdomki in makro vhod             |
| `macro`    | nič                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nič                              | `hio::sync` enojedrinski sinhronizacijski primitivi  |
| `mesh`     | nič                              | `hio::mesh` medjedrinski razporejanje                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokacijski in asinhroni kanali           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` osnovna plast vtičnic                      |
| `tcp`      | `net`                           | `hio::tcp` TCP tok in poslušanje                      |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` kolektivno leno poslušanje TCP visoke gostote (nič stroška na običajni vroči poti) |
| `udp`      | `net`                           | `hio::udp` datagrami in pošiljanje/prejemanje v partijah |
| `uds`      | `net`                           | `hio::uds` vtičnice Unix domene                       |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS reševalnik                             |
| `fs`       | backend `fs`                   | `hio::fs` asinhrone datoteke                          |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS tok                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP odjemalec                             |
| `req-json`  | `req`                           | JSON teleso zahteve                                      |
| `signal`   | `hio_signal`, ozadnje `signal`     | `hio::signal` signalni tok                                 |
| `shm`      | `chan`                          | `hio::shm` skupni pomnilnik                           |
| `watch`    | backend `watch`                 | `hio::watch` spremljanje imenikov in točk namestitve  |
| `proc`     | backend `proc`                  | `hio::proc` hčerinski proces                          |
| `tty`      | backend `tty`                   | `hio::tty` informacije o terminalu                    |
| `ext`       | Razširitvi `fs`, `net`          | Razširjene možnosti datotek in vtičnikov                  |
| `pass`      | `uds`                           | Prenos opisnikov Unix področja                            |
| `bare`     | `hio_bare`                      | backend za golo železo                                |
| `full`      | Vse                             | Celotna sestava                                          |

`target_os = "none"` dovoli le rezine `bare`, `net`, `fs` in `watch`: gostiteljsko specifični `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` in `mock` so na golom sistemu nedostopni, ob omogočanju pa `compile_error!` da jasno diagnostiko.
