# 986 统一单一 SleepGate 消除跨核唤醒双层原子开销
优先级: P1
批次: R4, R8, R9
前置依赖: 981, 983

## 现象
- `kernel/exec/src/exec.rs:780-795`、`kernel/mesh/src/wake.rs:111-175` 与 `kernel/uring/src/wake.rs:107, 185-204` 叠加了两套独立的跨核原子睡眠门：外层 `CoreState`（`hio_queue::SleepGate`，含非对称 `membarrier` 与 4 态机）和内层 `UringWake`（`hio_queue::WakeGate`）。
- 每次 park/unpark 都要执行两次独立的原子状态切换，每次跨核唤醒都要执行两次 CAS，热路径存在明显多余的缓存行读写与原子 RMW 开销。

## 目标
- 将 `Executor`、`CoreWakeGate` 与 `UringWake` 统一为单一 `SleepGate`（一核一门），热路径零多余原子 RMW。
- 删除 `UringWake` 内部重复的 `WakeGate` 边沿判定，仅保留底层 `MSG_RING`/`eventfd` 投递与关闭生命周期。

## 改法
- 核对 `CoreState` 与 `WakeGate` 的关闭状态契约：将关闭标记（closed latch）收敛至单一 `SleepGate`（或独立冷生命周期标志），由 `Executor` 与 `WakeMatrix` 共享同一门控实例。
- 移除 `kernel/uring/src/wake.rs` 中 `WakeInner::gate` 的 `start_wake` / `set_awake` / `reset_to_idle` / `withdraw_wake` 重复边沿状态机；`UringWake::wake` 与 `UringWake::wake_from_core` 仅负责向底层内核通道投递一次唤醒。
- 由外层 `CoreState`（`SleepGate`）统一完成 `CORE_SLEEPING -> CORE_PENDING -> CORE_NOTIFIED` 边沿判定与重查队列的 Dekker 配对屏障，确保不丢唤醒且零双重 CAS。
- 同步清理不再被使用的 `WakeGate` 兼容调用路径（若无其他独立消费者则一并删除）。

## 验收
- 核实 `UringWake` 不再维护第二套 `WakeGate` 状态机。
- 在 `hio_queue`、`hio_exec`、`hio_uring`、`hio_mesh` 通过全量测试、新增并发唤醒压力回归测试、Miri 与 `bun tool/auditAtomic.js`。
- 执行 `./sh/clippy.sh` 零警告。

标签: queue, exec, uring, mesh, wake, perf

备注：经核查 `WakeGate` 由 `hio_uring`、`hio_epoll`、`hio_mac`、`hio_win` 共同依赖，外层 `CoreState` 由 `hio_mesh` 与 `hio_exec` 驱动。留待后续跨平台统一批次，不阻塞 0.2.1 发布。
