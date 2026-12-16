# 820 `waker_reentry` 遗留孤儿槽位未完成即析构驱动导致 Miri 内存泄漏
优先级: P1
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/bare/tests/waker_reentry.rs:143-198`（`assert_cancel_releases_probe` / `cancel_releases_waker_outside_the_borrow_when_in_flight`）
  - `kernel/bare/src/driver/core.rs:472-492`（`BareDriver::drop`）
- 证据：
  - 当 `drain == true` 时，测试用例将 `sock_close` 描述符送出到板级队列后取消 `fut`，此时 `driver.live_slot_cnt() == 1`，但测试在未投递板级完成前直接 `drop(driver)`。
  - `BareDriver::drop` 在 `live_cnt() != 0` 时会按契约执行 `forget(table)` 故意泄漏槽位表以防止板级写 UAF，导致 `bun tool/miriTest.js -p hio_bare`（及 `./gate.sh --miri`）在进程退出时于 `PagedSlab::open_page` 报错 `memory leaked`。
- 影响：
  - `./gate.sh --miri` 与 `bun tool/miriTest.js -p hio_bare` 无法全绿通过，遮蔽真实泄漏。

## 目标
- 在 `cancel_releases_waker_outside_the_borrow_when_in_flight` 验证完“取消后孤儿槽位保持存活且 waker 在借用外释放”之后，投递板级完成并收割孤儿槽位（`live_slot_cnt() == 0 && orphan_cnt() == 1`），使 `BareDriver` 正常回收页表且 `bun tool/miriTest.js -p hio_bare` 零泄漏通过。

## 改法
- 在 `kernel/bare/tests/waker_reentry.rs` 为 `drain == true` 分支引入最小板级 `DoneHook`（实现 `BarePlatHook`，用 `parking_lot::Mutex<Option<BareDoneItem>>` 或 `std::sync::Mutex` 暂存 1 条网络完成项并在 `poll_net_done_li` 取出），在 `assert_eq!(driver.live_slot_cnt(), 1)` 之后投递 `item_li[0].slot_key` 的完成项并调用 `driver.submit_wait(Some(Duration::ZERO))`，断言 `driver.live_slot_cnt() == 0 && driver.orphan_cnt() == 1`。

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_bare --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bare` 与 `bun tool/miriTest.js -p hio_bare` 全部通过（exit 0）。

标签: bare, miri, test, leak

## 结论
- 在 `kernel/bare/tests/waker_reentry.rs` 新增基于 `AtomicU64` + `AtomicBool` 的最小 `DoneHook`，在 `assert_cancel_releases_probe(true)` 验证完借用外析构与孤儿保持后，从 `drain_net_submit_li` 匹配 `slot_key != 0` 的关闭描述符投递完成项并 `submit_wait(Some(Duration::ZERO))`，断言 `live_slot_cnt() == 0 && orphan_cnt() == 1` 后析构 `driver`，并将 `flush_submit` 改为 `.expect(...)`。
- 验证：`./gate.sh --strict`、`bun tool/miriTest.js -p hio_bare`（零泄漏，68 tests + 3/3 waker_reentry passed）全部通过。
