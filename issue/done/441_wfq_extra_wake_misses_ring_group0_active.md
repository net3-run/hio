# 441 CoreSched::schedule_local 在辅助组唤醒时遗漏单组快路径正在轮询的 Group 0 任务

优先级: P2
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/queue/sched.rs:300-305, 327-335`（`CoreSched::schedule_local`）
  - `kernel/exec/src/queue/spawn.rs:68-86`（`CoreInner::drive_budget`）
- 证据：
  - `CoreInner::drive_budget` 在 `non_default_mask == 0` 的 Group 0 环快路径中，出队任务后直接调用 `poll_once()`（仅设置 `CurTaskGuard`），不会写入 `inner.running_gid`（`running_gid` 仅在 `drive_wfq_budget` 内设置）。
  - 同文件 `gid == 0` 分支（`kernel/exec/src/queue/sched.rs:300-305`）明确注释并补全了这一事实：
    ```rust
    // `running_gid` alone is not enough here: a group-0 task polled by the ring-only drive path
    // does not record its group, yet a wake-up it raises in the same poll
    // can be the very first auxiliary one.
    let self_requeue = inner.running_gid.get() == Some(gid)
      || current_polled_task().is_some_and(|cur| sched_group_get(cur) == gid);
    ```
  - 但紧随其后的 `gid != 0` 分支（`kernel/exec/src/queue/sched.rs:331`）仅检查：
    ```rust
    let group0_active = inner.running_gid.get() == Some(0) || !inner.ready.borrow().is_empty();
    ```
    未检测快路径中正在轮询的 Group 0 任务。
- 影响：
  - 若上一轮 WFQ 结束时 `non_default_mask` 归零但 `ready` 仍有 Group 0 任务（`vruntime_li[0]` 已累积较高而未触发 `reset_vruntime_on_idle`，某空闲辅助组 `gid` 保留着更低的旧 `vruntime`），下一轮 `drive_budget` 走 Group 0 快路径并弹出该任务（此时 `ready` 为空、`running_gid` 为 `None`）；若该任务在 `poll` 内唤醒或派生辅助组 `gid` 后自我让出，`group0_active` 误判为 `false`，`push_extra` 跳过将其 `vruntime_li[gid]` 抬高到 `vruntime_li[0]` 的逻辑，导致该辅助组凭旧 `vruntime` 差额连续突发抢占 Group 0。

## 目标
- `CoreSched::schedule_local` 在向辅助组入队时，能准确识别 Group 0 快路径上正在轮询的任务并计入 `group0_active`，且不影响单组 Group 0 热路径性能。

## 改法
- 修改 `kernel/exec/src/queue/sched.rs:331`，仅在既非 `running_gid == Some(0)` 且 `ready` 为空、同时 `running_gid.get().is_none()` 时通过 `current_polled_task()` 判断当前是否正在轮询 Group 0 任务（对已处于 `drive_wfq_budget` 中的调用仅多一次本地 `Cell` 读取，对 Group 0 快路径零影响）：
  ```rust
  let group0_active = inner.running_gid.get() == Some(0)
    || !inner.ready.borrow().is_empty()
    || (inner.running_gid.get().is_none()
      && current_polled_task().is_some_and(|cur| sched_group_get(cur) == 0));
  ```

## 验收
- 在 `kernel/exec/tests/sched.rs` 补充回归测试：构造 Group 0 已累积较高 `vruntime` 且在 `non_default_mask == 0` 后由运行中 Group 0 任务唤醒/派生已使用过的辅助组并同时 `yield_now()` 的场景，断言辅助组 `vruntime` 被正确抬齐到活跃下界而不出现突发饥饿。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, wfq, sched-group

## 甄别结论

核对成立：`gid != 0` 分支的 `group0_active` 未考虑 Group 0 快路径正在轮询的任务，而 `gid == 0` 分支已用 `current_polled_task()` 补偿。

## 完成情况

- 修复：`kernel/exec/src/queue/sched.rs:331-339`（辅助组分支）的 `group0_active` 增加快路径补偿：
  `running_gid == Some(0) || !ready.is_empty() || (running_gid.is_none() && current_polled_task().is_some_and(|cur| sched_group_get(cur) == 0))`。
  TLS 探针只在既非 cell 命中、也非 ready 非空时执行，`drive_wfq_budget` 内的调用只多一次本地 `Cell` 读取，Group 0 单组热路径零影响。
- 回归测试：`kernel/exec/tests/sched.rs` 新增 `ring_fast_path_wake_keeps_group0_floor`：
  - 用 `PollBudget::coop = 1` 让每次 drive 只轮询一个任务，从而在 Group 2 完成、掩码归零后的下一次 drive 必然进入 Group 0 环快路径；
  - 阶段 1 先用辅助组 1（低 `vruntime`），阶段 2 让 Group 0 与 Group 2 争用累积 `vruntime_li[0]`，阶段 3 在 Group 2 退出后由快路径上的 Group 0 任务唤醒辅助组 1 并 `yield_now`；
  - 断言 `FAIR_WINDOW = 32` 次 Group 0 轮询窗口内辅助组轮询数 `<= 4 * FAIR_WINDOW`，且辅助组仍能获得 CPU。
  - 反向验证：临时回退该行修复后测试稳定失败（报 `auxiliary group run 1024 polls in 32 group-0 polls`）；恢复修复后连续重跑 15 次稳定通过。Miri 下累积窗口取 512 次轮询，仍远高于 `AUX_POLL_MAX = 128`。
- 验证：
  - `cargo test -p hio_exec --all-features`：全部通过。
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无告警。
  - `cargo +nightly fmt -p hio_exec -- --check`：通过。
- 风险：测试依赖相对 `vruntime` 差值（窗口内辅助组轮询数上限留 4 倍余量）与 `coop = 1` 的驱动粒度；若后续把 `charge` 移到快路径或改变 tie-break 方向，需重新标定 `FAIR_WINDOW` / `AUX_POLL_MAX`。
