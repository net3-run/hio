# hio

Facada asinhronog runtime-a po jezgru. Aplikacija zavisi isključivo o ovom crate-u, a platformski backend se statički odabire u vreme kompajliranja: na Linuxu io_uring ili epoll, na macOS-u kqueue, na Windows-u IOCP, a za bare-metal prsten završavanja koji obezbeđuje ploča.

Slojevi se omogućavaju po potrebi: mreža (TCP/UDP/UDS), fajlovi, DNS, TLS, HTTP klijent, signali, tajmari, međujezgro skeduliranje i kanali. Nema globalnog kradenja posla, niti međujezgro deljenog stanja; svako jezgro poseduje sopstveni drajver, buffer pool i red zadataka, a međujezgro saradnja se vrši isključivo putem poruka i buđenja.

## Ključne karakteristike

- Jedna zavisnost: aplikacija piše samo `use hio::...`, backend i domenski paketi se statički asembiraju putem feature-a, izbor platforme se ne pojavljuje na svakom pozivu.
- Isključenje po jezgru: jedan `Runtime` pokreće jedno jezgro, zadaci ne zahtevaju `Send`; drajver, buffer pool i redovi ostaju unutar sopstvenog thread-a.
- Statičke platforme alijase: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` se vezuju za ciljni sistem u vreme kompajliranja; poslovan kod se na osnovu toga monomorfizuje.
- Hardverski profili: `RuntimeBuilder` na osnovu preset-a i hardverskog otkrivanja izračunava dubinu prstena, način čekanja i gornju granicu blokirajućeg pool-a; `Runtime::profile` izveštava o vrednostima koje su stvarno na snazi.
- Dvolični ulaz: `Runtime::block_on` za ručno pokretanje, `#[hio::main]` i `#[hio::test]` u vreme kompajliranja asembiraju ulaz za jedno jezgro ili simetrično višejezgro.
- Orogonalne feature-ovi: mreža, fajlovi, DNS, TLS, HTTP, signali, kanali, međujezgro mreža – svaki se kontroliše zasebno; neaktivni slojevi ne ulaze u graf zavisnosti.
- Bare-metal facada: za `target_os = "none"` kompajliranje sa `#![no_std]` + `alloc`, zadržavaju se domenski tipovi, a uklanja se host-specifičan `Runtime`.

## Upotreba i interfejs

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Izgradnja single-core runtime-a, event loop je vezan za trenutni thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Zadaci ne zahtevaju Send, mogu da capture-uju single-thread stanja poput Rc i RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` gradi sa default konfiguracijom; za izbor backend-a, profila ili vezivanje za jezgro koristi se `RuntimeBuilder`.

- `RuntimeBuilder::new`: podrazumevano `Backend::Auto`, `ProfilePreset::Balanced`, bez vezivanja za jezgro.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` i `Iocp`; ako se navede petlja koju trenutna platforma ne podržava, `build` vraća `Unsupported`.
- `preset` / `profile`: izbor profila ili direktna instalacija izvedenog `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: vezivanje za pojedinačno logičko jezgro, grupu jezgri ili najbliži NUMA čvor.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: skala vremenskog točka i geometrija prstena.
- `build`: pravi `Runtime`; oporezi ili registracije koje kernel odbije se povlače na fallback vrednosti, a `profile` iskreno izveštava o tome.

`Runtime` obezbeđuje:

- `block_on`: pokreće jedan future u trenutnom thread-u, tokom ulaska instalira aktivan drajver kontekst.
- `spawn` / `spawn_in`: stavlja `!Send` zadatak u skedul grupu ovog jezgra, vraća čekljiv `JoinHandle`.
- `spawn_blocking`: predaje blokirajući closure lazily pokrenutom pool-u radnih thread-ova za ovo jezgro.
- `set_group_share` / `group_share`: podesava fer udeo skedul grupe.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čitaju drajver, kapacitete, profil i wake handle ovog jezgra.
- `current_driver` / `try_current_driver`: unutar runtime-a vraća drajver trenutnog jezgra.

### Višejezgro i makro ulazi

`run_each` za svako jezgro kreira vezani `Runtime`, simetrično izvršava isti closure i na kraju sakuplja rezultate po redosledu jezgri.

```rust
use hio_trait::Placement;

// 4 jezgra svako vraća svoj indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` i `#[hio::test]` se re-eksportuju iz [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod `macro` feature-om. Podrazumevano `mode = "master"`; za `mode = "each"` svako jezgro izvršava svoju kopiju, a vraća se vrednost jezgra 0.

```rust
use std::io;

// Kompajl-time asemblija single-core ulaza.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardverski profili

`ProfilePreset` ima `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` vraća dubinu prstena koju drajver stvarno prihvata, `poll_mode`, `napi`, `page_byte` itd.; zahtevi koje kernel odbije se pojavljuju kao fallback vrednosti, a zahtevane vrednosti se ne predstavljaju kao činjenica.

### Re-eksportovanje modula

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` izlažu tipe odgovarajućih crate-ova putem feature-a. `hio::time` obezbeđuje `sleep`, `timeout` i `interval`; `hio::topo` obezbeđuje otkrivanje topologije, listu dostupnih jezgri i vezivanje za jezgro.

## Feature gating

| Feature    | Poteže                          | Novi kapaciteti                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, platformski alijasi i makro ulazi         |
| `macro`    | ne                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ne                              | `hio::sync` single-core sinhronizacione primitive    |
| `mesh`     | ne                              | `hio::mesh` međujezgro skeduliranje                   |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokirajući i asinhroni kanali            |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` soket podloga                               |
| `tcp`      | `net`                           | `hio::tcp` TCP tok i slušanje                          |
| `udp`      | `net`                           | `hio::udp` datagrami i batch slanje/prijem            |
| `uds`      | `net`                           | `hio::uds` Unix domenski soketi                       |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` rešalaz                                   |
| `fs`       | backend `fs`                    | `hio::fs` asinhroni fajlovi                           |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS tok                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP klijent                                |
| `req-json` | `req`                           | JSON zahtevno telo                                    |
| `signal`   | `hio_signal`                    | `hio::signal` signalni tok                             |
| `shm`      | `chan`                          | `hio::shm` deljena memorija                            |
| `watch`    | backend `watch`                 | `hio::watch` posmatranje direktorijuma i mount-ova   |
| `proc`     | backend `proc`                  | `hio::proc` podproces                                 |
| `tty`      | backend `tty`                   | `hio::tty` informacije o terminalu                    |
| `ext`      | `fs`, `net` ekstenzije          | proširene opcije fajlova i soketa                     |
| `pass`     | `uds`                           | proslaganje Unix domenskih deskriptora                |
| `bare`     | `hio_bare`                      | bare-metal backend                                    |
| `full`     | sve                             | kompletna asamblija                                    |

`target_os = "none"` dozvoljava samo `bare`, `net`, `fs` i `watch` sečeve: host-specifični `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` nisu dostupni na bare-metalu, a pri aktivaciji se emituje `compile_error!` sa jasnom dijagnozom.
