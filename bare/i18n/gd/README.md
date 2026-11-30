# hio_bare

Cùlaide meatail-ghlan is unikernel airson hio. Bidh e a' cleachdadh `BarePlatHook` a tha còd ìre-bhòird a' toirt seachad an àite gairmichean siostam-òperaid: cloc aon-ghnàthach, feitheamh goirid `sevl`/`wfe`, cadal fada `wfi` is crìonaidhean eadar-nuairiche, a bharr dà fhàillde crìochnaidh airson uidheaman bloca is càrtaichean lìonra. Tha comasan raointe leithid lìstinn tomhasan, leantainn ceanglachaidh, cuimhne cho-roinnte, eura-eadalraidh obair, consabal is comhaidhean air an cur a-steach tro chrocan raointe faoinneach, gun feum gach uidheam a phasgadh a-steach aon eadar-aghaidh.

Tha an draibhear a' cunntadh air `core` is `alloc` a-mhàin, 's e gu bheil e a' togail gu tur air `target_os = "none"`. Tha an tasgadh fhathast fo smachd an snàithne cearclach: aig àm ruith, gheibhear deasbadan bho chuid tasgaidh is prògramas uidheaman, nuair a bhios an t-uidheam deiseil, cuirtear `BareDoneItem` air ais ann am raon crìochnaidh an shlaid, bidh an slat a' dèanamh obair air an taobh earrain gun roinn, gun bhloigean gèilleadh. Bidh slatan roinnean a' ruith gu sioncronach air an dual a' ghabhail, 's urrainn dhaibh geàrr-dhùbhal a ghlèidheadh gu gairid air an ùra, ach chan urrainn dhaibh stad no cadal.

## Prìomh shònraidean

- Dà raon tasgaidh is dà raon crìochnaidh: bidh iarrtasan blàr is lìonra air an cuideamachadh fa leth, bidh an còd-ùra a' gabhail deasbadan a rèir an cuideim, bidh an taobh earrain a' lìonadh a-rìribh a rèir iuchair a' chlaid.
- Leudachadh tabaidh slotan a rèir feum: chan eil slotan air an sgaradh nuair a thòisicheas an draibhear, bidh comas a' leudachadh le duilleag aig a' chiad sgrìobhadh gus `sq_cap` sa mhòd, bidh seòladh a' chlaid seasmhach airson fad-beatha an deasbaid.
- Dìon an aghaidh ath-cheangail: nuair a bhios clat air a leigeil ma sgaoil, bidh a' charabaid a' meudachadh; bidh crìochnaidh an-ùine às deidh tasgadh a chur dheth air a chunntadh mar chrìochnaidh seann-mhòr air sgàth nach eil a' charabaid a' freagairt, chan eil i a' bualadh clat ath-cheangailte.
- Dùsgadh gun chall: mus cadal, anns an aon sgìne sgìth, dearbhaich e carabaid a' dhùsgaidh is àireamh nan crìochnaidhean, feitheamh giorra le `sevl`/`wfe`, feitheamh fada le `wfi` is earrann eadar-dhualain.
- Featan ortagonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` fa leth; air falbh gu dearbhaidh, faodar iad a chur an taca ri chèile is an togail gu `aarch64-unknown-none` is `x86_64-unknown-none`.
- Slatan roinnean plugable: tha `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` air an ceangal le `BareDriver::set_*_hook` (no `with_*_hook`); nuair a tha slat a dhìth, bidh an comas co-fhreagarrach a' tilleadh `Unsupported`, is bidh `cap()` a' cur dheth an comas sin cuideachd.
- Dearbhadh seilbh cheàrn: bidh ceàrn leasach cuir-rèidh is leasach comharra a' giùlan comharradh an duala, nuair a chuirear ri draibhear eile, till `InvalidInput`, chan eil e a' dèanamh mearachd air slotan neo-chòrr.
- Gun tuairm leabhar-lìn stannardach: tha mearachdan inntearnata dràibhearan a' cur an gnìomh `Display` le làimh is a' tionndadh gu `hio_trait::IoError`, a' cumail còd staid thùsail an uidheim; bidh crocan raointe a' tilleadh `IoResult` dìreach, chan eil eadar-aghaidhean phoblach a' nochdadh enum mearachdan inntearnata.

## Craobhadh faidhealan

| Faidhle                    | Susbaint                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Easportadh mòdeilean is earrann phoblach.                           |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` is `BareNullHook` a ghabhas a ghluasad. |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` is tabail slotan. |
| `src/future.rs`          | Tasgadh feumail: staidh, toradh fad-cheangal, buhail leugh is buhail sgrìobh. |
| `src/error.rs`           | Seòrsaich mearachd a-staigh is codeadh staidh crìochnaidh.          |
| `src/event_queue.rs`     | Cuideam tachartasan air a chleachdadh le cuir-rèidh, roinn is consal. |
| `src/op.rs`              | Còdan-obrach deasbaidh, bitted roghainn is bitted comharra crìochnaidh. |
| `src/fs.rs`              | Cur an gnìomh `FsDriver` is `BareFile`.                              |
| `src/fs_bulk.rs`         | Cur an gnìomh `FsBulkDirDriver`: roinnean is fiosrachadh cèile ann an batcha. |
| `src/net.rs`             | Cur an gnìomh `NetDriver`, `BareSock`, `BareUnboundSock` is `BareBufPool`. |
| `src/watch.rs`           | Cur an gnìomh `WatchDriver`, `BareDirWatch` is cuideam tachartasan roinne. |
| `src/mount.rs`           | Cur an gnìomh `MountWatchDriver`, `BareMountWatch` is cuideam tachartasan teothachd-plugable. |
| `src/shm.rs`             | Cur an gnìomh `ShmDriver` is `BareShmRegion`.                        |
| `src/proc.rs`            | Cur an gnìomh `ProcSpawnDriver` is rannsachadh staidh falbh.         |
| `src/tty.rs`             | Cur an gnìomh `TtyDriver`, `BareRawGuard` is cuideam tachartasan consal. |
| `src/signal.rs`          | Cur an gnìomh `SignalDriver`, `BareSignal` is lìbhrigeadh bitmap earrain. |
| `tests/bare_sim.rs`      | Simulation dearbhach: seachdadh crìochnaidh, earrann eadar-dhualain, cinn-là is cur dheth. |
| `tests/bare_ext_sim.rs`  | Simulation slatan roinnean: liostaich cèile, cuir-rèidh, duilleagan cho-roinnte, tasgaidean, consal is comharra. |

## Cleachdadh is earrann

Bidh an còd-ùra a' cur an gnìomh a' chlaid an toiseach, an uair sin ga chur ris an snàithne cearclach:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Frèama-slàta-ùra: bidh gach dòcas a' leughadh no a' stiùrachadh an t-uisgearachd co-fhreagarrach.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Leugh an t-amadaire-ùra
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Gluasad sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Dearbhaich carabaid a' dhùsgaidh a-righe, an uair sin wfi no hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Gluasad earrann eadar-dhualain
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gluasad crìochnaidhean blàr ri fhaighinn gu out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gluasad crìochnaidhean lìonra ri fhaighinn gu out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Bidh an snàithne cearclach a' fuasgladh deasbadan còmhdaichte an toiseach, a' prògramadh nan uisgearachd, an uair sin a' feitheamh air crìochnaidh no dhùsgadh eadar-dhualain.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Prògram uidheam blàr le item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` a ghabh `Arc<dyn BarePlatHook>`, faodaidh an còd-ùra ceàrn a' chlaid a ghlèidheadh airson seachdadh earrain, fhad 's a bheir an snàithne cearclach `Rc<BareDriver>` leanaidh.

### Draibhearan

- `new` / `new_on`: cruthaich draibhear is ceàrn dùsgaidh a rèir `DriverCfg`, proiseasar lojsachal gu dearbhaidh nua.
- `with_shared_hook`: cruthaich draibhear le slat cho-roinnte, gus am faighear earrann earrain a ghlèidheadh air taobh an ùra.
- `now_ns`: leugh cloc mho-narach an ùra, a' sàsachd `Clock` cuideachd.
- `flush_submit`: gluasad deasbadan còmhdaichte gu cuideam tasgaidh ri fhaighinn; nuair a tha `submit_all` false, gluasad 32 aig a' mheadhainn gach uair.
- `drain_blk_submit_li` / `drain_net_submit_li`: toir deasbadan a-mach a rèir seòrsa uidheim, till an àireamh a chaidh a sgrìobhadh.
- `submit_wait`: tasg an toiseach, an uair sin falamhaich dà raon crìochnaidh; nuair nach eil crìochnaidh, cluinn a-mach gu feitheamh giorra no `wfi` a rèir an t-seann-là, ma thèid a dhùsgadh le earrann eadar-dhualain, till nua.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: àireamhan air slotan sa chur, crìochnaidhean seann-mhòr, crìochnaidhean air an talmhu, deasbadan còmhdaichte is deasbadan ri fhaighinn.
- `local_wake`: till `BareWake` a shuidicheas air an cearcall seo.

### Fianais is topas

- `BarePlatform<H>` a' cur an gnìomh `Platform`: `probe_topo` a' tilleadh `BareTopo` dual singilte, `new_driver` a' togail a' chlaid le `H::default()`; ma tha praramaidean ruith a dhìth, cleachd `BareDriver::new_on` gu dìreach.
- `BareTopo::with_core_cnt` a' togail dualan co-ionann, `with_cpu_li` a' gabhail liosta proiseasairean an ùra; `pin_current` a' clàradh an duala làithreach, `pin_verify` a' dearbhadh an chlàraich.
- `BareWake` a' cur an gnìomh `RemoteWake`: `wake` a' meudachadh carabaid a' dhùsgaidh is a' gluasad earrann eadar-dhualain, `wake_from_core` a' cleachdadh `sev` ma tha an dual a' tighinn co-ionann ris an dual a' ghabhail.

### Siostam faidhle

Nuair a chuirear `fs` an gnìomh, bidh `FsDriver` air a chur an gnìomh, seòrsa cheàirn `BareFile`, `Cap::direct_io` fìor.

- Fosgail, leugh, sgrìobh, sioncronaich, atharraich fad, ro-shuidhich, moladh co-chruinne is dùin a' dol tro chuideam tasgaidh blàr, bidh buhail is slighe fo chumhadh an tasgaidh gus an crìochnaich.
- `file_stat` is `fs_stat` a' copadh `FileStat` a sgrìobh an t-uidheam air ais bho bhuhail toraidh a' chlaid; tha buhail a' thoraidh stèidhichte 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` is `fs_sync_dir` a' lìonadh staidh a-mhàin.
- `fs_read_dir` a' tilleadh `Unsupported`: bidh aistean roinne a' cumail ainmean faidhle fad-atharrach, chan urrainn do ABI deasbad fad-cheangal an cur an abairt, feumaidh an t-ùra foirm aistean aige fhèin.

### Lìonra

Nuair a chuirear `net` an gnìomh, bidh `NetDriver` air a chur an gnìomh.

- `sock_open` a' roinn àireamh ceangail is a' lìbhrigeadh deasbad riaghlaid gu cuideam tasgaidh lìonra, faic `op` airson bitted roghainn; `sock_adopt` a' tionndadh ceàrn gun cheangal gu `BareSock` fo chumhachd an cearcall.
- `buf_pool_new` a' tilleadh `BareBufPool`, a' clàradh àireamh blocaichean is àireamh bytes gach bloca; ma tha àireamh blocaichean no bytes gach bloca nua, cuir dheth. `ManagedBuf` 's e `Vec<u8>`.
- `sock_close` a' dol tro raon crìochnaidh lìonra, nuair a bhios e deiseil, till an ceàrn.

### Leasach

Nuair a chuirear `watch` an gnìomh, bidh `WatchDriver` air a chur an gnìomh.

- `dir_watch_open` a' glèidheadh slighe is bitted sgana, a' cur dheth sgana falamh; ma gheibh an t-ùra atharrachadh roinne air an snàithne cearclach, gairm `inject_dir_event`, bidh an draibhear a' lannsaich an tachartais is a' dùsgadh an tasgaidh co-fhreagarrach.
- Nuair a dh'athraichear ceàrn leasach, glan na tachartasan is fèithichean, chan eil e a' fàgail air ais eadhon gun `dir_watch_close` soilleir.
- `dir_watch_next` a' gabhail uachd nan tachartasan uile aig an leasach seo aon tur; nuair a chuirear tasgadh dheth, glan fèithichean a-mhàin, chan eil tachartasan air fhàgail.
- `dir_watch_close` idempotent, bidh tachartasan às deidh a dhùnadh air an toirt air falbh, bidh feitheamh às deidh sin a' tilleadh `Closed`.
- `proc_wait_exit` is `raw_fd_wait` a' dol tro raon crìochnaidh lìonra, a' codeadh staidh falbh is comharra deiseil fa leth; ma tha `proc` air a chur an gnìomh is slat ceangailte, gairm `proc_wait_exit` `BareProcHook::wait_exit` an toiseach, nuair a thilleas an slat `Unsupported`, tèid air ais chun an raon crìochnaidh.

### Slatan roinnean

Tha gach slat roinne air a ghleidheadh ann an cruth `&'static dyn` taobh a-staigh an draibheair, ceangailte le `set_*_hook`, a' tilleadh an draibheair fhèin le `with_*_hook` ann an slabhraidh. Bidh slat nach eil air a cheangal a' ceadachd gairm co-fhreagarrach a' tilleadh `Unsupported`, bidh `IoDriver::cap()` a' glanadh a' bhitted co-fhreagarrach; bidh an t-àireamh `CAP` a' nochdadh featan togail fhathast.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` is `volume_info` a' taic `FsBulkDirDriver`; `mount_list` a' toirt snapshot tòiseachaidh do leasach cuir-rèidh. Bidh aistean roinne air an dèanamh gu dìreach le sreath cèile a' leughadh a-mhàin an ùra, gan seachnadh deasbad blàr.
- `MountWatchDriver` (`watch`): `mount_watch_open` a' sìoladh snapshot leis a' chlaid aig a' chiad fhosgail; bidh an t-ùra a' seachdadh `inject_mount_event` airson teothachd-plugable, bidh an draibhear a' ùrachadh snapshot is a' dùsgadh tasgaidean a bhios a' feitheamh. Ma tha barrachd air 8 tachartasan am meacaid aig aon leasach, lughdaich e aon `Overflow`, bu chòir don neach-gairm `mount_list` a leughadh a-rithist. Bidh ceàrn a' giùlan comharradh duala, ma chuirear ri draibhear eile, till `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` a' tilleadh seòladh bunaiteach mappaidh dìreach is ceàrn fiosaigeach bho phuill duilleag fiosaigeach glèidhte; bidh an draibhear a' dearbhadh co-thaobhachd is fad, nuair a dh'athraichear `BareShmRegion`, till còtap le `shm_free`. Co-thaobhachd gu dearbhaidh 4 KiB, `shm_create_aligned` a' cur taic gu 16 KiB; `shm_from_raw` a' gabhail thairis raon air a ghluasad le `shm_adopt`, tilleadh `Unsupported` gu dearbhaidh.
- `BareProcHook` (`proc`): `spawn` a' tilleadh pid is ceàrn phìob staidh slata, `signal` a' lìbhrigeadh `ProcSignal`, `wait_exit` a' seachdadh `ProcExitStatus`; `proc_wait_status` a' nochdadh sgrùdadh staidh falbh.
- `BareConsoleHook` (`tty`): `info` a' tilleadh `TtyInfo`, `set_raw` a' tilleadh staidh mhaidse mus tèid e; nuair a dh'athraichear `BareRawGuard`, ath-thòisich an staidh gu mionaideach, faodar a nigheadal gu sàbhailte. Bidh an t-ùra a' seachdadh `inject_tty_event` airson putan, putan stad, no atharrachadh meud uinneig, bidh `tty_next_event` a' dùsgadh tasgaidean a bhios a' feitheamh.
- `BareSignalHook` (`signal`): bidh an ùghdarrach earrain a' cur bit ann am bitmap atomach a-mhàin, bidh `take_pending` a' falamhachadh air an dual cearclach; bidh an draibhear a' lannsaich gach comharra aig a' leasach a dh'fheum e is a' dùsgadh an tasgaidh, bidh comharraidhean ath-aithris air an aonadh. `inject_signal`/`inject_signal_set` ri lìbhrigeadh gu dìreach leis an snàithne cearclach. Bidh ceàrn leasach a' dearbhadh dual cuideachd, bidh ceàrn à-mhain a' tilleadh `InvalidInput`.

## ABI deasbaidh

`BareSubmitItem` 's e deasbad 12-réid `#[repr(C)]` (a' gabhail a-steach `_pad` field lìonaidh soilleir), `slot_key` nua a' ciallachadh riaghladh a-mhàin, gun chùram crìochnaidh. Bidh `op` a' toirt còdan-obrach seasmhach:

- Oibrean faidhle 1 gu 16, oibrean lìonra 32 is 33, oibrean leasach 48 is 49.
- `flag` a' giùlan roghainn fosglaidh, ìre sioncron, moladh co-chruinne no stiùir deiseil; `handle` 's e ceàrn faidhle, ceangail, leasach no proiseas; `off` is `arg0`, `arg1` a' giùlan sgaoileadh is sgealaidean a bharrachd; `addr` is `len` a' mìneachadh cur a-steach, `out_addr` is `out_len` a' mìneachadh farsaing fad-cheangal.

`BareDoneItem` 's e aiste 16 byte `#[repr(C)]`: `slot_key` ag iaradh air slot, `res` 's e àireamh bytes, ceàrn no staidh dhiùbhalach, `flag` 's e comharra deiseil no falbh. Bidh staidh dhiùbhalach air a mhàpachadh gu `IoError`, bidh an còd tùsail air a ghleidheadh.

## Eisimeilean is staidh

Gun tuairm ach ri [hio_trait](https://crates.io/crates/hio_trait) is [hio_slab](https://crates.io/crates/hio_slab), gach aon le feartan àbhaisteach air an cur dheth.

Bidh clàr slòtan crìochnaidh a' cleachdadh a-rithist `hio_slab::PagedSlab` is `InFlightSlot`; bidh slòtan comhaidhean a' cleachdadh a-rithist `SignalTable`; bidh sreathan tachasan ceanglachaidh, consabal is catalaig a' cleachdadh a-rithist `GenSlab` is `VecDeque`. Mar sin, thèid dearbhadh ginealaich is ionadachadh tarrghaidh a chur an gnìomh aon uair a-mhàin san t-seancha cho-roinnte, gun atharrachadh air crànaichean `no_std` is `alloc`.
