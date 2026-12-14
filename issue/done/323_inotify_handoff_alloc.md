# 323 Linux 轮询权每次成功交接都为单个 waker 分配向量
优先级: P1
批次: R3
前置依赖: 无

## 现象
- 位置：`kernel/epoll/src/watch.rs:348-354` 和 `kernel/uring/src/watch.rs:102-106` 调用 `kernel/linux_sys/src/watch.rs:649-694`。轮询者接收事件后返回、取消或让出轮询权时触发 PollerGuard::drop（184-199），接收者未接管就退出会触发 WatchWaitGuard::drop（219-247）。
- 证据：两处都新建 Vec，调用第 169-177 行的 take_one_waiter。它在 `kernel/slab/src/wait.rs:107-114` 取得首个登记后 push 并立即 return，每个向量最多容纳一个 Waker。只要选中等待者，新建的零容量 Vec 就需要扩容，唤醒后立即释放。基线 `fd86c78` 的 PollerGuard::drop 使用局部 Option 直接取出 waker。
- 影响：两个目录轮流等待同一个 mux，每次成功交接都新增一次分配及释放。#191、#193 要求记录令牌并精确转交，不要求暂存一批唤醒对象。此项与 WaitSet 内部选取登记的扫描成本相互独立。

## 目标
- 每次交接最多唤醒一个等待者，保存正确交接令牌，传递 waker 的过程不分配内存。

## 改法
- 将 take_one_waiter 改为接受 &mut MuxState，在状态内更新 poll_offer 并直接返回 Option<Waker>，没有候选时清空 offer。两个析构点在借用结束后唤醒返回的单个 waker，保留 WatchWaitGuard 对旧令牌的匹配及旧 waker 的借用外释放。事件广播的多等待者集合不变。

## 验收
- 在 `kernel/linux_sys/tests/unit/watch_mux.rs:271-310,650-703` 的交接与取消转交场景中，预先完成所有登记，用不分配的计数 waker 和当前线程的分配计数器分别测量释放轮询权、取消接收者两段，均应零分配，选中的等待者各被唤醒一次，正常接管不额外唤醒。
- 执行 `bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring --all-features`。本轮静态核查，未在 Linux 真机测量。

标签: linux, inotify, allocation

## 甄别结论（2026-12-14）

- 成立：`PollerGuard::drop` 与 `WatchWaitGuard::drop` 都新建 `Vec<Waker>` 并调用 `take_one_waiter`，后者只 push 一个元素便返回，零容量 Vec 必然扩容一次。
- 目标与改法采纳：`take_one_waiter` 改为在 `MuxState` 内更新 `poll_offer` 并返回 `Option<Waker>`；两个析构点在借用结束后唤醒单个 waker，不分配。事件广播的多等待者仍用集合。
- 待实现（lane linux）。

## 完成情况（2026-12-14）

- 实现：`take_one_waiter` 改为在 `MuxState` 内更新 `poll_offer` 并返回 `Option<Waker>`；两个析构点在借用结束后唤醒单个 waker，不再为单元素分配 `Vec`。
- 验证：交接/取消转交的线程内分配计数为零；c1 Linux 全量通过。
