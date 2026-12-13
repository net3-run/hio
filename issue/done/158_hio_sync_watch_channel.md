# 158 hio_sync 广播状态通道 watch::Watch

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：`kernel/sync/src/lib.rs`、`kernel/sync/src/error.rs`、`kernel/sync/src/notify.rs`
- 证据：当前 `hio_sync` 提供单次 `oneshot`、多值 `mpsc` 与事件脉冲 `Notify`，缺少单值最新态广播原语。下游协调器向工作循环广播配置、路由 epoch 与停机水位时被迫自建通知与版本号封装。
- 影响：业务侧重复实现版本比较、丢值语义与侵入式等待队列，且容易在多次发送覆盖期间遗漏唤醒。

## 目标
- 在 `kernel/sync/src/watch.rs` 提供零堆分配通知、单线程可重入安全的 `Watch<T>`、`(WatchTx<T>, WatchRx<T>) = watch::channel(init)`，支持 `send`、`send_modify`、`send_if_modified`、`borrow`、`borrow_and_update`、`changed(&mut self)`、`wait_until` 与关闭状态感知。

## 改法
- 在 `kernel/sync/src/error.rs` 新增 `WatchClosed`（已关闭或发送端已释放）。
- 在 `kernel/sync/src/watch.rs` 实现基于 `RefCell<T>`、`Cell<u64>`、`Cell<bool>`、`DrainGuard` 哨兵唤醒循环与 `IntrusiveList<WaiterNode>` 的 `Watch<T>`；`WatchRx` 以 `Cell<u64>` 记录 `seen`，确保 `Future::poll` 在共享引用下推进版本且满足 Tree Borrows。
- 在 `kernel/sync/src/lib.rs` 导出 `pub mod watch` 及核心类型，在 `kernel/sync/tests/watch.rs` 补全状态更新、关闭、Drop 与并发安全测试。

## 验收
- `cargo +nightly clippy -p hio_sync --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_sync`
- `bun tool/miriTest.js -p hio_sync` 通过，覆盖未变化等待、连发覆盖唤醒、`send_if_modified`、全端关闭与等待Future 提前释放。

标签: feature, sync
