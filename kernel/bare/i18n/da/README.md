# hio_bare

hios bare-metal- og unikernel-backend. Den erstatter operationssystemkald med en `BarePlatHook` leveret af pladecode: monoton klokke, `sevl`/`wfe` kort ventetid, `wfi` lang søvn og interprocessor-interruptioner, samt to fuldførelsesringe for blokkenheder og netkort. Domæneevner som volumenumsættelse, mount-overvågning, delt hukommelse, opgaveisolering, konsol og signal tilsluttes via udskubbelige domænehooks, så der ikke er behov for at presse alle enheder ind i samme grænseflade.

Driveren afhænger kun af `core` og `alloc` og kan kompileres direkte på `target_os = "none"`. Submissioner styres stadig af loop-tråden: runtime henter deskriptorer fra indsendingskøen og programmerer enheden; ved fuldførelse skriver enheden en `BareDoneItem` tilbage i hængerens fuldførelsesring, og hængen udfører kun allokationsfrie, ikke-blokerende låseoperationer på interruptionsiden. Områdehænger kører synkront på ejerkernen, kan kort holde board-niveaulåse, men må ikke blokere eller sove.

## Kernemærker

- To indsendingsringe og to fuldførelsesringe: blokeenhed- og netværksanmodninger køes adskilt; board-niveau kode henter deskriptorer pr. kø, og interruptionsiden skriver fuldførelser tilbage pr. slot-nøgle.
- Slot-tabel vokser efter behov: driveren reserverer ingen slots ved opstart; kapaciteten vokser pr. side ved første skrivning op til `sq_cap`-grænsen, og slotadressen forbliver stabil gennem hele deskriptorens levetid.
- Epoke-beskyttelse mod genbrug: når et slot frigives, inkrementeres epoken; for sent ankomne fuldførelser efter annullering af en opgave regnes som ugyldige, fordi epoken ikke stemmer, og de rammer ikke et genbrugt slot.
- Tabsfri vækning: vækningstoken og fuldførelsestælling pakkes ind i en `AtomicU64`, og med en enkelt CAS hævdes notifikationen, og generationen rykkes frem; før søvn valideres i samme kritiske sektion, kort venten bruger `sevl`/`wfe`, lang venten bruger `wfi` plus inter-core-afbrydelse.
- Ortogonale funktioner: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` er hver især uafhængige; alle er slukket som standard og kan kombineres vilkårligt til kompile til `aarch64-unknown-none` og `x86_64-unknown-none`.
- Udskiftelige domænehooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` monteres via `BareDriver::set_*_hook`; når et hook mangler, returnerer den tilsvarende kapacitet `Unsupported`, og `cap()` deaktiverer også den pågældende kapacitet.
- Håndtags-ejerskabsvalidering: mount-overvågning- og signal-overvågningshåndtag bærer en ejeridentifikation; overrastes de til en anden driver, returneres `InvalidInput`, så de ikke ved en fejl betjener fremmede slots.
- Ingen afhængighed af standardbibliotek: driverinterne fejl implementerer håndskrevet `Display` og konverteres til `hio_trait::IoError`, hvorpå enhedens oprindelige statuskode bevares; domænehooks returnerer direkte `IoResult`, og den offentlige grænseflade udstiller ikke interne fejl-enumere.

## Funktionsgates

| Funktionsnavn | Medaktiverer | Nye kapaciteter |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standardtom | Ingen | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` og `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ingen | `ShmDriver`, `BareShmRegion`, `BareShmHook` og alignmentskonstanter |
| `proc` | Ingen | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` indføres kun i slices, der har brug for en genbrugelig slot-tabel; `shm` og `proc` håndteres udelukkende af domænehooks og trækker ikke denne afhængighed ind.

## Filstruktur

| Fil                      | Indhold                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksporter og offentlig grænseflade.                             |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` og den porterbare `BareNullHook`.     |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorkø og slot-tabel, der vokser efter behov. |
| `src/future.rs`          | Operation-opgaver, der venter på fuldførelse: tilstand, fastlængde resultat, læsebuffer og skrivebuffer. |
| `src/error.rs`           | Intern fejlklassificering og decodning af fuldførelsesstatus.       |
| `src/event_queue.rs`     | Hændelseskø fælles for mount, filsystem og konsol.                  |
| `src/op.rs`              | Deskriptoroperationskoder, optionsbits og fuldførelsesflagbits.     |
| `src/fs.rs`              | Implementering af `FsDriver` og `BareFile`.                          |
| `src/fs_bulk.rs`         | Implementering af `FsBulkDirDriver`: massefilsystem og volumedata.   |
| `src/net.rs`             | Implementering af `NetDriver`, `BareSock`, `BareUnboundSock` og `BareBufPool`. |
| `src/watch.rs`           | Implementering af `WatchDriver`, `BareDirWatch` og filsystemhændelseskø. |
| `src/mount.rs`           | Implementering af `MountWatchDriver`, `BareMountWatch` og hotplug-hændelseskø. |
| `src/shm.rs`             | Implementering af `ShmDriver` og `BareShmRegion`.                    |
| `src/proc.rs`            | Implementering af `ProcSpawnDriver` og afslutningsstatus-forespørgsel. |
| `src/tty.rs`             | Implementering af `TtyDriver`, `BareRawGuard` og konsolhændelseskø.  |
| `src/signal.rs`          | Implementering af `SignalDriver`, `BareSignal` og bitmapsending af interruptioner. |
| `tests/bare_sim.rs`      | Deterministisk simulering: fuldførelsesinjektion, inter-core-interruptioner, timeout og annullering. |
| `tests/bare_ext_sim.rs`  | Områdehænger-simulering: volumenummerering, mount, fælles sider, opgaver, konsol og signaler. |

## Brug og grænseflade

Board-niveau koden implementerer først hængen og overgiver derefter driveren til loop-tråden:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Board-niveauhænger-skelet: hver metode læser fra eller driver de tilsvarende hardvarer.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Læs board-niveautimer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Udløs sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Valider vække-epoke igen, derefter wfi eller hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Udløs inter-core-interruption
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt uafsluttede blokfuldførelser til out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt uafsluttede netværksfuldførelser til out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Loop-tråden flusher først de gemte deskriptorer, programmerer enheden med dem og venter derefter på fuldførelse eller vækket over kerner.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmer blokeenheden med item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepterer `Arc<dyn BarePlatHook>`; board-niveau kode kan beholde et håndtag til samme hænger til interruption, mens loop-tråden fortsat holder `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: opret driver og vækkehåndtag efter `DriverCfg`; logisk processor er som standard nul.
- `with_shared_hook`: opret driver med delte hænger, så board-siden kan beholde interruptionseingang.
- `now_ns`: læs board-niveaus monotone klokke og opfylder dermed også `Clock`.
- `flush_submit`: flyt de gemte deskriptorer til den tilgængelige indsendingskø; når `submit_all` er falsk, flyttes højst 32 pr. kald.
- `drain_blk_submit_li` / `drain_net_submit_li`: hent deskriptorer pr. enhedskategori og returnér antal skrevne.
- `submit_wait`: indsend først, derefter dræn de to fuldførelsesringe; ved ingen fuldførelser gåes i kort vent eller `wfi` efter timeout; ved vækning via inter-core-interruption returneres nul.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: tællinger for slots i flugt, forældede fuldførelser, forældreløse slots frigivet af fuldførelsen efter annullering, midlertidigt lagrede deskriptorer og deskriptorer, der venter på afhentning.
- `local_wake`: returnér en `BareWake`, der peger på denne loop.
- `BareQueue` skelner mellem blokenheds- og netværksindsendelseskøer; `slot_leak_cnt` rapporterer slots, der stadig ikke er returneret ved driver-destruktion, så boardniveau-tests kan kontrollere lækager.

### Platform og topologi

- `BarePlatform<H>` implementerer `Platform`: `probe_topo` returnerer enenkerns `BareTopo`, og `new_driver` bygger hænger med `H::default()`; boards, der kræver kørselstidsparametre, bruger direkte `BareDriver::new_on`.
- `BareTopo::new` (og `Default`) konstruerer en enkeltkernet homogen ydelsestopologi, `with_cpu_li` accepterer boardets medfølgende processortabel; `pin_current` registrerer den aktuelle kerne, `pin_verify` verificerer registreringen.
- `BareWake` implementerer `RemoteWake`: `wake` inkrementerer vække-epoke og udløser inter-core-interruption; `wake_from_core` bruger `sev`, når kildekernen er ejerkernen.

### Filsystem

Når `fs` er aktiveret, implementeres `FsDriver` med håndtype `BareFile`, og `Cap::direct_io` er sand.

- Åbn, læs, skriv, synkronisér, justér længde, præalloker, adgangs-råd og luk går alle gennem blok-indsendingskøen; buffere og stier holdes af opgaven, indtil fuldførelse.
- `file_stat` og `fs_stat` kopierer den af enheden tilbagesendte `FileStat` fra slot-resultatbuffer; resultatbufferen er fast 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` og `fs_sync_dir` skriver kun status tilbage.
- `fs_read_dir` returnerer `Unsupported`: filsystemposter bærer variabel længde for filnavne, som fastlængdes deskriptor-ABI ikke kan repræsentere; boardet skal have sin egen postformat.

### Netværk

Når `net` er aktiveret, implementeres `NetDriver`.

- `sock_open` tildeler socketnummer og indsender en kontrol-deskriptor i netværksindsendingskøen; optionsbits ses i `op`-modulet; `sock_adopt` konverterer et ubundet håndtag til en loop-ejet `BareSock`.
- `buf_pool_new` returnerer en `BareBufPool` og registrerer antallet af blokke og byte pr. blok; nul antal blokke eller nul byte pr. blok afvises. `ManagedBuf` er `Vec<u8>`.
- `sock_close` går gennem netværksfuldførelsesringen, og håndtaget returneres ved fuldførelse.

### Overvågning

Når `watch` er aktiveret, implementeres `WatchDriver`.

- `dir_watch_open` gemmer sti og filterbits og afviser tomt filter; boardet kalder `inject_dir_event` på loop-tråden efter at have hentet filsystemændringer, og driveren lasser hændelsen og vækker den tilsvarende opgave.
- Når overvågningshåndtaget destrueres, ryddes dens hændelser og ventere; der efterlades ingen rester, selv uden eksplicit `dir_watch_close`.
- `dir_watch_next` henter alle hændelser for den pågældende overvågning i ét kald; ved annullering af opgaven ryddes kun ventere, ingen hændelser efterlades.
- `dir_watch_close` er idempotent; hændelser efter lukning smides ud, og efterfølgende vent returnerer `Closed`.
- `proc_wait_exit` og `raw_fd_wait` går via netværks-completion-ringen og dekoder henholdsvis exit-status og klar-flag; håndtaget til overvågning af rå deskriptorer er `BareRawHandle`. Hvis `proc` samtidig er aktiveret, og der er monteret en hook, spørger `proc_wait_exit` først `BareProcHook::wait_exit`; når hooken returnerer `Unsupported`, faldes tilbage til completion-ringen.

### Områdehænger

Domænehooks gemmes alle i driveren som `&'static dyn` og monteres med `set_*_hook`. Ikke-monterede hooks får det tilsvarende kald til at returnere `Unsupported`, og `IoDriver::cap()` rydder den tilsvarende bit; `CAP`-konstanten afspejler stadig kompileringstidsfeatures. `BareNullHook` er en helt tom implementering af platformshooken, beregnet til tests og board-opstart, hvor hardwaren endnu ikke er tilsluttet.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` og `volume_info` understøtter `FsBulkDirDriver`; `mount_list` leverer startsnapshot til mount-overvågning. Filsystemposter produceres direkte af board-niveaus read-only-volumelag og går ikke gennem blokdeskriptorer.
- `MountWatchDriver` (`watch`): `mount_watch_open` frøer snapshot med hængen ved første åbning; boardet rapporterer hotplug via `inject_mount_event`, og driveren opdaterer snapshot og vækker ventende opgaver. Når en enkelt overvågning har over 8 hændelser i kø, foldes de til én `Overflow`, og kaldersiden bør genlæse `mount_list`. Håndtaget bærer ejeridentifikation; overrastes det til en anden driver, returneres `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnerer en direktemappet basisadresse og et fysisk håndtag fra en pulje af reserverede fysiske sider; driveren validerer justering og længde, og `BareShmRegion` returnerer kvoten via `shm_free`, når den destrueres. Standardjusteringen er 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` understøtter op til 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` overtager et allerede overført område via `shm_adopt`, og returnerer som standard `Unsupported`.
- `BareProcHook` (`proc`): `spawn` returnerer pid og standardstrøm-pipeline-håndtag, `signal` sender en `ProcSignal`, og `wait_exit` rapporterer `ProcExitStatus`; `proc_wait_status` udstiller afslutningsstatusforespørgsel.
- `BareConsoleHook` (`tty`): `info` returnerer `TtyInfo`, `set_raw` returnerer den rå tilstand fra før skiftet; `BareRawGuard` gendanner præcist denne tilstand ved destruktion og kan sikkert indlejres. Boardet rapporterer tastetryk, aborttast eller ændring i vinduesstørrelse med `inject_tty_event`, og `tty_next_event` vækker ventende opgaver; grænsen pr. hændelse er `BARE_TTY_EVENT_MAX`, og hændelsestyperne er `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): interruptionsbehandleren sætter kun bits i en atomar bitmap, og `take_pending` dræner på loop-kernen; driveren lasser hver signaltype på den overvågning, der har anmodet om den, og vækker opgaverne; gentagne signaler slås sammen. `inject_signal`/`inject_signal_set` giver loop-tråden mulighed for direkte levering. Overvågningshåndtag validerer ligeledes ejerskab; eksterne håndtag returnerer `InvalidInput`.

## Deskriptor-ABI

`BareSubmitItem` er en 12-felts-deskriptor med `#[repr(C)]` (inkl. eksplicit `_pad`-pudpuldsfelt); `slot_key` nul betyder kun kontrol uden fuldførelsesopsamling. `op`-modulet definerer stabile operationskoder:

- Filsystemoperationer 1 til 16, netværksoperationer 32 og 33, overvågningoperationer 48 og 49.
- `flag` bærer åbningsmuligheder, synkroniseringsniveau, adgangs-råd eller klarhedsretning; `handle` er fil-, socket-, overvågning- eller proceshåndtag; `off` sammen med `arg0` og `arg1` bærer forskydning og tilskudsdata; `addr` og `len` beskriver input, mens `out_addr` og `out_len` beskriver fastlængde output.

`BareDoneItem` er en 16-bytes-optegning med `#[repr(C)]`: `slot_key` peger tilbage til slottet, `res` er byteantal, håndtag eller negativ status, og `flag` er klarheds- eller afslutningsmærke. Negativ status mapperes til `IoError` med bevaring af oprindelig kode.

