# hio_bare

hio bare-metal un unikernel backend. Tas ar plat līmeņa kodu sniegto `BarePlatHook` aizstāj operātsistēmas izsaukumus: monotonu pulksteni, `sevl`/`wfe` īso gaidīšanu, `wfi` garo miegu un starpdzēra pārrāvumus, kā arī divus pabeigšanas gredzenus bloka ierīcēm un tīkla kartēm. Tomiņu izskaitīšana, karšanas novērošana, koplietošā atmiņa, uzdevumu izolācija, konsole un signāli — šīs jomas spējas tiek pievienotas caur izņemamajiem jomas taustiņiem, bez nepieciešamības visu ierīču ievietošanas vienā un tajā pašā interfeisā.

Vadītāji ir atkarīgi tikai no `core` un `alloc`, un tos var tieši kompilēt ar `target_os = "none"`. Iesniegšanu joprojām vada cirkļa šķībs: izpildes laikā no iesniegšanas rindkopas tiek ņemti deskriptori un ierīce tiek programmēta; pabeigti ierīce atpakaļpilda tausta pabeigšanas riņķi ar `BareDoneItem`; tausts veic tikai bez atmiņas piesaistes un bez bloķējošām aizslēgumiem pārtraukuma puses darbības. Jomu tausti tiek sinhroni izpildīti uz īpašnieka kodolu, var īsi turēt dēļa līmeņa aizslēgumu, bet nedrīkst bloķēt vai migt.

## Galvenās iezīmes

- Divi iesniegšanas riņķi un divi pabeigšanas riņķi: bloku iekārtas un tīkla pieprasījumi tiek rindkopti atsevišķi; dēļa līmeņa kods no rindkopas ņem deskriptorus, un pārtraukuma pusē pabeigšanas tiek atpakaļpildītas pēc slots atslēgas.
- Slots tabulas augšana pēc vajadzības: vadītāja startā nav rezervētas slots; talpība pie pirmās rakstīšanas pieaug lapa pa lapai līdz `sq_cap` ierobežojumam; slots adrese visā deskriptora dzīves cikla laikā paliek stabila.
- Paaudzes kods pret atkalizlietošanu: slots atbrīvošanas laikā paaudzes kods tiek palielināts; pēc uzdevuma atcelšanas vēlu ieradusies pabeigšanas, jo paaudzes kods neatbild, tiek uzskatīta par novecojušu pabeigšanu un nesatikš atkalizlietoto slots.
- Nulle zudumu modinājums: pirms miega tajā pašā kritiskajā zonā tiek pārbaudīts modinājuma paaudzes kods un pabeigšanas skaits; īsai gaidīšanai tiek izmantots `sevl`/`wfe`, garai gaidīšanai `wfi` kopā ar starpkodolu pārtraukumu.
- Ortogonālas iezīmes: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` katrs atsevišķs; pēc noklusējuma visas ir izslēgtas, un tās var brīvi kombinēt kompilācijai uz `aarch64-unknown-none` un `x86_64-unknown-none`.
- Izņemamas jomu tausti: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` tiek pieslēgti caur `BareDriver::set_*_hook` (vai `with_*_hook`); ja tausts nav pieslēgts, atbilstošā iespēja atgriež `Unsupported`, un `cap()` atbilstoši izslēdz šo iespēju.
- Roku piederības pārbaude: montāžas novērošanas un signālu novērošanas rokas nes īpašnieka identifikatoru; nododot tās citam vadītājam lietošanai, atgriež `InvalidInput`, neveidojot kļūdas nesavienotos slots.
- Bez standarta bibliotēkas atkarības: vadītāju iekšējās kļūdu realizācijā `Display` tiek rakstīts manuāli un pārveidots par `hio_trait::IoError`, saglabājot ierīces sākotnējo stāvokļa kodu; jomas taustiņi tieši atgriež `IoResult`, publiskais interfeiss neatklāj iekšējos kļūdu uzskaitītājus.

## Failu izkārtojums

| Fails                    | Saturs                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduļu eksports un publiskā saskarne.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` un pārnēsājams `BareNullHook`.         |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` un slots tabula. |
| `src/future.rs`          | Darbības uzdevums, gaidot pabeigšanu: stāvoklis, fiksēta garuma rezultāti, lasīšanas buferis un rakstīšanas buferis. |
| `src/error.rs`           | Iekšējās kļūdu kategorijas un pabeigšanas stāvokļa dekodēšana.       |
| `src/event_queue.rs`     | Notikumu rindkopa montāžai, katalogiem un konsolei.                   |
| `src/op.rs`              | Deskriptora darbības kodi, opciju biti un pabeigšanas karognīši.      |
| `src/fs.rs`              | `FsDriver` reālizācija un `BareFile`.                                  |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` reāalizācija: kopīgas katalogi un toša informācija.  |
| `src/net.rs`             | `NetDriver` reālizācija, `BareSock`, `BareUnboundSock` un `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` reāalizācija, `BareDirWatch` un kataloga notikumu rindkopa. |
| `src/mount.rs`           | `MountWatchDriver` reāalizācija, `BareMountWatch` un karstās izslēgšanas notikumu rindkopa. |
| `src/shm.rs`             | `ShmDriver` reālizācija un `BareShmRegion`.                            |
| `src/proc.rs`            | `ProcSpawnDriver` reāalizācija un iziešanas stāvokļa vaicājumi.       |
| `src/tty.rs`             | `TtyDriver` reāalizācija, `BareRawGuard` un konsoles notikumu rindkopa. |
| `src/signal.rs`          | `SignalDriver` reāalizācija, `BareSignal` un pārtraukuma bitu kartes piegāde. |
| `tests/bare_sim.rs`      | Deterministiska simulācija: pabeigšanas ievietošana, starpkodolu pārtraukumi, laika beigu un atcelšana. |
| `tests/bare_ext_sim.rs`  | Jomu taustu simulācija: tomšu apskaitīšana, montāža, kopīgie lapas, uzdevumi, konsole un signāli. |

## Lietošana un saskarnes

Dēļa līmeņa kods vispirms reālizē tausti, tad nodod vadītāju cirkļa šķībam:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Dēļa līmeņa tausta pamatne: katra metode lasa vai vada atbilstošo aparatūru.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Izlasīt dēļa līmeņa taimeru
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Izsauc SEV
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Pārbaudīt modinājuma paaudzes kodu vēlreiz, tad wfi vai hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Aktivizēt starpkodolu pārtraukumu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pārvietot gaidīto bloku pabeigšanu uz out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pārvietot gaidīto tīkla pabeigšanu uz out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Cirkļa šķībs vispirms izgrūž starptuklājo deskriptorus, ar tiem programmē ierīci, tad gaida pabeigšanu vai starpkodolu modinājumu.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Izlietoj item_li[..n], lai programmētu bloku iekārtu.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptē `Arc<dyn BarePlatHook>`; dēļa līmeņa kods var turēt tā paša tausta roku, lai ievietotu pārtraukumus, kamēr cirkļa šķībs turpina turēt `Rc<BareDriver>`.

### Vadītāji

- `new` / `new_on`: veido vadītāju un modinājuma roku saskaņā ar `DriverCfg`; loģiskais processors pēc noklusējuma ir nulle.
- `with_shared_hook`: veido vadītāju, izmantojot kopīgo taustu, lai dēļa līmeņa pusē varētu turēt pārtraukuma ieeju.
- `now_ns`: lasa dēļa līmeņa monotoņu pulksteni, vienlaikus apmierinot `Clock`.
- `flush_submit`: pārvieto starptuklājo deskriptorus pieejamajā iesniegšanas rindkopā; ja `submit_all` ir nē, katru reizi tiek pārvietots ne vairāk kā 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: pēc ierīces kategorijas ņem deskriptorus, atgriež ierakstīto skaitu.
- `submit_wait`: vispirms iesniedz, tad iztukšo divus pabeigšanas riņķus; ja nav pabeigšanu, pēc laika beigu iet īsajā gaidīšanā vai `wfi`; ja modināts ar starpkodolu pārtraukumu, atgriež nulli.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: aktīvo slots, novecojušo pabeigšanu, jau saņemto pabeigšanu, starptuklājo deskriptoru un gaidāmo deskriptoru skaitītāji.
- `local_wake`: atgriež `BareWake`, kas norāda uz šo cirkli.

### Platforma un topoloģija

- `BarePlatform<H>` reāalizē `Platform`: `probe_topo` atgriež vienkodolu `BareTopo`; `new_driver` veido taustu ar `H::default()`; dēļiem, kam vajag izpildes laikā parametru, tieši izmanto `BareDriver::new_on`.
- `BareTopo::with_core_cnt` veido homogēnus veiktspējas kodolus; `with_cpu_li` akceptē dēļa paša processoru tabulu; `pin_current` reģistrē pašreizējo kodolu; `pin_verify` pārbauda reģistrāciju.
- `BareWake` reāalizē `RemoteWake`: `wake` palielina modinājuma paaudzes kodu un aktivizē starpkodolu pārtraukumu; `wake_from_core` ja avota kodols ir īpašnieka kodols, lieto `sev`.

### Failu sistēma

Ieslēdzot `fs`, reāalizē `FsDriver`; rokas tips ir `BareFile`, `Cap::direct_io` ir patiesi.

- Atvēršana, lasīšana, rakstīšana, sinhronizācija, garuma korekcija, iepriekšrezervēšana, piekļuves ieteikums un aizvēšana visa iet caur bloku iesniegšanas rindkopu; buferi un ceļus pabeigšanai pieder uzdevums.
- `file_stat` un `fs_stat` no slots rezultātu bufera kopē ierīces atpakaļrakstīto `FileStat`; rezultātu buferis ir fiksēts 128 baiti.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` un `fs_sync_dir` atpakaļpilda tikai stāvokli.
- `fs_read_dir` atgriež `Unsupported`: kataloga ierakstiem ir mainīga garuma failu nosaukumi, fiksēta garuma deskriptora ABI to nevar izteikt – dēlim ir nepieciešams pats ierakstu formāts.

### Tīkls

Ieslēdzot `net`, reāalizē `NetDriver`.

- `sock_open` piešķir savienojuma numuru un iesniedz kontroles deskriptoru tīkla iesniegšanas rindkopā; opciju biti skatīt `op` modulī; `sock_adopt` pārvērš nesasaistošu roku par cirkļa īpašu `BareSock`.
- `buf_pool_new` atgriež `BareBufPool`, reģistrējot bloku skaitu un baitus uz bloku; ja bloku skaits vai baiti uz bloku ir nulle, noraida. `ManagedBuf` ir `Vec<u8>`.
- `sock_close` iet caur tīkla pabeigšanas riņķi; pabeigti roku tiek atgriezta.

### Novērošana

Ieslēdzot `watch`, reāalizē `WatchDriver`.

- `dir_watch_open` saglabā ceļu un filtrēšanas biti, noraida tukšu filtru; dēlis, kad cirkļa šķībs saņem kataloga izmaiņas, sauc `inject_dir_event`; vadītājs lāsta notikumu un modina atbilstošo uzdevumu.
- Novērošanas rokas iznīcināšanas laikā tiek notīrts pats notikums un gaidītājs; pat ja nav explicīti izsaukts `dir_watch_close`, nekādas paliekas nav.
- `dir_watch_next` vienu reizi ņem visu šīs novērošanas notikumus; uzdevuma atcelšanas laikā tiek notīrts tikai gaidītājs, notikumi nepaliek.
- `dir_watch_close` ir idempotents; aizvēšanas laikā notikumi tiek izmesti, tālākie gaidījumi atgriež `Closed`.
- `proc_wait_exit` un `raw_fd_wait` iet caur tīkla pabeigšanas riņķi, atbilstoši dekodējot iziešanas stāvokli un gatavības karognīši; ja vienlaikus ir ieslēgts `proc` un pieslēgts tausts, `proc_wait_exit` vispirms vaicā `BareProcHook::wait_exit`; ja tausts atgriež `Unsupported`, atgriežas pie pabeigšanas riņķa.

### Jomu tausti

Visi jomu tausti tiek saglabāti vadītājā `&'static dyn` formā; pieslēgti ar `set_*_hook`, ar `with_*_hook` ķēdes veidā atgriež vadītāju pašu. Nepieslēgti tausti padara atbilstošo izsaukumu atgriež `Unsupported`; `IoDriver::cap()` notīra atbilstošo bitu; `CAP` konstantes joprojām atspoguļo kompilācijas laika iezīmes.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` un `volume_info` atbalsta `FsBulkDirDriver`; `mount_list` montāžas novērošanai sniedz sākotnēju nokrāsu. Kataloga ieraksti tiek tieši ražoti dēļa līmeņa lasāmo tomšu slāņa, neiet caur bloku deskriptoriem.
- `MountWatchDriver` (`watch`): `mount_watch_open` pirmo atvēršanu ar taustām sēklas nokrāsu; dēlis ar `inject_mount_event` ziņo par karstās ielikt/izņemt; vadītājs atjaunina nokrāsu un modina gaidījos uzdevumus. Ja viens novērotājs uzkrāj vairāk par 8 notikumiem, tie tiek salikti vienā `Overflow`; izsaucejamajam jāatlasa `mount_list`. Rokas nes īpašnieka identifikatoru; nododot citam vadītājam, atgriež `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` no rezervēto fizisko lapu kopas atgriež tiešās kartes bāzes adresi un fizisko roku; vadītājs pārbauda izlīdzināšanu un garumu; `BareShmRegion` iznīcināšanas laikā ar `shm_free` atgriež kvotu. Pēc noklusējuma izlīdzināšana 4 KiB; `shm_create_aligned` atbalsta līdz 16 KiB; `shm_from_raw` ar `shm_adopt` pārņem pārraidītu reģionu; pēc noklusējuma atgriež `Unsupported`.
- `BareProcHook` (`proc`): `spawn` atgriež pid un standarta plūsmu cauruļvada rokas; `signal` piegādā `ProcSignal`; `wait_exit` ziņo par `ProcExitStatus`; `proc_wait_status` atklāj iziešanas stāvokļa vaicājumu.
- `BareConsoleHook` (`tty`): `info` atgriež `TtyInfo`; `set_raw` atgriež pirms pārslēgšanas izejas stāvokli; `BareRawGuard` iznīcināšanas laikā precīzi atjauno šo stāvokli, droši ievietojams. Dēlis ar `inject_tty_event` ziņo par pogu, aborta taustiņu vai loga izmēra izmaiņas; `tty_next_event` modina gaidījos uzdevumus.
- `BareSignalHook` (`signal`): pārtraukuma apstrāde tikai uzliek atomāro bitu karti; `take_pending` uz cirkļa kodolu iztukšo; vadītājs katru signāla veidu lāsta uz tā novērošanu, kas to pieprasījusi, un modina uzdevumus; atkārtojusies signāli tiek apvienoti. `inject_signal`/`inject_signal_set` – cirkļa šķībam tieši piegādāt. Novērošanas rokas arī pārbauda īpašnieku; ārējas rokas atgriež `InvalidInput`.

## Deskriptora ABI

`BareSubmitItem` ir `#[repr(C)]` 12 lauku deskriptors (ar `_pad` skaidru aizpildīšanas lauku); `slot_key` nulle nozīmē tikai kontrole, bez pabeigšanas saņemšanas. `op` modulī tiek doti stabilie darbības kodi:

- Failu darbības no 1 līdz 16; tīkla darbības 32 un 33; novērošanas darbības 48 un 49.
- `flag` nēsā atvēršanas opcijas, sinhronizācijas līmenis, piekļuves ieteikums vai gatavības virziens; `handle` ir faila, savienojuma, novērošanas vai procesa roka; `off` kopā ar `arg0`, `arg1` nēsā nobīdes un papildu skalāri; `addr` kopā ar `len` raksturo ievadi; `out_addr` kopā ar `out_len` raksturo fiksēta garuma izvadi.

`BareDoneItem` ir `#[repr(C)]` 16 baitu ieraksts: `slot_key` norāda uz slots; `res` ir baitu skaits, roka vai negatīvs stāvoklis; `flag` ir gatavības vai iziešanas karognīši. Negatīvie stāvokļi tiek kartēti uz `IoError`; sākotnējie kodi tiek saglabāti.

## Atkarības un stāvoklis

Atkarīgs tikai no [hio_trait](https://crates.io/crates/hio_trait) un [hio_slab](https://crates.io/crates/hio_slab), abiem ar izslēgtām noklusētajām iezīmēm.

Pabeigšanas slotu tabulas atkārtoti izmanto `hio_slab::PagedSlab` un `InFlightSlot`; signālu sloti atkārtoti izmanto `SignalTable`; karšanas, konsoles un kataloga notikumu rindas atkārtoti izmanto `GenSlab` un `VecDeque`. Paaudzes validācija un pamošanas aizvietošana tāpēc tiek realizētas tikai reizi kopīgajā slānī, `no_std` un `alloc` ierobežojumi nemainās.
