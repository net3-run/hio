# 611 Select::add 与 probe_slot_fast 遗留位图置位导致首次及唤醒后停靠虚假自唤醒与双倍屏障

优先级: P1
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/select/core.rs:184-186`（`Select::add` 无条件调用 `self.state.notify(slot_idx)`）
  - `kernel/chan/src/select/core.rs:282-327`（`Select::probe_slot_fast` 命中时未清除 `idx` 就绪位）
  - `kernel/chan/src/select/core.rs:347-363`（`Select::has_ready_post_barrier` 首先读取 `self.state.any_ready()`）
  - `kernel/chan/src/sel_state.rs:574-587`（`SelState::bind_ui` 依赖 `self.any_ready()`）
  - 下游表现：`kernel/chan/tests/typed_select.rs:142-150`、`kernel/chan/tests/unit/select.rs:50-60`
- 证据：
  - `Select::add`（`kernel/chan/src/select/core.rs:185`）对每个新注册的通道无条件调用 `self.state.notify(slot_idx)`，即使该通道为空且未关闭，也会把 `SelState` 对应位图置 1。
  - `Select::probe_slot_fast`（`kernel/chan/src/select/core.rs:300-305`）在首次 `slot.probe(idx, out)` 命中后直接返回 `true`，仅在未命中时于第 `309` 行调用 `state.clear_bit(idx)`。然而 `Select::select_async` 与 `Select::select` 每次返回都会通过 `SelArmedGuard` / `block_deadline` 将 `self.armed` 设为 `false`，后续调用先走 `claim_sweep`（不看位图）；当所有通道为空并再次停靠时，`has_ready_post_barrier()` 在第 `348` 行看到上一轮遗留的位图置位并返回 `true`，使 `arm_async` 立即 `disarm_async()` 并调用 `cx.waker().wake_by_ref()`（或使 `wait_blocking` 立即返回并重跑整轮）。
  - 直接证据：`kernel/chan/tests/typed_select.rs:142-150`（`typed_select_async_parks_then_wakes`）意图验证「空选择器停靠后由 `tx_li[3].try_send(99)` 触发 waker」，但因 `Select::add` 预先将 `w0` 置为 `0b1111`，第 `143` 行首次 `poll` 未停靠（`wait_kind` 被重置回 `WAIT_IDLE`）且已触发虚假自唤醒把 `state.woken` 置为 `true`，导致第 `146` 行的 `try_send(99)` 根本未通知选择器，第 `148` 行断言靠假阳性通过；`kernel/chan/tests/unit/select.rs:50-60` 也不得不用 `for _ in 0..4` 循环吞掉该首次虚假自唤醒。
- 影响：
  - 每次 `Select::add` 后的首次空停靠，以及每次经唤醒消费后再进入空停靠，都必触发一次虚假自唤醒与额外一轮全槽位扫描，并在异步/阻塞停靠前重复执行第二次 `heavy_barrier()`（Linux 上为全进程 `SYS_membarrier` IPI，Windows 上为 `FlushProcessWriteBuffers`）。
  - 在空通道上绑定 UI 适配器（`Select::bind_ui_wake` -> `SelState::bind_ui`）会误判 `any_ready() == true` 并产生虚假 UI 唤醒。

## 目标
- `Select::add` 仅在通道当前已就绪或已关闭时置位位图，`Select::probe_slot_fast` 探测前清除当前槽位就绪位，使空选择器在首次 `poll`（以及唤醒消费后的下一次空停靠）一次直接停靠，不产生虚假自唤醒与冗余 `heavy_barrier()`。

## 改法
- 修改 `kernel/chan/src/select/core.rs:185`：将 `self.state.notify(slot_idx);` 改为：
  ```rust
  if rx.may_be_ready() {
    self.state.notify(slot_idx);
  }
  ```
- 修改 `kernel/chan/src/select/core.rs:297-319`（`Select::probe_slot_fast`）：与 `Multiplex::pop_on_bit_slot`（`kernel/chan/src/mux.rs:153`）对齐，在调用 `slot.probe(idx, out)` 前先执行 `state.clear_bit(idx)` 并只做一次 `slot.probe(idx, out)`（若竞态写入发生在其后，紧随其后的 `claim_sweep` 与 `arm_async`/`wait_blocking` 的 `has_ready_post_barrier()` 会捕获，不丢唤醒）；未命中时继续检查 `is_closed` 标记 `slot.set_closed(true)`。
- 同步核对并保持 `Select`、`TypedSelect`、`SelState` 全部 `pub` 签名与导出不变。

## 验收
- 在 `kernel/chan/tests/unit/select.rs` 增加回归测试：
  - 添加 4 个空通道后首次调用 `select_async().poll(&mut cx)` 必须立即停靠（`wake_cnt == 0`、`!sel.state().any_ready()`、`sel.state().is_waiting_sc(false) == true`）。
  - 被 `tx.try_send` 唤醒并消费完唯一消息后，再次发起 `select_async().poll(&mut cx)` 也必须在第一次 `poll` 直接停靠而不发生虚假自唤醒（`wake_cnt` 增量仍为 `0`）。
- 验证现有 `kernel/chan/tests/typed_select.rs::typed_select_async_parks_then_wakes` 在真实停靠状态下通过（`try_send` 前 `state.woken` 为 `false`，`try_send` 后为 `true`）。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan -p hio`
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, select, bitmap, self-wake, heavy-barrier

## 甄别结论

核对成立：`Select::add` 无条件 `state.notify`，`probe_slot_fast` 命中时不清位图。注意现有“先探测再 clear 再探测”的双探测是为竞态兜底，修复应改为探测前 clear 且保留竞态兜底语义，不能简单删掉第二次探测。

## 完成情况

已完成。

- `kernel/chan/src/select/core.rs::Select::add`：仅在 `rx.may_be_ready()` 时 `state.notify(slot_idx)`，空通道不再预置就绪位。已就绪/已关闭的通道仍由后续 `claim_sweep` 与 `has_ready_post_barrier` 捕获。
- `Select::probe_slot_fast`：改为探测前 `state.clear_bit(idx)`，保留第二次 `slot.probe(idx, out)` 作为竞态兜底（注释说明其语义），未简单删除双探测。
- 未改动 `Select`、`TypedSelect`、`SelState` 的 `pub` 签名与导出。
- 回归测试：
  - `kernel/chan/tests/unit/select.rs::empty_select_parks_without_stale_bit_self_wake`：4 个空通道首次 `poll` 直接停靠（`wake_cnt == 0`、`!any_ready()`、`is_waiting_sc` 为真）；`try_send` 后唯一一次唤醒并消费；再次空停靠不产生虚假自唤醒。
  - `kernel/chan/tests/typed_select.rs::typed_select_async_parks_then_wakes`：补充断言真实停靠时 `state.woken` 为 `false`，发送后才置位。
- 验证：
  - `cargo test -p hio_chan -p hio_sync --all-features` 通过
  - `cargo +nightly clippy -p hio_chan -p hio_sync --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警
  - `cargo +nightly fmt -p hio_chan -p hio_sync -- --check` 通过
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
