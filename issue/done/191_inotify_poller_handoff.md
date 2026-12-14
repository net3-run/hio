# 191 Linux 目录轮询权交接后取消接收者会让其他目录永久停等
优先级: P0
批次: R3
前置依赖: 无

## 现象
- 位置：`kernel/linux/src/select/ext.rs:136-141` 经 `kernel/epoll/src/watch.rs:338-354` 或 `kernel/uring/src/watch.rs:97-106` 进入 `kernel/linux_sys/src/watch.rs:604-635` 的共享轮询循环。
- 证据：A 持有 `PollerGuard` 阻塞在 `poll_readable().await`，不同目录 B、C 分别停在 `wait_ready`。取消 A 后，`kernel/linux_sys/src/watch.rs:165-184` 清除 poll_active，只取出一个 waker 唤醒。假定选中 B，在再次 poll 之前取消 B。此时 B 尚未持有新的 PollerGuard，其 `WatchWaitGuard::drop`（同文件 201-222）只清理自己的登记，没有把轮询权交给 C。
- 影响：此时既无内核等待者，也无被调度的等待者。C 对应目录再有事件，仍无人执行 `pump_nonblocking`。现有 `kernel/linux_sys/tests/unit/watch_mux.rs:99-144` 仅验证交接前取消，未覆盖唤醒后接管前的窗口。此问题不要求在同一目录上并发等待。

## 目标
- 轮询权空闲且还有等待者时，接收者在实际接管前被取消，其他等待者仍能接管。

## 改法
- 在 `hio_linux_sys::watch` 将单次交接提取为私有函数，在轮询权空闲时取出一个已登记的 waker，结束状态借用后再唤醒。让 PollerGuard 释放及 WatchWaitGuard 取消未完成等待时共用它。后者先撤销本次登记，并在已获通知但还未恢复执行时继续交接。保留单一内核轮询者和现有公开接口。

## 验收
- Linux 单测中让 A 持权、B 与 C 分别停等。释放 A，以唤醒计数确定选中者，在其再次 poll 前取消它。只靠调度通知，剩余者须被唤醒，能接管并读取对应目录事件。验证轮询权已被其他等待者取得时不会重复交接。
- 待执行 `bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring -p hio_linux --all-features`。本轮在 macOS 通过状态转移核对，未运行 Linux 内核。

标签: linux, inotify, cancellation

## 甄别结论（2026-12-14）

- 成立：`PollerGuard::drop` 将 `poll_active` 置否后只取走一个 waker（`HashMap` 迭代序）并唤醒；若该等待者在重新 poll 前取消，`WatchWaitGuard::drop` 只能清理自己登记（已被取走），其余等待者既不在内核等待也没有被调度，永久停等。
- 现有 `kernel/linux_sys/tests/unit/watch_mux.rs` 只覆盖交接前取消，未覆盖“已被唤醒、尚未接管”的窗口。
- 待实现：轮询权空闲且仍有等待者时，任何接收者取消都必须把接管机会转交给下一个等待者。

## 完成情况（2026-12-14）

- 实现：`MuxState` 增加 `poll_offer: Option<(watch_id, WaitId)>`；`PollerGuard::drop` 在释放轮询权时取一个等待者并登记交接；只有 `try_claim_poller` 成功才消费该记录，未接管的退出由 `WatchWaitGuard::drop` 按令牌匹配转交给下一个存活等待者。
- 验证：`watch_mux.rs` 新增“唤醒后接管前取消”等用例，在 aarch64 Linux 实机 20 轮重复通过；协调者在 c1 复跑。
- 提交：15314df。
