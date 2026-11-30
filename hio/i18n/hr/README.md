# hio

Asinhronska pokretna fasada po jezgru za niti. Aplikacija ovisi samo o ovom crateu; platformski backend statički se odabire u kompilacijskom razdoblju: Linux koristi io_uring ili epoll, macOS koristi kqueue, Windows koristi IOCP, a gol metal koristi prsten dovršetaka koji osigurava ploča.

Slojevi se uključuju po potrebi: mreža (TCP/UDP/UDS), datoteke, DNS, TLS, HTTP klijent, signali, tajmere, međujezgransko raspoređivanje i kanali. Nema globalne krađe rada niti međujezgranskog dijeljenog stanja; svaka jezgra ima vlastiti upravljač, bazen međusporova i red zadataka, a međujezgranska suradnja odvija se isključivo kroz poruke i buđenja.

## Ključne značajke

- Jedinovisna ovisnost: aplikacija piše samo `use hio::...`; pozadinski sloj i domenske crate statički se montiraju preko značajki, pa odabir platforme ne pada na svaki poziv.
- Ekskluzivno po jezgru: jedna `Runtime` pokreće jednu jezgru, zadaci ne zahtijevaju `Send`, a upravljač, bazen međusporova i redovi ne prelaze granice niti.
- Statičke platformske aliasi: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` vežu se na ciljni sustav u kompilacijskom razdoblju; poslovni kod se na temelju toga monomorfizira.
- Hardverska razina: `RuntimeBuilder` na temelju unaprijed postavljenog i otkrivanja hardvera izvod dubinu prstena, način čekanja i gornju granicu blokirajućeg bazena; `Runtime::profile` izvještava stvarno vrijednosti.
- Ulaz s dva moda: `Runtime::block_on` se ručno vozi; `#[hio::main]` i `#[hio::test]` u vrijeme kompilacije sastavljaju jednojezgreni ili simetrično višijezereni ulaz.
- Orthogonalne značajke: mreža, datoteke, DNS, TLS, HTTP, signali, kanali i međujezgranska mreža imaju zasebna vrata; neaktivni slojevi ne ulaze u graf ovisnosti.
- Fasada golog metala: s `target_os = "none"` kompilira se uz `#![no_std]` + `alloc`, zadržava domenske tipove, a uklanja domaći `Runtime`.

## Uporaba i sučelje

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Izgradite jednojezgranski runtime; petlja događaja vezana je na trenutnu nit.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Zadaci ne zahtijevaju Send; mogu uhvatiti jednojezgransko stanje poput Rc i RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Jednojezgranski runtime

`Runtime::new` izgrađuje s zadano konfiguracijom; za specificiranje backend, razine ili vezanje jezgre koristite `RuntimeBuilder`.

- `RuntimeBuilder::new`: zadano `Backend::Auto`, `ProfilePreset::Balanced`, bez vezanja na jezgru.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` i `Iocp`; kada se specificira petlja koju trenutna platforma ne podržava, `build` vraća `Unsupported`.
- `preset` / `profile`: odaberite razinu ili izravno instalirajte izvedeni `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: vežete na jednu logičku jezgru, skup jezgri ili lokalni NUMA čvor.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: vremenski točki i prsten geometrija.
- `build`: stvara `Runtime`; upit ili registracije koje jezgra odbija vraćaju se, a `profile` izvještava istinito.

`Runtime` pruža:

- `block_on`: na trenutnoj niti pokreće jedno buduće vrijednost; tijekom ulaska instalira aktivni kontekst upravljača.
- `spawn` / `spawn_in`: stavlja `!Send` zadatak u raspoređivačku skupinu ove jezgre; vraća čekajući `JoinHandle`.
- `spawn_blocking`: blokirajući closure predaje se lenji pokretani radni niti bazen ove jezgre.
- `set_group_share` / `group_share`: podesite feru udjelu raspoređivačke skupine.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čitajte upravljač, sposobnost, razina i buđenje ručka ove jezgre.
- `current_driver` / `try_current_driver`: u unutrašnjosti runtime-a preuzmite trenutni upravljač jezgre.

### Multijezgrano i makro ulaz

`run_each` za svaku jezgru izgrađuje vezani `Runtime`; simetrično pokreće istu closure na svakoj, na kraju sakuplja rezultate po jezgrnom redoslijedu.

```rust
use hio_trait::Placement;

// 4 jezgre svaka vraća vlastiti indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` i `#[hio::test]` ponovno izvozi [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod značajkom `macro`. Zadano je `mode = "master"`; kod `mode = "each"` svaka jezgra pokreće vlastitu kopiju, a vraća se vrijednost jezgre 0.

```rust
use std::io;

// Kompilacijsko razdoblje sastavlja jednojezgranski ulaz.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardverska razina

`ProfilePreset` ima `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` vraća dubinu prstena, `poll_mode`, `napi`, `page_byte` itd. koje upravljač zapravo prihvaća; zahtjevi koje jezgra odbija pojavljuju se kao povratne vrijednosti, zahtjevne vrijednosti se ne pišu kao činjenica.

### Re-eksportiranje modula

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` po značajkama izlažu odgovarajuće vrste iz crate-ova. `hio::time` pruža `sleep`, `timeout` i `interval`; `hio::topo` pruža otkrivanje topologije, popis dostupnih jezgri i vezanje na jezgre.

## Značajke vrata

| Značajka   | Suza uključivanje              | Novi kapacitet                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Zadano     | `macro`                         | `Runtime`, platformni aliasi i makro ulaz          |
| `macro`    | nema                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nema                            | `hio::sync` jednojezerske sinkrone primitive         |
| `mesh`     | nema                            | `hio::mesh` međujezersko zakazivanje                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokantni i asinkroni kanali            |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | pozadinski `net`               | `hio::net` temelj za soketove                        |
| `tcp`      | `net`                           | `hio::tcp` TCP tokovi i slušanje                     |
| `udp`      | `net`                           | `hio::udp` datagrami i grupno slanje/primanje        |
| `uds`      | `net`                           | `hio::uds` Unix domenski soketovi                    |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS rešer                                |
| `fs`       | pozadinski `fs`               | `hio::fs` asinkroni datotečni sustav                |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS tok                                   |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP klijent                             |
| `req-json` | `req`                           | JSON tijelo zahtjeva                                  |
| `signal`   | `hio_signal`                    | `hio::signal` tok signala                           |
| `shm`      | `chan`                          | `hio::shm` zajednička memorija                      |
| `watch`    | pozadinski `watch`             | `hio::watch` praćenje direktorija i točaka montaže  |
| `proc`     | pozadinski `proc`              | `hio::proc` podprocesi                               |
| `tty`      | pozadinski `tty`               | `hio::tty` informacije o terminalu                  |
| `ext`      | `fs`, `net` ekstenze            | Ekstenzije datoteka i soketne opcije                   |
| `pass`     | `uds`                           | Unix domenski deskriptorsko predanje                  |
| `bare`     | `hio_bare`                      | golopločni pozadinski sloj                          |
| `full`     | Sve                             | Kompletna sastavina                                   |

`target_os = "none"` dopušta samo `bare`, `net`, `fs` i `watch` rez: domaći `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` nisu dostupni na golom metalu; uključivanje daje jasnu dijagnozu s `compile_error!`.
