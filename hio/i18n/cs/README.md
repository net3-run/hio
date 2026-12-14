# hio

Fasáda asynchronního runtime s jedním vláknem na jádro. Aplikace závisí pouze na tomto jediném crate, platformní backend se staticky volí při kompilaci: Linux používá io_uring nebo epoll, macOS kqueue, Windows IOCP, holý kov používá completion ring poskytnutý deskou.

Název balíčku i knihovny je `hio`. Propojovací symboly, jako skupiny plánování, značky druhů kanálů a konverze kTLS, jsou označeny jako `#[doc(hidden)]`; backendové kontrakty jako `DriverCfg`, `PollMode` se nyní vystavují prostřednictvím `hio::r#trait`, veřejné rozhraní se řídí následujícími moduly.

Vrstvy se povolují podle potřeby: síť (TCP/UDP/UDS), soubory, DNS, TLS, HTTP klient, signály, časovače, napříč jádry plánování a kanály. Neexistuje globální work stealing ani sdílený stav napříč jádry; každé jádro vlastní svůj ovladač, pool bufferů a frontu úloh, spolupráce napříč jádry probíhá pouze prostřednictvím zpráv a probuzení.

## Klíčové vlastnosti

- Jedna závislost: aplikace píše pouze `use hio::...`, backend a doménové balíčky se staticky sestavují pomocí feature, volba platformy se neprovádí při každém volání.
- Exkluzivita per-core: jeden `Runtime` řídí jedno jádro, úlohy nevyžadují `Send`, ovladač, pool bufferů a fronty nepřekračují hranici threadů.
- Statické platformní aliasy: `PlatPlatform`, `PlatDriver` a `PlatTopo` se vážou k cílovému systému v době kompilace, aplikační kód se na jejich základě monomorfizuje; `PlatWake` je handle probuzení vrácený funkcí `local_wake`.
- Hrdwarové profily: `RuntimeBuilder` podle preset a hardwarové detekce odvozuje hloubku ring, způsob čekání a horní limit blokovacího poolu, `Runtime::profile` hlásí skutečně platné hodnoty.
- Dvojí vstup: `Runtime::block_on` pro ruční ovládání, `#[hio::main]` a `#[hio::test]` sestaví v době kompilace vstup pro single-core nebo symetrický multicore.
- Ortogonální features: síť, soubory, DNS, TLS, HTTP, signály, kanály, napříč jádry mesh – každá vrstva je samostatně gateována, nepovolené vrstvy se nedostanou do grafu závislostí.
- Bare-metal fasáda: při `target_os = "none"` se kompiluje s `#![no_std]` + `alloc`, zachovávají se doménové typy, odstraní se host-specific `Runtime`.

## Použití a rozhraní

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Sestaví single-core runtime, event loop je vázán na aktuální thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Úlohy nevyžadují Send, lze zachytit single-thread stavy jako Rc a RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` sestaví s výchozí konfigurací; pro specifikaci backendu, profilu nebo pnutí na jádro použijte `RuntimeBuilder`.

- `RuntimeBuilder::new`: výchozí `Backend::Auto`, `ProfilePreset::Balanced`, bez pnutí na jádro.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` a `Iocp`; při určení event loopu nepodporovaného aktuální platformou `build` vrátí `Unsupported`.
- `preset` / `profile`: výběr profilu nebo přímá instalace odvozeného `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: pnutí na jedno logické jádro, sadu jader nebo nejbližší NUMA uzel.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: granularita časového kola a geometrie ring.
- `build`: vytvoří `Runtime`; poll nebo registrace zamítnutá jádrem se vyhodí do fallbacku a `profile` to pravdivě ohlásí.

`Runtime` poskytuje:

- `block_on`: řídí jeden future na aktuálním threadu, během vstupu nainstaluje aktivní ovladačový kontext.
- `spawn` / `spawn_in`: zařadí úlohy `!Send` do skupiny plánování tohoto jádra a vrátí čekatelný `JoinHandle`; skupiny plánování a tuningové prvky podílů se odebírají z `hio::rt::tuning`.
- `spawn_blocking`: předá blokovací closure lazy-start worker thread poolu tohoto jádra.
- `set_group_share` / `group_share`: úprava férového podílu plánovací skupiny.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: čtení ovladače, schopností, profilu a wake handle tohoto jádra.
- `current_driver` / `try_current_driver`: vnitřní retrieval ovladače aktuálního jádra v runtime.

### Signály a Ctrl+C

`hio::signal` poskytuje proudy signálů, jednorázové čekání, přetížení a závory pro vypnutí, jakož i vstup Ctrl+C implicitně vázaný na aktuální běh. `ShutdownFlag` zaznamenává Ctrl+C (`watch_ctrl_c_shutdown` navíc zahrnuje unixový `SIGTERM`) do závory sdílené napříč jádry; snímková smyčka, která nemůže čekat, stačí mezi snímky pollingově ověřovat `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Volání mimo běh vrací chybu a již se neskrývá jako false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Obnoví terminál, vypíše souhrn a poté ukončí.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: vytvoření závory, polling, čtení typu signálu, ruční nastavení a reset.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: na aktuálním běhu sledují signály Ctrl+C a vypnutí, zaznamenávají doručení do již existující závory a vracejí backendový `SignalWatch`; volání mimo běh vrací chybu.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: při prvním doručení jednou spustí zpětné volání, přičemž úloha zůstává součástí aktuálního běhu.

`SignalWatch` při zahození pouze uvolní deskriptor; sledovací úloha nadále přežívá spolu s během. Je-li třeba sledování zrušit, zavolejte její `abort`.

### Pevné buffery

`hio::fs` vystavuje čtení a zápis registrovaných bufferů, které backend již implementuje; volající nemusí pojmenovávat typy `io_uring`:

- `fixed_buf`: zda aktuální ovladač používá pevně registrované buffery; `epoll`, `kqueue` a IOCP vracejí `false`, holý kov tuto skupinu fasád neposkytuje.
- `register_buf_li` / `unregister_buf_li`: zaregistruje souvislou oblast paměti jako pevný buffer; po dobu registrace se tato paměť nesmí uvolnit ani realokovat.

Po registraci se běžné `read_at` / `write_at` automaticky přepnou na `READ_FIXED` / `WRITE_FIXED`, pokud buffer jako celek spadá do některého registrovaného slotu; buffery, které do něj nespadají, pokračují běžnou cestou. Pevné přenosy stále nesou vlastnictví bufferu; při zrušení future ovladač buffer podrží až do dokončení, proto není potřeba další rozhraní s holými ukazateli. Častou příčinou selhání registrace je limit uzamčené paměti jádra; v tomto případě je `fixed_buf` stále `true` a volající má podle návratové hodnoty `register_buf_li` rozhodnout, zda pokračovat v registraci. `unregister_buf_li` je `unsafe`: odregistrovat lze teprve po dokončení všech pevných přenosů.

### Multi-core a makrové vstupy

`run_each` pro každé jádro vytvoří pnutý `Runtime`, symetricky spustí stejnou closure a nakonec sbere výsledky dle pořadí jader.

```rust
use hio_trait::Placement;

// 4 jádra vrací každý svůj index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` a `#[hio::test]` jsou zpětexportovány [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod feature `macro`. Výchozí je `mode = "master"`; při `mode = "each"` se na každém jádru spustí jedna instance a vrácena je hodnota jádra 0.

```rust
use std::io;

// V čase kompilace sestaví single-core vstup.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP server

Po zapnutí vlastnosti `srv` váže `hio::srv` modulu `hio_srv` k ovladači aktuální platformy a poskytuje `Server::bind` a `with_ctrl_c`, které implicitně získávají aktuální běh:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Adresa naslouchání se váže na jádro běhu a současně se nainstaluje závora Ctrl+C.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: váže na jádro aktuálního běhu, explicitní síťové jádro nebo již naslouchající soket.
- `with_ctrl_c`: nainstaluje sledování Ctrl+C / `SIGTERM`, které `serve` aktivuje pouze jednou; ekvivalentní předání `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: získá `hio_srv::Server` s explicitními parametry ovladače.
- `with_tls` a `serve_h3` jsou zavedeny vlastnostmi `srv-tls` a `srv-h3`.

### Hrdwarové profily

`ProfilePreset` nabízí `Balanced`, `Latency`, `Throughput` a `LowMemory`. `Runtime::profile` vrací skutečně přijatou hloubku ring, `poll_mode`, `napi`, `page_byte` atd.; požadavky zamítnuté jádrem se objevují s fallback hodnotou, požadovaná hodnota se neprezentuje jako fakt.

### Reexporty modulů

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` podle funkce odhalují typy příslušného crate. `hio::rt` poskytuje `Runtime`, `CoreCtx`, `run_each` a statické platformové aliasy (vč. `PlatWake`); jeho podmodul `tuning` odhaluje možnosti ladění plánovacích skupin, preempce a stavu jáder. `hio::r#trait` poskytuje smlouvy backendů jako `DriverCfg`, `PollMode` a `SetupTier`. `hio::time` poskytuje `sleep`, `timeout`, `interval`, `TimerSlot` a čtení zdíového času; `hio::slab` doplnkově přeposkytuje invazivní seznamy, `WakerSlot`, `WeakHookList` a oddálenou frontu; `hio::buf` doplnkově přeposkytuje `ManagedBuf` a prvooperace kopírování z poolu; `hio::sync` obsahuje broadcast kanál `watch`; `hio::topo` poskytuje detekci topologie, seznam dostupných jader a vazbu na jádro. `hio::tcp` navíc poskytuje `listen`, `listen_reused`, `connect` a `connect_host`; `hio::idle` za funkce `idle` poskytuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` a `idle_set_on`; `hio::dns` za funkce `tcp` přeposkytuje `connect_happy` a `connect_happy_with`; `hio::tls` přeposkytuje `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` a `ktls_compiled`; `hio::cert` za funkce `cert` agreguje a přeposkytuje `hio_cert` a `hio_cert_trait`; `hio::signal` navíc poskytuje `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` a `watch_ctrl_c*`. Přístupníky kontextu vláken a háčky po probudění jsou jednotně dostupné z kořene crate: `current_driver`, `current_net_core`, `current_resolver` (a jejich varianty `try_`) a `register_wake_hook` / `unregister_wake_hook`.

## Gateování features

| Feature    | Implicitně povolené            | Přidané funkce                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Výchozí     | `macro`, `epoll`, `uring`       | `Runtime`, aliasy platformy, makro vstupy a výchozí eventová smyčka            |
| `macro`    | žádná                           | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | žádná                           | `hio::sync` synchronní primity pro jedno jádro         |
| `mesh`     | žádná                           | `hio::mesh` plánování napříč jádry                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokující a asynchronní kanály             |
| `net`      | backend `net`                   | `hio::net` základ vrstvy soketů                        |
| `tcp`      | `net`                           | `hio::tcp` TCP toky a naslouchání                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` vysoce husté hromadné naslouchání nečinných TCP spojení (bez režijního zatížení horké cesty) |
| `udp`      | `net`                           | `hio::udp` datagrame a hromadné odesílání/příjímání   |
| `uds`      | `net`                           | `hio::uds` sokety Unix domény                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` DNS resolver                                |
| `fs`       | backend `fs`                    | `hio::fs` asynchronní soubory                          |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` uživatelský TLS proud                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` dynamická cache certifikátů na jednom jádře a smlouva pro načítání |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Volitelné odlehčení TLS jádru po navázání spojení                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klient                                 |
| `req-json` | `req`                           | JSON tělo požadavku                                  |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP server                              |
| `srv-mw`   | `srv`                          | `hio::srv` univerzální HTTP middleware                          |
| `srv-tls`  | `srv`、`tls`                   | TLS handshake na straně serveru                                      |
| `srv-h2`   | `srv`                           | Server HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Server HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert` | TLS server s dynamickým rozeznáváním certifikátů podle SNI |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` – signálový stream                                 |
| `shm`      | `hio_queue`                     | Sdílená paměť `hio::shm`                                  |
| `watch`    | backend `watch`                 | `hio::watch` sledování adresářů a přípojných bodů     |
| `proc`     | backend `proc`                  | `hio::proc` podprocesy                                 |
| `tty`      | backend `tty`                   | `hio::tty` informace o terminálu                       |
| `ext`      | `hio_fs`                       | Praktické funkce rozšíření souborového systému `hio_fs::ext`          |
| `bare`     | `hio_bare`                      | bare-metal backend                                      |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Obsahuje `srv-h2`/`srv-h3`/`srv-cert`, neobsahuje `mock` ani `bare` |

Na `target_os = "none"` lze kompilovat řezy `bare`, `net`, `fs`, `watch`, `proc`, `tty` a `shm`; hostitelsky specifický `Runtime` a dále `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` apod. jsou na hostitelské úrovni nedostupné – po jejich zapnutí kompilace selže (`unresolved import` nebo chybějící `std`).
