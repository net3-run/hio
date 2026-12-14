# hio

Uso wa async runtime ya nyuzi moja kwa kila kiini. Programu hutegemea crate hii moja tu; backend ya jukwaa huchaguliwa tuli wakati wa uandishi: Linux hutumia io_uring au epoll, macOS hutumia kqueue, Windows hutumia IOCP, na chuma tupu hutumia pete ya kukamilisha inayotolewa na bodi.

Jina la pakiti na jina la maktaba zote ni `hio`. Vikundi vya uratibu, lebo za aina za njia na alama za kuunganisha kama ubadilishaji wa kTLS zimewekewa alama `#[doc(hidden)]`; mikataba ya backend kama `DriverCfg`, `PollMode` sasa inafichuliwa na `hio::r#trait`, na uso wa umma unafuata moduli zilizotajwa hapa chini.

Tahadhiti zote zinawezeshwa kwa mahitaji: mtandao (TCP/UDP/UDS), faili, DNS, TLS, mteja wa HTTP, ishara, matai, muamukuzi wa kiini nyingi na mabafu. Hakuna kumshambulia kazi ya global, wala hali ya pamoja kati ya viini; kila kiini kina driver yake, mazinga ya buffer na mstari wa majukumu, muamukuzi wa kiini nyingi ni kupitia ujumbe na kuwaka tu.

## Sifa za msingi

- Kitegemezi kimoja: programu huandika tu `use hio::...`, mifumo ya nyuma na vekiti za uwanja huundwa kwa utendakazi kwa utaratibu, uchaguzi wa jukwaa haithibitishwi kila wa kutumia.
- Utumishi wa kiini kimoja: `Runtime` moja inasukuma kiini kimoja, majukumu hautaki `Send`, driver, mazinga ya buffer na mistari hayipiti miguza.
- Majina mbadala ya jukwaa tuli: `PlatPlatform`, `PlatDriver` na `PlatTopo` hufungwa na mfumo lengwa wakati wa uandishi, msimbo wa biashara hufanywa monomofisishaji kwa kuzingatia hilo; `PlatWake` ni kishikio cha kuamsha kinachorejeshwa na `local_wake`.
- Daraja la hardware: `RuntimeBuilder` inasudia kina la mzunguko, njia ya kusubiri na mpaka wa mazinga ya kuzungusha kutokana na mipangilio na utambuzi wa hardware, `Runtime::profile` inaripoti thamani zilizofanikiwa.
- Mwelekeo mbili wa kuingia: `Runtime::block_on` inazalishwa kwa mkono, `#[hio::main]` na `#[hio::test]` huunda kuingia cha kiini moja au kiini nyingi za usawa wakati wa usakinishaji.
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
- `spawn` / `spawn_in`: huweka kazi za `!Send` kwenye foleni ya kikundi cha uratibu cha kiini hiki na kurejesha `JoinHandle` inayoweza kusubiriwa; kikundi cha uratibu na vifaa vya urekebishaji wa mgao hupatikana kutoka `hio::rt::tuning`.
- `spawn_blocking`: pata closure ya kuzungusha kwenye mazinga ya miguza ya kazi ya kiini hiki inayozindishwa polepole.
- `set_group_share` / `group_share`: rekebisha hisa ya usawa ya kundi la muamukuzi.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: soma driver, uwezo, daraja na handle ya kuumiza ya kiini hiki.
- `current_driver` / `try_current_driver`: chini ya runtime, chukua driver ya kiini cha sasa.

### Ishara na Ctrl+C

`hio::signal` hufungua mtiririko wa ishara, kusubiri mara moja, kuweka upya na latches za kufunga, pamoja na kiingilio cha Ctrl+C kinachounganishwa kimyakimya na mazingira ya uendeshaji ya sasa. `ShutdownFlag` hurekodi Ctrl+C (`watch_ctrl_c_shutdown` pia inajumuisha `SIGTERM` ya Unix) katika latch inayoweza kushirikiwa kati ya viini; mizunguko ya fremu isiyoweza kusubiri inahitaji tu kufanya polling ya `hit` kati ya fremu kila moja.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Kuita nje ya mazingira ya uendeshaji hukurudisha hitilafu; haiwezi tena kugeuzwa kuwa false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Rejesha terminal, chapisha muhtasari, kisha toka.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: kuanzisha latch, kufanya polling, kusoma aina ya ishara, kuweka na kurekebisha kwa mikono.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: kwenye mazingira ya uendeshaji ya sasa, huzingatia mtazamo Ctrl+C na ishara za kufunga, hurekodi utoaji katika latch iliyopo na kurejesha `SignalWatch` ya nyuma; kuita nje ya mazingira ya uendeshaji hukurudisha hitilafu.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: wakati wa utoaji wa kwanza, hutekeleza callback mara moja; kazi bado inahusishwa na mazingira ya uendeshaji ya sasa.

`SignalWatch` inapopotezwa, huondoa tu handle; kazi ya kutazama bado hubaki ikiendeshwa pamoja na mazingira ya uendeshaji. Ikiwa inahitaji kughairiwa, ita `abort` yake.

### Bafa isiyobadilika

`hio::fs` hufichua usomaji na uandishi wa bafa zilizosajiliwa ambao backend tayari imeutekeleza; mwitaji hahitaji kutaja aina za `io_uring`:

- `fixed_buf`: kama kiendeshi cha sasa kinasajili bafa isiyobadilika; `epoll`, `kqueue` na IOCP hurudisha `false`, chuma tupu hakitoi kikundi hiki cha uso.
- `register_buf_li` / `unregister_buf_li`: kusajili kipande cha kumbukumbu mfululizo kama bafa isiyobadilika; wakati wa usajili kumbukumbu hii haipaswi kuachiliwa au kugawiwa upya.

Baada ya usajili, `read_at` / `write_at` za kawaida zitabadilika kiotomatiki kutumia `READ_FIXED` / `WRITE_FIXED` wakati bafa yote ipo ndani ya nafasi fulani ya usajili; bafa zilizo nje huendelea kwa njia ya kawaida. Uhamishaji uliowekwa bado unabeba umiliki wa bafa; future inapoghairiwa, kiendeshi huhifadhi bafa hadi kukamilika, kwa hivyo hakuna haja ya kiolesura cha ziada cha kielekezi tupu. Sababu ya kawaida ya kushindwa kwa usajili ni kikomo cha locked-memory cha kiini; wakati huo `fixed_buf` bado ni `true`, na mwitaji anapaswa kuamua kama ataendelea kusajili kulingana na thamani inayorejeshwa na `register_buf_li`. `unregister_buf_li` ni `unsafe`: ni lazima kusubiri uhamishaji wote uliowekwa ukamilike kabla ya kuondoa usajili.

### Kiini Nyingi na Milango ya Macro

`run_each` hujenga `Runtime` iliyoshikiliwa kwa kila kiini, inasonga kwa symmetric kwenye closure ile ile, hatimaye kukusanya matokeo kwa mpangilio wa viini.

```rust
use hio_trait::Placement;

// Viini 4 kila inarudisha namba yake ya ndeguro.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` na `#[hio::test]` hutolewa upya na [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) chini ya utendakazi wa `macro`. Chaguo-msingi `mode = "master"`; `mode = "each"` inasonga kila kiini kuendesha nakala yake na kurudisha thamani ya kiini cha namba 0.

```rust
use std::io;

// Andika kwa thabiti mlango wa kiini kimoja wakati wa kuandika.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Seva ya HTTP

Baada ya kuwezesha kipengele cha `srv`, `hio::srv` hufunga `hio_srv` kwenye dhibiti wa tekezo la sasa, na hutoa `Server::bind` na `with_ctrl_c` zinazochukua kimyakimya mazingira ya uendeshaji ya sasa:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Anwani ya kusikiliza hufungwa kwenye kiini cha mazingira ya uendeshaji, na latch ya Ctrl+C huingizwa pamoja nayo.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: kufunga kwenye kiini cha mazingira ya uendeshaji ya sasa, kiini cha mtandao kilichoonyeshwa wazi, au soketi iliyosikiliza tayari.
- `with_ctrl_c`: kuingiza ufuatiliaji wa Ctrl+C / `SIGTERM` unaowezeshwa mara moja tu na `serve`; ni sawa na kutuma `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: kurejesha `hio_srv::Server` yenye vigezo vya dhibitiwa vilivyoelezwa wazi.
- `with_tls` na `serve_h3` huingizwa kwa mtindo na vipengele vya `srv-tls` na `srv-h3`.

### Daraja la Hardware

`ProfilePreset` ina `Balanced`, `Latency`, `Throughput` na `LowMemory`. `Runtime::profile` inarudisha kina la mzunguko lililokubaliwa na driver, `poll_mode`, `napi`, `page_byte` n.k.; maombi yaliyorudishwa na kernel yanajitokea kwa thamani ya kurejea, thamani ya ombi haitajwa kama ukweli.

### Kutolewa tena ya Moduli

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` na `hio::tty` hufichua aina za crate zinazolingana kulingana na vipengele vyake. `hio::rt` hutoa `Runtime`, `CoreCtx`, `run_each` na majina ya kifupi ya kimtandao (yakiwemo `PlatWake`); moduli yake ya `tuning` hufichua vikundi vya upangaji, uingiliaji na urekebishaji wa hali ya viini; `hio::r#trait` hutoa mikataba ya nyuma kama vile `DriverCfg`, `PollMode` na `SetupTier`. `hio::time` hutoa `sleep`, `timeout`, `interval`, `TimerSlot` na kusoma saa halisi; `hio::slab` hutoa tena kwa ziada orodha ya kiungio ya kuingilia, `WakerSlot`, `WeakHookList` na safu ya kuchelewesha; `hio::buf` hutoa tena kwa ziada `ManagedBuf` na mbinu za msingi za kupakia kwenye hazina; `hio::sync` hujumuisha njia ya utangazaji ya `watch`; `hio::topo` hutoa uchunguzi wa topolojia, orodha ya viini vinavyopatikana na uwezo wa kuunganisha kwenye viini. `hio::tcp` pia hutoa `listen`, `listen_reused`, `connect` na `connect_host`; `hio::idle` chini ya kipengele cha `idle` hutoa `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` na `idle_set_on`; `hio::dns` chini ya kipengele cha `tcp` hutoa tena `connect_happy` na `connect_happy_with`; `hio::tls` hutoa tena `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` na `ktls_compiled`; `hio::cert` chini ya kipengele cha `cert` hujumuisha na kutoa tena `hio_cert` na `hio_cert_trait`; `hio::signal` pia hutoa `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` na `watch_ctrl_c*`. Vifichua vya muktadha wa utiifu na vinyunyizi baada ya kuamshwa vinapatikana moja kwa moja kutoka kwenye mzizi wa crate: `current_driver`, `current_net_core`, `current_resolver` (pamoja na toleo lake la `try_`) na `register_wake_hook` / `unregister_wake_hook`.

## Kudhibiti kwa Vipimo

| Kipimo       | Linawezesha pia                        | Uwezo mpya                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Chaguo-msingi | `macro`, `epoll`, `uring` | `Runtime`, majina ya kifupi ya tekezo, viingilio vya makro na mzunguko wa matukio chaguo-msingi |
| `macro`    | Hakuna                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Hakuna                          | `hio::sync` kanuni za usawa wa kiini moja            |
| `mesh`     | Hakuna                          | `hio::mesh` uzingatiaji wa kati ya viini             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` njia za kuzuia na za usasa               |
| `net`      | Mfumo wa nyuma `net`            | `hio::net` msingi wa socket                           |
| `tcp`      | `net`                           | `hio::tcp` mtiririko wa TCP na usikiamivu            |
| `idle` | `tcp`, `hio_tcp/idle` | `hio::idle` kusikiliza kwa jumla kwa TCP zilizotulia kwa msongamano mkubwa (bila gharama ya kawaida kwenye njia ya joto) |
| `udp`      | `net`                           | `hio::udp` ripoti za data na kutuma na kupokea kwa kundi |
| `uds`      | `net`                           | `hio::uds` socket za eneo la Unix                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` kichunguzi                                 |
| `fs`       | Mfumo wa nyuma `fs`             | `hio::fs` faili za usasa                               |
| `tls` | `hio_tls`, `hio_req?/tls` | `hio::tls` mikondo ya TLS ya upande wa mtumiaji |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` hifadhidata ya kiharusi ya vyeti dinamik kwa kiini kimoja na mikataba ya kupakia               |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Uondoaji wa TLS wa ndani ya kernel unaoweza kuchaguliwa baada ya mkutano |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` mteja wa HTTP                                |
| `req-json` | `req`                           | Mwili wa ombi wa JSON                                 |
| `srv` | `hio_srv`, `tcp`, `signal` | `hio::srv` seva ya HTTP |
| `srv-mw` | `srv` | `hio::srv` middleware ya jumla ya HTTP |
| `srv-tls`  | `srv`、`tls`                   | Mkabiliano wa TLS wa seva                                      |
| `srv-h2`   | `srv`                           | Seva ya HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Seva ya HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Seva ya TLS inayotafsiri vyeti dinamik kulingana na SNI                      |
| `signal`   | `hio_signal`、kiungo cha nyuma `signal`     | `hio::signal` mtaala wa ishara                       |
| `shm`      | `hio_queue`                     | Kumbukumbu inayoshirikiwa ya `hio::shm`                                  |
| `watch`    | Mfumo wa nyuma `watch`          | `hio::watch` usikiamivu wa kurasa na maingizo          |
| `proc`     | Mfumo wa nyuma `proc`           | `hio::proc` mchakato mdogo                             |
| `tty`      | Mfumo wa nyuma `tty`            | `hio::tty` taarifa za mtamshi                           |
| `ext`      | `hio_fs`                       | Vitendaji rahisi vya upanuzi wa mfumo wa faili vya `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | Mfumo wa nyuma wa kisanduku                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inajumuisha `srv-h2`/`srv-h3`/`srv-cert`, lakini haikujumuishi `mock` wala `bare` |

Kwenye `target_os = "none"`, vipande vya `bare`、`net`、`fs`、`watch`、`proc`、`tty` na `shm` vinaweza kukompiliwa; `Runtime` mahususi kwa mwenyeji, pamoja na tabaka la mwenyeji kama `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` n.k., halitumiki, na baada ya kuwazi haviwezi kukompiliwa (`unresolved import` au `std` haipo).
