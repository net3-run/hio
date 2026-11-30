# hio

Iga tuumale omane lõimi asünkroonne ajurakku faad. Rakendus sõltub ainult sellest ühest crate'ist; platvormi backend valitakse koostamisel statisitselt: Linux kasutab io_uring või epoll, macOS kqueue, Windows IOCP, paljas raudvara plaadi pakutavat valmimusring.

Iga kiht aktiveeritakse vajaduse järgi: võrk (TCP/UDP/UDS), failid, DNS, TLS, HTTP klient, signaalid, taimerid, tuumadevaheline ajastus ja kanalid. Globaalset töövargust ega tuumadevahelist jagatud olekut ei ole; iga tuum omab oma draiverit, puhveripoodi ja ülesandete järge, tuumadevaheline koostöö toimub ainult sõnumite ja ärkamise kaudu.

## Põhiomadused

- Üks sõltuvus: rakendus kirjutab ainult `use hio::...`; backend ja domeenipakid koostatakse omaduste järgi statisitselt, platvormivalik ei ulatu igaule kutsele.
- Iga tuumale eraldatud: üks `Runtime` ajab ühte tuuma; ülesanded ei nõua `Send`, draiver, puhveripood ja jardi ei läbi teisi lõimeid.
- Statisitsed platvormialiased: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` seotakse koostamisel sihtmärgisüsteemiga; ärikood monoteerib vastavalt sellele.
- Raudvara profiil: `RuntimeBuilder` tuletab eelvaatete ja raudvara tuvastuse põhjal ringi sügavuse, ooteviisi ja blokeeritud poodi piiri; `Runtime::profile` raporteerib tegelikult kehtivad väärtused.
- Kaksmoodne sisepunkt: `Runtime::block_on` käivitab ajurakku käsitööna; `#[hio::main]` ja `#[hio::test]` koostavad koostamisel ühe tuuma või sümmeetrika mitmetuumalist sisepunkti.
- Ortogoonaalsed omadused: võrk, failid, DNS, TLS, HTTP, signaalid, kanalid ja tuumadevaheline mesh on eraldi juhitud; mittetoimivad kihid ei kuulu sõltuvuste grafi.
- Palja raudvara faad: `target_os = "none"` all kompilertakse `#![no_std]` + `alloc` abil, säilitatakse domeenitüübid ja eemaldatakse peremeesle spetsiifiline `Runtime`.

## Kasutamine ja liides

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Ühe tuuma ajurakku loomine; sündmustsükkel seotud käesoleva lõimega.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Ülesanded ei nõua Send; on võimalik püüda ühel lõimes olekat olekuid nagu Rc ja RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Ühe tuuma ajurakk

`Runtime::new` loob vaikeseadistusega; kui on vaja täpsustada backendi, profiili või tuumakinnitust, kasuta `RuntimeBuilder`.

- `RuntimeBuilder::new`: vaikimisi `Backend::Auto`, `ProfilePreset::Balanced`, tuumakinnitust ei tehta.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ja `Iocp`; kui määratakse praeguse platvormi toetamatu tsükkel, tagastab `build` väärtuse `Unsupported`.
- `preset` / `profile`: vali profiil või paigalda otse tuletatud `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: kinnita üks loogiline tuum, tuumagrupp või lähim NUMA sõlm.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ajaratta samm ja ringi geomeetria.
- `build`: loob `Runtime` tuuma; tuuma poolt tagasilükatud uuringud või registreerimised langevad tagasilangemisväärtustele ja `profile` kajastab seda ausalt.

`Runtime` pakub:

- `block_on`: käivitab antud lõimes future ja seadistab selle ajaks aktiivse draiveri konteksti.
- `spawn` / `spawn_in`: paneb `!Send` ülesandele käesoleva tuuma ajastusgruppi ja tagastab oodatava `JoinHandle`i.
- `spawn_blocking`: annab blokeeriva lambda käesoleva tuuma laisalt käivitatava töölõimede poodi.
- `set_group_share` / `group_share`: reguleeri ajastusgrupi ausat osakaalu.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: loe käesoleva tuuma draiverit, võimekust, profiili ja ärkamiskäsitseja.
- `current_driver` / `try_current_driver`: tooda ajurakku sees käesoleva tuuma draiverit.

### Mitme tuuma ja makro sisepunktid

`run_each` loob iga tuumale seotud `Runtime`i, käivitab sama lambda sümmeetrika ja korjab tulemused lõpuks tuumajärjestuses.

```rust
use hio_trait::Placement;

// 4 tuuma tagastavad igaüks oma indeksi.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ja `#[hio::test]` eksporteerib [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) `macro` omaduse all. Vaikimisi `mode = "master"`; `mode = "each"` korral jookseb iga tuum oma eksemplari ja tagastab tuuma 0 väärtuse.

```rust
use std::io;

// Ühe tuuma sisepunkt koostamisel.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Raudvara profiil

`ProfilePreset` sisaldab `Balanced`, `Latency`, `Throughput` ja `LowMemory`. `Runtime::profile` tagastab draiveri tegelikult vastu võetud ringi sügavuse, `poll_mode`, `napi`, `page_byte` jm; tuuma poolt tagasilükatud palved ilmuvad tagasilangemisväärtustena, palve väärtust ei kajuta faktilisena.

### Moodulite uuesti eksport

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ja `hio::tty` avaldavad omaduste järgi vastavate crate'ide tüübid. `hio::time` pakub `sleep`, `timeout` ja `interval`; `hio::topo` pakub topoloogia tuvastust, saadavate tuumade nimekirja ja tuumakinnitust.

## Omaduste juhtimine

| Omadus | Kaasavõetud | Uued võimekused |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Vaikimisi | `macro` | `Runtime`, platvormialiased ja makro sisepunktid |
| `macro` | Puudub | `#[hio::main]`, `#[hio::test]` |
| `mock` | `hio_mock` | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync` | Puudub | `hio::sync` ühe tuuma sünkroonelemendid |
| `mesh` | Puudub | `hio::mesh` tuumadevaheline ajastus |
| `chan` | `hio_chan/rt` | `hio::chan` blokeerivad ja asünkroonsed kanalid |
| `bytes` | `hio_buf/bytes` | `ByteBuf`, `ByteBufMut` |
| `net` | Backend `net` | `hio::net` pistikute alus |
| `tcp` | `net` | `hio::tcp` TCP voog ja kuulaja |
| `udp` | `net` | `hio::udp` andmesõnumid ja massiline saatmine/vastuvõtt |
| `uds` | `net` | `hio::uds` Unixi domeeni pistikud |
| `dns` | `net`, `udp`, `sync` | `hio::dns` resolvents |
| `fs` | Backend `fs` | `hio::fs` asünkroonsed failid |
| `tls` | `hio_tls/ktls` | `hio::tls` TLS voog |
| `req` | `tcp`, `dns`, `tls`, `fs` | `hio::req` HTTP klient |
| `req-json` | `req` | JSON päringu keha |
| `signal` | `hio_signal` | `hio::signal` signaalivoog |
| `shm` | `chan` | `hio::shm` jagatud mälu |
| `watch` | Backend `watch` | `hio::watch` kausta ja kinnituse jälgimine |
| `proc` | Backend `proc` | `hio::proc` alamtarkvara |
| `tty` | Backend `tty` | `hio::tty` terminali teave |
| `ext` | `fs`, `net` laiendused | Laiendatud faili ja pistiku valikud |
| `pass` | `uds` | Unixi domeeni kirjeldaja edastus |
| `bare` | `hio_bare` | Palja raudvara backend |
| `full` | Kõik | Täielik konfiguratsioon |

`target_os = "none"` lubab ainult `bare`, `net`, `fs` ja `watch` tüüku: peremeesle spetsiifilised `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ja `mock` ei ole paljal raudvaral saadaval; aktiveerimisel annab `compile_error!` selge diagnoosi.
