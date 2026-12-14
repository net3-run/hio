# 604 CoreSched::schedule_local 在同线程多 CoreContext 跨上下文唤醒时未校验 ctx_id_of(cur)
优先级: P2
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/src/queue/sched.rs:296-309, 336-342`（`CoreSched::schedule_local`）
- 证据：
  - `CoreContext` 支持在同一核心线程上创建并交叉唤醒多个独立的上下文（`core_map`、`entry_stack` 与 `lookup_ctx(ctx_id)`）。
  - 在 `CoreSched::schedule_local` 的 Group 0 分支（`sched.rs:304-305`）和辅助组分支（`sched.rs:336-339`）中，为了补偿 Group 0 环快路径未写 `running_gid` 的状态，代码通过 `current_polled_task()` 检查当前线程正在轮询的任务：
    ```rust
    let self_requeue = inner.running_gid.get() == Some(gid)
      || current_polled_task().is_some_and(|cur| sched_group_get(cur) == gid);
    ```
    ```rust
    let group0_active = inner.running_gid.get() == Some(0)
      || !inner.ready.borrow().is_empty()
      || (inner.running_gid.get().is_none()
        && current_polled_task().is_some_and(|cur| sched_group_get(cur) == 0));
    ```
    两处均只比较了 `sched_group_get(cur)`，未校验该任务是否属于当前目标上下文 `ctx_id`（`ctx_id_of(cur) == ctx_id`）。
- 影响：
  - 当同线程上的上下文 `ctx1` 正在快路径轮询 Group 0 任务并唤醒另一上下文 `ctx2` 上的任务（且 `ctx2` 上有活跃辅助组而其自身的 Group 0 `ready` 为空）时：
    - 若唤醒 `ctx2` 的 Group 0 任务，`ctx2` 误判 `self_requeue == true`，跳过 `normalize_group0_on_wake()`，导致 `ctx2` 的 Group 0 以过期低 `vruntime` 抢占辅助组；
    - 若唤醒 `ctx2` 的空闲辅助组，`ctx2` 误判 `group0_active == true`，将该辅助组的 `vruntime` 下界拉低到 `ctx2` 空闲的 `vruntime_li[0]`。

## 目标
- `CoreSched::schedule_local` 仅将属于目标上下文 `ctx_id` 本身的在跑任务计入 `self_requeue` 与 `group0_active`，同线程多上下文跨唤醒不互相污染 WFQ 状态。

## 改法
- 在 `kernel/exec/src/queue/sched.rs:305` 与 `339` 将 `current_polled_task()` 谓词补全为 `ctx_id_of(cur) == ctx_id && sched_group_get(cur) == ...`（`ctx_id` 已在函数顶部第 269 行加载，`ctx_id_of(cur)` 为 4 字节不可变头部字段读取，对单上下文热路径无额外分支或原子开销）。

## 验收
- 在 `kernel/exec/tests/sched.rs` 补充同线程双 `CoreContext`（`ctx1` 与 `ctx2`）跨上下文唤醒回归测试：验证 `ctx1` 快路径轮询 Group 0 任务期间唤醒 `ctx2` 的 Group 0 / 辅助组任务时，`ctx2` 的 `vruntime` 归一化与活跃下界计算不受 `ctx1` 当前任务组别影响。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_exec`
  - `bun tool/miriTest.js -p hio_exec`

标签: exec, wfq, sched-group, multi-ctx

## 甄别结论

核对成立：两处 `current_polled_task()` 只比 `sched_group_get`，同线程另一 `CoreContext` 的任务会污染本上下文的 `self_requeue` / `group0_active`。

## 完成情况

- `kernel/exec/src/queue/sched.rs::schedule_local`
  - Group 0 分支 `self_requeue` 谓词补全为 `ctx_id_of(cur) == ctx_id && sched_group_get(cur) == gid`。
  - 辅助组分支 `group0_active` 的 TLS 探测同样补全为 `ctx_id_of(cur) == ctx_id && sched_group_get(cur) == 0`。
  - `ctx_id_of` 读取的是不可变 4 字节头部字段；单上下文热路径只多一次比较，无额外原子操作。
- 回归测试：`kernel/exec/tests/sched.rs`
  - `cross_ctx_wake_keeps_aux_wake_floor`：`ctx1` 的 Group 0 快路径唤醒 `ctx2` 辅助组任务，验证唤醒下界取 `ctx2` 活跃辅助组而非 `ctx2` 空闲的 Group 0 虚拟时间（首个 WFQ 轮次仍选原辅助组）。
  - `cross_ctx_wake_normalizes_group0`：`ctx1` 的 Group 0 快路径唤醒 `ctx2` 的 Group 0 任务，验证仍会执行 `normalize_group0_on_wake`（首个轮次跑 Group 0，第二个轮次交给辅助组，而非 Group 0 连续补偿）。
  - 两测试在移除 `ctx_id_of(cur) == ctx_id` 校验后均失败，恢复修复后均通过，确认可捕获该回归。
- 验证：
  - `cargo test -p hio_exec --all-features` 通过。
  - `cargo +nightly clippy -p hio_exec --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无警告。
  - `cargo +nightly fmt -p hio_exec -- --check` 通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
