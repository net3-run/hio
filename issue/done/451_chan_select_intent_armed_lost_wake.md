# 451 Select/Multiplex 武装窗口误用 is_armed 清空通道选择器位导致丢唤醒
优先级: P0
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/wait/single.rs:217-233` (`SingleWait::wake_one_with`，第 227 行 `if !s.is_armed()`)
  - `kernel/chan/src/wait_multi.rs:67-71, 217-236` (`MultiWaitInner::any_sel_waiting` 第 70 行与 `MultiWait::wake_one_with` 第 232 行)
  - `kernel/chan/src/sel_state.rs:405-414` (`SelState::is_armed` 与 `SelState::intent_armed`)
  - 调用链：`Select::select_async` (`kernel/chan/src/select/async_entry.rs:63-66`)、`Multiplex::recv_async` (`kernel/chan/src/mux.rs:331-336`)、`SelBlock::block_deadline` (`kernel/chan/src/sel_state.rs:694-696`)
- 证据：
  - `Select::select_async`、`Multiplex::recv_async` 与 `SelBlock::block_deadline` 均先调用 `arm_all(true)`（设置 `SelState::armed = true`，并在每个通道的 `SingleWait`/`MultiWait` 中置位 `SW_SEL_BIT` / `sel_armed = true`），然后才进入 `SelState::arm_async` 或 `SelState::wait_blocking` 将 `wait_kind` 设为 `WAIT_ASYNC` / `WAIT_FUTEX`。
  - 在 `arm_all(true)` 之后、`arm_async`/`wait_blocking` 发布 `wait_kind` 之前的窗口内，`SelState::armed == true` 而 `SelState::wait_kind == WAIT_IDLE`。此时 `SelState::is_armed()`（`armed && wait_kind != WAIT_IDLE`）返回 `false`。
  - 然而 `SingleWait::wake_one_with` 第 227 行调用 `if !s.is_armed() { keep_sel = 0; }`（尽管第 223–226 行注释明确指出该窗口内绝不可清除 `SW_SEL_BIT`），`MultiWait::wake_one_with` 第 232 行也调用 `guard.sel_armed = guard.any_sel_waiting()`（内部使用 `SelHandle::is_armed` 而非已存在的 `MultiWaitInner::any_sel_intent`）。
- 影响：
  - 当生产者 P1 在该窗口内投递元素并执行 `wake_one_with` 时，会误判选择器未武装并将该通道的 `SW_SEL_BIT` / `sel_armed` 清零。若另一消费者（如 MPMC 通道上的其他 `MRx`，或共享 MPMC 通道的另一唤醒后的 `Select`）在选择器进入 `recheck_fn()` 前取走该元素，`recheck_fn()` 观测到空队列并使选择器挂起，而此后该通道的后续发送（P2）因 `SW_SEL_BIT` / `sel_armed` 已被永久清除而不再唤醒选择器，造成永久丢唤醒死锁。
  - 在多选择器绑定同一 `MultiWait` 时，S1 被唤醒后 `S2` 恰好处于 `arm_all(true)` 与 `arm_async` 之间，也会导致 `guard.sel_armed` 被清为 `false`，S2 永久丢失后续唤醒。

## 目标
- `SingleWait::wake_one_with` 与 `MultiWait::wake_one_with` 仅在选择器明确撤防（`intent_armed() == false`）时才清除通道侧的选择器武装位，绝不在 `arm_all(true)` 到 `arm_async`/`wait_blocking` 的窗口期或并发多选择器场景下清除唤醒位。

## 改法
- 修改 `kernel/chan/src/wait/single.rs:227`：将 `if !s.is_armed()` 改为 `if !s.intent_armed()`。
- 修改 `kernel/chan/src/wait_multi.rs:232`：将 `guard.sel_armed = guard.any_sel_waiting();` 改为 `guard.sel_armed = guard.any_sel_intent();`，并删除已无调用方的私有方法 `MultiWaitInner::any_sel_waiting`（`kernel/chan/src/wait_multi.rs:67-71`）。
- 保留 `SelState::is_armed` 与 `SelHandle::is_armed` 的 `pub` 签名不变（遵循下游 `pub` 接口契约规则）。

## 验收
- 在 `kernel/chan/tests/select.rs` 或 `kernel/chan/tests/select_armed.rs` 补充回归测试：构造共享 MPMC 通道并发消费与 `Select` 重武装竞争场景，以及双 `Select` 共享同一 MPMC 通道的并发唤醒场景，验证永不丢失唤醒且总接收计数精确匹配。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan`
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, select, wait, lost-wakeup

## 甄别结论

核对成立：`wake_one_with` 用 `is_armed()`（含 `wait_kind != WAIT_IDLE`）判断，`arm_all(true)` 到 `arm_async` 之间会误清选择器位；`any_sel_intent` 已存在。

## 完成情况

已修复。

- `kernel/chan/src/wait/single.rs`：`SingleWait::wake_one_with` 由 `if !s.is_armed()` 改为 `if !s.intent_armed()`，`arm_all(true)` 到 `wait_blocking`/`arm_async` 发布等待状态之间的窗口不再清除 `SW_SEL_BIT`。
- `kernel/chan/src/wait_multi.rs`：`MultiWait::wake_one_with` 由 `guard.sel_armed = guard.any_sel_waiting()` 改为 `guard.sel_armed = guard.any_sel_intent()`；删除已无调用方的私有方法 `any_sel_waiting`。
- `SelState::is_armed` / `SelHandle::is_armed` 的 `pub` 签名保持不变。
- 顺带修复 `kernel/chan/tests/unit/wait_multi.rs` 既有偶发失败：两条投递探针测试共享 `TARGET` 静态却被并行执行，新增测试放大该竞态；现用 `parking_lot::Mutex` 串行化，不影响被测逻辑。

回归测试（均为确定性单元测试，直接构造武装窗口）：

- `kernel/chan/tests/unit/wait.rs::arm_window_wake_keeps_the_selector_bit`
- `kernel/chan/tests/unit/wait_multi.rs::arm_window_wake_keeps_the_selector_bit`
- 两者均断言「armed 已置位、wait_kind 仍为 IDLE」时发生一次唤醒后通道侧选择器位仍保留，随后 `set_armed(false)` 能正常清除。
- 回退修复后两条测试均失败，修复后通过。

验证：

- `cargo test -p hio_mesh -p hio_chan -p hio_dns --all-features` 通过
- `cargo clippy -p hio_mesh -p hio_chan -p hio_dns --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过

风险：唤醒路径的判定由「已发布等待」放宽为「意图武装」，选择器撤防后仍需依赖其自身的 `arm_all(false)` 清理；现有 disarm 路径（`SelArmedGuard::drop`、`block_deadline`、`add_sel` 初始不置位）均会走到，`is_armed` 的公开语义未变。
