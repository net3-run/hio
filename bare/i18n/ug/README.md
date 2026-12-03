# hio_bare

hio نىڭ bare-metal ۋە unikernel ئارقا سۇپىسى. ئۇ تاختاي دەرىجىلىك كود تەمىنلىگەن بىر `BarePlatHook` ئارقىلىق مەشغۇلات سىستېمىسى چاقىرىقلىرىنىڭ ئورنىنى ئالىدۇ: مونوتون سائەت، `sevl`/`wfe` قىسقا كۈتۈش، `wfi` ئۇزۇن ئۇخلاش ۋە يادرولار ئارا ئۈزۈش، شۇنداقلا بلوك ئۈسكۈنىسى بىلەن تور كارتىسى ئۈچۈن ئىككى تاماملىنىش ئۈزۈكى. توملارنى تىزىملاش، ئېسىشنى كۆزىتىش، ئورتاق ئىچكى ساقلىغۇچ، ۋەزىپە ئايرىۋېتىش، كونسول ۋە سىگنال قاتارلىق بۇ ساھە ئىقتىدارلىرى بولسا قىستۇرغىلى بولىدىغان ساھە قىسقۇچلىرى ئارقىلىق ئۇلىنىدۇ، بارلىق ئۈسكۈنىنى ئوخشاش بىر كۆرۈنمە يۈزگە قىستۇرۇشنىڭ ھاجىتى يوق.

Dériwche peqet `core` we `alloc` qa bagliq, `target_os = "none"` da bawasite tirnaq qilinishidu. Yollansha haliq tori terepitidin bashqurulidu: ishlash waqitida yollansha tiyimlikidin tewserlighüchlerni élip Qurulmini programmilaydu, Qurulma tamamlinighan qoshuqning tamamlinish haliqige `BareDoneItem` qayturidu, qoshuq peqet ayirmasiz, bloqloq qulupsiz uzuktureush terepitide molcherlerni ijra qilidu. Saha qoshuqliri malik yadrosida senhron ijra qilinidu, beshi qulupni qisqa waqit tutalidu, emma bloqloq yaki uyqugha kirimesliki kerek.

## Yadro ewzellikliri

- Ikki yollansha haliqi we ikki tamamlinish haliqi: bloq Qurulma we tor terepliri ayrim tiyimlikte sürülidu, beshi kod tiyimlik boyiche tewserlighüch alidu, uzuktureush terepiti sor küli boyiche tamamlinishni qayturidu.
- Ehtiyej boyiche ösüsh sor jetwili: dériwche qozghilishida sor baqitilmaydu, sigim birinchi yazish munasewitide betke asasen `sq_cap` üstü chakigiche ösüdu, sor adresi butun tewserlighüch hayat mudditide turaqliq saqlinidu.
- Nesil nomuri qayta ishlitishning aldini alidu: sor boptiqanda nesil nomuri ashidu, wezipe eks etse kichikken tamamlinish nesil nomuri toghrisiz bolghanliqi üchün qériq tamamlinish dep hesablinidu, qayta ishlitilgen sorge tegmeydu.
- نۆل يوقىتىش ئويغىتىشى: ئويغىتىش كودى بىلەن تاماملاش سانىنى بىر `AtomicU64` ئىچىگە سىقىپ، بىر قېتىملىق CAS بىلەن ئۇقتۇرۇشنى ئىگىلەپ ۋە ئەۋلادنى ئىلگىرى سۈرىدۇ؛ ئۇخلاشتىن بۇرۇن ئوخشاش تەنقىدىي رايوندا دەلىللەيدۇ، قىسقا ساقلاشتا `sevl`/`wfe`، ئۇزۇن ساقلاشتا `wfi` قوشۇپ يادرو ئارا ئۈزۈلۈشنى ئىشلىتىدۇ.
- Perpandikular alahidilikler: `fs`，`net`，`watch`，`shm`，`proc`，`tty`，`signal` her biri musteqil; bushushqa barlighiche yépiq, xaliqan birikme bilen `aarch64-unknown-none` we `x86_64-unknown-none` ga tirnaq qilinilidu.
- ئوچۇلۇش ساھە تالپانلىرى: `BareBlkVolumeHook`، `BareShmHook`، `BareProcHook`، `BareConsoleHook`، `BareSignalHook` `BareDriver::set_*_hook` ئارقىلىق ئۇلىنىدۇ؛ تالپان يوق بولسا مۇناسىۋەتلىك ئىمىزىنېل `Unsupported` قايتۇرىدۇ، `cap()` بۇ ئىمىزىنېلنىمۇ سىغىپ قويىدۇ.
- Qul maliket tekshürüshi: kurutush kuzitish we signal kuzitish qulliri malik belgisini élip yüridu، bashqa dériwchige berse `InvalidInput` qayturidu، tegüshsiz sorlerge xata tesir körsetmeydu.
- ئۆلچەملىك كۇتۇپخانىغا بېقىنمايدۇ: قوزغاتقۇچنىڭ ئىچكى خاتالىق تىپلىرى ئۈچۈن `Display` قولدا ئىشقا ئاشۇرۇلىدۇ ھەمدە ئۇلار `hio_trait::IoError` غا ئايلاندۇرۇلىدۇ، ئۈسكۈنىنىڭ ئەسلى ھالەت كودى ساقلىنىدۇ؛ ساھە قىسقۇچلىرى بىۋاسىتە `IoResult` قايتۇرىدۇ، ئاشكارا كۆرۈنمە يۈزلەر ئىچكى خاتالىق ساناش تىپىنى ئاشكارىلىمايدۇ.

## ئالاھىدىلىك دەرۋازىسى

| ئالاھىدىلىك نامى   | بىرگە ئېچىلىدۇ     | قوشۇلغان ئىقتىدار                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| سۈكۈتتە بوش   | يوق           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` ۋە `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | يوق           | `ShmDriver`、`BareShmRegion`、`BareShmHook` ۋە توغرىلىنىش تۇراقلىقلىرى                    |
| `proc`   | يوق           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` پەقەت قايتۇرۇپ ئىشلىتىلىدىغان سەكچە جەدۋىلى كېرەك بولىدىغان بۆلەكلەردىلا كىرگۈزۈلىدۇ؛ `shm` بىلەن `proc` پۈتۈنلەي دائىرە ئىلمەكلىرى ئۈستىدە ئۈستىگە ئېلىنىدۇ، بۇ تايىنىشنى كىرگۈزمەيدۇ.

## Hujjet yayilishi

| Hujjet                     | Mezmun                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modul élan qilish we échip intiferis.                                                 |
| `src/hook.rs`            | `BarePlatHook`، `BareDoneItem` we köchürgili bolidighan `BareNullHook`.           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`، تەسۋىرلىگۈچ تىزىقى ۋە ئېھتىياجغا قاراپ ئۆسىدىغان سەكچە جەدۋىلى. |
| `src/future.rs`          | Tamamlinishni kütidighan molcher wezipe: halit، muqim uzunluq netije، öqush buffiri we yazish buffiri.                 |
| `src/error.rs`           | Ichki xatalik türli we tamamlinish haliti dekid.                                         |
| `src/event_queue.rs`     | Kurutush، direktoriye we konsol ortash ishlitidighan waqa tiyimlikii.                                   |
| `src/op.rs`              | Tewserlighüch molcher kodi، tallash bitliri we tamamlinish belge bitliri.                                   |
| `src/fs.rs`              | `FsDriver` ijra we `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` ijra: topluq direktoriye we hajim uchuri.                           |
| `src/net.rs`             | `NetDriver` ijra، `BareSock`، `BareUnboundSock` we `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` ijra، `BareDirWatch` we direktoriye waqa tiyimlikii.                  |
| `src/mount.rs`           | `MountWatchDriver` ijra، `BareMountWatch` we qichqurma waqa tiyimlikii.         |
| `src/shm.rs`             | `ShmDriver` ijra we `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` ijra we axirlashish haliti sorushi.                               |
| `src/tty.rs`             | `TtyDriver` ijra، `BareRawGuard` we konsol waqa tiyimlikii.                  |
| `src/signal.rs`          | `SignalDriver` ijra، `BareSignal` we uzuktureush bit rismi yetkushi.                   |
| `tests/bare_sim.rs`      | Belgilengen simulatsiye: tamamlinish kirgüzüsh، yadro arasi uzuktureush، waqit tasqligi we eks.                         |
| `tests/bare_ext_sim.rs`  | Saha qoshuq simulatsiyisi: hajim tizimlitishi، kurutush، ortash bet، wezipe، konsol we signal.             |

## Ishlitish we intiferis

Beshi kod aldin qoshuqni ijra qilidu، andin dériwchining haliq torigha bériidu:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// بەلگە ھۇك قۇرۇلما: ھەر بىر ئۇسۇل ماس قاتتىق ئۈسكۈنىنى ئوقۇيدۇ ياكى ھەيدەيدۇ.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // بەلگە ۋاقىتقالتقۇچنى ئوقۇش
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev نى كۆچۈرۈش
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ئويغىلىش كودىنى قايتا تەكشۈرۈش، ئاندىن wfi ياكى hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // يادرودۇرۇم ئارا ئۈزۈكتۈرۈشنى كۆچۈرۈش
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // كۈتۈلگەن بلوك تاماملىنىشلىرىنى out_li غا يۆتكەش
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // كۈتۈلگەن تور تاماملىنىشلىرىنى out_li غا يۆتكەش
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ھالق تېرى ئالدى بىلەن ۋاقىتلىق ساقلىق تەسۋىرلىغۈچلەرنى چىقىرىدۇ، ئۇلار بىلەن قۇرۇلمىنى پروگراممىلايدۇ، ئاندىن تاماملىنىش ياكى يادرودۇرۇم ئارا ئويغىلىشنى كۈتىدۇ.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] بىلەن بلوك قۇرۇلمىنى پروگراممىلاش.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` qobul qilidu، beshi kod shu qoshuqning qulin uzuktureush kirgüzüsh üchün saqlap qalalaydu، haliq tori bolsa özide `Rc<BareDriver>` ni saqlap turidu.

### Dériwche

- `new` / `new_on`: `DriverCfg` boyiche dériwche we uyghilish quli qurush، logik processor bushushqa nol.
- `with_shared_hook`: Ortash qoshuq bilen dériwche qurush، beshi tereptin uzuktureush kirgush kirishini saqlap qelish üchün.
- `now_ns`: Beshi monotonik sa'atni öqush، bir waqitta `Clock` ni mu qana'atlanduridu.
- `flush_submit`: Waqitliq saqliq tewserlighüchlerni alishqa bolidighan yollansha tiyimlikige yötke؛ `submit_all` yalghan bolsa her qetim eng köpide 32 dane yötkeleydu.
- `drain_blk_submit_li` / `drain_net_submit_li`: Qurulma turi boyiche tewserlighüchlerni chiqirish، yazilghan sanini qayturidu.
- `submit_wait`: Aldin yollaydu، andin ikki tamamlinish halini boshthaydu؛ tamamlinish bolmisa waqit tasqligi boyiche qisqa kutush yaki `wfi` ga kiridu، yadro arasi uzuktureush bilen uyghitsun nol qayturidu.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: يولدا بولغان سەكچىلەر، كونا تاماملاشلار، ئەمەلدىن قالدۇرۇلغاندىن كېيىن تاماملاش ئارقىلىق قويۇپ بېرىلگەن يېتىم سەكچىلەر، ۋاقىتلىق ساقلانغان تەسۋىرلىگۈچلەر ۋە ئېلىنىدىغان تەسۋىرلىگۈچلەرنىڭ سانى.
- `local_wake`: Bu haliqqa élip baridighan `BareWake` qayturidu.
- `BareQueue` بلوك ئۈسكۈنىسى بىلەن تور تاپشۇرۇش تىزىقىنى پەرقلايدۇ؛ `slot_leak_cnt` ھەيدەرگۈچ يوقىتىلغاندا يەنىلا قايتۇرۇلمىغان سەكچە ئورۇنلىرىنى دوكلەيدۇ، تاختا دەرىجىلىك سىناقلار ئېقىپ كېتىشنى تەكشۈرۈشى ئۈچۈن.

### Patforma we topologiya

- `BarePlatform<H>` `Platform` ni ijra qilidu: `probe_topo` yekka yadro `BareTopo` qayturidu، `new_driver` `H::default()` bilen qoshuq qurush؛ ishlash waqti parametrleri kereklik bolghan beshiler bawasite `BareDriver::new_on` ishlaydu.
- `BareTopo::new` (ۋە `Default`) بىر يادرولۇق ئوخشاش قۇرۇلمىلىق ئىقتىدار توپولوگىيەسىنى قۇرىدۇ، `with_cpu_li` تاختىنىڭ ئۆزىدىكى بىر تەرەپ قىلغۇچ جەدۋىلىنى قوبۇل قىلىدۇ؛ `pin_current` نۆۋەتتىكى يادرونى خاتىرىلەيدۇ، `pin_verify` خاتىرىنى دەلىللەيدۇ.
- `BareWake` `RemoteWake` ni ijra qilidu: `wake` uyghilish kodini ashurup yadro arasi uzuktureushni köchürüdu، `wake_from_core` mense yadrosi malik yadro bolsa `sev` ni ishlaydu.

### Hujjet sistimisi

`fs` échip qiliq `FsDriver` ijra qilinidu، qul turi `BareFile`، `Cap::direct_io` haq.

- Échish، öqush، yazish، senhronlash، uzunluq tengshesh، aldin belgiles، wechur meslihiti we yepish barliqi bloq yollansha tiyimlikidin ötidu، buffer we yol tamamlinishtin burun wezipe terepitidin saqlinidu.
- `file_stat` we `fs_stat` Qurulma qayturghan `FileStat` ni sor netije buffuridin köchürüdu؛ netije buffuri muqim 128 beyit.
- `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename` we `fs_sync_dir` peqet halitqa qayturidu.
- `fs_read_dir` `Unsupported` qayturidu: direktoriye yazghuqliri özgeridighan uzunluqluq hujjet atini élip yüridu، muqim uzunluqluq tewserlighüch ABI bildürilelmeydu، beshi özining yazghuq formatini tallishi kerek.

### Tor

`net` échip qiliq `NetDriver` ijra qilinidu.

- `sock_open` topa socket nomurini taksimlep tor yollansha tiyimlikige kontrol tewserlighüch yollaydu، tallash bitliri `op` modulida؛ `sock_adopt` baglanmighan qulning haliq maliketide `BareSock` ga aylanduridu.
- `buf_pool_new` `BareBufPool` qayturidu، bölük sani we her bölük beyit sanini xatirileydu؛ bölük sani yaki her bölük beyit sanii nol bolsa ret qilinidu. `ManagedBuf` `Vec<u8>` dur.
- `sock_close` tor tamamlinish halinidin ötidu، tamamlinighan qosh qul qayturulidu.

### Kuzitish

`watch` échip qiliq `WatchDriver` ijra qilinidu.

- `dir_watch_open` yol we süzgüch bitlirini saqlaydu، bosh süzgüchni ret qilidu؛ beshi haliq toridin direktoriye özgerishini alghach `inject_dir_event` ni chaqiridu، dériwche waqini xatirileydu we mas wezipini uyghitidu.
- Kuzitish quli bosishanda özining waq we kutunqilirini tazilaydu، énip `dir_watch_close` qilinmimu qaldiqman bolmaydu.
- `dir_watch_next` bir qetimda shu kuzitishning barliq waqilirini alidu؛ wezipe eks bolsa peqet kutunqilirni tazilaydu، waqa qaldurmaydu.
- `dir_watch_close` idempotent، yepkandin keyingi waqiler tashlinidu، keyingi kütüsler `Closed` qayturidu.
- `proc_wait_exit` بىلەن `raw_fd_wait` تور تاماملاش ھالقىسىدىن ئۆتىدۇ، ئايرىم-ئايرىم ھالدا چېكىنىش ھالىتى بىلەن تەييارلىق بەلگىسىنى ئېچىپ بېرىدۇ؛ خام تەسۋىرلىگۈچ تىڭشاش تۇتقۇچىسى `BareRawHandle`. ئەگەر `proc` بىرلا ۋاقىتتا ئېچىلغان ۋە ئىلمەك ئورنىتىلغان بولسا، `proc_wait_exit` ئالدى بىلەن `BareProcHook::wait_exit` دىن سورايدۇ، ئىلمەك `Unsupported` نى قايتۇرغاندا تاماملاش ھالقىسىغا قايتىدۇ.

### Saha qoshuqliri

دائىرە ئىلمەكلىرىنىڭ ھەممىسى `&'static dyn` شەكلىدە ھەيدەرگۈچ ئىچىدە ساقلىنىدۇ، `set_*_hook` ئارقىلىق ئورنىتىلىدۇ. ئورنىتىلمىغان ئىلمەك مۇناسىۋەتلىك چاقىرىشنى `Unsupported` قايتۇرىدۇ، `IoDriver::cap()` مۇناسىۋەتلىك بىتنى تازىلايدۇ؛ `CAP` تۇراقلىقى يەنىلا كومپىيلىرىش مەزگىلىدىكى ئالاھىدىلىكنى ئەكس ئەتتۈرىدۇ. `BareNullHook` پلاتفورما ئىلمىكىنىڭ پۈتۈنلەي بوش ئەمەلگە ئاشۇرۇلۇشى بولۇپ، سىناق ۋە يەنىلا ئۈسكۈنىگە ئۇلانمىغان تاختا دەرىجىلىك قوزغىتىشقا ئىشلىتىلىدۇ.

- `BareBlkVolumeHook`（`fs`/`watch`）：`read_dir_bulk` we `volume_info` `FsBulkDirDriver` ni qollaydu؛ `mount_list` kurutush kuzitishke deslepiq körünishni beridu. Direktoriye yazghuqliri beshi peqet öqush hajim qewitidin hasil bolidu، bloq tewserlighüchtin ötmeydu.
- `MountWatchDriver`（`watch`）：`mount_watch_open` birinchi échip qiliq qoshuq bilen körünishni toplaaydu؛ beshi `inject_mount_event` bilen qichqurma waqilirini élan qilidu، dériwche körünishni yenilap kütiwatqan wezipini uyghitidu. Yekka kuzitish beshimi 8 din éship ketsa bir dene `Overflow` ga birleshtürülidu، chaqirghuchi `mount_list` ni qayta öqushi kerek. Qul malik belgisini élip yüridu، bashqa dériwchige birse `InvalidInput` qayturidu.
- `BareShmHook` (`shm`): `shm_alloc` ساقلاپ قويۇلغان فىزىكىلىق بەت كۆلچىكىدىن بىۋاسىتە خەرىتىلەش ئاساسىي ئادرېسى بىلەن فىزىكىلىق تۇتقۇچنى قايتۇرىدۇ؛ ھەيدەرگۈچ توغرىلىنىش بىلەن ئۇزۇنلۇقنى تەكشۈرىدۇ، `BareShmRegion` يوقىتىلغاندا `shm_free` ئارقىلىق كۋوتىنى قايتۇرىدۇ. سۈكۈتتىكى توغرىلىنىش 4 KiB (`BARE_SHM_ALIGN`)، `shm_create_aligned` 16 KiB غىچە قوللايدۇ (`BARE_SHM_ALIGN_MAX`)؛ `shm_from_raw` `shm_adopt` ئارقىلىق يۆتكەلگەن رايوننى ئۈستىگە ئالىدۇ، سۈكۈتتە `Unsupported` قايتۇرىدۇ.
- `BareProcHook`（`proc`）：`spawn` pid we standard aqim buruq qullirini qayturidu، `signal` `ProcSignal` yetküzülydu، `wait_exit` `ProcExitStatus` élan qilidu؛ `proc_wait_status` axirlashish haliti sorushini élan qilidu.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` نى قايتۇرىدۇ، `set_raw` ئالماشتۇرۇشتىن بۇرۇنقى خام ھالەتنى قايتۇرىدۇ؛ `BareRawGuard` يوقىتىلغاندا بۇ ھالەتنى دەل ئەسلىگە كەلتۈرىدۇ، بىخەتەر تەرتىپلىك قەۋەتلىنەلەيدۇ. تاختا `inject_tty_event` ئارقىلىق كۇنۇپكا بېسىش، توختىتىش كۇنۇپكىسى ياكى كۆزنەك چوڭلۇقى ئۆزگىرىشىنى مەلۇم قىلىدۇ، `tty_next_event` كۈتۈۋاتقان ۋەزىپىنى ئويغىتىدۇ؛ بىر قېتىملىق ۋەقە ئۈستى چېكى `BARE_TTY_EVENT_MAX`، ۋەقە تۈرى `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）：Uzuktureush bir qedemchi peqet atom rism bette belgini qoyidu، `take_pending` haliq yadrosida boshthaydu؛ dériwche her bir signalni uni sorighan kuzitishlerge xatirileydu we wezipini uyghitidu، köpeyghan signal birleshtürülidu. `inject_signal`/`inject_signal_set` haliq tori bawasite yetküzüshke intiferis beridu. Kuzitish qullirimu malik tekshürülidu، sirqi qul `InvalidInput` qayturidu.

## Tewserlighüch ABI

`BareSubmitItem` `#[repr(C)]` bolghan 12 maydanliq tewserlighüch (emmasi `_pad` eniq toldurush maydani bar)، `slot_key` nol bolsa peqet kontrol molcher ijra qilidu، tamamlinish yighilmaydu. `op` moduli turuqliq molcher kodlirini beridu:

- Hujjet molcherliri 1 din 16 ga، tor molcherliri 32 we 33، kuzitish molcherliri 48 we 49.
- `flag` échish tallashliri، senhronlashturush derijisi، wechur meslihiti yaki tayyarliq yönilishini élip tauridu؛ `handle` hujjet، socket، kuzitish yaki process quli؛ `off` we `arg0`، `arg1` offset we qoshumcha skalarni élip tauridu؛ `addr` we `len` kirishni bayan qilidu، `out_addr` we `out_len` muqim uzunluqluq chiqishni bayan qilidu.

`BareDoneItem` `#[repr(C)]` bolghan 16 beyitluq xatire: `slot_key` sorga qaytidu، `res` beyit sanii، qul yaki menpiy halit، `flag` tayyarliq yaki axirlashish belgisi. Menpiy halitler `IoError` ga xaritelinishidu، asli kod saqlinidu.

