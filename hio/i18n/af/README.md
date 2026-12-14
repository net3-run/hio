# hio

Asinchroniese runtime-fasade met een draad per kern. Die toepassing is slegs van hierdie een crate afhanklik; die platform-backends word tydens kompileertyd staties gekies: Linux gebruik io_uring of epoll, macOS gebruik kqueue, Windows gebruik IOCP, en bare metal gebruik die voltooiingsring wat deur die bord verskaf word.

Die pakketnaam en biblioteeknaam is albei `hio`. Bedrading-simbole soos die skeduleringsgroep, kanaaltipe-etikette en kTLS-omskakeling word as `#[doc(hidden)]` gemerk; backend-kontrakte soos `DriverCfg` en `PollMode` word nou deur `hio::r#trait` blootgelê, en die publieke oppervlak word deur die volgende modules bepaal.

Lae word na behoefte geaktiveer: netwerk (TCP/UDP/UDS), lêers, DNS, TLS, HTTP-kliënt, signale, timer, kerkernede skedulerings en kanale. Daar is geen globale werkstyf nie en geen kerkernede gedeelde toestand nie; elke kern het sy eie drywer, bufferpool en opdragstroet, en kerkernede samewerking skied net via boodskappe en waakop.

## Kernkenmerke

- Enkele afhanklikheid: programme skryf slegs `use hio::...`, agterblaaie en domeinpakkies word staties saargestel deur eienskappe, en platformkeuse val nie op elke aanroep nie.
- Per-kern eksklusief: een `Runtime` dryf een kern, opdragte vereis nie `Send` nie; drywer, bufferpool en stroete oorskry nie tussen draade nie.
- Statiese platform-aliase: `PlatPlatform`, `PlatDriver` en `PlatTopo` word tydens kompileertyd aan die teikestelsel gebind, en toepassingskode monomorfiseer daarvolgens; `PlatWake` is die opwekhandvatsel wat deur `local_wake` teruggegee word.
- Hardeware-vleuel: `RuntimeBuilder` lei ringdiepte, wagmetode en blokkerende-pool maksimum af uit voorafstelp en hardeware-ontdekking; `Runtime::profile` verslaan die werklik doeltreffende waardes.
- Twee-modus-ingang: `Runtime::block_on` word handmatig gedryf, `#[hio::main]` en `#[hio::test]` stel 'n enkelkern- of simmetriese multikern-ingang tydens kompilering saam.
- Ortogonal eienskappe: netwerk, lêers, DNS, TLS, HTTP, signale, kanale en kerkernede rooster word elk afsonderlik gehekked; onaktiveerde lae betree nie die afhanklikheidsgrafiek nie.
- Naakware-facade: onder `target_os = "none"` word met `#![no_std]` + `alloc` gekompileer; domeintipes word behou, die gasheer-spesifieke `Runtime` word verwyder.

## Gebruik en koppelvlak

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bou 'n enkeltkern runtime; die gebeurtenissiklus word aan die huidige draad gekoppel.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Opdragte hoef nie `Send` te wees nie; kan enkel-draad-toestand soos `Rc` en `RefCell` vang.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Enkeltkern runtime

`Runtime::new` word met standaardkonfigurasie opgebou; gebruik `RuntimeBuilder` om agterblad, vleuel of kernbinding aan te dui.

- `RuntimeBuilder::new`: standaard `Backend::Auto`, `ProfilePreset::Balanced`, sonder kernbinding.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` en `Iocp`; as 'n lus gespesifiseer word wat die huidige platform nie ondersteun nie, keer `build` `Unsupported` terug.
- `preset` / `profile`: kies 'n vleuel, of installeer direk 'n afgeleide `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: koppel 'n enkele logiese kern, 'n groepe kere of die naaste NUMA-knope.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tydrot-tik en ringgeometrie.
- `build`: skep 'n `Runtime`; kersaangevraagde poling of registrasie val terug, en `profile` verslaan dit soos gefaktuur.

`Runtime` verskaf:

- `block_on`: dryf 'n future in die huidige draad; installeer 'n aktiewe drywerkonteks tydens die inngang.
- `spawn` / `spawn_in`: plaas `!Send`-take in hierdie kern se skeduleringsgroep en gee 'n `JoinHandle` terug wat gewag kan word; die skeduleringsgroep en deel-afstemmingsitems word uit `hio::rt::tuning` verkry.
- `spawn_blocking`: oorhandig blokkerende sluitings aan die lokale kern se lui-aangelaaide werkdraadpool.
- `set_group_share` / `group_share`: pas die billike aandeel van die skeduleringsgroep aan.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lees die lokale kern se drywer, vermoëns, vleuel en waakop-handvatsels.
- `current_driver` / `try_current_driver`: herwin die huidige kern se drywer binne-in die runtime.

### Seine en Ctrl+C

`hio::signal` bied seinstroming, eenmalige wagting, oplaai- en afsluitgrendels, asook die implisiete binding van die huidige tydraamwerk se Ctrl+C-insetpunt. `ShutdownFlag` teken Ctrl+C (`watch_ctrl_c_shutdown` sluit ook Unix se `SIGTERM` in) op in 'n grendel wat tussen kerne gedeel kan word; 'n raamkussel wat nie kan wag nie, hoef slegs tussen elke raam `hit` te pols.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // 'n Oproep buite die tydraamwerk gee 'n fout terug en word nie langer na false opgevou nie.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Herstel die terminaal, druk die opsomming en sluit dan af.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: skep die grendel, pols, lees die seintipe, stel handmatig en stel terug.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: luister onderskeidelik na Ctrl+C en afsluitseine op die huidige tydraamwerk, teken die aflewering in die bestaande grendel en gee die agterkant se `SignalWatch` terug; 'n oproep buite die tydraamwerk gee 'n fout terug.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: voer by die eerste aflewering 'n terugroepfunksie een keer uit; die taak behoort steeds aan die huidige tydraamwerk.

Wanneer `SignalWatch` weggegooi word, word slegs die handvat ontkoppel; die luistertaak bly saam met die tydraamwerk bestaan. Om dit te kanselleer, roep sy `abort` aan.

### Vaste buffers

`hio::fs` stel die lees/skryf van geregistreerde buffers bloot wat die backend reeds geïmplementeer het; die oproeper hoef nie `io_uring`-tipes te benoem nie:

- `fixed_buf`: of die huidige drywer vaste geregistreerde buffers het; `epoll`, `kqueue` en IOCP gee `false` terug, en bare metal bied nie hierdie stel fasades nie.
- `register_buf_li` / `unregister_buf_li`: registreer 'n aaneenlopende stuk geheue as 'n vaste buffer; tydens registrasie mag hierdie geheue nie vrygestel of hertoegewys word nie.

Na registrasie sal gewone `read_at` / `write_at` outomaties na `READ_FIXED` / `WRITE_FIXED` oorskakel wanneer die buffer in sy geheel in een van die geregistreerde slots val; buffers wat buite val, volg steeds die gewone pad. Vaste oordragte dra steeds buffer-eienaarskap; wanneer 'n future gekanselleer word, behou die drywer die buffer tot voltooiing, daarom is daar nie 'n bykomende rou-aanwyser-koppelvlak nodig nie. Die algemeenste oorsaak van registrasiefaling is die kern se locked-memory-limiet; in hierdie geval is `fixed_buf` steeds `true`, en die oproeper moet volgens die terugkeerwaarde van `register_buf_li` besluit of om met registrasie voort te gaan. `unregister_buf_li` is `unsafe`: daar moet gewag word totdat alle vaste oordragte voltooi is voordat dit gederegistreer kan word.

### Meerkern en makro-ingang

`run_each` bou vir elke kern 'n gekoppelde `Runtime` op, loop simmetries op dieselfde sluiting, en versamel die resultate uiteindelik in kernvolgorde.

```rust
use hio_trait::Placement;

// 4 kere keer elkeen hul eie indeks terug.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` en `#[hio::test]` word deur [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) onder die `macro`-eigenskap hergeëksport. Standaard `mode = "master"`; by `mode = "each"` loop elke kern sy eie kopie en die waarde van kern 0 word teruggestuur.

```rust
use std::io;

// Stel by kompiltieding 'n enkeltkern-ingang op.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-bedienaar

Nadat die `srv`-kenmerk geaktiveer is, bind `hio::srv` `hio_srv` aan die huidige platformaandrywer en bied `Server::bind` en `with_ctrl_c` wat implisiet die huidige tydraamwerk ophaal:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Die luisteradres word aan die tydraamwerk se kern gebind; die Ctrl+C-grendel word terselfdertyd geïnstalleer.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: bind aan die huidige tydraamwerk se kern, 'n eksplisiete netwerkkern of 'n reeds geluisterde sokkel.
- `with_ctrl_c`: installeer 'n Ctrl+C / `SIGTERM`-waarneming wat slegs een keer deur `serve` geaktiveer word; gelykstaande aan die deurgawe van `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: haal die `hio_srv::Server` met eksplisiete aandrywerparameters terug.
- `with_tls` en `serve_h3` word onderskeidelik deur die `srv-tls`- en `srv-h3`-kenmerke ingevoer.

### Hardeware-vleuel

`ProfilePreset` het `Balanced`, `Latency`, `Throughput` en `LowMemory`. `Runtime::profile` keer die ringdiepte, `poll_mode`, `napi`, `page_byte` ens. terug wat die drywer werklik aanvaar; versoeke wat deur die kern afgekeer word verskyn as terugvalwaardes, nie as gefaktuurderde versoeke nie.

### Moduleherpoort

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` en `hio::tty` maak die ooreenstemende crate-tipes volgens hul kenmerke beskikbaar. `hio::rt` verskaf `Runtime`, `CoreCtx`, `run_each` en statiese platformaliasse (insluitend `PlatWake`); sy `tuning`-submodule maak skeduleringsgroepe, preëmptie en kernstatusafstemming beskikbaar; `hio::r#trait` verskaf agterkantkontrakte soos `DriverCfg`, `PollMode` en `SetupTier`. `hio::time` verskaf `sleep`, `timeout`, `interval`, `TimerSlot` en muurkloklesings; `hio::slab` voeg heruitvoeringe van invasiewe gekoppelde lyste, `WakerSlot`, `WeakHookList` en uitgestelde rye by; `hio::buf` voeg heruitvoeringe van `ManagedBuf` en poelkopieprimitiewe by; `hio::sync` bevat die `watch`-omroepkanaal; `hio::topo` verskaf topologiedeteksie, 'n lys van beskikbare kernes en kernbinding. `hio::tcp` bied ook `listen`, `listen_reused`, `connect` en `connect_host`; `hio::idle` bied onder die `idle`-kenmerk `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` en `idle_set_on`; `hio::dns` heruitvoer onder die `tcp`-kenmerk `connect_happy` en `connect_happy_with`; `hio::tls` heruitvoer `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` en `ktls_compiled`; `hio::cert` versamel en heruitvoer onder die `cert`-kenmerk `hio_cert` en `hio_cert_trait`; `hio::signal` bied ook `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` en `watch_ctrl_c*`. Toedraadkontekstoorgangers en na-opwek-haakjies word almal uit die crate-wortel verkry: `current_driver`, `current_net_core`, `current_resolver` (en sy `try_`-vorms) asook `register_wake_hook` / `unregister_wake_hook`.

## Eenskaphekkering

| Eienskap   | Gegemeente aktief               | Nuwe vermoëns                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standaard       | `macro`, `epoll`, `uring`       | `Runtime`, platformaliasse, makro-insetpunte en die standaardgebeurtenislus            |
| `macro`    | Geen                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Geen                              | `hio::sync` enkelkern-sinkronisasie-primitiewe                             |
| `mesh`     | Geen                              | `hio::mesh` kruiskern-skeduling                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende en asinkrone kanale                           |
| `net`      | Agterblad `net`                      | `hio::net` sokkelbasis                                |
| `tcp`      | `net`                           | `hio::tcp` TCP-strome en luister                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` se hoëdigtheid-leëstaande TCP-groepsluistering (geen normale warmpadkoste nie) |
| `udp`      | `net`                           | `hio::udp` datagramme en batch-vystuur/ontvang                          |
| `uds`      | `net`                           | `hio::uds` Unix-domein-sokkels                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` ontleder                                    |
| `fs`       | Agterblad `fs`                       | `hio::fs` asinkrone lêers                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` se gebruikersruimte-TLS-strome                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` se enkelskern-dinamiese sertifikaatkas en laaikontrak               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Opsionele kern-TLS-ontlasting ná die handskaking                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-kliënt                               |
| `req-json` | `req`                           | JSON versoe-liggaam                                    |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP-bedienaar                              |
| `srv-mw`   | `srv`                          | `hio::srv` se algemene HTTP-middelware                          |
| `srv-tls`  | `srv`、`tls`                   | Bediener-TLS-handdruk                                      |
| `srv-h2`   | `srv`                           | HTTP/2-bediener                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3-bediener                                        |
| `srv-cert` | `srv-tls`, `cert`              | 'n TLS-bediener wat sertifikate dinamies volgens SNI ontleed                      |
| `signal`   | `hio_signal`, agterkant `signal`     | `hio::signal` signaalstroom                                 |
| `shm`      | `hio_queue`                     | `hio::shm`-gedeelde geheue                                  |
| `watch`    | Agterblad `watch`                    | `hio::watch` gids- en koppel-luister                          |
| `proc`     | Agterblad `proc`                     | `hio::proc` subprosesse                                   |
| `tty`      | Agterblad `tty`                      | `hio::tty` terminaal-inligting                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext`-gerieflike funksies vir lêerstelseluitbreiding                    |
| `bare`     | `hio_bare`                      | Blote masjien-agterblad                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Sluit `srv-h2`/`srv-h3`/`srv-cert` in, maar nie `mock` en `bare` nie |

Op `target_os = "none"` kan die `bare`-, `net`-, `fs`-, `watch`-, `proc`-, `tty`- en `shm`-snitte gekompileer word; die gasheerspesifieke `Runtime` sowel as gasheerlaag-elemente soos `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` ens. is nie beskikbaar nie, en kan nie gekompileer word nie nadat dit geaktiveer is (`unresolved import` of ontbrekende `std`).
