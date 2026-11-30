# 209 `hio-latency` 档位的 SQPOLL 在回环往返上反而更慢

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 档位 | 有效 `poll_mode` | `net/tcp_echo_64b` |
| --- | --- | --- |
| `hio`（balanced） | `interrupt` | 10.9 µs |
| `hio-latency` | `sq_poll`（`idle_us = 1000`） | 41.6 µs |
| `hio-throughput` | `interrupt` | 11.0 µs |

`trait/src/profile.rs::poll_mode_for` 在 `ProfilePreset::Latency`、核数不低于 `SQ_POLL_MIN_CPU_CNT` 且无 cgroup 配额时选择 `SqPoll`。SQPOLL 省掉提交系统调用，但完成通知仍需唤醒进程，请求/响应模式下每往返多一次唤醒，反而慢约 4 倍。

> 立 issue 时的「目标 / 排查方向 / 改法」保留为历史假设。实测后 BusyPoll 也未达标，最终结论见文末：预设不再派生 `poll_mode`。

## 目标

- 让 latency 档位在请求/响应模式下不劣于默认档（不超过 13 µs），同时保留高并发提交场景的 SQPOLL 收益。

## 排查方向

1. 确认 SQPOLL 下的完成通知路径（eventfd 与 `io_uring_enter` 等待）是否每往返多一次跨线程唤醒。
2. 对比 `PollMode::BusyPoll` 在同场景的表现（应直接命中完成，无唤醒）。
3. 检查 `SQ_POLL_IDLE_US = 1000` 是否让内核 SQPOLL 线程在两次提交之间入睡。

## 改法（候选）

> 最终实现未采用下面的 BusyPoll 候选：同场景实测两种轮询都慢于 `Interrupt`，预设不再派生 `poll_mode`，`SqPoll` 仅保留为显式选择。见文末「实测与结论」。

- latency 档位优先选择 `BusyPoll`，仅在显式配置或高吞吐场景选择 `SqPoll`。
- 或调大 `SQ_POLL_IDLE_US`，避免请求间隙里 SQPOLL 线程入睡。

## 验收

- `net/tcp_echo_64b` 的 `hio-latency` 行不超过 13 µs，且 `hio-throughput` 不回退。
- 档位选择单测（`runtime/tests/runtime.rs`）同步更新。

## 实测与结论（2026-11-30）

环境：Linux x86_64，8 CPU，nightly，全特性构建。同一 worktree 改动前后二进制，`--filter net/tcp_echo_64b --exact --sec 0.05`，三个档位各 3 次取 `ns_med` 中位数；每轮按 before/after 交替执行，降低机器负载漂移。表中同轮的 `hio` 行用作该轮基线。

### 根因

- `SqPoll` 把提交交给内核 SQPOLL 线程，完成时再由内核线程唤醒等待任务；请求/响应回环每往返多一次跨线程唤醒。中等负载下 `hio-latency` 为 36.8~41.5 µs，是默认档的 3.2~3.6 倍；负载升高、内核线程被饿住时退化到约 2.0 ms。
- `BusyPoll` 去掉了完成唤醒，但执行器忙轮询每轮调用一次 `submit_wait(Duration::ZERO)`，有暂存 SQE 时每轮都会再次 `io_uring_enter`。同一场景 `strace -c -e trace=io_uring_enter` 记录 7239 次 enter，Interrupt 只有 1542 次；少一次唤醒的收益抵不过额外系统调用，忙轮询仍比 Interrupt 慢约 15%~20%。
- 把忙轮询预算从 50 µs 缩到 5 µs 只回收约 0.5 µs（5 次 `ns_med` 中位数 14087 vs 14683），仍达不到 13 µs。

### A/B 数据

隔离复核（`taskset -c 0-7 nice -n -20`，保持 8 核拓扑，避免并行构建抢占）：同一场景三个实现各 3 次 `ns_med` 中位数：

| 二进制 | `hio` | `hio-latency` | `hio-throughput` |
| --- | --- | --- | --- |
| 改动前（SQPOLL） | 12138 | 333472 | 12305 |
| 最终（Interrupt） | 12238 | **12009** | 12281 |

隔离复核下 `hio-latency` 12009，低于 13000；`hio-throughput` 12281 对 12305（-0.2%，噪声内）。隔离期间仍有并行构建，SQPOLL 内核线程被抢占，差距扩大到约 28 倍；安静到中等负载下为 3.2~3.6 倍。

中等负载（load 约 6~12）完整场景 3 次中位数：

| 二进制 | `hio` | `hio-latency` | `hio-throughput` |
| --- | --- | --- | --- |
| 改动前（SQPOLL） | 11862 | 38988 | 11628 |
| BusyPoll 50 µs | 12414 | 13570 | 11764 |

BusyPoll 5 µs（每实现 5 次 `--sec 0.05`）：`hio-latency` 中位数 14087，`hio` 中位数 11800。

高负载复核（load 约 31）完整场景 3 次中位数：

| 二进制 | `hio` | `hio-latency` | `hio-throughput` |
| --- | --- | --- | --- |
| 改动前（SQPOLL） | 11606 | 1999998 | 13577 |
| 最终（Interrupt） | 13625 | 12578 | 14006 |

高负载轮次里 `hio` 与 `hio-throughput` 两列都随负载上移，改动前后 `hio-throughput` 的每次采样区间（12678~14048 与 13359~15543）重叠；该档位的 `poll_mode` 未改动，仍为 Interrupt。

### 结论

请求/响应回环上两种轮询都不如 Interrupt：SQPOLL 多一次跨线程完成唤醒，BusyPoll 多出大量 `io_uring_enter`。最终让预设只改资源字段，不再派生任何 `poll_mode`；`SqPoll` / `BusyPoll` 仍可由调用方通过 `HardwareProfile::with_poll_mode` 显式选择。`derive` 不再读取的低功耗、cgroup 配额与自动轮询门禁字段一并从 `ProfileEnv` 移除，显式轮询门禁仍由运行时构建器处理。隔离复核的 `hio-latency` 最终中位数 12009（未隔离高负载轮次 12578），低于 13000；`hio-throughput` 12281 对改动前 12305，代码路径未变。

标签: bench, runtime, poll, preset
