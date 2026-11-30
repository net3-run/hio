# hio_bare

Cefndir metel gwag a unigernel hio. Mae'n defnyddio `BarePlatHook` a ddarperir gan godel lefel plât i ddisodli galwadau OS: cloc monotonig, aros byr `sevl`/`wfe`, cysgu hir `wfi` a thorriau rhwng-craidd, a dwy gylch cwblhau ar gyfer dyfeisiau bloc a cherdynau rhwydwaith. Galluon maes fel rhestru rolau, gwylio gosodiadau, cof rhannog, ynysu tasgau, consol a signalau yn cael eu hawdu trwy grocynnau maes modwlwlaidd, heb orfod gwasgu pob dyfais i mewn i un rhyngwyneb.

Mae'r gyrrwr yn dibynnu ar `core` a `alloc` yn unig, ac mae'n cyfieithu'n uniongyrchol ar `target_os = "none"`. Mae cyflwyniad yn parhau i fod dan reolaeth y ffrwd gylch: mae'r rhedegyn yn tynnu disgrifwyr o'r ciw gyflwyniad ac yn rhaglennu'r offer; pan fo'r offer wedi gorffen mae'n llenwi `BareDoneItem` yn ôl i gylch gorffeniad y hwc, ac mae'r hwc yn gwneud gweithrediadau ochr torri heb ddefnyddio allforio na rhwyg clo. Mae hwcïau domwinaidd yn gweithredu'n ungyrch ar y craidd perchen, ac maent yn gallu dal rhwyg lefel y bwrdd am amser byr, ond nid oes ganddynt ganiatâd i gloci neu gysgu.

## Nodweddau craidd

- Dau gylch gyflwyniad a dau gylch gorffeniad: mae caisiau bloc a rhwydwaith yn cael eu rhoi mewn ciw wedi'u gwahanu, mae cod lefel y bwrdd yn tynnu disgrifwyr yn ôl y ciw, ac mae'r ochr torri yn llenwi gorffeniadau yn ôl allwedd slot.
- Tyfu slotau ar dyletswydd: nid yw'r gyrrwr yn cadw slotau ar gwyn pan yn dechrau, mae gallu yn tyfu fesul tudalen gyda'r crynodeb cyntaf hyd at uchaf `sq_cap`, ac mae cyfeiriadau slot yn parhau'n sefydlog dros gyfnau bywyd y disgrifwr cyfan.
- Codau rhag aildefnydd: pan ryddir slot mae'r cod yn cynyddu; gorffeniadau diweddariol ar ôl canslo tasg yn cael eu cyfrif fel gorffeniadau hen oherwydd cod anghyffredinol, ac ni allant eu daro slot aildefnydd.
- Deffro heb golli: cyn cysgu mae cod deffro a nifer y gorffeniadau yn cael eu dilysu yn yr un ardal gofodol; mae arosion byr yn defnyddio `sevl`/`wfe`, ac mae arosion hir yn defnyddio `wfi` gyda thorri rhwng craiddau.
- Nodweddau orthogonol: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` pob un annibynnol; caeedig bob un ar ddechrau, gellir eu cyfuno'n rhydd ar gyfer `aarch64-unknown-none` a `x86_64-unknown-none`.
- Hwcïau domwinaidd plugadwy: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` eu cysylltu drwy `BareDriver::set_*_hook` (neu `with_*_hook`); pan nad oes hwc mae'r gallu cyfatebol yn dychwelyd `Unsupported`, ac mae `cap()` hefyd yn cau'r gallu hwnnw.
- Dilysu perchnaeth amlen: mae amlennau gwylio mowntio a gwylio signal yn cario nodyn perchen; pan gaiff eu rhoi i ddefnydd gan gyrrwr arall maent yn dychwelyd `InvalidInput`, heb wneud gweithrediadau drwy ddrwyll ar slotau anghysylltiedig.
- Dim dibyniaeth ar y llyfrgell safonol: mae gwallau mewnol y gyrrwr yn rhoi gweithrediad `Display` â llaw a'u troi'n `hio_trait::IoError`, gan gadw codau statws gwreiddiol y ddyfais; mae crocynnau maes yn dychwelyd `IoResult` yn uniongyrchol, ac nid yw'r rhyngwyneb cyhoeddus yn datgelu enumau gwall mewnol.

## Trefad ffeiliau

| Ffeil                    | Cynnwys                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Allforio moduleau a rhyngwyebydd cyhoeddus.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` a `BareNullHook` cludoedol.           |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` a thwr o slotau.|
| `src/future.rs`          | Tasgau gweithrediad yn aros am orffeniad: sefyllbwyd, canlyniad hyd fficiedig, buffr darllen a buffr ysgrifennu. |
| `src/error.rs`           | Dosbarthiad gwall mewnol a dadcodio sefyllbwyd gorffeniad.          |
| `src/event_queue.rs`     | Ciw digwyddiadau cyffredin i fowntio, ffolderau a chonswl.          |
| `src/op.rs`              | Codau gweithrediad disgrifwyr, bitiau dewis a bitiau baner gorffeniad.|
| `src/fs.rs`              | Gweithredu `FsDriver` a `BareFile`.                                  |
| `src/fs_bulk.rs`         | Gweithredu `FsBulkDirDriver`: ffolderau prynhodd a gwybodaeth cyfaint.|
| `src/net.rs`             | Gweithredu `NetDriver`, `BareSock`, `BareUnboundSock` a `BareBufPool`.|
| `src/watch.rs`           | Gweithredu `WatchDriver`, `BareDirWatch` a chiw digwyddiadau ffolder.|
| `src/mount.rs`           | Gweithredu `MountWatchDriver`, `BareMountWatch` a chiw digwyddiadau hot-plug. |
| `src/shm.rs`             | Gweithredu `ShmDriver` a `BareShmRegion`.                            |
| `src/proc.rs`            | Gweithredu `ProcSpawnDriver` a holi sefyllbwyd gorffeno.            |
| `src/tty.rs`             | Gweithredu `TtyDriver`, `BareRawGuard` a chiw digwyddiadau conswl.  |
| `src/signal.rs`          | Gweithredu `SignalDriver`, `BareSignal` a gyfradda map bitiau torri.|
| `tests/bare_sim.rs`      | Simwleiddio penderfynol: mewnosodi gorffeniad, toriadau rhwng craiddau, amser terfyn a chanslo. |
| `tests/bare_ext_sim.rs`  | Simwleiddio hwcïau domwinaidd: rhestru cyfaint, mowntio, tudalennau rhannol, tasgau, conswl a signal. |

## Defnydd a rhyngwyeb

Mae cod lefel y bwrdd yn rhadw'r hwc yn gyntaf, yna'n rhoi'r gyrrwr i'r ffrwd gylch:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Ysgyth trawiad hwc lefel y bwrdd: mae pob dull yn darllen neu'n gyrru'r offer cyfatebol.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Darllen amserlen y bwrdd
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Cwmpasu sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Ailddilysu cod deffro, yna wfi neu hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Cwmpasu torri rhwng craiddau
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Symud gorffeniadau bloc ar aros i out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Symud gorffeniadau rhwydwaith ar aros i out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Mae'r ffrwd gylch yn gwthlu disgrifwyr drosodol yn gyntaf, yn eu defnyddio i raglennu'r offer, yna'n aros am orffeniad neu ddeffro groes-graidd.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Rhaglennu offer bloc gyda item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` yn derbyn `Arc<dyn BarePlatHook>`; gall cod lefel y bwrdd gadw amlen yr un hwc ar gyfer mewnosodi torri, tra bod y ffrwd gylch yn parhau i dal `Rc<BareDriver>`.

### Gyrrwr

- `new` / `new_on`: creu gyrrwr a amlen deffro yn ôl `DriverCfg`, gyda phroseswr rhyngweithiol rhagosodol yn sero.
- `with_shared_hook`: creu gyrrwr gyda hwc rhannol, gan wneud hi'n hawdd i ochr lefel y bwrdd gadw fynedfa torri.
- `now_ns`: darllen cloc monotoneg lefel y bwrdd, gan fodloni `Clock` ar yr un pryd.
- `flush_submit`: symud disgrifwyr drosodol i'r ciw gyflwyniad a all cael ei ddarparu; pan fydd `submit_all` yn caeth mae mwy na 32 yn cael eu symud bob tro.
- `drain_blk_submit_li` / `drain_net_submit_li`: tynnu disgrifwyr yn ôl math yr offer, dychwelyd nifer y cofnodion a ysgrifennwyd.
- `submit_wait`: gyflwyno yn gyntaf, yna'n gael y ddau gylch gorffeniad yn wag; pan nad oes gorffeniadau mae'n mynd i aros byr neu `wfi` yn ôl amser terfyn, ac os yw'n cael ei ddechrau gan dorri rhwng craiddau mae'n dychwelyd sero.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: niferoedd o slotau ar daith, gorffeniadau hen, gorffeniadau caledigedig, disgrifwyr drosodol a disgrifwyr ar aros.
- `local_wake`: dychwelyd `BareWake` sy'n pwyntio at y cilch hwn.

### Platfform a thopoleg

- `BarePlatform<H>` yn gweithredu `Platform`: mae `probe_topo` yn dychwelyd `BareTopo` un-craidd, mae `new_driver` yn adeiladu hwc gyda `H::default()`; mae bwrdd sydd angen parametryau rhedegyn yn defnyddio `BareDriver::new_on` yn uniongyrchol.
- `BareTopo::with_core_cnt` yn adeiladu craiddau perfformiad cyfngywair, `with_cpu_li` yn derbyn tabwl proseswyr y bwrdd; `pin_current` yn cofnodi'r craidd cyfredol, `pin_verify` yn gwirio'r cofnod.
- `BareWake` yn gweithredu `RemoteWake`: mae `wake` yn cynyddu cod deffro ac yn cwmpasu torri rhwng craiddau, mae `wake_from_core` yn newid i `sev` pan fo'r craidd tarddiadol yn y craidd perchen.

### System ffeiliau

Ar ôl galluogi `fs` mae `FsDriver` yn cael ei weithredu; math amlen yw `BareFile`, mae `Cap::direct_io` yn wir.

- Mae agor, darllen, ysgrifennu, cydlynu, addasu hyd, ar gael yn gynhwysol, argymelliad mynediad a chau'n mynd trwy'r ciw gyflwyniad bloc; mae buffr a llwybr yn cael eu cadw gan y tasg nes gorffeniad.
- `file_stat` a `fs_stat` yn copïo `FileStat` a ysgrifennwyd gan yr offer o fuffr canlyniad y slot; mae'r buffr canlyniad wedi'i bennu at 128 beit.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` a `fs_sync_dir` yn llenwi sefyllbwyd yn unig.
- `fs_read_dir` yn dychwelyd `Unsupported`: mae cofnodion ffolder yn cario enwau ffeil hyd newidiol; nid yw ABI disgrifwr hyd fficiedig yn gallu eu mynegi, mae angen fformat cofnod ei hun ar y bwrdd.

### Rhwydwaith

Ar ôl galluogi `net` mae `NetDriver` yn cael ei weithredu.

- `sock_open` yn rhannu rhif sòcét ac yn gyfraddo disgrifwr rheoli i'r ciw gyflwyniad rhwydwaith; gweler modwl `op` ar gyfer bitiau dewis. Mae `sock_adopt` yn troi amlen heb ei chysylltu i `BareSock` a feddir gan y cilch.
- `buf_pool_new` yn dychwelyd `BareBufPool`, yn cofnodi nifer y darnau a nifer y beitau fesul darn; gwrthod pan fo nifer y darnau neu beitau fesul darn yn sero. Mae `ManagedBuf` yn `Vec<u8>`.
- `sock_close` yn mynd trwy'r cylch gorffeniad rhwydwaith; pan fydd gorffenedig mae'n dychwelyd yr amlen.

### Gwylio

Ar ôl galluogi `watch` mae `WatchDriver` yn cael ei weithredu.

- `dir_watch_open` yn cadw llwybr a bitiau hidlo, gwrthod hidlo gwag; pan fo'r bwrdd yn cymryd newid ffolder ar y ffrwd gylch mae'n galw `inject_dir_event`, mae'r gyrrwr yn lachinio'r digwyddiad ac yn deffro'r tasg gyfatebol.
- Pan fo amlen gwylio yn cael ei dinistrio mae'n clirio ei ddigwyddiadau ei hun a'i arosion; heb `dir_watch_close` esplicit nid oes arosion gwrthod.
- `dir_watch_next` yn cymryd pob digwyddiad ar gyfer y gwyliwr hwnnw mewn un cam; pan gansellerir tasg mae'n clirio arosion yn unig, heb adael digwyddiadau.
- `dir_watch_close` yn idempotentaidd; digwyddiadau ar ôl cau yn cael eu calediga, arosiadau dilynol yn dychwelyd `Closed`.
- `proc_wait_exit` a `raw_fd_wait` yn mynd trwy'r cylch gorffeniad rhwydwaith, yn dadgodio sefyllbwyd gorffeno a baner barod yn y drefn; os yw `proc` wedi'i galluogi ac mae hwc wedi'i gysylltu, mae `proc_wait_exit` yn gofyn `BareProcHook::wait_exit` yn gyntaf, pan fydd yr hwc yn dychwelyd `Unsupported` mae'n dychwelyd at y cylch gorffeniad.

### Hwcïau domwinaidd

Mae pob hwc domwinaidd wedi'i storio yn y gyrrwr yn ffurf `&'static dyn`, cysylltu gyda `set_*_hook`, yn dychwelyd y gyrrwr ei hun mewn cadwyn gyda `with_*_hook`. Mae hwc heb ei gysylltu yn gwneud i'r galw cyfatebol dychwelyd `Unsupported`, mae `IoDriver::cap()` yn clirio'r bit cyfatebol; mae cysonion `CAP` yn dal adlewyrchu nodweddion cyfieithu.

- `BareBlkVolumeHook` (`fs`/`watch`): mae `read_dir_bulk` a `volume_info` yn gefnogaeth i `FsBulkDirDriver`; mae `mount_list` yn darparu sgrin dechreuol i wylio mowntio. Mae cofnodion ffolder yn cael eu cynhyrchu'n uniongyrchol gan haen cyfaint darllen-unig lefel y bwrdd, heb fynd trwy disgrifwyr bloc.
- `MountWatchDriver` (`watch`): pan fo `mount_watch_open` yn agor am y tro cyntaf mae'n blannu sgrin trwy'r hwc; mae'r bwrdd yn defnyddio `inject_mount_event` i adrodd hot-plug, mae'r gyrrwr yn diweddaru'r sgrin ac yn deffro tasgau'n aros. Pan fydd mwy na 8 o orfodion wrth un gwyliwr mae'n eu plygu i un `Overflow`, dylai'r galwfydd ailddarllen `mount_list`. Mae amlen yn cario nodyn perchen; rhoi i gyrrwr arall yn dychwelyd `InvalidInput`.
- `BareShmHook` (`shm`): mae `shm_alloc` yn dychwelyd sail mapio uniongyrchol ac amlen ffisegol o bws tudalennau ffisegol cadw; mae'r gyrrwr yn gweithredu cydweddu a hyd, pan fo `BareShmRegion` yn cael ei dinistrio mae'n dychwelyd y gwial trwy `shm_free`. Cydweddu rhagosodol 4 KiB; mae `shm_create_aligned` yn cefnogi hyd at 16 KiB; mae `shm_from_raw` yn cymryd rhanbarth a drosglwyddwyd trwy `shm_adopt`, gan dychwelyd `Unsupported` fel rhagosod.
- `BareProcHook` (`proc`): mae `spawn` yn dychwelyd pid a amlennau pibell llif safonol; mae `signal` yn cyfraddio `ProcSignal`, mae `wait_exit` yn adrodd `ProcExitStatus`; mae `proc_wait_status` yn datgelu holi sefyllbwyd gorffeno.
- `BareConsoleHook` (`tty`): mae `info` yn dychwelyd `TtyInfo`, mae `set_raw` yn dychwelyd sefyllbwyd craidd cyn newid; pan fo `BareRawGuard` yn cael ei dinistrio mae'n adfer y sefyllbwyd hwnnw'n union, yn gallu nestio'n ddiogel. Mae'r bwrdd yn defnyddio `inject_tty_event` i adrodd pwyth, allbwyth neu newid maint ffenestr; mae `tty_next_event` yn deffro tasgau'n aros.
- `BareSignalHook` (`signal`): mae prosesydd torri yn gosod bitiau atomig yn unig; mae `take_pending` yn gael y craidd gylch yn wag. Mae'r gyrrwr yn lachinio pob signal i'r gwyliwr sydd wedi ceisio ei gael ac yn deffro tasgau; maent signalau ailadroddus yn cael eu cyfuno. `inject_signal`/`inject_signal_set` ar gyfer cyfraddu uniongyrchol gan y ffrwd gylch. Mae amlennau gwylio hefyd yn gweithredu perchnaeth; mae amlen allanol yn dychwelyd `InvalidInput`.

## ABI disgrifwyr

Mae `BareSubmitItem` yn disgrifwr `#[repr(C)]` 12 meudr (gan gynnwys maes lledyniad ` _pad`); mae `slot_key` sero yn golygu rheoli yn unig, heb adfer gorffeniad. Mae modwl `op` yn darparu codau gweithrediad sefydlog:

- Gweithrediadau ffeil 1 i 16, gweithrediadau rhwydwaith 32 a 33, gweithrediadau gwylio 48 a 49.
- Mae `flag` yn cario dewisiadau agor, lefel cydlyniad, argymelliad mynediad neu gyfeiriad barod; mae `handle` yn amlen ffeil, sòcét, gwyliwr neu broses; mae `off` a `arg0`, `arg1` yn cario cymesur a sgalariadau ychwanegol; mae `addr` a `len` yn disgrifio mewnbwn, mae `out_addr` a `out_len` yn disgrifio allbwn hyd fficiedig.

Mae `BareDoneItem` yn gofnod `#[repr(C)]` 16 beit: mae `slot_key` yn pwyntio'n ôl at y slot, mae `res` yn nifer o eithiau, amlen neu statws negatif, mae `flag` yn baner barod neu gorffeno. Mae statws negatif yn cael ei fapio i `IoError`; mae'r cod gwreiddiol yn cael ei gadw.

## Dibynniadau a sefyllbwyd

Dim ond dibynnu ar [hio_trait](https://crates.io/crates/hio_trait) a [hio_slab](https://crates.io/crates/hio_slab), pob un â nodweddion rhagosodedig wedi'u cau.

Mae tabl slotiau cwblhau yn ailddefnyddio `hio_slab::PagedSlab` a `InFlightSlot`; mae slotiau signalau yn ailddefnyddio `SignalTable`; mae ciliwau digwyddiadau gosod, consol a chyfeiriadur yn ailddefnyddio `GenSlab` gyda `VecDeque`. Felly dim ond unwaith y mae dilysu cenhedlaeth a disodli gwygio'n cael eu gwneud yn y haen gyffredin, gyda chyfyngiadau `no_std` a `alloc` heb eu newid.
