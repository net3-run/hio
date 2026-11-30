# 205 `timer/timeout_ready` 落后 compio 约 1.5 倍

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/次 |
| --- | --- |
| `compio` | 5.5 |
| `hio` | 8.3 |
| `tokio-ct` / `smol` / `monoio` | 49~59 |

本轮已把 hio 从 11.6 ns 降到 8.3 ns（未 armed 早退 + 慢路径拆出），仍是 compio 的 1.5 倍。

## 目标

- ≤6 ns/次。

## 排查方向

1. 定时器节点入轮是否每次写 `SleepPhase` 与 `TimerNode` 的 waker 槽；ready-timeout 路径能否完全不写节点状态。
2. `Sleep::poll` 的首次 poll 是否做了一次多余的 `Weak::upgrade`。
3. `hio_exec` 时间轮的分桶计算是否可用位运算替代取模。

## 改法（候选）

- 为「已完成/未 armed」路径提供只读判定，避免 `RefCell` 借用。
- 入轮时缓存桶索引，取消时复用。

## 验收

- `timer/timeout_ready` ≤6 ns，`timer/sleep_1ms` 与定时器并发用例不回退。
- `hio_exec` 定时器测试通过。

标签: bench, exec, timer

## 结论（2026-11-30）

- 根因：`Sleep::new` 在构造时写入完整的 48 字节 `TimerNode` 与 phase，ready-timeout 路径从不 poll 定时器，却为节点付出构造与析构成本。
- 改动：节点改为 `MaybeUninit`，首次 poll 且确实要入轮时才就地物化；`Drop`/取消先判 phase，未物化直接返回。`Sleep::node()` 因此改为 `Option<&TimerNode>`（本仓库不要求向上兼容）。
- A/B（绑核 + RT + 交错 5 次中位数）：8.3 ns → 5.5 ns，达标 ≤6；`timer/arm_cancel`、`timer/fire_batch_virtual` 未回退。
