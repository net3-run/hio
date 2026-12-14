# 640 QUIC 客户端在包解密认证前采用对端 SCID 导致未认证包可劫持 peer_cid 触发握手拒绝服务
优先级: P0
批次: R12
前置依赖: 无

## 现象
- 位置：
  - `transport/quic/src/conn/recv.rs:65-107`（`Conn::on_datagram`）
  - `transport/quic/src/conn/recv.rs:232-246`（`Conn::on_retry`）
  - `transport/quic/src/conn/handshake.rs:71-77`（`Conn::finish_handshake`）
- 证据：
  - `Conn::on_datagram` 在 `transport/quic/src/conn/recv.rs:67-73`（包解密与认证校验之前）执行：
    ```rust
    if self.side.is_client()
      && matches!(meta.kind, PacketKind::Initial | PacketKind::Handshake)
      && meta.scid_len > 0
      && self.peer_cid == self.orig_dcid
    {
      self.peer_cid = meta.scid(data).to_vec();
    }
    ```
  - 真正的包保护去除与 AEAD 认证（`open_data` / `try_decrypt`）在 `transport/quic/src/conn/recv.rs:83-104` 才运行；若解密失败，第 101-104 行直接 `continue` 丢弃包，但第 72 行对 `self.peer_cid` 的写入已经生效且不可逆（`self.peer_cid == self.orig_dcid` 不再成立）。
  - 客户端在 `endpoint.rs:574-578,708` 注册的路由 ID 为 `local_cid`，该值也以明文出现在客户端首发 Initial 的 SCID 字段中。任何能看到该 Initial 的旁路攻击者在真实服务端 Initial 到达前向客户端发送一个携带客户端 `local_cid` 作为 DCID、伪造 `scid` 与随机负载的未认证 Initial 包，即可永久污染 `self.peer_cid`。
  - 随后即使真实服务端响应到达，客户端也无法再更新 `self.peer_cid`，所有后续报文发往伪造 DCID；最终 `Conn::finish_handshake`（`transport/quic/src/conn/handshake.rs:71-77`）因 `peer.initial_scid.as_deref() != Some(self.peer_cid.as_slice())` 返回 `Error::TransportParam("initial_source_connection_id mismatch")` 断开连接。
  - 此外，第 69 行的 `meta.scid_len > 0` 限制在服务端依法（RFC 9000 §7.2）选用零长度 SCID 时会拒绝把 `self.peer_cid` 更新为空切片，同样在 `finish_handshake` 触发 `initial_source_connection_id mismatch`。
- 影响：
  - 单个未通过 AEAD 认证的伪造 Initial 数据报即可导致任意 QUIC/HTTP/3 客户端连接永久失败（远程旁路 DoS 漏洞），且不兼容使用零长度 SCID 的外部服务端。

## 目标
- 客户端仅在首次成功解密并认证来自服务端的 `Initial` 或 `Handshake` 包之后才更新 `self.peer_cid`（允许 0 字节 SCID），未认证数据报不得修改任何连接状态。

## 改法
- 删除 `transport/quic/src/conn/recv.rs:67-73` 在解密前的 `self.peer_cid` 赋值逻辑。
- 在 `transport/quic/src/conn/recv.rs:101-106`（`let Some((pn, plain_len)) = opened else { ... };` 成功之后、`self.on_packet(now, space, pn)` 更新 `self.largest_recv` 之前）更新 `self.peer_cid`：
  ```rust
  if self.side.is_client()
    && matches!(meta.kind, PacketKind::Initial | PacketKind::Handshake)
    && self.largest_recv[SPACE_INITIAL].is_none()
    && self.largest_recv[SPACE_HANDSHAKE].is_none()
  {
    self.peer_cid = meta.scid(packet).to_vec();
  }
  ```
- 核对 Retry 路径：`on_retry`（`transport/quic/src/conn/recv.rs:246`）在验证 Retry 完整性标签后已将 `self.largest_recv` 重置为 `[None; SPACE_CNT]`，因此 Retry 之后收到的首个已认证服务端 Initial 同样会按其 SCID 更新 `self.peer_cid`。

## 验收
- 在 `transport/quic/tests/unit/recv.rs` 新增回归测试：
  1. 构造客户端连接后，先向 `conn.on_datagram` 投递一个带有效客户端 `local_cid`、伪造 `scid = [0xaa; 8]` 与损坏密文的 Initial 数据报，断言 `conn.peer_cid` 仍等于 `orig_dcid`；随后投递真实服务端加密认证的 Initial，断言 `conn.peer_cid` 正确更新为真实服务端 SCID 并完成握手。
  2. 验证客户端收到已认证且 `scid_len == 0` 的服务端 Initial 包时，`conn.peer_cid` 更新为空切片。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_quic`

标签: hio_quic, security, dos, rfc9000, handshake

## 甄别结论

**成立（P0）**。已核对 `transport/quic/src/conn/recv.rs:65-73`：在 `try_decrypt` / `open_data` 之前就把首个 `Initial`/`Handshake` 的 SCID 写入 `self.peer_cid`，失败包在 `:101-104` 只做 `continue`，写坏的状态不可回滚；`conn/handshake.rs:71-77` 又用 `peer_cid` 校验 `initial_source_connection_id`，因此一个未认证伪造包即可永久打断后续所有握手。`scid_len > 0` 的条件也确实拒绝了 RFC 9000 §7.2 允许的服务端零长度 SCID。`on_retry`（`:225-256`）已验证在完整性标签通过后才改 `peer_cid` 并重置 `largest_recv`。

改法修订：不必引入 issue 里 `largest_recv[...].is_none()` 的条件（Handshake 空间也可能先到达，且 Retry 后 `peer_cid` 已被 Retry SCID 覆盖）。把该分支整段搬到解密成功之后、保留 `self.peer_cid == self.orig_dcid` 守卫、去掉 `scid_len > 0` 即可：首个已认证长头包定 `peer_cid`（允许空），Retry 之后由 Retry SCID 定值不再被改。回归测试按验收做，用 `hio_quic` 现有 unit 构造器。

## 完成情况

- `transport/quic/src/conn/recv.rs`：首个长头包写 `peer_cid` 的分支整段移到 `try_decrypt` 成功之后，保留 `self.peer_cid == self.orig_dcid` 守卫，去掉 `scid_len > 0`。未认证包在 `continue` 前不再改动任何连接状态，RFC 9000 §7.2 允许的零长度 SCID 也被接受；Retry 之后仍由 Retry SCID 定值。
- 回归测试 `transport/quic/tests/unit/recv.rs`：
  - `unauthenticated_initial_cannot_hijack_peer_cid`：伪造 Initial 解密失败后 `peer_cid` 保持原值，随后的真握手仍能完成。
  - `authenticated_initial_with_empty_scid_is_adopted`：已认证长头包携带空 SCID 时正常采纳。
- 验证：`cargo test -p hio_quic --all-features` 通过；`cargo +nightly clippy -p hio_quic --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 无警告。
