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

### Hrdwarové profily

`ProfilePreset` nabízí `Balanced`, `Latency`, `Throughput` a `LowMemory`. `Runtime::profile` vrací skutečně přijatou hloubku ring, `poll_mode`, `napi`, `page_byte` atd.; požadavky zamítnuté jádrem se objevují s fallback hodnotou, požadovaná hodnota se neprezentuje jako fakt.

### Reexporty modulů

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` v závislosti na feature exponují typy z příslušného crate. `hio::rt` poskytuje `Runtime`, `CoreCtx`, `run_each` a statické platformní aliasy, jeho podmodul `tuning` exponuje ladění skupin plánování, preempci a stavu jáder; `hio::r#trait` poskytuje smlouvy backendu jako `DriverCfg`, `PollMode` a `SetupTier`. `hio::time` poskytuje `sleep`, `timeout` a `interval`; `hio::topo` poskytuje detekci topologie, seznam dostupných jader a vazbu na jádro. `hio::tcp` navíc poskytuje `listen`, `listen_reused`, `connect` a `connect_host`; `hio::idle` pod feature `idle-poll` poskytuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` a `idle_set_on`; `hio::dns` pod feature `tcp` přeexportuje `connect_happy` a `connect_happy_with`; `hio::tls` přeexportuje `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` a `ktls_compiled`.

## Gateování features

| Feature    | Implicitně povolené            | Přidané funkce                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| výchozí    | `macro`                         | `Runtime`, platformní aliasy a makrové vstupy         |
| `macro`    | žádná                           | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | žádná                           | `hio::sync` synchronní primity pro jedno jádro         |
| `mesh`     | žádná                           | `hio::mesh` plánování napříč jádry                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokující a asynchronní kanály             |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                                |
| `net`      | backend `net`                   | `hio::net` základ vrstvy soketů                        |
| `tcp`      | `net`                           | `hio::tcp` TCP toky a naslouchání                      |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` – vysokohustotní hromadné naslouchání volných TCP spojení (nulová zátěž běžné horké cesty) |
| `udp`      | `net`                           | `hio::udp` datagrame a hromadné odesílání/příjímání   |
| `uds`      | `net`                           | `hio::uds` sokety Unix domény                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` DNS resolver                                |
| `fs`       | backend `fs`                    | `hio::fs` asynchronní soubory                          |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` – TLS stream                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klient                                 |
| `req-json` | `req`                           | JSON tělo požadavku                                  |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` – signálový stream                                 |
| `shm`      | `chan`                          | `hio::shm` sdílená paměť                               |
| `watch`    | backend `watch`                 | `hio::watch` sledování adresářů a přípojných bodů     |
| `proc`     | backend `proc`                  | `hio::proc` podprocesy                                 |
| `tty`      | backend `tty`                   | `hio::tty` informace o terminálu                       |
| `ext`      | rozšíření `fs`, `net`          | rozšířené souborové a soketové možnosti              |
| `pass`     | `uds`                           | předávání deskriptorů Unix domain                     |
| `bare`     | `hio_bare`                      | bare-metal backend                                      |
| `full`     | vše                             | kompletní sestava                                     |

`target_os = "none"` povoluje pouze slysy `bare`, `net`, `fs` a `watch`: host-specific `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` a `mock` na bare-metal nejsou dostupné, při použití se `compile_error!` vypíše jasná diagnostika.
