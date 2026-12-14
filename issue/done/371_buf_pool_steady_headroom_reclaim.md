# 371 BufPool 稳态余量 arena 已被误报为可回收

优先级: P1
批次: R1
前置依赖: 无

## 现象
- 位置：
  - `kernel/buf/src/pool/bucket.rs:207-248`（`ClassBucket::trim`）
  - `kernel/buf/src/pool/bucket.rs:257-263`（`ClassBucket::has_idle_arena`）
  - `kernel/buf/src/pool/bucket.rs:414-420`（`PoolInner::has_reclaim`）
  - `kernel/buf/src/pool/mod.rs:365-367`（`BufPool::has_reclaim`）
- 证据：
  - `ClassBucket::trim` 按 `self.watermark.observe(self.live_block_cnt, now_ns)` 计算保留 arena 下限：
    `target_block.div_ceil(class.block_per_arena()).max(cfg.min_keep_arena())`，在稳态下为活跃块保留约 25% 的余量 arena（仅对其执行一次 `sys::discard_chunk` 并设 `arena.discarded = true`，不 `unmap_arena`）。
  - 但 `ClassBucket::has_idle_arena` 忽略了 `self.watermark.steady_target(self.live_block_cnt)`，仅比较 `cfg.min_keep_arena()`：
    ```rust
    let above_floor = self.live_arena_cnt > cfg.min_keep_arena();
    self.arena_li.iter().any(|arena| {
      !arena.ptr.is_null() && arena.free_mask == full_mask && (!arena.discarded || above_floor)
    })
    ```
  - 算术推演：使用默认 `PoolCfg::new()`（`min_keep_arena == 0`），从 `SizeClass::K1`（`block_per_arena == 64`）分配 65 个块后归还第 65 个块，此时 `live_block_cnt == 64`、`live_arena_cnt == 2`（第 2 张 arena 全空）。经过 2 轮以上 `trim_idle_rss` 后，`ewma >= 16`、`target_block >= 68`、`keep_arena == 2`（稳态收敛 `ewma = 64, steady_target = 80, keep_arena = 2`），`trim` 不再 unmap 第 2 张 arena 并已将其标为 `discarded = true`；但 `has_idle_arena` 因 `above_floor = 2 > 0` 仍恒返回 `true`。
- 影响：与 `#011`（`PagedSlab::has_reclaimable`）相同。`BufPool::reclaim_weak()` 注册到事件循环的 `WeakHookList` 后，`has_dirty_reclaim()` 永远返回 `true`，导致空闲事件循环无法进入无限期休眠，每秒空醒一次并执行 0 次 unmap。

## 目标
- 当全空 arena 属于 `EwmaWatermark` 稳态余量预算且已完成页面丢弃（`discarded == true`）时，`ClassBucket::has_idle_arena` 与 `BufPool::has_reclaim` 返回 `false`；超出稳态预算或尚未丢弃页面的空 arena 仍返回 `true`。
- 公开接口不变。

## 改法
- 在 `kernel/buf/src/pool/bucket.rs` 为 `ClassBucket` 抽取私有函数 `keep_arena_for(target_block: usize, class: SizeClass, cfg: PoolCfg) -> usize`，统一计算 `target_block.div_ceil(class.block_per_arena()).max(cfg.min_keep_arena())`，由 `trim` 与 `has_idle_arena` 共用。
- 在 `ClassBucket::has_idle_arena` 中使用 `Self::keep_arena_for(self.watermark.steady_target(self.live_block_cnt), class, cfg)` 计算 `above_floor = self.live_arena_cnt > keep_arena`，保持只读语义（`steady_target` 不更新 EWMA）。

## 验收
- 在 `kernel/buf/tests/pool.rs` 增加回归测试（受支持释放物理页的宿主平台 `#[cfg(all(any(target_os = "linux", target_os = "macos", windows), not(miri)))]`）：
  - 用 `BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1))` 分配 65 个 `SizeClass::K1` 块并释放第 65 个块（保留前 64 个）。
  - 以 1 秒步进调用 2 轮 `trim_idle_rss` 后，断言 `live_arena_cnt(SizeClass::K1) == 2`、`trim_idle_rss(...) == 0` 且 `!pool.has_reclaim()`。
  - 再释放前 64 个块，断言 `pool.has_reclaim()` 为 `true`；以 1 秒步进最多调用 16 轮 `trim_idle_rss` 后，断言 `live_arena_cnt(SizeClass::K1) == 0` 且 `!pool.has_reclaim()`。
- 执行：
  - `./test.sh -p hio_trait -p hio_buf`
  - `bun tool/miriTest.js -p hio_buf`
  - `bun tool/sliceCheck.js`

标签: buf, pool, reclaim, ewma

## 甄别结论（2026-12-14）

- 成立：`ClassBucket::trim` 用 `EwmaWatermark::observe` 的稳态目标决定保留 arena 数，而 `has_idle_arena` 只比较 `cfg.min_keep_arena()`；默认配置下全空但属于稳态余量的 arena 已 `discarded = true`，`has_reclaim` 仍恒为真，空闲循环无法长眠。与 #011 同型。
- 目标与改法采纳：抽出 `keep_arena_for(target_block, class, cfg)`，`trim` 与 `has_idle_arena` 共用；`has_idle_arena` 用 `steady_target(live_block_cnt)` 计算 `above_floor`，只读不更新 EWMA。
- 与 #372 同属 `hio_buf`，合并一个 lane。

## 完成情况（2026-12-14）

- 实现：抽出 `ClassBucket::keep_arena_for`，`trim` 与 `has_idle_arena` 共用；`has_idle_arena` 用 `steady_target` 计算保留预算，稳态余量且已丢弃页面的空 arena 不再报告可回收。
- 验证：`hio_buf`/`hio_trait` 244 项测试通过，含 65 块稳态回归；clippy 通过。
