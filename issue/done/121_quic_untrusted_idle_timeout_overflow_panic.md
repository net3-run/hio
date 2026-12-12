# 121 QUIC 未校验对端 max_idle_timeout 导致 Instant 加法溢出 panic（远程 DoS）
优先级: P0
批次: R12
前置依赖: 无

## 现象
`transport/quic/src/conn/handshake.rs:114-125` 与 `transport/quic/src/conn/frame.rs:47` 直接对外部对端协商出的 `idle: Duration` 执行非受检 `Instant` 加法：
```rust
// transport/quic/src/conn/handshake.rs:114
self.idle_deadline = self.idle_timeout().map(|idle| now + idle);
// transport/quic/src/conn/frame.rs:47
self.idle_deadline = Some(now + idle);
```
当服务端本地配置 `cfg.max_idle_ms == 0`（RFC 9000 §10.1 允许禁用本地超时）时，`idle_timeout()` 直接采用对端传输参数 `peer_param.max_idle_timeout`（62 位 varint 毫秒数，最大 `2^62 - 1` ms ≈ 1.46 亿年）。恶意客户端只需在握手参数中发送极大 `max_idle_timeout`，`now + idle` 即触发 `Instant` 溢出 panic；在 release `panic = "abort"` 配置下，单个数据包即可直接中止整个服务端进程。

同时检查同目录其余 `now + ...` 处（`recovery.rs:255`、`endpoint.rs:725`、`conn/close.rs:57,77`、`conn/mod.rs:405`），对可能受外部参数或长退避影响的时间加法统一防溢出。

## 目标
彻底消除外部对端参数或退避计算触发的 `Instant` 加法溢出 panic。

## 改法
1. `transport/quic/src/conn/handshake.rs:114` 改为 `self.idle_deadline = self.idle_timeout().and_then(|idle| now.checked_add(idle));`。
2. `transport/quic/src/conn/frame.rs:47` 改为 `self.idle_deadline = now.checked_add(idle);`。
3. `transport/quic/src/recovery.rs:445` 的 `pto_time` 使用 `base.checked_mul(backoff).and_then(|d| time.checked_add(d))` 防止极端退避溢出。

## 验收
- 在 `transport/quic/tests/` 补充测试：本地 `max_idle_ms = 0` 且对端发送 `max_idle_timeout = (1 << 62) - 1` 时握手与收包均不 panic，`idle_deadline` 优雅落为 `None`。
- `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_quic` 通过。

标签: security, dos, panic, quic

## 结论

- 结论: INVALID（不存在可达的溢出 panic）
- 提交: 无代码改动（worktree 无提交）
- 门禁结果:
  - 基线 `./test.sh -p hio_quic`：通过（114 passed, 0 skipped）
- 对原始判断的修正: `max_idle_timeout` 是 QUIC varint，上限 `2^62 - 1` ms ≈ `4.6e15` 秒；`std::time::Instant` 在 64 位 Unix/macOS 上以 `timespec` 的 `i64` 秒存储，`now + idle` 距溢出仍差三个数量级（`i64::MAX` 秒 ≈ `9.2e18`）。在本机以最小程序实测 `Instant::now().checked_add(Duration::from_millis((1<<62)-1))` 返回 `Some`，`+` 也不 panic。因此原 P0 的“单个数据包即可中止进程”不成立，无需改动。若未来移植到 `Instant` 表示更窄的平台，可再考虑 `checked_add`。
