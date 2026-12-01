# 200 文件批量写 `fs/writev_batch` 落后 std 约 5 倍（异步 offload 固定成本）

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/次（16 KiB writev） | 倍率 |
| --- | --- | --- |
| `std` | 8.8 µs | 1.0x |
| `compio` | 46.8 µs | 5.3x |
| `hio` | 53.7 µs | 6.1x |

同一场景 `fs/open_close`（2.6 µs）与 `fs/rand_read_4k`（1.6 µs）只有 std 的 1.8 倍，说明 fsblock 的线程池交接本身约 1 µs 量级；批量写却慢到 5 倍，量级不匹配，需单独定位。

## 目标

- `fs/writev_batch` 降到 std 的 2 倍以内（≤18 µs/次），且不牺牲 `hio_fs` 现有语义（部分写、`O_APPEND`、Direct I/O、`IOV_CAP` 上限）。

## 排查方向

1. 拆开固定成本与内核成本：`strace -f -c -q` 统计单次 `run` 的 `pwritev2`、`futex`、`clock_nanosleep` 次数，确认每次 `writev_at` 是否只提交一条 `pwritev2`（当前观测到调用数与迭代数不成 1:1，可能是「先试写、再整单提交」或短写重试）。
2. `fsblock/src/op.rs::file_writev_at`：`pool.submit(op, ...)` 是否走了「唤醒 worker → 内核 syscall → 完成回执」的双跳；对照 `file_write_at`（`fs/seq_write_1m`）与 `file_open` 的单跳路径差异。
3. `fsblock/src/pool.rs` 的 worker 唤醒策略：worker 空闲时是否进入 `clock_nanosleep` 轮询，导致每笔提交都等一个调度周期。
4. `fs/src/sched.rs::IoSched::acquire` 在 `IoClass::LATENCY` 下是否有额外的记账或让出。

## 改法（候选）

- 页缓存写不阻塞的前提下，为「已确认非阻塞」的写路径提供 inline 快路径：先在调用线程 `pwritev2`，仅当返回 `EAGAIN` 才落回 worker 池（与 `OpenOpt::direct` 互斥）。
- 若必须保留 offload，则让 worker 常驻自旋一小段时间（与 `hio_exec` 阻塞池的 park 策略一致），消除每次唤醒。
- 统一 `writev_at` / `write_at` 的提交路径，去掉重复的试写。

## 验收

- `fs/writev_batch`、`fs/seq_write_1m`、`fs/open_close` 三行同批次 A/B，`writev_batch` ≤ 18 µs，另两行不回退超过 5%。
- `hio_fs` / `hio_fsblock` 全量测试与 Direct I/O 用例通过；`fs/writev_batch` 的 Direct 行不退化。

标签: bench, fs, fsblock, offload

## 结论（2026-11-30）

- 根因：基准目录位于 btrfs 子卷，`pwritev2(RWF_NOWAIT)` 探测 20000/20000 返回 `EAGAIN`，原有内联快路径永不命中，每笔 16 KiB 写都被 `io_uring` punt 到 io-wq，形成「唤醒 worker → syscall → 完成回执」双跳。`TMPDIR=/tmp` 时 hio 8.6 µs、std 8.0 µs，证明差距全部来自该双跳。
- 改动：连续 3 次 `RWF_NOWAIT` 被拒后，该句柄改在提交线程执行阻塞 `pwrite` / `pwritev`（与 `std::fs` 相同）；这类写连续 4 次超过 2 ms 则退回 ring，让内核 worker 吸收设备或网络文件系统的等待。Direct I/O 始终走 ring，部分写、`O_APPEND`、`IOV_CAP` 语义不变。
- A/B（同机交替，`--sec 0.05`，中位数）：43.5 µs → 10.5 µs，std 倍率 4.4~5.6x → 1.03x，达标。
- 可用 `DriverCfg::with_inline_probe(false)` 关闭内联探测，回到全异步路径。
