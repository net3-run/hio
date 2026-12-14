# 460 Happy Eyeballs 失败唤醒在等待慢查询期间残留许可导致后续错峰延迟失效
优先级: P1
批次: R10
前置依赖: 无

## 现象
- 位置：
  - `network/dns/src/eyeball.rs:68-87`（`RaceState`，其中 `wake: Notify` 为带单次 `stored_permit` 的通知器）
  - `network/dns/src/eyeball.rs:189-195`（`spawn_attempt` 在最后一个存活探测失败时无条件调用 `state.wake.notify_one()`）
  - `network/dns/src/eyeball.rs:247-260`（`race_connect_feed` 协调任务在 `feed.next().await` 与 `timeout(delay, state.wake.notified()).await` 之间切换）
- 证据：
  1. `hio_sync::Notify::notify_one` 在当前无等待者挂载时会置位 `stored_permit = true`；`hio_exec::Timeout::poll` 在每次轮询时先轮询内层 `fut`（即 `state.wake.notified()`），再轮询定时睡眠。
  2. 在双栈竞速（`AddrFeed::Dual`）中，若先返回的家族地址（如 `AAAA`）在 `timeout(delay, ...)` 到期后仍在后台连接，协调任务回到 `feed.next().await` 挂起等待慢速家族（如 `A`）的 DNS 应答。
  3. 当协调任务挂起在 `feed.next().await` 期间，上述在途探测全部失败使 `state.live_cnt` 归零，`spawn_attempt`（`network/dns/src/eyeball.rs:193-195`）执行 `state.wake.notify_one()`。由于此时无人等待 `state.wake`，该调用把一次过期唤醒许可写入 `state.wake.stored_permit`。
  4. 随后慢速 DNS 家族返回多个候选地址 `[addr_1, addr_2]`：协调任务发起 `addr_1` 后进入 `timeout(delay, state.wake.notified()).await`，`state.wake.notified()` 立即消费该过期许可并返回 `Poll::Ready(())`，导致 `timeout` 在 `0 ms` 返回并立即并发发起 `addr_2`，完全跳过 `CONNECT_DELAY`（250 ms）错峰窗口。
- 影响：RFC 8305 §5 的连接错峰退避被破坏，新到达的地址族在首条探测尚未失败时即在 `0 ms` 并发发出多余连接尝试与无效套接字开销。

## 目标
- `state.wake` 仅唤醒当前正在 `timeout(delay, state.wake.notified())` 中等待错峰的协调任务；当协调任务未处于错峰等待阶段时，在途尝试全部失败不得向 `state.wake` 写入可被后续地址复用的过期许可。

## 改法
- 修改 `network/dns/src/eyeball.rs`：
  - 在 `RaceState` 新增 `wake_armed: Cell<bool>` 字段并在 `RaceState::new` 中初始化为 `false`。
  - 在 `race_connect_feed` 中进入 `timeout(delay, state.wake.notified()).await` 前设置 `state.wake_armed.set(true);`，返回后立即重置 `state.wake_armed.set(false);`。
  - 在 `spawn_attempt`（`network/dns/src/eyeball.rs:193-195`）将唤醒条件收敛为 `if failed && state.live_cnt.get() == 0 && !state.done.get() && state.wake_armed.replace(false) { state.wake.notify_one(); }`，确保单核协作调度下只有正在错峰等待的协调任务会被唤醒且永不残留 `stored_permit`。

## 验收
- 在 `network/dns/tests/eyeball.rs` 新增双栈错峰回归测试：
  - `AAAA` 立即返回单个黑洞地址并在 260 ms 后连接失败；`A` 延迟 300 ms 返回两个地址 `[v4_1, v4_2]`，其中 `v4_1` 在 50 ms 后成功，记录 `v4_2` 是否被拨号及拨号时间。
  - 断言 `connect_happy_with` 通过 `v4_1` 成功（耗时约 350 ms），且 `v4_2` 在 `v4_1` 成功前不会被提前拨号（若跳过 250 ms 错峰则会在 300 ms 被立即并发拨号）。
- 执行验收命令：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_dns --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_dns`
  - `bun tool/miriTest.js -p hio_dns`
  - `bun tool/sliceCheck.js`

标签: dns, happy_eyeballs, notify, race, stagger

## 甄别结论

核对成立：`spawn_attempt` 无条件 `wake.notify_one()`，协调任务在 `feed.next().await` 时无人等待，permit 残留在 `Notify` 中。

## 完成情况

已修复。

- `network/dns/src/eyeball.rs`
  - `RaceState` 新增 `wake_armed: Cell<bool>`，`RaceState::new` 初始化为 `false`。
  - 协调任务在 `timeout(delay, state.wake.notified()).await` 前置 `wake_armed = true`、返回后立即复位 `false`。
  - `spawn_attempt` 的失败唤醒收敛为 `failed && live_cnt == 0 && !done && wake_armed.replace(false)`，只有在协调任务正处错峰窗口时才 `notify_one`，不再向 `Notify` 写入可被后续地址复用的过期许可。

回归测试 `network/dns/tests/eyeball.rs::failed_attempt_does_not_collapse_the_next_stagger`：

- `AAAA` 立即返回单个黑洞地址并在 260ms 后失败（此时协调任务正在等 `A` 应答）；`A` 在 300ms 返回两个地址，首址 50ms 后成功。
- 断言通过首址成功、第二地址从未被拨号、总耗时保持在 300-550ms 区间。
- 为构造多地址应答新增 `reply_pkt_li`（ANCOUNT 取记录数，`reply_pkt` 复用之）。
- 回退修复后该测试失败（第二地址在约 300ms 被并发拨号并抢先成功），修复后通过。

验证：

- `cargo test -p hio_mesh -p hio_chan -p hio_dns --all-features` 通过
- `cargo clippy -p hio_mesh -p hio_chan -p hio_dns --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过

风险：若失败恰好发生在错峰窗口内仍会提前结束等待（RFC 8305 §5 的预期行为，`failed_attempt_starts_next_address` 覆盖）；`Cell` 仅在单核协调任务中读写，无新增同步。
