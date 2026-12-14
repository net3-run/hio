# 780 poll_task 在 complete_pending 前析构 CurTaskGuard 导致 Group-0 环快路径自重排丢失 vruntime 额度
优先级: P2
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/task/vtable.rs:233-265`（`poll_task`）
  - `kernel/exec/src/task/vtable.rs:187-205`（`complete_pending`）
  - `kernel/exec/src/queue/spawn.rs:68-86`（`CoreInner::drive_budget`）
  - `kernel/exec/src/queue/sched.rs:294-313`（`CoreSched::schedule_local`）
- 证据：
  - `CoreInner::drive_budget`（`spawn.rs:68-86`）在 `non_default_mask == 0` 时走 Group-0 环快路径，`self.running_gid` 保持 `None`。
  - 当环中唯一的 Group-0 任务 `T` 被弹出并进入 `poll_task`（`vtable.rs:233-251`）时，`let _cur = CurTaskGuard::new(hdr);` 仅存活在 `guard_unwind` 闭包内部：
    ```rust
    let polled = guard_unwind(|| {
      let _cur = CurTaskGuard::new(hdr);
      ...
      unsafe { Pin::new_unchecked(fut) }.poll(&mut cx)
    });
    match polled {
      ...
      Ok(Poll::Pending) => complete_pending::<F, S>(hdr),
      ...
    }
    ```
  - 若 `T` 在本次 `poll` 中唤醒或派生了辅助调度组任务（使 `non_default_mask != 0`）且同时通过 `yield_now()` / `maybe_yield()` / `cx.waker().wake_by_ref()` 自唤醒，由于 `STATE_RUNNING` 尚在，`schedule_from_owner` 只置位 `STATE_SCHEDULED`，把实际入队推迟到 `complete_pending`（`vtable.rs:194-200`）调用 `(vtable.schedule_local)(hdr)`。
  - 此时 `_cur` 已在 `guard_unwind` 结束时析构，`current_polled_task()` 已清回 `None`，且 `inner.running_gid.get()` 仍为 `None`。`CoreSched::schedule_local`（`sched.rs:296-312`）见到 `non_default_mask != 0 && ready.is_empty()`，计算：
    ```rust
    let self_requeue = inner.running_gid.get() == Some(gid)
      || current_polled_task()
        .is_some_and(|cur| ctx_id_of(cur) == ctx_id && sched_group_get(cur) == gid);
    ```
    得到 `false`，进而误执行 `normalize_group0_on_wake()`。
- 影响：
  - 当 Group 0 持有低于活跃辅助组的 `vruntime`（例如此前 `drive_wfq_budget` 为辅助组记账后辅助组暂空、`ready` 仍有 `T` 使 `reset_vruntime_on_idle` 未触发，随后切回 `drive_budget` 环快路径运行 `T`）时，`T` 在同一次 poll 中重新激活辅助组并自让出，会被误判为“空闲后唤醒”而把 `vruntime_li[0]` 抬高到 `min_other`，凭空丢失 Group 0 本应享有的调度信用额度。

## 目标
- 目标：`CoreInner::drive_budget` 环快路径轮询的 Group-0 任务在 `complete_pending` 执行自重排入队时，`CoreSched::schedule_local` 正确识别 `self_requeue == true` 且不误调 `normalize_group0_on_wake()`；同时保持 `CurTaskGuard` 严格限定在 `guard_unwind` 轮询闭包内，避免 `schedule_local` 释放最后一个队列引用或重入完成时导致 `current_polled_task()` 悬空 UAF。

## 改法
- 保持 `kernel/exec/src/task/vtable.rs` 中 `CurTaskGuard` 的现有作用域（严格限于 `guard_unwind` 闭包内）不变。
- 在 `kernel/exec/src/queue/spawn.rs` 新增栈上 RAII 守卫 `RunningGidGuard<'a> { slot: &'a Cell<Option<u8>>, prev: Option<u8> }`（`enter` 写入 `Some(gid)`，`Drop` 恢复 `self.prev`）：
  - 在 `CoreInner::drive_budget`（`spawn.rs:78-79`）调用 `poll_once()` 外围使用 `let _gid = RunningGidGuard::enter(&self.running_gid, 0);`；
  - 在 `CoreInner::drive_wfq_budget`（`spawn.rs:109-112`）用 `RunningGidGuard::enter(&self.running_gid, gid as u8)` 替换手动 `running_gid.set(Some(...))`/`set(None)`（开销仅为同一缓存行上 2 次非原子 `Cell` 写，零 TLS、零原子、零分支）。
- 同步更新 `kernel/exec/src/queue/sched.rs:300-303` 与 `:335-339` 中关于“环快路径不记录 `running_gid`”的过时注释。

## 验收
- 在 `kernel/exec/tests/sched.rs` 补充确定性回归测试：先让辅助组 `vruntime` 高于 Group 0 后暂时变空（保留 Group-0 任务在 `ready` 中），再由 `CoreContext::drive_budget` 环快路径轮询该 Group-0 任务并在同一次 `poll` 中唤醒辅助组任务并 `yield_now()`，验证随后驱动轮次中 Group 0 保持其 `vruntime` 领先优势而不被 `normalize_group0_on_wake` 抹平。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, wfq, sched-group, cur-task

## 结论
- 保留 `kernel/exec/src/task/vtable.rs` 中 `CurTaskGuard` 原作用域不变（避免 `TaskSched::schedule_local` 释放最后引用或重入完成时导致悬空 UAF），改为在 `kernel/exec/src/queue/spawn.rs` 新增栈上 `RunningGidGuard` 于 `CoreInner::drive_budget`（`gid = 0`）与 `drive_wfq_budget`（`gid as u8`）期间维护 `self.running_gid`，并更新 `kernel/exec/src/queue/sched.rs` 注释。
- 在 `kernel/exec/tests/sched.rs` 新增 `ring_fast_path_self_requeue_keeps_group0_vruntime_lead` 回归测试（并调整 `cross_ctx_wake_normalizes_group0` 为两次 `drive_budget(1)` 以兼容 Miri 切片时间）。
- 验证：`./test.sh`、全仓 clippy 与 `bun tool/miriTest.js -p hio_exec`（含 `tests/sched.rs` 13/13）全部通过。
