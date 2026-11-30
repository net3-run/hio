# hio_bare

Paşverê bare-metal û unikernelê ji hio. Ew bi `BarePlatHook`-ek ku ji hêla koda serevî ve hatiye peydakirin, cîhê bangên sistema perwerdaran digire: saeta monoton, çavkirina kurt bi `sevl`/`wfe`, xewê dirêj bi `wfi` û bîra di navbera çekan de, û du xelekên temamkirinê ji bo amûrên blokî û kartên torê. Navnîşandina qatan, lêkolîna girêdanan, bîra hevpar, cudakirina kar, konsole û sînyalan — ev karîbûnên erê bi kûkên erê yên vekirî ve têne girêdan, pêdivî nîne ku hemû amûr di nav yek navberê de werin danîn.

Dîvrîv tenê ser `core` û `alloc` girêdayî ne, li ser `target_os = "none"`-ê rasterast tên kompîlkirin. Bişrandin hêj ji hêla xulaka veqetandinê ve tê destnîşankirin: dema xebitandinê ji komika bişrandinê nûvekirinan digire û amûrê program dike, piştî temamkirina amûrê `BareDoneItem`-ê li goga temamkirina qûçikê ve dixe qalib, qûçik tenê tevgerên aliyê qutbûnê yên bê-veqetandin û bê-girtina blokeyê dike. Qûçikên qadeyî li ser kola xwediyê bi awayekî heman-dem tên mebestkirin, dikarin kurt caran kilîda asta-plakê bigirin, lê nabe xwe bixweperê an xew bike.

## Taybetmendiya bingehîn

- Du goga bişrandinê û du goga temamkirinê: daxwazên blokî û torê bi awayekî veqetandî rêz diherikin, koda asta-plakê li gorî komikan nûvekirinan digire, aliyê qutbûnê bi serekeya qalibê temamkirinê ve dixe qalib.
- Mezinbûna tabloya qaliban li gorî hewce: dîvrîv dema destpêkirinê qalibê nayê xêrî kirin, kapasîte li gorî nivîsa yekem bi rûpelan ve mezin dibe heta sînorê `sq_cap`, adresa qalibê di tevahiya jiyanîya nûvekirinê de aram dimîne.
- Dîjîtalê ji dubare bikaranînê: dema qalibê tê berdan, dîjîtal zêde dibe; piştî betal kirina kar, temamkirina derêketî ji ber nedayîna dîjîtalê wekî temamkirina kevn tê hejmartin, qalibê dubare bikaranînê naxe dest.
- Bejiyan bê xerabûn: berî xewê di hembera herêmî heman de nîşana bejîyandinê û hejmarê temamkirinê kontrol dike, çawêskirina kurt bi `sevl`/`wfe` ye, çawêskirina dirêj bi `wfi` û qutbûna di navbera kolan de ye.
- Taybetmendiyên perpendîkul: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` her yek serbixwe ye; bi awayê bingehîn hemû nefaal in, dikarin bi awayekî serbest li ser `aarch64-unknown-none` û `x86_64-unknown-none`-ê bên kompîlkirin.
- Qûçikên qadeyî yên têketbar: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` bi rêya `BareDriver::set_*_hook` (an jî `with_*_hook`) tên girêdan; dema qûçik tune be, karîgeriya têkildar `Unsupported` vedigerîne, `cap()` jî wê karîgeriyê girtî dike.
- Kontrolkirina xwediyê destpêyê: destpêyên guhêrîna nêzîmkirinê û guhêrîna sînyalan nîşana xwedîyê dihewînin, dema ji dîvrîvekî din re tên dayîn `InvalidInput` vedigerîne, nabe ser qalibên bê têkiliyê car bigire.
- Bê girêdayîbûna pirtûkgeha standard: xeletiyên navxweyî yên ajoker `Display`-ê destanî dihunêrin û veguherînin `hio_trait::IoError`, kodên rewşa aslî ya amûrê diparêzin; kûkên erê rasterast `IoResult` vedigerin, navbera vekirî lîsteya xeletiyên navxweyî nêberdide.

## Rêza pelan

| Pel                     | Navek                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Derxistina modulan û navçeya vekur.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` û `BareNullHook`-ê veguhastbar.           |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` û tabloya qaliban.        |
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
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: hejmartina qalibên di rê de, temamkirinên kevn, temamkirinên hatin guherandin, nûvekirinên di bufera derbas de û nûvekirinên ji bo girtinê.
- `local_wake`: `BareWake`-ê ya nîşandera vê xulakê vedigerîne.

### Platform û topolojî

- `BarePlatform<H>` `Platform`-ê mebest dike: `probe_topo` yek-kola `BareTopo` vedigerîne, `new_driver` bi `H::default()` qûçikê çê dike; plakên ku hewceya parametreyên dema xebitandinê dibin rasterast `BareDriver::new_on` bi kar tînin.
- `BareTopo::with_core_cnt` kolanên performansa yekta çê dike, `with_cpu_li` tabloya processoran a xeta plakê qebûl dike; `pin_current` kola niha tomar dike, `pin_verify` tomarê kontrol dike.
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
- `proc_wait_exit` û `raw_fd_wait` ji goga temamkirina torê derbas dibin, bi awayekî cuda rewşa derketinê û nîşana amadebûnê şifredan dikin; dema `proc` bi hev ve aktîf be û qûçik hebe, `proc_wait_exit` berê ji `BareProcHook::wait_exit` pirse, dema qûçik `Unsupported` vegere, digere li goga temamkirinê.

### Qûçikên qadeyî

Hemû qûçikên qadeyî bi şêweya `&'static dyn` di nav dîvrîvê de tên tomarkirin, bi `set_*_hook` tên girêdan, bi `with_*_hook` dîvrîv bi awayekî zincîrî vedigerîne. Qûçikên nehatî girêdan serîlêdanên têkildar `Unsupported` vedigerînin, `IoDriver::cap()` wê bitê paqij dike; nîşana `CAP` hîn jî taybetmendiya dema kompîlasyonê nîşan dide.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` û `volume_info` ji bo `FsBulkDirDriver`-ê binavî; `mount_list` ji bo guhêrîna nêzîmkirinê wêneya destpêkê peyda dike. Qeydên dîrokê ji aliyê qata cildê xwendina-tenê ya asta-plakê rasterast tên çêkirin, ji nûvekirina blokî derbas nabin.
- `MountWatchDriver` (`watch`): `mount_watch_open` dema yekem vegirtinê bi qûçikê wêneyê çê dike; pla `inject_mount_event` ji bo girtin/vekirina germ bi kar tîne, dîvrîv wêneyê nûve dike û karên çavêşan bejînde. Dema komkirina guhêrikekê ji 8 zêdetir be, dike yek `Overflow`, karanîn divê `mount_list`-ê dîsa bixwîne. Destpêya nîşana xwedîyê dihewîne, dema ji dîvrîvekî din re were dayîn `InvalidInput` vedigerîne.
- `BareShmHook` (`shm`): `shm_alloc` ji hewza rûpelên fîzîkî yên têxistî adresa bingehîn a rasterast û destpêya fîzîkî vedigerîne; dîvrîv hevsengî û dirêjahî kontrol dike, dema `BareShmRegion` tê hilweşandin bi `shm_free` qoûtê vedigerîne. Hevsengiya bingehîn 4 KiB e, `shm_create_aligned` heta 16 KiB piştgiriya dide; `shm_from_raw` bi `shm_adopt` herêma hatî veguhestin digire, bi awayê bingehîn `Unsupported` vedigerîne.
- `BareProcHook` (`proc`): `spawn` pid û destpêyên navika lûleya standard vedigerîne, `signal` `ProcSignal` belav dike, `wait_exit` `ProcExitStatus`-ê rapore; `proc_wait_status` pirskirina rewşa derketinê nîşan dike.
- `BareConsoleHook` (`tty`): `info` `TtyInfo`-yê vedigerîne, `set_raw` rewşa xetê ya berî guherînê vedigerîne; dema `BareRawGuard` tê hilweşandin wê rewşa rast vedigerîne, dikare bi ewlehî di nav hev de were bikaranîn. Pla `inject_tty_event` ji bo xebata teklî, teklîya rawestandinê an guherîna mezinahiya pencereyê bi kar tîne, `tty_next_event` karên çavêşan bejînde.
- `BareSignalHook` (`signal`): berpirsiyarê qutbûnê tenê nexşeya atomî ya bitan nîşan dike, `take_pending` li ser kola xulakê vala dike; dîvrîv her sînyalekê li guhêrika ku wê dixwaze nîşan dike û kare bejînde, sînyalên dubare tên yekîtî. `inject_signal`/`inject_signal_set` ji bo xulaka veqetandinê rasterast belav dikin. Destpêya guhêrînê jî xwedîyê kontrol dike, destpêya derve `InvalidInput` vedigerîne.

## ABI ya nûvekirinê

`BareSubmitItem` nûvekirina 12 qîmalan a `#[repr(C)]` ye (bi qîma `_pad` a vekur), `slot_key` sifir e tenê kontrolê dike, temamkirinê nayê girtin. Modula `op` kodên amûrê yên aram nîşan dide:

- Operasyonên pelan 1 heta 16, operasyonên torê 32 û 33, operasyonên guhêrînê 48 û 49.
- `flag` vebijêrkên vekirinê, asta heman-demîkirinê, şîreta xwendinê an arasteya amadebûnê dihewîne; `handle` destpêya pelê, soksêtê, guhêrînê an karê ye; `off` û `arg0`, `arg1` derbasî û skalerên zêde dihewînin; `addr` û `len` daxwazê nîşan didin, `out_addr` û `out_len` derxistina dirêjahîya sabît nîşan didin.

`BareDoneItem` qeyda 16 baytî ya `#[repr(C)]` ye: `slot_key` qalibê nîşan dike, `res` hejmara baytan, destpêya an rewşa neyînî ye, `flag` nîşana amadebûnê an derketinê ye. Rewşa neyînî li `IoError` tê guherandin, koda xeta tê girêdan.

## Girêdayî û Rewş

Tenê li ser [hio_trait](https://crates.io/crates/hio_trait) û [hio_slab](https://crates.io/crates/hio_slab) girêdayî ye, her du jî taybetmendiyên bingehînê neçalak dikin.

Tabloya qutiyên temamkirinê `hio_slab::PagedSlab` û `InFlightSlot` dubare bikar tîne; qutiyên sînyalan `SignalTable` dubare bikar tîne; rêzeyên bûyeran yên girêdanê, konsoleyê û dîrokê `GenSlab` zêde `VecDeque` dubare bikar tînin. Kontrola nifşê û guherandina bexşandinê ji ber vê yekê tenê carekê di qatê hevpar de tê kirin, sînorkirinên `no_std` û `alloc` nayên guhertin.
