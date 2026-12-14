# 390 linux_sys 信号唤醒水位线并发收缩与槽位复用竞态丢唤醒
优先级: P0
批次: R3
前置依赖: 无

## 现象
- 位置：
  - `kernel/linux_sys/src/signal.rs:167-181`（`sig_handler` 遍历 `WAKE_FD_SLOT[..high]`）
  - `kernel/linux_sys/src/signal.rs:194-212`（`attach_wake_fd` 无锁抢占槽位并调用 `WAKE_FD_HIGH.fetch_max(idx + 1, Ordering::SeqCst)`）
  - `kernel/linux_sys/src/signal.rs:215-244`（`detach_wake_fd` 清空槽位后调用无锁 `shrink_wake_high` 执行 `compare_exchange(high, high - 1)`）
  - `kernel/linux_sys/src/signal.rs:334-347,365,448,536`（`attach_wake` 与 `detach_wake` 均在 `REG_LOCK` 外跨线程并发调用）
- 证据：
  1. 当线程 A 注销尾部槽位 `idx = high - 1`（例如 `high == 1, idx == 0`）时，`detach_wake_fd` 先执行 `WAKE_FD_SLOT[0].store(WAKE_FD_FREE, Ordering::SeqCst)`，随后进入 `shrink_wake_high()` 读取 `high = 1` 并观测到 `WAKE_FD_SLOT[0] == WAKE_FD_FREE`。
  2. 此时线程 B 调用 `LinuxSignal::open` -> `attach_wake_fd(fd_b, mask)`，成功对 `WAKE_FD_SLOT[0]` 做 `compare_exchange(WAKE_FD_FREE, WAKE_FD_PENDING)`，写入 `WAKE_FD_MASK[0]`，调用 `WAKE_FD_HIGH.fetch_max(1, Ordering::SeqCst)`（因 `WAKE_FD_HIGH` 仍为 `1`，值不变），并将有效 `fd_b` 写入 `WAKE_FD_SLOT[0]`。
  3. 线程 A 回到 `shrink_wake_high()` 执行 `WAKE_FD_HIGH.compare_exchange(1, 0, Ordering::SeqCst, Ordering::SeqCst)`：由于 `WAKE_FD_HIGH` 仍等于 `1`，CAS 成功，水位线被覆盖为 `0`。
  4. 同样交错可发生在任意尾部槽位 `idx = high - 1` 上（`high -> high - 1` 覆盖并发新注册的 `idx = high - 1`）。
- 影响：新注册的活信号槽位落在 `WAKE_FD_SLOT[high..]` 之外；此后 `sig_handler` 在 `kernel/linux_sys/src/signal.rs:167-170` 只扫描 `WAKE_FD_SLOT[..high]`，完全跳过该事件循环的 `eventfd`，导致跨核信号到达后事件循环永久阻塞在 `epoll_wait` / `io_uring_enter` 上丢唤醒。

## 目标
- `attach_wake_fd` 与 `detach_wake_fd` 必须保持严格不变量：任意时刻处于已发布状态的活槽位 `WAKE_FD_SLOT[idx] >= 0` 必然满足 `idx < WAKE_FD_HIGH.load(Ordering::SeqCst)`，同时 `sig_handler` 保持完全无锁且异步信号安全，全部槽位释放后 `WAKE_FD_HIGH` 仍回落到 `0`。

## 改法
- 在 `kernel/linux_sys/src/signal.rs` 新增专用注册锁 `static WAKE_LOCK: Mutex<()> = Mutex::new(());`（复用文件第 46 行已引入的 `parking_lot::Mutex`；`sig_handler` 严禁获取任何锁，维持纯 `SeqCst` 原子读 + `libc::write`）：
  - 在 `attach_wake_fd(fd, mask)` 中持有 `WAKE_LOCK`：扫描 `WAKE_FD_SLOT` 查找值为 `WAKE_FD_FREE` 的首个槽位 `idx`（若全满返回 `ErrorKind::OutOfMemory`）；先写 `WAKE_FD_MASK[idx].store(mask, Ordering::SeqCst)`，若 `idx + 1 > WAKE_FD_HIGH` 则写入 `WAKE_FD_HIGH.store(idx + 1, Ordering::SeqCst)`，最后发布 `WAKE_FD_SLOT[idx].store(fd, Ordering::SeqCst)` 并释放锁（因更新已受 `WAKE_LOCK` 串行且未发布前槽位仍为 `-1`，无需 `WAKE_FD_PENDING` 中间态，同步移除 `WAKE_FD_PENDING` 常量）。
  - 在 `detach_wake_fd(idx)` 中先持有 `WAKE_LOCK`：执行 `WAKE_FD_SLOT[idx].store(WAKE_FD_FREE, Ordering::SeqCst)`，再自 `WAKE_FD_HIGH` 向下扫描跳过尾部 `WAKE_FD_FREE` 槽位并更新 `WAKE_FD_HIGH.store(high, Ordering::SeqCst)`，随即显式释放 `WAKE_LOCK`（避免自旋等待期间阻塞其他循环注册）；最后在锁外保留 `while HANDLER_ACTIVE.load(Ordering::SeqCst) != 0 { spin_loop(); }` 等待并发执行中的信号处理器退出，内联替代原无锁 `shrink_wake_high`。

## 验收
- 在 `kernel/linux_sys/tests/unit/signal.rs` 增加回归测试：
  1. 多线程高频并发交错调用 `attach_wake_fd` / `detach_wake_fd`（覆盖尾部单槽 `idx = 0` 及多槽边界缩容与即时复用），断言所有未释放槽位下标严格小于 `WAKE_FD_HIGH`，且全部释放后 `WAKE_FD_HIGH == 0`（兼容既有 `open_after_shutdown_is_rejected_without_leaking`）。
  2. 多线程使用独立 `LinuxSignalState` 轮流打开并关闭信号监听句柄，主线程持续 `raise(libc::SIGUSR1)` 并验证保留监听的循环必能收到 `eventfd` 计数增量而不发生丢唤醒卡死。
- 执行验收命令（需在 Linux 主机运行；macOS 上 `hio_linux_sys` 编译为空库）：
  - `bun tool/sliceCheck.js`
  - `bun tool/testRun.js -H <linux_host> -p hio_linux_sys -p hio_epoll -p hio_uring -p hio_linux --all-features`

标签: linux_sys, signal, race, lost_wakeup, concurrency

## 甄别结论（2026-12-14）

- 成立：`detach_wake_fd` 先把槽位清为 FREE，再 `shrink_wake_high` 用 CAS 降低水位线；另一线程可在“读到 FREE”与“CAS 成功”之间通过 `attach_wake_fd` 复用同一个 `idx = high - 1`（`fetch_max` 不改变 high），随后水位线被降到 idx 之下，`sig_handler` 的 `[..high]` 扫描永久跳过该活槽位，跨核信号丢唤醒。
- 目标与改法采纳：用专用 `WAKE_LOCK` 串行 `attach_wake_fd` / `detach_wake_fd` 的注册、发布与缩容；`sig_handler` 保持无锁异步信号安全；移除 `WAKE_FD_PENDING` 中间态。锁内完成槽位发布与 high 收缩，锁外等待 `HANDLER_ACTIVE` 归零。
- 待实现（lane linux_signal，P0，需 Linux 实机验证）。

## 完成情况（2026-12-14）

- 实现：新增 `WAKE_LOCK` 串行 `attach_wake_fd` 的扫描/发布与 `detach_wake_fd` 的清槽/水位线收缩；发布顺序为 mask → high → fd，移除 `WAKE_FD_PENDING` 与无锁 `shrink_wake_high`；`sig_handler` 仍只做 SeqCst 读与 `write`，不取锁。
- 验证：新增尾槽/多槽缩容、8 线程 × 4000 轮 churn、4 线程开关监听 + 持续 `raise` 的丢唤醒回归；撤回旧实现时两个回归均失败。Linux 容器内 `hio_linux_sys` 全量测试通过；交叉 clippy 通过。
- 待 c1 终验。
