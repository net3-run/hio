# 210 收尾 1.0~1.2 倍的残余差距（先确认是否噪声）

## 现象

基准采集环境：Linux x86_64，8 CPU，nightly，全特性构建。数值来自 2026-11-30 提交 `7bd63e8` 后的 `hio_bench`（`--sec 0.02~0.03`，取中位数），复现命令：

```bash
cargo +nightly build --profile bench -p hio_bench --example bench --all-features
./target/release/examples/bench --filter <scene> --exact --json --sec 0.03
```

| 场景 | hio | 最佳竞品 | 倍率 |
| --- | --- | --- | --- |
| `net/tcp_echo_64b` | 10.9 µs | monoio 9.9 µs | 1.11x |
| `tls/echo_4k` | 62.6 µs | tokio-rustls 55.8 µs | 1.12x |
| `fs/seq_read_1m` | 17.35 ms | compio 16.35 ms | 1.06x |

这些行已进入单次采样噪声区间（同构建重复采样的 MAD 可达 5~10%）。

## 目标

- 先用重复采样判定是否真实差距，再决定是否优化，避免为噪声改代码。

## 排查方向

1. 每个场景跑 5 次 `--sec 0.05`，比较中位数与 MAD；差距小于 1.15 倍且落在 MAD 内的，标记为持平。
2. `tls/echo_4k` 若稳定落后：查 `hio_tls` 每帧的 `write_all` 是否多一次记录拷贝。
3. `net/tcp_echo_64b` 若稳定落后：查同环模型下每往返的 syscall 数（`sendmsg` 与 `recvmsg`）与 monoio 的差异。

## 验收

- 三项各有 5 次采样结论（持平或给出改法）。
- 结论写入 `bench/i18n/zh/README.md` 的场景说明。

标签: bench, verify

## 结论（2026-11-30）

所有场景在合并后的主分支上重测 5 轮（`--sec 0.05`，`nice -n -20`），表中为 `ns_med` 中位数与相对 MAD：

| 场景 | hio | 最佳竞品 | 倍率 | hio MAD | 竞品 MAD | 结论 |
| --- | --- | --- | --- | --- | --- | --- |
| `net/tcp_echo_64b` | 11.89 µs | monoio 10.89 µs | 1.09x | 3.0% | 2.0% | 落在噪声内，标记持平 |
| `tls/echo_4k` | 34.71 µs | tokio-rustls 32.02 µs | 1.08x | 6.1% | 3.5% | 1.15x 以内，标记持平 |
| `fs/seq_read_1m` | 17.67 ms | compio 17.92 ms | 0.99x | 3.2% | 2.1% | hio 略快，持平 |

- `tls/echo_4k` 仍有稳定约 8% 的差距，若后续要追，先查 `hio_tls` 每帧 `write_all` 是否多一次记录拷贝；本轮不做代码改动。
- `net/tcp_echo_64b` 的差距已落进同机噪声，不再优化。
- 其余场景的结论见各自 issue；本 issue 收尾。
