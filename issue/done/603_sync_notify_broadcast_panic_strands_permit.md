# 603 Notify::notify_waiter_li 在唤醒回调发生 panic 展开时遗漏 stored_permit 中继导致等待者饿死
优先级: P2
批次: R8
前置依赖: 无

## 现象
- 位置：
  - `kernel/sync/src/notify.rs:67-93`（`Notify::notify_one`、`Notify::notify_waiter_li`）
  - `kernel/sync/src/waiter.rs:287-361`（`waiter::notify_all`、`DrainReset`）
- 证据：
  - `Notify::notify_waiter_li`（`notify.rs:83-92`）将游标排空委托给 `waiter::notify_all` 后再中继 `stored_permit`：
    ```rust
    pub fn notify_waiter_li(&self) {
      if waiter::notify_all(&self.waiter_li, &self.drain_active, &self.pending_broadcast) {
        if self.stored_permit.replace(false) {
          self.notify_one();
        }
      }
    }
    ```
  - 排空期间 `drain_active` 为 `true`，若某个已弹出的 waker 回调调用 `notify_one()`，`Notify::notify_one`（`notify.rs:68-71`）只会将 `stored_permit` 设为 `true` 并等待排空结束后中继（即使队列中或哨兵后已有其他等待者）。
  - 若同一轮中后续某个 waker 的 `wake()` 发生 panic，`DrainReset` 会正确清零 `drain_active` 和 `pending_broadcast` 并摘除哨兵（`waiter.rs:349-361`），但 panic 继续向 `Notify::notify_waiter_li` 外展开，跳过了第 88-90 行的 `stored_permit` 中继。
- 影响：
  - 调用方通过 `catch_unwind` 恢复后，`Notify` 处于非法状态：`waiter_li` 非空但 `stored_permit == true`。队列中尚存的等待者永远收不到该次 `notify_one()` 唤醒，且后续新调用 `notified()` / `enable()` 会抢先消费 `stored_permit` 插队。

## 目标
- `Notify::notify_waiter_li` 即使在排空期间遭遇 waker panic 展开，只要本次拥有排空轮次，也会在 `drain_active` 清零与哨兵摘除之后中继 `stored_permit`，保持“`stored_permit == true` 仅在无等待者排队或正在排空时成立”的不变量。

## 改法
- 在 `kernel/sync/src/notify.rs` 为 `Notify::notify_waiter_li` 引入局部栈守卫 `PermitRelay<'a>(&'a Notify)`：仅当 `!self.drain_active.get()`（即本次调用真正拥有排空轮次）时在调用 `waiter::notify_all` 前构造该守卫；守卫的 `Drop`（无论正常返回还是 panic 展开，均在 `waiter::notify_all` 内部 `DrainReset` 清零 `drain_active` 并摘除哨兵之后执行）执行 `if self.0.stored_permit.replace(false) { self.0.notify_one(); }`。重入调用（`self.drain_active.get()` 为 `true`）直接调用 `waiter::notify_all` 而不构造守卫，保持由最外层轮次统一中继的语义。

## 验收
- 在 `kernel/sync/tests/notify.rs`（`#[cfg(panic = "unwind")]`）补充测试：队列中有 3 个等待者 `A`、`B`、`C`，`A` 的 wake 回调调用 `notify_one()`（或先入队 `D` 再调用 `notify_one()`），`B` 的 wake 回调 panic；`catch_unwind` 后断言 `C`（或 `D`）已被中继唤醒、新 `notified()` 返回 `Pending`（无残留 `stored_permit`）。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_sync --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_sync`
  - `bun tool/miriTest.js -p hio_sync`

标签: sync, notify, panic-safety, lost-wakeup

## 甄别结论

核对成立：`notify_waiter_li` 的 `stored_permit` 中继在 `waiter::notify_all` 正常返回后才执行，waker panic 展开会跳过，`DrainReset` 只复位状态不清 permit。

## 完成情况

已完成。

- `kernel/sync/src/notify.rs::Notify::notify_waiter_li`：重入调用（`drain_active` 为真）仍只委托 `waiter::notify_all` 请求下一轮；拥有排空轮次时在调用前构造栈守卫 `PermitRelay<'a>(&'a Notify)`。
- `PermitRelay::drop` 在正常返回或 waker panic 展开时都执行 `if stored_permit.replace(false) { notify_one(); }`，且晚于 `waiter::notify_all` 内部 `DrainReset` 清零 `drain_active`、`DrainGuard` 摘除哨兵，因此不会留下非法状态。
- 回归测试：`kernel/sync/tests/notify.rs::notify_broadcast_panic_relays_stored_permit`（`cfg(panic = "unwind")`）。A 的回调注册 D 并调用 `notify_one()` 存入 permit，B 的 waker panic；`catch_unwind` 后断言 C 被中继唤醒、D 仍为 `Pending`，`Notify` 回到 `IDLE_NOTIFY`（无残留 permit）。
- 验证：
  - `cargo test -p hio_chan -p hio_sync --all-features` 通过
  - `cargo +nightly clippy -p hio_chan -p hio_sync --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警
  - `cargo +nightly fmt -p hio_chan -p hio_sync -- --check` 通过
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
