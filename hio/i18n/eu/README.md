# hio

Hari bat nukleo bakoitzeko duen exekuzio-ingurune asinkronoaren fatxada. Aplikazioak crate bakarra du mendekotasun gisa; plataformaren backend-a konpilazio-unean hautatzen da modu estatikoan: Linux-en io_uring edo epoll, macOS-en kqueue, Windows-en IOCP, eta bare-metal-en plakak ematen duen osaketa-eraztuna.

Geruzak behar denean gaitzen dira: sareak (TCP/UDP/UDS), fitxategiak, DNS, TLS, HTTP bezeroa, seinaleak, tenporizadoreak, nukleo arteko planifikazioa eta kanalak. Ez dago lan-lapurketa globalik, ezta nukleo arteko egoera partekaturik ere; nukleo bakoitzak bere gidaria, buffer-poola eta zeregin-ilara ditu, eta nukleoek mezu eta esnatzeen bidez soilik lankidetzatzen dute.

## Ezaugarri nagusiak

- Menpekatasun bakarra: aplikazioak `use hio::...` bakarrik idazten du; atzealdea eta arlo-paketeak ezaugarrien bidez modu estatikoan antolatzen dira, eta plataforma-aukera ez da deitu bakoitzean egiten.
- Nukleo bakoitzeko esklusibitatea: `Runtime` batek nukleo bat gidatzen du; zereginek ez dute `Send` behar; gidaria, buffer-poola eta ilarak ez dira harien artean lekuz aldatzen.
- Plataforma-alias estatikoak: `PlatPlatform`, `PlatDriver`, `PlatTopo` eta `PlatWake` xede-sistemari lotzen zaizkio konpilazio-unean; negozio-kodeak horien arabera monomorfizatzen dira.
- Hardware-profila: `RuntimeBuilder`-ek aurrezarpen eta hardware-probaketaren arabera deduzitzen ditu eraztunaren sakonera, itxarote-modua eta blokeo-poolaren muga; `Runtime::profile`-k benetan indarrean dauden balioak ematen ditu.
- Bikoitz-moduko sarrera-puntua: `Runtime::block_on` eskuz abiarazten da; `#[hio::main]` eta `#[hio::test]` konpilazio unean nukleu bakarreko edo multinukleo simetrikoen sarrera-puntua antolatzen dute.
- Ezaugarri ortogonalak: sareak, fitxategiak, DNS, TLS, HTTP, seinaleak, kanalak eta nukleo arteko mesh-a; horietako bakoitza modu independentean gaitzen da, eta gaituta ez dauden geruzak ez dira mendekotasun-grafikora sartzen.
- Bare-metal fatxada: `target_os = "none"` kasuan, `#![no_std]` + `alloc`-ekin konpilatzen da; domeinu-motak mantentzen dira, eta ostalariaren berariazko `Runtime` kentzen da.

## Erabilera eta interfazea

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Nukleo bakarreko exekuzio-ingurunea eraiki; gertaeren begizta uneko hariari lotuta.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Zereginek ez dute `Send` behar; Rc eta RefCell bezalako hari bakarreko egoerak har ditzakete.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Nukleo bakarreko exekuzio-ingurunea

`Runtime::new`-ek konfigurazio lehenetsiarekin eraikitzen du; backend-a, profila edo nukleoari lotzea zehaztu behar denean, `RuntimeBuilder` erabiltzen da.

- `RuntimeBuilder::new`: lehenespenez `Backend::Auto`, `ProfilePreset::Balanced`; ez du nukleorik lotzen.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` eta `Iocp`; uneko plataformak onartzen ez duen begizta zehazten bada, `build`-ek `Unsupported` itzultzen du.
- `preset` / `profile`: profila hautatzen du, edo zuzenean deduzitutako `HardwareProfile` instalatzen du.
- `pin_cpu` / `pin_li` / `numa_local`: nukleo logiko bakarra, nukleo multzo bat edo hurbileneko NUMA nodoa lotzeko.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: denbora-gurpilaren tick-a eta eraztunaren geometria.
- `build`: `Runtime` sortzen du; kernelak ukatutako polling edo erregistroek atzera egiten dute, eta `profile`-k hori egiaz jakinarazten du.

`Runtime`-ek hauek eskaintzen ditu:

- `block_on`: future bat uneko harian gidatzen du, eta sartzean gidari aktiboaren testuingurua instalatzen du.
- `spawn` / `spawn_in`: `!Send` zereginak nukleo honetako planifikazio-taldean kokatzen ditu, eta itxaron daitekeen `JoinHandle` bat itzultzen du.
- `spawn_blocking`: blokeatzen duten itxiturak nukleo honetako modu alferrean abiarazten den langile-harietako poolari pasatzen dizkio.
- `set_group_share` / `group_share`: planifikazio-taldearen kuota justua doitzen du.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: nukleo honetako gidaria, gaitasunak, profila eta esnatze-heldulekua irakurtzen dituzte.
- `current_driver` / `try_current_driver`: exekuzio-ingurunearen barnean uneko nukleoaren gidaria berreskuratzen dute.

### Nukleo anitzak eta makro-sarrerak

`run_each`-ek nukleo bakoitzeko `Runtime` lotu bat sortzen du, itxitura bera modu simetrikoan exekutatzen du nukleo guztietan, eta azkenean emaitzak nukleo-ordenean biltzen ditu.

```rust
use hio_trait::Placement;

// 4 nukleoek bakoitzak bere indizea itzultzen dute.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` eta `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md)-k `macro` ezaugarriaren pean berretasaten dira. Lehenetsitako balioa `mode = "master"` da; `mode = "each"` denean nukleu bakoitzak bere kopia bat exekutatzen du, eta 0. nukleuaren balioa itzultzen da.

```rust
use std::io;

// Konpilazio-unean nukleo bakarreko sarrera muntatzea.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware-profila

`ProfilePreset`-ek `Balanced`, `Latency`, `Throughput` eta `LowMemory` ditu. `Runtime::profile`-k gidariak benetan onartutako eraztun-sakonera, `poll_mode`, `napi`, `page_byte` eta antzekoak itzultzen ditu; kernelak ukatutako eskaerak fallback-balio gisa agertzen dira, eta eskatutako balioa ez da egiatzat aurkezten.

### Moduluen berriz esportazioa

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` eta `hio::tty` ezaugarri bakoitzak dagokion crate-aren motak erakusten ditu. `hio::time`-k `sleep`, `timeout` eta `interval` eskaintzen ditu; `hio::topo`-k topologia-detekzioa, erabilgai dauden nukleuen zerrenda eta nukleu-lotura eskaintzen ditu.

## Ezaugarrien gaitzea

| Ezaugarria | Elkarrekin gaitzen duena | Gehitutako gaitasuna |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Lehenetsia | `macro` | `Runtime`, plataforma-aliasak eta makro-sarrerak |
| `macro`    | ez                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ez                              | `hio::sync` nukleu bakarreko sinkronizazio-primariak  |
| `mesh`     | ez                              | `hio::mesh` nukleuen arteko eskedulatzea             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokeatzaile eta asinkrono kanalak       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | atzealdea `net`                 | `hio::net` socketen oinarria                         |
| `tcp`      | `net`                           | `hio::tcp` TCP fluidoak eta entzuneak               |
| `udp`      | `net`                           | `hio::udp` datapaketeak eta masa bidatzea/jasotzea  |
| `uds`      | `net`                           | `hio::uds` Unix domeinuaren socketak                 |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analisatzailea                            |
| `fs`       | atzealdea `fs`                  | `hio::fs` fitxategi asinkronoak                     |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS fluidoak                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP bezeroa                               |
| `req-json` | `req` | JSON eskaera-gorputza |
| `signal`   | `hio_signal`                    | `hio::signal` senhal-fluxuak                         |
| `shm`      | `chan`                          | `hio::shm` memoria partekatua                         |
| `watch`    | atzealdea `watch`               | `hio::watch` direktorioen eta muntatzeen monitorizazioa |
| `proc`     | atzealdea `proc`                | `hio::proc` prozesu umeak                             |
| `tty`      | atzealdea `tty`                 | `hio::tty` terminalaren informazioa                    |
| `ext` | `fs`, `net` hedapenak | fitxategi eta socket aukeren hedapenak |
| `pass` | `uds` | Unix domeinuko deskriptoreen pasatzea |
| `bare`     | `hio_bare`                      | naked-metal atzealdea                                  |
| `full` | Guztiak | Muntaketa osoa |

`target_os = "none"`-ek `bare`, `net`, `fs` eta `watch` zatiak baino ez ditu onartzen: ostalariaren berariazko `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` eta `mock` ez daude erabilgarri bare-metal-en; gaitzean, `compile_error!`-k diagnostiko argia ematen du.
