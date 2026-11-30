# hio

Per-kuolio asinchroninio runtime fasadas – vienas gimelis vienam branduoliui. Programos priklauso tik nuo šio vieno crate, platformos backendas statinai parenkamas kompiliavimo etape: Linux – io_uring arba epoll, macOS – kqueue, Windows – IOCP, nuogienis – lentalės teikiamas užbaigimo žiedas.

Sluoksnių įjungimas pagal poreikį: tinklas (TCP/UDP/UDS), failai, DNS, TLS, HTTP klientas, signalai, laisvuokliai, tarpkuolinė apskaita ir kanalai. Nėra globalaus darbo varymo, nėra tarpkuolinės bendros būsenos; kiekvienas branduolys turi savo variklį, buferių baseklį ir užduočių eilę – tarpkuoliai bendradarbiauja tik per žinutes ir pabudinimą.

## Pagrindinės savybės

- Viena priklausomybė: programos rašo tik `use hio::...`, backendai ir srities paketai statinai surūšiuojami per savybes, platformos pasirinkimas nepatenka į kiekvieną šaukimą.
- Vieno branduolio išskirtis: vienas `Runtime` valdo vieną branduolį, užduotims nereikalingas `Send`, variklis, buferių baseklas ir eilės neperžengia gimių.
- Statiniai platformos aliasai: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` kompiliavimo etape prisiūjami tikslinei sistemai, verslo kodas pagal tai monomorfizuojamas.
- Aparatūros profilis: `RuntimeBuilder` pagal iš anksto nustatytus ir aparatūros aptikimą išveda žiedo gylį, laukimo būdą ir blokuojančio baseklio limitą, `Runtime::profile` praneša iš tikrųjų galiojančias reikšmes.
- Dvigubas įėjimas: `Runtime::block_on` – rankinis varymas, `#[hio::main]` ir `#[hio::test]` kompiliavimo etape surenka vienkelio ar simetrinio daugiajaudį įėjimą.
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
- `spawn` / `spawn_in`: `!Send` užduotys įdėliojamos į šio branduolio apskaitos grupę, grąžinamas laukiamas `JoinHandle`.
- `spawn_blocking`: blokuojančios funkcijos perdaviamos šio branduolio laiko paleidžiamam darbo gimių basekliui.
- `set_group_share` / `group_share`: apskaitos grupės sąsaja dalis koreguojama.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: skaitymas šio branduolio variklio, gebėjimo, profilio ir pabudinimo rakto reikšmių.
- `current_driver` / `try_current_driver`: runtime viduje atgaunamas dabartinio branduolio variklis.

### Daugiau nei vienas branduolis ir makro įėjimas

`run_each` kiekvienam branduoliui sukuria prisijungtą `Runtime`, simetriškai vykdo tą pačią funkciją ir galiausiai surenka rezultatus pagal branduolių tvarką.

```rust
use hio_trait::Placement;

// 4 branduoliai kiekvienas grąžina savo indeksą.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ir `#[hio::test]` eksportuojami per [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) su `macro` savybe. Numatyta – `mode = "master"`; esant `mode = "each"` kiekvienas branduolys vykdo savo kopiją, grąžomas 0 branduolio vertė.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ir `hio::tty` pagal savybes atveria atitinkamų crate tipus. `hio::time` teikia `sleep`, `timeout` ir `interval`; `hio::topo` teikia topologijos aptikimą, galimų branduolių sąrašą ir branduolių prisijungimą.

## Savybių vartai

| Savybė     | Įtraukiama                      | Naujas gebėjimas                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Numatyta   | `macro`                         | `Runtime`, platformos aliasai ir makro įėjimas       |
| `macro`    | nieko                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nieko                           | `hio::sync` vieno branduolio sinchronizacijos pirmininkai |
| `mesh`     | nieko                           | `hio::mesh` tarpkuolinė apskaita                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokuojantys ir asinchroniniai kanalai  |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backendas `net`                 | `hio::net` skelčių pagrindas                          |
| `tcp`      | `net`                           | `hio::tcp` TCP srovė ir klausytuvė                    |
| `udp`      | `net`                           | `hio::udp` duomenų paketai ir masinis siuntimas/gavimas |
| `uds`      | `net`                           | `hio::uds` Unix srities skelčiai                      |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` skaituvas                                   |
| `fs`       | backendas `fs`                  | `hio::fs` asinchroniniai failai                        |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS srovė                                   |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP klientas                               |
| `req-json` | `req`                           | JSON prašymo kūnas                                    |
| `signal`   | `hio_signal`                    | `hio::signal` signalų srautas                         |
| `shm`      | `chan`                          | `hio::shm` bendra atmintis                            |
| `watch`    | backendas `watch`               | `hio::watch` katalogų ir montavimo stebėjimas         |
| `proc`     | backendas `proc`                | `hio::proc` dukteriniai procesai                      |
| `tty`      | backendas `tty`                 | `hio::tty` terminalo informacija                       |
| `ext`      | `fs`, `net` plėtiniai           | išplėstiniai failų ir skelčių parametrai              |
| `pass`     | `uds`                           | Unix srities deskriptorių perdavimas                   |
| `bare`     | `hio_bare`                      | nuogienio backendas                                   |
| `full`     | viskas                           | pilnas surinkimas                                      |

`target_os = "none"` leidžia tik `bare`, `net`, `fs` ir `watch` plokšteles: šeimininko `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ir `mock` nuogienyje nepasiekiami – įjungus jas, `compile_error!` pateikia aiškią diagnostiką.
