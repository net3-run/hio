# 114: `hio_srv` TLS 握手缺少超时限制（可被 Slowloris 永久挂起连接与阻塞优雅停机）

- **严重级别**: P1（安全边界 / 资源耗尽 DoS）
- **审查层级**: R11（`http/srv`）
- **定位**:
  - `http/srv/src/server.rs:417-463`（`serve_one` 的 `#[cfg(feature = "tls")]` 分支；握手调用在 `431` 行）
  - 关联验证：`crypto/tls/src/stream/connector.rs:145-168`（`TlsAcceptor::accept` 无任何内置超时）
  - 对照实现：`http/srv/src/server.rs:506-509`（`serve_plain` 使用 `timeout(env.cfg.head_timeout, probe_preface(&mut stream)).await`）

## 问题描述

在启用 `tls` feature 时，`Server` 接收 TCP 连接后在 `serve_one` 中直接执行：

```rust
match tls {
  Some(acceptor) => match acceptor.accept(stream).await {
    Ok(tls_stream) => { ... }
    Err(_) => Ok(()),
  },
  None => serve_plain(stream, peer, env).await,
}
```

而在 `crypto/tls/src/stream/connector.rs` 中，`TlsAcceptor::accept`（以及 `accept_cfg`、`sniff_client_hello`、`TlsStream::handshake`）内部没有任何读超时控制。与明文路径 `serve_plain` 不同，`serve_one` 未将 `acceptor.accept(stream)` 包裹在 `timeout(env.cfg.head_timeout, ...)` 中，也未监听 `wait_shutdown`。

## 实际影响

1. **TLS Slowloris 连接/FD 耗尽**: 任意未认证客户端只需建立 TCP 连接并停止发送（或只发送半截 ClientHello），即可绕过 `SrvCfg::head_timeout`（默认 10s）和 `SrvCfg::read_timeout`，使该连接任务永久挂起，持续占用文件描述符、任务槽位、TLS `BufPool` 缓冲与 `Gate` 计数。
2. **拖慢优雅停机**: 由于该任务持有 `gate.enter_owned()` 返回的 `guard` 且在握手期间不响应停机广播，单个半开 TLS 连接就会迫使 `Server::serve_shared` 在停机时耗尽整个 `drain_timeout` 后才能退出。

## 唯一最优修复方案

在 `http/srv/src/server.rs` 的 `serve_one` 中，使用 `env.cfg.head_timeout` 约束 TLS 握手（与 `serve_plain` 的 preface 探测策略保持一致）：

```rust
Some(acceptor) => {
  let Ok(Ok(tls_stream)) = timeout(env.cfg.head_timeout, acceptor.accept(stream)).await else {
    return Ok(());
  };
  // 后续 ALPN 分发与 handle_conn 不变
}
```

超时由 `hio_exec::timeout` 的取消语义释放 `acceptor.accept` 及其持有的 `TcpStream`，连接随即关闭，`serve_one` 返回 `Ok(())`，`gate` 中的 guard 随任务结束释放。`crypto/tls` 内部不新增任何超时。

同步更新 `SrvCfg::head_timeout` 的文档注释，说明 TLS 握手阶段同样受 `head_timeout` 约束。

## 验证方案

`http/srv/tests/tls.rs` 的 `tls_handshake_timeout_releases_stalled_connection`（mock 驱动 + 模拟时钟，确定性）：
1. `SrvCfg::with_head_timeout(Duration::from_millis(100)).with_drain_timeout(Duration::from_secs(30))` 启动 TLS `Server`。
2. 原始 `TcpStream` 连接后不发送任何 ClientHello，断言读取返回 `Ok(0)`（服务端按 head 预算关闭）。
3. 再建立一条同样的半开连接，`sleep(1ms)` 确保其进入 drain gate 后触发 `SignalKind::Terminate`；断言 `serve` 在 100ms 到 5s 之间返回 `Ok(())`，即排空由 head 预算收尾而非耗尽 30s 的 `drain_timeout`。

验收命令：
- `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings`
- `./test.sh -p hio_srv`（设置 `CARGO_TARGET_DIR` 与 `CARGO_INCREMENTAL=0`）

## 结论（集成合入）

- 判定：**VALID**。`serve_one` 在 TLS 分支用 `head_timeout` 包住 `acceptor.accept`，超时或握手失败都返回 `Ok(())`，半开连接随后关闭，drain guard 随之释放；`SrvCfg::head_timeout` 的文档已同步说明。
- 合入方式：`git cherry-pick -x d722c5e`，产生提交 `3f5e2bd`，已推送到 `origin/main`。
- 门禁结果：
  - `cargo +nightly clippy -p hio_srv --tests --all-targets --all-features -- -D warnings`：通过（exit 0，无告警）。
  - `./test.sh -p hio_srv`：通过，81 个测试全部通过（0 跳过）。
  - 额外确认：`hio_srv::tls tls_handshake_timeout_releases_stalled_connection` 单测实际执行并通过。
- 修正：无，按原方案合入。
