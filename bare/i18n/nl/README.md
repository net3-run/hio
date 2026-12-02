# hio_bare

De bare-metal- en unikernel-backend van hio. Deze vervangt systeemaanroepen door een door boardcode geleverde `BarePlatHook`: een monotone klok, korte wachttijden met `sevl`/`wfe`, lange slaap met `wfi` en inter-core-interrupts, plus twee completion-ringen voor blokapparaten en netwerkkaarten. Domeinmogelijkheden zoals volume-enumeratie, mount-bewaking, gedeeld geheugen, taakisolatie, console en signalen worden via inplugbare domeinhaken aangesloten, zonder alle apparaten in één enkele interface te hoeven onderbrengen.

De drivers zijn alleen afhankelijk van `core` en `alloc` en kunnen direct worden gecompileerd op `target_os = "none"`. De indiening wordt nog steeds aangestuurd door de lus-thread: de runtime pakt descriptors uit de submit-queue en programmeert het apparaat; na apparaatvoltooiing wordt `BareDoneItem` in de completion-ring van de hook teruggevuld; de hook voert alleen interrupt-side bewerkingen uit zonder allocatie en zonder blokkerende sloten. Domeinhooks worden synchroon uitgevoerd op de eigenaar-core, mogen kortstondig het board-level slot vasthouden, maar mogen niet blokkeren of slapen.

## Kernfuncties

- Twee submission-rings en twee completion-rings: blokapparaat- en verzoeknetwerkaanvragen worden apart in de queue gelegd; board-level code pakt descriptors per queue op, en de interrupt-side vult completions terug via slot-sleutel.
- Slot-tabel met groei op aanvraag: de driver reserveert bij opstart geen slots; de capaciteit groeit pagina-voor-pagina bij de eerste schrijf tot de `sq_cap`-limiet, en slot-adressen blijven stabiel over de volledige levenscyclus van de descriptor.
- Generatie-antihergebruik: bij vrijgave van een slot wordt de generatienummer verhoogd; vertraagde completions na taakannulering worden door generatie-mismatch als verouderde completions geregistreerd en raken geen hergebruikte slot.
- Wake-up zonder verlies: de wake-token en de voltooiingsteller worden in één `AtomicU64` geperst, waarbij één enkele CAS de melding claimt en de generatie voortschrijdt; vóór het slapen wordt in dezelfde kritieke sectie gevalideerd, kort wachten gebruikt `sevl`/`wfe`, lang wachten gebruikt `wfi` plus een inter-core-interrupt.
- Orthogonale features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` zijn elk onafhankelijk; standaard allemaal uit, en kunnen in willekeurige combinaties worden gecompileerd naar `aarch64-unknown-none` en `x86_64-unknown-none`.
- Uitwisselbare domeinhooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook` en `BareSignalHook` worden gemonteerd via `BareDriver::set_*_hook`; als een hook ontbreekt, geeft de bijbehorende capaciteit `Unsupported` terug en `cap()` schakelt die capaciteit ook uit.
- Handle-eigenaarsvalidatie: mount-watch- en signaal-watch-handles dragen een eigenaarsidentificatie; bij gebruik door een andere driver wordt `InvalidInput` teruggegeven, zodat per ongeluk geen verwante slot wordt aangepakt.
- Geen afhankelijkheid van de standaardbibliotheek schooling: interne driverfouten implementeren een handmatig geschreven `Display` en worden geconverteerd naar `hio_trait::IoError`, waarbij de oorspronkelijke statuscode van het apparaat behouden blijft; domeinhaken retourneren rechtstreeks `IoResult`, en de publieke interface stelt de interne foutenum niet bloot.

## Feature-gates

| Featurenaam | Mee ingeschakeld | Toegevoegde mogelijkheden |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standaard leeg | Geen | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` en `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Geen | `ShmDriver`, `BareShmRegion`, `BareShmHook` en uitlijningsconstanten |
| `proc` | Geen | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` wordt alleen geïntroduceerd in slices die een recyclebare slottabel nodig hebben; `shm` en `proc` worden volledig door domeinhooks afgedekt en nemen deze afhankelijkheid niet mee.

## Bestandsindeling

| Bestand                  | Inhoud                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module-export en publiek interface.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` en de portable `BareNullHook`.        |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, descriptorwachtrijen en een op aanvraag groeiende slottabel. |
| `src/future.rs`          | Operations die op voltooiing wachten: status, vaste-lengte resultaat, leesbuffer en schrijfbuffer. |
| `src/error.rs`           | Interne foutcategorieën en decoding van completiestatus.             |
| `src/event_queue.rs`     | Gedeelde event-queue voor mount, directory en console.               |
| `src/op.rs`              | Descriptor-opcodes, optiebits en completion-vlagbits.                |
| `src/fs.rs`              | Implementatie van `FsDriver` en `BareFile`.                          |
| `src/fs_bulk.rs`         | Implementatie van `FsBulkDirDriver`: bulk-directory en volume-informatie. |
| `src/net.rs`             | Implementatie van `NetDriver`, `BareSock`, `BareUnboundSock` en `BareBufPool`. |
| `src/watch.rs`           | Implementatie van `WatchDriver`, `BareDirWatch` en directory-event-queue. |
| `src/mount.rs`           | Implementatie van `MountWatchDriver`, `BareMountWatch` en hotplug-event-queue. |
| `src/shm.rs`             | Implementatie van `ShmDriver` en `BareShmRegion`.                    |
| `src/proc.rs`            | Implementatie van `ProcSpawnDriver` en exit-statusquery.             |
| `src/tty.rs`             | Implementatie van `TtyDriver`, `BareRawGuard` en console-event-queue. |
| `src/signal.rs`          | Implementatie van `SignalDriver`, `BareSignal` en interrupt-bitmap-belevering. |
| `tests/bare_sim.rs`      | Deterministische simulatie: completion-injectie, intercore-interrupts, time-out en annulering. |
| `tests/bare_ext_sim.rs`  | Domeinhook-simulatie: volume-enumeratie, mount, gedeelde pagina's, taken, console en signalen. |

## Gebruik en interface

Board-level code implementeert eerst de hook en geeft de driver vervolgens door aan de lus-thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Board-level hook-skeleton: elke methode leest of stuurt de bijbehorende hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lees de board-level timer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Trigger sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Verifieer de wake-up-generatie opnieuw, dan wfi of hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Trigger intercore-interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verplaats pending blok-completions naar out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verplaats pending netwerk-completions naar out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // De lus-thread fluurt eerst de gestage-gepiste descriptors, programmeert daarmee de apparaten, en wacht daarna op completions of een cross-core-wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmeer het blokapparaat met item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepteert `Arc<dyn BarePlatHook>`; board-level code kan een handle op dezelfde hook vasthouden voor interrupt-injectie, terwijl de lus-thread door `Rc<BareDriver>` houdt.

### Driver

- `new` / `new_on`: maakt op basis van `DriverCfg` de driver en de wake-up-handle aan; de logische processor is standaard nul.
- `with_shared_hook`: maakt de driver aan met een gedeelde hook, zodat de board-side een interrupt-ingang kan vasthouden.
- `now_ns`: leest de board-level monotoon klok en voldoet tegelijk aan `Clock`.
- `flush_submit`: verplaatst gestage-gepiste descriptors naar de opneembare indien-queue; wanneer `submit_all` false is, worden per call maximaal 32 verplaatst.
- `drain_blk_submit_li` / `drain_net_submit_li`: pakt descriptors op per apparaatcategorie en geeft het aantal geschreven items terug.
- `submit_wait`: indient eerst, then leegt de twee completion-rings; bij geen completions wordt conform timeout een kort wacht of `wfi` binnengedrongen, en bij wake door intercore-interrupt wordt nul teruggegeven.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: tellers voor in-flight slots, verouderde voltooiingen, orphans die na annulering door een voltooiing worden vrijgegeven, gestagede descriptoren en descriptoren die nog opgehaald moeten worden.
- `local_wake`: geeft een `BareWake` terug die naar deze lus wijst.
- `BareQueue` maakt onderscheid tussen blokdevice- en netwerk-submission queues; `slot_leak_cnt` rapporteert slots die bij destructie van de driver nog niet zijn teruggegeven, zodat board-level tests op lekken kunnen controleren.

### Platform en topologie

- `BarePlatform<H>` implementeert `Platform`: `probe_topo` geeft een single-core `BareTopo` terug, `new_driver` construeert de hook met `H::default()`; boards die runtime-parameters nodig hebben gebruiken direct `BareDriver::new_on`.
- `BareTopo::new` (en `Default`) construeert een homogene single-core-performance-topologie, `with_cpu_li` accepteert de processorlijst van het board zelf; `pin_current` registreert de huidige core, `pin_verify` verifieert de registratie.
- `BareWake` implementeert `RemoteWake`: `wake` verhoogt de wake-up-generatie en triggert een intercore-interrupt, `wake_from_core` gebruikt `sev` wanneer de broncore de eigenaarcore is.

### Bestandsysteem

Met `fs` geactiveerd implementeert `FsDriver`; het handletype is `BareFile` en `Cap::direct_io` is true.

- Openen, lezen, schrijven, synchroniseren, lengte aanpassen, vooraf toewijzen, toegangssuggestie en sluiten gaan allemaal via de blok-indien-queue; buffers en paden worden tot voltooiing door de taak vastgehouden.
- `file_stat` en `fs_stat` kopiëren de door het apparaat teruggeschreven `FileStat` uit het slot-resultaatbuffer; het resultaatbuffer is vast 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` en `fs_sync_dir` vullen alleen status terug.
- `fs_read_dir` geeft `Unsupported` terug: directory-records bevatten variabele-lengte bestandsnamen, die de vaste-lengte descriptor-ABI niet kan voorstellen; het board heeft zijn eigen recordformaat nodig.

### Netwerk

Met `net` geactiveerd implementeert `NetDriver`.

- `sock_open` verdeelt socket-nummers en indient een control-descriptor in de netwerk-indien-queue; optiebits zie `op`-module; `sock_adopt` converteert een ongebonden handle naar een `BareSock` die door de lus wordt bezeten.
- `buf_pool_new` geeft een `BareBufPool` terug en registreert het aantal segmenten en bytes per segment; nul segmenten of nul bytes per segment wordt geweigerd. `ManagedBuf` is `Vec<u8>`.
- `sock_close` loopt via de netwerk-completion-ring; na voltooiing wordt de handle teruggegeven.

### Watch

Met `watch` geactiveerd implementeert `WatchDriver`.

- `dir_watch_open` bewaart pad en filterbits en wijst een leeg filter af; wanneer het board op de lus-thread een directoryverandering heeft opgepakt, roept het `inject_dir_event` aan, waarna de driver het event latcht en de bijbehorende taak wake.
- Bij destructie van een watch-handle worden de eigen events en wachters opgeschoond; ook zonder expliciete `dir_watch_close` blijft er niets achter.
- `dir_watch_next` pakt in één call alle events van die watch op; bij taakannulering worden alleen wachters opgeschoond, events blijven niet achter.
- `dir_watch_close` is idempotent; events na sluiten worden verworpen, en vervolg-wachten geven `Closed` terug.
- `proc_wait_exit` en `raw_fd_wait` lopen via de netwerk-completion-ring en decoderen respectievelijk de exitstatus en de gereedheidsvlag; de watchhandle voor raw descriptors is `BareRawHandle`. Als `proc` tegelijk is ingeschakeld en er een hook is gekoppeld, raadpleegt `proc_wait_exit` eerst `BareProcHook::wait_exit`; wanneer de hook `Unsupported` retourneert, wordt teruggevallen op de completion-ring.

### Domeinhooks

Domeinhooks worden allemaal in de vorm `&'static dyn` in de driver bewaard en met `set_*_hook` gekoppeld. Niet-gekoppelde hooks laten de bijbehorende aanroep `Unsupported` teruggeven; `IoDriver::cap()` wist de bijbehorende bit; de constante `CAP` weerspiegelt nog steeds de compile-time-features. `BareNullHook` is een volledig lege implementatie van de platformhook, bedoeld voor tests en voor board-bring-up waarbij nog geen hardware is aangesloten.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` en `volume_info` ondersteunen `FsBulkDirDriver`; `mount_list` levert de initiële snapshot voor de mount-watcher. Directory-records worden rechtstreeks door de board-level read-only-volumelaag gegenereerd, niet via blokdescriptors.
- `MountWatchDriver` (`watch`): `mount_watch_open` zaait bij eerste open de snapshot in via de hook; het board meldt hotplug via `inject_mount_event`, de driver werkt de snapshot bij en wake de wachtende taken. Als één watcher meer dan 8 events in de backlog heeft, worden ze samengevoegd tot één `Overflow`; de aanroeper moet `mount_list` opnieuw lezen. De handle draagt een eigenaarsidentificatie; bij gebruik door een andere driver wordt `InvalidInput` teruggegeven.
- `BareShmHook` (`shm`): `shm_alloc` retourneert vanuit de gereserveerde fysieke paginapool een direct gemapt basisadres en een fysieke handle; de driver valideert uitlijning en lengte, en `BareShmRegion` geeft bij destructie via `shm_free` het quotum terug. De standaarduitlijning is 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` ondersteunt tot 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` neemt via `shm_adopt` een reeds overgedragen regio over, en retourneert standaard `Unsupported`.
- `BareProcHook` (`proc`): `spawn` geeft pid en std-stream-pipe-handles terug, `signal` levert een `ProcSignal` af, `wait_exit` rapporteert `ProcExitStatus`; `proc_wait_status` blokkeert exit-statusquery.
- `BareConsoleHook` (`tty`): `info` retourneert `TtyInfo`, `set_raw` retourneert de raw-toestand vóór de omschakeling; `BareRawGuard` herstelt die toestand exact bij destructie en kan veilig worden genest. Het board rapporteert met `inject_tty_event` toetsaanslagen, afbreektoetsen of wijzigingen in de venstergrootte, en `tty_next_event` wekt wachtende taken; de limiet per gebeurtenis is `BARE_TTY_EVENT_MAX`, de gebeurtenistypen zijn `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): de interrupt-handler zet alleen een atomaire bitmap, `take_pending` leegt op de lus-core; de driver latched elk signaal naar de watcher die het heeft aangevraagd en wake de taken, herhaalde signalen worden samengevoegd. `inject_signal`/`inject_signal_set` staan de lus-thread toe signalen rechtstreeks af te leveren. Watch-handles worden evenzeens eigenaarsmatig gevalidateerd; een externe handle geeft `InvalidInput` terug.

## Descriptor-ABI

`BareSubmitItem` is een `#[repr(C)]` descriptor met 12 velden (met expliciet `_pad`-vulveld); `slot_key` nul betekent alleen controle, geen completion-opruimen. De `op`-module levert stabiele opcodes:

- Bestandsystemoperaties 1 t/m 16, netwerkoperaties 32 en 33, watchoperaties 48 en 49.
- `flag` draagt open-opties, sync-niveau, toegangssuggestie of ready-richting; `handle` is een bestand-, socket-, watch- of proceshandle; `off` en `arg0`, `arg1` dragen offset en extra scalars; `addr` en `len` beschrijven input, `out_addr` en `out_len` beschrijven vaste-lengte output.

`BareDoneItem` is een `#[repr(C)]` record van 16 bytes: `slot_key` wijst terug naar het slot, `res` is het aantal bytes, een handle of een negatieve status, `flag` is de ready- of exit-vlag. Negatieve status wordt gemapt naar `IoError`, de originele code blijft behouden.

