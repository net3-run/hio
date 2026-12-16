# 192 同一 Linux 目录监听句柄的多个等待共用一个 waker，取消时丢唤醒
优先级: P0
批次: R3
前置依赖: 无

## 现象
- 位置：`kernel/trait/src/watch.rs:183-188` 允许共享借用同一监听句柄。`kernel/linux/src/select/ext.rs:136-141` 经 `kernel/epoll/src/watch.rs:338-354`、`kernel/uring/src/watch.rs:97-106` 调用 `kernel/linux_sys/src/watch.rs:604-635`。
- 证据：让另一目录 A 始终持有轮询权，在共享同一 mux 的目录 B 上依次挂起 B1、B2。每个 WatchEntry 只有一个 waker（`kernel/linux_sys/src/watch.rs:136-142`）。若两者的 waker 不同，B2 在 567-577 行覆盖 B1，取消 B2 时 201-222 行清空登记。若两者共用 waker，B2 在 567-572 行未获得自己的登记，取消 B1 也会清空唯一的 waker。
- 影响：A 收到 B 的事件并按同文件 396-419、145-150 行入队，却无法唤醒仍在等待的 B。此时即使不取消轮询者，仍会丢失通知。旧单 #051 的修复仅覆盖 macOS。

## 目标
- 同一目录中每个挂起的等待都能独立取消，入队时存活者仍能取得事件，事件只消费一次。

## 改法
- 将 `kernel/mac/src/watch.rs:73-177` 的单等待内联、竞争时惰性登记机制抽到 `hio_slab` 的公开定义模块，macOS 的 `DirWaitGuard` 和 Linux 的 `WatchWaitGuard` 直接使用，不增加二次导出。在 `kernel/linux_sys/Cargo.toml:34,46-49` 的 watch 特性中启用已有的可选依赖 `dep:hio_slab`。Linux 的 WatchEntry 按独立令牌登记，取消只撤销本项。事件入队、内核移除和用户关闭（`kernel/linux_sys/src/watch.rs:145-150,373-389,430-451`）取出全部等待者，轮询权交接（165-184）只取一项，均在借用结束后唤醒。保持 `LinuxDirWatch::wait_ready`、`WatchDriver` 和下游公开调用不变。

## 验收
- 在 `kernel/linux_sys/tests/unit/watch_mux.rs` 固定 A 持有轮询权，对同一 B 句柄覆盖共享与独立 waker、先取消 B1 与先取消 B2 四种组合。向 B 路由事件，存活者必须收到通知并取到事件。保留原有取消交接及重入析构测试。
- 待执行 `./test.sh -p hio_slab -p hio_mac`、`bun tool/miriTest.js -p hio_slab`、`bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring -p hio_linux --all-features`。本轮为源码推演，未跑 Linux 真机。

标签: linux, inotify, watch

## 甄别结论（2026-12-14）

- 成立：`WatchEntry` 只有一个 `waker` 槽位。同一目录并发等待时，后到者覆盖先到者；若两者 `will_wake` 相同则后到者不登记，先到者取消时会清空唯一槽位；两种路径都会丢失唤醒。
- #051 的按等待令牌登记只改了 macOS，Linux 仍是单槽语义。
- 与 #191 同一文件、同一状态机，合并为一个批次开发，避免互相冲突。
- 待实现：每个挂起等待独立登记与取消，入队时唤醒全部存活等待，事件只被一个等待者取走。

## 完成情况（2026-12-14）

- 实现：`WatchEntry` 的单个 `waker` 槽改为 `hio_slab::wait::WaitSet`（inline 优先，竞争时惰性 `GenSlab`），每个挂起等待持有独立 `WaitId`；入队时一次唤醒全部存活等待，事件仍只被一个等待者取走；取消只移除自己的登记。
- macOS 同步复用同一 `WaitSet`，删除本地 `DirWakers`。
- 验证：`watch_mux.rs` 覆盖共享/独立 waker × 先取消 B1/B2 四种组合、事件只消费一次；hio_mac 迁移后 271 项测试通过（与 slab 合并跑）。
- 提交：15314df（linux）、cbba833（mac）。
