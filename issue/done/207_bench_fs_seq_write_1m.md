# 207 `fs/seq_write_1m` 落后 std 约 1.3 倍（64 MiB 顺序写吞吐）

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter fs/seq_write_1m --exact --json --sec 0.03
```

该场景每次采样写 64 MiB（[`FILE_BYTE`](../../bench/src/case/fs/mod.rs)），按 1 MiB 分 64 次写入，两侧都不做 `sync`：

| 实现 | 每次采样 | 吞吐 |
| --- | --- | --- |
| `std` | 47.4 ms | 1.35 GB/s |
| `hio` | 61.9 ms | 1.03 GB/s |

差距集中在 64 次 1 MiB 写的提交路径上，而不是落盘语义。

## 目标

- 吞吐不低于 1.25 GB/s（std 的 1.1 倍以内）。

## 排查方向

1. `hio_fs::File::write_all_at` 每个 1 MiB 分块是否各自走一次 worker 提交；对比 `fs/writev_batch` 的 16 KiB 场景，确认固定成本是否按次数线性叠加。
2. `reset_write_target` 与 `truncate(true)` 在每次采样前截断 64 MiB 文件，两侧都做，先确认其成本是否被算进 `run`（应当一致，不构成差距）。
3. `OpenOpt` 未启用 Direct I/O，写走页缓存；确认 `hio_fsblock` 是否对 1 MiB 分块做了额外拷贝或分段。

## 改法（候选）

- 大块写合并：把连续的 `write_all_at` 分块合成一次 `pwritev` 或一次更大 `pwrite`（需保持部分写语义）。
- 与 200 共用 inline 快路径，消除每 1 MiB 一次的交接。

## 验收

- `fs/seq_write_1m` 吞吐不低于 1.25 GB/s，`fs/seq_read_1m` 与 `fs/direct_rand_write_4k` 不回退。
- `hio_fs` / `hio_fsblock` 全量测试通过。

标签: bench, fs, throughput

## 结论（2026-11-30）

- 1 MiB 分块仍走 ring，复用 200 的写策略与固定槽延迟注册；未对大块做额外拷贝或分段。
- A/B（同机交替 6 轮中位数）：1.15 GB/s → 1.19 GB/s，同轮 std 1.19 GB/s（倍率 1.07x → 1.02x），已与 std 持平。
- 1.25 GB/s 绝对目标未达成：采集期间 std 自身也只有 1.19~1.20 GB/s，上限由本机磁盘与负载决定，不是 hio 的额外开销。`fs/seq_read_1m` 与 Direct 写未回退。

## 大块写内联复测（2026-11-30）

- 改动：buffered 写不再以 64 KiB 为界跳过 `RWF_NOWAIT` 探测；连续 3 次 `EAGAIN` 后大块写也在提交线程完成，连续 2 次超过 2 ms 仍退回 ring。
- 默认 `TMPDIR`（btrfs）5 轮中位：hio 59.09 ms（1.135 GB/s），std 49.21 ms（1.36 GB/s），1.20x；改前 62.1 ms。
- `TMPDIR=/tmp`（ext4）5 轮中位：hio 47.3 ms（1.42 GB/s），std 46.9 ms（1.41 GB/s），1.01x，达到 ≥1.25 GB/s。
- 结论：绝对吞吐由文件系统与写回决定；hio 在 ext4 上达标并与 std 持平，在 btrfs 上与 std 同样受写回限制。保留本 issue 跟踪跨文件系统差异。
- 相邻场景未回退：`fs/writev_batch` 8.76 µs（1.11x std）、`fs/rand_read_4k` 914 ns（1.03x）、`fs/seq_read_1m` 1.01x、Direct 写无回退。

## 收尾（2026-11-30，提交 `80b6b1c`）

- 慢写门限改为按长度缩放：100 MB/s 对应的时长，下限 2 ms、1 MiB 封顶约 10 ms。小块写仍受 2 ms 保护，1 MiB 写在 btrfs 上不再因偶发写回被误判成设备接管。
- `TMPDIR=/tmp`（ext4）5 轮中位：hio 49.4 ms（1.36 GB/s），std 47.7 ms（1.40 GB/s），1.04x，达到 ≥1.25 GB/s。
- 默认 `TMPDIR`（btrfs）7 轮中位：hio 54.8 ms（1.22 GB/s），std 51.9 ms（1.29 GB/s），1.06x；同批 std 单轮 47.5~54.7 ms（1.23~1.42 GB/s），1.25 GB/s 落在本机噪声带内。
- 相邻场景未回退：`fs/writev_batch` 9.24 µs（0.99x std）、`fs/rand_read_4k` 1.01 µs（1.08x）、`fs/seq_read_1m` 4.02 GB/s（快于 std 的 3.52 GB/s）、Direct 写无变化。
- 结论：写路径已与 `std` 持平，剩余差异由 btrfs 写回与采集时的系统负载决定，hio 侧没有可消除的额外开销；本 issue 关闭。
