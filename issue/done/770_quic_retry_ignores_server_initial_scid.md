# 770 QUIC 客户端在 Retry 后未从服务端已认证 Initial 包更新 peer_cid 导致握手失败
优先级: P1
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/conn/recv.rs:96-108`（`Conn::on_datagram`）
  - `transport/quic/src/conn/recv.rs:226-261`（`Conn::on_retry`）
  - `transport/quic/src/conn/handshake.rs:71-84`（`Conn::finish_handshake`）
- 证据：
  - `Conn::on_retry`（`transport/quic/src/conn/recv.rs:230,235-236,248`）在校验 Retry 完整性标签后拒绝 `scid == self.orig_dcid`，将 `self.retry_scid = Some(scid.to_vec())`、`self.peer_cid = scid.to_vec()`，并重置 `self.largest_recv = [None; SPACE_CNT]`。此后 `self.peer_cid != self.orig_dcid` 恒成立。
  - #640（`0f4cae8`）将客户端采纳服务端 SCID 的逻辑移至 `try_decrypt` 成功之后（`transport/quic/src/conn/recv.rs:101-106`），但保留了 `&& self.peer_cid == self.orig_dcid` 守卫：
    ```rust
    if self.side.is_client()
      && matches!(meta.kind, PacketKind::Initial | PacketKind::Handshake)
      && self.peer_cid == self.orig_dcid
    {
      self.peer_cid = meta.scid(packet).to_vec();
    }
    ```
  - 按 RFC 9000 §7.2 与 §7.3，无状态 Retry 响应者使用的 Retry SCID（`R`）与服务端随后建立连接时在 Initial 包及传输参数 `initial_source_connection_id` 中选用的连接 SCID（`S`）相互独立（且 `S` 可为空切片）：客户端在收到服务端首个合法 Initial 包后必须将 DCID 更新为 `S`，同时保留 `retry_scid = Some(R)` 以校验 `retry_source_connection_id`。
  - 当外部 QUIC 服务端在 Retry（`R`）之后于 Initial 包选用 `S != R` 时，`self.peer_cid == self.orig_dcid` 为假，`self.peer_cid` 始终停留在 `R`；最终 `Conn::finish_handshake`（`transport/quic/src/conn/handshake.rs:71-73`）因 `peer.initial_scid.as_deref() != Some(self.peer_cid.as_slice())`（`Some(S) != Some(R)`）返回 `Error::TransportParam("initial_source_connection_id mismatch")` 断开连接。
- 影响：
  - `hio_quic` 与 `hio_h3` 客户端无法与任何“Retry SCID 不同于服务端连接 SCID”的标准 QUIC 服务端（含无状态 Retry 分流器及空 SCID 服务端）完成握手。

## 目标
- 客户端在初始握手及 Retry 之后的首次已认证服务端 `Initial`/`Handshake` 包到达时，将 `self.peer_cid` 更新为该包的 `SCID`（允许 0 字节），并在后续长头包中保持不变。

## 改法
- 将 `transport/quic/src/conn/recv.rs:101-106` 的守卫由 `&& self.peer_cid == self.orig_dcid` 改为 `&& self.largest_recv[SPACE_INITIAL].is_none() && self.largest_recv[SPACE_HANDSHAKE].is_none()`（位于 `try_decrypt` 成功之后、`self.on_packet(now, space, pn)` 之前）：
  ```rust
  if self.side.is_client()
    && matches!(meta.kind, PacketKind::Initial | PacketKind::Handshake)
    && self.largest_recv[SPACE_INITIAL].is_none()
    && self.largest_recv[SPACE_HANDSHAKE].is_none()
  {
    self.peer_cid = meta.scid(packet).to_vec();
  }
  ```
- 保持 `Conn::on_retry`（`transport/quic/src/conn/recv.rs:248`）将 `self.largest_recv` 重置为 `[None; SPACE_CNT]` 不变：未认证包因未通过 `try_decrypt` 无法进入该分支；Retry 后收到的首个已认证服务端长头包会更新 `self.peer_cid` 并立即由 `on_packet` 写入 `largest_recv`，同 datagram 内合并的后续长头包及后续轮次不再覆盖 `self.peer_cid`，同时 `self.retry_scid` 仍保留 Retry SCID 用于传输参数校验。
- 同步修正 `transport/quic/src/conn/recv.rs:96-100` 的英文注释以匹配 RFC 9000 §7.2/§7.3 语义。

## 验收
- 在 `transport/quic/tests/unit/recv.rs` 新增回归测试：客户端先收到有效 Retry（`retry_scid = R`），随后收到由服务端（`server_cid = S != R`，以及 `S = []`）签发并用 `R` 派生 Initial 密钥保护的首个服务端 Initial 并完成握手，断言客户端 `peer_cid == S`、`retry_scid == Some(R)` 且后续发往服务端的数据包 DCID 为 `S`，握手成功建立。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`
  - `./test.sh -p hio_h3`

标签: hio_quic, rfc9000, retry, handshake

## 结论
- 在 `transport/quic/src/conn/recv.rs` 将客户端更新 `peer_cid` 的守卫由 `self.peer_cid == self.orig_dcid` 改为 `self.largest_recv[SPACE_INITIAL].is_none() && self.largest_recv[SPACE_HANDSHAKE].is_none()`，并更新 RFC 9000 §7.2/§7.3 英文注释。
- 在 `transport/quic/tests/unit/recv.rs` 新增 Retry 后独立服务端 SCID（含 `S != R` 与 `S = []`）全握手回归测试。
- 验证：`cargo +nightly fmt --all -- --check`、`cargo +nightly clippy --workspace ...` 与 `./test.sh`（含 `hio_quic`、`hio_h3` 共 229 passed）全部通过。
