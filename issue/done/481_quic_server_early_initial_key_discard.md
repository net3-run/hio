# 481 QUIC 服务端在发送 Handshake 包时过早销毁 Initial 密钥导致丢包后握手死锁

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/conn/recv.rs:265-281`（`Conn::maybe_discard_space`）
  - `transport/quic/src/conn/send.rs:287-290`（`Conn::emit`）
  - `transport/quic/src/conn/frame.rs:22-42`（`Conn::on_packet`）
- 证据：
  - `Conn::maybe_discard_space`（`transport/quic/src/conn/recv.rs:268-272`）对客户端与服务端使用了同一条件：`if self.crypto_sent[SPACE_HANDSHAKE] > 0 { self.discard_space(SPACE_INITIAL); }`。
  - 在服务端收到客户端首个 Initial (ClientHello) 后，`drive_tls` 生成 Initial (ServerHello) 与 Handshake 加密飞行；随后的同一次 `poll_transmit` 在 `BURST` 循环中先后调用 `emit(SPACE_INITIAL)` 与 `emit(SPACE_HANDSHAKE)`，并在 `transport/quic/src/conn/send.rs:287-290` 立即调用 `self.maybe_discard_space()`。
  - 此时 `crypto_sent[SPACE_HANDSHAKE] > 0` 已成立，服务端在尚未收到客户端任何 Handshake 包之前便执行 `discard_space(SPACE_INITIAL)`，将 `key_li[SPACE_INITIAL]`、`recovery.space[SPACE_INITIAL]`（含刚发出的 ServerHello 发包记录）与 `crypto_send[SPACE_INITIAL]` 全部清空。
  - 若服务端发出的 Initial (ServerHello) 数据报在网络中丢失，客户端无法解出 Handshake 密钥；服务端既无法通过 PTO 重传 ServerHello（`SPACE_INITIAL` 已丢弃），也无法解密客户端重传的 Initial 包（`transport/quic/src/conn/recv.rs:86` 因 `key_li[0]` 为 `None` 直接丢弃），握手必然死锁直至 `handshake_deadline` 超时断开。
  - RFC 9001 §4.9.1 明确要求：客户端在首次发送 Handshake 包时丢弃 Initial 密钥，而**服务端必须在首次成功处理客户端 Handshake 包时才丢弃 Initial 密钥**。
- 影响：单次服务端 Initial 报文丢失即导致 QUIC/H3 握手不可恢复地挂死至超时。

## 目标
- 服务端仅在成功解密并处理至少一个客户端 Handshake 包后才丢弃 `SPACE_INITIAL` 密钥与重传状态；在此之前 Initial 丢失可通过 PTO 正常重传并响应客户端 Initial 重传。

## 改法
- 在 `transport/quic/src/conn/recv.rs:265-272` 的 `Conn::maybe_discard_space` 中区分客户端与服务端条件：
  ```rust
  let initial_done = if self.side.is_client() {
    self.crypto_sent[SPACE_HANDSHAKE] > 0
  } else {
    self.largest_recv[SPACE_HANDSHAKE].is_some()
  };
  if initial_done {
    self.discard_space(SPACE_INITIAL);
  }
  ```
- 在 `transport/quic/src/conn/recv.rs:106`（或 `Conn::on_packet` 之后）当 `space == SPACE_HANDSHAKE && self.side.is_server()` 时调用 `self.maybe_discard_space()`，保证服务端首次成功解密客户端 Handshake 包时立即按 RFC 9001 §4.9.1 释放 Initial 空间。

## 验收
- 在 `transport/quic/tests/unit/recv.rs` 或 `transport/quic/tests/transport.rs` 增加回归测试：服务端处理客户端 Initial 并 `poll_transmit` 发出 Initial + Handshake 后，验证服务端 `key_li[SPACE_INITIAL]` 仍存在且 `recovery.space[SPACE_INITIAL]` 保留已发 ServerHello；丢弃该服务端 Initial 数据报并推进 PTO 时钟或重投客户端 Initial，断言服务端能够重传 ServerHello 并最终完成握手，随后在收到客户端 Handshake 包后立即丢弃 `key_li[SPACE_INITIAL]`。
- 执行：
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`

标签: hio_quic, rfc9001, handshake, recovery

## 甄别结论

核对成立：`maybe_discard_space` 对两端都用 `crypto_sent[SPACE_HANDSHAKE] > 0`，且注释也写错；服务端应在成功处理客户端 Handshake 后才丢弃 Initial（`largest_recv[SPACE_HANDSHAKE].is_some()`）。

## 完成情况

已修复。

- `transport/quic/src/conn/recv.rs`
  - `Conn::maybe_discard_space` 区分两端：客户端在 `crypto_sent[SPACE_HANDSHAKE] > 0` 时丢弃 Initial；服务端改为 `largest_recv[SPACE_HANDSHAKE].is_some()`，即成功解密并处理至少一个客户端 Handshake 包后才丢弃。
  - 修正过时注释为 RFC 9001 §4.9.1 的语义（服务端提前丢弃会使丢失的 ServerHello 无法重传）。
  - `on_datagram` 在服务端成功处理 Handshake 空间的明文后调用 `maybe_discard_space()`，收到首个客户端 Handshake 包即释放 Initial 空间。
- 测试 `transport/quic/tests/unit/recv.rs`
  - `server_keeps_initial_keys_until_a_client_handshake_packet`：服务端经 `poll_transmit` 发出 Initial 飞行后，仅设置 `crypto_sent[SPACE_HANDSHAKE]` 不会丢弃 Initial，且 `recovery.space[SPACE_INITIAL].sent` 仍保留 ServerHello；处理 Handshake 包后才清空密钥与重传状态。
  - `client_discards_initial_keys_after_its_handshake_flight`：保持客户端行为。

验收：`cargo test -p hio_quic --all-features` 全部通过；clippy（含 `-D warnings -W clippy::absolute_paths`）无告警。
