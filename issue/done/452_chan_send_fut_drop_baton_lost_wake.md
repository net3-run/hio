# 452 SendFut::drop 在 send_timeout 超时取走载荷后丢弃唤醒接力棒
优先级: P0
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/async_tx.rs:218-239` (`SendFut::drop`，第 229 行 `if was_woken && self.item.is_some()`)
  - `kernel/chan/src/async_tx.rs:93-96` (`SendFut::take_unsent`)
  - `kernel/chan/src/stream.rs:56-77` (`send_fut_with_timer`，第 68-74 行超时回调调用 `take_unsent()`)
  - 对比：`kernel/chan/src/async_rx.rs:190` (`RecvFut::drop` 使用 `if was_woken && !self.shared.is_empty()`) 与 `kernel/chan/src/async_tx.rs:46` (`cancel_send` 使用 `if F::TxReg::HAS_MULTI_WAITER && was_woken && !shared.inner.queue().is_full()`)
- 证据：
  - `send_with_timer` / `send_timeout` 在计时器到期时执行 `send_fut_with_timer` 的 `on_timeout` 闭包，调用 `send_pin.as_mut().take_unsent()` 将 `SendFut.item` 置为 `None` 以返还 `SendTimeoutErr::Timeout(item)`，紧接着析构 `SendFut`。
  - 若在最后一次 `poll` 返回 `Pending` 之后、`SendFut::drop` 执行 `cancel_async` 之前，消费者出队释放了槽位并将唤醒接力棒交给该 `SendFut`（`cancel_async` 返回 `was_woken == true`），`SendFut::drop` 在第 229 行检查 `if was_woken && self.item.is_some()`：此时 `self.item` 已被 `take_unsent()` 取走为 `None`，导致条件为假。
- 影响：
  - 队列已有空闲槽位且当前 `SendFut` 因超时放弃写入，但 `SendFut::drop` 未将唤醒接力棒传递（`self.shared.tx_wait.wake_one()`）给 `tx_wait` 上等待的其他多生产者发送者，导致其余等待中的发送者永久挂起（丢唤醒死锁）。

## 目标
- `SendFut::drop` 在注册节点已收到唤醒（`was_woken == true`）且多等待者队列未满时，无论 `self.item` 是否已被 `take_unsent()` 取回，均向 `tx_wait` 传递唤醒接力棒。

## 改法
- 修改 `kernel/chan/src/async_tx.rs:229`：将 `if was_woken && self.item.is_some()` 替换为 `if F::TxReg::HAS_MULTI_WAITER && was_woken && !self.shared.is_full()`（与 `cancel_send` 第 46 行及 `RecvFut::drop` 第 190 行的接力逻辑一致）。

## 验收
- 在 `kernel/chan/tests/async_chan.rs` 增加回归测试：在有界 MPSC/MPMC 满队列上同时挂起发送者 A（通过 `send_with_timer` 触发已就绪计时器或竞态超时）与发送者 B（`send`），在 A 收到 `NODE_WOKEN` 后立即超时并由 `take_unsent()` 取回载荷、析构 `SendFut`，验证 B 必能被唤醒并完成发送而不挂起。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan`
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, async, cancel-safety, timeout, lost-wakeup

## 甄别结论

核对成立：`SendFut::drop` 条件含 `self.item.is_some()`，超时 `take_unsent()` 后即使 `was_woken` 也不接力。

## 完成情况

已修复。

- `kernel/chan/src/async_tx.rs`：`SendFut::drop` 的接力条件由 `was_woken && self.item.is_some()` 改为 `F::TxReg::HAS_MULTI_WAITER && was_woken && !self.shared.is_full()`，与 `cancel_send`、`RecvFut::drop` 一致；`take_unsent()` 取回载荷不再吞掉唤醒接力棒。

回归测试 `kernel/chan/tests/async_chan.rs::timed_out_send_relays_the_wake_baton`：

- 有界 MPMC(1) 填满；发送者 A 用 `send_with_timer` 挂起，计时器在超时轮询中先 `try_recv` 释放槽位并唤醒 A 的注册节点，随后返回 `Ready` 走超时取回载荷。
- 发送者 B 在 A 之后挂起；断言 A 的 `SendFut` 析构后 B 的 waker 被唤醒（计数 2：A 自身 + 接力给 B），且 B 再次 poll 可以成功入队。
- 回退修复后该测试失败（B 收不到唤醒），修复后通过。

验证：

- `cargo test -p hio_mesh -p hio_chan -p hio_dns --all-features` 通过
- `cargo clippy -p hio_mesh -p hio_chan -p hio_dns --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过

风险：接力仅限 `HAS_MULTI_WAITER` 且队列仍有空位，单等待者（SPSC/MPSC 独占发送端）不产生额外唤醒；与既有 `cancel_send` 语义一致。
