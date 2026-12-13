# 163 io_uring 确定性退场等待 sock_settle_detach 与 park_settled

优先级: P1
批次: R12
前置依赖: 161, 162

## 现象
- 位置：`kernel/uring/src/{uring/ring/enter.rs,uring/inner.rs,uring/mod.rs,net/driver.rs,net/sock.rs}`、`kernel/trait/src/idle.rs`、`kernel/slab/src/idle.rs`、`kernel/linux/src/idle.rs`、`network/tcp/src/idle.rs`
- 证据：`io_uring` 连接从活跃 `Async` 切入 `IdleTcpSet` 停放时，如果先前挂起的 SQE/CQE（如取消中的可读探针）尚未完成退场，`try_into_parked` 会立即返回 `EAGAIN` 或忙等重试，无法异步等待引用计数归 1。
- 影响：高并发连接在活跃与空闲池之间快速切换时只能依赖定时退避重试，既浪费 CPU 又延迟内存回收。

## 目标
- 在 `io_uring` 中提供同步排空 + 事件驱动退场等待的 `sock_settle_detach`，并通过 `IdlePoll::idle_settle_detach` 与 `IdleTcpSet::park_settled_with` 向上导出事件驱动停放接口。

## 改法
- 在 `kernel/uring/src/uring/ring/enter.rs` 新增 `submit_and_get_events`（`wait_nr = 0` + `IORING_ENTER_GETEVENTS`），一次系统调用即可冲刷 `DEFER_TASKRUN` 取消任务到 CQ。
- 在 `DriverInner` 维护轻量 `detach_wait_li: Vec<(u32, Waker)>`（空闲零成本，并在 `settle_turn` 清理 `release_raw_li` 后唤醒引用归 1 的等待者）。
- 实现 `UringDriver::sock_settle_detach` 与 `IdlePoll::idle_settle_detach`、`PollIdleSet::park_settled`、`IdleTcpSet::{park_settled, park_settled_with}`；若 `MultiRecv` 已有未读数据或 EOF 则返回 `WouldBlock` 交还上层消费，未就绪时在唯一一次异步等待后准确停放。

## 验收
- `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `ssh c1` 真机 `io_uring` 测试覆盖活跃丢弃 `tcp_readable` 后微秒级无阻塞停放、`MultiRecv` 残余数据退回以及并发退场唤醒。

标签: feature, uring, idle
