# 600 CoreContext::next_slab_reclaim_ns 与 ReclaimHookList 在 u64::MAX 时钟下使用 saturating_add 导致忙等死循环
优先级: P1
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/queue/ctx.rs:411-419`（`CoreContext::next_slab_reclaim_ns`）
  - `kernel/exec/src/timer/reclaim.rs:345-369`（`ReclaimHookList::next_reclaim_ns`、`ReclaimHookList::run_due`）
  - 对照实现：`kernel/exec/src/queue/ctx.rs:479-489`（`run_slab_reclaim`）、`kernel/exec/src/exec.rs:581-589, 748-771`（`advance_and_reclaim`、`block_on`）、`kernel/exec/src/step.rs:83-87`（`poll_step`）
- 证据：
  - `exec.rs:581-583`、`exec.rs:746-749`、`step.rs:84` 与 `ctx.rs:481` 均使用 `checked_add(RECLAIM_INTERVAL_NS)`，将时钟接近/到达 `u64::MAX` 时的溢出显式语义定义为“无下一回收周期（`None` / 不再到期）”。
  - 但 `CoreContext::next_slab_reclaim_ns`（`ctx.rs:417`）与 `ReclaimHookList::next_reclaim_ns`（`reclaim.rs:353`）使用 `.saturating_add(RECLAIM_INTERVAL_NS)`，且 `ReclaimHookList::run_due`（`reclaim.rs:363`）同样使用 `.saturating_add(RECLAIM_INTERVAL_NS)`：
    ```rust
    pub fn next_slab_reclaim_ns(&self) -> Option<u64> {
      TaskSlab::has_cached().then(|| {
        self.inner().slab_reclaim_ns.get().saturating_add(RECLAIM_INTERVAL_NS)
      })
    }
    ```
    ```rust
    pub(crate) fn next_reclaim_ns(&self) -> Option<u64> {
      if !self.has_active() {
        return None;
      }
      Some(self.last_reclaim_ns.get().saturating_add(RECLAIM_INTERVAL_NS))
    }

    pub(crate) fn run_due(&self, now_ns: u64) -> usize {
      if now_ns < self.last_reclaim_ns.get().saturating_add(RECLAIM_INTERVAL_NS) {
        return 0;
      }
      self.last_reclaim_ns.set(now_ns);
      self.tbl.for_each_live(|hook| hook.on_reclaim(now_ns))
    }
    ```
- 影响：
  - 当使用自定义 `Clock` 将时钟推进到 `u64::MAX`（或从接近 `u64::MAX` 起步）且存在缓存任务块或活跃 `ReclaimHook` 时：
    - `next_slab_reclaim_ns()` / `next_reclaim_ns()` 返回 `Some(u64::MAX)`，而 `block_on`（`exec.rs:759-771`）计算 `timeout = Some(Duration::ZERO)` 并执行 `continue`，导致执行器永不进入 `submit_wait` 休眠而在用户态无限空转；
    - `run_due(u64::MAX)` 因 `u64::MAX < u64::MAX` 为 `false`，每轮都在无时间推进的情况下重复触发全部回收钩子；
    - `poll_step`（`step.rs:79-91`）在空闲且到达时间上限时仍返回 `next_reclaim_deadline_ns: Some(u64::MAX)` 而非 `None`。

## 目标
- `next_slab_reclaim_ns`、`ReclaimHookList::next_reclaim_ns` 与 `ReclaimHookList::run_due` 与 `exec.rs` / `step.rs` / `run_slab_reclaim` 统一采用 `checked_add(RECLAIM_INTERVAL_NS)` 语义：区间溢出 `u64::MAX` 时视为不再有下次回收截止时间，执行器可正常停泊且不重复触发钩子。

## 改法
- `kernel/exec/src/queue/ctx.rs:411-419`：`next_slab_reclaim_ns` 改为：
  ```rust
  TaskSlab::has_cached()
    .then(|| self.inner().slab_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS))
    .flatten()
  ```
- `kernel/exec/src/timer/reclaim.rs:345-369`：
  - `ReclaimHookList::next_reclaim_ns` 在 `self.has_active()` 为真时返回 `self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS)`；
  - `ReclaimHookList::run_due` 改为 `let Some(due) = self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS) else { return 0; }; if now_ns < due { return 0; }`。

## 验收
- 在 `kernel/exec/tests/unit/reclaim.rs`（或 `kernel/exec/tests/exec.rs`）补充测试：以 `u64::MAX` 附近时钟启动 `CoreContext` / `Executor::with_clock`，在同时存在活跃 `ReclaimHook` 与缓存任务块时验证 `next_reclaim_ns()`、`next_slab_reclaim_ns()` 为 `None`、`advance_time(u64::MAX).reclaimed == 0`、`poll_step` 返回 `next_reclaim_deadline_ns == None`，且 `block_on` 可正常进入一次 `submit_wait(None)` 而非死循环。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, reclaim, timer, overflow

## 甄别结论

核对成立：三处均用 `saturating_add`，时钟到 `u64::MAX` 时返回 `Some(u64::MAX)` 导致 `block_on` 零超时空转、`run_due` 每轮重复触发；同文件其余路径已用 `checked_add` 定义“无下一周期”。

## 完成情况

- 已修复：
  - `kernel/exec/src/queue/ctx.rs::next_slab_reclaim_ns` 改为 `checked_add(RECLAIM_INTERVAL_NS)`，溢出返回 `None`；`has_cached()` 改为提前返回，语义不变。
  - `kernel/exec/src/timer/reclaim.rs::next_reclaim_ns` 改为 `checked_add`；`run_due` 先求 `checked_add` 的到期时间，溢出直接返回 `0`，不再触发钩子。
- 与 `exec.rs::advance_and_reclaim`/`block_on`、`step.rs::poll_step`、`run_slab_reclaim` 的“无下一回收周期”语义统一：时钟到 `u64::MAX` 时查询返回 `None`、每轮 `reclaimed == 0`，执行器可正常停泊。
- 新增测试：
  - `kernel/exec/tests/unit/reclaim.rs::saturated_clock_has_no_reclaim_deadline`：`last_reclaim_ns` 距 `u64::MAX` 不足一个区间时 `next_reclaim_ns() == None`、`run_due(u64::MAX) == 0`、`advance_time(u64::MAX).reclaimed == 0`；距 `u64::MAX` 正好一个区间时仍返回 `Some(u64::MAX)`。
  - `kernel/exec/tests/unit/slab.rs::saturated_clock_slab_reclaim_has_no_deadline`：存在缓存任务块且时钟为 `u64::MAX` 时，`next_slab_reclaim_ns()` 与 `next_wakeup_ns()` 均为 `None`；差一个区间时返回 `Some(u64::MAX)`。
- 验证：
  - `cargo test -p hio_exec --all-features`：全部通过（lib 60、各集成测试均 0 失败）。
  - `cargo +nightly clippy -p hio_exec --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths`：无警告。
- 文档：`kernel/exec/i18n/zh/README.md` 补充 `next_slab_reclaim_ns` 溢出返回 `None` 与回收节拍在 `u64::MAX` 无下一拍的说明。
- 风险：低。仅影响区间加法溢出分支，未到 `u64::MAX` 时行为完全不变；溢出后不再周期性回收，只会出现在该极值时钟下。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
