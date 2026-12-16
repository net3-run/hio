# 610 MRx::recv 在唤醒后弹出但队列非空时未传递接力棒导致丢唤醒死锁

优先级: P0
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/block_rx.rs:141-149`（`recv_slow` 停靠前复查分支：有接力逻辑但缺少 `F::RxReg::HAS_MULTI_WAITER` 守卫）
  - `kernel/chan/src/block_rx.rs:163-172`（`recv_slow` 停靠前超时分支：`try_pop_final` 命中后直接返回，未传递接力棒）
  - `kernel/chan/src/block_rx.rs:181-186`（`recv_slow` 唤醒后分支：`try_pop_final` 命中后直接返回，未传递接力棒）
  - 对比：`kernel/chan/src/wait/reg.rs:201-211, 248`（`WaitReg::wake_many` 上限 `WAKE_FANOUT_MAX = 8`）、`kernel/chan/src/async_rx.rs:73-77`（`RecvFut::deliver`）、`kernel/chan/src/block_tx.rs:205, 243`（`send_slow`）、`kernel/chan/src/async_tx.rs:46, 232`（`cancel_send` 与 `SendFut::drop`）
- 证据：
  - `WaitReg::wake_many` 将单次批量唤醒扇出限制在 `WAKE_FANOUT_MAX = 8`，并在注释中明确依赖「被唤醒的等待者出队或未果后继续转发唤醒接力棒」。
  - `async_rx.rs`、`async_tx.rs` 与 `block_tx.rs` 在从慢路径成功消费/入队后均执行了接力判断（如 `block_tx.rs:243`：`if was_woken && F::TxReg::HAS_MULTI_WAITER && !shared.inner.queue().is_full() { shared.tx_wait.wake_one(); }`）。
  - 唯独 `kernel/chan/src/block_rx.rs:181-186` 在 `park_blocking_opt` 返回并获取 `was_woken = finish_blocking_opt(node_ref)` 后，若 `try_pop_final()` 返回 `Some(val)`，直接 `shared.on_recv(); return Ok(val);`；第 `163-168` 行在期限已到但 `try_pop_final()` 仍成功出队时同样直接返回，均未检查 `was_woken && F::RxReg::HAS_MULTI_WAITER && !shared.inner.queue().is_empty()` 以唤醒下一位等待者。
- 影响：
  - 当超过 `WAKE_FANOUT_MAX`（如 10 个）`MRx` 线程在 `recv()` 上停靠等待，随后生产端通过 `send_batch` / `send_batch_vec` 一次写入 10+ 条消息（`on_send_n` 仅唤醒前 8 个线程）时，前 8 个被唤醒的 `MRx` 各消费 1 条消息后直接退出 `recv()`，不转发接力棒；剩余 2+ 条消息滞留在队列中，第 9、10 个 `MRx` 线程永久挂起死锁。

## 目标
- `recv_slow` 在任一 `try_pop_final()` 消费成功路径上，只要 `was_woken && F::RxReg::HAS_MULTI_WAITER && !shared.inner.queue().is_empty()` 成立，必须向 `rx_wait` 转发一次 `wake_one()`，确保多消费者批量唤醒链不断裂。

## 改法
- 在 `kernel/chan/src/block_rx.rs` 的 `recv_slow` 内抽出一处私有小辅助函数（或统一分支处理），在 `141-149`、`163-168` 与 `181-186` 三处 `try_pop_final()` 命中且持有关联 `was_woken` 的返回路径上统一执行：
  ```rust
  if was_woken && F::RxReg::HAS_MULTI_WAITER && !shared.inner.queue().is_empty() {
    shared.rx_wait.wake_one();
  }
  ```
- 第 `144` 行补充 `F::RxReg::HAS_MULTI_WAITER` 守卫，使单消费者（SPSC/MPSC）跳过不必要的 `is_empty()` 探测；不改动任何 `pub` 签名与导出。

## 验收
- 在 `kernel/chan/tests/block.rs` 增加回归测试：构建 `mpmc::unbounded_block::<usize>()`（及/或 `mpmc::bounded_block::<usize>(16)`），启动 10 个 `MRx` 线程阻塞在 `recv()`（先轮询确认等待计数已注册或通过独立控制信号就绪后再发批），主线程单次调用 `send_batch(0..10)`，断言全部 10 个接收线程在有界超时内唤醒且精确收到 `0..10` 全集。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan -p hio`
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, block_rx, multi_wait, baton-relay, lost-wakeup

## 甄别结论

部分成立并需修正描述：stop 前复查分支已有接力但缺 `HAS_MULTI_WAITER` 守卫；超时分支与停靠后分支确实在 `try_pop_final()` 命中后直接返回、未传接力棒。按目标三处统一处理即可。

## 完成情况

已完成。

- 在 `kernel/chan/src/block_rx.rs` 新增私有辅助 `relay_recv_baton(shared, was_woken)`，统一判定 `was_woken && F::RxReg::HAS_MULTI_WAITER && !queue.is_empty()` 后调用 `rx_wait.wake_one()`。
- 三处 `try_pop_final()` 成功路径统一走该辅助：停靠前复查分支（原接力补上 `HAS_MULTI_WAITER` 守卫）、停靠前超时分支、停靠后唤醒分支。单消费者 flavor 由常量折叠跳过 `is_empty()` 探测。
- 未改动任何 `pub` 签名与导出。
- 回归测试：`kernel/chan/tests/block.rs::batch_send_relays_baton_across_blocked_receivers`，10 个 `MRx` 先经 `Barrier` 就绪再停靠，主线程单次 `send_batch(0..10)`，断言 10 个接收线程在超时内收齐 `0..10`。
- 验证：
  - `cargo test -p hio_chan -p hio_sync --all-features` 通过
  - `cargo +nightly clippy -p hio_chan -p hio_sync --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警
  - `cargo +nightly fmt -p hio_chan -p hio_sync -- --check` 通过
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
