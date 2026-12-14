# 400 uring sock_settle_detach 先置 closing 后取消 MultiRecv 导致在途数据与 EOF 静默丢失
优先级: P0
批次: R4
前置依赖: 无

## 现象
- 位置：
  - `kernel/uring/src/net/driver.rs:184-264`（`UringDriver::sock_settle_detach`）
  - `kernel/uring/src/multishot.rs:685-729,815-827`（`drop_entry` 与 `apply_multishot_completion`）
  - `kernel/uring/src/recvm.rs:71-107,278-333`（`MultiRecv`、`has_unread_outcome`、`wants_arm`、`pump_multi_recv`）
  - `kernel/uring/src/uring/inner.rs:599-612`（`DriverInner::drain_ready_detach_wakers`）
  - 调用链：`network/tcp/src/idle.rs:91-109,232-237`（`IdleTcpSet::park_settled*`）-> `kernel/slab/src/idle.rs:160-180` -> `kernel/linux/src/idle.rs:94-99` -> `kernel/linux/src/select/net.rs:603-622` -> `UringDriver::sock_settle_detach`
- 证据：
  1. 对使用过 `tcp_recv_managed` 的 `UringSock`，`MultiRecv`（`IORING_RECV_MULTISHOT`）在一次读取完成后仍保持 `armed == true` 驻留在 `recv_slab`。
  2. 当连接转入空闲托管、上层调用 `park_settled` -> `sock_settle_detach` 时，`kernel/uring/src/net/driver.rs:194-202` 在**未先冲洗/收割 CQ、也未等待取消完成**的情况下，先检查 `inner.multi_recv_has_unread(slot)`（仅看当下已收割的 `ready_li`/`eof`/`terminal`），随即调用 `inner.drop_multi_slabs(slot)`。
  3. `drop_multi_recv` -> `drop_entry`（`kernel/uring/src/multishot.rs:699-728`）立即清空 `fd_entry.multi_udata = 0`、调用 `entry.begin_close()` 将 `entry.state.closing` 置为 `true` 并释放 `SharedFd`，最后把 `recv_udata(key)` 压入 `cancel_li`。
  4. 随后 `kernel/uring/src/net/driver.rs:215` 调用 `self.flush_cqe_and_settle()` 提交取消并执行 `reap`。若在调用前 CQ 环中已有未收割的 `IORING_OP_RECV` 完成事件，或内核在 `ASYNC_CANCEL` 生效前已从 socket 接收缓冲区读出字节（`raw_cqe.res > 0`）或观测到对端半关闭（`raw_cqe.res == 0`），`apply_multishot_completion`（`kernel/uring/src/multishot.rs:815-827`）因看到 `entry.entry_closing() == true` 而直接调用 `entry.discard_completion(...)` 丢弃已读数据/EOF 并移除条目。
  5. `ref_cnt` 随即降回 `1`，`sock_settle_detach` 返回 `Ok((fd, domain))` 并将 `fd` 交给 `IdleTcpSet`（`epoll`）托管，未触发其方法契约约定的 `Err((sock, WouldBlock))`。
- 影响：内核已经从 TCP 接收队列消费出的字节、EOF 或套接字错误被静默抛弃，且连接被误判为空闲并挂入 `IdleTcpSet` 等待新 `EPOLLIN`，导致 TCP 字节流数据损坏、丢失 EOF 与对端请求/关闭卡死。

## 目标
- `sock_settle_detach` 在存在已武装的 `MultiRecv` 时，必须先非破坏性地取消并等待该 `IORING_OP_RECV` 完成、完整保留取消竞争窗口内到达的所有有效载荷、EOF 或终态错误；仅当确定未收到任何未读结果时才移除 `MultiRecv` 并分离描述符，一旦收到有效载荷、EOF 或终态错误则保持 `MultiRecv` 完整挂在句柄上并返回 `Err((sock, WouldBlock))`。

## 改法
- 修改 `kernel/uring/src/recvm.rs`：
  - 为 `MultiRecv` 增加 `detaching: bool` 字段（在 `open_multi_recv` 初始化为 `false`），并在 `MultiRecv::wants_arm` 中增加 `&& !self.detaching` 条件，防止结算期间 `pump_multi_recv` 或 `RecvPump::arm_on_pop` 重新武装该条目。
  - 在 `DriverInner` 上实现：
    - `pause_multi_recv_for_detach(&mut self, slot: u32) -> bool`：若 `slot` 存在已武装的 `MultiRecv`，置 `entry.detaching = true`；若 `!entry.state.cancelling`，置 `entry.state.cancelling = true` 并压入 `cancel_li`，返回 `true`；否则返回 `false`。
    - `resume_multi_recv_after_detach(&mut self, slot: u32)`：清零 `entry.detaching = false`，并在 `entry.arm_wanted()` 为真时压入 `recv_need_arm_li`（供返回 `WouldBlock` 或 Future 提前 drop 后恢复常规收包）。
    - `multi_recv_armed(&self, slot: u32) -> bool`：返回 `slot` 上是否仍有 `is_armed()` 为真的 `MultiRecv`。
- 修改 `kernel/uring/src/uring/inner.rs:599-612`（`DriverInner::drain_ready_detach_wakers`）：
  - 除 `fd_slab.get(slot).is_none_or(|e| e.ref_cnt <= 1)` 外，在 `#[cfg(feature = "tcp")]` 下只要 `!self.multi_recv_armed(slot) || self.multi_recv_has_unread(slot)` 也一并唤醒对应的 `detach_wait_li` 等待者（覆盖 `more == true` 收到首个载荷但取消 CQE 尚未返回导致 `SharedFd` 仍被持有、`ref_cnt > 1` 的场景）。
- 修改 `kernel/uring/src/net/driver.rs:184-264`（`UringDriver::sock_settle_detach`）：
  - 在释放前先检查 `multi_recv_has_unread(slot)`；若为真直接返回 `Err((sock, WouldBlock))`。
  - 若存在已武装的 `MultiRecv`（`pause_multi_recv_for_detach(slot) == true`），不提前调用 `drop_multi_slabs(slot)`（保持 `closing == false` 与 `fd_entry.multi_udata` 原样）；若不存在则直接 `drop_multi_slabs(slot)`。
  - 在 `DetachWaitGuard::drop` 中同步调用 `resume_multi_recv_after_detach(self.1)`，确保外部 drop 结算 Future 后不残留冻结态。
  - 在快速路径（`flush_cqe_and_settle()` 之后）与 `poll_fn` 每次重试 `try_detach_fd` 前先结算 `MultiRecv`：
    1. 若 `inner.multi_recv_has_unread(slot)` 为真，调用 `inner.resume_multi_recv_after_detach(slot)` 并立即返回 `Poll::Ready(Err((sock, WouldBlock)))`（保留所有已到数据/EOF/错误给下次 `tcp_recv_managed` 读取）。
    2. 若 `inner.multi_recv_armed(slot)` 仍为真，注册 `detach_wait_li` 并返回 `Poll::Pending` 等待取消完成。
    3. 仅当 `!multi_recv_armed(slot) && !multi_recv_has_unread(slot)` 时，才调用 `inner.drop_multi_slabs(slot)` 卸下静默退出的 `MultiRecv`、唤醒其可能存在的 waker 并继续 `sock.try_detach_fd()`。

## 验收
- 在 `kernel/uring` / `network/tcp/tests/idle.rs` 补充回归测试：
  1. 服务端对流执行一次 `tcp_recv_managed` 后停止调用（保持 `MultiRecv` 在环内武装）；对端立即发送新字节后，调用 `IdleTcpSet::park_settled`（或 `UringDriver::sock_settle_detach`）：若新字节在取消窗口前已被内核读入，断言 `park_settled` 返回 `WouldBlock` 且原字节与后续字节可由 `recv_managed` 完整无损读出；若对端发送 FIN 同理返回 `WouldBlock` 且读出 EOF。
  2. 对 `MultiRecv` 处于空闲无数据状态的流调用 `park_settled`：取消生效后成功分离并托管进 `IdleTcpSet`，随后对端再发字节时 `wait_ready` 正常就绪且 unpark 后读出全部新字节。
  3. 并发/丢弃场景：在 `sock_settle_detach` 返回 `Pending` 后直接 drop Future，断言后续 `tcp_recv_managed` 仍能正常恢复接收。
- 执行验收命令（需在 Linux 主机执行；macOS 不编译 `target_os = "linux"` 代码）：
  - `bun tool/sliceCheck.js`
  - `bun tool/testRun.js -H <linux_host> -p hio_uring -p hio_linux -p hio_tcp --all-features`

标签: uring, multishot, recv_managed, idle, data_loss, cancel

## 甄别结论

关键点已核对：`sock_settle_detach` 现在只在 `drop_multi_slabs` 之前检查一次 `multi_recv_has_unread`，随后立即 `drop_entry`（`closing = true`）再 flush/取消；检查与取消生效之间的 CQE 会被 `discard_completion` 丢弃。原文「未做任何检查」不准确，缺陷是窗口与 `armed` 时过早 closing，方案有效。

## 完成情况

- 修改 `kernel/uring/src/recvm.rs`
  - `MultiRecv` 新增 `detaching`，`wants_arm` 在结算期间恒为 false，避免暂停后被重新武装。
  - 新增 `multi_recv_armed`、`multi_recv_settled`、`pause_multi_recv_for_detach`、`resume_multi_recv_after_detach`。暂停只清 `detaching` 前的武装状态并压入一次 `cancel_li`，不清 `multi_udata`、不 `begin_close`，条目与描述符引用保持原样；恢复时仅在仍需要武装时重新压入 `recv_need_arm_li`，因此返回 `WouldBlock` 或 drop 结算 Future 都不会留下冻结条目。
- 修改 `kernel/uring/src/uring/inner.rs`
  - `drain_ready_detach_wakers` 除 `ref_cnt <= 1` 外，还按 `multi_recv_settled(slot)`（条目已解除武装或已有未读结果）唤醒 detach 等待者，覆盖「已收到载荷但取消完成尚未返回、`ref_cnt > 1`」的窗口；无 `MultiRecv` 的槽位仍只看 `ref_cnt`，不会提前唤醒其它取消等待者。
- 修改 `kernel/uring/src/net/driver.rs`
  - `sock_settle_detach` 先检查未读结果；存在已武装 `MultiRecv` 时只暂停并取消，不再提前 `drop_multi_slabs`（不会置 `closing`、不会丢 CQE）。
  - `DetachWaitGuard` 提前到快路径之前创建，并在 drop 中恢复被暂停的条目；新增 `try_detach_fd` 前的结算：有未读结果立即 `resume` 并返回 `WouldBlock`，条目仍武装则注册等待并 `Pending`，仅当解除武装且无未读时才 `drop_multi_slabs` 后分离描述符。
- 文档：`kernel/uring/i18n/zh/README.md` 的多发型收包一节补充空闲托管前的取消与保留语义。
- 回归测试
  - `kernel/uring/tests/unit/recvm.rs`：暂停/恢复幂等与重新武装、暂停期间载荷完成唤醒 detach 等待者、静默条目在取消完成后才被移除并释放描述符。
  - `kernel/uring/tests/recv_multi.rs`：`settle_detach_preserves_payload_selected_before_the_cancel`，用 `SetupTier::Portable` 让接收完成在睡眠期间进入 CQ 但不收割，断言 `sock_settle_detach` 返回 `WouldBlock` 且下一次 `tcp_recv_managed` 完整读出载荷。
  - `network/tcp/tests/idle.rs`：`uring_settled_park_after_an_armed_managed_read`（静默武装流结算后正常托管、唤醒、unpark 读全量字节）与 `uring_settled_park_preserves_end_of_stream`（FIN 在武装期间到达，托管再取回后仍读到 EOF）。
- 验证
  - `cargo check -p hio_uring --all-features --target x86_64-unknown-linux-gnu --tests`：通过；另测 `--no-default-features --features net|tcp|udp|uds` 均通过。
  - `cargo +nightly clippy -p hio_uring --all-features --tests --all-targets --target x86_64-unknown-linux-gnu -- -D warnings -W clippy::absolute_paths`：通过。
  - `cargo +nightly clippy -p hio_tcp --all-features --tests --all-targets --target x86_64-unknown-linux-gnu -- -D warnings -W clippy::absolute_paths`：通过。
  - `cargo test -p hio_uring --all-features`（macOS 原生，Linux 目标代码不编译）：0 tests，通过。
  - Linux 容器内（`rustlang/rust:nightly-bookworm`，`--security-opt seccomp=unconfined`）执行 `cargo test -p hio_uring --all-features`：106 个单元测试与全部集成测试通过；`cargo test -p hio_tcp --all-features --test idle`：12 个测试通过。
- 说明与缺口
  - 纯 FIN 可能在取消生效前就被内核取消，此时不返回 `WouldBlock`，但 FIN 仍留在套接字上（EOF 粘滞），由 `uring_settled_park_preserves_end_of_stream` 覆盖端到端读 0 的行为；只有「载荷/EOF 已被内核读入但 CQE 未收割」的窗口必须返回 `WouldBlock`，由载荷回归测试确定复现。
  - `sock_settle_detach` 返回 `Pending` 后 drop Future 的场景无法在本机内核稳定强制出现，改由单元测试直接覆盖暂停后的恢复与重新武装（`resume_multi_recv_after_detach` 会重新压入武装）。
  - 验收原文要求 Linux 主机执行 `bun tool/sliceCheck.js` 与 `bun tool/testRun.js`，本次按任务约束未运行；Linux 行为以容器内包级测试替代验证。
