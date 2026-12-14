# 011 PagedSlab 稳态水位的空页被误报为可回收

优先级: P1
批次: R1
前置依赖: 无

## 甄别结论
- 成立：`kernel/slab/src/paged.rs` 的 `PagedSlab::has_reclaimable` 用 `live_slot_cnt.div_ceil(SLOT_PER_PAGE).max(min_keep_page)` 作为页数下限，`reclaim_idle` 却用 `watermark.observe(...)` 的带 25% 余量目标。稳态下两者最多差一页，判定与回收目标不一致。
- 算术成立：65 个槽依次分配后释放最后一个，`peak = 65`，首轮 `reclaim_idle` 的 `ewma = 16`、`target = 64 + 4 = 68`、`keep_page = 2`，两页都保留；此时 64 个在用槽、2 页，`has_reclaimable` 仍返回 true。
- 参考实现成立：`kernel/slab/src/paged_gen.rs` 的 `has_reclaimable` 已用 `steady_target`，本任务是与它对齐，不是新设计。
- 调用链成立：`kernel/exec/src/exec.rs` 的 `has_dirty_reclaim` 决定 1 Hz 回收与休眠截止时间；`kernel/uring/src/uring/lifecycle.rs`、`kernel/win/src/iocp/pump.rs`、`kernel/fsblock/src/pool/state.rs`、`kernel/bare/src/driver/slot.rs` 都经 `hio_slab::idle` 使用该判定。
- 修订：原文行号已漂移，改为按符号定位；结论与改法不变。

## 现象
- `has_reclaimable` 只按 `live_slot_cnt` 计算下限，忽略了 EWMA 为峰值预留的 25% 余量。
- 以 `with_min_keep_page(0)` 或 `(1)` 为例：64 个槽保持占用、第二页全空时，`reclaim_idle` 认为目标为 2 页而不释放，`has_reclaimable` 却一直报告可回收。
- 没有其他定时任务的驱动会每秒进入一次回收，每次释放 0 页并重新扫描目录，空闲时无法长期休眠。

## 目标
- 当全空页属于稳态水位预算时，`has_reclaimable` 返回 false，驱动可以无限期休眠。
- 高峰后超出稳态预算的空页仍返回 true，回收照常发生。
- 公开接口不变。

## 改法
- 在 `kernel/slab/src/paged.rs` 用 `self.watermark.steady_target(self.live_slot_cnt)` 计算页数下限，再 `div_ceil(SLOT_PER_PAGE)` 并与 `min_keep_page` 取大，保留原有“全空页”扫描。
- 把 `reclaim_idle` 与 `has_reclaimable` 共用的“目标槽位到保留页数”换算抽成私有函数，避免两处再次分叉。
- 保留 `has_reclaimable` 的只读语义：`steady_target` 是 `const fn`，不更新 EWMA。

## 验收
- 在 `kernel/slab/tests/paged.rs` 增加 `steady_watermark_hides_headroom_pages`：
  - 对 `with_min_keep_page(0)` 与 `with_min_keep_page(1)` 各建一张表，依次 `alloc` 65 个槽，释放第 65 个键对应的槽。
  - `reclaim_idle(1_000_000_000)` 必须返回 0，`live_page_cnt() == 2`，且 `!has_reclaimable()`。
  - 再释放前 64 个槽，`has_reclaimable()` 必须为 true；以 1 秒步进反复调用 `reclaim_idle`（最多 16 轮），最终 `live_page_cnt()` 等于 `min_keep_page`，且 `!has_reclaimable()`。
- 既有用例 `min_keep_page_keeps_an_idle_page_clean`、`has_reclaimable_tracks_idle_pages_above_floor`、`generation_cycles_across_the_cap_without_page_growth` 必须继续通过。
- 运行 `./test.sh -p hio_trait -p hio_slab -p hio_fsblock -p hio_exec`、`bun tool/miriTest.js -p hio_slab`、`bun tool/sliceCheck.js`。

标签: slab, reclaim, ewma
