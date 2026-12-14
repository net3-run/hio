# 414 R5 suspend_sock/resume_sock 缺少归属校验且 MacDriver 延迟写兴趣可错装已停泊套接字
优先级: P2
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/epoll/src/net.rs:289-325`（`EpollDriver::suspend_sock`、`EpollDriver::resume_sock` 未校验 `sock.0.belongs_to(self.inner())`）
  - `kernel/mac/src/net.rs:90-146`（`MacDriver::suspend_sock`、`MacDriver::resume_sock` 未校验 `sock.0.belongs_to(self.inner())`，且 `resume_sock` 未门控 `ready.registered()` 也未记录 `PendingReg`）
  - `kernel/mac/src/kqueue/driver.rs:354-362`（`MacDriver::drain_deferred` 的 `DeferOp::Interest` 分支未校验套接字当前仍归属于本循环轮询器，对比 `kernel/epoll/src/epoll/wait.rs:91-93`）
- 证据：
  1. `suspend_sock` 与 `resume_sock` 均为公开方法；对比同层公开句柄操作 `sock_close`（`kernel/reactor/src/net.rs:442`）与 `try_detach_sock`（`kernel/reactor/src/net.rs:538`），当前两方法均未校验 `sock.0.belongs_to(self.inner())`。向另一个 `EpollDriver` / `MacDriver` 传入外循环的句柄时，会在当前循环的 `ep_fd` / `kq_fd` 上使用对方循环的 `ReadyKey` 登记或删除监听，导致本循环事件错派发至无关槽位或漏派发。
  2. 在 `MacDriver::drain_deferred` 中，若 `DeferOp::Interest(entry)` 入队后、下一轮 `submit_wait` 排空前调用了 `suspend_sock` 将该句柄移入空闲批监听（`sock_key_by_fd` 已移除、`registered == false`、`wr_armed == false`），`DeferOp::Interest` 仅检查 `ready.raw_fd() >= 0`，仍会向主 `kqueue` 暂存 `EVFILT_WRITE` 并把 `wr_armed` 置回 `true`（同时新增 `PendingReg` 随后还会把 `registered` 置回 `true`）。而 `EpollDriver` 在 `kernel/epoll/src/epoll/wait.rs:91-93` 中已通过 `if !ready.registered() { return; }` 拦截了此类已停泊句柄。
- 影响：跨循环调用公开 `suspend_sock` / `resume_sock` 会污染目标循环内核监听与槽位映射；macOS 上句柄在延迟写兴趣未排空前被停泊会向主 `kqueue` 错装 `EVFILT_WRITE` 并破坏状态标记。

## 目标
- `EpollDriver` 与 `MacDriver` 的 `suspend_sock` / `resume_sock` 均拒绝非本循环句柄；`MacDriver` 已停泊的句柄不会被延迟写兴趣重新注册回主 `kqueue`，且 `resume_sock` 通过 `PendingReg` 保持 `registered` 状态精确。

## 改法
- 在 `kernel/epoll/src/net.rs:289-325` 与 `kernel/mac/src/net.rs:90-146` 的 `suspend_sock` / `resume_sock` 入口校验 `sock.0.belongs_to(self.inner())`，不归属于本循环时返回 `TXT_FOREIGN_SOCK`（`ErrorKind::InvalidInput`）。
- 在 `kernel/mac/src/kqueue/driver.rs:354-362` 的 `DeferOp::Interest` 分支增加 `if inner.sock_key_by_fd.get(&fd) != Some(&entry.key) { continue; }`，跳过已停泊或已脱离的套接字。
- 在 `kernel/mac/src/net.rs:122-146` 的 `MacDriver::resume_sock` 中，仅当 `!ready.registered()` 且 `!inner.sock_key_by_fd.contains_key(&fd)` 时暂存 `EVFILT_READ` 并记录 `PendingReg`（由 `mark_pending_prefix` 在内核接收后置位 `ready.set_registered(true)`，与 `register_sock` 对齐）。
- 在 `kernel/mac/tests/unit/net.rs` 与 `kernel/epoll/tests/unit/net.rs` 补充跨循环 `suspend_sock` / `resume_sock` 拒绝测试，并在 `kernel/mac/tests/unit/kqueue.rs` 补充 `suspend_sock` 后排空 `DeferOp::Interest` 不重新装入 `EVFILT_WRITE` 的测试。

## 验收
- 跨循环调用 `suspend_sock` / `resume_sock` 返回 `ErrorKind::InvalidInput`；macOS 上停泊已入队延迟写兴趣的套接字后运行 `submit_wait(Some(Duration::ZERO))`，断言 `sock_key_by_fd`、`pending_change_cnt()` 与 `write_armed()` 均保持未装入状态。
- 执行验收命令：
  - `./test.sh -p hio_mac --all-features`
  - `bun tool/sliceCheck.js`
  - 在 Linux 主机运行：`bun tool/testRun.js -H <linux_host> -p hio_epoll --all-features`

标签: macos, epoll, net, suspend, ownership

## 甄别结论

核对成立：两个后端 `suspend_sock`/`resume_sock` 均无 `belongs_to` 校验；mac `DeferOp::Interest` 分支无 `registered` 门控。

## 完成情况

- `kernel/mac/src/net.rs`
  - `MacDriver::suspend_sock` / `resume_sock` 入口增加 `sock.0.belongs_to(self.inner())` 校验，外部句柄返回 `TXT_FOREIGN_SOCK`（`ErrorKind::InvalidInput`）。
  - `resume_sock` 仅在 `!ready.registered() && !sock_key_by_fd.contains_key(&fd)` 时暂存 `EVFILT_READ`，并通过 `reactor.ready.lookup(key)` 取得 `Rc<SockReady>` 记录 `PendingReg`，由 `mark_pending_prefix` 在内核接收后置位 `registered`，不再提前 `set_registered(true)`；同一 key 已无存活槽位时返回 closed。
- `kernel/mac/src/kqueue/driver.rs`：`DeferOp::Interest` 分支在排空前校验 `sock_key_by_fd.get(&fd) == Some(&entry.key)`，已停泊或已脱离的套接字不再向主 `kqueue` 重新装入 `EVFILT_WRITE`（与 epoll `!ready.registered()` 门控对齐）。
- `kernel/epoll/src/net.rs`：`EpollDriver::suspend_sock` / `resume_sock` 同样增加 `belongs_to` 校验并返回 `TXT_FOREIGN_SOCK`。
- 新增测试
  - `kernel/mac/tests/unit/kqueue.rs::parked_socket_drops_queued_write_interest`：入队写兴趣后 `suspend_sock` 再 `drain_deferred`，断言 `sock_key_by_fd`、`pending_reg_li`、`pending_change_cnt()`、`write_armed()` 均保持未装入；`resume_sock` 后 `registered()` 在内核接收前为假、`submit_wait` 后才为真
  - `kernel/mac/tests/unit/net.rs::foreign_park_operations_are_rejected` 与 `kernel/epoll/tests/unit/net.rs::foreign_park_operations_are_rejected`：跨循环 `suspend_sock` / `resume_sock` 返回 `InvalidInput`
- 验证：`cargo test -p hio_mac --all-features` 全绿；`cargo +nightly clippy -p hio_epoll --all-features --tests --all-targets --target x86_64-unknown-linux-gnu -- -D warnings -W clippy::absolute_paths` 通过（epoll 单测在 Linux target 下编译），mac 侧 clippy 通过。
- 说明：按委派约定未执行 `./test.sh`、`bun tool/sliceCheck.js` 与 Linux 主机上的 `bun tool/testRun.js -H <linux_host>`（需由协调者执行）。
