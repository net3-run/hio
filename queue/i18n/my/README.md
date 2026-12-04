# hio_queue

hio runtime ရှိ lock-free queue နှင့် cross-process shared memory component ဖြစ်သည်။ ၎င်းသည် bounded ring၊ capacity 1 handoff၊ unbounded segmented queue၊ intrusive linked list၊ shared memory mapping ပေါ်ရှိ ring နှင့် paged slab တို့ကို ပေးဆောင်သည်။ Wake-up ဘက်တွင် tri-state flag၊ topology-aware backoff၊ in-process address wait၊ cross-process futex နှင့် wait-on-address driver တို့ ပေးဆောင်သည်။

Queue များသည် atomic operations နှင့် platform system calls များသာ အသုံးပြုပြီး global lock မဟောင်းသည်။ In-process ၏ ring၊ single-slot နှင့် segmented queue များသည် `RawQueue` interface တစ်ခုတည်းသို့ ညီညွှန်းပြီး၊ selector နှင့် wait logic သည် concrete queue type ကို ခွဲခြားစစ်ဆေးရန် မလိုတော့ပါ။

## လုပ်ဆောင်မှု တွေ့ဆန်း

${ ./bench.md }

## ပင်မ ဂုဏ်သတ္တိများ

- Cache line isolation: `CachePad` သည် target architecture ၏ cache line အတိုအခုံ (x86_64၊ aarch64၊ arm64ec၊ powerpc64 အတွက် 128 bytes) ဖြစ်သည်။ Producer နှင့် consumer cursor များသည် မတူညီသော lines တွင် နေရာယူပြီး false sharing ကို ရှောင်ရှားသည်။
- Bounded ring: `SpscRing`၊ `MpscRing`၊ `MpmcRing` ၏ slot array သည် logical capacity အရ layout လုပ်ထားပြီး၊ ticket number သည် lap တစ်ခုစီတွင် မသုံးသော tail positions များကို မှားသည်။ Producer သည် fast path တွင် consumer cursor ကို မဖတ်တော့ပါ။ `SpscRing` နှင့် `LazySpscRing` များသည် batch push နှင့် pop ကို support ပြီး၊ `MpscRing` သည် batch pop ကို support သည်။ `LazySpscRing` သည် initial write မတိုင်မီ slot memory မမှဝေပါ။
- Single-slot handoff: `OneSpsc` သည် single-slot နှင့် atomic state word ကို အသုံးပြုပြီး၊ `OneMpsc`၊ `OneMpmc` များသည် dual-slot နှင့် ticket number ကို အသုံးပြုသည်။ Logical capacity သည် 1 တာ fixed ဖြစ်ပြီး၊ storage သည် inline ဖြစ်ကာ heap memory မမှဝေပါ။
- Segmented queue: `SpscSeg`၊ `MpscSeg`၊ `MpmcSeg` ၏ capacity သည် upper limit မရှိပါ။ SPSC နှင့် MPSC ၏ block များသည် 128 slots ဖြစ်ပြီး၊ MPMC ၏ block များသည် 63 slots ဖြစ်သည်။ ဖတ်ပြီးသော block များသည် spare pool သို့ ဝင်ရောက်ပြီး၊ stable state တွင် allocator ကို ပြန်ပြန်မခေါ်ပါ။ MPMC ၏ slot တိုင်းတွင် `WRITE`၊ `READ`၊ `DESTROY` state များရှိပြီး၊ last reader သည် entire block ကို reclaim လုပ်သည်။ Producer သည် CAS ဖြင့် ticket ကို claim ပြီး၊ last available slot ၏ producer သည် value ကို ရေးမည့်အခါ successor block ကို install လုပ်ကာ၊ consumer သည် published slots သာ ဆည်းယူသည်။ ထို့ကြောင့် slow producer သည် block ကို ရှာစဉ် reclaim လုပ်ပြီးသော block ကို ကျော်သွားမည် မဟုတ်ပါ။ Unbounded MPMC တွင် producer thread အလိုက် shard ခွဲထားသော `MpmcShardSeg` သည်လည်း ရှိသည်။ 16 independent `MpmcSeg` lanes တစ်ခုချင်းစီသည် reclaim protocol တစ်ခုလုံးကို မှတ်သားထားပြီး၊ producer နှင့် consumer များသည် တစ်နေရာတည်းတွင် ticket line ကို ဝင်ရောက်မည် မဟုတ်တော့ပါ။ Consumer သည် `used` bitmap အရ သုံးစွဲထားသော lanes များသာ scan လုပ်သည်။ Shard lanes များသည် on-demand install ပြီး၊ lane တစ်ခုလျှင် spare block 1 / 2 ခုသာ cache ဖြစ်သည်။ Empty channel ၏ `MpscShardSeg` / `MpmcShardSeg` သည် `u64` payload အတွက် 1.2 KB / 0.9 KB ခန့် ဖြစ်ပြီး၊ single lane `SegFifo` သည် 2.0 KB / 1.4 KB ခန့် ဖြစ်သည်။ Unused lanes တွင် message block မမှဝေပါ၊ lane တစ်ခုစီ၏ first send တွင် lane shell နှင့် first block ကိုသာ မှဝေသည် (`u64` တွင် shell 512 bytes၊ block 2072 / 1024 bytes)။
- Intrusive MPSC: `IntrusiveMpsc` သည် `MpscNode` ကို business object ထဲတွင် embed လုပ်သည်။ Enqueue သည် `swap` တစ်ကြိမ်ဖြစ်ပြီး၊ dequeue သည် `PopRes::Item`၊ `PopRes::Empty` သို့မဟုတ် `PopRes::Busy` ကို ပြန်ဆန်ကာ၊ `drain_batch` သည် node များကို batch ပုံစံဖြင့် process လုပ်သည်။
- Wake flag: `AwakeFlag` သည် `IDLE`၊ `NOTIFIED`၊ `AWAKE` tri-state ကို maintain လုပ်သည်။ `mark_notified` သည် target သည် already awake ဖြစ်လျှင် directly return လုပ်ပြီး၊ အခြားသူ၏ wake-up တစ်ခု in-transit ဖြစ်နေလျှင် first claim ကို wait လုပ်ကာ၊ cancel လျှင် re-claim ပြီး system call ကို initiate လုပ်သည်။ `reset_to_idle` သည် sleep နှင့် race ဖြစ်နေသော wake-up ကို ပြန်ဆန်ပြီး၊ wake-up မပျောက်ဆုံးစေရန် သေချာစေသည်။
- Unified sleep gate: `SleepGate` သည် gate state၊ cache line padding နှင့် `light_barrier` / `heavy_barrier` pair များကို တစ်နေရာတည်းတွင် စုစည်းထားပြီး၊ selector၊ runtime core နှင့် UI loop အတွက် shared ဖြစ်သည်။ State များမှာ `IDLE`၊ `ARMED`၊ `PENDING`၊ `SIGNALED` ဖြစ်သည်။ Claim ပြီးလျှင် `PENDING` တွင် အနားယူပြီး၊ wake-up မဖြစ်အောင် `SIGNALED` သို့မဟုတ် `ARMED` သို့ ပြန်ဆန်သည်။ ထို့ကြောင့် in-transit claim ကို မြင်သူသည် ၎င်းသက်ရောက်ပြီးမှ မည်သူမှ undelivered wake-up ကို notified အဖြစ် မယူမည်။ `AwakeFlag` သည် wake-up လွှဲနည်းအခါ `NOTIFIED` bit ကို withdraw လုပ်ပြီး၊ retry သည် သူ့မတိုင်မီ mark မှတစ်ဆင့် မတားဆို့ခံရပါ။
- One-shot handoff: `oneshot` သည် `fetch_or` တစ်ကြိမ်ဖြင့် value နှင့် wake-up ကို publish လုပ်ပြီး၊ receiver သည် single read ဖြင့် ဆည်းယူနိုင်သည်။ Blocking၊ async၊ timeout နှင့် cancel ကို support လုပ်သည်။
- Backoff နှင့် park: `Backoff` နှင့် `BackoffCfg` များသည် spin၊ yield two-level budget အရ advance လုပ်ပြီး၊ default values များသည် architecture နှင့် available CPU count အရ select လုပ်သည်။ `set_cfg` ဖင့် global config ကို override လုပ်နိုင်သည်။ `park` module သည် in-process `wait`၊ `wait_timeout`၊ `wake_one`၊ `wake_all`၊ နှင့် paired asymmetric barrier ၏ `Doorbell` ကို ပေးဆောင်သည်။
- Raw queue interface: `RawQueue` သည် push၊ pop၊ length နှင့် capacity query များကို unified လုပ်ပြီး၊ `RawSelectQueue` သည် `try_select` ဖင့် token ဆည်းယူကာ၊ `read_token` ဖင့် element ကို move လုပ်သည်။ MPMC implementation သည် select phase တွင် slot ကို occupy လုပ်သည်။
- Shared memory header ၏ layout fingerprint သည် local FNV-1a ဖင့် compute လုပ်ပြီး၊ shared ring နှင့် slab များသည် hash library ကို မသုံးပါ။ `ihash` သည် Windows named semaphore wait table cache အတွက်သာ သုံးသည်။
- Cross-process wait: `OsSharedPark` သည် [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) ၏ `SharedPark` ကို implement လုပ်ပြီး၊ macOS တွင် `os_sync_wait_on_address` သုံးကာ၊ Linux တွင် `FUTEX_WAIT_BITSET` နှင့် monotonic clock deadline သုံးသည်။ `ShmParkTable` နှင့် `ShmParkCtx` များသည် wait count table ကို shared mapping တွင် ထည့်ကာ၊ mapping base address အရ offset ကို convert လုပ်သည်။
- Shared memory ring နှင့် slab: `ShmSpscRing`၊ `ShmMpscRing` များသည် internal pointer များကို mapping base address မှ relative byte offset အဖြစ် represent လုပ်ပြီး၊ process မတူညီသော virtual address များတွင် attach လုပ်နိုင်သည်။ `ShmPagedSlab` သည် fixed page၊ bitmap နှင့် generational seqlock ဖင့် snapshot read ကို ပေးဆောင်သည်။

## Feature Gate

| ဂုဏ်သတ္တိ အမည် | ကိုက်လက်ဖွင့်မည့် | ဖြည်းဖြည်းချင်း capability |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`၊ `shm` | အောက်ပါ ဂုဏ်သတ္တိနှစ်ခုကို တစ်ပြိုင်နက် ဖွင့်သည် |
| `std` | `hio_trait/std`၊ `thiserror?/std`၊ `libc`၊ `ihash` (Windows အတွက်သာ) | In-process address wait နှင့် doorbell (`park`၊ `Doorbell`၊ `OsSharedPark`)၊ one-shot handoff `Oneshot`၊ `ShmError` ကို `std::io::Error` သို့ convert လုပ်ခြင်း၊ CPU count အရ backoff config ကို detect လုပ်ခြင်း။ Windows target ၏ named semaphore wait table သည် `ihash` ကို သုံးသည် |
| `shm` | `thiserror` ကို ဝင်ရောက်သည် | `ShmSpscRing`၊ `ShmMpscRing`၊ `ShmPagedSlab`၊ `ShmHandle`၊ `ShmError`၊ `ShmSlabHdr` နှင့် `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` constants |

`std` ကို ပိတ်လိုက်လျှင် (`--no-default-features`) ဖြစ်လျှင် entire package သည် `#![no_std]` + `alloc` ဖင့် compile လုပ်သည်။ In-process ring၊ single-slot queue၊ segmented queue၊ intrusive MPSC၊ `Backoff`၊ `AwakeFlag` နှင့် `ShmParkTable`/`ShmParkCtx` များသည် ပြန်လည်အသုံးပြုနိုင်သည်။ Backoff ၏ yield phase သည် `core::hint::spin_loop()` သို့ degrade ဖြစ်ပြီး၊ barrier သည် pure hardware `fence` ဖြစ်သည်။ `park`၊ `Doorbell`၊ `OsSharedPark` နှင့် `std::io::Error` conversion များကို remove လုပ်သည်။ `shm` ကိုလည်း ပိတ်လိုက်လျှင် shared memory ring၊ shared memory slab၊ `ShmError` နှင့် `thiserror` dependency များကို remove လုပ်ပြီး၊ dependency tree တွင် `std`၊ `libc` နှင့် `windows-sys` မပါဝင်တော့ပါ။

## File Layout

External path-referenced implementations များသာ `pub mod` ကို ထားရှိသည် (`backoff`၊ `barrier`၊ `park`၊ `spin_stats`)။ ကျန် module များသည် private ဖြစ်ပြီး၊ public items များသည် crate root မှ flat export လုပ်သည်။

- `src/lib.rs`：module declarations၊ feature gate နှင့် public exports။
- `src/raw.rs`：`RawQueue` နှင့် `RawSelectQueue` traits။
- `src/pad.rs`：cache line alignment wrapper `CachePad`။
- `src/lap.rs`：bounded ring ၏ ticket computation နှင့် slot mapping။
- `src/spsc_ring.rs`：bounded SPSC ring နှင့် lazy allocation variant။
- `src/mpsc_ring.rs`：bounded MPSC ring။
- `src/mpmc_ring.rs`：bounded MPMC ring။
- `src/one.rs`：capacity 1 SPSC၊ MPSC၊ MPMC queues။
- `src/seg_spsc.rs`：unbounded SPSC segmented queue။
- `src/seg_mpsc.rs`：unbounded MPSC segmented queue၊ single ticket chain၊ cross-producer global FIFO။
- `src/seg_shard.rs`：MPSC နှင့် MPMC shard queue များအတွက် shared lane mechanism：thread lane cache၊ 16-slot lazy install table၊ first install competition၊ spare block reclaim၊ bitmap scan နှင့် destruction (`std` feature)။
- `src/seg_mpsc_shard.rs`：unbounded MPSC ၏ producer thread အလိုက် shard variant၊ 16 independent `MpscSeg` lanes၊ same thread နှင့် FIFO၊ cross-thread unordered (`std` feature)။
- `src/seg_mpmc.rs`：unbounded MPMC segmented queue၊ single ticket chain၊ cross-producer global FIFO။
- `src/seg_mpmc_shard.rs`：unbounded MPMC ၏ producer thread အလိုက် shard variant၊ 16 independent `MpmcSeg` lanes၊ consumer သည် lanes အားလုံးကို scan လုပ်သည်။ Same thread နှင့် FIFO၊ cross-thread unordered (`std` feature)။
- `src/intrusive.rs`：intrusive MPSC queue နှင့် node။
- `src/awake.rs`：tri-state wake flag။
- `src/sleep_gate.rs`：sleep gate `SleepGate`၊ in-transit claim state `PENDING` ပါဝင်သည်။
- `src/oneshot.rs`：one-shot single value handoff `OneshotTx`၊ `OneshotRx` နှင့် `oneshot` (`std` feature)။
- `src/backoff.rs`：spin နှင့် yield backoff။
- `src/park.rs`：in-process address wait၊ wake နှင့် doorbell (`std` feature)။
- `src/barrier.rs`：wake boundary memory barrier။ `light_barrier` / `heavy_barrier` များသည် asymmetric pair ဖြစ်ပြီး (Linux တွင် expedited `membarrier` register လုပ်ပါက hot path တွင် zero hardware fence၊ Windows တွင် `compiler_fence` + cold path `FlushProcessWriteBuffers`)၊ `sc_fence` သည် symmetric SC protocol ၏ single hard fence ဖြစ်ပြီး၊ `light_barrier_free` သည် local asymmetric protocol ၏ light half-segment သည် hardware fence မလိုအပ်ကြောင်း report လုပ်သည် (caller သည် protocol နှစ်ခုကြားတွင် ဘက်ရွေးချယ်သည်)။
- `src/park_shared.rs`：cross-process `SharedPark` driver (`std` feature) နှင့် `std` မပါဝင်သော shared wait table။
- `src/shm_ring.rs`：shared memory SPSC နှင့် MPSC ring (`shm` feature)။
- `src/shm_slab.rs`：shared memory paged slab (`shm` feature)။
- `src/error.rs`：`ShmError` (`shm` feature)။

## အသုံးပြုမှုနှင့် Interface

In-process ၏ ring၊ single-slot နှင့် segmented queue များအားလုံးသည် `hio_queue::RawQueue` ကို implement လုပ်သည်။ trait ကို import လုပ်ပြီးနောက် `try_push` နှင့် `try_pop` များကို အသုံးပြုသည်။ `LazySpscRing` သည် `RawQueue` သာ implement လုပ်သည်။ ကျန် bounded ring၊ single-slot queue နှင့် segmented queue များသည် `RawSelectQueue` ကိုလည်း implement လုပ်ပြီး၊ selector အတွက် two-phase data fetching ကို ပေးဆောင်သည်။

### Bounded Ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`၊ `LazySpscRing::new(cap)`၊ `MpscRing::new(cap)`၊ `MpmcRing::new(cap)` များဖြင့် logical capacity `cap` ဖြစ်သော queue ကို create လုပ်သည်။

`SpscRing` နှင့် `LazySpscRing` များသည် `push_batch` နှင့် `pop_batch` ကို ပေးဆောင်ပြီး၊ `MpscRing` သည် `pop_batch` ကို ပေးဆောင်သည်။ `LazySpscRing` သည် initial write မတိုင်မီ slot array ကို မမှဝေပါ၊ `is_allocated` သည် ဤ state ကို report လုပ်သည်။

`MpscRing` နှင့် `MpmcRing` များသည် `Release` slot stamp ဖင့် element များကို publish လုပ်ကာ asymmetric barrier ကို သုံးသည် (producer light barrier၊ parking side heavy barrier)，selector ၏ empty queue probe နှင့် pair ဖြစ်သည်။ `MpscRing` ၏ consumer side သည် သူ့ cache word ကိုသာ ရေးပြီး CAS မလုပ်ပါ။

### Single-Slot Handoff နှင့် Segmented Queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`၊ `OneMpsc::new()`၊ `OneMpmc::new()` များသည် capacity ကို မမေးပါ၊ logical capacity သည် 1 တာ fixed ဖြစ်ပြီး၊ state နှင့် slot သည် struct ထဲတွင် inline ဖြစ်သည်။

`SpscSeg::new()`၊ `MpscSeg::new()`၊ `MpmcSeg::new()` များသည် unbounded queue ကို create လုပ်သည်။ `push` သည် failure ကို မပြန်ဆန်ပါ။ `trim_spare` သည် spare pool ထဲမှ block များကို free လုပ်ပြီး count ကို ပြန်ဆန်သည်။ Queue အမျိုးအစား ၃မျိုးတွင် spare block count များမှာ ၁၊ ၈၊ ၄ ဖြစ်သည်။

### Intrusive Queue

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node သည် exclusive ဖြစ်ပြီး address သည် dequeue မတိုင်မီ အထိ valid ဖြစ်ရမည်
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` သည် heap တွင် stub node တစ်ခုကို allocate လုပ်သည်။ `push` သည် `swap` တစ်ကြိမ်ဖြင့် node ကို link လုပ်သည်။ `try_pop` သည် producer သည် link ပြီးစီးမသေးလျှင် `PopRes::Busy` ကို ပြန်ဆန်သည်၊ `drain_batch(limit, on_item)` သည် `Busy` တွင် spin လုပ်ပြီး၊ single consumer constraint အောက်တွင် batch dequeue ပြီး count ကို ပြန်ဆန်သည်။

### Wake၊ Backoff နှင့် Park

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender ခက်：target သည် already awake ဖြစ်လျှင် true ပြန်ဆန်ပြီး၊ system call မလိုတော့ပါ။ In-transit wake-up မသက်ရောက်ပါက ကိုယ်တိုင် system call ကို initiate လုပ်သည်
let already_awake = flag.mark_notified();
// Target loop：`IDLE` ကို publish လုပ်ပြီး၊ race ဖြစ်နေသော wake-up ရှိမရှိ ပြန်ဆန်သည်
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag` ၏ `new` သည် `AWAKE` state ကို ပြန်ဆန်သည်။ `set_awake` သည် pending notification ကို clear လုပ်ပြီး၊ `reset_to_idle` သည် sleep ဝင်မည့်အခါ `IDLE` ကို publish လုပ်သည်။ `mark_notified` သည် wake-up ကို record လုပ်ပြီး၊ ၎င်းအတွက် system call လိုအပ်မည်ကို report လုပ်သည်။ Target သည် awake ဖြစ်လျှင် true ပြန်ဆန်သည်။ `NOTIFIED` bit သာရှိလျှင် အခြား sender ၏ call မတိုင်မီ in-transit ဖြစ်နေပြီး၊ first bounded spin yield ဖင့် ၎င်းသက်ရောက်စောင့်သည်။ Target သည် `AWAKE` သို့ ခလတ်လျှင် delivered အဖြစ် ကြည့်ပြီး၊ claim ကို cancel လုပ်လျှင် re-claim ပြီး false ပြန်ဆန်ကာ၊ caller ကို system call ကို initiate ဖြစ်စေသည်။

`BackoffCfg::new(spin_limit, yield_limit)` ဖင့် budget ကို specify လုပ်သည်။ `Backoff::new` သည် current global config ကို သုံးပြီး၊ `with_cfg` သည် explicit config ကို သုံးကာ၊ `with_profile` သည် `HardwareProfile` မှ derive လုပ်ထားသော spin နှင့် yield depth ကို receive လုပ်ကာ၊ `for_selector_wait` သည် selector blocking wait အတွက် သုံးသည်။ `spin`၊ `snooze`၊ `yield_now` များသည် sequence ကို advance လုပ်ပြီး၊ `is_done` သည် budget ပြီးနီးကြောင်း report လုပ်ကာ၊ `reset` သည် ပြန်စသည်။ `set_cfg` သည် process-level config ကို override လုပ်ပြီး၊ `active_cfg` သည် effective config ကို ပြန်ဆန်သည်။

`hio_queue::park` module ၏ `wait`၊ `wait_timeout`၊ `wake_one`၊ `wake_all` များသည် `AtomicU32` ကို operate လုပ်သည်။ `Doorbell` သည် `arm`၊ `ring`၊ `disarm`၊ `is_armed`၊ `wait_if_armed` နှင့် `park_until` ကို ပေးဆောင်သည်။

### Raw Queue Interface

`RawQueue` သည် `Item` နှင့် `IS_BOUNDED` ကို define လုပ်ပြီး၊ အောက်ပါ methods များကို ပေးဆောင်သည်：

- `unsafe try_push_ptr`：pointer မှ element တစ်ခုကို move လုပ်ပြီး၊ success လျှင် ownership သည် queue သို့ transfer လုပ်သည်။
- `try_push`၊ `try_push_one`：value အရ push လုပ်ပြီး၊ fail လျှင် original value ကို ပြန်ဆန်သည်။ `try_push_one` သည် တစ်ကြိမ်သာ probe လုပ်သည်။ Full ring တွင် immediately fail ပြီး၊ blocking sender ၏ full ring grace spin ကို မလုပ်ပါ၊ async send နှင့် `try_send` သည် retry budget ကို ကိုယ်တိုင် control လုပ်ရန်။
- `try_pop`၊ `try_pop_final`၊ `try_pop_cached`：element ကို pop လုပ်သည်။ နောက်နှစ်ခုသည် wait နှင့် select path တွင် re-check အတွက် သုံးသည်။
- `len`၊ `cap`၊ `is_empty`၊ `is_full`：length နှင့် capacity ကို query လုပ်သည်။ Unbounded queue တွင် `cap` သည် `None` ကို ပြန်ဆန်သည်။

`RawSelectQueue` သည် `Token` နှင့် `CLAIM_ON_SELECT` ကို ထပ်ထည့်ပြီး၊ အောက်ပါ များကို ပေးဆောင်သည်：

- `try_select`：next readable element ကို select မြှင့်လုပ်ပြီး token ကို ပြန်ဆန်သည်။ `CLAIM_ON_SELECT` ဖြစ် true လျှင် slot ကိုလည်း occupy လုပ်သည်။
- `unsafe read_token`：token အရ element ကို move out လုပ်သည်။
- `unsafe drop_token`：un

`MpmcRing`၊ `OneMpmc` နှင့် `MpmcSeg` ၏ `CLAIM_ON_SELECT` သည် true ဖြစ်ပြီး၊ ကျန် implementation များသည် false ဖြစ်သည်။

`CachePad<T>` သည် value ကို cache line အတိုအခုံ လုပ်ပြီး၊ `CachePad::new` ဖင့် construct လုပ်ကာ၊ `into_inner` ဖင့် inner value ကို ဆည်းယူသည်။

### Cross-process Wait

`OsSharedPark` သည် `hio_trait::SharedPark` ၏ `wait_u32`၊ `wake_one` နှင့် `wake_all` ကို implement လုပ်သည်။ macOS တွင် `dlsym` ဖင့် `os_sync_wait_on_address` ကို resolve လုပ်ပြီး၊ Linux တွင် `FUTEX_WAIT_BITSET` နှင့် monotonic clock deadline သုံးကာ၊ Miri တွင် in-process table သုံးသည်။ အခြား system များတွင် `Unsupported` ကို ပြန်ဆန်သည်။

`ShmParkTable<BUCKET>` သည် shared region header တွင်ရှိသော wait count table ဖြစ်ပြီး၊ `magic`၊ `region_hash` နှင့် `wait_cnt_li` ပါဝင်ကာ၊ `init_in_place(region_hash)` ဖင့် initialize လုပ်သည်။ Bucket တစ်ခုစီ၏ word တွင် rotating epoch ကို high 16 bits တွင်ထားပြီး၊ current epoch ၏ wait count ကို low 16 bits တွင်ထားသည်။ `waiter_epoch` နှင့် `waiter_count` များသည် အခွဲနှစ်ပိုင်းကို သီးသန့်ဖတ်ပြီး၊ `pack_waiter(epoch, cnt)` သည် layout ဤအရ pack လုပ်သည်။ Windows တွင် cross-process wait သည် `epoch & 15` ဖင့် named semaphore ၁၆ခုကို rotate လုပ်ပြီး၊ တစ် bucket တွင် address မတူညီသောကြောင့် wake-up ကို မဆွတ်ယူနိုင်မည်။

`ShmParkCtx { table, base_addr }` သည် wait table နှင့် current process ၏ mapping base address ကို bind လုပ်ပြီး၊ `rel_offset` သည် atomic address ကို mapping အတွင်း offset သို့ convert လုပ်သည်။

### Shared Memory Ring နှင့် Paged Structure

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

`ShmSpscRing` နှင့် `ShmMpscRing` ၏ shared region base address သည် နအည်းဆုံး 128 bytes အတိုအခုံ ဖြစ်ရမည်၊ `ShmRingHdr`၊ `ShmProducerLine`၊ `ShmConsumerLine` များသည် offset 0၊ 128၊ 256 တွင် ကိုက်ကွဲ၍ တည်ရှိသည်။ Ring နှစ်ခုနှင့် `ShmPagedSlab` ၏ element type များအားလုံးသည် `Copy` ကို လိုအပ်သည်။

Construction နှင့် Attachment：

- `required_byte_len(cap)` သည် accurate byte count ကို ပြန်ဆန်သည်။
- `init_in_slice` သည် writable slice အတွင်းတွင် initialize လုပ်သည်။
- `unsafe init_raw` သည် raw mapping pointer ပေါ်တွင် initialize လုပ်သည်။
- `unsafe attach_raw` နှင့် `unsafe attach_shm` များသည် initialized mapping ပေါ်တွင် attach လုပ်သည်။ `attach_shm` သည် `hio_trait::ShmRegion` ကို receive လုပ်သည်။

`ShmSpscRing` သည် `try_push`၊ `push_batch`၊ `try_pop`၊ `pop_batch`၊ `len`၊ `is_empty`၊ `is_full`၊ `cap` ကို ပေးဆောင်သည်။ `ShmMpscRing` သည် `try_push`၊ `try_pop`၊ `len`၊ `is_empty`၊ `cap` ကို ပေးဆောင်သည်။

SPSC ring သည် producer နှင့် consumer state ကို isolate လုပ်ပြီး၊ worker process PID တစ်ခုချင်းအတွက် ring တစ်ခုသုံးရန် ကိုက်ညီသည်။ MPSC ring သည် producer များသည် mutual trust ဖြစ်ကြသည်ဟု assume လုပ်သည်။ Producer သည် `tail` ကို claim ပြီး `slot.turn` ကို publish မိမတိုင်မီ crash ဖြစ်ပါက၊ consumer သည် unfinished slot တွင် တားနေမည်။

`ShmPagedSlab` သည် fixed pre-mapped region တွင် slot များကို allocate လုပ်ပြီး၊ `required_byte_len(page_cnt, slot_per_page)`၊ `init_in_slice`၊ `unsafe init_raw`၊ `unsafe attach_raw`၊ `capacity`၊ `alloc`၊ `update`၊ `free`၊ `try_read_snapshot` နှင့် `for_each_live` ကို ပေးဆောင်သည်။

Slot state များကို `TAG_FREE`၊ `TAG_WRITING`၊ `TAG_LIVE`၊ `TAG_RETIRED` ဖင့် mark လုပ်ပြီး၊ generation သည် `GEN_MAX` သို့ ရောက်ပါက permanent retire လုပ်သည်။ `ShmHandle` သည် page number၊ slot number နှင့် generation ကို pack လုပ်ပြီး၊ `new`၊ `page_idx`၊ `slot_idx`၊ `r#gen`၊ `to_u64` နှင့် `from_u64` ကို ပေးဆောင်သည်။

`ShmError` တွင် `BadMagic`၊ `VersionMismatch`၊ `KindMismatch`၊ `LayoutMismatch`၊ `Unaligned`၊ `BufferTooSmall`၊ `InvalidCap` နှင့် `SlabFull` ပါဝင်သည်။ `ShmSlabHdr` နှင့် `ShmSlabSlot` များသည် exported slab header နှင့် slot structure များ ဖြစ်သည်။

## Benchmark Details

${ ./bench/detail.md }
