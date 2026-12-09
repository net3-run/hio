# 008 hio_api_quic 纯 hio 全自研 QUIC 协议栈

## 背景

为 HTTP/3 服务端与 Cloudflare 风格零中断热重启打造完全自主可控、零外部运行时依赖、深度融合 `hio` thread-per-core 与 `io_uring` UDP GSO/GRO 的纯自研 QUIC 协议栈（`api/quic`，crate 名 `hio_api_quic`）。

## 对标参考

- 浅克隆参考仓库：`/Users/z/rs/io/_ref/quinn`、`/Users/z/rs/io/_ref/quiche`、`/Users/z/rs/io/_ref/s2n-quic`
- RFC 9000（QUIC Transport）、RFC 9001（QUIC TLS）、RFC 9002（Loss Detection & Congestion Control）

## 设计规格

1. 对标调研与架构：
   - 克隆 `quinn`、`quiche`、`s2n-quic` 并输出关键结构对比与测试向量基线；新建 `/Users/z/rs/io/hio/api/quic`，加入 workspace 并遵守 `clippy.toml`（单核无锁）。
2. 核心包收发与 UDP GSO/GRO：
   - 基于 `hio_udp` 构建每核 UDP 批量收发与 GSO/GRO 聚合发送路径，单核定时器驱动 ACK 延迟、PTO 与丢包检测。
3. 加密握手与连接管理：
   - 集成 TLS 1.3 QUIC 密钥导出与包保护（Initial / Handshake / 1-RTT / Retry / Version Negotiation），严格校验抗放大攻击（3 倍未验证地址限制）与无状态重置。
4. 多流与拥塞控制：
   - 实现双向与单向 QUIC 流状态机、流量控制窗口（Connection & Stream level）、CUBIC/BBR 拥塞控制与 RFC 9002 RTT/丢包恢复。
5. DCID 热重启编码布局：
   - 实现与 `002` 号 eBPF `SK_REUSEPORT` 严格一致的 DCID 格式：内嵌 `(magic/ver, gen_id, core_id)` + 随机防关联后缀，确保热重启期间存量连接短头数据包精准投递到原进程所属核。

## 验收标准

- `cargo +nightly fmt --all -- --check` 与 workspace 全特征 `clippy` 通过。
- 通过与 `quinn` / `quiche` 客户端的真实本地 UDP 握手、多流并发数据传输、丢包乱序注入（基于 `hio_mock` 或延迟/丢包中间层）与迁移/抗放大测试。
- `./test.sh -p hio_api_quic` 通过。

## 标签

api, quic, rfc9000, gso, gro, dcids, ebpf
