# hio

Umboni wa runtime ya asynkoni kwa kila kiini. Programu inategemea crate hii moja pekee tu; mfumo wa chini unakubaliwa kwa thabiti wakati wa kuandika: Linux hutumia io_uring au epoll, macOS hutumia kqueue, Windows hutumia IOCP, na bare metal hutumia mzunguko wa ukamilisho uliofanywa na kadi.

Tahadhiti zote zinawezeshwa kwa mahitaji: mtandao (TCP/UDP/UDS), faili, DNS, TLS, mteja wa HTTP, ishara, matai, muamukuzi wa kiini nyingi na mabafu. Hakuna kumshambulia kazi ya global, wala hali ya pamoja kati ya viini; kila kiini kina driver yake, mazinga ya buffer na mstari wa majukumu, muamukuzi wa kiini nyingi ni kupitia ujumbe na kuwaka tu.

## Sifa za msingi

- Utatuzi mmoja: programu inaandika `use hio::...` pekee, mfumo wa chini na pakiti za uwanja zinaandikwa kwa thabiti kwa vipimo, uchaguzi wa mfumo haupelekani kwenye kila wito.
- Utumishi wa kiini kimoja: `Runtime` moja inasukuma kiini kimoja, majukumu hautaki `Send`, driver, mazinga ya buffer na mistari hayipiti miguza.
- Aliasi za thabiti za mfumo: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` hushikiliwa kwenye mfumo wa dhaabu wakati wa kuandika, programu ya biashara inategemea hii kupunguzwa hadi mtindo mmoja.
- Daraja la hardware: `RuntimeBuilder` inasudia kina la mzunguko, njia ya kusubiri na mpaka wa mazinga ya kuzungusha kutokana na mipangilio na utambuzi wa hardware, `Runtime::profile` inaripoti thamani zilizofanikiwa.
- Milango miwili ya mtindo: `Runtime::block_on` inasukuma kwa mkono, `#[hio::main]` na `#[hio::test]` huandika kwa thabiti milango ya kiini kimoja au kiini nyingi za symmetric wakati wa kuandika.
- Vipimo vya orthogonal: mtandao, faili, DNS, TLS, HTTP, ishara, mabafu, gridi ya kiini nyingi kila moja inadhibiwa peke yake, tahadhiti zisizowezeshwa hazingii kwenye chati ya matatuzo.
- Umboni la bare metal: chini ya `target_os = "none"` huandikwa kwa `#![no_std]` + `alloc`, hufunganya aina za uwanja, hutoa `Runtime` ya mwenyeji pekee.

## Matumizi na Kifungo

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Jenga runtime ya kiini kimoja, mzunguko wa matukio unashikiliwa kwenye mguza wa sasa.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Majukumu hautahitaji Send, yanaweza kuchukua hali ya mguza mmoja kama Rc na RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime ya Kiini Kimoja

`Runtime::new` hujengwa kwa mpangilio wa wastani; unapotaka kuamua mfumo wa chini, daraja au kushikilia kiini tumia `RuntimeBuilder`.

- `RuntimeBuilder::new`: kwa wastani `Backend::Auto`, `ProfilePreset::Balanced`, hakuna kushikilia kiini.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` na `Iocp`; unapoweka mzunguko ambao mfumo wa sasa haukubali, `build` inarudisha `Unsupported`.
- `preset` / `profile`: chagua daraja, au weka moja kwa moja `HardwareProfile` iliyotazamwa tayari.
- `pin_cpu` / `pin_li` / `numa_local`: shikilia kiini kimoja cha logic, kundi la viini au nodi ya NUMA ya karibu.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: vipimo vya muda na jiometri ya mzunguko.
- `build`: unda `Runtime`; kila polling au registration iliyorudishwa na kernel itarudi mwanzo, na `profile` itaripoti kwa ukweli.

`Runtime` hutoa:

- `block_on`: susuma future kwenye mguza wa sasa, wakati wa kuingia huingiza context ya driver ya shughuli.
- `spawn` / `spawn_in`: weka majukumu ya `!Send` kwenye kundi la muamukuzi wa kiini hiki, rudi `JoinHandle` inayoweza kuzindwa.
- `spawn_blocking`: pata closure ya kuzungusha kwenye mazinga ya miguza ya kazi ya kiini hiki inayozindishwa polepole.
- `set_group_share` / `group_share`: rekebisha hisa ya usawa ya kundi la muamukuzi.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: soma driver, uwezo, daraja na handle ya kuumiza ya kiini hiki.
- `current_driver` / `try_current_driver`: chini ya runtime, chukua driver ya kiini cha sasa.

### Kiini Nyingi na Milango ya Macro

`run_each` hujenga `Runtime` iliyoshikiliwa kwa kila kiini, inasonga kwa symmetric kwenye closure ile ile, hatimaye kukusanya matokeo kwa mpangilio wa viini.

```rust
use hio_trait::Placement;

// Viini 4 kila inarudisha namba yake ya ndeguro.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` na `#[hio::test]` zinatolewa tena na [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) chini ya kipimo cha `macro`. Kwa wastani `mode = "master"`; wakati `mode = "each"` kila kiini kinasonga nanshi yake, inarudisha thamani ya kiini cha namba 0.

```rust
use std::io;

// Andika kwa thabiti mlango wa kiini kimoja wakati wa kuandika.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Daraja la Hardware

`ProfilePreset` ina `Balanced`, `Latency`, `Throughput` na `LowMemory`. `Runtime::profile` inarudisha kina la mzunguko lililokubaliwa na driver, `poll_mode`, `napi`, `page_byte` n.k.; maombi yaliyorudishwa na kernel yanajitokea kwa thamani ya kurejea, thamani ya ombi haitajwa kama ukweli.

### Kutolewa tena ya Moduli

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` na `hio::tty` zinaonyesha aina za crate zinazofaa kwa kila kipimo. `hio::time` hutoa `sleep`, `timeout` na `interval`; `hio::topo` hutoa utambuzi wa topolojia, orodha ya viini vinavyotumika na kushikilia kiini.

## Kudhibiti kwa Vipimo

| Kipimo       | Linawezesha pia                        | Uwezo mpya                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Wastani       | `macro`                         | `Runtime`, aliasi za mfumo na milango ya macro          |
| `macro`    | Hakuna                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Hakuna                              | `hio::sync` kanuni za usawazisho wa kiini kimoja     |
| `mesh`     | Hakuna                              | `hio::mesh` muamukuzi wa kiini nyingi                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` mabafu ya kuzungusha na ya asynkoni      |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Mfumo wa chini `net`             | `hio::net` misingi ya socket                           |
| `tcp`      | `net`                           | `hio::tcp` mtiririko na kilauni wa TCP                |
| `udp`      | `net`                           | `hio::udp` data gramu na mzunguko wa kutuma/kupokea   |
| `uds`      | `net`                           | `hio::uds` socket ya eneo la Unix                     |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` msogeza                                    |
| `fs`       | Mfumo wa chini `fs`             | `hio::fs` faili za asynkoni                           |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` mtiririko wa TLS                           |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` mteja wa HTTP                              |
| `req-json` | `req`                           | Mwili wa ombi wa JSON                                 |
| `signal`   | `hio_signal`                    | `hio::signal` mtiririko wa ishara                     |
| `shm`      | `chan`                          | `hio::shm` hali ya pamoja                              |
| `watch`    | Mfumo wa chini `watch`          | `hio::watch` ufuatiliaji wa directory na mount        |
| `proc`     | Mfumo wa chini `proc`          | `hio::proc` mchakati mdogo                             |
| `tty`      | Mfumo wa chini `tty`            | `hio::tty` taarifa za terminal                          |
| `ext`      | `fs`, `net` ya kuongeza         | Chaguzi za faili na socket zinazoongezeka             |
| `pass`     | `uds`                           | Upitishaji wa descriptor ya eneo la Unix               |
| `bare`     | `hio_bare`                      | Mfumo wa chini wa bare metal                           |
| `full`     | Zote                            | Ufungaji kamili                                       |

`target_os = "none"` inaruhusu sehemu za `bare`, `net`, `fs` na `watch` pekee: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` na `mock` za mwenyeji hazitumiki kwenye bare metal, zikivunuliwa zitatuma `compile_error!` kwa upangaji wa wazi.
