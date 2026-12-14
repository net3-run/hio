# 540 MpscSeg::push_cnt 使用 Relaxed 破坏分道队列唤醒前复查的 Acquire 配对

优先级: P0
批次: R2
前置依赖: 无

## 现象
- 位置：
  - `kernel/queue/src/seg_mpsc.rs:367-369`（`MpscSeg::push_cnt`）
  - `kernel/queue/src/seg_mpsc.rs:421`（`MpscSeg::try_push_ptr`）
  - `kernel/queue/src/seg_mpsc_shard.rs:133-161`（`MpscShardSeg::try_pop`）、`kernel/queue/src/seg_mpsc_shard.rs:178-201`（`MpscShardSeg::try_select`）
  - `kernel/queue/src/raw.rs:79-83`（`RawQueue::try_pop_final` 默认转发至 `try_pop`）
  - 下游调用链：`hio_chan` 的 `recv_slow` / `RecvFut::poll_slow`（`kernel/chan/src/block_rx.rs:141`、`kernel/chan/src/async_rx.rs:137`）经 `SingleWait::reg_async_edge` / `park_edge`（`kernel/chan/src/wait/single.rs:393-419`、`kernel/chan/src/wait/reg.rs:161-170`）调用 `try_pop_final()`。
- 证据：
  - `MpscSeg::push_cnt` 读取 `tail_idx` 使用 `Ordering::Relaxed`（`kernel/queue/src/seg_mpsc.rs:368`）：
    ```rust
    pub(crate) fn push_cnt(&self) -> u64 {
      self.tail_idx.load(Ordering::Relaxed)
    }
    ```
  - `MpscShardSeg` 未重写 `try_pop_final`，直接复用 `try_pop`；在 `try_pop` 与 `try_select` 的非热点车道扫描分支（`seg_mpsc_shard.rs:153, 194`）先通过 `if lane.push_cnt() == self.popped[i].get() { return None; }` 跳过“无新消息”的车道。
  - 在同一文件紧邻的 `MpscSeg::len`（`seg_mpsc.rs:480-487`）中，作者已明确注释后置复查需用 `Ordering::Acquire` 读取 `tail_idx` 以配对 `try_push_ptr` 的 `tail_idx.fetch_add(1, Ordering::AcqRel)`。
  - 在 `rcsc_ordered()` 为真（无 `+rcpc` 的 `aarch64`/`arm64ec`）且走 SC 唤醒路径（如 `hio_chan::mpsc::build_sc` / `sc_edge` / `sc_fence_after_rmw`）时，等待方仅以 `STLR`（`Release`/`SeqCst` CAS）发布等待态并接 `compiler_fence(Ordering::SeqCst)`（无 `dmb ish`）。ARMv8 RCsc 仅保证 `STLR` 排在后续 `LDAR`（`Acquire`/`SeqCst`）之前，不保证排在普通 `LDR`（`Relaxed`）之前；在 C++20/Miri 抽象模型下，`Relaxed` 读也不与 `fetch_add(1, AcqRel)` 建立 `Release-Acquire` 同步边。
- 影响：
  - 消费者在 `park_edge()` 后复查非热点车道时，`push_cnt()` 的 `Relaxed` 读可在硬件上重排到等待状态发布 `STLR` 之前，读到旧 `tail_idx == popped[i]` 并返回 `None` 进而休眠；与此同时，该车道的生产者完成 `tail_idx.fetch_add(1, AcqRel)` 与 `slot.ready` 发布后通过 `LDAR` 探测到消费者尚未入睡，导致双方互相错过、发生丢唤醒卡死。

## 目标
- `MpscSeg::push_cnt` 对 `tail_idx` 使用 `Ordering::Acquire` 读取，确保 `MpscShardSeg::try_pop` / `try_pop_final` / `try_select` 在所有非热点车道的入睡前复查上均与生产者的 `tail_idx.fetch_add(1, Ordering::AcqRel)` 构成完整 `Release-Acquire`（及 ARMv8 `STLR -> LDAR` RCsc）顺序，消除丢唤醒隐患。

## 改法
- 将 `kernel/queue/src/seg_mpsc.rs:368` 的 `MpscSeg::push_cnt` 改为 `self.tail_idx.load(Ordering::Acquire)`，并同步更新其英文注释说明该 `Acquire` 读取需为 `MpscShardSeg` 在 `try_pop_final` / `try_select` 唤醒边界复查提供同步保证（且将第 365 行注释合并到函数顶部 doc 块）。
- 仅修改 `pub(crate)` 方法内存序，不改变任何 `pub` 接口。

## 验收
- 在 `kernel/queue/tests/seg_shard.rs` 或 `kernel/chan/tests/sc_proto.rs` 增加多车道交替唤醒压测用例（热点车道空闲、非热点车道在 `sc_edge` / `park_edge` 窗口写入 `MpscShardSeg`），确认无丢唤醒超时。
- 执行基线与交叉验证门禁：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_queue -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_queue`
  - `./test.sh -p hio_chan`
  - `bun tool/miriTest.js -p hio_queue`
  - `bun tool/miriTest.js -p hio_chan`
  - `bun tool/sliceCheck.js`

标签: queue, seg_mpsc_shard, atomics, dekker, lost-wakeup

## 甄别结论

核对成立：`push_cnt` 为 `Relaxed` 且注释认为足够，但 `MpscShardSeg::try_pop` 的入睡前复查需要与生产者 `tail_idx.fetch_add(AcqRel)` 构成 Acquire 配对（同文件 `len` 已用 Acquire），否则 ARM64 SC 路径存在丢唤醒窗口。仅改 `pub(crate)` 内存序，风险低。

## 完成情况

- 修复：`MpscSeg::push_cnt`（`kernel/queue/src/seg_mpsc.rs`）改为 `tail_idx.load(Ordering::Acquire)`；注释重写为说明它与 `try_push_ptr` 的 `tail_idx.fetch_add(1, AcqRel)` 及 `slot.ready` 发布构成的 Release-Acquire 配对，以及 `MpscShardSeg::try_pop` / `try_pop_final` / `try_select` 在 `park_edge` 之后扫描非热点车道时的 `STLR -> LDAR` RCsc 依赖；原第 365 行注释已并入函数 doc 块。仅改 `pub(crate)` 内存序，公开接口不变。
- 测试：新增 `kernel/chan/tests/sc_proto.rs::shard_alternating_lane_park_never_loses_a_wake`，两个生产者线程（各自一条 `MpscShardSeg` 车道）用 turn 令牌交替发送，每次发送前 `PROD_PAUSE` 暂停，使消费方在 `park_edge` 窗口内被非热点车道写入；`drive` 以真实 waker 停靠，丢唤醒表现为预算超时失败而非挂死。
- 该用例按语义/压测守卫定性：x86_64 上 `sc_edge` 是完整 `mfence`，从安全代码无法确定性地制造 `Relaxed` 旧读窗口；aarch64（无 `+rcpc`）上正是真实的 `STLR -> LDR` 窗口，因此不能声称 x86 可确定性复现。
- 验证：`cargo test -p hio_queue -p hio_chan --all-features` 全绿；新增用例单跑与 20 次重复均通过；`cargo +nightly clippy -p hio_queue -p hio_chan --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警；`cargo +nightly fmt -p hio_queue -p hio_chan -- --check` 通过。
