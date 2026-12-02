# 204 `spawn/many_batch` 落后 monoio 约 1.6 倍

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/任务 |
| --- | --- |
| `monoio` | 4.0 µs |
| `hio` | 6.2 µs |
| `tokio-ct` / `smol` | 同场景对照见报告 |

## 目标

- ≤4.5 µs/任务。

## 排查方向

1. `bench/src/case/spawn_timer.rs` 的批量生成 + 汇合路径：每任务是否经历两次就绪环入队（spawn 入队 + join 唤醒）。
2. `hio_exec` 的 `spawn` 是否分配独立完成槽（`hio_slab`）；批量场景下槽位分配与回收的原子数。
3. `JoinHandle::await` 的唤醒是否走 `Waker` 间接调用，能否在本地队列直接完成。

## 改法（候选）

- 批量生成路径预分配任务槽与完成槽。
- 同一批次内的 join 用「本地就绪环直接回调」而不是重新入队。

## 验收

- `spawn/many_batch` ≤4.5 µs，`spawn/empty`、`spawn/yield`、`spawn/batch64` 不回退。
- `hio_exec` 单测与 Miri 通过。

标签: bench, exec, spawn

## 结论（2026-11-30）

- 根因：批量汇合按顺序 `join.await`，首个未完成 join 让汇合任务反复抢在兄弟任务之前被 poll，一轮多出约 64 次调度往返。
- 改动：join 唤醒的同核任务排到就绪 FIFO 尾；同核 waker 直接操作引用计数与状态位；输出 `TypeId` 移入 vtable 常量；无析构的 stage 原位覆盖。
- A/B（绑核 + RT + 交错 5 次中位数）：6197 ns → 3348 ns（-46%），达标 ≤4500；`spawn/done`、`spawn/yield_rt` 未回退。
- `hio_exec` 126 项测试与 Miri（lib、timer）通过。
