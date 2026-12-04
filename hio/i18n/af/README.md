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

### Hardeware-vleuel

`ProfilePreset` het `Balanced`, `Latency`, `Throughput` en `LowMemory`. `Runtime::profile` keer die ringdiepte, `poll_mode`, `napi`, `page_byte` ens. terug wat die drywer werklik aanvaar; versoeke wat deur die kern afgekeer word verskyn as terugvalwaardes, nie as gefaktuurderde versoeke nie.

### Moduleherpoort

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` en `hio::tty` stel die ooreenstemkende crate-tipes bloot volgens funksies. `hio::rt` bied `Runtime`, `CoreCtx`, `run_each` en statiese platformalias's; sy `tuning`-submodule stel afstemming van skeduleringsgroepe, voorregvermoë en kernstatus bloot; `hio::r#trait` bied agterkantkontrakte soos `DriverCfg`, `PollMode` en `SetupTier`. `hio::time` bied `sleep`, `timeout` en `interval`; `hio::topo` bied topologiesondagting, 'n lys van beskikbare kerns en kerkoppeling. `hio::tcp` bied addisioneel `listen`, `listen_reused`, `connect` en `connect_host`; `hio::idle` bied onder die `idle-poll`-funksie `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` en `idle_set_on`; `hio::dns` her-eksporteer onder die `tcp`-funksie `connect_happy` en `connect_happy_with`; `hio::tls` her-eksporteer `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` en `ktls_compiled`.

## Eenskaphekkering

| Eienskap   | Gegemeente aktief               | Nuwe vermoëns                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standaard  | `macro`                         | `Runtime`, platformalias en makro-ingang            |
| `macro`    | Geen                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Geen                              | `hio::sync` enkelkern-sinkronisasie-primitiewe                             |
| `mesh`     | Geen                              | `hio::mesh` kruiskern-skeduling                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkerende en asinkrone kanale                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Agterblad `net`                      | `hio::net` sokkelbasis                                |
| `tcp`      | `net`                           | `hio::tcp` TCP-strome en luister                              |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` hoëdigtheid-vrye TCP-batch-luister (nul normale hot-pad-oorhead) |
| `udp`      | `net`                           | `hio::udp` datagramme en batch-vystuur/ontvang                          |
| `uds`      | `net`                           | `hio::uds` Unix-domein-sokkels                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` ontleder                                    |
| `fs`       | Agterblad `fs`                       | `hio::fs` asinkrone lêers                                   |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS-stroom                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP-kliënt                               |
| `req-json` | `req`                           | JSON versoe-liggaam                                    |
| `signal`   | `hio_signal`, agterkant `signal`     | `hio::signal` signaalstroom                                 |
| `shm`      | `chan`                          | `hio::shm` gedeelde geheue                                  |
| `watch`    | Agterblad `watch`                    | `hio::watch` gids- en koppel-luister                          |
| `proc`     | Agterblad `proc`                     | `hio::proc` subprosesse                                   |
| `tty`      | Agterblad `tty`                      | `hio::tty` terminaal-inligting                                  |
| `ext`      | `fs`, `net`-uitbreidings       | Uitgebreide lêer- en sokkelopsies                    |
| `pass`     | `uds`                           | Unix-domein deskriptoor-oordrag                      |
| `bare`     | `hio_bare`                      | Blote masjien-agterblad                                             |
| `full`     | Alles                           | Volledige opbou                                      |

`target_os = "none"` laat slegs die `bare`, `net`, `fs` en `watch` snitstukke toe: gasheer-spesifieke `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` en `mock` is op naakware onbeskikbaar; aktivering gee 'n duidelike diagnose via `compile_error!`.
