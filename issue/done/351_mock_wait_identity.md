# 351 Mock 并发等待以唤醒目标代替登记身份，取消或异向就绪时丢唤醒
优先级: P0
批次: R6
前置依赖: 无

## 现象
- `kernel/trait/src/watch.rs:183-204` 和 `kernel/trait/src/mount.rs:166-171` 允许并发等待。#051、#192 分别处理了 macOS 和 Linux 的目录登记，Mock 仍在 `kernel/mock/src/wait.rs:52-103` 用单个 WakerSlot 存储事件等待，并用 will_wake 判断取消归属。
- 目录和挂载分别在 `kernel/mock/src/watch.rs:215-256`、`kernel/mock/src/mount.rs:118-157` 刷新共享槽。A、B 依次 Pending，独立 waker 时 B 覆盖 A，取消 B 后留下空槽。共用 waker 时取消任一等待都可能清空槽。此后 `kernel/mock/src/watch.rs:89-99,441-445` 或 `kernel/mock/src/mount.rs:88-95,181-186` 注入事件，队列有数据却无人唤醒 A。
- 同一 pid 的两个等待共用 waker 时，`kernel/mock/src/watch.rs:304-364` 只登记一次，取消任一等待都会删掉唯一登记。其后 `kernel/mock/src/watch.rs:131-138,447-451` 注入退出状态也无法通知存活者。
- 同一原始句柄上先等 Read 再等 Write，`kernel/mock/src/watch.rs:378-427` 仅保留后者。只注入 readable 时，`kernel/mock/src/watch.rs:169-174,453-463` 只唤醒 Write，它不匹配又挂起，Read 可以一直收不到通知。此路径无需取消。
- 现有 `kernel/mock/tests/ext_chaos.rs:35-104,519-535` 和 `kernel/mock/tests/ext_domain_chaos.rs:178-202` 缺少上述并发组合。

## 目标
- 每个 Pending 的等待拥有独立登记。取消只撤销本次登记，事件到达后所有存活等待者都有机会检查结果，保留队列和退出状态的一次消费语义。

## 改法
- 直接复用 `kernel/slab/src/wait.rs:14-29,63-101,116-133` 的 `hio_slab::wait::{WaitSet, WaitId}`。将 EventSlot、ProcWaitSlot 和 RawWaitSlot 的等待登记统一为 WaitSet。目录、挂载、进程和原始句柄的等待各自持有当前槽的 ReadyKey 和 WaitId，重新轮询时只刷新自己的登记，取消时按两者撤销。pid 或句柄复用后不得拿旧令牌撤销新槽。
- 注入事件、关闭时取出全部登记，在结束 MockInner 借用后统一唤醒。同步调整 `kernel/mock/src/wait.rs:105-152` 的关闭回调与目录、挂载移除函数。就绪的消费仍在轮询时完成，未获结果的等待重新登记。移除无调用方的 clear_own，保留现有公开接口，不增加二次导出。

## 验收
- 覆盖同一目录、挂载、pid 和原始句柄上的两个等待，共用与独立 waker、两种取消顺序。取消后注入事件，先断言存活者收到唤醒，再轮询取结果。补 Read 和 Write 并发，先注入 readable，再注入 writable，两者应依次完成。保留事件过滤、乱序和退出状态只消费一次的测试。
- 执行 `./test.sh -p hio_mock -p hio_slab`、`bun tool/miriTest.js -p hio_mock -p hio_slab`、`bun tool/sliceCheck.js`。

标签: mock, watch, cancellation

## 甄别结论（2026-12-14）

- 成立：Mock 目录/挂载/进程/原始句柄的等待都用单个 `WakerSlot`，并以 `will_wake` 判断取消归属；同目标并发等待时后到者覆盖先到者，取消任一都会清空唯一登记，共用 waker 时更直接丢唤醒。raw 句柄 Read/Write 并发还会只保留后一个方向。
- 目标与改法采纳：改用 `hio_slab::wait::{WaitSet, WaitId}`，每个挂起等待持有槽键与自己的 WaitId，取消只撤销本次登记，注入事件/关闭时 drain 全部登记并在借用外唤醒；保留一次消费语义与公开接口，删除无调用方的 `clear_own`。
- 待实现（lane mock）。

## 完成情况（2026-12-14）

- 实现：目录/挂载/进程/raw 等待统一改用 `hio_slab::wait::{WaitSet, WaitId}`，每等待独立令牌；取消只撤本次登记，事件/关闭 drain 全部并在借用外唤醒；raw 就绪按方向消费、双向可并发完成；删除 `clear_own`。
- 验证：新增 `kernel/mock/tests/wait_identity.rs` 覆盖独立/共用 waker 两种取消顺序、挂载、pid、raw 双向；hio_mock+hio_slab 233 项测试通过。
