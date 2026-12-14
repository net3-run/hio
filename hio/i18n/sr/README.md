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

### Сигнали и Ctrl+C

`hio::signal` излаже токове сигнала, једнократно чекање, преоптерећење и закључавање за гашење, као и имплицитно везивање улазне тачке Ctrl+C за тренутни рунтајм. `ShutdownFlag` бележи Ctrl+C (`watch_ctrl_c_shutdown` такође обухвата Unix-ов `SIGTERM`) у закључавање које се може делити између језгара; циклусима кадрова који не могу да чекају довољно је да између сваког кадра испитују `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Позивање изван рунтајма враћа грешку и више се не своди на false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Обнавља терминал, исписује резиме, а затим излази.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: креирају закључавање, испитују га, читају врсту сигнала и ручно га постављају или ресетују.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: у тренутном рунтајму прате Ctrl+C односно сигнале гашења, бележе доставу у постојеће закључавање и враћају бекендски `SignalWatch`; позивање изван рунтајма враћа грешку.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: при првој достави једнократно извршавају повратну функцију, док задатак и даље припада тренутном рунтајму.

`SignalWatch` при уништавању само ослобађа руку; задатак праћења и даље опстаје заједно са рунтајмом. За прекидање позвати његов `abort`.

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

### HTTP сервер

Након укључивања функције `srv`, `hio::srv` везује `hio_srv` за погон тренутне платформе и обезбеђује `Server::bind` и `with_ctrl_c` који имплицитно узимају тренутни рунтајм:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Адреса ослушкивања везује се за језгро рунтајма, а закључавање Ctrl+C се истовремено инсталира.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: везују за језгро тренутног рунтајма, експлицитно мрежно језгро или већ ослушкивани сокет.
- `with_ctrl_c`: инсталира праћење Ctrl+C / `SIGTERM` које `serve` омогућава само једном; еквивалентно је преносу `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: враћају `hio_srv::Server` са експлицитним параметрима погона.
- `with_tls` и `serve_h3` уводе се функцијама `srv-tls` односно `srv-h3`.

### Hardverski profili

`ProfilePreset` ima `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` vraća dubinu prstena koju drajver stvarno prihvata, `poll_mode`, `napi`, `page_byte` itd.; zahtevi koje kernel odbije se pojavljuju kao fallback vrednosti, a zahtevane vrednosti se ne predstavljaju kao činjenica.

### Re-eksportovanje modula

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` izlažu tipove iz odgovarajućih crate-ova u skladu sa svojstvima. `hio::rt` obezbeđuje `Runtime`, `CoreCtx`, `run_each` i statičke platformske alijase (uključujući `PlatWake`), dok njegov podmodul `tuning` izlaži podešavanja grupa raspoređivanja, prekidanja i stanja jezgara; `hio::r#trait` obezbeđuje `DriverCfg`, `PollMode` i `SetupTier`, kao i druge ugovore za pozadinske komponente. `hio::time` obezbeđuje `sleep`, `timeout`, `interval`, `TimerSlot` i čitanje realnog vremena; `hio::slab` dodatno ponovo izlaže invazivne povezane liste, `WakerSlot`, `WeakHookList` i red odloženih događaja; `hio::buf` dodatno ponovo izlaže `ManagedBuf` i primitive za kopiranje iz pula; `hio::sync` obuhvata broadcast kanal `watch`; `hio::topo` obezbeđuje otkrivanje topologije, listu dostupnih jezgara i vezivanje za jezgra. `hio::tcp` takođe obezbeđuje `listen`, `listen_reused`, `connect` i `connect_host`; `hio::idle`, kada je omogućeno svojstvo `idle`, obezbeđuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` i `idle_set_on`; `hio::dns`, kada je omogućeno svojstvo `tcp`, ponovo izlaže `connect_happy` i `connect_happy_with`; `hio::tls` ponovo izlaže `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` i `ktls_compiled`; `hio::cert`, kada je omogućeno svojstvo `cert`, objedinjeno ponovo izlaže `hio_cert` i `hio_cert_trait`; `hio::signal` takođe obezbeđuje `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` i `watch_ctrl_c*`. Alati za pristup kontekstu niti i kukice nakon buđenja dostupni su direktno sa korena crate-a: `current_driver`, `current_net_core`, `current_resolver` (uključujući njegove `try_` oblike) i `register_wake_hook` / `unregister_wake_hook`.

## Feature gating

| Feature    | Poteže                          | Novi kapaciteti                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| подразумевано       | `macro`, `epoll`, `uring`       | `Runtime`, платформски алијаси, макрои за улаз и подразумевани циклус догађаја            |
| `macro`    | Без                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Без                             | Синхронизоване примитиве за једно језгро у `hio::sync` |
| `mesh`     | Без                             | Међујезгроно распоређивање у `hio::mesh`              |
| `chan`     | `hio_chan/rt`                   | Блокирајући и асинхрони канали у `hio::chan`          |
| `net`      | Бекенд `net`                   | Основа за сокете у `hio::net`                         |
| `tcp`      | `net`                           | TCP ток и слушање у `hio::tcp`                        |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` — високогустина групно ослушкивање неактивних TCP веза (без оптерећења на критичном путу) |
| `udp`      | `net`                           | Датаграми и групно слање/примање у `hio::udp`         |
| `uds`      | `net`                           | Unix доменски сокети у `hio::uds`                     |
| `dns`      | `net`, `udp`, `sync`           | DNS резолвер у `hio::dns`                              |
| `fs`       | Бекенд `fs`                    | Асинхронске датотеке у `hio::fs`                      |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` — TLS токови у корисничком режиму                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Ugovor za dinamičko keširanje i učitavanje sertifikata na jednom jezgru u `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | по избору искључивање TLS-а у језгру након руковања                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | HTTP клијент у `hio::req`                             |
| `req-json` | `req`                           | JSON zahtevno telo                                    |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` — HTTP сервер                              |
| `srv-mw`   | `srv`                          | `hio::srv` — општи HTTP средњеслојни софтвер                          |
| `srv-tls`  | `srv`、`tls`                   | TLS rukovanje na serveru                                      |
| `srv-h2`   | `srv`                           | HTTP/2 server                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 server                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS server koji dinamički rešava sertifikate na osnovu SNI-ja                      |
| `signal`   | `hio_signal`、backend `signal`  | `hio::signal` tok signala                            |
| `shm`      | `hio_queue`                     | `hio::shm` deljena memorija                                  |
| `watch`    | Бекенд `watch`                 | Пратење директоријума и монтирања у `hio::watch`      |
| `proc`     | Бекенд `proc`                  | Подпроцеси у `hio::proc`                              |
| `tty`      | Бекенд `tty`                   | Подаци о терминалу у `hio::tty`                       |
| `ext`      | `hio_fs`                       | `hio_fs::ext` praktične funkcije za proširenje datotečnog sistema                    |
| `bare`     | `hio_bare`                      | Бекенд за голо железо                                 |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Obuhvata `srv-h2`/`srv-h3`/`srv-cert`, ali ne obuhvata `mock` i `bare` |

На `target_os = "none"` могу се компајлирати сечеви `bare`, `net`, `fs`, `watch`, `proc`, `tty` и `shm`; `Runtime` искључиво за хост, као и `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` и остале компоненте на хост-ниву нису доступни – након укључивања компилација није могућа (`unresolved import` или недостаје `std`).
