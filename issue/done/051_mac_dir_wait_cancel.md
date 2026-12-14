# 051 macOS 目录监听取消后注册的等待会丢失先注册者的唤醒

优先级: P0
批次: R5
前置依赖: 无
同文件: 与 052 共用 `kernel/mac/src/watch.rs`，由同一代理顺序完成

## 甄别结论
- 成立：`kernel/trait/src/watch.rs` 的 `dir_watch_next` 只借 `&self` 与 `&DirWatch`，允许同一监听上的多个等待；`kernel/mac/src/watch.rs` 的 `WatchKind::Dir` 只保存一个 `waker` 和一个 `waker_gen`。
- 成立：后注册的等待通过 `waker.replace` 覆盖先注册者；取消后注册者时 `waker_gen` 匹配，析构取走唯一的 waker。先注册者随后永远收不到事件。
- 更正：问题不限于同一任务。两个不同 waker 时同样由后者覆盖前者，取消后者即丢失前者的唤醒。
- 更正：现有 `kernel/mac/tests/watch.rs` 的 `cancelled_concurrent_dir_wait_keeps_the_other_waker` 使用同一 waker 并取消第一个等待，`waker_gen` 使第二个安装存活，因此覆盖不到“取消后注册者”的路径。
- 影响成立：`on_event` 只 `waker.take()` 一个 waker，没有其他唤醒来源。

## 目标
- 任意顺序取消只撤销自己的登记，存活等待者在目录事件或错误到来时能被调度。
- 单次通知仍只由一个等待者消费，其余存活者重新挂起。
- 单等待路径不引入堆分配。

## 改法
- 在 `WatchKind::Dir` 内按等待令牌保存 waker：无等待、单等待内联，出现竞争时再登记到惰性创建的 `hio_slab::GenSlab<Waker>`（mac crate 已依赖 `hio_slab`）。
- `DirWaitGuard` 持有自己的令牌，重轮询只更新本项，取消只移除本项。
- 事件到达时把所有登记移到已有唤醒队列，保留 `pending_flag` 的单次取走语义。
- 同步调整 `dir_watch_next` 与直接/延迟关闭路径，在驱动借用结束后释放 waker，避免在 `RefCell` 借用内析构。

## 验收
- 扩展现有测试，覆盖相同 waker 与不同 waker 下“先取消 A”“先取消 B”四种组合：写入目录后只驱动事件循环，限时内断言存活者收到唤醒，再轮询必须取得事件。
- 补充事件已到达后再取消一个等待的场景，断言另一个等待者仍能取走 `pending_flag`。
- 在 macOS 运行 `./test.sh -p hio_mac`、`bun tool/miriTest.js -p hio_mac`（若目标支持）、`bun tool/sliceCheck.js`。

标签: macos, watch, cancellation
