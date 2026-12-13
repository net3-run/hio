# 160 hio_mesh 异步收件箱与 owned 通道

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：`kernel/mesh/src/mpsc.rs`、`kernel/mesh/src/barrier.rs`、`kernel/mesh/src/lib.rs`、`hio/src/mesh.rs`
- 证据：`MpscInbox` 目前仅提供同步 `try_recv` 与回调唤醒，缺少可直接 `.await` 的 `recv_async` / `drain_async`；`MpscPush` 缺少 `Sync` 实现；且跨核投递前须外部分配独立环形容器。
- 影响：跨核消息处理在异步任务中无法直接零成本挂起等待并批量排空，推动下游额外封装状态机或定时轮询。

## 目标
- 在 `MpscInbox` 中内联 1 字节 Dekker 状态唤醒槽，实现零堆分配异步接收 `recv_async` 与批量排空 `drain_async`，并提供自带所有权的 `(InboxTx<T>, InboxRx<T>) = inbox_channel::<T>()`。

## 改法
- 为 `MpscPush<'_, T>` 补充 `unsafe impl<T: Send> Sync for MpscPush<'_, T> {}`。
- 复用 `kernel/mesh/src/barrier.rs` 的 Dekker 对称原语实现内联 `InboxWaker`（1 字节状态 + `UnsafeCell<Option<Waker>>`），热路径先做轻探测，活跃态零原子 RMW。
- 在 `kernel/mesh/src/mpsc.rs` 新增 `MpscInbox::{recv_async, drain_async}` 与 `inbox_channel::<T>()`（`InboxTx: Clone + Send + Sync`，`InboxRx: Send + !Sync`），并在 `hio/src/mesh.rs` 与 `kernel/mesh/src/lib.rs` 导出。

## 验收
- `cargo +nightly clippy -p hio_mesh -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_mesh`
- `bun tool/miriTest.js -p hio_mesh` 通过，覆盖乱序唤醒、批量排空与发送端全部关闭场景。

标签: feature, mesh
