# hio

Po-kerna unufadena fasado de la nesinkrona runtimo. La aplikaĵo dependas nur de ĉi tiu sola crate; la platformaj malantaŭoj estas statike elektitaj dum kompilado: Linux uzas io_uring aŭ epoll, macOS uzas kqueue, Windows uzas IOCP, kaj nudaparataro uzas la kompletigan ringon provizitan de la tabulo.

La pakaĵnomo kaj la biblioteknomo ambaŭ estas `hio`. La kunigaj simboloj kiel planadgrupoj, kanal-speclaj etikedoj kaj kTLS-transformoj estas markitaj kiel `#[doc(hidden)]`; la malantaŭaj kontraktoj kiel `DriverCfg` kaj `PollMode` estas nun eksponitaj per `hio::r#trait`, kaj la publika surfaco baziĝas sur la jenaj moduloj.

Ĉiu nivo estas aktivata laŭ bezono: reto (TCP/UDP/UDS), dosieroj, DNS, TLS, HTTP-kliento, signaloj, tempigiloj, inter-nuklea agendaro kaj kanaloj. Ne ekzistas tutgloba laborŝtelado, ne ankaŭ inter-nuklea komuna stato; ĉiu nukleo havas propran drivon, bufra poolon kaj taskoviston, inter-nuklea kunlaborado okazas nur per mesaĝoj kaj vekoj.

## Kernaj trajtoj

- Unuopa dependeco: la apliko skribas nur `use hio::...`, la malantaon kaj domajnajn pakaĵojn statike kunmetas trajtoj, la platforma elekto ne estas farata ĉi-voke.
- Po-nuklea ekskluziveco: unu `Runtime` pilotas unu nukleon; taskoj ne postulas `Send`; drivoj, bufra poolo kaj vistoroj ne transiras tradojn.
- Statikaj platformaj aliasoj: `PlatPlatform`, `PlatDriver` kaj `PlatTopo` estas ligitaj al la cela sistemo dum kompilado, kaj la aplika kodo monomorfiiĝas laŭ tio; `PlatWake` estas la vektenilo redonita de `local_wake`.
- Hartvara rando: `RuntimeBuilder` dedukas la ring-profondecon, atendmanieron kaj blokecan pool-limon laŭ antaŭfiksitaĵoj kaj hartvara detektado; `Runtime::profile` raportas la fakte efektivitajn valorojn.
- Dumoda enira punkto: `Runtime::block_on` por mana kondukado, `#[hio::main]` kaj `#[hio::test]` ĉe kompilado kunmetas unukernan aŭ simetran plukernan enirejon.
- Ĉiujortaj trajtoj: reto, dosieroj, DNS, TLS, HTTP, signaloj, kanaloj, inter-nuklea krado – ĉiu estas propre pordigita; neaktivigitaj nivoj ne eniras la dependecan grafon.
- Nura maĉinaraĵa façado: sub `target_os = "none"` kompilatas per `#![no_std]` + `alloc`; domajnaj tipoj konservatas, la gastospecifa `Runtime` forigiĝas.

## Uzo kaj interfaco

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Konstrui ununuklean funkcistemon; la eventa cirklo ligita al la nuna trado.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Taskoj ne bezonas Send; oni povas kapti Rc kaj RefCell ktp. unutrada staton.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Ununuklea funkcistemo

`Runtime::new` konstruas per defulta agordo; por indiki bazon, randon aŭ nukle-ligecon uzu `RuntimeBuilder`.

- `RuntimeBuilder::new`: defaŭte `Backend::Auto`, `ProfilePreset::Balanced`, ne nukle-ligita.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` kaj `Iocp`; se oni indikas cirklon kiu la nuna platformo ne subtenas, `build` revenigas `Unsupported`.
- `preset` / `profile`: elekti randon, aŭ rekte instali la dedukitan `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: ligi unuopa logikan nukleon, grupon da nukleoj aŭ la plej proksiman NUMA-nodan.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: skalo de la tempa rado kaj geometrio de la ringo.
- `build`: krei `Runtime`; per la kerno rifuzitaj enketoj aŭ registoj aŭtomate falas for, kaj `profile` fidele raportas.

`Runtime` provizas:

- `block_on`: piloti estontecon sur la nuna trado; dum eniro instali la aktivan drivan kontekston.
- `spawn` / `spawn_in`: Vicigas `!Send`-taskon en la planadgrupon de la propra kerno kaj redonas atendeblan `JoinHandle`; la planadgrupoj kaj la kvotaj agordiloj estas akiritaj el `hio::rt::tuning`.
- `spawn_blocking`: transdoni blokecan fermitan funkcion al la loknuklea maldiligente komencata labortrada poolo.
- `set_group_share` / `group_share`: agordi la justan parton de la agendarana grupo.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: legi la loknuklean drivon, kapablecon, randon kaj vek-trakan.
- `current_driver` / `try_current_driver`: interne de la funkcistemo preni la nunan nuklean drivon.

### Fiksaj bufroj

`hio::fs` eksponas la legadon kaj skribadon de registritaj bufroj jam efektivigitajn de la malantaŭo; la alvokanto ne bezonas nomi la tipojn de `io_uring`:

- `fixed_buf`: Ĉu la nuna pelilo havas fiksajn registritajn bufrojn; `epoll`, `kqueue` kaj IOCP redonas `false`, kaj nudaparataro ne provizas ĉi tiun aron da fasadoj.
- `register_buf_li` / `unregister_buf_li`: Registras kontinuan memorregionon kiel fiksan bufron; dum la registrado tiu memoro ne rajtas esti liberigita aŭ reatribuita.

Post la registrado, ordinaraj `read_at` / `write_at` aŭtomate transiras al `READ_FIXED` / `WRITE_FIXED` kiam la tuta bufro falas en iun registran fendon; eksteraj bufroj daŭre sekvas la ordinaran vojon. Fiksaj transigoj ankoraŭ portas la posedrajton de la bufro; kiam `future` estas nuligita, la pelilo retenas la bufron ĝis ĝia kompletigo, do ne bezonas ekstran krudmontrilan interfacon. Ofta kaŭzo de registra fiasko estas la limo de `locked-memory` de la kerno; en tiu okazo `fixed_buf` restas `true`, kaj la alvokanto devas decidi ĉu daŭrigi la registradon laŭ la revena valoro de `register_buf_li`. `unregister_buf_li` estas `unsafe`: oni devas atendi ĝis ĉiuj fiksaj transigoj finiĝos antaŭ ol malregistri.

### Plurnukleco kaj makra enirejo

`run_each` kreas ligitan `Runtime` por ĉiu nukleo, simetrie ekzekutas sur la sama fermita funkcio, fine kolektas rezultojn laŭ nukla ordo.

```rust
use hio_trait::Placement;

// 4 nukleoj ĉiuj revenigas sian propran indekson.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` kaj `#[hio::test]` estas reeksportitaj de [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sub la trajto `macro`. Defaŭlte `mode = "master"`; ĉe `mode = "each"` ĉiu kerno funkcias unu kopion kaj redonas la valoron de kerno 0.

```rust
use std::io;

// Statike enserrum la ununuklean enirejon.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hartvara rando

`ProfilePreset` havas `Balanced`, `Latency`, `Throughput` kaj `LowMemory`. `Runtime::profile` revenigas la fakte akceptitajn ring-profondecon, `poll_mode`, `napi`, `page_byte` ktp.; petoj rifuzitaj de la kerno aperas per rezervitaj valoroj, la petitaj valoroj ne estas skribitaj kiel fakteco.

### Modula reeksporto

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` kaj `hio::tty` laŭ trajto eksponas la tipeojn de la korespondaj crate-oj. `hio::rt` provizas `Runtime`, `CoreCtx`, `run_each` kaj statikajn platformajn aliasojn; ĝia `tuning`-submodulo eksponas agordadon de planadaj grupoj, preokupo kaj nuklea ŝtato; `hio::r#trait` provizas `DriverCfg`, `PollMode` kaj `SetupTier` ktp. kiel fonajn kontratojn. `hio::time` provizas `sleep`, `timeout` kaj `interval`; `hio::topo` provizas topologian detektadon, liston de haveblaj nukleoj kaj nukle-ligon. `hio::tcp` aldonan provizas `listen`, `listen_reused`, `connect` kaj `connect_host`; `hio::idle` sub la trajto `idle-poll` provizas `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` kaj `idle_set_on`; `hio::dns` sub la trajto `tcp` reeksportas `connect_happy` kaj `connect_happy_with`; `hio::tls` reeksportas `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` kaj `ktls_compiled`.

## Trajta pordigo

| Trajto       | Kunaktivigita                    | Novaj kapablecoj                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Defulta       | `macro`                         | `Runtime`, platformaj alnomoj kaj makra enirejo                          |
| `macro`    | Nenio                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                    | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nenio                         | Unukernaj sinkronigaj primitivoj de `hio::sync`       |
| `mesh`     | Nenio                         | Interkerna disponado de `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                | Blokecaj kaj asinkronaj kanaloj de `hio::chan`       |
| `bytes`    | `hio_buf/bytes`              | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Malantaono `net`             | Soketa bazo de `hio::net`                             |
| `tcp`      | `net`                        | TCP-fluoj kaj aŭskultado de `hio::tcp`                |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` alta-densa malaktiva TCP-baŭsa aŭskultado (nula normala varm-voja kosto) |
| `udp`      | `net`                        | Datagramoj kaj masa sendado/recevo de `hio::udp`      |
| `uds`      | `net`                        | Unix-domenaj soketoj de `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`        | DNS-analizilo de `hio::dns`                           |
| `fs`       | Malantaono `fs`              | Asinkronaj dosieroj de `hio::fs`                      |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS-fluo                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`   | HTTP-kliento de `hio::req`                            |
| `req-json` | `req`                           | JSON petkorpo                                          |
| `signal`   | `hio_signal`, fona `signal`     | `hio::signal` signala fluo                                 |
| `shm`      | `chan`                       | Komunmemoro de `hio::shm`                             |
| `watch`    | Malantaono `watch`           | Direktorioj kaj montado-observado de `hio::watch`     |
| `proc`     | Malantaono `proc`            | Filprocezoj de `hio::proc`                            |
| `tty`      | Malantaono `tty`             | Terminalaj informoj de `hio::tty`                     |
| `ext`      | `fs`, `net` plilarĝigo                | Plilarĝitaj dosieraj kaj soketaj opcioj                                 |
| `pass`     | `uds`                           | Unix-doma priskribila transdono                                    |
| `bare`     | `hio_bare`                   | Nura-maŝina malantaono                                 |
| `full`     | Ĉio                            | Plena enserrumo                                             |

`target_os = "none"` permesas nur la `bare`, `net`, `fs` kaj `watch` sekciojn: gastospecifaj `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` kaj `mock` ne disponeblas sur nura maĉinaraĵo; ĉe aktiviĝo `compile_error!` donas klaran diagnostikon.
