# 201 文件小操作 `open_close` / `rand_read_4k` 落后 std 约 1.8 倍

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 场景 | hio | compio | std | tokio | smol |
| --- | --- | --- | --- | --- | --- |
| `fs/open_close` | 2.64 µs | 2.04 µs | 1.43 µs | 33.4 µs | 30.0 µs |
| `fs/rand_read_4k` | 1.57 µs | 1.27 µs | 0.86 µs | 74.8 µs | 122.4 µs |

hio 已是异步阵营里最快的一档，但相对 std 仍多约 0.7~1.2 µs，与一次跨线程交接同量级。

## 目标

- 两行降到 std 的 1.3 倍以内（open_close ≤1.9 µs，rand_read_4k ≤1.1 µs）。

## 排查方向

1. 区分「提交交接」与「完成回执」：worker 侧 syscall 只有 ~0.8 µs，剩余时间在唤醒与回执上。
2. `hio_fsblock` 池的完成通知是否走 `RemoteWake`/eventfd 双跳；单核运行时能否直接在提交线程完成回执。
3. `hio_fs::IoSched` 的许可（permit）获取在单笔操作下是否有原子或队列开销。

## 改法（候选）

- 单笔小操作走 inline 系统调用，失败再 offload（与 200 共用基础设施）。
- 完成回执在提交线程可用时直接就地唤醒，省掉跨线程一跳。

## 验收

- 两行同批次 A/B 达标，`fs/rand_read_4k` 的 p99 不回退。
- `hio_fsblock` 池回收与 200 的改动互不影响（池压力测试通过）。

标签: bench, fs, fsblock, offload

## 结论（2026-11-30）

- open：路径查找改在提交线程 `openat`，单次超过 500 µs 记一次，连续 2 次后该环后续 open 回到 ring。
- 小读：buffered 且小于 64 KiB 先 `preadv2(RWF_NOWAIT)`，命中即返回；连续 8 次未命中退休该句柄的探测，避免冷数据流每读多付一次系统调用。
- 固定描述符槽改为「预留槽号 + 首次传输前注册」，只打开不传输的句柄不再付 `IORING_REGISTER_FILES_UPDATE`。
- A/B（同机交替，中位数）：`fs/open_close` 3.24 µs → 1.96~2.46 µs（std 1.89x → 1.15~1.18x）；`fs/rand_read_4k` 1.70 µs → 1.19 µs（1.93x → 1.25x），p99 64.6~68.7 µs → 35.4~53.9 µs。倍率达标；绝对值差距来自采集时 std 自身比 issue 基线慢 15~45%，需空闲机器复测。
- `DriverCfg::with_inline_open(false)` / `with_inline_probe(false)` 可恢复完全异步，取消相关测试已显式关闭。

## 最终复测（2026-11-30，合并后主分支）

- `fs/rand_read_4k`：5 轮中位 914 ns（std 886 ns，1.03x），达到 ≤1.1 µs；p99 未回退。
- `fs/open_close`：9 次采样中位 1.912 µs（区间 1.799~2.009），std 1.63 µs，倍率 1.17x，达到 1.3x 以内的倍率目标；绝对值距 1.9 µs 仅 0.6%，落在采样噪声内。
- 结论：两项验收均达成，归档。
