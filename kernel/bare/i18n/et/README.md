# hio_bare

hio paljase metalli ja unikerneli tagaplaat. See asendab operatsissüsteemi süsteemikõned plaatatasandi koodi poolt pakutava `BarePlatHook` objektiga: monotoonine kell, `sevl`/`wfe` lühike ootus, `wfi` pikk uni ja tuumadevahelised katkeused, ning kaks lõpetusrõngast blokkseadmete ja võrgukaartide jaoks. Mahtude loendamine, monteerimise jälgimine, jagatud mälum, ülesannete eraldus, konsool ja signaalid – need valdkonna funktsioonid ühendatakse sisestatavate valdkonna kinkide kaudu, ilma et peaksid sundima kõiki seadmeid ühte liidesse.

Draiver sõltub ainult `core`-st ja `alloc`-st ning koostatakse otse `target_os = "none"`-l. Edastamist juhib endiselt tsükliline lõik: rakenda aja käigus võetakse edastamisjärjestustest kirjeldused ja programmeeritakse seade; seadme lõppemisel täidetakse hooki lõpuletmisringi `BareDoneItem`-ga. Hook teeb ainult katkestusküljelisi operatsioone, mis ei alda mällu ega blokeeri lukke. Ala-hookid käivituvad omaniku tuumas sünkroonselt, võivad lühikeseks pida plaaditaseme lukku, kuid ei tohi blokeerida ega magada.

## Põhimärksõnad

- Kaks edastusringi ja kaks lõpuletmisringi: blokkseadme ja võrgupäringud on eraldi järjestuses; plaaditasemel kood võtab kirjeldusi järjekorra järgi ja katkestuskülg täidab lõpuletemist sloti võtmega.
- Sloti tabel kasvab vajadusel: draiveri käivitamisel pole slotte reserveeritud; maht kasvab esimese kirjutamise järgi lehekülje kaupa kuni `sq_cap` ülemmargini; sloti aadress püsib stabiilse kogu kirjelduse elutsükli vältel.
- Kood kaitseb korduskasutamise eest: sloti vabastamisel suureneb kood; ülesande tühistamise järel hilinenud lõpuletemine, mille kood ei klapita, loetakse vananenud lõpuletmiseks ja ei suunda taaskasutatud sloti.
- Kadudeta äratamine: äratamise põlvkond ja valmimiste loendur on pakitud ühte `AtomicU64`-sse; ühe CAS-iga omandatakse teade ja edendatakse põlvkonda; enne uinumist kontrollitakse samas kriitilises piirkonnas; lühikesel ootusel kasutatakse `sevl`/`wfe`-d, pikal ootusel `wfi`-d koos tuumadevahelise katkestusega.
- Ortogonaalsed omadused: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` on igaüks sõltumatu; vaikimisi on kõik sulgunud, neid saab suvaliselt kombineerida ja koostada `aarch64-unknown-none`-le ning `x86_64-unknown-none`-le.
- Pistatavad domeenikonksud: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` paigaldatakse meetodi `BareDriver::set_*_hook` kaudu; kui konks puudub, tagastab vastav võimekus `Unsupported` ja `cap()` lülitab seejärel selle võimekuse välja.
- Käibete omaniku kontroll: kinnituskinnitus- ja signaalikinnitus-käibelid kannavad omaniku tähist; kui neid antakse teise draiveri kasutada, tagastatakse `InvalidInput` ja mitteseotud slotte ei puuduta.
- Sõltuvusi standardraamatukogust pole: draiveri sisemised vead realizeerivad käsitsi kirjutatud `Display` ja teisendatakse `hio_trait::IoError`-iks, säilitades seadme algse olekukoodi; valdkonna kinkidest tagastatakse otse `IoResult`, avalik liides ei paljasta sisemisi veaenumereatsioone.

## Funktsioonilülitid

| Funktsiooni nimi | Kaasab | Lisanduv võimekus |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Vaikimisi tühi | Puudub | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` ja `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | Puudub           | `ShmDriver`, `BareShmRegion`, `BareShmHook` ja joonduskonstandid                    |
| `proc`   | Puudub           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` tuuakse sisse ainult lõikudes, mis vajavad taaskasutatavat pesatabelit; `shm` ja `proc` toetuvad täielikult domeenikonksudele ega too seda sõltuvust sisse.

## Failide paigutus

| Fail                     | Sisaldus                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moodulite eksport ja avalik liides.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` ja portitiivne `BareNullHook`.        |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorite järjekord ja nõudmisel kasvav pesatabel. |
| `src/future.rs`          | Lõpuletemist ootavad operatsioonitaskud: olek, fikse pikkusega tulemus, lugemispufer ja kirjutamispuffer. |
| `src/error.rs`           | Sisetu veaklassifitseerimine ja lõpuletmisoleku dekodeerimine.       |
| `src/event_queue.rs`     | Sündmuste järjekord, mida jagavad kinnitus, kaust ja konsool.        |
| `src/op.rs`              | Kirjelduse operatsioonikoodid, valikubidid ja lõpuletmislipud.       |
| `src/fs.rs`              | `FsDriver`i implementatsioon ja `BareFile`.                           |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`i implementatsioon: masskausta- ja kettainfo.        |
| `src/net.rs`             | `NetDriver`i implementatsioon, `BareSock`, `BareUnboundSock` ja `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver`i implementatsioon, `BareDirWatch` ja kausta sündmuste järjekord. |
| `src/mount.rs`           | `MountWatchDriver`i implementatsioon, `BareMountWatch` ja kuumplugimise sündmuste järjekord. |
| `src/shm.rs`             | `ShmDriver`i implementatsioon ja `BareShmRegion`.                    |
| `src/proc.rs`            | `ProcSpawnDriver`i implementatsioon ja väljumisoleku päring.         |
| `src/tty.rs`             | `TtyDriver`i implementatsioon, `BareRawGuard` ja konsooli sündmuste järjekord. |
| `src/signal.rs`          | `SignalDriver`i implementatsioon, `BareSignal` ja katkestusbitardi edastamine. |
| `tests/bare_sim.rs`      | Deterministlik simulatsioon: lõpuletemise sisseviimine, tuumavaheline katkestus, aja lõpp ja tühistamine. |
| `tests/bare_ext_sim.rs`  | Ala-hookide simulatsioon: ketaste nimekiri, kinnitus, jagatud lehekülg, ülesanne, konsool ja signaalid. |

## Kasutamine ja liides

Plaatitasemel kood implementeerib kõigepealt hooki, seejärel annab draiveri tsüklilisele lõigule:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Plaatitaseme hooki luure: iga meetod lugemist või juhib vastavat riistvara.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Loeb plaaditasemel taimeri
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Läkitse sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Kontrolli uuesti äratamiskoodi, seejärel wfi või hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Läkitse tuumavahelist katkestust
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Tooda ootavad bloki lõpuletmised out_li-sse
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Tooda ootavad võrgu lõpuletmised out_li-sse
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Tsükliline lõik toodab kõigepealt ajutiseks hoitud kirjeldused, programmeerib nendega seadeid, seejärel ootab lõpuletemist või tuumaülesekset äratamist.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmeeri blokkseade item_li[..n] abil.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` vastu võtab `Arc<dyn BarePlatHook>`-i; plaaditasemel kood võib hoida sama hooki käibet katkestuste sisseviimiseks, samal ajal kui tsükliline lõik hoiab endiselt `Rc<BareDriver>`-i.

### Draiver

- `new` / `new_on`: loob `DriverCfg`-i põhjal draiveri ja äratamiskäibel; loogiline protsessor on vaikimisi null.
- `with_shared_hook`: loob draiveri jagatud hookiga, et plaaditasemel poolel on võimalik hoida katkestuse sisseseisupunkti.
- `now_ns`: loeb plaaditasemel monotoonset kella; rahuldab korraga `Clock`-i.
- `flush_submit`: toodab ajutiseks hoitud kirjeldused kättesaadavasse edastamisjärjestusse; kui `submit_all` on valed, toodetakse korraga maksimaalselt 32 kirjet.
- `drain_blk_submit_li` / `drain_net_submit_li`: võtab kirjeldused seadme kaupa välja; tagastab kirjutatud kirjetuste arvu.
- `submit_wait`: kõigepealt edastab, seejärel tühjendab kaks lõpuletmisringi; kui lõpuletemist ei ole, siirduv aja lõppu lühike ootus või `wfi`; tuumavahelisest katkestusest ärates tagastab nulli.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: töös olevate pesade, vananenud valmimiste, pärast tühistamist valmimise poolt vabastatud orvude, vahepuhverdatud deskriptorite ja ülesvõtmist ootavate deskriptorite loendur.
- `local_wake`: tagastab sellele tsüklile suunatud `BareWake`-i.
- `BareQueue` eristab plokkseadme ja võrgu esitamisjärjekordi; `slot_leak_cnt` raporteerib pesad, mis on draiveri hävitamise ajaks veel tagastamata, et plaaditestid saaksid lekkeid kontrollida.

### Platvorm ja topoloogia

- `BarePlatform<H>` implementeerib `Platform`-i: `probe_topo` tagastab ühe tuumaga `BareTopo`-de; `new_driver` konstrueerib hooki `H::default()`-iga; plaadid, mis vajavad rakenda aja parameetreid, kasutavad otse `BareDriver::new_on`-i.
- `BareTopo::new` (ja `Default`) konstrueerib ühetuumalise homogeense jõudlustopoloogia, `with_cpu_li` võtab vastu plaadi enda protsessoritabeli; `pin_current` salvestab praeguse tuuma, `pin_verify` kontrollib salvestust.
- `BareWake` implementeerib `RemoteWake`-i: `wake` suurendab äratamiskoodi ja läkitse tuumavahelise katkestuse; `wake_from_core` kasutab allikatuuma ja omaniktuuma kattudes `sev`-i.

### Failisüsteem

Kui `fs` on lubatud, implementeeritakse `FsDriver`-i; käibel tüüp on `BareFile` ja `Cap::direct_io` on tõene.

- Ava, lugemine, kirjutamine, sünkroonimine, pikkuse muutmine, eelvarumine, ligipääsu soovitus ja sulgemine läbivad kõik bloki edastamisjärjekorda; pufrid ja teed on kuni lõpuletmiseni ülesande käes.
- `file_stat` ja `fs_stat` kopeerivad seadme tagasikirjutatud `FileStat`-i sloti tulemuse pufrist; tulemuse pufer on fikse 128 baiti.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ja `fs_sync_dir` täidavad ainult oleku.
- `fs_read_dir` tagastab `Unsupported`-i: kausta kirjed kannavad muutuva pikkusega failinimeid, mida fikse pikkusega kirjelduse ABI ei suuda esitada; plaat peab kasutama oma kirjeformatti.

### Võrk

Kui `net` on lubatud, implementeeritakse `NetDriver`-i.

- `sock_open` jagab soketi numbrid ja edastab võrgu edastamisjärjestusse juhtimiskirjelduse; valikubite leiab `op` moodulis; `sock_adopt` teisendab liitmata käibel tsüklile kuuluva `BareSock`-iks.
- `buf_pool_new` tagastab `BareBufPool`-i, salvestades jagude arvu ja baite iga jühe kohta; kui jagude arv või baite arv iga jühe kohta on null, keeldutakse. `ManagedBuf` on `Vec<u8>`.
- `sock_close` läbib võrgu lõpuletmisringi; lõpuletemisel tagastatakse käibel.

### Kuulaja

Kui `watch` on lubatud, implementeeritakse `WatchDriver`-i.

- `dir_watch_open` salvestab teed ja filtribiteid, keeldudes tühja filtri vastu; kui plaat tuvastab tsüklilisel lõigul kausta muutuse, kutsub ta `inject_dir_event`-i; draiver lukustab sündmuse ja äratab vastava ülesande.
- Kuulaja käibel purunemisel kustutatakse tema sündmused ja ootajad; kui `dir_watch_close`-i ei kutsuta, ei jää see samuti alles.
- `dir_watch_next` võtab korraga kogu kuulaja sündmused; ülesande tühistamisel kustutatakse ainult ootajad, sündmused ei jää alles.
- `dir_watch_close` on idempotentne; sulgemise järgselt sündmused heitakse välja, edasine ootamine tagastab `Closed`-i.
- `proc_wait_exit` ja `raw_fd_wait` kasutavad võrgu valmimisrõngast, dekodeerides vastavalt väljumisoleku ja valmisolekumärgi; toore deskriptori kuulamiskäepide on `BareRawHandle`. Kui samal ajal on lubatud `proc` ja konks on paigaldatud, küsib `proc_wait_exit` esmalt `BareProcHook::wait_exit`-lt; kui konks tagastab `Unsupported`, taandub see valmimisrõngale.

### Ala-hookid

Domeenikonksud hoitakse draiveris kujul `&'static dyn` ja paigaldatakse `set_*_hook` abil. Paigaldamata konksud panevad vastava kutse tagastama `Unsupported`, `IoDriver::cap()` kustutab vastava biti; `CAP` konstant peegeldab endiselt kompileerimisaegseid funktsioone. `BareNullHook` on platvormikonksude täiesti tühi implementatsioon, mõeldud testidele ja plaadi käivitamiseks, kus riistvara pole veel ühendatud.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ja `volume_info` toetavad `FsBulkDirDriver`-i; `mount_list` pakub kinnituskinnitus-le algse snapshots. Kausta kirjed toodetakse plaaditasemel loetu ketta kihist otse, mitte läbi blokkkirjelduse.
- `MountWatchDriver` (`watch`): `mount_watch_open` kasutab esimesel avamisel hooki snapshots seemikule; plaat teatab `inject_mount_event`-iga kuumeplugimist, draiver uuendab snapshots-i ja äratab ootavaid ülesandeid. Kui ühe kuulaja ootuses on üle 8 sündmust, volditakse need üheks `Overflow`-iks; kutsuja peaks lugema `mount_list`-i uuesti. Käibel kannab omaniku tähist; teise draiveri käsile andmine tagastab `InvalidInput`-i.
- `BareShmHook` (`shm`): `shm_alloc` tagastab reserveeritud füüsiliste lehtede basseinist otsese vastenduse baasaadressi ja füüsilise käepideme; draiver kontrollib joondust ja pikkust, `BareShmRegion` tagastab destruktoris kvoodi `shm_free` kaudu. Vaikimisi joondus on 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` toetab kuni 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` võtab `shm_adopt` kaudu üle juba üle kantud piirkonna, vaikimisi tagastab `Unsupported`.
- `BareProcHook` (`proc`): `spawn` tagastab pid-i ja standardvoogude kanali käibel; `signal` edastab `ProcSignal`-i; `wait_exit` teatab `ProcExitStatus`-t; `proc_wait_status` pakub väljumisoleku päringut.
- `BareConsoleHook` (`tty`): `info` tagastab `TtyInfo`, `set_raw` tagastab enne lülitamist olnud toore oleku; `BareRawGuard` taastab selle oleku destruktoris täpselt ja seda saab turvaliselt pesastada. Plaat kasutab `inject_tty_event`-i, et teatada klahvivajutustest, katkestusklahvist või akna suuruse muutustest; `tty_next_event` äratab ootava ülesande; ühe sündmuse ülempiir on `BARE_TTY_EVENT_MAX`, sündmuse tüüp on `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): katkestuse käitaja seab ainult aatomse bitardi; `take_pending` tühjendab selle tsükli tuumas; draiver lukustab iga signaali kuulajale, kes selle nõudis, ja äratab ülesande – korduvad signaalid liidetakse. `inject_signal`/`inject_signal_set` võimaldavad tsüklilisel lõigul signaale otse edastada. Kuulaja käibel kontrollitakse samuti omanikku; väline käibel tagastab `InvalidInput`-i.

## Kirjelduse ABI

`BareSubmitItem` on `#[repr(C)]` 12 väljaga kirjeldus (sealhulga `_pad` eksplicit täide väljaga); `slot_key` nulliga tähistab ainult juhtimist, ilma lõpuletemise kogumiseta. `op` moodul annab stabiilsed operatsioonikoodid:

- Failioperatsioonid 1–16, võrguoperatsioonid 32 ja 33, kuulaja operatsioonid 48 ja 49.
- `flag` kannab avamisvalikuid, sünkroonimise taset, ligipääsu soovitust või valmisuse suunda; `handle` on faili, soketi, kuulaja või protsessi käibel; `off` koos `arg0`-ga ja `arg1`-ga kannavad nihket ja lisaskalaare; `addr` ja `len` kirjeldavad sisendit, `out_addr` ja `out_len` kirjeldavad fikse pikkusega väljundit.

`BareDoneItem` on `#[repr(C)]` 16-baitne kirje: `slot_key` viitab tagasi slotile; `res` on baitide arv, käibel või negatiivne olek; `flag` on valmisuse või väljumise lipp. Negatiivne olek kaardistatakse `IoError`-ile, algne kood säilitatakse.

