# hio

Fasada asinhronog runtime-a koja je jednonitna po jezgru. Aplikacija zavisi samo od ovog crate-a, a platformski backend se statički bira u vreme kompilacije: Linux koristi io_uring ili epoll, macOS kqueue, Windows IOCP, dok bare metal koristi completion ring koji obezbeđuje ploča.

Ime paketa i ime biblioteke su `hio`. Simboli povezivanja, kao što su grupe raspoređivanja, oznake vrsta kanala i kTLS konverzije, označeni su sa `#[doc(hidden)]`; ugovori backend-a kao što su `DriverCfg` i `PollMode` sada se izlažu preko `hio::r#trait`, a javni API je određen sledećim modulima.

Slojevi se omogućavaju po potrebi: mreža (TCP/UDP/UDS), fajlovi, DNS, TLS, HTTP klijent, signali, tajmari, međujezgro skeduliranje i kanali. Nema globalnog kradenja posla, niti međujezgro deljenog stanja; svako jezgro poseduje sopstveni drajver, buffer pool i red zadataka, a međujezgro saradnja se vrši isključivo putem poruka i buđenja.

## Ključne karakteristike

- Једна зависност: апликација пише само `use hio::...`; бекенд и доменске пакете статички састављају могућности, избор платформи не утиче на сваки позив.
- Isključenje po jezgru: jedan `Runtime` pokreće jedno jezgro, zadaci ne zahtevaju `Send`; drajver, buffer pool i redovi ostaju unutar sopstvenog thread-a.
- Statički alias-i platforme: `PlatPlatform`, `PlatDriver` i `PlatTopo` vezuju se za ciljni sistem u vreme kompilacije, a poslovni kod se na osnovu njih monomorfizuje; `PlatWake` je handle za buđenje koji vraća `local_wake`.
- Hardverski profili: `RuntimeBuilder` na osnovu preset-a i hardverskog otkrivanja izračunava dubinu prstena, način čekanja i gornju granicu blokirajućeg pool-a; `Runtime::profile` izveštava o vrednostima koje su stvarno na snazi.
- Двоструки улаз: `Runtime::block_on` се ручно покреће, `#[hio::main]` и `#[hio::test]` на нивоу компилације састављају улаз за једно језгро или симетрично више језги.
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
- `spawn` / `spawn_in`: stavljaju `!Send` zadatke u grupu raspoređivanja ovog jezgra i vraćaju `JoinHandle` na koji se može čekati; grupa raspoređivanja i kontrole za podešavanje kvota uzimaju se iz `hio::rt::tuning`.
- `spawn_blocking`: predaje blokirajući closure lazily pokrenutom pool-u radnih thread-ova za ovo jezgro.
- `set_group_share` / `group_share`: podesava fer udeo skedul grupe.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čitaju drajver, kapacitete, profil i wake handle ovog jezgra.
- `current_driver` / `try_current_driver`: unutar runtime-a vraća drajver trenutnog jezgra.

### Fiksni bafer

`hio::fs` izlaže čitanje i pisanje preko registrovanih bafera koje backend već podržava; pozivalac ne mora da imenuje `io_uring` tipove:

- `fixed_buf`: da li trenutni drajver koristi fiksno registrovane bafera; `epoll`, `kqueue` i IOCP vraćaju `false`, a bare metal ne nudi ovaj skup fasada.
- `register_buf_li` / `unregister_buf_li`: registruju jedan neprekidan memorijski opseg kao fiksni bafer; tokom registracije taj opseg ne sme da se oslobodi ili ponovo alocira.

Nakon registracije, obični `read_at` / `write_at` automatski prelaze na `READ_FIXED` / `WRITE_FIXED` kada bafer u celini padne u neki registracioni slot, dok baferi koji se nađu izvan njega nastavljaju uobičajenim putem. Fiksni prenosi i dalje nose vlasništvo nad baferom; kada se future otkaže, drajver zadržava bafer do završetka, tako da nije potreban dodatni interfejs sa sirovim pokazivačima. Čest uzrok neuspele registracije je ograničenje zaključane memorije (locked-memory limit) kernela; u tom slučaju `fixed_buf` je i dalje `true`, a pozivalac treba da na osnovu povratne vrednosti `register_buf_li` odluči da li da nastavi registraciju. `unregister_buf_li` je `unsafe`: odregistracija je moguća tek pošto se svi fiksni prenosi završe.

### Višejezgro i makro ulazi

`run_each` za svako jezgro kreira vezani `Runtime`, simetrično izvršava isti closure i na kraju sakuplja rezultate po redosledu jezgri.

```rust
use hio_trait::Placement;

// 4 jezgra svako vraća svoj indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` и `#[hio::test]` поново се извозе преко [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) под могућношћу `macro`. Подразумевана вредност: `mode = "master"`; када је `mode = "each"`, свако језгро покреће сопствени примерак, враћајући вредност језгра број 0.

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

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` i `hio::tty` izlažu tipove odgovarajućeg crate-a po karakteristikama. `hio::rt` pruža `Runtime`, `CoreCtx`, `run_each` i statičke platformne aliase; podmodul `tuning` izlaže podešavanje grupa raspoređivanja, preemcije i stanja jezgri. `hio::r#trait` pruža backend ugovore poput `DriverCfg`, `PollMode` i `SetupTier`. `hio::time` pruža `sleep`, `timeout` i `interval`; `hio::topo` pruža otkrivanje topologije, listu dostupnih jezgri i vezivanje na jezgra. `hio::tcp` osim toga pruža `listen`, `listen_reused`, `connect` i `connect_host`; `hio::idle` uz karakteristiku `idle-poll` pruža `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` i `idle_set_on`; `hio::dns` uz karakteristiku `tcp` ponovo izvozi `connect_happy` i `connect_happy_with`; `hio::tls` ponovo izvozi `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` i `ktls_compiled`.

## Feature gating

| Feature    | Poteže                          | Novi kapaciteti                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, platformski alijasi i makro ulazi         |
| `macro`    | Без                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Без                             | Синхронизоване примитиве за једно језгро у `hio::sync` |
| `mesh`     | Без                             | Међујезгроно распоређивање у `hio::mesh`              |
| `chan`     | `hio_chan/rt`                   | Блокирајући и асинхрони канали у `hio::chan`          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Бекенд `net`                   | Основа за сокете у `hio::net`                         |
| `tcp`      | `net`                           | TCP ток и слушање у `hio::tcp`                        |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` praćenje praznog TCP u grupama visoke gustine (nula troškova na normalnoj vrućoj stazi) |
| `udp`      | `net`                           | Датаграми и групно слање/примање у `hio::udp`         |
| `uds`      | `net`                           | Unix доменски сокети у `hio::uds`                     |
| `dns`      | `net`, `udp`, `sync`           | DNS резолвер у `hio::dns`                              |
| `fs`       | Бекенд `fs`                    | Асинхронске датотеке у `hio::fs`                      |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` TLS tok                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | HTTP клијент у `hio::req`                             |
| `req-json` | `req`                           | JSON zahtevno telo                                    |
| `signal`   | `hio_signal`、backend `signal`  | `hio::signal` tok signala                            |
| `shm`      | `chan`                          | Заједничка меморија у `hio::shm`                      |
| `watch`    | Бекенд `watch`                 | Пратење директоријума и монтирања у `hio::watch`      |
| `proc`     | Бекенд `proc`                  | Подпроцеси у `hio::proc`                              |
| `tty`      | Бекенд `tty`                   | Подаци о терминалу у `hio::tty`                       |
| `ext`      | `fs`, `net` ekstenzije          | proširene opcije fajlova i soketa                     |
| `pass`     | `uds`                           | proslaganje Unix domenskih deskriptora                |
| `bare`     | `hio_bare`                      | Бекенд за голо железо                                 |
| `full`     | sve                             | kompletna asamblija                                    |

`target_os = "none"` dozvoljava samo `bare`, `net`, `fs` i `watch` sečeve: host-specifični `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` nisu dostupni na bare-metalu, a pri aktivaciji se emituje `compile_error!` sa jasnom dijagnozom.
