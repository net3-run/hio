# hio

Façado de la asinka funkcistemo po trado kaj po nukleo. La apliko dependas nur pri tiu ĉi crate; la platforma bazo estas statike elektata en la kompilado: Linux uzas io_uring aŭ epoll, macOS uzas kqueue, Windows uzas IOCP, nura maĉinaraĵo uzas la kompletigan ringon provitan de la tabulo.

Ĉiu nivo estas aktivata laŭ bezono: reto (TCP/UDP/UDS), dosieroj, DNS, TLS, HTTP-kliento, signaloj, tempigiloj, inter-nuklea agendaro kaj kanaloj. Ne ekzistas tutgloba laborŝtelado, ne ankaŭ inter-nuklea komuna stato; ĉiu nukleo havas propran drivon, bufra poolon kaj taskoviston, inter-nuklea kunlaborado okazas nur per mesaĝoj kaj vekoj.

## Kernaj trajtoj

- Unuopa dependeco: la apliko skribas nur `use hio::...`, la malantaon kaj domajnajn pakaĵojn statike kunmetas trajtoj, la platforma elekto ne estas farata ĉi-voke.
- Po-nuklea ekskluziveco: unu `Runtime` pilotas unu nukleon; taskoj ne postulas `Send`; drivoj, bufra poolo kaj vistoroj ne transiras tradojn.
- Statikaj platformaj alnomoj: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` estas ligitaj al la celsistemo en la kompilado; la negoca kodo monomorfiĝas laŭ tio.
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
- `spawn` / `spawn_in`: enmeti `!Send`-taskojn en la loknuklean agendaran grupon, revenigi atendeman `JoinHandle`.
- `spawn_blocking`: transdoni blokecan fermitan funkcion al la loknuklea maldiligente komencata labortrada poolo.
- `set_group_share` / `group_share`: agordi la justan parton de la agendarana grupo.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: legi la loknuklean drivon, kapablecon, randon kaj vek-trakan.
- `current_driver` / `try_current_driver`: interne de la funkcistemo preni la nunan nuklean drivon.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` kaj `hio::tty` laŭ trajtoj eksponas la tipojn de la koncerna crate. `hio::time` provizas `sleep`, `timeout` kaj `interval`; `hio::topo` provizas topologian detektadon, liston de disponeblaj kernoj kaj kernoligon.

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
| `udp`      | `net`                        | Datagramoj kaj masa sendado/recevo de `hio::udp`      |
| `uds`      | `net`                        | Unix-domenaj soketoj de `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`        | DNS-analizilo de `hio::dns`                           |
| `fs`       | Malantaono `fs`              | Asinkronaj dosieroj de `hio::fs`                      |
| `tls`      | `hio_tls/ktls`              | TLS-fluoj de `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`   | HTTP-kliento de `hio::req`                            |
| `req-json` | `req`                           | JSON petkorpo                                          |
| `signal`   | `hio_signal`                 | Signala fluo de `hio::signal`                         |
| `shm`      | `chan`                       | Komunmemoro de `hio::shm`                             |
| `watch`    | Malantaono `watch`           | Direktorioj kaj montado-observado de `hio::watch`     |
| `proc`     | Malantaono `proc`            | Filprocezoj de `hio::proc`                            |
| `tty`      | Malantaono `tty`             | Terminalaj informoj de `hio::tty`                     |
| `ext`      | `fs`, `net` plilarĝigo                | Plilarĝitaj dosieraj kaj soketaj opcioj                                 |
| `pass`     | `uds`                           | Unix-doma priskribila transdono                                    |
| `bare`     | `hio_bare`                   | Nura-maŝina malantaono                                 |
| `full`     | Ĉio                            | Plena enserrumo                                             |

`target_os = "none"` permesas nur la `bare`, `net`, `fs` kaj `watch` sekciojn: gastospecifaj `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` kaj `mock` ne disponeblas sur nura maĉinaraĵo; ĉe aktiviĝo `compile_error!` donas klaran diagnostikon.
