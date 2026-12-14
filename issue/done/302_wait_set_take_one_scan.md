# 302 连续转交目录轮询权会反复扫描已取走的等待槽
优先级: P1
批次: R1
前置依赖: 无

## 现象
- `kernel/slab/src/wait.rs:107-113` 取完内联项后每次都调用 many.iter().next()。迭代器在 `kernel/slab/src/gen_slab.rs:275-295` 从索引 0 过滤空槽，remove 在同文件 253-266 行把取走的槽标为空，槽数组长度保持不变。
- `kernel/linux_sys/src/watch.rs:592-617` 允许同一目录的多个等待登记在同一 WaitSet。另一个目录的轮询者退出后，`kernel/linux_sys/src/watch.rs:169-176,184-197` 选出一个等待者。若在其接管前依次取消每个被选中的等待，219-245 行的 guard 每次继续调用 take_one_waiter。#191、#193 解决了交接中断，但连续交接仍会反复遍历同一空前缀。
- 一项内联、N 项连续竞争登记且无新登记时，取走 N 项需检查 1 + 2 + … + N 个槽，最后一次探空还要检查 N 个槽。本机用 nightly Miri 调用当前 WaitSet，登记 65 项后循环 take_one，64 个竞争键的索引加一之和为 2080。即使只有一个非空目录，连续交接的槽扫描也是 O(N²)。

## 目标
- 无新增登记时，连续取走同一批等待者的总扫描次数随槽数线性增长。已空的竞争表可常数时间判空。

## 改法
- 在 WaitSet 中保存竞争槽的扫描下界。为 GenSlab 提供 crate 内部从指定索引的切片起点寻找首个活跃键的方法，取出后将下界推进到下一槽。新登记落入更低索引时回调下界，整表 drain 时归零，竞争表为空时用已有 live_cnt 直接结束。内联项仍优先，保持 WaitId、注销、陈旧令牌和轮询交接语义，不新增对外导出。

## 验收
- 在 `kernel/slab/tests/unit/wait.rs` 覆盖 65 个登记、连续取走、低位空槽重用、陈旧令牌取消和 drain 后再登记。用测试内访问计数验证无重插时每个竞争槽至多检查一次。扩展 `kernel/linux_sys/tests/unit/watch_mux.rs`，连续取消被选中的等待者，最后一项仍能实际接管。
- 运行 `./test.sh -p hio_slab -p hio_mac`、`bun tool/miriTest.js -p hio_slab`、`bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys --all-features`。

标签: slab, wait, inotify, complexity

## 甄别结论（2026-12-14）

- 成立：`WaitSet::take_one` 取完内联项后每次都 `many.iter().next()`，`iter` 从索引 0 过滤空槽；连续转交同一批等待者时已取走的前缀被反复扫描，总扫描 O(N²)。
- 目标与改法采纳：在 `WaitSet` 保存竞争表扫描下界，`GenSlab` 增加 crate 内部“从指定索引找首个活跃键”的方法；取出后推进下界，新登记落入更低索引时回退，整表 drain 时归零，空表用 `live_cnt` 常数时间结束。保持 WaitId/取消/交接语义，不新增对外导出。
- 与 #301 同属 `hio_slab`，合并为一个 lane。

## 完成情况（2026-12-14）

- 实现：`WaitSet` 增加 `scan_lo`，`take_one` 取走竞争键后推进下界，新登记落入更低索引时回退，`drain` 归零；`GenSlab` 新增 `pub(crate) first_live_from`，空表用 `live_cnt` 常数时间返回。
- 验证：`hio_slab` 125 项测试通过；65 个登记连续取走每槽最多访问一次（测试内 `probe_cnt`），低位重用、陈旧令牌、drain 后再登记均覆盖。
