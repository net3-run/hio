# hio_queue

Mga lock-free queue at cross-process shared memory component ng hio runtime. Naglalaman ito ng bounded ring, capacity-1 handoff, unbounded segmented queue, intrusive linked list, at mga ring at paged slab sa shared memory mapping. Sa gilid ng wakeup, mayroong tri-state flag, topology-aware backoff, in-process address wait, at cross-process futex at wait-on-address driver.

Ginagamit lamang ng mga queue ang atomic operations at platform system calls; walang global lock ang pinipigilan. Ang in-process ring, single-slot, at segmented queue ay pumapatag sa `RawQueue` interface, kaya't hindi kailangan ng selector at wait logic na hiwalayin ang partikular na uri ng queue.

## Pagsusukat ng Performance

${ ./bench.md }

## Pangunahing Katangian

- Paghihiwalay ng cache line: Ang `CachePad` ay nakaka-align ayon sa cache line ng target architecture (x86_64, aarch64, arm64ec, powerpc64 ay 128 bytes); ang producer at consumer cursor ay nasa magkaibang line upang maiwasan ang false sharing.
- Bounded ring: Ang slot array ng `SpscRing`, `MpscRing`, `MpmcRing` ay nakala-ayon sa logical capacity; ang ticket number ay lumalampa sa walang-gamit na tail position sa bawat lapig, at hindi binabasa ng producer ang consumer cursor sa fast path. Ang `SpscRing` at `LazySpscRing` ay nagtataguyod ng batch push at pop; ang `MpscRing` ay nagtataguyod ng batch pop. Ang `LazySpscRing` ay hindi nag-a-allocate ng slot memory bago ang unang pag-write.
- Single-slot handoff: Ang `OneSpsc` ay gumagamit ng isang slot at atomic state word; ang `OneMpsc` at `OneMpmc` ay gumagamit ng dalawang slot at ticket number. Ang logical capacity ay nakatatak sa 1, ang storage ay inline, at walang heap memory allocation.
- Segmented queue: Walang limit sa capacity ng `SpscSeg`, `MpscSeg`, `MpmcSeg`. Ang chunk para sa SPSC at MPSC ay 128 slot; ang chunk para sa MPMC ay 63 slot. Ang nabasang chunk ay pumapasok sa spare pool, at sa steady state ay hindi paulit-ulit na tinatawag ang allocator. Ang bawat slot ng MPMC ay may `WRITE`, `READ`, `DESTROY` status; ang huling reader ang nagre-claim ng buong chunk; ang producer ay gumagamit ng CAS upang mag-claim ng ticket number, at ang producer ng huling available slot ay nag-i-install ng successor chunk bago mag-write ng value. Ang consumer ay tumatanggap lamang ng published slot, kaya't kapag naghahanap ng chunk ang mabagal na producer, hindi ito lalampasin ang na-recycled na chunk. May karagdagang `MpmcShardSeg` na nag-a-shard ng unbounded MPMC base sa producer thread: 16 independent na `MpmcSeg` lane, bawat isa ay may kumpletong reclaim protocol, at hindi na nag-aaway ang producer at consumer sa iisang ticket line. Ang consumer ay susuriin lamang ang ginamit na lane ayon sa `used` bitmap. Ang shard lane ay nag-i-install nang kailangan lamang, at bawat isa ay nag-c-cache lamang ng 1 / 2 spare chunk; ang `MpscShardSeg` / `MpmcShardSeg` na walang aktibong channel ay humihigit sa 1.2 KB / 0.9 KB (`u64` payload), at ang single-lane `SegFifo` ay humihigit sa 2.0 KB / 1.4 KB; ang hindi gamit na lane ay hindi nag-a-allocate ng message chunk, at ang bawat ginagamit na lane ay nag-a-allocate lamang ng lane shell at unang chunk sa unang pagpadala (`u64` shell 512 bytes, chunk 2072 / 1024 bytes).
- Intrusive MPSC: Inilalagay ng `IntrusiveMpsc` ang `MpscNode` sa business object; ang enqueue ay isang `swap`; ang dequeue ay nagbabalik ng `PopRes::Item`, `PopRes::Empty`, o `PopRes::Busy`; ang `drain_batch` ay proceks sa batch ang mga node.
- Wakeup flag: Pinapag-alagaan ng `AwakeFlag` ang `IDLE`, `NOTIFIED`, `AWAKE` na tri-state. Kapag nakapagpahiwasim na ang target, direktang bumabalik ang `mark_notified`; kapag nakita na may in-transit na wake-up ng ibang, inaalayan muna ang claim upang malinaw; kung na-rollback, mag-claim-ulit at magsisimula ng system call. Ang `reset_to_idle` ay nagbabalik ng wake-up na nagsasabayan sa pagtulog, upang maiwasan ang pagkawala ng wake-up.
- Unified sleep gate: Pinagsasama ng `SleepGate` ang gate state, cache line padding, at `light_barrier` / `heavy_barrier` pairing sa isang lugar, upang magkaroon ng shared access ang selector, runtime core, at UI loop. Ang mga state ay `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: pagkatapos mag-claim, nakatitira muna sa `PENDING`; kapag tagumpay ang wake-up, nilalagay sa `SIGNALED`; kapag nabigo, bumabalik sa `ARMED`. Kaya't ang nakakakita ng in-transit claim ay ahintayan ang pagka-settle nito, hindi naigagawa na ang hindi pa-delivered na wake-up ay na-notified na. Ang `AwakeFlag` ay bumubuksan ng `NOTIFIED` bit kapag nabigo ang wake-up, upang hindi ma-block ng sarili nilang nakaraang mark ang retry.
- One-shot handoff: Gamit ang isang `fetch_or` ng `oneshot` upang i-publish ang value at wake-up; ang receiver ay isang beses na babasahin upang kunin ito. Suportado ang blocking, async, timeout, at cancellation.
- Backoff at parking: Ang `Backoff` at `BackoffCfg` ay nagpupursige sa spin at yield na dalawang-tahang budget; ang default ay base sa architecture at available CPU count; ang `set_cfg` ay maaaring i-override ang global configuration. Ang `park` module ay naglalaman ng in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, at `Doorbell` na may paired asymmetric barrier.
- Raw queue interface: Ang `RawQueue` ay nagpapayaman ng push, pop, length, at capacity query; ang `RawSelectQueue` ay gumagamit ng `try_select` upang kumuha ng token at `read_token` upang ilipat ang element; ang MPMC implementation ay nag-c-claim ng slot sa select phase.
- Ang layout fingerprint ng shared memory header ay kinokompute ng local FNV-1a; ang shared ring at slab ay hindi gumagamit ng hash library. Ang `ihash` ay ginagamit lamang sa Windows named semaphore wait table cache.
- Cross-process wait: Ang `OsSharedPark` ay inimplement ng `SharedPark` sa [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs). Ang macOS ay gumagamit ng `os_sync_wait_on_address`; ang Linux ay gumagamit ng `FUTEX_WAIT_BITSET` at monotonic clock deadline. Ang `ShmParkTable` at `ShmParkCtx` ay naglalagay ng wait count table sa shared mapping at nagkaka-translate ng offset base sa mapping base address.
- Shared memory ring at slab: Ang `ShmSpscRing` at `ShmMpscRing` ay kumakatawan sa internal pointers bilang byte offset base sa mapping base address; maaari itong mag-attach sa iba't ibang virtual address ng iba't ibang process. Ang `ShmPagedSlab` ay nagbibigay ng snapshot read gamit ang fixed pages, bitmap, at generational seqlock.

## Feature Gating

| Pangalan ng Feature    | Kasamang Buksan                          | Bagong Kakayahan                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Sabay-sabay na binubuksan ang dalawa sa ibaba                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (Windows lamang) | In-process address wait at doorbell (`park`, `Doorbell`, `OsSharedPark`), one-shot handoff `Oneshot`, conversion ng `ShmError` patungo sa `std::io::Error`, at backoff configuration detection base sa CPU count; ang Windows target na named semaphore wait table ay gumagamit ng `ihash` |
| `shm`     | Pinalilikha ang `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` at mga constant na `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Kapag sinara ang `std` (`--no-default-features`), binubuo ang buong package sa `#![no_std]` + `alloc`: ang in-process ring, single-slot queue, segmented queue, intrusive MPSC, `Backoff`, `AwakeFlag` at `ShmParkTable`/`ShmParkCtx` ay gamitin pa rin; ang yield phase ng backoff ay naging `core::hint::spin_loop()`, at ang barrier ay gumagamit ng purong hardware `fence`. Inalis ang `park`, `Doorbell`, `OsSharedPark` at `std::io::Error` conversion. Kapag sinara rin ang `shm`, inalis rin ang shared memory ring, shared memory slab, `ShmError` at `thiserror` dependency; sa puntong ito, walang `std`, `libc`, at `windows-sys` sa dependency tree.

## Pagkakabuo ng Mga File

Ang mga implementation na kinakailangan sa gawaing panlabas ay may `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); ang iba pang module ay private, at ang mga public item ay pinalalabas nang pantay mula sa crate root.

- `src/lib.rs`: module declaration, feature gating at public exports.
- `src/raw.rs`: `RawQueue` at `RawSelectQueue` trait.
- `src/pad.rs`: cache line alignment wrapper `CachePad`.
- `src/lap.rs`: ticket number computation at slot mapping ng bounded ring.
- `src/spsc_ring.rs`: bounded SPSC ring at lazy allocation variant.
- `src/mpsc_ring.rs`: bounded MPSC ring.
- `src/mpmc_ring.rs`: bounded MPMC ring.
- `src/one.rs`: SPSC, MPSC, MPMC queue na may capacity 1.
- `src/seg_spsc.rs`: unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: unbounded MPSC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_shard.rs`: shared lane mechanism ng MPSC at MPMC sharded queue: thread lane cache, 16-slot lazy install table, first install contention, spare chunk reclaim, bitmap scanning at destruction (`std` feature).
- `src/seg_mpsc_shard.rs`: unbounded MPSC na per-producer-thread sharded variant, 16 independent na `MpscSeg` lane, FIFO sa loob ng iisang thread, out-of-order sa cross-thread (`std` feature).
- `src/seg_mpmc.rs`: unbounded MPMC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_mpmc_shard.rs`: unbounded MPMC na per-producer-thread sharded variant, 16 independent na `MpmcSeg` lane, ang consumer ay nagscan ng lahat ng lane; FIFO sa loob ng iisang thread, out-of-order sa cross-thread (`std` feature).
- `src/intrusive.rs`: intrusive MPSC queue at node.
- `src/awake.rs`: tri-state wakeup flag.
- `src/sleep_gate.rs`: sleep gate `SleepGate` na may in-transit claim state na `PENDING`.
- `src/oneshot.rs`: one-shot single-value handoff na `OneshotTx`, `OneshotRx` at `oneshot` (`std` feature).
- `src/backoff.rs`: spin at yield backoff.
- `src/park.rs`: in-process address wait, wakeup at doorbell (`std` feature).
- `src/barrier.rs`: memory barrier sa wake-up boundary. Ang `light_barrier` / `heavy_barrier` ay asymmetric pairing (kapag na-register ang expedited `membarrier` sa Linux, ang hot path ay zero hardware fence; ang Windows ay gumagamit ng `compiler_fence` + cold path `FlushProcessWriteBuffers`). Ang `sc_fence` ay single hard fence para sa symmetric SC protocol; ang `light_barrier_free` ay nag-uulat kung ang light side ng asymmetric protocol ng makina ay walang hardware fence (ang caller ay pumipili ng protocol base dito).
- `src/park_shared.rs`: cross-process `SharedPark` driver (`std` feature) at shared wait table na available kahit walang `std`.
- `src/shm_ring.rs`: shared memory SPSC at MPSC ring (`shm` feature).
- `src/shm_slab.rs`: shared memory paged slab (`shm` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## Paggamit at Interface

Ang in-process ring, single-slot, at segmented queue ay inimplement ang `hio_queue::RawQueue`. Pagkatapos mag-import ng trait, gamitin ang `try_push` at `try_pop`. Ang `LazySpscRing` ay inimplement lamang ng `RawQueue`; ang iba pang bounded ring, single-slot queue, at segmented queue ay inimplement ang `RawSelectQueue`, upang magawa ng selector ang two-phase fetch.

### Bounded Ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` ay lumilikha ng queue na may logical capacity na `cap`.

Ang `SpscRing` at `LazySpscRing` ay may `push_batch` at `pop_batch`; ang `MpscRing` ay may `pop_batch`. Ang `LazySpscRing` ay hindi nag-a-allocate ng slot array bago ang unang pag-write; ang `is_allocated` ay nag-uulat ng status na ito.

Ang `MpscRing` at `MpmcRing` ay gumagamit ng `Release` slot stamp upang i-publish ang element at may paired asymmetric barrier (producer ay light barrier, stalling side ay heavy barrier), na nagsasabay sa empty queue detection ng selector. Ang consumer side ng `MpscRing` ay sumusulat lamang ng sarili nilang cache word, walang CAS.

### Single-Slot Handoff at Segmented Queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ay hindi tanggap ng capacity; ang logical capacity ay nakatatak sa 1, at ang state at slot ay inline sa struct.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` ay lumilikha ng unbounded queue. Ang `push` ay hindi nagbabalik ng failure; ang `trim_spare` ay nagre-release ng mga chunk sa spare pool at nagbabalik ng bilang. Ang bilang ng spare chunks para sa tatlong uri ay 1, 8, 4.

### Intrusive Queue

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: ang node ay exclusive at ang address ay valid hanggang bago ang dequeue
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

Ang `IntrusiveMpsc::new` ay nag-a-allocate ng isang stub node sa heap. Ang `push` ay nag-a-link ng node sa isang `swap`; ang `try_pop` ay nagbabalik ng `PopRes::Busy` kapag hindi pa tapos ang producer na mag-link; ang `drain_batch(limit, on_item)` ay nagsasagwa ng `Busy` at sa single-consumer constraint, nagbabalik ng bilang pagkatapos ng batch dequeue.

### Wakeup, Backoff at Parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: kapag nakapagpahiwasim na ang target, bumabalik ng true, walang kailangang system call; kapag may in-transit na wake-up na hindi pa settle, magmumula ang sariling system call
let already_awake = flag.mark_notified();
// Target loop: i-publish ang IDLE, at ibalik kung may nagsasabayan sa iyang wake-up
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Ang `new` ng `AwakeFlag` ay nagbabalik ng `AWAKE` state; ang `set_awake` ay naglilinis ng pending notification; ang `reset_to_idle` ay nagpapatupad ng `IDLE` bago sa pagtulog. Ang `mark_notified` ay nare-record ang wake-up at nag-uulat kung kailangan ng system call sa pagkakataong ito: kapag active ang target, bumabalik ng true; kapag `NOTIFIED` bit lamang, ibig sabihin nasa in-transit ang system call ng ibang sender, muna sa bounded spin yield upang hintayin ang pagka-settle; kung naging `AWAKE` ang target, itinuturing na delivered na; kung na-rollback ang claim, mag-claim-ulit at bumalik ng false, at ang caller ang magmumula ng system call.

`BackoffCfg::new(spin_limit, yield_limit)` ay nagtatakda ng budget; `Backoff::new` ay gumagamit ng kasalukuyang global configuration; `with_cfg` ay gumagamit ng explicit configuration; `with_profile` ay tumatanggap ng spin at yield depth na nade-drive mula sa `HardwareProfile`; `for_selector_wait` ay para sa selector blocking wait. Ang `spin`, `snooze`, `yield_now` ay nagpupursige sa sequence; `is_done` ay nag-uulat ng pinahulog na budget; `reset` ay magsisimula-ulit. Ang `set_cfg` ay nagsisilbing process-level configuration; `active_cfg` ay nagbabalik ng effective configuration.

Ang `wait`, `wait_timeout`, `wake_one`, `wake_all` ng `hio_queue::park` module ay nagsasa-operasyon sa `AtomicU32`. Ang `Doorbell` ay may `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` at `park_until`.

### Raw Queue Interface

Ang `RawQueue` ay nagdedeklarar ng `Item` at `IS_BOUNDED`, at naglalaman ng mga sumusunod na method:

- `unsafe try_push_ptr`: nag-iilipat ng isang element mula sa pointer; kapag tagumpay, ang ownership ay nasa queue na.
- `try_push`, `try_push_one`: push by value; kapag nabigo, bumabalik ang orihinal na value. Ang `try_push_one` ay isang beses lamang na check: kung puno ang ring, agad na babigo, hindi gagana ang blocking sender na full ring grace spin, para ma-manage ng async send at `try_send` ang sarili nilang retry budget.
- `try_pop`, `try_pop_final`, `try_pop_cached`: pop ng element; ang huling dalawa ay para sa wait at select path na re-check.
- `len`, `cap`, `is_empty`, `is_full`: query ng length at capacity; ang `cap` ng unbounded queue ay nagbabalik ng `None`.

Ang `RawSelectQueue` ay nagdaragdag ng `Token` at `CLAIM_ON_SELECT`, at naglalaman:

- `try_select`: subukanang piliin ang next readable element at ibalik ang token; kapag `CLAIM_ON_SELECT` ay true, sabay na i-claim ang slot.
- `unsafe read_token`: ilabas ang element base sa token.
- `unsafe drop_token`: ibagot ang hindi pa nabasang claimed token; kailangan i-tawag kapag `CLAIM_ON_SELECT` ay true.

Ang `CLAIM_ON_SELECT` ng `MpmcRing`, `OneMpmc`, at `MpmcSeg` ay true; ang iba pang implementation ay false.

Ang `CachePad<T>` ay nakaka-align ng value base sa cache line; `CachePad::new` ay constructor; `into_inner` ay nagkuha ng inner value.

### Cross-Process Wait

Ang `OsSharedPark` ay inimplement ng `wait_u32`, `wake_one`, at `wake_all` ng `hio_trait::SharedPark`. Ang macOS ay nagsusolve ng `os_sync_wait_on_address` gamit ang `dlsym`; ang Linux ay gumagamit ng `FUTEX_WAIT_BITSET` at monotonic clock deadline; ang Miri ay gumagamit ng in-process table; ang iba pang sistema ay nagbabalik ng `Unsupported`.

Ang `ShmParkTable<BUCKET>` ay wait count table na nasa header ng shared region, may `magic`, `region_hash`, at `wait_cnt_li`; ang `init_in_place(region_hash)` ay kumpletuhang init. Bawat bucket word ay nakalagay ang rotating epoch sa upper 16 bits at ang current epoch na wait count sa lower 16 bits; ang `waiter_epoch` at `waiter_count` ay nagbabasahin ng dalawang bahagi; ang `pack_waiter(epoch, cnt)` ay nagsasama ayon sa layout na ito. Ang cross-process wait ng Windows ay nagsasakol sa 16 na named semaphore base sa `epoch & 15`; ang mga ibang address sa iisang bucket ay hindi nagpapakasala sa wake-up.

Ang `ShmParkCtx { table, base_addr }` ay nagkakonekta ng wait table at mapping base address ng kasalukuyang process; ang `rel_offset` ay nagsasalin ng atomic address bilang offset sa loob ng mapping.

### Shared Memory Ring at Paged Structure

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Ang shared region base address ng `ShmSpscRing` at `ShmMpscRing` ay nakaka-align na 128 bytes at paakyat; ang `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` ay nasa offset 0, 128, 256. Ang element type ng dalawang ring at `ShmPagedSlab` ay kailangan na `Copy`.

Paggawa at pag-attach:

- `required_byte_len(cap)` ay nagbabalik ng exact na bilang ng bytes.
- `init_in_slice` ay nag-init sa isang writable slice.
- `unsafe init_raw` ay nag-init sa raw mapping pointer.
- `unsafe attach_raw` at `unsafe attach_shm` ay nag-a-attach sa na-initialized na mapping; ang `attach_shm` ay tumatanggap ng `hio_trait::ShmRegion`.

Ang `ShmSpscRing` ay may `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. Ang `ShmMpscRing` ay may `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Ang SPSC ring ay naghihiwalay ng producer at consumer state, angkop para sa bawat worker process PID na magkaroon ng isang ring. Ang MPSC ring ay inaaraw na magkakatiwala ang mga producer: kung ma-crash ang producer pagkatapos mag-claim ng `tail` ngunit bago ang pag-publish ng `slot.turn`, ang consumer ay tatigil sa incomplete slot na iyon.

Ang `ShmPagedSlab` ay nag-a-allocate ng slot sa fixed pre-mapped region, at naglalaman ng `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` at `for_each_live`.

Ang slot state ay nakamarka sa `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; pag-abot sa `GEN_MAX` ang generation, permanenteng retired. Ang `ShmHandle` ay nagpapakita ng page number, slot number, at generation; naglalaman ng `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` at `from_u64`.

Ang `ShmError` ay may `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` at `SlabFull`. Ang `ShmSlabHdr` at `ShmSlabSlot` ay mga exported na slab header at slot structure.

## Detalye ng Pagsusukat ng Performance

${ ./bench/detail.md }
