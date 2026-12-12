# hio_queue

hio 執行時的無鎖佇列與跨行程共享記憶體元件。它提供有界環、容量 1 交接、無界分段佇列、侵入式鏈結串列，以及共享記憶體映射上的環與分頁 slab。喚醒側提供三態旗標、拓撲感知退避、行程內位址等待，以及跨行程 futex 與 wait-on-address 驅動。

佇列只使用原子操作與平台系統呼叫，不持有全域鎖。行程內的環、單槽與分段佇列統一落到 `RawQueue` 介面，選擇器與等待邏輯無需區分具體佇列類型。

## 效能評測

${ ./bench.md }

## 核心特點

- 快取行隔離：`CachePad` 按目標架構的快取行對齊（x86_64、aarch64、arm64ec、powerpc64 為 128 位元組），生產者與消費者游標分處不同行，避免偽共享。
- 有界環：`SpscRing`、`MpscRing`、`MpmcRing` 的槽陣列按邏輯容量配置，票號跳過每圈未使用的尾部位置，生產者在快路徑上不讀取消費者游標。`SpscRing` 與 `LazySpscRing` 支援批次推入與取出，`MpscRing` 支援批次取出；`LazySpscRing` 在首次寫入前不配置槽記憶體。
- 單槽交接：`OneSpsc` 使用單槽與原子狀態字，`OneMpsc`、`OneMpmc` 使用雙槽與票號；邏輯容量固定為 1，儲存內嵌，不配置堆積記憶體。
- 分段佇列：`SpscSeg`、`MpscSeg`、`MpmcSeg` 的容量無上限。SPSC 與 MPSC 的區塊為 128 槽，MPMC 的區塊為 63 槽；讀完的區塊進入備用池，穩定狀態下不反覆呼叫配置器。MPMC 的每個槽帶 `WRITE`、`READ`、`DESTROY` 狀態，由最後一個讀者回收整個區塊；生產者用 CAS 認領票號，最後一個可用槽的生產者在寫值前安裝後繼區塊，消費者只取已發佈槽，因此慢生產者尋找區塊時不會跨過已被回收的區塊。無界 MPMC 另有按生產者執行緒分道的 `MpmcShardSeg`：16 條獨立 `MpmcSeg` 車道各自保留整套回收協定，生產者與消費者不再爭用同一條票號行；消費者按 `used` 位圖只掃描用過的車道。分片車道按需安裝、每條只快取 1 / 2 個備用區塊，空通道的 `MpscShardSeg` / `MpmcShardSeg` 約 1.2 KB / 0.9 KB（`u64` 酬載），單車道 `SegFifo` 約 2.0 KB / 1.4 KB；未使用車道不配置訊息區塊，每條使用車道在首次傳送時才配置車道外殼與第一塊（`u64` 下外殼 512 位元組、區塊 2072 / 1024 位元組）。
- 侵入式 MPSC：`IntrusiveMpsc` 將 `MpscNode` 嵌入業務物件，入列為一次 `swap`，出列回傳 `PopRes::Item`、`PopRes::Empty` 或 `PopRes::Busy`，`drain_batch` 按批次處理節點。
- 喚醒旗標：`AwakeFlag` 維護 `IDLE`、`NOTIFIED`、`AWAKE` 三態；`mark_notified` 在目標已醒時直接回傳，發現別人的喚醒仍在途時先等待認領落定，撤回則重新認領並發起系統呼叫，`reset_to_idle` 回傳與入睡競爭的喚醒，避免遺失喚醒。
- 統一睡眠門：`SleepGate` 把門控狀態、快取行填充與 `light_barrier` / `heavy_barrier` 配對收在一處，供選擇器、執行時核心與 UI 迴圈共用。狀態為 `IDLE`、`ARMED`、`PENDING`、`SIGNALED`：認領後先停在 `PENDING`，喚醒成功才置 `SIGNALED`，失敗退回 `ARMED`，因此看到在途認領的一方會等它落定，而不是把未送達的喚醒當成已通知。`AwakeFlag` 在喚醒失敗時撤回 `NOTIFIED` 位元，重試才不會被自己上一次的標記擋住。
- 一次性交接：`oneshot` 用一次 `fetch_or` 發佈值與喚醒，接收端單次讀取即可取走；支援阻塞、非同步、逾時與取消。
- 退避與停車：`Backoff` 與 `BackoffCfg` 按自旋、讓出兩級預算推進，預設值按架構與可用 CPU 數選擇，`set_cfg` 可覆寫全域配置。`park` 模組提供行程內 `wait`、`wait_timeout`、`wake_one`、`wake_all`，以及配對非對稱屏障的 `Doorbell`。
- 原始佇列介面：`RawQueue` 統一推入、取出、長度與容量查詢；`RawSelectQueue` 用 `try_select` 取 token、`read_token` 移動元素，MPMC 實作在 select 階段佔槽。
- 共享記憶體標頭的配置指紋由本機 FNV-1a 計算，共享環與 slab 不使用雜湊函式庫；`ihash` 只用於 Windows 命名信號量等待表快取。
- 跨行程等待：`OsSharedPark` 實作 [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) 的 `SharedPark`，macOS 使用 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 與單調時鐘截止時間。`ShmParkTable` 與 `ShmParkCtx` 將等待計數表放入共享映射，並按映射基底位址換算偏移。
- 共享記憶體環與 slab：`ShmSpscRing`、`ShmMpscRing` 把內部指標表示為相對映射基底位址的位元組偏移，可在不同行程的不同虛擬位址上附加；`ShmPagedSlab` 用固定頁、位圖與代際 seqlock 提供快照讀取。

## 功能門控

| 功能名稱    | 連帶開啟                          | 新增能力                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`、`shm`                      | 同時開啟下列兩項                                                                                                     |
| `std`     | `hio_trait/std`、`thiserror?/std`、`libc`、`ihash`（僅 Windows） | 行程內位址等待與門鈴（`park`、`Doorbell`、`OsSharedPark`）、一次性交接 `Oneshot`、`ShmError` 到 `std::io::Error` 的轉換，以及按 CPU 數偵測退避配置；Windows 目標的命名信號量等待表使用 `ihash` |
| `shm`     | 引入 `thiserror` | `ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmError`、`ShmSlabHdr` 與 `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` 常數 |

關閉 `std`（`--no-default-features`）時整個套件以 `#![no_std]` + `alloc` 編譯：行程內環、單槽佇列、分段佇列、侵入式 MPSC、`Backoff`、`AwakeFlag` 與 `ShmParkTable`/`ShmParkCtx` 仍可用，退避的讓出階段退化為 `core::hint::spin_loop()`，屏障走純硬體 `fence`；`park`、`Doorbell`、`OsSharedPark` 與 `std::io::Error` 轉換被移除。再關閉 `shm` 還會移除共享記憶體環、共享記憶體 slab、`ShmError` 與 `thiserror` 依賴，此時依賴樹中不含 `std`、`libc` 與 `windows-sys`。

## 檔案配置

只有外部按路徑參考的實作保留 `pub mod`（`backoff`、`barrier`、`park`、`spin_stats`）；其餘模組私有，公開項目統一從 crate 根扁平匯出。

- `src/lib.rs`：模組宣告、功能門控與公開匯出。
- `src/raw.rs`：`RawQueue` 與 `RawSelectQueue` trait。
- `src/pad.rs`：快取行對齊包裝 `CachePad`。
- `src/lap.rs`：有界環的票號運算與槽位映射。
- `src/spsc_ring.rs`：有界 SPSC 環與惰性配置變體。
- `src/mpsc_ring.rs`：有界 MPSC 環。
- `src/mpmc_ring.rs`：有界 MPMC 環。
- `src/one.rs`：容量 1 的 SPSC、MPSC、MPMC 佇列。
- `src/seg_spsc.rs`：無界 SPSC 分段佇列。
- `src/seg_mpsc.rs`：無界 MPSC 分段佇列，單一票號鏈，跨生產者全域 FIFO。
- `src/seg_shard.rs`：MPSC 與 MPMC 分道佇列共用的車道機制：執行緒車道快取、16 槽惰性安裝表、首次安裝競爭、備用區塊回收、位圖掃描與銷毀（`std` 功能）。
- `src/seg_mpsc_shard.rs`：無界 MPSC 的按生產者執行緒分道變體，16 條獨立 `MpscSeg` 車道，同一執行緒內 FIFO、跨執行緒無序（`std` 功能）。
- `src/seg_mpmc.rs`：無界 MPMC 分段佇列，單一票號鏈，跨生產者全域 FIFO。
- `src/seg_mpmc_shard.rs`：無界 MPMC 的按生產者執行緒分道變體，16 條獨立 `MpmcSeg` 車道，消費者掃描全部車道；同一執行緒內 FIFO、跨執行緒無序（`std` 功能）。
- `src/intrusive.rs`：侵入式 MPSC 佇列與節點。
- `src/awake.rs`：三態喚醒旗標。
- `src/sleep_gate.rs`：睡眠門 `SleepGate`，含在途認領態 `PENDING`。
- `src/oneshot.rs`：一次性單值交接 `OneshotTx`、`OneshotRx` 與 `oneshot`（`std` 功能）。
- `src/backoff.rs`：自旋與讓出退避。
- `src/park.rs`：行程內位址等待、喚醒與門鈴（`std` 功能）。
- `src/barrier.rs`：喚醒邊界的記憶體屏障。`light_barrier` / `heavy_barrier` 構成非對稱配對（Linux 註冊 expedited `membarrier` 時熱路徑零硬體柵欄，Windows 走 `compiler_fence` + 冷路徑 `FlushProcessWriteBuffers`），`sc_fence` 是對稱 SC 協定的單一硬柵欄，`light_barrier_free` 回報本機非對稱協定的輕半段是否免硬體柵欄（呼叫方據此在兩種協定間選邊）。
- `src/park_shared.rs`：跨行程 `SharedPark` 驅動（`std` 功能）與無 `std` 可用的共享等待表。
- `src/shm_ring.rs`：共享記憶體 SPSC 與 MPSC 環（`shm` 功能）。
- `src/shm_slab.rs`：共享記憶體分頁 slab（`shm` 功能）。
- `src/error.rs`：`ShmError`（`shm` 功能）。

## 使用與介面

行程內的環、單槽與分段佇列都實作 `hio_queue::RawQueue`。匯入 trait 後使用 `try_push` 與 `try_pop`。`LazySpscRing` 只實作 `RawQueue`；其餘有界環、單槽佇列與分段佇列同時實作 `RawSelectQueue`，供選擇器做兩階段取數。

### 有界環

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)`、`MpmcRing::new(cap)` 建立邏輯容量為 `cap` 的佇列。

`SpscRing` 與 `LazySpscRing` 提供 `push_batch` 與 `pop_batch`，`MpscRing` 提供 `pop_batch`。`LazySpscRing` 在第一次寫入前不配置槽陣列，`is_allocated` 回報該狀態。

`MpscRing` 與 `MpmcRing` 用 `Release` 槽戳發佈元素並配非對稱屏障（生產者輕屏障、停駐側重屏障），與選擇器的空佇列探測配對；`MpscRing` 的消費端只寫自己的快取字，不做 CAS。

### 單槽交接與分段佇列

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()`、`OneMpmc::new()` 不接收容量，邏輯容量固定為 1，狀態與槽內嵌在結構體中。

`SpscSeg::new()`、`MpscSeg::new()`、`MpmcSeg::new()` 建立無界佇列。`push` 不回傳失敗；`trim_spare` 釋放備用池中的區塊並回傳數量。三類佇列的備用區塊數分別為 1、8、4。

### 侵入式佇列

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node 獨佔且位址在出列前保持有效
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` 在堆積上配置一個 stub 節點。`push` 以一次 `swap` 鏈結節點；`try_pop` 在生產者尚未完成鏈結時回傳 `PopRes::Busy`，`drain_batch(limit, on_item)` 對 `Busy` 自旋，並在單消費者約束下批次出列後回傳數量。

### 喚醒、退避與停車

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// 傳送方：目標已醒時回傳 true，無需系統呼叫；在途喚醒未落定則自行發起系統呼叫
let already_awake = flag.mark_notified();
// 目標迴圈：發佈 IDLE，回傳是否存在與之競爭的喚醒
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag` 的 `new` 回傳 `AWAKE` 狀態；`set_awake` 清除待處理通知，`reset_to_idle` 在入睡前發佈 `IDLE`。`mark_notified` 記錄喚醒並回報本次是否需要系統呼叫：目標清醒時回傳真；只有 `NOTIFIED` 位元時表示另一傳送方的呼叫仍在途，先有界自旋讓出等待它落定，若目標轉為 `AWAKE` 則視為已送達，若認領被撤回則重新認領並回傳假，由呼叫方發起系統呼叫。

`BackoffCfg::new(spin_limit, yield_limit)` 指定預算；`Backoff::new` 使用目前全域配置，`with_cfg` 使用明確配置，`with_profile` 接收 `HardwareProfile` 推導出的自旋與讓出深度，`for_selector_wait` 用於選擇器阻塞等待。`spin`、`snooze`、`yield_now` 推進序列，`is_done` 回報預算耗盡，`reset` 重新開始。`set_cfg` 覆寫行程級配置，`active_cfg` 回傳生效配置。

`hio_queue::park` 模組的 `wait`、`wait_timeout`、`wake_one`、`wake_all` 操作 `AtomicU32`。`Doorbell` 提供 `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` 與 `park_until`。

### 原始佇列介面

`RawQueue` 定義 `Item` 與 `IS_BOUNDED`，並提供以下方法：

- `unsafe try_push_ptr`：從指標移動一個元素，成功時所有權轉移給佇列。
- `try_push`、`try_push_one`：按值推入，失敗時回傳原值。`try_push_one` 只探測一次：滿環立即失敗，不執行阻塞傳送端的滿環寬限自旋，供非同步傳送與 `try_send` 自行掌握重試預算。
- `try_pop`、`try_pop_final`、`try_pop_cached`：取出元素；後兩者供等待與選擇路徑複查。
- `len`、`cap`、`is_empty`、`is_full`：查詢長度與容量，無界佇列的 `cap` 回傳 `None`。

`RawSelectQueue` 增加 `Token` 與 `CLAIM_ON_SELECT`，並提供：

- `try_select`：嘗試選取下一個可讀元素並回傳 token；`CLAIM_ON_SELECT` 為 true 時同時佔槽。
- `unsafe read_token`：按 token 移出元素。
- `unsafe drop_token`：丟棄未讀取的佔槽 token；`CLAIM_ON_SELECT` 為 true 時需要呼叫。

`MpmcRing`、`OneMpmc` 與 `MpmcSeg` 的 `CLAIM_ON_SELECT` 為 true，其餘實作為 false。

`CachePad<T>` 將值按快取行對齊，`CachePad::new` 建構，`into_inner` 取出內部值。

### 跨行程等待

`OsSharedPark` 實作 `hio_trait::SharedPark` 的 `wait_u32`、`wake_one` 與 `wake_all`。macOS 透過 `dlsym` 解析 `os_sync_wait_on_address`，Linux 使用 `FUTEX_WAIT_BITSET` 與單調時鐘截止時間，Miri 使用行程內表；其他系統回傳 `Unsupported`。

`ShmParkTable<BUCKET>` 是位於共享區標頭的等待計數表，含 `magic`、`region_hash` 與 `wait_cnt_li`，`init_in_place(region_hash)` 完成初始化。每個桶的字把輪轉 epoch 放在高 16 位元、目前 epoch 的等待計數放在低 16 位元，`waiter_epoch` 與 `waiter_count` 分別讀取兩半，`pack_waiter(epoch, cnt)` 按該配置打包。Windows 的跨行程等待按 `epoch & 15` 輪轉 16 個命名信號量，同一桶內不同位址不會互相竊取喚醒。

`ShmParkCtx { table, base_addr }` 繫結等待表與目前行程的映射基底位址，`rel_offset` 把原子位址換算為映射內偏移。

### 共享記憶體環與分頁結構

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

`ShmSpscRing` 與 `ShmMpscRing` 的共享區基底位址至少按 128 位元組對齊，`ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` 分別位於偏移 0、128、256。兩個環與 `ShmPagedSlab` 的元素類型都要求 `Copy`。

建構與附加：

- `required_byte_len(cap)` 回傳精確位元組數。
- `init_in_slice` 在可寫切片內初始化。
- `unsafe init_raw` 在原始映射指標上初始化。
- `unsafe attach_raw` 與 `unsafe attach_shm` 在已初始化映射上附加；`attach_shm` 接收 `hio_trait::ShmRegion`。

`ShmSpscRing` 提供 `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full`、`cap`。`ShmMpscRing` 提供 `try_push`、`try_pop`、`len`、`is_empty`、`cap`。

SPSC 環隔離生產者與消費者狀態，適合每個工作行程 PID 使用一個環。MPSC 環假定生產者互信：生產者在認領 `tail` 後、發佈 `slot.turn` 前當機時，消費者會停在該未完成槽。

`ShmPagedSlab` 在固定預映射區內配置槽，提供 `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` 與 `for_each_live`。

槽狀態由 `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` 標記，代際達到 `GEN_MAX` 後永久退休。`ShmHandle` 打包頁號、槽號與代際，提供 `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` 與 `from_u64`。

`ShmError` 包含 `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` 與 `SlabFull`。`ShmSlabHdr` 與 `ShmSlabSlot` 是匯出的 slab 標頭與槽結構。

## 效能評測明細

${ ./bench/detail.md }
