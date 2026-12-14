# 790 Select 与 Multiplex 遗留就绪位未随非武装路径清理导致虚假自唤醒与双倍屏障

优先级: P1
批次: R9
前置依赖: 无

## 现象
- 位置：
  - `kernel/chan/src/select/core.rs:188-190`（`Select::add` 在 `rx.may_be_ready()` 时向未武装位图调用 `self.state.notify(slot_idx)`）
  - `kernel/chan/src/select/core.rs:356-372`（`Select::has_ready_post_barrier` 首先返回 `self.state.any_ready()`）
  - `kernel/chan/src/select/core.rs:534`（`Select::try_select_into` 仅在 `self.armed` 时走 `try_select_from` 清位）
  - `kernel/chan/src/select/core.rs:677-697`（`Select::arm_all` 在 `!self.armed -> true` 武装前未清空位图）
  - `kernel/chan/src/mux.rs:183-192`（`Multiplex::pop_hot_inline` 不清位）、`kernel/chan/src/mux.rs:207-237`（`Multiplex::scan_fast` 在 `!self.armed` 时跳过位图扫描）、`kernel/chan/src/mux.rs:252-255`（`Multiplex::has_ready_post_barrier` 首先返回 `self.state.any_ready()`）、`kernel/chan/src/mux.rs:412-432`（`Multiplex::arm_all` 武装前未清空位图）
  - `kernel/chan/src/sel_state.rs:347-365`（`SelState` 缺少 `clear_all`）
- 证据：
  - 接续复核 `issue/done/611_chan_select_stale_bitmap_spurious_self_wake.md` 发现其尚未完全闭环，存在两条可稳定复现的残留位路径：
    1. **构造期遗留位**：`Select::add`（`core.rs:188-190`）在通道非空或已关闭时对未武装选择器（`self.armed == false`）执行 `self.state.notify(slot_idx)`。若随后在非武装态调用 `try_select()`、`select()`、`select_async()`（快速路径 `async_entry.rs:34`）或 `settle_closed()`（`core.rs:506`），`try_select_into` 因 `!self.armed` 跳过 `try_select_from` 而走 `claim_sweep`（不触碰位图），该比特位保持为 `1`。特别地，若注册 1 个已关闭通道（槽位 0）与 1 个空通道（槽位 1），`add(&rx0)` 置位 bit 0，`settle_closed()` 将槽位 0 锁存为 `SLOT_CLOSED`，**首次** `select_async().poll()` 就会在 `arm_async` 的 `has_ready_post_barrier()` 中被 bit 0 误触发 `any_ready() == true`。
    2. **多通道唤醒后非武装消费/锁存**：`Select` 或 `Multiplex` 在武装停靠期间若多个通道并发到达或关闭（如 bit 0 与 bit 1 同时置位），唤醒后 `find_ready_from` 在命中 bit 0 后即返回，`SelArmedGuard::drop` 调用 `arm_all(false)` 撤防（`self.armed = false`），bit 1 仍为 `1`。随后若通过 `try_select()`、`rx1.try_recv()`、`Multiplex::try_recv()`、`pop_hot_inline()` 或 `settle_closed()` 在非武装态排空或锁存槽位 1，bit 1 不会被清除；下一次空停靠时 `arm_all(true)` 未清理残留位，`has_ready_post_barrier()` 再次被 `any_ready() == true` 误判。
- 影响：
  - 上述两种场景下，`select_async` / `recv_async` 触发虚假自唤醒（`cx.waker().wake_by_ref()`），`select` / `recv` 多空转一轮全槽位扫描，并在异步与阻塞路径上重复执行第二次 `heavy_barrier()`（Linux 上为 `SYS_membarrier`，Windows 上为 `FlushProcessWriteBuffers`）。

## 目标
- `Select::add` 不再向未武装位图写入就绪位，且 `Select` 与 `Multiplex` 在从非武装态进入武装停靠前清空全部位图字，使任意非武装消费、关闭或预置项后的空停靠均一次直接停靠，不产生虚假自唤醒与双倍屏障。

## 改法
- 删除 `kernel/chan/src/select/core.rs:188-190` 中的 `if rx.may_be_ready() { self.state.notify(slot_idx); }`（非武装态始终通过 `claim_sweep` 探测全槽位，停靠前屏障后通过 `has_ready_post_barrier` 复查全部活动未关闭槽位，无需 `add` 预置位），并同步删除同源写未武装位图的 `SingleWait::add_sel`（`kernel/chan/src/wait/single.rs:585-594`）与 `MultiWait::add_sel`（`kernel/chan/src/wait_multi.rs:533-541`）在关闭时的 `notify_now` 分支。
- 在 `kernel/chan/src/sel_state.rs` 为 `SelState` 增加 `pub(crate) fn clear_all(&self)`，将 `self.w0.0` 及 `1..self.word_cnt()` 对应溢出字清零（`Ordering::Release`）。
- 在 `Select::arm_all`（`kernel/chan/src/select/core.rs:677`）与 `Multiplex::arm_all`（`kernel/chan/src/mux.rs:412`）中，当 `armed && !self.armed`（由非武装转为武装且刚刚探测全空）时，先调用 `self.state.clear_all()`，再执行 `self.state.set_armed(true)` 与各通道注册表武装（避免清掉已武装期间新到达的通知）。
- 保持 `Select`、`TypedSelect`、`Multiplex`、`SelState` 全部 `pub` 签名与导出不变。

## 验收
- 在 `kernel/chan/tests/unit/select.rs` 补充回归测试：
  1. 预先向 `rx0` 发送 1 条消息（保持 `tx0` 存活）并关闭 `rx1` 的发送端后 `add` 到 `Select`，消费 `rx0` 后再发起 `select_async().poll(&mut cx)` 必须一次直接停靠（`wake_cnt == 0`、`!state.any_ready()`、`state.is_waiting_sc(sc)`）。
  2. 两通道同时唤醒已武装 `Select`（仅消费槽位 0 后撤防），经 `try_select()` / `rx1.try_recv()` 排空槽位 1 后再次 `select_async().poll(&mut cx)` 必须一次直接停靠（无虚假自唤醒）。
- 在 `kernel/chan/tests/select.rs` 覆盖 `Multiplex` 双流并发唤醒后经 `try_recv()` 排空第二流再 `recv_async().poll(&mut cx)` 一次直接停靠（使用 `CountWaker` 断言空停靠轮 `wake_cnt` 增量为 `0`，不新增 `pub fn state()`）。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_chan -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_chan -p hio`
  - `bun tool/miriTest.js -p hio_chan`

标签: chan, select, multiplex, bitmap, self-wake, heavy-barrier

## 结论
- 删除 `Select::add` 中向未武装位图写位的 `notify` 调用及 `SingleWait::add_sel` / `MultiWait::add_sel` 在关闭时的同源 `notify_now` 写入；在 `SelState` 新增 `clear_all(&self)`，并在 `Select::arm_all` 与 `Multiplex::arm_all` 由 `!self.armed -> true` 武装前先调用 `self.state.clear_all()`。
- 在 `kernel/chan/tests/unit/select.rs` 新增 2 个 `Select` 回归测试并在 `kernel/chan/tests/select.rs` 新增 `Multiplex` 回归测试（使用 `CountWaker` 断言空停靠无自唤醒）。
- 验证：`./test.sh`（含 `hio_chan`、`hio` 共 180 passed）、全仓 clippy 与 `bun tool/miriTest.js -p hio_chan` 全部通过。
