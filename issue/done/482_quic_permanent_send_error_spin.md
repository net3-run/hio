# 482 QUIC Endpoint::on_send_failure 放过非 MessageTooLong 的永久发送错误导致 500µs 空转与全端点队头阻塞

优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/endpoint.rs:1011-1013`（`Endpoint::run` 发送循环）
  - `transport/quic/src/endpoint.rs:1117-1170`（`Endpoint::flush`）
  - `transport/quic/src/endpoint.rs:1180-1206`（`Endpoint::on_send_failure`）
  - `transport/quic/src/endpoint.rs:857-869`（`Inner::wait_hint`）
- 证据：
  - `hio_udp::UdpSock::try_send_gso_vec` 与 `try_send_slice_batch` 在内核返回 `EAGAIN`/`EWOULDBLOCK` 时返回 `None`，只有在内核或地址转换返回真实错误时才返回 `Some(Err(err))`（由 `flush` 在第 1145、1152 行传给 `on_send_failure`）。
  - `Endpoint::on_send_failure`（`transport/quic/src/endpoint.rs:1188-1190`）仅处理 `is_message_too_long(&err)`，对其余所有错误直接 `return Ok(())`，且**不清理 `pending` 中发往该 `addr` 的队头报文**。
  - 当发送队列队头触发永久错误（如 `NetworkUnreachable`、`HostUnreachable`、`ConnectionRefused`、`PermissionDenied`、`AddressNotAvailable`、`InvalidInput` 或 `UdpError::Net`）时：
    1. `pending` 保持非空，`wait_hint`（第 859 行）将等待上限钳位到 `SEND_RETRY`（500 µs）。
    2. 500 µs 后 `flush` 再次尝试发送同一个 `pending[0]`，再次返回相同错误并再次被忽略。
    3. 该不可达对端永久阻塞在 `pending[0]`，导致同一 `Endpoint` 上所有其他健康连接的出站数据报全部饿死，事件循环以 2000 Hz 持续空转。
- 影响：单个不可达对端即可引发整个 QUIC/H3 端点的队头阻塞死锁与 CPU 忙等空转（DoS）。

## 目标
- `Endpoint::on_send_failure` 仅对瞬时发送错误（`WouldBlock` / `Interrupted`）保留 `pending` 重试；对其余非 `MessageTooLong` 的永久发送错误立即丢弃发往该 `addr` 的待发队列并排空对应连接，确保事件循环不空转且不阻塞其他健康对端。

## 改法
- 在 `transport/quic/src/endpoint.rs:1180-1213` 增加 `is_transient_send_err(err: &UdpError) -> bool`（匹配 `UdpError::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)`），并在 `on_send_failure` 中分三条分支处理：
  1. `is_transient_send_err(&err)`：直接 `return Ok(())` 保留队列按 `SEND_RETRY` 重试；
  2. `is_message_too_long(&err)`：保持现有 `pending` 清理 + `shrink_peer` 逻辑；
  3. 其他永久错误：复用同一 `pending.retain_mut` 逻辑回收发往 `addr` 的全部待发缓冲，并在 `inner.conn` 中将 `peer_addr() == addr` 的在途连接调用 `enter_drain(false, code::INTERNAL_ERROR, err.to_string(), now)` 排空，同时唤醒其 `entry.notify` 与 `schedule`，返回 `Ok(())`（不因单个坏对端摧毁共享服务端端点）。
- 抽出共享辅助方法清理 `pending` 中匹配 `addr` 的报文并回收到 `inner.pool`，避免在 `MessageTooLong` 与其他永久错误分支重复书写。

## 验收
- 在 `transport/quic/tests/unit/endpoint.rs`（或 `transport/quic/tests/transport.rs`）增加测试：向 `pending` 写入发往错误地址与健康地址的报文，模拟 `NetworkUnreachable` / `PermissionDenied` 等非 `MessageTooLong` 永久错误触发 `on_send_failure`，验证不可达地址的队列被立即清除且连接进入排空、健康地址报文不受阻塞；而 `Interrupted` 错误仍保留队列以供重试。
- 执行：
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`

标签: hio_quic, endpoint, udp, error-handling, dos

## 甄别结论

核对成立：`on_send_failure` 对非 `MessageTooLong` 一律 `Ok(())`，`pending` 队头永久错误会 500µs 空转。

## 完成情况

已修复。

- `transport/quic/src/endpoint.rs`
  - 新增 `is_transient_send_err`：仅 `WouldBlock` / `Interrupted` 视为瞬时错误。
  - 抽出 `drop_pending`，统一回收发往失败地址的待发缓冲到 `inner.pool`。
  - `Endpoint::on_send_failure` 分三条分支：瞬时错误保留队列按 `SEND_RETRY` 重试；`MessageTooLong` 保持原有清理 + `shrink_peer` 行为；其余永久错误丢弃该 `addr` 的待发队列，并调用新增的 `Inner::drain_peer` 将 `peer_addr() == addr` 的在途连接 `enter_drain(false, code::INTERNAL_ERROR, ...)`，同时 bump `entry.notify` 并 `schedule`，不再空转、不影响其他健康对端。
- 测试 `transport/quic/tests/unit/endpoint.rs`
  - `transient_and_permanent_send_errors_are_distinguished`
  - `permanent_send_error_drops_only_the_failing_pending_queue`
  - `permanent_send_error_drains_only_the_failing_peer`

验收：`cargo test -p hio_quic --all-features` 全部通过；clippy 无告警。
