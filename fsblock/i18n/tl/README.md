# hio_fsblock

Mga bloked file engine na ibinahagahati ng hio's readiness backends, na ginagawang shared sa Linux `epoll` at macOS `kqueue`: isang lazy-start na single worker thread na disk pool, mga cross-thread cancellation-safe na file handle, at ang generic na implementasyon ng `FsDriver` at `FsExtDriver`.

Hindi makapag-control ang readiness loop ng ordinaryong file, kaya ang lahat ng tawag na maaaring mablock ay ipinasa sa worker thread ng disk pool. Kapag naka-consolidate na ang engine sa isang lugar, ang dalawang backend ay may hiram lamang ng event loop at readiness table, hindi na naman may sariling filesystem code.

## Pangunahing Katangian

- Lazy-start na disk pool: Ang `FsPool` ay lumilikha ng isang worker thread lamang sa unang file operation, ang pure network loop ay hindi gumagamit ng disk thread at ring memory; ang `start_with_hook` ay maaaring humingi ng execution class o core binding noong nagsimula ang worker thread.
- Drain hook: nag-implement ang `FsPool` ng `hio_trait::AuxDrain` (na re-export ng `hio_posix::aux`), at ang readiness loop ay nagdrain ng mga kumpletong item bago mag-sleep.
- Single cache line ring slot: Ang core at worker thread ay nagpa-pass ng mga task sa pamamagitan ng dalawang 128 B aligned na single-producer/single-consumer ring, ang `FsOp`, `SubJob`, at `DoneJob` ay limitado sa isang cache line.
- Cancellation-safe handle: Ang `BlockFile` ay gumagamit ng `Rc<OwnedFd>` upang i-share ang descriptor, kapag pinatay ang in-flight operation ay nananatiling fixed ang descriptor, at ang huling owner lamang ang tunay na magsasara.
- Nananatili ang buffer sa sarili niyang core: Ang na-fragment na buffer ay inuuna at inilalabas ng [hio_slab](https://docs.rs/hio_slab) na restoration guard kapag na-complete o na-cancel; ang abandoned na load ay naghaharap sa tabi ng slot, at laging nag-desconstruct sa core na lumikha nito.
- Unified file contract: Ang `FsBlockHost` ay nag-a-abstraction ng backend loop at disk pool, ang `op` module ay nag-i-implement ng generic na open/read/write/sync/alloc/advise/stat, directory operations, scatter-gather read/write, byte-range lock, at link operations.
- Append write semantics: Ang scatter write ng append handle ay pumapasa sa `writev`, ang `O_APPEND` ay hindi tinatanggal sa XNU dahil sa `pwritev`, at hindi rin din-overwrite ng offset parameter ang existing content.
- Naka-cohesion ang mga platform difference: Ang mga pagkakaiba ng Linux at Darwin tulad ng `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ay naka-retain sa `cfg` branches ng `hio_posix`, ang package na ito ay responsable lamang ng scheduling at handle lifecycle.

## Feature Gating

| Pangalan ng feature     | Kasama sa pag-enable | Bagong kakayahan                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Default na empty trait | Wala       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Hindi nagko-compile ng anumang module ang non-Unix target, ang crate ay maa pang mag-build nang maayos, madaling gawing full-workspace slice check.

## Layout ng mga File

- `src/lib.rs`: Pag-organize ng module at platform gating.
- `src/pool.rs`: Lazy-start na disk pool, dalawang SPSC ring, submit, cancel, reclaim, at worker thread.
- `src/file.rs`: `BlockFile` handle na nagbabahagi ng descriptor sa cross-cancellation.
- `src/op/`: mga pang-generic na operasyon ng `FsBlockHost`, `FsDriver`/`FsExtDriver` sa `file.rs` / `dir.rs`, pati na rin ang `impl_fsblock_file!`, `fs_driver_impl!` at `fs_ext_driver_impl!` sa `macros.rs`.

## Paggamit at Interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimum na wake handle: gamit nito para paandarin ang event loop pagkatapos na ma-complete ang operation ng disk pool.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Ang pag-construction ay agad nang nagsisimulan ang worker thread; ang mga susunod na file operations ay ipinasa sa dalawang SPSC ring.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk Pool

Ang `FsPool::start` ay nagsisimulan ng isang worker thread, ang `start_with_hook` ay maaaring mag-execution class o core binding noong nagsimula ang worker thread; ang `submit` at `submit_batch` ay nagbabalik ng `FsFuture`, ang pag-aabot ng future ay pag-cancel. Ang `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt`, at `worker_qos` ay nagpapahiwatig ng running state, ang `reclaim_idle` ay nagre-reclaim ng idle slots.

### File Handle

Ang `BlockFile::from_owned_fd` ay nagpapak-wrap ng descriptor, ang `cloned_fd` ay bawat in-flight operation ay may sariling `Rc<OwnedFd>`, ang `detach_fd` ay nag-a-detach ng descriptor bago ang pag-close; ang `belongs_to` ay sinusuri kung ang handle ay nasa current driver.

### Driver Operations

Ang `FsBlockHost` ay nag-a-abstract ng backend loop at disk pool; ang mga pang-generic na function sa `hio_fsblock::op` tulad ng `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` ay isinusumite ang mga request sa pool at ibinabalik ang buong implementasyon ng `FsDriver`/`FsExtDriver`. Gamit ang `run_fd_blocking`, papasok ang isang closure sa worker thread habang hawak pa rin ang `Rc<OwnedFd>`; sa `file_target` naman, una nang pumapatunay ng pag-ari ng handle bago kunin ang descriptor.
