# hio

Asünkroonse runtime'i fassaad, kus iga tuuma kohta on üks lõim。Rakendus sõltub ainult sellest ühest crate'ist; platvormi backend valitakse kompileerimise ajal staatiliselt: Linux — io_uring või epoll, macOS — kqueue, Windows — IOCP, bare metal — plaadi pakutav lõpetamisring。

Paketi nimi ja teegi nimi on mõlemad `hio`。Scheduler-grupi, kanali liigi siltide ja kTLS-i teisenduste jms ühendussümbolid on tähistatud kui `#[doc(hidden)]`; `DriverCfg`, `PollMode` jms backendi lepingud eksponeeritakse nüüd `hio::r#trait` kaudu; avaliku pinna määravad alljärgnevad moodulid。

Iga kiht aktiveeritakse vajaduse järgi: võrk (TCP/UDP/UDS), failid, DNS, TLS, HTTP klient, signaalid, taimerid, tuumadevaheline ajastus ja kanalid. Globaalset töövargust ega tuumadevahelist jagatud olekut ei ole; iga tuum omab oma draiverit, puhveripoodi ja ülesandete järge, tuumadevaheline koostöö toimub ainult sõnumite ja ärkamise kaudu.

## Põhiomadused

- Üks sõltuvus: rakendus kirjutab ainult `use hio::...`, tausta- ja domeenipakid koostatakse staatiliselt featurega, platvormi valik ei toimu iga kutsu korral.
- Iga tuumale eraldatud: üks `Runtime` ajab ühte tuuma; ülesanded ei nõua `Send`, draiver, puhveripood ja jardi ei läbi teisi lõimeid.
- Staatilised platvormi aliased: `PlatPlatform`, `PlatDriver` ja `PlatTopo` seotakse kompileerimise ajal sihtsüsteemiga; rakenduskood monomorfiseeritakse nende põhjal; `PlatWake` on `local_wake` tagastatav äratamiskäepide。
- Raudvara profiil: `RuntimeBuilder` tuletab eelvaatete ja raudvara tuvastuse põhjal ringi sügavuse, ooteviisi ja blokeeritud poodi piiri; `Runtime::profile` raporteerib tegelikult kehtivad väärtused.
- Kahe režiimi sissepend: `Runtime::block_on` juhitakse käsitsi, `#[hio::main]` ja `#[hio::test]` koostavad kompileerimisel ühetuumse või sümmeetrilise mitutuumse sissependi.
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
- `spawn` / `spawn_in`: lisab `!Send` ülesande selle tuuma scheduler-grupi järjekorda ja tagastab oodatava `JoinHandle`; scheduler-grupp ja osakaalu häälestusvahendid hangitakse moodulist `hio::rt::tuning`。
- `spawn_blocking`: annab blokeeriva lambda käesoleva tuuma laisalt käivitatava töölõimede poodi.
- `set_group_share` / `group_share`: reguleeri ajastusgrupi ausat osakaalu.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: loe käesoleva tuuma draiverit, võimekust, profiili ja ärkamiskäsitseja.
- `current_driver` / `try_current_driver`: tooda ajurakku sees käesoleva tuuma draiverit.

### Fikseeritud puhvrid

`hio::fs` paljastab taustapinna poolt juba rakendatud registreeritud puhvri lugemis- ja kirjutamistoimingud; kutsuja ei pea `io_uring` tüüpi nimetama:

- `fixed_buf`: kas praegune draiver toetab fikseeritud registreeritud puhvreid; `epoll`, `kqueue` ja IOCP tagastavad `false`; bare metal ei paku seda fassaadikomplekti。
- `register_buf_li` / `unregister_buf_li`: registreerib pideva mälupiirkonna fikseeritud puhvrina; registreerimise ajal ei tohi seda mälu vabastada ega reallokeerida。

Pärast registreerimist hakkavad tavalised `read_at` / `write_at` automaatselt kasutama `READ_FIXED` / `WRITE_FIXED`, kui puhver tervikuna jääb mõne registreeritud pesa sisse; väljapoole jäävad puhvrid jätkavad tavapärasel teel。Fikseeritud ülekanded kannavad endiselt puhvri omandiõigust; kui future tühistatakse, hoiab draiver puhvri kuni lõpetamiseni alles, mistõttu pole täiendavat toorpointeri liidest vaja。Registreerimise ebaõnnestumise tavaline põhjus on kerneli locked-memory limiit; sel juhul on `fixed_buf` endiselt `true` ning kutsuja peaks `register_buf_li` tagastusväärtuse põhjal otsustama, kas registreerimist jätkata。`unregister_buf_li` on `unsafe`: registreerimine tuleb tühistada alles pärast kõigi fikseeritud ülekannete lõppemist。

### Mitme tuuma ja makro sisepunktid

`run_each` loob iga tuumale seotud `Runtime`i, käivitab sama lambda sümmeetrika ja korjab tulemused lõpuks tuumajärjestuses.

```rust
use hio_trait::Placement;

// 4 tuuma tagastavad igaüks oma indeksi.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ja `#[hio::test]` edastatakse uuesti [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) poolt `macro` feature all. Vaikimisi `mode = "master"`; kui `mode = "each"`, jookseb iga tuum oma eraldi eksemplariga ja tagastatakse 0. tuuma väärtus.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ja `hio::tty` avaldavad funktsioonide põhjal asjakohaste crate'ide tüübid. `hio::rt` pakub `Runtime`, `CoreCtx`, `run_each` ja staatilised platvormialiasid; selle `tuning` alamoodul avaldab ajastusgruppe, preemptiooni ja tuumaseadistuse häälestust. `hio::r#trait` pakub backendi lepinguid nagu `DriverCfg`, `PollMode` ja `SetupTier`. `hio::time` pakub `sleep`, `timeout` ja `interval`; `hio::topo` pakub topoloogia tuvastust, kasutatavate tuumade nimekirja ja tuumade sidumist. `hio::tcp` pakub lisaks `listen`, `listen_reused`, `connect` ja `connect_host`; `hio::idle` funktsiooniga `idle-poll` pakub `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ja `idle_set_on`; `hio::dns` funktsiooniga `tcp` ümbereksportib `connect_happy` ja `connect_happy_with`; `hio::tls` ümbereksportib `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` ja `ktls_compiled`.

## Omaduste juhtimine

| Omadus | Kaasavõetud | Uued võimekused |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Vaikimisi | `macro` | `Runtime`, platvormialiased ja makro sisepunktid |
| `macro`    | ei ole                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ei ole                          | `hio::sync` ühetuumne sünkrooniprimiid               |
| `mesh`     | ei ole                          | `hio::mesh` tuumadevaheline juhtimine                |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokeerivad ja asünkroonsed kanaliid    |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | taust `net`                     | `hio::net` soketite alus                             |
| `tcp`      | `net`                           | `hio::tcp` TCP vood ja kuulajad                      |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` kõrgtihedusega vaba TCP massiline kuulamine (nullikulud tavapärasel soojal teel) |
| `udp`      | `net`                           | `hio::udp` datagrammid ja partii edastus/vastuvõtt   |
| `uds`      | `net`                           | `hio::uds` Unixi piirkonna soketid                   |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolüüja                                 |
| `fs`       | taust `fs`                      | `hio::fs` asünkroonsed failid                        |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS voog                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP klient                               |
| `req-json` | `req` | JSON päringu keha |
| `signal`   | `hio_signal`, backendi `signal`     | `hio::signal` signaali voog                                 |
| `shm`      | `chan`                          | `hio::shm` jagatud mälum                             |
| `watch`    | taust `watch`                   | `hio::watch` kataloogi ja märgistuse jälgimine      |
| `proc`     | taust `proc`                    | `hio::proc` alamprotsessid                           |
| `tty`      | taust `tty`                     | `hio::tty` terminaliinfo                              |
| `ext` | `fs`, `net` laiendused | Laiendatud faili ja pistiku valikud |
| `pass` | `uds` | Unixi domeeni kirjeldaja edastus |
| `bare`     | `hio_bare`                      | palja mingu taust                                    |
| `full` | Kõik | Täielik konfiguratsioon |

`target_os = "none"` lubab ainult `bare`, `net`, `fs` ja `watch` tüüku: peremeesle spetsiifilised `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ja `mock` ei ole paljal raudvaral saadaval; aktiveerimisel annab `compile_error!` selge diagnoosi.
