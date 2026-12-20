# 980 修复 TurnRing::push 在单探针模式下因 CAS 竞争误报满环
优先级: P0
批次: R2, R9
前置依赖: 无

## 现象
- `kernel/queue/src/turn_ring.rs:174-212` 中 `TurnRing::push(src, single_probe: bool)` 在 `single_probe = true`（由 `MpscRing::try_push_one` 与 `MpmcRing::try_push_one` 传入，供 `kernel/chan/src/block_tx.rs:36` 的 `try_send_shared` 与 `send_batch_iter` 调用）遇到多生产者 `tail` CAS 竞争（`Err(cur)`）或滞后 `tail`（`diff > 0`）时立即返回 `false`。
- 这导致 `MAsyncTx::try_send` 与 `MTx::try_send` 在 65,536 槽位几乎为空的环上仍会高频误报 `TrySendErr::Full`。该缺陷已在 AnyDB 8 核 YCSB 压测中稳定复现，每 10 万次插入误报 12 次 `usage queue full`。
- 同包消费者侧 `MpmcRing::try_claim_head(spin_budget: u32)`（`kernel/queue/src/mpmc_ring.rs:88-111`）在 `spin_budget == 0` 时已经正确区分「CAS 竞争/滞后需重试」与「确认空环直接返回 `None`」，生产者侧存在明显不对称缺陷。

## 目标
- 让 `MpscRing` 与 `MpmcRing` 的非阻塞 `try_send` / `try_push_one` 在环未满时绝不因 CAS 竞争或滞后 `tail` 误报 `TrySendErr::Full`。
- 环真正写满（`diff < 0` 且确认容量耗尽）时，保持零自旋 O(1) 立即返回 `Full`，不退化为阻塞自旋。

## 改法
- 删除 `TurnRing::push` 的 `single_probe: bool` 参数，对齐 `MpmcRing::try_claim_head(spin_budget: u32)` 改为 `inflight_budget: u32`：`try_push_ptr` 传入 `self.full_spin.load(Ordering::Relaxed)`，`try_push_one` 传入 `0`。
- `diff == 0` 的 CAS 失败（`Err(cur)`）与 `diff > 0`（滞后 `tail`）始终进入重试，绝不因竞争返回 `false`。
- 仅当 `diff < 0` 且满足 `inflight_budget == 0 || head.wrapping_add(self.lap.lap_span()) == tail || inflight_spin >= inflight_budget` 时立即返回 `false`。
- 同步更新 `MpscRing` 与 `MpmcRing` 对应调用点及内部注释，不保留旧参数或兼容封装。

## 验收
- 在 `hio_queue` 与 `hio_chan` 新增 8 线程并发 `try_send` 压力单测（总消息数小于环容量，无消费者排空，断言零 `TrySendErr::Full`）。
- 覆盖满环立即返回 `Full` 的边界用例，验证零自旋退化。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_queue -p hio_chan`、`bun tool/miriTest.js -p hio_queue -p hio_chan`。
- 开发期在 AnyDB 切换本地路径依赖联调验证 `usage queue full` 清零后，按 DAG 顺序 `cargo publish` 发布新版 `hio_queue` 与 `hio_chan`。

标签: queue, chan, mpsc, mpmc, correctness
