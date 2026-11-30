# hio_bare

hio sin blottmaskin- og unikernel-bakende. Det erstattar operativsystemkall med ein `BarePlatHook` levert av platenivåkoden: monoton klokke, kort ventetid via `sevl`/`wfe`, lang slumring via `wfi` og mellomkjerneinterruptar, samt to fullføringsringer for blokkeiningar og nettverkskort. Fagfeltsevner som volumoppføring, monteringsovervaking, delt minne, oppgåveisolasjon, konsoll og signal vert kopla inn via pluggbare fagfeltshakar, utan å presse alle einingane inn i eitt og same grensesnitt.

Drivverket avheng berre av `core` og `alloc`, og kan kompilerast direkte på `target_os = "none"`. Innsending er framleis styrt av lupp-tråden: ved kjøring henta utforskrivarar frå innsendingskoen og programmera drivverket, og etter at drivverket er ferdig vert `BareDoneItem` skrive tilbake i fullføringsringen til hokken. Hoken gjer berre interrupt-sides operasjonar utan allokering og utan blokkerande lås. Domenehokkar køyrer synkront på eigarkjernen, kan halde ei plate-lås i kort tid, men må ikkje blokkere eller sove.

## Kjerneeigenskapar

- To innsendingsrings og to fullføringsrings: blokkdrivverk- og nettforespurnader køyr i eigne køar, platekoden hentar utforskrivarar frå køen, og interrupt-sida fyller tilbake fullføring etter sluttanacøkkel.
- Vekslingsbasert slot-tabell: drivverket reserverer ingen slot ved oppstart, kapasiteten aukar side for side med fyrste skriving inntil `sq_cap`-tak, og slottetadresa er stabil heile utforskrivarar sine levetid.
- Serietalet mot gjenbruk: ved frisetaking av slot aukar serietalet, seint komne fullføringar etter oppgåve-avbrot blir telde som utdaterte fordi serietalet ikkje stemmer, og treffar ikkje gjenbrukte slot.
- Null-tap-vakking: før soving vert vakkingsserietalet og fullføringscounten validerte i same kritiske område, kort venting skjer med `sevl`/`wfe`, lang venting med `wfi` pluss inter-kjerne-interrupt.
- Ortogonal eigenskapar: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` er kvar for seg; alle er av som standard, og kan kombinerast fritt ved kompilering til `aarch64-unknown-none` og `x86_64-unknown-none`.
- Pluggbare domenehokkar: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` monterast via `BareDriver::set_*_hook` (eller `with_*_hook`); ved mangel på hokk gir tilhørande evne `Unsupported`, og `cap()` slår av den eigenskapen.
- Handtak-tilhøyring: monterings- og signal-lyttarhandtak bær ein eigaridentifisering, overgjeve til anna drivverk gir `InvalidInput`, og unngår feiloperasjonar på uavhengige slot.
- Ingen avheng av standardbiblioteket: indre drivarfeil handskriver ein `Display`-implementasjon og konverterer til `hio_trait::IoError`, og bevarer den opphavlege statuskoden frå eininga; fagfeltshakar returnerer `IoResult` direkte, og det offentlege grensesnittet openber ikkje indre feilenum.

## Fyllaging

| Fil                      | Innhald                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksport og opne grensesnitt.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` og portabel `BareNullHook`.         |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` og slot-tabell.|
| `src/future.rs`          | Oppgåve som ventar på fullføring: status, fastlengd resultat, les- og skrivebuffar. |
| `src/error.rs`           | Interne feilklassifiseringar og fullføringsstatus-dekoding.       |
| `src/event_queue.rs`     | Hendingako som delast mellom montering, katalogar og konsoll.     |
| `src/op.rs`              | Utforskrivar-operasjonskodar, valbitar og fullføringsflagg.       |
| `src/fs.rs`              | `FsDriver`-implementasjon og `BareFile`.                          |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`-implementasjon: bulk-katalogar og volümdata.     |
| `src/net.rs`             | `NetDriver`-implementasjon, `BareSock`, `BareUnboundSock` og `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver`-implementasjon, `BareDirWatch` og katalog-hendingoko.|
| `src/mount.rs`           | `MountWatchDriver`-implementasjon, `BareMountWatch` og hotplug-hendingako. |
| `src/shm.rs`             | `ShmDriver`-implementasjon og `BareShmRegion`.                     |
| `src/proc.rs`            | `ProcSpawnDriver`-implementasjon og avslutningsstatus-spuring.     |
| `src/tty.rs`             | `TtyDriver`-implementasjon, `BareRawGuard` og konsoll-hendingako. |
| `src/signal.rs`          | `SignalDriver`-implementasjon, `BareSignal` og interrupt-bitmap-levering. |
| `tests/bare_sim.rs`      | Deterministisk simulering: fullføringsinnspjæting, inter-kjerne-interrupt, tidsutgong og avbrot. |
| `tests/bare_ext_sim.rs`  | Domenehokk-simulering: volümopptal, montering, delte sider, oppgåver, konsoll og signal. |

## Bruk og grensesnitt

Platekoden implementerer fyrst hokken, og overgjev deretter drivverket til lupp-tråden:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Platehokk-skjlett: kvar metode les eller driv tilhørande hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Les plate-tidaramaren
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Utløys sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Gjenkontrollér vakkingsserietalet, deretter wfi eller hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Utløys inter-kjerne-interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt ventande blokk-fullføringar til out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt ventande nett-fullføringar til out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Lupp-tråden først spolar ut midlaga utforskrivarar, programmerar drivverket med dei, så ventar på fullføring eller kryss-kjerne-vakking.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmer blokkdrivverket med item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` tek imot `Arc<dyn BarePlatHook>`, platekoden kan halde på handtalet til same hokk for interrupt-innsprøytjing, medan lupp-tråden framleis held `Rc<BareDriver>`.

### Drivverk

- `new` / `new_on`: skaper drivverk og vakkingshandtak etter `DriverCfg`, logiske prosessarar standarder på null.
- `with_shared_hook`: skaper drivverk med delt hokk, slik at platesida kan halde ein interrupt-ingang.
- `now_ns`: les plate monotone klokka, og oppfyller samstundes `Clock`.
- `flush_submit`: flyt midlagde utforskrivarar til tilgjengeleg innsendingsko; når `submit_all` er fals flytast i det maks 32 per gong.
- `drain_blk_submit_li` / `drain_net_submit_li`: tek ut utforskrivarar etter drivverkstype, returnerer talet på skrivne poster.
- `submit_wait`: sender fyrst, så tømjer to fullføringsrings; ved ingen fullføring går ein i kort venting eller `wfi` etter tidsavgrens, vakking av inter-kjerne-interrupt gir null-avslagsord.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: tellingar av slot i gang, utdaterte fullføringar, hoggne fullføringar, midlagde utforskrivarar og ventande utforskrivarar.
- `local_wake`: returnerer ein `BareWake` som peikar til denne luppen.

### Plattform og topologi

- `BarePlatform<H>` implementerer `Platform`: `probe_topo` returnerer enkjerna `BareTopo`, `new_driver` bygger hokk med `H::default()`; plater som treng kjørtidsparametrar bruker `BareDriver::new_on` direkte.
- `BareTopo::with_core_cnt` bygger homogene ytingskjerar, `with_cpu_li` tek imot plates eigen prosessortabell; `pin_current` noterer gjeldande kjerne, `pin_verify` konfronterer notata.
- `BareWake` implementerer `RemoteWake`: `wake` aukar vakkingsserietalet og utløyser inter-kjerne-interrupt, `wake_from_core` brukar `sev` når kjeldekjernen er eigarkjernen.

### Filsystem

Med `fs` aktivert implementerast `FsDriver`, handtaktypen er `BareFile`, og `Cap::direct_io` er sann.

- Opne, les, skriv, synk, lengdjustering, forhandsallokering, tilgangsforeslaging og stenging går alle gjennom blokk-innsendingskoen; buffar og stiar held oppgåven inntil fullføring.
- `file_stat` og `fs_stat` kopierer drivverks `FileStat`-respons ut frå slot-resultatbuffa; resultatbuffa er fastsett til 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` og `fs_sync_dir` fyller berre tilbake status.
- `fs_read_dir` returnerer `Unsupported`: katalogposter har variabelengd filnamn, fastlengd UTFORSKRIVAR-ABI kan ikkje uttrykkje dette, plater treng eigen postformat.

### Net

Med `net` aktivert implementerast `NetDriver`.

- `sock_open` tildelegjer sokkel-númer og sender kontroll-utforskrivarar til nett-innsendingskoen, valbitar finn ein i `op`-modulen; `sock_adopt` gjer eit ubunde handtak om til luppen eigd `BareSock`.
- `buf_pool_new` returnerer `BareBufPool`, noterar blokketall og byte per blokk; null blokker eller null byte per blokk blir avvist. `ManagedBuf` er `Vec<u8>`.
- `sock_close` går gjennom nett-fullføringsringen, handtak vert overgjeve tilbake etter fullføring.

### Lyttar

Med `watch` aktivert implementerast `WatchDriver`.

- `dir_watch_open` lagrar sti og filtreringsbitar, avviker tom filtrering; når plata hentar katalogendringar på lupp-tråden kallar ein `inject_dir_event`, drivverket ligger hendinga og vekkar tilhørande oppgåve.
- Når lyttarhandtak dekonstruerast, reingjer ein eigne hendingar og ventande, og inga rest blir igjen utan eksplisitt `dir_watch_close`.
- `dir_watch_next` tek alle hendingar for denne lyttaren i eitt tak; ved oppgåve-avbrot reingjer ein berre ventande, utan at hendingar vert attendyrande.
- `dir_watch_close` er idempotent, hendingar etter stenging kastast vekk, seinare vent gjev `Closed`.
- `proc_wait_exit` og `raw_fd_wait` går gjennom nett-fullføringsringen, dekode respektivt avslutningsstatus og klar-flagg; dersom `proc` er aktivert og hokk er montert, spør `proc_wait_exit` fyrst `BareProcHook::wait_exit`, og fell tilbake til fullføringsringen når hokken gjev `Unsupported`.

### Domenehokkar

Domenehokkar er alle lagre som `&'static dyn` i drivverket, monterast med `set_*_hook` og returnerte kjedeform med `with_*_hook`. Umonterte hokkar gjer at tilhørande kall returnerer `Unsupported`, og `IoDriver::cap()` ryddar tilsvarande bit; `CAP`-konstanten speglar framleis kompilertidseigenskapar.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` og `volume_info` understøtter `FsBulkDirDriver`; `mount_list` gjer initialt snapskot for monteringslyttaren. Katalogposter produserast direkte av plates ber-aleen volüm-lag, ikkje via blokk-UTFORSKRIVAR.
- `MountWatchDriver` (`watch`): `mount_watch_open` såar snapskot via hokken ved fyrste opning; plata rapporterer hotplug med `inject_mount_event`, drivverket oppdaterer snapskot og vekkar ventande oppgåver. Når éin lyttar har meir enn 8 ventande, faldast dei til éin `Overflow`, kaller bør gjenlesse `mount_list`. Handtak bær eigaridentifisering, overgjeve til anna drivverk gjev `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnerer direkte-mappaings-bases og fysisk handtak frå forbeholdne fysiske sider; drivverket kontrollerer justering og lengd, `BareShmRegion` gjevar kvotane tilbake via `shm_free` ved dekonstruksjon. Standard justering 4 KiB, `shm_create_aligned` støttar opp til 16 KiB; `shm_from_raw` overtek overførte område via `shm_adopt`, standard gjev `Unsupported`.
- `BareProcHook` (`proc`): `spawn` returnerer pid og standardstrøm-rør-handtak, `signal` leverer `ProcSignal`, `wait_exit` rapporterer `ProcExitStatus`; `proc_wait_status` avdekkar avslutningsstatus-spuring.
- `BareConsoleHook` (`tty`): `info` returnerer `TtyInfo`, `set_raw` returnerer råtilstanden før skifte; `BareRawGuard` gjenoppretter nøyaktig den tilstanden ved dekonstruksjon, og kan trygt nestes. Plata rapporterer tastetrykk, abort-tast eller endring av vindusstorleik med `inject_tty_event`, `tty_next_event` vekkar ventande oppgåver.
- `BareSignalHook` (`signal`): interrupt-handteraren set berre atomar bitmap, `take_pending` tømjer på lupp-kjernen; drivverket lager kvar signaltype på lyttaren som ba om det og vekkar oppgåva, dublette signal vert samla. `inject_signal`/`inject_signal_set` er for lupp-tråden å levere direkte. Lyttarhandtak validerer òg eigar, eksterne handtak gjev `InvalidInput`.

## Utforskrivar ABI

`BareSubmitItem` er ein `#[repr(C)]`-utforskrivar med 12 felt (inkludert eksplisitt `_pad`-felt), `slot_key` på null tyder berre kontroll utan fullføringsinnsamling. `op`-modulen gjev stabile operasjonskodar:

- Filsystemoperasjonar 1 til 16, nettoperasjonar 32 og 33, lyttaroperasjonar 48 og 49.
- `flag` bærer opne-opsjonar, synkroniseringsnivå, tilgangsforeslaging eller klar-retning; `handle` er fil-, sokkel-, lyttar- eller prosesshandtak; `off` og `arg0`, `arg1` bærer offset og ekstra skalarar; `addr` og `len` skildrar inndata, `out_addr` og `out_len` skildrar fastlengd utdata.

`BareDoneItem` er ein `#[repr(C)]`-post på 16 byte: `slot_key` peikar tilbake til slot, `res` er bytetall, handtak eller negativ status, `flag` er klar- eller avslutningsflagg. Negativ status mappast til `IoError`, originalkoden vert bevart.

## Avhengingar og tilstand

Berre avhengig av [hio_trait](https://crates.io/crates/hio_trait) og [hio_slab](https://crates.io/crates/hio_slab), begge med standardfunksjonar stengde.

Fullføringsplattabellen gjenbrukar `hio_slab::PagedSlab` og `InFlightSlot`; signalplattar gjenbrukar `SignalTable`; montering-, konsoll- og kataloghendingskøar gjenbrukar `GenSlab` pluss `VecDeque`. Generasjonsvalidering og vekking/utskifting er difor berre implementert ein gong i det delte laget, med `no_std`- og `alloc`-avgrensingar uendra.
