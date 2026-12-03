# hio_bare

Paşverê bare-metal û unikernelê ji hio. Ew bi `BarePlatHook`-ek ku ji hêla koda serevî ve hatiye peydakirin, cîhê bangên sistema perwerdaran digire: saeta monoton, çavkirina kurt bi `sevl`/`wfe`, xewê dirêj bi `wfi` û bîra di navbera çekan de, û du xelekên temamkirinê ji bo amûrên blokî û kartên torê. Navnîşandina qatan, lêkolîna girêdanan, bîra hevpar, cudakirina kar, konsole û sînyalan — ev karîbûnên erê bi kûkên erê yên vekirî ve têne girêdan, pêdivî nîne ku hemû amûr di nav yek navberê de werin danîn.

Dîvrîv tenê ser `core` û `alloc` girêdayî ne, li ser `target_os = "none"`-ê rasterast tên kompîlkirin. Bişrandin hêj ji hêla xulaka veqetandinê ve tê destnîşankirin: dema xebitandinê ji komika bişrandinê nûvekirinan digire û amûrê program dike, piştî temamkirina amûrê `BareDoneItem`-ê li goga temamkirina qûçikê ve dixe qalib, qûçik tenê tevgerên aliyê qutbûnê yên bê-veqetandin û bê-girtina blokeyê dike. Qûçikên qadeyî li ser kola xwediyê bi awayekî heman-dem tên mebestkirin, dikarin kurt caran kilîda asta-plakê bigirin, lê nabe xwe bixweperê an xew bike.

## Taybetmendiya bingehîn

- Du goga bişrandinê û du goga temamkirinê: daxwazên blokî û torê bi awayekî veqetandî rêz diherikin, koda asta-plakê li gorî komikan nûvekirinan digire, aliyê qutbûnê bi serekeya qalibê temamkirinê ve dixe qalib.
- Mezinbûna tabloya qaliban li gorî hewce: dîvrîv dema destpêkirinê qalibê nayê xêrî kirin, kapasîte li gorî nivîsa yekem bi rûpelan ve mezin dibe heta sînorê `sq_cap`, adresa qalibê di tevahiya jiyanîya nûvekirinê de aram dimîne.
- Dîjîtalê ji dubare bikaranînê: dema qalibê tê berdan, dîjîtal zêde dibe; piştî betal kirina kar, temamkirina derêketî ji ber nedayîna dîjîtalê wekî temamkirina kevn tê hejmartin, qalibê dubare bikaranînê naxe dest.
- Bexêkirina bêxerabeyê: nifşa bexêkirinê û hejmara temamkirinê di nav `AtomicU64`-ek de têne danîn, bi CAS-ek yekcar agahdariyê distîne û nifşê pêşdixe; berî nivînê di navbera krîtîk heman de hevdîtin tê kirin, çavdêriya kurt bi `sevl`/`wfe`, çavdêriya dirêj bi `wfi` û qutkirina navbera navîyan.
- Taybetmendiyên perpendîkul: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` her yek serbixwe ye; bi awayê bingehîn hemû nefaal in, dikarin bi awayekî serbest li ser `aarch64-unknown-none` û `x86_64-unknown-none`-ê bên kompîlkirin.
- Hilkeyên qadî yên vebijarkî: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` bi rêya `BareDriver::set_*_hook` tên girtin; dema hileke nehebe, kapasîteya têkildar `Unsupported` vedigerîne, `cap()` jî wê kapasîteyê dixwimîne.
- Kontrolkirina xwediyê destpêyê: destpêyên guhêrîna nêzîmkirinê û guhêrîna sînyalan nîşana xwedîyê dihewînin, dema ji dîvrîvekî din re tên dayîn `InvalidInput` vedigerîne, nabe ser qalibên bê têkiliyê car bigire.
- Bê girêdayîbûna pirtûkgeha standard: xeletiyên navxweyî yên ajoker `Display`-ê destanî dihunêrin û veguherînin `hio_trait::IoError`, kodên rewşa aslî ya amûrê diparêzin; kûkên erê rasterast `IoResult` vedigerin, navbera vekirî lîsteya xeletiyên navxweyî nêberdide.

## Kontrolkirina taybetmendiyan

| Navê taybetmendiyê | Vekirina girêdayî | Hêza nûzêde |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Valahî bi destpêk | Na | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` û `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Na | `ShmDriver`, `BareShmRegion`, `BareShmHook` û domdarên hevseng |
| `proc` | Na | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` tenê di perçeyên ku tabloya qutikên vegerandî hewce ne tê danîn; `shm` û `proc` bi tevahî bi kancikên qada ve têne barkirin, vê bikişandinê vala dihêlin.

## Rêza pelan

| Pel                     | Navek                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Derxistina modulan û navçeya vekur.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` û `BareNullHook`-ê veguhastbar.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, rêzên têsnif û tabloya qutikan a li ser daxwaza mezinbûn. |
| `src/future.rs`          | Karên mebestkirinê yên çavêşandina temamkirinê: rewş, encamê dirêjahiyê sabît, bufera xwendinê û bufera nivîsînê.                 |
| `src/error.rs`           | Dabeşkirina xeletiyan navxweyî û şifredankirina rewşa temamkirinê.                                         |
| `src/event_queue.rs`     | Komika bûyeran a nêzîmkirinê, dîrok û konsolê hevbeş.                                   |
| `src/op.rs`              | Kodên amûrê nûvekirinê, bitên vebijêrk û bitên nîşana temamkirinê.                                   |
| `src/fs.rs`              | Mebestkirina `FsDriver` û `BareFile`.                                       |
| `src/fs_bulk.rs`         | Mebestkirina `FsBulkDirDriver`: dîroka komî û agahdariya cildê.                           |
| `src/net.rs`             | Mebestkirina `NetDriver`, `BareSock`, `BareUnboundSock` û `BareBufPool`.    |
| `src/watch.rs`           | Mebestkirina `WatchDriver`, `BareDirWatch` û komika bûyerên dîrokê.                  |
| `src/mount.rs`           | Mebestkirina `MountWatchDriver`, `BareMountWatch` û komika bûyerên girtin/vekirina germ.         |
| `src/shm.rs`             | Mebestkirina `ShmDriver` û `BareShmRegion`.                                 |
| `src/proc.rs`            | Mebestkirina `ProcSpawnDriver` û pirskirina rewşa derketinê.                               |
| `src/tty.rs`             | Mebestkirina `TtyDriver`, `BareRawGuard` û komika bûyerên konsolê.                  |
| `src/signal.rs`          | Mebestkirina `SignalDriver`, `BareSignal` û belavkirina nexşeya qutbûnê.                   |
| `tests/bare_sim.rs`      | Simulasyona diyar: têxistina temamkirinê, qutbûna di navbera kolan de, derbasbûna demê û betal kirin.                         |
| `tests/bare_ext_sim.rs`  | Simulasyona qûçikên qadeyî: hejmartina cildan, nêzîmkirin, rûpelên hevbeş, kar, konsol û sînyal.             |

## Bikaranîn û navçeya vekur

Koda asta-plakê berê qûçikê mebest dike, paşê dîvrîvê dide xulaka veqetandinê:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Skeleta qûçikê asta-plakê: her metod aliyê xeta amûrê xwendinê an programkirinê dike.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // xwendina demjimêra asta-plakê
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev aktîf dike
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // nîşana bejîyandinê dîsa kontrol dike, paşê wfi an hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // qutbûna di navbera kolan de aktîf dike
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // temamkirinên blokî yên çavêşandî dixe out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // temamkirinên torê yên çavêşandî dixe out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Xulaka veqetandinê berê nûvekirinên di bufera derbas de belav dike, wan bi amûrê program dike, paşê temamkirinê an bejiyan ji kola din çavêş dike.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Bi item_li[..n] amûra blokî program dike.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` qebûl dike, koda asta-plakê dikare destpêya heman qûçikê ji bo têxistina qutbûnê bigihîne, û xulaka veqetandinê `Rc<BareDriver>` dimêje.

### Dîvrîv

- `new` / `new_on`: li gorî `DriverCfg` dîvrîv û destpêya bejîyandinê çê dike, processor-a lojîkî bi awayê bingehîn sifir e.
- `with_shared_hook`: bi qûçika hevbeş dîvrîvê çê dike, ji bo ku aliyê asta-plakê derbasgaha qutbûnê bigihîne.
- `now_ns`: demjimêra monotona asta-plakê dixwîne, heman demê `Clock`-ê pêk tîne.
- `flush_submit`: nûvekirinên di bufera derbas de dixe komika bişrandinê ya girtî; dema `submit_all` neçeş e her car herî zêde 32 dike.
- `drain_blk_submit_li` / `drain_net_submit_li`: li gorî qebîleya amûrê nûvekirinan digire, hejmara nivîsaşî vedigerîne.
- `submit_wait`: berê bişrandinê dike, paşê du goga temamkirinê vala dike; dema temamkirin tune be li gorî derbasbûna demê dikeve çawêskirina kurt an `wfi`, dema ji qutbûna di navbera kolan de were bejîndin sifir vedigerîne.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: hejmara qutikên li ser de, temamkirinên kevn, qutikên birî pişta vegerandinê, têsnifên dembûyî û têsnifên li hêviya wergirtinê.
- `local_wake`: `BareWake`-ê ya nîşandera vê xulakê vedigerîne.
- `BareQueue` rêzên nûzêdeya amûrên blok û torê cuda dike; `slot_leak_cnt` qutikên ku dema deshonandina driverê hîn veqetandî nînin rapora dike, ji bo testên panelê ve kontrola derbazkirinê.

### Platform û topolojî

- `BarePlatform<H>` `Platform`-ê mebest dike: `probe_topo` yek-kola `BareTopo` vedigerîne, `new_driver` bi `H::default()` qûçikê çê dike; plakên ku hewceya parametreyên dema xebitandinê dibin rasterast `BareDriver::new_on` bi kar tînin.
- `BareTopo::new` (û `Default`) topo ya nîvîyê yekrû ya kêrhatî diazîne, `with_cpu_li` tabloya processorên panelê qebûl dike; `pin_current` nîvîya niha tomar dike, `pin_verify` li hêviya tomarê hevdîtin dike.
- `BareWake` `RemoteWake`-ê mebest dike: `wake` nîşana bejîyandinê zêde dike û qutbûna di navbera kolan de aktîf dike, `wake_from_core` dema kola çavkanî heman kola xwedî be bi `sev` ve dike.

### Pergala pelan

Dema `fs` aktîf be `FsDriver`-ê mebest dike, cureya destpêyê `BareFile` ye, `Cap::direct_io` rast e.

- Vekirin, xwendin, nivîsîn, heman-demî kirin, guhertina dirêjahî, pêş-veqetandin, şîreta xwendinê û girtin hemû ji komika bişrandinê ya blokî derbas dibin, bufer û rişên berî temamkirinê ji hêla kar ve tên destgirtin.
- `file_stat` û `fs_stat` `FileStat`-ê ya ku amûr li bufera encamê ya qalibê ve xistî ye derdixin; bufera encamê 128 bayt sabît e.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` û `fs_sync_dir` tenê rewşê vedigerînin.
- `fs_read_dir` `Unsupported` vedigerîne: qeydên dîrokê navê nûsazî bi dirêjahîya guherbar dihewînin, nûvekirina ABI ya dirêjahîya sabît nabe wan nîşan bide, pla xweya qeyda formatê hewce dike.

### Tor

Dema `net` aktîf be `NetDriver`-ê mebest dike.

- `sock_open` hejmara soksêtan têk dike û nûvekirina kontrolê dixe komika bişrandinê ya torê, bitên vebijêrkan li modula `op`-ê hene; `sock_adopt` destpêya nebendandî dike dibe `BareSock` ya xulakê.
- `buf_pool_new` `BareBufPool`-ê vedigerîne, hejmara perçeyan û baytên her perçeyê tomar dike; dema hejmara perçeyan an baytên her perçeyê sifir be serê xwe xerab dike. `ManagedBuf` `Vec<u8>` e.
- `sock_close` ji goga temamkirina torê derbas dibe, piştî temamkirinê destpêyê vedigere.

### Guhêrîn

Dema `watch` aktîf be `WatchDriver`-ê mebest dike.

- `dir_watch_open` rîş û bitên paşguhkirinê tomar dike, paşguhkirina vala serê xwe xerab dike; pla piştî girtina guherîna dîrokê li xulaka veqetandinê `inject_dir_event` dixwîne, dîvrîv bûyerê nîşan dike û kare têkildar bejînde.
- Dema destpêya guhêrînê tê hilweşandin, bûyer û çavêşvanên xwe paqij dike, dema `dir_watch_close` neyê xebitandin jî tiştekî nayê hiştin.
- `dir_watch_next` bûyerên hemû yên vê guhêrînê yek car dike; dema kar were betal kirin tenê çavêşvan tên paqijkirin, bûyer namîne.
- `dir_watch_close` îdempotent e, bûyerên piştî girtinê tên xerabkirin, çawêşandina dûv re `Closed` vedigerîne.
- `proc_wait_exit` û `raw_fd_wait` li ser dilê temamkirina torê diçin, cuda cuda derbarê xalera derbasbûnê û nîşana amadebûnê; desteka raw ya guhêrê têsnifê raw `BareRawHandle` e. Heke bi heman demê `proc` ve hatiye vekirin û kancik hatiye barkirin, `proc_wait_exit` pêşî ji `BareProcHook::wait_exit` dipirse, heke kancik `Unsupported` vegere, vegeriya dilê temamkirinê.

### Qûçikên qadeyî

Kancikên qada bi heman şêweya `&'static dyn` di nav driverê de têne rawestandin, bi `set_*_hook` ve têne barkirin. Kancikên bêbarkirin wan bixwabin digerin `Unsupported`, `IoDriver::cap()` bitê guncawerê cuda dike; domdarên `CAP` hîn jî taybetmendiyên demeşandî nîşan didin. `BareNullHook` berhemana valakirî ya kancikên platformê ye, ji bo test û destpêka panelê yên ku hîn ve amûr nehatine girêdan.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` û `volume_info` ji bo `FsBulkDirDriver`-ê binavî; `mount_list` ji bo guhêrîna nêzîmkirinê wêneya destpêkê peyda dike. Qeydên dîrokê ji aliyê qata cildê xwendina-tenê ya asta-plakê rasterast tên çêkirin, ji nûvekirina blokî derbas nabin.
- `MountWatchDriver` (`watch`): `mount_watch_open` dema yekem vegirtinê bi qûçikê wêneyê çê dike; pla `inject_mount_event` ji bo girtin/vekirina germ bi kar tîne, dîvrîv wêneyê nûve dike û karên çavêşan bejînde. Dema komkirina guhêrikekê ji 8 zêdetir be, dike yek `Overflow`, karanîn divê `mount_list`-ê dîsa bixwîne. Destpêya nîşana xwedîyê dihewîne, dema ji dîvrîvekî din re were dayîn `InvalidInput` vedigerîne.
- `BareShmHook` (`shm`): `shm_alloc` ji hewza malpera fîzîkî ya rawestandî bingeha nexşeya rasterê û desteka fîzîkî vedigerîne; driver hevsengî û dirêjîyê kontrol dike, dema deshonandina `BareShmRegion` bi `shm_free` ve qoleta vedigerîne. Hevsengiya bi destpêk 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` heta 16 KiB (`BARE_SHM_ALIGN_MAX`) piştgirî dike; `shm_from_raw` bi `shm_adopt` ve qada veguheztî dest dide, bi destpêk `Unsupported` vedigerîne.
- `BareProcHook` (`proc`): `spawn` pid û destpêyên navika lûleya standard vedigerîne, `signal` `ProcSignal` belav dike, `wait_exit` `ProcExitStatus`-ê rapore; `proc_wait_status` pirskirina rewşa derketinê nîşan dike.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` vedigerîne, `set_raw` xala raw a berî guherandinê vedigerîne; dema deshonandina `BareRawGuard` xalê bi rastî vedigerîne, bi ewlehiyê dike nav xwe. Panel bi `inject_tty_event` ve xala bişkokê, bişkoka rawestandinê an guherîna pîvana pencereyê nîşan dide, `tty_next_event` kareve hêvîdaran bexê dike; sînorê hêsala hînî `BARE_TTY_EVENT_MAX`, cureyên hêsala `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): berpirsiyarê qutbûnê tenê nexşeya atomî ya bitan nîşan dike, `take_pending` li ser kola xulakê vala dike; dîvrîv her sînyalekê li guhêrika ku wê dixwaze nîşan dike û kare bejînde, sînyalên dubare tên yekîtî. `inject_signal`/`inject_signal_set` ji bo xulaka veqetandinê rasterast belav dikin. Destpêya guhêrînê jî xwedîyê kontrol dike, destpêya derve `InvalidInput` vedigerîne.

## ABI ya nûvekirinê

`BareSubmitItem` nûvekirina 12 qîmalan a `#[repr(C)]` ye (bi qîma `_pad` a vekur), `slot_key` sifir e tenê kontrolê dike, temamkirinê nayê girtin. Modula `op` kodên amûrê yên aram nîşan dide:

- Operasyonên pelan 1 heta 16, operasyonên torê 32 û 33, operasyonên guhêrînê 48 û 49.
- `flag` vebijêrkên vekirinê, asta heman-demîkirinê, şîreta xwendinê an arasteya amadebûnê dihewîne; `handle` destpêya pelê, soksêtê, guhêrînê an karê ye; `off` û `arg0`, `arg1` derbasî û skalerên zêde dihewînin; `addr` û `len` daxwazê nîşan didin, `out_addr` û `out_len` derxistina dirêjahîya sabît nîşan didin.

`BareDoneItem` qeyda 16 baytî ya `#[repr(C)]` ye: `slot_key` qalibê nîşan dike, `res` hejmara baytan, destpêya an rewşa neyînî ye, `flag` nîşana amadebûnê an derketinê ye. Rewşa neyînî li `IoError` tê guherandin, koda xeta tê girêdan.

