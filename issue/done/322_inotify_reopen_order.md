# 322 Linux 关闭目录时唤醒回调重开同一路径会误删新监听
优先级: P1
批次: R3
前置依赖: 无

## 现象
- 位置：`kernel/linux_sys/src/watch.rs:581-630` 为非轮询者登记 waker，公开 close（634-639）调用 remove_watch（455-485）。关闭最后一个同 wd 句柄时，先删除用户态映射，在第 477-479 行调用 waker.wake()，第 480-485 行才调用 inotify_rm_watch。
- 证据：让另一目录 A 持有轮询权，B 是自己目录上唯一句柄，在 B.wait_ready 登记一个唤醒时同步重开 B 路径的 waker。调用 B.close 后，唤醒回调可以重入同一 mux 的 add_watch，因为可变借用已经结束。第 293-331 行使用 IN_MASK_ADD，此时旧的内核监听还在，新句柄 C 取得相同 wd 并完成登记。回调返回后，旧关闭流程以这个 wd 移除 C 的内核监听。
- 影响：C 打开成功却无法继续收事件。随后处理 IN_IGNORED 时，第 99-103、400-414 行还会删除 C 的新映射。现有 `kernel/linux_sys/tests/unit/watch_mux.rs:173-225` 仅验证替换 waker 时析构可重入，未覆盖关闭通知里的重新注册。

## 目标
- 最后一个句柄的内核注销先于用户回调，关闭通知中重开的监听持续有效。

## 改法
- 在 InotifyMux::remove_watch 结束 MuxState 借用后，先对最后一个句柄执行 inotify_rm_watch，再唤醒取出的等待者。同 wd 仍有其他句柄时保持不注销，所有外部回调继续在借用之外执行。公开接口不变。

## 验收
- 在 `kernel/linux_sys/tests/unit/watch_mux.rs` 固定 A 持有轮询权，B 被关闭时由唤醒回调在同线程同步重开同一路径并保存 C。释放轮询权后创建子文件，驱动共享 fd，断言 C 未关闭且收到 Create，B 返回 closed。另测原 wd 有存活兄弟句柄时关闭 B 不影响兄弟句柄。
- 执行 `bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring --all-features`。本轮在 macOS 静态核查，未跑 Linux 真机。

标签: linux, inotify, reentry

## 甄别结论（2026-12-14）

- 成立：`remove_watch` 在结束状态借用后先 `wake()` 再 `inotify_rm_watch`；唤醒回调可重入 `add_watch`，`IN_MASK_ADD` 让新句柄复用旧 wd，随后旧关闭流程删除该 wd，新监听失效。
- 目标与改法采纳：最后一个句柄先执行 `inotify_rm_watch`，再唤醒取出的等待者；有兄弟句柄时不注销。所有外部回调仍在借用之外。
- 待实现（lane linux）。

## 完成情况（2026-12-14）

- 实现：`remove_watch` 在结束状态借用后先对最后一个 wd 执行 `inotify_rm_watch`，再唤醒等待者与轮询者；关闭回调中同步重开同一路径的监听保持有效。
- 验证：`watch_mux.rs` 新增关闭回调重开同路径用例；c1 Linux 全量通过。
