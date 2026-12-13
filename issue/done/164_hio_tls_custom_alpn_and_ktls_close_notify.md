# 164 hio_tls 自定义 ALPN 协商与 kTLS close_notify 收敛

优先级: P1
批次: R12
前置依赖: 162

## 现象
- 位置：`kernel/linux_sys/src/ktls.rs`、`kernel/trait/src/tcp.rs`、`network/net/src/{sock.rs,split.rs}`、`network/tcp/src/stream.rs`、`crypto/tls/src/stream/{mod.rs,state.rs,ktls.rs,drive.rs,split.rs,idle.rs}`
- 证据：`TlsCore` 受限于 24 字节大小约束，未将任意长 ALPN 协商结果与 `kTLS` 形态隔离；Linux kTLS 卸载后，对端发送 TLS `close_notify` 警报会导致内核 `recv`/`recvmsg` 返回 `EIO`，上层直接报错而无法像常规 TLS 一样平滑收尾为 `Ok(0)`。
- 影响：PostgreSQL/MySQL/自定义二进制协议无法使用统一 ALPN 探测，且 Linux kTLS 连接在正常对端优雅关闭时被误判为传输故障。

## 目标
- 在不突破 `size_of::<TlsCore>() <= 24` 前提下支持任意 ALPN 存储与读取，并在 Linux kTLS 路径识别且消费 2 字节 TLS `close_notify` 警报将 `EIO` 干净收敛为 EOF `Ok(0)`。

## 改法
- 将协商后 ALPN 移出 `TlsCore` 到 `TlsMode::Kernel(Alpn)` 与 `SplitShared::alpn`，采用 16 字节紧凑 `Alpn`（内联常见协议及 <=14 字节自定义协议，超长才退回瘦盒分配），暴露 `TlsState::alpn_protocol` 与拆分端 `alpn_protocol`。
- 在 `kernel/linux_sys/src/ktls.rs` 补充 `<linux/tls.h>` 常量与两阶段 `consume_ktls_close_notify(fd)`：先以 `MSG_DONTWAIT | MSG_PEEK` 验证 `SOL_TLS` / `TLS_GET_RECORD_TYPE == 21` 及 2 字节 `close_notify`，确认后再 `MSG_DONTWAIT` 消费防止 `POLLIN` 忙转；非 `close_notify` 控制消息原样保留并返回 `false`。
- 通过 `AsKtlsFd` 与 `TlsCore` 填充位标志 `peer_closed` 将 `EIO -> close_notify -> Ok(0)` 贯穿 `Whole`、`SplitIo` 及 `LinuxDriver::idle_recv`。

## 验收
- `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `./test.sh -p hio_tls` 与 `bun tool/miriTest.js -p hio_tls` 通过，且 `ssh c1` 真机 kTLS 测试覆盖 `close_notify` 返回 `Ok(0)` 与假性 `EIO` 保真报错。

标签: feature, tls, ktls
