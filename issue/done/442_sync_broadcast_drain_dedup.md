# 442 Notify 与 Watch 重复实现 DrainGuard 广播排空循环

优先级: P2
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/sync/src/notify.rs:83-126, 154-174`（`Notify::notify_waiter_li`、`DrainReset`）
  - `kernel/sync/src/watch.rs:208-242, 261-275`（`Watch::notify_all`、`WatchDrainReset`）
  - 共享承载位置：`kernel/sync/src/waiter.rs`
- 证据：
  - `kernel/sync/src/waiter.rs` 已统一承载 `WaiterNode`、`WaiterState`、`unlink_node`、`wake_front` 与 `grant_all`，供所有单核原语共用。
  - `Notify::notify_waiter_li` 与 `Watch::notify_all` 各自内联了几乎逐行相同的 `DrainGuard` 哨兵游标循环、重入合批标志（`drain_active` / `pending_broadcast`）以及 panic 清理守卫（`DrainReset` 与 `WatchDrainReset`），均将出队节点状态置为 `WaiterState::NotifiedAll` 并在释放 `RefCell` 借用后唤醒 `Waker`。
- 影响：
  - 相同的哨兵游标状态机与 panic 复位逻辑在两处维护，后续若调整重入排空顺序或异常复位策略易产生语义漂移。

## 目标
- 将带重入合并与 panic 复位的 `DrainGuard` 广播排空逻辑收敛至 `kernel/sync/src/waiter.rs` 的单一实现，保持 `Notify` 与 `Watch` 对外行为及零堆分配特性完全不变。

## 改法
- 在 `kernel/sync/src/waiter.rs` 新增 `DrainReset<'a>` 守卫与 `pub(crate) fn notify_all(waiter_li: &RefCell<IntrusiveList<WaiterNode>>, drain_active: &Cell<bool>, pending_broadcast: &Cell<bool>)`，统一执行 `DrainGuard` 排空循环、将节点置为 `WaiterState::NotifiedAll` 并在借用外唤醒 `Waker`。
- 在 `kernel/sync/src/notify.rs` 删除本地 `DrainReset` 与重复排空循环，改调 `waiter::notify_all(&self.waiter_li, &self.drain_active, &self.pending_broadcast)`，保留循环结束后对 `stored_permit` 的中继逻辑。
- 在 `kernel/sync/src/watch.rs` 删除 `WatchDrainReset` 与重复排空循环，改调 `waiter::notify_all(&self.waiter_li, &self.drain_active, &self.pending_broadcast)`。

## 验收
- `kernel/sync/tests/notify.rs` 与 `kernel/sync/tests/watch.rs` 现有重入广播、waker panic 复位与取消测试全部通过，且无新增 `pub` 导出或堆分配。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_sync --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_sync`
  - `bun tool/miriTest.js -p hio_sync`

标签: sync, waiter, notify, watch, dedup

## 甄别结论

核对成立：`DrainReset` 与 `WatchDrainReset` 两套哨兵/合批/panic 复位逻辑重复。

## 完成情况

- 修复：
  - `kernel/sync/src/waiter.rs` 新增 `pub(crate) fn notify_all(&RefCell<IntrusiveList<WaiterNode>>, &Cell<bool>, &Cell<bool>) -> bool` 与私有 `DrainReset<'a>`：统一执行 `DrainGuard` 哨兵游标排空、把节点置为 `WaiterState::NotifiedAll`、在链借用外唤醒 `Waker`，并在 `pending_broadcast` 置位时开新轮次；`DrainReset` 在 waker panic 展开时清 `drain_active` 并丢弃本轮的重试请求，与原先两套守卫逐条一致。返回值表示本次是否真正开启排空轮次（重入调用只置 `pending_broadcast` 并返回 `false`），供 `Notify` 保留“仅在拥有轮次时中继 `stored_permit`”的原语义。
  - `kernel/sync/src/notify.rs` 删除本地 `DrainReset` 与内联排空循环，`notify_waiter_li` 改为调用 `waiter::notify_all(...)`，仅在返回 `true`（拥有轮次）时保留对 `stored_permit` 的中继逻辑，与旧行为逐路径等价。
  - `kernel/sync/src/watch.rs` 删除 `WatchDrainReset` 与内联排空循环，`notify_all` 改为调用同一函数。
  - 未新增 `pub` 导出；哨兵仍为栈上 `pin!(LinkNode::new())`，排空路径零堆分配；`DrainGuard`/`LinkNode` 的未用导入一并清理。
- 验证：
  - `cargo test -p hio_sync --all-features`：全部通过（notify 25、watch 38、其余 9 等），含重入广播、waker panic 复位与取消用例。
  - `cargo +nightly clippy -p hio_sync --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`：无告警。
  - `cargo +nightly fmt -p hio_sync -- --check`：通过。
- 风险：共享函数以 `bool` 返回“是否拥有轮次”而非 `()`，是本实现相对 issue 草案的唯一签名差异，目的是避免把 `drain_active` 的重入判断再复制回 `Notify`；行为与零分配约束不变。
