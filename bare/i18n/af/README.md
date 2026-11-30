# hio_bare

hio se naakmetaal- en unikernel-agterkante. Dit vervang outomassie-aanroepe met 'n `BarePlatHook` wat deur plattrapkode verskaf word: monotoon klok, `sevl`/`wfe` kort wag, `wfi` lang slaap en interkerne-interrupsies, asook twee voltooi-ringe vir bloktoestelle en netwerkkaarte. Volumesomtelling, mount-wag, gedeelde geheue, taakisolasie, konsol en seine word as domeinvermoë via instelbare domeingehookte aangesluit, sonder om alle toestelle in dieselfde koppelvlak te dwing.

Die togter berus slegs op `core` en `alloc` en kan direk op `target_os = "none"` gekompileer word. Insending bly in die hande van die lusdraad: die loopneem haal deskriptors uit die insendingskoeer en programmeer die toestel; na voltooiing vul die toestel `BareDoneItem` terug in die hake se voltooiingsring; die hake doen slegs onderbrekingskant-operasies sonder geheue-toewysing en sonder blokkerende sleutels. Domeinhakes word sinchronies op die eienaarskern uitgevoer, kan kortliks 'n boordsleutel hou, maar mag nie blokkeer of slaap nie.

## Kernkenmerke

- Twee insendingsringe en twee voltooiingsringe: blokkie- en netwerkversoeke word in aparte koeërs ingery; boordvlak-kode haal deskriptors per koeer, en die onderbrekingskant vul voltooiings per slotsleutel terug.
- Slot-tabel wat op aanvraag groei: by togter-opstart word geen slotte vooraf gereserveer nie; kapasiteit groei per blad tot by die `sq_cap`-plafond by die eerste skryf, en slots-adresse bly stabiel oor die hele deskriptor-lewensiklus.
- Kode-hergebruikverhulling: by slot-vrystelling word die kode verhoog; vertraagde voltooiings na taak-kansellering word as verouderde voltooiings getel omdat die kode nie ooreenkom nie, en tref nie 'n hergebruikte slot nie.
- Verlieslose wekking: voor slaap word die wekkode en voltooitelling in dieselfde kritieke area geverifieer; kort wagte gebruik `sevl`/`wfe`, lang wagte gebruik `wfi` met inter-kern onderbrekings.
- Ortogonale kenmerke: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` is elk onafhanklik; standaard almal uit, en kan willekeurig gekombineer word om op `aarch64-unknown-none` en `x86_64-unknown-none` te kompileer.
- Uitskeibare domeinhakes: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` word gemonteer via `BareDriver::set_*_hook` (of `with_*_hook`); sonder 'n haak gee die ooreenstemkende koningsvermoë `Unsupported` terug, en `cap()` sluit ook daardie koningsvermoë toe.
- Handvatsel-eienaarskapsverifikasie: montage-waarneming en signaal-waarneming handvatsels dra 'n eienaarsidentifikasie; wanneer vir 'n ander togter gebruik word, word `InvalidInput` teruggegee, wat onbedoelde operasie op ongerelateerde slots voorkom.
- Geen standaardbibliotek-afhanklikheid nie: stuurprogram-intern foutimplementasies skryf handmatig `Display` en omskakel na `hio_trait::IoError`, bewaar toestelle se ruwe statuskode; domeingehookte retour direk `IoResult`, en die openbare koppelvlak bloot nie binnese foutenumerasies nie.

## Lel-uitleg

| Lel                     | Inhoud                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module-eksporte en openbare koppelvlak.                              |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` en die oordraagbare `BareNullHook`.   |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` en die slot-tabel. |
| `src/future.rs`          | Operasie-take wat voltooiing wag: toestand, vas-lengte resultaat, leesbuffer en skryfbuffer. |
| `src/error.rs`           | Interne foutklassifikasie en voltooiingsstatus-ontsleutel.           |
| `src/event_queue.rs`     | Gedeelde gebeurteniskoeer vir montage, gids en konsol.               |
| `src/op.rs`              | Deskriptor-operasiekodes, opsiebite en voltooiingsvlagbites.         |
| `src/fs.rs`              | `FsDriver`-implementasie en `BareFile`.                               |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`-implementasie: bulk-gids en volume-inligting.       |
| `src/net.rs`             | `NetDriver`-implementasie, `BareSock`, `BareUnboundSock` en `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver`-implementasie, `BareDirWatch` en gids-gebeurteniskoeer. |
| `src/mount.rs`           | `MountWatchDriver`-implementasie, `BareMountWatch` en warm-stek-gebeurteniskoeer. |
| `src/shm.rs`             | `ShmDriver`-implementasie en `BareShmRegion`.                         |
| `src/proc.rs`            | `ProcSpawnDriver`-implementasie en uitstaptogstatus-navraag.          |
| `src/tty.rs`             | `TtyDriver`-implementasie, `BareRawGuard` en konsol-gebeurteniskoeer. |
| `src/signal.rs`          | `SignalDriver`-implementasie, `BareSignal` en onderbrekingsbitkaart-lewering. |
| `tests/bare_sim.rs`      | Deterministiese simulasie: voltooiing-injeksie, inter-kern onderbrekings, tydsverloop en kansellering. |
| `tests/bare_ext_sim.rs`  | Domein-hakesimulasie: volume-opsomming, montage, gedeelde bladsies, take, konsol en signaale. |

## Gebruik en koppelvlak

Boordvlak-kode implementeer eers die hake en gee dan die togter aan die lusdraad:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Boordvlak-hake-skelet: elke metode lees of bestuur die ooreenstemmende hardeware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lees die boordvlak-tydhouer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Tref sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Herbevestig die wekkode, dan wfi of hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Tref inter-kern onderbreking
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verhuis die wagende blok-voltooiings na out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verhuis die wagende netwerk-voltooiings na out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Die lusdraad verwerk eers die opgestapelde deskriptors, programmeer die toestel daarmee, en wag dan vir voltooiing of inter-kern wekking.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmeer die blokkietoestel met item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` aanvaar `Arc<dyn BarePlatHook>`; boordvlak-kode kan 'n handvatsel na dieselfde hake vir onderbreking-injeksie hou, terwyl die lusdraad `Rc<BareDriver>` behou.

### Togter

- `new` / `new_on`: skep togter en wek-handvatsel volgens `DriverCfg`; logiese prosesors is standaard nul.
- `with_shared_hook`: skep togter met 'n gedeelde hake, wat dit vir die boordvlak-kant maklik maak om die onderbrekingsingang te behou.
- `now_ns`: lees die boordvlak se monotoon horlosie en voldoen gelyktyds aan `Clock`.
- `flush_submit`: verhuis opgestapelde deskriptors na die insendingskoeer; as `submit_all` vals is, word hoogstens 32 per keer verhuis.
- `drain_blk_submit_li` / `drain_net_submit_li`: trek deskriptors per toestellekategorie en gee die aantal geskrywe terug.
- `submit_wait`: eers insend, dan onlaai die twee voltooiingsringe; sonder voltooiings, gaan na kort wagte of `wfi` na tydsverloop; as deur 'n inter-kern onderbreking geweek word, word nul teruggegee.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: tellers vir in-uitvoer-slotte, verouderde voltooiings, geoogde voltooiings, opgestapelde deskriptors en wagende deskriptors.
- `local_wake`: gee die `BareWake` terug wat na hierdie lus wys.

### Platform en topologie

- `BarePlatform<H>` implementeer `Platform`: `probe_topo` gee 'n enkelkern `BareTopo` terug, `new_driver` gebruik `H::default()` om die hake te konstrueer; boorde wat loopneemt-parameters benodig gebruik direk `BareDriver::new_on`.
- `BareTopo::with_core_cnt` konstrueer homogene vinnigheidskernels, `with_cpu_li` aanvaar die boord se eie prosesortabel; `pin_current` registreer die huidige kern, `pin_verify` verifieer die registrasie.
- `BareWake` implementeer `RemoteWake`: `wake` verhoog die wekkode en tref 'n inter-kern onderbreking; `wake_from_core` gebruik `sev` as die bronnekern die eienaarskern is.

### Foutelstelsel

Wanneer `fs` geaktiveer is, word `FsDriver` geïmplementeer; handvatseltipe is `BareFile`, en `Cap::direct_io` is waar.

- Oop, lees, skryf, sinkroniseer, lengte-aanpas, voor-toewys, toegangsvoorstel en sluit gaan almal deur die blok-insendingskoeer; buffers en pade word tot voltooiing deur die taak gehou.
- `file_stat` en `fs_stat` kopieer die `FileStat` wat die toestel terugskryf, uit die slot-resultaatbuffer; die resultaatbuffer is vas 128 bates.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` en `fs_sync_dir` vul slegs status terug.
- `fs_read_dir` gee `Unsupported` terug: gidsrekords het verslengte lêername; die vas-lengte deskriptor-ABI kan dit nie uitdruk nie; die boord benodig sy eie rekordformaat.

### Netwerk

Wanneer `net` geaktiveer is, word `NetDriver` geïmplementeer.

- `sock_open` verdeel gekoppelde sokkelnummers en dien beheer-deskriptors na die netwerk-insendingskoeer; opsiebite is in die `op`-module; `sock_adopt` verander 'n ongebonde handvatsel na 'n lus-eie `BareSock`.
- `buf_pool_new` gee `BareBufPool` terug en registreer blok-aantal en bates-per-blok; as blok-aantal of bates-per-blok nul is, word dit afgelaai. `ManagedBuf` is `Vec<u8>`.
- `sock_close` gaan deur die netwerk-voltooiingsring; na voltooiing word die handvatsel teruggegee.

### Waarneming

Wanneer `watch` geaktiveer is, word `WatchDriver` geïmplementeer.

- `dir_watch_open` stoor die pad en filterbites en laai 'n leë filter af; die boord roep `inject_dir_event` op die lusdraad na 'n gidsverandering aan, en die togter registreer die gebeurtenis en wek die ooreenstemkende taak.
- By waarneming-handvatsel-dissasiasie word sy eie gebeurtenisse en wagters verwyder; sonder uitdruklike `dir_watch_close` bly geen oorblyfsels nie.
- `dir_watch_next` neem alle gebeurtenisse vir daardie waarneming in een stap weg; by taak-kansellering word slegs wagters verwyder, gebeurtenisse bly nie oor nie.
- `dir_watch_close` is idempotent; gebeurtenisse na sluiting word weggegooi; latere wagte gee `Closed` terug.
- `proc_wait_exit` en `raw_fd_wait` gaan deur die netwerk-voltooiingsring en ontlei onderskeidelik uitstaptogstatus en gereedheidsvlag; as `proc` gelyktyds geaktiveer is en 'n hake gehang is, vra `proc_wait_exit` eers `BareProcHook::wait_exit`; as die hake `Unsupported` teruggee, val dit terug op die voltooiingsring.

### Domeinhakes

Domeinhakes word almal as `&'static dyn` binne die togter gestoor, gemonteer met `set_*_hook`, en `with_*_hook` keur die togter self in 'n ketting terug. Ongemonteerde hakes laat ooreenstemkende aanroepe `Unsupported` teruggee; `IoDriver::cap()` skrap die ooreenstemkende bit; `CAP`-konstantes weerspieël nog steeds compiletied-kenmerke.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` en `volume_info` ondersteun `FsBulkDirDriver`; `mount_list` verskaf die initiale foto vir montage-waarneming. Gidsrekords word direk deur die boordvlak se leë-alleen-volumelaag gegenereer, gaan nie deur blok-deskriptors nie.
- `MountWatchDriver` (`watch`): `mount_watch_open` saai 'n foto met die hake by die eerste oopmaak; die boord meld warm-stek met `inject_mount_event`, en die togter dateer die foto en wek wagtake. As een waarneming se opgehou meer as 8 is, word dit in 'n enkele `Overflow` saamgevat; die aanroeper moet `mount_list` herlees. Handvatsels dra 'n eienaarsidentifikasie; vir 'n ander togter word `InvalidInput` teruggegee.
- `BareShmHook` (`shm`): `shm_alloc` gee 'n direk-gekaarte basisadres en fisiese handvatsel uit die gereserveerde fisiese bladsiepoel terug; die togter verifieer lynopstelling en lengte; `BareShmRegion`-dissasiasie gee kwotasie terug via `shm_free`. Standaard lynopstelling 4 KiB, `shm_create_aligned` ondersteun tot 16 KiB; `shm_from_raw` oorneem 'n oorgedrae gebied via `shm_adopt`, en gee standaard `Unsupported` terug.
- `BareProcHook` (`proc`): `spawn` gee pid en standaardstroom-pype-handvatsels terug, `signal` lewer `ProcSignal`, `wait_exit` rapporteer `ProcExitStatus`; `proc_wait_status` bloot die uitstaptogstatus-navraag.
- `BareConsoleHook` (`tty`): `info` gee `TtyInfo` terug, `set_raw` gee die voor-skakel ruwe toestand terug; `BareRawGuard`-dissasiasie herstel presies daardie toestand en is veilig ingesluit. Die boord meld sleutel-druk, ophaalsleutel of venstergrootte-verandering met `inject_tty_event`, en `tty_next_event` wek wagtake.
- `BareSignalHook` (`signal`): die onderbrekingsbehandelaar stel slegs die atoombitkaart, en `take_pending` onlaai dit op die lus-kern; die togter registreer elke signaaltipe op die waarneming wat daarvoor gevra het en wek take, herhaalde signaale word gekombineer. `inject_signal`/`inject_signal_set` word deur die lusdraad direk gelewer. Waarneming-handvatsels verifieer ook eienaarskap; buite-handvatsels gee `InvalidInput` terug.

## Deskriptor-ABI

`BareSubmitItem` is 'n `#[repr(C)]` 12-veld deskriptor (sluit `_pad` uitdruklike vulveld in); `slot_key` van nul beteken slegs beheer-operasie, geen voltooiing-haling nie. Die `op`-module gee stabiele operasiekodes:

- Lêer-operasies 1 tot 16, netwerk-operasies 32 en 33, waarneming-operasies 48 en 49.
- `flag` dra oopopsies, sinkronisasievlak, toegangsvoorstel of gereedheidsgesigting; `handle` is 'n lêer-, sokkel-, waarneming- of proses-handvatsel; `off` en `arg0`, `arg1` dra afstand en bykomende skalaar; `addr` en `len` beskryf invoer, `out_addr` en `out_len` beskryf vas-lengte uitset.

`BareDoneItem` is 'n `#[repr(C)]` 16-bate rekord: `slot_key` wys terug na die slot, `res` is bataantal, handvatsel of negatiewe status, `flag` is gereedheid- of uitstaptogvlag. Negatiewe status word na `IoError` gemap; die oorspronklike kode word bewaar.

## Afhanklikhede en toestand

Afhang slegs van [hio_trait](https://crates.io/crates/hio_trait) en [hio_slab](https://crates.io/crates/hio_slab), albei met verstekken eienskappe uit.

Voltooi-slot-tabels hergebruik `hio_slab::PagedSlab` en `InFlightSlot`; sein-slotte hergebruik `SignalTable`; mount-, konsol- en gidsgebeurtenis-resies hergebruik `GenSlab` by `VecDeque`. Generasie-validasie en wekking-vervanging word dus slegs een keer in die gedeelde laag geïmplementeer; `no_std`- en `alloc`-beperkings bly ongewysig.
