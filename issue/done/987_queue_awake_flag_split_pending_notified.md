# 987 拆分 AwakeFlag 状态机并打包 closed 位消除跨核伪争用
优先级: P1
批次: R2, R4
前置依赖: 无

## 现象
- `kernel/queue/src/awake.rs:115-171` 中 `AwakeFlag` 将“唤醒系统调用进行中”与“唤醒已被内核接受、等待目标核苏醒”混为同一 `NOTIFIED` 状态；在目标核苏醒前的 5–20us 窗口内，其他核调用 `start_wake()` 会卡在 `await_claim()` 空转 8 轮（含 `thread::yield_now()`）并再发一次重复唤醒 syscall。
- `WakeGate`（`awake.rs:195-199`）把 `closed: AtomicBool` 放在 `AwakeFlag` 的 `CachePad<AtomicU8>` 之外，每次热路径 `start_wake()` 多读一条独立缓存行。

## 目标
- 拆分唤醒投递中与已投递两态，消除并发唤醒时的无谓 `yield_now` 与重复唤醒系统调用。
- 将 `closed` 位合并入同一 `CachePad<AtomicU8>`，减少一次跨核缓存行读取。

## 改法
- 参考同包 `SleepGate`，将单字节状态字扩展为 `IDLE`、`PENDING`（唤醒 syscall 进行中）、`NOTIFIED`（已被内核接受）、`AWAKE` 与 `CLOSED` 位。
- 首个线程将 `IDLE -> PENDING` 执行唤醒，成功转 `NOTIFIED`（失败回滚 `IDLE`）；后续线程见 `NOTIFIED` 或 `AWAKE` 立即 O(1) 返回 `true` 零等待。

## 验收
- 在 `hio_queue` 新增并发唤醒状态机单元测试（验证 `NOTIFIED` 状态零等待且不重复投递、`PENDING` 失败回滚、`CLOSED` 立即拒绝）。
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_queue`、`bun tool/miriTest.js -p hio_queue`。

标签: queue, awake, wake, cache-line, perf
