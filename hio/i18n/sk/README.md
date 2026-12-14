# hio

Asynchrónna runtimeová fasáda s jedným vláknom na jadro. Aplikácia závisí len od tohto jediného crate, platformový backend sa staticky volí v čase kompilácie: Linux používa io_uring alebo epoll, macOS kqueue, Windows IOCP, bare-metal používa completion ring poskytovaný doskou.

Názov balíka aj knižnice je `hio`. Symboly zapojenia, ako skupina plánovača, značky druhov kanálov a konverzie kTLS, sú označené ako `#[doc(hidden)]`; backendové kontrakty, ako `DriverCfg` a `PollMode`, sa teraz vystavujú cez `hio::r#trait`, verejné rozhranie sa riadi nižšie uvedenými modulmi.

Každá vrstva sa povoľuje na požiadanie: sieť (TCP/UDP/UDS), súbory, DNS, TLS, HTTP klient, signály, časovače, medzijadrové plánovanie a kanály. Žiadny globálny work-stealing, žiadny medzijadrový zdieľaný stav; každé jadro vlastní vlastný ovládač, pool buffrov a front úloh, medzijadrová spolupráca prebieha len cez správy a prebudenia.

## Kľúčové vlastnosti

- Jednoduchá závislosť: aplikácia píše len `use hio::...`, backend a doménové balíky sa staticky zostavujú cez feature, voľba platformy sa neaplikuje pri každom volaní.
- Exkluzívne na jadro: jeden `Runtime` riadi jedno jadro, úlohy nevyžadujú `Send`, ovládač, pool buffrov a front neprekonávajú vlákna.
- Statické platformové aliasy: `PlatPlatform`, `PlatDriver` a `PlatTopo` sa viažu na cieľový systém v čase kompilácie, aplikačný kód sa podľa nich monomorfizuje; `PlatWake` je budiaci handle vrátený z `local_wake`.
- Hardvérové profily: `RuntimeBuilder` odvodzuje hĺbku kola, spôsob čakania a horné limity blokujúceho poolu z predvolených profilov a detekcie hardvéru; `Runtime::profile` hlási reálne platné hodnoty.
- Vstup v dvoch režimoch: `Runtime::block_on` slúži na ručné ovládanie, `#[hio::main]` a `#[hio::test]` začleňujú v období kompilácie vstup pre jedno jadro alebo symetrické viacjadre.
- Ortogonálne feature: sieť, súbory, DNS, TLS, HTTP, signály, kanály, medzijadrová mriežka – každé bránené samostatne, nepovolené vrstvy nevchádzajú do grafu závislostí.
- Bare-metal fasáda: pri `target_os = "none"` kompilácia s `#![no_std]` + `alloc`, zachovanie doménových typov, odstránenie hostiteľského `Runtime`.

## Použitie a rozhrania

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Vytvorenie jednojadrového runtime, udalostný cyklus viazaný na aktuálne vlákno.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Úlohy nevyžadujú Send, môžu zachytiť jednovláknové stavy ako Rc a RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Jednojadrový runtime

`Runtime::new` vytvorí s predvolenou konfiguráciou; na špecifikáciu backendu, profilu alebo viazania na jadro použite `RuntimeBuilder`.

- `RuntimeBuilder::new`: predvolene `Backend::Auto`, `ProfilePreset::Balanced`, bez viazania na jadro.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` a `Iocp`; špecifikovanie nepodporovaného cyklu pre aktuálnu platformu – `build` vráti `Unsupported`.
- `preset` / `profile`: výber profilu, alebo priame inštalovanie odvodeného `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: viazanie na jedno logické jadro, skupinu jadier alebo najbližší NUMA uzol.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tick časového kola a geometria kola.
- `build`: vytvorí `Runtime`; polling alebo registrácia odmietnutá jadrom sa siahne do fallbacku a `profile` to úprimne hlási.

`Runtime` poskytuje:

- `block_on`: riadi future na aktuálnom vlákne, počas vstupu inštaluje aktívny kontext ovládača.
- `spawn` / `spawn_in`: zaradia úlohy `!Send` do skupiny plánovača tohto jadra a vrátia awaitovateľný `JoinHandle`; skupina plánovača a nástroje na ladenie podielov sa získavajú z `hio::rt::tuning`.
- `spawn_blocking`: odovzdáva blokujúci closure laziť spustenému poolu prácnich vlákien tohto jadra.
- `set_group_share` / `group_share`: úprava férového podielu plánovacej skupiny.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čítanie ovládača, schopností, profilu a prebuditeľa tohto jadra.
- `current_driver` / `try_current_driver`: zisk ovládača aktuálneho jadra vo vnútri runtime.

### Signály a Ctrl+C

`hio::signal` poskytuje tok signálov, jednorazové čakanie, preťaženie a uzáver ukončovania, ako aj vstupný bod Ctrl+C implicitne viazaný na aktuálny runtime. `ShutdownFlag` zaznamenáva Ctrl+C (`watch_ctrl_c_shutdown` navyše zahŕňa aj Unixový `SIGTERM`) do závoru zdieľateľného medzi jadrami; cykly rámikov, ktoré nemôžu čakať, stačí medzi jednotlivými rámikmi vypočúvať `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Volanie mimo runtime vráti chybu, už sa nezloží do hodnoty false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Obnoví terminál, vytlačí zhrnutie a potom ukončí.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: vytvorenie závoru, vypočúvanie, načítanie druhu signálu, ručné nastavenie a vynulovanie.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: v aktuálnom runtime počúvajú signály Ctrl+C, resp. ukončenia; doručenie sa zapíše do existujúceho závoru a vráti sa backendový `SignalWatch`; volanie mimo runtime vráti chybu.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: pri prvom doručení vykonajú spätné volanie raz; úloha zostáva viazaná na aktuálny runtime.

Ak sa `SignalWatch` zahoďí, odpojí sa iba jeho rukoväť; úloha počúvania zostáva aktívna s runtime. Ak treba zrušiť, zavolajte jeho `abort`.

### Fixná vyrovnávacia pamäť

`hio::fs` sprístupňuje čítanie a zápis registrovaných vyrovnávacích pamätí, ktoré backend už implementoval; volajúci nemusí pomenúvať typy `io_uring`:

- `fixed_buf`: či aktuálny ovládač používa fixne registrované vyrovnávacie pamäte; `epoll`, `kqueue` a IOCP vracajú `false`, bare-metal neposkytuje túto skupinu fasád.
- `register_buf_li` / `unregister_buf_li`: zaregistrujú súvislý úsek pamäte ako fixnú vyrovnávaciu pamäť; počas registrácie sa tento úsek pamäte nesmie uvoľniť ani realokovať.

Po registrácii sa bežné `read_at` / `write_at` automaticky prepnú na `READ_FIXED` / `WRITE_FIXED`, keď celá vyrovnávacia pamäť leží v niektorom registrovanom slote; vyrovnávacie pamäte mimo neho pokračujú bežnou cestou. Fixné prenosy si stále zachovávajú vlastníctvo vyrovnávacej pamäte, a keď sa future zruší, ovládač podrží vyrovnávaciu pamäť až do dokončenia, preto netreba žiadne extra rozhranie s holými ukazovateľmi. Bežnou príčinou zlyhania registrácie je limit locked-memory jadra; vtedy je `fixed_buf` stále `true` a volajúci má podľa návratovej hodnoty `register_buf_li` rozhodnúť, či bude pokračovať v registrácii. `unregister_buf_li` je `unsafe`: odregistrovať sa smie až po dokončení všetkých fixných prenosov.

### Multi-core a makro vstup

`run_each` pre každé jadro vytvorí viazaný `Runtime`, symetricky vykoná na rovnakom closure a na konci zhromaždí výsledky podľa poradia jadier.

```rust
use hio_trait::Placement;

// 4 jadrá vráti vlastný index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` a `#[hio::test]` reexportuje [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod feature `macro`. Výchozí je `mode = "master"`; pri `mode = "each"` spustí každé jadro vlastnú inštanciu a vráti sa hodnota jadra 0.

```rust
use std::io;

// Kompilačne zostavený jednojadrový vstup.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP server

Po zapnutí funkcionality `srv` `hio::srv` viaže `hio_srv` na aktuálny platformový ovládač a poskytuje `Server::bind` a `with_ctrl_c`, ktoré implicitne získavajú aktuálny runtime:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Počúvaná adresa sa viaže na jadro runtime a zároveň sa nainštaluje závor Ctrl+C.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: viaže sa na jadro aktuálneho runtime, explicitné sieťové jadro alebo už počúvajúci soket.
- `with_ctrl_c`: nainštaluje sledovanie Ctrl+C / `SIGTERM`, ktoré `serve` aktivuje iba raz; ekvivalentné odovzdaniu `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: vráti `hio_srv::Server` s explicitnými parametrami ovládača.
- `with_tls` a `serve_h3` zavádzajú funkcionality `srv-tls` a `srv-h3`.

### Hardvérové profily

`ProfilePreset` má `Balanced`, `Latency`, `Throughput` a `LowMemory`. `Runtime::profile` vráti hĺbku kola reálne prijatú ovládačom, `poll_mode`, `napi`, `page_byte` a pod.; požiadavky odmietnuté jadrom sa prejavia ako fallback hodnoty, nie ako fakty.

### Re-export modúlov

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` expozujú typy príslušných crate podľa vlastností. `hio::rt` poskytuje `Runtime`, `CoreCtx`, `run_each` a statické platformné aliasy (vrátane `PlatWake`); jej podmodul `tuning` expozuje ladenie skupín plánovania, prerušovania a stavov jadier. `hio::r#trait` poskytuje backendové zmluvy, ako sú `DriverCfg`, `PollMode` a `SetupTier`. `hio::time` poskytuje `sleep`, `timeout`, `interval`, `TimerSlot` a čítanie reálneho času. `hio::slab` dopĺňa opätovným exportom intruzívne zoznamy, `WakerSlot`, `WeakHookList` a oneskorené fronty. `hio::buf` dopĺňa opätovným exportom `ManagedBuf` a primitíva na kopírovanie s poolom. `hio::sync` obsahuje broadcastový kanál `watch`. `hio::topo` poskytuje detekciu topológie, zoznam dostupných jadier a väzbu na jadrá. `hio::tcp` navyše poskytuje `listen`, `listen_reused`, `connect` a `connect_host`. `hio::idle` v rámci vlastnosti `idle` poskytuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` a `idle_set_on`. `hio::dns` v rámci vlastnosti `tcp` opätovne exportuje `connect_happy` a `connect_happy_with`. `hio::tls` opätovne exportuje `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` a `ktls_compiled`. `hio::cert` v rámci vlastnosti `cert` agregovane opätovne exportuje `hio_cert` a `hio_cert_trait`. `hio::signal` navyše poskytuje `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` a `watch_ctrl_c*`. Prístupové funkcie ku kontextu vlákna a háčiky po prebudení sa jednotne získavajú z koreňa crate: `current_driver`, `current_net_core`, `current_resolver` (vrátane foriem `try_`) a `register_wake_hook` / `unregister_wake_hook`.

## Bránenie podľa feature

| Feature    | Sprevádza zapnutím             | Nové schopnosti                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Predvolené       | `macro`, `epoll`, `uring`       | `Runtime`, platformné aliasy, makro vstupy a predvolený eventový cyklus            |
| `macro`    | žiadne                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | žiadne                          | `hio::sync` jednojadrové synchronné primitívy        |
| `mesh`     | žiadne                          | `hio::mesh` plánovanie medzi jadrami                  |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokujúce a asynchrónne kanály           |
| `net`      | backend `net`                   | `hio::net` socktová infraštruktúra                    |
| `tcp`      | `net`                           | `hio::tcp` TCP prúdy a počúvanie                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` – hromadné počúvanie nečinných TCP spojení s vysokou hustotou (bez bežnej záťaže na horúcej ceste) |
| `udp`      | `net`                           | `hio::udp` datagramy a hromadná komunikácia           |
| `uds`      | `net`                           | `hio::uds` sockety v doméne Unix                      |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analyzátor DNS                              |
| `fs`       | backend `fs`                    | `hio::fs` asynchrónne súbory                           |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` – používateľský TLS tok                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Dynamická jednojadrová vyrovnávacia pamäť certifikátov a zmluva na ich načítanie v `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Voliteľné odľahčenie TLS do jadra po úspešnom dojednaní                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klient                                 |
| `req-json` | `req`                           | JSON požadovacie telo                                |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` – HTTP server                              |
| `srv-mw`   | `srv`                          | `hio::srv` – univerzálne HTTP middlewary                          |
| `srv-tls`  | `srv`, `tls`                   | TLS handshake na strane servera |
| `srv-h2`   | `srv`                           | HTTP/2 server |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3 server |
| `srv-cert` | `srv-tls`, `cert`              | TLS server dynamicky rozlišujúci certifikáty podľa SNI                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` prúd signálov                                 |
| `shm`      | `hio_queue`                     | Zdieľaná pamäť `hio::shm` |
| `watch`    | backend `watch`                 | `hio::watch` sledovanie adresárov a pripojení         |
| `proc`     | backend `proc`                  | `hio::proc` dcerinské procesy                          |
| `tty`      | backend `tty`                   | `hio::tty` informácie o termináli                      |
| `ext`      | `hio_fs`                       | Praktické funkcie rozšírenia súborového systému `hio_fs::ext` |
| `bare`     | `hio_bare`                      | bare-metal backend                                     |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Zahŕňa `srv-h2`/`srv-h3`/`srv-cert`, nezahŕňa `mock` ani `bare` |

Na `target_os = "none"` je možné kompilovať rezy `bare`、`net`、`fs`、`watch`、`proc`、`tty` a `shm`; hostiteľsky špecifický `Runtime` aj komponenty hostiteľskej vrstvy `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` a ďalšie nie sú k dispozícii – po ich aktivácii nie je možné ich skompilovať (`unresolved import` alebo chýba `std`).
