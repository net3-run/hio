# 580 Mock run_in_flight 在流写 WouldBlock 重试时虚增完成计数并可在乱序下绕过退避重入

优先级: P1
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/driver/inner.rs:249-302`（`MockInner::run_in_flight`）
  - `kernel/mock/src/driver/inner.rs:324-358`（`MockInner::complete_op`）
- 证据：
  - `complete_op`（`inner.rs:347-357`）在非取消流写操作（`Send`/`SendZc`/`SendVec`/`SendFile`）遇到 `WouldBlock` 时，将请求设为 `retry.due_ns = now.saturating_add(NS_PER_MS)` 放回 `in_flight_li` 并提前 `return`，此时并未完成槽位也未递增 `chaos.stat.complete_cnt`。
  - 但 `complete_op` 返回 `()`，导致 `run_in_flight`（`inner.rs:296-299`）无条件执行 `done_cnt += 1;` 并重置 `budget = ready.len();`。
  - 更严重的是，当 `reorder_pct > 0` 且 `pick != idx` 选中的 `cand` 恰好为流写并触发 `WouldBlock` 回队后，`cand` 的 `key` 仍在 `ready` 队列中；后续同一轮 `while` 循环弹出该 `key` 时，`inner.rs:268-274` 只检查 `!self.is_op_ready(op)`（流写恒为 `true`）而未检查 `op.due_ns <= now`，会于同一 `tick` 内绕过 `NS_PER_MS` 退避再次执行 `cand`。若 `in_flight_li` 中存在多个满管流写且 `reorder_pct = 100`，`ready.push_back(key)` 与 `budget = ready.len()` 会反复重置并在同一步内多次空转及虚增 `done_cnt`。
- 影响：`MockDriver::tick()` / `IoDriver::submit_wait()` 在零操作完成时返回 `done_cnt > 0`，破坏 `WouldBlock` 至少推迟 1 个虚拟 tick 重试的契约，并在开启 `reorder_pct` 时引发同 step 重复重试与空转。

## 目标
- `run_in_flight` 仅在操作真正完成时递增 `done_cnt` 并重置扫描预算；被 `WouldBlock` 推迟至 `due_ns > now` 的操作在同一 `tick` 内不再重复执行。

## 改法
- 将 `MockInner::complete_op` 返回类型改为 `bool`：在 `WouldBlock` 重试提前返回分支（`kernel/mock/src/driver/inner.rs:356`）返回 `false`，其余实际完成路径末尾返回 `true`。
- 在 `MockInner::run_in_flight`（`kernel/mock/src/driver/inner.rs:268-300`）：
  - 在 `let op = &self.in_flight_li[idx];` 后增加 `if op.due_ns > now { continue; }`（不推回 `ready`，该操作已调度至未来 tick）。
  - 按 `complete_op` 返回值更新计数与预算：返回 `true` 时执行 `done_cnt += 1; budget = ready.len();`；返回 `false` 时不递增 `done_cnt`，仅当 `pick != idx` 将原 `key` 推回 `ready` 时执行 `budget += 1` 以保证原候选本轮仍有机会被检查。

## 验收
- 在 `kernel/mock/tests/driver.rs` 新增回归测试：使用 `ChaosCfg::new(seed).with_pipe_cap(4).with_reorder_pct(100)`，向未排空的同一流管道提交两笔超过 `pipe_cap` 的 `tcp_send` 并把管道写满，再额外挂起一笔受阻读；断言后续 `driver.tick()` 返回 `0` 且 `chaos_stat().complete_cnt` 不变，排空管道后两笔写再正常完成。
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, driver, chaos, backpressure

## 甄别结论

核对成立：`complete_op` 返回 `()`，`WouldBlock` 回队后 `run_in_flight` 仍 `done_cnt += 1` 并重置预算；ready 重弹路径只查 `is_op_ready`，未查 `due_ns`，`reorder_pct` 下可在同一 tick 绕过退避。

## 完成情况（2026-12-14）

- 修复 `kernel/mock/src/driver/inner.rs`：
  - `MockInner::complete_op` 改为返回 `bool`，`WouldBlock` 回队分支返回 `false`，真正完成（含槽位已失效的 `return true`）返回 `true`。
  - `run_in_flight` 在按 key 重弹后先检查 `op.due_ns > now` 并 `continue`，被推迟的写不会在同一 tick 绕过退避。
  - 仅当 `complete_op` 返回 `true` 时 `done_cnt += 1` 并重置扫描预算；返回 `false` 且 `pick != idx` 时 `budget += 1`，保证原候选本轮仍会被复查，扫描预算不因重排而虚耗。
- 回归测试：`kernel/mock/tests/driver.rs` 新增 `wouldblock_retry_does_not_count_as_completion`。用 `ChaosCfg::new(3).with_pipe_cap(4).with_reorder_pct(100)` 写满管道后挂起两笔超 `pipe_cap` 的 `tcp_send` 与一笔受阻读，断言连续两次 `tick()` 均为 `0` 且 `complete_cnt` 不变；排空后两笔写各自以短写完成，`complete_cnt` 精确增加 2（另计入测试自身的读完成）。
- 验证：临时回退修复后该测试在旧实现上失败；恢复后 `cargo test -p hio_mock --all-features` 与指定 clippy 均通过。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
