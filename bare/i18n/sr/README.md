# hio_bare

hio backend za bare-metal i unikernel. Pozive operativnog sistema zamenjuje `BarePlatHook`-om koju osigurava kod na nivou ploče: monotoni sat, `sevl`/`wfe` kratko čekanje, `wfi` dugo spavanje i međugrajski prekidaji, kao i dva prstena za završavanje za blok uređaje i mrežne kartice. Domenske sposobnosti — enumeracija zapremena, praćenje montiranja, zajednička memorija, izolacija zadataka, konzola i signali — priključuju se preko upadljivih domenskih hakova, bez potrebe da se svi uređaji stisnu u jedno interfejs.

Дривер зависи само од `core` и `alloc` и може се директно компилирати за `target_os = "none"`. Пошаљба и даље припада циклусној нити: рантајм узима дескрипторе из реда пошаљбе и програмира уређај; после завршетка уређаја у прстен завршетка хука враћа `BareDoneItem`, а хук обавља само операције на страни прекида без алоекције и без блокирајућих кравки. Доменски хук се синхротно извршава на власничкој јади, може кратко држати кравку нивоа плоче, али не сме ни да блокира ни да спава.

## Кључне карактеристике

- Два прстена пошаљбе и два прстена завршетка: захтеви блок уређаја и мреже ређују се одвојено, код нивоа плоче узима дескрипторе по редовима, а страна прекида враћа завршетке по кључу слота.
- Раст табеле слотова по потреби: при покретању дривера се не резервишу слотови, капацитет расте по страници уз прво писање до горње границе `sq_cap`, а адреса слота остаје стабилна током целог животног циклуса дескриптора.
- Генерацијска ознака против повторног коришћења: при ослобађању слота се повећава ознака; касни завршетак после отказивања задатка, јер ознака не одговара, рачуна се као застарели завршетак и не погађа поново коришћени слот.
- Buđenje bez gubitka: generacija buđenja i brojač završetaka upakovani u jedan `AtomicU64`, jednim CAS-om preuzima se obaveštenje i unapređuje generacija; pre spavanja proverava se u istoj kritičnoj sekciji, kratko čekanje koristi `sevl`/`wfe`, dugo čekanje `wfi` uz međuprocesorski prekid.
- Ортогоналне карактеристике: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` су међусобно независне; подразумевано су све искључене и могу се изабирани комбиновати за компилацију на `aarch64-unknown-none` и `x86_64-unknown-none`.
- Ubacivi domenski hakovi: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` priključuju se putem `BareDriver::set_*_hook`; u slučaju da hak nedostaje, odgovarajuća sposobnost vraća `Unsupported`, a `cap()` zatvara tu sposobnost.
- Верификација припадности ручке: ручке за праћење качења и сигнале носе ознаку власника; када се предају другом дриверу, враћа се `InvalidInput` и не долази до погрешне операције на несродним слотовима.
- Bez zavisnosti od standardne biblioteke: interne greške drajvera ručno implementiraju `Display` i konvertuju se u `hio_trait::IoError`, čuvajući originalni kod statusa uređaja; domenski hakovi direktno vraćaju `IoResult`, a javni interfejs ne izlaže interne greške.

## Kapije funkcionalnosti

| Naziv funkcionalnosti   | Takođe uključuje     | Dodatne mogućnosti                                                       |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Podrazumevano prazno   | nema           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` i `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | nema           | `ShmDriver`, `BareShmRegion`, `BareShmHook` i konstante poravnanja                    |
| `proc`   | nema           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` se uvodi samo u delovima kojima je potrebna tabela slotova sa recikliranjem; `shm` i `proc` u potpunosti nose domenske kuke i ne uvlače tu zavisnost.

## Распоред фајлова

| Фaјл                     | Садржај                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Извоз модулa и јавни интерфејс.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` и портативни `BareNullHook`.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, redovi deskriptora i tabela slotova koja raste na zahtev. |
| `src/future.rs`          | Оперативни задатак за чекање завршетка: стање, резултат фиксне дужине, читаони и пишући буфер.                 |
| `src/error.rs`           | Класификација интерних грешака и декодовање стања завршетка.                                         |
| `src/event_queue.rs`     | Заједнички ред догађаја за качење, директоријум и конзолу.                                   |
| `src/op.rs`              | Оперативни кодови дескриптора, опциони битови и знакови завршетка.                                   |
| `src/fs.rs`              | Имплементација `FsDriver` и `BareFile`.                                       |
| `src/fs_bulk.rs`         | Имплементација `FsBulkDirDriver`: пакетни директоријум и информације о волумену.                           |
| `src/net.rs`             | Имплементација `NetDriver`, `BareSock`, `BareUnboundSock` и `BareBufPool`.    |
| `src/watch.rs`           | Имплементација `WatchDriver`, `BareDirWatch` и ред догађаја директоријума.                  |
| `src/mount.rs`           | Имплементација `MountWatchDriver`, `BareMountWatch` и ред догађаја топлотног убацивања/вађења.         |
| `src/shm.rs`             | Имплементација `ShmDriver` и `BareShmRegion`.                                 |
| `src/proc.rs`            | Имплементација `ProcSpawnDriver` и упит стања изласка.                               |
| `src/tty.rs`             | Имплементација `TtyDriver`, `BareRawGuard` и ред догађаја конзоле.                  |
| `src/signal.rs`          | Имплементација `SignalDriver`, `BareSignal` и испорука преко бит-мапе прекида.                   |
| `tests/bare_sim.rs`      | Детерминистичка симулација: убацивање завршетака, међужарни прекиди, истек времена и отказивање.                         |
| `tests/bare_ext_sim.rs`  | Симулација доменских хук-ова: енумерација волумена, качење, заједничке стране, задаци, конзола и сигнали.             |

## Коришћење и интерфејс

Код нивоа плоче прво имплементира хук, па дривер предаје циклусној нити:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Скелет хука нивоа плоче: свака метода чита или покреће одговарајући хардвер.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // чита тајмер нивоа плоче
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // изазви sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // поново провери ознаку буђења, па wfi или hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // изазви међужарни прекид
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // пресели чекајуће блокове завршетке у out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // пресели чекајуће мрежне завршетке у out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Циклусна нит прво испрати заједничке дескрипоре, користи их за програмирање уређаја, па чека завршетак или међужарно буђење.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Програмирај блок уређај са item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` прихвата `Arc<dyn BarePlatHook>`; код нивоа плоче може задржати ручку истог хука за убацивање прекида, док циклусна нит наставља да држи `Rc<BareDriver>`.

### Дривер

- `new` / `new_on`: креира дривер и ручку буђења по `DriverCfg`; логички процесор подразумевано је нула.
- `with_shared_hook`: креира дривер са заједничким хуком, што олакшава држање улаза за прекиде на страни плоче.
- `now_ns`: чита монотони сат нивоа плоче, истовремено задовољава `Clock`.
- `flush_submit`: преноси заједничке дескрипоре у доступан ред пошаљбе; када `submit_all` је нет, сваког пута се преноси највише 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: узима дескрипторе по категорији уређаја, враћа број уписаних.
- `submit_wait`: прво пошаљи, па испуни оба прстена завршетка; када нема завршека, по истеком времена уђе у кратко чекање или `wfi`, буди се међужарним прекидом и враћа нулу.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: brojanje slotova u toku, zastarelih završetaka, siročića koje posle otkazivanja oslobodi završetak, pripremljenih deskriptora i deskriptora koji čekaju preuzimanje.
- `local_wake`: враћа `BareWake` који указује на ову циклусну нит.
- `BareQueue` pravi razliku između redova za predaju blokovnog uređaja i mreže; `slot_leak_cnt` prijavljuje slotove koji nisu vraćeni pri uništenju drajvera, za proveru curenja u testovima na nivou ploče.

### Платформа и топологија

- `BarePlatform<H>` имплементира `Platform`: `probe_topo` враћа једнојарни `BareTopo`, `new_driver` конструје хук помоћу `H::default()`; плоче које требају параметре у рантајму директно користе `BareDriver::new_on`.
- `BareTopo::new` (i `Default`) konstruiše jednojezgrenu homogenu topologiju performansi, `with_cpu_li` prihvata tabelu procesora sa same ploče; `pin_current` beleži trenutno jezgro, `pin_verify` proverava zapis.
- `BareWake` имплементира `RemoteWake`: `wake` повећава генерацијску ознаку буђења и изазива међужарни прекид, `wake_from_core` када је изворна јада исто и власничка јада користи `sev`.

### Файл систем

Када се омогући `fs`, имплементира се `FsDriver`; тип ручке је `BareFile`, `Cap::direct_io` је истинито.

- Отварање, читање, писање, синхронизација, промена дужине, преалокација, препорука приступа и затварање одлазе кроз блок ред пошаљбе; буфер и путање до завршетка држи задатак.
- `file_stat` и `fs_stat` копирају `FileStat` које уређај вратио из резултатног буфера слота; резултатни буфер је фиксно 128 бајтова.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` и `fs_sync_dir` врате само стање.
- `fs_read_dir` враћа `Unsupported`: записнице директоријума имају варијабилне називе фајлова, ABI фиксне дужине дескриптора не може да то изрази; плоче треба сопствен формат записница.

### Мрежа

Када се омогући `net`, имплементира се `NetDriver`.

- `sock_open` додејцује број сокова и доставља контролни дескриптор у мрежни ред пошаљбе; опциони битови види `op` моду; `sock_adopt` претвара необезбеђену ручку у `BareSock` који поседује циклус.
- `buf_pool_new` враћа `BareBufPool`, бележи број блокова и бајта по блоку; када је број блокова или бајта по блоку нула, одбија. `ManagedBuf` је `Vec<u8>`.
- `sock_close` иде кроз мрежни прстен завршетка; после завршетка враћа ручку.

### Праћење

Када се омогући `watch`, имплементира се `WatchDriver`.

- `dir_watch_open` чува путању и филтер битове, одбија празан филтер; плоче на циклусној нити после што допре до промене директоријума позивају `inject_dir_event`, дривер закључава догађај и буди одговарајући задатак.
- Када се деструктује ручка праћења, бришу се сопствени догађаји и чекаоци; чак и без експлицитног `dir_watch_close` ништа не остаје.
- `dir_watch_next` једном узме све догађаје за тај праћени објекат; када се откаже задатак, бришу се само чекаоци, догађаји не остају.
- `dir_watch_close` је идемпотентан; догађаји после затварања се одбацују, наредна чекања враћају `Closed`.
- `proc_wait_exit` i `raw_fd_wait` idu kroz mrežni prsten završetaka i redom dekodiraju status izlaska i oznaku spremnosti; ručka za praćenje sirovog deskriptora je `BareRawHandle`. Ako su istovremeno uključeni `proc` i zakačena kuka, `proc_wait_exit` prvo pita `BareProcHook::wait_exit`, a kada kuka vrati `Unsupported`, vraća se na prsten završetaka.

### Доменски хук-ови

Domenske kuke se čuvaju u drajveru kao `&'static dyn` i montiraju pomoću `set_*_hook`. Nepostavljene kuke čine da odgovarajući poziv vrati `Unsupported`, a `IoDriver::cap()` briše odgovarajući bit; konstanta `CAP` i dalje odražava karakteristike u vreme kompajliranja. `BareNullHook` je potpuno prazna implementacija platformskih kuka, za testove i pokretanje na nivou ploče pre povezivanja na hardver.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` и `volume_info` подржавају `FsBulkDirDriver`; `mount_list` даје почетни снимак за праћење качења. Записнице директоријума директно производи ниво плоче са заједничким волуменом, не иде кроз блок дескриптор.
- `MountWatchDriver` (`watch`): `mount_watch_open` при првом отварању користи хук за сејање снимка; плоче користе `inject_mount_event` за пријављивање топлотног убацивања/вађења, дривер ажурира снимак и буди чекајуће задатке. Када једно праћење има више од 8 догађаја у заостајању, они се спојавају у један `Overflow`; позивач треба поново да чита `mount_list`. Ручка носи ознаку власника; преношење другом дриверу враћа `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iz rezervisanog pula fizičkih stranica vraća osnovnu adresu direktnog mapiranja i fizičku ručku; drajver proverava poravnanje i dužinu, a `BareShmRegion` pri uništenju vraća kvotu preko `shm_free`. Podrazumevano poravnanje je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podržava do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preko `shm_adopt` preuzima već prenetu oblast, a podrazumevano vraća `Unsupported`.
- `BareProcHook` (`proc`): `spawn` враћа pid и ручке стандардних стримова, `signal` доставља `ProcSignal`, `wait_exit` извештава `ProcExitStatus`; `proc_wait_status` излаже упит стања изласка.
- `BareConsoleHook` (`tty`): `info` vraća `TtyInfo`, `set_raw` vraća sirovo stanje pre prebacivanja; `BareRawGuard` pri uništenju precizno obnavlja to stanje i može se bezbedno ugnježđivati. Ploča preko `inject_tty_event` prijavljuje pritiske tastera, tastere za prekid ili promene veličine prozora, a `tty_next_event` budi zadatak koji čeka; gornja granica pojedinačnog događaja je `BARE_TTY_EVENT_MAX`, a tipovi događaja su `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): руковалац прекида само поставља атомарну бит-мапу, `take_pending` на циклусној јари испуња; дривер закључава сваки сигнал на праћеним објектима који су га тражили и буди задатке, дупли сигнали се спојавају. `inject_signal`/`inject_signal_set` омогућавају циклусној нити директно да доставе. Ручка праћења такође проверава власника; спољна ручка враћа `InvalidInput`.

## ABI дескриптора

`BareSubmitItem` је `#[repr(C)]` дескриптор са 12 поља (са `_pad` експлицитним пољима пуњења); `slot_key` је нула за само контролу, без повлачења завршетка. `op` моду даје стабилне оперативне кодове:

- Файл операције 1 до 16, мрежне операције 32 и 33, праћење операције 48 и 49.
- `flag` носи опције отварања, ниво синхронизације, препоруку приступа или правца спремноста; `handle` је ручка фајла, сокова, праћеног објекта или процеса; `off` и `arg0`, `arg1` носе помераје и додатне скалари; `addr` и `len` описују улаз, `out_addr` и `out_len` описују излаз фиксне дужине.

`BareDoneItem` је `#[repr(C)]` запис од 16 бајтова: `slot_key` указује назад на слот, `res` је број бајтова, ручка или негативно стање, `flag` је ознака спремноста или изласка. Негативно стање се мапира на `IoError`, оригинални код се чува.

