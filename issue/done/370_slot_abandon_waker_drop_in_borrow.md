# 370 InFlightSlot::abandon 与取消路径释放槽位时在借用内析构 Waker

优先级: P1
批次: R1
前置依赖: 无

## 现象
- 位置：
  - `kernel/slab/src/slot.rs:504-551`（`InFlightSlot::abandon` 与 `InFlightSlot::abandon_keep_ctx`）
  - `kernel/slab/src/paged.rs:313-340`（`PagedSlab::free` 调用 `InFlightSlot::reset_free_known` -> `clear_slow` `kernel/slab/src/slot.rs:606-610`）
  - 持有 `RefCell::borrow_mut()` 调用上述方法的后端取消路径：
    - `kernel/uring/src/cancel/mod.rs:521,584-590,617`（`OpFuture::drop`）
    - `kernel/uring/src/uring/deadline.rs:165,193-198`（`StandaloneTimeoutWait::drop`）
    - `kernel/win/src/iocp/slot.rs:21,25,54-68`（`abandon_slot_in` -> `orphan_slot`）
    - `kernel/bare/src/driver/core.rs:410-414` 与 `kernel/bare/src/driver/slot.rs:181,186-187`（`BareDriver::cancel_slot` -> `BareSlotTable::cancel`）
    - `kernel/mock/src/driver/fut.rs:144-150` 与 `kernel/mock/src/driver/inner.rs:822,838`（`MockBufFuture::drop` -> `MockInner::abandon`）
- 证据：
  - `InFlightSlot::register_waker`（`kernel/slab/src/slot.rs:408-410`）明确约定：`Returns the displaced waker so the caller drops it after releasing its driver borrow: a waker destructor is user code and may re-enter the driver, which would panic on the live borrow.` 仓内 `WakerSlot`、`SignalTable`、`WaitSet` 与 `PagedSlab::take_waker_li` 也均交还 `Waker` 给调用方在借用外释放。
  - 然而 `InFlightSlot::abandon`（`slot.rs:505`）、`InFlightSlot::abandon_keep_ctx`（`slot.rs:538`）及 `InFlightSlot::clear_slow`（`slot.rs:607`）均直接执行 `self.waker = None;`。
  - 当处于 `Waiting` / `PendingNotif` 态的 future 在未完成前被 drop，所有上述后端都在 `RefCell::borrow_mut()` 存活期间调用 `slot.abandon`、`slot.abandon_keep_ctx` 或 `self.slab.free(key)`（`hio_mock` 的 `staged_sq` 分支与 `hio_bare` 的 `in_queue` 分支），导致用户 `Waker::drop` 在借用未释放时执行。
- 影响：若 `Waker` 的析构函数重入驱动（如 `kernel/win/tests/waker_reentry.rs` 与 `kernel/bare/tests/waker_reentry.rs` 覆盖的自定义 waker），取消在途 future 会触发 `RefCell` `BorrowMutError` panic；若该 cancel 发生在栈展开期间，将直接导致进程 abort。

## 目标
- `InFlightSlot::abandon`、`InFlightSlot::abandon_keep_ctx` 与取消路径的 `PagedSlab` 释放均把持有的 `Option<Waker>` 交还调用方，不在 `RefCell::borrow_mut()` 期间析构 `Waker`。

## 改法
- 在 `kernel/slab/src/slot.rs` 将 `InFlightSlot::abandon` 与 `InFlightSlot::abandon_keep_ctx` 的返回类型改为 `(bool, Option<Waker>)`，使用 `let displaced = self.waker.take();` 替代 `self.waker = None;`，随原释放标志一并返回。
- 在 `kernel/slab/src/paged.rs` 抽取私有 `free_inner` 供 `free` 与新增的 `pub fn free_take_waker(&mut self, key: SlotKey) -> (bool, Option<Waker>)` 共用；`free_take_waker` 在 `reset_free_known` 之前通过 `slot_nn.as_mut().take_waker()` 取出并返还 `Option<Waker>`，保持已完成热路径 `free(&mut self, key: SlotKey) -> bool` 零额外开销。
- 同步修改全部直接调用方，在退出 `RefCell` 借用后再 `drop(displaced)`：
  - `kernel/uring/src/cancel/mod.rs`（`OpFuture::drop`）与 `kernel/uring/src/uring/deadline.rs`（`StandaloneTimeoutWait::drop`）
  - `kernel/win/src/iocp/slot.rs`（`orphan_slot` 返回 `Option<Waker>` 交由 `abandon_slot_in` 在 `drop(inner)` 后释放）
  - `kernel/bare/src/driver/slot.rs` 与 `kernel/bare/src/driver/core.rs`（`BareSlotTable::cancel` 在 `in_queue` 分支改调 `free_take_waker` 并返回 `Option<Waker>` 给 `BareDriver::cancel_slot` 在借用块外析构）
  - `kernel/mock/src/driver/inner.rs` 与 `kernel/mock/src/driver/fut.rs`（`MockInner::abandon` 在 `staged_sq` 分支改调 `free_take_waker` 并返回 `(Option<B>, Option<Waker>)` 给 `MockBufFuture::drop` 在 `borrow_mut()` 结束后析构）
- 同步更新 `kernel/slab/tests/slot.rs` 与 `kernel/slab/tests/paged.rs` 中对新返回值的调用。

## 验收
- 在 `kernel/slab/tests/slot.rs` 与 `kernel/slab/tests/paged.rs` 验证对 `Waiting` / `PendingNotif` 槽位调用 `abandon`、`abandon_keep_ctx` 与 `free_take_waker` 返回原 `Waker`，且返回前 `Waker` 未被析构。
- 在 `kernel/mock` 与 `kernel/bare` 补充取消重入回归测试：使用在 `Waker::drop` 中借用驱动的自定义 waker 轮询一次未完成 future 后立即 drop（覆盖 `submit_all = false` 的未刷新队列分支及在途分支），确认无 `BorrowMutError`、重入探测执行且 waker 仅析构一次。
- 执行：
  - `./test.sh -p hio_slab -p hio_mock -p hio_bare`
  - `bun tool/miriTest.js -p hio_slab -p hio_mock -p hio_bare`
  - `bun tool/sliceCheck.js`
  - `bun tool/winCheck.js`
  - 若验证 Linux/Windows 真机路径，追加 `bun tool/testRun.js -H <linux_host> -p hio_uring --all-features` 与 `bun tool/testRun.js -H <win_host> -p hio_win --all-features`。

标签: slab, slot, waker, cancellation

## 甄别结论（2026-12-14）

- 成立：`InFlightSlot::abandon` / `abandon_keep_ctx` / `clear_slow` 直接 `self.waker = None`，在驱动的 `RefCell::borrow_mut()` 期间析构用户 `Waker`；与同文件 `register_waker` 明确约定的“交还调用方、借用外析构”相悖。uring/win/bare/mock 的取消路径均在借用内调用。
- 目标与改法采纳：`abandon*` 返回 `(bool, Option<Waker>)`，`PagedSlab` 增加 `free_take_waker`，全部直接调用方在结束借用后 `drop`；完成热路径 `free` 保持零额外开销。
- 待实现（lane waker_drop，跨 crate）。

## 完成情况（2026-12-14）

- 实现：`InFlightSlot::abandon` / `abandon_keep_ctx` / `reset_free_known` / `clear_slow` 改为交还 `Option<Waker>`；`PagedSlab` 抽出 `free_inner` 并新增 `free_take_waker`，完成热路径 `free` 仍零额外开销。uring/win/bare/mock/fsblock 六个调用点在结束 `borrow_mut` 后析构 waker。
- 验证：slab/mock/bare 298 项测试通过（含 mock/bare 取消重入回归、slab 返回 waker 未提前析构断言）；uring/win 交叉 clippy 通过；workspace clippy 0。
- 注意：`InFlightSlot::abandon` 返回类型变化属公开 API 破坏性变更，已记入 CHANGELOG。
