# hio_bare

Ang mga backend na bare-metal at unikernel ng hio. Gumagamit ito ng isang `BarePlatHook` na ibinibigay ng board-level code sa halip na mga system call ng operating system: monotonic na orasan, maikling paghihintay gamit ang `sevl`/`wfe`, mahabang pagtulog gamit ang `wfi`, mga interrupt sa pagitan ng mga core, at dalawang completion ring para sa mga block device at network card. Ang mga kakayahang pang-domain gaya ng volume enumeration, mount monitoring, shared memory, task isolation, console, at signal ay isinasama sa pamamagitan ng mga pluggable na domain hook, nang hindi isinisiksik ang lahat ng device sa iisang interface.

Ang driver ay nagdedepende lamang sa `core` at `alloc`, at direktang maaaring kumompila sa `target_os = "none"`. Ang submission ay nananatiling hawak ng loop thread: hihilan ng runtime ang mga descriptor mula sa submit queue at pumupugad ng device; pagkatapos ng device completion, ibinabalik ang `BareDoneItem` sa completion ring ng hook, at ang hook ay gumagawa lamang ng mga interrupt-side operation na walang allocation at walang blocking lock. Ang mga domain hook ay pumasasagawa nang sync sa owner core, maaaring pantay na hawakan ang board-level lock, ngunit hindi man lang dapat mag-block o mag-sleep.

## Pangunahing Katangian

- Dalawang submit ring at dalawang completion ring: ang mga request ng block device at network ay magkakahiwalay na nakakuha, ang board-level code ay hihila ng mga descriptor ayon sa queue, at ang interrupt side ay ibinabalik ang completion ayon sa slot key.
- On-demand na paglago ng slot table: sa pagbukas ng driver, walang na-allocating na slot; ang capacity ay lumalago sa bawat page sa unang pagsulat hanggang sa limit ng `sq_cap`, at ang mga slot address ay nananatiling matatag sa buong lifecycle ng descriptor.
- Generasyon number laban sa reuse: pag-iiwan ng slot, naiiiba ang generasyon number; ang mga completion na dumating pagkatapos ng task cancellation ay binibigyang stale completion dahil hindi kasabay ang generasyon, at hindi nito mapupuntahan ang nareuse na slot.
- Zero-lost wakeup: bago mag-sleep, sinusuri ang wake generation at completion count sa iisang critical section; ang maikling wait ay gumagamit ng `sevl`/`wfe`, ang matagal na wait ay gumagamit ng `wfi` na may inter-core interrupt.
- Ortogonal na feature: ang `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ay bawat isa ay independiente; lahat ay pino-off nang default, at maaaring i-compile sa anumang kombinasyon sa `aarch64-unknown-none` at `x86_64-unknown-none`。
- Plugable na domain hook: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ay ina-mount gamit ang `BareDriver::set_*_hook`; kapag walang hook, ang korespondenteng capability ay bumubalik ng `Unsupported`, at ang `cap()` ay isasara rin ang capability na iyon.
- Pagpapatupad ng pagkakahawak ng handle: ang mga mount watch at signal watch handle ay may owner identifier; kapag ibinigay sa ibang driver, bumabalik ng `InvalidInput`, at hindi mawawala ang mga relasyon sa iba pang slot.
- Walang dependensiya sa standard library: mano-manong ipinapatupad ng mga panloob na error ng driver ang `Display` at naikokonberte ang mga ito sa `hio_trait::IoError`, nang pinananatili ang mga orihinal na status code ng device; direktang nagbabalik ng `IoResult` ang mga domain hook, at hindi inilalantad ng mga pampublikong interface ang panloob na error enum.

## Disenyo ng mga File

| File                     | Nilalaman                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports at public interface.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` at portable na `BareNullHook`.       |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` at slot table. |
| `src/future.rs`          | Operation task na humihintay ng completion: status, fixed-length result, read buffer at write buffer. |
| `src/error.rs`           | Internal error classification at completion status decoding.        |
| `src/event_queue.rs`     | Event queue na ginagamit ng mount, directory at console.            |
| `src/op.rs`              | Descriptor opcode, option bits at completion flag bits.             |
| `src/fs.rs`              | Implementasyon ng `FsDriver` at `BareFile`.                         |
| `src/fs_bulk.rs`         | Implementasyon ng `FsBulkDirDriver`: bulk directory at volume info. |
| `src/net.rs`             | Implementasyon ng `NetDriver`, `BareSock`, `BareUnboundSock` at `BareBufPool`. |
| `src/watch.rs`           | Implementasyon ng `WatchDriver`, `BareDirWatch` at directory event queue. |
| `src/mount.rs`           | Implementasyon ng `MountWatchDriver`, `BareMountWatch` at hot-swap event queue. |
| `src/shm.rs`             | Implementasyon ng `ShmDriver` at `BareShmRegion`.                   |
| `src/proc.rs`            | Implementasyon ng `ProcSpawnDriver` at exit status query.           |
| `src/tty.rs`             | Implementasyon ng `TtyDriver`, `BareRawGuard` at console event queue. |
| `src/signal.rs`          | Implementasyon ng `SignalDriver`, `BareSignal` at interrupt bitmap delivery. |
| `tests/bare_sim.rs`      | Deterministic simulation: completion injection, inter-core interrupt, timeout at cancellation. |
| `tests/bare_ext_sim.rs`  | Domain hook simulation: volume enumeration, mount, shared page, task, console at signal. |

## Paggamit at Interface

Ang board-level code ay unahing mag-implement ng hook, bago ibigay ang driver sa loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Board-level hook skeleton: bawat method ay nagbabasa o nagpapatakbo ng kaugnay na hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Babasahin ang board-level timer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // I-trip ang sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Muling suriin ang wake generation, tapos wfi o hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // I-trip ang inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // I-move ang mga pending na block completion papuntang out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // I-move ang mga pending na network completion papuntang out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ang loop thread ay unahing i-flush ang mga na-stash na descriptor, gamitin ito para puguan ang device, tapos maghintay ng completion o cross-core wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Pumasak ng block device gamit ang item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

Tumatanggap ang `BareDriver::with_shared_hook` ng `Arc<dyn BarePlatHook>`; ang board-level code ay maaaring manatili ang handle ng iisang hook para sa interrupt injection, habang ang loop thread ay nanatiling hawak ang `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: nilikha ang driver at wake handle ayon sa `DriverCfg`; ang default na logical processor ay zero.
- `with_shared_hook`: nilikha ang driver gamit ang shared hook, upang maging madali sa board-level side na manatili ang interrupt entry point.
- `now_ns`: nagbabasa ng board-level na monotonic clock, at sa parehong pagkakataonan ay nagtataguyod ng `Clock`.
- `flush_submit`: inililipat ang mga na-stash na descriptor papuntang accessible na submit queue; kapag `submit_all` ay false, sa bawat beses ay 32 lang ang maaaring ilipat.
- `drain_blk_submit_li` / `drain_net_submit_li`: hihilahan ang mga descriptor ayon sa klase ng device, bumabalik ang bilang ng mga nagsulat.
- `submit_wait`: unahin ang submission, tapos i-drain ang dalawang completion ring; kung walang completion, pumapasok sa maikling wait o `wfi` ayon sa timeout; kapag gintaw ng inter-core interrupt, bumabalik ang zero.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: mga bilang ng mga in-flight slot, stale completion, nareap na completion, na-stash na descriptor at mga descriptor na hihintayin ng paghila.
- `local_wake`: bumabalik ang `BareWake` na tumutukoy sa kasalukuyang loop.

### Platform at Topology

- Ang `BarePlatform<H>` ay nag-implement ng `Platform`: ang `probe_topo` ay bumabalik ng single-core `BareTopo`, ang `new_driver` ay gumagamit ng `H::default()` para gawan ang hook; ang mga board na nangangailangan ng run-time parameters ay gumagamit direktang `BareDriver::new_on`.
- Ang `BareTopo::with_core_cnt` ay nagbubuo ng isomorphic na performance core, ang `with_cpu_li` ay tumatanggap ng processor table ng board; ang `pin_current` ay naka-record ng kasalukuyang core, ang `pin_verify` ay sinusuri ang record.
- Ang `BareWake` ay nag-implement ng `RemoteWake`: ang `wake` ay nag-increment ng wake generation at nag-trigger ng inter-core interrupt, ang `wake_from_core` ay gumagamit ng `sev` kapag ang source core ay pareho sa owner core.

### File System

Pag-enable ang `fs`, nabibilangan ang implementasyon ng `FsDriver`, ang handle type ay `BareFile`, at ang `Cap::direct_io` ay true.

- Ang open, read, write, sync, truncate, preallocate, advisory at close ay lahat ay lumalayo sa block submit queue; ang mga buffer at path ay hawak ng task hangga't hindi pa kompletuhin.
- Ang `file_stat` at `fs_stat` ay kopyahan ang `FileStat` na isinulat ng device mula sa slot result buffer; ang result buffer ay 128 bytes na fixed.
- Ang `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` at `fs_sync_dir` ay bumabalik lamang ng status.
- Ang `fs_read_dir` ay bumabalik ng `Unsupported`: ang directory entries ay may variable-length na file name, at ang fixed-length descriptor ABI ay hindi maipakita; kailangan ng board ng sariling record format.

### Network

Pag-enable ang `net`, nabibilangan ang implementasyon ng `NetDriver`.

- Ang `sock_open` ay nagbibigay ng socket number at nagpapadala ng control descriptor sa network submit queue; ang mga option bits ay makikita sa `op` module; ang `sock_adopt` ay nagbabago ng unbound handle na `BareSock` na hawak ng loop.
- Ang `buf_pool_new` ay bumabalik ng `BareBufPool`, na naka-record ng bilang ng chunks at bytes bawat chunk; kung zero ang bilang ng chunks o bytes bawat chunk, itinatanggihan. Ang `ManagedBuf` ay `Vec<u8>`.
- Ang `sock_close` ay lumalayo sa network completion ring; pagkatapos, ibinabalik ang handle.

### Watch

Pag-enable ang `watch`, nabibilangan ang implementasyon ng `WatchDriver`.

- Ang `dir_watch_open` ay naka-save ng path at filter bits, at itinatanggihan ang walang filter; pagkatapos ng board na nakuhang directory change sa loop thread, tinatawag ang `inject_dir_event`, at ang driver ay naka-latch ng event at gintatanong ang kaugnay na task.
- Sa析構 ng watch handle, nililinis ang sariling event at waiter; kahit hindi eksplisit na tinawag ang `dir_watch_close`, walang natitira.
- Ang `dir_watch_next` ay isang beses na hihila ng lahat ng event ng watch na iyon; sa task cancellation, nililinis lamang ang waiter, walang natirang event.
- Ang `dir_watch_close` ay idempotent; ang mga event pagkatapos ng close ay tinatanggihan, at ang mga susunod na wait ay bumabalik ng `Closed`.
- Ang `proc_wait_exit` at `raw_fd_wait` ay lumalayo sa network completion ring, at magkakaibang decode ng exit status at ready flag; kapag pinag-enable ang `proc` at may naka-attach na hook, ang `proc_wait_exit` ay unahing tinatanong ang `BareProcHook::wait_exit`; kapag ang hook ay bumabalik ng `Unsupported`, bumabalik sa completion ring.

### Domain Hooks

Lahat ng domain hook ay na-imbak sa loob ng driver sa anyong `&'static dyn` at ina-mount gamit ang `set_*_hook`. Ang hindi nakamuntahing hook ay nagpapakita ng `Unsupported` sa korespondenteng tawag, at ang `IoDriver::cap()` ay liliitin ang korespondenteng bit; ang `CAP` na constant ay nananatiling sumasalamin sa compile-time feature.

- `BareBlkVolumeHook` (`fs`/`watch`): ang `read_dir_bulk` at `volume_info` ay suporta sa `FsBulkDirDriver`; ang `mount_list` ay nagbibigay ng initial snapshot para sa mount watching. Ang mga directory record ay direktang galing sa read-only na volume layer ng board, hindi lumalabas ng block descriptor.
- `MountWatchDriver` (`watch`): ang `mount_watch_open` ay sa unang pag-open ay gumagamit ng hook para mag-seed ng snapshot; ang board ay nag-uulat ng hot-swap gamit ang `inject_mount_event`, at ang driver ay nag-uupdate ng snapshot at nagsisimula ng maghihintay na task. Kapag ang backlog ng isang watch ay lumampas sa 8, tinatanggal ng isang `Overflow`; dapat muling basahin ng caller ang `mount_list`. Ang handle ay may owner identifier; kapag ibinigay sa ibang driver, bumabalik ng `InvalidInput`.
- `BareShmHook` (`shm`): ang `shm_alloc` ay bumabalik ng direct-mapped base address at physical handle mula sa reserved na physical page pool; sinusuri ng driver ang alignment at length, at ang `BareShmRegion` ay naka-free ng quota gamit ang `shm_free` sa析構. Default alignment ay 4 KiB, ang `shm_create_aligned` ay sumusuporta hanggang 16 KiB; ang `shm_from_raw` ay tinatanggap ng na-transfer na rehiyon gamit ang `shm_adopt`, default ay `Unsupported`.
- `BareProcHook` (`proc`): ang `spawn` ay bumabalik ng pid at standard stream pipe handle, ang `signal` ay nagpapadala ng `ProcSignal`, ang `wait_exit` ay nag-uulat ng `ProcExitStatus`; ang `proc_wait_status` ay nagpapakita ng exit status query.
- `BareConsoleHook` (`tty`): ang `info` ay bumabalik ng `TtyInfo`, ang `set_raw` ay bumabalik ng raw state bago ang paglipat; ang `BareRawGuard` ay naka-restore ng eksaktong state sa析構, at ligtas na nang nested. Ang board ay nag-uulat ng keypress, abort key o window size change gamit ang `inject_tty_event`, at ang `tty_next_event` ay nagsisimula ng maghihintay na task.
- `BareSignalHook` (`signal`): ang interrupt handler ay nag-set lamang ng atomic bitmap, ang `take_pending` ay i-drain sa loop core; ang driver ay naka-latch ng bawat signal sa mga watch na humihingi nito at nagsisimula ng task, ang mga duplicate na signal ay naka-merge. Ang `inject_signal`/`inject_signal_set` ay para sa direct delivery ng loop thread. Ang mga watch handle ay parehong sinusuri ang owner; ang external handle ay bumabalik ng `InvalidInput`.

## Descriptor ABI

Ang `BareSubmitItem` ay 12-field na `#[repr(C)]` descriptor (kasama ang `_pad` na explicit padding field); kapag zero ang `slot_key`, ibigay nito ay control lamang, walang completion na nareclaim. Ang `op` module ay nagbibigay ng mga stable opcode:

- File operations 1 hanggang 16, network operations 32 at 33, watch operations 48 at 49.
- Ang `flag` ay nangagagamit ng open options, sync level, access advisory o ready direction; ang `handle` ay file, socket, watch o process handle; ang `off` at `arg0`, `arg1` ay nangagagamit ng offset at additional scalars; ang `addr` at `len` ay naglalarawan ng input, ang `out_addr` at `out_len` ay naglalarawan ng fixed-length output.

Ang `BareDoneItem` ay 16-byte na `#[repr(C)]` record: ang `slot_key` ay bumabalik sa slot, ang `res` ay bilang ng bytes, handle o negative status, ang `flag` ay ready o exit flag. Ang negative status ay naka-mapping sa `IoError`, at ang original code ay naka-preso.

