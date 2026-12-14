# 475 AlpnPolicy::H2PriorKnowledge 在 HTTPS 未协商 h2 时静默降级为 HTTP/1.1
优先级: P2
批次: R11
前置依赖: 无

## 现象
- 位置：`http/req/src/client/mod.rs:358-374`（`Client::establish_tls`）与 `http/req/src/client/request.rs:170-181`（`AlpnPolicy`）
- 证据：
  - `AlpnPolicy::H2PriorKnowledge`（`request.rs:178-180`）的公开契约声明为「Use HTTP/2 without negotiation: prior knowledge on plaintext, `h2` only over TLS」。
  - `apply_tls_policy`（`builder.rs:261-267`）将 `cfg.alpn_protocols` 设为 `[b"h2"]`，但 `rustls` 在服务端未响应 ALPN 扩展（`tls.alpn_protocol() == None`）时仍会完成 TLS 握手。
  - `establish_tls`（`http/req/src/client/mod.rs:366-373`）仅判断 `if tls.alpn_protocol() == Some(b"h2".as_slice())`，否则一律回退到 `Opened::H1(...)`，导致未协商 `h2` 时静默降级发送 HTTP/1.1；同样地，`Http1Only` 下若通过 `with_tls_cfg` 或服务端异常返回 `Some(b"h2")` 也会被忽略（不过 `apply_tls_policy` 已强制覆盖 `alpn_protocols`）。服务端对称位置 `http/srv/src/server.rs:466-471` 则显式拒绝非预期 ALPN。
- 影响：显式指定 `AlpnPolicy::H2PriorKnowledge` 的客户端连接到不支持 ALPN 的 HTTPS 端点时会意外降级为 HTTP/1.1 而非按契约失败。

## 目标
- `AlpnPolicy::H2PriorKnowledge` 在 HTTPS 握手未协商到 `h2` 时显式失败，绝不静默降级为 HTTP/1.1。

## 改法
- 在 `http/req/src/client/mod.rs:366-373` 的 `establish_tls` 中，当 `tls.alpn_protocol() != Some(b"h2".as_slice())` 且 `self.core.cfg.alpn == AlpnPolicy::H2PriorKnowledge` 时返回 `Err(ReqError::H2 { code: hio_h2::frame::CODE_PROTOCOL, detail: "TLS peer did not negotiate h2" })`。

## 验收
- 在 `http/req/tests/client.rs` 增加 TLS 集成测试：使用不配置 ALPN（或仅允许 `http/1.1`）的 `TlsAcceptor` 配合配置了 `AlpnPolicy::H2PriorKnowledge` 的 `Client` 发起 HTTPS 请求，断言返回 `Err(ReqError::H2 { .. })`（或握手拒绝错误），不会发出 HTTP/1.1 请求。
- 执行：
  - `cargo +nightly clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_req`

标签: hio_req, tls, alpn, h2

## 甄别结论

核对成立：`establish_tls` 仅按 `alpn_protocol()` 选择协议，`H2PriorKnowledge` 未协商 h2 时静默降级为 H1。

## 完成情况

- `http/req/src/client/mod.rs::establish_tls`：当 ALPN 未协商出 `h2` 且 `ClientCfg::alpn == AlpnPolicy::H2PriorKnowledge` 时返回 `Err(ReqError::H2 { code: CODE_PROTOCOL, detail: "TLS peer did not negotiate h2" })`，不再回退 `Opened::H1`；`Auto` / `Http1Only` 行为不变。新增 `TXT_H2_ALPN_MISSING` 常量与 `hio_h2::frame::CODE_PROTOCOL` 导入（仅 `tls` feature）。
- 回归测试：`http/req/tests/client.rs::tls_case::prior_knowledge_rejects_tls_without_h2_alpn`，服务端 `alpn_protocols` 为空，客户端使用 `AlpnPolicy::H2PriorKnowledge` + `with_tls_cfg`，断言返回 `ReqError::H2 { code: 1, .. }`，并断言握手未协商 ALPN 且服务端读不到任何 HTTP/1.1 请求行。
- 验证：`cargo test -p hio_req --all-features` 全部通过；`cargo clippy -p hio_req --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 无警告。
