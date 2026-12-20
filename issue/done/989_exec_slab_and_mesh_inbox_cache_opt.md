# 989 优化 hio_exec slab 伪共享与 hio_mesh MpscInbox 冗余原子开销
优先级: P1
批次: R8, R9
前置依赖: 980, 981

## 现象
- `kernel/exec/src/slab.rs:249-250` 的 `static ARENA: [ColdMutex<ClassArena>; CLASS_CNT]` 未加 `CachePad`，5 个尺寸类全局锁伪共享；`LocalPool::flush`/`drop`（line 355-365, 410-420）循环逐块加锁最多 64 次；`ClassArena::give`（line 229-240）在持锁态做 `O(N)` 单向链表摘除并调用 `page_free`。
- `kernel/mesh/src/mpsc.rs:167-238` 的 `MpscInbox` 在每次 `push`/`pop_ready` 额外操作全局 `pending_cnt`，与底层 `MpscSeg` 的 `tail_idx`/`head.index` 重复；`InboxChanInner`（line 344-349）中 `tx_cnt` 与 `inbox.waker` 共享缓存行。

## 目标
- 消除跨核任务池尺寸类伪共享，将 `LocalPool` 批归还降为单次加锁、全空页摘除降为 `O(1)` 并在锁外释放内存。
- 将 `MpscInbox` 热路径每条消息的跨核原子 RMW 减半，并隔离冷热缓存行。

## 改法
- `ARENA` 改为 `[CachePad<ColdMutex<ClassArena>>; CLASS_CNT]`；新增 `arena_give_batch(class, head)` 单次加锁批量归还并将空页在锁外调用 `page_free`；在 `PageHdr` 空位增加 `prev` 指针形成双向链表实现 `O(1)` 摘除。
- `MpscInbox` 删除 `pending_cnt`，改为直接基于 `MpscSeg` 状态实现 `has_pending()`；用 `CachePad` 隔离 `InboxWaker` 与 `tx_cnt`/关闭标志；在 `recv` 路径消除重复 `disarm()`。

## 验收
- 执行 `./sh/clippy.sh`、`./test.sh -p hio_exec -p hio_mesh`、`bun tool/miriTest.js -p hio_exec -p hio_mesh`、`bun tool/auditAtomic.js`。

标签: exec, mesh, slab, cache-line, perf
