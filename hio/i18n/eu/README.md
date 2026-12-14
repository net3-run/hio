# hio

Nukleo bakoitzeko harizpi bakarreko runtime asinkronoaren fatxada. Aplikazioaren mendekotasun bakarra crate hau da; plataformako backend-a konpilazio-denboran hautatzen da statikoki: Linuxen io_uring edo epoll; macOSen kqueue; Windowsen IOCP; metal biluzian, txartelak emandako completion ring-a.

Paketearen izena eta liburutegiaren izena `hio` dira. Planifikatzaile-taldeak, kanal moten etiketak eta kTLS bihurketak bezalako kableatze-sinboloak `#[doc(hidden)]` gisa markatzen dira; `DriverCfg`, `PollMode` eta antzeko backend-kontratuak `hio::r#trait`-ek erakusten ditu orain, eta azalera publikoa honako moduluek zehazten dute.

Geruzak behar denean gaitzen dira: sareak (TCP/UDP/UDS), fitxategiak, DNS, TLS, HTTP bezeroa, seinaleak, tenporizadoreak, nukleo arteko planifikazioa eta kanalak. Ez dago lan-lapurketa globalik, ezta nukleo arteko egoera partekaturik ere; nukleo bakoitzak bere gidaria, buffer-poola eta zeregin-ilara ditu, eta nukleoek mezu eta esnatzeen bidez soilik lankidetzatzen dute.

## Ezaugarri nagusiak

- Menpekatasun bakarra: aplikazioak `use hio::...` bakarrik idazten du; atzealdea eta arlo-paketeak ezaugarrien bidez modu estatikoan antolatzen dira, eta plataforma-aukera ez da deitu bakoitzean egiten.
- Nukleo bakoitzeko esklusibitatea: `Runtime` batek nukleo bat gidatzen du; zereginek ez dute `Send` behar; gidaria, buffer-poola eta ilarak ez dira harien artean lekuz aldatzen.
- Plataforma-alias estatikoak: `PlatPlatform`, `PlatDriver` eta `PlatTopo` konpilazio-denboran lotzen zaizkio helburuko sistemari, eta negozio-kodeak horien arabera monomorfizatzen dira; `PlatWake` `local_wake`-k itzultzen duen esnatzeko heldulekua da.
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
- `spawn` / `spawn_in`: `!Send` zereginak nukleo honetako planifikatzaile-taldean sartzen ditu eta itxaron daitekeen `JoinHandle` bat itzultzen du; planifikatzaile-taldea eta kuota-doikuntzako piezak `hio::rt::tuning`-etik hartzen dira.
- `spawn_blocking`: blokeatzen duten itxiturak nukleo honetako modu alferrean abiarazten den langile-harietako poolari pasatzen dizkio.
- `set_group_share` / `group_share`: planifikazio-taldearen kuota justua doitzen du.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: nukleo honetako gidaria, gaitasunak, profila eta esnatze-heldulekua irakurtzen dituzte.
- `current_driver` / `try_current_driver`: exekuzio-ingurunearen barnean uneko nukleoaren gidaria berreskuratzen dute.

### Seinaleak eta Ctrl+C

`hio::signal`-ek seinale-fluxuak, behin-behineko itxaronak, gainkarga- eta itxiera-izpiak eskaintzen ditu, baita uneko exekuzio-eremura inplizikoki lotutako Ctrl+C sarrera-puntua ere. `ShutdownFlag`-ek Ctrl+C (`watch_ctrl_c_shutdown`-ek Unix-eko `SIGTERM` ere barne hartzen du) nukleo artean partekatzeko izpi batean erregistratzen du; itxaron ezin duten marko-zikloek markoen artean `hit` behin eta berriz egiaztatu besterik ez dute egin behar.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Exekuzio-eremotik kanpo deitzeak errorea itzultzen du; ez da orain false bihurtzen.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Terminala leheneratu, laburpena inprimatu eta irten.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: izpia sortzeko, behin eta berriz egiaztatzeko, seinale-mota irakurtzeko, eskuz ezartzeko eta berrezartzeko.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: uneko exekuzio-eremuan, hurrenez hurren, Ctrl+C eta itxiera-seinaleak entzuten dituzte; entregak dagoeneko existitzen den izpi batean erregistratzen dituzte, eta atzeko `SignalWatch` bat itzultzen dute; exekuzio-eremotik kanpo deitzeak errorea itzultzen du.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: lehenengo entrega gertatzean behin deitzen dute itzulera-funtzioa; zereginak uneko exekuzio-eremuan geratzen da.

`SignalWatch` baztertzen denean heldulekua baino ez da askatzen; zain-zeregina exekuzio-eremuarekin batera bizirik jarraitzen du; ezeztatu behar bada, bere `abort` deitu behar da.

### Buffer finkoak

`hio::fs`-ek backend-ak dagoeneko inplementatutako buffer erregistratuen irakurketa/idazketa eskaintzen ditu; dei egileak ez du `io_uring` mota izendatu behar:

- `fixed_buf`: uneko driver-ak buffer erregistratuak finkatzen ote dituen; `epoll`, `kqueue` eta IOCP-ek `false` itzultzen dute, metal biluziak ez du fatxada-multzo hau eskaintzen.
- `register_buf_li` / `unregister_buf_li`: memoria jarraitu zati bat buffer finko gisa erregistratzen du / deserregistratzen du; erregistratuta dagoen bitartean, memoria-zati hori ezin da askatu edo berriz esleitu.

Erregistratu ondoren, ohiko `read_at` / `write_at`-ek automatikoki `READ_FIXED` / `WRITE_FIXED` erabiliko dituzte bufferra osorik erregistratutako zirrikituren batean kokatzen denean; kanpoan geratzen den bufferrak ohiko bidea jarraituko du. Transferentzia finkoek oraindik bufferraren jabetza daramate; future-a bertan behera uzten bada, driver-ak bufferra amaitu arte gordetzen du, eta beraz ez da erakusle biluzien interfaze gehigarririk behar. Erregistroak huts egiteko arrazoi ohikoa kernelaren locked-memory muga da; orduan `fixed_buf` oraindik `true` da, eta dei egileak `register_buf_li`-ren itzulera-balioaren arabera erabaki behar du erregistratzen jarraitu behar duen ala ez. `unregister_buf_li` `unsafe` da: deserregistratzeko, transferentzia finko guztiak amaitu arte itxaron behar da.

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

### HTTP zerbitzaria

`srv` ezaugarria aktibatuz gero, `hio::srv`-k `hio_srv` uneko plataforma-eragailura finkatzen du, eta uneko exekuzio-eremua inplizikoki hartzen duten `Server::bind` eta `with_ctrl_c` eskaintzen ditu:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Entzute-helbidea exekuzio-eremuaren nukleoan lotzen da, eta Ctrl+C izpia ere instalatzen da.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: uneko exekuzio-eremuaren nukleoan, ageriko sare-nukleo batean edo dagoeneko entzuten ari den sokete batean lotzeko.
- `with_ctrl_c`: `serve`-k behin bakarrik aktibatutako Ctrl+C / `SIGTERM` zainketa instalatzen du; `ShutdownFlag::new()` pasatzearen baliokidea da.
- `as_inner` / `into_inner`: eragailu-argumentuak agerian dituen `hio_srv::Server` bat berreskuratzeko.
- `with_tls` eta `serve_h3` `srv-tls` eta `srv-h3` ezaugarrietatik, hurrenez hurren, sartzen dira.

### Hardware-profila

`ProfilePreset`-ek `Balanced`, `Latency`, `Throughput` eta `LowMemory` ditu. `Runtime::profile`-k gidariak benetan onartutako eraztun-sakonera, `poll_mode`, `napi`, `page_byte` eta antzekoak itzultzen ditu; kernelak ukatutako eskaerak fallback-balio gisa agertzen dira, eta eskatutako balioa ez da egiatzat aurkezten.

### Moduluen berriz esportazioa

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` eta `hio::tty` moduluak ezaugarrien arabera dagokien crate-aren motak eskaintzen dituzte. `hio::rt`-k `Runtime`, `CoreCtx`, `run_each` eta plataformaren aliase statikoak (barne `PlatWake`) eskaintzen ditu; haren `tuning` azpimoduluak programazio-taldeen, aurrerapenak eta nukleo-egoeren doikuntza eskaintzen ditu. `hio::r#trait`-k `DriverCfg`, `PollMode` eta `SetupTier` bezalako atzeko kontratuak eskaintzen ditu. `hio::time`-k `sleep`, `timeout`, `interval`, `TimerSlot` eta kanpoko orduaren irakurketa eskaintzen ditu. `hio::slab`-ek osagarriki berr-esportatzen ditu zerrenda lotu intrusiboak, `WakerSlot`, `WeakHookList` eta atzeratutako ilarak. `hio::buf`-ek osagarriki berr-esportatzen ditu `ManagedBuf` eta pool-ean kopiatzeko primitiboak. `hio::sync`-ek `watch` irrati-kanala barne hartzen du. `hio::topo`-k topologia-deteizioa, erabilgarri dauden nukleo-zerrenda eta nukleoi lotzea eskaintzen ditu. `hio::tcp`-k gainera `listen`, `listen_reused`, `connect` eta `connect_host` eskaintzen ditu. `hio::idle`-k, `idle` ezaugarriaren pean, `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` eta `idle_set_on` eskaintzen ditu. `hio::dns`-k, `tcp` ezaugarriaren pean, `connect_happy` eta `connect_happy_with` berr-esportatzen ditu. `hio::tls`-k `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` eta `ktls_compiled` berr-esportatzen ditu. `hio::cert`-k, `cert` ezaugarriaren pean, `hio_cert` eta `hio_cert_trait` elkartu eta berr-esportatzen ditu. `hio::signal`-k gainera `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` eta `watch_ctrl_c*` eskaintzen ditu. Hariaren testuinguru-irabazleak eta esnatze-ondorengo atxikitakoak crate-aren goitik eskuratzen dira: `current_driver`, `current_net_core`, `current_resolver` (eta haren `try_` bertsioak), baita `register_wake_hook` / `unregister_wake_hook` ere.

## Ezaugarrien gaitzea

| Ezaugarria | Elkarrekin gaitzen duena | Gehitutako gaitasuna |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Lehenetsia | `macro`, `epoll`, `uring` | `Runtime`, plataforma-aliaseak, makro-sarrerak eta lehenetsitako gertaera-zikloa |
| `macro`    | ez                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ez                              | `hio::sync` nukleu bakarreko sinkronizazio-primariak  |
| `mesh`     | ez                              | `hio::mesh` nukleuen arteko eskedulatzea             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokeatzaile eta asinkrono kanalak       |
| `net`      | atzealdea `net`                 | `hio::net` socketen oinarria                         |
| `tcp`      | `net`                           | `hio::tcp` TCP fluidoak eta entzuneak               |
| `idle` | `tcp`, `hio_tcp/idle` | `hio::idle`-ren hutsik dauden TCP konekzioetarako entzuste anitzeko modu trinkoa (bide bero arruntean kosturik gabe) |
| `udp`      | `net`                           | `hio::udp` datapaketeak eta masa bidatzea/jasotzea  |
| `uds`      | `net`                           | `hio::uds` Unix domeinuaren socketak                 |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` analisatzailea                            |
| `fs`       | atzealdea `fs`                  | `hio::fs` fitxategi asinkronoak                     |
| `tls` | `hio_tls`, `hio_req?/tls` | `hio::tls`-ren erabiltzaile-mailako TLS fluxuak |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert`-ren nukleo bakarreko ziurtagiri-dinamikoen cachea eta kargatzeko kontratua               |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Eskualdaketaren ondoko aukerako TLS nukleo-deskarga |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP bezeroa                               |
| `req-json` | `req` | JSON eskaera-gorputza |
| `srv` | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP zerbitzaria |
| `srv-mw` | `srv` | `hio::srv`-ren HTTP bitartekari orokorra |
| `srv-tls`  | `srv`、`tls`                   | Zerbitzariaren TLS eskukada                                      |
| `srv-h2`   | `srv`                           | HTTP/2 zerbitzaria                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 zerbitzaria                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNIren arabera ziurtagiriak dinamikoki deskodetzen dituen TLS zerbitzaria                      |
| `signal`   | `hio_signal`, atzealdeko `signal`     | `hio::signal` seinalamendu-fluxua                                 |
| `shm`      | `hio_queue`                     | `hio::shm` memoria partekatua                                  |
| `watch`    | atzealdea `watch`               | `hio::watch` direktorioen eta muntatzeen monitorizazioa |
| `proc`     | atzealdea `proc`                | `hio::proc` prozesu umeak                             |
| `tty`      | atzealdea `tty`                 | `hio::tty` terminalaren informazioa                    |
| `ext`      | `hio_fs`                       | `hio_fs::ext` fitxategi-sistemaren hedapeneko funtzio erosoa                    |
| `bare`     | `hio_bare`                      | naked-metal atzealdea                                  |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` barne hartzen ditu; `mock` eta `bare` ez ditu barne hartzen |

`target_os = "none"` -ean konpilatu daitezke `bare`, `net`, `fs`, `watch`, `proc`, `tty` eta `shm` slice-ak; ostalariaren espezifikoko `Runtime`-a, baita `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` bezalako ostalari-geruzakoak ere ez dira erabilgarri, eta aktibatuz gero ezin dira konpilatu (`unresolved import` edo `std` falta dela).
