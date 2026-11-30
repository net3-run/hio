# hio_bare

hio-ren bare-metal eta unikernel atzealdeak. OS deiak board-mailako kodeak emandako `BarePlatHook` batek ordezten ditu: ordu monotonoa, `sevl`/`wfe` itxaron laburra, `wfi` lo luzea eta nukro-arteko interrupzioak, eta bloke-gailuen eta sare-tarteetako osaketa-errtu bi. Bolumen-enumerazioa, muntzio-emonaldia, memoria partekatua, zeregin-isolamendua, kontsola eta seinaleak bezalako hiru gaitasunak, taskegarriko hiru gaitasunak, gailu guztiak interfaze bakar batean sartu beharrik gabe.

Driver-ak `core` eta `alloc` baino ez ditu menpe, eta `target_os = "none"`-en zuzenean konpilatu daiteke. Bidalketak oraindik ziklo-sariak kontrolatzen ditu: ekintza-sistemak bidalketa-kostatik deskritoreak hartu eta gailua programatzen du, gailua amaitzean hook-en egitasmo-zirikuluan `BareDoneItem` bete egiten du; hook-ak ez du bereizketarik, ez eta blokeo-zerrik, interruptu aldeko eragiketak egiten dituela. Arlo-hookak jabe nukloan sinkronizatuta exekutatzen dira, plaka-mailako zerria labur dezakete, baina ezin dute blokeatu edo lo egin.

## Ezaugarri nagusiak

- Bi bidalketa-zirkulu eta bi egitasmo-zirkulu: bloke-gailu eta sare-eskaerak bereizita ilaratzen dira; plaka-mailako kodeak kostatik deskritoreak hartzen ditu, eta interruptu aldean slot-begiztan egitasmoak betetzen ditu.
- Eskaeraren arabera handitzen den slot-taula: driver-ak abioan ez du slotik aurrez gordetzen; gaitasuna lehen idazketarekin orrialdeka handitzen da `sq_cap` mugara, eta slot-en helbidea deskritorearen bizitza-osokoan egonkorra mantentzen du.
- Kodigoa berriro erabiltzea saihesteko: slota askatzean kodigoa handitzen da; zereginak utzita beranduago iristen den egitasmoa kodigoa ez bat datorrela zeharkatze gisa hartzen da, eta berriro erabilitako slotari ez dio kolpatuko.
- Pitzeko itzaropenik gabe: lo egin aurretik kritiko-eremu berean esnarpen-kodigoa eta egitasmo-kontaketa egiaztatzen dira; itxarpen laburrean `sevl`/`wfe` erabiltzen da, luzean `wfi` eta nukleo-arte interruptuak.
- Ezaugarri ortogonalak: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` guztiak independenteak; lehenetsita guztiak itzita, eta `aarch64-unknown-none` eta `x86_64-unknown-none`-n libre konbinatu eta konpilatu daitezke.
- Arlo-hook plugaeleak: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` `BareDriver::set_*_hook` (edo `with_*_hook`) bidez konektatzen dira; hookik ez badago, ahal baimenak `Unsupported`-a itzultzen du, eta `cap()`-k ere ahal hori itzali du.
- Etsai-borobila egiaztapena: muntzio-ikuskapen eta seinale-ikuskapen etsaiak jabe-identifikatzailea daramate; beste driver bati ematen badira `InvalidInput`-a itzultzen dute, slot erabatekin jokatu gabe.
- Liburutegi estandarraren ezarpenik gabe: gidatzailearen barruko errorea eskuiz `Display` implementatzen du eta `hio_trait::IoError` bihurtzen da, gailuaren jatorrizko egoera-kodeak gordetzen direlarik; hiru gaitasunak zuzenean `IoResult` itzultzen dute, interfaze publikoak ez du barruko errota-zenbakizuna erakusten.

## Fitxategi-antolaketa

| Fitxategia             | Edukia                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduluen esportazioak eta interfaze publikoak.                      |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` eta `BareNullHook` portablea.        |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` eta slot-taula. |
| `src/future.rs`          | Egitasmoa itxarotzen duen zeregin-eragiketa: egoera, luzera finkoko emaitza, irakurketa- eta idazketa-buffer. |
| `src/error.rs`           | Barne-erroi sailkapena eta egitasmo-egoera deskriptatzea.          |
| `src/event_queue.rs`     | Muntzio, direktorio eta kontsola partekatutako ekintza-kosta.       |
| `src/op.rs`              | Deskritoreen eragiketa-kodeak, aukera-bituak eta egitasmo-zenbaki-bituak. |
| `src/fs.rs`              | `FsDriver` inplementazioa eta `BareFile`.                            |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` inplementazioa: bulk direktorioak eta bolumen-informazioa. |
| `src/net.rs`             | `NetDriver` inplementazioa, `BareSock`, `BareUnboundSock` eta `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` inplementazioa, `BareDirWatch` eta direktorio-ekintza-kosta. |
| `src/mount.rs`           | `MountWatchDriver` inplementazioa, `BareMountWatch` eta beroa/berriroa ekintza-kosta. |
| `src/shm.rs`             | `ShmDriver` inplementazioa eta `BareShmRegion`.                      |
| `src/proc.rs`            | `ProcSpawnDriver` inplementazioa eta irten-egoera-erketazioa.        |
| `src/tty.rs`             | `TtyDriver` inplementazioa, `BareRawGuard` eta kontsola-ekintza-kosta. |
| `src/signal.rs`          | `SignalDriver` inplementazioa, `BareSignal` eta interruptu bit-maparen injekzioa. |
| `tests/bare_sim.rs`      | Simulazio zehatza: egitasmo-injekzioa, nukleo-arte interruptuak, denbora-muga eta utzketa. |
| `tests/bare_ext_sim.rs`  | Arlo-hooken simulazioa: bolumen-enumerazioa, muntzioa, partekatutako orriak, zereginak, kontsola eta seinaleak. |

## Erabilera eta interfazeak

Plaka-mailako kodeak lehen hook-a inplementatzen du, eta gero driver-a ziklo-sari ematen dio:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Plaka-mailako hook txertada: metodo bakoitzak hardware dagokina irakurten edo gidatzen du.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Plaka-mailako tenporizadorea irakurri
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Sev piztu
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Esnarpen-kodigoa berriro egiaztatu, eta gero wfi edo hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Nukleo-arte interruptua piztu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Itxaron-daitekeen bloke-egitasmoak out_li-rara eraman
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Itxaron-daitekeen sare-egitasmoak out_li-rara eraman
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ziklo-sariak lehenbizi deskritore untsiak isurtu, haien bidez gailua programatu, eta gero egitasmoa edo nukleo-arte esnartzea itxaron.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] bidez bloke-gailua programatu.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook`-k `Arc<dyn BarePlatHook>` onartzen du; plaka-mailako kodeak hook berearen etsaia interruptuak injektatzeko gordetzeko; ziklo-sariak `Rc<BareDriver>`-a jarraian mantentzen du.

### Driver-a

- `new` / `new_on`: `DriverCfg`-ren arabera driver-a eta esnarpen-etsaia sortzen dira; prozesamendu logikoa zerotzat lehenesten da.
- `with_shared_hook`: hook partekatuarekin driver-a sortzen da, plaka-aldetik interruptu-sarrera gordetzeko errazteko.
- `now_ns`: plaka-mailako erloju monotonikoa irakurten du, eta `Clock` betetzen du aldi berean.
- `flush_submit`: deskritore untsiak hartzeko-estarara bidaltzen ditu; `submit_all` faltsua bada, gehienez 32 eraman dira aldikoan.
- `drain_blk_submit_li` / `drain_net_submit_li`: gailu-erreskutan deskritoreak ateratzen dituzte, idaztutako kopurua itzultzen dute.
- `submit_wait`: lehenbizi bidaltzen du, eta gero bi egitasmo-zirikulua hutsitzen du; egitasmoik ez badago, denbora-muga laburra edo `wfi`-ra sartzen da; nukleo-arte interruptuak esnartzen badu, zeroa itzultzen du.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: airean doan slotak, zeharkatutako egitasmoak, biltutako egitasmoak, deskritore untsiak eta hartzeko deskritoreen zenbaketak.
- `local_wake`: ziklo honetarako `BareWake`-a itzultzen du.

### Plataforma eta topologia

- `BarePlatform<H>`-k `Platform` inplementatzen du: `probe_topo` nukleo bakarreko `BareTopo`-a itzultzen du, `new_driver`-k `H::default()`-ekin hooka sortzen du; ekintza-parametroak behar dituzten plakak `BareDriver::new_on` erabiltzen dute zuzenean.
- `BareTopo::with_core_cnt` errendimendu-nukle berdinak sortzen ditu, `with_cpu_li`-k plaka beraren prozesadore-taula onartzen du; `pin_current`-k nukle oraindikoa erregistratzen du, `pin_verify`-k egiaztatzen du.
- `BareWake`-k `RemoteWake` inplementatzen du: `wake`-k esnarpen-kodigoa handitu eta nukleo-arte interruptua pizten du; `wake_from_core`-k jatorri-nuklea jabe-nuklea denean `sev` erabiltzen du.

### Fitxategi-sistema

`fs` gaituta `FsDriver` inplementatzen da; etsai-motak `BareFile` dira, `Cap::direct_io` egia.

- Irekitzea, irakurketa, idazketa, sinkronizazioa, luzera-erdizipena, aurrez-errezibea, sarbide-oharpena eta itxi bloke-bidalketa-kostatik pasatzen dira; bufferrak eta bideak amaitu arte zereginak gordetzen ditu.
- `file_stat` eta `fs_stat` gailuak bidalitako `FileStat`-a slot-emaitza-bufferretik kopiatzen dute; emaitza-buffer finkoa 128 bytekoa da.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` eta `fs_sync_dir` egoera soilik betetzen dute.
- `fs_read_dir`-k `Unsupported`-a itzultzen du: direktorio-erregistroak fitxategi-izen aldakorrak dituzte, deskritore finko ABIak ezin du hori adierazi; plakak bere erregistro-forma behar du.

### Sarea

`net` gaituta `NetDriver` inplementatzen da.

- `sock_open`-k solexa zenbakia parekatzen eta sare-bidalketa-kostatik kontrol-deskriorea bidaltzen du, aukera-bituak `op` moduluan; `sock_adopt`-k ez-berotutako etsaia zikloan duen `BareSock`-a bihurtzen du.
- `buf_pool_new`-k `BareBufPool` itzultzen du, zatiketa-kopurua eta zatika byte-zenbakia erregistratzen ditu; zatiketa-kopurua edo zatika byte-zenbakia zero bada, ukitzen du. `ManagedBuf` `Vec<u8>` da.
- `sock_close` sare-egitasmo-zirikulutik pasatzen da, amaitzean etsaia itzultzen du.

### Ikuskapena

`watch` gaituta `WatchDriver` inplementatzen da.

- `dir_watch_open`-k bidea eta iragazki-bituak gordetzen ditu, huts iragazkia ukitzen du; plakak ziklo-sarian direktorio-aldaketa hartzean `inject_dir_event` deitzen du, driver-ak ekintza lokatzen eta zeregin dagokina esnatzen du.
- Ikuskapen-etsaiaren suntsitzean bere ekintza eta itxarailuak garbitzen ditu; `dir_watch_close` eskuarki egin ez bada ere ez da ezer ezkerretan geratzen.
- `dir_watch_next`-k ikuskapen horren ekintza guztiak hartzeten ditu aldikoan; zereginak utzita itxarailuak garbitzen dira soilik, ekintzak geratzen dira.
- `dir_watch_close` idempotentea da; itxita ekintzak baztertzen dira, geroago itxaroten bada `Closed`-a itzultzen du.
- `proc_wait_exit` eta `raw_fd_wait` sare-egitasmo-zirikulutik pasatzen dira; irten-egoera eta prest-zenbakiak bereizita deskriptatzen dira. `proc` gaituta eta hooka konektatuta badago, `proc_wait_exit`-k lehenbizi `BareProcHook::wait_exit`-ari galdera egiten dio; hookak `Unsupported`-a itzultzen badu egitasmo-zirikulura itzultzen da.

### Arlo-hookak

Arlo-hookak guztiak `&'static dyn` formatan gordetzen dira driver-an; `set_*_hook` bidez konektatzen dira, `with_*_hook` bidez driver-a berean katekatu itzultzen dute. Konektatu gabeko hookak dagokien deiek `Unsupported`-a itzuli dadite, `IoDriver::cap()`-k dagokien bita garbitu du; `CAP` kontanteak konpilazio-aldiko ezaugarriak oraindik adierazten ditu.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` eta `volume_info` `FsBulkDirDriver`-ri eusten diete; `mount_list` muntzio-ikuskapenerako lehen-birak ematen du. Direktorio-erregistroak plaka-mailako bolumen irakurri-betean zuzenean sortzen dira, bloke-deskrioreetatik pasatzen ez dira.
- `MountWatchDriver` (`watch`): `mount_watch_open` lehen irekitzean hook-arekin birak hasi egiten du; plakak `inject_mount_event` bidez beroa/berriroa erreportatzen du, driver-ak birak eguneratu eta itxarailu-zeriginak esnatzen ditu. Ikuskapen bakarrak 8 baino gehiago pilatzen baditu, `Overflow` batean batzen dira; deilek `mount_list` berriro irakurri behar du. Etsaiak jabe-identifikatzailea daramat, beste driver bati ematen badira `InvalidInput`-a itzultzen du.
- `BareShmHook` (`shm`): `shm_alloc`-k gordetako fisiko-orri-pozitik zuzenean mapatutako oinarrizko helbidea eta fisiko-etsaia itzultzen ditu; driver-ak leihadura eta luzera egiaztatzen ditu, `BareShmRegion` suntsitzean `shm_free` bidez kuota itzultzen du. Lehenetsita 4 KiB leihadura, `shm_create_aligned` 16 KiB arte laguntzen du; `shm_from_raw`-k `shm_adopt` bidez transferitutako eremua jaso egiten du, lehenetsita `Unsupported`-a itzultzen du.
- `BareProcHook` (`proc`): `spawn`-k pid eta estandar-irteera hentsuak itzultzen ditu, `signal`-ek `ProcSignal` injektatzen du, `wait_exit`-ek `ProcExitStatus` ematen du; `proc_wait_status`-k irten-egoera-erketazioa adierazten du.
- `BareConsoleHook` (`tty`): `info`-k `TtyInfo`-a itzultzen du, `set_raw`-k aurreko gorrotua itzultzen du; `BareRawGuard` suntsitzean egoera hori zehazki berreskuratzen du, seguruak dira barne-nestekak. Plakak `inject_tty_event` bidez teklak, eten-tekla edo leiho-tamaina-aldaketak erreportatzen ditu, `tty_next_event`-k itxarailu-zeriginak esnatzen ditu.
- `BareSignalHook` (`signal`): Interruptu-ordainariak atomo bit-maparen bita pizten du soilik, `take_pending`-k ziklo-nukloan hutsitzen du; driver-ak seinale bakoitza eskaera egin duen ikuskapenean lokatzen du eta zeriginak esnatzen ditu, seinale bikoiztuak batzen dira. `inject_signal`/`inject_signal_set` ziklo-sariak zuzenean injektatzeko. Ikuskapen-etsaiak berdin jabea egiaztatzen du, kanpo-etsaiak `InvalidInput`-a itzultzen du.

## Deskritore ABIa

`BareSubmitItem` `#[repr(C)]` 12 eremuko deskritorea da (`_pad` betetzeko eremu eskratuak barne); `slot_key` zerotzak kontrol baimenak egiten du, egitasmoak berreskuratzen ez ditu. `op` moduluk epe egonkorrak ematen ditu:

- Fitxategi-eragiketak 1tik 16ra, sare-eragiketak 32 eta 33, ikuskapen-eragiketak 48 eta 49.
- `flag`-ek irekita-eragiketak, sinkronizazio-mailak, sarbide-oharpenak edo prest-eremua daramat; `handle` fitxategi-, solex-, ikuskapen- edo prozesu-etsaia da; `off` eta `arg0`, `arg1` desplazamendua eta eskalar osagarriak; `addr` eta `len` sarrera deskribatzen dute, `out_addr` eta `out_len` irteera finkoa.

`BareDoneItem` `#[repr(C)]` 16 byte-eko erregistroa da: `slot_key`-k slot-era itzultzen du, `res` bytes-zenbakia, etsaia edo negatibo-egoera, `flag` prest edo irten-zenbakia. Egoera negatiboak `IoError`-ra mapatzen dira, jatorrizko kodoak gordetzen dira.

## Menpeak eta egoera

[hio_trait](https://crates.io/crates/hio_trait) eta [hio_slab](https://crates.io/crates/hio_slab) bakarrik erabiltzen dituzte, ezaugarri lehenetsiak itxita.

Osaketa-txoko taulak `hio_slab::PagedSlab` eta `InFlightSlot` bererabiltzen ditu; seinale-txokoak `SignalTable` bererabiltzen du; muntzioaren, kontsolaren eta hautagaien gertaera-ilarak `GenSlab` eta `VecDeque` bererabiltzen dituzte. Gertaera-balioztatzea eta abiarazte-aldaketa berenba berriz partekatutako geruzan betetzen dira, `no_std` eta `alloc` murrizketak ez dira aldatzen.
