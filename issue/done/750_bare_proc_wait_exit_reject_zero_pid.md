# 750 BareDriver::proc_wait_exit 未校验 pid == 0 导致向网络环提交无效描述符

优先级: P1
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/bare/src/watch.rs:354-363`（`BareDriver::proc_wait_exit`）
  - 对照：`kernel/bare/src/proc.rs:33-36`（`BareDriver::proc_kill`）
  - 对照：`kernel/mock/src/watch.rs:380-383`、`kernel/mac/src/watch.rs:621-624`、`kernel/win/src/watch/driver.rs:144-147`
- 证据：
  - `BareDriver::proc_kill`（`proc.rs:33-36`）显式拒绝 `pid == 0` 并返回 `BareError::InvalidInput`；同仓 `mock`、`mac`、`win` 的 `proc_wait_exit` 均在入口校验 `pid == 0` 并返回 `InvalidInput`（Linux 在 `kernel/linux_sys/src/watch.rs:859-861` 的 `open_pidfd` 中显式校验 `pid == 0` 并返回 `InvalidInput`）。
  - `BareDriver::proc_wait_exit`（`watch.rs:354-363`）未检查 `pid == 0`，直接构造 `op::PROC_WAIT` 请求（`handle: 0`）调用 `BareDecodeFuture::new(self, BareQueue::Net, req, decode_proc, None)`。
- 影响：传入 `pid == 0` 时，裸机驱动不会立即返回 `ErrorKind::InvalidInput`，而是消耗一个完成槽位并向网络队列提交无效的 `PROC_WAIT(handle = 0)` 描述符，导致等待永久挂起或触发板级未定义行为，破坏跨后端一致的 `WatchDriver` 契约。

## 目标
- `BareDriver::proc_wait_exit(0)` 在分配槽位和入队描述符之前返回 `ErrorKind::InvalidInput`，与 `BareDriver::proc_kill` 及其他平台后端保持一致。

## 改法
- 在 `kernel/bare/src/watch.rs:354-363` 的 `BareDriver::proc_wait_exit` 开头增加：
  ```rust
  if pid == 0 {
    return Err(BareError::InvalidInput.into());
  }
  ```
  （`kernel/bare/src/error.rs:48-54` 已将 `BareError::InvalidInput` 门控在 `feature = "watch"` 下，不会引入无用变体告警。）

## 验收
- 在 `kernel/bare/tests/bare_sim.rs`（`#[cfg(feature = "watch")]`）将 `ErrorKind` 导入门控放宽至 `#[cfg(any(feature = "fs", feature = "watch"))]` 并补充回归测试：调用 `driver.proc_wait_exit(0)` 立即返回 `ErrorKind::InvalidInput`，且 `driver.live_slot_cnt() == 0`、`driver.stage_cnt() == 0`、`driver.submit_cnt() == 0`。
- 执行：
  - `./test.sh -p hio_bare`
  - `bun tool/miriTest.js -p hio_bare`
  - `bun tool/sliceCheck.js`
  - `cargo +nightly clippy -p hio_bare --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: bare, watch, proc, validation

## 结论
- 在 `BareDriver::proc_wait_exit` 入口校验 `pid == 0` 直接返回 `BareError::InvalidInput`，并在 `kernel/bare/tests/bare_sim.rs` 放宽 `ErrorKind`/`PathView` 的特性门控至 `any(feature = "fs", feature = "watch")` 后补充回归测试。
- 验证：`cargo test -p hio_bare --no-default-features --features watch --test bare_sim`、`./test.sh`、`bun tool/sliceCheck.js` 及 `bun tool/miriTest.js -p hio_bare` 中 `bare_sim`（24 passed）均通过（注：既有的 `waker_reentry.rs` 在 Miri 下存在与本次无关的孤儿页泄漏）。
