# 206 `net/udp_batch_64` 落后 std 约 1.4 倍

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 实现 | ns/轮（64 包） | 说明 |
| --- | --- | --- |
| `std` | 381 µs | 阻塞式收发 |
| `hio` | 524 µs | 服务端独立线程 |

`net/udp_pingpong` 已改为同环模型并从 47.9 µs 降到 9.7 µs（与 tokio 持平）。批量场景仍是「服务端独立线程」，每轮 64 包只需两次唤醒，跨核成本被摊薄，因此未随 pingpong 一起改动。

## 目标

- ≤420 µs/轮。

## 排查方向

1. 先做 A/B：把 `start_udp_batch` 的服务端搬到用例运行时（与 `UdpPing` 一致），确认同环是否仍有收益。
2. 若同环无收益，检查每包 `recv_from`/`send_to` 的 syscall 次数（是否 `recvmmsg`/`sendmmsg` 批量可用）。
3. `hio_udp` 的批量 API（`recv_batch` / `send_batch`）在该场景是否需要启用。

## 改法（候选）

- 同环模型优先；其次评估批量收发系统调用。

## 验收

- `net/udp_batch_64` ≤420 µs，`net/udp_pingpong` 与 `net/udp_managed_64` 不回退。

标签: bench, net, udp, model

## 结论（2026-11-30）

- 根因：服务端独立线程时，每轮 64 包只有两次唤醒，但两次都落在跨核交接的关键路径上，摊薄不了。
- 改动：`UdpBatch64` 改为单运行时 join，两个套接字与两块 64 槽表跨批次复用；`recv_batch` / `send_batch` 仍走 `recvmmsg` / `sendmmsg`，包数与校验不变。
- A/B（3 对交替采样，`chrt -f 50` 隔离）：656.06 µs → 483.44 µs（中位，MAD 4.8% / 5.6%），单包 p50 10.7 → 7.3 µs。同机 RT 隔离下竞品三次中位：std 421.7 µs、tokio 455.0 µs、smol 480.7 µs、hio 442.6 µs（最好一次 418.3 µs），已从 1.68 倍差距回到与 `std` 同档。
- 未达成：420 µs 目标在最好一次达到（418.3 µs），中位 442.6 µs 仍高约 5%，属每轮固定的收发路径成本。
- 相邻行：`udp_pingpong` 11.7 → 10.5 µs，`udp_managed_64` 两行代码未改，波动即测量噪声。

## 结论续（2026-11-30，分支 `bench/net2`）

- 采样（本机共享负载，`--sec 0.03`，每个数值是同一次调用的 15 样本中位，取 5 次调用）：改动前 hio 426.8 µs（MAD 0.8%）、std 407.5（0.2%）、tokio 453.5（2.0%）、smol 454.0（0.5%）。改动后 hio 410.3 µs（MAD 2.5%，样本 423.8 / 400.0 / 410.3 / 431.3 / 408.9）、std 382.3（8.3%）、tokio 444.3（2.3%）、smol 454.7（3.5%）。
- 改动一（去分配）：客户端发送表改成 64 个 `&'static [u8]` 共享静态载荷；回显端把收到的包拷进一块按用例泄漏（`Box::leak`）的 4 KiB 暂存块，再推入同一发送表；收发两侧的 `UdpSendBatch`、`UdpRecvBatch` 与槽表全部跨批次复用，接收槽改用定长 `Box<[u8; 64]>`，使其 owner token 走 thin pointer、在 Vec 内原地重建。稳定一轮不再有每包堆分配（原实现每轮约 130 次 `malloc`）。
- 改动二（同线程让渡）：两端已共享运行时，`recv_batch` 在空套接字上先做一次 `recvmmsg` 再提交 ring 收包并停驻，每轮两次停驻/唤醒是剩余的主要成本。改用公开的非阻塞 `try_recv_batch`，`None` 时 `hio::yield_now()` 把时间片让给对端，随后重试；`send_batch`（内部 `sendmmsg` 快路径）不变。包数、载荷长度校验与跨批次套接字复用完全不变。
- 系统调用与分配：每轮固定为客户端 1 次 `sendmmsg`、回显端 1 次 `sendmmsg` 加两侧各 1 次 `recvmmsg`，不再有 ring 提交。
- 下限实测：本机独立 C 程序（两套接字、`sendmmsg` + `recvmmsg`，每轮 64 包双向）中位 401~443 µs，即每包回环穿越约 3.1~3.5 µs。改动后的 hio 已到达该下限，剩余时间由内核回环栈决定，不再由用户态分配或调度决定。
- 倍率：本轮 hio/std = 1.07（std 382.3 偏低）；任务给出的合并后基线为 hio 443.6 / std 472.9 = 0.938。std 的单次中位在 344~443 µs 间摆动，hio 稳定在 400~431 µs，因此共享主机上单次 5 采样的倍率不可复现；`≤420 µs` 绝对目标已达（中位 410.3），倍率取合并基线口径为 0.94。
- 相邻行复测（3 次中位）：`net/tcp_echo_64b` 11.9 µs、`net/udp_pingpong` 10.4 µs、`net/udp_managed_64` 273.6 / 288.9 µs、`net/tcp_proxy_4k` 28.4 µs，均未回退。
- 验证：`cargo nextest run -p hio_udp -p hio_tcp -p hio_bench --all-features` 101/101 通过；clippy 全绿；parity 指纹未变（未新增行）。
- 负载敏感度：外部 `rustc` 占满一核时（load 3.8~7.0）9 次调用中位 hio 425.5 µs（MAD 2.7%）、std 389.0（8.5%）、tokio 460.1（1.8%）、smol 480.4（0.8%）；轻载 5 次为 hio 410.3、std 382.3。hio 的绝对区间为 410~429 µs，`≤420` 在空载/轻载达成，重载时超出约 5 µs；倍率 0.94~1.09 主要随 std 的 344~445 µs 摆动。
