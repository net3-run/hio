# hio

Fasada asinkronog runtimea s jednom dretvom po jezgri. Aplikacija ovisi samo o ovom jednom crateu, a backend platforme statički se odabire u vrijeme kompilacije: Linux koristi io_uring ili epoll, macOS kqueue, Windows IOCP, a goli metal dovršni prsten koji pruža ploča.

Naziv paketa i naziv biblioteke su `hio`. Simboli ožičenja kao što su grupe raspoređivanja, oznake vrste kanala i kTLS pretvorbe označeni su s `#[doc(hidden)]`; backend ugovori poput `DriverCfg` i `PollMode` sada se izlažu kroz `hio::r#trait`, a javna površina je određena sljedećim modulima.

Slojevi se uključuju po potrebi: mreža (TCP/UDP/UDS), datoteke, DNS, TLS, HTTP klijent, signali, tajmere, međujezgransko raspoređivanje i kanali. Nema globalne krađe rada niti međujezgranskog dijeljenog stanja; svaka jezgra ima vlastiti upravljač, bazen međusporova i red zadataka, a međujezgranska suradnja odvija se isključivo kroz poruke i buđenja.

## Ključne značajke

- Jedinovisna ovisnost: aplikacija piše samo `use hio::...`; pozadinski sloj i domenske crate statički se montiraju preko značajki, pa odabir platforme ne pada na svaki poziv.
- Ekskluzivno po jezgru: jedna `Runtime` pokreće jednu jezgru, zadaci ne zahtijevaju `Send`, a upravljač, bazen međusporova i redovi ne prelaze granice niti.
- Aliasi statičke platforme: `PlatPlatform`, `PlatDriver` i `PlatTopo` vežu se na ciljni sustav u vrijeme kompilacije, a aplikacijski kod se na temelju toga monomorfizira; `PlatWake` je ručka za buđenje koju vraća `local_wake`.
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
- `spawn` / `spawn_in`: stavlja `!Send` zadatke u grupu raspoređivanja vlastite jezgre i vraća `JoinHandle` koji se može čekati; komponente za podešavanje grupa raspoređivanja i udjela uzimaju se iz `hio::rt::tuning`.
- `spawn_blocking`: blokirajući closure predaje se lenji pokretani radni niti bazen ove jezgre.
- `set_group_share` / `group_share`: podesite feru udjelu raspoređivačke skupine.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čitajte upravljač, sposobnost, razina i buđenje ručka ove jezgre.
- `current_driver` / `try_current_driver`: u unutrašnjosti runtime-a preuzmite trenutni upravljač jezgre.

### Fiksni međuspremnik

`hio::fs` izlaže čitanje i pisanje iz registriranih međuspremnika koje je backend već implementirao; pozivatelj ne mora imenovati `io_uring` tipove:

- `fixed_buf`: označava fiksira li trenutačni driver registrirane međuspremnike; `epoll`, `kqueue` i IOCP vraćaju `false`, a goli metal ne pruža ovaj skup fasada.
- `register_buf_li` / `unregister_buf_li`: registrira dio kontinuirane memorije kao fiksni međuspremnik; tijekom registracije ta se memorija ne smije osloboditi niti ponovno alocirati.

Nakon registracije, obični `read_at` / `write_at` automatski prelaze na `READ_FIXED` / `WRITE_FIXED` kada cijeli međuspremnik padne unutar nekog registriranog slota, dok međuspremnici izvan njih nastavljaju normalnim putem. Fiksni prijenosi i dalje nose vlasništvo nad međuspremnikom; kada se future otkaže, driver zadržava međuspremnik do dovršetka, pa dodatno sučelje s golim pokazivačima nije potrebno. Čest razlog neuspjele registracije je ograničenje locked-memory kernela; u tom slučaju `fixed_buf` i dalje ostaje `true`, a pozivatelj treba prema povratnoj vrijednosti `register_buf_li` odlučiti hoće li nastaviti s registracijom. `unregister_buf_li` je `unsafe`: odregistriranje je moguće tek nakon što se dovrše svi fiksni prijenosi.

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

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` i `hio::tty` prema značajki izlažu odgovarajuće tipove iz cratea. `hio::rt` pruža `Runtime`、`CoreCtx`、`run_each` i statičke platformne aliase, a njegov `tuning` podmodul izlaže podešavanje skupina raspoređivanja、preemocije i stanja jezgri; `hio::r#trait` pruža ugovore za pozadinske komponente poput `DriverCfg`、`PollMode` i `SetupTier`. `hio::time` pruža `sleep`、`timeout` i `interval`; `hio::topo` pruža otkrivanje topologije、popis dostupnih jezgri i vezanje na jezgru. `hio::tcp` pored toga pruža `listen`、`listen_reused`、`connect` i `connect_host`; `hio::idle` prema značajki `idle-poll` pruža `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` i `idle_set_on`; `hio::dns` prema značajki `tcp` ponovno izvozi `connect_happy` i `connect_happy_with`; `hio::tls` ponovno izvozi `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` i `ktls_compiled`.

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
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` masovno praćenje slobodnih TCP priključaka visoke gustoće (nulta potrošnja na uobičajenoj toploj stazi) |
| `udp`      | `net`                           | `hio::udp` datagrami i grupno slanje/primanje        |
| `uds`      | `net`                           | `hio::uds` Unix domenski soketovi                    |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` DNS rešer                                |
| `fs`       | pozadinski `fs`               | `hio::fs` asinkroni datotečni sustav                |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS tokovi                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP klijent                             |
| `req-json` | `req`                           | JSON tijelo zahtjeva                                  |
| `signal`   | `hio_signal`, pozadinski `signal`     | `hio::signal` tok signala                                 |
| `shm`      | `chan`                          | `hio::shm` zajednička memorija                      |
| `watch`    | pozadinski `watch`             | `hio::watch` praćenje direktorija i točaka montaže  |
| `proc`     | pozadinski `proc`              | `hio::proc` podprocesi                               |
| `tty`      | pozadinski `tty`               | `hio::tty` informacije o terminalu                  |
| `ext`      | `fs`, `net` ekstenze            | Ekstenzije datoteka i soketne opcije                   |
| `pass`     | `uds`                           | Unix domenski deskriptorsko predanje                  |
| `bare`     | `hio_bare`                      | golopločni pozadinski sloj                          |
| `full`     | Sve                             | Kompletna sastavina                                   |

`target_os = "none"` dopušta samo `bare`, `net`, `fs` i `watch` rez: domaći `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` nisu dostupni na golom metalu; uključivanje daje jasnu dijagnozu s `compile_error!`.
