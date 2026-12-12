# hio_bare

Bare-metal og unikernel-hlið hio. Hún notar `BarePlatHook`, sem borðskóði veitir, í stað kerfiskalla: einleit klukka, `sevl`/`wfe` stutt bið, `wfi` löng svefn og afbrota milli kjarna, ásamt tveimur kvittunarhringjum fyrir blokkatæki og netaflur. Sviðshæfni eins og skrautlistrún, uppsetningarhlustun, samnýtt minni, einangrun verkefna, stjórnborð og merkjar tengjast með útskiptanlegum sviðshegriðum, án þess að þurfi að kveisa öll tækin í sama viðmót.

Stýrir endurnýta aðeins `core` og `alloc`, og er hægt að koma beint í `target_os = "none"`. Innsending er enn stjórnuð af varahluta: keyrsla tekur lýsingargögn úr innsendingaröð og skipar tæki, tæki skilar `BareDoneItem` í lokið-hring hrekkjans þegar lokið, hrekkjinn sér eingöngu um afbrotshlið án úthlutunar og án þrengslekkja. Sviðshrekkjir framkvæmst samhæft á eigandakjarna, mega skammst stjórnstað haldið, en mega ekki þrengja eða svefnast.

## Kjarna eiginleikar

- Tveir innsendingaringar og tveir lokið-hringar: blokkatækja- og netskrifanir eru aðskildir í raðir, plátukóðandi tekur lýsingargögn samkvæmt raðum, afbrotshlið endur skila samkvæmt slóðarmarki.
- Slóðatöflur vaxa eftir þörf: stýrir hefur ekki áframúthlutað slóðir við upphaf, rýmð vex í síðum þegar fyrsta skrif gerist og nær `sq_cap` takmarki, slóðasnið eru stöðug í heila lýsingargagns lífsferli.
- Marki gegn endurnýting: slóðamerki eykst þegar slóða er losuð, seint lokið eftir verkefnis aflögun er skilgreint sem öldum lokið vegna merkis mismatch, trefur ekki endurnýta slóðu.
- Vekjan án taps: vekjunarauðkenni og lokningarfjöldi eru þjöppað í eitt `AtomicU64`, og með einni CAS-aðgerð er tilkynning eignuð og kynslóð færð áfram; fyrir svefn er staðfest í sama gagnrýna kafla, stutt bið notar `sevl`/`wfe`, löng bið notar `wfi` ásamt millikjarnarofum.
- Hornrétt eiginleikar: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` eru hverjir sína einir; sjálfgefin lögð, getur fengið beint í `aarch64-unknown-none` og `x86_64-unknown-none`.
- Plugguð sviðshorn: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` eru hengd í gegnum `BareDriver::set_*_hook`; þegar horn vantar skilar samsvarandi geta `Unsupported` og `cap()` slökkva einnig á samsvarandi getu.
- Handtakseignavottun: festing-vaktari og boð-vaktari handtak ber eigandamerki, gefið öðru stýri skilar `InvalidInput`, trefur ekki aðgerð ótengd slóðu.
- Ekkert treyst á staðlaða safn: stýrsleifar handskrifa `Display` fyrir innri villur og breyta þeim yfir í `hio_trait::IoError`, þar með upprunalegum ástandskóðum tækis varðveittum; sviðshegriðar skila beint `IoResult` og opin viðmót bera ekki fram innri villutölur.

## Eiginleikahlið

| Eiginleikanafn | Kveikir einnig á | Ný viðbótarhæfni |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Sjálfgefið tómt | Ekkert | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` og `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ekkert | `ShmDriver`, `BareShmRegion`, `BareShmHook` og samröðunarfastar |
| `proc` | Ekkert | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` er aðeins dregið inn í sneiðar sem þurfa endurvinnanlega hólfatöflu; `shm` og `proc` eru alfarið í höndum lénskróka og draga ekki inn þessa háð.

## Skrá uppdráttur

| Skrá                     | Innihald                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Hluta útboð og opinn gátt.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` og fær `BareNullHook`.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, lýsilyklaraðir og hólfatöflur sem stækka eftir þörfum. |
| `src/future.rs`          | Bið verkefni: stilla, fastlengd niðurstöð, les höfund og skrif höfund.                 |
| `src/error.rs`           | Innri villu flokkun og lokið stilla skýring.                                         |
| `src/event_queue.rs`     | Atburðaröð sameiginleg fyrir festing, skrá og stjórnborð.                                   |
| `src/op.rs`              | Lýsingargagns aðgerðatölur, valbjóða og lokið merki.                                   |
| `src/fs.rs`              | `FsDriver` framkvæmd og `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` framkvæmd: þýðiskrá og dragnaupplýsingar.                           |
| `src/net.rs`             | `NetDriver` framkvæmd, `BareSock`, `BareUnboundSock` og `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` framkvæmd, `BareDirWatch` og skrá atburðaröð.                  |
| `src/mount.rs`           | `MountWatchDriver` framkvæmd, `BareMountWatch` og heitt innsending atburðaröð.         |
| `src/shm.rs`             | `ShmDriver` framkvæmd og `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` framkvæmd og útgöngustöð skýring.                               |
| `src/tty.rs`             | `TtyDriver` framkvæmd, `BareRawGuard` og stjórnborð atburðaröð.                  |
| `src/signal.rs`          | `SignalDriver` framkvæmd, `BareSignal` og afbrotsbitamynd sending.                   |
| `tests/bare_sim.rs`      | Ákveðin hermun: lokið-innsprenging, millikjarna afbrot, tímaendalok og afpöntun.                         |
| `tests/bare_ext_sim.rs`  | Sviðshrekkjar hermun: útlitningur draagna, festing, sameiginlegar síður, verkefni, stjórnborð og boð.             |

## Notkun og gátt

Plátukóðandi skila fyrst hrekkjum, síðan láta stýri fara í varahlut:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Plátustig hrekkjaskelett: hver aðgerð les eða skipar viðeðandi gervisor.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lesa plátustig tímasemjur
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Hvetja sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Afturstaðfesta kvöskunarmarki, síðan wfi eða hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Hvetja millikjarna afbrot
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytja ólíðað blokk-lokið í out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytja ólíðað net-lokið í out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Varahlutur hreinsar fyrst geymdar lýsingar, skipar tækin með þeim, síðan bíður eftir lokið eða millikjarna kvöskun.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Nota item_li[..n] til að skipa blokkatæki.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` tekur `Arc<dyn BarePlatHook>`, plátukóðandi getur haldið handtaki sama hrekkis til afbrot-innsprengingar, en varahlutur heldur áfram `Rc<BareDriver>`.

### Stýrir

- `new` / `new_on`: skapar stýri og kvöskun handtak samkvæmt `DriverCfg`, lögleg vinnsla sjálfgefin núll.
- `with_shared_hook`: skapar stýri með sameiginlegum hrekk, auðveldar plátu síðu afbrot-innganga.
- `now_ns`: les plátustig einnhringsklukka, uppfyllir `Clock` samtímanlega.
- `flush_submit`: flytir geymdar lýsingar í þegar-tengja innsendingaröð; þegar `submit_all` er ósatt hverju skrefi 32 stök hámark.
- `drain_blk_submit_li` / `drain_net_submit_li`: tekur lýsingargögn samkvæmt tækjaslóð, skilar skráðri fjölda.
- `submit_wait`: sýnist fyrst, síðan hreinsa tvo lokið-hring; engum lokið eftir tímaendalokum stutt bið eða `wfi`, millikjarna afbrot kvöskun skilar núlli.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: fjöldi hólfa í flugi, úreltra lokninga, munaðarlausra atriða sem lokning losar eftir afturköllun, milligeymdra lýsilykla og lýsilykla sem bíða afhendingar.
- `local_wake`: skilar `BareWake` sem bendir í þennan varahlut.
- `BareQueue` greinir milli sendingarrada blokktækja og nets; `slot_leak_cnt` tilkynnir hólf sem enn hafa ekki verið skiluð þegar drifinu er eytt, svo borðpróf geti kannað leka.

### Plátustig og uppbygging

- `BarePlatform<H>` framkvæmir `Platform`: `probe_topo` skilar einkjarna `BareTopo`, `new_driver` skapar hrekk með `H::default()`; plátur sem þarfnast rannakveðja nota beint `BareDriver::new_on`.
- `BareTopo::new` (og `Default`) smíðar einsleita afkastatopology fyrir einn kjarna, `with_cpu_li` tekur við örgjörvatöflu sem fylgir borðinu; `pin_current` skráir núverandi kjarna, `pin_verify` staðfestir skráninguna.
- `BareWake` framkvæmir `RemoteWake`: `wake` eykur kvöskunarmarki og hvetur millikjarna afbrot, `wake_from_core` nota `sev` þegar upprunakjarni er eigandakjarni.

### Skráarkerfi

Þegar `fs` er virkjað framkvæmir `FsDriver`, handtakstegund `BareFile`, `Cap::direct_io` sannur.

- Opna, lesa, skrifa, samhæfa, stilla lengd, áframúthluta, aðgangsráð og loka fara í blokk-innsendingaröð, höfundar og slóðir heldur verkefni áður en lokið.
- `file_stat` og `fs_stat` afrita tæki skráð `FileStat` úr slóð niðurstöðuhöfund; niðurstöðuhöfund fastsettur 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` og `fs_sync_dir` skila eingöngu stöðu.
- `fs_read_dir` skilar `Unsupported`: skráir með breytilegri lengd nafni, fastlengd lýsingargagns ABI getur ekki talað um, pláta þarf eigin skrárform.

### Net

Þegar `net` er virkjað framkvæmir `NetDriver`.

- `sock_open` skiptir samskiptahluta tölum og sendir stjórnarlýsingargagn í net-innsendingaröð, valbjóða sjá `op` hluta; `sock_adopt` breytir óbundnu handtaki í varahlut eigandi `BareSock`.
- `buf_pool_new` skilar `BareBufPool`, skrá fjölda bitastaka og bytes á hvorn; fjöldi bitastaka eða bytes á hvorn núll hafnað. `ManagedBuf` er `Vec<u8>`.
- `sock_close` fer í net-lokið-hring, handtaki skilað eftir lokið.

### Vaktari

Þegar `watch` er virkjað framkvæmir `WatchDriver`.

- `dir_watch_open` geymir slóð og síunarbyta, hafnar tómari síunar; pláta kallar `inject_dir_event` þegar skráarbreyting kemur í varahlut, stýrir festir atburð og vekur viðeðandi verkefni.
- Vaktari handtak úthluta hreinsar sína eigin atburði og bíða, án sértakna `dir_watch_close` eftir ekki.
- `dir_watch_next` einu skrefi tekur alla atburði þessa vaktararar; verkefni aflögun hreinsar eingöngu bíða, eftir ekki atburði.
- `dir_watch_close` samhverf, atburðir eftir lokuðu töpuðir, seinni bið skilar `Closed`.
- `proc_wait_exit` og `raw_fd_wait` fara um netlokningahring, og afkóða hvort fyrir sig útstöðustöðu og tilbúiðmerki; hlustunarhandfang fyrir hráa lýsilykla er `BareRawHandle`. Ef `proc` er virkt á sama tíma og krókur er uppsettur, spyr `proc_wait_exit` fyrst `BareProcHook::wait_exit`, og þegar krókurinn skilar `Unsupported` er fallið aftur á lokningahringinn.

### Sviðshrekkjir

Lénskrókar eru allir geymdir í drifinu sem `&'static dyn` og eru uppsettir með `set_*_hook`. Óuppsettir krókar láta viðkomandi kall skila `Unsupported`, og `IoDriver::cap()` hreinsar viðkomandi bita; `CAP` fastinn endurspeglar enn eiginleika frá þýðingartíma. `BareNullHook` er tóm útfærsla fyrir alla platfarmskróka, ætluð prófum og borðræsingum sem hafa ekki enn tengst vélbúnaði.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` og `volume_info` styðja `FsBulkDirDriver`; `mount_list` veitir festing-vaktari upprunalega myndsætu. Skráir fram af plátustig óskrifanlegum dragna lag, fer ekki í blokk-lýsingargagn.
- `MountWatchDriver` (`watch`): `mount_watch_open` fyrsta opnun festir myndsætu með hrekki; pláta tilkynnir heitt innsending með `inject_mount_event`, stýrir uppfærir myndsætu og vekur bíða verkefni. Einn vaktari birgð yfir 8 stök teygjir í eitt `Overflow`, kallar á að lesa `mount_list` aftur. Handtak ber eigandamerki, gefið öðru stýri skilar `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` skilar beinu vörpunargrunni og líkamlegu handfangi úr varðveittum laugum líkamlegra síðna; drifið staðfestir samröðun og lengd, og `BareShmRegion` skilar kvótanum með `shm_free` við eyðingu. Sjálfgefin samröðun er 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` styður allt að 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` tekur yfir flutt svæði með `shm_adopt`, en sjálfgefið er að skila `Unsupported`.
- `BareProcHook` (`proc`): `spawn` skilar pid og staðlaður straumur handtak, `signal` sendir `ProcSignal`, `wait_exit` tilkynnir `ProcExitStatus`; `proc_wait_status` sýnir útgöngustöð skýring.
- `BareConsoleHook` (`tty`): `info` skilar `TtyInfo`, `set_raw` skilar hrástöðunni fyrir skiptinguna; `BareRawGuard` endurheimtir þá stöðu nákvæmlega við eyðingu og má nota það á öruggan hátt í hreiðri. Borðið notar `inject_tty_event` til að tilkynna lyklapressur, stöðvunarhnappa eða breytingar á gluggastærð, og `tty_next_event` vekur biðverkefni; hámark fyrir hvern atburð er `BARE_TTY_EVENT_MAX`, atburðagerðir eru `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): Afbrotsstýrir setur eingöngu atómík bitamynd, `take_pending` hreinsar á varahlut kjarna; stýrir festur hvert boð í vaktara sem bað um það og vekur verkefni, endurtekning boð sameinuð. `inject_signal`/`inject_signal_set` til varahlut beint sending. Vaktari handtak sannreyði eigandamerki einnig, ytri handtak skilar `InvalidInput`.

## Lýsingargagn ABI

`BareSubmitItem` er `#[repr(C)]` 12 rekur lýsingargagn (með `_pad` sýnileg fylling), `slot_key` núll merkir eingöngu stjórn, endurnýta ekki lokið. `op` hluti gefur stöðugar aðgerðatölur:

- Skrá aðgerðir 1 til 16, net aðgerðir 32 og 33, vaktari aðgerðir 48 og 49.
- `flag` ber opnunarmöguleika, samhæfingarstig, aðgangsráð eða reiðubúnaðarstefna; `handle` er skrá, samskiptahlut, vaktari eða ferli handtak; `off` og `arg0`, `arg1` bera afvik og auka skalar; `addr` og `len` lýsa inntak, `out_addr` og `out_len` lýsa fastlengd úttak.

`BareDoneItem` er `#[repr(C)]` 16 bytes skrá: `slot_key` bendir aftur í slóðu, `res` er bytefjöldi, handtak eða neikvæð stöð, `flag` er reiðubúnað eða útgöngumerki. Neikvæð stöð myndað í `IoError`, upprunalegur tölumerki varðveittur.

