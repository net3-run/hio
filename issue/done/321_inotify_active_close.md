# 321 Linux 共享监听关闭活跃轮询句柄后等待可能永久挂起
优先级: P0
批次: R3
前置依赖: 无

## 现象
- 位置：`kernel/linux/src/select/ext.rs:129-145` 的两种后端都使用 LinuxDirWatch。`kernel/epoll/src/watch.rs:330-355` 和 `kernel/uring/src/watch.rs:89-107` 将目录等待交给 `kernel/linux_sys/src/watch.rs:649-694`。
- 证据：在同一个 InotifyMux 上为同一目录打开 A、B，`kernel/linux_sys/src/watch.rs:293-331` 以 IN_MASK_ADD 注册，两个句柄共用 wd。空目录无事件时让 A 取得轮询权并停在第 682 行。此时只有内核可读等待，A 没有走第 692 行在 WatchEntry.wait 登记。此时可用公开的 `A.close()`（634-639）关闭 A，它只借用 &self，与按值消费句柄的 dir_watch_close 不同。
- 影响：第 455-485 行只唤醒 A 的 WatchEntry.wait。B 仍在使用这个 wd，因此不会移除内核监听，也没有移除事件让共享 fd 可读。A 的任务收不到关闭通知，后端即使因其他任务重轮询 A，也仍在等待 fd 可读（`kernel/epoll/src/watch.rs:289-326`、`kernel/uring/src/watch.rs:102-106`）。若没有其他目录事件，A 无法返回 closed。#191–#193 覆盖的是等待轮询权的任务，均未关闭当前内核轮询者。

## 目标
- 直接关闭活跃句柄也应唤醒它，使在途等待返回 closed，并让同 wd 的其他句柄继续接收事件。

## 改法
- 在 hio_linux_sys 的 InotifyMux 中为唯一活跃轮询者记录句柄 id 和内联关闭通知 waker。用 poll_fn 驱动已固定的可读 Future，同时检查当前句柄关闭状态并刷新该通知。remove_watch 取走匹配 id 的通知，结束状态借用和内核清理后再唤醒。关闭时退出并取消可读 Future，随后由 PollerGuard 清除活跃登记并沿现有路径交接。取消及正常完成均清除登记，在借用外释放旧 waker。保留现有公开签名。

## 验收
- 在 `kernel/linux_sys/tests/unit/watch_mux.rs` 中为同一路径打开 A、B。用永不就绪的可读 Future 驱动 A，B 等待轮询权。调用 A.close 后不写目录，检查 A 收到唤醒且下一次轮询返回 closed，可读 Future 已析构，B 能接管。再创建文件确认 B 收到事件。覆盖关闭非活跃 B 不打断活跃 A。
- 执行 `bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring -p hio_linux --all-features`。本轮在 macOS 静态核查，未跑 Linux 真机。

标签: linux, inotify, close, wake

## 甄别结论（2026-12-14）

- 成立：活跃轮询者停在 `poll_readable()`，并未登记到 `WatchEntry.wait`；`close()` 只移除用户态映射并唤醒该表的登记，且同 wd 还有兄弟句柄时不会产生 `IN_IGNORED`/fd 可读，活跃轮询者的任务无法被唤醒返回 closed。
- 目标与改法采纳：为当前活跃轮询者登记“关闭通知”waker，用 `poll_fn` 同时检查本句柄 closed 与可读 Future；`remove_watch` 取走通知，结束状态借用与内核清理后再唤醒。保留公开签名。
- 待实现（lane linux）。

## 完成情况（2026-12-14）

- 实现：`MuxState` 增加 `poll_close` 与 `CloseNotice`；活跃轮询者用 `poll_until_closed` 同时检查本句柄 closed 与可读 Future，关闭时返回 closed 并沿既有路径交接轮询权。
- 验证：`watch_mux.rs` 覆盖活跃句柄 close（同伴 B 继续收事件）、关闭非活跃兄弟不打断轮询者；c1 Linux 2588 项测试通过。
