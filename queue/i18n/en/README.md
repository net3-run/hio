# hio_queue

Lock-free queues and cross-process shared-memory components for the hio runtime. Provides bounded rings, capacity-1 handoffs, unbounded segmented queues, intrusive linked lists, plus rings and paged slabs on shared-memory mappings. The wake side offers a three-state flag, topology-aware backoff, in-process address wait, and cross-process futex / wait-on-address drivers.

Queues use only atomic operations and platform syscalls; no global locks are held. In-process rings, single-slot, and segmented queues all conform to the `RawQueue` interface, so selector and wait logic need not distinguish concrete queue types.

## Performance Evaluation

${ ./bench.md }

## Core Features

- Cache-line isolation: `CachePad` aligns to the target architecture's cache line (128 bytes on x86_64, aarch64, arm64ec, powerpc64), placing producer and consumer cursors on separate lines to avoid false sharing.
- Bounded rings: The slot arrays in `SpscRing`, `MpscRing`, and `MpmcRing` are laid out to the logical capacity; ticket numbers skip unused tail positions each lap, and producers never read the consumer cursor on the fast path. `SpscRing` and `LazySpscRing` support batch push and pop; `MpscRing` supports batch pop; `LazySpscRing` defers slot-memory allocation until the first write.
- Single-slot handoff: `OneSpsc` uses a single slot with an atomic state word; `OneMpsc` and `OneMpmc` use dual slots with ticket numbers. Logical capacity is fixed at 1, storage is inline, and no heap allocation is made.
- Segmented queues: `SpscSeg`, `MpscSeg`, and `MpmcSeg` have unbounded capacity. SPSC and MPSC blocks are 128 slots; MPMC blocks are 63 slots. Fully-read blocks enter a spare pool, so the allocator is not called repeatedly in steady state. Each MPMC slot carries `WRITE`, `READ`, and `DESTROY` states; the last reader reclaims the entire block. Producers claim ticket numbers via CAS; the producer of the last available slot installs the successor block before writing the value, and consumers only pick up published slots, so a slow producer searching for a block will not skip past an already-reclaimed block. Unbounded MPMC additionally offers `MpmcShardSeg`, sharded by producer thread: 16 independent `MpmcSeg` lanes each retain the full reclaim protocol, so producers and consumers no longer contend on the same ticket line; consumers scan only used lanes via a `used` bitmap. Shard lanes are installed on demand, each caching only 1 / 2 spare blocks; an empty-channel `MpscShardSeg` / `MpmcShardSeg` occupies roughly 1.2 KB / 0.9 KB (`u64` payload), and a single-lane `SegFifo` roughly 2.0 KB / 1.4 KB. Unused lanes allocate no message blocks; each active lane allocates its lane shell and first block only on first send (under `u64`, shell = 512 bytes, block = 2072 / 1024 bytes).
- Intrusive MPSC: `IntrusiveMpsc` embeds `MpscNode` in application objects; enqueuing is a single `swap`, dequeuing returns `PopRes::Item`, `PopRes::Empty`, or `PopRes::Busy`, and `drain_batch` processes nodes in batches.
- Wake flag: `AwakeFlag` maintains three states: `IDLE`, `NOTIFIED`, `AWAKE`. `mark_notified` returns immediately when the target is already awake; if another sender's wake is still in flight, it waits for that claim to settle—if the claim is retracted, it re-claims and issues the syscall. `reset_to_idle` returns any wake racing with sleep, preventing lost wakes.
- Unified sleep gate: `SleepGate` co-locates gate state, cache-line padding, and the `light_barrier` / `heavy_barrier` pair, shared by selector, runtime core, and UI loops. States are `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: after claiming, the gate parks in `PENDING`; it advances to `SIGNALED` only on successful wake and reverts to `ARMED` on failure—so an observer seeing an in-flight claim waits for it to settle rather than treating an undelivered wake as already notified. `AwakeFlag` retracts the `NOTIFIED` bit when a wake fails, so a retry is not blocked by its own previous mark.
- One-shot handoff: `oneshot` publishes value and wake in a single `fetch_or`; the receiver can take it with one read. Supports blocking, async, timeout, and cancellation.
- Backoff and parking: `Backoff` and `BackoffCfg` advance through two-tier budgets of spin and yield; defaults are chosen by architecture and available CPU count, and `set_cfg` can override the global configuration. The `park` module provides in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, plus a `Doorbell` with paired asymmetric barriers.
- Raw queue interface: `RawQueue` unifies push, pop, length, and capacity queries; `RawSelectQueue` uses `try_select` to obtain a token and `read_token` to move an element—MPMC implementations claim a slot during the select phase.
- The layout fingerprint of the shared-memory header is computed with a local FNV-1a; shared rings and slabs use no hashing library. `ihash` is used only for the Windows named-semaphore wait-table cache.
- Cross-process wait: `OsSharedPark` implements `SharedPark` from [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs). macOS uses `os_sync_wait_on_address`; Linux uses `FUTEX_WAIT_BITSET` with a monotonic-clock deadline. `ShmParkTable` and `ShmParkCtx` place the wait-count table inside the shared mapping and convert addresses to offsets relative to the mapping base.
- Shared-memory rings and slab: `ShmSpscRing` and `ShmMpscRing` represent internal pointers as byte offsets relative to the mapping base, so they can be attached at different virtual addresses in different processes; `ShmPagedSlab` provides snapshot reads via fixed pages, bitmaps, and generational seqlocks.

## Feature Gates

| Feature   | Enables                           | Added capability                                                                                                     |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm` | Enables both `std` and `shm` |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (Windows only) | In-process address wait and doorbell (`park`, `Doorbell`, `OsSharedPark`), one-shot handoff `Oneshot`, `ShmError` to `std::io::Error` conversion, and CPU-count-probed backoff configuration; Windows named-semaphore wait table uses `ihash` |
| `shm`     | Pulls in `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr`, and `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` constants |
| `spin-stats` | `std` | Thread-local spin, yield, and selector counters (`spin_stats::Stats`, `take`, and `record_*`), allowing measurement tools to attribute waits to threads; disabled by default, enabling it adds a few instructions to each backoff step |

With `std` disabled (`--no-default-features`), the entire crate compiles as `#![no_std]` + `alloc`: in-process rings, single-slot queues, segmented queues, intrusive MPSC, `Backoff`, `AwakeFlag`, and `ShmParkTable`/`ShmParkCtx` remain available; the yield phase of backoff degrades to `core::hint::spin_loop()`, and barriers use pure hardware `fence` instructions. `park`, `Doorbell`, `OsSharedPark`, and `std::io::Error` conversion are removed. Disabling `shm` as well removes shared-memory rings, shared-memory slab, `ShmError`, and the `thiserror` dependency, leaving no `std`, `libc`, or `windows-sys` in the dependency tree.

## File Layout

Only externally path-referenced implementations retain `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); all other modules are private, and public items are re-exported flatly from the crate root.

- `src/lib.rs`: module declarations, feature gates, and public re-exports.
- `src/raw.rs`: `RawQueue` and `RawSelectQueue` traits.
- `src/pad.rs`: cache-line-aligned wrapper `CachePad`.
- `src/lap.rs`: ticket arithmetic and slot indexing for bounded rings.
- `src/spsc_ring.rs`: bounded SPSC ring and lazy-allocation variant.
- `src/mpsc_ring.rs`: bounded MPSC ring.
- `src/mpmc_ring.rs`: bounded MPMC ring.
- `src/turn_ring.rs`: The ticket ring shared by `MpscRing` and `MpmcRing`; an internal type that is not publicly exported.
- `src/seg_spare.rs`: The segmented queue's spare block pool `SparePool` and block protocol `SpareBlock`; both are internal types.
- `src/one.rs`: capacity-1 SPSC, MPSC, and MPMC queues.
- `src/seg_spsc.rs`: unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: unbounded MPSC segmented queue, single ticket chain, global FIFO across producers.
- `src/seg_shard.rs`: shared lane machinery for MPSC and MPMC sharded queues: per-thread lane cache, 16-slot lazy-install table, first-install contention, spare-block reclamation, bitmap scanning, and destruction (`std` feature).
- `src/seg_mpsc_shard.rs`: unbounded MPSC sharded-by-producer-thread variant, 16 independent `MpscSeg` lanes; FIFO within a thread, unordered across threads (`std` feature).
- `src/seg_mpmc.rs`: unbounded MPMC segmented queue, single ticket chain, global FIFO across producers.
- `src/seg_mpmc_shard.rs`: unbounded MPMC sharded-by-producer-thread variant, 16 independent `MpmcSeg` lanes; consumers scan all lanes; FIFO within a thread, unordered across threads (`std` feature).
- `src/intrusive.rs`: intrusive MPSC queue and node.
- `src/awake.rs`: three-state wake flag.
- `src/sleep_gate.rs`: sleep gate `SleepGate` with in-flight claim state `PENDING`.
- `src/oneshot.rs`: one-shot single-value handoff `OneshotTx`, `OneshotRx`, and `oneshot` (`std` feature).
- `src/backoff.rs`: spin-and-yield backoff.
- `src/park.rs`: in-process address wait, wake, and doorbell (`std` feature).
- `src/barrier.rs`: memory barriers at wake boundaries. `light_barrier` / `heavy_barrier` form an asymmetric pair (on Linux with expedited `membarrier` registered, the hot path uses zero hardware fences; on Windows, `compiler_fence` + cold-path `FlushProcessWriteBuffers`). `sc_fence` is the single hard fence for the symmetric SC protocol. `light_barrier_free` reports whether the light half of the local asymmetric protocol is free of hardware fences (callers use this to pick between the two protocols).
- `src/park_shared.rs`: cross-process `SharedPark` driver (`std` feature) and the shared wait table available without `std`.
- `src/shm_ring.rs`: shared-memory SPSC and MPSC rings (`shm` feature).
- `src/shm_slab.rs`: shared-memory paged slab (`shm` feature).
- `src/spin_stats.rs`: Thread-local measurement counters (the `spin-stats` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## Usage and Interfaces

All in-process rings, single-slot, and segmented queues implement `hio_queue::RawQueue`. After importing the trait, use `try_push` and `try_pop`. `LazySpscRing` implements only `RawQueue`; the remaining bounded rings, single-slot queues, and segmented queues also implement `RawSelectQueue` for two-phase selector retrieval.

### Bounded Rings

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` create queues with logical capacity `cap`.

`SpscRing` and `LazySpscRing` provide `push_batch` and `pop_batch`; `MpscRing` provides `pop_batch`. `LazySpscRing` does not allocate the slot array before the first write; `is_allocated` reports that state.

`MpscRing` and `MpmcRing` share the internal ticket ring `TurnRing`, which locates slots by ticket, publishes elements using `Release` slot stamps, and employs asymmetric fences (lightweight for producers and heavyweight on the parking side), paired with the selector's empty-queue probes; the consumer side of `MpscRing` writes only to its own cache word and performs no CAS.

### Single-Slot Handoff and Segmented Queues

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` take no capacity argument; logical capacity is fixed at 1, with state and slot inline in the struct.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` create unbounded queues. `push` does not return failure; `trim_spare` frees blocks from the spare pool and returns the count. Spare-block counts are 1, 8, and 4 for the three queue types respectively.

### Intrusive Queue

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node is exclusive and its address remains valid until dequeued
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` allocates a stub node on the heap. `push` links the node with a single `swap`; `try_pop` returns `PopRes::Busy` when the producer has not yet finished linking, and `drain_batch(limit, on_item)` spins on `Busy` and, under the single-consumer constraint, batch-dequeues and returns the count.

### Wake, Backoff, and Parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender side: returns true when the target is already awake (no syscall needed); if an in-flight wake has not settled, the sender issues the syscall itself
let already_awake = flag.mark_notified();
// Target loop: publishes IDLE; returns whether a competing wake is in flight
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag::new` returns the `AWAKE` state; `set_awake` clears pending notifications, and `reset_to_idle` publishes `IDLE` before sleeping. `mark_notified` records the wake and reports whether a syscall is needed this time: it returns true when the target is already awake. If only the `NOTIFIED` bit is set, another sender's call is still in flight—the caller spins with a bounded yield until it settles; if the target transitions to `AWAKE`, the wake is considered delivered; if the claim is retracted, the flag re-claims and returns false, leaving the caller to issue the syscall.

`BackoffCfg::new(spin_limit, yield_limit)` sets the budgets. `Backoff::new` uses the current global configuration, `with_cfg` takes an explicit configuration, `with_profile` accepts spin and yield depths derived from a `HardwareProfile`, and `for_selector_wait` is for selector blocking waits. `spin`, `snooze`, and `yield_now` advance the sequence; `is_done` reports budget exhaustion; `reset` restarts. `set_cfg` overrides the process-level configuration; `active_cfg` returns the effective configuration.

`wait`, `wait_timeout`, `wake_one`, and `wake_all` in the `hio_queue::park` module operate on `AtomicU32`. `Doorbell` provides `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed`, and `park_until`.

### Raw Queue Interface

`RawQueue` defines `Item` and `IS_BOUNDED`, and provides the following methods:

- `unsafe try_push_ptr`: moves an element from a pointer; on success, ownership transfers to the queue.
- `try_push`, `try_push_one`: push by value; on failure the original value is returned. `try_push_one` probes only once: a full ring fails immediately without running the blocking-sender's full-ring grace spin, leaving retry-budget control to async senders and `try_send`.
- `try_pop`, `try_pop_final`, `try_pop_cached`: pop an element; the latter two serve the wait and select paths for re-checking.
- `len`, `cap`, `is_empty`, `is_full`: query length and capacity; `cap` returns `None` for unbounded queues.

`RawSelectQueue` adds `Token` and `CLAIM_ON_SELECT`, and provides:

- `try_select`: attempts to select the next readable element and returns a token; when `CLAIM_ON_SELECT` is true, it also claims the slot.
- `unsafe read_token`: moves out the element identified by the token.
- `unsafe drop_token`: discards an unread slot-claiming token; must be called when `CLAIM_ON_SELECT` is true.

`CLAIM_ON_SELECT` is true for `MpmcRing`, `OneMpmc`, and `MpmcSeg`; false for all other implementations.

`CachePad<T>` aligns a value to a cache line; `CachePad::new` constructs it, and `into_inner` extracts the inner value.

### Cross-Process Wait

`OsSharedPark` implements `wait_u32`, `wake_one`, and `wake_all` from `hio_trait::SharedPark`. macOS resolves `os_sync_wait_on_address` via `dlsym`; Linux uses `FUTEX_WAIT_BITSET` with a monotonic-clock deadline; Miri uses an in-process table; other systems return `Unsupported`.

`ShmParkTable<BUCKET>` is the wait-count table at the header of the shared region, containing `magic`, `region_hash`, and `wait_cnt_li`; `init_in_place(region_hash)` completes initialization. Each bucket word stores the rotating epoch in the high 16 bits and the wait count for the current epoch in the low 16 bits; `waiter_epoch` and `waiter_count` read the respective halves, and `pack_waiter(epoch, cnt)` packs into that layout. Windows cross-process wait rotates 16 named semaphores by `epoch & 15`, so different addresses in the same bucket cannot steal each other's wakes.

`ShmParkCtx { table, base_addr }` binds the wait table to the current process's mapping base; `rel_offset` converts an atomic address to an offset within the mapping.

### Shared-Memory Rings and Paged Structures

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

The shared-region base for `ShmSpscRing` and `ShmMpscRing` must be at least 128-byte aligned; `ShmRingHdr`, `ShmProducerLine`, and `ShmConsumerLine` are at offsets 0, 128, and 256 respectively. Element types for both rings and for `ShmPagedSlab` require `Copy`.

Construction and attachment:

- `required_byte_len(cap)` returns the exact byte length.
- `init_in_slice` initializes within a writable slice.
- `unsafe init_raw` initializes on a raw mapping pointer.
- `unsafe attach_raw` and `unsafe attach_shm` attach to an already-initialized mapping; `attach_shm` accepts a `hio_trait::ShmRegion`.

`ShmSpscRing` provides `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, and `cap`. `ShmMpscRing` provides `try_push`, `try_pop`, `len`, `is_empty`, and `cap`.

SPSC rings isolate producer and consumer state, making it suitable to use one ring per worker-PID. MPSC rings assume producer trust: if a producer crashes after claiming `tail` but before publishing `slot.turn`, the consumer will stall at that unfinished slot.

`ShmPagedSlab` allocates slots within a fixed pre-mapped region and provides `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot`, and `for_each_live`.

Slot states are tagged with `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, and `TAG_RETIRED`; when the generation reaches `GEN_MAX` the slot is permanently retired. `ShmHandle` packs page index, slot index, and generation, providing `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64`, and `from_u64`.

`ShmError` includes `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap`, and `SlabFull`. `ShmSlabHdr` and `ShmSlabSlot` are the exported slab header and slot structures.

## Performance Benchmark Details

${ ./bench/detail.md }
