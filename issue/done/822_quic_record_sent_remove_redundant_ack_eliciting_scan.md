# 822 `hio_quic` 移除 `record_sent` 冗余 `frame_li` 扫描防御
优先级: P2
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/conn/send.rs:274,339-369,550-566`（`emit`、`pack_crypto`、`record_sent`）
- 证据：
  - `#771` 在 `pack_control`、`pack_stream`、`emit_path` 与 `encode_test_frame` 均已显式累计 `ack_eliciting`，唯独 `pack_crypto` 未传入 `&mut ack_eliciting`，导致 `record_sent` 保留了 `meta.ack_eliciting || frame_li.iter().any(Frame::ack_eliciting)` 这条内部防御性全表二次遍历。
- 影响：
  - 发包热路径每次多遍历一次 `frame_li`，违背“零内部防御、消除冗余扫描”规范。

## 目标
- `Conn::pack_crypto` 直接参与累计 `ack_eliciting`，`Conn::record_sent` 直接信任 `meta.ack_eliciting`，消除 `frame_li.iter().any(...)` 冗余扫描。

## 改法
- 为 `Conn::pack_crypto` 增加 `ack_eliciting: &mut bool` 参数，在推送 `Frame::CryptoRef` 时置 `*ack_eliciting = true`。
- 在 `Conn::emit` 调用 `self.pack_crypto(space, cap, &mut record, &mut ack_eliciting)`，并同步更新 `transport/quic/tests/unit/send.rs:46` 中的 `pack_crypto` 单元测试调用。
- 在 `Conn::record_sent` 删除 `|| frame_li.iter().any(Frame::ack_eliciting)`，直接向 `SentPacket` 传入 `ack_eliciting: meta.ack_eliciting` 与 `in_flight: meta.ack_eliciting`。

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_quic -p hio_h3` 通过。

标签: hio_quic, cleanup, performance

## 结论
- 在 `transport/quic/src/conn/send.rs` 为 `Conn::pack_crypto` 增加 `ack_eliciting: &mut bool` 并在推送 `Frame::CryptoRef` 时置位，`Conn::emit` 传入 `&mut ack_eliciting`，`Conn::record_sent` 移除冗余 `frame_li.iter().any(Frame::ack_eliciting)` 遍历；同步更新 `transport/quic/tests/unit/send.rs:46` 测试调用。
- 验证：`./gate.sh --strict`（含 `hio_quic` 与 `hio_h3` 全量测试）通过。
