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

### Aparatūros profilis

`ProfilePreset` apima `Balanced`, `Latency`, `Throughput` ir `LowMemory`. `Runtime::profile` grąžina variklio iš tikrųjų priimtas žiedo gylį, `poll_mode`, `napi`, `page_byte` ir pan.; kernelio atmestos prašymai pasirodo kaip atgalinės vertės, prašomoji vertė neralizuoja kaip faktas.

### Modulių eksportavimas

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ir `hio::tty` pagal funkcijas atskleidžia atitinkamų crate tipus. `hio::rt` teikia `Runtime`, `CoreCtx`, `run_each` bei statinius platformos aliasius; jo `tuning` pagalmodulėlis atskleidžia planavimo grupių, išstūmimo ir branduolių būsenos derinimo parastes; `hio::r#trait` teikia `DriverCfg`, `PollMode` ir `SetupTier` bei kitas galinio sluoksnio sutartis. `hio::time` teikia `sleep`, `timeout` ir `interval`; `hio::topo` teikia topologijos aptikimą, prieinamų branduolių sąrašą ir branduolių fiksavimą. `hio::tcp` be to teikia `listen`, `listen_reused`, `connect` ir `connect_host`; `hio::idle` pagal `idle-poll` funkciją teikia `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ir `idle_set_on`; `hio::dns` pagal `tcp` funkciją pakartotinai eksportuoja `connect_happy` ir `connect_happy_with`; `hio::tls` pakartotinai eksportuoja `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` ir `ktls_compiled`.

## Savybių vartai

| Savybė     | Įtraukiama                      | Naujas gebėjimas                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Numatyta   | `macro`                         | `Runtime`, platformos aliasai ir makro įėjimas       |
| `macro`    | Nėra                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nėra                              | `hio::sync` vienbranduoliniai sinchronizavimo pirminiai vienetai                             |
| `mesh`     | Nėra                              | `hio::mesh` tarpbranduolinis planavimas                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokuojantys ir asinchroniniai kanalai                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backendas `net`                      | `hio::net` lizdų pagrindas                                |
| `tcp`      | `net`                           | `hio::tcp` TCP srautas ir klausa                              |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` didelio tankio neaktyvių TCP jungčių grupinis klausymas (nuliniai normalaus karšto kelio kaštai) |
| `udp`      | `net`                           | `hio::udp` datagramos ir masinis siuntimas bei gavimas                          |
| `uds`      | `net`                           | `hio::uds` Unix srities lizdai                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` sprendiklis                                    |
| `fs`       | backendas `fs`                       | `hio::fs` asinchroniniai failai                                   |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS srautas                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klientas                               |
| `req-json` | `req`                           | JSON prašymo kūnas                                    |
| `signal`   | `hio_signal`, galinio sluoksnio `signal`     | `hio::signal` signalų srautas                                 |
| `shm`      | `chan`                          | `hio::shm` bendrinama atmintis                                  |
| `watch`    | backendas `watch`                    | `hio::watch` katalogų ir montavimų stebėjimas                          |
| `proc`     | backendas `proc`                     | `hio::proc` dukteriniai procesai                                   |
| `tty`      | backendas `tty`                      | `hio::tty` terminalo informacija                                  |
| `ext`      | `fs`, `net` plėtiniai           | išplėstiniai failų ir skelčių parametrai              |
| `pass`     | `uds`                           | Unix srities deskriptorių perdavimas                   |
| `bare`     | `hio_bare`                      | Nuogaparatinis backendas                                             |
| `full`     | viskas                           | pilnas surinkimas                                      |

`target_os = "none"` leidžia tik `bare`, `net`, `fs` ir `watch` plokšteles: šeimininko `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ir `mock` nuogienyje nepasiekiami – įjungus jas, `compile_error!` pateikia aiškią diagnostiką.
