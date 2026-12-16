# 583 Mock raw_fd_wait 消费就绪方向后残留空 Ready 状态导致取消泄漏槽位

优先级: P2
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/watch.rs:215-228`（`WatchState::cancel_raw`）
  - `kernel/mock/src/watch.rs:483-498`（`MockDriver::raw_fd_wait`）
- 证据：
  - 当同一 `handle` 上同时存在两个方向等待（例如任务 B 等待 `Write` 且已挂起在 `slot.wait`，任务 A 调用 `raw_fd_wait(handle, Read)` 消费了已注入的 `readable`）时，`raw_fd_wait`（`watch.rs:484-492`）将 `cur.readable` 置为 `false`，计算 `idle = !cur.readable && !cur.writable && !cur.hup && !cur.err` 为 `true`，但由于 `slot.wait.is_empty()` 为 `false`（B 仍在等待），`remove_raw` 不会执行。
  - 此时 `slot.ready` 被保留为 `Some(RawPollReady { readable: false, writable: false, hup: false, err: false })` 而非重置为 `None`。
  - 若任务 B 随后被 drop 取消，`WaitGuard` 调用 `cancel_raw`（`watch.rs:220-226`），其回收条件为 `slot.ready.is_none() && slot.wait.is_empty()`；因 `slot.ready` 仍为 `Some(...)`，`is_none()` 为 `false`，该空闲槽位永远滞留在 `raw_slab` 与 `raw_li` 中。
- 影响：带并发等待者的原始句柄在消费方向并取消剩余等待后泄漏 `RawWaitSlot` 与线性扫描表项，随取消次数累积拖慢 `raw_key`/`raw_key_of`。

## 目标
- 当 `raw_fd_wait` 消费完最后一个就绪标志且无挂起等待时立即回收槽位；若仍有挂起等待则将 `slot.ready` 清回 `None`，使最后一个等待取消时由 `cancel_raw` 回收槽位。

## 改法
- 在 `kernel/mock/src/watch.rs:491-492` 中，当 `idle` 为 `true` 时显式执行 `slot.ready = None;`，再以 `idle && slot.wait.is_empty()` 决定是否立即调用 `remove_raw(handle)`。

## 验收
- 在 `kernel/mock/tests/wait_identity.rs` 补充回归测试：在 `handle` 上先挂起 `Write` 等待 B，注入 `readable`，由 `Read` 等待 A 消费后再 drop B，确认再次以同一 `handle` 注册并检查状态时无残留死槽且后续写入就绪可正常完成（或通过单测验证 `raw_li` / `raw_slab` 为空）。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, watch, raw_handle, leak

## 甄别结论

核对成立：`raw_fd_wait` 消费方向后仅以 `idle && wait.is_empty()` 决定是否 `remove_raw`，`slot.ready` 保留 `Some(全 false)`，最后一个等待取消时 `cancel_raw` 的 `ready.is_none()` 条件不成立，槽位泄漏。

## 完成情况（2026-12-14）

- 修复 `kernel/mock/src/watch.rs` 的 `MockDriver::raw_fd_wait`：消费方向后若 `readable/writable/hup/err` 全为 `false`，显式 `slot.ready = None;`，再以 `slot.wait.is_empty()` 决定是否 `remove_raw`。这样仍有挂起等待时保留槽位但清掉空就绪态，最后一个等待取消时 `cancel_raw` 的 `ready.is_none()` 条件成立并可回收。
- 新增只读观测 `WatchState::raw_slot_cnt` 与 `MockDriver::raw_wait_slot_cnt`（原始就绪等待槽数量），并在 `kernel/mock/i18n/en/README.md`、`i18n/zh/README.md` 的驱动接口列表补充说明。
- 回归测试：`kernel/mock/tests/wait_identity.rs` 新增 `raw_slot_reclaimed_after_consumed_ready_then_cancel`。同一 handle 先挂起 `Write` 等待，注入 `readable` 后写等待重新挂起，再由 `Read` 等待消费该标志；断言槽位仍为 1，drop 写等待后槽位归 0，且同一 handle 再次注册仍可正常观察到 `writable`。
- 验证：临时回退修复后该测试在旧实现上失败；恢复后全量 `hio_mock` 测试与指定 clippy 通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
