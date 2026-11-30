# hio_bare

La nudmetala kaj unikernela fono de hio. Ĝi anstataŭas operaciumajn vokaĵojn per `BarePlatHook` provizita de plata nivela kodo: monota horloĝo, `sevl`/`wfe` mallonga atendado, `wfi` longa dormo kaj internukla interrompo, plu du kompletigaj ringoj por blokaparatoj kaj reteraj adaptoroj. Voluma enumeracio, mont-observo, komunmemoro, taska izolado, konsolo kaj signaloj — tiuj domajnaj kapabloj kupleziĝas tra elpreneblaj domajnaj hokoĵoj, sen neceso forci ĉiujn aparatojn en unu sama interfaĝo.

La duktero dependas nur de `core` kaj `alloc`, kaj kompilaĵeblas rekte sur `target_os = "none"`. Submetado restas sub la regado de la cikladukto: la ekzekuttempo prenas deskriptorojn el la submet-voĉo kaj programas la ĉejelon; post ĉejela fino, ĝi plenigas `BareDoneItem` en la kompletad-ringon de la haketo; la haketo faras nur senalokiajn, neblokeca-ŝlosilajn operaciojn de la interrupta flanko. Domena haketoj ekzekutas sinkronie sur la posedanta nukleo, povas breve teni placan ŝlosilon, sed ne povas bloki aŭ dormi.

## Ĉefaj trajtoj

- Du submet-ringoj kaj du kompletad-ringoj: blokaj ĉejeloj kaj retaj petoj viciĝas aparte; placa kodaro prenas deskriptorojn laŭ la voĉo; la interrupta flanko plenigas kompletadon laŭ slot-ŝlosiloj.
- Slot-tablo kreskas laŭ bezono: la duktero ne rezervas slotojn ĉe la ekstarto; la kapablo kreskas paĝe post la unua skribo ĝis la `sq_cap`-limo; la slot-adreso restas stabila tra la tuta vivodaŭro de la deskriptoro.
- Generacia kodo kontraŭ reuzo: ĉe slot-liberigo la kodo pliiĝas; malfrua kompletado post taska nuligo, pro nekonformeco de la kodo, kalkuliĝas kiel malnova kompletado kaj ne atingas reuzitan sloton.
- Nulperdo vekiĝo: antaŭ dormo, en la sama kritika zono, kontroli la veki-kodon kaj la kompletadnombron; mallonga atendo uzas `sevl`/`wfe`, longa atendo uzas `wfi` kun interkerna interruptado.
- Orthogaj trajtoj: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` estas ĉiuj sendependaj; defaŭte ĉiuj estas malŝaltitaj, kaj ajna kombinaĵo povas esti kompilita por `aarch64-unknown-none` kaj `x86_64-unknown-none`.
- Forpreneblaj domena haketoj: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ligas per `BareDriver::set_*_hook` (aŭ `with_*_hook`); se mankas haketo, la koresponda kapablo revenas `Unsupported`, kaj `cap()` ankaŭ malŝaltas tiun kapablon.
- Manĝila posed-ekzamenado: mont-observaj kaj signal-observaj manĝiloj portas posedan identigilon; se donitaj al alia duktero, revenas `InvalidInput`, ne miskoraktante nerelatan sloton.
- Sen standarda biblioteka dependeco: enaj eraroj de laŭritro havas mane skribitan `Display`-realigon kaj konvertiĝas al `hio_trait::IoError`, konservante la originajn stat-kodojn de la aparato; domajnaj hokoĵoj rekte revenas `IoResult`, kaj la publikaj interfaĝoj ne malkaŝas enajn erarajn enumojn.

## Dosiera disponeco

| Dosiero | enhavo |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs` | Modula eksporto kaj publikaj interfacoj. |
| `src/hook.rs` | `BarePlatHook`, `BareDoneItem` kaj portabla `BareNullHook`. |
| `src/driver.rs` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` kaj slot-tablo. |
| `src/future.rs` | Atenda operacia tasko: stato, fiks-longa rezulto, leg-bufro kaj skribo-bufro. |
| `src/error.rs` | Interna erara klasigo kaj kompletad-stata kodigo. |
| `src/event_queue.rs` | Komuna eventa voĉo por montado, dosierujo kaj konsolo. |
| `src/op.rs` | Deskriptoraj oper-kodoj, opcibitoj kaj kompletad-flagbitoj. |
| `src/fs.rs` | `FsDriver`-realigo kaj `BareFile`. |
| `src/fs_bulk.rs` | `FsBulkDirDriver`-realigo: bulkdosierujoj kaj volumaj informoj. |
| `src/net.rs` | `NetDriver`-realigo, `BareSock`, `BareUnboundSock` kaj `BareBufPool`. |
| `src/watch.rs` | `WatchDriver`-realigo, `BareDirWatch` kaj dosieruja eventa voĉo. |
| `src/mount.rs` | `MountWatchDriver`-realigo, `BareMountWatch` kaj varmet-ŝalt-eventa voĉo. |
| `src/shm.rs` | `ShmDriver`-realigo kaj `BareShmRegion`. |
| `src/proc.rs` | `ProcSpawnDriver`-realigo kaj elira stat-konsulto. |
| `src/tty.rs` | `TtyDriver`-realigo, `BareRawGuard` kaj konsola eventa voĉo. |
| `src/signal.rs` | `SignalDriver`-realigo, `BareSignal` kaj interrupt-bitmapa livero. |
| `tests/bare_sim.rs` | Determinisma simulado: kompletad-inmeto, interkernaj interruptadoj, tempolimoj kaj nuligoj. |
| `tests/bare_ext_sim.rs` | Domena haketa simulado: voluma enumerado, montado, komuna paĝo, taskoj, konsolo kaj signaloj. |

## Uzado kaj interfacoj

Placa kodaro unue realas la haketon, poste transdonas la dukteron al la cikladukto:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Placa haketa skeletro: ĉiu metodo legas aŭ pilotas la korespondan ĉejelon.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Legu placan tempomarkilon
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Provoke sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Rekontroli la veki-kodon, poste wfi aŭ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Provoke interkernan interrupton
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Movu atendantajn blok-komplotojn al out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Movu atendantajn ret-komplotojn al out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // La cikladukto unue elŝvelas provizorajn deskriptorojn, uzas ilin por programi la ĉejelon, poste atendas kompletadon aŭ interkernan vekiĝon.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programu la blok-ĉejelon per item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptas `Arc<dyn BarePlatHook>`; placa kodaro povas konservi saman haketal-manĝilon por interruptad-inmeto, dum la cikladukto daŭre tenas `Rc<BareDriver>`.

### Duktero

- `new` / `new_on`: kreas la dukteron kaj vek-manĝilon laŭ `DriverCfg`; la logika procesoro defaŭte estas nulo.
- `with_shared_hook`: kreas la dukteron per komuna haketo, por ke la placa flanko povu konservi interruptan enirejon.
- `now_ns`: legas la placan monotontan horloĝon, kaj plenumas `Clock`.
- `flush_submit`: transloĝas provizorajn deskriptorojn al alirebla submet-voĉo; se `submit_all` estas malpra, maksimume 32 transloĝas po fojo.
- `drain_blk_submit_li` / `drain_net_submit_li`: forprenas deskriptorojn laŭ ĉejela kategorio, revenas la skribitan nombron.
- `submit_wait`: unue submetas, poste malplenas la du kompletad-ringojn; sen kompletado, laŭ la tempolimo eniras mallongan aŭdaĵon aŭ `wfi`; se vekita per interkerna interruptado, revenas nulo.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: nombron de slotoj en vojaĝo, malnovaj kompletadoj, rekoltitaj kompletadoj, provizoraj deskriptoroj kaj atendaj deskriptoroj.
- `local_wake`: revenas `BareWake` indikantan al ĉi-ciklo.

### Platformo kaj topologio

- `BarePlatform<H>` realas `Platform`: `probe_topo` revenas ununuklean `BareTopo`; `new_driver` konstruas haketon per `H::default()`; tabloj bezantaj ekzekuttempajn parametrojn rekte uzu `BareDriver::new_on`.
- `BareTopo::with_core_cnt` konstruas izomorfajn rendimento-nukleo; `with_cpu_li` akceptas la tabelon de procesoroj de la tablo; `pin_current` registras la aktualan nukleon; `pin_verify` kontrolas la registraton.
- `BareWake` realas `RemoteWake`: `wake` pliiĝas la veki-kodon kaj provas interkernan interrupton; `wake_from_core`, se la fonta nukleo estas la posedanta nukleo, uzu `sev` anstataŭe.

### Dosiersistemo

Kiam `fs` estas ŝaltita, realas `FsDriver`; la manĝila tipo estas `BareFile`; `Cap::direct_io` estas vera.

- Malfermo, lego, skribo, sinkronigo, long-korekto, antaŭaloko, aliro-sugesto kaj fermo ĉiuj iras per la blok-submet-voĉo; la bufroj kaj vojoj estas tenataj de la tasko ĝis la kompletado.
- `file_stat` kaj `fs_stat` kopias la `FileStat`-on skribitan de la ĉejelo el la slot-rezultat-bufro; la rezult-bufro estas fikse 128 bajtoj.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` kaj `fs_sync_dir` nur plenigas staton.
- `fs_read_dir` revenas `Unsupported`: dosierujaj registriloj portas variablan nomlongon; la fiks-longa deskriptora ABI ne povas priskribi ĉi-in; la tablo bezonas sian propran registrilan formaton.

### Reto

Kiam `net` estas ŝaltita, realas `NetDriver`.

- `sock_open` allokis soketa numeron kaj sendas kontrolan deskriptoron al la ret-submet-voĉo; opcibitaj vartoj vidas en la `op`-modulo; `sock_adopt` transformas ne-ligitan manĝilon en cikladukta `BareSock`.
- `buf_pool_new` revenas `BareBufPool`, registrante la fragmentan nombron kaj bajtojn po fragmento; se la fragmenta nombro aŭ bajtoj po fragmento estas nulo, ĝi rifuzas. `ManagedBuf` estas `Vec<u8>`.
- `sock_close` iras per la ret-kompletad-ringo; post kompletado la manĝilo estas restarigita.

### Observado

Kiam `watch` estas ŝaltita, realas `WatchDriver`.

- `dir_watch_open` konservas la vojon kaj filtr-bitojn, rifuzante malplenan filtron; la tablo, post aki dosierujan ŝanĝon sur la cikladukto, vokas `inject_dir_event`; la duktero tenas la eventon kaj vekas la korespondan taskon.
- Ĉe la dekonstruo de observ-manĝilo, la propraj eventoj kaj atendantoj estas forigitaj; eĉ sen eksplicita `dir_watch_close` nenio restas.
- `dir_watch_next` forprenas ĉiujn eventojn de tiu observo unufoje; ĉe taska nuligo nur la atendantoj forigas, neniam eventoj restas.
- `dir_watch_close` estas idempotenta; eventoj post fermado forĵetas, poste atendo revenas `Closed`.
- `proc_wait_exit` kaj `raw_fd_wait` iras per la ret-kompletad-ringo, kodante eliran staton kaj pret-flagon respektive; se `proc` estas samtempe ŝaltita kaj haketo estas ligita, `proc_wait_exit` unue konsultas `BareProcHook::wait_exit`; se la haketo revenas `Unsupported`, ĝi falas al la kompletad-ringo.

### Domena haketoj

Domena haketoj ĉiuj estas konservitaj en la duktero kiel `&'static dyn`, ligitaj per `set_*_hook` kaj ĉen-revenantaj per `with_*_hook` kiel la duktero mem. Senhaketa voko revenas `Unsupported`; `IoDriver::cap()` forigas la korespondan biton; la `CAP`-konstanto daŭre reflektas kompiltajn trajtojn.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` kaj `volume_info` subtenas `FsBulkDirDriver`; `mount_list` provizas komencajn bildojn por mont-observo. Dosierujaj registriloj produktas de la placa nur-lega voluma tavolo, ne irante per blokaj deskriptoroj.
- `MountWatchDriver` (`watch`): `mount_watch_open` ĉe la unua malfermo semas bildon per la haketo; la tablo raportas varmet-ŝaltadon per `inject_mount_event`; la duktero ĝisdatigas la bildon kaj vekas atendajn taskojn. Se unu observo amas pli ol 8 eventojn, ĝi faldiĝas en unu `Overflow`; la vokanto devas re-legi `mount_list`. La manĝilo portas posedan identigilon; se donita al alia duktero, ĝi revenas `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` revenas rektan map-bazon kaj fizikan manĝilon el la rezervita fizika paĝ-poolo; la duktero kontrolas kongruon kaj longon; ĉe la dekonstruo de `BareShmRegion`, la kvoto redonas per `shm_free`. Defaŭta kongruo estas 4 KiB; `shm_create_aligned` subtenas ĝis 16 KiB; `shm_from_raw` prenas translokigitan regionon per `shm_adopt`; sen haketo ĝi revenas `Unsupported`.
- `BareProcHook` (`proc`): `spawn` revenas pid-on kaj standardan flus-rurmanĝilon; `signal` liveras `ProcSignal`; `wait_exit` raportas `ProcExitStatus`; `proc_wait_status` malkaŝas eliran stat-konsulton.
- `BareConsoleHook` (`tty`): `info` revenas `TtyInfo`; `set_raw` revenas la antaŭ-ŝaltan brutan staton; ĉe la dekonstruo de `BareRawGuard`, la stato precize restaras, sekure neesteblita. La tablo raportas klavojn, ĉes-klaŭson aŭ fenestra grand-ŝanĝon per `inject_tty_event`; `tty_next_event` vekas atendajn taskojn.
- `BareSignalHook` (`signal`): la interrupt-praktikisto nur metas atomajn bitojn; `take_pending` malplenas sur la cikle nukleo; la duktero tenas ĉiun signalon sur la observo, kiu petis ĝin, kaj vekas la taskon; duplikataj signaloj kunfandiĝas. `inject_signal`/`inject_signal_set` estas disponeblaj por la cikladukto rekte liveri. Observ-manĝiloj ankaŭ kontrolas posedon; eksteraj manĝiloj revenas `InvalidInput`.

## Deskriptora ABI

`BareSubmitItem` estas `#[repr(C)]` 12-kampana deskriptoro (inkluzive eksplican `_pad`-plenkampon); `slot_key` nula signifas nur kontrolon, sen kompletad-respondado. La `op`-modulo donas stabilajn oper-kodojn:

- Dosieraj operoj de 1 ĝis 16, retaj operoj 32 kaj 33, observaj operoj 48 kaj 49.
- `flag` portas malfermajn opciojn, sinkronan nivelon, aliro-sugestion aŭ pret-direkton; `handle` estas dosiera, soketa, observo aŭ procesa manĝilo; `off` kaj `arg0`, `arg1` portas ofsaton kaj aldonajn skalorojn; `addr` kaj `len` priskribas enigojn, `out_addr` kaj `out_len` priskribas fiks-longajn eligojn.

`BareDoneItem` estas `#[repr(C)]` 16-bajta registrilo: `slot_key` reindikas al la slot; `res` estas bajtnombro, manĝilo aŭ negativa stato; `flag` estas pret- aŭ elira flago. Negativa stato mapas al `IoError`; la originala kodo konserviĝas.

## Dependeco kaj stato

Dependas nur de [hio_trait](https://crates.io/crates/hio_trait) kaj [hio_slab](https://crates.io/crates/hio_slab), ambaŭ kun defaŭtaj trajtoj malsŝaltitaj.

La kompletigaj fosaĵoj tabeliĝas per reuzo de `hio_slab::PagedSlab` kaj `InFlightSlot`; la signalaj fosaĵoj reuzas `SignalTable`; la mont-, konsol- kaj direktoriaj eventovicoj reuzas `GenSlab` kun `VecDeque`. Generacia validigo kaj veka anstataŭigo do realziĝas nur unufoje en la komuna tavolo; la `no_std` kaj `alloc`-limoj restas senŝanĝaj.
