# hio_queue

hio runtime मधील lock-free रांगे आणि cross-process shared memory घटक. त्यात bounded ring, capacity 1 handoff, unbounded segmented queue, intrusive linked list, आणि shared memory mapping वरील ring व paged slab प्रदान केले जाते. Wake-up बाजूस tri-state flag, topology-aware backoff, in-process address waiting, आणि cross-process futex व wait-on-address driver उपलब्ध आहे.

रांगे फक्त atomic operations व platform system calls वापरतात; global lock धरत नाहीत. In-process ring, single-slot आणि segmented queue एकत्रितपणे `RawQueue` interface कडे जाते, त्यामुळे selector व waiting logic ला विशिष्ट queue प्रकार ओळखण्याची गरज पडत नाही.

## कामगिरी मूल्यमापन

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- Cache line isolation: `CachePad` लक्ष्य architecture च्या cache line नुसार align करते (x86_64, aarch64, arm64ec, powerpc64 साठी 128 bytes), producer व consumer cursors वेगवेगळ्या cache lines वर असतात, false sharing टाळण्यासाठी.
- Bounded ring: `SpscRing`, `MpscRing`, `MpmcRing` च्या slot arrays logical capacity नुसार layout होतात, ticket numbers प्रत्येक rotation मध्ये वापरले गेले नसलेले trailing positions skip करतात, producer fast path वर consumer cursor वाचत नाही. `SpscRing` व `LazySpscRing` batch push व pop समर्थन करतात, `MpscRing` batch pop समर्थन करते; `LazySpscRing` पहिल्या write पूर्वी slot memory allot करत नाही.
- Single-slot handoff: `OneSpsc` single-slot व atomic status word वापरतो, `OneMpsc`, `OneMpmc` dual-slot व ticket numbers वापरतात; logical capacity स्थिरपणे 1, storage inline, heap memory allot करत नाही.
- Segmented queue: `SpscSeg`, `MpscSeg`, `MpmcSeg` ची capacity कोणतीही मर्यादा नसते. SPSC व MPSC च्या blocks 128 slots, MPMC ची block 63 slots; वाचलेले blocks spare pool मध्ये जातात, स्थिर अवस्थेत allocator पुन्हापुन्हा call होत नाही. MPMC मध्ये प्रत्येक slot कडे `WRITE`, `READ`, `DESTROY` status असते, शेवटचा reader संपूर्ण block reclaim करतो; producer CAS ने ticket claim करतात, शेवटचा available slot असलेला producer value write पूर्वी next block install करते, consumer फक्त published slots घेतो, त्यामुळे slow producer block शोधताना recycled block पार करत नाही. Unbounded MPMC मध्ये producer thread नुसार sharded `MpmcShardSeg` आहे: 16 स्वतंत्र `MpmcSeg` lanes प्रत्येक स्वतःची recycling protocol ठेवतात, producer व consumer एकाच ticket line वर contest करत नाहीत; consumer `used` bitmap नुसार फक्त वापरलेल्या lanes scan करतो. Shard lanes on-demand install होतात, प्रत्येक lane फक्त 1 / 2 spare blocks cache करतो, empty channel च्या `MpscShardSeg` / `MpmcShardSeg` साठी अंदाजे 1.2 KB / 0.9 KB (`u64` payload), single lane `SegFifo` साठी अंदाजे 2.0 KB / 1.4 KB; वापरले नसलेल्या lanes message blocks allot करत नाहीत, प्रत्येक वापरलेल्या lane च्या पहिल्या send वर lane shell व पहिला block allot होता (`u64` मध्ये shell 512 bytes, block 2072 / 1024 bytes).
- Intrusive MPSC: `IntrusiveMpsc` मध्ये `MpscNode` business object मध्ये embed केले आहे, enqueue एक `swap` आहे, dequeue `PopRes::Item`, `PopRes::Empty` किंवा `PopRes::Busy` परत करतो, `drain_batch` batch ने nodes process करतो.
- Wake flag: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` tri-state maintain करते; `mark_notified` target जाग्या असताना direct परत करते, दुसऱ्या sender चा wake-up अजून in-flight असताना पहिले claim settle होईपर्यंत वाट पाहतो, withdraw झाल्यास पुन्हा claim करून system call trigger करते, `reset_to_idle` sleep सह competition असलेला wake-up परत करतो, lost wake-up टाळण्यासाठी.
- Unified sleep gate: `SleepGate` gate state, cache line padding व `light_barrier` / `heavy_barrier` pair एकत्र ठेवते, selector, runtime core व UI loop साठी shared. State `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: claim नंतर first `PENDING` वर थांबतो, wake-up successful तर `SIGNALED` set करतो, failed तर `ARMED` मध्ये परत, त्यामुळे in-flight claim पाहणारी party त्या settle होईपर्यंत वाट पाहतो, delivered नसलेला wake-up notified असे समजत नाही. `AwakeFlag` wake-up fail झाल्यास `NOTIFIED` bit withdraw करते, retry मध्ये स्वत�च्या पिछल्या mark ने blocked होत नाही.
- One-shot handoff: `oneshot` एक `fetch_or` ने value व wake-up publish करते, receiver एकदम read करून घेतो; blocking, async, timeout व cancellation समर्थन.
- Backoff व parking: `Backoff` व `BackoffCfg` spin, yield दोन-स्तरीय budget नुसार advance करतात, default values architecture व available CPU count नुसार निवडले जातात, `set_cfg` global config override करू शकते. `park` module in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, आणि paired asymmetric barrier `Doorbell` प्रदान करतो.
- Raw queue interface: `RawQueue` push, pop, length व capacity query एकत्रित करते; `RawSelectQueue` `try_select` ने token घेते, `read_token` ने element move करतो, MPMC implementation select stage मध्ये slot claim करते.
- Shared memory header च्या layout fingerprint local FNV-1a ने compute होते, shared ring व slab hash library वापरत नाहीत; `ihash` फक्त Windows named semaphore wait table cache साठी वापरले जाते.
- Cross-process waiting: `OsSharedPark` [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) चा `SharedPark` implement करते, macOS `os_sync_wait_on_address` वापरतो, Linux `FUTEX_WAIT_BITSET` व monotonic clock deadline वापरतो. `ShmParkTable` व `ShmParkCtx` wait count table shared mapping मध्ये ठेवतात, आणि mapping base address नुसार offset compute करतात.
- Shared memory ring व slab: `ShmSpscRing`, `ShmMpscRing` internal pointers mapping base address साधी relative byte offset म्हणून represent करतात, वेगवेगळ्या processes च्या वेगवेगळ्या virtual addresses वर attach करता येतात; `ShmPagedSlab` fixed pages, bitmap व generational seqlock ने snapshot read प्रदान करतो.

## Feature gating

| Feature नाव    | सह चालू झाले                          | नवीन क्षमता                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | वरच्या दोन्ही एकत्र चालू करते                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (फक्त Windows) | In-process address waiting व doorbell (`park`, `Doorbell`, `OsSharedPark`), one-shot handoff `Oneshot`, `ShmError` ते `std::io::Error` conversion, आणि CPU count नुसार backoff config detect; Windows target च्या named semaphore wait table `ihash` वापरते |
| `shm`     | `thiserror` आणते | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` व `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` constants |

`std` बंद (`--no-default-features`) असताना संपूर्ण package `#![no_std]` + `alloc` ने compile होते: in-process ring, single-slot queue, segmented queue, intrusive MPSC, `Backoff`, `AwakeFlag` व `ShmParkTable`/`ShmParkCtx` उपलब्ध राहतात, backoff च्या yield stage `core::hint::spin_loop()` मध्ये degrade होते, barriers pure hardware `fence` वापरतात; `park`, `Doorbell`, `OsSharedPark` व `std::io::Error` conversion काढले जातात. `shm` देखील बंद केल्यास shared memory ring, shared memory slab, `ShmError` व `thiserror` dependency काढले जातात, अशावेळी dependency tree मध्ये `std`, `libc` व `windows-sys` असत नाही.

## File layout

फक्त external path reference ने वापरले जाणारे implementations `pub mod` ठेवतात (`backoff`, `barrier`, `park`, `spin_stats`); बाकी modules private आहेत, public items unified crate root मधून flat export होतात.

- `src/lib.rs`: module declarations, feature gating व public exports.
- `src/raw.rs`: `RawQueue` व `RawSelectQueue` traits.
- `src/pad.rs`: Cache line alignment wrapper `CachePad`.
- `src/lap.rs`: Bounded ring च्या ticket operations व slot mapping.
- `src/spsc_ring.rs`: Bounded SPSC ring व lazy allocation variant.
- `src/mpsc_ring.rs`: Bounded MPSC ring.
- `src/mpmc_ring.rs`: Bounded MPMC ring.
- `src/one.rs`: Capacity 1 च्या SPSC, MPSC, MPMC queues.
- `src/seg_spsc.rs`: Unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: Unbounded MPSC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_shard.rs`: MPSC व MPMC sharded queues साठी shared lane mechanism: thread lane cache, 16-slot lazy install table, first install contention, spare block recycling, bitmap scanning व destruction (`std` feature).
- `src/seg_mpsc_shard.rs`: Unbounded MPSC चा producer thread नुसार sharded variant, 16 स्वतंत्र `MpscSeg` lanes, समान thread मध्ये FIFO, cross-thread unordered (`std` feature).
- `src/seg_mpmc.rs`: Unbounded MPMC segmented queue, single ticket chain, cross-producer global FIFO.
- `src/seg_mpmc_shard.rs`: Unbounded MPMC चा producer thread नुसार sharded variant, 16 स्वतंत्र `MpmcSeg` lanes, consumer सर्व lanes scan करतो; समान thread मध्ये FIFO, cross-thread unordered (`std` feature).
- `src/intrusive.rs`: Intrusive MPSC queue व node.
- `src/awake.rs`: Tri-state wake flag.
- `src/sleep_gate.rs`: Sleep gate `SleepGate`, in-flight claim state `PENDING` सह.
- `src/oneshot.rs`: One-shot single-value handoff `OneshotTx`, `OneshotRx` व `oneshot` (`std` feature).
- `src/backoff.rs`: Spin व yield backoff.
- `src/park.rs`: In-process address waiting, wake-up व doorbell (`std` feature).
- `src/barrier.rs`: Wake-boundary memory barriers. `light_barrier` / `heavy_barrier` asymmetric pair form करतात (Linux मध्ये expedited `membarrier` register केले असताना hot path वर zero hardware fence, Windows `compiler_fence` + cold path `FlushProcessWriteBuffers` वापरतो), `sc_fence` symmetric SC protocol साठी single hard fence, `light_barrier_free` local asymmetric protocol च्या light half hardware fence मुक्त आहे का हे report करते (caller यानुसार दोन protocols मधून बाजू निवडतो).
- `src/park_shared.rs`: Cross-process `SharedPark` driver (`std` feature) व `std`शिवाय उपलब्ध shared wait table.
- `src/shm_ring.rs`: Shared memory SPSC व MPSC ring (`shm` feature).
- `src/shm_slab.rs`: Shared memory paged slab (`shm` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## वापर व interface

In-process ring, single-slot व segmented queues सर्व `hio_queue::RawQueue` implement करतात. Trait import करून `try_push` व `try_pop` वापरा. `LazySpscRing` फक्त `RawQueue` implement करते; बाकी bounded ring, single-slot queues व segmented queues `RawSelectQueue` देखील implement करतात, selector ला two-phase fetch साठी.

### Bounded ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` logical capacity `cap` असलेल्या queue तयार करतात.

`SpscRing` व `LazySpscRing` `push_batch` व `pop_batch` प्रदान करतात, `MpscRing` `pop_batch` प्रदान करते. `LazySpscRing` पहिल्या write पूर्वी slot array allot करत नाही, `is_allocated` ते status report करते.

`MpscRing` व `MpmcRing` `Release` slot stamp ने elements publish करतात व asymmetric barrier (producer light barrier, parked side heavy barrier) वापरतात, selector च्या empty queue probe न जुळतात; `MpscRing` चा consumer स्वत�च्या cache word फक्त write करते, CAS करत नाही.

### Single-slot handoff व segmented queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` capacity घेत नाहीत, logical capacity स्थिरपणे 1, state व slot struct मध्ये inline आहेत.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` unbounded queue तयार करतात. `push` fail परत करत नाही; `trim_spare` spare pool मधील blocks free करून count परत करतो. तीन प्रकारच्या queues च्या spare block count अनुक्रमे 1, 8, 4.

### Intrusive queue

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node exclusive आहे व address dequeue पूर्वी valid राहतो
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` heap वर एक stub node allot करते. `push` एक `swap` ने node link करते; `try_pop` producer अजून link complete न केले असताना `PopRes::Busy` परत करतो, `drain_batch(limit, on_item)` `Busy` साठी spin करते, आणि single consumer constraint नुसार batch dequeue नंतर count परत करतो.

### Wake-up, backoff व parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: target जाग्या असताना true परत, system call आवश्यक नाही; in-flight wake-up settle न झाल्यास स्वतः system call trigger करते
let already_awake = flag.mark_notified();
// Target loop: IDLE publish करते, त्यासह competition असलेला wake-up आहे का हे परत करतो
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag` च्या `new` `AWAKE` status परत करते; `set_awake` pending notification clear करते, `reset_to_idle` sleep पूर्वी `IDLE` publish करते. `mark_notified` wake-up record करून या वेळी system call आवश्यक आहे का हे report करते: target जाग्या असताना true परत; फक्त `NOTIFIED` bit असल्यास दुसऱ्या sender चा call अजून in-flight आहे, प्रथम bounded spin yield करून settle होईपर्यंत वाट पाहा, target `AWAKE` झाला तर delivered मान, claim withdraw झाला तर पुन्हा claim करून false परत, caller system call trigger करू.

`BackoffCfg::new(spin_limit, yield_limit)` budget specify करते; `Backoff::new` current global config वापरतो, `with_cfg` explicit config वापरतो, `with_profile` `HardwareProfile` नुसार derive केलेली spin व yield depth घेतो, `for_selector_wait` selector blocking wait साठी. `spin`, `snooze`, `yield_now` sequence advance करतात, `is_done` budget exhausted report करते, `reset` पुन्हा सुरू. `set_cfg` process-level config override करते, `active_cfg` active config परत करतो.

`hio_queue::park` module च्या `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` operate करतात. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` व `park_until` प्रदान करतो.

### Raw queue interface

`RawQueue` `Item` व `IS_BOUNDED` define करते, आणि खालील methods प्रदान करते:

- `unsafe try_push_ptr`: pointer मधून एक element move करतो, successful असताना ownership queue ला transfer होते.
- `try_push`, `try_push_one`: by-value push, fail असताना मूळ value परत. `try_push_one` फक्त एकदा probe करते: full ring immediate fail, blocking sender चा full ring grace spin चालवत नाही, async send व `try_send` स्वतः retry budget manage करण्यासाठी.
- `try_pop`, `try_pop_final`, `try_pop_cached`: element pop; मागील दोन waiting व selection path साठी re-check.
- `len`, `cap`, `is_empty`, `is_full`: length व capacity query, unbounded queue च्या `cap` `None` परत करते.

`RawSelectQueue` `Token` व `CLAIM_ON_SELECT` जोडते, आणि खालील प्रदान करते:

- `try_select`: पुढील readable element select करण्याचा प्रयत्न करून token परत; `CLAIM_ON_SELECT` true असताना एकत्र slot claim.
- `unsafe read_token`: token नुसार element बाहेर काढतो.
- `unsafe drop_token`: वाचले नसलेला claim token discard; `CLAIM_ON_SELECT` true असताना call आवश्यक.

`MpmcRing`, `OneMpmc` व `MpmcSeg` च्या `CLAIM_ON_SELECT` true, बाकी implementations साठी false.

`CachePad<T>` value cache line नुसार align करते, `CachePad::new` construct, `into_inner` internal value बाहेर काढते.

### Cross-process waiting

`OsSharedPark` `hio_trait::SharedPark` चा `wait_u32`, `wake_one` व `wake_all` implement करते. macOS `dlsym` ने `os_sync_wait_on_address` resolve करते, Linux `FUTEX_WAIT_BITSET` व monotonic clock deadline वापरतो, Miri in-process table वापरतो; बाकी systems `Unsupported` परत करतात.

`ShmParkTable<BUCKET>` shared region header मध्ये असलेला wait count table, `magic`, `region_hash` व `wait_cnt_li` असो; `init_in_place(region_hash)` initialization complete करते. प्रत्येक bucket च्या word मध्ये rotating epoch उच्च 16 bits मध्ये, current epoch च्या wait count खालच्या 16 bits मध्ये, `waiter_epoch` व `waiter_count` प्रत्येक half वाचतात, `pack_waiter(epoch, cnt)` त्या layout नुसार pack करते. Windows चा cross-process wait `epoch & 15` नुसार 16 named semaphores rotate करते, समान bucket मध्ये वेगवेगळ्या addresses एकमेकांची wake-up steal करत नाहीत.

`ShmParkCtx { table, base_addr }` wait table व current process च्या mapping base address bind करतो, `rel_offset` atomic address ला mapping-internal offset मध्ये convert करते.

### Shared memory ring व paged structure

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

`ShmSpscRing` व `ShmMpscRing` च्या shared region base address किमान 128 bytes aligned, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` अनुक्रमे offset 0, 128, 256 वर. दोन्ही ring व `ShmPagedSlab` चे element type `Copy` आवश्यक.

Construction व attachment:

- `required_byte_len(cap)` exact byte count परत करते.
- `init_in_slice` writable slice मध्ये initialize करते.
- `unsafe init_raw` raw mapping pointer वर initialize करते.
- `unsafe attach_raw` व `unsafe attach_shm` initialized mapping वर attach; `attach_shm` `hio_trait::ShmRegion` घेते.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` प्रदान करते. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` प्रदान करते.

SPSC ring producer व consumer state isolate करते, प्रत्येक worker process PID साठी एक ring वापरण्यास योग्य. MPSC ring producer trust करतात: producer `tail` claim केल्यानंतर, `slot.turn` publish पूर्वी crash झाला तर consumer त्या incomplete slot वर थांबतो.

`ShmPagedSlab` fixed pre-mapped region मध्ये slots allot करते, `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` व `for_each_live` प्रदान करते.

Slot state `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` ने mark होते, generation `GEN_MAX` गाठल्यानंतर permanent retired. `ShmHandle` page number, slot number व generation pack करते, `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` व `from_u64` प्रदान करते.

`ShmError` मध्ये `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` व `SlabFull` असते. `ShmSlabHdr` व `ShmSlabSlot` exported slab header व slot structures आहेत.

## कामगिरी मूल्यमापन तपशील

${ ./bench/detail.md }
