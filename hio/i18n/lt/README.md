# hio

Vieno siūlo kiekvienam branduoliui asinchroninės vykdymo aplinkos fasadas. Programa priklauso tik nuo šio crate, platformos back-end parenkamas statiškai kompiliavimo metu: Linux naudoja io_uring arba epoll, macOS – kqueue, Windows – IOCP, bare-metal – plokštės teikiamą užbaigimų žiedą.

Paketo ir bibliotekos pavadinimai yra `hio`. Planavimo grupių, kanalų tipo žymių ir kTLS konvertavimo bei kiti sujungimo simboliai pažymėti `#[doc(hidden)]`; `DriverCfg`, `PollMode` ir kitos back-end sutartys dabar atskleidžiamos per `hio::r#trait`, o viešąjį paviršių nustato toliau nurodyti moduliai.

Sluoksnių įjungimas pagal poreikį: tinklas (TCP/UDP/UDS), failai, DNS, TLS, HTTP klientas, signalai, laisvuokliai, tarpkuolinė apskaita ir kanalai. Nėra globalaus darbo varymo, nėra tarpkuolinės bendros būsenos; kiekvienas branduolys turi savo variklį, buferių baseklį ir užduočių eilę – tarpkuoliai bendradarbiauja tik per žinutes ir pabudinimą.

## Pagrindinės savybės

- Vienas priklausomumas: aplikacija rašo tik `use hio::...`, backendai ir srities paketai statiniškai surengti pagal savybes, platformos pasirinkimas netaikomas kiekvieno kvietimo metu.
- Vieno branduolio išskirtis: vienas `Runtime` valdo vieną branduolį, užduotims nereikalingas `Send`, variklis, buferių baseklas ir eilės neperžengia gimių.
- Statiniai platformos aliasai: `PlatPlatform`, `PlatDriver` ir `PlatTopo` kompiliavimo metu susiejami su tiksląja sistema, verslo kodas pagal tai monomorfizuojamas; `PlatWake` yra `local_wake` grąžinama pažadinimo ranenka.
- Aparatūros profilis: `RuntimeBuilder` pagal iš anksto nustatytus ir aparatūros aptikimą išveda žiedo gylį, laukimo būdą ir blokuojančio baseklio limitą, `Runtime::profile` praneša iš tikrųjų galiojančias reikšmes.
- Dvimodis įėjimas: `Runtime::block_on` – rankinis valdymas, `#[hio::main]` ir `#[hio::test]` kompiliacijos metu surengia vienbranduvinį arba simetrinį daugiabranduolinį įėjimą.
- Statmena savybė: tinklas, failai, DNS, TLS, HTTP, signalai, kanalai, tarpkuolinė tinklelis – kiekviena atskirai vartuojama, neįjungti sluoksniai nepatenka priklausomumo grafiko.
- Nuogienio fasadas: esant `target_os = "none"` kompiliuojama su `#![no_std]` + `alloc`, srities tipai išlaikomi, šeimininko `Runtime` pašalintas.

## Naudojimas ir sąsaja

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Sukūrimas vieno branduolio runtime, įvykių ciklas prisiūgiamas dabartiniam gimeliui.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Užduotims nereikalingas Send, galima sugauti vienkelius būsenas kaip Rc ir RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Vieno branduolio runtime

`Runtime::new` sukurta pagal numatytą konfigūraciją; norint nurodyti backendą, profilį ar branduolio prisijungimą, naudokite `RuntimeBuilder`.

- `RuntimeBuilder::new`: numatyta – `Backend::Auto`, `ProfilePreset::Balanced`, branduolis neprisiūgiamas.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ir `Iocp`; nurodžius dabar platformoje nepalaikomo įvykių ciklo, `build` grąžina `Unsupported`.
- `preset` / `profile`: pasirinkite profilį arba tiesiog įdiekite išvestą `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: prisijungimas prie vieno loginio branduolio, branduolių grupės ar artimiausio NUMA mazgo.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: laiko rato žingsnis ir žiedo geometrija.
- `build`: sukuriamas `Runtime`; kernelio atmetami žašiai ar registracijos atgaliai, ir `profile` tai tiesiogingai praneša.

`Runtime` teikia:

- `block_on`: dabartiniame gimelyje varomas vienas future, įėjimo metu įrengiamas aktyvus variklio kontekstas.
- `spawn` / `spawn_in`: įtraukia `!Send` užduotį į šio branduolio planavimo grupę ir grąžina laukiamą `JoinHandle`; planavimo grupės ir kvotos derinimo priemonės imamos iš `hio::rt::tuning`.
- `spawn_blocking`: blokuojančios funkcijos perdaviamos šio branduolio laiko paleidžiamam darbo gimių basekliui.
- `set_group_share` / `group_share`: apskaitos grupės sąsaja dalis koreguojama.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: skaitymas šio branduolio variklio, gebėjimo, profilio ir pabudinimo rakto reikšmių.
- `current_driver` / `try_current_driver`: runtime viduje atgaunamas dabartinio branduolio variklis.

### Signalai ir Ctrl+C

`hio::signal` atskleidžia signalų srautus, vienkartinį laukimą, perkrovimą ir uždarymo skląstį, taip pat nejučiai susietą su dabartine vykdymo aplinka Ctrl+C įeją. `ShutdownFlag` į branduolių tarpusavyje bendrinamą skląstį įrašo Ctrl+C (`watch_ctrl_c_shutdown` taip pat apima Unix `SIGTERM`); ciklai, kurie negali laukti, tiesiog tarp kadro apklausia `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Kvietimas ne vykdymo aplinkoje grąžina klaidą ir nebesutraukiamas į false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Atkuria terminalą, išspausdina santrauką ir išeina.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: sukuria skląstį, apklausia, nuskaito signalo tipą, rankiniu būdu nustato ir atstatyja.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: dabartinėje vykdymo aplinkoje atitinkamai stebi Ctrl+C ir uždarymo signalus, pranešimus apie gavimą įrašo į esamą skląstį ir grąžina galinės dalies `SignalWatch`; kvietimas ne vykdymo aplinkoje grąžina klaidą.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: pirmojo pranešimo gavimo metu vienkartinai vykdo grįžtamąjį skambutį, o užduotis ir toliau priklauso dabartinei vykdymo aplinkai.

Atmetus `SignalWatch`, atšaukiamas tik rankena, o stebėjimo užduotis išlieka gyva tol, kol veikia vykdymo aplinka; norint ją nutraukti, reikia iškviesti jos `abort`.

### Fiksuoti buferiai

`hio::fs` atskleidžia back-ende jau įgyvendintus registruotų buferių skaitymus ir rašymus; iškvietėjui nereikia įvardyti `io_uring` tipo:

- `fixed_buf`: ar dabartinė tvarkyklė naudoja fiksuotai registruotus buferius; `epoll`, `kqueue` ir IOCP grąžina `false`, bare-metal neteikia šio fasadų rinkinio.
- `register_buf_li` / `unregister_buf_li`: užregistruoja ištisinę atminties sritį kaip fiksuotą buferį; registravimo laikotarpiu ši atmintis negali būti atlaisvinta ar perpaskirstyta.

Po užregistravimo įprasti `read_at` / `write_at`, kai buferis visas patenka į kurį nors registruotą lizdą, automatiškai perjungiami į `READ_FIXED` / `WRITE_FIXED`, o nepatenkantys buferiai toliau eina įprastu keliu. Fiksuoti perdavimai vis dar turi buferio nuosavybę; atšaukus future, tvarkyklė pasilieka buferį iki užbaigimo, todėl papildomos neapdorotų rodyklių sąsajos nereikia. Dažna registravimo nesėkmės priežastis yra branduolio locked-memory riba; tokiu atveju `fixed_buf` vis tiek lieka `true`, o iškvietėjas pagal `register_buf_li` grąžinamą reikšmę turi nuspręsti, ar tęsti registravimą. `unregister_buf_li` yra `unsafe`: išregistruoti galima tik palaukus, kol bus užbaigti visi fiksuoti perdavimai.

### Daugiau nei vienas branduolis ir makro įėjimas

`run_each` kiekvienam branduoliui sukuria prisijungtą `Runtime`, simetriškai vykdo tą pačią funkciją ir galiausiai surenka rezultatus pagal branduolių tvarką.

```rust
use hio_trait::Placement;

// 4 branduoliai kiekvienas grąžina savo indeksą.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ir `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) `macro` savybėje iš naujo eksportuojami. Numatyta `mode = "master"`; `mode = "each"` – kiekvienas branduolis paleidžia po kopiją, grąžinama 0-ojo branduolio reikšmė.

```rust
use std::io;

// Kompiliavimo etape surenkamas vieno branduolio įėjimas.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP serveris

Įjungus `srv` funkciją, `hio::srv` `hio_srv` susieja su dabartinės platformos tvarkikliu ir suteikia nejučiai gaunančius dabartinę vykdymo aplinką metodus `Server::bind` bei `with_ctrl_c`:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Klausymosi adresas susiejamas su vykdymo aplinkos branduoliu, kartu įdiegiamas ir Ctrl+C skląstis.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: susieja su dabartinės vykdymo aplinkos branduoliu, aiškiai nurodytu tinklo branduoliu arba jau klausomasi soketu.
- `with_ctrl_c`: įdiegia Ctrl+C / `SIGTERM` stebėjimą, kurį `serve` įjungia tik vieną kartą; tai prilygsta perdavimui `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: grąžina aiškiai nurodytą tvarkiklio parametrą `hio_srv::Server`.
- `with_tls` ir `serve_h3` atitinkamai įdiegiamos per `srv-tls` ir `srv-h3` funkcijas.

### Aparatūros profilis

`ProfilePreset` apima `Balanced`, `Latency`, `Throughput` ir `LowMemory`. `Runtime::profile` grąžina variklio iš tikrųjų priimtas žiedo gylį, `poll_mode`, `napi`, `page_byte` ir pan.; kernelio atmestos prašymai pasirodo kaip atgalinės vertės, prašomoji vertė neralizuoja kaip faktas.

### Modulių eksportavimas

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ir `hio::tty` pagal savybes atskleidžia atitinkamų crate tipus. `hio::rt` teikia `Runtime`, `CoreCtx`, `run_each` ir statinius platformos aliasus (įskaitant `PlatWake`), o jo `tuning` submodulis atskleidžia planavimo grupių, pertraukimo ir branduolio būsenos optimizavimą; `hio::r#trait` teikia `DriverCfg`, `PollMode`, `SetupTier` ir kitus galinės dalies susitarimus. `hio::time` teikia `sleep`, `timeout`, `interval`, `TimerSlot` ir sieninio laikrodžio skaitymą; `hio::slab` papildomai perkelia invazinį susietinį sąrašą, `WakerSlot`, `WeakHookList` ir atidėtos eilutės; `hio::buf` papildomai perkelia `ManagedBuf` ir talpyklos kopijavimo priemones; `hio::sync` apima `watch` transliacijos kanalą; `hio::topo` teikia topologijos aptikimą, prieinamų branduolių sąrašą ir branduolių pririšimą. `hio::tcp` taip pat teikia `listen`, `listen_reused`, `connect` ir `connect_host`; `hio::idle`, esant `idle` savybei, teikia `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ir `idle_set_on`; `hio::dns`, esant `tcp` savybei, perkelia `connect_happy` ir `connect_happy_with`; `hio::tls` perkelia `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ir `ktls_compiled`; `hio::cert`, esant `cert` savybei, apjungia ir perkelia `hio_cert` bei `hio_cert_trait`; `hio::signal` taip pat teikia `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ir `watch_ctrl_c*`. Gijų konteksto prieigos priemonės ir po pažadinimo kabliukai vienodai gaunami iš crate šaknies: `current_driver`, `current_net_core`, `current_resolver` (ir jos `try_` formos) bei `register_wake_hook` / `unregister_wake_hook`.

## Savybių vartai

| Savybė     | Įtraukiama                      | Naujas gebėjimas                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Numatytasis       | `macro`, `epoll`, `uring`       | `Runtime`, platformos aliasai, makro įvestys ir numatytasis įvykių ciklas            |
| `macro`    | Nėra                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nėra                              | `hio::sync` vienbranduoliniai sinchronizavimo pirminiai vienetai                             |
| `mesh`     | Nėra                              | `hio::mesh` tarpbranduolinis planavimas                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokuojantys ir asinchroniniai kanalai                           |
| `net`      | backendas `net`                      | `hio::net` lizdų pagrindas                                |
| `tcp`      | `net`                           | `hio::tcp` TCP srautas ir klausa                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` didelio tankio neaktyvių TCP masinio klausymosi funkcija (be įprasto karštojo kelio sąnaudų) |
| `udp`      | `net`                           | `hio::udp` datagramos ir masinis siuntimas bei gavimas                          |
| `uds`      | `net`                           | `hio::uds` Unix srities lizdai                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` sprendiklis                                    |
| `fs`       | backendas `fs`                       | `hio::fs` asinchroniniai failai                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` vartotojo režimo TLS srautai                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` vieno branduolio dinaminis sertifikatų talpykla ir įkėlimo susitarimas               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Po derinimo pasirenkamas branduolio TLS iškrovimas                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klientas                               |
| `req-json` | `req`                           | JSON prašymo kūnas                                    |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP serveris                              |
| `srv-mw`   | `srv`                          | `hio::srv` bendrojo paskirties HTTP tarpinė programinė įranga                          |
| `srv-tls`  | `srv`, `tls`                   | Serverio pusės TLS sesijos ranko                                      |
| `srv-h2`   | `srv`                           | HTTP/2 serverio pusė                                        |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3 serverio pusė                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS serveris, dinamiškai aiškinantis sertifikatus pagal SNI                      |
| `signal`   | `hio_signal`, galinio sluoksnio `signal`     | `hio::signal` signalų srautas                                 |
| `shm`      | `hio_queue`                     | `hio::shm` bendro naudojimo atmintis                                  |
| `watch`    | backendas `watch`                    | `hio::watch` katalogų ir montavimų stebėjimas                          |
| `proc`     | backendas `proc`                     | `hio::proc` dukteriniai procesai                                   |
| `tty`      | backendas `tty`                      | `hio::tty` terminalo informacija                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` failų sistemos plėtiniams skirtos patogios funkcijos                    |
| `bare`     | `hio_bare`                      | Nuogaparatinis backendas                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Apima `srv-h2`/`srv-h3`/`srv-cert`, neapima `mock` ir `bare` |

Kai `target_os = "none"`, galima kompiliuoti skilčių `bare`, `net`, `fs`, `watch`, `proc`, `tty` ir `shm`; tik priegobio `Runtime` bei priegobio sluoksnio elementai, tokie kaip `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock`, yra nepasiekiami – juos įjungus nepavyks kompiliuoti (`unresolved import` arba trūksta `std`).
