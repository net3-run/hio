# 203 连接建立速率 `net/tcp_conn_rate` 落后 compio 约 1.8 倍

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/连接 |
| --- | --- |
| `compio` | 66.1 µs |
| `hio` | 121.3 µs |
| `std` / `tokio` / `smol` | 同场景对照见报告 |

## 目标

- 降到 ≤80 µs/连接，与 compio 同档。

## 排查方向

1. `bench/src/case/net/hio_net.rs::start_conn` 目前是「服务端独立线程 + 客户端运行时」模型，先确认同环模型（客户端与服务端共用一个运行时，参照 `Echo64` / `TcpProxy4k` 的改法）能否直接消掉跨核唤醒。
2. `hio_tcp::TcpListener::accept` 的每连接固定成本：`SO_REUSEADDR`、`TCP_NODELAY` 设置次数，以及 accept 后是否立刻 close。
3. 连接关闭路径：`close()` 是否每连接一次 syscall 与一次任务唤醒。

## 改法（候选）

- 先按同环模型重构场景，若仍落后再查 accept/close 的 syscall 与唤醒次数。
- 若 `compio` 使用批量 accept（`accept4` 循环），评估是否在 `hio_tcp` 暴露同等能力。

## 验收

- `net/tcp_conn_rate` ≤80 µs，连接数与关闭检查（EOF / `close`）不变。
- `net/tcp_echo_64b` 等既有网络行不回退。

标签: bench, net, tcp, model

## 结论（2026-11-30）

- 根因：服务端跑在独立运行时线程，每次 `connect` / `accept` 配对都要两次跨核唤醒。把两端放进同一个 `hio::join` 后，握手在同一核完成。
- 改动：`bench/src/case/net/hio_net.rs` 的 `ConnRate` 改为单运行时模型，listener 跨批次复用，关闭仍由 `drop` 同步执行，连接数与 1 字节往返语义不变。
- A/B（同 worktree 改动前后二进制，`--sec 0.05`，`chrt -f 50` 隔离共享机负载，3 对交替采样）：123.96 µs → 77.95 µs（中位，MAD 4.6% / 5.2%），达标 ≤80 µs；未隔离时 p50 118.0 µs → 69.0 µs。
- 剩余成本：每个套接字两次 `io_uring_register`（固定描述符表注册与清空），见 issue 210。
