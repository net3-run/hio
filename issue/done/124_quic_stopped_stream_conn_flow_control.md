# P1: QUIC 已发送 `STOP_SENDING` 的流在 `handle_stream` 中漏计 `recv_used` 导致连接级流控绕过与窗口漂移

- **级别**: P1（协议流控绕过 / 连接级流控账本永久失真）
- **批次**: R12（`transport/quic`）
- **HEAD 核对**: `38c84f4`，问题仍存在（原始行号已漂移，以下为核对后的位置）
- **位置**:
  - `transport/quic/src/conn/frame.rs:394-417`（`recv.stop_sent` 分支，`new` 仅用于第 432 行 `credit_read`，未累加 `recv_used`）
  - 对照 `transport/quic/src/conn/frame.rs:419-427`（普通分支）、`:484-489`（`handle_reset`）
  - `transport/quic/src/conn/stream.rs:177-187`（`credit_read`：`recv_read += cnt`，按 `recv_read + recv_window` 推进 `recv_max_data`）

## 现象

`Conn::handle_stream` 在本地已发送 `STOP_SENDING`（`recv.stop_sent == true`）后走丢弃分支：

```rust
// transport/quic/src/conn/frame.rs:407-417
let new = end.saturating_sub(recv.recv_hi);
if new > 0 {
  self.recv_used += new;
  if self.recv_used > self.recv_max_data {
    return Err(Error::FlowControl);
  }
  recv.recv_hi = end;
}
```

修复前行内只有 `recv.recv_hi = recv.recv_hi.max(end)`，随后第 432 行 `self.credit_read(new)` 让
`self.recv_read += new` 并按需推进 `self.recv_max_data = self.recv_read + self.recv_window`，
但 `self.recv_used` 从不增加。连接级可用窗口为 `recv_max_data - recv_used`，因此每在停止流上
推进 `new` 字节，可用窗口就被永久放大 `new` 字节；对端反复在停止流与活跃流之间切换即可让活跃流
突破 `recv_window` 的上限（RFC 9000 §4.1 要求所有接收字节都计入连接级流控）。

## 目标

1. 停止流上被丢弃的新字节先计入并校验 `recv_used`，与普通分支、`handle_reset` 一致。
2. 超过 `recv_max_data` 时即使流已停止也返回 `Error::FlowControl`。
3. 既有信用返还语义不变：同一字节只经 `credit_read` 返还一次。

## 改法

已在 `transport/quic/src/conn/frame.rs:407-417` 落地：`new > 0` 时先 `self.recv_used += new`，
超过 `self.recv_max_data` 返回 `Error::FlowControl`，再更新 `recv.recv_hi = end`；随后原有
`credit_read(new)` 保持不变。无新增分支到热路径之外，无额外分配或原子操作。

## 验收

新增 `transport/quic/tests/unit/recv.rs`:

- `stopped_stream_late_bytes_still_charge_the_connection_window`：停止流后迟到字节使
  `recv_used == recv_read == 10`，证明账本不再漂移。
- `stopped_stream_late_bytes_respect_the_connection_limit`：`recv_used` 达上限时停止流上的
  新字节返回 `Error::FlowControl`。

命令：

```sh
export CARGO_TARGET_DIR=/Users/z/rs/io/hio/target
cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings
./test.sh -p hio_quic
```

标签: quic, flow-control, protocol

## 结论

- **判定**：VALID（停止流上的迟到字节未计入连接级流量账本，可使收发窗口漂移并绕过连接限额）。
- **已推送提交**：`60f59af`（cherry-pick 自 `b40841d`，保留 `-x` 溯源信息）。
- **门禁结果**：
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings`：通过。
  - `./test.sh -p hio_quic`：116 passed，0 skipped。
- **修订说明**：修复集中在接收路径停止流分支，让迟到字节仍扣减连接级 `recv_used` 并在达上限时返回 `Error::FlowControl`，热路径无新增分支/分配/原子操作；新增两条 `tests/unit/recv.rs` 回归。
