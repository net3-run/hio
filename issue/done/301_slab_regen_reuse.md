# 301 目录监听经历竞争后每次空唤醒都会重新分配并复制历史世代
优先级: P1
批次: R1
前置依赖: 无

## 现象
- #171、#172 的按槽失效和析构中断处理已生效。新问题出在 `kernel/slab/src/gen_slab.rs:189-196,325-335,382-388,403-414`。每次 drain 和 reset 都建立新的世代向量，容量取当前槽数与历史记录长度的较大者，未重建的尾部记录整段复制。最后一槽重建时直接丢弃历史向量及其容量。
- `kernel/slab/src/wait.rs:77-83,120-126` 的 many 在第一次竞争后保留，之后即使没有竞争者也会调用 many.drain()。Linux 在 `kernel/linux_sys/src/watch.rs:146-148,400-444` 逐条路由事件，每次 enqueue 都取走该目录的全部等待者，同一批事件尚未唤醒任务时就会连续清空同一张表。macOS 在 `kernel/mac/src/watch.rs:157-175` 也按报告调用 drain。
- 本机用 nightly Miri 直接加载当前 key、ready_key、gen_slab 和 wait 模块，给 WaitSet 登记 65 个 Waker::noop()，预留输出容量并首次 drain 后清空输出。以计数分配器包住接下来的 10 次空 drain，实测申请 10 次、共 2560 字节，即每次复制 64 个 u32。历史竞争槽峰值为 H，后续 B 个无等待者事件仅世代记录就要 O(BH) 的复制和 B 次分配。每次都重新登记满 H 个竞争者也因释放容量而无法预热。

## 目标
- 保留逐索引世代、部分重建和析构中断契约。空 drain 不分配、不复制历史尾部，预热后的等规模 drain 复用世代缓冲。

## 改法
- 在 GenSlab 内原地维护 regen_li。只在当前槽数超出历史记录长度时扩展，按索引覆盖当前槽前缀，未重建尾部保持原位。最后一槽重建时清空逻辑长度并保留容量。reset 继续释放值数组，drop_live 在调用析构前推进已退出槽的世代，重试清表时重新计算当前前缀。保留公开接口与键布局。

## 验收
- 仿照 `kernel/slab/tests/defer_queue.rs:125-195` 的线程内计数，先预热 65 个注册和足够的输出空间，分别测试反复空 drain、每轮只重建一个竞争槽和每轮全部重建。测量阶段不应再有分配，旧键均不能撤销新登记。保留 #171、#172 的小世代上限和析构中断测试。
- 运行 `./test.sh -p hio_slab -p hio_mac`、`bun tool/miriTest.js -p hio_slab`、`bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys --all-features`。

标签: slab, wait, allocation

## 甄别结论（2026-12-14）

- 成立：`next_regen` 每次 `reset` / `drain` 都新建 `Vec`（容量取槽数与历史长度较大者）并整段复制未重建尾部；最后一槽重建时直接丢弃向量。`WaitSet::drain` 无条件调用 `many.drain()`，而 `GenSlab::drain` 即便没有存活登记也会重新计算世代记录，导致每次空 drain 一次分配与 4 字节/槽复制。
- 目标与改法采纳：原地维护 `regen_li`，只在槽数超出时扩展；覆盖当前槽前缀，未重建尾部保持原位；最后一槽重建时只清逻辑长度、保留容量。保留 #171/#172 语义与公开接口。
- 待实现（lane slab）。

## 完成情况（2026-12-14）

- 实现：删除每次清表新建 `Vec` 的 `next_regen`，改为 `rebuild_regen` 原地覆盖当前槽前缀、仅在槽数增长时 `reserve`、未重建尾部原位保留；最后一个记录索引重建时用 `clear()` 保留容量。空清表零分配零写入，`reset` 仍释放值数组。
- 验证：`hio_slab` 125 项测试通过；新增线程内分配计数回归（空 drain、单槽重建、全量重建均为 0 分配）。
