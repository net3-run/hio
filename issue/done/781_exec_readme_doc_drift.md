# 781 补充 `kernel/exec/i18n/zh/README.md` 缺失的模块布局与公开接口说明
优先级: P3
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/exec/i18n/zh/README.md:28-44, 182-245`
  - 对照实现：`kernel/exec/src/lib.rs:47-112`
- 证据：
  - `kernel/exec/src/lib.rs` 公开导出了 `sched`（`SchedGroup`、`DEFAULT_SHARE`、`MAX_SCHED_GROUP`、`MaybeYield`、`maybe_yield`、`need_preempt`、`preempt_slice_ns`、`set_preempt_slice_ns`、`DEFAULT_PREEMPT_SLICE_NS`）、`step`（`StepOutcome`、`Executor::poll_step`）、`fast_wake`（`CoreState`、`CORE_*`、`TaskWakeRef`）、`ui_wake`（`UiWakeBridge`、`Executor::set_ui_wake` / `clear_ui_wake`）、`stack`（`#[cfg(feature = "std")]` `worker_stack_byte`）、`TimerSlot`、`ReclaimSlot`、`register_wake_hook` / `try_register_wake_hook` / `unregister_wake_hook` / `WakeHookId`、`comb`（`join`/`try_join`/`select`/`Either`）、`BareCoreTlsSlot` / `register_bare_tls_hook`（`#[cfg(not(feature = "std"))]`）、`WorkerInit`、`CoreGuard`/`YieldNow`、`MAX_BUSY_POLL_US`/`set_backoff_from_profile`、`now_ns`/`now_ms`/`try_now_ns`/`try_now_ms` 与 `wall_clock_us` / `wall_clock_ms` / `try_wall_clock_us` / `try_wall_clock_ms` / `set_wall_clock_us` / `try_set_wall_clock_us`（`#[cfg(feature = "std")]`）等接口。
  - 但 `kernel/exec/i18n/zh/README.md:28-44` 的 `## 文件布局` 缺少 `src/sched/`、`src/step.rs`、`src/fast_wake.rs`、`src/ui_wake.rs`、`src/stack.rs`（仅 `std`）、`src/blocking_job.rs`（仅 `std`）；`## 接口`（`:182-245`）将 `Executor` 误写为未导出的内部名 `ExecutorWithClock`，且遗漏上述公开导出与特性门控标注。
- 影响：
  - 中文源文档与当前 `hio_exec` 公开模块和 API 存在漂移。

## 目标
- 使 `kernel/exec/i18n/zh/README.md` 的文件布局与公开接口说明完整覆盖 `kernel/exec/src/lib.rs` 当前导出，并严格符合 `./skill/doc.md` 规范。

## 改法
- 阅读 `./skill/doc.md` 后更新 `kernel/exec/i18n/zh/README.md`：
  - 在 `## 文件布局` 补齐 `src/sched/`、`src/step.rs`、`src/fast_wake.rs`、`src/ui_wake.rs`、`src/stack.rs`（`std`）、`src/blocking_job.rs`（`std`）并在 `src/timer/` 条目补充 `TimerSlot` / `ReclaimSlot` 说明；
  - 将 `:186` 的未公开类型名 `ExecutorWithClock` 改为公开别名 `Executor`，并在 `## 接口` 对应小节补齐 `Executor::poll_step` / `StepOutcome` / `with_tick_ns` / `with_clock_and_tick_ns` / `core_state` / `spawn_in` / `set_group_share` / `group_share` / `register_wake_hook` / `unregister_wake_hook`、`UiWakeBridge`（`set_ui_wake` / `clear_ui_wake`）、`CoreState` / `TaskWakeRef`、`SchedGroup` / `spawn_local_in` / `try_spawn_local_in` / `sched_group` / `set_group_share` / `try_set_group_share` / `group_share` / `try_group_share` / `maybe_yield` / `need_preempt` / `preempt_slice_ns` / `set_preempt_slice_ns`、`CoreGuard` / `YieldNow`、`comb`（`join` / `try_join` / `select` / `Either`）、`TimerSlot` / `ReclaimSlot` / `now_ns` / `now_ms` / `try_now_ns` / `try_now_ms`、`wall_clock_*`（注明 `std`）、`worker_stack_byte`（注明 `std`）、`WorkerInit`、`MAX_BUSY_POLL_US` / `set_backoff_from_profile` 及 `BareCoreTlsSlot` / `register_bare_tls_hook`（注明 `not(feature = "std")`）的简洁说明（不写表格、不加粗、不写具体数量）；不手改生成文件 `README.md` 与 `i18n/en/README.md`。

## 验收
- 对照 `kernel/exec/src/lib.rs` 核对 `kernel/exec/i18n/zh/README.md` 每一条公开导出与布局项；确认无 Markdown 表格、无加粗且未修改生成文件。

标签: exec, docs, drift

## 结论
- 修订 `kernel/exec/i18n/zh/README.md`：补全 `## 文件布局`（含 `std` 门控标注），将未导出的 `ExecutorWithClock` 修正为公开别名 `Executor`，并在 `## 接口` 补齐 `lib.rs` 全部公开导出及 `std`/`not(feature = "std")` 门控说明。
- 验证：对照 `kernel/exec/src/lib.rs` 与 `./skill/doc.md` 核对通过，未手改生成的 `README.md` 与 `i18n/en/README.md`。
