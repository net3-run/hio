# 751 Mock WatchState::set_raw_fd_ready 注入全 false 标志会构造不可回收的 RawWaitSlot

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/watch.rs:235-250`（`WatchState::set_raw_fd_ready`）
  - `kernel/mock/src/watch.rs:220-233`（`WatchState::cancel_raw`）
  - `kernel/mock/src/watch.rs:475-479,496-500`（`MockDriver::raw_fd_wait`）
- 证据：
  - #583 修复了 `raw_fd_wait` 消费完最后一个标志后保留 `Some(RawPollReady { readable: false, writable: false, hup: false, err: false })` 导致 `cancel_raw` 无法回收槽位的问题，使 `slot.ready` 维持“只要为 `Some` 就至少有一位为 `true`”的不变量。
  - 但注入入口 `WatchState::set_raw_fd_ready`（`watch.rs:235-250`）未过滤全 `false` 的 `RawPollReady::default()`：
    ```rust
    let key = self.raw_key(handle);
    ...
    let ready = slot.ready.get_or_insert_with(RawPollReady::default);
    ```
  - 当调用 `driver.set_raw_fd_ready(handle, RawPollReady::default())` 时，即使此前无就绪状态也会创建槽位并将 `slot.ready` 设为 `Some(全 false)`，同时唤醒全部已挂起等待者。由于 `raw_fd_wait` 的 `matched` 要求至少有一个方向或终端标志为 `true`，该 `Some(全 false)` 永远不会被消费；后续挂起的等待被取消时，`cancel_raw` 因 `slot.ready.is_none()` 为 `false` 而永久泄漏该槽位。
- 影响：注入空 `RawPollReady` 会破坏 `RawWaitSlot::ready` 的非空不变量，导致虚假唤醒与原始就绪槽位永久泄漏。

## 目标
- `WatchState::set_raw_fd_ready` 忽略全 `false` 的 `RawPollReady` 注入，不创建新槽位、不写入空 `Some(...)`、也不无故唤醒等待者，保证 `RawWaitSlot::ready` 若为 `Some` 则至少有一个标志为 `true`。

## 改法
- 在 `kernel/mock/src/watch.rs` 抽取私有 `const fn is_empty_ready(flags: RawPollReady) -> bool { !flags.readable && !flags.writable && !flags.hup && !flags.err }`，在 `WatchState::set_raw_fd_ready` 开头增加早退（`if is_empty_ready(flags) { return Vec::new(); }`），并在 `raw_fd_wait:496` 复用该辅助函数。

## 验收
- 在 `kernel/mock/tests/wait_identity.rs` 新增回归测试（记录 `let before = wake_cnt(id)` 断言 `wake_cnt(id) == before` 避免线程复用干扰）：对空驱动及已有挂起等待的句柄调用 `drv.set_raw_fd_ready(handle, RawPollReady::default())`，断言不新增空闲槽位（未挂起时 `raw_wait_slot_cnt() == 0`）、不误唤醒挂起等待，且取消挂起等待后 `raw_wait_slot_cnt() == 0`。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, watch, raw_handle, leak

## 结论
- 在 `kernel/mock/src/watch.rs` 抽取 `const fn is_empty_ready(flags: RawPollReady) -> bool` 供 `set_raw_fd_ready`（全 `false` 早退）与 `raw_fd_wait` 复用，杜绝构造不可回收的空就绪槽位与虚假唤醒；在 `kernel/mock/tests/wait_identity.rs` 补充回归测试。
- 验证：`./test.sh`、`cargo +nightly clippy --workspace ...` 与 `bun tool/miriTest.js -p hio_mock` 均通过。
