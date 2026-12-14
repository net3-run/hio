# 740 MacMountWatch::mount_watch_next 在 await 前清除共享 dirty 导致并发取消丢失唤醒
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/mac/src/mount.rs:107-116`（`MountSlot` 使用共享布尔标志 `dirty: bool`）
  - `kernel/mac/src/mount.rs:152-156,166-175`（`MountState::clear_dirty` 与 `MountState::mark_all` 置位/擦除同一个共享标志）
  - `kernel/mac/src/mount.rs:364-400`（`wait_change` 第 382–386 行检查并消费 `slot.dirty`）
  - `kernel/mac/src/mount.rs:468-483`（`MacDriver::mount_watch_next` 在 `snapshot_mount_async(self).await?` 之前无条件调用 `clear_dirty`）
- 证据：
  1. `MountWatchDriver::mount_watch_next(&self, watch: &Self::MountWatch, ...)` 允许在同一 `MacMountWatch` 上并发存在多个异步调用；`#571` 为快照增加了 `seq` 序防倒退，但通知标志仍沿用单个共享的 `MountSlot::dirty: bool`，且在异步扫描挂起点 `snapshot_mount_async(self).await` **之前**第 473 行就执行了 `clear_dirty(watch.slot)`。
  2. 触发路径一（唤醒已发但未 poll 时被并发启动并取消的任务擦除标志）：
     - `watch` 已建立基线（`prev_seq >= 1`），Task A 已在 `wait_change` 中停泊（`slot.dirty == false`）。
     - 内核挂载变化触发 `EVFILT_FS`（`EV_CLEAR` 边沿触发），`MountState::on_event` 置位 `slot.dirty = true` 并通过 `slot.wait.drain` 唤醒 Task A（Task A 进入执行器就绪队列，尚未被轮询）。
     - 在 Task A 被轮询前，同核并发任务 Task B 进入 `mount_watch_next`，因 `prev_seq != 0` 在第 473 行调用 `clear_dirty(watch.slot)` 将 `slot.dirty` 清回 `false`，随后挂起在 `snapshot_mount_async(self).await`。
     - 执行器轮询 Task A 时，`wait_change`（第 382 行）见 `slot.dirty == false`，重新 `slot.wait.park` 返回 `Poll::Pending`。
     - 随后 Task B 的 Future 在 `.await` 期间被取消（`drop`），`apply_snapshot` 永不执行。因 `EVFILT_FS` 为 `EV_CLEAR` 边沿触发且 `slot.dirty` 已被擦除，Task A 永久挂起，挂载事件彻底丢失。
  3. 触发路径二（异步扫描期间事件到达后被并发启动并取消的任务擦除标志）：
     - Task A 在 `snapshot_mount_async` 中由后台工作线程采样到变化前快照 `S1`；在 Task A 恢复或进入 `wait_change` 前发生了真实挂载变化（`slot.dirty = true`），此时 Task B 启动 `mount_watch_next` 并调用 `clear_dirty` 将 `slot.dirty` 擦除为 `false`，随后 Task B 被取消。Task A 恢复后算出 `Diff(0)`，进入 `wait_change` 看到 `slot.dirty == false` 而永久挂起。
- 影响：同一 `MacMountWatch` 上并发调用 `mount_watch_next` 且任一调用在 `snapshot_mount_async` 挂起期间被取消时，会抹掉其他等待者尚待消费的 `EVFILT_FS` 就绪标志，导致挂载变化永久丢失且存活等待者死等。

## 目标
- 同一 `MacMountWatch` 上任意并发 `mount_watch_next` 的启动或中途取消均不会擦除其他等待者尚未观测到的内核 `EVFILT_FS` 事件，确保每次挂载变化必能驱动存活等待者完成重扫。

## 改法
- 将 `kernel/mac/src/mount.rs` 中 `MountSlot::dirty: bool` 替换为单调递增的内核事件世代 `event_gen: u64`（初始值为 `0`），移除 `MountState::clear_dirty`：
  - `MountState::mark_all`（第 166–175 行）在无错误事件到来时执行 `slot.event_gen = slot.event_gen.wrapping_add(1)`，不提供任何擦除或重置操作。
  - 在 `MountState` 增加只读方法 `event_gen(&self, key: ReadyKey) -> Option<u64>` 返回槽位当前 `event_gen`。
- 修改 `MacDriver::mount_watch_next`（第 468–483 行）：每次循环顶部、在 `watch.claim_seq()` **之前**先调用 `let Some(observed_gen) = self.inner().borrow().mount.event_gen(watch.slot) else { return Err(IoError::closed()); };` 记录本次扫描起点对应的事件世代（避免对已关闭槽位递增 `next_seq`），移除 `clear_dirty` 调用，并将 `observed_gen` 传入 `wait_change(self, watch, observed_gen)`；首轮建基线与稳态路径统一按此处理，同步更新第 463–474 行原本解释 `if prev_seq != 0 { clear_dirty }` 的过时注释。
- 修改 `wait_change(driver, watch, observed_gen)`（第 364–400 行）：在检查 `slot.err.take()` 之后，在 `poll_fn` 内部检查 `slot.event_gen != observed_gen`（替代原有的 `if slot.dirty`），不等即表明自该调用采样前起有新的 `EVFILT_FS` 事件到达，立即返回 `Poll::Ready(Ok(()))` 触发重扫；否则 `park` 到 `slot.wait`。
- 在 `kernel/mac/tests/unit/mount.rs` 同步更新既有 5 处 `wait_change(&driver, &watch)` 调用以传入 `observed_gen`，并新增回归测试：
  - 模拟并发任务 A 在 `wait_change` 挂起、`EVFILT_FS` 唤醒 A 后、任务 B 发起 `mount_watch_next`（进入 `snapshot_mount_async` 前后）并被中途取消的场景，验证轮询 A 时 `wait_change` 立即就绪不重新挂起。
  - 模拟事件在任务 A 扫描期间到达、任务 B 并发启动后取消的场景，验证任务 A 不会因任务 B 的取消而丢失事件世代。

## 验收
- 执行验收命令：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_mac --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_mac`
  - `bun tool/sliceCheck.js`
- 新增单测证明：并发 `mount_watch_next` 在读取事件世代后被取消，不阻碍已停泊或已唤醒的任务观察到 `EVFILT_FS` 事件世代推进并立即就绪重扫。

标签: macos, mount, concurrency, cancellation, wake

## 结论
- 将 `MountSlot::dirty: bool` 替换为单调递增的 `event_gen: u64`（移除 `clear_dirty`），在 `MacDriver::mount_watch_next` 每次调用 `watch.claim_seq()` 前采样 `observed_gen` 并传入 `wait_change` 比较 `slot.event_gen != observed_gen`，消除了并发取消擦除共享就绪标志的丢唤醒窗口。
- 同步更新 `kernel/mac/tests/unit/mount.rs` 既有 5 处 `wait_change` 调用并新增 2 个并发取消回归测试。
- 验证：`cargo +nightly fmt --all -- --check`、`cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh`（全仓 2573 passed，含 `hio_mac` 176 passed）均通过。
