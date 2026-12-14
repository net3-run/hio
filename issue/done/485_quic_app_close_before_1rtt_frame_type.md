# 485 QUIC 在尚未建立 1-RTT 密钥时发送应用级 CONNECTION_CLOSE (0x1d) 违反 RFC 9000 §10.2.3

优先级: P2
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/conn/close.rs:21-31`（`CloseInfo::frame`）
  - `transport/quic/src/conn/close.rs:51-67`（`Conn::enter_close`）
  - `transport/quic/src/conn/close.rs:191-197`（`Conn::queue_close_reply`）
  - `transport/quic/src/conn/send.rs:75-82`（`Conn::choose_space`）
  - `transport/quic/src/frame.rs:377-383`（`Frame::allowed_in_handshake`）
- 证据：
  - 当连接尚处于握手期（`self.key_li[SPACE_DATA]` 为 `None`）且端点排空超时触发 `entry.conn.close_app(code::NO_ERROR, b"drain", now)`（`transport/quic/src/endpoint.rs:762`）或上层调用 `QuicConn::close` 时，`Conn::enter_close(true, ...)` 会构造 `CloseInfo { app: true, ... }` 并通过 `CloseInfo::frame`（`close.rs:24-29`）将 `Frame::ConnectionClose { app: true, .. }`（类型 `0x1d`）推入 `ctrl_li`。
  - `Conn::choose_space`（`send.rs:76-82`）在 `key_li[SPACE_DATA]` 为空时会回退到 `SPACE_HANDSHAKE` 或 `SPACE_INITIAL`，导致线格式写出携带 `0x1d` (`CONNECTION_CLOSE_APP`) 的 Initial 或 Handshake 数据包。
  - RFC 9000 §10.2.3 与 §12.4 Table 3 严禁在 Initial/Handshake 空间发送 `0x1d`，要求在 1-RTT 密钥不可用时改发传输级 `0x1c` 帧并携带 `APPLICATION_ERROR`（`0x0c`）；本仓库自己的接收端校验 `Frame::allowed_in_handshake`（`frame.rs:380`）也会将握手空间收到的 `0x1d` 判定为 `PROTOCOL_VIOLATION`。
- 影响：握手期发生应用级关闭或端点 drain 超时时向对端发送不合法的 `0x1d` 帧，不符合 RFC 9000 线格式规范。

## 目标
- 当不存在 1-RTT (`SPACE_DATA`) 密钥时，应用级关闭对外编码为 RFC 9000 §10.2.3 规定的传输级 `CONNECTION_CLOSE (0x1c)` + `APPLICATION_ERROR (0x0c)`，本地 `close_reason()` 仍保留原始应用关闭原因。

## 改法
- 在 `transport/quic/src/error.rs` 的 `code` 模块补充 `pub const APPLICATION_ERROR: u64 = 0x0c;`。
- 在 `transport/quic/src/conn/close.rs` 为 `CloseInfo::frame(&self, has_1rtt: bool) -> Frame` 传入 `self.key_li[SPACE_DATA].is_some()`：当 `self.app && !has_1rtt` 时输出 `Frame::ConnectionClose { app: false, code: code::APPLICATION_ERROR, frame_type: Some(0), reason: self.reason.clone() }`；其余情况保持原样。同步更新 `enter_close` 与 `queue_close_reply` 调用点。

## 验收
- 在 `transport/quic/tests/unit/send.rs`（或 `transport/quic/tests/transport.rs`）新增测试：在仅具备 `SPACE_INITIAL`/`SPACE_HANDSHAKE` 密钥、尚无 `SPACE_DATA` 密钥的连接上调用 `close_app(0x100, b"stop", now)` 后 `poll_transmit`，解码发出的 Initial/Handshake 帧，断言帧为 `Frame::ConnectionClose { app: false, code: code::APPLICATION_ERROR, .. }` 而非 `app: true`；同时确认本地 `close_cause()` 仍返回 `(true, 0x100, "stop")`。
- 执行：
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`

标签: hio_quic, rfc9000, connection-close, wire-format

## 甄别结论

核对成立：`CloseInfo::frame` 恒用 `app` 决定 0x1d，`choose_space` 可在无 1-RTT 密钥时回落到 Initial/Handshake。

## 完成情况

已修复。

- `transport/quic/src/error.rs`：新增 `code::APPLICATION_ERROR = 0x0c`。
- `transport/quic/src/conn/close.rs`
  - `CloseInfo::frame(&self, has_1rtt: bool)`：当 `app && !has_1rtt` 时输出传输级 `ConnectionClose { app: false, code: APPLICATION_ERROR, frame_type: Some(0), reason }`；否则保持原语义。
  - `enter_close` 与 `queue_close_reply` 依据 `key_li[SPACE_DATA].is_some()` 传入 `has_1rtt`。本地 `close_cause()` 仍保存原始应用错误码与原因。
- 测试 `transport/quic/tests/unit/send.rs`
  - `application_close_without_1rtt_keys_uses_a_transport_close`：解密实际发出的 Initial 数据包，断言为 `app: false, code: APPLICATION_ERROR`，且本地 `close_cause()` 为 `(true, 0x100, "stop")`。
  - `application_close_with_1rtt_keys_stays_an_application_close`：存在 1-RTT 密钥时仍为 `app: true, code: 0x100`。

验收：`cargo test -p hio_quic --all-features` 全部通过；clippy 无告警。
