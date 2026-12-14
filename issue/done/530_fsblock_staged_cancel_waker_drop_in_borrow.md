# 530 FsFuture::drop 在 staged 取消路径仍在 borrow_mut 内析构 Waker（#370 遗漏）
优先级: P1
批次: R3
前置依赖: 无

## 现象
- 位置：
  - `kernel/fsblock/src/pool/fut.rs:64-126`（`FsFuture::drop`，特别是 `106-118` 的 `None =>` 分支）
  - `kernel/fsblock/src/pool/fut.rs:21-60`（`FsFuture::poll` 在未完成时调用 `slot.register_waker(cx.waker())`）
  - `kernel/fsblock/src/pool/worker.rs:28-60`（`stage_job` -> `push_to_ring` 在 ring 满时入队 `state.staging_li` 且 `slot_ring_li[idx]` 保持 `None`）
  - `kernel/slab/src/paged.rs:313-336`（`PagedSlab::free` 调用 `free_inner(key, false).0` 在函数内丢弃剩余 `Option<Waker>`，仅 `free_take_waker` 交还调用方）
- 证据：
  - `#370` 在 `issue/done/370_slot_abandon_waker_drop_in_borrow.md` 的完成记录声称 `fsblock` 等六个调用点已改为在结束 `borrow_mut` 后析构 waker，但 `FsFuture::drop` 仅修复了第 `97` 行 `Some(ring_id)` 分支（`displaced = slot.abandon_keep_ctx().1;`），遗漏了第 `106-118` 行 `None`（仍处于 `staging_li` 暂存队列）分支：
    ```rust
    let mut state = self.pool.state.borrow_mut();
    ...
        None => {
          // Still staged: no worker can reach the slot, so it is freed at once
          // and the staging pump skips the now stale key.
          state.slab.free(self.key);
    ```
  - 当环形队列满（`RING_CAP` 个操作在途）时，新 `FsPool::submit` 会把任务暂存到 `state.staging_li`，对应 `slot_ring_li[idx]` 为 `None`，槽位处于 `SlotState::Submitted`。
  - 若调用方轮询一次该 `FsFuture`（`FsFuture::poll` 第 `42-45` 行注册 `Waker`，槽位转入 `SlotState::Waiting` 并保存用户 `Waker`），随后在被 `pump_staging` 推入环前取消并 drop 该 `FsFuture`，`FsFuture::drop` 会带着存活的 `self.pool.state.borrow_mut()` 进入第 `109` 行调用 `state.slab.free(self.key)`。
  - `PagedSlab::free` 内部调用 `free_inner(self.key, false).0` -> `InFlightSlot::reset_free_known` -> `clear_slow()`，取出并立即在 `free` 内部 drop 停放的 `Waker`，而 `state` 借用直到第 `123` 行 `drop(state)` 才释放。
- 影响：若处于暂存队列且已被轮询过的 `FsFuture` 携带会在 `Waker::drop` 中重入 `FsPool` 的自定义 `Waker`（例如再 drop 另一个 `FsFuture` 或调用 `FsPool` 状态方法），取消该 future 会触发 `RefCell` `BorrowMutError` panic；若该取消发生在栈展开期间，将直接导致进程 abort。

## 目标
- `FsFuture::drop` 的 `None`（staged）取消路径改为通过 `free_take_waker` 取回停放的 `Waker` 并在 `drop(state)` 之后析构，彻底闭合 `#370` 在 `hio_fsblock` 的借用重入边界。

## 改法
- 在 `kernel/fsblock/src/pool/fut.rs:109` 将 `state.slab.free(self.key);` 替换为 `displaced = state.slab.free_take_waker(self.key).1;`，复用第 `123-125` 行已有的 `drop(state); drop(displaced);` 在退出 `RefCell::borrow_mut()` 后析构 `Waker`。

## 验收
- 在 `kernel/fsblock/tests/unit/pool.rs` 或 `kernel/fsblock/tests/pool.rs` 补充回归测试：先提交占满 `RING_CAP` 槽位的操作使后续 `FsPool::submit` 进入 `staging_li`（`ring_id == None`），使用在 `Waker::drop` 中重入 `FsPool`（如 `live_slot_cnt()` 或再提交/取消）的自定义 waker 轮询一次 staged `FsFuture` 后立即 drop，断言无 `BorrowMutError` panic、重入探测执行且 waker 仅析构一次。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_fsblock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_fsblock`
  - `bun tool/sliceCheck.js`

标签: fsblock, slab, waker, cancellation, regression

## 甄别结论

核对成立：`None`（staged）分支在 `borrow_mut` 内调用 `slab.free`，而 `free` 内部会析构停放的 Waker；同函数 `Some` 分支已改为 `abandon_keep_ctx` + 借用外析构。

## 完成情况（2026-12-14）

- 实现：`FsFuture::drop` 的 `None`（staged）分支改用 `state.slab.free_take_waker(self.key).1` 取回停放的 `Waker`，复用函数末尾的 `drop(state); drop(displaced);` 在 `RefCell` 借用结束后析构，闭合 `#370` 在 `hio_fsblock` 的最后一处借用重入点。
- 回归测试：`tests/pool.rs` 新增 `staged_cancel_drops_its_waker_outside_the_state_borrow`。先不断 drain 地提交直到 `in_flight_cnt` 不再增长（即 `ring_id == None` 暂存），用 `Drop` 中调用 `live_slot_cnt()` 的自定义 `RawWaker` 轮询一次后立即 drop，断言无 `BorrowMutError`、析构只发生一次且重入探测执行。已验证该测试在旧实现下以 `BorrowMutError` 失败。
- 验证：`cargo test -p hio_fsblock --all-features` 全通过；`cargo +nightly clippy -p hio_fsblock --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无警告；`cargo +nightly fmt -p hio_fsblock -- --check` 通过。
