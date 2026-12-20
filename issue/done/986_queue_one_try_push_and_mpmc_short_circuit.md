# 986 修复 OneMpsc 与 OneMpmc try_push_one 滞后 tail 误报满环
优先级: P0
批次: R2
前置依赖: 无

## 现象
- `kernel/queue/src/one.rs:257-284`（`OneMpsc::try_push_one`）与 `487-520`（`OneMpmc::try_push_one`）在单次读取 `tail` 与 `head` 后遇到滞后 `tail`（`span < 0` 或 `diff > 0`）直接返回 `Err(item)` 误报满环。
- 同文件的 `try_push_ptr` 已经正确区分滞后 `tail` 与真正满环（`span > 0`），`try_push_one` 存在不对称缺陷。

## 目标
- `OneMpsc::try_push_one` 与 `OneMpmc::try_push_one` 在队列实际未满时绝不因滞后 `tail` 或单次 CAS 竞争误报 `Err(item)`。
- 队列真正已满时保持零自旋 O(1) 立即返回 `Err(item)`。

## 改法
- 对齐 `980` 与同文件 `try_push_ptr`：仅当确认 `span > 0`（`tail` 领先 `head`）或 CAS 失败后新值 `cur > head`（已被竞态者填满单槽）时立即返回 `Err`；其余滞后 `tail` 与瞬态 CAS 失败重载 `tail` 重试。
- 在 `kernel/queue/src/mpmc_ring.rs:72-76` 中将 `inflight_budget == 0 || inflight_spin >= inflight_budget` 短路移到 `tail.load(Acquire)` 之前，避免非阻塞空环多读一次跨核缓存行。

## 验收
- 在 `hio_queue` 新增多线程并发 `OneMpsc`/`OneMpmc` `try_push_one` 压力测试与满槽零自旋边界测试。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_queue`、`bun tool/miriTest.js -p hio_queue`。

标签: queue, one, mpsc, mpmc, correctness
