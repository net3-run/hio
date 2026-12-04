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

### Hardvérové profily

`ProfilePreset` má `Balanced`, `Latency`, `Throughput` a `LowMemory`. `Runtime::profile` vráti hĺbku kola reálne prijatú ovládačom, `poll_mode`, `napi`, `page_byte` a pod.; požiadavky odmietnuté jadrom sa prejavia ako fallback hodnoty, nie ako fakty.

### Re-export modúlov

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` podľa vlastností vystavujú typy zodpovedajúceho crate. `hio::rt` poskytuje `Runtime`, `CoreCtx`, `run_each` a statické aliasy platformy; jeho podmodul `tuning` vystavuje ladenie skupín planovania, predvolania a stavu jadier; `hio::r#trait` poskytuje zmluvy backendu, napr. `DriverCfg`, `PollMode` a `SetupTier`. `hio::time` poskytuje `sleep`, `timeout` a `interval`; `hio::topo` poskytuje detekciu topológie, zoznam dostupných jadier a viazanie jadier. `hio::tcp` ďalej poskytuje `listen`, `listen_reused`, `connect` a `connect_host`; `hio::idle` pri vlastnosti `idle-poll` poskytuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` a `idle_set_on`; `hio::dns` pri vlastnosti `tcp` opätovne exportuje `connect_happy` a `connect_happy_with`; `hio::tls` opätovne exportuje `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` a `ktls_compiled`.

## Bránenie podľa feature

| Feature    | Sprevádza zapnutím             | Nové schopnosti                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, platformové aliasy a makro vstupy         |
| `macro`    | žiadne                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | žiadne                          | `hio::sync` jednojadrové synchronné primitívy        |
| `mesh`     | žiadne                          | `hio::mesh` plánovanie medzi jadrami                  |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokujúce a asynchrónne kanály           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` socktová infraštruktúra                    |
| `tcp`      | `net`                           | `hio::tcp` TCP prúdy a počúvanie                      |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` husté dávkové naslúchanie neobsadených TCP (nulové náklady na bežnú kritickú cestu) |
| `udp`      | `net`                           | `hio::udp` datagramy a hromadná komunikácia           |
| `uds`      | `net`                           | `hio::uds` sockety v doméne Unix                      |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analyzátor DNS                              |
| `fs`       | backend `fs`                    | `hio::fs` asynchrónne súbory                           |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS prúdy                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klient                                 |
| `req-json` | `req`                           | JSON požadovacie telo                                |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` prúd signálov                                 |
| `shm`      | `chan`                          | `hio::shm` zdieľaná pamäť                              |
| `watch`    | backend `watch`                 | `hio::watch` sledovanie adresárov a pripojení         |
| `proc`     | backend `proc`                  | `hio::proc` dcerinské procesy                          |
| `tty`      | backend `tty`                   | `hio::tty` informácie o termináli                      |
| `ext`      | rozšírenia `fs`, `net`          | rozšírené možnosti súborov a socketov                |
| `pass`     | `uds`                           | prenos deskriptorov Unix domain                      |
| `bare`     | `hio_bare`                      | bare-metal backend                                     |
| `full`     | všetko                          | kompletné zostavenie                                 |

`target_os = "none"` povoľuje len časti `bare`, `net`, `fs` a `watch`: hostiteľské `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` a `mock` nie sú na bare-metal dostupné; pri zapnutí `compile_error!` poskytne jasnú diagnostiku.
