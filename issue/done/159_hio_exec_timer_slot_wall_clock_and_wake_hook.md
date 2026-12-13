# 159 hio_exec 可重装定时器 TimerSlot、惰性挂钟与后置唤醒钩子

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：`kernel/exec/src/timer/wheel.rs`、`kernel/exec/src/timer/wait.rs`、`kernel/exec/src/queue/ctx.rs`、`kernel/exec/src/exec.rs`
- 证据：`Sleep` 为单次一次性定时器，状态机高频重装超时须反复构造与释放；时间轮仅暴露单调时钟推进，缺少不破坏 tickless 语义的共享缓存挂钟与反应堆唤醒后置钩子。
- 影响：状态机高频超时改期存在多余装箱/挂载开销，应用层无法在单次反应堆事件后惰性读取毫秒/微秒挂钟或在无定时扰动下执行收尾动作。

## 目标
- 新增可就地重装的 `TimerSlot`，以及 `CoreContext` 上的单调时间读取、惰性缓存挂钟（`wall_clock_us` / `wall_clock_ms`）与仅在出让控制权后触发的 `WakeHook` 机制。

## 改法
- 在 `kernel/exec/src/timer/wheel.rs` 抽取共享 `arm_current_node` 与 `node_fired_set`，新建 `kernel/exec/src/timer/slot.rs` 实现 `TimerSlot`（`Disarmed`、`Pending`、`Linked` 三相状态机，同截止期 `rearm` 为空操作且不迁移 `Pin` 引用）。
- 在 `kernel/exec/src/queue/ctx.rs` 与 `exec.rs` 维护 `wall_stale` 脏标记与 1 秒重同步阈值（仅在读取时调用 `SystemTime::now()`，在 `submit_wait` 返回后标脏），暴露 `now_ns`/`now_ms`/`wall_clock_us`/`wall_clock_ms`/`set_wall_clock_us` 及对应的 `try_*` 变体。
- 新增 `WakeHookId` 与 `register_wake_hook`/`try_register_wake_hook`/`unregister_wake_hook`，仅在反应堆返回后批量触发，绝不修改 `next_wakeup_ns`。

## 验收
- `cargo +nightly clippy -p hio_exec --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_exec`
- `bun tool/miriTest.js -p hio_exec` 通过，验证 `TimerSlot` 同截止期空操作、重装取消旧节点、惰性挂钟单调更新与 `WakeHook` 不干扰 tickless。

标签: feature, exec
