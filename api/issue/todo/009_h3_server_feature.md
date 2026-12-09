# 009 hio_api_h3 纯 hio HTTP/3 服务端与 h3 特性集成

## 背景

基于纯自研的 `hio_api_quic` 实现 HTTP/3 与 QPACK 协议栈（`api/h3`，crate 名 `hio_api_h3`），并在 `hio_api_srv` 中通过 `h3` feature 统一接入，打通 H1/H2/H3 同构路由与 Cloudflare 风格 QUIC + eBPF 热重启，并完成性能压测与互通验证。

## 对标参考

- 浅克隆参考仓库：`/Users/z/rs/io/_ref/h3`、`/Users/z/rs/io/_ref/quiche`
- RFC 9114（HTTP/3）、RFC 9204（QPACK）

## 设计规格

1. `hio_api_h3` (`api/h3`) 协议栈：
   - 实现 HTTP/3 单向控制流（`SETTINGS`、`GOAWAY`、`MAX_PUSH_ID`）、QPACK 静态/动态表与编码器/解码器流、`HEADERS` / `DATA` 帧编解码。
   - 支持双向请求流并发处理与 `ChunkTx` 流式响应发送；感知流 `STOP_SENDING` / `RESET_STREAM` 即刻通知业务流退出。
   - 响应头 `Alt-Svc` 辅助支持（H1/H2 响应可按配置自动附带 `h3=":443"` 发现头）。
2. `hio_api_srv` `h3` feature 集成：
   - 开启 `h3` feature 时同端口同时驱动 TCP（H1/H2）与 UDP（H3）监听，共享同一套 `Router` 与 `api/core` RPC 服务。
   - 打通 `002` 的 Linux eBPF `SK_REUSEPORT` 与 `008` 的 DCID `(gen_id, core_id)` 路由：热重启期间旧实例向活跃 H3 连接发送 `GOAWAY(stream_id)`，同时持续服务存量短头数据包直到排空结束。
3. 互通与性能基准：
   - 使用 `quiche` / `quinn` / `curl --http3` 等对标客户端验证互通，并编写 `hio_bench` 压测场景对比吞吐与延迟。

## 验收标准

- `cargo +nightly fmt --all -- --check`、workspace 全特征 `clippy` 与 `./gate.sh` 全量通过。
- 完成 `api/core` 流式批处理 RPC 在 HTTP/3 下的全链路测试，以及模拟热重启下 H3 存量连接不中断与 `GOAWAY` 排空验证。
- 完成性能对比基准报告并归档。

## 标签

api, h3, http3, qpack, quic, graceful-restart, bench
