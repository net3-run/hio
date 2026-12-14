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

### Signaloj kaj Ctrl+C

`hio::signal` elmontras signalfluon, unufojan atendadon, superŝargon kaj fermajn ŝlosilojn, kaj ankaŭ kaŝe ligas la Ctrl+C-enirejon de la nuna ekzekutmedio. `ShutdownFlag` registras Ctrl+C (`watch_ctrl_c_shutdown` ankaŭ inkluzivas la Unix-an `SIGTERM`) en ŝlosilo komune uzebla inter kernoj; cikloj de kadroj, kiuj ne povas atendi, devas nur sondi `hit` inter la kadroj.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Vokado ekster la ekzekutmedio returnas eraron, anstataŭ kunpremi ĝin al false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Restarigas la terminalon, presas resumon kaj poste eliras.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: kreas ŝlosilon, sondas, legas la signalotipon, kaj permane agordas aŭ restarigas ĝin.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: sur la nuna ekzekutmedio aŭskultas respektive Ctrl+C kaj fermajn signalojn, registras la liveradon en ekzistanta ŝlosilo kaj returnas la malantaŭan `SignalWatch`; vokado ekster la ekzekutmedio returnas eraron.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ĉe la unua liverado plenumas unufojan retrovokon; la tasko restas atribuita al la nuna ekzekutmedio.

Kiam `SignalWatch` estas forĵetita, ĝi nur nuligas la tenilon; la aŭskulta tasko plu ekzistas kune kun la ekzekutmedio. Por ĉesigi ĝin, voku ĝian `abort`.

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

### HTTP-servero

Post aktivigo de la trajto `srv`, `hio::srv` fiksas `hio_srv` al la nuna platforma pelilo kaj provizas `Server::bind` kun kaŝa akiro de la nuna ekzekutmedio, kaj ankaŭ `with_ctrl_c`:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // La aŭskulta adreso estas ligita al la kerno de la ekzekutmedio, kaj la Ctrl+C-ŝlosilo estas instalita kune kun ĝi.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ligas al la kerno de la nuna ekzekutmedio, al eksplicita reta kerno aŭ al jam aŭskultanta soketo.
- `with_ctrl_c`: instalas monitoradon de Ctrl+C / `SIGTERM`, kiu estas aktivigita nur unufoje de `serve`; tio egalas al transdono de `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: reprenas `hio_srv::Server` kun eksplicitaj pelilaj parametroj.
- `with_tls` kaj `serve_h3` estas enkondukitaj respektive de la trajtoj `srv-tls` kaj `srv-h3`.

### Hartvara rando

`ProfilePreset` havas `Balanced`, `Latency`, `Throughput` kaj `LowMemory`. `Runtime::profile` revenigas la fakte akceptitajn ring-profondecon, `poll_mode`, `napi`, `page_byte` ktp.; petoj rifuzitaj de la kerno aperas per rezervitaj valoroj, la petitaj valoroj ne estas skribitaj kiel fakteco.

### Modula reeksporto

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` kaj `hio::tty` laŭ ecoj malkaŝas la koncernajn tipojn de crate. `hio::rt` disponigas `Runtime`, `CoreCtx`, `run_each` kaj statikajn platformajn aliaĵojn (inkluzive de `PlatWake`); ĝia submodulo `tuning` malkaŝas agordon de programgrupoj, antaŭregado kaj kernostatoj; `hio::r#trait` disponigas `DriverCfg`, `PollMode`, `SetupTier` kaj aliajn malantaŭajn kontraktojn. `hio::time` disponigas `sleep`, `timeout`, `interval`, `TimerSlot` kaj legadon de la reala horloĝo; `hio::slab` aldonas kaj reeksportas invadajn ĉenlistojn, `WakerSlot`, `WeakHookList` kaj prokrastitajn vicojn; `hio::buf` aldonas kaj reeksportas `ManagedBuf` kaj primitivojn por buferpudliga kopiado; `hio::sync` enhavas la radiadan kanalon `watch`; `hio::topo` disponigas topologian detektadon, liston de disponeblaj kernoj kaj kernoligon. `hio::tcp` ankaŭ disponigas `listen`, `listen_reused`, `connect` kaj `connect_host`; sub la eco `idle`, `hio::idle` disponigas `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` kaj `idle_set_on`; sub la eco `tcp`, `hio::dns` reeksportas `connect_happy` kaj `connect_happy_with`; `hio::tls` reeksportas `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` kaj `ktls_compiled`; sub la eco `cert`, `hio::cert` kunigas kaj reeksportas `hio_cert` kaj `hio_cert_trait`; `hio::signal` ankaŭ disponigas `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` kaj `watch_ctrl_c*`. Aliriloj al fadena kunteksto kaj postvekaj hokoj estas unue akireblaj ĉe la radiko de crate: `current_driver`, `current_net_core`, `current_resolver` (kaj ĝiaj formoj kun `try_`) kaj `register_wake_hook` / `unregister_wake_hook`.

## Trajta pordigo

| Trajto       | Kunaktivigita                    | Novaj kapablecoj                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Defaŭlta       | `macro`, `epoll`, `uring`       | `Runtime`, platformaj aliaĵoj, makro-enirejoj kaj defaŭlta eventociklo            |
| `macro`    | Nenio                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                    | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nenio                         | Unukernaj sinkronigaj primitivoj de `hio::sync`       |
| `mesh`     | Nenio                         | Interkerna disponado de `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                | Blokecaj kaj asinkronaj kanaloj de `hio::chan`       |
| `net`      | Malantaono `net`             | Soketa bazo de `hio::net`                             |
| `tcp`      | `net`                        | TCP-fluoj kaj aŭskultado de `hio::tcp`                |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` — altdenseca amasa aŭskultado de senaktivaj TCP-konektoj (sen normala varmpada kosto) |
| `udp`      | `net`                        | Datagramoj kaj masa sendado/recevo de `hio::udp`      |
| `uds`      | `net`                        | Unix-domenaj soketoj de `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`        | DNS-analizilo de `hio::dns`                           |
| `fs`       | Malantaono `fs`              | Asinkronaj dosieroj de `hio::fs`                      |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` — TLS-fluoj en uzantospaco                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Kontrakto pri unukerna dinamika atestilglutkajo kaj ŝarĝado en `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Opca kerna TLS-malkargo post la manŝako                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`   | HTTP-kliento de `hio::req`                            |
| `req-json` | `req`                           | JSON petkorpo                                          |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` — HTTP-servero                              |
| `srv-mw`   | `srv`                          | `hio::srv` — ĝeneralaj HTTP-mezaĵoj                          |
| `srv-tls`  | `srv`, `tls`                   | Servila TLS-manĝo                                      |
| `srv-h2`   | `srv`                           | HTTP/2-servilo                                        |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3-servilo                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS-servilo, kiu dinamike analizas atestilojn laŭ SNI                      |
| `signal`   | `hio_signal`, fona `signal`     | `hio::signal` signala fluo                                 |
| `shm`      | `hio_queue`                     | `hio::shm` komuna memoro                                  |
| `watch`    | Malantaono `watch`           | Direktorioj kaj montado-observado de `hio::watch`     |
| `proc`     | Malantaono `proc`            | Filprocezoj de `hio::proc`                            |
| `tty`      | Malantaono `tty`             | Terminalaj informoj de `hio::tty`                     |
| `ext`      | `hio_fs`                       | `hio_fs::ext` oportunistaj funkcioj por dosiersistemaj etendaĵoj                    |
| `bare`     | `hio_bare`                   | Nura-maŝina malantaono                                 |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inkluzivas `srv-h2`/`srv-h3`/`srv-cert`, ne inkluzivas `mock` nek `bare` |

Sur `target_os = "none"` eblas kompili la tranĉaĵojn `bare`, `net`, `fs`, `watch`, `proc`, `tty` kaj `shm`; la gastiganto-spezifa `Runtime` kaj la gastiganta tavolo (`sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` k.a.) ne disponeblas; post aktivigo ne eblas kompili (`unresolved import` aŭ manko de `std`).
