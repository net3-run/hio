# 007 hio_api_srv HTTP/2 服务端特性支持

## 背景

在保持 `hio_api_srv` 默认仅编译 HTTP/1.1 的基础上，通过 `h2` feature 启用 HTTP/2 服务端能力，使统一 `Router`、中间件与 `api/core` 流式 RPC 无缝运行在 HTTP/2 多路复用流之上。

## 对标参考

- `/Users/z/rs/io/hio/req/src/h2`（复用并扩展 `hio_req` 现有 H2 帧编解码与 HPACK 实现）
- `/Users/z/rs/io/_ref/hyper`（HTTP/2 服务端流控与连接状态机）

## 设计规格

1. Feature 门控与共享 H2 编解码：
   - 在 `api/srv/Cargo.toml` 增加 `h2` feature，按需复用或抽离 `hio_req` 的 H2 帧解析与 HPACK 编解码组件，确保不开启 `h2` 时零编译负担（符合 `tool/sliceCheck.js`）。
2. TLS ALPN 协商与 h2c 先验知识：
   - 启用 `tls` + `h2` 时在 TLS 服务端配置 ALPN `["h2", "http/1.1"]`，按协商结果分发至 H2 或 H1 状态机；明文模式支持 HTTP/2 连接前言（`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`）识别切换。
3. 服务端流控与流式响应：
   - 实现服务端 HTTP/2 流表（基于 `ihash::HashMap` 单核管理）、窗口流量控制（`WINDOW_UPDATE`）、`HEADERS` / `DATA` / `RST_STREAM` 处理。
   - 将 `ChunkTx` 无缝对接到 H2 流 `DATA` 帧发送（含写端 `RST_STREAM` / 连接关闭感知立即通知上层退出）。
4. `GOAWAY` 优雅排空：
   - 接入 `ShutdownFlag` 与热重启流程：收到停机或热重启信号时向所有活跃 H2 连接发送 `GOAWAY(last_stream_id, NO_ERROR)`，等待已有流处理完毕后有序关闭连接。

## 验收标准

- 开启与关闭 `h2` feature 均通过 `cargo +nightly clippy` 与 `sliceCheck` 检查。
- `tests/` 覆盖：H2 并发多流、流式 `DATA` 推送、大载荷窗口背压、`RST_STREAM` 中止通知服务端退出、ALPN 协商回退 H1、`GOAWAY` 排空以及 `hio_req` 客户端对接测试。
- `./test.sh -p hio_api_srv` 通过。

## 标签

api, srv, http2, h2, alpn, goaway
